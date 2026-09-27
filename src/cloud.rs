//! Los proveedores de nube — para que elegir un modelo del catálogo signifique
//! algo.
//!
//! POR QUÉ EXISTE: el shell nativo ofrecía los 51 modelos del catálogo y solo
//! sabía hablar con Ollama. Elegir "Claude Opus 5" mandaba la cadena
//! `claude-opus-5::high` a Ollama como si fuera el nombre de un modelo local, y
//! el error que salía —"model not found"— no se parecía en nada a la causa. Un
//! selector que ofrece cincuenta cosas y cumple con siete es peor que uno que
//! ofrece siete.
//!
//! El transporte es deliberadamente fino: una petición, un flujo SSE, y un
//! extractor de texto por proveedor. Lo que NO se trae de `commands/ai.rs` es
//! todo lo demás —caché de prompt, reintentos con backoff, herramientas— porque
//! cada una de esas cosas es una decisión de producto con su propia migración.
//! Aquí solo se cierra el agujero entre el selector y la realidad.
//!
//! SÍ están las imágenes y el conteo de tokens: sin las primeras, adjuntar una
//! captura la enseña en el compositor y no la manda —y el modelo contesta que
//! no ve nada, teniendo razón—; sin el segundo, no hay forma de saber lo que
//! cuesta una conversación hasta que llega la factura.

use crate::chat::ChatEvent;
use crate::turns::{Turn, Who};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// A quién se le pregunta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Anthropic,
    Gemini,
    OpenAi,
    Xai,
    DeepSeek,
    Nvidia,
    /// Local. También es el destino de cualquier id que no esté en el catálogo:
    /// los modelos de Ollama se descubren en la máquina, así que un id
    /// desconocido es casi siempre uno de ellos.
    Ollama,
}

impl Provider {
    /// La clave del secreto en el Credential Manager, con el mismo nombre que
    /// escribe la app real: `{proveedor}_api_key` bajo `LucySysAdmin`.
    fn credential(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic_api_key",
            Self::Gemini => "gemini_api_key",
            Self::OpenAi => "openai_api_key",
            Self::Xai => "xai_api_key",
            Self::DeepSeek => "deepseek_api_key",
            Self::Nvidia => "nvidia_api_key",
            Self::Ollama => "",
        }
    }

    /// Nombre para el operador, para que un error diga a quién no se pudo
    /// llamar.
    pub fn label(self) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Google Gemini",
            Self::OpenAi => "OpenAI",
            Self::Xai => "xAI",
            Self::DeepSeek => "DeepSeek",
            Self::Nvidia => "NVIDIA NIM",
            Self::Ollama => "Ollama",
        }
    }

    /// El endpoint compatible con OpenAI de cada casa. Tres proveedores hablan
    /// el mismo protocolo y solo cambian de URL — por eso comparten camino.
    fn openai_endpoint(self) -> &'static str {
        match self {
            Self::DeepSeek => "https://api.deepseek.com/chat/completions",
            Self::Xai => "https://api.x.ai/v1/chat/completions",
            Self::Nvidia => "https://nim.api.nvidia.com/v1/chat/completions",
            _ => "https://api.openai.com/v1/chat/completions",
        }
    }
}

/// De qué proveedor es un modelo.
///
/// Se pregunta al CATÁLOGO en vez de deducirlo del prefijo del id. Un
/// `starts_with("claude-")` funcionaría hoy y se rompería el día que alguien
/// añada un modelo de otra casa con un nombre parecido — y el catálogo ya sabe
/// la respuesta.
pub fn provider_of(model_id: &str) -> Provider {
    // El sufijo `::nivel` se quita antes de buscar, y no es una comodidad.
    // El catálogo lista los modelos de Anthropic SOLO con él —
    // `claude-opus-5::high`, `::max`…— y nunca a secas, así que un
    // `claude-opus-5` pelado no casaba con nada y caía en el `_` de abajo: se
    // le mandaba a Ollama, que contesta "model not found" sobre un nombre que
    // existe de verdad en otra casa. El selector siempre pone el sufijo, así
    // que en el camino normal no se veía; lo encontró un test del modo
    // privacidad, que es justo un sitio donde llega el id pelado.
    let base = model_id.split_once("::").map_or(model_id, |(b, _)| b);
    for g in crate::models::GROUPS {
        if g
            .options
            .iter()
            .any(|o| o.id == model_id || o.id.split_once("::").map_or(o.id, |(b, _)| b) == base)
        {
            return match g.provider {
                "anthropic" => Provider::Anthropic,
                "gemini" => Provider::Gemini,
                "openai" => Provider::OpenAi,
                "xai" => Provider::Xai,
                "deepseek" => Provider::DeepSeek,
                "nvidia" => Provider::Nvidia,
                _ => Provider::Ollama,
            };
        }
    }
    Provider::Ollama
}

/// Separa un id de Anthropic en el modelo real y su nivel de esfuerzo.
///
/// Port de `resolve_anthropic_model` en `commands/ai.rs`. La lista blanca por
/// modelo es lo importante y no un detalle: mandar `xhigh` a un Sonnet 4.6 —que
/// no lo acepta— devuelve un 400 con un cuerpo que no dice cuál de los campos
/// sobra. Ante una combinación no soportada se quita el sufijo y se manda el
/// modelo a secas, que es una respuesta peor pero real, en vez de un error.
pub fn resolve_anthropic(raw: &str) -> (String, Option<&'static str>) {
    let Some((base, effort_raw)) = raw.split_once("::") else {
        return (raw.to_string(), None);
    };
    let effort = match effort_raw.trim().to_lowercase().as_str() {
        "low" | "bajo" => Some("low"),
        "medium" | "med" | "medio" | "balanced" => Some("medium"),
        "high" | "alto" => Some("high"),
        "xhigh" | "x-high" | "extra-alto" | "extra-high" | "extra" => Some("xhigh"),
        "max" | "maximo" | "máximo" => Some("max"),
        _ => None,
    };
    let supported: &[&str] = match base {
        "claude-opus-5" | "claude-sonnet-5" | "claude-fable-5" | "claude-opus-4-8"
        | "claude-opus-4-7" => &["low", "medium", "high", "xhigh", "max"],
        "claude-sonnet-4-6" => &["low", "medium", "high", "max"],
        "claude-opus-4-5" => &["low", "medium", "high"],
        // Haiku y los antiguos: no aceptan el parámetro en absoluto.
        _ => &[],
    };
    let final_effort = match effort {
        Some(e) if supported.contains(&e) => Some(e),
        _ => None,
    };
    (base.to_string(), final_effort)
}

/// Quita el sufijo `::nivel` de un id de Gemini. Aquí solo se limpia: el mapeo
/// a `thinkingConfig` es de la migración del constructor de payloads.
fn clean_gemini(raw: &str) -> String {
    raw.split_once("::").map_or(raw, |(b, _)| b).to_string()
}

/// Lee la clave del Credential Manager.
///
/// El valor NUNCA se registra ni se devuelve en un mensaje de error: lo único
/// que sale de aquí hacia la interfaz es si estaba o no.
fn api_key(p: Provider) -> Result<String, String> {
    let entry = keyring::Entry::new("LucySysAdmin", p.credential())
        .map_err(|_| format!("No se pudo abrir el almacén de credenciales para {}", p.label()))?;
    entry.get_password().map_err(|_| {
        format!(
            "No hay clave de API guardada para {}. Se configura en la vista de \
             Configuración de Lucy.",
            p.label()
        )
    })
}

/// Si esta orden puede salir de la máquina.
///
/// QUÉ SIGNIFICA AQUÍ EL MODO PRIVACIDAD, que no es lo que significa en la V2.
/// Allí el interruptor bloquea las llamadas AUXILIARES —generar el título de una
/// pestaña, la capa LLM de los chips de memoria— y deja pasar la conversación
/// principal. Este shell no tiene ninguna de esas dos cosas, así que portarlo
/// literalmente habría dado un interruptor que no hace nada: un candado de
/// adorno, que es peor que ninguno porque se confía en él.
///
/// Lo que se implementa es lo que dice el nombre y lo que cualquiera asume al
/// encenderlo: con el modo puesto, NADA va a un proveedor de nube. Solo Ollama,
/// que corre en esta máquina.
///
/// Y falla ANTES de mandar, con el nombre de a quién no se llamó. Un modo
/// privacidad que se saltara en silencio al modelo elegido sería el mismo
/// adorno por otro camino.
pub fn allowed(model: &str, privacy: bool) -> Result<(), String> {
    let p = provider_of(model);
    if privacy && p != Provider::Ollama {
        return Err(format!(
            "Modo privacidad activo: no se llama a {}. Elige un modelo local de \
             Ollama, o apaga el modo con /privacy.",
            p.label()
        ));
    }
    Ok(())
}

/// Arranca una respuesta en streaming del proveedor que corresponda.
///
/// Devuelve el mismo `Receiver<ChatEvent>` que `chat::start_ollama`, así que
/// quien lo consume no tiene que saber con quién está hablando.
pub fn start(model: String, turns: Vec<Turn>) -> Receiver<ChatEvent> {
    start_cancellable(model, turns, Arc::new(AtomicBool::new(false)))
}

/// Igual, pero con un interruptor de parada.
///
/// El hilo lo mira entre trama y trama. Parar de verdad —cerrar el socket— no
/// hace falta ni conviene: lo que el operador quiere es dejar de VER la
/// respuesta, y el flujo se acaba solo en cuanto nadie lo consume.
pub fn start_cancellable(
    model: String,
    turns: Vec<Turn>,
    stop: Arc<AtomicBool>,
) -> Receiver<ChatEvent> {
    let p = provider_of(&model);
    if p == Provider::Ollama {
        return crate::chat::start_ollama(model, turns, stop);
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        if let Err(e) = stream(p, &model, &turns, &tx, &stop) {
            let _ = tx.send(ChatEvent::Error(e));
        }
        let _ = tx.send(ChatEvent::Done);
    });
    rx
}

/// La ventana del modelo que va a contestar, en tokens. `None` = no se sabe.
///
/// La de la nube sale del catálogo; la de Ollama, del propio modelo, porque lo
/// que hay instalado depende de la máquina.
pub fn ventana_de(model: &str) -> Option<u32> {
    ventana_de_con(model, crate::chat::ventana_ollama)
}

/// Igual, con la consulta a Ollama inyectada: a quién se le pregunta no puede
/// depender, para probarlo, de que haya un Ollama escuchando.
pub fn ventana_de_con(model: &str, ollama: impl FnOnce(&str) -> Option<u32>) -> Option<u32> {
    match provider_of(model) {
        Provider::Ollama => ollama(model),
        _ => crate::models::ventana(model),
    }
}

/// Si un error del proveedor dice que la petición no cabía en la ventana.
///
/// Es la red de la tabla de ventanas: una cifra equivocada, o un alojamiento
/// que aguanta menos que la ficha del modelo, se nota aquí y se reintenta con
/// la mitad. Cada casa lo dice a su manera. Si una cambia la frase, lo que se
/// pierde es el reintento y no la respuesta: el error llega igual al operador.
pub fn es_desbordamiento(error: &str) -> bool {
    let e = error.to_lowercase();
    [
        "prompt is too long",                   // Anthropic
        "exceed context limit",                 // Anthropic, entrada más `max_tokens`
        "context_length_exceeded",              // OpenAI, el código
        "maximum context length",               // OpenAI, DeepSeek, NIM (vLLM)
        "maximum prompt length",                // xAI
        "exceeds the maximum number of tokens", // Gemini
    ]
    .iter()
    .any(|m| e.contains(m))
}

/// Manda la conversación ajustada a la ventana del modelo, y reenvía lo que
/// llegue a `manda` hasta que devuelva `false`. BLOQUEANTE: es para el hilo de
/// fondo de un turno.
///
/// Mide aquí, y no quien llama, porque la ventana de Ollama es una llamada de
/// red —`/api/show`, una vez por modelo— que no puede ir en el hilo que pinta.
pub fn manda_ajustado(
    model: String,
    sistema: &str,
    conv: &[Turn],
    stop: Arc<AtomicBool>,
    manda: impl FnMut(ChatEvent) -> bool,
) {
    let parado = stop.clone();
    manda_ajustado_con(
        &model,
        ventana_de(&model),
        sistema,
        conv,
        |turns| start_cancellable(model.clone(), turns, stop.clone()),
        manda,
        || parado.load(std::sync::atomic::Ordering::Relaxed),
    );
}

