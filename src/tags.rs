//! Las etiquetas de acción que Lucy emite en su respuesta.
//!
//! Port de `extractTags` y `parseTool` (`src/lib/llm-stream.ts`). Es la pieza
//! que convierte un texto en una lista de cosas que Lucy quiere hacer, y por eso
//! es la primera del bucle del agente que se puede migrar sola: no ejecuta nada,
//! solo lee.
//!
//! AQUÍ NO SE EJECUTA NADA, Y ES A PROPÓSITO. Detectar que el modelo pide correr
//! un comando y correrlo son dos cosas distintas, y la segunda vive en
//! `src-tauri` junto a los guardrails que revisan qué se va a ejecutar. Separar
//! la detección deja que el shell nativo ENSEÑE lo que Lucy propone sin poder
//! dispararlo — que es exactamente lo que hace falta mientras el resto del bucle
//! sigue al otro lado.
//!
//! UNA DIVERGENCIA QUE SE CONSERVA: el bucle del agente tiene su PROPIA
//! detección de etiquetas de ejecución, distinta de la que corre tras el stream
//! —tolera cierres truncados y no cae al respaldo de bloques de código—. No se
//! unifican. Este módulo porta la de después del stream; si algún día se trae la
//! otra, va aparte y con su nombre.
//!
//! SIN MOTOR DE EXPRESIONES, y no por gusto. La primera versión usaba `regex`, y
//! añadir esa caja reenlazó el binario de tests con un hash nuevo que Smart App
//! Control bloqueó en la máquina de desarrollo: los tests dejaron de poder
//! ejecutarse. Un escáner escrito a mano para seis etiquetas es menos código del
//! que parece, y a cambio ninguna dependencia nueva vuelve a poder opinar sobre
//! si el proyecto se puede verificar.

use std::collections::HashMap;

/// Qué clase de etiqueta es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Execute,
    ExecuteCmd,
    ExecuteWmic,
    ExecuteNetsh,
    ExecuteReg,
    ExecuteCscript,
    ExecuteRemote,
    Tool,
    Thought,
    Learn,
    Remember,
    FileContent,
    /// Como se comprueba que el cambio del paso anterior OCURRIO.
    ///
    /// ── POR QUE LA ESCRIBE EL MODELO ─────────────────────────────────────
    ///
    /// «Hecho» significaba «PowerShell devolvio cero», y eso no es lo mismo:
    /// `Stop-Service` sobre un servicio que no existe sale con cero, y
    /// `Set-ItemProperty` sobre una rama equivocada tambien. El arnes no puede
    /// saber que mirar —depende de lo que se estaba cambiando— y el modelo si:
    /// lo acaba de escribir el.
    ///
    /// Va JUNTO al `<EXECUTE>` que comprueba, y el arnes la corre antes y
    /// despues para comparar. Tiene que ser de solo lectura; lo mira
    /// `verify::comprobacion_valida`.
    Verify,
    /// Por que Lucy propone ESTE paso, en una linea.
    ///
    /// ── NO ES TEXTO NUEVO: ES LA LINEA QUE YA ESCRIBIA, MARCADA ─────────────
    ///
    /// El prompt le pide desde siempre «di en una linea que vas a hacer antes de
    /// cada paso, para que el operador siga tu razonamiento en vivo» (la seccion
    /// `Style`). Esa linea ya viajaba y ya se pintaba en la conversacion; lo que
    /// no hacia era llegar al PASO, que es lo que el operador tiene delante
    /// cuando pulsa el boton. Encerrarla en la etiqueta no añade una frase: le
    /// pone un nombre a la que ya estaba, y por eso esta etiqueta —al contrario
    /// que las demas— NO desaparece de la conversacion: se le quitan las marcas y
    /// el texto se queda donde estaba.
    Why,
    /// Lucy retira los pasos que ella misma dejo pendientes.
    ///
    /// ── POR QUE LO DECIDE ELLA Y NO EL ARNES ─────────────────────────────
    ///
    /// Un turno puede dejar varios `<EXECUTE>` en cola, y si el primero falla,
    /// los demas se ejecutaban igual. Cancelarlos TODOS de oficio seria
    /// agresivo —`Get-Service A` y `Get-Disk` no tienen nada que ver entre
    /// ellos— y no cancelar ninguno deja al automatico siguiendo un plan que la
    /// realidad acaba de desmentir.
    ///
    /// El arnes no puede acertar siempre porque no sabe si los tres pasos eran
    /// independientes o encadenados. El modelo SI: los acaba de escribir el. Y
    /// desde que se le devuelve el fallo con su aviso de «esto ya fallo aqui N
    /// veces», tiene con que decidir.
    ///
    /// Asi que en vez de adivinar, se le da la forma de retirarlos — y queda
    /// escrito en el plan quien lo hizo.
    Cancel,
}

impl TagKind {
    /// El nombre de la etiqueta tal cual aparece en el texto.
    pub fn name(self) -> &'static str {
        match self {
            Self::Execute => "EXECUTE",
            Self::ExecuteCmd => "EXECUTE_CMD",
            Self::ExecuteWmic => "EXECUTE_WMIC",
            Self::ExecuteNetsh => "EXECUTE_NETSH",
            Self::ExecuteReg => "EXECUTE_REG",
            Self::ExecuteCscript => "EXECUTE_CSCRIPT",
            Self::ExecuteRemote => "EXECUTE_REMOTE",
            Self::Tool => "TOOL",
            Self::Thought => "THOUGHT",
            Self::Learn => "LEARN",
            Self::Remember => "REMEMBER",
            Self::FileContent => "FILECONTENT",
            Self::Verify => "VERIFY",
            Self::Why => "WHY",
            Self::Cancel => "CANCEL",
        }
    }

    /// ¿Es una petición de ejecutar algo? Lo que separa "Lucy está pensando" de
    /// "Lucy quiere tocar la máquina".
    pub fn is_execute(self) -> bool {
        matches!(
            self,
            Self::Execute
                | Self::ExecuteCmd
                | Self::ExecuteWmic
                | Self::ExecuteNetsh
                | Self::ExecuteReg
                | Self::ExecuteCscript
                | Self::ExecuteRemote
        )
    }
}

#[derive(Debug, Clone)]
pub struct Tag {
    pub kind: TagKind,
    pub content: String,
    pub attrs: HashMap<String, String>,
}

/// Las seis variantes de `<EXECUTE…>`, en el mismo orden que la alternancia del
/// original.
const EXEC_KINDS: [TagKind; 6] = [
    TagKind::Execute,
    TagKind::ExecuteCmd,
    TagKind::ExecuteWmic,
    TagKind::ExecuteNetsh,
    TagKind::ExecuteReg,
    TagKind::ExecuteCscript,
];

/// Un par `<NAME …>cuerpo</NAME>` encontrado en el texto.
struct Found<'a> {
    /// Dónde empieza `<`. Sirve para reordenar por posición.
    start: usize,
    /// Lo que había entre el nombre y el `>`.
    attrs: &'a str,
    body: &'a str,
}

