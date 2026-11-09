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

/// Quién ESCRIBIÓ un turno, que no es lo mismo que en qué papel viaja.
///
/// ── TRES AUTORES DISTINTOS VIAJABAN COMO «USUARIO» ──────────────────────────
///
/// `Who` es el papel en el cable, y ahí solo hay tres. Pero como usuario viajan
/// tres cosas que no se parecen en nada: lo que TECLEÓ el operador, la salida de
/// un comando, y lo que escribe el arnés por su cuenta —«He ejecutado el
/// comando…», los resultados de las herramientas—. Para `fit` eran lo mismo, así
/// que en una cadena automática la orden del operador era un turno de usuario
/// más entre veinte, y el más viejo: el primero en caerse. Medido: con salidas de
/// 6.000 caracteres, la orden desaparecía en la vuelta 8, y el presupuesto de
/// fábrica del automático son 24 pasos.
///
/// Con el autor anotado, `fit` sabe qué no puede soltar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    /// Lo que tecleó el operador. Es lo único que `fit` ancla.
    Operador,
    /// Lo que escribe el arnés en nombre de nadie. Viaja como usuario.
    Arnes,
    /// La salida de un comando o de una herramienta. Viaja como usuario.
    Salida,
    /// Lo que dijo el modelo.
    Lucy,
    /// Las instrucciones.
    Sistema,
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
    /// Quién lo escribió. Ver `Origen`.
    pub origen: Origen,
}

impl Turn {
    /// Un turno de usuario que NO es una orden: lo escribe el arnés.
    ///
    /// ES EL VALOR PRUDENTE, y por eso es el de `user`. Un llamante que olvide
    /// decir quién escribió su turno se queda sin ancla —que es como funcionaba
    /// todo antes de `Origen`—, en vez de anclar texto del arnés como si lo
    /// hubiera tecleado el operador. Lo que sí es una orden se dice con `orden`.
    pub fn user(text: impl Into<String>) -> Self {
        Self { who: Who::User, text: text.into(), images: Vec::new(), origen: Origen::Arnes }
    }
    /// Lo que tecleó el operador.
    pub fn orden(text: impl Into<String>) -> Self {
        Self { who: Who::User, text: text.into(), images: Vec::new(), origen: Origen::Operador }
    }
    /// La salida de un comando o de una herramienta.
    pub fn salida(text: impl Into<String>) -> Self {
        Self { who: Who::User, text: text.into(), images: Vec::new(), origen: Origen::Salida }
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self { who: Who::Assistant, text: text.into(), images: Vec::new(), origen: Origen::Lucy }
    }
    pub fn system(text: impl Into<String>) -> Self {
        Self { who: Who::System, text: text.into(), images: Vec::new(), origen: Origen::Sistema }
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

/// Lo que se supone de un modelo cuya ventana no se sabe, en tokens.
///
/// PEQUEÑA A PROPÓSITO. Suponer de menos recorta historia; suponer de más da un
/// error en la nube y, en Ollama, un recorte que Lucy no controla.
pub const VENTANA_DESCONOCIDA: u32 = 32_768;

/// Caracteres por token A LA BAJA, en milésimas, para pasar una ventana a
/// caracteres: 1,25.
///
/// Medido contra tres tokenizadores sobre lo más denso que pega un SysAdmin
/// —`Get-FileHash`, `netstat`—: 1,50 caracteres por token. Se cuenta con 1,25
/// para que el redondeo caiga del lado de caber. En prosa —4 por token— es
/// pedir de menos, y eso cuesta historia y no errores.
const CPT_PRUDENTE: usize = 1_250;

/// Por debajo de esto no se cree una medida: medio carácter por token es más
/// denso que cualquier texto, y un recuento así es un recuento equivocado.
const CPT_MINIMO: usize = 500;

/// Con menos tokens que esto, una petición no enseña la densidad del texto: el
/// formato de cada protocolo —roles, separadores— pesa tanto como lo escrito.
const MUESTRA_MINIMA: u32 = 1_000;

/// Lo más denso que se ha visto de cada modelo en este proceso, en milésimas de
/// carácter por token.
static DENSIDAD: std::sync::Mutex<Option<std::collections::HashMap<String, usize>>> =
    std::sync::Mutex::new(None);

/// Apunta lo que midió una petición: los `chars` de texto que se mandaron y los
/// `tokens` de entrada que el proveedor dice haber contado.
///
/// ── SOLO PUEDE BAJAR ────────────────────────────────────────────────────────
///
/// 1,25 está por debajo de todo lo medido en español, en inglés y en volcados de
/// PowerShell. Lo que no cubre es el texto más denso todavía —chino o japonés,
/// un bloque de base64, emojis—, que baja de un carácter por token. Una petición
/// que lo demuestra baja la cuenta de ESE modelo; una que sale más holgada no la
/// sube. Un recuento equivocado hacia abajo cuesta historia; hacia arriba, un
/// 400 en la nube o, en Ollama, un recorte que no avisa.
///
/// ── Y LO QUE APRENDE UNA TAREA VALE PARA EL CHAT ────────────────────────────
///
/// Es el mismo modelo y el mismo tokenizador: lo que se midió leyendo un fichero
/// denso también le pasará al chat el día que le peguen ese material. Lo que el
/// chat pierde entretanto es historia, y puede ser mucha: con una ventana de
/// 16.384 y un sistema de 8.610 caracteres, pasar de 1,25 a 0,95 la baja de
/// 5.726 a unos 2.300. Se acepta a propósito —lo señaló una revisión de este
/// trabajo—: quedarse corto se ve, porque `fit` lo dice con su marca de
/// omisión, y pasarse en Ollama no se ve.
pub fn anota_densidad(modelo: &str, chars: usize, tokens: u32) {
    if tokens < MUESTRA_MINIMA {
        return;
    }
    let cpt = (chars * 1_000 / tokens as usize).max(CPT_MINIMO);
    let base = modelo.split_once("::").map_or(modelo, |(b, _)| b);
    let mut g = DENSIDAD.lock().unwrap_or_else(|e| e.into_inner());
    let visto = g.get_or_insert_with(std::collections::HashMap::new).entry(base.to_string()).or_insert(cpt);
    *visto = (*visto).min(cpt);
}

/// Los caracteres por token con que se cuenta para `modelo`, en milésimas: 1,25,
/// o lo más denso que se le haya visto con un 10 % de margen, si es menos.
pub fn densidad(modelo: &str) -> usize {
    let base = modelo.split_once("::").map_or(modelo, |(b, _)| b);
    let visto = DENSIDAD.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(base).copied());
    visto.map_or(CPT_PRUDENTE, |v| (v * 9 / 10).clamp(CPT_MINIMO, CPT_PRUDENTE))
}

/// Lo que se le deja al modelo para contestar: 4.096 tokens, o una cuarta parte
/// de la ventana si es más pequeña.
///
/// DECÍA «que es lo que pide Lucy a Anthropic», y desde el 8-nov-2026 ya no lo
/// es: a Anthropic se le pide el techo de su ficha —`models::techo_de_salida`,
/// hasta 128.000— porque el pensamiento cuenta contra él. No hace falta que esto
/// lo siga: la cifra solo pesa en ventanas pequeñas, que son de otras casas, y en
/// las de Anthropic —200.000 o un millón— manda el tope de bolsillo, muy por
/// debajo de ventana menos techo.
fn reserva_de_salida(ventana: usize) -> usize {
    (ventana / 4).min(4_096)
}

/// Cuántos caracteres de TEXTO caben en la ventana, sistema incluido.
///
/// Con un 5 % de margen por lo que la cuenta no ve: los roles, el formato de
/// cada protocolo, las imágenes de otros turnos.
fn caben(ventana: Option<u32>, cpt: usize) -> usize {
    let v = ventana.unwrap_or(VENTANA_DESCONOCIDA) as usize;
    v.saturating_sub(reserva_de_salida(v) + v / 20) * cpt / 1_000
}

/// El presupuesto de HISTORIA para un modelo, en caracteres.
///
/// Lo que cabe en su ventana después del sistema, y nunca más que el tope de
/// bolsillo: esto ajusta la historia a los modelos pequeños y NO sube el gasto
/// de los grandes. Con una ventana de un millón sale el mismo
/// `MAX_HISTORY_CHARS` de siempre.
///
/// Cero si ni el sistema cabe. Eso no lo arregla recortar historia.
pub fn presupuesto(ventana: Option<u32>, chars_sistema: usize) -> usize {
    limite_del_ultimo(ventana, chars_sistema).min(MAX_HISTORY_CHARS)
}

/// Lo que cabe en la ventana después del sistema, SIN el tope de bolsillo.
pub fn limite_del_ultimo(ventana: Option<u32>, chars_sistema: usize) -> usize {
    caben(ventana, CPT_PRUDENTE).saturating_sub(chars_sistema)
}

/// Cuánto se le puede mandar a un modelo, en caracteres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Medidas {
    /// El presupuesto de la historia, para `fit`.
    pub historia: usize,
    /// Lo más que puede medir el texto del último turno.
    pub ultimo: usize,
}