/// Lo mismo con la ventana dada y el proveedor inyectado. Es lo que usan los
/// sub-agentes, y lo que se prueba sin red.
///
/// ── Y DE PASO APRENDE ───────────────────────────────────────────────────────
///
/// El recuento de entrada que devuelve el proveedor, contra los caracteres que
/// se le mandaron, es la densidad real del texto para ese modelo. Si sale por
/// debajo de lo que se supone, la próxima petición cuenta con ella. No se
/// aprende de una petición con imágenes: sus tokens no salen del texto.
pub fn manda_ajustado_con<I: IntoIterator<Item = ChatEvent>>(
    modelo: &str,
    ventana: Option<u32>,
    sistema: &str,
    conv: &[Turn],
    lanza: impl FnMut(Vec<Turn>) -> I,
    manda: impl FnMut(ChatEvent) -> bool,
    parado: impl Fn() -> bool,
) {
    let m = crate::turns::Medidas::para_modelo(modelo, ventana, sistema.chars().count());
    manda_con_medidas(m, Destino { modelo, ventana }, sistema, conv, lanza, manda, parado);
}

/// Lo mismo para una TAREA: sin el tope de bolsillo de la conversación. Ver
/// `turns::Medidas::para_tarea`.
pub fn manda_tarea_con<I: IntoIterator<Item = ChatEvent>>(
    modelo: &str,
    ventana: Option<u32>,
    sistema: &str,
    conv: &[Turn],
    lanza: impl FnMut(Vec<Turn>) -> I,
    manda: impl FnMut(ChatEvent) -> bool,
    parado: impl Fn() -> bool,
) {
    let m = crate::turns::Medidas::para_tarea(modelo, ventana, sistema.chars().count());
    manda_con_medidas(m, Destino { modelo, ventana }, sistema, conv, lanza, manda, parado);
}

/// A quién se le manda: el id y la ventana que se le supone.
///
/// Los dos juntos porque siempre viajan juntos y separados eran el argumento
/// número ocho: el id decide la densidad con que se cuenta y la ventana, lo que
/// cabe.
struct Destino<'a> {
    modelo: &'a str,
    ventana: Option<u32>,
}

fn manda_con_medidas<I: IntoIterator<Item = ChatEvent>>(
    m: crate::turns::Medidas,
    a: Destino<'_>,
    sistema: &str,
    conv: &[Turn],
    mut lanza: impl FnMut(Vec<Turn>) -> I,
    mut manda: impl FnMut(ChatEvent) -> bool,
    parado: impl Fn() -> bool,
) {
    // Lo que se mandó en el intento en curso; `None` si llevaba imágenes.
    let enviado = std::cell::Cell::new(None::<usize>);
    // El informe del intento en curso, esperando a que haya a quién dárselo. Se
    // manda con el PRIMER evento y no aquí mismo porque quien recibe es `manda`,
    // que lo tiene el otro cierre: dos cierres no pueden tener lo mismo prestado.
    let informe = std::cell::Cell::new(None::<crate::turns::Recorte>);
    con_reintento(
        m,
        |m| {
            let (turns, rec) = crate::turns::prepara_con_informe(sistema, conv, m, a.ventana);
            informe.set(Some(rec));
            enviado.set(
                turns
                    .iter()
                    .all(|t| t.images.is_empty())
                    .then(|| turns.iter().map(|t| t.text.chars().count()).sum()),
            );
            lanza(turns)
        },
        |ev| {
            // PRIMERO EL INFORME: si el turno acaba en un error, el operador se
            // queda igual con la medida de lo que se intentó mandar.
            if let Some(rec) = informe.take() {
                if !manda(ChatEvent::Contexto(rec)) {
                    return false;
                }
            }
            if let (ChatEvent::Usage(u), Some(chars)) = (&ev, enviado.get()) {
                // La entrada ENTERA: lo cacheado son tokens del prompt igual que
                // los demás, y lo que se mide aquí es cuántos tokens hace un
                // carácter, no lo que cuestan.
                crate::turns::anota_densidad(a.modelo, chars, u.entrada_total());
            }
            manda(ev)
        },
        parado,
    );
}

/// El reintento por desbordamiento, aparte y sin red para poder probarlo.
///
/// UNA vez, con la mitad de cada medida, y solo si el error llega antes de que
/// el modelo haya dicho nada. El `Error` y el `Done` del intento fallido no se
/// reenvían: el operador vería un error y, detrás, la respuesta buena. Si el
/// segundo intento también desborda, ese error sí llega — con la frase del
/// proveedor, que dice cuánto le cabe.
///
/// ── Y NO SALE SI EL OPERADOR YA DIJO BASTA ──────────────────────────────────
///
/// `parado` se mira ANTES de relanzar. El interruptor del proveedor se mira
/// entre trama y trama, así que un segundo intento lanzado después de Detener
/// se manda entero y se paga entero. Y aquí no valía mirarlo desde `manda`: el
/// error del intento fallido no pasa por ahí, que es justo el camino en el que
/// el sub-agente se enteraba de la parada. Lo encontró una revisión adversarial.
/// Cuando se para, va el `Done` que se había tragado: es lo que cierra el turno
/// en la interfaz.
pub fn con_reintento<I: IntoIterator<Item = ChatEvent>>(
    mut m: crate::turns::Medidas,
    mut lanza: impl FnMut(crate::turns::Medidas) -> I,
    mut manda: impl FnMut(ChatEvent) -> bool,
    parado: impl Fn() -> bool,
) {
    for intento in 0..2 {
        let mut hablo = false;
        let mut desbordo = false;
        for ev in lanza(m) {
            match &ev {
                ChatEvent::Error(e) if intento == 0 && !hablo && es_desbordamiento(e) => {
                    desbordo = true;
                    continue;
                }
                ChatEvent::Done if desbordo => continue,
                ChatEvent::Token(_) => hablo = true,
                _ => {}
            }
            if !manda(ev) {
                return;
            }
        }
        if !desbordo {
            return;
        }
        if parado() {
            manda(ChatEvent::Done);
            return;
        }
        m = m.a_la_mitad();
    }
}

/// Separa el mensaje de sistema del resto.
///
/// Las tres APIs lo tratan aparte y ninguna lo acepta como un mensaje más:
/// Anthropic tiene un campo `system`, Gemini un `systemInstruction`, y solo los
/// compatibles con OpenAI lo admiten dentro de `messages` — pero también con su
/// propio rol. Meterlo en la lista sin más es cómo las instrucciones acaban
/// leyéndose como algo que dijo el usuario.
fn split_system(turns: &[Turn]) -> (String, &[Turn]) {
    match turns.first() {
        Some(t) if t.who == Who::System => (t.text.clone(), &turns[1..]),
        _ => (String::new(), turns),
    }
}

/// El nombre que cada casa le da al turno del modelo.
///
/// Gemini dice "model" donde los demás dicen "assistant". Mandarle "assistant"
/// no da error: se acepta y el turno se atribuye mal, que es peor.
fn role_name(p: Provider, w: Who) -> &'static str {
    match (p, w) {
        (Provider::Gemini, Who::Assistant) => "model",
        (_, Who::Assistant) => "assistant",
        _ => "user",
    }
}

/// El contenido de un turno de Anthropic: cadena a secas, o bloques si lleva
/// imágenes.
///
/// La forma de cadena se conserva cuando no hay ninguna —que es casi siempre—
/// porque es la que la API documenta como normal y la que menos ruido mete en
/// un cuerpo que a veces hay que leer a mano para diagnosticar un 400.
///
/// El TEXTO VA PRIMERO. Anthropic recomienda lo contrario para una sola imagen,
/// pero aquí el texto es la orden y las imágenes el adjunto: invertirlo hace que
/// una conversación con capturas se lea como una tira de imágenes sueltas.
fn anthropic_content(t: &Turn) -> serde_json::Value {
    if t.images.is_empty() {
        return serde_json::json!(t.text);
    }
    let mut blocks = vec![serde_json::json!({ "type": "text", "text": t.text })];
    for img in &t.images {
        blocks.push(serde_json::json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": img.media_type,
                "data": img.b64,
            }
        }));
    }
    serde_json::Value::Array(blocks)
}

/// Las `parts` de un turno de Gemini. Aquí SIEMPRE es una lista, así que la
/// imagen es una parte más — con el nombre que ellos le dan, `inline_data`.
fn gemini_parts(t: &Turn) -> serde_json::Value {
    let mut parts = vec![serde_json::json!({ "text": t.text })];
    for img in &t.images {
        parts.push(serde_json::json!({
            "inline_data": { "mime_type": img.media_type, "data": img.b64 }
        }));
    }
    serde_json::Value::Array(parts)
}

/// El contenido de un turno para los compatibles con OpenAI.
///
/// Su forma para imágenes es una URL de datos dentro de `image_url`, no un
/// campo de base64 con su tipo al lado. El mismo dato, con otro envoltorio:
/// `data:image/png;base64,...`.
fn openai_content(t: &Turn) -> serde_json::Value {
    if t.images.is_empty() {
        return serde_json::json!(t.text);
    }
    let mut blocks = vec![serde_json::json!({ "type": "text", "text": t.text })];
    for img in &t.images {
        blocks.push(serde_json::json!({
            "type": "image_url",
            "image_url": { "url": format!("data:{};base64,{}", img.media_type, img.b64) }
        }));
    }
    serde_json::Value::Array(blocks)
}

/// Cómo viaja el prompt de sistema en el cuerpo de cada proveedor.
///
/// ── APARTE Y PURA PARA PODER PROBARLA ────────────────────────────────────────
///
/// Lo que se arregló aquí fue exactamente «una función que nadie llamaba»:
/// `prompt::build` insertaba la marca de caché, la constante estaba, el orden por
/// estabilidad estaba, y `stream` mandaba el sistema como una cadena plana. Una
/// prueba de `parte_por_cache` a solas habría repetido el error — habría pasado
/// igual de verde con el cableado desconectado.
///
/// ── LOS DOS COMPORTAMIENTOS ─────────────────────────────────────────────────
///
/// Anthropic recibe DOS BLOQUES con el punto de corte al final del primero. La
/// caché es una coincidencia de prefijo: se cachea todo lo anterior al
/// `cache_control`, y un byte distinto antes de ese punto invalida el resto. Por
/// eso `build` deja lo estable delante y aquí solo hay que partir por la marca.
///
/// Los demás reciben UNA CADENA SIN LA MARCA. Ninguno cachea por punto de corte,
/// y hasta ahora se les entregaba el comentario HTML literal en medio de las
/// instrucciones — a los cuatro, incluidos los tres que ni siquiera tienen caché.
fn sistema_json(p: Provider, system: &str) -> serde_json::Value {
    let (estable, volatil) = crate::prompt::parte_por_cache(system);
    match p {
        Provider::Anthropic => {
            let mut bloques = vec![serde_json::json!({
                "type": "text",
                "text": estable,
                "cache_control": { "type": "ephemeral" },
            })];
            if !volatil.is_empty() {
                bloques.push(serde_json::json!({ "type": "text", "text": volatil }));
            }
            serde_json::Value::Array(bloques)
        }
        _ => serde_json::json!(crate::prompt::sin_marca(system).as_ref()),
    }
}

/// Cuántos intentos, contando el primero.
///
/// Tres. Con dos, un pico de un segundo se lleva el turno por delante; con más,
/// una nube caída de verdad tiene al operador esperando medio minuto delante de
/// una pantalla que no dice nada.
const INTENTOS: u32 = 3;

/// Lo máximo que se espera entre intentos, pase lo que diga el proveedor.
///
/// Un `retry-after` de diez minutos es una respuesta legítima —y significa
/// «vuelve luego», no «quédate ahí»—. Sin este techo, Lucy se queda colgada el
/// tiempo que al proveedor le parezca.
const ESPERA_MAX_SECS: u64 = 20;

