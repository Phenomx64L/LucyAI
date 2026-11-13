//! Los cuatro atajos de la pantalla vacía, escritos para ESTA máquina.
//!
//! LOS DE FÁBRICA SON GENÉRICOS Y POR ESO ENVEJECEN MAL. «Salud del sistema»,
//! «Vulnerabilidades», «Servicios detenidos», «Errores recientes»: valen el
//! primer día y a la semana ya no dicen nada, porque no miran lo que le pasa al
//! equipo que tienes delante. Si hay dos servicios caídos y el disco al 93 %, un
//! atajo que dice «Salud del sistema» está tapando la respuesta con la pregunta.
//!
//! LOS ESCRIBE UN MODELO LOCAL Y PEQUEÑO, a propósito. Esto se recalcula al
//! abrir la aplicación y cada pocos minutos; con un modelo de nube sería un
//! goteo de céntimos para siempre por algo que nadie ha pedido, y encima
//! mandaría fuera el estado del equipo —servicios caídos, errores del log— en
//! cada refresco. Se elige EL MÁS PEQUEÑO que sepa contestar, no el mejor: la
//! tarea es «mira estos datos y escribe cuatro frases», y para eso un modelo de
//! seiscientos millones de parámetros en CPU vale y no calienta la máquina.
//!
//! FORMATO PLANO, NUNCA ANIDADO. Es la lección que costó un día en `crystals`:
//! `mistral` devolvía `<outcomes>texto</outcome>` cerrando la etiqueta que no
//! era. Un modelo de 0.6B es mucho peor que mistral, así que aquí se pide una
//! línea por atajo con una barra en medio y se descarta sin drama lo que no
//! encaje. Un atajo malo se tira; cuatro atajos malos dejan la pantalla como
//! estaba, que es un sitio perfectamente bueno donde quedarse.

/// Un atajo: lo que se lee y lo que se manda.
///
/// SON DOS TEXTOS DISTINTOS y no uno. El chip dice de qué va en dos palabras;
/// lo que viaja es una instrucción entera. Un chip que enviara su propia
/// etiqueta le daría a Lucy tres palabras sueltas en lugar de una tarea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub etiqueta: String,
    pub orden: String,
}

/// Cuántos caben en la pantalla vacía.
pub const MAX: usize = 4;
/// Lo que como mucho ocupa una etiqueta antes de romper la rejilla de chips.
pub const MAX_ETIQUETA: usize = 26;
/// Y lo mínimo que tiene que medir una orden para ser una tarea y no un ruido.
pub const MIN_ORDEN: usize = 20;
pub const MAX_ORDEN: usize = 240;

/// Plazo. Corto: esto adorna una pantalla vacía, no responde a nadie.
pub const TIMEOUT_SECS: u64 = 45;

/// Cada cuánto se vuelven a pedir.
///
/// DOCE HORAS, Y ESO ES DE PROPÓSITO LARGO. Lo que proponen estos atajos cambia
/// con el equipo, y un equipo no cambia en veinte minutos: si el disco se llena
/// hoy, mañana sigue lleno. Refrescarlos a menudo no daría atajos mejores —
/// daría los mismos escritos de otra manera — y con el respaldo de nube sería un
/// goteo de céntimos por reescribir lo que ya estaba bien.
///
/// Y hay una razón de uso además de la del gasto: unos atajos que cambian cada
/// vez que abres la pantalla no se aprenden nunca. Que estén quietos medio día
/// es lo que permite reconocerlos de un vistazo.
pub const CADA_SECS: i64 = 12 * 3_600;

/// ¿Toca volver a pedirlos?
///
/// La misma regla que el mantenimiento: no haberlos pedido nunca CUENTA como
/// vencido, y un reloj que va hacia atrás también. Sin lo segundo, cambiar la
/// hora del equipo dejaría los atajos congelados hasta que el reloj volviera a
/// alcanzar la marca.
pub fn vencido(ultima: Option<i64>, ahora: i64) -> bool {
    match ultima {
        None => true,
        Some(t) if ahora < t => true,
        Some(t) => ahora - t >= CADA_SECS,
    }
}

/// Quién escribe los atajos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fuente {
    /// Un modelo de Ollama. No cuesta y no sale del equipo.
    Local(String),
    /// El de nube más barato con clave. Ver [`elige_fuente`].
    Nube(String),
}

impl Fuente {
    pub fn modelo(&self) -> &str {
        match self {
            Fuente::Local(m) | Fuente::Nube(m) => m,
        }
    }
}

/// Cuántos atajos hacen falta para que valga la pena enseñarlos.
///
/// TRES. Con menos, la rejilla queda coja al lado de los cuatro de fábrica, y
/// media pantalla propia y media genérica se lee peor que la genérica entera.
///
/// Vivía como un `3` suelto en el shell. Está aquí porque es lo que define
/// «salió bien» para este módulo, y `escribe` lo necesita para saber cuándo
/// parar de preguntar.
pub const MIN_UTILES: usize = 3;

/// Cuántos modelos se prueban antes de rendirse.
///
/// ── AQUÍ PONÍA TRES, Y TRES ERA EL MISMO FALLO OTRA VEZ ──────────────────────
///
/// La razón escrita era: «si los tres primeros no saben, el cuarto tampoco va a
/// saber». Suena sensato y es falso, y lo desmiente la misma máquina que motivó
/// todo esto. Sus modelos, en el orden en que se prueban:
///
/// ```text
///   1. qwen3:0.6b          2 atajos   órdenes demasiado cortas
///   2. deepseek-r1:1.5b    0 atajos   quema el presupuesto y escribe «ATAJO»
///   3. deepseek-r1:7b      0-3        español pobre, gasta todo el presupuesto
///   ─────────────────────────────── aquí paraba
///   4. mistral:latest      0 atajos   sin la orden, y en inglés
///   5. qwen3:latest        4 atajos   formato exacto, en español   <- EL BUENO
/// ```
///
/// El corte caía JUSTO ANTES del único que sabe. Y no es mala suerte: es
/// estructural. Se ordena por tamaño, los que no lo dicen en la etiqueta —los
/// `:latest`— van al final, y esos son precisamente los generalistas bien
/// ajustados. Un tope pequeño los excluye a todos por sistema.
///
/// ── SEIS, Y EL TOPE ES UN SEGURO, NO UNA POLÍTICA ────────────────────────────
///
/// Seis cubre lo que hay instalado en una máquina normal. La preferencia por el
/// pequeño no cambia —sigue mandando el orden— pero ahora la cola se recorre
/// entera antes de rendirse.
///
/// El coste medido de probarlos TODOS en esa máquina: 61 segundos, una vez cada
/// doce horas, en un hilo de fondo, y solo si ninguno acierta antes. El tope
/// existe para que una máquina con cuarenta modelos instalados no se pase una
/// tarde preguntando, no para ahorrar un minuto cada medio día.
pub const INTENTOS: usize = 6;

