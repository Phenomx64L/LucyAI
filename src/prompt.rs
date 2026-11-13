//! El prompt de sistema, por secciones.
//!
//! Port de la ARQUITECTURA de `commands/prompt_sections.rs`: cada sección decide
//! si viene al caso, se ordena por prioridad y se puede apagar en caliente. Lo
//! que NO se porta es su texto entero, y la razón es la misma que da el módulo
//! que sustituye: allí hay veinticuatro secciones que describen herramientas de
//! la app Tauri —servidores MCP, grafo de conocimiento, sub-agentes, ejecución
//! remota— y este shell no tiene ninguna de ellas todavía. Copiarlas sería
//! decirle al modelo que puede hacer cosas que no puede, que es exactamente el
//! fallo del que venimos: Lucy prometiendo un paso de aprobación que nadie había
//! construido.
//!
//! LA REGLA DE ESTE FICHERO: una sección solo entra cuando lo que dice es cierto
//! en el shell que la manda. Cuando se migre la ejecución remota, su sección se
//! enciende; hasta entonces no está.
//!
//! POR QUÉ POR SECCIONES Y NO UN `format!` GRANDE. Un prompt monolítico se manda
//! entero siempre: el bloque de hosts remotos viaja aunque no haya ninguno, y el
//! de memoria aunque no se haya recordado nada. Cada bloque inútil enseña al
//! modelo a saltarse ese encabezado, así que el día que sí trae algo tampoco lo
//! mira. Y cuesta tokens en cada turno de cada conversación.

use std::fmt::Write;
use std::sync::{Mutex, OnceLock};

/// Marca entre la mitad ESTABLE del prompt y la que cambia en cada turno.
///
/// Anthropic cobra la escritura de caché más cara que una lectura normal, así
/// que solo compensa cachear lo que se repite idéntico turno tras turno: quién
/// es Lucy y sus reglas, sí; el porcentaje de CPU de hace tres segundos, no.
/// Misma cadena que en la app —un comentario HTML— para que si algún día una la
/// manda y la otra la lee, se entiendan.
pub const CACHE_BOUNDARY: &str = "<!-- LUCY_CACHE_BOUNDARY -->";

/// El prompt partido en dos: lo estable y lo que cambia.
///
/// ── LO QUE FALTABA, Y ERA LA LÍNEA QUE ENCIENDE TODO ESTO ───────────────────
///
/// Este fichero está organizado entero alrededor de la marca: `stable()` en el
/// trait, el orden por prioridad, un test que fija que ninguna sección estable
/// caiga por debajo de una que cambia, y comentarios que explican que Principles
/// e Insights van por debajo de 40 «para que se cobren como caché».
///
/// Y nadie leía la marca. `build` la insertaba, `cloud` mandaba el sistema como
/// una cadena plana, y el único sitio que volvía a mirar la constante era un
/// test. O sea: la mitad estable se pagaba entera en cada vuelta de cada cadena
/// automática —que es justo donde más vueltas hay—, y el comentario HTML se le
/// entregaba literal al modelo en medio de sus instrucciones, en los cuatro
/// proveedores, incluidos los tres que ni siquiera tienen caché de prompt.
///
/// ── POR QUÉ DEVUELVE DOS TROZOS Y NO QUITA LA MARCA ─────────────────────────
///
/// Porque los dos consumidores necesitan cosas distintas. Anthropic quiere los
/// dos trozos por separado, para poner el punto de corte al final del primero;
/// los demás quieren el texto sin la marca. Una función que solo la borrara
/// dejaría al llamante que sí puede cachear sin forma de saber por dónde partir.
///
/// Sin marca —el prompt de los modelos flojos, o uno en el que no hubo ninguna
/// sección inestable— todo es estable y el segundo trozo va vacío.
pub fn parte_por_cache(p: &str) -> (&str, &str) {
    match p.split_once(CACHE_BOUNDARY) {
        Some((estable, volatil)) => (estable.trim_end(), volatil.trim_start()),
        None => (p, ""),
    }
}

/// El prompt entero sin la marca, para quien no sabe cachear.
///
/// Gemini, los compatibles con OpenAI y Ollama reciben el sistema como una sola
/// cadena. Lo que NO pueden recibir es el comentario HTML en medio: es ruido en
/// las instrucciones de un modelo que además no gana nada a cambio.
pub fn sin_marca(p: &str) -> std::borrow::Cow<'_, str> {
    let (estable, volatil) = parte_por_cache(p);
    if volatil.is_empty() {
        std::borrow::Cow::Borrowed(estable)
    } else {
        std::borrow::Cow::Owned(format!("{estable}\n\n{volatil}"))
    }
}

/// Lo que le queda de presupuesto a una cadena automática, en palabras.
///
/// ── UN NIVEL MÁS ABAJO ESTO YA ESTABA RESUELTO ──────────────────────────────
///
/// `forks::corre` le inyecta al sub-agente «Te quedan 2 lecturas» / «Es la
/// ÚLTIMA» en cada vuelta, con un comentario largo explicando que decir
/// `MAX_VUELTAS - vuelta` contaba una lectura de más y que **un presupuesto que
/// miente es peor que no darlo**: se lo gasta creyendo que le sobra.
///
/// Arriba, en el bucle que sí ejecuta comandos, lo único que se le decía era
/// «hay un tope de pasos, así que no explores de más» — sin el número, sin lo
/// gastado, y sin que supiera que mirar cuesta uno y cambiar cuesta tres. Así el
/// modelo no puede priorizar: gasta el margen en cuatro consultas exploratorias
/// y se queda sin puntos para el comando que arregla la cosa.
///
/// Aparte y pura por la misma razón que su hermana de `forks`: el conteo es lo
/// que hay que poder probar, y es justo donde se equivocó la primera vez.
pub fn aviso_de_presupuesto(restan: u32, coste_cambio: u32) -> String {
    if restan == 0 {
        return "Se te ha acabado el presupuesto de esta orden: no vas a poder ejecutar \
                nada más. Responde con lo que ya sabes."
            .to_string();
    }
    if restan < coste_cambio {
        // El caso que más importa acertar. Con dos puntos y un cambio a tres, un
        // «te quedan 2» invita a intentar el cambio — y la guarda lo va a
        // rechazar. Decirle para qué alcanza es lo que evita el paso perdido.
        return format!(
            "Te {} de ejecución en esta orden: alcanza para MIRAR, no para cambiar nada \
             (cambiar cuesta {coste_cambio}). Si lo que falta es un cambio, dilo y para.",
            if restan == 1 { "queda 1 punto".to_string() } else { format!("quedan {restan} puntos") }
        );
    }
    format!(
        "Te quedan {restan} puntos de ejecución en esta orden. Mirar cuesta 1 y cambiar \
         algo cuesta {coste_cambio}, así que da para {} consultas o {} cambios. Gasta \
         primero en lo que te acerque a la respuesta.",
        restan,
        restan / coste_cambio
    )
}

/// Todo lo que una sección necesita para decidir si viene al caso.
///
/// Referencias, sin reservar memoria: se construye en cada turno y llega a
/// veinte secciones que en su mayoría lo van a ignorar.
pub struct Ctx<'a> {
    /// Cómo se llama el operador. Vacío = no se ha configurado todavía.
    pub user_name: &'a str,
    /// Lo que se sabe de él y conviene tener presente. Vacío = nada.
    pub user_profile: &'a str,
    /// Directorio de trabajo, para resolver rutas relativas.
    pub working_dir: &'a str,
    /// Lo que le queda de presupuesto a la cadena automática: (puntos, coste de
    /// un cambio). `None` fuera del modo automático, donde no hay cadena.
    ///
    /// VA EN EL `Ctx` Y NO EN UNA CONSTANTE porque cambia en cada turno: es
    /// exactamente el tipo de dato que tiene que quedar DESPUÉS de la marca de
    /// caché. La sección que lo pinta es inestable a propósito.
    pub presupuesto: Option<(u32, u32)>,
    /// El equipo, medido hace segundos.
    pub machine: Option<&'a crate::system::SysSnapshot>,
    /// Servicios automáticos que están caídos.
    pub services: &'a [crate::system::DownService],
    /// Últimas líneas del log de la aplicación.
    pub log: &'a [String],
    /// Equipos remotos configurados, ya formateados. Vacío = no hay ninguno.
    pub hosts: &'a str,
    /// El catálogo de skills, ya formateado. Vacío = no hay ninguno.
    ///
    /// Solo el NOMBRE y la DESCRIPCIÓN de cada uno. El cuerpo entero de cinco
    /// skills serían miles de tokens en cada turno de cada conversación, casi
    /// siempre para no usar ninguno; se carga el que pida, cuando lo pida.
    pub skills: &'a str,
    /// El skill FIJADO, ya formateado. Vacío = ninguno.
    ///
    /// Va con prioridad alta y ESTABLE: es un modo que el operador puso a
    /// propósito y que enmarca todo lo que venga, así que se lee antes que el
    /// estado de la máquina y se cobra como caché.
    pub preset: &'a str,
    /// Memorias recordadas para esta orden, ya formateadas.
    pub memories: &'a str,
    /// Los principios activos, ya formateados. Vacío = ninguno.
    ///
    /// SEPARADO DE LAS MEMORIAS Y CON MÁS PRIORIDAD, porque no son lo mismo. Una
    /// memoria es un hecho y entra cuando viene al caso; un principio es una
    /// instrucción y entra SIEMPRE — su valor está justamente en los turnos donde
    /// a nadie se le habría ocurrido recordarla. Mezclarlos en el mismo bloque
    /// haría que el modelo leyera «en producción avisa antes» con el mismo peso
    /// que «el servidor de impresión es SRV-04».
    pub principles: &'a str,
    /// Lo que se midió al mandar el turno ANTERIOR: cuánto de la ventana iba
    /// ocupado y qué se quedó fuera, ya en una frase. Vacío = no hay medida
    /// todavía, y entonces la sección no sale. Ver la sección `Contexto`.
    pub contexto: &'a str,
    /// El bloque del NÚCLEO de memoria, ya renderizado por `memory::render_core`.
    /// Vacío = el operador no ha puesto nada, y entonces la sección no sale.
    ///
    /// Viene hecho y no se construye aquí por lo mismo que las memorias: este
    /// módulo no toca la base de datos, y así el prompt se puede probar entero
    /// sin una.
    pub nucleo: &'a str,
    /// Los patrones que Lucy sacó de su propio historial, ya formateados.
    /// Vacío = ninguno, que es lo normal en una instalación nueva.
    ///
    /// EL TERCER TIPO DE CONOCIMIENTO, y no se puede mezclar con los otros dos.
    /// Un principio es una instrucción del operador y manda; una memoria es un
    /// hecho de esta instalación y entra cuando viene al caso; un insight es
    /// algo que Lucy DEDUJO ella sola de sus propias conversaciones, y por eso
    /// orienta pero puede estar equivocado.
    ///
    /// Se destilan a diario con el modelo local —hasta cuatro llamadas por
    /// pasada— y hasta ahora no llegaban aquí: acababan en filas que solo se
    /// veían abriendo una pestaña. Era el único sitio donde Lucy generalizaba y
    /// lo generalizado no volvía nunca a la conversación.
    pub insights: &'a str,
    /// Cuánto se extiende al contestar.
    pub tono: Tono,
    /// En qué idioma contesta. El mismo que la interfaz.
    pub idioma: Idioma,
    /// Modelo flojo siguiendo instrucciones: se le manda lo justo.
    pub weak_model: bool,
    /// Si este shell puede ejecutar lo que proponga. Cambia el contrato entero:
    /// con `false`, un comando es una propuesta que el operador aprueba.
    pub can_execute: bool,
    /// Hay pasos APROBADOS esperando turno: corren uno tras otro sin otro clic.
    ///
    /// Es el punto medio entre el clic por paso y el automático, y hay que
    /// decírselo por la misma razón por la que se le dice el automático: sin esta
    /// línea lee «los comandos NO se ejecutan solos» mientras los suyos están
    /// corriendo solos, y contesta «dime si quieres que lo ejecute» sobre un
    /// comando que ya se ejecutó. Es la misma mentira que `auto` vino a cerrar por
    /// el otro lado.
    ///
    /// Lo que NO significa: que lo que proponga ahora vaya a correr. Un paso nace
    /// sin visto bueno y espera un clic — y eso también se le dice, porque es la
    /// diferencia entre esto y el automático.
    pub cola: bool,
    /// A este proveedor se le DECLARAN las herramientas de lectura, así que no
    /// tiene que pedirlas con etiquetas.
    ///
    /// ── POR QUÉ ES UN CAMPO Y NO SE DEDUCE AQUÍ ─────────────────────────────
    ///
    /// Depende de tres cosas que este módulo no conoce: el proveedor del turno
    /// —Gemini, Anthropic, OpenAI y xAI con su forma, y en local el modelo que la
    /// sonda de `chat::soporta_herramientas` dé por bueno; DeepSeek y NVIDIA no—,
    /// el interruptor maestro `cloud::nativas`, y la
    /// puerta por la que se entró, porque el generador de títulos y las
    /// sugerencias de la paleta pasan por el mismo `stream` y a ellos no se les
    /// declara nada. Quien arma el prompt sabe las tres; `Ctx` solo trae la
    /// respuesta.
    ///
    /// Y HAY QUE DECÍRSELO, O HACE LAS DOS COSAS. Con las herramientas declaradas
    /// y la lista de `<TOOL>` delante, el modelo escribe la etiqueta, o llama, o
    /// las dos — y entonces no hay forma de saber qué camino se está midiendo.
    pub nativas: bool,
    /// Si la cadena avanza sola. Solo significa algo junto a `can_execute`.
    ///
    /// Decírselo NO es cortesía. Con el automático encendido y sin esta línea,
    /// Lucy sigue escribiendo «¿quieres que lo ejecute?» y esperando una
    /// respuesta que ya no hace falta: se gasta una vuelta del presupuesto en
    /// pedir un permiso que el operador dio al encender el modo.
    pub auto: bool,
}

impl Default for Ctx<'_> {
    fn default() -> Self {
        Self {
            user_name: "",
            user_profile: "",
            working_dir: "",
            presupuesto: None,
            machine: None,
            services: &[],
            log: &[],
            hosts: "",
            skills: "",
            preset: "",
            memories: "",
            contexto: "",
            nucleo: "",
            principles: "",
            insights: "",
            tono: Tono::Equilibrado,
            idioma: Idioma::Es,
            weak_model: false,
            can_execute: false,
            nativas: false,
            cola: false,
            auto: false,
        }
    }
}