/// Si merece la pena volver a intentarlo.
///
/// SOLO LO QUE ES DE PASO. Un 400 es la petición mal formada y un 401 es la clave:
/// reintentarlos es esperar a que cambie algo que no va a cambiar, y encima
/// retrasa el error que el operador necesita leer. Los que sí:
///
/// ```text
///   408  el proveedor se cansó de esperar
///   429  demasiadas peticiones — normalmente con `retry-after`
///   500  502  503  504  529   la otra punta está mal o saturada
/// ```
fn transitorio(codigo: u16) -> bool {
    matches!(codigo, 408 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// Manda la petición, reintentando lo que es de paso.
///
/// ── POR QUÉ EXISTE ──────────────────────────────────────────────────────────
///
/// No había ninguno. Un 429 —que es el proveedor diciendo literalmente «espera un
/// momento y vuelve»— mataba el turno, apagaba la cadena automática, y dejaba al
/// operador con «HTTP 429» delante. La cabecera de este módulo lo dice: los
/// reintentos con backoff se dejaron fuera del primer porte a propósito. Esta es
/// la parte que faltaba.
///
/// SOLO ANTES DEL PRIMER BYTE. Es una petición en streaming: una vez que el flujo
/// ha empezado a devolver texto, repetirla duplicaría lo que el operador ya está
/// leyendo. Aquí se reintenta el envío, y lo que falle a mitad de flujo sigue
/// siendo un error, como antes.
///
/// SE RESPETA `retry-after` cuando viene, porque el proveedor sabe mejor que
/// nosotros cuándo va a poder atender. Y cuando no viene, la espera se dobla:
/// un segundo, dos, cuatro.
/// `Ok(None)` = el operador pulso Detener mientras se esperaba. No es un error
/// y no debe enseñarse como tal: es exactamente lo que pidio.
fn con_reintentos(
    p: Provider,
    req: ureq::Request,
    cuerpo: &str,
    stop: &AtomicBool,
) -> Result<Option<ureq::Response>, String> {
    let mut espera = std::time::Duration::from_secs(1);
    for intento in 1..=INTENTOS {
        match req.clone().send_string(cuerpo) {
            Ok(r) => return Ok(Some(r)),
            Err(ureq::Error::Status(code, r)) => {
                // El cuerpo del error del proveedor es lo único que dice qué
                // campo sobra o falta; tragárselo deja al operador con un número.
                let sugerida = r
                    .header("retry-after")
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(std::time::Duration::from_secs);
                let detail = r.into_string().unwrap_or_default();
                let ultimo = intento == INTENTOS;
                if ultimo || !transitorio(code) {
                    let cuantos = if intento > 1 {
                        format!(" (tras {intento} intentos)")
                    } else {
                        String::new()
                    };
                    return Err(format!(
                        "{} respondió HTTP {code}{cuantos}: {}",
                        p.label(),
                        truncate(&detail, 400)
                    ));
                }
                let cuanto = sugerida.unwrap_or(espera).min(
                    std::time::Duration::from_secs(ESPERA_MAX_SECS),
                );
                // A CACHOS, MIRANDO EL BOTÓN DE PARAR. Un `sleep` de veinte
                // segundos deja el «Detener» sin efecto justo cuando más ganas
                // hay de pulsarlo: el operador ve una pantalla quieta y no sabe
                // que hay alguien esperando por él.
                let fin = std::time::Instant::now() + cuanto;
                while std::time::Instant::now() < fin {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(None);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                espera *= 2;
            }
            // Un fallo de red no trae estado. Se reintenta igual —un cable que
            // se mueve o una wifi que salta son lo más transitorio que hay— pero
            // sin `retry-after` que respetar.
            Err(otro) => {
                if intento == INTENTOS {
                    return Err(format!("No se pudo llamar a {}: {otro}", p.label()));
                }
                std::thread::sleep(espera.min(std::time::Duration::from_secs(ESPERA_MAX_SECS)));
                espera *= 2;
            }
        }
    }
    Err(format!("No se pudo llamar a {}", p.label()))
}

fn stream(
    p: Provider,
    model: &str,
    turns: &[Turn],
    tx: &std::sync::mpsc::Sender<ChatEvent>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let key = api_key(p)?;
    let (system, hist) = split_system(turns);
    let (req, body) = match p {
        Provider::Anthropic => {
            let (id, effort) = resolve_anthropic(model);
            let msgs: Vec<serde_json::Value> = hist
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "role": role_name(p, t.who),
                        "content": anthropic_content(t),
                    })
                })
                .collect();
            let mut body = serde_json::json!({
                "model": id,
                "max_tokens": 4096,
                "stream": true,
                "messages": msgs,
            });
            if !system.is_empty() {
                body["system"] = sistema_json(p, &system);
            }
            if let Some(e) = effort {
                body["output_config"] = serde_json::json!({ "effort": e });
            }
            (
                ureq::post("https://api.anthropic.com/v1/messages")
                    .set("x-api-key", &key)
                    .set("anthropic-version", "2023-06-01"),
                body,
            )
        }
        Provider::Gemini => {
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse",
                clean_gemini(model)
            );
            let contents: Vec<serde_json::Value> = hist
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "role": role_name(p, t.who),
                        "parts": gemini_parts(t),
                    })
                })
                .collect();
            let mut body = serde_json::json!({ "contents": contents });
            if !system.is_empty() {
                // Sin la marca: Gemini no cachea por punto de corte, y el
                // comentario HTML solo sería ruido en sus instrucciones.
                body["systemInstruction"] =
                    serde_json::json!({ "parts": [{ "text": sistema_json(p, &system) }] });
            }
            (
                // La clave va en cabecera y no en la query: una URL con el
                // secreto dentro acaba en cualquier log de proxy.
                ureq::post(&url).set("x-goog-api-key", &key),
                body,
            )
        }
        _ => {
            // Los compatibles con OpenAI SÍ aceptan el sistema dentro de la
            // lista, y es el único sitio donde va.
            let mut msgs: Vec<serde_json::Value> = Vec::with_capacity(hist.len() + 1);
            if !system.is_empty() {
                // Sin la marca, por lo mismo que Gemini. Aquí entran también
                // Ollama y los cuatro compatibles con OpenAI: ninguno cachea por
                // punto de corte, y el comentario se les entregaba literal.
                msgs.push(
                    serde_json::json!({ "role": "system", "content": sistema_json(p, &system) }),
                );
            }
            msgs.extend(
                hist.iter().map(|t| {
                    serde_json::json!({
                        "role": role_name(p, t.who),
                        "content": openai_content(t),
                    })
                }),
            );
            let mut body =
                serde_json::json!({ "model": model, "stream": true, "messages": msgs });
            // ── HAY QUE PEDIR EL RECUENTO, O NO VIENE ────────────────────────
            //
            // En el protocolo de OpenAI, una respuesta EN STREAMING no lleva
            // `usage` a menos que se pida con `stream_options`. Sin esta línea,
            // `usage()` buscaba un objeto que el proveedor nunca manda: OpenAI,
            // xAI, DeepSeek y NVIDIA —veinticuatro modelos del catálogo—
            // declaraban cero tokens y cero coste, siempre.
            //
            // Y de ese contador cuelga el tope de gasto de la sesión, así que
            // para esos veinticuatro no saltaba nunca. Un tope que solo funciona
            // con un tercio del catálogo es peor que no tenerlo: da la impresión
            // de estar puesto.
            //
            // No se le manda a Ollama, que va por su propio camino y no cobra.
            if !matches!(p, Provider::Ollama) {
                body["stream_options"] = serde_json::json!({ "include_usage": true });
            }
            (
                ureq::post(p.openai_endpoint()).set("Authorization", &format!("Bearer {key}")),
                body,
            )
        }
    };

    let req = req.set("content-type", "application/json");
    // `send_string` y no `send_json`: ureq entra aquí sin su característica
    // `json`, igual que en el resto de la caja. Serializar a mano cuesta una
    // línea; añadir la característica arrastra otra copia de serde al binario
    // para lo mismo.
    let cuerpo = body.to_string();
    let Some(resp) = con_reintentos(p, req, &cuerpo, stop)? else {
        // Se pulso Detener mientras se esperaba a reintentar.
        return Ok(());
    };

    let reader = BufReader::new(resp.into_reader());
    // Un turno que no produce NADA tiene que decir por qué. Sin esto, un
    // bloqueo del proveedor se ve como una burbuja vacía y diez segundos
    // perdidos: ni error, ni respuesta, ni pista. Es lo que pasó.
    let mut tokens = 0usize;
    let mut motivo: Option<String> = None;
    // Se acumula aquí y sale UNA vez, al soltarse. Ver `UsoDelTurno`.
    let mut uso = UsoDelTurno::nuevo(tx);

    for line in reader.lines() {
        let line = line.map_err(|e| format!("Se cortó el flujo de {}: {e}", p.label()))?;
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(data) else {
            continue;
        };
        if let Some(r) = stop_reason(p, &v) {
            motivo = Some(r);
        }
        // Cada casa lo manda a su ritmo —Gemini en cada trama y acumulado,
        // Anthropic partido en dos, los demás una vez al final— así que aquí
        // solo se anota. Quien decide qué sale es `UsoDelTurno`.
        if let Some(u) = usage(p, &v) {
            uso.anota(u);
        }
        // ── LA PARADA SE MIRA AQUI, DESPUES DE ANOTAR EL USO ─────────────────
        //
        // El operador pidio parar. No se cierra el socket a mano: basta con
        // dejar de leer, y lo que queria era dejar de VER la respuesta.
        //
        // Pero no en la cabeza del bucle, que es donde estaba. El hilo pasa la
        // espera bloqueado en `reader.lines()`, y la trama que lo despierta es
        // la que lee la bandera. Mirandola ANTES de leer esa trama, una parada
        // durante la espera del primer byte tiraba el `message_start` de
        // Anthropic —que es el que trae la entrada entera— sin anotarlo: el
        // canal ya se conservaba para cobrar, pero no llegaba nada que cobrar.
        //
        // Despues de anotar y antes de mandar texto: el uso de esa trama se
        // queda, y lo que el operador no queria ver no se manda.
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some(t) = extract_delta(p, &v) {
            if !t.is_empty() {
                tokens += 1;
                if tx.send(ChatEvent::Token(t)).is_err() {
                    // El receptor se fue —se cerró la pestaña— y no tiene
                    // sentido seguir consumiendo el flujo.
                    return Ok(());
                }
            }
        }
    }

    // ── LA RESPUESTA LLEGÓ, PERO NO ENTERA ──────────────────────────────────
    //
    // El motivo se calculaba desde siempre y solo se miraba cuando no había
    // llegado NADA. Con media respuesta y un corte en el tope de salida, el
    // motivo se tiraba: en pantalla quedaba un texto que se acaba a media frase y
    // nada que dijera por qué.
    //
    // Se manda antes que `Done` a propósito: quien lo recibe tiene que poder
    // marcar ESE mensaje, y después de `Done` la pestaña ya lo ha cerrado.
    //
    // Y el uso sale antes que el corte, que es donde salía cuando iba dentro del
    // bucle. Explícito para que el camino normal no dependa de dónde acabe la
    // función: las cuatro salidas de arriba lo sueltan solas.
    drop(uso);
    if tokens > 0 {
        if let Some(r) = &motivo {
            let _ = tx.send(ChatEvent::Corte(r.clone()));
        }
    }
    if tokens == 0 && !stop.load(Ordering::Relaxed) {
        return Err(match motivo {
            Some(r) => format!(
                "{} aceptó la petición pero no devolvió texto ({r}). \
                 Prueba a reformular la orden o a cambiar de modelo.",
                p.label()
            ),
            None => format!(
                "{} aceptó la petición y cerró el flujo sin devolver texto ni motivo. \
                 Suele ser un filtro de contenido del proveedor.",
                p.label()
            ),
        });
    }
    Ok(())
}

