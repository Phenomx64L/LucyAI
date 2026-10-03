//! Chat con Ollama local — el primer "Lucy responde de verdad" del shell nativo.
//!
//! Sin secretos (Ollama local, no requiere API key), sin tokio: HTTP bloqueante
//! en un hilo de fondo que empuja tokens por un canal `mpsc` (el mismo patrón que
//! el PTY). Tauri-free: forma parte del corazón compartido `lucy-core`.

use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Receiver};
use std::thread;

const OLLAMA: &str = "http://localhost:11434";

/// Lo que Ollama da si nadie le dice nada, y lo que hace falta como mínimo.
///
/// El servidor sirve 4096 tokens de contexto por defecto. Todo lo que no quepa
/// **se descarta sin avisar y por el principio**, que es justo donde vive el
/// mensaje de sistema.
const CTX_MINIMO: u32 = 4_096;

/// El techo: lo que da la aplicación de escritorio de Ollama.
///
/// ── NO PUEDE QUEDARSE POR DEBAJO DE LO QUE EL SERVIDOR YA DABA ──────────────
///
/// Antes de mandar `num_ctx`, el contexto lo decidía el servidor: 4096 en un
/// `ollama serve` pelado, 262144 en la aplicación de escritorio. Mandarlo es
/// PISAR ese valor, así que un techo por debajo de 262144 recorta, en la
/// aplicación de escritorio, peticiones que antes cabían enteras — la regresión
/// pura que este arreglo no podía tener.
///
/// Estuvo en 32768 y luego en 65536, las dos veces razonando que «cubre el caso
/// peor de Lucy: el prompt de sistema más `turns::MAX_HISTORY_CHARS`». No hay
/// tal caso peor: `fit` deja entrar ENTERO el primer bloque —lo que el operador
/// acaba de escribir— aunque pase del tope de historia, y el cuadro de entrada
/// no tiene límite. Un log de 150.000 caracteres pegado en el chat cabía en la
/// aplicación de escritorio y con el techo en 65536 perdía el sistema.
///
/// Pedir mucho no rompe nada: **Ollama recorta al máximo del propio modelo** —
/// medido con `/api/ps` sobre `qwen3:0.6b`, que tiene 40.960: pedirle 65536 lo
/// carga con 40.960, y pedirle 131072 también. Nunca da error. Y como se pide
/// por petición, un turno corto sigue pidiendo 4096: el techo solo lo toca un
/// turno que de verdad lo necesita.
const CTX_MAXIMO: u32 = 262_144;

/// Lo que ocupa una imagen en el contexto de un modelo local, en tokens.
///
/// NO SE MIDE POR SU BASE64, que no tiene nada que ver: una captura de 200 KB
/// son 266.722 caracteres de base64 y llevaba el contexto al techo por una
/// imagen. Tampoco por `turns::IMAGE_COST_CHARS`, que son 6.000 CARACTERES de
/// presupuesto de historia y aquí, a un token por carácter, contaría 6.000
/// tokens. Los modelos de visión de Ollama gastan de 256 (`gemma3`) a 576
/// (`llava`) y algo más de mil en los que escalan con la resolución; dos mil es
/// el techo holgado de una captura de pantalla.
const TOKENS_POR_IMAGEN: usize = 2_000;

/// Lo que se reserva para lo que el modelo va a ESCRIBIR. El contexto lo
/// comparten el prompt y la respuesta, y llenarlo entero con la pregunta deja al
/// modelo sin sitio para contestar.
const RESERVA_DE_SALIDA: u32 = 2_048;