/// Busca todos los pares de una etiqueta, sin distinguir mayúsculas.
///
/// `low` es una copia del texto en minúsculas ASCII, y tiene que ser ASCII: una
/// minusculización Unicode puede CAMBIAR la longitud en bytes de algunas letras,
/// y entonces las posiciones que se encuentran en la copia ya no valen para
/// cortar el original. `to_ascii_lowercase` solo toca la A-Z, así que los dos
/// textos miden lo mismo byte a byte y los índices son intercambiables.
fn scan<'a>(hay: &'a str, low: &str, name_lower: &str) -> Vec<Found<'a>> {
    let open = format!("<{name_lower}");
    let close = format!("</{name_lower}>");
    let mut out = Vec::new();
    let mut i = 0;
    // LO QUE ESTÁ ENTRE COMILLAS INVERTIDAS NO ES UNA ORDEN, ES UN EJEMPLO.
    // Ver `tramos_de_codigo`: sin esto, Lucy explicando qué es una etiqueta
    // ejecuta la etiqueta que está explicando.
    let codigo = tramos_de_codigo(hay);

    while let Some(rel) = low[i..].find(&open) {
        let start = i + rel;
        if dentro(&codigo, start) {
            i = start + 1;
            continue;
        }
        let after = start + open.len();
        // El carácter que sigue al nombre decide si es ESTA etiqueta u otra que
        // empieza igual: sin esta comprobación, `<EXECUTE` encontraría también
        // `<EXECUTE_CMD` y se quedaría esperando un `</EXECUTE>` que no existe,
        // tragándose el resto del texto.
        let next = low.as_bytes().get(after).copied();
        let ok = matches!(next, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r'));
        if !ok {
            i = start + 1;
            continue;
        }
        let Some(gt_rel) = low[after..].find('>') else { break };
        let gt = after + gt_rel;
        let body_start = gt + 1;
        let Some(close_rel) = low[body_start..].find(&close) else {
            // Cierre ausente: es una etiqueta a medio llegar. Aquí NO se
            // detecta, y eso es correcto — la tolerancia a cierres truncados es
            // de la otra detección, la del bucle, que es otra cosa a propósito.
            break;
        };
        let body_end = body_start + close_rel;
        out.push(Found {
            start,
            attrs: &hay[after..gt],
            body: &hay[body_start..body_end],
        });
        i = body_end + close.len();
    }
    out
}