/// Tokens de entrada y salida, cuando el proveedor los declara.
///
/// Cada casa lo llama distinto y ninguna lo manda siempre: Anthropic reparte el
/// de entrada en `message_start` y el de salida en `message_delta`, Gemini usa
/// `usageMetadata`, y los compatibles con OpenAI solo mandan `usage` si se les
/// pide. Por eso se acumula fuera en vez de esperar un total.
pub fn usage(p: Provider, v: &serde_json::Value) -> Option<Uso> {
    let n = |x: Option<&serde_json::Value>| x.and_then(|t| t.as_u64()).unwrap_or(0) as u32;
    match p {
        Provider::Anthropic => {
            let u = v.get("usage").or_else(|| v.get("message")?.get("usage"))?;
            // ── LOS TRES CAMPOS, Y SUMARLOS NO ES OPCIONAL ───────────────────
            //
            // `input_tokens` de Anthropic es SOLO EL RESTO NO CACHEADO. El total
            // del prompt es `input_tokens + cache_creation + cache_read`, y
            // desde que el sistema viaja con punto de corte esos dos últimos se
            // llevan unos dos mil tokens por turno.
            //
            // Leyendo solo el primero, el contador de gasto habría pasado a
            // marcar cincuenta tokens donde hay dos mil — y de ese contador
            // cuelga el tope que apaga el automático. Un tope que no se entera
            // de lo que se gasta no es un tope.
            //
            // Y AHORA CADA UNO EN SU SITIO, que es lo que permite cobrarlos
            // a su precio: `input_tokens` es lo fresco, y los otros dos son los
            // mismos tokens a otra tarifa. Sumados al precio de entrada, la
            // cifra era un techo honesto pero un techo.
            Some(Uso {
                entrada: n(u.get("input_tokens")),
                cache_escritura: n(u.get("cache_creation_input_tokens")),
                cache_lectura: n(u.get("cache_read_input_tokens")),
                salida: n(u.get("output_tokens")),
            })
        }
        Provider::Gemini => {
            let u = v.get("usageMetadata")?;
            // ── EL PENSAMIENTO SE COBRA COMO SALIDA, Y AQUI NO SE SUMABA ────
            //
            // `candidatesTokenCount` es solo lo que el modelo ESCRIBE. Lo que
            // piensa antes viaja aparte, en `thoughtsTokenCount`, y Google lo
            // factura como salida: `totalTokenCount` es la suma de los tres. En
            // un modelo que piensa siempre —`gemini-3.1-pro-preview`— eso puede
            // ser la mayor parte de la salida, y se apuntaba cero.
            //
            // Los otros tres ya lo cuentan dentro: el `output_tokens` de
            // Anthropic incluye el razonamiento, y el `completion_tokens` de
            // OpenAI tambien — sus `reasoning_tokens` son un desglose, no un
            // extra. Solo Gemini lo separa.
            // `promptTokenCount` INCLUYE lo cacheado —al contrario que
            // Anthropic—, así que lo fresco es la resta. `saturating_sub` porque
            // una respuesta a medias puede traer uno y no el otro.
            let cacheada = n(u.get("cachedContentTokenCount"));
            Some(Uso {
                entrada: n(u.get("promptTokenCount")).saturating_sub(cacheada),
                cache_escritura: 0,
                cache_lectura: cacheada,
                salida: n(u.get("candidatesTokenCount")) + n(u.get("thoughtsTokenCount")),
            })
        }
        _ => {
            let u = v.get("usage")?;
            // LOS COMPATIBLES CON OPENAI LO DICEN DE DOS MANERAS, y `prompt_tokens`
            // incluye lo cacheado en las dos: OpenAI y xAI lo desglosan en
            // `prompt_tokens_details.cached_tokens`, y DeepSeek con un par de
            // campos propios, `prompt_cache_hit_tokens` y `…_miss_tokens`. Se
            // mira el que venga; el que no venga vale cero, que es lo que dice un
            // proveedor sin caché.
            let cacheada = n(u.get("prompt_tokens_details").and_then(|d| d.get("cached_tokens")))
                .max(n(u.get("prompt_cache_hit_tokens")));
            Some(Uso {
                entrada: n(u.get("prompt_tokens")).saturating_sub(cacheada),
                cache_escritura: 0,
                cache_lectura: cacheada,
                salida: n(u.get("completion_tokens")),
            })
        }
    }
}

/// Lo que un proveedor dice haber cobrado por una llamada.
///
/// CUATRO CIFRAS Y NO DOS, porque los tokens de entrada no cuestan todos lo
/// mismo: los que salen de la caché valen una fracción, y en Anthropic los que
/// la ESCRIBEN valen más que uno normal. Con dos números —entrada y salida— la
/// única cuenta honesta era cobrarlos todos a precio de entrada, que es un techo:
/// con el sistema de Lucy cacheado, la mayor parte de la entrada de cada turno
/// es una lectura de caché.
///
/// Quién incluye qué es distinto en cada casa, y está en `usage`: Anthropic da
/// los tres por separado, y Gemini y los compatibles con OpenAI dan el total con
/// lo cacheado dentro, así que lo fresco es una resta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Uso {
    /// Tokens de entrada que el modelo leyó de verdad, sin caché.
    pub entrada: u32,
    /// Tokens de entrada servidos de la caché. Los mismos tokens, otra tarifa.
    pub cache_lectura: u32,
    /// Tokens de entrada que además se han ESCRITO en la caché. Solo Anthropic
    /// los cobra aparte, y más caros que uno normal.
    pub cache_escritura: u32,
    pub salida: u32,
}

impl Uso {
    /// Los tokens de entrada, todos. Es la cifra que el contador ha enseñado
    /// siempre, y la que sigue enseñando.
    pub fn entrada_total(self) -> u32 {
        self.entrada
            .saturating_add(self.cache_lectura)
            .saturating_add(self.cache_escritura)
    }

    /// Si no dice nada. Un uso vacío no se manda ni se apunta: quien lo recibe
    /// escribiría una fila de ceros en la tabla de gasto.
    pub fn vacio(self) -> bool {
        self.entrada_total() == 0 && self.salida == 0
    }

    /// Las cuatro cifras sumadas, para lo que se acumula entre llamadas —un
    /// sub-agente da varias vueltas y el operador paga la tarea entera—.
    pub fn mas(self, otro: Uso) -> Uso {
        Uso {
            entrada: self.entrada.saturating_add(otro.entrada),
            cache_lectura: self.cache_lectura.saturating_add(otro.cache_lectura),
            cache_escritura: self.cache_escritura.saturating_add(otro.cache_escritura),
            salida: self.salida.saturating_add(otro.salida),
        }
    }
}

/// Funde dos lecturas de uso quedándose con **el máximo de cada campo**.
///
/// No se suman, y la diferencia entre sumar y fundir es la factura entera:
///
/// - **Gemini manda `usageMetadata` ACUMULADO en TODAS las tramas**, no en la
///   última. Un turno de sesenta tramas emitía sesenta recuentos, cada uno con
///   el total hasta ese punto, y quien los suma acaba con la suma de una serie
///   creciente. Medido sobre la base real, agrupando por LLAMADA —filas de la
///   misma tarea con la misma entrada y la salida creciendo—: 76 llamadas del
///   shell nativo guardadas como 1.102 filas, o sea 14,5 por llamada, con la
///   entrada 9,4× y la salida 44,7× por encima de lo cobrado. La llamada mas
///   larga, 288 filas.
///
///   (Primero se midio agrupando por SEGUNDO y salieron 174 / 6,3 / 5,1× /
///   8,8×. Un flujo largo dura muchos segundos, asi que eso partia cada
///   llamada en veinte y se quedaba muy corto. Lo encontro una revision.)
/// - **Anthropic reparte los campos**: `message_start` trae la entrada y un
///   `output_tokens: 1` de relleno, `message_delta` trae la salida de verdad.
///   El máximo por campo coge cada uno de donde viene, y de paso se lleva ese
///   +1 que se sumaba a la salida de cada turno.
/// - **Los compatibles con OpenAI** lo mandan una sola vez, así que el máximo
///   es ese mismo número. Sus tramas intermedias llevan `"usage": null`, que se
///   lee como `(0, 0)`: fundir lo descarta, sumar lo colaba como una fila de
///   ceros por cada trozo de texto.
///
/// Ninguno de los cuatro protocolos manda INCREMENTOS, que es el único caso en
/// el que sumar sería lo correcto. Si alguna casa empieza a hacerlo, esta
/// función es el sitio donde se nota.
fn funde_uso(antes: Uso, nuevo: Uso) -> Uso {
    Uso {
        entrada: antes.entrada.max(nuevo.entrada),
        cache_lectura: antes.cache_lectura.max(nuevo.cache_lectura),
        cache_escritura: antes.cache_escritura.max(nuevo.cache_escritura),
        salida: antes.salida.max(nuevo.salida),
    }
}

/// Acumula el uso del turno y lo manda **una sola vez**, al soltarse.
///
/// Va por `Drop` y no por una línea al final del bucle porque el bucle tiene
/// cuatro salidas —parada del operador, error de lectura, receptor cerrado y
/// final normal— y el proveedor cobra también los flujos que se cortan. Con la
/// línea al final, tres de las cuatro salidas perdían el recuento; ésa era la
/// razón que daba el comentario para mandarlo trama a trama, y sigue siendo
/// buena. Lo que estaba mal era mandarlo tantas veces.
///
/// El orden se mantiene: `stream` lo suelta antes de devolver, y `Done` lo manda
/// `start_cancellable` DESPUÉS de que `stream` devuelva. Dicho al revés, que es
/// como lo necesita quien consume: **si te llegó `Done`, ya te llegó el uso**.
///
/// ── Y LO QUE ESTO NO PUEDE GARANTIZAR ───────────────────────────────────────
///
/// Que alguien esté escuchando. Mandar un recuento al final solo sirve si el
/// `Receiver` sigue vivo al final, y quien lo suelta antes se queda sin él — el
/// `let _ =` de aquí abajo se traga el error y nadie se entera.
///
/// Eso vale para dos consumidores de esta caja, y los dos lo saben:
///
/// - El shell lo resolvió: al detener un turno mueve el canal a su lista de
///   cobros pendientes en vez de soltarlo. Antes lo soltaba, y un turno
///   detenido se apuntaba a cero con el proveedor cobrando la entrada entera.
/// - `titles` y `suggest` usan `recv_timeout` y ABANDONAN el canal cuando vence
///   el plazo. Si vence, ese turno no deja recuento. Y lo mismo si el flujo
///   acaba en ERROR: los dos devuelven `Err` sin las cifras, aunque el uso ya
///   hubiera llegado, porque su tipo de vuelta no tiene donde ponerlas.
///
///   Asumido, y el plazo dice por qué: `recv_timeout` se reinicia con CADA
///   evento, así que sus 20 y 45 segundos no son «lo que puede tardar el turno»
///   sino lo que el proveedor puede quedarse CALLADO a media respuesta. Cuando
///   eso salta, el turno está roto de todas formas. Montarles la maquinaria de
///   cobros pendientes del shell por un flujo atascado sería más código del que
///   arregla. Lo que no se puede es creer que está cubierto.
///
/// ── Y UN TERCIO DEL CATALOGO NO SE PUEDE COBRAR AL DETENER ──────────────────
///
/// Los compatibles con OpenAI —OpenAI, xAI, DeepSeek, NVIDIA— mandan el uso UNA
/// vez, en la ULTIMA trama. Detener a mitad es precisamente no llegar a ella,
/// asi que un turno detenido de esos no deja recuento aunque el canal se
/// conserve. Seguir leyendo hasta el final para cobrarlo seria pagar la
/// respuesta entera que el operador acaba de pedir que se pare. Con Anthropic y
/// Gemini si se cobra: el primero trae la entrada en la primera trama, el
/// segundo el acumulado en todas.
struct UsoDelTurno<'a> {
    tx: &'a std::sync::mpsc::Sender<ChatEvent>,
    uso: Option<Uso>,
}

impl<'a> UsoDelTurno<'a> {
    fn nuevo(tx: &'a std::sync::mpsc::Sender<ChatEvent>) -> Self {
        Self { tx, uso: None }
    }

    fn anota(&mut self, nuevo: Uso) {
        self.uso = Some(match self.uso {
            Some(antes) => funde_uso(antes, nuevo),
            None => nuevo,
        });
    }
}