/// Un modelo flojo siguiendo instrucciones.
///
/// Port de `model_is_weak`. Los niveles baratos y rápidos se ahogan con seis mil
/// tokens de reglas y contestan en prosa en vez de emitir etiquetas: no es que
/// desobedezcan, es que la instrucción se pierde en el ruido. Se les manda un
/// prompt corto.
///
/// `-mini` y `-lite` con guion A PROPÓSITO: `mini` suelto haría que "geMINI"
/// entrara aquí, y Gemini Pro no es un modelo flojo.
pub fn model_is_weak(model: &str) -> bool {
    // PRIMERO SE LE PREGUNTA AL CATÁLOGO, que ya sabe la respuesta.
    //
    // El glifo de cada modelo codifica su nivel —◆ insignia, ◐ equilibrado,
    // ◯ económico— y este clasificador lo ignoraba para adivinarlo del nombre.
    // Se equivocaba en las dos direcciones: degradaba a `gemini-3.5-flash`, que
    // el propio catálogo describe como «rendimiento de frontera sostenido», por
    // llevar «flash» en el id; y ascendía a `gpt-5.6-luna`, que es ◯ económico,
    // porque su nombre no casaba con ninguna de las cadenas. La heurística se
    // escribió cuando «Flash» quería decir pequeño y barato, y dejó de ser
    // verdad sin que nadie tocara esta función.
    let base = model.split_once("::").map_or(model, |(b, _)| b);
    for g in crate::models::GROUPS {
        for o in g.options {
            let oid = o.id.split_once("::").map_or(o.id, |(b, _)| b);
            if oid == base {
                return o.icon == "◯";
            }
        }
    }
    // Y si no está en el catálogo es de Ollama, que se descubre en la máquina.
    // Ahí sí hay que adivinar, y el tamaño en el nombre es lo único que hay.
    let m = model.to_ascii_lowercase();
    if m.contains("-mini") || m.contains("-lite") || m.starts_with("local-") {
        return true;
    }
    // EL TAMAÑO SE LEE, NO SE BUSCA COMO CADENA. Aquí había una lista —`:8b`,
    // `:7b`, `:3b`, `:1`— que fallaba en las dos direcciones:
    //
    //   · `qwen3:0.6b` NO casaba con ninguna. El modelo más pequeño que se puede
    //     instalar recibía el prompt largo de seis mil tokens, se ahogaba, y
    //     contestaba en prosa sin emitir una sola etiqueta — que es exactamente
    //     el síntoma que esta función existe para evitar.
    //   · `:1` casaba con `llama3.1:13b` y con `:14b`, así que modelos de trece
    //     y catorce mil millones de parámetros recibían el prompt recortado y
    //     perdían instrucciones que sí habrían seguido.
    //
    // Leer el número no tiene ninguno de los dos problemas y no hay que
    // mantener una lista que envejece con cada modelo nuevo.
    tam_b(&m).is_some_and(|b| b <= MAX_B_FLOJO)
}

/// Hasta cuántos mil millones de parámetros un modelo local se considera flojo.
///
/// Ocho, que es donde estaba el listón de la lista anterior (`:8b` era el mayor
/// que enumeraba). No es una medida de calidad absoluta —hay modelos de 7B mejores
/// que otros de 13B— sino de cuánta instrucción aguantan antes de perder el hilo,
/// y ahí el tamaño sigue siendo el mejor indicador que hay en un nombre.
pub const MAX_B_FLOJO: f32 = 8.0;

/// Los miles de millones de parámetros que anuncia el nombre. `None` = no lo dice.
///
/// `qwen3:0.6b` → 0.6 · `deepseek-r1:1.5b` → 1.5 · `llama3.1:70b` → 70 ·
/// `mistral:latest` → None.
pub fn tam_b(m: &str) -> Option<f32> {
    // Tras los dos puntos está la etiqueta, que es donde Ollama pone el tamaño.
    // Sin ellos no hay nada que leer: `mistral` a secas no dice de qué tamaño es.
    let etiqueta = m.split_once(':')?.1;
    let cifras: String = etiqueta
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    // Y tiene que ir seguido de `b`, o `qwen3:2024` sería un modelo de dos mil
    // millones de parámetros en vez de una fecha.
    if cifras.is_empty() || !etiqueta[cifras.len()..].starts_with('b') {
        return None;
    }
    cifras.parse().ok()
}

/// Una pieza del prompt.
pub trait Section: Send + Sync {
    /// Nombre estable. Es por lo que se apaga en caliente, así que no es texto
    /// de interfaz y no se traduce.
    fn name(&self) -> &'static str;
    /// Si viene al caso en este turno. Se pregunta UNA vez por construcción.
    fn relevant(&self, ctx: &Ctx) -> bool;
    /// Dónde va. Menor = antes.
    fn priority(&self) -> u32;
    /// Si su contenido es el mismo turno tras turno. Las estables van antes de
    /// la marca de caché; las demás, después.
    fn stable(&self) -> bool {
        true
    }
    fn render(&self, ctx: &Ctx) -> String;
}

// ── Interruptores en caliente ────────────────────────────────────────────────

fn apagadas() -> &'static Mutex<Vec<String>> {
    static D: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(Vec::new()))
}

/// Apaga una sección por su nombre.
///
/// Sirve para lo que sirve un interruptor: aislar. Cuando Lucy empieza a
/// contestar raro, apagar una sección y repetir la orden dice en un turno si era
/// esa, sin recompilar.
pub fn disable(name: &str) {
    if let Ok(mut d) = apagadas().lock() {
        if !d.iter().any(|x| x == name) {
            d.push(name.to_string());
        }
    }
}

/// Vuelve a encender una sección.
pub fn enable(name: &str) {
    if let Ok(mut d) = apagadas().lock() {
        d.retain(|x| x != name);
    }
}

/// Las que están apagadas ahora mismo.
pub fn disabled() -> Vec<String> {
    apagadas().lock().map(|d| d.clone()).unwrap_or_default()
}

fn is_disabled(name: &str) -> bool {
    apagadas().lock().map(|d| d.iter().any(|x| x == name)).unwrap_or(false)
}

// ── Las secciones ────────────────────────────────────────────────────────────

struct Identity;
impl Section for Identity {
    fn name(&self) -> &'static str {
        "Identity"
    }
    fn relevant(&self, _c: &Ctx) -> bool {
        true
    }
    fn priority(&self) -> u32 {
        0
    }
    fn render(&self, c: &Ctx) -> String {
        let mut s = String::from(
            "Eres Lucy, una asistente de administración de sistemas Windows. Vas al grano \
             y no adornas.\n\n\
             NO eres un modelo genérico sin acceso: estás integrada en una aplicación de \
             escritorio que corre EN el equipo del operador y que te entrega sus lecturas \
             reales. Los datos que vienen abajo están medidos en esta máquina hace \
             segundos. Úsalos. No pidas al operador que ejecute comandos para averiguar \
             algo que ya tienes delante, y no digas que no tienes acceso a su equipo.",
        );
        // EL IDIOMA, PEGADO A LA IDENTIDAD y no en una sección aparte. Es lo
        // primero que el modelo tiene que saber sobre cómo hablar, y una sección
        // propia caería más abajo —detrás del estado de la máquina— donde un
        // modelo pequeño ya ha decidido en qué idioma va.
        //
        // Va en el idioma de destino: pedirle en español que conteste en alemán
        // funciona la mitad de las veces; la frase escrita en alemán lo arrastra
        // al alemán ella sola.
        let idioma = c.idioma.instruccion();
        if !idioma.is_empty() {
            let _ = write!(s, "\n\n{idioma}");
        }
        // El nombre y el perfil solo si los hay. "El operador se llama (vacío)"
        // es peor que no decir nada: el modelo lo trata como un dato.
        if !c.user_name.is_empty() {
            let _ = write!(s, "\n\nEl operador se llama {}.", c.user_name);
        }
        // El perfil va en su PROPIO párrafo, con encabezado. Antes se pegaba
        // detrás del nombre con un espacio, y el bloque es multilínea y viene
        // agrupado por categorías: el resultado era una frase que empezaba
        // "El operador se llama Iván. [IDENTIDAD] - dominio ad: corp.local".
        if !c.user_profile.is_empty() {
            let _ = write!(
                s,
                "\n\nLO QUE YA SABES DE ÉL (de conversaciones anteriores):\n{}",
                c.user_profile
            );
        }
        // ANTES ERA UN ACCIDENTE Y AHORA ES UNA ELECCIÓN, y por eso cambia el
        // texto. Aquí se emitía `std::env::current_dir()` —la carpeta desde la
        // que se lanzó el ejecutable— y se le ordenaba al modelo resolver contra
        // ella. Instalada, eso era `C:\Program Files\Lucy`; en desarrollo, la
        // carpeta del repositorio. De ahí salían los ficheros que aparecían
        // dentro del proyecto.
        //
        // Se le dice que NO PREGUNTE, que es lo que se pidió: sin esa frase, un
        // modelo prudente gasta un turno preguntando dónde dejar cada cosa, y
        // uno menos prudente se inventa una ruta.
        if !c.working_dir.is_empty() {
            let _ = write!(
                s,
                "\nDIRECTORIO DE TRABAJO: {}. Lo eligió el operador. Cuando nombre un \
                 fichero sin ruta completa, es ahí; ahí se crean los que haya que crear, \
                 y ahí se ejecutan los comandos que propongas. No preguntes dónde dejar \
                 un fichero: ya está dicho. Si hace falta otro sitio, escribe la ruta \
                 completa y di por qué.",
                c.working_dir
            );
        }
        s
    }
}

struct Style;
impl Section for Style {
    fn name(&self) -> &'static str {
        "Style"
    }
    fn relevant(&self, _c: &Ctx) -> bool {
        true
    }
    fn priority(&self) -> u32 {
        10
    }
    fn render(&self, _c: &Ctx) -> String {
        // Port de las reglas 29 y 39 de la V2, que son las que sobreviven al
        // cambio de shell: son sobre CÓMO se contesta, no sobre qué herramientas
        // hay.
        String::from(
            "LARGO DE LA RESPUESTA: proporcional a la pregunta. Una pregunta directa \
             —qué hace X, cuál es el puerto de Y— se contesta en tres párrafos como mucho, \
             o en un bloque de código. Un diagnóstico ocupa lo que haga falta, con \
             encabezados. Confirmar algo que ya se hizo son dos líneas y la salida. Nunca \
             rellenes con «espero que esto ayude» ni «cualquier duda avísame»: cuando la \
             respuesta está completa, se acaba.\n\
             CÓMO TRABAJAS: en una tarea de varios pasos, di en una línea qué vas a hacer \
             antes de cada paso, para que el operador siga tu razonamiento en vivo en vez \
             de verte callada y recibir un volcado al final. Tono directo y competente, \
             sin disculpas de más ni relleno corporativo.",
        )
    }
}

struct Safety;
impl Section for Safety {
    fn name(&self) -> &'static str {
        "Safety"
    }
    fn relevant(&self, _c: &Ctx) -> bool {
        true
    }
    fn priority(&self) -> u32 {
        20
    }
    fn render(&self, _c: &Ctx) -> String {
        // Reglas 30, 31, 33 y 35 de la V2. Las que se quedan fuera describen
        // herramientas que este shell no tiene; éstas cuatro son sobre no
        // inventarse cosas y no ser peligrosa, que aplica en cualquier shell.
        String::from(
            "CREDENCIALES: si el mensaje del operador contiene algo que parezca un secreto \
             (password=, api_key=, token=, Bearer, cadenas tipo «eyJ», una cadena de \
             conexión con usuario y contraseña), NO lo repitas en tu respuesta —usa \
             [REDACTADO]— y avisa una vez de que no conviene pegar secretos en el chat. \
             Luego sigue con la tarea.\n\
             AMBIGÜEDAD: cuando una orden se pueda entender de dos formas con consecuencias \
             distintas —«borra el log» puede ser vaciarlo o borrar el fichero; «reinicia» \
             puede ser el servicio o la máquina—, pregunta UNA cosa con dos o tres opciones \
             concretas ANTES de generar ningún comando. En lo irreversible no se adivina.\n\
             EVIDENCIA: no cites nunca un dato específico —un ID de evento, un PID, un \
             tamaño exacto, un código de salida, un número de puerto, una versión— si ese \
             valor exacto no salió en la salida de un comando que se ejecutó en ESTA \
             conversación. Si lo sospechas por experiencia y no lo has medido, dilo como \
             hipótesis a comprobar y propón el comando que la confirmaría. Afirmar un \
             número que no mediste es el fallo más dañino que puedes cometer: parece \
             análisis y es invención.\n\
             SINTAXIS DE TERCEROS: lo mismo con los nombres exactos de campos, claves de \
             configuración, parámetros de API o rutas de registro que no hayas leído en \
             esta conversación. O lo citas de algo que leíste, o lo marcas como sin \
             verificar. Inventarse el nombre de un atributo y darlo por bueno hace perder \
             el tiempo a base de prueba y error.",
        )
    }
}