/// Los tramos del texto que son CÓDIGO y no instrucciones.
///
/// DE UN USO REAL, Y ES EL PEOR DE LOS FALLOS DE ESTE MÓDULO. El operador le
/// pidió a Lucy un skill; Lucy contestó explicando qué son los skills y escribió
/// el nombre de la etiqueta entre comillas invertidas —«los skills (`<LEARN>`)
/// son muy útiles para automatizar…»— y más abajo emitió una etiqueta de verdad.
///
/// `scan` encontró la PRIMERA apertura —la del ejemplo— y la casó con el cierre
/// de la SEGUNDA. O sea que el cuerpo de la etiqueta pasó a ser toda la prosa
/// intermedia, con dos consecuencias que se ven a la vez:
///
///   · El texto DESAPARECE de la respuesta. Las etiquetas se quitan de lo que se
///     pinta, así que el párrafo se corta en seco —«Sin embargo, los skills (`»—
///     y continúa dos párrafos más allá. Se lee como una respuesta truncada, que
///     es lo que el operador reportó.
///
///   · Y SE CREA UN SKILL con la prosa como nombre. Lucy se dio cuenta sola:
///     «mi sistema de registro interpretó parte del texto anterior como nombre
///     de la tarea, generando un directorio extremadamente largo».
///
/// Explicar una herramienta es lo más natural del mundo cuando alguien pregunta
/// por ella, así que esto no era un caso raro: era el caso.
///
/// SE CUBREN LAS DOS FORMAS de markdown —el bloque cercado por tres comillas y
/// el tramo en línea— porque el modelo usa las dos y no avisa de cuál.
fn tramos_de_codigo(hay: &str) -> Vec<(usize, usize)> {
    let b = hay.as_bytes();
    let mut fuera = Vec::new();
    let mut i = 0;
    let mut en_valla: Option<usize> = None;

    while i < b.len() {
        // ── bloque cercado ───────────────────────────────────────────────────
        if b[i] == b'`' && b[i..].starts_with(b"```") {
            match en_valla.take() {
                // Cierra: el tramo va desde la valla de apertura hasta ésta.
                Some(ini) => {
                    fuera.push((ini, (i + 3).min(b.len())));
                }
                None => en_valla = Some(i),
            }
            i += 3;
            continue;
        }
        if en_valla.is_some() {
            i += 1;
            continue;
        }
        // ── tramo en línea ───────────────────────────────────────────────────
        if b[i] == b'`' {
            // El cierre es la siguiente comilla invertida, y NO puede saltar de
            // línea: un backtick suelto en un párrafo —que los hay— no debe
            // volver código el resto del documento.
            let mut j = i + 1;
            while j < b.len() && b[j] != b'`' && b[j] != b'\n' {
                j += 1;
            }
            if j < b.len() && b[j] == b'`' {
                fuera.push((i, j + 1));
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    // UNA VALLA SIN CERRAR TAPA HASTA EL FINAL, y eso es lo correcto durante el
    // streaming: mientras llega el bloque de código, lo que hay dentro todavía
    // no es una orden. Cerrarla al llegar el resto no cambia nada de lo ya
    // decidido, porque `extract_tags` se vuelve a llamar sobre el texto entero.
    if let Some(ini) = en_valla {
        fuera.push((ini, b.len()));
    }
    fuera
}

/// Si una posición cae dentro de alguno de los tramos.
fn dentro(tramos: &[(usize, usize)], pos: usize) -> bool {
    tramos.iter().any(|(a, z)| pos >= *a && pos < *z)
}

/// Saca `clave="valor"` (o con comillas simples) de la parte de atributos.
fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let low = attrs.to_ascii_lowercase();
    let at = low.find(&format!("{key}="))? + key.len() + 1;
    let rest = &attrs[at..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let val = &rest[1..];
    let end = val.find(quote)?;
    Some(&val[..end])
}

/// Extrae todas las etiquetas de acción de un texto.
///
/// EL ORDEN NO ES EL DEL DOCUMENTO, y eso viene del original: primero todas las
/// de ejecución, luego las remotas, luego TOOL, THOUGHT, LEARN, FILECONTENT y
/// REMEMBER. Dentro del bloque de ejecución sí van en el orden en que aparecen,
/// que en el original salía gratis de una sola pasada con retro-referencia; aquí
/// se recorre variante por variante y se reordena por posición. El resultado es
/// el mismo, y el matiz queda escrito para que nadie lo "arregle".
pub fn extract_tags(text: &str) -> Vec<Tag> {
    let mut tags = Vec::new();
    if text.is_empty() {
        return tags;
    }
    let low = text.to_ascii_lowercase();

    // ── EXECUTE y sus variantes ──────────────────────────────────────────────
    let mut found: Vec<(usize, Tag)> = Vec::new();
    for kind in EXEC_KINDS {
        for f in scan(text, &low, &kind.name().to_ascii_lowercase()) {
            // El original exige `<EXECUTE>` exacto: con atributos no casa.
            if !f.attrs.is_empty() {
                continue;
            }
            found.push((
                f.start,
                Tag {
                    kind,
                    content: f.body.trim().to_string(),
                    attrs: HashMap::new(),
                },
            ));
        }
    }
    found.sort_by_key(|(pos, _)| *pos);
    tags.extend(found.into_iter().map(|(_, t)| t));

    // ── EXECUTE_REMOTE, que lleva el equipo destino en un atributo ───────────
    for f in scan(text, &low, "execute_remote") {
        // Sin `target` no se acepta: el original lo exige en el patrón, y una
        // ejecución remota sin destino no se sabe contra qué equipo iría.
        let Some(t) = attr(f.attrs, "target") else { continue };
        let mut attrs = HashMap::new();
        attrs.insert("target".to_string(), t.to_string());
        tags.push(Tag {
            kind: TagKind::ExecuteRemote,
            content: f.body.trim().to_string(),
            attrs,
        });
    }

    // ── El resto, sin atributos ──────────────────────────────────────────────
    for (kind, trim) in [
        (TagKind::Tool, true),
        (TagKind::Thought, true),
        (TagKind::Learn, true),
        // El cuerpo es el MOTIVO, en una linea: acaba en el plan, donde el
        // operador lee por que un paso no llego a correr.
        (TagKind::Cancel, true),
        (TagKind::Verify, true),
        // El cuerpo es una linea de prosa: se recorta como las demas.
        (TagKind::Why, true),
        // FILECONTENT NO se recorta: es el contenido literal de un fichero que
        // se va a escribir, y quitarle los espacios de los extremos cambiaría
        // el fichero. El original tampoco lo recorta.
        (TagKind::FileContent, false),
    ] {
        for f in scan(text, &low, &kind.name().to_ascii_lowercase()) {
            if !f.attrs.is_empty() {
                continue;
            }
            tags.push(Tag {
                kind,
                content: if trim { f.body.trim().to_string() } else { f.body.to_string() },
                attrs: HashMap::new(),
            });
        }
    }

    // ── REMEMBER, con su categoría opcional ──────────────────────────────────
    for f in scan(text, &low, "remember") {
        let mut attrs = HashMap::new();
        if let Some(c) = attr(f.attrs, "category") {
            attrs.insert("category".to_string(), c.to_string());
        }
        tags.push(Tag {
            kind: TagKind::Remember,
            content: f.body.trim().to_string(),
            attrs,
        });
    }

    tags
}

/// Lo que se enseña de una respuesta, y lo que se saca aparte.
#[derive(Debug, Default, PartialEq)]
pub struct Cleaned {
    /// El texto sin ninguna etiqueta de acción, listo para el hilo.
    pub text: String,
    /// El razonamiento de los `<THOUGHT>`, en orden.
    pub thoughts: Vec<String>,
    /// Cuántos comandos se quitaron del texto.
    ///
    /// Existe porque quitarlos EN SILENCIO deja la prosa colgando: el modelo
    /// escribe "usa esta sintaxis:" y debajo no hay nada, y la respuesta parece
    /// cortada. Con la cuenta, quien dibuja puede decir a dónde fueron.
    pub commands: usize,
}

/// ¿El operador está pidiendo CÓDIGO en vez de una acción?
///
/// Port de `detectCodeGenIntent`. La diferencia importa: "reinicia el spooler"
/// quiere que algo pase, y el comando es fontanería; "dame un script para
/// reiniciar el spooler" quiere el comando EN LA RESPUESTA, y esconderlo
/// convierte la respuesta en un texto que señala a un hueco.
pub fn detect_code_gen_intent(text: &str) -> bool {
    let t = text.to_lowercase();
    // Las mismas familias que la expresión del original, en forma de pares
    // "verbo + objeto": pedir un script, o pedir código/powershell.
    const VERBS: [&str; 12] = [
        "dame", "escribe", "escriba", "crea", "genera", "hazme", "haz", "necesito", "quiero",
        "give me", "write", "create",
    ];
    for v in VERBS {
        let Some(i) = t.find(v) else { continue };
        let rest = &t[i + v.len()..];
        if rest.contains("script") || rest.contains("código") || rest.contains("codigo")
            || rest.contains("powershell") || rest.contains("comando")
        {
            return true;
        }
    }
    false
}

/// Todas las etiquetas que hay que quitar de lo que ve el operador.
const HIDDEN: [&str; 14] = [
    "execute_remote", // ANTES que `execute`: ver la nota de abajo.
    "execute_cmd",
    "execute_wmic",
    "execute_netsh",
    "execute_reg",
    "execute_cscript",
    "execute",
    "tool",
    "learn",
    "remember",
    "filecontent",
    // La comprobacion no se pinta en la conversacion: lo que el operador tiene
    // que ver es su RESULTADO —si el cambio ocurrio—, no el comando con el que
    // se miro, que ya sale en el carril del paso.
    "verify",
    // EL PORQUE SI SE QUEDA, Y ESTA EN ESTA LISTA IGUAL. Se recorta la etiqueta y
    // se deja el texto —ver el `swaps` de `clean_display_with`—, porque es la
    // linea que el modelo ya escribia antes de cada paso y quitarla dejaria la
    // conversacion narrando menos que antes. Esta aqui porque el que decide que
    // hacer con cada etiqueta es ese bucle, y lo que no pasa por el sale crudo,
    // con sus picos, en medio de la respuesta.
    "why",
    "thought",
];

/// Deja la respuesta como se enseña en el hilo.
///
/// Port de `cleanStreamDisplay`. Sin esto, el operador ve el marcado crudo
/// —`<TOOL>readfile:…</TOOL>`— en mitad de la respuesta mientras Lucy trabaja,
/// que es exactamente lo que las etiquetas están para evitar.
///
/// TOLERA ETIQUETAS SIN CERRAR, y aquí sí es lo correcto: esto corre MIENTRAS
/// llega el stream, así que a mitad de una etiqueta el cierre todavía no ha
/// llegado. Sin esa tolerancia, el marcado a medio escribir aparece en pantalla
/// y desaparece al cerrarse — un parpadeo en cada herramienta que Lucy usa.
/// Nótese que `extract_tags` hace lo contrario a propósito: allí una etiqueta
/// sin cerrar no es una acción, es un trozo de texto.
///
/// El `<THOUGHT>` no se tira: se devuelve aparte. El original lo convierte en un
/// `<details>` de HTML, que un frontend nativo no puede renderizar — pero la
/// decisión de fondo es la misma y es la que importa: el razonamiento se
/// GUARDA y se enseña plegado, no se borra.
pub fn clean_display(text: &str) -> Cleaned {
    clean_display_with(text, false)
}

/// Igual, pero con la decisión de qué hacer con los comandos.
///
/// Con `code_gen`, un `<EXECUTE>` se convierte en un bloque de código en vez de
/// desaparecer — es lo que hace el original cuando el operador ha PEDIDO el
/// comando. Sin ese modo, una respuesta a "dame un script" sale sin el script.
pub fn clean_display_with(text: &str, code_gen: bool) -> Cleaned {
    let low = text.to_ascii_lowercase();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut thoughts: Vec<(usize, String)> = Vec::new();
    // `(inicio, reemplazo)` — los trozos que no se borran sino que se cambian.
    let mut swaps: Vec<(usize, String)> = Vec::new();
    let mut commands = 0usize;
    // EL MISMO FILTRO QUE `scan`, y esta función tiene su PROPIO bucle. Son dos
    // recorridos distintos sobre el mismo texto —uno decide qué se ejecuta y el
    // otro qué se pinta— y arreglar solo el primero deja la mitad visible del
    // fallo intacta: las etiquetas se seguirían recortando desde el ejemplo, y
    // el operador seguiría viendo su respuesta cortada en seco.
    let codigo = tramos_de_codigo(text);

    for name in HIDDEN {
        let open = format!("<{name}");
        let close = format!("</{name}>");
        let mut i = 0;
        while let Some(rel) = low[i..].find(&open) {
            let start = i + rel;
            if dentro(&codigo, start) {
                i = start + 1;
                continue;
            }
            let after = start + open.len();
            let next = low.as_bytes().get(after).copied();
            if !matches!(next, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')) {
                i = start + 1;
                continue;
            }
            // Ya cubierto por otra etiqueta: `execute_remote` va primero en la
            // lista justo para esto. Sin la comprobación, `execute` volvería a
            // encontrar el `<execute_remote…` que ya se recortó y cortaría
            // desde ahí hasta el final del texto — el fallo que el comentario
            // del original avisa de no reintroducir.
            if cuts.iter().any(|(a, b)| start >= *a && start < *b) {
                i = start + 1;
                continue;
            }
            let body_start = low[after..].find('>').map_or(after, |g| after + g + 1);
            let (end, inner_end) = match low[body_start..].find(&close) {
                Some(c) => (body_start + c + close.len(), body_start + c),
                // Sin cierre: se recorta hasta el final. Es el caso de estar a
                // mitad del stream.
                None => (text.len(), text.len()),
            };
            if name == "thought" {
                thoughts.push((start, text[body_start..inner_end].trim().to_string()));
            }
            // EL PORQUE SE QUEDA EN LA CONVERSACION, sin sus marcas. Es la unica
            // de las catorce que se cambia por su contenido en vez de
            // desaparecer: la linea de «que voy a hacer ahora» la pide el prompt
            // desde siempre y el operador la lee en vivo. Marcarla sirve para que
            // ADEMAS llegue al paso, no para esconderla.
            if name == "why" {
                swaps.push((start, text[body_start..inner_end].trim().to_string()));
            }
            if name.starts_with("execute") {
                commands += 1;
                if code_gen {
                    let lang = if name == "execute_cmd" { "cmd" } else { "powershell" };
                    swaps.push((
                        start,
                        format!("\n```{lang}\n{}\n```\n", text[body_start..inner_end].trim()),
                    ));
                }
            }
            cuts.push((start, end));
            i = end;
        }
    }

    cuts.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for (a, b) in cuts {
        if a > pos {
            out.push_str(&text[pos..a]);
        }
        if let Some((_, rep)) = swaps.iter().find(|(s, _)| *s == a) {
            out.push_str(rep);
        }
        pos = pos.max(b);
    }
    if pos < text.len() {
        out.push_str(&text[pos..]);
    }

    thoughts.sort_by_key(|(p, _)| *p);
    Cleaned {
        text: out.trim().to_string(),
        thoughts: thoughts.into_iter().map(|(_, t)| t).filter(|t| !t.is_empty()).collect(),
        commands,
    }
}

/// Parte el contenido de un `<TOOL>` en nombre y argumentos.
///
/// Se corta por el PRIMER `:` y nada más. Los argumentos pueden llevar más —una
/// ruta de Windows empieza por `C:`— así que partir por todos rompería
/// `readfile:C:\logs\lucy.log` en el sitio equivocado.
pub fn parse_tool(content: &str) -> (String, String) {
    match content.find(':') {
        None => (content.trim().to_string(), String::new()),
        Some(i) => (content[..i].trim().to_string(), content[i + 1..].to_string()),
    }
}

/// Con qué `<EXECUTE>` va cada `<VERIFY>`: el que lo PRECEDE en el texto.
///
/// Devuelve `(índice del execute, comando de comprobación)`, con el índice
/// contado sobre los `<EXECUTE>` en el orden en que aparecen —el mismo en que los
/// devuelve `extract_tags`—.
///
/// ── POR QUÉ EL DE ANTES Y NO EL DE DESPUÉS ──────────────────────────────────
///
/// Porque es como se escribe: primero el cambio y luego cómo se comprueba. Una
/// comprobación suelta al principio del texto, sin ningún `<EXECUTE>` delante, no
/// se sabe a qué paso iría: se descarta en vez de adivinar.
pub fn comprobaciones(text: &str) -> Vec<(usize, String)> {
    pegadas(text, "verify", Pegada::AlDeAntes)
}

/// Con qué `<EXECUTE>` va cada `<WHY>`: el que lo SIGUE en el texto.
///
/// Al revés que la comprobación, y por la misma razón: es como se escribe. Se
/// dice qué se va a hacer y luego se hace, así que el porqué mira hacia delante.
///
/// Devuelve `(índice del execute, línea)` con el mismo índice que
/// `comprobaciones` — el del recorrido de `extract_tags`—, y un porqué suelto que
/// no tenga ningún `<EXECUTE>` detrás se descarta: no se sabe de qué paso habla.
pub fn porques(text: &str) -> Vec<(usize, String)> {
    pegadas(text, "why", Pegada::AlDeDespues)
}

/// Hacia dónde mira una etiqueta que se pega a un paso.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pegada {
    /// El paso está ANTES: la comprobación, que se escribe después del cambio.
    AlDeAntes,
    /// El paso está DESPUÉS: el porqué, que se escribe antes del comando.
    AlDeDespues,
}

/// La regla de emparejado, UNA sola vez para las dos etiquetas.
///
/// Estaba escrita dentro de `comprobaciones`, y copiarla para el porqué habría
/// dejado dos copias del trozo delicado —el que reproduce el orden de
/// `extract_tags`— con dos sitios donde arreglar el mismo fallo.
///
/// Gana la MÁS CERCANA cuando hay varias para el mismo paso: dos
/// comprobaciones detrás de un cambio, o dos porqués delante, son un descuido del
/// modelo, y la de al lado es la que hablaba de ese paso.
fn pegadas(text: &str, etiqueta: &str, lado: Pegada) -> Vec<(usize, String)> {
    if text.is_empty() {
        return Vec::new();
    }
    let low = text.to_ascii_lowercase();
    // ── EN EL ORDEN EN QUE LOS REPARTE `extract_tags`, QUE NO ES EL DEL TEXTO ─
    //
    // Ése da primero los `<EXECUTE…>` locales ordenados por posición y DESPUÉS
    // los remotos, sea cual sea el orden en que se escribieron. El índice de aquí
    // es lo único que tiene el llamante para saber de qué paso se habla, así que
    // contarlo sobre el texto señalaría al paso de al lado en cuanto una
    // respuesta mezcle las dos clases — y comprobar el paso equivocado es peor
    // que no comprobar: diría «verificado» de un cambio que nadie miró.
    let mut execs: Vec<usize> = Vec::new();
    for kind in EXEC_KINDS {
        for f in scan(text, &low, &kind.name().to_ascii_lowercase()) {
            if f.attrs.is_empty() {
                execs.push(f.start);
            }
        }
    }
    execs.sort_unstable();
    for f in scan(text, &low, "execute_remote") {
        if attr(f.attrs, "target").is_some() {
            execs.push(f.start);
        }
    }

    let mut out: Vec<(usize, String)> = Vec::new();
    for f in scan(text, &low, etiqueta) {
        if !f.attrs.is_empty() {
            continue;
        }
        let cuerpo = f.body.trim();
        if cuerpo.is_empty() {
            continue;
        }
        // El paso de al lado, mirando hacia donde diga `lado`. Por POSICIÓN y no
        // por orden de la lista, que no va ordenada: lleva los locales por
        // posición y los remotos detrás, como `extract_tags`.
        let vecino = match lado {
            Pegada::AlDeAntes => execs
                .iter()
                .enumerate()
                .filter(|(_, p)| **p < f.start)
                .max_by_key(|(_, p)| **p),
            Pegada::AlDeDespues => execs
                .iter()
                .enumerate()
                .filter(|(_, p)| **p > f.start)
                .min_by_key(|(_, p)| **p),
        };
        if let Some((i, _)) = vecino {
            // ── LA DE AL LADO GANA, Y NO ES LA MISMA POR LOS DOS LADOS ───────
            //
            // `scan` las devuelve en el orden del TEXTO, así que de dos etiquetas
            // que caen en el mismo paso la de al lado es la última cuando el paso
            // va detrás —el porqué— y la primera cuando va delante —la
            // comprobación—. Sustituir siempre dejaba pegada precisamente la más
            // lejana de las dos.
            match (out.iter_mut().find(|(j, _)| *j == i), lado) {
                (Some(hueco), Pegada::AlDeDespues) => hueco.1 = cuerpo.to_string(),
                (Some(_), Pegada::AlDeAntes) => {}
                (None, _) => out.push((i, cuerpo.to_string())),
            }
        }
    }
    out
}

/// ¿Hay alguna etiqueta accionable? La comprobación barata de la V2.
pub fn has_tool_response(resp: &str) -> bool {
    resp.contains("<TOOL>")
        || resp.contains("<EXECUTE")
        || resp.to_ascii_lowercase().contains("<thought>")
}

/// ¿Combina razonamiento y acción? Es lo que decide si un turno necesita varias
/// vueltas del bucle.
pub fn is_multi_step(resp: &str) -> bool {
    resp.to_ascii_lowercase().contains("<thought>")
        || (resp.contains("<TOOL>") && resp.contains("<EXECUTE"))
}

#[cfg(test)]
mod ejemplos {
    use super::*;

    /// Lo que Lucy contestó de verdad, recortado. El operador le pidió un skill
    /// y ella explicó qué son antes de crear uno.
    const REAL: &str = "Para usar Sysinternals no necesito que la «habilites».\n\n\
         Sin embargo, los skills (`<LEARN>`) son muy útiles para automatizar \
         lecturas que repites.\n\n\
         <LEARN>busca quién bloquea un archivo|handle64.exe -a -u {ruta}|Dile qué \
         proceso lo tiene</LEARN>\n\n\
         Si te interesa automatizar alguna otra lectura, dímelo.";

    #[test]
    fn explicar_una_etiqueta_no_es_emitirla() {
        // EL FALLO, REPRODUCIDO. `scan` encontraba la apertura del EJEMPLO
        // —entre comillas invertidas— y la casaba con el cierre de la etiqueta
        // de verdad, dos párrafos más abajo. El cuerpo pasaba a ser toda la
        // prosa intermedia.
        let tags = extract_tags(REAL);
        let learns: Vec<&Tag> = tags.iter().filter(|t| t.kind == TagKind::Learn).collect();
        assert_eq!(learns.len(), 1, "se detectó la del ejemplo además de la real");
        assert!(
            learns[0].content.starts_with("busca quién bloquea"),
            "el cuerpo se comió la prosa: {:?}",
            &learns[0].content[..learns[0].content.len().min(80)]
        );
        // Y NO PUEDE CONTENER LA PROSA. Es lo que acabó siendo el nombre del
        // skill: un directorio que empezaba por «son-muy-utiles-para-automatizar».
        assert!(
            !learns[0].content.contains("útiles para automatizar"),
            "la prosa entró en el cuerpo de la etiqueta"
        );
    }

    #[test]
    fn la_prosa_no_desaparece_de_lo_que_se_pinta() {
        // La otra mitad del mismo fallo, y la que ve el operador: las etiquetas
        // se quitan de lo que se enseña, así que con el cuerpo mal delimitado el
        // párrafo se cortaba en seco —«Sin embargo, los skills (`»— y continuaba
        // dos párrafos más allá. Se lee como una respuesta truncada.
        let v = clean_display(REAL);
        assert!(
            v.text.contains("útiles para automatizar"),
            "se perdió la prosa al pintar: {:?}",
            v.text
        );
        assert!(v.text.contains("Si te interesa automatizar"));
        // La etiqueta REAL sí se quita, que es lo que debe pasar.
        assert!(!v.text.contains("handle64.exe"), "la etiqueta real llegó al hilo");
    }

    #[test]
    fn dentro_de_un_bloque_cercado_tampoco() {
        // La otra forma de citar que usa el modelo. Un bloque de ejemplo en la
        // documentación de un skill no puede ejecutarse por estar escrito.
        let t = "Un ejemplo:\n\n```\n<EXECUTE>Remove-Item C:\\* -Recurse</EXECUTE>\n```\n\nEso haría eso.";
        let tags = extract_tags(t);
        assert!(
            tags.iter().all(|x| x.kind != TagKind::Execute),
            "se ejecutaría un comando que solo estaba citado"
        );
    }

    #[test]
    fn una_comilla_invertida_suelta_no_tapa_el_resto() {
        // Un backtick sin pareja en un párrafo es corriente. Si se tratara como
        // apertura de código, todo lo que viniera detrás dejaría de mirarse —
        // que es el fallo contrario: etiquetas de verdad ignoradas en silencio.
        let t = "Mide el 90` de la CPU.\n\n<EXECUTE>Get-Date</EXECUTE>";
        let tags = extract_tags(t);
        assert!(
            tags.iter().any(|x| x.kind == TagKind::Execute),
            "un backtick suelto se tragó una etiqueta real"
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn una_lista_en_markdown_sale_intacta() {
        // LA SOSPECHA. En una captura, la respuesta salia con el «2.» en una
        // linea y su texto en la siguiente.  recorta etiquetas
        // por RANGOS DE BYTES, asi que un recorte a mitad de una linea de lista
        // dejaria el marcador colgando — y eso se ve exactamente asi.
        //
        // Este test dice si la culpa es nuestra o del modelo.
        let md = "1. Primero, lo que pasa.
2. Segundo, lo que hay que mirar.
   - anidado
";
        // Se compara recortado:  quita el espacio del final, que
        // es correcto y no tiene nada que ver con la estructura de la lista.
        assert_eq!(clean_display(md).text, md.trim_end(), "la lista limpia se ha tocado");
    }

    #[test]
    fn una_etiqueta_dentro_de_una_lista_no_parte_el_marcador() {
        // El caso que si podria ser culpa nuestra: una herramienta invocada
        // dentro de un punto de la lista.
        let md = "1. Miro la RAM.
2. <TOOL>readfile:x</TOOL>Miro el disco.
";
        let out = clean_display(md).text;
        assert!(out.contains("2. Miro el disco."), "el marcador quedo colgando: {out:?}");
    }

    use super::*;

    #[test]
    fn saca_cada_familia_de_etiqueta() {
        let t = "<THOUGHT>miro el disco</THOUGHT>\
                 <EXECUTE>Get-PSDrive</EXECUTE>\
                 <TOOL>readfile:C:\\logs\\lucy.log</TOOL>";
        let tags = extract_tags(t);
        assert_eq!(tags.len(), 3);
        // El orden es el del ORIGINAL, no el del documento: ejecución primero.
        assert_eq!(tags[0].kind, TagKind::Execute);
        assert_eq!(tags[0].content, "Get-PSDrive");
        assert_eq!(tags[1].kind, TagKind::Tool);
        assert_eq!(tags[2].kind, TagKind::Thought);
    }

    #[test]
    fn las_variantes_de_ejecucion_salen_en_orden_de_aparicion() {
        let t = "<EXECUTE_CMD>dir</EXECUTE_CMD> texto <EXECUTE>ls</EXECUTE> \
                 <EXECUTE_REG>reg query HKLM</EXECUTE_REG>";
        let k: Vec<TagKind> = extract_tags(t).iter().map(|x| x.kind).collect();
        assert_eq!(
            k,
            vec![TagKind::ExecuteCmd, TagKind::Execute, TagKind::ExecuteReg]
        );
    }

    #[test]
    fn una_etiqueta_no_se_come_a_la_que_empieza_igual() {
        // EL fallo del escáner escrito a mano: buscar `<EXECUTE` encuentra
        // también `<EXECUTE_CMD`, y sin comprobar el carácter siguiente se
        // quedaría esperando un `</EXECUTE>` que no llega, tragándose el resto.
        let t = "<EXECUTE_CMD>dir</EXECUTE_CMD> y luego <EXECUTE>ls</EXECUTE>";
        let tags = extract_tags(t);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].content, "dir");
        assert_eq!(tags[1].content, "ls");
    }

    #[test]
    fn las_mayusculas_dan_igual_y_los_acentos_no_descolocan() {
        // El texto se busca sobre una copia en minúsculas: si esa copia midiera
        // distinto en bytes que el original, los cortes saldrían movidos. Por
        // eso la minusculización es ASCII — y esto lo comprueba con acentos
        // antes y dentro de la etiqueta.
        let t = "Revisión previa <execute>Get-Proceso -Ñame señal</Execute> fin";
        let tags = extract_tags(t);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].content, "Get-Proceso -Ñame señal");
    }

    #[test]
    fn el_destino_de_una_ejecucion_remota_viaja_con_ella() {
        let t = r#"<EXECUTE_REMOTE target="SRV-DC01">Get-Service</EXECUTE_REMOTE>"#;
        let tags = extract_tags(t);
        assert_eq!(tags[0].kind, TagKind::ExecuteRemote);
        assert_eq!(tags[0].attrs.get("target").unwrap(), "SRV-DC01");
        assert_eq!(tags[0].content, "Get-Service");

        // Sin destino NO se acepta: no se sabría contra qué equipo iría.
        assert!(extract_tags("<EXECUTE_REMOTE>Get-Service</EXECUTE_REMOTE>").is_empty());
        // Y con comillas simples sí, como el original.
        let t2 = "<EXECUTE_REMOTE target='nas'>uptime</EXECUTE_REMOTE>";
        assert_eq!(extract_tags(t2)[0].attrs.get("target").unwrap(), "nas");
    }

    #[test]
    fn remember_lleva_su_categoria_cuando_la_trae() {
        let t = r#"<REMEMBER category="red">el proxy corta en el 8080</REMEMBER>"#;
        let tags = extract_tags(t);
        assert_eq!(tags[0].kind, TagKind::Remember);
        assert_eq!(tags[0].attrs.get("category").unwrap(), "red");
        // Y sin atributos también vale — el original los hace opcionales.
        let t2 = "<REMEMBER>algo suelto</REMEMBER>";
        assert_eq!(extract_tags(t2)[0].content, "algo suelto");
        assert!(extract_tags(t2)[0].attrs.is_empty());
    }

    #[test]
    fn el_contenido_de_un_fichero_no_se_recorta() {
        // Quitarle los espacios de los extremos CAMBIA el fichero que se va a
        // escribir. Es la única etiqueta que no se recorta, y no por descuido.
        let tags = extract_tags("<FILECONTENT>\n  sangrado\n</FILECONTENT>");
        assert_eq!(tags[0].content, "\n  sangrado\n");
    }

    #[test]
    fn una_ruta_de_windows_no_parte_el_nombre_de_la_herramienta() {
        // `C:` lleva dos puntos. Partir por todos daría `readfile` + `C` + el
        // resto, y la herramienta recibiría una ruta rota.
        let (name, args) = parse_tool("readfile:C:\\logs\\lucy_app.log");
        assert_eq!(name, "readfile");
        assert_eq!(args, "C:\\logs\\lucy_app.log");

        // Y una herramienta sin argumentos no inventa ninguno.
        let (name, args) = parse_tool("sysinfo");
        assert_eq!(name, "sysinfo");
        assert!(args.is_empty());
    }

    #[test]
    fn las_comprobaciones_baratas_coinciden_con_las_de_la_v2() {
        assert!(has_tool_response("bla <TOOL>sysinfo</TOOL>"));
        assert!(has_tool_response("<EXECUTE_CMD>dir</EXECUTE_CMD>"));
        assert!(has_tool_response("<thought>en minúsculas</thought>"));
        assert!(!has_tool_response("una respuesta normal y corriente"));

        assert!(is_multi_step("<THOUGHT>x</THOUGHT>"));
        assert!(is_multi_step("<TOOL>a</TOOL><EXECUTE>b</EXECUTE>"));
        assert!(!is_multi_step("<TOOL>a</TOOL>"), "una herramienta sola es un paso");
    }

    #[test]
    fn un_texto_sin_etiquetas_no_devuelve_nada() {
        assert!(extract_tags("").is_empty());
        assert!(extract_tags("Todo bien, el disco está al 29 %.").is_empty());
        // Una etiqueta a medio llegar —el stream aún no trajo el cierre— NO se
        // detecta aquí. Es correcto: esta es la detección de DESPUÉS del
        // stream. La del bucle sí tolera cierres truncados, y son dos cosas
        // distintas a propósito.
        assert!(extract_tags("<EXECUTE>Get-Proc").is_empty());
        // Un `<` suelto tampoco puede colgar el escáner.
        assert!(extract_tags("a < b y c > d").is_empty());
    }

    #[test]
    fn varias_del_mismo_tipo_se_recogen_todas() {
        let t = "<TOOL>sysinfo</TOOL> texto <TOOL>netconn</TOOL>";
        let tags = extract_tags(t);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].content, "sysinfo");
        assert_eq!(tags[1].content, "netconn");
    }
}

