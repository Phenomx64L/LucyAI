//! Lo que cuesta Lucy, apuntado en disco.
//!
//! LA PREGUNTA QUE NO SE PODÍA CONTESTAR. «¿Cuánto me costó Lucy este mes?» es
//! probablemente la primera que hace quien la pone en producción, y hasta ahora
//! no había forma de responderla ni aproximadamente:
//!
//! ```text
//!   los datos viejos   la tabla `token_usage` tiene 896 filas que escribió la
//!                      app Tauri entre el 27 de julio y el 21 de agosto, y ahí
//!                      se paró: la cara nueva no la toca. Están congeladas.
//!   los datos nuevos   `tokens_in` y `tokens_out` viven en el struct de cada
//!                      pestaña, en memoria. Al cerrar el programa desaparecen.
//! ```
//!
//! Y sin embargo TODO estaba construido: `pricing::cost` sabe tarifar, los
//! tokens se cuentan turno a turno, el tope de gasto funciona y apaga el
//! automático. Es la pieza entera menos la línea que la guarda — el mismo patrón
//! que ya apareció en `expires_at`, en `access_count` y en `exit_code`.
//!
//! El tope, además, es POR SESIÓN: se reinicia en cada arranque. Con esto en
//! disco, un tope diario o mensual pasa a ser una consulta.
//!
//! LA MISMA TABLA QUE LA V1, y a propósito. El esquema ya está creado en la base
//! del operador con casi mil filas dentro; escribir en otra tabla haría que su
//! historial de julio y agosto quedara huérfano justo cuando por fin hay algo
//! que lo lea. Las columnas que la V1 usaba para conceptos suyos —`task_id`,
//! `user`— se rellenan con lo que significan aquí o se dejan vacías, y queda
//! dicho cuál es cuál.
//!
//! `created_at` lo pone SQLite con `CURRENT_TIMESTAMP`, que es exactamente lo
//! que hizo la V1: dos programas con dos relojes escribiendo en la misma tabla
//! harían que el orden dependiera de quién escribió.

/// Para qué se gastó.
///
/// LO QUE LA V1 NO SEPARABA. Allí todas las filas ponían `ask_lucy_stream`, así
/// que el historial contesta cuánto se gastó pero no en qué — y esa es la mitad
/// interesante. Un mes en el que el 40 % del gasto se lo llevan los títulos de
/// las conversaciones no se arregla hablando menos con Lucy: se arregla
/// titulando con el modelo local.
/// SOLO LO QUE SE PUEDE LLENAR, y `Reflexion` volvió por eso. Estuvo fuera un
/// rato: `insights::destila_grupo` hablaba con Ollama y devolvía el texto
/// parseado tirando los recuentos, así que la variante no se podía escribir — y
/// una variante que nadie escribe es exactamente la pieza muerta que este módulo
/// existe para quitar. Ahora esa cadena devuelve tokens y la variante tiene
/// quien la llene.
///
/// TRES DE LOS CUATRO CUBOS SON DEL MODELO LOCAL y por tanto valen cero dólares.
/// Se guardan igual: «no cuesta dinero» y «no se está midiendo» no pueden
/// leerse iguales en una pantalla de coste, y cuántos tokens mastica Ollama para
/// poner títulos y destilar patrones es la única forma de decidir si compensa
/// tenerlo encendido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Para {
    /// Un turno de conversación: lo que el operador pidió.
    Chat,
    /// Ponerle nombre a una conversación.
    Titulo,
    /// Las sugerencias de la pantalla de inicio.
    Chips,
    /// Un sub-agente.
    Fork,
    /// La destilación de patrones del mantenimiento.
    Reflexion,
}

impl Para {
    /// La clave que se guarda. Estable: es lo que agrupa el resumen, así que
    /// cambiarla parte el historial en dos.
    pub fn clave(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Titulo => "titulo",
            Self::Chips => "chips",
            Self::Fork => "fork",
            Self::Reflexion => "reflexion",
        }
    }
}