/// Cuánto contexto pedirle a Ollama para una petición de `chars` caracteres.
///
/// ── EL FALLO QUE ESTO CIERRA ─────────────────────────────────────────────────
///
/// No se mandaba `num_ctx`, así que Ollama servía sus 4096 por defecto y
/// **tiraba el mensaje de sistema** en cuanto la conversación crecía. Medido
/// contra el Ollama de esta máquina con una petición del tamaño real de Lucy
/// —sistema de 12.255 caracteres más 47.538 de historia—, preguntándole al
/// modelo por una palabra puesta en la PRIMERA línea del sistema:
///
/// ```text
/// num_ctx=4096   → "El término de identificación depende de…"   la ha perdido
/// num_ctx=32768  → "AZAFRAN-9021"                               la conserva
/// ```
///
/// Repetido tres veces con claves distintas y en los dos órdenes. En ese estado
/// Lucy no sabe que puede ejecutar nada: las instrucciones de `<TOOL>` y
/// `<EXECUTE>` viven en el sistema, y sin ellas se queda charlando.
///
/// AQUÍ NO SE VEÍA, y ése es el motivo de que llegara hasta hoy: la aplicación
/// de escritorio de Ollama arranca el servidor con `OLLAMA_CONTEXT_LENGTH` en
/// 262144. Quien la usa nunca lo sufre; quien levanta `ollama serve` a mano, en
/// un servidor sin escritorio —que es media administración de sistemas—, lo
/// sufre siempre y sin un solo mensaje de error.
///
/// ── POR QUÉ POR PETICIÓN Y NO UN NÚMERO FIJO ─────────────────────────────────
///
/// Porque el contexto se paga en memoria aunque no se use, y porque cambiar de
/// `num_ctx` **obliga a Ollama a recargar el modelo** (comprobado con
/// `/api/ps`). Se redondea a potencias de dos para que el valor cambie pocas
/// veces: una conversación va creciendo y sube de escalón dos o tres veces en
/// toda su vida, en vez de pedir un número distinto en cada turno y recargar el
/// modelo en cada uno.
///
/// El suelo son los 4096 de siempre, así que un turno corto pide exactamente lo
/// que pedía antes y no cuesta ni un byte de más.
///
/// ── UN TOKEN POR CARÁCTER, Y NO DOS ─────────────────────────────────────────
///
/// Aquí se dividía por 2, justificado con UNA medición de 2,18 caracteres por
/// token sobre un sistema en español. El material de Lucy no es ése. Medido
/// después contra tres tokenizadores —`qwen3`, `mistral`, `deepseek-r1`— sobre
/// lo que un SysAdmin pega de verdad:
///
/// ```text
/// netstat -ano        1,54 c/t
/// Get-FileHash        1,50 c/t
/// eventos con hex     1,65–1,71 c/t
/// prosa en español    4,0–4,1 c/t
/// ```
///
/// Dividiendo por 2, un volcado numérico se quedaba un 25 % corto, y quedarse
/// corto no da error: da un sistema recortado. Así que no se divide. Con el
/// peor caso medido en 1,50, contar un token por carácter deja un 50 % de
/// margen, y el redondeo a potencias de dos pone el resto. En prosa pide de
/// más —cuatro veces—, y eso cuesta memoria y no respuestas.
pub fn num_ctx(chars: usize) -> u32 {
    // Saturado y no con `as`: un `usize` de 64 bits truncado a `u32` daría la
    // vuelta y pediría un contexto ridículo justo con la entrada más grande.
    let tokens = u32::try_from(chars).unwrap_or(u32::MAX);
    let necesario = tokens.saturating_add(RESERVA_DE_SALIDA);
    let mut ctx = CTX_MINIMO;
    while ctx < necesario && ctx < CTX_MAXIMO {
        ctx *= 2;
    }
    ctx.min(CTX_MAXIMO)
}

/// La ventana de un modelo de Ollama, en tokens, leída del propio modelo.
///
/// De `/api/show`, que la trae en `model_info` con el prefijo de la
/// ARQUITECTURA y no del nombre: `qwen3.context_length` para qwen3, pero
/// `llama.context_length` para mistral y `qwen2.context_length` para
/// deepseek-r1:1.5b — medido contra el Ollama 0.34.2 de esta máquina. Una clave
/// fija fallaría con la mitad de los modelos.
///
/// Se guarda por modelo, y SOLO si se supo: un Ollama que no contestó una vez
/// no puede dejar el modelo en «no se sabe» el resto de la sesión.
pub fn ventana_ollama(modelo: &str) -> Option<u32> {
    ventana_ollama_con(modelo, || {
        ureq::post(&format!("{OLLAMA}/api/show"))
            .set("content-type", "application/json")
            .timeout(std::time::Duration::from_secs(5))
            .send_string(&serde_json::json!({ "model": modelo }).to_string())
            .ok()
            .and_then(|r| r.into_string().ok())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    })
}

/// Igual, con la consulta inyectada: la caché se prueba sin un Ollama.
pub(crate) fn ventana_ollama_con(
    modelo: &str,
    pide: impl FnOnce() -> Option<serde_json::Value>,
) -> Option<u32> {
    static SABIDAS: std::sync::Mutex<Option<std::collections::HashMap<String, u32>>> =
        std::sync::Mutex::new(None);
    if let Some(v) = SABIDAS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(modelo)) {
        return Some(*v);
    }
    let v = pide().and_then(|j| ventana_de_show(&j))?;
    SABIDAS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(std::collections::HashMap::new)
        .insert(modelo.to_string(), v);
    Some(v)
}

/// La ventana, sacada de lo que devuelve `/api/show`. Aparte para probarla con
/// las respuestas de verdad.
pub fn ventana_de_show(j: &serde_json::Value) -> Option<u32> {
    j.get("model_info")?
        .as_object()?
        .iter()
        .find(|(k, _)| k.ends_with(".context_length"))
        .and_then(|(_, v)| v.as_u64())
        .map(|n| n.min(u64::from(u32::MAX)) as u32)
}

/// Lo que ya se le ha pedido a cada modelo en este proceso.
static CTX_PEDIDO: std::sync::Mutex<Option<std::collections::HashMap<String, u32>>> =
    std::sync::Mutex::new(None);

