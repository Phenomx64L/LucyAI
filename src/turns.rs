//! La conversación que se le manda al modelo.
//!
//! EL FALLO QUE ESTO CIERRA. El shell nativo mandaba, en cada turno, el prompt
//! de sistema y el mensaje del operador — y nada más. Lucy no recordaba lo que
//! se había dicho dos mensajes antes en la misma pestaña: cada pregunta llegaba
//! a un modelo que no había visto ninguna. No se notaba en los casos de prueba
//! porque se sostenían solos —la salida de un comando se pegaba al prompt, y el
//! estado del equipo va en cada turno—, pero "¿y eso por qué?" era una pregunta
//! sin sujeto.
//!
//! Aquí vive la forma neutra —quién dijo qué— y el recorte. Cómo se traduce eso
//! al cuerpo de cada proveedor es cosa de `cloud`: los tres lo llaman distinto y
//! Gemini además llama "model" a lo que los otros llaman "assistant".

/// Quién habla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Las instrucciones. Van aparte en las tres APIs, no como un mensaje más.
    System,
    User,
    Assistant,
}

/// Una imagen que viaja con un turno, ya en base64.
///
/// Se guarda codificada y no como bytes porque las tres APIs la quieren así, y
/// tener los bytes crudos solo serviría para volver a codificarlos en cada
/// reintento. El `media_type` va aparte del dato: Anthropic lo exige como campo
/// propio y adivinarlo del contenido no es asunto de esta capa.
#[derive(Debug, Clone)]
pub struct Image {
    pub media_type: String,
    pub b64: String,
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub who: Who,
    pub text: String,
    /// Imágenes adjuntas. Vacío en la inmensa mayoría de los turnos.
    ///
    /// Van en el TURNO y no en una lista aparte de la petición porque una
    /// imagen pertenece al mensaje en el que se adjuntó: si el operador manda
    /// una captura, pregunta otra cosa, y luego dice "¿y en la de antes?", el
    /// modelo tiene que poder atribuir cada imagen a su momento. Colgarlas
    /// todas del último turno perdería eso.
    pub images: Vec<Image>,
}

impl Turn {
    pub fn user(text: impl Into<String>) -> Self {
        Self { who: Who::User, text: text.into(), images: Vec::new() }
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self { who: Who::Assistant, text: text.into(), images: Vec::new() }
    }
    pub fn system(text: impl Into<String>) -> Self {
        Self { who: Who::System, text: text.into(), images: Vec::new() }
    }
    /// El mismo turno con imágenes colgadas.
    pub fn with_images(mut self, images: Vec<Image>) -> Self {
        self.images = images;
        self
    }
}

/// Cuántos caracteres de historia se mandan como mucho.
///
/// No es el límite del modelo —todos aguantan mucho más— sino el del BOLSILLO:
/// la historia viaja ENTERA en cada turno, así que una conversación de cien
/// mensajes se paga cien veces. 40 000 caracteres son unos 10 000 tokens, que en
/// una charla normal cubre de sobra el contexto que hace falta para entender un
/// "¿y eso por qué?".
pub const MAX_HISTORY_CHARS: usize = 40_000;

/// Lo que "ocupa" una imagen en el presupuesto de la historia.
///
/// Una imagen no tiene caracteres, así que sin esto no pesaría nada y una
/// conversación con diez capturas viajaría entera en cada turno costando lo que
/// cuestan diez imágenes — que es mucho más de lo que costaría el texto que sí
/// se estaría recortando. No es una medida: es una estimación deliberadamente
/// alta. Una captura de pantalla ronda los 1500 tokens, y aquí se cuenta en
/// caracteres a cuatro por token.
pub const IMAGE_COST_CHARS: usize = 6_000;

/// Lo que pesa un turno en el presupuesto: su texto más sus imágenes.
fn weight(t: &Turn) -> usize {
    t.text.chars().count() + t.images.len() * IMAGE_COST_CHARS
}