/// Pide los atajos BAJANDO POR LA LISTA hasta que alguno sepa contestar.
///
/// ── POR QUÉ NO BASTA CON ELEGIR ──────────────────────────────────────────────
///
/// `elige` escoge el más pequeño, y el criterio que dice su propio comentario es
/// «el más pequeño QUE SEPA CONTESTAR». Lo segundo no lo comprobaba nadie: se
/// pedía a uno y, si no salía, se dejaban los de fábrica hasta el vencimiento
/// siguiente. Doce horas.
///
/// Y no era una posibilidad teórica. Medido contra los seis modelos de una
/// máquina real, con el mismo contexto:
///
/// ```text
///   mistral:latest     0 atajos   escribe las etiquetas sin orden, y en inglés
///   qwen3:latest       4 atajos   formato exacto, en español
///   qwen3:0.6b         2 atajos   bien formado, pero las órdenes son demasiado
///                                 cortas para ser una tarea
///   deepseek-r1:1.5b   0 atajos   quema el presupuesto entero y escribe «ATAJO»
///   deepseek-r1:7b     0 atajos   quema el presupuesto entero y no escribe nada
/// ```
///
/// El único que sabe es `qwen3:latest` — y era justo el que `elige` mandaba al
/// final, porque su etiqueta no dice el tamaño y lo desconocido se ordena como
/// si fuera enorme. La heurística «prefiere el pequeño» degeneraba en «prefiere
/// el que no puede».
///
/// ── PREGUNTAR ES LA ÚNICA FORMA DE SABER ─────────────────────────────────────
///
/// No hay manera de mirar un nombre de modelo y saber si sabrá seguir un formato:
/// depende de la familia, del tamaño, del ajuste y de si es un razonador. Así que
/// se baja por la lista en el orden de siempre —los pequeños primero, que es la
/// preferencia correcta— preguntando.
///
/// SE QUEDA EL MEJOR DE LOS PROBADOS, no el primero que llegue al mínimo, y se
/// para en cuanto alguien llena la rejilla. Ver el cuerpo: pararse en el primero
/// aterrizaba en un `deepseek-r1:7b` que daba justo tres atajos en español roto
/// teniendo dos puestos más abajo uno que daba cuatro bien escritos.
///
/// El coste: una sola petición cuando el primero contesta con la rejilla llena;
/// la cola entera —61 a 90 segundos medidos— cuando nadie lo consigue. En un hilo
/// de fondo, una vez cada doce horas.
pub fn escribe(
    instalados: &[String],
    privacidad: bool,
    ctx: &str,
) -> Option<(Vec<Chip>, u32, u32, String)> {
    let mut ent_total = 0;
    let mut sal_total = 0;
    let mut mejor: Option<(Vec<Chip>, String)> = None;
    for m in candidatos(instalados).into_iter().take(INTENTOS) {
        if let Ok((chips, ent, sal, _)) = pide(ctx, &m) {
            // EL GASTO SE ACUMULA AUNQUE EL INTENTO NO SIRVA. Un modelo que
            // contesta mal ha ocupado la máquina igual, y el cubo de «chips» del
            // registro de gasto está para decir lo que cuesta esto DE VERDAD.
            ent_total += ent;
            sal_total += sal;
            // ── EL MEJOR DE LOS PROBADOS, NO EL PRIMERO QUE PASE ─────────────
            //
            // Pararse en el primero que llega a tres aterriza en lo mediocre
            // habiendo algo mejor más abajo. Medido en la máquina del operador:
            // `deepseek-r1:7b` es el tercero y da justo tres, con un español
            // roto —«Disc espacio limitado», «Muestre un alerta sobre el alto de
            // consumo»— mientras `qwen3:latest`, el quinto, da cuatro bien
            // escritos. Con el corte en el primero, los buenos no se veían nunca.
            if chips.len() > mejor.as_ref().map_or(0, |(c, _): &(Vec<Chip>, String)| c.len()) {
                mejor = Some((chips, m));
            }
            // SALIDA TEMPRANA CON LA REJILLA LLENA. Nadie puede dar más de
            // `MAX`, así que seguir preguntando no puede mejorar nada: sería
            // ocupar la máquina para confirmar lo que ya se tiene. En un equipo
            // donde el primero conteste bien, esto sigue siendo UNA petición.
            if mejor.as_ref().is_some_and(|(c, _)| c.len() >= MAX) {
                break;
            }
        }
    }
    if let Some((chips, m)) = mejor {
        if chips.len() >= MIN_UTILES {
            return Some((chips, ent_total, sal_total, m));
        }
    }
    // Ninguno local supo. La nube, si la hay y si el modo privado lo permite.
    if privacidad {
        return None;
    }
    let m = crate::titles::baratos_con_clave().into_iter().next()?;
    match nube(ctx, &m) {
        Ok((chips, ent, sal, _)) if chips.len() >= MIN_UTILES => {
            Some((chips, ent_total + ent, sal_total + sal, m))
        }
        _ => None,
    }
}