/// El contexto para una petición a `modelo`, que **nunca baja** dentro del
/// proceso. Es lo que llama todo el que habla con Ollama.
///
/// ── CAMBIAR DE `num_ctx` RECARGA EL MODELO ─────────────────────────────────
///
/// Medido con `/api/ps`. Y con un solo modelo local, el chat y los trabajos de
/// fondo —títulos, atajos, destilación, avisos— se turnan sobre él: el chat
/// pedía 32768 y el título de después 4096, así que cada turno recargaba el
/// modelo dos veces. Antes de mandar `num_ctx` eso no pasaba —todos usaban el
/// mismo valor del servidor—, así que era una regresión de este arreglo, y
/// `titles` ni siquiera lo mandaba.
///
/// Quedándose con el mayor, cada modelo sube de escalón unas pocas veces en
/// toda la sesión y después ya no se recarga por esto. Lo que cuesta es
/// memoria: tras un turno grande, el modelo se queda cargado grande. Es el
/// mismo trato que la aplicación de escritorio da siempre, y a cambio de una
/// recarga menos por turno.
pub fn num_ctx_para(modelo: &str, chars: usize) -> u32 {
    // CON LA DENSIDAD DE ESE MODELO, si ya se le vio algo más denso que un token
    // por carácter. `num_ctx` cuenta uno por carácter, que sobra para el español
    // y para un volcado de PowerShell —1,5 caracteres por token— y NO llega para
    // el chino ni un bloque de base64: ahí el prompt tiene más tokens que
    // caracteres, y lo que se pide de menos Ollama lo recorta sin decirlo. Ver
    // `turns::densidad`, que solo baja de 1,25 cuando un recuento lo demuestra.
    let cpt = crate::turns::densidad(modelo).min(1_000);
    let hace_falta = num_ctx(chars * 1_000 / cpt);
    let mut g = CTX_PEDIDO.lock().unwrap_or_else(|e| e.into_inner());
    let pedido = g.get_or_insert_with(std::collections::HashMap::new);
    let ya = pedido.get(modelo).copied().unwrap_or(0);
    let va = hace_falta.max(ya);
    pedido.insert(modelo.to_string(), va);
    va
}

/// Los tokens que Ollama dice haber gastado, sacados de una respuesta suya sin
/// streaming: `(entrada, salida)`.
///
/// LO QUE TIRABAN TRES MÓDULOS. `titles`, `suggest` e `insights` hacen el mismo
/// `POST /api/chat` con `stream: false`, leen `message.content` y descartan el
/// resto — y en ese resto vienen los dos recuentos. Los tres devolvían
/// `(texto, 0, 0)` a pelo, así que el contador de gasto no veía pasar ni un token
/// del modelo local: en la pantalla de coste, «no cuesta dinero» y «no se está
/// midiendo» se leían igual.
///
/// En dinero da lo mismo —Ollama es gratis— pero en trabajo no: cuántos tokens
/// mastica el modelo local para poner títulos y destilar patrones es la única
/// forma de decidir si compensa tenerlo encendido.
///
/// CERO SI NO VIENEN, y eso es correcto aquí y no una pérdida disfrazada:
/// `usage::apunta` descarta la fila que no gastó nada, así que una versión de
/// Ollama que no mande los recuentos deja de escribir filas en vez de escribir
/// ceros que ensuciarían la media.
pub(crate) fn tokens_ollama(json: &serde_json::Value) -> crate::cloud::Uso {
    let n = |k: &str| json.get(k).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    // `prompt_eval_count` ES EL PROMPT ENTERO, con la parte reutilizada dentro:
    // medido en 0.34.2 repitiendo la misma petición, da 46 las dos veces, con
    // `prompt_eval_cached_count` en 7 y luego en 45. Así que lo evaluado de
    // verdad es la resta, y lo reutilizado se apunta aparte: en dinero da igual
    // —Ollama es gratis— pero es la única forma de ver cuánto trabajo se ahorra
    // el equipo del operador.
    let cacheada = n("prompt_eval_cached_count");
    crate::cloud::Uso {
        entrada: n("prompt_eval_count").saturating_sub(cacheada),
        cache_lectura: cacheada,
        cache_escritura: 0,
        salida: n("eval_count"),
    }
}

