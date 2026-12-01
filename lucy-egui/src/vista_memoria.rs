//! Memoria del agente: notas, principios, consolidacion y sugerencias.
//!
//! ── POR QUE ESTA AQUI Y NO EN `main.rs` ──────────────────────────────────────
//!
//! `main.rs` llego a 24.912 lineas con un solo `impl App` de 14.240. El nucleo
//! esta repartido en 55 ficheros y el mayor son 1.609, asi que no es el estilo de
//! la casa: es deuda del shell. Y no es estetica — a ese tamaño una busqueda
//! devuelve el mismo fragmento en tres sitios y una edicion no sabe a cual iba.
//!
//! ESTE MODULO ES UN CORTE Y PEGA. Los metodos se movieron ENTEROS, con sus
//! comentarios y sin tocar una linea de logica; la suite verifica que nada
//! cambio. Lo que lo hace posible sin abrir visibilidades es que `App` se declara
//! en la raiz del crate: en Rust un campo privado se ve desde el modulo que lo
//! declara Y DESDE SUS DESCENDIENTES.

use super::*;

/// Lo que le pasa a un hecho del núcleo, dicho por su consecuencia.
///
/// ── EL ENVOLTORIO ESTABA PUESTO Y NO ENVOLVÍA NADA ─────────────────────────
///
/// Aquí había un `i18n::tr(decay_label(...))` con un comentario encima que daba el
/// arreglo por hecho: «se pintaba crudo — tres palabras en inglés en una pantalla
/// en español, portugués o alemán». El envoltorio sí se puso. Lo que nadie miró es
/// que en esta tabla **la columna española es la clave**, y las tres filas la
/// tenían en inglés: `f!("fresh", "fresh", "fresca", "fraîche", "frisch")`. O sea
/// que portugués, francés y alemán quedaron traducidos y español e inglés —los dos
/// idiomas en los que se desarrolla y se prueba esto— seguían enseñando «fresh».
/// Un envoltorio que no envuelve es peor que ninguno: parece resuelto.
///
/// ── Y YA NO SON UNA METÁFORA ───────────────────────────────────────────────
///
/// «Fresca», «rancia» y «a envejecer» describen la MEDIDA. Lo que el operador
/// necesita saber es la CONSECUENCIA, y resulta que es exacta y comprobable:
/// `decay_label` parte en `DECAY_INJECT_THRESHOLD`, que es el mismo umbral con el
/// que `render_core_block` descarta la entrada (lucy-core/src/memory.rs:116). Por
/// debajo de él el hecho no viaja en el prompt — no es que esté viejo, es que Lucy
/// ya no lo lee.
///
/// LA RAMA DESCONOCIDA DEVUELVE LA PALABRA DEL NÚCLEO Y NO UNA DE LAS TRES. Un
/// `_ => "fuera del prompt"` sería cómodo y mentiría: si mañana `decay_label` gana
/// una cuarta variante, esa memoria se rotularía «fuera del prompt» aunque
/// estuviera dentro, y nada fallaría. Devolviéndola cruda, la palabra no está en la
/// tabla y `los_textos_que_vienen_del_core_estan_traducidos` —que barre el rango de
/// puntuaciones por aquí— lo dice.
pub(crate) fn decaimiento(score: f32) -> &'static str {
    match lucy_core::memory::decay_label(score) {
        "fresh" => "en el prompt",
        "aging" => "a punto de caerse del prompt",
        "stale" => "fuera del prompt",
        otro => otro,
    }
}

/// Cómo se dice de dónde salió una memoria.
///
/// El caso lo deduce el núcleo —`memories::procedencia`, la misma función que pone
/// la marca en el prompt— y la palabra se elige aquí, porque el núcleo no sabe de
/// idiomas y no debe.
///
/// LA DE TURNO NO SE DICE. Es el caso por defecto y son casi todas: un rótulo que
/// sale siempre deja de leerse en tres días y encima empuja a las etiquetas fuera
/// de la fila. Lo que hay que poder ver de un vistazo es lo que NO es lo normal.
fn procedencia_dicha(tags: &str, session_id: &str) -> &'static str {
    match lucy_core::memories::procedencia(tags, session_id) {
        lucy_core::memories::Procedencia::Destilada => i18n::tr("la destiló Lucy"),
        lucy_core::memories::Procedencia::DeUnDocumento => i18n::tr("de un documento"),
        lucy_core::memories::Procedencia::SinSaber => i18n::tr("sin procedencia"),
        lucy_core::memories::Procedencia::DeUnTurno => "",
    }
}

/// El markdown de una respuesta, en texto llano: lo que se lee en una línea.
///
/// ── EL CONTENIDO SE PINTABA TAL COMO SE GUARDA ─────────────────────────────
///
/// `adelanto` juntaba los blancos y nada más, así que la fila de una memoria de
/// turno decía «Se ejecutó: - Get-Service | Where-Object {$_.StartType …}
/// **Servicios detenidos**: …», con los asteriscos y las comillas invertidas a
/// la vista. En la máquina del operador, 70 de los 105 adelantos llevaban
/// markdown sin pintar (estudio de la fase 3).
///
/// QUITA LAS MARCAS Y DEJA EL TEXTO. Los bloques de código y las tablas se van
/// enteros: en la línea de debajo de un título no se lee un comando ni una fila
/// suelta de una tabla, y desplegada la memoria los pinta CommonMark. Las
/// entidades se deshacen: en esa base hay un «amp;nbsp;» de una respuesta
/// escapada dos veces.
pub(crate) fn texto_llano(md: &str) -> String {
    let mut fuera: Vec<String> = Vec::new();
    let mut en_bloque = false;
    for linea in md.lines() {
        let mut t = linea.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            en_bloque = !en_bloque;
            continue;
        }
        if en_bloque || t.starts_with('|') {
            continue;
        }
        // Un título: almohadillas Y UN BLANCO. «#930» no es un título, es un
        // número que alguien escribió.
        let sin_almohadillas = t.trim_start_matches('#');
        if sin_almohadillas.len() < t.len() && sin_almohadillas.starts_with(' ') {
            t = sin_almohadillas.trim_start();
        }
        while let Some(r) = t.strip_prefix('>') {
            t = r.trim_start();
        }
        for viñeta in ["- ", "* ", "+ "] {
            if let Some(r) = t.strip_prefix(viñeta) {
                t = r;
                break;
            }
        }
        let cifras = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if cifras > 0 && (t[cifras..].starts_with(". ") || t[cifras..].starts_with(") ")) {
            t = &t[cifras + 2..];
        }
        let t = sin_marcas(t);
        if !t.trim().is_empty() {
            fuera.push(t);
        }
    }
    una_linea(&fuera.join(" "))
}

/// Las marcas de dentro de una línea: énfasis, código, enlaces y entidades.
///
/// EL GUION BAJO SUELTO SE QUEDA: en esta aplicación `_` es casi siempre parte
/// de un nombre —`StartType`, `wuauserv`, `$_.Status`—, y quitarlo cambiaría el
/// dato. El doble sí es una marca.
///
/// Y EL ASTERISCO Y LA COMILLA INVERTIDA, SOLO CUANDO CIERRAN. Esto quitaba
/// todos, así que «Borré C:\Temp\*.tmp» se leía «Borré C:\Temp\.tmp» —otro
/// dato— y dos títulos que solo se distinguían por el comodín caían en el
/// mismo grupo de `agrupa` (revisión de la fase 3). Ver `sin_enfasis`.
fn sin_marcas(t: &str) -> String {
    let t = t
        .replace("amp;nbsp;", " ")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("~~", "")
        .replace("__", "");
    let cs: Vec<char> = t.chars().collect();
    let mut fuera = String::with_capacity(t.len());
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        // Un enlace o una imagen: se queda el texto de los corchetes.
        if c == '[' || (c == '!' && cs.get(i + 1) == Some(&'[')) {
            let ini = if c == '!' { i + 2 } else { i + 1 };
            let cierra = (ini..cs.len()).find(|&k| cs[k] == ']');
            if let Some(k) = cierra {
                if cs.get(k + 1) == Some(&'(') {
                    if let Some(p) = (k + 2..cs.len()).find(|&p| cs[p] == ')') {
                        fuera.extend(&cs[ini..k]);
                        i = p + 1;
                        continue;
                    }
                }
            }
        }
        fuera.push(c);
        i += 1;
    }
    sin_enfasis(&fuera)
}

/// El énfasis y el código en línea de una línea: `**x**`, `*x*`, `` `x` ``.
///
/// UNA MARCA ES UNA TIRADA QUE CIERRA: la misma cantidad del mismo carácter más
/// adelante en la línea. La de asteriscos, además, abre pegada a una letra y
/// cierra pegada a otra, como pide CommonMark: «5 * 3» no es una cursiva. Lo
/// que no cierra se deja tal cual, porque es un dato —un comodín, un
/// producto—. Dentro del código en línea no se busca nada más: `a*b*c` es
/// código, no una cursiva.
fn sin_enfasis(t: &str) -> String {
    let cs: Vec<char> = t.chars().collect();
    let tirada = |k: usize| {
        let c = cs[k];
        (k..cs.len()).take_while(|&j| cs[j] == c).count()
    };
    let mut quita = vec![false; cs.len()];
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        // Una tirada que ya cerró otra no abre una nueva: en «**a**b**» las dos
        // últimas son un dato.
        if (c != '*' && c != '`') || quita[i] {
            i += 1;
            continue;
        }
        let n = tirada(i);
        let abre = c == '`' || cs.get(i + n).is_some_and(|d| !d.is_whitespace());
        // La primera tirada igual más adelante; una más larga o más corta no
        // cierra a ésta. Se avanza por tiradas para no partir una por la mitad.
        let mut cierra = None;
        let mut j = i + n;
        while abre && j < cs.len() {
            if cs[j] != c {
                j += 1;
                continue;
            }
            let m = tirada(j);
            let pegada = c == '`' || !cs[j - 1].is_whitespace();
            if m == n && pegada && j > i + n {
                cierra = Some(j);
                break;
            }
            j += m;
        }
        match cierra {
            Some(j) => {
                quita[i..i + n].iter_mut().for_each(|q| *q = true);
                quita[j..j + n].iter_mut().for_each(|q| *q = true);
                // El código en línea se salta entero; el énfasis puede llevar
                // otra marca dentro, «**a *b* c**», y se sigue mirando.
                i = if c == '`' { j + n } else { i + n };
            }
            None => i += n,
        }
    }
    cs.iter().zip(quita).filter(|(_, q)| !q).map(|(c, _)| *c).collect()
}

/// La primera frase de un texto llano, o el texto entero si no se ve dónde
/// acaba.
///
/// DESDE VEINTICUATRO BYTES: un punto antes no cierra una frase sino una
/// abreviatura —«p. ej.», «C:.»— o un número. La fila tiene un renglón, y lo
/// que no quepa lo recorta egui con sus puntos suspensivos.
pub(crate) fn primera_frase(s: &str) -> &str {
    for (i, c) in s.char_indices() {
        if i >= 24 && matches!(c, '.' | '!' | '?') {
            let fin = i + c.len_utf8();
            if s[fin..].chars().next().is_none_or(char::is_whitespace) {
                return &s[..fin];
            }
        }
    }
    s
}

/// El título de una memoria tal como se lee: sin el prefijo de las destiladas y
/// sin marcas.
///
/// «Lección: » y «Sesión: » los escribe `lucy_core::crystals` delante de cada
/// memoria destilada, y en «Lo que ha aprendido» y «De tus conversaciones» el
/// prefijo ya lo dice la sección. Una memoria sin título se lee por su primera
/// frase, como hacía la tarjeta de antes con sus primeros caracteres.
pub(crate) fn titulo_visible(m: &AgentMemory) -> String {
    let t = m.title.trim();
    let t = t.strip_prefix("Lección: ").or_else(|| t.strip_prefix("Sesión: ")).unwrap_or(t);
    let t = texto_llano(t);
    if !t.is_empty() {
        return t;
    }
    let c = texto_llano(lucy_core::memories::partes(&m.content).1);
    primera_frase(&c).chars().take(90).collect()
}

/// En qué sección de «Lo que recuerda» cae una memoria que no está fijada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clase {
    /// Lo que ha aprendido: las lecciones destiladas, y lo que no viene de un
    /// turno —una nota que Lucy apuntó con `<REMEMBER>`, una de la V1—.
    Aprendido,
    /// De tus conversaciones: el desenlace de un turno y los resúmenes de
    /// sesión.
    Conversacion,
}

/// La sección de una memoria, por sus etiquetas.
///
/// LAS DE TURNO VAN DEBAJO DE LAS LECCIONES Y SE ENSEÑAN (decisión M6 del
/// estudio): son el 69 % y se leen como un registro, pero el recuerdo las usa
/// —la más recuperada de la máquina del operador, con 15 accesos, es una de
/// ellas—. Esconderlas sería esconder buena parte de lo que Lucy trae a cada
/// turno.
///
/// LO QUE NO ES NI LECCIÓN NI TURNO VA CON LO APRENDIDO, y no a una tercera
/// sección: una nota que Lucy decidió guardar es algo que aprendió, y en la
/// máquina del operador no hay ninguna, así que una sección más saldría vacía.
pub(crate) fn clase(m: &AgentMemory) -> Clase {
    let tags = mem_tags(&m.tags);
    let tiene = |x: &str| tags.iter().any(|t| t.eq_ignore_ascii_case(x));
    if tiene("leccion") {
        Clase::Aprendido
    } else if tiene("auto") || tiene("sesion") {
        Clase::Conversacion
    } else {
        Clase::Aprendido
    }
}

/// Las memorias con el mismo título, juntas, en el orden en que aparece la
/// primera de cada una.
///
/// UNA FILA POR PREGUNTA Y NO POR VEZ QUE SE HIZO. En la máquina del operador
/// había 88 títulos para 105 memorias, y las cuatro primeras tarjetas de la
/// pantalla eran dos pares repetidos. NO SE FUNDEN EN LA BASE: los contenidos
/// son distintos —990 y 963 caracteres en el par de arriba— y decidir cuál
/// sobra es trabajo de la consolidación. La fila desplegada enseña todas.
pub(crate) fn agrupa<'a>(v: impl IntoIterator<Item = &'a AgentMemory>) -> Vec<Vec<&'a AgentMemory>> {
    let mut grupos: Vec<Vec<&AgentMemory>> = Vec::new();
    let mut donde: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for m in v {
        let k = titulo_visible(m).to_lowercase();
        match donde.get(&k) {
            Some(&i) => grupos[i].push(m),
            None => {
                donde.insert(k, grupos.len());
                grupos.push(vec![m]);
            }
        }
    }
    grupos
}

/// El renglón de debajo del título: cuántos comandos hubo y la primera frase de
/// la respuesta.
///
/// POR `memories::partes`, la inversa de `from_turn`, y no deduciéndolo aquí:
/// si la pantalla leyera el formato por su cuenta, el día que `from_turn`
/// cambiara una palabra las dos dejarían de casar sin que nada fallara.
pub(crate) fn debajo(m: &AgentMemory) -> String {
    let (comandos, respuesta) = lucy_core::memories::partes(&m.content);
    let llano = texto_llano(respuesta);
    let frase = primera_frase(&llano);
    let cuantos = match comandos.len() {
        0 => None,
        1 => Some(i18n::tr("Ejecutó 1 comando").to_string()),
        n => Some(i18n::trf("Ejecutó {n} comandos", &[("n", &n.to_string())])),
    };
    match cuantos {
        Some(c) if frase.is_empty() => c,
        Some(c) => format!("{c} · {frase}"),
        None => frase.to_string(),
    }
}

/// Si una memoria casa con lo que se busca: título, contenido, etiquetas, o su
/// número.
fn casa(m: &AgentMemory, q: &str) -> bool {
    q.is_empty()
        || m.title.to_lowercase().contains(q)
        || m.content.to_lowercase().contains(q)
        || m.tags.to_lowercase().contains(q)
        // POR EL NÚMERO TAMBIÉN, aunque la fila ya no lo enseñe más que con el
        // detalle: el carril de Trace dice «memoria 468» al guardarla, y lo
        // natural es escribir ese número aquí. Cuando el filtro solo miraba
        // texto, la respuesta era una lista vacía —indistinguible de «esa
        // memoria no existe»— y llevó a pensar que Lucy mentía al decir que la
        // había guardado. Con y sin almohadilla: se copia de los dos sitios.
        || {
            let n = q.trim_start_matches('#');
            !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && m.id.to_string() == n
        }
}

/// Lo que se pidió en una fila de «Lo que recuerda». Se anota al pintar y se
/// cumple FUERA del préstamo de `self.mems`.
#[derive(Debug, Clone, PartialEq)]
enum PideFila {
    /// Desplegarla o plegarla.
    Abrir,
    /// «Tener siempre presente»: `memories::set_pinned`, que escribe a la vez
    /// `pinned` y la importancia. No hay otra marca que inventar.
    Fijar(i64),
    /// El primer tiempo de «Olvidar»: la clave de lo que se arma —una fila, o
    /// una memoria dentro de su fila desplegada— y las memorias que borraría.
    Armar(String, Vec<i64>),
    /// El segundo: se borran éstas, que son las que se armaron.
    Olvidar(Vec<i64>),
    /// Una etiqueta pulsada, con el detalle: filtrar por ella.
    Filtrar(String),
    /// «⬆ núcleo», con el detalle.
    AlNucleo(i64),
}

/// El alto de una fila de dos renglones —título y lo de debajo— y de una de
/// uno.
///
/// MEDIDO CONTRA LA TARJETA DE ANTES, QUE MEDÍA 175: la cabecera con chincheta,
/// puntos, título, hora, «⬆ núcleo» y papelera; dos renglones de adelanto; un
/// renglón de procedencia que en las de turno salía vacío; las etiquetas, y el
/// número. A 1075×983 cabían cinco.
///
/// 48 Y 30, Y DOS DE HUECO ENTRE FILAS. Con 52 y 32 y el hueco de serie de la
/// casa (8), la primera pantalla enseñaba 13 títulos y el estudio pedía 14 o
/// más; la letra del título (14) y la de debajo (13) siguen llevando su
/// interlineado entero, y lo que se quitó es aire. 30 sigue por encima del
/// suelo de 24 de un objetivo con texto, y deja sitio a «⋯», que mide 28.
const FILA_DOS: f32 = 48.0;
const FILA_UNA: f32 = 30.0;
/// Dónde cae el centro de cada renglón en una fila de dos.
const RENGLON_1: f32 = 16.0;
const RENGLON_2: f32 = 33.0;

/// El rótulo de una sección de «Lo que recuerda», con su cuenta.
///
/// NO ES `section`: aquella abre con 18 de aire y cierra con 8, que es para
/// separar bloques sueltos del tablero; aquí hay cuatro secciones seguidas en
/// la primera pantalla y esos huecos eran casi dos filas. El rótulo es el mismo
/// (`theme::rotulo`). El `tr` lo pone el sitio de llamada.
fn rotulo_de_seccion(ui: &mut egui::Ui, titulo: &str, cuenta: Option<usize>) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(theme::rotulo(titulo, theme::faint())).truncate());
        if let Some(n) = cuenta {
            ui.label(egui::RichText::new(n.to_string()).size(theme::FS_FOOTNOTE).color(theme::faint()));
        }
    });
    ui.add_space(2.0);
}