/// Los modelos de texto instalados, del más pequeño al más grande.
fn candidatos(instalados: &[String]) -> Vec<String> {
    let mut v: Vec<&String> = instalados
        .iter()
        .filter(|m| {
            let b = m.to_ascii_lowercase();
            !b.contains("embed") && !b.contains("bge-") && !b.contains("minilm")
        })
        .collect();
    v.sort_by(|a, b| {
        let ta = crate::prompt::tam_b(a).unwrap_or(f32::INFINITY);
        let tb = crate::prompt::tam_b(b).unwrap_or(f32::INFINITY);
        ta.total_cmp(&tb).then(a.cmp(b))
    });
    v.into_iter().cloned().collect()
}

/// Local primero; si no hay, el de nube más barato; con privacidad, nadie.
///
/// EL RESPALDO DE NUBE ES DEFENDIBLE AQUÍ Y NO EN CUALQUIER SITIO, y la razón es
/// el plazo de arriba: dos llamadas al día a un modelo ligero no se notan en la
/// factura. Con un refresco de minutos sería otra conversación.
///
/// CON PRIVACIDAD, NADIE, aunque haya clave: el contexto que viaja son los
/// servicios caídos y los últimos errores del log de ESTE equipo. Es
/// exactamente lo que ese modo promete que no sale de aquí, y que sea para
/// adornar una pantalla no lo hace menos cierto.
pub fn elige_fuente(instalados: &[String], privacidad: bool) -> Option<Fuente> {
    if let Some(m) = elige(instalados) {
        return Some(Fuente::Local(m));
    }
    if privacidad {
        return None;
    }
    crate::titles::baratos_con_clave().into_iter().next().map(Fuente::Nube)
}

const OLLAMA: &str = "http://127.0.0.1:11434";

const SISTEMA: &str = "Eres el ayudante que propone atajos en la pantalla de inicio de una \
herramienta de administración de Windows.\n\n\
Te dan el estado real de un equipo. Devuelves como mucho CUATRO atajos: cosas \
concretas que al administrador le convenga mirar HOY en ESTE equipo.\n\n\
FORMATO — una línea por atajo, exactamente así:\n\
ATAJO: etiqueta corta | la orden completa que se le enviará a Lucy\n\n\
REGLAS:\n\
- La etiqueta, como mucho tres palabras. Nombra el ASUNTO concreto.\n\
- La orden, una instrucción entera en español, como se la dirías a una persona.\n\
- NO escribas comandos de PowerShell. Lucy los decide ella.\n\
- Prioriza lo que esté MAL en los datos: un servicio caído, un disco lleno, \
errores repetidos. Si no hay nada mal, propón revisiones útiles y normales.\n\
- Nada de preámbulos ni de explicaciones. Solo las líneas ATAJO:.";

/// Elige quién escribe los atajos: el modelo local MÁS PEQUEÑO que sepa hablar.
///
/// EL MÁS PEQUEÑO Y NO EL MEJOR, que es al revés que en todo lo demás. Los
/// cristales destilan una sesión entera y ahí el tamaño se nota; esto es leer
/// ocho líneas de estado y escribir cuatro frases. Con el modelo grande, cada
/// refresco ocupa la GPU y la CPU durante segundos para adornar una pantalla que
/// el operador va a abandonar en cuanto escriba — y si está en mitad de otra
/// cosa, se lo nota.
///
/// Los que no dicen su tamaño (`mistral:latest`) van al final: pueden ser
/// enormes, y en la duda primero los que sabemos que son pequeños.
/// ES SOLO EL PRIMERO DE LA COLA, y esa distinción importa. Elegir uno y darlo
/// por bueno es lo que dejaba la pantalla con los atajos de fábrica durante doce
/// horas cuando ese uno no sabía. Quien pide los atajos usa `escribe`, que baja
/// por la cola. Esto se queda para decir a quién se preguntaría primero.
pub fn elige(instalados: &[String]) -> Option<String> {
    candidatos(instalados).into_iter().next()
}

/// El estado del equipo, en las pocas líneas que un modelo pequeño puede leer.
///
/// CORTO A PROPÓSITO. A un 0.6B se le puede dar un párrafo, no un informe: con
/// más contexto del que aguanta, deja de mirar los datos y empieza a repetir el
/// formato del ejemplo. Van los cinco números que deciden si algo va mal y los
/// nombres de lo que esté roto, que es de donde salen los atajos buenos.
pub fn contexto(
    s: &crate::system::SysSnapshot,
    caidos: &[crate::system::DownService],
    errores: &[String],
) -> String {
    use std::fmt::Write;
    let mut t = String::new();
    let _ = writeln!(t, "Equipo: {} · {}", s.host, s.os);
    // Sin medir no se dice un número: ver `SysSnapshot::cpu_medida`.
    let _ = if s.cpu_medida {
        writeln!(t, "CPU: {:.0}% de uso, {} núcleos", s.cpu_pct, s.cores)
    } else {
        writeln!(t, "CPU: {} núcleos", s.cores)
    };
    let mem = if s.mem_total > 0 {
        s.mem_used as f64 / s.mem_total as f64 * 100.0
    } else {
        0.0
    };
    let _ = writeln!(
        t,
        "RAM: {:.0}% ocupada ({:.1} de {:.1} GB)",
        mem,
        s.mem_used as f64 / 1e9,
        s.mem_total as f64 / 1e9
    );
    for d in &s.disks {
        if d.total == 0 {
            continue;
        }
        let pct = d.total.saturating_sub(d.avail) as f64 / d.total as f64 * 100.0;
        let _ = writeln!(
            t,
            "Disco {}: {:.0}% ocupado, quedan {:.0} GB",
            d.mount,
            pct,
            d.avail as f64 / 1e9
        );
    }
    if caidos.is_empty() {
        let _ = writeln!(t, "Servicios automáticos caídos: ninguno");
    } else {
        let nombres: Vec<&str> = caidos.iter().take(6).map(|c| c.name.as_str()).collect();
        let _ = writeln!(
            t,
            "Servicios automáticos CAÍDOS ({}): {}",
            caidos.len(),
            nombres.join(", ")
        );
    }
    // Solo las últimas y recortadas: una traza de Windows son doscientos
    // caracteres y cuatro llenarían el contexto entero del modelo.
    let recientes: Vec<String> = errores
        .iter()
        .rev()
        .take(3)
        .map(|e| e.chars().take(120).collect::<String>())
        .collect();
    if !recientes.is_empty() {
        let _ = writeln!(t, "Últimos errores del log:");
        for e in recientes {
            let _ = writeln!(t, "- {}", e.trim());
        }
    }
    t
}