impl Drop for UsoDelTurno<'_> {
    fn drop(&mut self) {
        // Un (0, 0) no se manda: no dice nada y el shell escribe una fila en la
        // tabla de gasto por cada evento que recibe.
        if let Some(u) = self.uso.take().filter(|u| !u.vacio()) {
            let _ = self.tx.send(ChatEvent::Usage(u));
        }
    }
}

/// Por qué se paró la generación, cuando el proveedor lo dice.
///
/// Cada casa lo pone en un sitio y con otro nombre, y un `STOP` normal no
/// interesa: solo se devuelve lo que explica una respuesta que NO llegó.
pub fn stop_reason(p: Provider, v: &serde_json::Value) -> Option<String> {
    let s = match p {
        Provider::Gemini => {
            // El bloqueo del prompt viene aparte del de la respuesta, y es el
            // que deja el turno completamente vacío.
            if let Some(b) = v
                .get("promptFeedback")
                .and_then(|f| f.get("blockReason"))
                .and_then(|r| r.as_str())
            {
                return Some(format!("prompt bloqueado: {b}"));
            }
            v.get("candidates")?
                .get(0)?
                .get("finishReason")?
                .as_str()?
                .to_string()
        }
        Provider::Anthropic => {
            if v.get("type").and_then(|t| t.as_str()) == Some("error") {
                let m = v
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("error sin mensaje");
                return Some(m.to_string());
            }
            v.get("delta")?.get("stop_reason")?.as_str()?.to_string()
        }
        _ => v
            .get("choices")?
            .get(0)?
            .get("finish_reason")?
            .as_str()?
            .to_string(),
    };
    // `stop` y `end_turn` son el final normal y no explican nada.
    if matches!(s.to_lowercase().as_str(), "stop" | "end_turn" | "") {
        None
    } else {
        Some(s)
    }
}

/// Saca el trozo de texto de un evento SSE. Cada casa lo pone en otro sitio.
pub fn extract_delta(p: Provider, v: &serde_json::Value) -> Option<String> {
    let s = match p {
        // Anthropic manda varios tipos de evento y solo uno lleva texto; los
        // demás (`message_start`, `ping`, los bloques de pensamiento) se
        // ignoran sin ruido.
        Provider::Anthropic => v
            .get("delta")
            .filter(|_| v.get("type").and_then(|t| t.as_str()) == Some("content_block_delta"))
            .and_then(|d| d.get("text"))
            .and_then(|t| t.as_str()),
        Provider::Gemini => v
            .get("candidates")?
            .get(0)?
            .get("content")?
            .get("parts")?
            .get(0)?
            .get("text")
            .and_then(|t| t.as_str()),
        _ => v
            .get("choices")?
            .get(0)?
            .get("delta")?
            .get("content")
            .and_then(|t| t.as_str()),
    }?;
    Some(s.to_string())
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect::<String>() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_proveedor_sale_del_catalogo() {
        assert_eq!(provider_of("claude-opus-5::high"), Provider::Anthropic);
        assert_eq!(provider_of("gemini-3.5-flash"), Provider::Gemini);
        assert_eq!(provider_of("gpt-5.6-sol"), Provider::OpenAi);
        assert_eq!(provider_of("grok-4.5"), Provider::Xai);
        assert_eq!(provider_of("deepseek-v4-pro"), Provider::DeepSeek);
        assert_eq!(provider_of("nvidia/nemotron-3-super-120b-a12b"), Provider::Nvidia);
        // Un id de otra casa alojado por NVIDIA va a NVIDIA: lo dice el grupo del
        // catálogo y no el prefijo, que aquí diría OpenAI.
        assert_eq!(provider_of("openai/gpt-oss-20b"), Provider::Nvidia);
        // Un id que no está en el catálogo es un modelo descubierto en la
        // máquina: los de Ollama dependen de qué haya instalado.
        assert_eq!(provider_of("qwen3:4b"), Provider::Ollama);
        assert_eq!(provider_of("local-custom"), Provider::Ollama);
    }

    #[test]
    fn la_lista_blanca_de_esfuerzo_protege_de_un_400() {
        // Lo que acepta cada modelo NO es igual, y mandar un nivel que no
        // acepta devuelve un 400 cuyo cuerpo no dice cuál era el campo.
        assert_eq!(
            resolve_anthropic("claude-opus-5::xhigh"),
            ("claude-opus-5".to_string(), Some("xhigh"))
        );
        assert_eq!(
            resolve_anthropic("claude-sonnet-4-6::xhigh"),
            ("claude-sonnet-4-6".to_string(), None),
            "Sonnet 4.6 no acepta xhigh — se quita el sufijo, no se manda"
        );
        assert_eq!(
            resolve_anthropic("claude-haiku-4-5"),
            ("claude-haiku-4-5".to_string(), None),
            "Haiku no acepta el parámetro en absoluto"
        );
        // Y los sinónimos en español, que son los que están en el catálogo.
        assert_eq!(resolve_anthropic("claude-opus-5::alto").1, Some("high"));
        assert_eq!(resolve_anthropic("claude-opus-5::máximo").1, Some("max"));
        assert_eq!(resolve_anthropic("claude-opus-5::inventado").1, None);
    }

    #[test]
    fn cada_casa_pone_el_texto_en_otro_sitio() {
        assert_eq!(
            extract_delta(
                Provider::Anthropic,
                &json!({"type":"content_block_delta","delta":{"text":"hola"}})
            ),
            Some("hola".into())
        );
        // Un evento de Anthropic que NO es texto se ignora sin ruido: en un
        // turno normal llegan varios por cada uno que sí lo lleva.
        assert_eq!(
            extract_delta(Provider::Anthropic, &json!({"type":"message_start"})),
            None
        );
        assert_eq!(
            extract_delta(
                Provider::Gemini,
                &json!({"candidates":[{"content":{"parts":[{"text":"hola"}]}}]})
            ),
            Some("hola".into())
        );
        assert_eq!(
            extract_delta(
                Provider::OpenAi,
                &json!({"choices":[{"delta":{"content":"hola"}}]})
            ),
            Some("hola".into())
        );
        // El último frame de OpenAI trae `delta` vacío: no es un error.
        assert_eq!(
            extract_delta(Provider::OpenAi, &json!({"choices":[{"delta":{}}]})),
            None
        );
    }

    #[test]
    fn los_endpoints_son_los_de_cada_casa() {
        assert!(Provider::Xai.openai_endpoint().contains("api.x.ai"));
        assert!(Provider::DeepSeek.openai_endpoint().contains("api.deepseek.com"));
        assert!(Provider::Nvidia.openai_endpoint().contains("nvidia.com"));
        assert!(Provider::OpenAi.openai_endpoint().contains("api.openai.com"));
    }

    #[test]
    fn el_sufijo_de_gemini_se_limpia() {
        assert_eq!(clean_gemini("gemini-3.1-pro-preview::high"), "gemini-3.1-pro-preview");
        assert_eq!(clean_gemini("gemini-3.5-flash"), "gemini-3.5-flash");
    }
}

#[cfg(test)]
mod motivos {
    use super::*;
    use serde_json::json;

    #[test]
    fn un_final_normal_no_explica_nada() {
        // `STOP` es que terminó bien: devolverlo haría que un turno correcto
        // llevara un motivo pegado como si algo hubiera fallado.
        assert_eq!(
            stop_reason(Provider::Gemini, &json!({"candidates":[{"finishReason":"STOP"}]})),
            None
        );
        assert_eq!(
            stop_reason(Provider::OpenAi, &json!({"choices":[{"finish_reason":"stop"}]})),
            None
        );
        assert_eq!(
            stop_reason(Provider::Anthropic, &json!({"delta":{"stop_reason":"end_turn"}})),
            None
        );
    }

    #[test]
    fn un_bloqueo_de_gemini_se_nombra() {
        // El caso real: 9.7 segundos, cero caracteres y ninguna explicación en
        // pantalla. El bloqueo del PROMPT llega aparte del de la respuesta y es
        // el que deja el turno completamente vacío.
        assert_eq!(
            stop_reason(
                Provider::Gemini,
                &json!({"promptFeedback":{"blockReason":"SAFETY"}})
            ),
            Some("prompt bloqueado: SAFETY".into())
        );
        assert_eq!(
            stop_reason(Provider::Gemini, &json!({"candidates":[{"finishReason":"SAFETY"}]})),
            Some("SAFETY".into())
        );
        assert_eq!(
            stop_reason(Provider::Gemini, &json!({"candidates":[{"finishReason":"MAX_TOKENS"}]})),
            Some("MAX_TOKENS".into())
        );
    }

    #[test]
    fn un_evento_de_error_de_anthropic_trae_su_mensaje() {
        let v = json!({"type":"error","error":{"message":"overloaded_error"}});
        assert_eq!(
            stop_reason(Provider::Anthropic, &v),
            Some("overloaded_error".into())
        );
    }

    #[test]
    fn una_trama_cualquiera_no_inventa_motivo() {
        assert_eq!(stop_reason(Provider::Gemini, &json!({"foo":1})), None);
        assert_eq!(stop_reason(Provider::OpenAi, &json!({"choices":[{"delta":{}}]})), None);
    }

    #[test]
    fn un_id_sin_su_sufijo_de_esfuerzo_sigue_siendo_de_su_casa() {
        // El catálogo lista los de Anthropic SOLO con sufijo. Sin quitarlo antes
        // de buscar, `claude-opus-5` pelado no casaba con nada y acababa en
        // Ollama — que contesta "model not found" sobre un modelo que existe.
        assert_eq!(provider_of("claude-opus-5"), Provider::Anthropic);
        assert_eq!(provider_of("claude-opus-5::high"), Provider::Anthropic);
        assert_eq!(provider_of("claude-sonnet-5"), Provider::Anthropic);
        // Y lo que de verdad es local sigue siéndolo: quitar el sufijo no puede
        // convertir un id desconocido en un modelo de nube.
        assert_eq!(provider_of("qwen3:4b"), Provider::Ollama);
        assert_eq!(provider_of("un-modelo-mio::alto"), Provider::Ollama);
    }

    #[test]
    fn el_modo_privacidad_no_deja_salir_nada_a_la_nube() {
        // Con el modo puesto, ninguno de los seis proveedores pasa. Y el error
        // dice a quién NO se llamó: "no se puede" sin nombre deja al operador
        // adivinando si el problema es la clave, la red o el modo.
        for m in ["claude-opus-5", "gemini-3.6-flash", "gpt-5.6-sol", "grok-4.5"] {
            let e = allowed(m, true).unwrap_err();
            assert!(e.contains("privacidad"), "{m}: {e}");
            assert!(e.contains("/privacy"), "{m}: no dice cómo apagarlo — {e}");
        }
        // Anthropic por su nombre, no por su id.
        assert!(allowed("claude-opus-5", true).unwrap_err().contains("Anthropic"));
    }

    #[test]
    fn lo_local_pasa_con_el_modo_puesto() {
        // Es el sentido entero del modo: seguir trabajando, sin salir de aquí.
        assert!(allowed("qwen3:4b", true).is_ok());
        assert!(allowed("llama3.1:8b", true).is_ok());
        // Un id desconocido cuenta como local, igual que en `provider_of`: los
        // modelos de Ollama se descubren en la máquina y no están en el catálogo.
        assert!(allowed("un-modelo-mio", true).is_ok());
    }

    #[test]
    fn con_el_modo_apagado_no_estorba() {
        // Un guardrail que estorba se apaga, y entonces no hay guardrail.
        assert!(allowed("claude-opus-5", false).is_ok());
        assert!(allowed("qwen3:4b", false).is_ok());
    }

    /// Construye la parte de mensajes del cuerpo tal como lo haría `stream`,
    /// sin salir a la red. Es donde vive la diferencia entre los tres; lo demás
    /// —clave, endpoint, cabeceras— no se puede probar sin llamar.
    fn cuerpo(p: Provider, t: &Turn) -> serde_json::Value {
        match p {
            Provider::Anthropic => json!({ "content": anthropic_content(t) }),
            Provider::Gemini => json!({ "parts": gemini_parts(t) }),
            _ => json!({ "content": openai_content(t) }),
        }
    }