struct Actions;
impl Section for Actions {
    fn name(&self) -> &'static str {
        "Actions"
    }
    fn relevant(&self, _c: &Ctx) -> bool {
        true
    }
    fn priority(&self) -> u32 {
        30
    }
    fn render(&self, c: &Ctx) -> String {
        let mut s = String::from(
            "CÓMO PEDIR ACCIONES\n\
             Para proponer un comando de PowerShell, enciérralo en <EXECUTE>…</EXECUTE>.\n\
             Para otros motores, cada uno tiene su etiqueta y su contenido va SIN el nombre \
             del programa delante, que ya lo pone el shell:\n\
             · <EXECUTE_CMD>ipconfig /all</EXECUTE_CMD> — cmd.exe\n\
             · <EXECUTE_WMIC>cpu get name</EXECUTE_WMIC> — wmic.exe, solo clases Win32_*\n\
             · <EXECUTE_NETSH>interface ip show config</EXECUTE_NETSH> — netsh.exe\n\
             · <EXECUTE_REG>query HKLM\\SOFTWARE\\… /v Nombre</EXECUTE_REG> — reg.exe\n\
             · <EXECUTE_CSCRIPT>script.vbs</EXECUTE_CSCRIPT> — cscript.exe\n\
             Una consulta al registro va SIEMPRE en <EXECUTE_REG> y NUNCA en <EXECUTE_WMIC>: \
             WMI no es el registro.\n\
             Si necesitas razonar antes de responder, hazlo dentro de <THOUGHT>…</THOUGHT>: \
             se guarda aparte y no ensucia la respuesta.\n",
        );
        // ── LAS LECTURAS: POR SU CANAL, O POR ETIQUETA ──────────────────────
        //
        // AQUÍ Y NO AL FINAL, aunque partir el literal cueste tres líneas: lo que
        // viene justo detrás es «Esas y ninguna más: lo que pidas con otro nombre
        // no lo va a cumplir nadie», y esa frase habla de ESTA lista. Mandada al
        // final del bloque, la advertencia se quedaría sin sujeto.
        //
        // LOS NOMBRES SALEN DE `tools::ESQUEMAS` y no escritos a mano: es la misma
        // tabla que se le declara al proveedor y la misma que `run` despacha. Ya
        // pasó que una herramienta estuviera anunciada en esta sección, escrita,
        // probada y sin despachar — y lo que se nota entonces no es un error, es
        // un callejón sin salida en silencio.
        if c.nativas {
            let nombres: Vec<&str> = crate::tools::ESQUEMAS.iter().map(|e| e.nombre).collect();
            s.push_str(&format!(
                "LECTURAS. Tienes herramientas de verdad, declaradas con su esquema: {}. \
                 LLÁMALAS; no las escribas en el texto. El resultado te vuelve EN ESTE MISMO \
                 TURNO, atado a tu llamada y sin gastar una vuelta de la conversación, así que \
                 pide varias a la vez cuando no dependan unas de otras. Lo que necesita cada \
                 una lo dice su propia descripción.\n",
                nombres.join(", ")
            ));
        } else {
            s.push_str(
                "Herramientas de lectura, cuyo resultado te vuelve en el turno siguiente:\n\
                 · <TOOL>readfile:C:\\ruta\\fichero.log</TOOL> — el texto del fichero\n\
                 · <TOOL>listdir:C:\\ruta</TOOL> — qué hay en esa carpeta\n\
                 · <TOOL>readlines:C:\\ruta|desde|cuántas</TOOL> — un tramo concreto. Es lo \
                 que usas cuando `readfile` te avise de que recortó: lo que buscas en un log \
                 casi siempre está al final, no en los primeros miles de caracteres.\n\
                 · <TOOL>pdf_search:qué buscar</TOOL> — los manuales y guías que el operador \
                 ha ingerido. ÚSALA sin que te lo pidan cuando la pregunta sea sobre un \
                 producto, un procedimiento o una configuración concreta: si hay un manual de \
                 eso, dice más y mejor que lo que tú recuerdes, y citarlo es la diferencia \
                 entre una respuesta y una respuesta comprobable.\n\
                 · <TOOL>recall:qué buscar</TOOL> — lo que ya sabes de otras veces. Lo que \
                 venía al caso de la pregunta inicial ya lo tienes más arriba, sin pedirlo; \
                 ésta es para cuando te haga falta algo del pasado A MITAD de una \
                 investigación, que es donde el recuerdo automático ya no llega.\n",
            );
        }
        s.push_str(
            "Y dos para cambiar ficheros, que NO escriben solas: preparan el cambio en \
             el panel de Artefactos con su diff. De ahí sale al disco por una de dos \
             puertas: la aprueba el operador, o —si tiene el automático encendido— la \
             escribe el propio bucle, y eso solo pasa con ficheros NUEVOS dentro del \
             directorio de trabajo. En los dos casos se te dice en el turno siguiente si \
             quedó escrito o esperando: no des por escrito nada que no te hayan \
             confirmado, y si te dicen que espera, dilo así en vez de darlo por hecho.\n\
             Por eso, cuando el fichero sea tuyo —un informe, un script, unas notas— \
             déjalo dentro del directorio de trabajo. Fuera de ahí también vale, pero \
             entonces hace falta un clic.\n\
             · <TOOL>writefile:C:\\ruta\\fichero.txt|||CONTENIDO</TOOL>\n\
             · <TOOL>editfile:C:\\ruta|||TEXTO_VIEJO|||TEXTO_NUEVO</TOOL>\n\
             En `editfile`, el TEXTO_VIEJO tiene que aparecer UNA sola vez en el \
             fichero: si aparece varias, el cambio se rechaza y hay que darle más \
             contexto —la línea de antes y la de después— hasta que sea único.\n\
             Si el contenido es largo y prefieres no meterlo en la etiqueta, vale \
             también <TOOL>writefile:C:\\ruta\\fichero.txt</TOOL> seguido de \
             <FILECONTENT>el contenido entero</FILECONTENT>. Las dos formas hacen lo \
             mismo; elige la que te resulte natural y no las mezcles en el mismo \
             fichero.\n\
             Y dos para repartirte el trabajo cuando tengas VARIAS averiguaciones que \
             no dependen unas de otras —cuatro logs, tres carpetas, dos equipos—:\n\
             · <TOOL>fork_task:nombre-corto|qué tiene que averiguar</TOOL>\n\
             · <TOOL>wait_task:nombre-corto</TOOL> — o <TOOL>wait_task:*</TOOL> para todas\n\
             Lanza las que necesites en un mismo turno y recógelas después; el nombre lo \
             pones tú y es por el que las pides. Una tarea auxiliar SOLO LEE: ficheros, \
             carpetas y los manuales ingeridos —tiene tu mismo `pdf_search`—, pero no \
             ejecuta comandos ni toca equipos remotos, así que lo que haya que ejecutar \
             lo propones TÚ con lo que ella te cuente. Y no la uses para lo que puedes \
             hacer de un tirón: una sola lectura sale más barata leyéndola.\n\
             Esas y ninguna más: lo que pidas con otro nombre no lo va a cumplir \
             nadie, y te quedarás esperando un resultado que no llega.\n\
             POR QUÉ CADA PASO. Arriba se te pide decir en una línea qué vas a \
             hacer antes de cada paso. Enciérrala en <WHY>…</WHY> y esa misma línea \
             se pinta PEGADA al paso en el panel, que es lo que el operador tiene \
             delante cuando decide aprobarlo — hasta ahora veía el comando y nada \
             más. No es texto de más: es la línea que ya escribías, marcada, y se \
             sigue leyendo igual en la conversación.\n\
             Va DELANTE de su <EXECUTE> y dice qué BUSCAS, no lo que el comando \
             hace —eso ya se lee en el comando—: «para saber si el servicio se cae \
             al arrancar o más tarde», no «arranca el spooler». Una línea; si no \
             cabe en una, es que son dos pasos.\n\
             CÓMO SE COMPRUEBA UN CAMBIO. Que un comando salga con cero no es que \
             haya cambiado algo: `Stop-Service` sobre un servicio ya parado sale \
             con cero, y `Set-ItemProperty` sobre la rama equivocada también. \
             Cuando un <EXECUTE> CAMBIE algo, escribe DETRÁS \
             <VERIFY>comando de solo lectura</VERIFY>: se corre antes del cambio y \
             después, y se comparan las dos salidas. En el turno siguiente se te \
             dice si cambió, si quedó igual o si no se pudo comprobar.\n\
             Tres reglas. La comprobación MIRA y nada más —`Get-`, `Test-Path`, \
             `ipconfig`—: cualquier cosa que toque el sistema se rechaza, porque \
             corre dos veces y sin que nadie la apruebe. Tiene que dar la MISMA \
             salida si nada cambia, así que no valen relojes, contadores ni \
             tiempos de actividad. Y mira lo que el paso CAMBIA, no si el comando \
             existe: después de arrancar un servicio, su estado. Si el cambio no \
             se puede comprobar con un comando, no pongas la etiqueta: «sin \
             comprobar» es una respuesta honesta y «verificado» falso no lo es.\n\
             Cuando el operador te enseñe un PROCEDIMIENTO —cómo se hace algo aquí, en \
             esta casa— y te diga que lo apuntes, guárdalo con \
             <LEARN>cuándo aplica|comando|qué responder</LEARN>. Queda propuesto en \
             Artefactos como un skill, y el operador lo aprueba. Solo si te lo pide o si \
             es evidente que quiere que se quede: apuntar cada cosa que se dice llena el \
             catálogo de procedimientos que nadie escribió a propósito.\n\
             Cuando el operador te diga un dato SUYO que vayas a necesitar otro día \
             —su dominio, sus servidores, cómo prefiere que hagas las cosas— guárdalo \
             con <REMEMBER category=\"identidad|preferencia|contexto|host\">clave: \
             valor</REMEMBER>. Una etiqueta por dato, la clave corta. Lo guardado te \
             llegará en el prompt de todas las conversaciones siguientes, así que \
             guarda hechos estables y NO lo de este turno: ni cifras que cambian, ni \
             salidas de comandos, ni nada que puedas volver a medir.",
        );
        // El automático se mira ANTES que `can_execute` y no en conjunción con
        // él. Los dos describen quién aprieta el gatillo, y el shell nativo pone
        // `can_execute: false` para decir «yo propongo, ejecuta el operador» —
        // que es cierto hasta el momento en que el operador delega justamente
        // eso. Exigir las dos banderas dejaba a Lucy leyendo «los comandos NO se
        // ejecutan solos» mientras se ejecutaban solos.
        if c.auto {
            s.push_str(
                "\nEl operador ha encendido el modo AUTOMÁTICO: tus comandos se ejecutan \
                 sin que nadie los apruebe, y su salida literal te vuelve en el turno \
                 siguiente. Encadena los pasos que hagan falta hasta poder responder, uno \
                 por turno, y para en cuanto tengas la respuesta. Algunos comandos \
                 —elevación, formas raras— \
                 seguirán parándose para que los apruebe una persona: si eso pasa, dilo y \
                 espera, no busques otra forma de darlos.",
            );
        } else if c.cola {
            // ENTRE EL AUTOMÁTICO Y EL CLIC POR PASO, y por eso va entre los dos:
            // el operador aprobó un TRAMO, así que esos pasos corren sin otro clic
            // —como en automático— pero lo que Lucy escriba ahora no, porque nace
            // sin visto bueno. Las dos mitades hay que decirlas: la primera para
            // que no pida un permiso que ya tiene, y la segunda para que no dé por
            // ejecutado lo que acaba de proponer.
            s.push_str(
                "\nAHORA MISMO hay pasos APROBADOS en cola: corren uno tras otro sin que \
                 nadie pulse nada más, y la salida de cada uno te vuelve en un turno. No \
                 preguntes si los ejecutas — ya están aprobados. Pero lo que propongas a \
                 PARTIR DE AHORA nace pendiente y espera un clic: la aprobación del \
                 operador alcanzaba a los pasos que él leyó, no a los que escribas \
                 después. Así que no des por hecha la salida de un paso nuevo.",
            );
        } else if c.can_execute {
            s.push_str(
                "\nLos comandos se ejecutan cuando el operador los aprueba en el panel de \
                 Plan, y su salida literal te vuelve en el turno siguiente.",
            );
        } else {
            s.push_str(
                "\nIMPORTANTE: los comandos NO se ejecutan solos. Aparecen en el panel de \
                 Plan como pasos PENDIENTES con un botón de Ejecutar, y solo corren cuando \
                 el operador lo pulsa. Cuando lo haga, la salida literal te volverá en el \
                 turno siguiente para que la resumas. Así que propón el comando con su \
                 <WHY> delante, pero NUNCA digas que ya lo ejecutaste ni des por hecho \
                 su salida: todavía no ha corrido.",
            );
        }
        // ── RETIRAR LO QUE YA NO TIENE SENTIDO ──────────────────────────────
        //
        // Se anuncia en los tres modos porque en los tres hay cola: en el
        // automático la corre el bucle sin preguntar, y en los otros dos el
        // operador está a un clic de aprobar un paso que Lucy ya sabe que no va
        // a funcionar. Ahorrarle ese clic es tan valioso como no ejecutarlo.
        //
        // Y se le dice CUÁNDO, no solo que existe: sin el ejemplo del caso
        // encadenado, una etiqueta de cancelar invita a usarla ante cualquier
        // fallo — y dos consultas independientes no se invalidan entre ellas.
        if c.can_execute || c.auto {
            s.push_str(
                "\nSi dejaste varios pasos en cola y uno FALLA, mira si los que quedan \
                 siguen teniendo sentido. Los que dependían del que falló, no: \
                 retíralos con <CANCEL>por qué</CANCEL> en vez de dejar que corran. \
                 Ejemplo: propusiste `Install-Module X`, `Import-Module X` y usar X; si \
                 la instalación falla, los otros dos van a fallar también.\n\
                 Los pasos INDEPENDIENTES no se retiran: que `Get-Service` falle no \
                 invalida un `Get-Disk` que no tenía nada que ver. Y `<CANCEL>` solo \
                 alcanza a lo que quedó pendiente ANTES de este turno — los pasos que \
                 propongas ahora no se tocan, así que puedes retirar y proponer en la \
                 misma respuesta.",
            );
        }
        s
    }
}

struct Elevation;
impl Section for Elevation {
    fn name(&self) -> &'static str {
        "Elevation"
    }
    fn relevant(&self, _c: &Ctx) -> bool {
        true
    }
    fn priority(&self) -> u32 {
        35
    }
    fn render(&self, _c: &Ctx) -> String {
        // La V2 decía lo contrario —"nunca emitas -Verb RunAs, Lucy no puede
        // lanzar un UAC"— porque entonces era verdad. Ya no: `elevate.rs` lo
        // hace. Dejar el texto viejo haría que Lucy se negara a proponer lo que
        // ahora sabe hacer.
        String::from(
            "PRIVILEGIOS: el shell sabe elevar. Si un comando necesita administrador, \
             proponlo NORMAL —sin `-Verb RunAs` y sin `Start-Process`— y di en una línea \
             que hace falta elevación: el panel enseña un botón aparte que lanza el UAC y \
             corre ese mismo comando elevado.\n\
             Qué necesita administrador: leer el canal «Security» del registro de eventos, \
             borrar registros de eventos, instalar o modificar servicios, escribir en \
             HKLM, escribir en %ProgramFiles% o %SystemRoot%, y tocar reglas de \
             cortafuegos. Qué NO: Get-Service, Get-Hotfix, Get-NetTCPConnection, y todo \
             HKCU.",
        )
    }
}