/// Una fila de «Lo que recuerda»: el título, lo de debajo si son dos renglones,
/// `veces` y la hora a la derecha. Toda la fila se pulsa para desplegarla; «⋯»
/// aparece al pasar por encima, con el foco o desplegada.
///
/// PINTADA A MANO Y NO CON UN `Frame` DE ETIQUETAS: una etiqueta de egui se
/// puede seleccionar, así que siente el clic y se lo quita a la fila. Y lo que
/// no cae en la vista no se maqueta: con la lista entera son cien filas, y lo
/// de debajo pasa por `texto_llano` en cada fotograma.
#[allow(clippy::too_many_arguments)]
fn fila_recuerdo(
    ui: &mut egui::Ui,
    clave: &str,
    grupo: &[&AgentMemory],
    titulo: &str,
    cuando: i64,
    veces: Option<String>,
    dos_renglones: bool,
    abierta: bool,
    armada: bool,
    detalle: bool,
) -> Option<PideFila> {
    let alto = if dos_renglones { FILA_DOS } else { FILA_UNA };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), alto), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, titulo));
    let r = egui::Rounding::same(theme::R_SM);
    if abierta {
        ui.painter().rect_filled(rect, r, theme::bg3());
    }
    superficie(ui, &resp, rect, r, theme::bg3());
    let mut pide = resp.clicked().then_some(PideFila::Abrir);

    let dentro = rect.shrink2(egui::vec2(10.0, 0.0));
    let id = ui.make_persistent_id(("fila-recuerdo", clave));
    let menu = id.with("menu");
    let menu_abierto = ui.memory(|m| m.is_popup_open(menu));
    // EL HUECO DE «⋯» SE RESERVA SIEMPRE: si apareciera empujando, la hora
    // saltaría de sitio cada vez que el ratón pasa por la fila.
    let mas = egui::Rect::from_center_size(
        egui::pos2(dentro.right() - ICONO_H / 2.0, rect.top() + if dos_renglones { RENGLON_1 } else { alto / 2.0 }),
        egui::vec2(ICONO_H, ICONO_H),
    );
    let y1 = if dos_renglones { rect.top() + RENGLON_1 } else { rect.center().y };
    let pinta = ui.painter();
    let pie = egui::FontId::proportional(theme::FS_FOOTNOTE);
    // De derecha a izquierda: la hora, las veces y, con el detalle, el número.
    let mut x = mas.left() - 8.0;
    let mut a_la_derecha = |texto: String, color: egui::Color32| {
        let g = pinta.layout_no_wrap(texto, pie.clone(), color);
        let w = g.size().x;
        pinta.galley(egui::pos2(x - w, y1 - g.size().y / 2.0), g, color);
        x -= w + 12.0;
    };
    a_la_derecha(rel_time(cuando), theme::faint());
    if let Some(v) = veces {
        a_la_derecha(v, theme::txt3());
    }
    if detalle {
        a_la_derecha(format!("#{}", grupo[0].id), theme::faint());
    }
    let ancho_titulo = (x - dentro.left()).max(40.0);
    let renglon = |texto: String, fuente: egui::FontId, color: egui::Color32| {
        let mut job = egui::text::LayoutJob::simple(texto, fuente, color, ancho_titulo);
        // `overflow_character` ya es `Some('…')` de serie: el recorte se ve.
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        pinta.layout_job(job)
    };
    let g = renglon(titulo.to_string(), theme::fuente(theme::Peso::Medio, theme::FS_BODY), theme::txt());
    pinta.galley(egui::pos2(dentro.left(), y1 - g.size().y / 2.0), g, theme::txt());
    if dos_renglones {
        let d = debajo(grupo[0]);
        if !d.is_empty() {
            let g = renglon(d, pie.clone(), theme::txt3());
            pinta.galley(egui::pos2(dentro.left(), rect.top() + RENGLON_2 - g.size().y / 2.0), g, theme::txt3());
        }
    }

    if ui.rect_contains_pointer(rect) || resp.has_focus() || abierta || menu_abierto || armada {
        // DESPUÉS DE LA FILA, para quedar encima: en egui gana el clic el
        // último que se registra, y la fila entera también lo siente.
        let b = ui.interact(mas, id.with("mas"), egui::Sense::click());
        b.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, i18n::tr("Más acciones")));
        superficie(ui, &b, mas, theme::capsule(ICONO_H), theme::bg4());
        let color = if hov(ui, &b) > 0.5 { theme::txt() } else { theme::txt3() };
        for k in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(mas.center() + egui::vec2(k, 0.0), 1.6, color);
        }
        let b = b.on_hover_text(i18n::tr("Más acciones"));
        if b.clicked() {
            ui.memory_mut(|m| m.toggle_popup(menu));
        }
        egui::popup::popup_below_widget(ui, menu, &b, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(220.0);
            let opcion = |ui: &mut egui::Ui, texto: egui::RichText| {
                ui.add(egui::Button::new(texto).frame(false).min_size(egui::vec2(220.0, theme::H_SM))).clicked()
            };
            // DE UN GRUPO SE FIJA LA MÁS RECIENTE, y se dice: «Tener siempre
            // presente» a secas sobre «2 veces» no dice cuál de las dos. Para
            // fijar otra, la fila desplegada tiene las acciones de cada una.
            let fijar =
                i18n::tr(if grupo.len() > 1 { "Tener siempre presente la más reciente" } else { "Tener siempre presente" });
            if opcion(ui, egui::RichText::new(fijar).color(theme::txt2())) {
                pide = Some(PideFila::Fijar(grupo[0].id));
                ui.memory_mut(|m| m.close_popup());
            }
            // EN DOS TIEMPOS, COMO EL BORRADO DE SIEMPRE, y sin cerrar el menú
            // entre uno y otro: el segundo clic cae en el mismo sitio.
            let n = grupo.len().to_string();
            let texto = match (armada, grupo.len()) {
                (false, 1) => i18n::tr("Olvidar").to_string(),
                (true, 1) => i18n::tr("¿Olvidar?").to_string(),
                (false, _) => i18n::trf("Olvidar las {n}", &[("n", &n)]),
                (true, _) => i18n::trf("¿Olvidar las {n}?", &[("n", &n)]),
            };
            if opcion(ui, egui::RichText::new(texto).color(if armada { theme::red() } else { theme::txt2() })) {
                let ids: Vec<i64> = grupo.iter().map(|m| m.id).collect();
                pide = Some(if armada { PideFila::Olvidar(ids) } else { PideFila::Armar(clave.to_string(), ids) });
            }
        });
    }
    pide
}

/// Lo que se ve al desplegar una fila: de cada memoria del grupo, sus comandos
/// en letra de código y la respuesta pintada.
///
/// LA PROCEDENCIA, SOLO CUANDO NO ES LA NORMAL. La de turno devolvía un rótulo
/// vacío que se pintaba igual: un renglón en blanco por tarjeta, cinco en la
/// primera pantalla del operador. Es un fallo y no un dato, y se quita.
///
/// EN UN GRUPO, CADA MEMORIA LLEVA SUS ACCIONES. «⋯» actúa sobre la fila
/// entera —olvida todas, fija la más reciente—, y con solo eso no había forma
/// de borrar la #929 dejando la #930: la tarjeta de antes tenía su papelera y
/// su chincheta en cada una (revisión de la fase 3). Su borrado armado va por
/// `clave/id`, aparte del de la fila.
fn fila_desplegada(
    ui: &mut egui::Ui,
    clave: &str,
    grupo: &[&AgentMemory],
    armado: Option<&(String, Vec<i64>)>,
    detalle: bool,
    md: &mut egui_commonmark::CommonMarkCache,
) -> Option<PideFila> {
    let mut pide = None;
    egui::Frame::none()
        .inner_margin(egui::Margin { left: 10.0, right: 10.0, top: 4.0, bottom: 10.0 })
        .show(ui, |ui| {
            for (k, m) in grupo.iter().enumerate() {
                if k > 0 {
                    ui.add_space(6.0);
                    ui.separator();
                }
                if grupo.len() > 1 {
                    ui.label(egui::RichText::new(rel_time(m.created_at)).size(theme::FS_CAPTION).color(theme::faint()));
                }
                let (comandos, respuesta) = lucy_core::memories::partes(&m.content);
                for (c, ok) in &comandos {
                    let l = ui.add(
                        egui::Label::new(
                            egui::RichText::new(c)
                                .monospace()
                                .size(theme::FS_FOOTNOTE)
                                .color(if *ok { theme::txt2() } else { theme::amber() }),
                        )
                        .wrap(),
                    );
                    if !ok {
                        l.on_hover_text(i18n::tr("terminó con error"));
                    }
                }
                if !comandos.is_empty() {
                    ui.add_space(4.0);
                }
                let limpia = respuesta.replace("amp;nbsp;", " ").replace("&nbsp;", " ");
                CommonMarkViewer::new().show(ui, md, &limpia);
                let p = procedencia_dicha(&m.tags, &m.session_id);
                if !p.is_empty() {
                    ui.label(egui::RichText::new(p).size(theme::FS_CAPTION).color(theme::faint()));
                }
                if grupo.len() > 1 {
                    let suya = format!("{clave}/{}", m.id);
                    let armada = armado.is_some_and(|(k, ids)| *k == suya && ids == &[m.id]);
                    ui.horizontal(|ui| {
                        let boton = |ui: &mut egui::Ui, texto: &str, color: egui::Color32| {
                            ui.add(
                                egui::Button::new(egui::RichText::new(texto).size(theme::FS_FOOTNOTE).color(color))
                                    .small()
                                    .min_size(egui::vec2(0.0, theme::H_SM)),
                            )
                            .clicked()
                        };
                        if boton(ui, i18n::tr("Tener siempre presente"), theme::txt2()) {
                            pide = Some(PideFila::Fijar(m.id));
                        }
                        let (texto, color) = if armada {
                            (i18n::tr("¿Olvidar esta?"), theme::red())
                        } else {
                            (i18n::tr("Olvidar esta"), theme::txt2())
                        };
                        if boton(ui, texto, color) {
                            pide = Some(if armada { PideFila::Olvidar(vec![m.id]) } else { PideFila::Armar(suya, vec![m.id]) });
                        }
                    });
                }
                // EL VOCABULARIO DE LA BASE VUELVE CON EL DETALLE: el número, la
                // importancia, las etiquetas y subirla al núcleo. Es lo que
                // necesita quien depura el recuerdo, no quien lo consulta.
                if detalle {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("#{}", m.id)).small().weak());
                        let dots = "●".repeat(m.importance.clamp(1, 3) as usize);
                        ui.label(egui::RichText::new(dots).color(theme::importance_color(m.importance)).small())
                            .on_hover_text(i18n::tr(match m.importance {
                                i if i >= lucy_core::memories::FIJADA => "Fijada · entra en todos los prompts",
                                3 => "Importancia alta · se recuerda antes que las demás",
                                2 => "Importancia normal",
                                _ => "Importancia baja · la última en entrar si no cabe todo",
                            }));
                        for t in mem_tags(&m.tags) {
                            if tag_chip(ui, &t) {
                                pide = Some(PideFila::Filtrar(t.clone()));
                            }
                        }
                        if ui
                            .add(egui::Button::new(egui::RichText::new(i18n::tr("⬆ núcleo"))).small().min_size(egui::vec2(0.0, theme::H_SM)))
                            .on_hover_text(i18n::tr("súbelo al núcleo: entrará en todos los turnos"))
                            .clicked()
                        {
                            pide = Some(PideFila::AlNucleo(m.id));
                        }
                    });
                }
            }
        });
    pide
}

/// Una fila de «Siempre presente»: el texto, una nota opcional y los botones a
/// la derecha, el primero el de más a la derecha. Devuelve cuál se pulsó.
///
/// DE DERECHA A IZQUIERDA y el texto dentro de su propio reparto de izquierda a
/// derecha: así el botón mide lo que mide en cualquier idioma, el texto se
/// queda con el resto y se recorta, y no se pega al botón cuando es corto.
fn fila_presente(ui: &mut egui::Ui, texto: egui::RichText, nota: &str, botones: Vec<egui::RichText>) -> Option<usize> {
    let mut pulsado = None;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), theme::H_SM),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            for (k, boton) in botones.into_iter().enumerate() {
                if ui
                    .add(egui::Button::new(boton.size(theme::FS_FOOTNOTE)).small().min_size(egui::vec2(0.0, theme::H_SM)))
                    .clicked()
                {
                    pulsado = Some(k);
                }
            }
            if !nota.is_empty() {
                ui.label(egui::RichText::new(nota).size(theme::FS_CAPTION).color(theme::amber()));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(texto).truncate());
            });
        },
    );
    pulsado
}

impl App {
    /// Carga la lista de la pestaña si aún no se ha mirado. Al entrar y al
    /// recargar — nunca por frame.
    ///
    /// POR `de_la_base`: es lectura de la base al pintar, y una prueba que veda
    /// la máquina tiene que caer con el nombre de lo que se dejó sin dar.
    pub(crate) fn mem_carga(&mut self, t: MemTab) {
        match t {
            MemTab::Recuerda => {
                if self.mems_leer {
                    self.mems_leer = false;
                    self.mems = de_la_base("memories::navegar", load_memories);
                }
                if self.principios_l.is_none() {
                    self.principios_l = Some(de_la_base("principles::list", lucy_core::principles::list));
                }
                if self.nucleo_l.is_none() {
                    self.nucleo_l = Some(de_la_base("memory::nucleo", lucy_core::memory::nucleo));
                }
                if self.en_prompt_l.is_none() {
                    self.en_prompt_l = Some(de_la_base("insights::seleccion", lucy_core::insights::seleccion));
                }
                if self.mem_usadas.is_none() {
                    // UNA SEMANA, y todas las de la semana: la línea de arriba
                    // dice cuántas, y la sección enseña las cinco primeras.
                    let desde = ahora_epoch() - 7 * 86_400;
                    self.mem_usadas =
                        Some(de_la_base("memories::usadas_desde", || lucy_core::memories::usadas_desde(desde, 500)));
                }
                if self.docs_l.is_none() {
                    self.docs_l = Some(de_la_base("docs::list", lucy_core::docs::list));
                }
            }
            MemTab::Resumenes => {
                if self.cristales.is_none() {
                    self.cristales = Some(lucy_core::crystals::list(100));
                }
            }
            MemTab::Patrones => {
                if self.insights_l.is_none() || self.en_prompt_l.is_none() {
                    self.recarga_insights();
                }
            }
            MemTab::Documentos => {
                if self.docs_l.is_none() {
                    self.docs_l = Some(lucy_core::docs::list());
                }
            }
            MemTab::Mantenimiento => {
                if self.mant_info.is_none() {
                    self.mant_info = Some(
                        [
                            lucy_core::maintenance::CONSOLIDAR,
                            lucy_core::maintenance::INSIGHTS,
                            lucy_core::maintenance::PODA,
                        ]
                        .into_iter()
                        .map(|j| {
                            (
                                j,
                                lucy_core::maintenance::ultima(j),
                                lucy_core::maintenance::racha_en_blanco(j),
                            )
                        })
                        .collect(),
                    );
                }
            }
        }
    }

    /// «Lo que recuerda»: la pestaña de entrada de Memoria.
    ///
    /// ── LO QUE SE VEÍA ERA LA BASE, NO LO QUE RECUERDA ──────────────────────
    ///
    /// Medido el 26-nov-2026 con `cuanto_se_lee_al_abrir_la_memoria`, a
    /// 1075×983 y con memorias como las del operador: 58 formas de texto, cinco
    /// memorias legibles —cuatro títulos distintos, porque las cuatro primeras
    /// tarjetas eran dos pares repetidos— y 33 formas de vocabulario de la base:
    /// «#930», «auto», «●●», «○», «⬆ núcleo» y el contenido tal como se guarda.
    ///
    /// De arriba abajo: la búsqueda, una línea de resumen, «Siempre presente»
    /// (lo que entra en todos los turnos), «Usado hace poco», «Lo que ha
    /// aprendido» y «De tus conversaciones». Lo técnico vuelve con Ctrl+O.
    ///
    /// SIN «↻ RECARGAR»: al entrar en la pestaña o en la vista ya se relee todo
    /// (`entra_en_pestana_de_memoria`, `ir_a`). Y SIN «◈ SEMÁNTICA»: Intro ya la
    /// lanzaba, y el botón le quitaba al campo su ancho.
    pub(crate) fn mem_tab_recuerda(&mut self, ui: &mut egui::Ui) {
        let te = ui.add(
            egui::TextEdit::singleline(&mut self.mem_search)
                .hint_text(i18n::tr("Buscar en lo que recuerda — Intro busca por significado"))
                .desired_width(ui.available_width()),
        );
        let pedir_semantica = te.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !self.mem_search.trim().is_empty();
        self.mem_resultado_semantico(ui);

        // ── LA LÍNEA DE RESUMEN ─────────────────────────────────────────────
        //
        // En lugar de «105 de 105 memorias vivas», que es una cifra de la tabla
        // y no responde a nada que el operador pregunte. El recuento de vivas
        // vuelve con el detalle.
        let n = self.mems.as_ref().map_or(0, |v| v.len());
        let d = match &self.docs_l {
            Some(Ok(v)) => v.len(),
            _ => 0,
        };
        let mut resumen = i18n::trf(
            "Recuerda {n} cosas y ha leído {d} documentos.",
            &[("n", &n.to_string()), ("d", &d.to_string())],
        );
        if let Some(Ok(u)) = &self.mem_usadas {
            resumen.push(' ');
            resumen.push_str(&i18n::trf("En los últimos 7 días ha usado {u}.", &[("u", &u.len().to_string())]));
        }
        ui.add_space(2.0);
        ui.label(egui::RichText::new(resumen).size(theme::FS_FOOTNOTE).color(theme::txt3()));
        let q = self.mem_search.trim().to_lowercase();
        if self.detalle {
            if let Ok(mems) = &self.mems {
                let vivas = mems.iter().filter(|m| casa(m, &q)).count();
                ui.label(
                    egui::RichText::new(i18n::trf(
                        "{vivas} de {total} memorias vivas",
                        &[("vivas", &vivas.to_string()), ("total", &mems.len().to_string())],
                    ))
                    .small()
                    .weak(),
                );
            }
        }
        ui.add_space(4.0);

        let abierta = self.mem_abierta.clone();
        let armado = self.mem_olvido.clone();
        let detalle = self.detalle;
        let ver_todo = self.mem_ver_aprendido;
        let mut acciones: Vec<(String, PideFila)> = Vec::new();
        let mut cambiar_ver = false;
        egui::ScrollArea::vertical()
            .id_salt("mem-recuerda")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                // Lo que entra siempre va arriba de todo, y con la búsqueda se
                // aparta: lo que se busca son memorias.
                if q.is_empty() {
                    self.mem_siempre_presente(ui);
                }
                let md = &mut self.md_cache;
                let mems = match &self.mems {
                    Err(e) => {
                        ui.colored_label(theme::red(), format!("⚠ {e}"));
                        ui.label(
                            egui::RichText::new(i18n::tr(
                                "Abre Lucy al menos una vez para crear la DB, o corre desde el mismo usuario.",
                            ))
                            .weak(),
                        );
                        return;
                    }
                    Ok(v) => v,
                };
                let mut n_fila = 0usize;
                let mut pinta = |ui: &mut egui::Ui,
                                 clave: String,
                                 grupo: &[&AgentMemory],
                                 cuando: i64,
                                 veces: Option<String>,
                                 dos: bool| {
                    // Escalonadas: la lista se posa en vez de aparecer de golpe.
                    // Solo las seis primeras llevan retraso — ver `entrada_lista`.
                    let t = entrada_lista(ui.ctx(), egui::Id::new(("mem-fila", &clave)), n_fila);
                    n_fila += 1;
                    let ab = abierta.as_deref() == Some(clave.as_str());
                    // ARMADA SI BORRARÍA LO MISMO QUE SE ARMÓ: la clave de la fila
                    // y sus memorias, todas. Ver `mem_olvido`.
                    let ar = armado.as_ref().is_some_and(|(k, ids)| {
                        *k == clave && ids.len() == grupo.len() && grupo.iter().zip(ids).all(|(m, id)| m.id == *id)
                    });
                    let titulo = titulo_visible(grupo[0]);
                    ui.scope(|ui| {
                        ui.multiply_opacity(t);
                        if let Some(p) = fila_recuerdo(ui, &clave, grupo, &titulo, cuando, veces, dos, ab, ar, detalle) {
                            acciones.push((clave.clone(), p));
                        }
                        if ab {
                            if let Some(p) = fila_desplegada(ui, &clave, grupo, armado.as_ref(), detalle, md) {
                                acciones.push((clave.clone(), p));
                            }
                        }
                    });
                };
                // Cuántas son, si son más de una: la misma pregunta hecha N veces.
                let cuantas = |g: &[&AgentMemory]| {
                    (g.len() > 1).then(|| i18n::trf("{n} veces", &[("n", &g.len().to_string())]))
                };

                // ── CON BÚSQUEDA: lo que casa, sin secciones ────────────────
                if !q.is_empty() {
                    let casan = agrupa(mems.iter().filter(|m| casa(m, &q)));
                    if casan.is_empty() {
                        // «Todavía no hay ninguna» y «ninguna casa con lo que
                        // buscas» son cosas distintas: aquí es la segunda.
                        lista_vacia(ui, i18n::tr("Sin coincidencias."));
                    }
                    for g in &casan {
                        let dos = clase(g[0]) == Clase::Conversacion;
                        pinta(ui, format!("b:{}", g[0].id), g, g[0].created_at, cuantas(g), dos);
                    }
                    return;
                }
                if mems.is_empty() {
                    ui.add_space(GAP);
                    estado_vacio(
                        ui,
                        icons::Icon::Memory,
                        i18n::tr("Sin memorias todavía"),
                        i18n::tr(
                            "Lucy todavía no ha guardado ninguna memoria. Las \
                             apunta sola cuando algo le va a servir otro día.",
                        ),
                    );
                    return;
                }

                // Las fijadas ya salen en «Siempre presente».
                let sueltas = || mems.iter().filter(|m| m.importance < lucy_core::memories::FIJADA);
                let aprendido = agrupa(sueltas().filter(|m| clase(m) == Clase::Aprendido));
                let conversaciones = agrupa(sueltas().filter(|m| clase(m) == Clase::Conversacion));

                // ── USADO HACE POCO ─────────────────────────────────────────
                //
                // La respuesta más directa a «qué recuerda Lucy»: lo que ha
                // traído a sus turnos esta semana. Cinco, con la hora del último
                // uso. Sin `usadas_desde` —o sin ninguna en la semana— la sección
                // no se pinta: un rótulo sobre nada no dice nada.
                //
                // SON LOS GRUPOS DE SU SECCIÓN, Y SALEN AQUÍ EN LUGAR DE ALLÍ. Se
                // agrupaban aparte, solo con las usadas, y la misma pregunta
                // salía dos veces en la primera pantalla —arriba con [930] y
                // abajo con [930, 929]—: 16 filas y 11 títulos distintos, cuando
                // el estudio pedía 14 memorias legibles (revisión de la fase 3).
                // Una memoria sale una sola vez, como las fijadas, que no se
                // repiten debajo de «Siempre presente». Y el grupo es el
                // entero: desplegada, la fila enseña todas.
                //
                // LA HORA ES LA DEL ÚLTIMO USO DEL GRUPO y las veces son las de
                // `usadas_desde` sumadas: «2 veces» junto a «hace 18 h» se leía
                // como «usada dos veces», y era «dos memorias con este título».
                // `usadas_desde` las da de la más reciente a la más vieja, así
                // que la primera de cada grupo pone la hora.
                let mut arriba: Vec<(Clase, usize, i64, i64)> = Vec::new();
                if let Some(Ok(u)) = &self.mem_usadas {
                    for (id, cuando, veces) in u {
                        let donde = [(Clase::Aprendido, &aprendido), (Clase::Conversacion, &conversaciones)]
                            .into_iter()
                            .find_map(|(c, gs)| gs.iter().position(|g| g.iter().any(|m| m.id == *id)).map(|i| (c, i)));
                        let Some((c, i)) = donde else { continue };
                        match arriba.iter().position(|(c2, i2, _, _)| *c2 == c && *i2 == i) {
                            Some(k) => arriba[k].3 += veces,
                            None if arriba.len() < 5 => arriba.push((c, i, *cuando, *veces)),
                            None => {}
                        }
                    }
                }
                let de = |c: Clase| -> &Vec<Vec<&AgentMemory>> {
                    if c == Clase::Aprendido {
                        &aprendido
                    } else {
                        &conversaciones
                    }
                };
                if !arriba.is_empty() {
                    rotulo_de_seccion(ui, i18n::tr("Usado hace poco"), None);
                    for &(c, i, cuando, veces) in &arriba {
                        let g = &de(c)[i];
                        let usada = if veces == 1 {
                            i18n::tr("usada 1 vez").to_string()
                        } else {
                            i18n::trf("usada {n} veces", &[("n", &veces.to_string())])
                        };
                        pinta(ui, format!("u:{}", g[0].id), g, cuando, Some(usada), false);
                    }
                }
                let abajo = |c: Clase| -> Vec<&Vec<&AgentMemory>> {
                    de(c)
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !arriba.iter().any(|(c2, i2, _, _)| *c2 == c && i2 == i))
                        .map(|(_, g)| g)
                        .collect()
                };
                let aprendido = abajo(Clase::Aprendido);
                let conversaciones = abajo(Clase::Conversacion);