pub fn ensure_schema() -> Result<(), String> {
    crate::with_db(|c| {
        // MISMA DECLARACIÓN QUE LA DE LA V1, campo por campo. Si esta difiriera
        // —un INTEGER donde allí hay TEXT— qué tipo tienen las columnas
        // dependería de qué programa creó la base primero, y eso convierte
        // cualquier lectura en una ruleta. Ya pasó con `superseded_by`.
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS token_usage (
                 id            TEXT PRIMARY KEY,
                 task_id       TEXT NOT NULL,
                 timestamp     TEXT NOT NULL,
                 model         TEXT NOT NULL,
                 input_tokens  INTEGER NOT NULL DEFAULT 0,
                 output_tokens INTEGER NOT NULL DEFAULT 0,
                 total_cost    REAL NOT NULL DEFAULT 0.0,
                 user          TEXT NOT NULL,
                 request_type  TEXT NOT NULL,
                 created_at    TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             CREATE INDEX IF NOT EXISTS idx_token_usage_created
                 ON token_usage(created_at DESC);",
        )
        .map_err(|e| format!("usage: esquema: {e}"))?;
        // LAS DOS DE LA CACHÉ VAN POR `ALTER TABLE`, igual que en `memories`: en
        // una base que ya existe —y ésta existe desde la V1, con casi mil filas—
        // el `CREATE TABLE IF NOT EXISTS` no añade columnas. El error de columna
        // repetida se traga a propósito: es lo que hace esto idempotente sin
        // consultar antes el esquema.
        //
        // Y por qué dos columnas y no una: leer de la caché y escribir en ella
        // cuestan distinto —una fracción del precio de entrada la primera, más
        // que un token normal la segunda—, así que una sola cifra no permitiría
        // recalcular nada. Las filas viejas se quedan en cero, que es lo que se
        // sabía de ellas.
        for col in [
            "ALTER TABLE token_usage ADD COLUMN cache_read_tokens INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE token_usage ADD COLUMN cache_write_tokens INTEGER NOT NULL DEFAULT 0",
        ] {
            let _ = c.execute(col, []);
        }
        Ok(())
    })
}

/// Apunta lo que costó una llamada al modelo.
///
/// EN SILENCIO Y SIN PODER FALLAR HACIA ARRIBA: esto se llama al terminar cada
/// turno, y que la contabilidad reviente no puede impedir que el operador vea su
/// respuesta. Devuelve `Result` para que un test pueda mirarlo, pero quien llama
/// desde la interfaz lo ignora a propósito.
///
/// `conversacion` es lo que la V1 llamaba `task_id`. Aquí es la pestaña, que es
/// el equivalente honesto: permite preguntar «cuánto costó esta conversación»
/// sin inventarse un concepto que el shell nuevo no tiene.
pub fn apunta(
    modelo: &str,
    uso: crate::cloud::Uso,
    para: Para,
    conversacion: &str,
) -> Result<(), String> {
    // NI UNA FILA POR NADA. Un turno que no gastó tokens —un reintento que falló
    // antes de salir, una respuesta servida de caché— no es gasto, y llenar la
    // tabla de ceros haría que «cuántas llamadas hice» dejara de significar algo.
    if uso.vacio() {
        return Ok(());
    }
    ensure_schema()?;
    // SIN PRECIO TAMBIÉN SE APUNTA. Un modelo que no está en el catálogo
    // —Ollama, uno nuevo— gasta cero dinero pero sí tokens, y borrar esas filas
    // dejaría el recuento de uso mintiendo. El coste va a cero, que es cierto.
    let coste = crate::pricing::cost_uso(modelo, uso).unwrap_or(0.0);
    let id = identificador();
    crate::with_db(|c| {
        c.execute(
            "INSERT INTO token_usage
                 (id, task_id, timestamp, model, input_tokens, output_tokens,
                  total_cost, user, request_type, cache_read_tokens, cache_write_tokens)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', ?8, ?9, ?10)",
            rusqlite::params![
                id,
                conversacion,
                crate::audit::ahora_iso(),
                modelo,
                // `input_tokens` sigue siendo la entrada ENTERA, como siempre:
                // las dos columnas nuevas son un desglose de ella y no un extra.
                // Sumarlas al total haría que el recuento de tokens del mes
                // subiera solo por conectar la caché.
                i64::from(uso.entrada_total()),
                i64::from(uso.salida),
                coste,
                para.clave(),
                i64::from(uso.cache_lectura),
                i64::from(uso.cache_escritura),
            ],
        )
        .map_err(|e| format!("usage: apuntar: {e}"))?;
        Ok(())
    })
}