/// Lo mínimo que tiene que quedar libre para recortar un turno en vez de tirarlo.
///
/// Por debajo de esto lo que entra es el marcador y cuatro palabras sueltas, y
/// un jirón así invita a sacar conclusiones sobre lo que no se ve. Mil
/// caracteres son unas doce líneas de log: poco, pero bastante para que se vea
/// de qué hablaba el turno.
const MIN_RESCATE: usize = 1_000;

/// Lo que se reserva para el marcador del recorte. La cifra que lleva dentro no
/// pasa de siete dígitos —son caracteres de un turno—, así que el marcador cabe
/// de sobra y el resultado nunca se pasa del hueco.
const MARCA_MAX: usize = 100;

/// Recorta un texto conservando **los dos extremos**.
///
/// Ni solo el principio ni solo el final. En la salida de un comando la cabecera
/// dice qué se listó y el final trae el error y el resumen, y quedarse con uno de
/// los dos tira justo lo que hacía falta la mitad de las veces. Mitad y mitad
/// porque no hay forma de saber de antemano cuál de los dos lados importa: el
/// reparto desigual sería una apuesta disfrazada de criterio.
///
/// Corta por CARACTERES, no por grafemas. Nunca parte un carácter por la mitad
/// —todo va por `chars()`, así que el resultado es siempre texto válido—, pero
/// sí puede separar una letra de un acento COMBINANTE que venga detrás: una
/// «ñ» escrita como `n` + `U+0303` puede quedarse en `n` justo antes del
/// marcador. Cosmético, y raro: lo que teclea Windows va en forma compuesta,
/// donde la «ñ» es un solo carácter. Contar grafemas pediría otra dependencia.
fn recorta_por_el_centro(texto: &str, max: usize) -> String {
    let total = texto.chars().count();
    if total <= max {
        return texto.to_string();
    }
    let hueco = max.saturating_sub(MARCA_MAX);
    let cabeza = hueco / 2;
    let cola = hueco - cabeza;
    let omitidos = total - cabeza - cola;
    let ini: String = texto.chars().take(cabeza).collect();
    let fin: String = texto.chars().skip(total - cola).collect();
    // EL MARCADOR DICE CUÁNTO FALTA Y DÓNDE. Recortar en silencio es peor que
    // tirar el turno: el modelo resume un volcado que cree haber visto entero.
    format!("{ini}\n\n[…recortado para que quepa: faltan {omitidos} caracteres del centro…]\n\n{fin}")
}

/// El turno recortado que se salva cuando el bloque entero no cabe — si procede.
///
/// Solo un turno SUELTO y del OPERADOR. Rescatar medio turno del asistente
/// dejaría una respuesta huérfana al principio, que es justo lo que `fit`
/// promete no hacer; y medio par deja una pregunta sin su respuesta.
///
/// CON IMÁGENES TAMBIÉN, si recortando el texto cabe. Aquí decía que con
/// imágenes «el peso son las imágenes y recortar el texto no libera nada», y
/// es verdad solo cuando el texto es corto. Un log de 50.000 caracteres con una
/// captura pesa 56.000: el peso es el log, y recortándolo a 33.000 entran los
/// dos. Tirarlo entero dejaba el turno siguiente —«¿y esto?»— apuntando a la
/// nada, que es el fallo que este rescate existe para cerrar. Las imágenes no
/// se tocan: o caben enteras o el turno no se rescata.
fn rescate(bloque: &[Turn], hueco: usize) -> Option<Turn> {
    let [t] = bloque else { return None };
    if t.who != Who::User {
        return None;
    }
    let para_texto = hueco.checked_sub(t.images.len() * IMAGE_COST_CHARS)?;
    if para_texto < MIN_RESCATE {
        return None;
    }
    Some(Turn { text: recorta_por_el_centro(&t.text, para_texto), ..t.clone() })
}