    fn con_imagen() -> Turn {
        Turn::user("¿qué ves aquí?").with_images(vec![crate::turns::Image {
            media_type: "image/png".into(),
            b64: "SG9sYQ==".into(),
        }])
    }

    #[test]
    fn sin_imagenes_el_contenido_sigue_siendo_una_cadena() {
        // La forma de lista también valdría, pero la de cadena es la que cada
        // API documenta como normal y la que deja legible un cuerpo que hay que
        // mirar a mano cuando llega un 400.
        let t = Turn::user("hola");
        assert!(cuerpo(Provider::Anthropic, &t)["content"].is_string());
        assert!(cuerpo(Provider::OpenAi, &t)["content"].is_string());
    }

    #[test]
    fn anthropic_recibe_la_imagen_como_bloque_base64_con_su_tipo() {
        // Sin esto la imagen se caía del cuerpo en silencio: el adjunto se veía
        // en el compositor y Claude contestaba "no puedo ver la imagen".
        let v = cuerpo(Provider::Anthropic, &con_imagen());
        let b = &v["content"][1];
        assert_eq!(b["type"], "image");
        assert_eq!(b["source"]["type"], "base64");
        assert_eq!(b["source"]["media_type"], "image/png");
        assert_eq!(b["source"]["data"], "SG9sYQ==");
        // El texto va primero: es la orden, la imagen es el adjunto.
        assert_eq!(v["content"][0]["type"], "text");
    }

    #[test]
    fn gemini_la_recibe_como_inline_data_y_no_como_source() {
        // Cada casa le da otro nombre. Mandarle a Gemini la forma de Anthropic
        // no da error de campo desconocido: acepta el turno y no ve la imagen.
        let v = cuerpo(Provider::Gemini, &con_imagen());
        assert_eq!(v["parts"][1]["inline_data"]["mime_type"], "image/png");
        assert_eq!(v["parts"][1]["inline_data"]["data"], "SG9sYQ==");
    }

    #[test]
    fn los_compatibles_con_openai_la_reciben_como_url_de_datos() {
        let v = cuerpo(Provider::OpenAi, &con_imagen());
        assert_eq!(v["content"][1]["type"], "image_url");
        assert_eq!(v["content"][1]["image_url"]["url"], "data:image/png;base64,SG9sYQ==");
    }

    #[test]
    fn el_uso_se_lee_del_sitio_de_cada_proveedor() {
        // Ninguno lo manda en el mismo campo y ninguno lo manda siempre. Leerlo
        // del sitio equivocado no falla: sale cero, y un contador a cero se lee
        // como "gratis" en vez de como "no lo dijo".
        assert_eq!(
            usage(Provider::Anthropic, &json!({"usage":{"input_tokens":10,"output_tokens":3}})),
            Some(Uso { entrada: 10, salida: 3, ..Uso::default() })
        );
        assert_eq!(
            usage(
                Provider::Gemini,
                &json!({"usageMetadata":{"promptTokenCount":7,"candidatesTokenCount":2}})
            ),
            Some(Uso { entrada: 7, salida: 2, ..Uso::default() })
        );
        assert_eq!(
            usage(Provider::OpenAi, &json!({"usage":{"prompt_tokens":5,"completion_tokens":1}})),
            Some(Uso { entrada: 5, salida: 1, ..Uso::default() })
        );
        // Una trama normal de texto no trae uso, y no debe inventarlo.
        assert_eq!(usage(Provider::OpenAi, &json!({"choices":[{"delta":{"content":"x"}}]})), None);
    }
}

#[cfg(test)]
mod cache_de_prompt {
    use super::*;
    use crate::prompt::CACHE_BOUNDARY;

    /// Un sistema con las dos mitades, como el que arma `prompt::build`.
    fn sistema() -> String {
        format!("Eres Lucy y estas son tus reglas.\n\n{CACHE_BOUNDARY}\nEl equipo va al 4 % de CPU.")
    }

    #[test]
    fn anthropic_recibe_dos_bloques_con_el_corte_al_final_del_estable() {
        let v = sistema_json(Provider::Anthropic, &sistema());
        let bloques = v.as_array().expect("el sistema de Anthropic va en bloques");
        assert_eq!(bloques.len(), 2, "lo estable y lo que cambia van separados");

        // El punto de corte va en el PRIMERO. En el segundo sería inútil: se
        // cachearía también lo que cambia en cada turno, así que cada petición
        // escribiría una entrada nueva y ninguna se leería jamás — pagando la
        // prima de escritura sin ahorrar un token.
        assert_eq!(
            bloques[0]["cache_control"]["type"], "ephemeral",
            "lo estable no lleva punto de corte: no se cachea nada"
        );
        assert!(
            bloques[1].get("cache_control").is_none(),
            "el punto de corte alcanza a lo que cambia: cada turno escribiría una caché nueva"
        );
        assert!(bloques[0]["text"].as_str().unwrap().contains("Eres Lucy"));
        assert!(bloques[1]["text"].as_str().unwrap().contains("4 %"));
    }

    #[test]
    fn la_marca_no_llega_a_ningun_proveedor() {
        // ERA UN FALLO REAL Y DE LOS CALLADOS: el comentario HTML se le entregaba
        // literal al modelo en medio de sus instrucciones, en los cuatro
        // proveedores — incluidos los tres que ni siquiera tienen caché de
        // prompt y por tanto no ganaban nada a cambio del ruido.
        for p in [
            Provider::Anthropic,
            Provider::Gemini,
            Provider::OpenAi,
            Provider::Xai,
            Provider::DeepSeek,
            Provider::Nvidia,
            Provider::Ollama,
        ] {
            let texto = sistema_json(p, &sistema()).to_string();
            assert!(
                !texto.contains("LUCY_CACHE_BOUNDARY"),
                "{}: la marca viaja al modelo",
                p.label()
            );
        }
    }

    #[test]
    fn partir_el_sistema_no_pierde_ni_una_palabra() {
        // La comprobación que hace segura toda la pieza. Un corte que se coma
        // una sección no falla por ninguna parte: el modelo simplemente deja de
        // saber algo, y eso se manifiesta como «Lucy se ha vuelto tonta».
        let s = sistema();
        let (estable, volatil) = crate::prompt::parte_por_cache(&s);
        let junto: String = format!("{estable}{volatil}").split_whitespace().collect();
        let original: String = s.replace(CACHE_BOUNDARY, "").split_whitespace().collect();
        assert_eq!(junto, original, "el corte perdió texto");
    }

    #[test]
    fn sin_marca_todo_es_estable_y_se_cachea_entero() {
        // `prompt_weak` no escribe la marca, y un prompt en el que ninguna
        // sección resultó inestable tampoco. Ahí todo es cacheable, y va en un
        // solo bloque con su punto de corte.
        let v = sistema_json(Provider::Anthropic, "Solo lo fijo.");
        let bloques = v.as_array().unwrap();
        assert_eq!(bloques.len(), 1);
        assert_eq!(bloques[0]["cache_control"]["type"], "ephemeral");
        assert_eq!(sistema_json(Provider::Ollama, "Solo lo fijo."), "Solo lo fijo.");
    }
}

#[cfg(test)]
mod uso_con_cache {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_prompt_cacheado_sigue_contando_entero() {
        // LO QUE ESTO EVITA. Con el sistema partido por punto de corte,
        // `input_tokens` de Anthropic pasa a ser solo el resto: los ~2.000
        // tokens del prefijo se facturan en los otros dos campos. Leyendo solo
        // el primero, el contador de gasto marcaría cincuenta donde hay dos mil
        // — y de ese contador cuelga el tope que apaga el modo automático.
        let trama = json!({"usage": {
            "input_tokens": 53,
            "cache_creation_input_tokens": 2022,
            "cache_read_input_tokens": 0,
            "output_tokens": 140
        }});
        let u = usage(Provider::Anthropic, &trama).expect("uso");
        assert_eq!(u, Uso { entrada: 53, cache_escritura: 2022, cache_lectura: 0, salida: 140 });
        assert_eq!(u.entrada_total(), 2075, "el total sigue siendo el que era");

        // El turno siguiente LEE lo que el anterior escribió: mismo total, y ahora
        // en el campo que cuesta una fracción.
        let leido = json!({"usage": {
            "input_tokens": 53,
            "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 2022,
            "output_tokens": 90
        }});
        let u = usage(Provider::Anthropic, &leido).expect("uso");
        assert_eq!(u, Uso { entrada: 53, cache_escritura: 0, cache_lectura: 2022, salida: 90 });
        assert_eq!(u.entrada_total(), 2075);
    }

    #[test]
    fn cada_casa_dice_lo_cacheado_a_su_manera() {
        // Gemini y los compatibles con OpenAI meten lo cacheado DENTRO del total
        // del prompt, al contrario que Anthropic: lo fresco es la resta. Leerlo
        // como Anthropic contaría los mismos tokens dos veces.
        let g = usage(
            Provider::Gemini,
            &json!({"usageMetadata": {
                "promptTokenCount": 1042,
                "cachedContentTokenCount": 900,
                "candidatesTokenCount": 17
            }}),
        )
        .expect("uso");
        assert_eq!(g, Uso { entrada: 142, cache_lectura: 900, cache_escritura: 0, salida: 17 });
        assert_eq!(g.entrada_total(), 1042);

        // OpenAI y xAI, en `prompt_tokens_details.cached_tokens`.
        let o = usage(
            Provider::OpenAi,
            &json!({"usage": {
                "prompt_tokens": 8_192,
                "prompt_tokens_details": {"cached_tokens": 7_936},
                "completion_tokens": 64
            }}),
        )
        .expect("uso");
        assert_eq!(o, Uso { entrada: 256, cache_lectura: 7_936, cache_escritura: 0, salida: 64 });

        // DeepSeek, con sus dos campos propios.
        let d = usage(
            Provider::DeepSeek,
            &json!({"usage": {
                "prompt_tokens": 3_000,
                "prompt_cache_hit_tokens": 2_816,
                "prompt_cache_miss_tokens": 184,
                "completion_tokens": 40
            }}),
        )
        .expect("uso");
        assert_eq!(d, Uso { entrada: 184, cache_lectura: 2_816, cache_escritura: 0, salida: 40 });
        assert_eq!(d.entrada_total(), 3_000);
    }

    #[test]
    fn sin_cache_la_cuenta_no_cambia() {
        // Una respuesta sin los campos de caché —un modelo que no la soporta, o
        // un prefijo por debajo del mínimo cacheable— cuenta como siempre.
        let trama = json!({"usage": {"input_tokens": 2075, "output_tokens": 140}});
        assert_eq!(
            usage(Provider::Anthropic, &trama),
            Some(Uso { entrada: 2075, salida: 140, ..Uso::default() })
        );
    }
}

#[cfg(test)]
mod respuesta_cortada {
    use super::*;
    use serde_json::json;

    #[test]
    fn un_final_normal_no_es_un_corte() {
        // `stop` y `end_turn` son el final de siempre y no explican nada. Si se
        // colaran, CADA respuesta acabaria con un aviso pegado.
        assert_eq!(stop_reason(Provider::Anthropic, &json!({"delta":{"stop_reason":"end_turn"}})), None);
        assert_eq!(stop_reason(Provider::OpenAi, &json!({"choices":[{"finish_reason":"stop"}]})), None);
        assert_eq!(stop_reason(Provider::Gemini, &json!({"candidates":[{"finishReason":"STOP"}]})), None);
    }

    #[test]
    fn los_cuatro_finales_que_si_hay_que_decir() {
        // No es solo el tope de salida: un filtro de contenido deja tambien un
        // texto que NO es lo que el modelo iba a decir, y callarlo deja al
        // operador creyendo que Lucy contesto eso.
        for (p, v, que) in [
            (Provider::Anthropic, json!({"delta":{"stop_reason":"max_tokens"}}), "tope de salida"),
            (Provider::OpenAi, json!({"choices":[{"finish_reason":"length"}]}), "longitud"),
            (Provider::OpenAi, json!({"choices":[{"finish_reason":"content_filter"}]}), "filtro"),
            (Provider::Gemini, json!({"candidates":[{"finishReason":"SAFETY"}]}), "seguridad"),
        ] {
            assert!(stop_reason(p, &v).is_some(), "{que}: se traga el motivo del corte");
        }
    }