/// Un identificador único para la fila.
///
/// La columna es `TEXT PRIMARY KEY` porque así la dejó la V1 y no se toca. Los
/// nanosegundos solos no bastan: dos llamadas que terminan en el mismo tic del
/// reloj —un fork y su padre— chocarían y la segunda se perdería en silencio. El
/// contador lo cierra.
fn identificador() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{t:x}-{:x}", N.fetch_add(1, Ordering::Relaxed))
}

/// Lo que se gastó en un tramo, desglosado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resumen {
    pub total: f64,
    pub llamadas: usize,
    pub entrada: u64,
    pub salida: u64,
    /// Los tokens de entrada que salieron de la caché, dentro de `entrada`.
    pub cache_lectura: u64,
    /// Lo que esos tokens habrían costado a precio de entrada, menos lo que
    /// costaron. Es el ahorro, y es lo único de esta pantalla que responde a
    /// «¿sirve de algo la caché?».
    pub ahorro: f64,
    /// `(modelo, coste, llamadas)`, el más caro primero.
    pub por_modelo: Vec<(String, f64, usize)>,
    /// `(para qué, coste, llamadas)`, el más caro primero.
    pub por_para: Vec<(String, f64, usize)>,
}

/// El gasto de los últimos `dias`.
///
/// El corte lo hace SQLite con `datetime('now', '-N days')` y no un epoch
/// calculado aquí: `created_at` es TEXT en UTC porque así lo escribió la V1, y
/// comparar su formato con un número sería exactamente el desajuste de tipos que
/// este módulo evita en el esquema.
pub fn resumen(dias: i64) -> Result<Resumen, String> {
    ensure_schema()?;
    let dias = dias.clamp(1, 3_650);
    let corte = format!("-{dias} days");
    crate::with_db(|c| {
        // EL CORTE SE RESUELVE UNA VEZ y viaja como texto a las tres consultas.
        // Recalcular `datetime('now', …)` en cada una las dejaría midiendo
        // tramos ligeramente distintos —el reloj corre entre ellas— y el total
        // podría no cuadrar con la suma del desglose por unos céntimos, que es
        // la clase de descuadre que hace desconfiar de toda la pantalla.
        let desde: String = c
            .query_row("SELECT datetime('now', ?1)", [&corte], |f| f.get(0))
            .map_err(|e| format!("usage: corte: {e}"))?;

        let mut r = Resumen::default();
        c.query_row(
            "SELECT COALESCE(SUM(total_cost), 0.0), COUNT(*),
                    COALESCE(SUM(input_tokens), 0), COALESCE(SUM(output_tokens), 0),
                    COALESCE(SUM(cache_read_tokens), 0)
             FROM token_usage WHERE created_at > ?1",
            [&desde],
            |f| {
                r.total = f.get(0)?;
                r.llamadas = f.get::<_, i64>(1)? as usize;
                r.entrada = f.get::<_, i64>(2)? as u64;
                r.salida = f.get::<_, i64>(3)? as u64;
                r.cache_lectura = f.get::<_, i64>(4)? as u64;
                Ok(())
            },
        )
        .map_err(|e| format!("usage: resumen: {e}"))?;

        r.por_modelo = agrupa(c, "model", &desde)?;
        r.por_para = agrupa(c, "request_type", &desde)?;
        // EL AHORRO SE CALCULA POR MODELO, porque el descuento es de la casa y no
        // del mes: lo que se leyó de caché con Opus no vale lo mismo que con
        // Haiku. Se pregunta a la tabla por modelo y se tarifa cada tramo dos
        // veces —a precio de entrada y a precio de caché— con la diferencia.
        let mut st = c
            .prepare(
                "SELECT model, COALESCE(SUM(cache_read_tokens), 0)
                 FROM token_usage WHERE created_at > ?1 GROUP BY model",
            )
            .map_err(|e| format!("usage: ahorro: {e}"))?;
        let tramos: Vec<(String, u32)> = st
            .query_map([&desde], |f| {
                Ok((f.get::<_, String>(0)?, f.get::<_, i64>(1)?.clamp(0, i64::from(u32::MAX)) as u32))
            })
            .map_err(|e| format!("usage: ahorro: {e}"))?
            .filter_map(|x| x.ok())
            .collect();
        r.ahorro = tramos.iter().filter(|(_, t)| *t > 0).filter_map(|(m, t)| {
            let sin = crate::pricing::cost_uso(m, crate::cloud::Uso { entrada: *t, ..Default::default() })?;
            let con = crate::pricing::cost_uso(m, crate::cloud::Uso { cache_lectura: *t, ..Default::default() })?;
            Some(sin - con)
        }).sum();
        Ok(r)
    })
}