                // ── LO QUE HA APRENDIDO ─────────────────────────────────────
                //
                // Un renglón por lección y cinco a la vista: son frases cortas
                // que se leen de una pasada, y diecisiete seguidas empujarían
                // las conversaciones fuera de la primera pantalla. La cuenta es
                // la de lo que hay debajo del rótulo, sin las que subieron a
                // «Usado hace poco».
                if !aprendido.is_empty() {
                    rotulo_de_seccion(ui, i18n::tr("Lo que ha aprendido"), Some(aprendido.len()));
                    let cuantas_hay = if ver_todo { aprendido.len() } else { aprendido.len().min(5) };
                    for g in &aprendido[..cuantas_hay] {
                        pinta(ui, format!("a:{}", g[0].id), g, g[0].created_at, cuantas(g), false);
                    }
                    if aprendido.len() > 5 {
                        let texto = if ver_todo {
                            i18n::tr("Ver menos").to_string()
                        } else {
                            i18n::trf("Ver las {n}", &[("n", &aprendido.len().to_string())])
                        };
                        let enlace = egui::Button::new(
                            egui::RichText::new(texto).size(theme::FS_FOOTNOTE).color(theme::acc()),
                        );
                        if ui.add(enlace.frame(false).min_size(egui::vec2(0.0, theme::H_SM))).clicked() {
                            cambiar_ver = true;
                        }
                    }
                }