impl Medidas {
    /// Las de un modelo con esta ventana y un sistema de este tamaño.
    ///
    /// ── EL ÚLTIMO NO ENTRA EN EL PRESUPUESTO ────────────────────────────────
    ///
    /// `fit` manda el último turno entero aunque no quepa —es la pregunta de
    /// ahora—, y cuando no cabe le añade las órdenes ancladas, hasta la mitad
    /// del presupuesto. Así que el último se recorta ANTES a lo que queda de la
    /// ventana menos esas órdenes; recortarlo a la ventana entera dejaba pasar
    /// las órdenes por encima.
    pub fn para(ventana: Option<u32>, chars_sistema: usize) -> Medidas {
        Medidas::con_densidad(ventana, chars_sistema, CPT_PRUDENTE)
    }

    /// Las de `modelo`, contando con lo más denso que se le haya visto. Es la
    /// que usa quien manda de verdad; `para` es la de la cuenta prudente.
    pub fn para_modelo(modelo: &str, ventana: Option<u32>, chars_sistema: usize) -> Medidas {
        Medidas::con_densidad(ventana, chars_sistema, densidad(modelo))
    }

    /// Las de una TAREA —un sub-agente—, sin el tope de bolsillo.
    ///
    /// ── POR QUÉ UNA TAREA NO LLEVA TOPE ─────────────────────────────────────
    ///
    /// `MAX_HISTORY_CHARS` es una política de coste de la CONVERSACIÓN: su
    /// historia viaja entera en cada turno de algo que puede durar horas, así
    /// que se paga cien veces. Una tarea son como mucho cuatro peticiones, y su
    /// historia son las lecturas que ella misma pidió y ya pagó. Recortarlas por
    /// bolsillo le quita una lectura hecha —sin marca, porque lo que queda ya no
    /// deja sitio para ponerla— y lo que vuelve a la conversación principal es
    /// una conclusión sacada de la mitad de lo que leyó, con cara de hecho
    /// medido. Lo encontró una revisión adversarial de este mismo trabajo:
    /// pasarlas por el ajuste del chat les puso el tope de 40.000 a modelos de
    /// un millón de ventana, que es donde más sitio había.
    pub fn para_tarea(modelo: &str, ventana: Option<u32>, chars_sistema: usize) -> Medidas {
        Medidas::reparte(caben(ventana, densidad(modelo)).saturating_sub(chars_sistema), usize::MAX)
    }

    fn con_densidad(ventana: Option<u32>, chars_sistema: usize, cpt: usize) -> Medidas {
        Medidas::reparte(caben(ventana, cpt).saturating_sub(chars_sistema), MAX_HISTORY_CHARS)
    }

    fn reparte(cabe: usize, tope: usize) -> Medidas {
        let historia = cabe.min(tope);
        let anclas = (historia / 2).min(ORDENES_ANCLADAS * TOPE_ORDEN);
        Medidas {
            historia,
            ultimo: cabe.saturating_sub(anclas).max(crate::salidas::LIMITE_MINIMO),
        }
    }

    /// La mitad de cada cosa, para el reintento cuando el proveedor dice que
    /// no cabía: si se equivocó la ventana, se equivocó en las dos.
    pub fn a_la_mitad(self) -> Medidas {
        Medidas {
            historia: self.historia / 2,
            ultimo: (self.ultimo / 2).max(crate::salidas::LIMITE_MINIMO),
        }
    }
}

/// Lo que se mandó y lo que se quedó fuera, para que se pueda decir.
///
/// ── POR QUÉ HACE FALTA CONTARLO ─────────────────────────────────────────────
///
/// `fit` recorta y sigue, y hasta aquí nadie sabía cuánto. El modelo se enteraba
/// a medias —la marca de omisión le dice que falta algo— y el operador no se
/// enteraba en absoluto: una conversación larga empieza a perder turnos sin que
/// cambie nada en la pantalla. Y es justo el momento en el que hay que abrir otra
/// pestaña o resumir, que es una decisión del operador y no de Lucy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recorte {
    /// Caracteres que viajan, sistema incluido.
    pub chars: usize,
    /// La ventana del modelo, si se sabe.
    pub ventana: Option<u32>,
    /// Cuántos turnos de la conversación no viajaron.
    pub omitidos: usize,
    /// Si al último turno se le quitó texto para que cupiera.
    pub ultimo_recortado: bool,
}