#[derive(Debug, PartialEq)]
pub enum ChatEvent {
    Token(String),
    /// Lo que el proveedor dice haber cobrado, con la caché aparte. Ver
    /// `cloud::Uso`.
    ///
    /// Llega al final y solo si el proveedor los manda. Es un evento y no un
    /// campo de `Done` porque no todos los mandan, y un `Done` que llevara
    /// ceros obligatorios haría indistinguible "no lo dijo" de "salió gratis".
    Usage(crate::cloud::Uso),
    /// Lo que se le mandó y lo que se quedó fuera, medido justo antes de mandar.
    ///
    /// NO VIENE DEL PROVEEDOR: lo calcula Lucy. Va por el mismo canal porque llega
    /// en el mismo momento y a la misma pestaña, y quien lo consume es el que
    /// pinta el turno. Ver `turns::Recorte`.
    Contexto(crate::turns::Recorte),
    /// Qué secciones llevaba el prompt de sistema y cuánto pesaba cada una.
    ///
    /// Por el mismo canal y por la misma razón que `Contexto`: lo calcula Lucy, no
    /// el proveedor, y llega en el mismo momento y a la misma pestaña. Se emite
    /// ANTES del primer token, así que un turno que muera en un error deja igual la
    /// medida de lo que se intentó mandar.
    ///
    /// NO LLEVA EL TEXTO del prompt: ver `prompt::Trozo`. Lo que viaja son nombres
    /// y tamaños, que es lo que el operador no podía ver de ninguna forma.
    Prompt(crate::prompt::Informe),
    /// La respuesta acabó por un motivo que NO es «terminé de hablar».
    ///
    /// ── LA PIEZA QUE FALTABA, Y SE CALCULABA DESDE SIEMPRE ──────────────────
    ///
    /// `cloud::stop_reason` sabe leer el motivo de las cuatro casas y descarta el
    /// final normal —`stop`, `end_turn`— para no dar explicaciones donde no hay
    /// nada que explicar. Pero el motivo solo se usaba cuando NO había llegado
    /// texto: si el modelo escribía media respuesta y se cortaba en el tope de
    /// salida, el motivo se tiraba y la respuesta se leía como terminada.
    ///
    /// Y esto no es solo el tope. Cubre también `content_filter`, `SAFETY`,
    /// `RECITATION` y `refusal`: todos los finales en los que lo que hay en
    /// pantalla NO es lo que el modelo iba a decir. Callarlos deja al operador
    /// creyendo que Lucy contestó eso.
    Corte(String),
    /// Una lectura que Lucy pidió por el canal NATIVO y que ya se cumplió.
    ///
    /// ── POR QUÉ LLEGA AL SHELL SI EL MODELO YA LA TIENE ─────────────────────
    ///
    /// Una llamada nativa se resuelve DENTRO de la petición: el resultado vuelve
    /// atado a la llamada y el modelo sigue hablando sin gastar un turno. Eso
    /// dejaría al operador leyendo una respuesta que cita un fichero que nadie le
    /// enseñó, y es justo lo que el carril de Trace existe para evitar.
    ///
    /// Y hay una segunda razón, menos visible: el sobre que viaja aquí es el que
    /// el shell apunta en la conversación, así que el turno SIGUIENTE ve la
    /// lectura igual que la ve hoy con las etiquetas. La historia no cambia de
    /// forma — solo el canal de ida. Ver `cloud::stream`.
    Herramienta(crate::tools::Cumplida),
    Done,
    Error(String),
}

/// Lo que sale de una trama del streaming de Ollama: el trozo de texto y, en la
/// última, el recuento y el final.
///
/// EL RECUENTO VENÍA Y SE TIRABA. La última trama trae `prompt_eval_count` y
/// `eval_count`, igual que la respuesta sin streaming que ya leen `titles` y
/// compañía; el chat, que es por donde más tokens pasan, era el único que no la
/// miraba, y el contador de la pestaña no veía un token del modelo local.
///
/// `prompt_eval_count` es el prompt ENTERO y no solo lo que faltaba por
/// evaluar: medido en 0.34.2 repitiendo la misma petición, da 46 las dos
/// veces, con `prompt_eval_cached_count` en 7 y luego en 45. Por eso sirve para
/// aprender la densidad del modelo aunque Ollama reutilice su caché.
fn trama_ollama(v: &serde_json::Value) -> Vec<ChatEvent> {
    let mut evs = Vec::new();
    if let Some(tok) = v.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_str()) {
        if !tok.is_empty() {
            evs.push(ChatEvent::Token(tok.to_string()));
        }
    }
    if v.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
        let u = tokens_ollama(v);
        if !u.vacio() {
            evs.push(ChatEvent::Usage(u));
        }
        evs.push(ChatEvent::Done);
    }
    evs
}

/// Lanza un turno de chat en STREAMING. Devuelve un `Receiver` que el GUI drena
/// por frame. El hilo hace `POST /api/chat` (stream) y parsea el NDJSON de Ollama
/// token a token.
pub fn start_ollama(
    model: String,
    turns: Vec<crate::turns::Turn>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Receiver<ChatEvent> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        // Ollama habla el mismo dialecto que OpenAI: sistema, usuario y
        // asistente dentro de la misma lista.
        let msgs: Vec<serde_json::Value> = turns
            .iter()
            .map(|t| {
                let mut m = serde_json::json!({
                    "role": match t.who {
                        crate::turns::Who::System => "system",
                        crate::turns::Who::Assistant => "assistant",
                        crate::turns::Who::User => "user",
                    },
                    "content": t.text,
                });
                // Ollama sí las quiere en un campo aparte y sin tipo MIME: una
                // lista de base64 pelados. Un modelo local sin visión ignora el
                // campo, que no es lo ideal pero es mejor que el silencio de no
                // mandarlo — con `llava` o `gemma3` funciona tal cual.
                if !t.images.is_empty() {
                    m["images"] = serde_json::Value::Array(
                        t.images.iter().map(|i| serde_json::json!(i.b64)).collect(),
                    );
                }
                m
            })
            .collect();
        // ── SE MIDE SOBRE LOS TURNOS, NO SOBRE EL JSON ──────────────────────
        //
        // Contarlo sobre `msgs` ya serializados parecía lo más fiel —«lo que de
        // verdad va a viajar»— y es justo lo que lo rompía: ahí las imágenes
        // están en base64, y el base64 no tiene NADA que ver con lo que la
        // imagen ocupa en el contexto del modelo.
        //
        // Medido: una captura de 200 KB da 266.722 caracteres de mensaje, o sea
        // 133.361 tokens estimados, o sea el techo. **Cualquier captura
        // adjunta fijaba `num_ctx` en 32768** — recargando el modelo y pidiendo
        // 4,31 GB por una imagen que en tokens de visión vale unos mil.
        //
        // Se cuenta el texto tal cual y cada imagen por lo que gasta en tokens
        // de visión. Ver `TOKENS_POR_IMAGEN`.
        let tamano: usize = turns
            .iter()
            .map(|t| t.text.chars().count() + t.images.len() * TOKENS_POR_IMAGEN)
            .sum();
        let body = serde_json::json!({
            "model": model,
            "messages": msgs,
            "stream": true,
            // SIN ESTO, Ollama sirve 4096 y tira el sistema por el principio.
            // Ver `num_ctx`: está medido contra un Ollama de verdad.
            "options": { "num_ctx": num_ctx_para(&model, tamano) },
        });
        let resp = match ureq::post(&format!("{OLLAMA}/api/chat"))
            .set("content-type", "application/json")
            .send_string(&body.to_string())
        {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(ChatEvent::Error(format!(
                    "Ollama inalcanzable en {OLLAMA} — ¿está corriendo? · {e}"
                )));
                return;
            }
        };
        let reader = BufReader::new(resp.into_reader());
        for line in reader.lines() {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                for ev in trama_ollama(&v) {
                    let fin = ev == ChatEvent::Done;
                    let _ = tx.send(ev);
                    if fin {
                        return;
                    }
                }
            }
        }
        let _ = tx.send(ChatEvent::Done);
    });
    rx
}