                // ── DE TUS CONVERSACIONES ───────────────────────────────────
                if !conversaciones.is_empty() {
                    rotulo_de_seccion(ui, i18n::tr("De tus conversaciones"), Some(conversaciones.len()));
                    for g in &conversaciones {
                        pinta(ui, format!("c:{}", g[0].id), g, g[0].created_at, cuantas(g), true);
                    }
                }
            });

        // ── Fuera del préstamo de `self.mems` ───────────────────────────────
        if cambiar_ver {
            self.mem_ver_aprendido = !self.mem_ver_aprendido;
        }
        for (clave, p) in acciones {
            match p {
                PideFila::Abrir => {
                    self.mem_abierta = if self.mem_abierta.as_deref() == Some(clave.as_str()) { None } else { Some(clave) };
                }
                PideFila::Fijar(id) => {
                    match a_la_base(&format!("memories::set_pinned {id} true"), || lucy_core::memories::set_pinned(id, true)) {
                        Ok(()) => self.mems_leer = true,
                        Err(e) => self.mems = Err(e),
                    }
                }
                PideFila::Armar(k, ids) => self.mem_olvido = Some((k, ids)),
                PideFila::Olvidar(ids) => {
                    self.mem_olvido = None;
                    self.mem_abierta = None;
                    for id in ids {
                        if let Err(e) = a_la_base(&format!("memories::delete {id}"), || lucy_core::memories::delete(id)) {
                            self.mems = Err(e);
                            break;
                        }
                    }
                    if self.mems.is_ok() {
                        self.mems_leer = true;
                    }
                }
                // El filtro por texto ya casa contra las etiquetas: pulsar una
                // es escribirla.
                PideFila::Filtrar(t) => self.mem_search = t,
                PideFila::AlNucleo(id) => {
                    let m = self.mems.as_ref().ok().and_then(|v| v.iter().find(|m| m.id == id)).cloned();
                    if let Some(m) = m {
                        // En `context`, que es la sección de vida media más
                        // corta: lo que sube de una memoria es lo que está
                        // pasando ahora, y si sigue siendo verdad dentro de dos
                        // meses el operador ya lo habrá movido o fijado.
                        let clave = titulo_visible(&m);
                        match a_la_base(&format!("memory::pon context:{clave} true"), || {
                            lucy_core::memory::pon("context", &clave, &m.content, true)
                        }) {
                            Ok(()) => self.nucleo_l = None,
                            Err(e) => self.nucleo_l = Some(Err(e)),
                        }
                    }
                }
            }
        }
        if pedir_semantica {
            self.run_semantic_search();
        }
    }

    /// El resultado de la búsqueda por significado, encima de la lista.
    ///
    /// Se enseña ENCIMA del filtro de texto, no en su lugar: son dos preguntas
    /// distintas. «Filtrar» busca una palabra que recuerdas; «semántica» busca
    /// un tema que no sabes cómo escribiste.
    fn mem_resultado_semantico(&self, ui: &mut egui::Ui) {
        let Some(res) = &self.sem_result else { return };
        match res {
            Err(e) => {
                ui.add_space(4.0);
                ui.colored_label(theme::amber(), format!("⚠ {e}"));
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "La búsqueda semántica necesita Ollama con un modelo de \
                         embeddings (ollama pull nomic-embed-text).",
                    ))
                    .small()
                    .color(theme::txt3()),
                );
            }
            Ok((hits, notes)) => {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(i18n::trf("{n} por similitud", &[("n", &hits.len().to_string())]))
                        .small()
                        .color(theme::acc()),
                );
                // Las filas descartadas se DICEN. Enseñar menos resultados sin
                // explicar por qué es el fallo que este proyecto lleva
                // persiguiendo toda la semana.
                for n in notes {
                    ui.label(egui::RichText::new(format!("⚠ {n}")).small().color(theme::amber()));
                }
                for h in hits {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.0}%", h.score * 100.0))
                                    .small()
                                    // Un parecido NO es un uso: en la paleta de
                                    // uso, más es peor, y aquí más es mejor.
                                    // Pintaba de rojo justo los aciertos buenos.
                                    .color(theme::match_color(h.score)),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(texto_llano(&h.text)).color(theme::txt2()),
                                )
                                .truncate(),
                            );
                        });
                    });
                }
                ui.separator();
            }
        }
    }

    /// «Siempre presente»: lo que entra en todos los turnos, venga o no al caso.
    ///
    /// ── ERAN DOS PESTAÑAS Y UNA ETIQUETA ────────────────────────────────────
    ///
    /// Los principios, los hechos del núcleo, las memorias fijadas y los
    /// patrones que `insights::seleccion` mete en el prompt son la MISMA cosa
    /// para quien los mira: lo que Lucy tiene en cuenta siempre. Estaban en
    /// Principios, en Núcleo, en una chincheta de cada tarjeta y en «· en uso»
    /// dentro de Patrones; en la máquina del operador las dos pestañas abrían
    /// vacías y no había nada fijado.
    ///
    /// «AÑADIR» ESCRIBE UN PRINCIPIO (decisión M2 del estudio): es una frase, que
    /// es como el operador lo piensa. El hecho del núcleo con su sección, su
    /// clave y su valor queda para el detalle (Ctrl+O), y es también donde se
    /// corrige uno: escribirlo con la misma sección y clave lo SUSTITUYE.
    ///
    /// EL DUEÑO ES EL OPERADOR: esto es lo único que Lucy afirma sin haberlo
    /// comprobado en el turno, así que una frase inventada aquí se repite en cada
    /// petición durante meses. El modelo propone por donde ya proponía —una
    /// memoria recordada— y de ahí se sube con «Tener siempre presente».
    fn mem_siempre_presente(&mut self, ui: &mut egui::Ui) {
        rotulo_de_seccion(ui, i18n::tr("Siempre presente"), None);
        let detalle = self.detalle;
        let armado = self.mem_confirm;
        let nuc_armado = self.nuc_confirm.clone();
        let mut hay = 0usize;
        let mut armar: Option<(FilaMem, i64)> = None;
        let mut quitar_principio: Option<i64> = None;
        let mut encender: Option<(i64, bool)> = None;
        let mut armar_hecho: Option<String> = None;
        let mut quitar_hecho: Option<String> = None;
        let mut fijar_hecho: Option<(String, bool)> = None;
        let mut vigente: Option<String> = None;
        let mut soltar: Option<i64> = None;
        let boton = |armada: bool| {
            if armada {
                egui::RichText::new(i18n::tr("¿Quitar?")).color(theme::red())
            } else {
                egui::RichText::new(i18n::tr("Quitar")).color(theme::txt3())
            }
        };

        // ── Los principios ──────────────────────────────────────────────────
        let mut activos = 0usize;
        match &self.principios_l {
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) => {
                activos = v.iter().filter(|p| p.activo).count();
                // Los apagados, solo con el detalle: no entran, así que no son
                // «siempre presentes». Encenderlos es cosa de quien depura.
                for p in v.iter().filter(|p| p.activo || detalle) {
                    hay += 1;
                    ui.horizontal(|ui| {
                        if detalle {
                            let mut on = p.activo;
                            // UNA CASILLA SIN TEXTO ES UN ICONO, y su suelo es
                            // H_MD: la de egui mide `interact_size.y`, 24. La
                            // guardia no la veía: miraba el rol y no lo pintado,
                            // y nunca pintaba principios con el detalle (revisión
                            // final, hallazgos 12 y 20). En un `scope`, o los
                            // botones con texto de la fila crecerían con ella.
                            let cambia = ui
                                .scope(|ui| {
                                    ui.spacing_mut().interact_size.y = theme::H_MD;
                                    ui.checkbox(&mut on, "").changed()
                                })
                                .inner;
                            if cambia {
                                encender = Some((p.id, on));
                            }
                        }
                        let texto = egui::RichText::new(&p.regla).color(theme::txt2());
                        let armada = armado == Some((FilaMem::Principio, p.id));
                        let texto = if p.activo { texto } else { texto.weak().strikethrough() };
                        if fila_presente(ui, texto, "", vec![boton(armada)]).is_some() {
                            if armada {
                                quitar_principio = Some(p.id);
                            } else {
                                armar = Some((FilaMem::Principio, p.id));
                            }
                        }
                    });
                }
            }
            None => {}
        }

        // ── Los hechos del núcleo ───────────────────────────────────────────
        match &self.nucleo_l {
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) => {
                for f in v {
                    hay += 1;
                    // LO QUE LE PASA, SOLO CUANDO NO ES LO NORMAL, con la misma
                    // regla que la procedencia: «en el prompt» lo dirían todos.
                    // Es la diferencia entre «Lucy no lo sabe» y «Lucy ya no se
                    // lo cree».
                    let score = f.decay_score.unwrap_or(1.0);
                    let nota = if decaimiento(score) == "en el prompt" { "" } else { i18n::tr(decaimiento(score)) };
                    ui.horizontal(|ui| {
                        // FIJADO ES LO QUE DECIDE SI CADUCA: un hecho suelto
                        // deja de inyectarse cuando envejece, sin decir nada.
                        // Con el detalle, porque es la mecánica de la base.
                        if detalle {
                            let pin = if f.pinned { "📌" } else { "◦" };
                            if ui
                                .add(egui::Button::new(egui::RichText::new(pin).small()).min_size(egui::vec2(ICONO_H, ICONO_H)))
                                .on_hover_text(i18n::tr(if f.pinned { "fijado · no caduca" } else { "caduca por su sección" }))
                                .clicked()
                            {
                                fijar_hecho = Some((f.id.clone(), !f.pinned));
                            }
                        }
                        let texto = if detalle {
                            format!("[{}] {}: {}", f.section, f.key, f.value)
                        } else {
                            format!("{}: {}", f.key, f.value)
                        };
                        let armada = nuc_armado.as_deref() == Some(f.id.as_str());
                        // EL REMEDIO, AL LADO DE LA NOTA QUE LO PIDE. «Fuera del
                        // prompt» salía en la vista normal y lo único a mano era
                        // «Quitar»: la chincheta que lo arregla es del detalle
                        // (revisión de la fase 3). «Sigue siendo verdad» le
                        // vuelve a contar el plazo desde hoy SIN FIJARLO —fijar
                        // es «no caduca nunca», y eso es otra decisión, la del
                        // detalle—. Un hecho fijado no envejece, así que la nota
                        // solo sale en los sueltos.
                        let mut botones = vec![boton(armada)];
                        if !nota.is_empty() {
                            botones.push(egui::RichText::new(i18n::tr("Sigue siendo verdad")).color(theme::txt2()));
                        }
                        match fila_presente(ui, egui::RichText::new(texto).color(theme::txt2()), nota, botones) {
                            Some(0) if armada => quitar_hecho = Some(f.id.clone()),
                            Some(0) => armar_hecho = Some(f.id.clone()),
                            Some(_) => vigente = Some(f.id.clone()),
                            None => {}
                        }
                    });
                }
            }
            None => {}
        }

        // ── Las memorias fijadas ────────────────────────────────────────────
        if let Ok(mems) = &self.mems {
            for m in mems.iter().filter(|m| m.importance >= lucy_core::memories::FIJADA) {
                hay += 1;
                if fila_presente(
                    ui,
                    egui::RichText::new(titulo_visible(m)).color(theme::txt2()),
                    "",
                    vec![egui::RichText::new(i18n::tr("Dejar de tener presente")).color(theme::txt3())],
                )
                .is_some()
                {
                    soltar = Some(m.id);
                }
            }
        }

        // ── Los patrones en uso ─────────────────────────────────────────────
        //
        // Sin botón: descartar un patrón es decir «esto es falso», y eso se
        // hace en Patrones, con el detalle, donde se ve en qué se basa.
        if let Some(v) = &self.en_prompt_l {
            for (_, t) in v {
                hay += 1;
                ui.add_sized(
                    egui::vec2(ui.available_width(), theme::H_SM),
                    egui::Label::new(egui::RichText::new(t).color(theme::txt2())).truncate(),
                );
            }
        }

        if hay == 0 {
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Nada todavía. Lo que añadas aquí lo tendrá en cuenta en todas las conversaciones.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::txt3()),
            );
            ui.add_space(4.0);
        }
        // EL TOPE SE DICE: por encima de él, los principios que sobren no entran
        // en el prompt, y nada más lo avisaría.
        //
        // Y DICE LO QUE SE PUEDE HACER DESDE DONDE SE LEE. La casilla de
        // apagar es del detalle —un apagado no entra, así que no es «siempre
        // presente», y sin el detalle no se vería para volver a encenderlo—, y
        // el aviso decía «Apaga los que ya no manden» también sin él, donde no
        // hay ninguna casilla (revisión de la fase 3).
        if activos >= lucy_core::principles::MAX_ACTIVOS {
            let v = [
                ("activos", activos.to_string()),
                ("caben", lucy_core::principles::MAX_ACTIVOS.to_string()),
            ];
            let v: Vec<(&str, &str)> = v.iter().map(|(k, x)| (*k, x.as_str())).collect();
            ui.label(
                egui::RichText::new(if detalle {
                    i18n::trf(
                        "Hay {activos} activos y en el prompt entran {caben}: los que \
                         sobren no se aplican. Apaga los que ya no manden.",
                        &v,
                    )
                } else {
                    i18n::trf(
                        "Hay {activos} activos y en el prompt entran {caben}: los que \
                         sobren no se aplican. Quita los que ya no manden, o apágalos con Ctrl+O.",
                        &v,
                    )
                })
                .small()
                .color(theme::amber()),
            );
        }

        // ── Añadir un principio ─────────────────────────────────────────────
        let mut nuevo: Option<String> = None;
        ui.horizontal(|ui| {
            let te = ui
                .add(
                    egui::TextEdit::singleline(&mut self.princ_nueva)
                        .hint_text(i18n::tr("p. ej.: en producción, avisa antes de reiniciar un servicio"))
                        .desired_width((ui.available_width() - 110.0).max(120.0)),
                )
                // Lo que explicaba la pestaña de Principios, donde se escribe uno.
                .on_hover_text(i18n::tr(
                    "Un principio entra en TODOS los turnos, venga o no al caso — su valor está \
                     justo en los turnos donde a nadie se le habría ocurrido recordarlo. Por eso \
                     son pocos.",
                ));
            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(i18n::tr("＋ Añadir")).clicked() || enter) && !self.princ_nueva.trim().is_empty() {
                nuevo = Some(self.princ_nueva.trim().to_string());
            }
        });
        if let Some(regla) = nuevo {
            match de_la_base("principles::add", || lucy_core::principles::add("", &regla, None)) {
                Ok(_) => {
                    self.princ_nueva.clear();
                    self.principios_l = None;
                }
                Err(e) => self.principios_l = Some(Err(e)),
            }
        }

        // ── Con el detalle: un hecho del núcleo, con su sección ─────────────
        if detalle {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Lo que Lucy da por sabido en todos los turnos. Lo escribe el operador: el \
                     modelo solo propone, recordando.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
            let mut poner = false;
            ui.horizontal(|ui| {
                let ancho = ((ui.available_width() - 110.0) / 3.0).max(60.0);
                ui.add(egui::TextEdit::singleline(&mut self.nuc_nuevo.0).hint_text(i18n::tr("sección")).desired_width(ancho));
                ui.add(egui::TextEdit::singleline(&mut self.nuc_nuevo.1).hint_text(i18n::tr("clave")).desired_width(ancho));
                let te = ui.add(egui::TextEdit::singleline(&mut self.nuc_nuevo.2).hint_text(i18n::tr("valor")).desired_width(ancho));
                let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                poner = ui.button(i18n::tr("＋ Añadir")).clicked() || enter;
            });
            if poner {
                let (s, k, v) = self.nuc_nuevo.clone();
                // CORREGIR UN HECHO NO LO FIJA. Escribir la misma sección y clave
                // lo sustituye —es la forma de corregirlo desde que no se edita
                // en línea—, y esto pasaba siempre `true`: corregir el proxy lo
                // dejaba sin caducar sin que nadie lo pidiera. La edición en
                // línea que se quitó conservaba `f.pinned`, y eso se conserva.
                // Uno NUEVO sí nace fijado, como nacía antes: lo escribe el
                // operador a propósito. La comparación recorta como `pon`.
                let fijado = match &self.nucleo_l {
                    Some(Ok(v)) => v
                        .iter()
                        .find(|f| f.section == s.trim() && f.key == k.trim())
                        .is_none_or(|f| f.pinned),
                    _ => true,
                };
                match a_la_base(&format!("memory::pon {}:{} {fijado}", s.trim(), k.trim()), || {
                    lucy_core::memory::pon(&s, &k, &v, fijado)
                }) {
                    Ok(()) => {
                        self.nuc_nuevo = (String::new(), String::new(), String::new());
                        self.nucleo_l = None;
                    }
                    // El error se enseña donde se mira la lista: es donde está
                    // el hueco que acaba de quedar sin llenar.
                    Err(e) => self.nucleo_l = Some(Err(e)),
                }
            }
        }

        // ── Fuera de los préstamos ──────────────────────────────────────────
        if let Some(a) = armar {
            self.mem_confirm = Some(a);
        }
        if let Some(id) = quitar_principio {
            self.mem_confirm = None;
            if let Err(e) = a_la_base(&format!("principles::delete {id}"), || lucy_core::principles::delete(id)) {
                self.principios_l = Some(Err(e));
            } else {
                self.principios_l = None;
            }
        }
        if let Some((id, on)) = encender {
            let _ = a_la_base(&format!("principles::set_enabled {id} {on}"), || lucy_core::principles::set_enabled(id, on));
            self.principios_l = None;
        }
        if let Some(id) = armar_hecho {
            self.nuc_confirm = Some(id);
        }
        if let Some(id) = quitar_hecho {
            self.nuc_confirm = None;
            match a_la_base(&format!("memory::quita {id}"), || lucy_core::memory::quita(&id)) {
                Ok(()) => self.nucleo_l = None,
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        // `fija` reescribe la marca Y LA FECHA (`updated_at`, lucy-core
        // memory.rs): con `false` sobre un hecho suelto, el plazo vuelve a
        // empezar hoy y la marca no cambia.
        let vigente = vigente.map(|id| (id, false));
        if let Some((id, on)) = fijar_hecho.or(vigente) {
            match a_la_base(&format!("memory::fija {id} {on}"), || lucy_core::memory::fija(&id, on)) {
                Ok(()) => self.nucleo_l = None,
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        if let Some(id) = soltar {
            match a_la_base(&format!("memories::set_pinned {id} false"), || lucy_core::memories::set_pinned(id, false)) {
                Ok(()) => self.mems_leer = true,
                Err(e) => self.mems = Err(e),
            }
        }
        ui.add_space(4.0);
    }

    pub(crate) fn mem_tab_cristales(&mut self, ui: &mut egui::Ui) {
        // MEDIDO: esta cabecera pedía 790 px pasara lo que pasara. Con la
        // ventana a 520 se salía por 270, y con ella se iba el ancho del
        // contenido del `ScrollArea` de más abajo — el mismo mecanismo que
        // rompía los títulos de los cristales.
        //
        // La frase va DEBAJO del botón y no a su lado. En un `horizontal` un
        // `Label` no parte, así que ponerla ahí obliga a elegir entre truncar una
        // explicación —que entonces no explica— o dejar que empuje. Debajo
        // envuelve, que es lo que hace la prosa.
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.cristales = Some(lucy_core::crystals::list(100));
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(i18n::tr(
                "Cada resumen es una sesión destilada. Se escriben solos al cerrar turnos; \
                 sus lecciones ya son memorias y sobreviven aunque borres el resumen.",
            ))
            .size(theme::FS_FOOTNOTE)
            .color(theme::faint()),
        );
        ui.add_space(4.0);
        let mut borrar: Option<i64> = None;
        let mut armar: Option<i64> = None;
        let confirmado = self.mem_confirm;
        match &self.cristales {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Todavía no hay ninguno. Salen solos: una conversación con al menos \
                         cuatro turnos y tres comandos o lecturas se destila al cerrar el turno.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for c in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            // EL ANCHO SE REPARTE ANTES DE DIBUJAR NADA, que es
                            // el patrón que ya usa `fila` y por el mismo motivo.
                            //
                            // Aquí había un `ui.label` con la narrativa entera
                            // dentro de un `ui.horizontal`, y un `Label` en un
                            // horizontal HEREDA «no partas»: crecía hasta donde
                            // hiciera falta. Con una narrativa de dos líneas, el
                            // título se salía por el borde derecho de la ventana
                            // y empujaba fuera el botón de borrar y la hora.
                            //
                            // Y NO SE QUEDABA AHÍ. Ese desbordamiento infla el
                            // ancho del CONTENIDO del `ScrollArea`, y ese ancho
                            // persiste al fotograma siguiente: a partir de
                            // entonces `available_width()` viene inflado para
                            // todo lo de dentro, así que los hitos y las
                            // lecciones —que sí envuelven— envolvían a un ancho
                            // mayor que la ventana y también se salían. Un solo
                            // desborde envenenaba la lista entera, que es lo que
                            // se veía en el pantallazo: los cuatro cristales
                            // cortados por la misma vertical.
                            let total = ui.available_width();
                            let w_der = 96.0;
                            let w_tit = (total - w_der - GAP).max(160.0);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(w_tit, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&c.narrativa).strong().family(theme::familia(theme::Peso::Fuerte)),
                                            )
                                            .wrap(),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado == Some((FilaMem::Resumen, c.id));
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(c.id);
                                            } else {
                                                armar = Some(c.id);
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(rel_time(c.creado)).small().weak(),
                                        );
                                    },
                                );
                            });
                            for h in &c.hitos {
                                ui.label(
                                    egui::RichText::new(format!("· {h}"))
                                        .small()
                                        .color(theme::txt2()),
                                );
                            }
                            for l in &c.lecciones {
                                ui.label(
                                    egui::RichText::new(format!("→ {l}"))
                                        .small()
                                        .color(theme::acc()),
                                );
                            }
                            if !c.archivos.is_empty() {
                                ui.label(
                                    egui::RichText::new(c.archivos.join(" · "))
                                        .size(theme::FS_CAPTION)
                                        .color(theme::txt3()),
                                );
                            }
                            ui.label(
                                egui::RichText::new(i18n::trf(
                                    "#{id} · sesión {sesion} · {chars} caracteres leídos",
                                    &[
                                        ("id", &c.id.to_string()),
                                        ("sesion", &c.session_id),
                                        ("chars", &c.caracteres.to_string()),
                                    ],
                                ))
                                .size(theme::FS_CAPTION)
                                .weak(),
                            );
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.mem_confirm = Some((FilaMem::Resumen, id));
        }
        if let Some(id) = borrar {
            self.mem_confirm = None;
            match lucy_core::crystals::delete(id) {
                Ok(()) => self.cristales = Some(lucy_core::crystals::list(100)),
                Err(e) => self.cristales = Some(Err(e)),
            }
        }
    }

    pub(crate) fn mem_tab_insights(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.recarga_insights();
            }
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Un patrón es lo que se repite entre memorias que nadie escribió juntas. \
                     Reencontrarlo lo refuerza: la confianza sube con cada vez.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
        });
        // LOS QUE EL OPERADOR HA DESMENTIDO. Es la única señal de que la
        // destilación está produciendo basura: las filas descartadas
        // desaparecen de la lista por definición, así que sin este contador un
        // corpus que genera diez perogrulladas por semana se ve exactamente
        // igual que uno que genera un patrón bueno al mes. Si sube deprisa, lo
        // que hay que tocar es el agrupado (`MIN_PARECIDO`, `MIN_GRUPO`), no
        // seguir descartando a mano.
        let n_desc = self.insights_desc;
        if n_desc > 0 {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(if n_desc == 1 {
                    i18n::tr("1 patrón descartado — no volverá").to_string()
                } else {
                    i18n::trf(
                        "{n} patrones descartados — no volverán",
                        &[("n", &n_desc.to_string())],
                    )
                })
                .size(theme::FS_CAPTION)
                .color(theme::faint()),
            )
            .on_hover_text(i18n::tr(
                "Un patrón descartado deja su huella puesta, así que la reflexión de cada noche \
                 no puede volver a darlo de alta. Si este número sube deprisa, lo que falla es el \
                 agrupado, no los patrones.",
            ));
        }
        ui.add_space(4.0);
        let mut borrar: Option<i64> = None;
        let mut armar: Option<i64> = None;
        let confirmado = self.mem_confirm;
        match &self.insights_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Todavía no hay ninguno. Hacen falta al menos cuatro memorias del mismo \
                         asunto con más de cinco días — la reflexión corre sola cada día, o \
                         desde Mantenimiento → Reflexionar ahora.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                // CUÁLES ESTÁN DIRIGIENDO A LUCY AHORA MISMO. De los cien que
                // lista el panel, solo los primeros que pasan el listón entran
                // en el prompt de cada turno; el resto está guardado y callado.
                // Sin la marca, el operador que ve un patrón equivocado no sabe
                // si está corrigiendo algo que importa o borrando una fila que
                // no se manda — y desde que los insights llegan al prompt, esa
                // diferencia es la que hace útil el botón de borrar.
                //
                // Sale de `seleccion`, la misma función que monta el bloque, para
                // que el panel no pueda señalar unos y el prompt llevar otros.
                // LEÍDA AL ENTRAR Y NO AL PINTAR: aquí era una consulta a la base
                // en cada fotograma, sesenta por segundo con la pestaña abierta.
                let en_prompt: std::collections::HashSet<i64> =
                    self.en_prompt_l.iter().flatten().map(|(id, _)| *id).collect();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for i in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{:.0}%", i.confianza * 100.0))
                                        .strong().family(theme::familia(theme::Peso::Fuerte))
                                        .color(theme::match_color(i.confianza as f32)),
                                );
                                if en_prompt.contains(&i.id) {
                                    ui.label(
                                        egui::RichText::new(i18n::tr("· en uso"))
                                            .small()
                                            .color(theme::acc()),
                                    )
                                    .on_hover_text(i18n::tr(
                                        "Este patrón viaja en el prompt de cada turno. Bórralo si \
                                         está equivocado.",
                                    ));
                                }
                                ui.label(egui::RichText::new(&i.contenido).color(theme::txt2()));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado == Some((FilaMem::Patron, i.id));
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(i.id);
                                            } else {
                                                armar = Some(i.id);
                                            }
                                        }
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if i.refuerzos == 1 {
                                        i18n::tr("visto 1 vez").to_string()
                                    } else {
                                        i18n::trf("visto {n} veces", &[("n", &i.refuerzos.to_string())])
                                    })
                                    .small()
                                    .weak(),
                                );
                                ui.label(
                                    egui::RichText::new(i18n::trf("{n} memorias detrás", &[("n", &i.fuentes.to_string())]))
                                        .small()
                                        .weak(),
                                );
                                if !i.conceptos.is_empty() {
                                    ui.label(
                                        egui::RichText::new(i.conceptos.join(" · "))
                                            .small()
                                            .color(theme::blue()),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(rel_time(i.actualizado)).small().weak(),
                                );
                            });
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.mem_confirm = Some((FilaMem::Patron, id));
        }
        if let Some(id) = borrar {
            self.mem_confirm = None;
            // DESCARTAR Y NO BORRAR. Lo que el operador quiere decir con este
            // botón es «este patrón es falso», y borrar la fila no lo conseguía:
            // sin ella no había choque de huella, así que la pasada de
            // mantenimiento de esa misma noche destilaba el mismo grupo de
            // memorias y lo volvía a meter a 0,50 como si fuera nuevo. Desde
            // que los insights llegan al prompt, eso es un patrón desmentido
            // dirigiendo cada turno otra vez.
            match lucy_core::insights::descarta(id) {
                Ok(()) => self.recarga_insights(),
                Err(e) => self.insights_l = Some(Err(e)),
            }
        }
    }

    pub(crate) fn mem_tab_documentos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let ingiriendo = self.doc_rx.is_some();
            if ui
                .add_enabled(
                    !ingiriendo,
                    egui::Button::new(i18n::tr(if ingiriendo { "Ingiriendo…" } else { "＋ Ingerir documento" })),
                )
                .clicked()
            {
                // El diálogo es MODAL del sistema: bloquea este hilo mientras
                // está abierto, igual que el de adjuntos. Aceptable porque lo
                // abre un clic — no pasa solo.
                if let Some(ruta) = rfd::FileDialog::new()
                    .add_filter("Documentos", &{
                        let mut exts: Vec<&str> = vec!["pdf"];
                        exts.extend_from_slice(lucy_core::docs::TEXTO_PLANO);
                        exts
                    })
                    .pick_file()
                {
                    self.doc_stop =
                        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let stop = self.doc_stop.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        lucy_core::docs::ingest(&ruta, &tx, &stop);
                    });
                    self.doc_rx = Some(rx);
                    self.doc_estado = Some((i18n::tr("Extrayendo texto…").into(), false));
                }
            }
            if ingiriendo && ui.button(i18n::tr("Cancelar")).clicked() {
                self.doc_stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.docs_l = Some(lucy_core::docs::list());
            }
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Lo ingerido alimenta el recuerdo y a pdf_search. Los secretos se \
                     redactan al entrar.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
        });
        if let Some((linea, es_error)) = &self.doc_estado {
            ui.label(
                egui::RichText::new(linea)
                    .size(theme::FS_FOOTNOTE)
                    .color(if *es_error { theme::red() } else { theme::amber() }),
            );
        }
        ui.add_space(4.0);
        let mut borrar: Option<String> = None;
        let mut armar: Option<String> = None;
        let confirmado = self.doc_confirm.clone();
        match &self.docs_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Ningún documento todavía. Un manual ingerido contesta preguntas sin \
                         que nadie lo mencione — es la fuente principal de la memoria.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for d in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&d.nombre).strong().family(theme::familia(theme::Peso::Fuerte)));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado.as_deref() == Some(d.id.as_str());
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(d.id.clone());
                                            } else {
                                                armar = Some(d.id.clone());
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(rel_time(d.creado)).small().weak(),
                                        );
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(i18n::trf(
                                        "{n} trozos",
                                        &[("n", &d.trozos.to_string())],
                                    ))
                                        .small()
                                        .weak(),
                                );
                                // MENOS VECTORES QUE TROZOS SE DICE EN ÁMBAR: ese
                                // documento solo se encuentra por palabras, y si
                                // nadie lo ve, «Lucy no encuentra el manual» no
                                // tiene diagnóstico.
                                if d.vectorizados < d.trozos {
                                    ui.label(
                                        egui::RichText::new(i18n::trf(
                                            "{con} de {total} con vector — el resto solo \
                                             se encuentra por palabras",
                                            &[
                                                ("con", &d.vectorizados.to_string()),
                                                ("total", &d.trozos.to_string()),
                                            ],
                                        ))
                                        .small()
                                        .color(theme::amber()),
                                    );
                                } else {
                                    ui.label(
                                        egui::RichText::new(i18n::tr("buscable por significado"))
                                            .small()
                                            .color(theme::acc()),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(&d.ruta)
                                        .size(theme::FS_CAPTION)
                                        .color(theme::txt3()),
                                );
                            });
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.doc_confirm = Some(id);
        }
        if let Some(id) = borrar {
            self.doc_confirm = None;
            match lucy_core::docs::delete(&id) {
                Ok(()) => self.docs_l = Some(lucy_core::docs::list()),
                Err(e) => self.docs_l = Some(Err(e)),
            }
        }
    }

        pub(crate) fn mem_tab_mantenimiento(&mut self, ui: &mut egui::Ui) {
            let corriendo = self.mant_rx.is_some();
            let mut forzar: Option<&'static str> = None;
            // CON SCROLL, COMO LAS OTRAS CINCO. Ésta era la única de las seis
            // pestañas de Memoria sin él, y no se notaba porque en español, con la
            // ventana ancha y las dos pasadas saliendo bien, cabe justo.
            //
            // Deja de caber en cuanto pasa cualquiera de estas: una nota de
            // `Cifras::Fallo`, que guarda el mensaje de error ENTERO y envuelve a
            // varias líneas; una nota vieja por `Cifras::Prosa`, que es texto libre;
            // el aviso de racha en blanco en los dos trabajos; o el alemán, que
            // alarga cada línea. Sin scroll, lo que se sale del panel no está
            // recortado: está fuera del alcance, y no hay forma de llegar a ello.
            //
            // `auto_shrink` a falso en los dos ejes, igual que las hermanas: sin eso
            // el área encoge al contenido y el ancho que calcula la fila de arriba
            // baila entre pintadas.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // LO QUE HAY, ANTES DE LO QUE SE LE HACE: el recuento dice sobre qué
            // van a correr los trabajos de debajo. La frase de los plazos baja
            // con ellos, que es de lo que habla.
            self.mem_en_disco(ui);
            ui.add_space(GAP_SECCION);
            ui.label(
                // Traducida a los cinco idiomas desde que se escribió la pantalla, y
                // sin usar: faltaba el `tr`.
                egui::RichText::new(i18n::tr(
                    "Los dos trabajos corren solos por vencimiento — también si el programa \
                     estuvo cerrado cuando tocaba. Esto es para no esperar al plazo.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
            ui.add_space(6.0);
            if let Some(info) = &self.mant_info {
                for (job, ultima, racha) in info {
                    let (titulo, cada, boton, explica) = match *job {
                        lucy_core::maintenance::CONSOLIDAR => (
                            "Consolidación",
                            lucy_core::maintenance::CADA_CONSOLIDAR,
                            "Consolidar ahora",
                            "funde memorias que dicen lo mismo; nada se borra",
                        ),
                        // EXPLÍCITO Y NO POR DESCARTE. Esta rama era el `_`, y con
                        // dos trabajos daba igual; con tres, la poda habría salido
                        // rotulada «Reflexión» y con el plazo de los insights, sin
                        // que nada fallara. Un `match` por descarte sobre una lista
                        // que crece es una etiqueta equivocada esperando su turno.
                        lucy_core::maintenance::PODA => (
                            "Poda",
                            lucy_core::maintenance::CADA_PODA,
                            "Podar ahora",
                            "quita lo vencido: un año de auditoría, tres meses de avisos ya vistos",
                        ),
                        _ => (
                            "Reflexión",
                            lucy_core::maintenance::CADA_INSIGHTS,
                            "Reflexionar ahora",
                            "busca patrones entre memorias con más de cinco días",
                        ),
                    };
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        // ── LOS DOS ANCHOS, ANTES DE DIBUJAR NADA ───────────────
                        //
                        // Esto era un `ui.horizontal` con las dos etiquetas y luego
                        // el botón por `right_to_left`, que es EXACTAMENTE el reparto
                        // que `fila` documenta como roto: un `Label` dentro de un
                        // `horizontal` hereda «no envolver», así que se extiende por
                        // encima del ancho disponible y el botón se queda sin sitio.
                        // Allí se midió: la fila empezaba setenta y seis píxeles
                        // fuera del panel y las etiquetas salían cortadas por delante.
                        //
                        // Aquí no se había arreglado porque `fila` no pasa por esta
                        // pantalla — tiene su propio marco y su propia altura.
                        //
                        // Y AGUANTA LOS CINCO IDIOMAS. «funde memorias que dicen lo
                        // mismo; nada se borra» son 46 caracteres en español y 68 en
                        // alemán; «Consolidar ahora» pasa a «Jetzt konsolidieren».
                        // Con el reparto de antes, el idioma decidía si el botón
                        // cabía.
                        //
                        // Quien cede es el texto, que envuelve sin perder nada. Un
                        // botón encogido deja de poder pulsarse.
                        let total = ui.available_width();
                        let w_texto = ancho_texto_mant(total);
                        let alto = theme::H_MD;
                        ui.allocate_ui_with_layout(
                            egui::vec2(total, alto),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_height(alto);
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(w_texto, alto),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.set_max_width(w_texto);
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(
                                            egui::RichText::new(i18n::tr(titulo)).strong().family(theme::familia(theme::Peso::Fuerte)),
                                        );
                                        ui.label(
                                            egui::RichText::new(i18n::tr(explica))
                                                .size(theme::FS_FOOTNOTE)
                                                .color(theme::faint()),
                                        );
                                    },
                                );
                                ui.add_space(GAP);
                                // POR `right`, no por un reparto propio: la nota de
                                // `fila` dice que un `set_max_width` dentro del
                                // reparto de derecha a izquierda mueve el borde desde
                                // el que ese reparto cuenta, y los controles dejan de
                                // llegar a su lado.
                                right(ui, alto, |ui| {
                                    if ui
                                        .add_enabled(
                                            !corriendo,
                                            egui::Button::new(i18n::tr(if corriendo {
                                                "Corriendo…"
                                            } else {
                                                boton
                                            })),
                                        )
                                        .clicked()
                                    {
                                        forzar = Some(job);
                                    }
                                });
                            },
                        );
                        match ultima {
                            None => {
                                ui.label(
                                    egui::RichText::new(i18n::tr(
                                        "Nunca ha corrido en esta base — correrá en la próxima \
                                         comprobación.",
                                    ))
                                    .small()
                                    .color(theme::amber()),
                                );
                            }
                            Some((cuando, nota)) => {
                                let faltan = (cuando + cada) - ahora_epoch();
                                ui.label(
                                    egui::RichText::new(i18n::trf(
                                        "Última vez {cuando} · {plazo}",
                                        &[
                                            ("cuando", &rel_time(*cuando)),
                                            (
                                                "plazo",
                                                &if faltan <= 0 {
                                                    i18n::tr(
                                                        "vencido: correrá en la próxima comprobación",
                                                    )
                                                    .to_string()
                                                } else {
                                                    i18n::trf(
                                                        "próxima en {plazo}",
                                                        &[("plazo", &dentro_de(faltan))],
                                                    )
                                                },
                                            ),
                                        ],
                                    ))
                                    .small()
                                    .weak(),
                                );
                                if !nota.is_empty() {
                                    ui.label(
                                        egui::RichText::new(nota_en_palabras(nota))
                                            .small()
                                            .color(theme::txt3()),
                                    );
                                }
                            }
                        }
                        // LA SERIE, QUE ES LO QUE LA NOTA SUELTA NO PUEDE DECIR.
                        // «0 elegibles · corpus demasiado pequeño» se lee igual si
                        // pasó ayer que si lleva pasando un mes, y son dos
                        // diagnósticos opuestos: el primero no es nada, el segundo
                        // dice que los umbrales del agrupado están mal calibrados
                        // para este corpus y que la reflexión lleva semanas
                        // gastando llamadas a Ollama para no producir nada.
                        //
                        // Desde TRES: una o dos pasadas en blanco son ruido normal
                        // —hay días sin memorias nuevas— y avisar de eso enseñaría a
                        // ignorar el aviso.
                        let (veces, desde) = *racha;
                        if veces >= 3 {
                            ui.label(
                                egui::RichText::new(i18n::trf(
                                    "Lleva {n} pasadas sin sacar nada, desde {cuando}",
                                    &[("n", &veces.to_string()), ("cuando", &rel_time(desde))],
                                ))
                                .small()
                                .color(theme::amber()),
                            )
                            .on_hover_text(i18n::tr(
                                "Una pasada en blanco no dice nada; muchas seguidas sí. Suele \
                                 significar que el corpus no da para agrupar todavía, o que los \
                                 umbrales de parecido están puestos para otro tamaño de corpus.",
                            ));
                        }
                    });
                    ui.add_space(4.0);
                }
            }
            self.mem_duplicados(ui);
        });
        if let Some(job) = forzar {
            let stop = self.mant_stop.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let nota = lucy_core::maintenance::corre(job, &stop);
                let mut t = lucy_core::maintenance::Tanda::default();
                // Por NOMBRE y no por descarte, por lo mismo que el rótulo de
                // arriba: con dos trabajos un `else` acertaba siempre, y con tres
                // la poda forzada a mano se reportaba como una reflexión.
                match job {
                    lucy_core::maintenance::CONSOLIDAR => t.consolidado = Some(nota),
                    lucy_core::maintenance::PODA => t.podado = Some(nota),
                    _ => t.reflexionado = Some(nota),
                }
                let _ = tx.send(t);
            });
            // El mismo canal que la tanda automática: la nota llega por
            // `pump_mantenimiento`, que la anota en el Trace y refresca esta
            // pestaña.
            self.mant_rx = Some(rx);
        }
    }

    /// Buscar memorias que dicen lo mismo, y fundirlas.
    ///
    /// VIVÍA ENCIMA DE LA LISTA DE MEMORIAS, al lado de «↻ Recargar»: dos
    /// botones de mantenimiento delante de lo que el operador viene a leer. Aquí
    /// está junto a la consolidación, que hace lo mismo sola cada semana.
    ///
    /// EN SECO PRIMERO, SIEMPRE. La pasada existía desde hace tiempo en la app y
    /// nunca la llamaba nadie, así que sobre esta base de datos no ha corrido
    /// jamás: lo primero que haga tiene que ser enseñar qué fundiría, no
    /// fundirlo. El botón de aplicar solo aparece después, y solo si encontró
    /// algo. En un hilo, por el pool: si el mantenimiento está consolidando en
    /// ese momento, esperar aquí su conexión congela la ventana.
    fn mem_duplicados(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(i18n::tr("Duplicados")).strong().family(theme::familia(theme::Peso::Fuerte)));
            ui.label(
                egui::RichText::new(i18n::tr("enseña primero qué fundiría; nada se borra"))
                    .size(theme::FS_FOOTNOTE)
                    .color(theme::faint()),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let girando = self.dedup_rx.is_some();
                if ui
                    .add_enabled(!girando, egui::Button::new(i18n::tr(if girando { "Buscando…" } else { "Buscar duplicados" })))
                    .clicked()
                {
                    self.lanza_dedup(true);
                }
                if let Some(Ok(r)) = &self.dedup {
                    if r.clusters_found > 0 && r.dry_run && ui.add_enabled(!girando, egui::Button::new(i18n::tr("Fundir"))).clicked() {
                        self.lanza_dedup(false);
                    }
                }
            });
            // El informe, junto al botón que lo pidió.
            match &self.dedup {
                Some(Err(e)) => {
                    ui.colored_label(theme::red(), format!("⚠ {e}"));
                }
                Some(Ok(r)) if r.clusters_found == 0 => {
                    ui.label(
                        egui::RichText::new(i18n::trf(
                            "Ninguna repetida entre las {n} más recientes.",
                            &[("n", &r.scanned.to_string())],
                        ))
                        .size(theme::FS_FOOTNOTE)
                        .color(theme::faint()),
                    );
                }
                Some(Ok(r)) => {
                    ui.label(
                        egui::RichText::new(if r.dry_run {
                            i18n::trf(
                                "{grupos} grupos · {memorias} memorias se fundirían en otra, de \
                                 {miradas} miradas. No se ha tocado nada todavía.",
                                &[
                                    ("grupos", &r.clusters_found.to_string()),
                                    ("memorias", &r.memories_merged.to_string()),
                                    ("miradas", &r.scanned.to_string()),
                                ],
                            )
                        } else {
                            i18n::trf(
                                "{grupos} grupos fundidos · {memorias} memorias marcadas. No se \
                                 borró ninguna: quedan etiquetadas y fuera de las consultas vivas.",
                                &[
                                    ("grupos", &r.clusters_found.to_string()),
                                    ("memorias", &r.memories_merged.to_string()),
                                ],
                            )
                        })
                        .size(theme::FS_FOOTNOTE)
                        .color(if r.dry_run { theme::amber() } else { theme::acc() }),
                    );
                    // Cuáles, con nombre. Un contador sin la lista pide fiarse de
                    // un número, y de lo que hay que fiarse es del criterio.
                    for c in r.clusters.iter().take(8) {
                        ui.label(
                            egui::RichText::new(linea_de_duplicado(c))
                                .size(theme::FS_CAPTION)
                                .color(theme::txt3()),
                        );
                    }
                }
                None => {}
            }
        });
    }

    /// «La memoria en disco»: cuánto hay de cada cosa, la copia de seguridad y
    /// las purgas.
    ///
    /// VIVÍA EN CONFIGURACIÓN, y aquí es donde se consolida, se poda y se
    /// reflexiona sobre la misma base: lo que decide qué borrar estaba en una
    /// pantalla y lo que cuenta cuánto hay, en otra. Se mudó entera, con la ruta
    /// de la base que estaba en «Este equipo».
    ///
    /// ES LA ÚNICA PESTAÑA QUE LEE LA BASE AL PINTARSE —el recuento y los sin
    /// vector, una vez por visita: `recuento` en `None` es «hay que contar»—. Al
    /// entrar en Mantenimiento se pone a `None`, ver `memoria` en `main.rs`.
    pub(crate) fn mem_en_disco(&mut self, ui: &mut egui::Ui) {
        // TODA LA MEMORIA DE LUCY VIVE EN UN FICHERO, y la pantalla de ajustes
        // enseñaba su ruta y nada más. Enseñar dónde está algo irreemplazable
        // sin ofrecer copiarlo es dar media instrucción.
        if self.recuento.is_none() {
            if let Some(p) = db_path() {
                self.recuento = Some(lucy_core::upkeep::recuento(&p));
                self.sin_vector = lucy_core::upkeep::sin_vector(upkeep::Clase::Trozo);
                self.sin_vector_mem = lucy_core::upkeep::sin_vector(upkeep::Clase::Memoria);
            }
        }
        let r = self.recuento.clone().unwrap_or_default();
        let armada = self.purga_armada;
        let reembebiendo = self.reembeber_rx.is_some();
        let sin_vec = self.sin_vector;
        let sin_vec_mem = self.sin_vector_mem;
        let detalle = self.detalle;
        let mut copiar = false;
        let mut recargar = false;
        let mut reembeber: Option<upkeep::Clase> = None;
        let mut purgar: Option<lucy_core::upkeep::Purga> = None;
        let mut copiar_ruta = false;
        let db = db_path().map(|p| p.display().to_string()).unwrap_or_default();
        let col = ui.available_width();
        panel(
            ui,
            col,
            icons::Icon::Database,
            "La memoria en disco",
            |ui| {
                let mb = r.bytes as f64 / 1_048_576.0;
                insignia(ui, &format!("{mb:.1} MB"), true);
            },
            |ui| {
                // El recuento por tipo es lo que convierte «ocupa 7 MB» en
                // «casi todo es un PDF que ingeriste en abril» — que es una
                // frase sobre la que se puede decidir algo.
                for (etiqueta, n, explica) in [
                    ("Memorias", r.memorias, "hechos que Lucy recuerda"),
                    ("· de ellas, automáticas", r.automaticas, "escritas al cerrar un turno"),
                    ("· fijadas", r.fijadas, "entran en todos los prompts"),
                    ("Resúmenes", r.cristales, "sesiones destiladas"),
                    ("Patrones", r.patrones, "lo que se repite entre memorias"),
                    ("Trozos de documento", r.trozos, "de los manuales ingeridos"),
                    ("Retiradas", r.retiradas, "fundidas por la consolidación; ya no se leen"),
                ] {
                    fila(ui, etiqueta, Some(explica), false, |ui| {
                        ui.label(
                            egui::RichText::new(n.to_string())
                                .size(theme::FS_FOOTNOTE)
                                .monospace()
                                .color(if n == 0 { theme::faint() } else { theme::txt2() }),
                        );
                    });
                }
                // DÓNDE SE VEN. Desde la fase 3, Resúmenes y Patrones son pestañas
                // que solo salen con el detalle (Ctrl+O), y esta tabla las contaba
                // sin decirlo: el operador sabía que tenía 40 resúmenes y no tenía
                // de dónde sacar cómo abrirlos. Ninguna ayuda visible lo decía.
                if !detalle && (r.cristales > 0 || r.patrones > 0) {
                    ui.label(
                        egui::RichText::new(i18n::tr(
                            "Los resúmenes y los patrones se ven con el detalle encendido (Ctrl+O).",
                        ))
                        .size(theme::FS_CAPTION)
                        .color(theme::faint()),
                    );
                }
                // Sin vector: solo se encuentran por palabras. Cada fila aparece
                // únicamente cuando hay algo que arreglar — una fila fija que
                // dice «0» todos los días es ruido que se deja de leer, y el día
                // que ponga «6» tampoco se leerá.
                //
                // Y SON DOS FILAS, no una suma. Rehacer los vectores de 797
                // trozos de PDF y de 6 memorias son dos trabajos de duración muy
                // distinta, y quien pulsa tiene derecho a saber en cuál se está
                // metiendo. Sumarlos daría un botón que a veces tarda un segundo
                // y a veces varios minutos, sin nada que lo anticipe.
                for (clase, n, etiqueta, explica) in [
                    (
                        upkeep::Clase::Memoria,
                        sin_vec_mem,
                        "Memorias sin vector",
                        "solo se encuentran por palabras — pasó si Ollama estaba caído al guardarlas",
                    ),
                    (
                        upkeep::Clase::Trozo,
                        sin_vec,
                        "Trozos sin vector",
                        "solo se encuentran por palabras — pasó si Ollama estaba caído al ingerir",
                    ),
                ] {
                    if n == 0 {
                        continue;
                    }
                    fila(ui, etiqueta, Some(explica), false, |ui| {
                        if ui
                            .add_enabled(
                                !reembebiendo,
                                egui::Button::new(i18n::tr(if reembebiendo {
                                    "Rehaciendo…"
                                } else {
                                    "Rehacer"
                                }))
                                .small().min_size(egui::vec2(0.0, theme::H_SM)),
                            )
                            .clicked()
                        {
                            reembeber = Some(clase);
                        }
                        ui.add_space(6.0);
                        insignia(ui, &n.to_string(), false);
                    });
                }
                // LA RUTA, AL LADO DE LA COPIA: es el fichero que la copia
                // copia. Vivía en «Este equipo», en otra pantalla.
                fila(ui, "Base de datos", None, false, |ui| {
                    copiar_ruta = ghost_icon(ui, icons::Icon::Copy)
                        .on_hover_text(i18n::tr("Copiar la ruta"))
                        .clicked();
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&db)
                                .size(theme::FS_CAPTION)
                                .monospace()
                                .color(theme::txt3()),
                        )
                        .truncate(),
                    );
                });
                fila(ui, "Copia de seguridad", Some("consistente, aunque Lucy esté escribiendo"), false, |ui| {
                    copiar = ui.add(egui::Button::new(i18n::tr("Guardar copia…")).small().min_size(egui::vec2(0.0, theme::H_SM))).clicked();
                });
                // LA ETIQUETA ESTABA VACÍA, y la banda se pintaba igual: `fila`
                // mide 50 px cuando hay subtítulo (ver su `base` en `main.rs`),
                // así que eran cincuenta píxeles de alto sin una sola palabra en
                // la mitad izquierda. El nombre va en singular y en sustantivo
                // como el de la fila de encima —«Copia de seguridad»—, que es la
                // otra acción de este panel.
                fila(ui, "Recuento", Some("vuelve a contar lo de arriba"), true, |ui| {
                    recargar = ui.add(egui::Button::new(i18n::tr("↻ Recontar")).small().min_size(egui::vec2(0.0, theme::H_SM))).clicked();
                });
                // ── purgas ───────────────────────────────────────────────────
                //
                // EN DOS TIEMPOS Y DICIENDO QUÉ SE PIERDE. «Se borrarán 14
                // filas» no permite decidir; lo que hace falta saber es qué deja
                // de poder hacerse después.
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(i18n::tr("Quitar en lote"))
                        .size(theme::FS_FOOTNOTE)
                        .color(theme::faint()),
                );
                ui.add_space(4.0);
                for (p, nombre, n) in [
                    (lucy_core::upkeep::Purga::Retiradas, "Retiradas", r.retiradas),
                    (lucy_core::upkeep::Purga::Automaticas, "Memorias automáticas", r.automaticas),
                    (lucy_core::upkeep::Purga::Documentos, "Documentos ingeridos", r.documentos),
                ] {
                    let lista = armada == Some(p);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                n > 0,
                                egui::Button::new(
                                    egui::RichText::new(if lista {
                                        i18n::trf(
                                            "¿Borrar {nombre}?",
                                            &[("nombre", i18n::tr(nombre))],
                                        )
                                    } else {
                                        i18n::tr(nombre).to_string()
                                    })
                                    .size(theme::FS_FOOTNOTE)
                                    .color(if lista { theme::red() } else { theme::txt3() }),
                                )
                                .small().min_size(egui::vec2(0.0, theme::H_SM)),
                            )
                            .on_hover_text(p.describe(&r))
                            .clicked()
                        {
                            purgar = Some(p);
                        }
                        ui.label(
                            egui::RichText::new(format!("{n}"))
                                .size(theme::FS_CAPTION)
                                .color(theme::faint()),
                        );
                    });
                    if lista {
                        ui.label(
                            egui::RichText::new(p.describe(&r))
                                .size(theme::FS_CAPTION)
                                .color(theme::amber()),
                        );
                    }
                }
                if !self.upkeep_msg.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(&self.upkeep_msg)
                            .size(theme::FS_FOOTNOTE)
                            .color(theme::txt3()),
                    );
                }
            },
        );
        if copiar_ruta {
            ui.ctx().copy_text(db.clone());
        }
        if recargar {
            self.recuento = None;
        }
        if let Some(clase) = reembeber {
            let (tx, rx) = std::sync::mpsc::channel();
            let stop = self.mant_stop.clone();
            std::thread::spawn(move || {
                let _ = tx.send(lucy_core::upkeep::reembeber(clase, &stop));
            });
            self.reembeber_rx = Some(rx);
            self.upkeep_msg = i18n::tr("Rehaciendo los vectores que faltaban…").into();
        }
        if copiar {
            // El diálogo del sistema es modal: bloquea mientras está abierto, y
            // lo abre un clic — no pasa solo.
            if let Some(d) = rfd::FileDialog::new()
                .set_title(i18n::tr("Dónde guardar la copia"))
                .set_file_name(format!("lucy-{}.db", ahora_epoch()))
                .add_filter(i18n::tr("Base de datos"), &["db"])
                .save_file()
            {
                self.upkeep_msg = match lucy_core::upkeep::backup(&d) {
                    Ok(b) => aviso_de_copia(b, &d),
                    Err(e) => e,
                };
            }
        }
        if let Some(p) = purgar {
            if armada == Some(p) {
                self.purga_armada = None;
                self.upkeep_msg = match lucy_core::upkeep::purga(p) {
                    Ok(n) => aviso_de_purga(n),
                    Err(e) => e,
                };
                self.recuento = None;
                self.sin_vector = lucy_core::upkeep::sin_vector(upkeep::Clase::Trozo);
                self.sin_vector_mem = lucy_core::upkeep::sin_vector(upkeep::Clase::Memoria);
                self.mems = load_memories();
            } else {
                self.purga_armada = Some(p);
            }
        }
    }
}

