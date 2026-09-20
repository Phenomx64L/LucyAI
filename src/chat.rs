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

/// El techo.
///
/// Está en 65536 y no en 32768, que es donde lo puse primero. Con 32768 el caso
/// peor de Lucy NO cabía: el prompt de sistema bien cargado —skills, memorias,
/// patrones, cola del log— llega a 27.230 caracteres, y con
/// `turns::MAX_HISTORY_CHARS` detrás son 67.230, o sea unos 35.700 tokens. Pedir
/// 32768 ahí es recortar, y encima recortar **por debajo de lo que el servidor
/// daba** a quien tenga `OLLAMA_CONTEXT_LENGTH` más alto: el arreglo habría
/// reintroducido el fallo que viene a cerrar, solo que para menos gente.
///
/// Subirlo no le cuesta nada a quien no lo necesita, porque esto se pide POR
/// PETICIÓN: un turno corto sigue pidiendo 4096. Y no puede pedir un imposible,
/// porque **Ollama recorta al máximo del propio modelo** — medido con `/api/ps`
/// sobre `qwen3:0.6b`, que tiene 40.960: pedirle 65536 lo carga con 40.960, y
/// pedirle 131072 también. Nunca da error.
///
/// Sigue habiendo techo porque el contexto se paga en memoria aunque no se use:
/// ese mismo modelo ocupa 0,93 GB a 4096, 4,31 GB a 32768 y 5,40 GB en su
/// máximo. Lo que se evita es pedir un número absurdo, no pedir lo que hace
/// falta.
const CTX_MAXIMO: u32 = 65_536;

/// Caracteres por token, a la baja **a propósito**.
///
/// Medido con el tokenizador de verdad sobre una petición con la forma de las de
/// Lucy —sistema en español, salida de comando con marcas de tiempo—: 59.793
/// caracteres dieron 27.402 tokens, o sea 2,18. Se divide por 2,0 y no por 2,18
/// para que el redondeo caiga siempre del lado de pedir de más: quedarse corto
/// no da error, da un sistema recortado.
const CHARS_POR_TOKEN: usize = 2;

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
pub fn num_ctx(chars: usize) -> u32 {
    let tokens = (chars / CHARS_POR_TOKEN) as u32;
    let necesario = tokens.saturating_add(RESERVA_DE_SALIDA);
    let mut ctx = CTX_MINIMO;
    while ctx < necesario && ctx < CTX_MAXIMO {
        ctx *= 2;
    }
    ctx.min(CTX_MAXIMO)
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
pub(crate) fn tokens_ollama(json: &serde_json::Value) -> (u32, u32) {
    let n = |k: &str| json.get(k).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    (n("prompt_eval_count"), n("eval_count"))
}

#[derive(Debug)]
pub enum ChatEvent {
    Token(String),
    /// Tokens de entrada y salida que el proveedor dice haber cobrado.
    ///
    /// Llega al final y solo si el proveedor los manda. Es un evento y no un
    /// campo de `Done` porque no todos los mandan, y un `Done` que llevara
    /// ceros obligatorios haría indistinguible "no lo dijo" de "salió gratis".
    Usage(u32, u32),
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
    Done,
    Error(String),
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
        // Se cuenta como lo cuenta `turns::weight`, que es la misma pregunta ya
        // resuelta en esta casa: el texto tal cual y una asignación fija por
        // imagen. Con eso la misma captura da 6.014 caracteres y sube un solo
        // escalón, a 8192.
        let tamano: usize = turns
            .iter()
            .map(|t| t.text.chars().count() + t.images.len() * crate::turns::IMAGE_COST_CHARS)
            .sum();
        let body = serde_json::json!({
            "model": model,
            "messages": msgs,
            "stream": true,
            // SIN ESTO, Ollama sirve 4096 y tira el sistema por el principio.
            // Ver `num_ctx`: está medido contra un Ollama de verdad.
            "options": { "num_ctx": num_ctx(tamano) },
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
                if let Some(tok) = v
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                {
                    if !tok.is_empty() {
                        let _ = tx.send(ChatEvent::Token(tok.to_string()));
                    }
                }
                if v.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                    let _ = tx.send(ChatEvent::Done);
                    return;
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
        assert_eq!(tokens_ollama(&json), (412, 37));
    }

    #[test]
    fn una_respuesta_sin_recuentos_da_cero_y_no_revienta() {
        // Es correcto y no una pérdida disfrazada: `usage::apunta` descarta la
        // fila que no gastó nada, así que una versión de Ollama que no los mande
        // deja de escribir filas en vez de escribir ceros que hundirían la
        // media de tokens por llamada.
        let mudo: serde_json::Value =
            serde_json::from_str(r#"{"message":{"content":"algo"},"done":true}"#).expect("json");
        assert_eq!(tokens_ollama(&mudo), (0, 0));

        // Y un valor que no es un número tampoco: el JSON viene de fuera.
        let raro: serde_json::Value =
            serde_json::from_str(r#"{"prompt_eval_count":"muchos","eval_count":null}"#)
                .expect("json");
        assert_eq!(tokens_ollama(&raro), (0, 0));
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
        // 4.096 caracteres son ~2.048 tokens; con la reserva de salida cabe justo.
        assert_eq!(num_ctx(4_096), 4_096);
    }

    #[test]
    fn el_caso_peor_de_lucy_cabe_entero() {
        // `MAX_HISTORY_CHARS` mas un prompt de sistema holgado. Si esto no
        // cupiera, el tope de historia seria decorativo: el recorte lo haria
        // Ollama despues, en silencio y por el principio.
        let peor = crate::turns::MAX_HISTORY_CHARS + 14_000;
        let ctx = num_ctx(peor);
        assert!(
            ctx as usize >= peor / CHARS_POR_TOKEN,
            "se pide {ctx} para {peor} caracteres — no caben"
        );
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
        assert!(
            escalones.len() <= 4,
            "demasiados valores distintos en 60 KB de conversacion: {escalones:?}"
        );
        for e in &escalones {
            assert!(e.is_power_of_two(), "{e} no es potencia de dos");
        }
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
            arma.contains("num_ctx(tamano)"),
            "se manda un num_ctx que no sale de la funcion que lo calcula"
        );
        // Y que el tamano NO se mida sobre el JSON ya serializado: ahi las
        // imagenes van en base64, y una captura de 200 KB medida asi son 266.722
        // caracteres — el techo, por una imagen que en tokens vale mil.
        assert!(
            !arma.contains("msgs.iter().map(|m| m.to_string()"),
            "el tamano se vuelve a medir sobre el base64 de las imagenes"
        );
        assert!(
            arma.contains("IMAGE_COST_CHARS"),
            "las imagenes ya no se cuentan como las cuenta el resto de la casa"
        );
    }
}