/// Modelos instalados en Ollama (`GET /api/tags`). Bloqueante y rápido; devuelve
/// vacío si Ollama no responde.
pub fn list_models() -> Vec<String> {
    // CON PLAZO, porque sin él ureq solo limita el CONNECT. Un Ollama que acepta
    // la conexión y se queda callado —cargando un modelo de 7B en una máquina
    // corta de RAM— dejaba esta llamada esperando indefinidamente, y quien la
    // hace es el botón de redetectar, que corre en el hilo que pinta.
    let resp = match ureq::get(&format!("{OLLAMA}/api/tags"))
        .timeout(std::time::Duration::from_secs(4))
        .call()
    {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    let text = match resp.into_string() {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    v.get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los recuentos que Ollama manda y tres módulos tiraban.
    ///
    /// `titles`, `suggest` e `insights` hacen el mismo `POST /api/chat` sin
    /// streaming, leen `message.content` y descartaban el resto — y en ese resto
    /// vienen los dos contadores. Los tres devolvían `(texto, 0, 0)` a pelo, así
    /// que los cubos `titulo`, `chips` y `reflexion` de la pantalla de coste no
    /// se llenaban NUNCA mientras hubiera un modelo local instalado, que es el
    /// caso por defecto porque `elige` lo prefiere. Y ahí «no cuesta dinero» y
    /// «no se está midiendo» se leían exactamente igual.
    #[test]
    fn se_leen_los_tokens_de_una_respuesta_de_ollama() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"model":"qwen3:0.6b",
                "message":{"role":"assistant","content":"Servicios detenidos"},
                "done":true,
                "prompt_eval_count":412,
                "eval_count":37}"#,
        )
        .expect("json");
        assert_eq!(
            tokens_ollama(&json),
            crate::cloud::Uso { entrada: 412, cache_lectura: 0, cache_escritura: 0, salida: 37 }
        );
    }

    #[test]
    fn lo_que_ollama_reutilizo_de_su_cache_se_apunta_aparte() {
        // Medido en 0.34.2: la misma peticion dos veces da `prompt_eval_count`
        // 46 las dos, y `prompt_eval_cached_count` 7 y luego 45. Asi que el
        // primero es el prompt ENTERO y lo evaluado de verdad es la resta. En
        // dinero da igual —es local— pero es lo unico que dice cuanto trabajo se
        // ahorra el equipo.
        let json: serde_json::Value = serde_json::from_str(
            r#"{"message":{"content":"ola"},"done":true,
                "prompt_eval_count":46,"prompt_eval_cached_count":45,"eval_count":308}"#,
        )
        .expect("json");
        let u = tokens_ollama(&json);
        assert_eq!(u.entrada, 1, "lo evaluado de verdad");
        assert_eq!(u.cache_lectura, 45);
        assert_eq!(u.entrada_total(), 46, "el prompt entero sigue siendo el que era");
        assert_eq!(u.salida, 308);
    }

    #[test]
    fn una_respuesta_sin_recuentos_da_cero_y_no_revienta() {
        // Es correcto y no una pérdida disfrazada: `usage::apunta` descarta la
        // fila que no gastó nada, así que una versión de Ollama que no los mande
        // deja de escribir filas en vez de escribir ceros que hundirían la
        // media de tokens por llamada.
        let mudo: serde_json::Value =
            serde_json::from_str(r#"{"message":{"content":"algo"},"done":true}"#).expect("json");
        assert!(tokens_ollama(&mudo).vacio());

        // Y un valor que no es un número tampoco: el JSON viene de fuera.
        let raro: serde_json::Value =
            serde_json::from_str(r#"{"prompt_eval_count":"muchos","eval_count":null}"#)
                .expect("json");
        assert!(tokens_ollama(&raro).vacio());
    }
}

#[cfg(test)]
mod el_contexto_que_se_le_pide_a_ollama {
    use super::*;

    #[test]
    fn un_turno_corto_pide_lo_de_siempre() {
        // El suelo son los 4096 del servidor. Un "hola" tiene que costar
        // exactamente lo que costaba: en `qwen3:0.6b` la diferencia entre 4096 y
        // 32768 son 0,93 GB contra 4,31 GB de memoria, y cobrarle eso a quien
        // escribe una linea seria cambiar un fallo por otro.
        assert_eq!(num_ctx(0), 4_096);
        assert_eq!(num_ctx(200), 4_096);
        // Con la reserva de salida, caben 2.048 caracteres a un token cada uno.
        assert_eq!(num_ctx(2_048), 4_096);
        assert_eq!(num_ctx(2_049), 8_192);
    }

    #[test]
    fn el_caso_peor_de_lucy_cabe_entero() {
        // `MAX_HISTORY_CHARS` mas un prompt de sistema holgado. Si esto no
        // cupiera, el tope de historia seria decorativo: el recorte lo haria
        // Ollama despues, en silencio y por el principio.
        let peor = crate::turns::MAX_HISTORY_CHARS + 14_000;
        let ctx = num_ctx(peor);
        assert!(ctx as usize >= peor, "se pide {ctx} para {peor} caracteres — no caben");
        assert!(ctx <= CTX_MAXIMO);
    }

    #[test]
    fn se_sube_por_escalones_y_no_en_cada_turno() {
        // Cambiar de `num_ctx` obliga a Ollama a RECARGAR el modelo — comprobado
        // con /api/ps. Con un numero exacto por peticion, cada turno de una
        // conversacion que crece recargaria el modelo. Con potencias de dos, una
        // conversacion sube de escalon dos o tres veces en toda su vida.
        let escalones: std::collections::BTreeSet<u32> =
            (0..60).map(|i| num_ctx(i * 1_000)).collect();
        // Cinco: 4096, 8192, 16384, 32768 y 65536. Un valor por escalon, y no
        // uno por turno, que es lo que se evita.
        assert!(
            escalones.len() <= 5,
            "demasiados valores distintos en 60 KB de conversacion: {escalones:?}"
        );
        for e in &escalones {
            assert!(e.is_power_of_two(), "{e} no es potencia de dos");
        }
    }

    #[test]
    fn nunca_pide_menos_de_un_token_por_caracter_hasta_el_techo() {
        // El suelo medido son 1,50 caracteres por token —Get-FileHash, en tres
        // tokenizadores—. Pedir al menos uno por caracter es lo que garantiza que
        // un volcado numerico no deja el sistema fuera. Por debajo del techo
        // tiene que cumplirse SIEMPRE, no solo en los escalones.
        for chars in (0..200_000).step_by(997) {
            let c = num_ctx(chars) as usize;
            assert!(
                c >= chars + RESERVA_DE_SALIDA as usize || c == CTX_MAXIMO as usize,
                "{chars} caracteres piden solo {c}"
            );
        }
    }

    #[test]
    fn el_techo_no_baja_de_lo_que_da_la_app_de_escritorio() {
        // Mandar `num_ctx` PISA el valor del servidor. Un techo por debajo de los
        // 262144 de la aplicacion de escritorio recortaria alli peticiones que
        // antes cabian enteras. En `const`: bajarlo no compila, que es mas
        // dificil de saltarse que una prueba en rojo.
        const _: () = assert!(CTX_MAXIMO >= 262_144, "el techo recorta por debajo de la app");
        // Y un `usize` enorme no da la vuelta al pasar a `u32`.
        assert_eq!(num_ctx(usize::MAX), CTX_MAXIMO);
    }

    #[test]
    fn el_contexto_de_un_modelo_nunca_baja_en_el_proceso() {
        // Cambiar de `num_ctx` recarga el modelo, y el chat y los trabajos de
        // fondo se turnan sobre el mismo. Con valores que suben y bajan, cada
        // turno lo recargaba dos veces.
        let m = "modelo-de-prueba-que-solo-sube";
        assert_eq!(num_ctx_para(m, 100), 4_096);
        assert_eq!(num_ctx_para(m, 20_000), 32_768, "no sube cuando hace falta");
        assert_eq!(num_ctx_para(m, 100), 32_768, "ha bajado: la siguiente peticion recarga");
        // Y es por modelo: otro sigue en lo suyo.
        assert_eq!(num_ctx_para("otro-modelo-de-prueba", 100), 4_096);
    }

    /// El codigo de produccion de un fichero: sin modulos de prueba ni
    /// comentarios. Los comentarios de esta casa nombran justo lo que se
    /// prohibe, y las pruebas citan lo que buscan.
    fn produccion(fuente: &str) -> String {
        let mut s = String::new();
        let mut resto = fuente;
        while let Some(i) = resto.find("\n#[cfg(test)]\nmod ") {
            s.push_str(&resto[..i]);
            let tras = &resto[i + 1..];
            resto = &tras[tras.find("\n}\n").map(|j| j + 3).unwrap_or(tras.len())..];
        }
        s.push_str(resto);
        s.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn el_streaming_del_chat_pasa_por_trama_ollama() {
        // `trama_ollama` se prueba con tramas de verdad; esto fija que el chat
        // la use. El bucle leía las tramas a mano y tiraba el recuento.
        let p = produccion(include_str!("chat.rs"));
        let c = p.split("\npub fn start_ollama(").nth(1).expect("desaparecio start_ollama");
        let c = &c[..c.find("\npub fn ").unwrap_or(c.len())];
        assert!(c.contains("for ev in trama_ollama(&v)"), "el chat vuelve a leer las tramas a mano");
    }

    #[test]
    fn todo_el_que_habla_con_ollama_pide_su_contexto() {
        // `titles` no mandaba `num_ctx` cuando el chat ya lo mandaba, y eso era
        // lo peor de los dos mundos: el chat cargaba el modelo a su tamano, el
        // titulo de despues al del servidor, y cada turno lo recargaba. Ninguna
        // prueba lo notaba — una bateria de mutaciones lo encontro sin guardia.
        //
        // Se recorre `src/` EN TIEMPO DE PRUEBA y no una lista escrita a mano:
        // el siguiente modulo que hable con Ollama tiene que aparecer aqui solo,
        // sin que nadie se acuerde de anadirlo.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut vistos = Vec::new();
        for e in std::fs::read_dir(&dir).expect("no se lee src/") {
            let p = e.unwrap().path();
            if !p.extension().is_some_and(|x| x == "rs") {
                continue;
            }
            let codigo = produccion(&std::fs::read_to_string(&p).unwrap());
            let peticiones = codigo.matches("/api/chat").count();
            if peticiones == 0 {
                continue;
            }
            let nombre = p.file_name().unwrap().to_string_lossy().to_string();
            // La definicion de `num_ctx_para` vive en chat.rs y no es una llamada.
            let pide = codigo.matches("num_ctx_para(").count()
                - codigo.matches("pub fn num_ctx_para(").count();
            assert!(
                pide >= peticiones,
                "{nombre} hace {peticiones} peticiones a /api/chat y pide contexto en {pide}"
            );
            vistos.push(nombre);
        }
        // Seis hoy: chat, crystals, insights, redacta, suggest y titles. Si salen
        // menos, el recorrido esta mirando mal y la prueba no vigila nada.
        assert!(vistos.len() >= 6, "solo se encuentran {vistos:?}");
    }

    #[test]
    fn la_ventana_de_ollama_se_guarda_solo_si_se_supo() {
        // Un Ollama que no contestó una vez —arrancando, con la máquina corta de
        // memoria— no puede dejar el modelo en «no se sabe» toda la sesión. Y
        // una vez sabida no se vuelve a preguntar: es una llamada de red por
        // turno para un dato que no cambia.
        let m = "prueba-cache:1b";
        assert_eq!(ventana_ollama_con(m, || None), None);
        let show = serde_json::json!({"model_info": {"llama.context_length": 8192}});
        assert_eq!(ventana_ollama_con(m, || Some(show)), Some(8192));
        assert_eq!(ventana_ollama_con(m, || panic!("se volvio a preguntar")), Some(8192));
        // Y cada modelo tiene la suya.
        let otro = serde_json::json!({"model_info": {"qwen3.context_length": 40960}});
        assert_eq!(ventana_ollama_con("prueba-cache:4b", || Some(otro)), Some(40_960));
    }

    #[test]
    fn el_chat_local_dice_cuanto_gasto() {
        // Tramas de verdad del streaming de Ollama 0.34.2, capturadas con curl.
        let medio: serde_json::Value = serde_json::from_str(
            r#"{"model":"qwen3:0.6b","created_at":"2026-09-21T20:39:36.8433153Z","message":{"role":"assistant","content":"ola"},"done":false}"#,
        )
        .unwrap();
        let ultima: serde_json::Value = serde_json::from_str(
            r#"{"model":"qwen3:0.6b","created_at":"2026-09-21T20:39:36.8461685Z","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop","total_duration":2324316900,"load_duration":1872730800,"prompt_eval_count":30,"prompt_eval_cached_count":0,"prompt_eval_duration":110419000,"eval_count":115,"eval_duration":338980000}"#,
        )
        .unwrap();
        assert_eq!(trama_ollama(&medio), [ChatEvent::Token("ola".into())]);
        // El recuento ANTES del final: quien consume cierra el turno en `Done`.
        assert_eq!(
            trama_ollama(&ultima),
            [
                ChatEvent::Usage(crate::cloud::Uso {
                    entrada: 30,
                    cache_lectura: 0,
                    cache_escritura: 0,
                    salida: 115
                }),
                ChatEvent::Done
            ]
        );
        // Una versión que no mande los recuentos acaba igual, sin una fila de ceros.
        let sin = serde_json::json!({"message": {"content": ""}, "done": true});
        assert_eq!(trama_ollama(&sin), [ChatEvent::Done]);
    }

    /// Qué ventana dice Ollama de cada modelo instalado en esta máquina.
    ///
    /// `cargo test -p lucy-core --lib chat::el_contexto_que_se_le_pide_a_ollama::que_ventana_dice_ollama_de_cada_modelo -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn que_ventana_dice_ollama_de_cada_modelo() {
        let modelos = list_models();
        if modelos.is_empty() {
            println!("sin Ollama: nada que medir");
            return;
        }
        println!();
        for m in modelos {
            println!("  {m:<32} {:?}", ventana_ollama(&m));
        }
    }

    #[test]
    fn la_ventana_se_lee_con_el_prefijo_de_la_arquitectura() {
        // Recortes de las respuestas reales de `/api/show` de esta máquina. La
        // clave lleva la ARQUITECTURA: mistral es `llama.`, y deepseek-r1:1.5b
        // es `qwen2.`. Buscar `{nombre}.context_length` fallaba en los dos.
        let qwen3 = serde_json::json!({"model_info": {
            "general.architecture": "qwen3", "general.parameter_count": 751632384u64,
            "qwen3.block_count": 28, "qwen3.context_length": 40960, "qwen3.embedding_length": 1024
        }});
        let mistral = serde_json::json!({"model_info": {
            "general.architecture": "llama", "llama.block_count": 32,
            "llama.context_length": 32768, "llama.embedding_length": 4096
        }});
        let deepseek = serde_json::json!({"model_info": {
            "general.architecture": "qwen2", "qwen2.context_length": 131072
        }});
        assert_eq!(ventana_de_show(&qwen3), Some(40_960));
        assert_eq!(ventana_de_show(&mistral), Some(32_768));
        assert_eq!(ventana_de_show(&deepseek), Some(131_072));
        // Sin el dato —un Ollama viejo, un error— no se inventa.
        assert_eq!(ventana_de_show(&serde_json::json!({"model_info": {"general.architecture": "x"}})), None);
        assert_eq!(ventana_de_show(&serde_json::json!({"error": "model not found"})), None);
    }

    #[test]
    fn a_un_modelo_con_texto_denso_se_le_pide_mas_contexto() {
        // Chino: más tokens que caracteres. Pidiendo un token por carácter,
        // Ollama recorta el prompt sin avisar, que es justo lo que `num_ctx`
        // existe para evitar.
        let m = "prueba-num-ctx-denso";
        assert_eq!(num_ctx_para(m, 12_000), 16_384);
        crate::turns::anota_densidad(m, 12_000, 16_000); // 0,75 caracteres por token
        // 12.000 caracteres son unos 16.000 tokens: hace falta el escalón de 32K.
        assert_eq!(num_ctx_para(m, 12_000), 32_768);
    }

    #[test]
    fn una_captura_no_se_lleva_el_contexto_por_delante() {
        // Una pregunta corta con una captura adjunta. Medida por su base64 era
        // el techo; contada a un token por caracter con los 6.000 de
        // `IMAGE_COST_CHARS` seria un escalon de mas. Con lo que la imagen gasta
        // de verdad en tokens, se queda en uno.
        assert!(num_ctx(1_200 + TOKENS_POR_IMAGEN) <= 8_192);
    }

    #[test]
    fn nunca_baja_del_suelo_ni_sube_del_techo() {
        // El techo no es estetico: el contexto se paga en memoria y por encima de
        // esto un modelo mediano deja de caber en una GPU normal.
        for chars in [0usize, 1, 10_000, 100_000, 10_000_000] {
            let c = num_ctx(chars);
            assert!((CTX_MINIMO..=CTX_MAXIMO).contains(&c), "{chars} -> {c}");
        }
    }

    #[test]
    fn la_peticion_lleva_el_campo_puesto() {
        // LA LINEA QUE ENCIENDE LA PIEZA. Toda la funcion de arriba no sirve de
        // nada si el cuerpo sale sin `options`, que es exactamente lo que
        // pasaba: `num_ctx` no se mandaba, Ollama servia 4096 y tiraba el
        // sistema.
        //
        // ANCLADO EN LA FIRMA Y EN LA LLAMADA, no en "/api/chat". La primera
        // version buscaba esa cadena y casaba con SU PROPIO LITERAL, tres lineas
        // mas abajo en este mismo modulo: el tramo que examinaba acababa siendo
        // el fichero casi entero, asi que comprobaba «aparece en algun sitio» y
        // no «aparece en la peticion». Cazaba el fallo por casualidad.
        let fuente = include_str!("chat.rs");
        let firma = "\npub fn start_ollama(";
        assert_eq!(fuente.matches(firma).count(), 1, "la firma de start_ollama ya no es unica");
        let tras = fuente.split(firma).nth(1).expect("ya no existe start_ollama");
        // Desde la firma hasta la llamada: justo el trozo que arma el cuerpo.
        let arma = &tras[..tras.find("ureq::post").expect("start_ollama ya no hace la peticion")];
        assert!(
            arma.contains("\"num_ctx\""),
            "el cuerpo de start_ollama sale sin num_ctx:\n{arma}"
        );
        assert!(
            arma.contains("num_ctx_para(&model, tamano)"),
            "se manda un num_ctx que no sale de la funcion que lo calcula por modelo"
        );
        // Y que el tamano NO se mida sobre el JSON ya serializado: ahi las
        // imagenes van en base64, y una captura de 200 KB medida asi son 266.722
        // caracteres — el techo, por una imagen que en tokens vale mil.
        assert!(
            !arma.contains("msgs.iter().map(|m| m.to_string()"),
            "el tamano se vuelve a medir sobre el base64 de las imagenes"
        );
        assert!(
            arma.contains("TOKENS_POR_IMAGEN"),
            "las imagenes ya no se cuentan por lo que gastan en tokens"
        );
    }
}