    #[test]
    fn el_motivo_viaja_entero_para_poder_enseñarlo() {
        // Se pinta pegado al mensaje, asi que tiene que decir algo. Un booleano
        // —«se corto»— dejaria al operador sin saber si fue el tope o un filtro,
        // que piden cosas distintas: uno se reintenta, el otro no.
        assert_eq!(
            stop_reason(Provider::Anthropic, &json!({"delta":{"stop_reason":"max_tokens"}})),
            Some("max_tokens".into())
        );
    }
}

#[cfg(test)]
// Las aserciones sobre `ESPERA_MAX_SECS` e `INTENTOS` comparan CONSTANTES entre
// si. Clippy las ve evaluables en compilacion y avisa; no son aserciones muertas
// sino guardas de invariante: fijan una relacion de diseño para que subir un
// numero rompa el test en vez de dejar la pantalla muerta veinte minutos.
#[allow(clippy::assertions_on_constants)]
mod reintentos {
    use super::*;

    #[test]
    fn se_reintenta_lo_que_es_de_paso() {
        // Un 429 es el proveedor diciendo literalmente «espera un momento y
        // vuelve». Antes mataba el turno y apagaba la cadena automatica.
        for c in [408, 429, 500, 502, 503, 504, 529] {
            assert!(transitorio(c), "{c} no se reintenta y deberia");
        }
    }

    #[test]
    fn no_se_reintenta_lo_que_no_va_a_cambiar() {
        // Reintentar un 400 es esperar a que cambie algo que no va a cambiar, y
        // encima retrasa el error que el operador necesita leer — que en el 400 y
        // el 401 dice exactamente que hay que arreglar.
        for c in [400, 401, 403, 404, 413, 422] {
            assert!(!transitorio(c), "{c} se reintenta y no deberia");
        }
    }

    #[test]
    fn la_espera_tiene_techo_aunque_el_proveedor_pida_mas() {
        // Un `retry-after` de diez minutos es una respuesta legitima, y significa
        // «vuelve luego» — no «quedate ahi». Sin techo, Lucy se queda colgada el
        // tiempo que al proveedor le parezca, con el operador delante.
        assert!(ESPERA_MAX_SECS <= 30, "una espera asi deja la pantalla muerta");
        // Y con tres intentos y doblado, el peor caso sin `retry-after` son
        // 1 + 2 = 3 segundos de espera: un pico se absorbe sin que se note.
        assert_eq!(INTENTOS, 3);
    }
}

#[cfg(test)]
mod recuento_de_los_compatibles {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_trama_de_uso_se_lee_cuando_llega() {
        // Es la que manda el proveedor en la ULTIMA trama, y solo si se pidio con
        // `stream_options`. Sin pedirla, `usage` buscaba un objeto que nunca
        // existia: veinticuatro modelos del catalogo declaraban cero tokens y
        // cero coste, siempre — y el tope de gasto de la sesion no saltaba nunca
        // para ellos.
        for p in [Provider::OpenAi, Provider::Xai, Provider::DeepSeek, Provider::Nvidia] {
            assert_eq!(
                usage(p, &json!({"usage": {"prompt_tokens": 120, "completion_tokens": 45}})),
                Some(Uso { entrada: 120, salida: 45, ..Uso::default() }),
                "{} no lee su recuento",
                p.label()
            );
        }
    }

    #[test]
    fn una_trama_de_texto_no_inventa_un_recuento() {
        // La razon de que `usage` devuelva `Option`: la mayoria de las tramas de
        // un flujo son texto y no traen uso. Un cero por defecto seria
        // indistinguible de «salio gratis».
        assert_eq!(usage(Provider::OpenAi, &json!({"choices":[{"delta":{"content":"x"}}]})), None);
    }
}

#[cfg(test)]
mod un_recuento_por_llamada {
    use super::*;
    use serde_json::json;