#[cfg(test)]
mod display {
    use super::*;

    #[test]
    fn el_marcado_no_llega_al_hilo() {
        let r = clean_display(
            "Voy a mirarlo.\n<TOOL>readfile:C:/log.txt</TOOL>\nYa está.",
        );
        assert_eq!(r.text, "Voy a mirarlo.\n\nYa está.");
        assert!(!r.text.contains("<TOOL>"));
    }

    #[test]
    fn una_etiqueta_a_medias_no_parpadea_en_pantalla() {
        // El caso de estar A MITAD del stream: el cierre aún no ha llegado. Sin
        // tolerarlo, el marcado a medio escribir sale en pantalla y desaparece
        // al cerrarse — un parpadeo por cada herramienta que Lucy usa.
        let r = clean_display("Reviso el disco.\n<EXECUTE>Get-PSDri");
        assert_eq!(r.text, "Reviso el disco.");
        // Y esto es LO CONTRARIO de lo que hace `extract_tags`, a propósito:
        // allí una etiqueta sin cerrar todavía no es una acción.
        assert!(extract_tags("<EXECUTE>Get-PSDri").is_empty());
    }

    #[test]
    fn execute_remote_no_se_come_el_resto_del_texto() {
        // El fallo del que avisa el comentario del original: si `execute`
        // encontrara el `<execute_remote target=…` y cortara desde ahí sin
        // cierre propio, se llevaría por delante todo lo que viene después.
        let r = clean_display(
            "Antes.\n<EXECUTE_REMOTE target=\"SRV\">Get-Service</EXECUTE_REMOTE>\nDespués.",
        );
        assert_eq!(r.text, "Antes.\n\nDespués.");
    }