impl Recorte {
    /// Qué parte de la ventana se está usando, en tanto por ciento. `None` si no
    /// se sabe cuál es la ventana.
    ///
    /// Se cuenta a 1,25 caracteres por token —lo mismo con que se decide el
    /// presupuesto, ver `CPT_PRUDENTE`—, así que es un techo: la cifra que se
    /// enseña nunca es menor que la de verdad. Prometer menos y pasarse sería
    /// peor que al revés.
    pub fn porcentaje(self) -> Option<u8> {
        let v = self.ventana? as usize;
        if v == 0 {
            return None;
        }
        let tokens = self.chars * CPT_DEN_PARA_TOKENS / CPT_NUM_PARA_TOKENS;
        Some(((tokens * 100 / v).min(100)) as u8)
    }
}

/// Los mismos 1,25 caracteres por token de `CPT_PRUDENTE`, al revés: de
/// caracteres a tokens. Aparte y con nombre para que no haya un 4/5 suelto.
const CPT_NUM_PARA_TOKENS: usize = 5;
const CPT_DEN_PARA_TOKENS: usize = 4;

/// La conversación lista para un modelo: el último turno recortado si no cabe
/// —con el texto completo en disco y un `readlines` para pedir el resto—, y la
/// historia ajustada con `fit`.
pub fn prepara(sistema: &str, conv: &[Turn], m: Medidas) -> Vec<Turn> {
    prepara_en(crate::salidas::carpeta().as_deref(), sistema, conv, m)
}

/// Igual, y además cuenta lo que se quedó fuera. Ver `Recorte`.
pub fn prepara_con_informe(
    sistema: &str,
    conv: &[Turn],
    m: Medidas,
    ventana: Option<u32>,
) -> (Vec<Turn>, Recorte) {
    informe_en(crate::salidas::carpeta().as_deref(), sistema, conv, m, ventana)
}

/// Igual, guardando en `dir`, o sin guardar si es `None`.
pub fn prepara_en(dir: Option<&std::path::Path>, sistema: &str, conv: &[Turn], m: Medidas) -> Vec<Turn> {
    informe_en(dir, sistema, conv, m, None).0
}

/// El cuerpo de las dos, con el informe.
fn informe_en(
    dir: Option<&std::path::Path>,
    sistema: &str,
    conv: &[Turn],
    m: Medidas,
    ventana: Option<u32>,
) -> (Vec<Turn>, Recorte) {
    let mut conv = conv.to_vec();
    let mut ultimo_recortado = false;
    if let Some(u) = conv.last_mut() {
        // Las imágenes del último también ocupan, y no se recortan.
        let cabe = m.ultimo.saturating_sub(u.images.len() * IMAGE_COST_CHARS).max(crate::salidas::LIMITE_MINIMO);
        if u.text.chars().count() > cabe {
            u.text = crate::salidas::recorta_a_en(dir, "ultimo-turno", &u.text, cabe).texto;
            ultimo_recortado = true;
        }
    }
    let (v, omitidos) = fit_con_informe(sistema, &conv, m.historia);
    let chars: usize = v.iter().map(weight).sum();
    (v, Recorte { chars, ventana, omitidos, ultimo_recortado })
}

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

/// Cuántas órdenes del operador se anclan.
///
/// TRES Y NO UNA. La última orden suele ser «sí», «en el otro servidor» o «¿y
/// eso por qué?», que sin la anterior no tienen sujeto. Tres cubren la orden, su
/// aclaración y la confirmación, que es la forma normal de una conversación que
/// acaba en una cadena.
const ORDENES_ANCLADAS: usize = 3;

/// Tope de cada orden anclada. Una orden de más es casi siempre algo pegado, y
/// anclar un log entero se comería el sitio de lo que el log provocó.
const TOPE_ORDEN: usize = 4_000;

/// Lo que se le guarda a la marca de omisión. Es un techo: la marca real mide
/// menos, y si no cabe no se pone.
const MARCA_OMISION_MAX: usize = 180;

/// Cómo empieza la marca de omisión, para poder reconocerla.
pub const MARCA_OMISION: &str = "[Para caber, se omitieron";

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

/// Recorta la conversación para que quepa, conservando lo ÚLTIMO y la ORDEN.
///
/// Por el final y no por el principio: en una conversación, lo que se acaba de
/// decir es lo que da sentido a la pregunta actual. Y siempre en pares
/// completos — cortar entre una pregunta y su respuesta deja al modelo con una
/// respuesta huérfana, que es peor que no darle nada.
///
/// El mensaje de sistema NUNCA se recorta: es quién es Lucy y en qué equipo
/// está, y sin él vuelve a ser un modelo genérico.
///
/// ── LO QUE NO SE SUELTA ─────────────────────────────────────────────────────
///
/// - **El último turno**, entero aunque no quepa: es la pregunta de ahora.
/// - **Las tres últimas órdenes del operador** (`Origen::Operador`), con un tope
///   de `TOPE_ORDEN` cada una; si entre las tres pasan de la mitad del
///   presupuesto, solo la última. Es lo que el automático está intentando
///   cumplir, y sin ella una cadena larga acaba resumiendo salidas sin saber
///   para qué se pidieron.
/// - **Nunca empieza por el asistente**: una respuesta sin la pregunta a la que
///   contestaba. Pasaba tras una ronda de herramientas, que deja dos turnos
///   seguidos de Lucy, y la regla de pares no los unía.
///
/// Y cuando se omite algo, UNA marca lo dice —cuántos turnos, cuántos
/// caracteres— en el sitio del hueco. Sin ella, Lucy cree tener la conversación
/// entera y contesta sobre lo que no ve.
///
/// SI CABE, SALE IDÉNTICA Y SIN MARCA. Es lo que protege el prefijo que usa la
/// caché: una historia que cabe no puede cambiar ni un byte entre vueltas.
pub fn fit(system: &str, history: &[Turn], max_chars: usize) -> Vec<Turn> {
    fit_con_informe(system, history, max_chars).0
}