/// Dónde empieza el bloque que acaba justo antes de `i`: un par pregunta y
/// respuesta si lo hay, o un turno suelto.
///
/// Sacado de `fit` porque ahora lo usan dos sitios —el bucle y el rescate, que
/// mira el bloque anterior al que recorta— y dos copias de la misma regla son
/// dos sitios donde puede cambiar solo una.
fn inicio_del_bloque(history: &[Turn], i: usize) -> usize {
    if i >= 2 && history[i - 2].who == Who::User && history[i - 1].who != Who::User {
        i - 2
    } else {
        i - 1
    }
}

/// Recorta la conversación para que quepa, conservando lo ÚLTIMO.
///
/// Por el final y no por el principio: en una conversación, lo que se acaba de
/// decir es lo que da sentido a la pregunta actual. Y siempre en pares
/// completos — cortar entre una pregunta y su respuesta deja al modelo con una
/// respuesta huérfana, que es peor que no darle nada.
///
/// El mensaje de sistema NUNCA se recorta: es quién es Lucy y en qué equipo
/// está, y sin él vuelve a ser un modelo genérico.
pub fn fit(system: &str, history: &[Turn], max_chars: usize) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    let mut used = 0usize;

    // De atrás hacia delante, en pares.
    let mut i = history.len();
    while i > 0 {
        let start = inicio_del_bloque(history, i);
        let bloque: usize = history[start..i].iter().map(weight).sum();
        if used + bloque > max_chars && !out.is_empty() {
            // ── UN TURNO QUE NO CABE SE RECORTA; TIRARLO ENTERO MIENTE ──────
            //
            // EL FALLO QUE ESTO CIERRA, y era el peor de los tres modos de
            // ejecución. Cuando un comando devuelve un volcado grande, el shell
            // lo mete en la conversación como turno del operador y manda detrás
            // uno que dice «su salida literal está en el turno anterior». Con
            // 45 000 caracteres de salida y 40 000 de presupuesto, el bloque no
            // cabía y se tiraba ENTERO: al modelo le llegaba el sistema y una
            // sola frase señalando un turno que no viajaba. Ni la salida, ni la
            // pregunta que la provocó. Y Lucy no puede ver que le falta —lo que
            // recibe es coherente— así que contesta igualmente, sobre nada.
            //
            // Recortado por el centro, del mismo turno viajan ~39 000 de los
            // 45 000 y un marcador diciendo cuántos faltan.
            // `saturating_sub` y no una resta: `used` PUEDE pasarse del tope. El
            // primer bloque entra siempre aunque no quepa —la pregunta de ahora
            // se manda sí o sí—, así que con un turno reciente más grande que el
            // presupuesto entero la resta se iba por debajo de cero. En release
            // eso es un hueco gigantesco y en depuración un pánico, y el pánico
            // sale en mitad de una conversación.
            let hueco = max_chars.saturating_sub(used);
            // ── Y LA PREGUNTA QUE LO PROVOCÓ, SI CABE ─────────────────────────
            //
            // El rescate llenaba TODO el hueco y cortaba, así que del fallo de
            // arriba —«ni la salida, ni siquiera la pregunta que la provocó»—
            // arreglaba solo la mitad: viajaba el volcado recortado y el puntero,
            // y la pregunta que había pedido el comando se quedaba fuera. Lucy
            // resumía la salida sin saber para qué se había pedido.
            //
            // Así que antes de recortar se le guarda sitio al bloque ANTERIOR
            // —la pregunta y la respuesta con el `<EXECUTE>`—, siempre que sea
            // un par que empiece por el operador (uno suelto del asistente sería
            // la respuesta huérfana que `fit` promete no dejar) y que después de
            // guardárselo quede sitio para un rescate que valga la pena.
            let previo = (start > 0).then(|| (inicio_del_bloque(history, start), start));
            let reserva = match previo {
                Some((a, b)) if history[a].who == Who::User => {
                    let peso: usize = history[a..b].iter().map(weight).sum();
                    if hueco >= peso + MIN_RESCATE { peso } else { 0 }
                }
                _ => 0,
            };
            if let Some(t) = rescate(&history[start..i], hueco - reserva) {
                out.push(t);
                if let (Some((a, b)), true) = (previo, reserva > 0) {
                    for t in history[a..b].iter().rev() {
                        out.push(t.clone());
                    }
                }
            }
            break;
        }
        for t in history[start..i].iter().rev() {
            out.push(t.clone());
        }
        used += bloque;
        i = start;
    }

    out.reverse();
    let mut v = Vec::with_capacity(out.len() + 1);
    if !system.is_empty() {
        v.push(Turn::system(system));
    }
    v.extend(out);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(n: usize) -> Vec<Turn> {
        (0..n)
            .flat_map(|i| {
                [
                    Turn::user(format!("pregunta {i}")),
                    Turn::assistant(format!("respuesta {i}")),
                ]
            })
            .collect()
    }

    #[test]
    fn el_sistema_va_siempre_y_primero() {
        // Sin él Lucy vuelve a ser un modelo genérico que no sabe en qué equipo
        // está — que es exactamente el fallo del que venimos.
        let v = fit("eres lucy", &conv(2), 10_000);
        assert_eq!(v[0].who, Who::System);
        assert_eq!(v[0].text, "eres lucy");
        assert_eq!(v.len(), 5);
    }

    #[test]
    fn se_conserva_lo_ultimo_no_lo_primero() {
        // En una conversación, lo que se acaba de decir es lo que da sentido a
        // la pregunta actual. Guardar el principio y tirar el final es guardar
        // justo lo que ya no importa.
        let v = fit("s", &conv(50), 200);
        let textos: Vec<&str> = v.iter().map(|t| t.text.as_str()).collect();
        assert!(textos.contains(&"respuesta 49"), "falta lo último: {textos:?}");
        assert!(!textos.contains(&"pregunta 0"), "no debería caber lo primero");
    }

    #[test]
    fn no_se_corta_entre_una_pregunta_y_su_respuesta() {
        // Una respuesta huérfana es peor que no mandar nada: el modelo ve algo
        // que él dijo sin saber a qué.
        let v = fit("s", &conv(50), 200);
        let h: Vec<&Turn> = v.iter().filter(|t| t.who != Who::System).collect();
        assert_eq!(h.first().unwrap().who, Who::User, "empieza por una respuesta suelta");
        assert_eq!(h.len() % 2, 0, "quedó un turno descabalado");
    }

    #[test]
    fn una_conversacion_corta_va_entera() {
        let c = conv(3);
        let v = fit("s", &c, MAX_HISTORY_CHARS);
        assert_eq!(v.len(), c.len() + 1);
    }

    #[test]
    fn un_solo_turno_gigante_se_manda_igual() {
        // Aunque no quepa: recortarlo a cero dejaría al modelo sin la pregunta.
        // Vale más pagar un turno caro que contestar a nada.
        let c = vec![Turn::user("x".repeat(100_000))];
        let v = fit("s", &c, 100);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].text.chars().count(), 100_000);
    }

    #[test]
    fn sin_historia_solo_va_el_sistema() {
        assert_eq!(fit("s", &[], 100).len(), 1);
        assert!(fit("", &[], 100).is_empty());
    }
}