/// Saca los atajos de lo que devuelva el modelo.
///
/// TIRA LO QUE NO ENCAJE, una línea a una. Con un modelo de este tamaño, que dos
/// de cuatro salgan bien es un buen día — y dos atajos buenos más dos de fábrica
/// es mejor pantalla que cuatro de fábrica. Lo que no se hace nunca es enseñar
/// una línea a medias por no perderla.
pub fn parse(salida: &str) -> Vec<Chip> {
    // Los razonadores abren `<think>`: dentro hay frases con dos puntos y barras
    // que parecen atajos y no lo son.
    let limpio = match salida.rfind("</think>") {
        Some(i) => &salida[i + "</think>".len()..],
        None => salida,
    };
    let mut out: Vec<Chip> = Vec::new();
    for linea in limpio.lines() {
        let l = linea.trim();
        // La marca, tolerando que el modelo la adorne con viñetas o asteriscos.
        let l = l.trim_start_matches(['-', '*', '·', '•', ' ', '\t']);
        let bajo = l.to_ascii_lowercase();
        let Some(p) = bajo.find("atajo:") else { continue };
        let cuerpo = l[p + "atajo:".len()..].trim();
        let Some((et, orden)) = cuerpo.split_once('|') else { continue };
        // EL ESPACIO VA EN EL MISMO CONJUNTO que los adornos, no en un `trim`
        // aparte. Con `**ATAJO:** «Servicios caídos»` el sobrante es `** «…»`, y
        // quitando primero los asteriscos el recorte se para en el espacio que
        // viene detrás: quedaba `«Servicios caídos`, con la comilla de apertura
        // pegada. Un solo recorte que se coma las dos cosas lo resuelve.
        let et = et
            .trim_matches(|c: char| {
                c.is_whitespace() || matches!(c, '"' | '«' | '»' | '*' | '#' | ':')
            })
            .to_string();
        // LA ETIQUETA DEL SEGUNDO CAMPO, SI EL MODELO LA REPITE. El formato que
        // se le pide es `ATAJO: etiqueta | orden`, y algunos escriben también el
        // nombre del campo: `ATAJO: disco C ocupado | orden: Limpiar disco C`.
        // Medido en la máquina del operador con `qwen3:0.6b`, tres de tres.
        //
        // Se colaba entero a la pantalla: el atajo decía «orden: Limpiar disco
        // C». Y además se lleva por delante cuatro de los caracteres que cuentan
        // para el mínimo, así que una orden corta y correcta podía caer del lado
        // de fuera por culpa del prefijo.
        let orden = orden.trim();
        let orden = orden
            .strip_prefix("orden:")
            .or_else(|| orden.strip_prefix("Orden:"))
            .or_else(|| orden.strip_prefix("ORDEN:"))
            .unwrap_or(orden)
            .trim()
            .to_string();
        if et.is_empty() || et.chars().count() > MAX_ETIQUETA {
            continue;
        }
        let n = orden.chars().count();
        if !(MIN_ORDEN..=MAX_ORDEN).contains(&n) {
            continue;
        }
        // UN COMANDO NO ES UNA ORDEN. Si el modelo ignora la regla y devuelve
        // PowerShell, ese atajo mandaría a Lucy un comando que nadie ha
        // revisado, saltándose el paso en el que el operador lo aprueba.
        if parece_comando(&orden) {
            continue;
        }
        // Sin repetir etiqueta: los modelos pequeños se enrocan y devuelven la
        // misma cuatro veces con distinta redacción.
        if out.iter().any(|c| c.etiqueta.eq_ignore_ascii_case(&et)) {
            continue;
        }
        out.push(Chip { etiqueta: et, orden });
        if out.len() == MAX {
            break;
        }
    }
    out
}

/// Escribe los atajos EN EL MISMO FORMATO EN QUE LLEGARON, para guardarlos.
///
/// ── POR QUÉ NO ES JSON ───────────────────────────────────────────────────────
///
/// Porque el lector ya existe. `parse` lleva siete pruebas encima —el bloque de
/// pensamiento, los adornos del modelo, la etiqueta repetida, el comando que se
/// hace pasar por orden— y todo eso vale igual para una línea que viene del disco
/// que para una que viene de Ollama. Un formato nuevo sería un segundo lector con
/// sus propios fallos, para el mismo dato.
///
/// Y la vuelta es idempotente por construcción: lo que sale de `parse` ya pasó
/// todos los filtros, así que volver a pasarlo no le quita nada. Hay una prueba
/// que lo fija, porque «por construcción» es exactamente el tipo de afirmación
/// que deja de ser cierta cuando alguien toca un filtro.
pub fn a_lineas(chips: &[Chip]) -> String {
    chips
        .iter()
        .map(|c| format!("ATAJO: {} | {}", c.etiqueta, c.orden))
        .collect::<Vec<_>>()
        .join("\n")
}

/// ¿Esto es un comando en vez de una instrucción?
fn parece_comando(s: &str) -> bool {
    let b = s.to_ascii_lowercase();
    b.starts_with("get-")
        || b.starts_with("set-")
        || b.starts_with("start-")
        || b.starts_with("stop-")
        || b.starts_with("restart-")
        || b.contains("| select-object")
        || b.contains("powershell -")
        || b.contains("cmd /c")
        || s.contains("```")
}

/// Pide los atajos a quien toque. BLOQUEANTE: quien llama ya está en un hilo.
///
/// Devuelve además los tokens que dijo el proveedor, para que el gasto se apunte
/// igual que el de un turno. Un coste que no se apunta es un coste que aparece
/// en la factura sin haber salido nunca en la barra de estado.
pub fn pide_a(ctx: &str, f: &Fuente) -> Result<(Vec<Chip>, u32, u32, String), String> {
    match f {
        Fuente::Local(m) => pide(ctx, m),
        Fuente::Nube(m) => nube(ctx, m),
    }
}