/// Igual, y además cuántos turnos de la conversación se quedaron fuera.
///
/// La cuenta sale de donde ya estaba —`fit` lista los omitidos para poner la
/// marca— y se devuelve porque el que manda tiene que poder decirlo: el modelo lo
/// lee en la marca, pero el operador no tenía forma de enterarse de que su
/// conversación ha empezado a perder turnos. Ver `Recorte`.
pub fn fit_con_informe(system: &str, history: &[Turn], max_chars: usize) -> (Vec<Turn>, usize) {
    let mut v = Vec::with_capacity(history.len() + 2);
    if !system.is_empty() {
        v.push(Turn::system(system));
    }
    let total: usize = history.iter().map(weight).sum();
    if total <= max_chars {
        v.extend(history.iter().cloned());
        return (v, 0);
    }

    // Las órdenes se reservan ANTES de llenar la cola: si no, la cola se comería
    // su sitio y habría que echar turnos recientes para meterlas.
    let anclas = anclas(history, max_chars);
    let reserva: usize = anclas.iter().map(|(_, t)| weight(t)).sum();
    let para_marca = MARCA_OMISION_MAX.min(max_chars / 8);
    let mut kept = cola(history, max_chars.saturating_sub(reserva).saturating_sub(para_marca));
    for (i, t) in anclas {
        // `or_insert`: si la orden ya viaja entera en la cola, no se duplica.
        kept.entry(i).or_insert(t);
    }
    while kept.len() > 1 && matches!(kept.first_key_value(), Some((_, t)) if t.who == Who::Assistant) {
        kept.pop_first();
    }

    let omitidos: Vec<usize> = (0..history.len()).filter(|k| !kept.contains_key(k)).collect();
    let cuantos_omitidos = omitidos.len();
    let usado: usize = kept.values().map(weight).sum();
    let marca = marca_de_omision(history, &omitidos).filter(|m| usado + weight(m) <= max_chars);
    // En el HUECO, que es donde falta algo: justo antes del primer turno que
    // viene después de lo último omitido.
    let despues_de = omitidos.last().copied();
    let mut puesta = false;
    for (k, t) in kept {
        if let (Some(u), Some(m), false) = (despues_de, &marca, puesta) {
            if k > u {
                v.push(m.clone());
                puesta = true;
            }
        }
        v.push(t);
    }
    (v, cuantos_omitidos)
}

/// Las órdenes que no se sueltan, ya recortadas a su tope, con su índice.
///
/// La última del historial no está: si es una orden, va entera por la regla del
/// último turno.
fn anclas(history: &[Turn], max_chars: usize) -> Vec<(usize, Turn)> {
    let ultimo = history.len().saturating_sub(1);
    let mut idx: Vec<usize> = history
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, t)| t.origen == Origen::Operador)
        .map(|(i, _)| i)
        .take(ORDENES_ANCLADAS)
        .filter(|i| *i != ultimo)
        .collect();
    idx.reverse();
    let mut v: Vec<(usize, Turn)> = idx
        .into_iter()
        .map(|i| {
            let t = &history[i];
            (i, Turn { text: recorta_por_el_centro(&t.text, TOPE_ORDEN), ..t.clone() })
        })
        .collect();
    let mitad = max_chars / 2;
    if v.iter().map(|(_, t)| weight(t)).sum::<usize>() > mitad {
        // Solo la más reciente, y RECORTADA a la mitad si ni ella cabe: anclarla
        // entera es echar de la cola lo que la orden provocó, pero soltarla
        // dejaba al modelo sin saber qué se le había pedido. Le pasaba a una
        // tarea con una ventana de 8.192 y una instrucción de 3.000 caracteres:
        // el sub-agente perdía su encargo en la vuelta 1. Un jirón con el
        // principio y el final dice mucho más que nada; por debajo de
        // `MIN_RESCATE` no queda sitio para un jirón que se entienda.
        v = v
            .pop()
            .map(|(i, t)| (i, Turn { text: recorta_por_el_centro(&t.text, mitad), ..t }))
            .filter(|(_, t)| mitad >= MIN_RESCATE && weight(t) <= mitad)
            .into_iter()
            .collect();
    }
    v
}

/// La cola: de atrás hacia delante, por bloques, hasta que no quepa. Con el
/// rescate del turno grande de la frontera. Devuelve los turnos por índice.
fn cola(history: &[Turn], max_chars: usize) -> std::collections::BTreeMap<usize, Turn> {
    let mut out = std::collections::BTreeMap::new();
    let mut used = 0usize;
    let mut i = history.len();
    while i > 0 {
        let start = inicio_del_bloque(history, i);
        let bloque: usize = history[start..i].iter().map(weight).sum();
        if used + bloque > max_chars && !out.is_empty() {
            // ── UN TURNO QUE NO CABE SE RECORTA; TIRARLO ENTERO MIENTE ──────
            //
            // Cuando un comando devuelve un volcado grande, el shell lo mete en
            // la conversación y manda detrás un turno que dice «su salida literal
            // está en el turno anterior». Con 45 000 caracteres de salida y
            // 40 000 de presupuesto, el bloque no cabía y se tiraba ENTERO: al
            // modelo le llegaba una sola frase señalando un turno que no viajaba.
            // Recortado por el centro, viaja con un marcador de cuánto falta.
            //
            // `saturating_sub` y no una resta: `used` PUEDE pasarse del tope. El
            // primer bloque entra siempre aunque no quepa —la pregunta de ahora
            // se manda sí o sí—, y la resta se iba por debajo de cero.
            let hueco = max_chars.saturating_sub(used);
            // ── Y EL BLOQUE QUE LO PROVOCÓ, SI CABE ──────────────────────────
            //
            // El rescate llenaba TODO el hueco y cortaba, así que la pregunta y
            // la respuesta con el `<EXECUTE>` se quedaban fuera. Se les guarda
            // sitio si es un par que empieza por el usuario y queda sitio para un
            // rescate que valga la pena.
            let previo = (start > 0).then(|| (inicio_del_bloque(history, start), start));
            let reserva = match previo {
                Some((a, b)) if history[a].who == Who::User => {
                    let peso: usize = history[a..b].iter().map(weight).sum();
                    if hueco >= peso + MIN_RESCATE { peso } else { 0 }
                }
                _ => 0,
            };
            if let Some(t) = rescate(&history[start..i], hueco - reserva) {
                out.insert(start, t);
                if let (Some((a, b)), true) = (previo, reserva > 0) {
                    for (k, t) in history.iter().enumerate().take(b).skip(a) {
                        out.insert(k, t.clone());
                    }
                }
            }
            break;
        }
        for (k, t) in history.iter().enumerate().take(i).skip(start) {
            out.insert(k, t.clone());
        }
        used += bloque;
        i = start;
    }
    out
}