#[cfg(test)]
mod lo_que_no_cabe_se_recorta {
    use super::*;

    /// La forma exacta que tiene la conversación cuando un comando del modo
    /// automático devuelve un volcado grande: la salida entra como turno del
    /// operador y detrás va la frase que apunta a ella.
    fn tras_un_comando(chars_de_salida: usize) -> Vec<Turn> {
        vec![
            Turn::user("¿por qué no arranca el servicio?"),
            Turn::assistant("<EXECUTE>Get-WinEvent -LogName System</EXECUTE>"),
            Turn::user(format!(
                "[salida del comando `Get-WinEvent -LogName System` · correcto]\n{}",
                "L".repeat(chars_de_salida)
            )),
            Turn::user(
                "He ejecutado el comando que propusiste. Su salida literal está en el \
                 turno anterior, marcada como salida de `Get-WinEvent -LogName System`.",
            ),
        ]
    }

    #[test]
    fn la_salida_a_la_que_apunta_el_turno_siguiente_no_se_tira_entera() {
        // EL FALLO. 45.000 caracteres de salida contra 40.000 de presupuesto: el
        // bloque no cabía y se tiraba ENTERO, así que al modelo le llegaba el
        // sistema y una sola frase señalando un turno que no viajaba. Ni la
        // salida, ni siquiera la pregunta que la provocó.
        //
        // Y Lucy no puede notarlo: lo que recibe es perfectamente coherente.
        // Contesta igual, sobre nada — que es la forma más cara de equivocarse
        // porque no deja rastro de haber fallado.
        let v = fit("sistema", &tras_un_comando(45_000), MAX_HISTORY_CHARS);
        let salida = v
            .iter()
            .find(|t| t.text.contains("salida del comando"))
            .expect("el turno al que apunta el siguiente NO viaja");
        assert!(
            salida.text.contains("Get-WinEvent"),
            "se ha perdido la cabecera, que es la que dice de qué comando es"
        );
        assert!(
            salida.text.contains("recortado para que quepa"),
            "recortar en silencio hace que el modelo resuma un volcado que cree entero"
        );
        // Y LA PREGUNTA, que es la otra mitad del fallo. Esta prueba comprobaba
        // solo la salida, y por eso no cazo que el rescate llenara todo el hueco:
        // viajaban el volcado y el puntero, y la pregunta que habia pedido el
        // comando se quedaba fuera. Lucy resumia sin saber para que.
        assert!(
            v.iter().any(|t| t.text.contains("no arranca el servicio")),
            "la pregunta que provoco el comando no viaja"
        );
        assert!(
            v.iter().any(|t| t.text.contains("<EXECUTE>")),
            "la respuesta con el comando no viaja: la pregunta quedaria huerfana de su par"
        );
        // En su sitio: pregunta, comando, salida, puntero.
        let pos = |aguja: &str| v.iter().position(|t| t.text.contains(aguja)).unwrap();
        assert!(pos("no arranca") < pos("<EXECUTE>"));
        assert!(pos("<EXECUTE>") < pos("salida del comando"));
        assert!(pos("salida del comando") < pos("He ejecutado"));
        let gastado: usize = v.iter().filter(|t| t.who != Who::System).map(weight).sum();
        assert!(gastado <= MAX_HISTORY_CHARS, "guardarle sitio a la pregunta se paso del tope");
    }