/// La nube, drenando el stream que ya usa el resto de la aplicación.
fn nube(ctx: &str, modelo: &str) -> Result<(Vec<Chip>, u32, u32, String), String> {
    use crate::chat::ChatEvent;
    use crate::turns::Turn;
    let turnos = vec![
        Turn::system(SISTEMA),
        Turn::user(format!("Estado del equipo:\n\n{ctx}")),
    ];
    let rx = crate::cloud::start(modelo.to_string(), turnos);
    let limite = std::time::Duration::from_secs(TIMEOUT_SECS);
    let (mut texto, mut ent, mut sal) = (String::new(), 0, 0);
    loop {
        match rx.recv_timeout(limite) {
            Ok(ChatEvent::Token(t)) => texto.push_str(&t),
            Ok(ChatEvent::Usage(u)) => (ent, sal) = (u.entrada_total(), u.salida),
            // El informe de contexto no viene del proveedor y aquí no lo mira
            // nadie: estos dos mandan un prompt de dos líneas que cabe en
            // cualquier ventana, y el operador no ve este turno.
            Ok(ChatEvent::Contexto(_)) => {}
            // Ni el informe de secciones: estos dos no usan `prompt::build` —se
            // arman su propio prompt de dos lineas— y este turno no tiene carril
            // donde pintarlo.
            Ok(ChatEvent::Prompt(_)) => {}
            // Un corte aquí no se dice: `parse` ya tira la última línea si vino
            // a medias, y lo que se pedía era una lista de atajos — con cinco de
            // seis se sigue pudiendo pintar la pantalla. Avisar de que una
            // sugerencia que nadie pidió salió corta sería ruido.
            Ok(ChatEvent::Corte(_)) => {}
            // Y NINGUNA LECTURA: por aquí no se declaran herramientas —se entra por
            // `cloud::start`, que es la puerta que no las declara— así que este
            // evento no llega. Y si algún día llegara, un atajo de la paleta no tiene dónde
            // enseñar un fichero ni bucle con el que seguir.
            Ok(ChatEvent::Herramienta(_)) => {}
            Ok(ChatEvent::Done) => break,
            Ok(ChatEvent::Error(e)) => return Err(e),
            // Se acabó el plazo o se cayó el hilo. Con lo que haya llegado
            // basta: `parse` se queda con las líneas enteras y tira la última si
            // vino cortada.
            Err(_) => break,
        }
    }
    Ok((parse(&texto), ent, sal, texto))
}