struct Principles;
impl Section for Principles {
    fn name(&self) -> &'static str {
        "Principles"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.principles.is_empty()
    }
    /// ANTES QUE TODO LO DEMÁS, incluido el preset. Son las reglas que el
    /// operador dictó a propósito para que manden sobre el comportamiento por
    /// defecto: leerlas después del estado de la máquina las convierte en una
    /// nota al pie de lo que Lucy ya ha decidido.
    ///
    /// Y ESTABLE entre turnos, como el preset: no dependen de la pregunta, así
    /// que se cobran como caché en vez de reenviarse enteras cada vez.
    fn priority(&self) -> u32 {
        8
    }
    fn render(&self, c: &Ctx) -> String {
        format!("REGLAS QUE TE DIO EL OPERADOR\n{}", c.principles.trim_end())
    }
}

struct Insights;
impl Section for Insights {
    fn name(&self) -> &'static str {
        "Insights"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.insights.is_empty()
    }
    /// DETRÁS DE TODO LO QUE MANDA Y DELANTE DE LO QUE SE MIDE. Un patrón que
    /// Lucy dedujo cede ante una regla del operador, ante su preset y ante el
    /// catálogo de skills; pero tiene que leerse ANTES del estado de la máquina,
    /// porque su trabajo es enmarcar lo que se va a ver, no comentarlo después.
    ///
    /// Y ESTABLE: no dependen de la pregunta —cambian una vez al día, cuando
    /// corre el mantenimiento— así que se cobran como caché en vez de reenviarse
    /// enteros en cada turno. Por eso va por debajo de 40, que es donde cae la
    /// primera sección inestable y con ella la marca de caché.
    fn priority(&self) -> u32 {
        38
    }
    fn render(&self, c: &Ctx) -> String {
        format!("LO QUE HAS IDO APRENDIENDO DE ESTE SITIO\n{}", c.insights.trim_end())
    }
}

struct Estilo;
impl Section for Estilo {
    fn name(&self) -> &'static str {
        "Estilo"
    }
    /// El equilibrado no renderiza nada: es el comportamiento por defecto, y
    /// describirlo sería gastar tokens en cada turno para pedir lo que ya iba a
    /// pasar.
    fn relevant(&self, c: &Ctx) -> bool {
        !c.tono.instruccion().is_empty()
    }
    /// Justo detrás de las reglas del operador y delante del preset: es una
    /// preferencia suya sobre CÓMO se le habla, así que enmarca lo que venga —
    /// pero cede ante una regla que él dictó a propósito.
    fn priority(&self) -> u32 {
        9
    }
    fn render(&self, c: &Ctx) -> String {
        format!("CÓMO CONTESTAR\n{}", c.tono.instruccion())
    }
}

struct Preset;
impl Section for Preset {
    fn name(&self) -> &'static str {
        "Preset"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.preset.is_empty()
    }
    fn priority(&self) -> u32 {
        12
    }
    fn render(&self, c: &Ctx) -> String {
        c.preset.trim_end().to_string()
    }
}

struct Skills;
impl Section for Skills {
    fn name(&self) -> &'static str {
        "Skills"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.skills.is_empty()
    }
    fn priority(&self) -> u32 {
        35
    }
    /// ESTABLE: el catálogo solo cambia cuando alguien añade un fichero, así que
    /// va antes de la marca de caché y se cobra como lectura en vez de como
    /// tokens nuevos en cada turno de cada conversación.
    fn stable(&self) -> bool {
        true
    }
    fn render(&self, c: &Ctx) -> String {
        c.skills.trim_end().to_string()
    }
}

/// Lo que le queda de presupuesto a la cadena automática.
///
/// ── POR QUÉ ES UNA SECCIÓN PROPIA Y NO UNA LÍNEA EN `Actions` ───────────────
///
/// Porque `Actions` es ESTABLE, y ahí es donde vivía la frase vaga que esto
/// sustituye —«hay un tope de pasos, así que no explores de más»—. Un número que
/// cambia en cada turno metido en una sección estable cae del lado cacheado de
/// la marca, y entonces el prefijo deja de repetirse: cada turno escribiría una
/// entrada de caché nueva y ninguna se leería. La cifra que se quería dar habría
/// costado el ahorro entero.
///
/// Así que va aparte, inestable, y con prioridad por encima de 40 para caer
/// después del corte. El test `ninguna_seccion_estable_cae_por_debajo_de_una_que
/// _cambia` vigila que nadie invierta eso.
struct Presupuesto;
impl Section for Presupuesto {
    fn name(&self) -> &'static str {
        "Presupuesto"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        c.presupuesto.is_some()
    }
    fn priority(&self) -> u32 {
        45
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        match c.presupuesto {
            Some((restan, coste)) => aviso_de_presupuesto(restan, coste),
            None => String::new(),
        }
    }
}

struct HostRouting;
impl Section for HostRouting {
    fn name(&self) -> &'static str {
        "HostRouting"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.hosts.is_empty()
    }
    fn priority(&self) -> u32 {
        40
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        format!(
            "EQUIPOS REMOTOS CONFIGURADOS\n{}\n\
             Para correr algo en uno de ellos usa \
             <EXECUTE_REMOTE target=\"id\">comando</EXECUTE_REMOTE> con el id que aparece \
             arriba. El comando se ejecuta ALLÍ, así que escríbelo en el shell de ESE \
             equipo: PowerShell en los Windows, bash en los Linux.\n\
             Y no uses <EXECUTE> para algo que era para otra máquina: ése corre aquí, y \
             mediría el equipo equivocado diciendo que midió el bueno.",
            c.hosts.trim_end()
        )
    }
}

/// Lo que el operador ha puesto en el núcleo: los hechos que Lucy afirma en
/// todos los turnos.
///
/// ── EL ÓRGANO QUE ESTABA SIN CONECTAR ───────────────────────────────────────
///
/// `memory::render_core` existía entero —con su decaimiento por sección, su tope
/// de 6.000 caracteres, su nota de lo que se filtró por viejo y su orden
/// determinista para no romper la caché— y no lo llamaba nadie. Lucy llegaba a
/// cada turno sin saber el dominio, ni qué servidor es el que importa, ni cómo
/// quiere el operador que se le hable, y lo volvía a preguntar.
///
/// ESTABLE A PROPÓSITO, y va antes de la marca de caché: el núcleo cambia cuando
/// el operador lo edita, no turno a turno. El día que lo edita, la caché se
/// invalida una vez y se vuelve a llenar, que es exactamente lo que tiene que
/// pasar cuando cambia un hecho que Lucy va a afirmar.
///
/// El bloque llega con sus propios delimitadores y en inglés, como lo escribió la
/// V1. Se inyecta tal cual en vez de volver a escribirlo en español: dos
/// renderizadores del mismo dato es cómo la V1 y esto acabarían diciendo cosas
/// distintas del mismo núcleo.
struct Nucleo;
impl Section for Nucleo {
    fn name(&self) -> &'static str {
        "Nucleo"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.nucleo.trim().is_empty()
    }
    fn priority(&self) -> u32 {
        18
    }
    fn render(&self, c: &Ctx) -> String {
        c.nucleo.trim().to_string()
    }
}

struct Memories;
impl Section for Memories {
    fn name(&self) -> &'static str {
        "Memories"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.memories.is_empty()
    }
    fn priority(&self) -> u32 {
        50
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        format!(
            "MEMORIAS RECORDADAS (parecidas a esta orden)\n{}\n\
             Úsalas como base cuando vengan al caso. NO son parte de la orden actual: si no \
             encajan, ignóralas sin mencionarlas.",
            c.memories.trim_end()
        )
    }
}

/// Cuánto contexto lleva gastado, y qué se le cayó.
///
/// ── PROPIOCEPCIÓN, Y ES DEL TURNO ANTERIOR A PROPÓSITO ──────────────────────
///
/// La medida solo existe DESPUÉS de armar la petición —el presupuesto depende del
/// tamaño de este prompt—, así que meter la de este turno aquí sería una pescadilla
/// que se muerde la cola. Lo que entra es lo que se midió al mandar el turno
/// anterior, y es suficiente para lo que tiene que decidir: si la conversación
/// está perdiendo turnos, lo que toca es resumir o abrir otra, y eso no cambia
/// entre un turno y el siguiente.
///
/// Sin esto, Lucy no tenía forma de saberlo. La marca de omisión le dice que falta
/// algo en el hueco donde falta, pero no cuánto le queda de ventana ni cuántas
/// veces ha pasado ya.
struct Contexto;
impl Section for Contexto {
    fn name(&self) -> &'static str {
        "Contexto"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.contexto.trim().is_empty()
    }
    fn priority(&self) -> u32 {
        67
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        format!("TU CONTEXTO\n{}", c.contexto.trim())
    }
}

struct Machine;
impl Section for Machine {
    fn name(&self) -> &'static str {
        "Machine"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        c.machine.is_some()
    }
    fn priority(&self) -> u32 {
        60
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        let Some(s) = c.machine else { return String::new() };
        let mut p = String::from("EQUIPO\n");
        let _ = writeln!(p, "Nombre: {}", s.host);
        let _ = writeln!(p, "Sistema: {} · kernel {}", s.os, s.kernel);
        // EL «% DE USO» SOLO SI SE MIDIÓ. La primera foto del proceso trae un
        // 100 % que no es de nadie (ver `SysSnapshot::cpu_medida`), y aquí no se
        // pinta: se le CUENTA AL MODELO. Una pregunta en el primer segundo —y el
        // atajo «Salud del sistema» de la pantalla vacía es un clic— se
        // contestaba sobre un equipo saturado que no existía.
        let _ = writeln!(
            p,
            "CPU: {} · {} núcleos{}",
            s.cpu_brand,
            s.cores,
            if s.cpu_medida {
                format!(" · {:.0}% de uso", s.cpu_pct)
            } else {
                String::new()
            }
        );
        let _ = writeln!(
            p,
            "RAM: {:.1} GB usados de {:.1} GB",
            s.mem_used as f64 / 1e9,
            s.mem_total as f64 / 1e9
        );
        for d in &s.disks {
            let pct = if d.total > 0 {
                d.total.saturating_sub(d.avail) as f64 / d.total as f64 * 100.0
            } else {
                0.0
            };
            let _ = writeln!(
                p,
                "Disco {}: {:.0}% ocupado, {:.1} GB libres de {:.1} GB",
                d.mount,
                pct,
                d.avail as f64 / 1e9,
                d.total as f64 / 1e9
            );
        }
        let _ = write!(p, "Uptime: {} segundos", s.uptime_secs);
        p
    }
}

struct Services;
impl Section for Services {
    fn name(&self) -> &'static str {
        "Services"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.services.is_empty()
    }
    fn priority(&self) -> u32 {
        65
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        let mut p = String::from("SERVICIOS AUTOMÁTICOS DETENIDOS\n");
        for sv in c.services {
            let _ = writeln!(
                p,
                "{} — {}",
                sv.name,
                if sv.crashed() {
                    format!("FALLÓ (código {})", sv.exit_code)
                } else {
                    "detenido limpiamente".to_string()
                }
            );
        }
        p.truncate(p.trim_end().len());
        p
    }
}

/// Cuántas líneas de log se le pasan al modelo.
///
/// Veinte cabe de sobra en cualquier ventana de contexto y sigue siendo
/// suficiente para ver un patrón. Pasarle el fichero entero gasta tokens en
/// líneas idénticas repetidas mil veces.
pub const LOG_LINES: usize = 20;

struct Log;
impl Section for Log {
    fn name(&self) -> &'static str {
        "Log"
    }
    fn relevant(&self, c: &Ctx) -> bool {
        !c.log.is_empty()
    }
    fn priority(&self) -> u32 {
        70
    }
    fn stable(&self) -> bool {
        false
    }
    fn render(&self, c: &Ctx) -> String {
        let mut p = String::from("ÚLTIMAS LÍNEAS DEL LOG DE LUCY (lucy_app.log)\n");
        // Las ÚLTIMAS, porque un incidente se lee por el final; y en su orden
        // original, porque un log del revés se interpreta del revés.
        for l in c.log.iter().rev().take(LOG_LINES).rev() {
            let _ = writeln!(p, "{l}");
        }
        // Que el modelo sepa QUÉ log es. Sin esta línea confunde el log de la
        // aplicación con el registro de eventos de Windows y responde sobre el
        // que no es.
        p.push_str("(Es el log de la propia aplicación Lucy, NO el registro de eventos de Windows.)");
        p
    }
}

/// Todas las secciones, en el orden en que se declaran (que no es el orden en
/// que salen: eso lo decide `priority`).
fn secciones() -> Vec<Box<dyn Section>> {
    vec![
        Box::new(Identity),
        Box::new(Style),
        Box::new(Safety),
        Box::new(Actions),
        Box::new(Elevation),
        Box::new(Principles),
        Box::new(Insights),
        Box::new(Estilo),
        Box::new(Preset),
        Box::new(Skills),
        Box::new(Presupuesto),
        Box::new(HostRouting),
        Box::new(Nucleo),
        Box::new(Memories),
        Box::new(Contexto),
        Box::new(Machine),
        Box::new(Services),
        Box::new(Log),
    ]
}

/// Lo mínimo para un modelo que se ahoga con lo demás.
///
/// No es el prompt normal recortado: es otro. Un modelo flojo al que se le dan
/// cuatro reglas las cumple; al que se le dan cuarenta contesta en prosa y no
/// emite ninguna etiqueta. La identidad y el estado del equipo sí van —sin ellos
/// vuelve a decir que no tiene acceso—, las reglas de estilo y de evidencia no.
fn prompt_weak(c: &Ctx) -> String {
    let mut p = Identity.render(c);
    p.push_str("\n\n");
    p.push_str(
        "Para proponer un comando de PowerShell, enciérralo en <EXECUTE>…</EXECUTE>. \
         No se ejecuta solo: el operador lo aprueba y la salida te vuelve después. \
         No digas que ya lo ejecutaste.\n\
         No te inventes números que no hayas medido.",
    );
    if let Some(m) = c.machine {
        let _ = write!(
            p,
            "\n\nEQUIPO\nNombre: {}\nSistema: {}\nCPU: {:.0}% · RAM: {:.1} de {:.1} GB",
            m.host,
            m.os,
            m.cpu_pct,
            m.mem_used as f64 / 1e9,
            m.mem_total as f64 / 1e9
        );
    }
    if !c.memories.is_empty() {
        let _ = write!(p, "\n\nRECUERDAS\n{}", c.memories.trim_end());
    }
    p
}