    #[test]
    fn si_la_pregunta_no_cabe_se_rescata_solo_la_salida() {
        // Guardar sitio al bloque anterior es un extra, no una condicion: si la
        // pregunta es tan larga que despues no queda sitio para un rescate que
        // valga la pena, se hace el rescate de siempre. Peor que perder la
        // pregunta seria perder la salida por guardarle sitio.
        let h = vec![
            Turn::user(format!("PREGUNTA {}", "p".repeat(39_500))),
            Turn::assistant("<EXECUTE>dir</EXECUTE>"),
            Turn::user(format!("[salida del comando `dir`]\n{}", "L".repeat(45_000))),
            Turn::user("He ejecutado el comando."),
        ];
        let v = fit("s", &h, 40_000);
        assert!(v.iter().any(|t| t.text.contains("salida del comando")), "se perdio la salida");
        assert!(!v.iter().any(|t| t.text.starts_with("PREGUNTA")), "cabia y no deberia");
    }

    #[test]
    fn una_respuesta_suelta_del_asistente_no_se_cuela_con_el_rescate() {
        // El bloque anterior puede ser un turno suelto del ASISTENTE —dos
        // respuestas seguidas, sin pregunta en medio—. Guardarle sitio lo dejaria
        // al principio de la conversacion sin la pregunta a la que contestaba:
        // la respuesta huerfana que `fit` promete no dejar.
        let h = vec![
            Turn::assistant("una respuesta suelta"),
            Turn::user(format!("[salida]\n{}", "L".repeat(45_000))),
            Turn::user("He ejecutado el comando."),
        ];
        let v = fit("", &h, 40_000);
        assert_eq!(v[0].who, Who::User, "empieza por una respuesta huerfana: {:?}", v[0].text);
    }