/// El desglose por una columna. `campo` NO viene de fuera: lo elige `resumen`
/// entre dos literales, así que interpolarlo no abre una inyección.
fn agrupa(
    c: &rusqlite::Connection,
    campo: &str,
    desde: &str,
) -> Result<Vec<(String, f64, usize)>, String> {
    let mut st = c
        .prepare(&format!(
            "SELECT {campo}, COALESCE(SUM(total_cost), 0.0), COUNT(*) FROM token_usage
             WHERE created_at > ?1 GROUP BY {campo} ORDER BY SUM(total_cost) DESC"
        ))
        .map_err(|e| format!("usage: desglose: {e}"))?;
    let v = st
        .query_map([desde], |f| {
            Ok((f.get(0)?, f.get::<_, f64>(1)?, f.get::<_, i64>(2)? as usize))
        })
        .map_err(|e| format!("usage: desglose: {e}"))?
        .filter_map(|x| x.ok())
        .collect();
    Ok(v)
}

/// El instante en que empezó el día DEL OPERADOR, en UTC.
///
/// ── POR QUÉ NO VALE `datetime('now', 'start of day')` ───────────────────────
///
/// El `now` de SQLite es UTC, así que `start of day` da la medianoche UTC. En un
/// operador a UTC−6 eso significa que «hoy» empieza a las seis de la tarde de
/// AYER: a las cinco de la tarde la cifra incluye la noche anterior, y a las seis
/// y un minuto se pone a cero a media tarde, sin que haya cambiado el día para
/// nadie que esté mirando la pantalla.
///
/// La cadena de modificadores hace el viaje de ida y vuelta: `now` en UTC →
/// `localtime` lo pasa a la hora del operador → `start of day` corta a su
/// medianoche → `utc` devuelve ese instante a UTC, que es como está escrita la
/// columna. Convertir el CORTE y no cada fila, además, deja el índice utilizable.
const INICIO_DEL_DIA: &str = "datetime('now', 'localtime', 'start of day', 'utc')";

/// Cuánto se lleva gastado HOY, en dinero.
///
/// Es la que hace falta para un tope diario: `spend_limit` es por sesión y se
/// reinicia en cada arranque, así que hoy no impide gastar diez veces el tope
/// abriendo Lucy diez veces.
///
/// «Hoy» es el del operador y no el de Greenwich. Ver `INICIO_DEL_DIA`.
pub fn gasto_de_hoy() -> f64 {
    if ensure_schema().is_err() {
        return 0.0;
    }
    crate::with_db(|c| {
        c.query_row(
            &format!(
                "SELECT COALESCE(SUM(total_cost), 0.0) FROM token_usage
                 WHERE created_at >= {INICIO_DEL_DIA}"
            ),
            [],
            |f| f.get::<_, f64>(0),
        )
        .map_err(|e| e.to_string())
    })
    .unwrap_or(0.0)
}

/// El corte de «hoy» que usa `gasto_de_hoy`, para poder mirarlo desde fuera.
///
/// Existe PARA LA PRUEBA, y no es un atajo: lo que hay que fijar es que el corte
/// sea la medianoche del operador, y sin poder leerlo la única alternativa sería
/// comprobar la suma —que en una máquina en UTC da lo mismo con el fallo y sin
/// él, y pasaría en verde justo donde no hay que confiar.
#[doc(hidden)]
pub fn inicio_del_dia() -> Option<String> {
    ensure_schema().ok()?;
    crate::with_db(|c| {
        c.query_row(&format!("SELECT {INICIO_DEL_DIA}"), [], |f| f.get::<_, String>(0))
            .map_err(|e| e.to_string())
    })
    .ok()
}