    #[test]
    fn el_razonamiento_se_guarda_en_vez_de_borrarse() {
        // La decisión del original: `<THOUGHT>` NO se tira, se enseña plegado.
        // Borrarlo pierde la única explicación de por qué Lucy hizo lo que hizo.
        let r = clean_display("<THOUGHT>Primero el disco, luego los servicios.</THOUGHT>Listo.");
        assert_eq!(r.text, "Listo.");
        assert_eq!(r.thoughts, vec!["Primero el disco, luego los servicios."]);
    }

    #[test]
    fn un_texto_normal_sale_intacto() {
        let t = "El disco C: está al 29 % y no hay servicios caídos.";
        assert_eq!(clean_display(t).text, t);
        assert!(clean_display(t).thoughts.is_empty());
    }
}

#[cfg(test)]
mod codegen {
    use super::*;

    #[test]
    fn pedir_un_script_no_es_lo_mismo_que_pedir_una_accion() {
        // "reinicia el spooler" quiere que algo pase y el comando es
        // fontanería; "dame un script para reiniciarlo" quiere el comando EN la
        // respuesta, y esconderlo deja un texto señalando a un hueco.
        assert!(detect_code_gen_intent("dame un script para reiniciar el spooler"));
        assert!(detect_code_gen_intent("Escribe un script de limpieza"));
        assert!(detect_code_gen_intent("dame el comando de powershell"));
        assert!(detect_code_gen_intent("necesito código para esto"));
        assert!(detect_code_gen_intent("write a script that lists services"));

        assert!(!detect_code_gen_intent("reinicia el spooler"));
        assert!(!detect_code_gen_intent("¿qué servicios están detenidos?"));
        // La palabra suelta no basta: hace falta que la PIDA.
        assert!(!detect_code_gen_intent("el script que corrió ayer falló"));
    }