    /// Pasa las tramas por donde las pasa `stream` y devuelve los `Usage` que
    /// salen por el canal. Es el bucle sin la red: lo que se prueba es la
    /// decisión de cuántos eventos salen y con qué cifras.
    fn recuentos(p: Provider, tramas: &[serde_json::Value]) -> Vec<(u32, u32)> {
        let (tx, rx) = std::sync::mpsc::channel();
        {
            let mut uso = UsoDelTurno::nuevo(&tx);
            for v in tramas {
                if let Some(u) = usage(p, v) {
                    uso.anota(u);
                }
            }
        }
        drop(tx);
        rx.into_iter()
            .filter_map(|e| match e {
                ChatEvent::Usage(u) => Some((u.entrada_total(), u.salida)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gemini_manda_el_acumulado_en_cada_trama_y_se_contaba_una_vez_por_trama() {
        // ESTO ES LO QUE SE VEÍA EN LA FACTURA. `usageMetadata` de Gemini es
        // ACUMULADO y viaja en TODAS las tramas, no en la última. Cada una
        // emitía su propio `Usage`, y el shell suma: la entrada se contaba una
        // vez por trozo de texto y la salida salía como la suma de una serie
        // creciente.
        //
        // Sobre la base real del operador, agrupando por llamada: 76 llamadas del
        // shell guardadas como 1.102 filas —14,5 por llamada, la más larga 288—,
        // la entrada 9,4× y la salida 44,7× por encima de lo cobrado. Con el tope
        // de gasto colgando de esa cifra, el automático se apagaba antes de
        // tiempo por un número inventado.
        let tramas: Vec<_> = [(3, "Voy"), (17, " a"), (64, " mirar"), (128, " el registro.")]
            .iter()
            .map(|(salida, texto)| {
                json!({
                    "candidates": [{"content": {"parts": [{"text": texto}], "role": "model"}}],
                    "usageMetadata": {
                        "promptTokenCount": 1042,
                        "candidatesTokenCount": salida,
                        "totalTokenCount": 1042 + salida
                    }
                })
            })
            .collect();

        let r = recuentos(Provider::Gemini, &tramas);
        assert_eq!(r.len(), 1, "una llamada, un recuento — salían {}", r.len());
        assert_eq!(
            r[0],
            (1042, 128),
            "el acumulado final, no la suma de los acumulados (4168, 212)"
        );
    }

    #[test]
    fn anthropic_reparte_los_campos_y_el_relleno_de_salida_no_se_suma() {
        // `message_start` trae la entrada —los tres campos— y un `output_tokens`
        // de relleno que vale 1. `message_delta` trae la salida de verdad y no
        // repite la entrada. Sumando salían 1 + 140 de salida; cogiendo la
        // última se perdían los 2.075 de entrada enteros, que es lo que les
        // pasaba a `titles` y `suggest`, que asignan en vez de acumular.
        let tramas = vec![
            json!({"type": "message_start", "message": {"usage": {
                "input_tokens": 53,
                "cache_creation_input_tokens": 2022,
                "cache_read_input_tokens": 0,
                "output_tokens": 1
            }}}),
            json!({"type": "content_block_delta", "delta": {"text": "hola"}}),
            json!({"type": "message_delta", "usage": {"output_tokens": 140}}),
        ];

        let r = recuentos(Provider::Anthropic, &tramas);
        assert_eq!(r.len(), 1, "una llamada, un recuento");
        assert_eq!(r[0], (2075, 140), "entrada del start, salida del delta, sin el +1");
    }

    #[test]
    fn los_nulos_de_los_compatibles_ya_no_escriben_filas_de_ceros() {
        // Con `include_usage`, OpenAI mete `"usage": null` en cada trama de
        // texto. `usage()` lo lee como `(0, 0)` —no como «no hay»— así que cada
        // trozo emitía un `Usage(0, 0)` y el shell escribía una fila vacía en la
        // tabla de gasto por cada uno. El recuento de verdad llega al final.
        let tramas = vec![
            json!({"choices": [{"delta": {"content": "hola"}}], "usage": null}),
            json!({"choices": [{"delta": {"content": " mundo"}}], "usage": null}),
            json!({"choices": [], "usage": {"prompt_tokens": 120, "completion_tokens": 45}}),
        ];

        let r = recuentos(Provider::OpenAi, &tramas);
        assert_eq!(r.len(), 1, "una llamada, un recuento");
        assert_eq!(r[0], (120, 45));
    }

    #[test]
    fn un_flujo_que_se_corta_no_pierde_lo_que_ya_se_cobro() {
        // La razón por la que esto va en un `Drop` y no en una línea al final
        // del bucle: el bucle sale por cuatro sitios —parada, error de lectura,
        // receptor cerrado, final normal— y el proveedor cobra el flujo aunque
        // se corte. Aquí se simula la parada del operador soltando el guardia a
        // media secuencia.
        let (tx, rx) = std::sync::mpsc::channel();
        {
            let mut uso = UsoDelTurno::nuevo(&tx);
            uso.anota(usage(
                Provider::Gemini,
                &json!({"usageMetadata": {"promptTokenCount": 1042, "candidatesTokenCount": 17}}),
            ).unwrap());
            // Aquí el operador pulsa Detener: `stream` hace `return Ok(())`.
        }
        drop(tx);
        let r: Vec<_> = rx.into_iter().collect();
        assert!(
            matches!(r.as_slice(), [ChatEvent::Usage(u)] if u.entrada_total() == 1042 && u.salida == 17),
            "el corte tiene que dejar apuntado lo consumido: {r:?}"
        );
    }

    #[test]
    fn un_turno_sin_recuento_no_inventa_una_fila() {
        // Ollama no cobra y no manda uso; una llamada que falla antes de la
        // primera trama tampoco. Un `Usage(0, 0)` ahí es una fila en la tabla de
        // gasto que dice «esta llamada salió gratis», que no es lo mismo que «no
        // se sabe».
        assert!(recuentos(Provider::Anthropic, &[json!({"type": "ping"})]).is_empty());
        assert!(recuentos(Provider::OpenAi, &[json!({"usage": null})]).is_empty());
    }

    #[test]
    fn el_pensamiento_de_gemini_se_cobra_como_salida() {
        // `candidatesTokenCount` es solo lo que el modelo ESCRIBE. Lo que piensa
        // viaja en `thoughtsTokenCount` y Google lo factura como salida. En un
        // modelo que piensa siempre, apuntar solo lo primero dejaba la salida en
        // una fraccion de la factura — 128 de 1.028 en esta trama.
        let trama = json!({"usageMetadata": {
            "promptTokenCount": 1042,
            "candidatesTokenCount": 128,
            "thoughtsTokenCount": 900,
            "totalTokenCount": 2070
        }});
        assert_eq!(
            usage(Provider::Gemini, &trama),
            Some(Uso { entrada: 1042, salida: 1028, ..Uso::default() })
        );
        // Y un modelo que no piensa no manda el campo: cuenta como cero, no como
        // un fallo.
        let sin = json!({"usageMetadata": {"promptTokenCount": 7, "candidatesTokenCount": 2}});
        assert_eq!(
            usage(Provider::Gemini, &sin),
            Some(Uso { entrada: 7, salida: 2, ..Uso::default() })
        );
    }

    #[test]
    fn la_parada_se_mira_despues_de_anotar_el_uso() {
        // Mirada en la cabeza del bucle, una parada durante la espera del primer
        // byte tiraba la trama que despierta al hilo sin leerla — y en Anthropic
        // esa es el `message_start`, la que trae la entrada entera. El canal ya
        // se conservaba para cobrar, pero no llegaba nada que cobrar.
        //
        // Se mira el orden en el fuente porque reproducirlo pide un proveedor de
        // verdad y un clic a mitad de la espera.
        let fuente = include_str!("cloud.rs");
        let firma = "\nfn stream(";
        assert_eq!(fuente.matches(firma).count(), 1, "stream ya no esta donde se busca");
        let c = fuente.split(firma).nth(1).unwrap();
        let c = &c[..c.find("\nfn ").unwrap_or(c.len())];
        let bucle = c.find("for line in reader.lines() {").expect("ya no hay bucle de tramas");
        let c = &c[bucle..];
        let anota = c.find("uso.anota(u);").expect("ya no se anota el uso");
        let para = c.find("if stop.load(Ordering::Relaxed) {").expect("ya no se mira la parada");
        let texto = c.find("tx.send(ChatEvent::Token(t))").expect("ya no se manda texto");
        assert!(anota < para, "la parada se mira ANTES de anotar el uso de la trama");
        assert!(para < texto, "se manda texto antes de mirar si el operador paro");
    }

    #[test]
    fn fundir_coge_el_maximo_de_cada_campo_por_separado() {
        // Que es la propiedad de la que cuelgan las cuatro pruebas de arriba:
        // un campo que llega en una trama y el otro en otra acaban juntos, y
        // ninguno de los dos se suma consigo mismo.
        let u = |entrada, salida| Uso { entrada, salida, ..Uso::default() };
        assert_eq!(funde_uso(u(2075, 1), u(0, 140)), u(2075, 140));
        assert_eq!(funde_uso(u(1042, 17), u(1042, 128)), u(1042, 128));
        assert_eq!(funde_uso(u(120, 45), Uso::default()), u(120, 45));
        // ── Y LOS CAMPOS DE LA CACHE, QUE SOLO VIENEN UNA VEZ ──────────────
        //
        // Aqui esta la parte que no se ve leyendo el codigo: Anthropic manda los
        // tokens de cache en `message_start`, y su `message_delta` final puede
        // venir SIN ellos —dos de los tres ejemplos de su documentacion traen
        // solo `output_tokens`—. Quedandose con la ultima lectura, la lectura de
        // cache del turno desaparecia y se cobraba como entrada normal.
        let empieza = Uso { entrada: 53, cache_escritura: 0, cache_lectura: 2022, salida: 1 };
        let acaba = Uso { entrada: 0, cache_escritura: 0, cache_lectura: 0, salida: 140 };
        assert_eq!(
            funde_uso(empieza, acaba),
            Uso { entrada: 53, cache_escritura: 0, cache_lectura: 2022, salida: 140 },
            "la cache de `message_start` no sobrevive al `message_delta` final"
        );
    }
}

#[cfg(test)]
mod desbordamiento {
    use super::*;

    #[test]
    fn se_reconoce_en_cada_casa() {
        // Con la forma en que llega: `con_reintentos` antepone la etiqueta y el
        // código, y deja hasta 400 caracteres del cuerpo.
        for e in [
            r#"Anthropic respondió HTTP 400: {"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 214512 tokens > 200000 maximum"}}"#,
            r#"OpenAI respondió HTTP 400: {"error":{"message":"This model's maximum context length is 128000 tokens. However, your messages resulted in 131590 tokens.","code":"context_length_exceeded"}}"#,
            r#"NVIDIA respondió HTTP 400: {"detail":"This model's maximum context length is 4096 tokens. However, you requested 9211 tokens"}"#,
            r#"xAI respondió HTTP 400: {"error":"This model's maximum prompt length is 131072 but the request contains 140211 tokens."}"#,
            r#"Gemini respondió HTTP 400: {"error":{"code":400,"message":"The input token count (1100000) exceeds the maximum number of tokens allowed (1048576)."}}"#,
        ] {
            assert!(es_desbordamiento(e), "no se reconoce: {e}");
        }
    }

    #[test]
    fn otro_error_no_es_un_desbordamiento() {
        // Reintentar con menos historia un error que no es de tamaño esconde el
        // error de verdad detrás de un segundo intento igual de inútil.
        for e in [
            r#"Anthropic respondió HTTP 401: {"error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
            r#"OpenAI respondió HTTP 429 (tras 3 intentos): {"error":{"message":"Rate limit reached for gpt-5.6-sol"}}"#,
            r#"Gemini respondió HTTP 400: {"error":{"message":"Invalid value at 'contents[0].parts'"}}"#,
            "No se pudo llamar a DeepSeek: connection refused",
        ] {
            assert!(!es_desbordamiento(e), "se confunde con un desbordamiento: {e}");
        }
    }

    use crate::turns::Medidas;

    const NO_CABE: &str = r#"NVIDIA respondió HTTP 400: {"detail":"This model's maximum context length is 4096 tokens"}"#;

    /// Corre `con_reintento` con un proveedor de mentira que contesta, en cada
    /// intento, lo que diga `guion`. Devuelve lo que llegó y con qué medidas se
    /// lanzó cada intento.
    fn corre(guion: Vec<Vec<ChatEvent>>) -> (Vec<ChatEvent>, Vec<Medidas>) {
        let mut guion = guion.into_iter();
        let mut lanzados = Vec::new();
        let mut llegado = Vec::new();
        con_reintento(
            Medidas { historia: 20_000, ultimo: 10_000 },
            |m| {
                lanzados.push(m);
                guion.next().expect("se lanzo un intento de mas")
            },
            |ev| {
                llegado.push(ev);
                true
            },
            || false,
        );
        (llegado, lanzados)
    }

    #[test]
    fn si_no_cabe_se_reintenta_una_vez_con_la_mitad_y_sin_ensenar_el_error() {
        let (llegado, lanzados) = corre(vec![
            vec![ChatEvent::Error(NO_CABE.into()), ChatEvent::Done],
            vec![ChatEvent::Token("hola".into()), ChatEvent::Done],
        ]);
        assert_eq!(lanzados, [Medidas { historia: 20_000, ultimo: 10_000 }, Medidas { historia: 10_000, ultimo: 5_000 }]);
        // Ni el error ni el `Done` del intento fallido: el operador vería un
        // error y detrás la respuesta, y el shell cerraría el turno en el
        // primer `Done`.
        assert_eq!(llegado, [ChatEvent::Token("hola".into()), ChatEvent::Done]);
    }

    #[test]
    fn el_reintento_es_uno_y_su_error_si_llega() {
        let (llegado, lanzados) = corre(vec![
            vec![ChatEvent::Error(NO_CABE.into()), ChatEvent::Done],
            vec![ChatEvent::Error(NO_CABE.into()), ChatEvent::Done],
        ]);
        assert_eq!(lanzados.len(), 2);
        assert_eq!(llegado, [ChatEvent::Error(NO_CABE.into()), ChatEvent::Done]);
    }

    #[test]
    fn despues_de_detener_no_sale_el_reintento() {
        // El interruptor del proveedor se mira entre trama y trama: un segundo
        // intento lanzado tras Detener se manda y se paga entero. Y el `Done`
        // tragado sale, que es lo que cierra el turno en la interfaz.
        let mut lanzados = 0;
        let mut llegado = Vec::new();
        con_reintento(
            Medidas { historia: 20_000, ultimo: 10_000 },
            |_| {
                lanzados += 1;
                vec![ChatEvent::Error(NO_CABE.into()), ChatEvent::Done]
            },
            |ev| {
                llegado.push(ev);
                true
            },
            || true,
        );
        assert_eq!(lanzados, 1, "se pago una segunda peticion despues de Detener");
        assert_eq!(llegado, [ChatEvent::Done]);
    }

    #[test]
    fn otro_error_llega_sin_reintentar() {
        let e = "OpenAI respondió HTTP 401: invalid api key".to_string();
        let (llegado, lanzados) = corre(vec![vec![ChatEvent::Error(e.clone()), ChatEvent::Done]]);
        assert_eq!(lanzados.len(), 1);
        assert_eq!(llegado, [ChatEvent::Error(e), ChatEvent::Done]);
    }

    #[test]
    fn la_ventana_de_un_modelo_local_se_le_pregunta_a_ollama_y_la_de_la_nube_no() {
        assert_eq!(ventana_de_con("qwen3:4b", |_| Some(40_960)), Some(40_960));
        assert_eq!(ventana_de_con("qwen3:4b", |_| None), None);
        // A la nube no se le pregunta a Ollama: la ventana es la de su ficha.
        assert_eq!(ventana_de_con("claude-opus-5::high", |_| panic!("a Ollama no")), Some(1_000_000));
        assert_eq!(ventana_de_con("openai/gpt-oss-20b", |_| panic!("a Ollama no")), Some(131_072));
    }

    #[test]
    fn lo_que_cuenta_el_proveedor_ensena_la_densidad_del_modelo() {
        // Un texto que sale a 0,8 caracteres por token. La primera petición se
        // mide a 1,25 y el recuento lo desmiente; la segunda cuenta con él.
        let modelo = "prueba-calibracion-cjk";
        let conv = vec![Turn::orden("字".repeat(30_000))];
        let sistema = "s".repeat(2_000);
        let mut mandados = Vec::new();
        for _ in 0..2 {
            manda_ajustado_con(
                modelo,
                Some(32_768),
                &sistema,
                &conv,
                |t| {
                    let chars: usize = t.iter().map(|x| x.text.chars().count()).sum();
                    mandados.push(chars);
                    vec![
                        ChatEvent::Usage(Uso {
                            entrada: (chars * 10 / 8) as u32,
                            salida: 5,
                            ..Uso::default()
                        }),
                        ChatEvent::Done,
                    ]
                },
                |_| true,
                || false,
            );
        }
        assert!(mandados[1] < mandados[0], "{mandados:?}");
        // Y lo segundo, contado a 0,8, cabe con su reserva.
        assert!(mandados[1] * 10 / 8 + 4_096 <= 32_768, "{mandados:?}");
    }

    #[test]
    fn el_informe_del_contexto_llega_antes_que_lo_que_diga_el_proveedor() {
        // Quien pinta el turno tiene que poder decirlo desde el primer momento, y
        // sobre todo si el turno acaba en un error: la medida es de lo que se
        // INTENTÓ mandar, así que sigue valiendo.
        let conv = vec![Turn::orden("x".repeat(80_000))];
        let mut llegado = Vec::new();
        manda_ajustado_con(
            "prueba-informe",
            Some(32_768),
            "sistema",
            &conv,
            |_| vec![ChatEvent::Token("hola".into()), ChatEvent::Done],
            |ev| {
                llegado.push(ev);
                true
            },
            || false,
        );
        match llegado.first() {
            Some(ChatEvent::Contexto(r)) => {
                assert!(r.ultimo_recortado, "un turno de 80.000 en una ventana de 32K no se recortó");
                assert_eq!(r.ventana, Some(32_768));
                assert!(r.porcentaje().is_some_and(|p| p > 0 && p <= 100), "{:?}", r.porcentaje());
            }
            otro => panic!("el informe no llegó primero: {otro:?}"),
        }
        assert!(matches!(llegado.get(1), Some(ChatEvent::Token(_))), "{llegado:?}");
        // Uno por intento y no uno por evento: el shell escribiría una medida por
        // token.
        assert_eq!(
            llegado.iter().filter(|e| matches!(e, ChatEvent::Contexto(_))).count(),
            1,
            "{llegado:?}"
        );
    }

    #[test]
    fn de_una_peticion_con_imagenes_no_se_aprende() {
        // Una captura son cientos o miles de tokens que no salen de ningún
        // carácter: creerse ese recuento daría una densidad de texto absurda y
        // dejaría al modelo sin historia el resto de la sesión.
        let modelo = "prueba-calibracion-imagen";
        let mut orden = Turn::orden("que se ve en esta captura?".repeat(100));
        orden.images.push(crate::turns::Image { media_type: "image/png".into(), b64: "iVBORw0KGgo=".into() });
        manda_ajustado_con(
            modelo,
            Some(32_768),
            "sistema",
            &[orden],
            |_| vec![ChatEvent::Usage(Uso { entrada: 50_000, salida: 5, ..Uso::default() }), ChatEvent::Done],
            |_| true,
            || false,
        );
        assert_eq!(
            crate::turns::Medidas::para_modelo(modelo, Some(32_768), 8_610),
            crate::turns::Medidas::para(Some(32_768), 8_610)
        );
    }

    #[test]
    fn despues_de_hablar_no_se_reintenta() {
        // Un error a media respuesta no es de tamaño —el tamaño se decide antes
        // de la primera palabra— y reintentar duplicaría lo ya escrito.
        let (llegado, lanzados) =
            corre(vec![vec![ChatEvent::Token("a".into()), ChatEvent::Error(NO_CABE.into()), ChatEvent::Done]]);
        assert_eq!(lanzados.len(), 1);
        assert_eq!(llegado.len(), 3);
    }
}