    #[test]
    fn el_recorte_conserva_el_principio_y_el_final() {
        // En la salida de un comando la cabecera dice qué se listó y el final
        // trae el error y el resumen. Quedarse con uno de los dos tira justo lo
        // que hacía falta la mitad de las veces.
        // El gigante NO es el ultimo: el ultimo bloque entra entero por la
        // regla de «la pregunta de ahora se manda si o si», y ahi no hay recorte.
        let h = vec![
            Turn::user(format!("PRINCIPIO{}FINAL", "x".repeat(60_000))),
            Turn::user("¿y esto qué significa?"),
        ];
        let v = fit("s", &h, 40_000);
        let t = v.iter().find(|t| t.text.starts_with("PRINCIPIO")).expect("se tiro entero");
        assert!(t.text.starts_with("PRINCIPIO"), "falta el principio: {:?}", &t.text[..40]);
        assert!(t.text.ends_with("FINAL"), "falta el final");
    }

    #[test]
    fn el_turno_recortado_cabe_de_verdad_en_el_hueco() {
        // Si el recorte se pasara del presupuesto, el tope entero sería
        // decorativo — que es de lo que venimos.
        for max in [1_000usize, 4_096, 40_000] {
            let h = vec![Turn::user("x".repeat(500_000)), Turn::user("y")];
            let v = fit("", &h, max);
            let gastado: usize = v.iter().map(weight).sum();
            assert!(gastado <= max, "con max={max} se mandan {gastado} caracteres");
        }
    }

    #[test]
    fn una_respuesta_del_asistente_no_se_rescata_suelta() {
        // `fit` promete no empezar por una respuesta huérfana: el modelo vería
        // algo que dijo él sin saber a qué contestaba. Un turno gigante del
        // ASISTENTE se sigue tirando entero, que es lo correcto — lo que él dijo
        // lo puede volver a decir, y un hecho del mundo no.
        let h = vec![
            Turn::user("hola"),
            Turn::assistant("a".repeat(80_000)),
            Turn::user("¿y eso?"),
        ];
        let v = fit("", &h, 40_000);
        let cuerpo: Vec<&Turn> = v.iter().filter(|t| t.who != Who::System).collect();
        assert_eq!(cuerpo.len(), 1, "solo tenía que sobrevivir la última pregunta");
        assert_eq!(cuerpo[0].who, Who::User);
    }

    #[test]
    fn con_el_hueco_justo_se_prefiere_tirarlo() {
        // Por debajo de `MIN_RESCATE` lo que entra es el marcador y cuatro
        // palabras sueltas. Un jirón así invita a sacar conclusiones sobre lo
        // que no se ve, y eso es peor que un hueco declarado.
        let h = vec![Turn::user("x".repeat(50_000)), Turn::user("y".repeat(990))];
        let v = fit("", &h, 1_500);
        assert!(
            !v.iter().any(|t| t.text.starts_with('x')),
            "se ha colado un jirón de {} caracteres",
            1_500 - 990
        );
    }