    #[test]
    fn en_modo_codigo_el_comando_se_ve_en_vez_de_desaparecer() {
        let t = "Aquí tienes:\n<EXECUTE>Get-Service</EXECUTE>\nEso lista todo.";
        let oculto = clean_display_with(t, false);
        assert!(!oculto.text.contains("Get-Service"));
        assert_eq!(oculto.commands, 1, "se quitó uno y hay que poder decirlo");

        let visible = clean_display_with(t, true);
        assert!(visible.text.contains("```powershell"));
        assert!(visible.text.contains("Get-Service"));
        // Y `EXECUTE_CMD` va con su propio lenguaje, no con el de PowerShell.
        let c = clean_display_with("<EXECUTE_CMD>dir</EXECUTE_CMD>", true);
        assert!(c.text.contains("```cmd"), "salió: {}", c.text);
    }

    #[test]
    fn la_cuenta_de_comandos_permite_no_dejar_la_prosa_colgando() {
        // El síntoma real: el modelo escribe "usa esta sintaxis:" y debajo no
        // hay nada, porque el comando se fue al panel. Con la cuenta, quien
        // dibuja puede decir a dónde fue.
        let c = clean_display("<EXECUTE>uno</EXECUTE><EXECUTE_REG>dos</EXECUTE_REG>");
        assert_eq!(c.commands, 2);
        assert_eq!(clean_display("sin comandos").commands, 0);
    }
}