/// Pide los atajos a Ollama. BLOQUEANTE.
///
/// DEVUELVE SUS RECUENTOS, por lo mismo que `titles::local`: Ollama los manda en
/// la misma respuesta y descartarlos dejaba el cubo «chips» del gasto vacío para
/// siempre, sin forma de distinguir «no cuesta» de «no se mide».
pub fn pide(ctx: &str, modelo: &str) -> Result<(Vec<Chip>, u32, u32, String), String> {
    let cuerpo = serde_json::json!({
        "model": modelo,
        "messages": [
            { "role": "system", "content": SISTEMA },
            { "role": "user", "content": format!("Estado del equipo:\n\n{ctx}") },
        ],
        "stream": false,
        // APAGAR EL RAZONAMIENTO, que es lo que aquí faltaba.
        //
        // El comentario que había aquí documentaba el rodeo anterior: darle
        // setecientos tokens «para que un razonador piense antes». No bastaba, y
        // está medido contra el Ollama de esta máquina — `qwen3:0.6b`, que es el
        // que `elige` escoge, gastaba CUATROCIENTOS tokens de salida para
        // producir UN atajo. Y el shell descarta la tanda entera por debajo de
        // tres, así que la pantalla de inicio enseñaba los de fábrica SIEMPRE.
        //
        // Con `think` en falso, el mismo modelo contesta en la primera línea.
        // Es exactamente lo que ya se descubrió en `redacta` y que aquí no se
        // había aplicado: los pequeños de hoy son razonadores, y a un razonador
        // no se le da más presupuesto, se le apaga el rumiar.
        "think": false,
        // Y con eso sobra la mitad: cuatro atajos son cuatro líneas cortas.
        "options": {
            "temperature": 0.4,
            "num_predict": 350,
            // Por lo mismo que en `chat`: sin esto Ollama sirve 4096 y
            // descarta por el principio, que es donde esta el sistema.
            "num_ctx": crate::chat::num_ctx_para(
                modelo,
                SISTEMA.chars().count() + ctx.chars().count(),
            ),
        },
    });
    let resp = ureq::post(&format!("{OLLAMA}/api/chat"))
        .set("content-type", "application/json")
        .timeout(std::time::Duration::from_secs(TIMEOUT_SECS))
        .send_string(&cuerpo.to_string())
        .map_err(|e| format!("Ollama no respondió: {e}"))?;
    let texto = resp.into_string().map_err(|e| format!("respuesta ilegible: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&texto).map_err(|e| format!("JSON inválido: {e}"))?;
    if let Some(e) = json.get("error").and_then(|e| e.as_str()) {
        return Err(format!("Ollama: {e}"));
    }
    let salida = json
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or("");
    // La caché de Ollama no se apunta aquí: estos tres devuelven dos cifras
    // al shell y lo local no cuesta dinero. Ver `chat::tokens_ollama`.
    let u = crate::chat::tokens_ollama(&json);
    let (ent, sal) = (u.entrada_total(), u.salida);
    // SE DEVUELVE TAMBIÉN LO CRUDO, y no es un capricho de depuración: cuando el
    // modelo contesta algo que el parser no reconoce, el shell se queda con cero
    // atajos y no hay forma de saber si el modelo no contestó, contestó otra
    // cosa, o el parser está mal. Es la diferencia entre arreglar esto en un
    // minuto y suponer durante una tarde — ya pasó una vez, y la única pista era
    // un recuento de tokens.
    Ok((parse(salida), ent, sal, salida.to_string()))
}

#[cfg(test)]
// Igual que en `maintenance`: varias aserciones de aquí comparan CONSTANTES
// entre sí. Clippy las ve evaluables en compilación y avisa; no son aserciones
// muertas sino guardas de invariante. Fijan una relación de diseño —el tope de
// intentos tiene que llegar al final de una cola normal, el listón de útiles no
// puede pedir más de los que caben— para que cambiar un número rompa el test en
// vez de cambiar el comportamiento en silencio. Que estuviera suelto es lo que
// permitió que `INTENTOS` valiera tres y cortara justo antes del único modelo
// que sabía contestar.
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn elige_el_mas_pequeno_no_el_mejor() {
        // Al revés que en los cristales. Esto es leer ocho líneas y escribir
        // cuatro frases: con el modelo grande cada refresco ocupa la máquina
        // segundos para adornar una pantalla que se abandona al escribir.
        let m = elige(&[
            "llama3.1:8b".into(),
            "qwen3:0.6b".into(),
            "deepseek-r1:7b".into(),
        ]);
        assert_eq!(m.as_deref(), Some("qwen3:0.6b"));
    }

    #[test]
    fn los_que_no_dicen_su_tamano_van_al_final() {
        // `mistral:latest` puede ser enorme. En la duda, primero los que sabemos
        // que son pequeños.
        let m = elige(&["mistral:latest".into(), "qwen3:1.7b".into()]);
        assert_eq!(m.as_deref(), Some("qwen3:1.7b"));
        // Pero si es lo único que hay, sirve.
        assert_eq!(elige(&["mistral:latest".into()]).as_deref(), Some("mistral:latest"));
    }

    #[test]
    fn guardar_y_volver_a_leer_devuelve_los_mismos_atajos() {
        // La ida y vuelta por disco. Si alguien endurece un filtro de `parse` sin
        // pensar en esto, los atajos guardados ayer dejan de leerse hoy y la
        // pantalla vuelve a los de fábrica sin que nada falle a la vista.
        let orig = parse(
            "ATAJO: Disco C | Revisa el espacio en disco para evitar saturación\n\
             ATAJO: Uso CPU | Comprueba si hay procesos que consuman excesivo CPU\n\
             ATAJO: Servicios | Asegúrate de que los servicios críticos estén arriba",
        );
        assert_eq!(orig.len(), 3);
        assert_eq!(parse(&a_lineas(&orig)), orig, "la vuelta cambió los atajos");
        // Y una vuelta más: si la primera es estable, todas lo son.
        assert_eq!(parse(&a_lineas(&parse(&a_lineas(&orig)))), orig);
    }

    #[test]
    fn sin_atajos_guardados_no_hay_linea_que_leer() {
        // El caso de «se preguntó y nadie supo». Debe dar la vuelta sin inventar
        // una línea vacía que `parse` tenga que descartar.
        assert_eq!(a_lineas(&[]), "");
        assert!(parse("").is_empty());
    }

    #[test]
    fn una_barra_dentro_de_la_orden_sobrevive_al_disco() {
        // `split_once` parte por la PRIMERA barra, así que la orden puede llevar
        // más. Guardarla y releerla tiene que dar exactamente lo mismo.
        let c = parse("ATAJO: Servicios | Revisa el estado de spooler | print | wuauserv");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].orden, "Revisa el estado de spooler | print | wuauserv");
        assert_eq!(parse(&a_lineas(&c)), c);
    }

    #[test]
    fn el_nombre_del_campo_no_es_parte_de_la_orden() {
        // Visto tal cual en la máquina del operador, con `qwen3:0.6b`: el modelo
        // repite el nombre del segundo campo dentro del campo. Sin quitarlo, el
        // atajo aparecía en pantalla diciendo «orden: Limpiar el disco C».
        let c = parse(
            "ATAJO: disco C ocupado | orden: Limpiar el disco C de temporales\n\
             ATAJO: memoria alta | Orden: Revisar los procesos que más ocupan\n\
             ATAJO: servicios | ORDEN: Comprobar los servicios automáticos",
        );
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].orden, "Limpiar el disco C de temporales");
        assert_eq!(c[1].orden, "Revisar los procesos que más ocupan");
        assert_eq!(c[2].orden, "Comprobar los servicios automáticos");
    }

    #[test]
    fn quitar_el_prefijo_pasa_antes_de_medir() {
        // «orden:» son seis caracteres, y el mínimo son veinte. Si se midiera
        // antes de quitarlo, una orden legítima pero justa entraría por el
        // prefijo y no por lo que dice — o al revés, según el orden. Se mide
        // SIEMPRE lo que va a ver el operador.
        let corta = parse("ATAJO: disco | orden: limpiar ya");
        assert!(corta.is_empty(), "«limpiar ya» son 11: no es una tarea");
    }

    #[test]
    fn ir_al_final_de_la_cola_no_es_quedarse_fuera() {
        // ESTE TEST EXISTE POR UN FALLO MEDIDO. Ir al final era inofensivo
        // mientras se creyera que el primero siempre sabe contestar; en la
        // máquina del operador el único de los cinco instalados que sabía era
        // `qwen3:latest`, sin tamaño en la etiqueta, y por tanto el último.
        // Como solo se preguntaba al primero, la pantalla se quedaba con los
        // atajos de fábrica para siempre.
        //
        // Lo que se afirma aquí es que el sin tamaño SIGUE EN LA COLA. Si
        // alguien vuelve a filtrarlos —«en la duda, fuera»— esto se cae.
        let c = candidatos(&[
            "mistral:latest".into(),
            "qwen3:1.7b".into(),
            "qwen3:0.6b".into(),
        ]);
        assert_eq!(c, vec!["qwen3:0.6b", "qwen3:1.7b", "mistral:latest"]);
    }

    #[test]
    fn los_intentos_llegan_al_final_de_una_cola_normal() {
        // Preguntar a UNO solo es el fallo que se arregló. Pero pararse en TRES
        // era el mismo fallo con otro número: en la máquina medida, el corte caía
        // justo antes del quinto, que era el único que sabía — y no por mala
        // suerte, sino porque los `:latest` no dicen su tamaño y van al final.
        //
        // Cinco modelos de texto es lo normal en una máquina con Ollama. El tope
        // tiene que dejar sitio a todos, y sigue existiendo solo como seguro
        // contra una máquina con cuarenta instalados.
        assert!(INTENTOS > 1, "preguntar a uno solo es lo que estaba roto");
        assert!(INTENTOS >= 5, "un tope corto excluye por sistema a los `:latest`");
        assert!(INTENTOS <= 8, "esto es un seguro, no una barrida");
        // El listón vivía como un `3` suelto en el shell. Mientras estuvo allí,
        // el núcleo no podía saber si lo devuelto servía, y por eso no podía
        // probar con otro. Pedir más de los que caben no terminaría nunca.
        assert!(MIN_UTILES <= MAX, "pedir más de los que caben no acaba nunca");
    }

    #[test]
    fn el_embebedor_no_escribe_atajos() {
        // `nomic-embed-text` no tiene `/api/chat`, y es de los más pequeños que
        // suele haber instalados: sin excluirlo saldría elegido casi siempre.
        assert_eq!(elige(&["nomic-embed-text".into()]), None);
        assert_eq!(
            elige(&["nomic-embed-text".into(), "qwen3:4b".into()]).as_deref(),
            Some("qwen3:4b")
        );
    }

    #[test]
    fn saca_los_atajos_de_una_salida_normal() {
        let s = "ATAJO: Spooler caído | Mira por qué está parado el servicio de impresión \
                 y dime si se puede arrancar.\n\
                 ATAJO: Disco C al 93% | Averigua qué está ocupando el disco C y propón qué \
                 se puede liberar sin riesgo.";
        let v = parse(s);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].etiqueta, "Spooler caído");
        assert!(v[0].orden.starts_with("Mira por qué"));
    }

    #[test]
    fn aguanta_que_el_modelo_lo_adorne() {
        // Viñetas, asteriscos y comillas: lo que hace cualquier modelo pequeño
        // al que se le pide un formato.
        let s = "Aquí tienes los atajos:\n\
                 - **ATAJO:** «Servicios caídos» | Revisa los servicios automáticos que \
                 están parados y dime cuáles importan.\n\
                 Espero que te sirvan.";
        let v = parse(s);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].etiqueta, "Servicios caídos");
    }

    #[test]
    fn el_bloque_de_pensamiento_no_se_cuela() {
        // `qwen3` abre `<think>` siempre, y dentro hay frases con dos puntos y
        // barras que parecen atajos.
        let s = "<think>Vale, el usuario quiere atajos. ATAJO: podría ser | algo así\
                 </think>\nATAJO: RAM al 90% | Dime qué proceso se está comiendo la memoria.";
        let v = parse(s);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].etiqueta, "RAM al 90%");
    }

    #[test]
    fn un_comando_no_pasa_por_orden() {
        // Si el modelo ignora la regla, ese atajo mandaría a Lucy un comando sin
        // revisar, saltándose el paso en el que el operador lo aprueba.
        let s = "ATAJO: Servicios | Get-Service | Where-Object {$_.Status -eq 'Stopped'}\n\
                 ATAJO: Ver logs | ```powershell\nGet-EventLog System\n```";
        assert!(parse(s).is_empty(), "un comando se ha colado como orden");
    }

    #[test]
    fn lo_que_no_encaja_se_tira_sin_llevarse_lo_demas() {
        let s = "ATAJO: sin barra y sin nada\n\
                 ATAJO: Corta | corta\n\
                 ATAJO: Una etiqueta francamente demasiado larga para un chip | Esta orden \
                 sí tiene longitud suficiente para valer.\n\
                 ATAJO: Buena | Revisa el estado del cortafuegos y dime si hay alguna regla \
                 que sobre.";
        let v = parse(s);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!(v[0].etiqueta, "Buena");
    }

    #[test]
    fn no_repite_la_misma_etiqueta() {
        // Los modelos pequeños se enrocan y devuelven la misma cuatro veces con
        // distinta redacción.
        let s = "ATAJO: Disco | Averigua qué ocupa el disco y propón qué liberar.\n\
                 ATAJO: disco | Mira el espacio libre del disco y dime si preocupa.";
        assert_eq!(parse(s).len(), 1);
    }

    #[test]
    fn nunca_devuelve_mas_de_los_que_caben() {
        let mut s = String::new();
        for i in 0..9 {
            s.push_str(&format!(
                "ATAJO: Cosa {i} | Revisa la cosa número {i} de este equipo y cuéntame.\n"
            ));
        }
        assert_eq!(parse(&s).len(), MAX);
    }

    #[test]
    fn con_privacidad_los_atajos_no_salen_del_equipo() {
        // El contexto que viaja son los servicios caídos y los últimos errores
        // del log. Es exactamente lo que ese modo promete que no sale de aquí, y
        // que sea para adornar una pantalla no lo hace menos cierto.
        assert_eq!(elige_fuente(&[], true), None);
    }

    #[test]
    fn manda_el_local_aunque_haya_nube() {
        match elige_fuente(&["qwen3:0.6b".into()], false) {
            Some(Fuente::Local(m)) => assert_eq!(m, "qwen3:0.6b"),
            otro => panic!("tenía que elegir el local, salió {otro:?}"),
        }
    }

    #[test]
    fn no_haberlos_pedido_nunca_cuenta_como_vencido() {
        // Si `None` no contara, los atajos no se escribirían jamás en una
        // instalación nueva: se quedarían esperando a que venciera algo que no
        // ha empezado.
        assert!(vencido(None, 1_000));
        assert!(!vencido(Some(1_000), 1_000));
        assert!(!vencido(Some(1_000), 1_000 + CADA_SECS - 1));
        assert!(vencido(Some(1_000), 1_000 + CADA_SECS));
        // Y un reloj que va hacia atrás: sin esto, cambiar la hora del equipo
        // congelaría los atajos hasta que el reloj alcanzara la marca otra vez.
        assert!(vencido(Some(9_000), 1_000));
    }

    #[test]
    fn el_plazo_es_de_medio_dia_y_no_de_minutos() {
        // Un equipo no cambia en veinte minutos: si el disco se llena hoy,
        // mañana sigue lleno. Refrescar a menudo daría los mismos atajos
        // escritos de otra manera, y con el respaldo de nube sería un goteo de
        // céntimos por reescribir lo que ya estaba bien.
        assert!(CADA_SECS >= 6 * 3_600, "un plazo corto convierte esto en un gasto");
    }

    /// Corre la cadena entera de atajos contra el Ollama de ESTA máquina.
    ///
    /// `cargo test -p lucy-core que_atajos_salen -- --ignored --nocapture`
    ///
    /// NO ES UNA COMPROBACIÓN, ES UN INSTRUMENTO. Está aquí porque el operador
    /// preguntó si los atajos de la pantalla de inicio podían ser dinámicos — y
    /// lo son desde hace tiempo: los escribe un modelo local. Lo que pasa es que
    /// cuando no salen, NO SE VE NADA. El fallo se traga a propósito —avisar de
    /// que no se pudo embellecer una pantalla vacía sería ruido— y el efecto
    /// secundario es que la función es indistinguible de no existir.
    ///
    /// Esto la hace visible: qué modelo se elige, qué contesta, y si pasa el
    /// listón de tres que exige el shell.
    #[test]
    #[ignore]
    fn que_atajos_salen() {
        let instalados = crate::chat::list_models();
        println!("\nmodelos instalados: {instalados:?}");
        for m in &instalados {
            println!("   {m}  -> tamaño leído: {:?}", crate::prompt::tam_b(m));
        }
        let Some(f) = elige_fuente(&instalados, false) else {
            println!("\nNO HAY QUIEN los escriba: por eso salen los de fábrica.");
            return;
        };
        println!("\nelegido: {f:?}  (el más pequeño de los de texto)");

        // Una foto plausible: el contexto es lo que el modelo va a mirar, y con
        // ceros contestaría sobre una máquina que no existe.
        let s = crate::system::SysSnapshot {
            host: "WORSKTATION-16".into(),
            os: "Windows 11 Pro".into(),
            kernel: String::new(),
            cpu_brand: "AMD Ryzen 9 8940HX".into(),
            cpu_pct: 34.0,
            cpu_medida: true,
            per_core: vec![],
            mem_used: 15_000_000_000,
            mem_total: 33_500_000_000,
            swap_used: 0,
            swap_total: 0,
            uptime_secs: 129_014,
            cores: 32,
            nucleos_fisicos: 0,
            cpu_mhz: 0,
            disks: vec![crate::system::DiskInfo {
                name: "C".into(),
                mount: "C:".into(),
                total: 1_000_000_000_000,
                avail: 470_000_000_000,
                soporte: crate::system::Soporte::Desconocido,
                fs: String::new(),
                extraible: false,
            }],
        };
        let ctx = contexto(&s, &[], &[]);
        println!("\ncontexto que se le manda:\n{ctx}\n");

        // SE PRUEBAN TODOS, no solo el elegido. La pregunta que hay que
        // contestar no es «¿funciona?» sino «¿con cuál funciona?», y eso decide
        // si lo que hay que arreglar es el formato o la elección de modelo.
        let candidatos: Vec<String> = instalados
            .iter()
            .filter(|m| {
                let b = m.to_ascii_lowercase();
                !b.contains("embed") && !b.contains("bge-") && !b.contains("minilm")
            })
            .cloned()
            .collect();
        for m in candidatos {
            println!("\n══════ {m} ══════");
            match pide(&ctx, &m) {
                Ok((chips, ent, sal, crudo)) => {
                    println!("--- tal cual ---\n{}\n---", crudo.trim());
                    println!("{} atajos reconocidos ({ent} dentro, {sal} fuera)", chips.len());
                    for c in &chips {
                        println!("   «{}» -> {}", c.etiqueta, c.orden);
                    }
                    // El listón: por debajo de `MIN_UTILES` se descartan TODOS y
                    // la pantalla se queda con los de fábrica.
                    println!(
                        "{}",
                        if chips.len() >= MIN_UTILES {
                            ">>> PASA el listón"
                        } else {
                            ">>> NO llega al listón: se prueba con el siguiente"
                        }
                    );
                }
                Err(e) => println!("falló: {e}"),
            }
        }

        // Y AHORA LO QUE HACE LA APLICACIÓN DE VERDAD. Lo de arriba dice quién
        // sabe; esto dice si lo que se pone en pantalla lo encuentra.
        println!("\n═════════ lo que sale por la puerta ═════════");
        match escribe(&instalados, false, &ctx) {
            Some((chips, ent, sal, modelo)) => {
                println!("lo resolvió «{modelo}» ({ent} dentro, {sal} fuera acumulados)");
                for c in &chips {
                    println!("   «{}» -> {}", c.etiqueta, c.orden);
                }
            }
            None => println!("NINGUNO supo: la pantalla se queda con los de fábrica."),
        }
        println!();
    }

    #[test]
    fn el_contexto_dice_lo_que_esta_mal_y_cabe_en_un_parrafo() {
        let s = crate::system::SysSnapshot {
            host: "SRV-04".into(),
            os: "Windows".into(),
            kernel: String::new(),
            cpu_brand: String::new(),
            cpu_pct: 12.0,
            cpu_medida: true,
            per_core: Vec::new(),
            mem_used: 6_000_000_000,
            mem_total: 8_000_000_000,
            swap_used: 0,
            swap_total: 0,
            uptime_secs: 0,
            cores: 8,
            nucleos_fisicos: 0,
            cpu_mhz: 0,
            disks: Vec::new(),
        };
        let caidos = vec![crate::system::DownService { name: "Spooler".into(), exit_code: 0 }];
        let t = contexto(&s, &caidos, &["error de red".into()]);
        assert!(t.contains("SRV-04"));
        assert!(t.contains("CAÍDOS (1): Spooler"), "{t}");
        assert!(t.contains("75% ocupada"), "{t}");
        // Que quepa: un 0.6B con un informe delante deja de mirar los datos y se
        // pone a repetir el formato del ejemplo.
        assert!(t.chars().count() < 900, "el contexto son {} caracteres", t.chars().count());
    }
}