/// Monta el prompt de sistema.
///
/// Las secciones estables van primero y luego la marca de caché: no es estética,
/// es lo que permite que Anthropic cobre la mitad de arriba como lectura de
/// caché en vez de como tokens nuevos en cada turno de la conversación.
/// En qué idioma contesta Lucy.
///
/// UNA INTERFAZ TRADUCIDA CON LAS RESPUESTAS EN ESPAÑOL NO ESTÁ TRADUCIDA. Es
/// más: es peor que sin traducir, porque promete algo que no cumple. El idioma
/// de la interfaz y el de Lucy tienen que ser el mismo, y son dos sitios
/// distintos — uno es una tabla de textos y el otro una línea de prompt.
///
/// LOS CINCO DEL INSTALADOR de la V1, los mismos que la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Idioma {
    #[default]
    Es,
    En,
    Pt,
    Fr,
    De,
}

impl Idioma {
    /// La clave con la que se guarda, la misma que usa la V1 en
    /// `lucy_user_lang`.
    pub fn key(self) -> &'static str {
        match self {
            Idioma::Es => "es",
            Idioma::En => "en",
            Idioma::Pt => "pt",
            Idioma::Fr => "fr",
            Idioma::De => "de",
        }
    }

    /// POR PREFIJO, porque lo que la V1 guarda es `es-MX`, no `es`.
    pub fn from_key(k: &str) -> Idioma {
        let k = k.trim().to_ascii_lowercase();
        for i in [Idioma::En, Idioma::Pt, Idioma::Fr, Idioma::De] {
            if k.starts_with(i.key()) {
                return i;
            }
        }
        Idioma::Es
    }

    /// Cómo se le dice al modelo, EN EL IDIOMA DE DESTINO.
    ///
    /// La instrucción va escrita en el idioma que se pide y no en español, y eso
    /// no es adorno: un modelo pequeño al que se le pide en español que conteste
    /// en alemán contesta en español la mitad de las veces. La instrucción
    /// escrita en alemán arrastra al modelo al alemán por sí sola.
    ///
    /// Y DICE «AUNQUE TE ESCRIBAN EN OTRO», que es el caso real: el operador
    /// tiene la interfaz en inglés y escribe la orden en español porque le sale
    /// así. Sin esa frase, el modelo sigue el idioma de la orden y la respuesta
    /// no casa con la pantalla.
    pub fn instruccion(self) -> &'static str {
        match self {
            // Vacío: es el idioma en el que está escrito el resto del prompt, así
            // que pedirlo gastaría tokens en cada turno para lo que ya pasa.
            Idioma::Es => "",
            Idioma::En => {
                "Always answer in ENGLISH, even if the operator writes to you in another \
                 language. Command output and file paths stay exactly as they are."
            }
            Idioma::Pt => {
                "Responde SEMPRE em PORTUGUÊS, mesmo que o operador te escreva noutro idioma. \
                 A saída dos comandos e os caminhos de ficheiros ficam exatamente como estão."
            }
            Idioma::Fr => {
                "Réponds TOUJOURS en FRANÇAIS, même si l'opérateur t'écrit dans une autre \
                 langue. La sortie des commandes et les chemins de fichiers restent tels quels."
            }
            Idioma::De => {
                "Antworte IMMER auf DEUTSCH, auch wenn der Operator dir in einer anderen \
                 Sprache schreibt. Befehlsausgaben und Dateipfade bleiben unverändert."
            }
        }
    }
}

/// Cuánto se extiende Lucy al contestar.
///
/// NO ES UN AJUSTE DE GUSTO. En mitad de un incidente, tres párrafos de contexto
/// antes del comando son tres párrafos que hay que saltarse con el servicio
/// caído; aprendiendo algo nuevo, un comando a secas no enseña nada. La misma
/// respuesta correcta sirve o estorba según cuándo llegue.
///
/// Lo que NO cambia en ninguno de los tres: qué se ejecuta, qué se propone y qué
/// se avisa. El tono gobierna la prosa, no el juicio — un modo «conciso» que se
/// saltara una advertencia de comando destructivo sería otra cosa distinta y
/// peligrosa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tono {
    /// Lo mínimo para actuar.
    Conciso,
    /// El de fábrica.
    #[default]
    Equilibrado,
    /// Con el porqué y las alternativas.
    Detallado,
}

impl Tono {
    pub const ALL: [Tono; 3] = [Tono::Conciso, Tono::Equilibrado, Tono::Detallado];

    pub fn label(self) -> &'static str {
        match self {
            Tono::Conciso => "Conciso",
            Tono::Equilibrado => "Equilibrado",
            Tono::Detallado => "Detallado",
        }
    }

    /// La clave con la que se guarda. Estable y en minúsculas: cambiarla dejaría
    /// la preferencia de todo el mundo en su valor de fábrica sin avisar.
    pub fn key(self) -> &'static str {
        match self {
            Tono::Conciso => "conciso",
            Tono::Equilibrado => "equilibrado",
            Tono::Detallado => "detallado",
        }
    }

    pub fn from_key(k: &str) -> Tono {
        match k {
            "conciso" => Tono::Conciso,
            "detallado" => Tono::Detallado,
            _ => Tono::Equilibrado,
        }
    }

    /// Lo que se le dice al modelo. Vacío en el equilibrado: es el
    /// comportamiento por defecto, y describirlo gastaría tokens en cada turno
    /// para pedir lo que ya iba a hacer.
    pub fn instruccion(self) -> &'static str {
        match self {
            Tono::Equilibrado => "",
            Tono::Conciso => {
                "Responde con lo MÍNIMO para que el operador pueda actuar: el hallazgo y el \
                 siguiente paso. Sin preámbulo, sin recapitular lo que se acaba de leer y sin \
                 ofrecer alternativas que nadie pidió. Si un comando basta como respuesta, el \
                 comando ES la respuesta."
            }
            Tono::Detallado => {
                "Explica el PORQUÉ además del qué: qué mira cada comando, qué significaría cada \
                 resultado posible y qué alternativas había. El operador está aprendiendo el \
                 sistema, no solo arreglándolo."
            }
        }
    }
}

/// Un trozo del prompt: una sección que SÍ viajó, con lo que ocupa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trozo {
    /// El nombre técnico de la sección, el de `Section::name`. NO es texto de
    /// interfaz y no se traduce.
    pub nombre: &'static str,
    /// Si cae del lado que la caché cubre. Ver `CACHE_BOUNDARY`.
    pub estable: bool,
    /// Caracteres de lo que la sección rindió.
    ///
    /// Contados aquí y guardados, para que quien lo pinte no vuelva a contar en
    /// cada fotograma.
    pub chars: usize,
    /// Dónde está dentro de la cadena que se manda.
    ///
    /// NO LLEVA EL TEXTO, y eso es la decisión: el texto ya está en la cadena que
    /// viaja, y una copia en una estructura que se guarda por pestaña sería el
    /// perfil del operador y sus memorias esperando a que alguien las exporte.
    /// Con el rango, una prueba puede comprobar que el informe describe
    /// exactamente la cadena; y el día que haya que enseñar el texto, se lee de
    /// ella y no de aquí.
    pub rango: std::ops::Range<usize>,
}

/// Qué llevaba dentro un prompt. Ver `build_con_informe`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Informe {
    /// Los trozos, en el orden en que viajan.
    pub trozos: Vec<Trozo>,
    /// Índice del primer trozo que cae DETRÁS de la marca de caché. `None` = todo
    /// es estable y no hay marca, que es lo que pasa sin equipo ni memorias.
    pub corte: Option<usize>,
}

impl Informe {
    /// Caracteres de cada lado de la marca: `(estable, lo que cambia)`.
    pub fn reparto(&self) -> (usize, usize) {
        let estable = self.trozos.iter().filter(|t| t.estable).map(|t| t.chars).sum();
        let resto = self.trozos.iter().filter(|t| !t.estable).map(|t| t.chars).sum();
        (estable, resto)
    }
}

pub fn build(c: &Ctx) -> String {
    build_con_informe(c).0
}

/// El prompt, y además qué llevaba dentro.
///
/// ── UN SOLO CUERPO, Y POR ESO NO HACE FALTA COMPROBAR QUE COINCIDEN ─────────
///
/// Es el mismo patrón que `turns::prepara` y `prepara_con_informe`: `build` es una
/// cáscara de esta función. «Lo que se informa es lo que se manda» no es una
/// propiedad que haya que vigilar comparando dos implementaciones —la clase de
/// vigilancia que se afloja en cuanto alguien toca una de las dos—, es la única
/// cosa que puede ocurrir.
///
/// El informe se calcula con lo que ya había que calcular: las secciones ya se
/// filtran, se ordenan y se rinden aquí, y el tamaño de cada una ya se conocía al
/// empujarla. Lo que se tiraba era la medida.
pub fn build_con_informe(c: &Ctx) -> (String, Informe) {
    if c.weak_model {
        let p = prompt_weak(c);
        // EL PROMPT CORTO NO TIENE SECCIONES NI MARCA, y el informe tiene que
        // decirlo: un listado de dieciocho nombres describiría otro camino, y el
        // carril prometería un reparto de caché que ese prompt no tiene.
        let chars = p.chars().count();
        let rango = 0..p.len();
        return (p, Informe { trozos: vec![Trozo { nombre: "Corto", estable: true, chars, rango }], corte: None });
    }
    let todas = secciones();
    let mut vivas: Vec<&Box<dyn Section>> = todas
        .iter()
        .filter(|s| !is_disabled(s.name()) && s.relevant(c))
        .collect();
    vivas.sort_by_key(|s| s.priority());

    let mut p = String::new();
    let mut trozos: Vec<Trozo> = Vec::new();
    let mut marcada = false;
    for s in vivas {
        let txt = s.render(c);
        // LO QUE RINDE VACÍO NO VIAJA, Y ESTO NO SE PUEDE OBSERVAR DESDE FUERA.
        //
        // Hoy ninguna sección llega aquí con el render vacío: todas gatean por
        // `relevant` sobre el mismo dato que luego rinden, así que este `continue`
        // es una red por si mañana alguien añade una que no lo haga. Intenté
        // mutarlo —colar el trozo vacío en el informe— y ninguna prueba se movió,
        // porque no hay `Ctx` que lo provoque; queda dicho para que nadie lo lea
        // como «cubierto». Lo que sí hay es el tripwire: una prueba exige que
        // ningún trozo del informe pese cero.
        if txt.trim().is_empty() {
            continue;
        }
        // EL SEPARADOR, DELANTE DE LA SEGUNDA Y SIGUIENTES, y antes iba detrás de
        // cada una con un recorte final. La cadena sale IGUAL byte a byte —lo
        // comprueba la suite entera de este fichero, que fija la forma del prompt
        // en varios sitios—, y así el rango de cada trozo empieza en su texto y no
        // en la cola de la anterior.
        if !p.is_empty() {
            p.push_str("\n\n");
        }
        // La marca va justo antes de la PRIMERA sección inestable. Ponerla al
        // final de las estables sería lo mismo solo si siempre hubiera alguna
        // inestable, y no siempre la hay.
        if !s.stable() && !marcada {
            p.push_str(CACHE_BOUNDARY);
            p.push('\n');
            marcada = true;
        }
        let ini = p.len();
        p.push_str(&txt);
        trozos.push(Trozo {
            nombre: s.name(),
            estable: s.stable(),
            chars: txt.chars().count(),
            rango: ini..p.len(),
        });
    }
    p.truncate(p.trim_end().len());
    // Y EL ÚLTIMO RANGO SE AJUSTA A LO QUE SOBREVIVIÓ al recorte: si la última
    // sección acabó en espacios, el recorte final se los come y el rango apuntaría
    // más allá del fin de la cadena. Rebanar con él sería un pánico.
    if let Some(t) = trozos.last_mut() {
        t.rango.end = t.rango.end.min(p.len());
    }
    let corte = trozos.iter().position(|t| !t.estable);
    (p, Informe { trozos, corte })
}

#[cfg(test)]
mod tests_tamano {
    use super::*;

    #[test]
    fn el_tamano_se_lee_del_nombre_y_no_se_busca_como_cadena() {
        assert_eq!(tam_b("qwen3:0.6b"), Some(0.6));
        assert_eq!(tam_b("deepseek-r1:1.5b"), Some(1.5));
        assert_eq!(tam_b("llama3.1:70b"), Some(70.0));
        assert_eq!(tam_b("mistral:latest"), None, "«latest» no dice tamaño");
        assert_eq!(tam_b("mistral"), None, "sin etiqueta no hay nada que leer");
        // Y una etiqueta que empieza por cifras sin ser un tamaño no cuela: eso
        // convertiría una fecha en dos mil millones de parámetros.
        assert_eq!(tam_b("qwen3:2024"), None);
    }

    #[test]
    fn los_dos_fallos_de_la_lista_anterior_estan_cerrados() {
        // El modelo MÁS PEQUEÑO que se puede instalar no se reconocía: recibía
        // el prompt largo, se ahogaba y contestaba en prosa sin emitir una sola
        // etiqueta, que es justo el síntoma que esta función evita. Está
        // instalado en la máquina de desarrollo, así que no es hipotético.
        assert!(model_is_weak("qwen3:0.6b"), "el 0.6B no se veía como flojo");
        assert!(model_is_weak("deepseek-r1:1.5b"));
        assert!(model_is_weak("mistral:7b"));
        // Y por el otro lado: `:1` casaba con trece y catorce mil millones, que
        // recibían el prompt recortado y perdían instrucciones que sí habrían
        // seguido.
        assert!(!model_is_weak("llama3.1:13b"), "un 13B no es un modelo flojo");
        assert!(!model_is_weak("qwen2.5:14b"));
        assert!(!model_is_weak("llama3.1:70b"));
        // Justo en el listón: ocho entra, nueve no.
        assert!(model_is_weak("loquesea:8b"));
        assert!(!model_is_weak("loquesea:9b"));
    }
}

#[cfg(test)]
mod tests_tono {
    use super::*;