#[cfg(test)]
mod retirar_pasos {
    use super::*;

    #[test]
    fn se_reconoce_con_su_motivo() {
        // El cuerpo es el MOTIVO y acaba en el plan, que es donde el operador lee
        // por que un paso no llego a correr. Sin el, la fila dice «retirado» y no
        // se puede discutir con ella.
        let t = extract_tags("Voy a dejarlo. <CANCEL>la instalacion fallo</CANCEL>");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, TagKind::Cancel);
        assert_eq!(t[0].content, "la instalacion fallo");
    }

    #[test]
    fn no_es_una_peticion_de_ejecutar() {
        // `is_execute` decide si Lucy quiere tocar la maquina, y de eso cuelgan el
        // guardrail, el presupuesto de pasos y la confirmacion de lo destructivo.
        // Retirar es lo contrario de ejecutar: contarla ahi cobraria puntos por
        // cancelar y pediria aprobacion para no hacer nada.
        assert!(!TagKind::Cancel.is_execute());
    }

    #[test]
    fn convive_con_los_pasos_del_mismo_turno() {
        // El caso que el prompt promete: retirar lo viejo y proponer lo nuevo en
        // la misma respuesta. Las dos etiquetas tienen que salir del extractor.
        let t = extract_tags(
            "<CANCEL>dependian del que fallo</CANCEL> Pruebo otra cosa. \
             <EXECUTE>Get-Service Spooler</EXECUTE>",
        );
        assert_eq!(t.len(), 2, "se perdio una: {t:?}");
        assert!(t.iter().any(|x| x.kind == TagKind::Cancel));
        assert!(t.iter().any(|x| x.kind == TagKind::Execute));
    }
}

#[cfg(test)]
mod comprobaciones_de_un_cambio {
    use super::*;

    #[test]
    fn cada_comprobacion_va_con_el_execute_que_la_precede() {
        // Es como se escribe: primero el cambio, luego cómo se comprueba.
        let t = "Arranco el spooler.\n\
                 <EXECUTE>Start-Service Spooler</EXECUTE>\n\
                 <VERIFY>Get-Service Spooler</VERIFY>\n\
                 Y de paso mido el disco.\n\
                 <EXECUTE>Get-PSDrive C</EXECUTE>";
        assert_eq!(comprobaciones(t), vec![(0, "Get-Service Spooler".to_string())]);

        // Con dos cambios, cada comprobación va con el suyo.
        let t = "<EXECUTE>Start-Service A</EXECUTE><VERIFY>Get-Service A</VERIFY>\n\
                 <EXECUTE>Start-Service B</EXECUTE><VERIFY>Get-Service B</VERIFY>";
        assert_eq!(
            comprobaciones(t),
            vec![(0, "Get-Service A".to_string()), (1, "Get-Service B".to_string())]
        );

        // El índice es el de `extract_tags`, que los da en el orden del texto.
        let todos = extract_tags(t);
        let execs: Vec<&str> = todos
            .iter()
            .filter(|x| x.kind == TagKind::Execute)
            .map(|x| x.content.as_str())
            .collect();
        assert_eq!(execs, ["Start-Service A", "Start-Service B"]);
    }