// ── LOS AVISOS DE MANTENIMIENTO, EN EL IDIOMA PUESTO ─────────────────────────
//
// Eran tres `format!` con el español escrito dentro: en inglés salía «Copia
// guardada: 7.2 MB en …» y «14 filas quitadas.». Ninguna guardia los veía —el
// mensaje va a `upkeep_msg` y se pinta veinte líneas más abajo, y la del
// duplicado parte la llamada en varias líneas—. Aparte para poder probarlos sin
// abrir el diálogo del sistema ni purgar una base.

/// «Copia guardada: 7.2 MB en C:\…».
fn aviso_de_copia(bytes: u64, ruta: &std::path::Path) -> String {
    i18n::trf(
        "Copia guardada: {mb} MB en {ruta}",
        &[
            ("mb", &format!("{:.1}", bytes as f64 / 1_048_576.0)),
            ("ruta", &ruta.display().to_string()),
        ],
    )
}

/// «14 filas quitadas.».
fn aviso_de_purga(n: usize) -> String {
    i18n::trf("{n} filas quitadas.", &[("n", &n.to_string())])
}

/// Una línea de la lista de duplicados: cuál absorbe a cuántas y cuánto se
/// parecen.
fn linea_de_duplicado(c: &lucy_core::consolidate::Cluster) -> String {
    let cuantas = if c.merged_ids.len() == 1 {
        i18n::tr("1 memoria").to_string()
    } else {
        i18n::trf("{n} memorias", &[("n", &c.merged_ids.len().to_string())])
    };
    i18n::trf(
        "· «{titulo}» absorbe {cuantas} — parecido {p} %",
        &[
            ("titulo", &c.canonical_title),
            ("cuantas", &cuantas),
            ("p", &format!("{:.0}", c.overlap_score * 100.0)),
        ],
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::las_ocho_vistas::{pinta_con, pinta_con_rayas, pinta_y_luego, Gesto};

    /// El centro de la ventana del operador: 1707×1019 lógicos, menos la barra
    /// de 36, el lateral de 248 y Lucy acoplada a 384.
    const ANCHO: f32 = 1075.0;
    const ALTO: f32 = 983.0;

    type Textos = Vec<(String, egui::Rect, egui::Rect)>;

    /// Unas memorias que imitan las de la máquina del operador el 22-nov, con
    /// las proporciones que midió el estudio de la fase 3 sobre una copia de su
    /// base: 105 vivas; 72 de turno («auto»), de las que unas 31 empiezan por
    /// «Se ejecutó:»; 16 «Sesión:» y 17 «Lección:»; 88 títulos distintos, con
    /// 14 grupos repetidos que suman 31; y 14 usadas en los últimos 7 días.
    ///
    /// FABRICADAS Y NO COPIADAS: ninguna prueba puede leer la base del operador,
    /// y lo que se mide es la forma de la pantalla, no estas frases.
    ///
    /// Devuelve las memorias de la más nueva a la más vieja —el orden de
    /// `navegar_memorias`— y lo que diría `memories::usadas_desde` de la última
    /// semana: (id, último uso, veces).
    pub(crate) fn como_las_de_la_maquina(ahora: i64) -> (Vec<AgentMemory>, Vec<(i64, i64, i64)>) {
        // Los 14 títulos que se repiten: 11 dos veces y 3 tres veces.
        let repetidos = [
            "verifrica si mi sistema tiene actualizaciones pendientes",
            "revisa los servicios que no arrancaron",
            "cuanto espacio libre queda en C:",
            "mira el visor de eventos de sistema",
            "por que va lento el equipo",
            "comprueba el estado de la imagen de windows",
            "lista los programas que arrancan con windows",
            "que puertos estan a la escucha",
            "revisa la cola de impresion",
            "dime la version de windows",
            "Get-Service | Where-Object Status -eq Stopped",
            "comprueba si el antivirus esta al dia",
            "revisa el uso de memoria",
            "que tareas programadas fallaron",
        ];
        let verbos = ["revisa", "mira", "dime", "comprueba", "lista", "explica", "busca"];
        let cosas = [
            "los certificados del equipo",
            "los usuarios locales",
            "la configuración de red",
            "los discos y su salud",
            "las directivas aplicadas",
            "los controladores con problemas",
        ];
        let mut sueltos: Vec<String> = Vec::new();
        for c in cosas {
            for v in verbos {
                sueltos.push(format!("{v} {c}"));
            }
        }
        sueltos.truncate(41);
        let comandos = [
            "Get-Service | Where-Object {$_.StartType -eq 'Automatic' -and $_.Status -ne 'Running'}",
            "dism /online /cleanup-image /scanhealth",
            "Get-PSDrive -PSProvider FileSystem | Select-Object Name,Used,Free",
            "Get-HotFix | Sort-Object InstalledOn -Descending | Select-Object -First 5",
            "Get-WinEvent -LogName System -MaxEvents 20 | Where-Object Level -le 2",
        ];
        let respuestas = [
            "**Servicios detenidos**: hay 3 automáticos parados. El más importante es `Spooler`.\n\n- Spooler\n- wuauserv",
            "## Resultado\nEl almacén de componentes está **sano** y no hace falta repararlo.",
            "Tienes `16 GB` de RAM y el uso ronda el 62 %. No hace falta ampliar.",
            "La unidad C: tiene **41 GB** libres de 476.amp;nbsp;Sobra sitio para las actualizaciones.",
            "No hay nada pendiente. La última actualización se instaló hace tres días.",
        ];
        // Las de turno, con las repetidas juntas: la misma pregunta hecha dos
        // veces seguidas, que es como salen en la base.
        let mut de_turno: Vec<(String, String)> = Vec::new();
        let mut j = 0usize;
        let cuerpo = |j: usize| -> String {
            let r = respuestas[j % respuestas.len()];
            if j % 9 < 4 {
                let mut c = String::from("Se ejecutó:\n");
                c.push_str(&format!("- {}\n", comandos[j % comandos.len()]));
                if j % 2 == 0 {
                    c.push_str(&format!("- {}  (con error)\n", comandos[(j + 1) % comandos.len()]));
                }
                c.push('\n');
                c.push_str(r);
                c
            } else {
                r.to_string()
            }
        };
        let mut sueltos_it = sueltos.into_iter();
        for (n, t) in repetidos.iter().enumerate() {
            let veces = if n < 11 { 2 } else { 3 };
            for _ in 0..veces {
                de_turno.push((t.to_string(), cuerpo(j)));
                j += 1;
            }
            // Entre grupo y grupo, unas sueltas: 41 repartidas en 14 huecos.
            for _ in 0..3 {
                if let Some(s) = sueltos_it.next() {
                    de_turno.push((s, cuerpo(j)));
                    j += 1;
                }
            }
        }
        for s in sueltos_it {
            de_turno.push((s, cuerpo(j)));
            j += 1;
        }
        assert_eq!(de_turno.len(), 72);
        let mut destiladas: Vec<(String, String, &str)> = Vec::new();
        for k in 0..17 {
            destiladas.push((
                format!(
                    "Lección: {} ({k})",
                    [
                        "Vaciar la carpeta PRINTERS exige parar el spooler antes",
                        "Un disco por encima del noventa por ciento tira el servicio",
                        "Renovar el certificado de WinRM antes de que caduque",
                        "El relay SMTP rechaza los mensajes sin registro SPF",
                    ][k % 4]
                ),
                "Lo que se aprendió en la sesión, dicho en una frase.".to_string(),
                r#"["crystal","leccion"]"#,
            ));
        }
        for k in 0..16 {
            destiladas.push((
                format!("Sesión: Se revisaron los servicios y el disco del equipo ({k})"),
                "Se miraron los servicios caídos, se reinició el spooler y se liberó sitio en C:.".to_string(),
                r#"["crystal","sesion"]"#,
            ));
        }
        // Se intercalan: una destilada de cada tres a partir de la quinta, para
        // que las cuatro primeras sean dos pares repetidos, como en la máquina.
        let mut v: Vec<AgentMemory> = Vec::new();
        let (mut a, mut d) = (de_turno.into_iter(), destiladas.into_iter());
        for i in 0..105usize {
            let toca_destilada = i >= 4 && (i - 4) % 3 == 2;
            let (title, content, tags) = match (toca_destilada, d.len() != 0, a.len() != 0) {
                (true, true, _) | (_, true, false) => {
                    let (t, c, g) = d.next().unwrap();
                    (t, c, g.to_string())
                }
                _ => {
                    let (t, c) = a.next().unwrap();
                    (t, c, r#"["auto"]"#.to_string())
                }
            };
            v.push(AgentMemory {
                id: 930 - i as i64,
                session_id: String::new(),
                title,
                content,
                tags,
                files: "[]".into(),
                importance: if i % 17 == 0 { 3 } else if i % 7 == 3 { 1 } else { 2 },
                created_at: ahora - (i as i64) * 5 * 3600 - 1800,
            });
        }
        let usadas: Vec<(i64, i64, i64)> = [0usize, 2, 5, 7, 9, 12, 15, 20, 25, 31, 40, 52, 64, 80]
            .iter()
            .enumerate()
            .map(|(k, &i)| (v[i].id, ahora - (k as i64) * 9 * 3600 - 600, 15 - k as i64))
            .collect();
        (v, usadas)
    }

    /// Una memoria suelta, para las pruebas que necesitan pocas.
    fn memoria(id: i64, titulo: &str, contenido: &str, tags: &str, hace: i64) -> AgentMemory {
        AgentMemory {
            id,
            session_id: String::new(),
            title: titulo.into(),
            content: contenido.into(),
            tags: tags.into(),
            files: "[]".into(),
            importance: 2,
            created_at: ahora_epoch() - hace,
        }
    }

    /// Los cuatro manuales de la máquina, para la línea de resumen.
    fn cuatro_documentos() -> Vec<lucy_core::docs::Documento> {
        (0..4)
            .map(|i| lucy_core::docs::Documento {
                id: format!("doc-{i}"),
                nombre: format!("manual-{i}.pdf"),
                ruta: format!("C:\\manuales\\manual-{i}.pdf"),
                trozos: 200,
                vectorizados: 200,
                sha: String::new(),
                creado: 0,
            })
            .collect()
    }

    /// «Lo que recuerda» con todo lo que se lee al pintar YA LEÍDO y la base
    /// vedada: lo que se deje sin dar cae con su nombre en vez de ir a la
    /// máquina del operador. Ver `de_la_base`.
    fn sin_base(a: &mut App, mems: Vec<AgentMemory>, usadas: Vec<(i64, i64, i64)>) {
        crate::maquina_de_prueba::sin_maquina(&[]);
        a.mem_tab = MemTab::Recuerda;
        a.mems = Ok(mems);
        a.mems_leer = false;
        a.mem_usadas = Some(Ok(usadas));
        a.docs_l = Some(Ok(cuatro_documentos()));
        a.principios_l = Some(Ok(Vec::new()));
        a.nucleo_l = Some(Ok(Vec::new()));
        a.en_prompt_l = Some(Vec::new());
    }

    /// Como la máquina del operador, con el detalle puesto o no.
    fn como_la_maquina(detalle: bool) -> impl FnOnce(&mut App) {
        move |a: &mut App| {
            let (m, u) = como_las_de_la_maquina(ahora_epoch());
            sin_base(a, m, u);
            a.detalle = detalle;
        }
    }

    /// Lo que cae dentro de la ventana Y de su recorte.
    ///
    /// LAS DOS COSAS, porque `tag_chip` pinta con su propio recorte —el de la
    /// cápsula— y egui no descarta ese texto aunque quede debajo del pliegue: el
    /// estudio contó 196 formas donde a la vista había 62.
    fn a_la_vista(t: &Textos) -> Vec<&str> {
        let pantalla = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ANCHO, ALTO));
        t.iter()
            .filter(|(_, r, clip)| {
                let dentro = clip.intersect(*r);
                dentro.width() > 0.0 && dentro.height() > 0.0 && pantalla.intersects(*r)
            })
            .map(|(s, _, _)| s.as_str())
            .collect()
    }

    /// Lo que solo entiende quien conoce la base: los nombres de sus tablas, los
    /// ids, las etiquetas, los puntos de importancia, y el contenido tal como se
    /// guarda —markdown sin pintar y comandos volcados—.
    fn es_de_la_base(s: &str) -> bool {
        let t = s.trim();
        let id = t.strip_prefix('#').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        id || [
            "Núcleo", "Cristales", "Patrones", "Principios", "○", "●", "●●", "●●●", "⬆ núcleo", "auto",
            "crystal", "sesion", "leccion",
        ]
        .contains(&t)
            || t.starts_with("Se ejecutó")
            || t.contains("**")
            || t.contains('`')
            || t.contains("amp;")
            || t.starts_with("## ")
            || t.contains("Where-Object")
            || t.contains("Get-")
            || t.contains("dism ")
    }

    /// Los títulos que puede llevar una memoria en pantalla: el suyo, y sin el
    /// prefijo de las destiladas.
    fn titulos(v: &[AgentMemory]) -> std::collections::HashSet<String> {
        let mut s = std::collections::HashSet::new();
        for m in v {
            s.insert(m.title.clone());
            for p in ["Lección: ", "Sesión: "] {
                if let Some(t) = m.title.strip_prefix(p) {
                    s.insert(t.to_string());
                }
            }
        }
        s
    }

    /// Pinta Memoria sin animaciones.
    ///
    /// SIN MOVIMIENTO Y CON SU CERROJO. Con las animaciones encendidas, el
    /// arnés pinta una sola tarjeta: `entrada_lista` parte del tiempo del primer
    /// fotograma y las dos pasadas tienen el mismo, así que todas salen con
    /// opacidad cero (medido en el estudio: 1 tarjeta con animación, 105 sin
    /// ella). Y el interruptor es un global del proceso.
    fn pinta_la_memoria(alto: f32, prepara: impl FnOnce(&mut App)) -> Textos {
        let _g = crate::layout::turno_del_movimiento();
        set_motion(false);
        let t = pinta_con(View::Memoria, ANCHO, alto, prepara);
        set_motion(true);
        t
    }

    /// INSTRUMENTO. La métrica del estudio de la fase 3: qué ve el operador al
    /// abrir Memoria, a 1075×983 y con memorias como las suyas.
    ///
    /// Medido el 26-nov-2026, antes de la fase 3, después, y el 27-nov tras su
    /// revisión:
    ///
    ///   formas de texto a la vista      58 → 57 → 60
    ///   títulos de memoria a la vista    5 (4 distintos) → 16 (11) → 16 (16)
    ///   vocabulario de la base          33 → 0 → 0
    ///   pestañas                         7 → 3 → 3
    ///
    /// Los cinco títulos repetidos de la segunda medida eran los de «Usado hace
    /// poco», que salían también en su sección; ahora salen solo arriba. Las
    /// formas de más son las veces de uso que cada una de esas cinco filas
    /// lleva ahora a la derecha, «usada 15 veces».
    #[test]
    #[ignore]
    fn cuanto_se_lee_al_abrir_la_memoria() {
        let (mems, _) = como_las_de_la_maquina(ahora_epoch());
        let tit = titulos(&mems);
        let t = pinta_la_memoria(ALTO, como_la_maquina(false));
        let vis = a_la_vista(&t);
        let de_titulo: Vec<&&str> = vis.iter().filter(|s| tit.contains(**s)).collect();
        let mut distintos: Vec<&&str> = de_titulo.clone();
        distintos.sort();
        distintos.dedup();
        let base: Vec<&&str> = vis.iter().filter(|s| es_de_la_base(s)).collect();
        let vacias = vis.iter().filter(|s| s.trim().is_empty()).count();
        let pestanas = [
            "Memorias", "Núcleo", "Cristales", "Patrones", "Documentos", "Principios", "Mantenimiento",
            "Lo que recuerda", "Resúmenes",
        ];
        let n_pestanas = vis.iter().filter(|s| pestanas.contains(*s)).count();
        let ejecuto = mems.iter().filter(|m| m.content.starts_with("Se ejecutó")).count();
        println!();
        println!("  datos: {} memorias, {} con «Se ejecutó»", mems.len(), ejecuto);
        println!("  formas de texto a la vista      {:>4}", vis.len());
        println!("  títulos de memoria a la vista   {:>4} ({} distintos)", de_titulo.len(), distintos.len());
        println!("  vocabulario de la base          {:>4}", base.len());
        println!("  formas vacías                   {:>4}", vacias);
        println!("  pestañas                        {:>4}", n_pestanas);
        println!("  de la base: {base:?}");
        println!("  a la vista: {vis:?}");
        // Con `MEM_Y=1`, dónde cae cada forma: es lo que dijo que las cabeceras
        // de sección de `section` se comían casi dos filas de la primera pantalla.
        if std::env::var("MEM_Y").is_ok() {
            for (s, r, _) in &t {
                if r.top() < ALTO {
                    println!("    {:>6.0} {:>5.0}  {}", r.top(), r.height(), s);
                }
            }
        }
        println!();
    }

    #[test]
    fn memoria_abre_sin_vocabulario_de_la_base() {
        // La métrica del estudio, como guardia: en la primera pantalla, con
        // memorias como las del operador, no queda nada que solo entienda quien
        // conoce la base. Medido antes de la fase 3: 33 formas.
        let t = pinta_la_memoria(ALTO, como_la_maquina(false));
        let vis = a_la_vista(&t);
        let base: Vec<&&str> = vis.iter().filter(|s| es_de_la_base(s)).collect();
        assert!(base.is_empty(), "la primera pantalla enseña vocabulario de la base: {base:?}");
        assert!(!vis.iter().any(|s| s.trim().is_empty()), "hay renglones vacíos: {vis:?}");
        // LA MITAD QUE DEMUESTRA QUE LA GUARDIA GUARDA: con el detalle, el número
        // de la memoria sí sale. Sin esto, una pantalla que no pintara ninguna
        // fila pasaría la de arriba en verde.
        let t = pinta_la_memoria(ALTO, como_la_maquina(true));
        assert!(
            a_la_vista(&t).iter().any(|s| *s == "#930"),
            "con el detalle no sale el número de la memoria"
        );
    }

    #[test]
    fn memoria_ensena_catorce_distintas_en_la_primera_pantalla() {
        // Antes cabían cinco tarjetas, y eran cuatro títulos: las cuatro primeras
        // eran dos pares repetidos. El estudio pedía catorce memorias legibles.
        //
        // DISTINTAS, Y NINGUNA DOS VECES. Esta prueba pedía 14 filas y 11
        // títulos distintos, que era lo medido y no el objetivo: «Usado hace
        // poco» repetía cinco títulos que salían más abajo, y las 16 filas solo
        // llegaban contando las repetidas (revisión de la fase 3). Ahora una
        // memoria sale en un solo sitio, así que filas y distintos son lo mismo.
        let (mems, _) = como_las_de_la_maquina(ahora_epoch());
        let tit = titulos(&mems);
        let t = pinta_la_memoria(ALTO, como_la_maquina(false));
        let filas: Vec<&str> = a_la_vista(&t).into_iter().filter(|s| tit.contains(*s)).collect();
        let mut distintos = filas.clone();
        distintos.sort_unstable();
        distintos.dedup();
        assert!(distintos.len() >= 14, "en la primera pantalla hay {} títulos distintos: {distintos:?}", distintos.len());
        assert_eq!(filas.len(), distintos.len(), "un título sale dos veces en la primera pantalla: {filas:?}");
        // Y EN LA LISTA ENTERA TAMPOCO: lo que sube a «Usado hace poco» no se
        // queda también en su sección, debajo del pliegue.
        let t = {
            let _g = crate::layout::turno_del_movimiento();
            set_motion(false);
            let (t, _) = pinta_con_rayas(
                View::Memoria,
                ANCHO,
                crate::las_ocho_vistas::ALTO_ENTERO * 3.0,
                como_la_maquina(false),
                None,
                &[Gesto::Clic("Ver las 15")],
            );
            set_motion(true);
            t
        };
        let todas: Vec<&str> = t.iter().map(|(s, _, _)| s.as_str()).filter(|s| tit.contains(*s)).collect();
        let mut unicas = todas.clone();
        unicas.sort_unstable();
        unicas.dedup();
        assert_eq!(todas.len(), unicas.len(), "con la lista entera, un título sale dos veces");
    }

    #[test]
    fn las_repetidas_salen_una_vez_con_su_cuenta() {
        let t = pinta_la_memoria(ALTO, |a| {
            let m = vec![
                memoria(3, "revisa el spooler", "Está parado.", r#"["auto"]"#, 60),
                memoria(2, "revisa el spooler", "Lo he arrancado y sigue en pie.", r#"["auto"]"#, 120),
                memoria(1, "mira el disco", "Hay 41 GB libres.", r#"["auto"]"#, 180),
            ];
            sin_base(a, m, Vec::new());
        });
        let vis = a_la_vista(&t);
        assert_eq!(vis.iter().filter(|s| **s == "revisa el spooler").count(), 1, "la repetida sale dos veces: {vis:?}");
        assert!(vis.contains(&"2 veces"), "la fila agrupada no dice cuántas son: {vis:?}");
        assert!(!vis.iter().any(|s| s.ends_with(" veces") && *s != "2 veces"), "{vis:?}");
    }

    #[test]
    fn siempre_presente_vacia_lleva_su_campo() {
        // En la máquina del operador el núcleo y los principios estaban vacíos,
        // y las dos pestañas abrían con un campo y una frase. La sección tiene
        // que seguir dejando escribir uno: es la única puerta en la vista normal.
        let t = pinta_la_memoria(ALTO, |a| sin_base(a, Vec::new(), Vec::new()));
        let vis = a_la_vista(&t);
        for aguja in [
            "Siempre presente",
            "Nada todavía. Lo que añadas aquí lo tendrá en cuenta en todas las conversaciones.",
            "p. ej.: en producción, avisa antes de reiniciar un servicio",
            "＋ Añadir",
            "Sin memorias todavía",
        ] {
            assert!(vis.contains(&aguja), "«Lo que recuerda» vacía no pinta «{aguja}»: {vis:?}");
        }
        // Y el formulario del núcleo, solo con el detalle.
        assert!(!vis.contains(&"sección"), "el formulario del núcleo sale sin el detalle");
        let t = pinta_la_memoria(ALTO, |a| {
            sin_base(a, Vec::new(), Vec::new());
            a.detalle = true;
        });
        assert!(a_la_vista(&t).contains(&"sección"), "con el detalle no sale el formulario del núcleo");
    }

    #[test]
    fn siempre_presente_junta_principios_nucleo_fijadas_y_patrones() {
        let prepara = |detalle: bool| {
            move |a: &mut App| {
                let mut fijada = memoria(7, "El servidor de impresión es SRV-04", "SRV-04.", r#"["auto"]"#, 60);
                fijada.importance = lucy_core::memories::FIJADA;
                sin_base(a, vec![fijada, memoria(6, "mira el disco", "Bien.", r#"["auto"]"#, 90)], Vec::new());
                let p = |id: i64, regla: &str, activo: bool| lucy_core::principles::Principio {
                    id,
                    nombre: String::new(),
                    regla: regla.into(),
                    ambito: None,
                    prioridad: id,
                    activo,
                };
                a.principios_l = Some(Ok(vec![
                    p(1, "En producción, avisa antes de reiniciar", true),
                    p(2, "Contesta siempre en inglés", false),
                ]));
                let h = |id: &str, clave: &str, valor: &str, score: f32| lucy_core::memory::CoreMemoryEntry {
                    id: id.into(),
                    section: "environment".into(),
                    key: clave.into(),
                    value: valor.into(),
                    pinned: false,
                    created_at: 0,
                    updated_at: 0,
                    decay_score: Some(score),
                };
                a.nucleo_l = Some(Ok(vec![h("n1", "dominio", "corp.local", 1.0), h("n2", "proxy", "10.0.0.1", 0.0)]));
                a.en_prompt_l = Some(vec![(4, "Los fallos de WinRM suelen ser el certificado".into())]);
                a.detalle = detalle;
            }
        };
        let vis_de = |t: &Textos| a_la_vista(t).into_iter().map(String::from).collect::<Vec<_>>();
        let t = pinta_la_memoria(ALTO, prepara(false));
        let vis = vis_de(&t);
        for aguja in [
            "En producción, avisa antes de reiniciar",
            "dominio: corp.local",
            "proxy: 10.0.0.1",
            "fuera del prompt",
            "El servidor de impresión es SRV-04",
            "Dejar de tener presente",
            "Los fallos de WinRM suelen ser el certificado",
        ] {
            assert!(vis.iter().any(|s| s == aguja), "«Siempre presente» no pinta «{aguja}»: {vis:?}");
        }
        assert!(!vis.iter().any(|s| s.contains("Nada todavía")), "dice que no hay nada habiendo cinco cosas");
        // LO NORMAL NO SE ROTULA: «en el prompt» lo dirían todos los hechos.
        assert!(!vis.iter().any(|s| s == "en el prompt"), "rotula lo normal: {vis:?}");
        // Un principio apagado no entra, así que no es «siempre presente».
        assert!(!vis.iter().any(|s| s == "Contesta siempre en inglés"), "enseña un principio apagado");
        // La fijada está arriba y no se repite abajo.
        assert_eq!(vis.iter().filter(|s| *s == "El servidor de impresión es SRV-04").count(), 1);
        // Con el detalle, el apagado y la sección del hecho.
        let vis = vis_de(&pinta_la_memoria(ALTO, prepara(true)));
        assert!(vis.iter().any(|s| s == "Contesta siempre en inglés"), "con el detalle no sale el apagado");
        assert!(vis.iter().any(|s| s == "[environment] dominio: corp.local"), "{vis:?}");
    }

    #[test]
    fn usado_hace_poco_ensena_las_cinco_ultimas_en_su_orden() {
        let (mems, usadas) = como_las_de_la_maquina(ahora_epoch());
        // Las cinco primeras PREGUNTAS: dos memorias de la misma son una fila.
        let mut esperadas: Vec<String> = Vec::new();
        for (id, _, _) in &usadas {
            let t = titulo_visible(mems.iter().find(|m| m.id == *id).unwrap());
            if !esperadas.contains(&t) && esperadas.len() < 5 {
                esperadas.push(t);
            }
        }
        let t = pinta_la_memoria(ALTO, como_la_maquina(false));
        let y = |aguja: &str| t.iter().find(|(s, _, _)| s == aguja).map(|(_, r, _)| r.top()).unwrap_or_else(|| panic!("no se pinta «{aguja}»"));
        let (desde, hasta) = (y("Usado hace poco"), y("Lo que ha aprendido"));
        let tit = titulos(&mems);
        let entre: Vec<&str> = t
            .iter()
            .filter(|(s, r, _)| r.top() > desde && r.top() < hasta && tit.contains(s))
            .map(|(s, _, _)| s.as_str())
            .collect();
        assert_eq!(entre, esperadas, "«Usado hace poco» no son las cinco últimas usadas");
        // Y la línea de resumen las cuenta todas, no las cinco.
        assert!(
            a_la_vista(&t).iter().any(|s| s.contains("En los últimos 7 días ha usado 14.")),
            "la línea de resumen no cuenta las de la semana"
        );
        // SIN NINGUNA EN LA SEMANA, LA SECCIÓN NO SE PINTA: un rótulo sobre nada.
        let t = pinta_la_memoria(ALTO, |a| {
            let (m, _) = como_las_de_la_maquina(ahora_epoch());
            sin_base(a, m, Vec::new());
        });
        assert!(!t.iter().any(|(s, _, _)| s == "Usado hace poco"), "pinta la sección vacía");
    }

    #[test]
    fn lo_que_ha_aprendido_ensena_cinco_y_se_despliega() {
        let (mems, _) = como_las_de_la_maquina(ahora_epoch());
        assert_eq!(mems.iter().filter(|m| m.title.starts_with("Lección: ")).count(), 17);
        // Las lecciones entre dos rótulos: las de su sección, y las que
        // subieron a «Usado hace poco», que salen allí y no aquí.
        let entre = |t: &Textos, de: &str, a: &str| {
            let y = |aguja: &str| t.iter().find(|(s, _, _)| s == aguja).map(|(_, r, _)| r.top()).unwrap();
            let (desde, hasta) = (y(de), y(a));
            t.iter().filter(|(s, r, _)| r.top() > desde && r.top() < hasta && s.ends_with(')')).count()
        };
        let cuenta = |t: &Textos| entre(t, "Lo que ha aprendido", "De tus conversaciones");
        let (t, _) = {
            let _g = crate::layout::turno_del_movimiento();
            set_motion(false);
            let r = pinta_con_rayas(View::Memoria, ANCHO, crate::las_ocho_vistas::ALTO_ENTERO * 3.0, como_la_maquina(false), None, &[]);
            set_motion(true);
            r
        };
        let arriba = entre(&t, "Usado hace poco", "Lo que ha aprendido");
        assert!(arriba > 0, "ninguna lección en «Usado hace poco»: la prueba no mira lo que se aparta");
        let lecciones = 17 - arriba;
        let enlace = format!("Ver las {lecciones}");
        assert!(t.iter().any(|(s, _, _)| *s == format!("{lecciones}")), "la cuenta del rótulo no descuenta las de arriba");
        assert_eq!(cuenta(&t), 5, "«Lo que ha aprendido» no enseña cinco");
        assert!(t.iter().any(|(s, _, _)| *s == enlace), "falta «{enlace}»");
        let (t, _) = {
            let _g = crate::layout::turno_del_movimiento();
            set_motion(false);
            let r = pinta_con_rayas(
                View::Memoria,
                ANCHO,
                crate::las_ocho_vistas::ALTO_ENTERO * 3.0,
                como_la_maquina(false),
                None,
                &[Gesto::Clic(&enlace)],
            );
            set_motion(true);
            r
        };
        assert_eq!(cuenta(&t), lecciones, "«{enlace}» no las enseña todas");
        assert!(t.iter().any(|(s, _, _)| s == "Ver menos"));
    }

    #[test]
    fn desplegar_una_fila_ensena_los_comandos_y_la_respuesta_pintada() {
        let cmds = vec![("Get-Service Spooler".to_string(), true), ("sfc /scannow".to_string(), false)];
        let turno = lucy_core::memories::from_turn(&lucy_core::memories::Turno {
            pregunta: "revisa el spooler",
            respuesta: "**Todo bien**: el spooler está en marcha.",
            comandos: &cmds,
            herramientas: 0,
            fallo: false,
        });
        let (titulo, contenido) = (turno.title.clone(), turno.content.clone());
        let prepara = move |detalle: bool| {
            let (titulo, contenido) = (titulo.clone(), contenido.clone());
            move |a: &mut App| {
                sin_base(a, vec![memoria(1, &titulo, &contenido, r#"["auto"]"#, 60)], Vec::new());
                a.detalle = detalle;
            }
        };
        let pinta_con = |detalle: bool, gestos: &[Gesto]| {
            let _g = crate::layout::turno_del_movimiento();
            set_motion(false);
            let (t, _) = pinta_con_rayas(View::Memoria, ANCHO, ALTO, prepara(detalle), None, gestos);
            set_motion(true);
            t
        };
        let pinta = |gestos: &[Gesto]| pinta_con(false, gestos);
        let cerrada = pinta(&[]);
        assert!(
            cerrada.iter().any(|(s, _, _)| s == "Ejecutó 2 comandos · Todo bien: el spooler está en marcha."),
            "el renglón de debajo no resume la memoria: {:?}",
            a_la_vista(&cerrada)
        );
        assert!(!cerrada.iter().any(|(s, _, _)| s == "Get-Service Spooler"), "plegada ya enseña el comando");
        let abierta = pinta(&[Gesto::Clic("revisa el spooler")]);
        let vis = a_la_vista(&abierta);
        for aguja in ["Get-Service Spooler", "sfc /scannow", "Todo bien"] {
            assert!(vis.contains(&aguja), "desplegada no pinta «{aguja}»: {vis:?}");
        }
        assert!(!vis.iter().any(|s| s.contains("**") || s.starts_with("Se ejecutó")), "desplegada vuelca el contenido crudo: {vis:?}");
        // La procedencia de una de turno es la normal: no se dice, y no deja
        // un renglón vacío en su sitio.
        assert!(!vis.iter().any(|s| s.trim().is_empty()), "{vis:?}");
        // Ni desplegada sale el vocabulario de la base: el número, la etiqueta
        // y «⬆ núcleo» son del detalle.
        for de_la_base in ["#1", "auto", "⬆ núcleo", "●●"] {
            assert!(!vis.contains(&de_la_base), "desplegada enseña «{de_la_base}» sin el detalle");
        }
        let con_detalle = pinta_con(true, &[Gesto::Clic("revisa el spooler")]);
        let vis = a_la_vista(&con_detalle);
        for de_la_base in ["#1", "auto", "⬆ núcleo"] {
            assert!(vis.contains(&de_la_base), "con el detalle, desplegada no enseña «{de_la_base}»: {vis:?}");
        }
    }

    #[test]
    fn olvidar_pide_confirmacion_en_el_mismo_sitio() {
        // EN DOS TIEMPOS, como todos los borrados de Memoria. El primer clic en
        // «Olvidar» arma y el segundo borra; con la base vedada, un borrado al
        // primer clic caería en `de_la_base` con el nombre de `memories::delete`.
        // «⋯» no tiene texto: se le hace clic junto a la hora de la fila, que es
        // donde se pinta (ocho de hueco y la mitad de sus 28).
        let _g = crate::layout::turno_del_movimiento();
        set_motion(false);
        let (t, _) = pinta_con_rayas(
            View::Memoria,
            ANCHO,
            ALTO,
            |a| {
                sin_base(a, vec![memoria(1, "revisa el spooler", "Está parado.", r#"["auto"]"#, 7200)], Vec::new());
                a.mem_abierta = Some("c:1".into());
            },
            None,
            &[Gesto::ClicTras("hace 2 h", 8.0 + ICONO_H / 2.0), Gesto::Clic("Olvidar")],
        );
        set_motion(true);
        let vis = a_la_vista(&t);
        assert!(vis.contains(&"Tener siempre presente"), "«⋯» no abre sus acciones: {vis:?}");
        assert!(vis.contains(&"¿Olvidar?"), "el primer clic no arma el olvido: {vis:?}");
        assert!(vis.contains(&"revisa el spooler"), "la memoria se fue al primer clic");
    }

    /// Pinta Memoria y hace los gestos con las escrituras APUNTADAS en vez de
    /// hechas: devuelve lo apuntado, en orden, y con qué cayó el arnés después.
    ///
    /// LA CAÍDA ES PARTE DE LA RESPUESTA. La lectura sigue vedada, así que lo
    /// que la pantalla relea después de escribir choca con la veda y dice su
    /// nombre: «memories::navegar» es que, tras escribir, vuelve a leer la
    /// lista, que es como enseña lo que de verdad quedó en la base. Sin
    /// movimiento y con su cerrojo, como `pinta_la_memoria`.
    fn escribe(prepara: impl FnOnce(&mut App), gestos: &[Gesto]) -> (Vec<String>, String) {
        let _g = crate::layout::turno_del_movimiento();
        set_motion(false);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pinta_con_rayas(
                View::Memoria,
                ANCHO,
                ALTO,
                |a| {
                    prepara(a);
                    crate::maquina_de_prueba::apunta_escrituras();
                },
                None,
                gestos,
            )
        }));
        set_motion(true);
        let caida = match r {
            Ok(_) => String::new(),
            Err(e) => e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default(),
        };
        (crate::maquina_de_prueba::apuntadas(), caida)
    }

    /// Dos memorias con la misma pregunta —un grupo, la #3 la más reciente— y
    /// una suelta, con la fila del grupo desplegada.
    fn un_grupo_desplegado(a: &mut App) {
        let m = vec![
            memoria(3, "revisa el spooler", "Está parado.", r#"["auto"]"#, 7200),
            memoria(2, "revisa el spooler", "Lo he arrancado.", r#"["auto"]"#, 4 * 3600),
            memoria(1, "mira el disco", "Hay 41 GB libres.", r#"["auto"]"#, 6 * 3600),
        ];
        sin_base(a, m, Vec::new());
        a.mem_abierta = Some("c:3".into());
    }

    /// El clic en «⋯» de la fila que tiene `hora` a su derecha: ocho de hueco y
    /// la mitad de sus 28.
    fn mas_acciones(hora: &str) -> Gesto<'_> {
        Gesto::ClicTras(hora, 8.0 + ICONO_H / 2.0)
    }

    #[test]
    fn olvidar_en_dos_tiempos_borra_y_vuelve_a_leer() {
        // El segundo tiempo, que ninguna prueba pulsaba: con que volviera a
        // armar en vez de borrar, las 22 pruebas de Memoria seguían en verde.
        let (escrito, caida) = escribe(
            |a| {
                sin_base(a, vec![memoria(1, "revisa el spooler", "Está parado.", r#"["auto"]"#, 7200)], Vec::new());
                a.mem_abierta = Some("c:1".into());
            },
            &[mas_acciones("hace 2 h"), Gesto::Clic("Olvidar"), Gesto::Clic("¿Olvidar?")],
        );
        assert_eq!(escrito, ["memories::delete 1"]);
        assert!(caida.ends_with("memories::navegar"), "tras olvidar no vuelve a leer la lista: {caida}");
        // Y EL PRIMER CLIC SOLO, NADA: armar no escribe.
        let (escrito, caida) = escribe(
            |a| {
                sin_base(a, vec![memoria(1, "revisa el spooler", "Está parado.", r#"["auto"]"#, 7200)], Vec::new());
                a.mem_abierta = Some("c:1".into());
            },
            &[mas_acciones("hace 2 h"), Gesto::Clic("Olvidar")],
        );
        assert!(escrito.is_empty() && caida.is_empty(), "el primer clic escribe: {escrito:?} {caida}");
    }

    #[test]
    fn olvidar_las_n_borra_todas_las_del_grupo() {
        let (escrito, caida) = escribe(
            un_grupo_desplegado,
            &[mas_acciones("hace 2 h"), Gesto::Clic("Olvidar las 2"), Gesto::Clic("¿Olvidar las 2?")],
        );
        assert_eq!(escrito, ["memories::delete 3", "memories::delete 2"]);
        assert!(caida.ends_with("memories::navegar"), "{caida}");
    }

    #[test]
    fn en_un_grupo_desplegado_se_olvida_una_sola() {
        // Antes cada tarjeta tenía su papelera. Agrupadas, «⋯» olvida todas, y
        // sin esto no había forma de borrar la #2 dejando la #3.
        let (escrito, caida) = escribe(
            un_grupo_desplegado,
            &[Gesto::ClicN("Olvidar esta", 1), Gesto::Clic("¿Olvidar esta?")],
        );
        assert_eq!(escrito, ["memories::delete 2"]);
        assert!(caida.ends_with("memories::navegar"), "{caida}");
        // Armada la #2, la #3 no lo está: su botón sigue en el primer tiempo.
        let t = pinta_la_memoria(ALTO, |a| {
            un_grupo_desplegado(a);
            a.mem_olvido = Some(("c:3/2".into(), vec![2]));
        });
        let vis = a_la_vista(&t);
        assert_eq!(vis.iter().filter(|s| **s == "¿Olvidar esta?").count(), 1, "{vis:?}");
        assert_eq!(vis.iter().filter(|s| **s == "Olvidar esta").count(), 1, "{vis:?}");
        // Y una memoria sola no lleva botones propios: los suyos son los de «⋯».
        let t = pinta_la_memoria(ALTO, |a| {
            un_grupo_desplegado(a);
            a.mem_abierta = Some("c:1".into());
        });
        assert!(!a_la_vista(&t).contains(&"Olvidar esta"), "una memoria sola repite las acciones de «⋯»");
    }

    #[test]
    fn tener_siempre_presente_fija_la_mas_reciente_o_la_elegida() {
        // La de la fila es la más reciente del grupo, y lo dice.
        let (escrito, caida) =
            escribe(un_grupo_desplegado, &[mas_acciones("hace 2 h"), Gesto::Clic("Tener siempre presente la más reciente")]);
        assert_eq!(escrito, ["memories::set_pinned 3 true"]);
        assert!(caida.ends_with("memories::navegar"), "tras fijar no vuelve a leer la lista: {caida}");
        // La de cada memoria, desplegado el grupo, fija ésa.
        let (escrito, _) = escribe(un_grupo_desplegado, &[Gesto::ClicN("Tener siempre presente", 1)]);
        assert_eq!(escrito, ["memories::set_pinned 2 true"]);
        // Y la de una fila sola, a secas.
        let (escrito, _) = escribe(
            |a| {
                un_grupo_desplegado(a);
                a.mem_abierta = Some("c:1".into());
            },
            &[mas_acciones("hace 6 h"), Gesto::Clic("Tener siempre presente")],
        );
        assert_eq!(escrito, ["memories::set_pinned 1 true"]);
    }

    #[test]
    fn dejar_de_tener_presente_la_suelta() {
        let (escrito, caida) = escribe(
            |a| {
                let mut fijada = memoria(7, "El servidor de impresión es SRV-04", "SRV-04.", r#"["auto"]"#, 60);
                fijada.importance = lucy_core::memories::FIJADA;
                sin_base(a, vec![fijada], Vec::new());
            },
            &[Gesto::Clic("Dejar de tener presente")],
        );
        assert_eq!(escrito, ["memories::set_pinned 7 false"]);
        assert!(caida.ends_with("memories::navegar"), "{caida}");
    }

    #[test]
    fn el_olvido_armado_es_de_su_fila_y_de_sus_memorias() {
        // Armar «Olvidar» en una fila de [3] dejaba armada otra de [3, 2] que
        // empezara por la misma: la búsqueda agrupa solo lo que casa, y al
        // borrarla la fila de la sección salía con «¿Olvidar las 2?».
        let menu = |armado: (&str, Vec<i64>)| {
            let (t, _) = {
                let _g = crate::layout::turno_del_movimiento();
                set_motion(false);
                let r = pinta_con_rayas(
                    View::Memoria,
                    ANCHO,
                    ALTO,
                    move |a| {
                        un_grupo_desplegado(a);
                        a.mem_olvido = Some((armado.0.into(), armado.1));
                    },
                    None,
                    &[mas_acciones("hace 2 h")],
                );
                set_motion(true);
                r
            };
            t.iter().any(|(s, _, _)| s == "¿Olvidar las 2?")
        };
        assert!(!menu(("b:3", vec![3])), "lo armado en la búsqueda arma la fila de la sección");
        assert!(!menu(("c:3", vec![3])), "armada con una memoria, borraría dos");
        assert!(menu(("c:3", vec![3, 2])), "la fila armada no sale armada");
    }

    #[test]
    fn usado_hace_poco_dice_las_veces_que_se_uso() {
        // «2 veces» junto a «hace 18 h» se leía «usada dos veces», y era «dos
        // memorias con este título». Las veces de uso, que da `usadas_desde`,
        // se tiraban.
        let ahora = ahora_epoch();
        let t = pinta_la_memoria(ALTO, move |a| {
            let m = vec![
                memoria(3, "revisa el spooler", "Está parado.", r#"["auto"]"#, 7200),
                memoria(2, "revisa el spooler", "Lo he arrancado.", r#"["auto"]"#, 4 * 3600),
                memoria(1, "mira el disco", "Hay 41 GB libres.", r#"["auto"]"#, 6 * 3600),
            ];
            sin_base(a, m, vec![(2, ahora - 600, 4), (3, ahora - 1200, 1), (1, ahora - 1800, 1)]);
        });
        let vis = a_la_vista(&t);
        assert!(vis.contains(&"usada 5 veces"), "{vis:?}");
        assert!(vis.contains(&"usada 1 vez"), "{vis:?}");
        assert!(!vis.contains(&"2 veces"), "«Usado hace poco» cuenta memorias y no usos: {vis:?}");
        // La hora es la del último uso del grupo, el de la #2.
        assert!(vis.contains(&"hace 10 min"), "{vis:?}");
        assert_eq!(vis.iter().filter(|s| **s == "revisa el spooler").count(), 1, "{vis:?}");
    }

    #[test]
    fn el_aviso_de_tope_dice_lo_que_se_puede_hacer_desde_donde_se_lee() {
        let prepara = |detalle: bool| {
            move |a: &mut App| {
                sin_base(a, Vec::new(), Vec::new());
                a.principios_l = Some(Ok((0..lucy_core::principles::MAX_ACTIVOS as i64)
                    .map(|id| lucy_core::principles::Principio {
                        id,
                        nombre: String::new(),
                        regla: format!("Principio número {id}"),
                        ambito: None,
                        prioridad: id,
                        activo: true,
                    })
                    .collect()));
                a.detalle = detalle;
            }
        };
        let aviso = |detalle: bool| {
            pinta_con(View::Memoria, ANCHO, crate::las_ocho_vistas::ALTO_ENTERO, prepara(detalle))
                .into_iter()
                .map(|(s, _, _)| s)
                .find(|s| s.starts_with("Hay 12 activos"))
                .unwrap_or_else(|| panic!("no sale el aviso de tope (detalle: {detalle})"))
        };
        // Sin el detalle no hay casilla de apagar: el aviso no puede pedir eso.
        assert!(aviso(false).ends_with("Quita los que ya no manden, o apágalos con Ctrl+O."));
        assert!(aviso(true).ends_with("Apaga los que ya no manden."));
    }

    /// Dos hechos del núcleo: uno al día y otro fuera del prompt, ninguno fijado.
    fn dos_hechos(a: &mut App) {
        sin_base(a, Vec::new(), Vec::new());
        let h = |id: &str, clave: &str, valor: &str, score: f32, fijado: bool| lucy_core::memory::CoreMemoryEntry {
            id: id.into(),
            section: "environment".into(),
            key: clave.into(),
            value: valor.into(),
            pinned: fijado,
            created_at: 0,
            updated_at: 0,
            decay_score: Some(score),
        };
        a.nucleo_l = Some(Ok(vec![
            h("n1", "dominio", "corp.local", 1.0, true),
            h("n2", "proxy", "10.0.0.1", 0.0, false),
        ]));
    }

    #[test]
    fn un_hecho_fuera_del_prompt_se_renueva_sin_fijarlo() {
        // «Fuera del prompt» salía sin remedio: la chincheta es del detalle.
        let t = pinta_la_memoria(ALTO, dos_hechos);
        let vis = a_la_vista(&t);
        assert_eq!(vis.iter().filter(|s| **s == "Sigue siendo verdad").count(), 1, "solo el que envejece: {vis:?}");
        let (escrito, caida) = escribe(dos_hechos, &[Gesto::Clic("Sigue siendo verdad")]);
        assert_eq!(escrito, ["memory::fija n2 false"], "renovar lo fija, o renueva otro");
        assert!(caida.ends_with("memory::nucleo"), "tras renovarlo no vuelve a leer el núcleo: {caida}");
    }

    #[test]
    fn corregir_un_hecho_conserva_si_estaba_fijado() {
        // El formulario del detalle sustituye el hecho de la misma sección y
        // clave, y lo dejaba fijado siempre. Uno nuevo sí nace fijado.
        for (clave, fijado) in [("proxy", false), ("dominio", true), ("puerta", true)] {
            let (escrito, caida) = escribe(
                |a| {
                    dos_hechos(a);
                    a.detalle = true;
                },
                &[
                    Gesto::Clic("sección"),
                    Gesto::Escribe("environment"),
                    Gesto::Clic("clave"),
                    Gesto::Escribe(clave),
                    Gesto::Clic("valor"),
                    Gesto::Escribe("10.0.0.2"),
                    Gesto::ClicN("＋ Añadir", 1),
                ],
            );
            assert_eq!(escrito, [format!("memory::pon environment:{clave} {fijado}")], "«{clave}»");
            assert!(caida.ends_with("memory::nucleo"), "{caida}");
        }
    }

    #[test]
    fn consolidate_manda_a_donde_esta_fundir() {
        // `/consolidate` decía «Memoria → Fundir» y «Fundir» se mudó a
        // Mantenimiento: al entrar en Memoria se abre «Lo que recuerda», que no
        // lo tiene. Se mira lo que dice Y que ahí está.
        let informe = lucy_core::consolidate::Report {
            dry_run: true,
            scanned: 40,
            clusters_found: 1,
            memories_merged: 1,
            clusters: vec![lucy_core::consolidate::Cluster {
                canonical_id: 3,
                canonical_title: "revisa el spooler".into(),
                merged_ids: vec![2],
                overlap_score: 0.9,
            }],
        };
        let dicho = {
            let _i = i18n::turno_del_idioma();
            let previo = i18n::lang();
            i18n::set(i18n::Lang::Es);
            let mut a = App::new_con(None, false);
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Ok(informe.clone())).unwrap();
            a.dedup_rx = Some(rx);
            a.pump_dedup();
            i18n::set(previo);
            a.tabs[a.tab].log.last().map(|m| m.text.clone()).unwrap_or_default()
        };
        assert!(dicho.ends_with("Para aplicarlo: Memoria › Mantenimiento → Fundir."), "{dicho}");
        assert!(MemTab::a_la_vista(false).contains(&MemTab::Mantenimiento), "Mantenimiento no se ve sin el detalle");
        let t = pinta_con(View::Memoria, 1136.0, crate::las_ocho_vistas::ALTO_ENTERO, move |a| {
            a.mem_tab = MemTab::Mantenimiento;
            a.recuento = Some(lucy_core::upkeep::Recuento::default());
            a.mant_info = Some(Vec::new());
            a.dedup = Some(Ok(informe));
        });
        assert!(t.iter().any(|(s, _, _)| s == "Fundir"), "Mantenimiento no tiene «Fundir»");
    }

    #[test]
    fn patrones_marca_los_que_van_en_el_prompt_con_lo_leido_al_entrar() {
        // La pestaña preguntaba a la base por `insights::seleccion` en cada
        // fotograma. Ahora lo lee al entrar, y lo que pinta sale de ahí.
        let t = pinta_la_memoria(ALTO, |a| {
            crate::maquina_de_prueba::sin_maquina(&[]);
            a.detalle = true;
            a.mem_tab = MemTab::Patrones;
            let i = |id: i64, texto: &str| lucy_core::insights::Insight {
                id,
                contenido: texto.into(),
                huella: String::new(),
                confianza: 0.8,
                refuerzos: 2,
                conceptos: Vec::new(),
                fuentes: 4,
                creado: 0,
                actualizado: 0,
            };
            a.insights_l = Some(Ok(vec![i(1, "Los fallos de WinRM suelen ser el certificado"), i(2, "El disco lleno tira el spooler")]));
            a.en_prompt_l = Some(vec![(1, "Los fallos de WinRM suelen ser el certificado".into())]);
        });
        assert_eq!(t.iter().filter(|(s, _, _)| s == "· en uso").count(), 1, "no marca el que va en el prompt");
    }

    #[test]
    fn la_app_inerte_no_tiene_nada_por_leer_en_memoria() {
        // Las guardias de la fase 4 pintan Memoria con la `App` inerte, y «Lo que
        // recuerda» lee al pintarse principios, núcleo, documentos y lo usado.
        // Con la base vedada y nada dado, pintarla no puede ir a la base.
        let t = pinta_la_memoria(ALTO, |_| crate::maquina_de_prueba::sin_maquina(&[]));
        assert!(t.iter().any(|(s, _, _)| s == "Siempre presente"));
    }

    #[test]
    fn buscar_ensena_solo_lo_que_casa_y_aparta_lo_demas() {
        let prepara = |q: &'static str| {
            move |a: &mut App| {
                let m = vec![
                    memoria(3, "revisa el spooler", "Está parado.", r#"["auto"]"#, 60),
                    memoria(2, "mira el disco", "Hay 41 GB libres.", r#"["auto"]"#, 120),
                    memoria(1, "Lección: Parar el spooler antes de vaciar PRINTERS", "x", r#"["crystal","leccion"]"#, 180),
                ];
                sin_base(a, m, Vec::new());
                a.mem_search = q.into();
            }
        };
        let vis = |q| a_la_vista(&pinta_la_memoria(ALTO, prepara(q))).into_iter().map(String::from).collect::<Vec<_>>();
        let v = vis("spooler");
        assert!(v.iter().any(|s| s == "revisa el spooler") && v.iter().any(|s| s == "Parar el spooler antes de vaciar PRINTERS"));
        assert!(!v.iter().any(|s| s == "mira el disco"), "enseña lo que no casa: {v:?}");
        // Con la búsqueda, lo de siempre se aparta: lo que se busca son memorias.
        assert!(!v.iter().any(|s| s == "Siempre presente"), "{v:?}");
        // Por el número también, con y sin almohadilla, aunque no se vea.
        for q in ["#2", "2"] {
            let v = vis(q);
            assert!(v.iter().any(|s| s == "mira el disco") && !v.iter().any(|s| s == "revisa el spooler"), "«{q}»: {v:?}");
        }
        assert!(vis("nada de esto").iter().any(|s| s == "Sin coincidencias."));
    }

    #[test]
    fn una_respuesta_larga_ocupa_lo_mismo_que_una_corta() {
        // Lo que vigilaba la prueba de `adelanto`: una tarjeta de memoria llegó a
        // medir 350 px porque el adelanto traía los saltos de un PDF. Ahora la
        // fila tiene alto fijo y su renglón de debajo es uno.
        // LA PRIMERA FRASE NO CABE EN UN RENGLÓN a 1075: sin el tope de renglones
        // envolvería, y es lo que mide la última comprobación.
        let larga = format!(
            "Se ejecutó:\n- Get-ChildItem C:\\ -Recurse\n\n## Uno\n\n{} acaba aquí.\n\nOtro párrafo.\n\n- a\n- b\n- c",
            "Párrafo largo que sigue y sigue sin acabar nunca ".repeat(8)
        )
        .repeat(3);
        let t = pinta_la_memoria(ALTO, move |a| {
            let m = vec![
                memoria(3, "la corta de arriba", "Bien.", r#"["auto"]"#, 60),
                memoria(2, "la larga del medio", &larga, r#"["auto"]"#, 120),
                memoria(1, "la corta de abajo", "Bien.", r#"["auto"]"#, 180),
            ];
            sin_base(a, m, Vec::new());
        });
        let y = |aguja: &str| t.iter().find(|(s, _, _)| s == aguja).unwrap_or_else(|| panic!("no se pinta «{aguja}»")).1.top();
        let (a, b, c) = (y("la corta de arriba"), y("la larga del medio"), y("la corta de abajo"));
        assert!(((b - a) - (c - b)).abs() < 0.5, "la fila larga mide {} y la corta {}", c - b, b - a);
        let debajo = t.iter().find(|(s, _, _)| s.starts_with("Ejecutó 1 comando")).expect("la larga no lleva su renglón");
        assert!(!debajo.0.contains('\n'), "el renglón de debajo trae saltos");
        assert!(debajo.1.height() <= theme::linea(theme::FS_FOOTNOTE) + 2.0, "el renglón de debajo mide {}", debajo.1.height());
    }

    #[test]
    fn sin_el_detalle_hay_tres_pestanas_y_mantenimiento_es_una() {
        // MANTENIMIENTO SE VE SIEMPRE: guarda la copia de seguridad de la base,
        // y detrás de Ctrl+O nadie la encontraría.
        let pestanas = ["Lo que recuerda", "Documentos", "Resúmenes", "Patrones", "Mantenimiento"];
        let de = |detalle: bool| {
            let t = pinta_la_memoria(ALTO, como_la_maquina(detalle));
            pestanas.iter().filter(|p| t.iter().any(|(s, _, _)| s == *p)).copied().collect::<Vec<_>>()
        };
        assert_eq!(de(false), ["Lo que recuerda", "Documentos", "Mantenimiento"]);
        assert_eq!(de(true), pestanas);
        for vieja in ["Memorias", "Núcleo", "Cristales", "Principios"] {
            assert!(!pinta_la_memoria(ALTO, como_la_maquina(true)).iter().any(|(s, _, _)| s == vieja), "sigue la pestaña «{vieja}»");
        }
    }

    /// Mantenimiento con algo de todo, pintado en `l`. El arnés pinta en español
    /// con el cerrojo cogido; se cambia dentro de `prepara`, que corre con él, y
    /// el arnés deja el idioma como estaba al volver.
    fn mantenimiento_en(l: i18n::Lang, detalle: bool) -> Textos {
        pinta_con(View::Memoria, 1136.0, crate::las_ocho_vistas::ALTO_ENTERO, move |a| {
            i18n::set(l);
            a.detalle = detalle;
            a.mem_tab = MemTab::Mantenimiento;
            a.recuento = Some(lucy_core::upkeep::Recuento {
                memorias: 52,
                automaticas: 30,
                fijadas: 4,
                trozos: 797,
                retiradas: 6,
                cristales: 40,
                patrones: 3,
                documentos: 2,
                ..Default::default()
            });
            a.mant_info = Some(Vec::new());
        })
    }

    #[test]
    fn mantenimiento_dice_con_que_tecla_se_ven_los_resumenes() {
        // Las filas «Resúmenes» y «Patrones» contaban 40 y 3 sin decir que sus
        // pestañas solo salen con Ctrl+O, y ninguna ayuda visible lo decía: la
        // hoja de atajos describía Ctrl+O como «Trace y Prompt». Sin el detalle
        // hay una pista con la tecla; con él ya están a la vista y sobra.
        let tecla = |t: &Textos| t.iter().any(|(s, _, _)| s.contains("Ctrl+O"));
        assert!(tecla(&mantenimiento_en(i18n::Lang::Es, false)), "sin el detalle, nada dice cómo abrir los resúmenes");
        assert!(!tecla(&mantenimiento_en(i18n::Lang::Es, true)), "con el detalle encendido la pista sobra");
        // Y la hoja de atajos —de la que sale también Ctrl+K— dice que Ctrl+O
        // es lo que abre Resúmenes y Patrones en Memoria.
        let (_, _, que) = crate::atajos::Atajo::TODOS
            .iter()
            .find(|(a, _, _)| *a == crate::atajos::Atajo::Detalle)
            .expect("Ctrl+O en la hoja");
        assert!(que.contains("Memoria") && que.contains("resúmenes"), "la hoja de atajos no dice qué hace Ctrl+O en Memoria: «{que}»");
    }

    #[test]
    fn mantenimiento_sale_entero_en_ingles() {
        // «· fijadas», «Retiradas», «sesiones destiladas» y «Documentos
        // ingeridos» no estaban en la tabla: `fila()` y `tr(nombre)` los pasaban
        // por `tr`, que devuelve el español cuando no encuentra la frase, y
        // ninguna guardia lo veía porque llegan por una variable. En inglés el
        // panel salía a medias y la purga decía «Delete Retiradas?».
        let t = mantenimiento_en(i18n::Lang::En, false);
        let hay = |p: &str| t.iter().any(|(s, _, _)| s == p);
        for es in ["· fijadas", "Retiradas", "sesiones destiladas", "Documentos ingeridos"] {
            assert!(!hay(es), "Mantenimiento en inglés pinta «{es}»");
        }
        for en in ["· pinned", "Retired", "distilled sessions", "Ingested documents"] {
            assert!(hay(en), "Mantenimiento en inglés no pinta «{en}»");
        }
        // Y los avisos que iban con el español escrito en un `format!`.
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::En);
        let copia = aviso_de_copia(7_549_747, std::path::Path::new(r"C:\copias\lucy.db"));
        let purga = aviso_de_purga(14);
        let c = |n: usize| lucy_core::consolidate::Cluster {
            canonical_id: 3,
            canonical_title: "revisa el spooler".into(),
            merged_ids: (0..n as i64).collect(),
            overlap_score: 0.834,
        };
        let (una, dos) = (linea_de_duplicado(&c(1)), linea_de_duplicado(&c(2)));
        i18n::set(previo);
        assert_eq!(copia, r"Backup saved: 7.2 MB at C:\copias\lucy.db");
        assert_eq!(purga, "14 rows removed.");
        assert_eq!(una, "· «revisa el spooler» absorbs 1 memory — 83 % alike");
        assert_eq!(dos, "· «revisa el spooler» absorbs 2 memories — 83 % alike");
    }

    #[test]
    fn apagar_el_detalle_en_resumenes_vuelve_a_lo_que_recuerda() {
        // Sin esto, la fila de pestañas dejaría de pintar la que se está viendo.
        let _g = crate::layout::turno_del_movimiento();
        set_motion(false);
        let t = pinta_y_luego(
            View::Memoria,
            ANCHO,
            ALTO,
            |a| {
                a.detalle = true;
                a.mem_tab = MemTab::Resumenes;
                a.cristales = Some(Ok(Vec::new()));
            },
            // SIN VEDA: volver a «Lo que recuerda» la relee entera, que es lo
            // que tiene que pasar, y aquí lee la base de la prueba en %TEMP%
            // (ver `db_path`), no la del operador.
            Some(Box::new(|a: &mut App| a.detalle = false)),
        );
        set_motion(true);
        assert!(t.iter().any(|(s, _, _)| s == "Siempre presente"), "no vuelve a «Lo que recuerda»");
    }

    #[test]
    #[should_panic(expected = "ha ido a la máquina del operador: memories::usadas_desde")]
    fn lo_usado_se_lee_por_la_veda_y_no_a_pelo() {
        // Lo que «Lo que recuerda» lee al pintarse pasa por `de_la_base`: una
        // prueba que se deje algo sin dar cae con su nombre en vez de leer
        // `%APPDATA%`.
        pinta_la_memoria(ALTO, |a| {
            let (m, u) = como_las_de_la_maquina(ahora_epoch());
            sin_base(a, m, u);
            a.mem_usadas = None;
        });
    }

    #[test]
    fn entrar_en_lo_que_recuerda_vuelve_a_leerlo_todo() {
        // Sin «↻ Recargar», entrar es la única forma de ver lo que Lucy apuntó
        // en la conversación de la que se viene. Sin pintar: con la marca puesta
        // la pestaña iría a la base, y esto solo mira que se pida.
        let mut a = App::new_con(None, false);
        a.mem_tab = MemTab::Mantenimiento;
        a.entra_en_pestana_de_memoria(MemTab::Recuerda);
        assert!(a.mems_leer, "entrar no vuelve a leer las memorias");
        assert!(a.principios_l.is_none() && a.nucleo_l.is_none() && a.en_prompt_l.is_none());
        assert!(a.mem_usadas.is_none() && a.docs_l.is_none());
        // Y llegar a la vista desde otra, también.
        let mut a = App::new_con(None, false);
        a.view = View::TerminalIa;
        a.ir_a(View::Memoria);
        assert!(a.mems_leer, "llegar a Memoria no relee lo que recuerda");
        // Pero no repintarla estando ya en ella.
        let mut a = App::new_con(None, false);
        a.view = View::Memoria;
        a.ir_a(View::Memoria);
        assert!(!a.mems_leer, "volver a pulsar Memoria estando en ella relee la base");
    }

    #[test]
    fn el_borrado_armado_es_de_una_clase_de_fila() {
        // Con la memoria 1 armada, el principio 1 no puede salir armado: desde que
        // los dos viven en la misma pestaña, la clave es la clase de la fila.
        let t = pinta_la_memoria(ALTO, |a| {
            sin_base(a, vec![memoria(1, "mira el disco", "Bien.", r#"["auto"]"#, 60)], Vec::new());
            a.principios_l = Some(Ok(vec![lucy_core::principles::Principio {
                id: 1,
                nombre: String::new(),
                regla: "Avisa antes de reiniciar".into(),
                ambito: None,
                prioridad: 1,
                activo: true,
            }]));
            a.mem_olvido = Some(("c:1".into(), vec![1]));
        });
        let vis = a_la_vista(&t);
        assert!(vis.contains(&"Quitar") && !vis.contains(&"¿Quitar?"), "el principio sale armado: {vis:?}");
    }

    #[test]
    fn texto_llano_quita_las_marcas_y_deja_el_texto() {
        for (md, llano) in [
            ("**Servicios** detenidos: `Spooler`", "Servicios detenidos: Spooler"),
            ("## Resultado\nEl almacén está **sano**.", "Resultado El almacén está sano."),
            ("- uno\n- dos\n1. tres", "uno dos tres"),
            ("> citado", "citado"),
            ("```powershell\nGet-Service\n```\nHecho.", "Hecho."),
            ("| a | b |\n|---|---|\nTexto", "Texto"),
            ("[el manual](https://x/y) dice ![logo](l.png)", "el manual dice logo"),
            ("libres de 476.amp;nbsp;Sobra &amp; basta", "libres de 476. Sobra & basta"),
            ("~~tachado~~ y __fuerte__", "tachado y fuerte"),
            // Lo que NO es una marca se queda.
            ("$_.Status y wuau_serv", "$_.Status y wuau_serv"),
            ("#930 es la memoria", "#930 es la memoria"),
            ("C:\\Windows\\Temp", "C:\\Windows\\Temp"),
            // Un asterisco o una comilla invertida que no cierran son un dato.
            ("Borré C:\\Temp\\*.tmp", "Borré C:\\Temp\\*.tmp"),
            ("5 * 3 = 15", "5 * 3 = 15"),
            ("la comilla ` suelta", "la comilla ` suelta"),
            ("**a**b y luego**", "ab y luego**"),
            // Y las que cierran, con lo que lleven dentro.
            ("***las dos***, *cursiva* y **fuerte con *otra* dentro**", "las dos, cursiva y fuerte con otra dentro"),
            ("`Get-ChildItem *.log` lista", "Get-ChildItem *.log lista"),
        ] {
            assert_eq!(texto_llano(md), llano, "de «{md}»");
        }
    }

    #[test]
    fn la_primera_frase_no_se_corta_en_una_abreviatura() {
        assert_eq!(
            primera_frase("El disco del sistema está bien de sitio. Lo demás también."),
            "El disco del sistema está bien de sitio."
        );
        assert_eq!(primera_frase("p. ej. el spooler"), "p. ej. el spooler");
        assert_eq!(primera_frase("Sin punto final"), "Sin punto final");
        assert_eq!(primera_frase("La versión instalada es la 10.0.19045 y está al día"), "La versión instalada es la 10.0.19045 y está al día");
    }

    #[test]
    fn el_renglon_de_debajo_sale_de_lo_que_escribe_from_turn() {
        // Ida y vuelta por el núcleo: lo que escribe `from_turn` lo deshace
        // `partes`, y la pantalla no deduce el formato por su cuenta.
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let cmds = vec![("Get-Service".to_string(), true), ("sfc /scannow".to_string(), false)];
        let n = lucy_core::memories::from_turn(&lucy_core::memories::Turno {
            pregunta: "revisa los servicios",
            respuesta: "**Todo bien**: no hay servicios caídos. Lo demás, igual.",
            comandos: &cmds,
            herramientas: 0,
            fallo: false,
        });
        let m = memoria(1, &n.title, &n.content, r#"["auto"]"#, 0);
        let uno = memoria(2, "x", "Se ejecutó:\n- whoami\n\nEres el administrador del dominio.", r#"["auto"]"#, 0);
        let nada = memoria(3, "x", "Sin comandos, la respuesta entera de una vez.", r#"["auto"]"#, 0);
        let (a, b, c) = (debajo(&m), debajo(&uno), debajo(&nada));
        i18n::set(previo);
        assert_eq!(a, "Ejecutó 2 comandos · Todo bien: no hay servicios caídos.");
        assert_eq!(b, "Ejecutó 1 comando · Eres el administrador del dominio.");
        assert_eq!(c, "Sin comandos, la respuesta entera de una vez.");
    }

    #[test]
    fn cada_memoria_cae_en_su_seccion() {
        let m = |tags: &str| memoria(1, "t", "c", tags, 0);
        assert_eq!(clase(&m(r#"["crystal","leccion"]"#)), Clase::Aprendido);
        assert_eq!(clase(&m(r#"["crystal","sesion"]"#)), Clase::Conversacion);
        assert_eq!(clase(&m(r#"["auto"]"#)), Clase::Conversacion);
        // Una nota que Lucy decidió guardar es algo que aprendió.
        assert_eq!(clase(&m(r#"["red","dns"]"#)), Clase::Aprendido);
        assert_eq!(clase(&m("")), Clase::Aprendido);
        // Y el prefijo de las destiladas no se lee: ya lo dice la sección.
        assert_eq!(titulo_visible(&memoria(1, "Lección: Parar el spooler antes", "c", "", 0)), "Parar el spooler antes");
        assert_eq!(titulo_visible(&memoria(1, "Sesión: Se miró el disco", "c", "", 0)), "Se miró el disco");
        assert_eq!(titulo_visible(&memoria(1, "  ", "**Hay** sitio de sobra en el disco. Y más.", "", 0)), "Hay sitio de sobra en el disco.");
    }
}