/// La marca de lo omitido, o nada si no se omitió nada.
///
/// DICE SI SE PERDIÓ UNA ORDEN. «Las órdenes del operador se conservan» solo se
/// escribe si es verdad; si alguna cayó —la cuarta más antigua, o las anclas
/// por no caber—, se cuenta cuántas, en vez de tranquilizar al modelo con algo
/// falso.
fn marca_de_omision(history: &[Turn], omitidos: &[usize]) -> Option<Turn> {
    if omitidos.is_empty() {
        return None;
    }
    let chars: usize = omitidos.iter().map(|&k| weight(&history[k])).sum();
    let ordenes = omitidos.iter().filter(|&&k| history[k].origen == Origen::Operador).count();
    let sobre_ordenes = if ordenes == 0 {
        "Las órdenes del operador se conservan.".to_string()
    } else {
        format!("Entre ellos hay {ordenes} órdenes antiguas del operador.")
    };
    Some(Turn::user(format!(
        "{MARCA_OMISION} {} turnos anteriores ({chars} caracteres). {sobre_ordenes}]",
        omitidos.len()
    )))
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
        // Sin contar la marca de omisión, que desde la fase 2 dice que se tiró
        // algo: es justo lo que tiene que pasar aquí.
        let cuerpo: Vec<&Turn> = v
            .iter()
            .filter(|t| t.who != Who::System && !t.text.starts_with(MARCA_OMISION))
            .collect();
        assert_eq!(cuerpo.len(), 1, "solo tenía que sobrevivir la última pregunta");
        assert_eq!(cuerpo[0].text, "¿y eso?");
        assert!(v.iter().any(|t| t.text.starts_with(MARCA_OMISION)), "se tiro algo y no se dice");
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

#[cfg(test)]
mod la_orden_no_se_pierde {
    use super::*;

    /// Una cadena automática con la forma que tiene de verdad: la orden, y por
    /// cada vuelta la respuesta con el comando, la salida y el turno del arnés.
    fn cadena(orden: Turn, vueltas: usize, salida: usize) -> Vec<Turn> {
        let mut h = vec![orden];
        for k in 0..vueltas {
            h.push(Turn::assistant(format!("<EXECUTE>Get-Service paso{k}</EXECUTE>")));
            h.push(Turn::salida(format!("[salida `paso{k}`]\n{}", "s".repeat(salida))));
            h.push(Turn::user("He ejecutado el comando que propusiste."));
        }
        h
    }

    fn lleva(v: &[Turn], aguja: &str) -> bool {
        v.iter().any(|t| t.text.contains(aguja))
    }

    #[test]
    fn la_orden_sobrevive_a_una_cadena_larga() {
        // EL FALLO. Con salidas de 6.000 caracteres la orden desaparecía en la
        // vuelta 8, y el presupuesto de fábrica del automático son 24 pasos. A
        // partir de ahí Lucy seguía encadenando comandos sin saber para qué.
        for vueltas in [8, 12, 24] {
            let h = cadena(Turn::orden("arregla el spooler de SRV-04"), vueltas, 6_000);
            let v = fit("sistema", &h, MAX_HISTORY_CHARS);
            assert!(lleva(&v, "SRV-04"), "vuelta {vueltas}: la orden se ha perdido");
            let gastado: usize = v.iter().skip(1).map(weight).sum();
            assert!(gastado <= MAX_HISTORY_CHARS, "vuelta {vueltas}: {gastado} caracteres");
        }
    }

    #[test]
    fn la_orden_es_la_del_operador_y_no_la_del_arnes() {
        // Un diseño que anclara «el último turno de usuario» anclaría el «He
        // ejecutado…» del arnés o una salida: los cuatro últimos de usuario de
        // una cadena no son del operador.
        let h = cadena(Turn::orden("ORDEN-REAL: mira por que falla el backup"), 12, 6_000);
        let v = fit("s", &h, MAX_HISTORY_CHARS);
        assert!(lleva(&v, "ORDEN-REAL"));
        // Y un turno del arnés no se ancla aunque sea el más viejo.
        let mut h2 = cadena(Turn::user("TEXTO-DEL-ARNES"), 12, 6_000);
        h2.insert(1, Turn::orden("ORDEN-REAL"));
        let v2 = fit("s", &h2, MAX_HISTORY_CHARS);
        assert!(lleva(&v2, "ORDEN-REAL"), "no se anclo la orden");
        assert!(!lleva(&v2, "TEXTO-DEL-ARNES"), "se anclo texto del arnes como si fuera una orden");
    }

    #[test]
    fn una_confirmacion_no_desplaza_a_la_orden() {
        // La última orden suele ser «sí, adelante», que sin la anterior no tiene
        // sujeto. Anclar solo la última dejaba a Lucy con un «sí» a nada.
        let mut h = cadena(Turn::orden("arregla el spooler de SRV-04"), 3, 6_000);
        h.push(Turn::assistant("Voy a reiniciar el servicio. ¿Sigo?"));
        h.push(Turn::orden("sí, adelante"));
        h.extend(cadena(Turn::user("·"), 10, 6_000).into_iter().skip(1));
        let v = fit("s", &h, MAX_HISTORY_CHARS);
        assert!(lleva(&v, "SRV-04"), "se perdio la orden");
        assert!(lleva(&v, "sí, adelante"), "se perdio la confirmacion");
        // En su orden: primero la orden, luego la confirmación.
        let pos = |a: &str| v.iter().position(|t| t.text.contains(a)).unwrap();
        assert!(pos("SRV-04") < pos("sí, adelante"));
    }

    #[test]
    fn solo_se_anclan_las_tres_ultimas_ordenes() {
        let mut h = Vec::new();
        for n in 1..=5 {
            h.extend(cadena(Turn::orden(format!("ORDEN-{n}")), 3, 6_000));
        }
        let v = fit("s", &h, MAX_HISTORY_CHARS);
        assert!(lleva(&v, "ORDEN-5") && lleva(&v, "ORDEN-4") && lleva(&v, "ORDEN-3"));
        assert!(!lleva(&v, "ORDEN-1"), "se anclan mas de tres");
        // Y la marca dice que se perdieron órdenes en vez de decir que no.
        let m = v.iter().find(|t| t.text.starts_with(MARCA_OMISION)).expect("no hay marca");
        assert!(m.text.contains("órdenes antiguas"), "la marca miente: {}", m.text);
        assert!(!m.text.contains("se conservan"), "dice que se conservan y cayeron dos");
    }

    #[test]
    fn tres_ordenes_enormes_dejan_solo_la_ultima() {
        // Anclar tres órdenes de 4.000 en un presupuesto pequeño se comería la
        // cola entera: lo que las órdenes provocaron.
        let mut h = Vec::new();
        for n in 1..=3 {
            h.push(Turn::orden(format!("ORDEN-{n} {}", "o".repeat(9_000))));
            h.push(Turn::assistant("vale"));
        }
        h.push(Turn::user("He ejecutado el comando."));
        let v = fit("s", &h, 12_000);
        assert!(lleva(&v, "ORDEN-3"));
        assert!(!lleva(&v, "ORDEN-1"), "tres anclas de 4.000 en 12.000 se comen la cola");
        let gastado: usize = v.iter().skip(1).map(weight).sum();
        assert!(gastado <= 12_000, "{gastado}");
    }

    #[test]
    fn nunca_empieza_por_el_asistente() {
        // Tras una ronda de herramientas quedan dos turnos seguidos de Lucy, y la
        // regla de pares no los une: `fit` devolvía una historia que empezaba
        // por «El log dice que…», la respuesta huérfana que dice impedir.
        //
        // CON TURNOS QUE NO SON ÓRDENES. La primera versión de esta prueba usaba
        // órdenes, y el anclaje mantenía «mira el log» al principio: pasaba
        // también sin la regla que dice vigilar. Una batería de mutaciones lo
        // encontró. La regla tiene que valer por sí sola, anclas o no.
        //
        // Los tamaños salen de la traza: la ronda de herramienta pesa lo bastante
        // para que el par del principio no quepa y la respuesta suelta sí.
        let h = vec![
            Turn::user("mira el log"),
            Turn::assistant(format!("<TOOL>readfile:C:/x.log</TOOL> {}", "t".repeat(470))),
            Turn::assistant(format!("El log dice que {}", "a".repeat(900))),
            Turn::user("¿y eso?"),
            Turn::assistant("Pues que..."),
        ];
        //
        // Y SE MIRA EL PRIMER TURNO QUE NO ES LA MARCA. Cuando se omite algo, la
        // marca —un turno de usuario— va delante, así que `v[0]` nunca es del
        // asistente y mirarlo no prueba nada: la segunda versión de esta prueba
        // también pasaba sin la regla. Lo que queda sin ella es
        // `[marca, «El log dice que…»]`, una respuesta sin su pregunta justo
        // detrás del hueco. Medido quitando la regla: pasa con presupuestos de
        // 1.070 a unos 1.440.
        for max in [1_100usize, 1_200, 1_300, 1_400] {
            let v = fit("", &h, max);
            let primero = v
                .iter()
                .find(|t| !t.text.starts_with(MARCA_OMISION))
                .expect("no queda nada");
            assert_ne!(
                primero.who,
                Who::Assistant,
                "con {max}, el primer turno real es del asistente: {:?}",
                primero.text.chars().take(40).collect::<String>()
            );
        }
    }

    #[test]
    fn si_cabe_sale_identica_y_sin_marca() {
        // Lo que protege el prefijo que usa la caché: una historia que cabe no
        // puede cambiar ni un byte entre vueltas.
        //
        // JUSTO POR DEBAJO DEL TOPE, que es donde se nota. Muy por debajo, la cola
        // lo coge todo igual y la prueba pasaría sin el atajo; pegada al tope, la
        // reserva de las anclas y de la marca le quitaría sitio a la cola y
        // tiraría turnos que caben.
        for margen in [1usize, 50, 170] {
            let mut h = cadena(Turn::orden("hola"), 5, 6_000);
            let total: usize = h.iter().map(weight).sum();
            h.push(Turn::user("r".repeat(MAX_HISTORY_CHARS - total - margen)));
            let v = fit("s", &h, MAX_HISTORY_CHARS);
            assert_eq!(v.len(), h.len() + 1, "margen {margen}: se tiraron turnos que cabian");
            for (a, b) in v.iter().skip(1).zip(&h) {
                assert_eq!(a.text, b.text);
            }
            assert!(!lleva(&v, MARCA_OMISION), "margen {margen}: marca en una historia que cabe");
        }
    }

    #[test]
    fn la_marca_va_en_el_hueco_y_dice_cuanto() {
        let h = cadena(Turn::orden("ORDEN"), 12, 6_000);
        let v = fit("s", &h, MAX_HISTORY_CHARS);
        let i = v.iter().position(|t| t.text.starts_with(MARCA_OMISION)).expect("no hay marca");
        // Después de la orden anclada y antes de lo reciente: donde falta algo.
        let orden = v.iter().position(|t| t.text == "ORDEN").unwrap();
        assert!(orden < i, "la marca va antes que la orden");
        assert!(i < v.len() - 1, "la marca va al final");
        assert!(v[i].text.contains("caracteres"), "{}", v[i].text);
        assert!(v[i].text.contains("se conservan"), "{}", v[i].text);
        // Y solo una.
        assert_eq!(v.iter().filter(|t| t.text.starts_with(MARCA_OMISION)).count(), 1);
    }

    #[test]
    fn la_orden_anclada_no_se_duplica_si_ya_viaja() {
        // Una orden reciente ya va en la cola; anclarla otra vez la mandaría dos
        // veces en el mismo cuerpo.
        let mut h = cadena(Turn::user("·"), 10, 6_000);
        h.push(Turn::orden("ORDEN-RECIENTE"));
        h.push(Turn::assistant("vale"));
        h.push(Turn::user("He ejecutado."));
        let v = fit("s", &h, MAX_HISTORY_CHARS);
        assert_eq!(v.iter().filter(|t| t.text == "ORDEN-RECIENTE").count(), 1);
    }
}

#[cfg(test)]
mod cada_modelo_con_su_ventana {
    use super::*;
    use crate::models::{ventana, GROUPS};

    /// El prompt de sistema completo con el equipo y nada más: 8.610 caracteres,
    /// medido. Las memorias y los skills lo alargan; la cuenta resta el de
    /// verdad, así que aquí vale cualquiera realista.
    const SISTEMA: usize = 8_610;

    /// Pasa caracteres a tokens A LA BAJA, como `caben` pero ESCRITO AQUÍ: si
    /// alguien subiera `CPT_NUM` —«en la nube se estima con 3»—, la función y
    /// una prueba que leyera la constante cambiarían juntas y esto no lo notaría.
    fn tokens(chars: usize) -> usize {
        chars * 4 / 5
    }

    /// La peor conversación para una ventana pequeña: órdenes largas, que se
    /// anclan; salidas del tamaño máximo, que llenan la cola; y un último turno
    /// enorme, que `fit` manda entero.
    ///
    /// EL ÚLTIMO ES UNA SALIDA Y VA EN LÍNEAS, y las dos cosas hacen falta. Una
    /// orden como último deja dos anclas y no tres —la última orden no se ancla,
    /// va por la regla del último—; y una sola línea de 300.000 caracteres se
    /// recorta sin cola, un tercio por debajo del límite. Con las dos, la
    /// batería de mutaciones vio pasar esta prueba sin el descuento de las
    /// anclas y con 1,5 caracteres por token.
    fn la_peor() -> Vec<Turn> {
        let mut v = Vec::new();
        for i in 0..6 {
            v.push(Turn::orden(format!("orden {i} {}", "x".repeat(5_000))));
            v.push(Turn::assistant("<EXECUTE>Get-Process</EXECUTE>"));
            v.push(Turn::salida("s".repeat(crate::salidas::LIMITE_SALIDA)));
            v.push(Turn::assistant("Visto."));
        }
        v.push(Turn::orden("sigue"));
        v.push(Turn::assistant("<EXECUTE>Get-WinEvent -LogName System</EXECUTE>"));
        v.push(Turn::salida(format!("mira esto\n{}", "linea del volcado que no cabe\n".repeat(10_000))));
        v
    }

    #[test]
    fn ningun_modelo_recibe_mas_de_lo_que_le_cabe() {
        // Ejecutado, no calculado: la peor conversación pasa por `prepara` —el
        // recorte del último y `fit`, con sus anclas y su rescate— y lo que sale
        // se cuenta. Con el tope fijo de 40.000 esto fallaba en el Mistral 7B de
        // NVIDIA; y recortando el último a la ventana entera, en todos los
        // pequeños, porque `fit` le suma las órdenes ancladas.
        let mut ventanas: Vec<(String, u32)> = GROUPS
            .iter()
            .flat_map(|g| g.options)
            .filter_map(|o| ventana(o.id).map(|v| (o.id.to_string(), v)))
            .collect();
        for v in [16_384, 24_576, 32_768, 40_960, 65_536, 131_072, 262_144] {
            ventanas.push((format!("ollama de {v}"), v));
        }
        let mut probadas = 0;
        for (id, v) in ventanas {
            // Por debajo de esto no caben el sistema y un último turno mínimo
            // con su historia; lo mira la prueba de Nemotron.
            if limite_del_ultimo(Some(v), SISTEMA) < 2 * crate::salidas::LIMITE_MINIMO {
                continue;
            }
            let sale = prepara_en(None, &"s".repeat(SISTEMA), &la_peor(), Medidas::para(Some(v), SISTEMA));
            let chars: usize = sale.iter().map(weight).sum();
            let t = tokens(chars) + reserva_de_salida(v as usize);
            assert!(t <= v as usize, "{id}: {t} tokens en una ventana de {v}");
            // Y la pregunta de ahora sigue siendo lo último.
            assert!(sale.last().unwrap().text.starts_with("mira esto"), "{id}");
            probadas += 1;
        }
        assert!(probadas >= 30, "solo se probaron {probadas}");
    }

    #[test]
    fn ningun_modelo_del_catalogo_se_queda_sin_sitio_para_el_sistema() {
        // Lo encontró esta prueba cuando la lista traía UNO: Nemotron 4 340B, con
        // 4.096 tokens, no aguantaba el prompt de sistema completo contado a la
        // baja, y recortar historia no lo arregla. Se quitó del catálogo el 27 de
        // septiembre de 2026 —estaba deprecado en NVIDIA desde 2025—, así que hoy
        // la lista está vacía. Si vuelve a crecer, hay un modelo ofrecido que no
        // puede trabajar con Lucy.
        let sin_sitio: Vec<&str> = GROUPS
            .iter()
            .flat_map(|g| g.options)
            .filter(|o| ventana(o.id).is_some_and(|v| presupuesto(Some(v), SISTEMA) == 0))
            .map(|o| o.id)
            .collect();
        assert!(sin_sitio.is_empty(), "no les cabe ni el sistema: {sin_sitio:?}");
    }

    #[test]
    fn una_orden_que_no_cabe_entera_llega_recortada_y_no_desaparece() {
        // Con un presupuesto pequeño y una orden larga, `anclas` la soltaba
        // entera: una tarea con ventana de 8K y un encargo de 3.000 caracteres
        // se quedaba sin saber qué tenía que hacer.
        let conv = vec![
            Turn::orden(format!("MI ENCARGO: {} FINAL DEL ENCARGO", "detalle ".repeat(400))),
            Turn::assistant("<TOOL>readfile:C:\\x.log</TOOL>"),
            Turn::salida("s".repeat(12_000)),
            Turn::assistant("<TOOL>readfile:C:\\y.log</TOOL>"),
            Turn::salida("t".repeat(12_000)),
        ];
        let v = fit("sistema", &conv, 6_000);
        let orden = v.iter().find(|t| t.origen == Origen::Operador).expect("la orden desaparecio entera");
        assert!(orden.text.contains("MI ENCARGO:"), "{}", orden.text);
        assert!(orden.text.contains("FINAL DEL ENCARGO"), "el recorte por el centro no deja el final");
        // Y el ancla no se come más de la mitad del presupuesto, que es por lo
        // que antes se soltaba entera.
        assert!(orden.text.chars().count() <= 3_000, "{}", orden.text.chars().count());
        // La última salida sigue ahí: es la regla del último turno.
        assert!(v.last().unwrap().text.starts_with('t'));
    }

    #[test]
    fn el_informe_cuenta_lo_que_se_quedo_fuera() {
        // Sin esto, una conversación larga empieza a perder turnos sin que cambie
        // nada en la pantalla, y justo ése es el momento de resumir o abrir otra
        // — que es una decisión del operador y no de Lucy.
        let corta = vec![Turn::orden("mira el spooler"), Turn::assistant("Está parado.")];
        let (_, r) = prepara_con_informe("sistema", &corta, Medidas::para(Some(200_000), SISTEMA), Some(200_000));
        assert_eq!(r.omitidos, 0, "una conversación que cabe no pierde nada");
        assert!(!r.ultimo_recortado);
        assert!(r.chars > 0);

        // Y una que no cabe: la peor de la casa contra una ventana de 16K.
        let (_, r) = prepara_con_informe(
            &"s".repeat(SISTEMA),
            &la_peor(),
            Medidas::para(Some(16_384), SISTEMA),
            Some(16_384),
        );
        assert!(r.omitidos > 0, "no cuenta los turnos que dejó fuera");
        assert!(r.ultimo_recortado, "al último se le quitó texto y no lo dice");
    }

    #[test]
    fn el_porcentaje_de_ventana_es_un_techo_y_no_pasa_de_cien() {
        // Se cuenta a 1,25 caracteres por token, lo mismo con que se decide el
        // presupuesto: la cifra que se enseña nunca es menor que la de verdad.
        // Prometer menos y pasarse sería peor que al revés.
        let r = |chars, ventana| Recorte { chars, ventana, ..Recorte::default() };
        assert_eq!(r(40_000, Some(32_768)).porcentaje(), Some(97));
        assert_eq!(r(4_000, Some(1_000_000)).porcentaje(), Some(0));
        // Sin ventana conocida no se inventa un porcentaje.
        assert_eq!(r(40_000, None).porcentaje(), None);
        // Y no pasa de cien aunque la cuenta se pase: en la nube eso acaba en un
        // 400, y enseñar «130 %» sería enseñar la cuenta y no el estado.
        assert_eq!(r(1_000_000, Some(4_096)).porcentaje(), Some(100));
    }

    #[test]
    fn una_tarea_no_lleva_tope_de_bolsillo() {
        // El tope es de la conversación, que se paga en cada turno; una tarea son
        // cuatro peticiones y su historia son las lecturas que ella pidió.
        let grande = Medidas::para_tarea("claude-opus-5::high", Some(1_000_000), SISTEMA);
        assert!(grande.historia > MAX_HISTORY_CHARS * 20, "{grande:?}");
        // Pero la ventana sigue mandando: en uno pequeño sale lo mismo que en el chat.
        assert_eq!(
            Medidas::para_tarea("mistral:7b", Some(32_768), SISTEMA),
            Medidas::para(Some(32_768), SISTEMA)
        );
    }

    #[test]
    fn en_un_modelo_grande_sigue_mandando_el_bolsillo() {
        // Esto NO sube el gasto: con un millón de ventana, la historia es la de
        // siempre.
        assert_eq!(presupuesto(Some(1_000_000), SISTEMA), MAX_HISTORY_CHARS);
        assert_eq!(presupuesto(Some(200_000), SISTEMA), MAX_HISTORY_CHARS);
        // Y la conversación de siempre sale igual que antes de las ventanas.
        let conv = vec![Turn::orden("mira el spooler"), Turn::assistant("Está parado.")];
        let ver = |v: Vec<Turn>| v.into_iter().map(|t| (t.who, t.text, t.origen)).collect::<Vec<_>>();
        assert_eq!(
            ver(prepara_en(None, "sistema", &conv, Medidas::para(Some(1_000_000), SISTEMA))),
            ver(fit("sistema", &conv, MAX_HISTORY_CHARS))
        );
    }

    #[test]
    fn un_modelo_con_texto_mas_denso_recibe_menos() {
        // Chino, base64: menos de un carácter por token, por debajo del 1,25 con
        // que se cuenta. Contado a 1,25, esto entraba en 32K y no cabía.
        let m = "prueba-densidad-cjk";
        let antes = Medidas::para_modelo(m, Some(32_768), SISTEMA);
        anota_densidad(m, 20_000, 25_000); // 0,8 caracteres por token
        let despues = Medidas::para_modelo(m, Some(32_768), SISTEMA);
        assert!(despues.historia < antes.historia, "{antes:?} -> {despues:?}");
        // Y contado a la densidad vista, lo que sale cabe; contado como antes, no.
        let a_08 = |h: usize| (SISTEMA + h) * 10 / 8 + reserva_de_salida(32_768);
        assert!(a_08(despues.historia) <= 32_768, "{}", a_08(despues.historia));
        assert!(a_08(antes.historia) > 32_768, "la prueba no demuestra nada");
        // El nivel de esfuerzo es el mismo modelo.
        assert_eq!(Medidas::para_modelo("prueba-densidad-cjk::high", Some(32_768), SISTEMA), despues);
        // Con un 10 % de margen sobre lo visto: 0,72.
        assert_eq!(densidad(m), 720);
        // Y una conversación en prosa después NO la devuelve a 1,25: el volcado
        // denso puede volver en el turno siguiente.
        anota_densidad(m, 40_000, 10_000);
        assert_eq!(Medidas::para_modelo(m, Some(32_768), SISTEMA), despues);
    }

    #[test]
    fn una_medida_holgada_no_sube_la_cuenta() {
        // Una conversación en prosa sale a 4 caracteres por token. Creérselo y
        // contar con 4 para la siguiente, que puede ser un volcado, es un 400.
        let m = "prueba-densidad-prosa";
        anota_densidad(m, 40_000, 10_000);
        assert_eq!(Medidas::para_modelo(m, Some(32_768), SISTEMA), Medidas::para(Some(32_768), SISTEMA));
        // Y una petición pequeña no enseña nada: pesa más el formato que el texto.
        let p = "prueba-densidad-pequena";
        anota_densidad(p, 100, 200);
        assert_eq!(densidad(p), CPT_PRUDENTE);
        // Ni un recuento absurdo deja al modelo sin sitio.
        let a = "prueba-densidad-absurda";
        anota_densidad(a, 10, 50_000);
        assert_eq!(densidad(a), CPT_MINIMO);
    }

    #[test]
    fn sin_ventana_se_supone_una_pequena() {
        // Suponer de más da un error; suponer de menos solo recorta historia.
        let desconocida = presupuesto(None, SISTEMA);
        assert_eq!(desconocida, presupuesto(Some(VENTANA_DESCONOCIDA), SISTEMA));
        assert!(desconocida < MAX_HISTORY_CHARS, "{desconocida}");
        assert!(desconocida > 10_000, "tan pequeña que no deja conversar: {desconocida}");
    }

    #[test]
    fn el_ultimo_turno_recortado_deja_como_pedir_el_resto() {
        // Recortado con disco: el texto completo queda guardado y el turno lleva
        // el `readlines` para ir a buscarlo.
        let d = std::env::temp_dir().join(format!("lucy_prepara_{}", std::process::id()));
        let conv = vec![Turn::orden(format!("revisa este log\n{}", "linea del log\n".repeat(20_000)))];
        let sale = prepara_en(Some(&d), "sistema", &conv, Medidas::para(Some(16_384), SISTEMA));
        let _ = std::fs::remove_dir_all(&d);
        let u = &sale.last().unwrap().text;
        assert!(u.starts_with("revisa este log"), "se pierde lo que se tecleo");
        assert!(u.contains("readlines:"), "no deja como pedir el resto: {u}");
        assert_eq!(sale.last().unwrap().origen, Origen::Operador, "recortar no cambia quien lo escribio");
    }
}