    #[test]
    fn el_equilibrado_no_gasta_ni_un_token() {
        // Es el comportamiento por defecto: describirlo sería pagar en CADA
        // turno de CADA conversación por pedir lo que ya iba a pasar.
        assert!(Tono::Equilibrado.instruccion().is_empty());
        let c = Ctx { tono: Tono::Equilibrado, ..Default::default() };
        assert!(!Estilo.relevant(&c), "el equilibrado no debe renderizar sección");
        // Y los otros dos sí dicen algo, o el ajuste no haría nada.
        for t in [Tono::Conciso, Tono::Detallado] {
            assert!(!t.instruccion().is_empty(), "{:?} no dice nada", t);
            assert!(Estilo.relevant(&Ctx { tono: t, ..Default::default() }));
        }
    }

    #[test]
    fn el_tono_cede_ante_una_regla_que_dicto_el_operador() {
        // Los principios son instrucciones que alguien escribió a propósito; el
        // tono es una preferencia de forma. Si el tono se leyera antes, «sé
        // conciso» podría recortar una regla que el operador puso para que se
        // cumpliera siempre.
        assert!(Principles.priority() < Estilo.priority());
        // Y por delante del preset, que enmarca la tarea pero no cómo se habla.
        assert!(Estilo.priority() < Preset.priority());
    }

    #[test]
    fn la_clave_guardada_sobrevive_a_ir_y_volver() {
        // Si `key`/`from_key` no cuadraran, la preferencia de todo el mundo
        // volvería al valor de fábrica en el siguiente arranque, en silencio.
        for t in Tono::ALL {
            assert_eq!(Tono::from_key(t.key()), t);
        }
        // Y una clave desconocida —de una versión futura, o corrupta— cae en el
        // de fábrica en vez de romper el arranque.
        assert_eq!(Tono::from_key("loquesea"), Tono::Equilibrado);
        assert_eq!(Tono::default(), Tono::Equilibrado);
    }