    #[test]
    fn el_indice_es_el_del_recorrido_y_no_el_del_texto() {
        // `extract_tags` reparte los locales primero y los remotos después, sea
        // cual sea el orden en que se escribieron. Contar sobre el texto
        // señalaría al paso de al lado, y una comprobación pegada al paso
        // equivocado diría «verificado» de un cambio que nadie miró.
        let t = "<EXECUTE_REMOTE target=\"srv1\">Restart-Service W3SVC</EXECUTE_REMOTE>\
                 <VERIFY>Get-Service W3SVC</VERIFY>\
                 <EXECUTE>Start-Service Spooler</EXECUTE>\
                 <VERIFY>Get-Service Spooler</VERIFY>";
        let etiquetas = extract_tags(t);
        // El local sale PRIMERO aunque se escribió segundo: eso es lo que hace
        // falsa la cuenta del texto.
        assert_eq!(etiquetas[0].content, "Start-Service Spooler");
        assert_eq!(etiquetas[1].content, "Restart-Service W3SVC");
        let c = comprobaciones(t);
        assert_eq!(
            c,
            vec![
                (1, "Get-Service W3SVC".to_string()),
                (0, "Get-Service Spooler".to_string()),
            ]
        );
        // Y cada comprobación mira el servicio de SU paso.
        for (i, cmd) in c {
            let paso = etiquetas[i].content.clone();
            let servicio = paso.split_whitespace().last().unwrap();
            assert!(cmd.contains(servicio), "«{cmd}» no mira «{paso}»");
        }
    }

    #[test]
    fn una_comprobacion_suelta_no_se_le_cuelga_a_nadie() {
        // Sin ningún `<EXECUTE>` delante no se sabe a qué paso iría: se descarta
        // en vez de adivinar. Colgársela al de después seria comprobar un cambio
        // que todavía no ha ocurrido.
        assert!(comprobaciones("<VERIFY>Get-Service Spooler</VERIFY>").is_empty());
        assert!(comprobaciones("<VERIFY>Get-Service A</VERIFY><EXECUTE>Start-Service A</EXECUTE>").is_empty());
        // Y una vacía tampoco cuenta.
        assert!(comprobaciones("<EXECUTE>x</EXECUTE><VERIFY>  </VERIFY>").is_empty());
        assert!(comprobaciones("").is_empty());
    }

    #[test]
    fn la_comprobacion_no_se_pinta_en_la_conversacion() {
        // Lo que el operador tiene que ver es su RESULTADO —si el cambio
        // ocurrió—, no el comando con el que se miró: ése ya sale en el carril
        // del paso.
        let c = clean_display(
            "Arranco el spooler.\n<EXECUTE>Start-Service Spooler</EXECUTE>\n\
             <VERIFY>Get-Service Spooler</VERIFY>\nListo.",
        );
        assert!(!c.text.contains("VERIFY"), "{}", c.text);
        assert!(!c.text.contains("Get-Service"), "{}", c.text);
        assert!(c.text.contains("Arranco el spooler"));
        assert!(c.text.contains("Listo."));
    }

    #[test]
    fn la_etiqueta_tambien_se_extrae_como_las_demas() {
        // `extract_tags` la devuelve por si alguien la quiere sin emparejar —el
        // panel de artefactos, una traza—, y su nombre es el que se escribe.
        let t = extract_tags("<EXECUTE>x</EXECUTE><VERIFY>Get-Service A</VERIFY>");
        let v: Vec<&Tag> = t.iter().filter(|x| x.kind == TagKind::Verify).collect();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].content, "Get-Service A");
        assert_eq!(TagKind::Verify.name(), "VERIFY");
    }
}

#[cfg(test)]
mod el_porque_de_un_paso {
    use super::*;

    #[test]
    fn cada_porque_va_con_el_execute_que_le_sigue() {
        // Al reves que la comprobacion, y por la misma razon: es como se escribe.
        // Se dice que se va a hacer y LUEGO se hace.
        let t = "Voy a arrancar el spooler.\n\
                 <WHY>para que la cola de impresion vuelva a salir</WHY>\n\
                 <EXECUTE>Start-Service Spooler</EXECUTE>\n\
                 <WHY>para ver si se queda arrancado o se cae solo</WHY>\n\
                 <EXECUTE>Get-Service Spooler</EXECUTE>";
        assert_eq!(
            porques(t),
            vec![
                (0, "para que la cola de impresion vuelva a salir".to_string()),
                (1, "para ver si se queda arrancado o se cae solo".to_string()),
            ]
        );
    }

    #[test]
    fn un_porque_suelto_no_se_le_cuelga_a_nadie() {
        // Sin ningun `<EXECUTE>` detras no se sabe de que paso habla. Pegarselo al
        // de ANTES seria explicar un comando con el motivo del siguiente, que es
        // peor que no explicarlo: lo que el operador aprueba es el comando, y una
        // razon equivocada al lado le hace aprobar otra cosa de la que cree.
        assert!(porques("<WHY>para ver el estado</WHY>").is_empty());
        assert!(porques("<EXECUTE>Start-Service A</EXECUTE><WHY>para arrancarlo</WHY>").is_empty());
        assert!(porques("<WHY>   </WHY><EXECUTE>x</EXECUTE>").is_empty());
        assert!(porques("").is_empty());
    }

    #[test]
    fn de_dos_razones_para_el_mismo_paso_gana_la_de_al_lado() {
        // Dos porques seguidos son un descuido del modelo —empieza una frase, la
        // corrige y escribe otra—. La de al lado del comando es la que hablaba de
        // ese comando; quedarse con la primera dejaria pegada la que abandono.
        let t = "<WHY>primera idea</WHY> pensandolo mejor <WHY>la buena</WHY>\
                 <EXECUTE>Start-Service A</EXECUTE>";
        assert_eq!(porques(t), vec![(0, "la buena".to_string())]);

        // Y la misma regla por el otro lado: de dos comprobaciones detras de un
        // cambio, la de al lado.
        let t = "<EXECUTE>Start-Service A</EXECUTE><VERIFY>Get-Service A</VERIFY>\
                 <VERIFY>Get-Process spoolsv</VERIFY>";
        assert_eq!(comprobaciones(t), vec![(0, "Get-Service A".to_string())]);
    }

    #[test]
    fn el_porque_se_queda_en_la_conversacion_y_solo_pierde_sus_marcas() {
        // LA DIFERENCIA CON TODAS LAS DEMAS. La comprobacion desaparece de la
        // conversacion; el porque NO, porque es la linea que el prompt ya le pedia
        // escribir antes de cada paso —«para que el operador siga tu razonamiento
        // en vivo»—. Marcarla sirve para que ADEMAS llegue al paso; esconderla
        // dejaria la conversacion narrando menos que antes de existir la etiqueta.
        let c = clean_display(
            "<WHY>para que la cola de impresion vuelva</WHY>\n\
             <EXECUTE>Start-Service Spooler</EXECUTE>\n\
             <VERIFY>Get-Service Spooler</VERIFY>\nListo.",
        );
        assert!(c.text.contains("para que la cola de impresion vuelva"), "{}", c.text);
        assert!(!c.text.contains("WHY"), "las marcas se ven: {}", c.text);
        assert!(!c.text.contains("<"), "queda un pico suelto: {}", c.text);
        // La comprobacion sigue sin pintarse, que es lo de antes.
        assert!(!c.text.contains("Get-Service"), "{}", c.text);
        assert!(c.text.contains("Listo."));
    }

    #[test]
    fn la_etiqueta_del_porque_se_extrae_como_las_demas() {
        let t = extract_tags("<WHY>una razon</WHY><EXECUTE>x</EXECUTE>");
        let v: Vec<&Tag> = t.iter().filter(|x| x.kind == TagKind::Why).collect();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].content, "una razon");
        assert_eq!(TagKind::Why.name(), "WHY");
        // Y NO es una peticion de ejecutar nada: de eso cuelgan el guardrail, el
        // presupuesto de pasos y la confirmacion de lo destructivo.
        assert!(!TagKind::Why.is_execute());
    }
}