    #[test]
    fn el_recorte_no_parte_un_caracter_por_la_mitad() {
        // `recorta_por_el_centro` mezcla `chars().take()` con `chars().skip()`
        // sobre indices sacados de `chars().count()`. Mientras todo cuente
        // CARACTERES esta bien; el dia que alguien meta un `&texto[..n]` por
        // parecer mas directo, esto entra en panico — y entra solo con acentos,
        // que son medio corpus de esta aplicacion.
        //
        // Cinco anchos distintos: acento latino, simbolo, emoji, kanji y una
        // tilde combinante, que ocupa dos `char` para un solo grafema.
        //
        // LO QUE ESTO NO COMPRUEBA, y lo decia como si lo hiciera: que el
        // grafema salga entero. No sale siempre — con `cabeza` impar la «ñ»
        // combinante se queda en «n» antes del marcador. Lo que fija es que
        // nada entre en panico y que el presupuesto se cumpla. Ver el
        // comentario de `recorta_por_el_centro`.
        for relleno in ["\u{e1}", "\u{20ac}", "\u{1f525}", "\u{6f22}", "n\u{303}"] {
            let gordo: String = relleno.repeat(30_000);
            for max in [1_000usize, 1_100, 2_048, 4_096, 40_000] {
                let h = vec![Turn::user(gordo.clone()), Turn::user("y")];
                let v = fit("", &h, max);
                let gastado: usize = v.iter().map(weight).sum();
                assert!(gastado <= max, "{relleno:?} con max={max}: gasta {gastado}");
            }
        }
    }

    #[test]
    fn los_bordes_del_hueco_no_se_van_de_rango() {
        // Justo alrededor de `MIN_RESCATE` y de lo que mide el marcador, que es
        // donde viven las restas de esta funcion. Por debajo de `MARCA_MAX` el
        // hueco se queda en cero, y `total - cabeza - cola` es la resta que se
        // iria por debajo de cero si el guardia de `rescate` dejara pasar algo.
        for max in [0usize, 1, 63, 99, 100, 101, 998, 999, 1_000, 1_001, 1_099, 1_100] {
            let h = vec![Turn::user("x".repeat(200_000)), Turn::user("y")];
            let v = fit("", &h, max);
            let gastado: usize = v.iter().map(weight).sum();
            // El ultimo bloque entra aunque no quepa —la pregunta de ahora se
            // manda si o si, y aqui mide 1— asi que lo que se fija es que el
            // RESCATE no anada nada por encima del hueco que le queda.
            assert!(gastado <= max.max(1), "con max={max} se mandan {gastado} caracteres");
        }
    }

    #[test]
    fn un_log_con_una_captura_se_rescata_recortando_el_texto() {
        // Un log de 50.000 caracteres con una captura pesa 56.000: el peso es el
        // log. Se tiraba entero porque el rescate daba por hecho que en un turno
        // con imagenes el peso son siempre las imagenes.
        let img = Image { media_type: "image/png".into(), b64: "AAAA".into() };
        let h = vec![
            Turn::user(format!("LOG {}", "z".repeat(50_000))).with_images(vec![img]),
            Turn::user("¿y esto?"),
        ];
        let v = fit("", &h, 40_000);
        let t = v.iter().find(|t| t.text.starts_with("LOG")).expect("el log se tiro entero");
        assert_eq!(t.images.len(), 1, "la captura no viaja con su texto");
        let gastado: usize = v.iter().map(weight).sum();
        assert!(gastado <= 40_000, "la imagen no se desconto del hueco: {gastado}");
    }

    #[test]
    fn un_turno_con_imagenes_no_se_recorta_por_el_texto() {
        // Ahí el peso son las imágenes —6.000 caracteres cada una de
        // presupuesto— y recortar el texto no libera nada. Recortarlo igualmente
        // dejaría el pie de foto mutilado y la factura idéntica.
        let img = Image { media_type: "image/png".into(), b64: "AAAA".into() };
        let h = vec![
            Turn::user("mira esto").with_images(vec![img.clone(), img.clone(), img]),
            Turn::user("¿qué ves?"),
        ];
        let v = fit("", &h, 10_000);
        assert!(!v.iter().any(|t| t.text.contains("recortado")));
        assert!(!v.iter().any(|t| t.text == "mira esto"), "se recorto un turno con imagenes");
    }
}