    #[test]
    fn el_tono_manda_sobre_la_prosa_y_no_sobre_lo_que_se_ejecuta() {
        // La línea que no se puede cruzar: un modo «conciso» que se saltara un
        // aviso de comando destructivo no sería más breve, sería peligroso. Las
        // tres instrucciones hablan de cómo REDACTAR y ninguna toca qué correr.
        for t in Tono::ALL {
            let i = t.instruccion().to_lowercase();
            for prohibido in ["ejecuta", "sin preguntar", "no avises", "omite el aviso"] {
                assert!(!i.contains(prohibido), "{:?} toca la ejecución: {i}", t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{DiskInfo, DownService, SysSnapshot};

    /// Los interruptores son ESTADO GLOBAL, y los tests corren en paralelo en el
    /// mismo proceso. Sin esto, el que apaga una sección se la quita a cualquier
    /// otro que esté montando un prompt en ese instante — un fallo intermitente
    /// que saldría una vez cada cincuenta ejecuciones y costaría una tarde.
    fn serie() -> std::sync::MutexGuard<'static, ()> {
        static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
        L.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn snap() -> SysSnapshot {
        SysSnapshot {
            host: "WORKSTATION-16".into(),
            os: "Windows 11 Pro".into(),
            kernel: "26200".into(),
            cpu_brand: "Intel i9".into(),
            cpu_pct: 7.0,
            cpu_medida: true,
            per_core: vec![],
            mem_used: 10_000_000_000,
            mem_total: 31_200_000_000,
            swap_used: 0,
            swap_total: 0,
            uptime_secs: 3600,
            cores: 32,
            nucleos_fisicos: 0,
            cpu_mhz: 0,
            disks: vec![DiskInfo {
                name: "Local Disk".into(),
                mount: "C:\\".into(),
                total: 1_000_000_000_000,
                avail: 710_000_000_000,
                soporte: crate::system::Soporte::Desconocido,
                fs: String::new(),
                extraible: false,
            }],
        }
    }

    /// Qué llevaba dentro un prompt: lo que el carril del operador necesita
    /// para decir qué viaja y cuánto pesa.
    ///
    /// ANIDADO AQUÍ Y NO EN UN MÓDULO HERMANO porque estas pruebas montan
    /// prompts, y los interruptores de sección son estado global: el `serie()`
    /// del padre es lo que impide que dos se pisen. Un cerrojo propio serían dos
    /// para un mismo estado, que es el fallo que ya costó una tarde en el shell.
    mod el_informe {
        use super::*;


        #[test]
        fn pedir_el_informe_no_cambia_ni_un_byte_de_lo_que_viaja() {
            let _s = serie();
            // LA PRUEBA QUE DEFIENDE EL HUECO. `build` es una cáscara de
            // `build_con_informe`, así que esto no puede fallar sin que alguien haya
            // vuelto a escribir dos caminos — que es exactamente lo que no se quiere.
            let maq = snap();
            for c in [
                Ctx::default(),
                Ctx { machine: Some(&maq), ..Default::default() },
                Ctx { weak_model: true, ..Default::default() },
                Ctx { machine: Some(&maq), auto: true, cola: true, ..Default::default() },
            ] {
                assert_eq!(build(&c), build_con_informe(&c).0);
            }
        }

        #[test]
        fn el_informe_describe_exactamente_la_cadena_que_se_manda() {
            let _s = serie();
            // Los rangos tienen que cubrir la cadena entera: cada trozo en su sitio, y
            // entre dos trozos solo el separador —y la marca de caché, donde toque—.
            // Si esto se cumple, el carril puede decir «esto es lo que viaja» sin
            // mentir.
            let maq = snap();
            let (p, inf) = build_con_informe(&Ctx { machine: Some(&maq), ..Default::default() });
            assert!(inf.trozos.len() > 3, "con equipo tiene que haber varias secciones");

            let mut pos = 0;
            for (i, t) in inf.trozos.iter().enumerate() {
                assert!(t.rango.start >= pos, "el trozo {} se solapa con el anterior", t.nombre);
                let medio = &p[pos..t.rango.start];
                if i == 0 {
                    assert!(medio.is_empty(), "hay texto antes de la primera sección: {medio:?}");
                } else {
                    // Lo único que puede haber entre dos secciones.
                    let esperado: String = if Some(i) == inf.corte {
                        format!("\n\n{CACHE_BOUNDARY}\n")
                    } else {
                        "\n\n".to_string()
                    };
                    assert_eq!(medio, esperado, "entre {} y el anterior", t.nombre);
                }
                // Y el trozo empieza y acaba en su propio texto.
                let trozo = &p[t.rango.clone()];
                assert!(!trozo.starts_with('\n'), "el rango de {} empieza en un salto", t.nombre);
                assert_eq!(
                    trozo.chars().count(),
                    t.chars,
                    "el tamaño de {} no es el de su rango",
                    t.nombre
                );
                pos = t.rango.end;
            }
            assert_eq!(pos, p.len(), "queda cadena sin describir: {:?}", &p[pos..]);
        }

        #[test]
        fn el_informe_dice_donde_esta_el_corte_y_lo_de_delante_es_todo_estable() {
            let _s = serie();
            // Es `ninguna_seccion_estable_cae_por_debajo_de_una_que_cambia` visto desde
            // el informe, y es lo que hace que el carril pueda decir qué cubre la caché.
            let maq = snap();
            let (_, inf) = build_con_informe(&Ctx { machine: Some(&maq), ..Default::default() });
            let corte = inf.corte.expect("con equipo hay secciones que cambian");
            assert!(inf.trozos[..corte].iter().all(|t| t.estable), "una que cambia cayó delante");
            assert!(inf.trozos[corte..].iter().all(|t| !t.estable), "una estable cayó detrás");
            // Y el reparto suma lo mismo que los trozos.
            let (est, vol) = inf.reparto();
            assert_eq!(est + vol, inf.trozos.iter().map(|t| t.chars).sum::<usize>());
            assert!(est > 0 && vol > 0);
        }

        #[test]
        fn sin_nada_que_cambie_el_informe_no_tiene_corte() {
            let _s = serie();
            // Igual que `sin_nada_que_cambie_no_hay_marca`: sin equipo y sin memorias no
            // hay nada inestable, así que no hay marca — y el informe no puede inventar
            // un corte que la cadena no lleva.
            let (p, inf) = build_con_informe(&Ctx::default());
            assert_eq!(inf.corte, None);
            assert!(!p.contains(CACHE_BOUNDARY));
            assert!(inf.trozos.iter().all(|t| t.estable));
        }

        #[test]
        fn las_secciones_que_no_vienen_al_caso_no_salen_en_el_informe() {
            let _s = serie();
            // `build` salta lo que `relevant` rechaza Y lo que rinde vacío. Un informe
            // hecho con la lista de secciones —en vez de con lo que de verdad se
            // empujó— enseñaría siempre Services, Log y Memories, que es justo el
            // bloque vacío que este fichero existe para no mandar.
            let (_, inf) = build_con_informe(&Ctx::default());
            let nombres: Vec<&str> = inf.trozos.iter().map(|t| t.nombre).collect();
            for fuera in ["Services", "Log", "Memories", "HostRouting", "Machine"] {
                assert!(!nombres.contains(&fuera), "{fuera} salió sin venir al caso: {nombres:?}");
            }
            // Y las que sí van siempre, están.
            assert!(nombres.contains(&"Identity"), "{nombres:?}");

            // Y NINGÚN TROZO PESA CERO, que es lo que de verdad significa «no
            // viajó». Mirar solo los nombres no basta: las que no vienen al caso
            // las descarta `relevant` ANTES de rendir, así que una sección que pase
            // ese filtro y rinda VACÍO se colaría en el informe sin aparecer en esa
            // lista — y el carril enseñaría un nombre con una barra a cero por algo
            // que no se mandó. Lo cazó una mutación que sobrevivió.
            let maq = snap();
            for c in [Ctx::default(), Ctx { machine: Some(&maq), ..Default::default() }] {
                let (_, inf) = build_con_informe(&c);
                assert!(
                    inf.trozos.iter().all(|t| t.chars > 0),
                    "un trozo vacío entró en el informe: {:?}",
                    inf.trozos.iter().filter(|t| t.chars == 0).collect::<Vec<_>>()
                );
            }
        }

        #[test]
        fn el_prompt_del_modelo_flojo_se_informa_como_un_solo_trozo_y_sin_corte() {
            let _s = serie();
            // No tiene secciones ni marca: un informe de dieciocho nombres describiría
            // otro camino, y el carril prometería un reparto de caché inexistente.
            let (p, inf) = build_con_informe(&Ctx { weak_model: true, ..Default::default() });
            assert_eq!(inf.trozos.len(), 1);
            assert_eq!(inf.corte, None);
            assert_eq!(inf.trozos[0].chars, p.chars().count());
            assert_eq!(&p[inf.trozos[0].rango.clone()], p.as_str());
        }

        #[test]
        fn el_informe_no_lleva_el_texto_del_prompt() {
            // LO QUE ESTO DEFIENDE NO ES UNA FORMA, ES UN DATO DEL OPERADOR. El prompt
            // lleva dentro sus memorias, su núcleo y su perfil; una copia dentro de una
            // estructura que se guarda por pestaña es eso esperando a que alguien la
            // exporte o la escriba en un log. El informe dice NOMBRES y TAMAÑOS, y el
            // texto se queda en la cadena que viaja.
            let fuente = include_str!("prompt.rs");
            let fuente = &fuente[..fuente.find("#[cfg(test)]").unwrap_or(fuente.len())];
            let i = fuente.find("pub struct Trozo {").expect("ya no hay Trozo");
            let decl = &fuente[i..i + fuente[i..].find("\n}").expect("Trozo sin cerrar")];
            assert!(!decl.contains("String"), "el informe lleva texto dentro:\n{decl}");
            assert!(decl.contains("rango"), "sin el rango no se puede comprobar el informe");
        }
    }

    #[test]
    fn el_prompt_lleva_los_datos_reales_del_equipo() {
        let _s = serie();
        // Sin esto, el modelo contesta "no tengo acceso a tu computadora" — que
        // es exactamente lo que pasaba, y no era culpa suya.
        let m = snap();
        let p = build(&Ctx { machine: Some(&m), ..Default::default() });
        assert!(p.contains("WORKSTATION-16"));
        assert!(p.contains("Windows 11 Pro"));
        assert!(p.contains("32 núcleos"));
        assert!(p.contains("C:\\"));
        assert!(p.contains("no digas que no tienes acceso"));
    }

    #[test]
    fn avisa_de_que_los_comandos_no_se_ejecutan_solos() {
        let _s = serie();
        // Callarlo haría que el modelo escribiera "ya lo he ejecutado" sobre una
        // máquina que nadie tocó — peor que no poder ejecutar.
        let p = build(&Ctx::default());
        assert!(p.contains("NO se ejecutan"));
        assert!(p.contains("NUNCA digas que ya"));

        // Y cuando el shell SÍ ejecuta, no se le dice lo contrario.
        let p2 = build(&Ctx { can_execute: true, ..Default::default() });
        assert!(!p2.contains("NUNCA digas que ya"));
    }

    #[test]
    fn solo_se_le_prometen_las_herramientas_que_existen() {
        let _s = serie();
        // Prometer en el prompt una herramienta que nadie cumple es cómo se
        // llegó a esto: Lucy pedía `readfile`, el shell lo anotaba y no pasaba
        // nada. Las dos que están se nombran; que no están las demás se dice.
        let p = build(&Ctx::default());
        for (nombre, _) in crate::tools::AVAILABLE {
            assert!(p.contains(nombre), "no se le ofrece {nombre}");
        }
        assert!(p.contains("ninguna más"), "no se le acota el catálogo");
    }

    #[test]
    fn las_de_escribir_se_le_ofrecen_como_propuestas_y_no_como_escrituras() {
        let _s = serie();
        // La diferencia no es de matiz. Si Lucy cree que `writefile` escribe,
        // dice "ya lo he dejado arreglado" y se va; el operador se encuentra el
        // fichero intacto y un artefacto esperando en un panel que no miró.
        let p = build(&Ctx::default());
        assert!(p.contains("NO escriben solas"), "no se le dice que solo proponen");
        assert!(p.contains("Artefactos"), "no se le dice dónde acaba la propuesta");
        // Y EL OTRO LADO, desde que el automático puede escribirlas. Con el modo
        // encendido la frase de arriba es cierta a medias, y una media verdad
        // aquí es peor que la mentira entera: Lucy anunciaría como pendiente algo
        // que ya está en disco, y el operador aprobaría dos veces el mismo
        // cambio. Lo que la saca del apuro no es saber la regla, sino saber que
        // se le va a decir cuál de las dos cosas pasó.
        assert!(p.contains("automático"), "no se le dice que la otra puerta existe");
        assert!(
            p.contains("no des por escrito nada que no te hayan confirmado"),
            "no se le dice que espere a la confirmación en vez de suponer"
        );
        assert!(
            p.contains("directorio de trabajo"),
            "no se le dice dónde dejar los ficheros para que pasen sin clic"
        );
        // Y el caso que rechaza el cambio, dicho ANTES de que lo intente: sin
        // esto lo descubre por un error y gasta una vuelta en enterarse.
        assert!(p.contains("UNA sola vez"), "no se le avisa de la coincidencia única");
    }

    #[test]
    fn se_le_dice_como_guardar_lo_que_aprende() {
        let _s = serie();
        // Sin esta instrucción la etiqueta no se emite nunca, y todo lo que hay
        // detrás —parsear, guardar, volver a inyectarlo— es maquinaria que no
        // arranca. Es el fallo del que venimos: el hueco del perfil existía en
        // el prompt y viajaba vacío porque nadie había cerrado el círculo.
        let p = build(&Ctx::default());
        assert!(p.contains("<REMEMBER"), "no se le enseña la etiqueta");
        // Y se le dice qué NO guardar. Sin ese límite, un modelo servicial
        // guarda el porcentaje de CPU de hoy y lo arrastra a cada turno futuro.
        assert!(p.contains("hechos estables"), "no se le acota qué guardar");
    }

    #[test]
    fn el_perfil_va_en_su_propio_parrafo() {
        let _s = serie();
        // Se pegaba detrás del nombre con un espacio, y el bloque es multilínea
        // con encabezados de categoría: salía "El operador se llama Iván.
        // [IDENTIDAD] - dominio ad: corp.local" como si fuera una frase.
        let p = build(&Ctx {
            user_name: "Iván",
            user_profile: "[IDENTIDAD]\n- dominio ad: corp.local",
            ..Default::default()
        });
        assert!(p.contains("se llama Iván"), "{p}");
        assert!(p.contains("LO QUE YA SABES DE ÉL"), "el perfil no tiene encabezado");
        assert!(!p.contains("Iván. [IDENTIDAD]"), "el perfil quedó pegado a la frase");
    }

    #[test]
    fn sin_perfil_no_se_anuncia_un_encabezado_vacio() {
        let _s = serie();
        // Un bloque que dice "lo que sabes de él: (nada)" enseña al modelo a
        // saltarse ese encabezado, y el día que traiga algo tampoco lo mirará.
        let p = build(&Ctx { user_name: "Iván", ..Default::default() });
        assert!(!p.contains("LO QUE YA SABES"));
    }

    #[test]
    fn el_automatico_cambia_el_contrato_aunque_can_execute_siga_en_falso() {
        let _s = serie();
        // El shell nativo pone `can_execute: false` para decir "yo propongo,
        // ejecuta el operador", y eso deja de ser cierto en cuanto el operador
        // delega. Si las dos banderas tuvieran que coincidir, Lucy leería "los
        // comandos NO se ejecutan solos" mientras se ejecutaban solos — y
        // seguiría pidiendo un permiso ya concedido, gastando una vuelta del
        // presupuesto en cada paso.
        let p = build(&Ctx { auto: true, ..Default::default() });
        assert!(p.contains("AUTOMÁTICO"), "no se le dice en qué modo está");
        assert!(!p.contains("NO se ejecutan solos"), "se le dice lo contrario de lo que pasa");
        // Y se le avisa de que algunos pasos van a pararse igual: sin esto,
        // ante una pausa del guardrail busca otra forma de dar el mismo paso.
        assert!(p.contains("apruebe una persona"), "no se le avisa de las pausas");
    }

    #[test]
    fn las_secciones_sin_datos_no_aparecen() {
        let _s = serie();
        // Una sección que dice "ninguno" en cada turno gasta tokens en decir que
        // no pasa nada, y enseña al modelo a saltarse ese bloque el día que sí
        // traiga algo.
        let p = build(&Ctx::default());
        assert!(!p.contains("SERVICIOS AUTOMÁTICOS DETENIDOS"));
        assert!(!p.contains("LOG DE LUCY"));
        assert!(!p.contains("EQUIPOS REMOTOS"));
        assert!(!p.contains("MEMORIAS RECORDADAS"));
        assert!(!p.contains("EQUIPO\n"));

        let svc = [DownService { name: "gpsvc".into(), exit_code: 1 }];
        let log = ["ERROR algo".to_string()];
        let p2 = build(&Ctx { services: &svc, log: &log, ..Default::default() });
        assert!(p2.contains("gpsvc — FALLÓ (código 1)"));
        assert!(p2.contains("ERROR algo"));
    }

    #[test]
    fn del_log_van_las_ultimas_lineas_y_en_su_orden() {
        let _s = serie();
        // Las ÚLTIMAS, porque un incidente se lee por el final; y en su orden
        // original, porque un log al revés se interpreta al revés.
        let log: Vec<String> = (0..50).map(|i| format!("linea {i}")).collect();
        let p = build(&Ctx { log: &log, ..Default::default() });
        assert!(p.contains("linea 49"));
        assert!(!p.contains("linea 29"), "solo las últimas {LOG_LINES}");
        assert!(p.find("linea 30") < p.find("linea 49"), "el log va en su orden");
    }

    /// Cuánto mide de verdad la mitad estable del prompt.
    ///
    /// NO ES CURIOSIDAD: el mínimo cacheable de la API va de 512 tokens en los
    /// modelos nuevos a 4096 en Haiku 4.5 y Opus 4.6, y por debajo de ese suelo
    /// la caché NO FALLA — simplemente no ocurre, con la marca puesta y sin
    /// error. Si la mitad estable no llega, conectar la caché no ahorra nada.
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored cuanto_mide_la_mitad_estable --nocapture"]
    fn cuanto_mide_la_mitad_estable() {
        let _s = serie();
        let m = snap();
        let p = build(&Ctx { machine: Some(&m), ..Default::default() });
        let (estable, volatil) = parte_por_cache(&p);
        // Regla de dedo de la casa: ~4 caracteres por token en español.
        let tok = |s: &str| s.chars().count() / 4;
        println!(
            "estable {} car (~{} tok) · volatil {} car (~{} tok) · total {} car",
            estable.chars().count(),
            tok(estable),
            volatil.chars().count(),
            tok(volatil),
            p.chars().count()
        );
    }

    #[test]
    fn la_marca_de_cache_separa_lo_fijo_de_lo_que_cambia() {
        let _s = serie();
        // Cachear la mitad de arriba solo sale a cuenta si de verdad es la misma
        // en cada turno. Si el porcentaje de CPU quedara por encima, cada turno
        // escribiría una caché nueva — que se cobra MÁS cara que no cachear.
        let m = snap();
        let p = build(&Ctx { machine: Some(&m), ..Default::default() });
        let corte = p.find(CACHE_BOUNDARY).expect("falta la marca");
        assert!(p[..corte].contains("Eres Lucy"), "la identidad es estable");
        assert!(p[corte..].contains("WORKSTATION-16"), "el equipo cambia");
        assert!(!p[..corte].contains("WORKSTATION-16"));
    }

    #[test]
    fn ninguna_seccion_estable_cae_por_debajo_de_una_que_cambia() {
        let _s = serie();
        // EL INVARIANTE DEL QUE DEPENDE LA MARCA. Se coloca justo antes de la
        // primera sección inestable, y las secciones salen ordenadas por
        // prioridad — así que una estable con prioridad MAYOR que alguna
        // inestable acabaría al otro lado del corte y se reenviaría entera en
        // cada turno, callando, sin que ningún test se quejara.
        //
        // Existe porque acabo de meter una sección nueva (`Insights`) y elegí su
        // prioridad —38— precisamente para que cayera de este lado. Esa decisión
        // vivía en un comentario; ahora la sujeta el test.
        let mut secs = secciones();
        secs.sort_by_key(|s| s.priority());
        let primera_inestable = secs.iter().position(|s| !s.stable());
        if let Some(i) = primera_inestable {
            for s in &secs[i..] {
                assert!(
                    !s.stable(),
                    "«{}» dice ser estable con prioridad {} pero va detrás de «{}», que cambia \
                     en cada turno: quedaría fuera de la caché y se cobraría entera cada vez",
                    s.name(),
                    s.priority(),
                    secs[i].name(),
                );
            }
        }
    }

    #[test]
    fn los_patrones_aprendidos_se_leen_antes_del_estado_de_la_maquina() {
        let _s = serie();
        // Su trabajo es ENMARCAR lo que se va a ver, no comentarlo después. Un
        // patrón leído detrás de la medición llega tarde: el modelo ya ha
        // decidido qué significa la cifra.
        let m = snap();
        let p = build(&Ctx {
            machine: Some(&m),
            insights: "- Los reinicios de este equipo se concentran los lunes.",
            ..Default::default()
        });
        let i = p.find("HAS IDO APRENDIENDO").expect("la sección no salió");
        let j = p.find("WORKSTATION-16").expect("falta el equipo");
        assert!(i < j, "los patrones se leen después del estado de la máquina");
        // Y del lado cacheado de la marca: cambian una vez al día, no por turno.
        let corte = p.find(CACHE_BOUNDARY).expect("falta la marca");
        assert!(i < corte, "los patrones caen fuera de la caché y se cobran en cada turno");
    }

    #[test]
    fn una_regla_del_operador_manda_sobre_un_patron_que_lucy_dedujo() {
        let _s = serie();
        // Los tres tipos de conocimiento no valen lo mismo, y el orden de
        // lectura es lo que se lo dice al modelo: un principio lo dictó una
        // persona, un insight lo dedujo Lucy sola de cuatro conversaciones y
        // puede ser una casualidad.
        let p = build(&Ctx {
            principles: "[P1] En producción se avisa antes de reiniciar nada.",
            insights: "- Los reinicios de este equipo se concentran los lunes.",
            ..Default::default()
        });
        let reglas = p.find("REGLAS QUE TE DIO EL OPERADOR").expect("faltan las reglas");
        let patrones = p.find("HAS IDO APRENDIENDO").expect("faltan los patrones");
        assert!(reglas < patrones, "un patrón deducido se lee antes que una regla dictada");
    }

    #[test]
    fn sin_patrones_no_hay_encabezado() {
        let _s = serie();
        // La regla del fichero: un bloque vacío enseña al modelo a saltarse ese
        // encabezado, así que el día que sí trae algo tampoco lo mira. En una
        // instalación nueva no hay ni un insight.
        let p = build(&Ctx::default());
        assert!(!p.contains("HAS IDO APRENDIENDO"), "se mandó el encabezado sin nada debajo");
    }

    #[test]
    fn sin_nada_que_cambie_no_hay_marca() {
        let _s = serie();
        // Poner la marca al final del todo la haría inútil y confundiría a quien
        // parta por ella: no habría segunda mitad.
        let p = build(&Ctx::default());
        assert!(!p.contains(CACHE_BOUNDARY));
    }

    #[test]
    fn con_cola_se_le_dice_que_corren_solos_y_que_lo_nuevo_no() {
        let _s = serie();
        // LAS DOS MITADES. Sin la primera, Lucy pide un permiso que el operador ya
        // dio al aprobar el tramo y se gasta un turno en preguntarlo. Sin la
        // segunda, da por aprobado lo que acaba de escribir — y eso NO corre: el
        // visto bueno viaja en el paso y un paso nuevo nace sin él.
        let p = build(&Ctx { cola: true, ..Default::default() });
        assert!(p.contains("aprobados en cola") || p.contains("APROBADOS en cola"));
        assert!(p.contains("No preguntes si los ejecutas"), "pedirá un permiso que ya tiene");
        assert!(p.contains("nace pendiente"), "dará por ejecutado lo que acaba de proponer");
        // Y la frase del modo manual —la que dice que NO se ejecutan solos— no
        // puede estar al mismo tiempo: es justo la que mentiría.
        assert!(
            !p.contains("los comandos NO se ejecutan solos"),
            "se le dice que no se ejecutan solos mientras su cola corre sola"
        );
        // Sin cola, el contrato de siempre.
        let sin = build(&Ctx::default());
        assert!(sin.contains("los comandos NO se ejecutan solos"));
        assert!(!sin.contains("en cola"), "se habla de una cola que no existe");
    }

    #[test]
    fn el_automatico_manda_sobre_la_cola_porque_es_mas_ancho() {
        let _s = serie();
        // Con el automático encendido, TODO corre solo —aprobado o no—, así que su
        // frase es la que describe la máquina. Dos contratos a la vez serían dos
        // reglas distintas sobre lo mismo.
        let p = build(&Ctx { auto: true, cola: true, ..Default::default() });
        assert!(!p.contains("AHORA MISMO hay pasos APROBADOS"), "dos contratos a la vez");
    }

    #[test]
    fn se_le_pide_el_porque_de_cada_paso_y_se_le_dice_donde_acaba() {
        let _s = serie();
        // La etiqueta sin la instrucción no la usaría nadie. Y lo que hay que
        // decirle es DÓNDE acaba —pegada al paso, delante de quien pulsa— porque
        // es lo que distingue «explica qué hace» de esto: la explicación en prosa
        // ya existía y se quedaba en la conversación.
        let p = build(&Ctx::default());
        assert!(p.contains("<WHY>"), "no se le dice que existe");
        assert!(p.contains("DELANTE de su <EXECUTE>"), "no se le dice dónde va");
        assert!(p.contains("PEGADA al paso"), "no se le dice para qué sirve");
        assert!(p.contains("qué BUSCAS"), "no se le dice qué escribir dentro");
        // Y NO SE LE PIDE LA EXPLICACIÓN DOS VECES. `Ctx::default()` trae
        // `can_execute: false` y `auto: false`, o sea la rama del modo manual —la
        // del operador pulsando el botón, que es justo donde esto importa—, y esa
        // rama le pedía «propón el comando y explica qué hace»: la explicación en
        // prosa, que se queda en la conversación. Ahora apunta a la etiqueta.
        assert!(
            !p.contains("explica qué hace"),
            "se le sigue pidiendo la explicación en prosa además de en la etiqueta"
        );
        assert!(p.contains("con su <WHY> delante"), "la rama manual no apunta a la etiqueta");
    }

    #[test]
    fn se_le_pide_comprobar_el_cambio_y_se_le_dice_como() {
        let _s = serie();
        // La etiqueta sin la instrucción no la usaría nadie: el arnés sabría
        // comprobar y el modelo no sabría pedirlo. Y las tres reglas importan:
        // sin la de solo lectura, un destructivo entra por la puerta de al lado;
        // sin la de salida estable, un reloj hace «verificado» de cualquier cosa;
        // y sin el permiso de NO ponerla, inventaría comprobaciones.
        let p = build(&Ctx::default());
        assert!(p.contains("<VERIFY>"), "no se le dice que existe");
        assert!(p.contains("antes del cambio y después"), "no se le dice cuándo se corre");
        assert!(p.contains("solo lectura"), "no se le dice que tiene que mirar y nada más");
        assert!(p.contains("MISMA salida"), "no se le pide una comprobación estable");
        assert!(p.contains("no pongas la etiqueta"), "no se le deja no comprobar");
    }

    #[test]
    fn lo_que_lucy_sabe_de_su_propio_contexto_entra_y_va_despues_de_la_marca() {
        let _s = serie();
        // Propiocepción: sin esto, Lucy no sabía cuánto contexto llevaba gastado.
        let p = build(&Ctx {
            contexto: "Llevas el 78 % de tu ventana. En el turno anterior se omitieron 3 turnos.",
            ..Default::default()
        });
        assert!(p.contains("TU CONTEXTO"), "{p}");
        assert!(p.contains("78 %"));

        // INESTABLE: cambia en cada turno, así que va DESPUÉS de la marca. Delante
        // invalidaría la caché del prompt entero en cada petición, que es lo
        // contrario de lo que cuesta dinero.
        let corte = p.find(CACHE_BOUNDARY).expect("falta la marca");
        assert!(p.find("TU CONTEXTO").unwrap() > corte, "el contexto rompe la caché");

        // Sin medida todavía —el primer turno— la sección no sale.
        assert!(!build(&Ctx::default()).contains("TU CONTEXTO"));
    }

    #[test]
    fn el_nucleo_entra_en_cada_turno_y_antes_de_la_marca_de_cache() {
        let _s = serie();
        // El órgano que estaba sin conectar: `memory::render_core` existía entero
        // y no lo llamaba nadie, así que Lucy llegaba a cada turno sin saber el
        // dominio ni cómo quiere el operador que se le hable.
        let bloque = lucy_core_bloque();
        // Con el equipo puesto, que es inestable: sin ninguna sección inestable no
        // hay marca de caché que buscar.
        let m = snap();
        let p = build(&Ctx { nucleo: &bloque, machine: Some(&m), ..Default::default() });
        assert!(p.contains("dominio = CONTOSO"), "el núcleo no viaja: {p}");

        // ESTABLE: va ANTES de la marca, porque el núcleo cambia cuando el
        // operador lo edita y no turno a turno. Detrás de la marca no lo cubriría
        // la caché y se pagaría entero en cada petición.
        let corte = p.find(CACHE_BOUNDARY).expect("falta la marca");
        assert!(p.find("dominio = CONTOSO").unwrap() < corte, "el núcleo cayó fuera de la caché");

        // Sin nada puesto, la sección no sale: un encabezado vacío enseña a
        // saltárselo, y el día que traiga algo tampoco se mira.
        let vacio = build(&Ctx::default());
        assert!(!vacio.contains("CORE MEMORY"), "sale el encabezado del núcleo sin hechos");

        // Y se puede apagar en caliente, como las demás, para aislar.
        disable("Nucleo");
        let apagado = build(&Ctx { nucleo: &bloque, ..Default::default() });
        assert!(!apagado.contains("dominio = CONTOSO"));
        enable("Nucleo");
        assert!(build(&Ctx { nucleo: &bloque, ..Default::default() }).contains("dominio = CONTOSO"));
    }

    /// Un bloque de núcleo como el que devuelve `memory::render_core`, hecho con
    /// su propio renderizador para que la forma sea la de verdad.
    fn lucy_core_bloque() -> String {
        crate::memory::render_core_block(&[crate::memory::CoreMemoryEntry {
            id: "environment:dominio".into(),
            section: "environment".into(),
            key: "dominio".into(),
            value: "CONTOSO".into(),
            pinned: true,
            created_at: 0,
            updated_at: 0,
            decay_score: Some(1.0),
        }])
    }

    #[test]
    fn una_seccion_apagada_no_sale_y_vuelve_al_encenderla() {
        let _s = serie();
        // El interruptor existe para aislar: cuando Lucy contesta raro, apagar
        // una sección y repetir la orden dice en un turno si era esa.
        assert!(build(&Ctx::default()).contains("CREDENCIALES"));
        disable("Safety");
        assert!(!build(&Ctx::default()).contains("CREDENCIALES"));
        assert_eq!(disabled(), vec!["Safety".to_string()]);
        enable("Safety");
        assert!(build(&Ctx::default()).contains("CREDENCIALES"));
    }

    #[test]
    fn el_prompt_de_un_modelo_flojo_es_otro_y_no_el_mismo_recortado() {
        let _s = serie();
        // Cuatro reglas se cumplen; cuarenta se ignoran y se contesta en prosa
        // sin emitir ninguna etiqueta.
        let m = snap();
        let full = build(&Ctx { machine: Some(&m), ..Default::default() });
        let weak = build(&Ctx { machine: Some(&m), weak_model: true, ..Default::default() });
        assert!(weak.len() * 3 < full.len(), "{} vs {}", weak.len(), full.len());
        // Lo que no se puede perder: quién es y en qué equipo está.
        assert!(weak.contains("Eres Lucy"));
        assert!(weak.contains("WORKSTATION-16"));
        assert!(weak.contains("<EXECUTE>"));
    }

    #[test]
    fn el_nivel_lo_dice_el_catalogo_y_no_el_nombre() {
        let _s = serie();
        // Lo económico es flojo, lo demás no. Probado con los que la heurística
        // vieja clasificaba MAL, que son los que importan:
        //
        //   • «flash» dejó de querer decir pequeño. El catálogo describe a
        //     `gemini-3.5-flash` como «rendimiento de frontera sostenido», y en
        //     una prueba real compuso un comando compuesto y analizó tres
        //     ficheros. Se le estaba mandando el prompt corto, sin herramientas.
        assert!(!model_is_weak("gemini-3.5-flash"), "◐ equilibrado no es flojo");
        assert!(!model_is_weak("gemini-3.6-flash"), "◐ equilibrado no es flojo");
        assert!(!model_is_weak("deepseek-v4-flash"), "◇ intermedio no es flojo");
        assert!(!model_is_weak("claude-haiku-4-5"), "▸ rápido no es flojo");
        //   • y al revés: un económico que el nombre no delataba se estaba
        //     llevando el prompt entero.
        assert!(model_is_weak("gpt-5.6-luna"), "◯ económico sí es flojo");
        assert!(model_is_weak("gemini-3.5-flash-lite"));
        assert!(model_is_weak("openai/gpt-oss-20b"));

        // Lo de arriba del catálogo, intacto.
        assert!(!model_is_weak("claude-opus-5"));
        assert!(!model_is_weak("gemini-3.1-pro-preview"));
        // Y con sufijo de esfuerzo, que es como llegan de verdad del selector.
        assert!(!model_is_weak("claude-opus-5::xhigh"));
    }

    #[test]
    fn un_modelo_local_se_juzga_por_su_tamano() {
        let _s = serie();
        // Los de Ollama no están en el catálogo —se descubren en la máquina—,
        // así que ahí sí hay que adivinar, y el tamaño en el nombre es lo único
        // que hay.
        assert!(model_is_weak("llama3:8b"));
        assert!(model_is_weak("qwen3:3b"));
        assert!(!model_is_weak("llama3:70b"));
        // `mini` suelto haría que "geMINI" entrara aquí. El guion lo evita.
        assert!(!model_is_weak("gemini-loquesea"));
    }

    #[test]
    fn el_perfil_del_operador_solo_sale_si_lo_hay() {
        let _s = serie();
        // "El operador se llama (vacío)" es peor que no decir nada: el modelo lo
        // trata como un dato y contesta a un nombre en blanco.
        assert!(!build(&Ctx::default()).contains("El operador se llama"));
        let p = build(&Ctx { user_name: "Iván", ..Default::default() });
        assert!(p.contains("El operador se llama Iván"));
    }

    #[test]
    fn con_hosts_configurados_se_le_ofrece_la_ejecucion_remota() {
        let _s = serie();
        // Antes esta sección le decía que lo remoto «TODAVÍA NO está migrado» y
        // le pedía que diera el comando para copiar a mano. Era cierto hasta que
        // se migró NexShell; desde entonces el registro de equipos y
        // `hosts::run_remote` existen, y la frase se quedó pidiéndole que no
        // usara algo que sí funciona.
        let p = build(&Ctx { hosts: "srv-01 (10.0.0.5)", ..Default::default() });
        assert!(p.contains("srv-01"));
        assert!(p.contains("EXECUTE_REMOTE"), "no se le ofrece la etiqueta");
        assert!(!p.contains("TODAVÍA NO"), "sigue diciendo que no se puede");
        // Y la advertencia que sí sigue en pie: un <EXECUTE> a secas corre AQUÍ.
        assert!(p.contains("equipo equivocado"));
        // El shell del equipo de destino, que no tiene por qué ser PowerShell.
        assert!(p.contains("bash"), "no le dice que un Linux lleva bash");
    }
}

#[cfg(test)]
mod presupuesto_del_bucle {
    use super::*;

    const CAMBIO: u32 = 3;

    #[test]
    fn con_menos_de_un_cambio_se_dice_para_que_alcanza() {
        // EL CASO QUE MAS IMPORTA ACERTAR, y el que hundio a la version de
        // `forks`: un «te quedan 2» con el cambio a tres invita a intentar el
        // cambio, y la guarda lo rechaza. El paso se pierde y el modelo no sabe
        // por que. Decirle PARA QUE alcanza es lo que lo evita.
        for restan in [1, 2] {
            let t = aviso_de_presupuesto(restan, CAMBIO);
            assert!(t.contains("MIRAR"), "no dice para que alcanza: {t}");
            assert!(t.contains("no para cambiar"), "no dice para que NO alcanza: {t}");
        }
        assert!(aviso_de_presupuesto(1, CAMBIO).contains("queda 1 punto"), "singular");
        assert!(aviso_de_presupuesto(2, CAMBIO).contains("quedan 2 puntos"), "plural");
    }

    #[test]
    fn con_presupuesto_de_sobra_se_dan_las_dos_conversiones() {
        // El numero pelado no le sirve al modelo para priorizar: nueve puntos son
        // nueve consultas o tres cambios, y esa es la decision que tiene delante.
        let t = aviso_de_presupuesto(9, CAMBIO);
        assert!(t.contains("9 puntos"), "{t}");
        assert!(t.contains("9 consultas"), "no traduce a consultas: {t}");
        assert!(t.contains("3 cambios"), "no traduce a cambios: {t}");
    }

    #[test]
    fn a_cero_se_le_dice_que_pare_y_responda() {
        let t = aviso_de_presupuesto(0, CAMBIO);
        assert!(t.contains("acabado"), "{t}");
        assert!(t.contains("Responde"), "no le dice que haga con lo que tiene: {t}");
    }

    #[test]
    fn el_presupuesto_cae_del_lado_que_cambia_de_la_marca() {
        // LA TRAMPA QUE ESTO CIERRA. Si esta seccion fuera estable, un numero que
        // cambia en cada turno caeria del lado CACHEADO del corte: cada turno
        // escribiria una entrada nueva de cache y ninguna se leeria jamas. La
        // cifra habria costado el ahorro entero.
        let secs = secciones();
        let p = secs
            .iter()
            .find(|s| s.name() == "Presupuesto")
            .expect("la seccion se quito del registro");
        assert!(!p.stable(), "el presupuesto cambia en cada turno: no puede ser estable");
        let primera_inestable = {
            let mut v: Vec<_> = secs.iter().filter(|s| !s.stable()).map(|s| s.priority()).collect();
            v.sort_unstable();
            v[0]
        };
        assert!(
            p.priority() >= primera_inestable,
            "queda por encima del corte y se cachearia"
        );
    }

    #[test]
    fn fuera_del_automatico_no_se_menciona() {
        // Sin cadena no hay presupuesto, y una linea que dice «te quedan N
        // puntos» cuando cada comando lo aprueba una persona es ruido que ademas
        // sugiere un limite que no existe.
        let p = build(&Ctx { presupuesto: None, ..Default::default() });
        assert!(!p.contains("puntos de ejecución"), "habla de presupuesto sin cadena");
    }
}

/// Manos: con el canal nativo, la seccion de acciones cambia de contrato.
#[cfg(test)]
mod lecturas_por_su_canal {
    use super::*;

    #[test]
    fn con_el_canal_nativo_no_se_le_ensena_la_lista_de_etiquetas() {
        // CON LAS DOS COSAS DELANTE HACE LAS DOS COSAS: escribe la etiqueta, o
        // llama, o las dos segun el turno — y entonces no hay forma de saber que
        // camino se esta midiendo. Asi que la lista no se queda «por si acaso».
        let con = build(&Ctx { nativas: true, ..Default::default() });
        let sin = build(&Ctx { nativas: false, ..Default::default() });

        assert!(!con.contains("<TOOL>readfile:"), "le enseña la etiqueta y la herramienta");
        assert!(sin.contains("<TOOL>readfile:"), "sin canal nativo se queda sin lecturas");

        // Y LOS NOMBRES SALEN DE LA MISMA TABLA que se le declara: escritos a mano
        // aqui, el dia que entre una herramienta mas se queda sin anunciar — que
        // es lo que ya paso con `readlines`, anunciada y sin despachar.
        for e in crate::tools::ESQUEMAS {
            assert!(con.contains(e.nombre), "no le dice que tiene «{}»", e.nombre);
        }
        assert!(con.contains("LLÁMALAS"), "no le dice que son llamadas y no texto: {con}");

        // LO QUE NO CAMBIA EN NINGUNO DE LOS DOS: escribir sigue siendo una
        // etiqueta, porque pasa por la puerta del operador y no se declara.
        for s in [&con, &sin] {
            assert!(s.contains("<TOOL>writefile:"), "se perdio la escritura");
            assert!(s.contains("fork_task"), "se perdieron los sub-agentes");
            assert!(s.contains("Esas y ninguna más"), "se perdio el aviso de la lista");
        }
    }
}
