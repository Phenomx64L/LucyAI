//! Que se pueda contestar «¿cuánto me costó Lucy este mes?».
//!
//! ERA UNA PIEZA ENTERA MENOS LA LÍNEA QUE LA GUARDA. `pricing::cost` sabe
//! tarifar desde siempre, los tokens se cuentan turno a turno, el tope de gasto
//! funciona y apaga el automático — y todo eso vivía en el struct de cada
//! pestaña, en memoria. Al cerrar el programa desaparecía. Los datos viejos
//! tampoco servían: la tabla `token_usage` tiene casi mil filas que escribió la
//! app Tauri hasta el 21 de agosto y ahí se paró, porque la cara nueva no la
//! tocaba.
//!
//! Un solo `#[test]` con secciones, por el `OnceCell` del pool.

use lucy_core::cloud::Uso;
use lucy_core::usage::{self, Para};

/// Un uso sin caché, que es como se apuntaba todo antes de separarla.
fn uso(entrada: u32, salida: u32) -> Uso {
    Uso { entrada, salida, ..Uso::default() }
}

fn arranca() {
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let p = std::env::temp_dir().join(format!(
            "lucy-usage-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|x| x.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&p);
        lucy_core::init(&p).expect("init");
        usage::ensure_schema().expect("esquema");
    });
}

/// Un modelo que SÍ está en el catálogo de tarifas, para que el coste no salga
/// cero y las sumas signifiquen algo.
const TARIFADO: &str = "claude-sonnet-5";

#[test]
fn el_gasto_sobrevive_y_se_puede_desglosar() {
    arranca();

    // ── NADA APUNTADO, CERO Y SIN REVENTAR ──────────────────────────────────
    //
    // Es el estado de una instalación nueva, y la pantalla de Configuración lo
    // pide en cada visita.
    let r = usage::resumen(30).expect("resumen");
    assert_eq!(r.llamadas, 0);
    assert_eq!(r.total, 0.0);
    assert!(r.por_para.is_empty(), "un desglose de la nada tiene que venir vacío");

    // ── UNA LLAMADA SE APUNTA CON SU PRECIO ─────────────────────────────────
    usage::apunta(TARIFADO, uso(10_000, 500), Para::Chat, "7").expect("apuntar");
    let r = usage::resumen(30).expect("resumen");
    assert_eq!(r.llamadas, 1);
    assert_eq!(r.entrada, 10_000);
    assert_eq!(r.salida, 500);
    let esperado = lucy_core::pricing::cost(TARIFADO, 10_000, 500).expect("tarifa");
    assert_eq!(r.cache_lectura, 0, "una llamada sin caché no puede traer tokens cacheados");
    assert_eq!(r.ahorro, 0.0);
    assert!(
        (r.total - esperado).abs() < 1e-9,
        "el coste guardado no es el que dice la tarifa: {} vs {esperado}",
        r.total
    );

    // ── NI UNA FILA POR NADA ────────────────────────────────────────────────
    //
    // Un reintento que falló antes de salir, o una respuesta servida de caché,
    // no es gasto. Llenar la tabla de ceros haría que «cuántas llamadas hice»
    // dejara de significar algo.
    usage::apunta(TARIFADO, uso(0, 0), Para::Chat, "7").expect("apuntar");
    assert_eq!(usage::resumen(30).expect("resumen").llamadas, 1, "se apuntó una llamada vacía");

    // ── SIN PRECIO TAMBIÉN SE APUNTA ────────────────────────────────────────
    //
    // Un modelo local gasta cero dinero pero sí tokens, y borrar esas filas
    // dejaría el recuento de uso mintiendo. El coste va a cero, que es cierto.
    usage::apunta("llama3.2:3b", uso(4_000, 900), Para::Chat, "7").expect("apuntar");
    let r = usage::resumen(30).expect("resumen");
    assert_eq!(r.llamadas, 2, "una llamada sin tarifa no se apuntó");
    assert_eq!(r.entrada, 14_000, "sus tokens no se sumaron");
    assert!(
        (r.total - esperado).abs() < 1e-9,
        "un modelo sin tarifa añadió dinero de la nada"
    );

    // ── EL DESGLOSE POR PARA QUÉ, QUE ES LA MITAD ÚTIL ──────────────────────
    //
    // Saber que se gastaron doce dólares no sugiere nada. Saber que cuatro se
    // fueron en poner títulos sugiere titular con el modelo local — y la V1 no
    // lo podía decir porque escribía `ask_lucy_stream` en todas las filas.
    usage::apunta(TARIFADO, uso(2_000, 60), Para::Titulo, "7").expect("apuntar");
    usage::apunta(TARIFADO, uso(2_000, 60), Para::Titulo, "8").expect("apuntar");
    usage::apunta(TARIFADO, uso(30_000, 1_200), Para::Fork, "7").expect("apuntar");

    let r = usage::resumen(30).expect("resumen");
    let cubos: std::collections::HashMap<&str, (f64, usize)> =
        r.por_para.iter().map(|(k, c, n)| (k.as_str(), (*c, *n))).collect();
    assert_eq!(cubos.get("titulo").map(|x| x.1), Some(2), "los títulos no se cuentan aparte");
    assert_eq!(cubos.get("fork").map(|x| x.1), Some(1), "los sub-agentes no se cuentan aparte");
    assert_eq!(cubos.get("chat").map(|x| x.1), Some(2));

    // EL TOTAL CUADRA CON LA SUMA DEL DESGLOSE. Si no cuadrara —porque cada
    // consulta resolviera su propio corte de fecha con el reloj corriendo entre
    // ellas— la pantalla enseñaría dos cifras que no encajan por unos céntimos,
    // que es la clase de descuadre que hace desconfiar de todo lo demás.
    let suma: f64 = r.por_para.iter().map(|(_, c, _)| c).sum();
    assert!((suma - r.total).abs() < 1e-9, "el total {} no cuadra con el desglose {suma}", r.total);
    let suma_modelos: f64 = r.por_modelo.iter().map(|(_, c, _)| c).sum();
    assert!((suma_modelos - r.total).abs() < 1e-9, "el desglose por modelo no cuadra");

    // El más caro manda en la lista: es lo que se enseña primero.
    assert_eq!(r.por_para[0].0, "fork", "el desglose no viene por coste descendente");

    // ── DOS LLAMADAS DEL MISMO INSTANTE NO SE PISAN ─────────────────────────
    //
    // La clave primaria es TEXT porque así la dejó la V1. Con los nanosegundos
    // solos, un fork y su padre terminando en el mismo tic chocarían y la
    // segunda fila se perdería en silencio — que es la peor forma de perder
    // dinero de la factura.
    let antes = usage::resumen(30).expect("resumen").llamadas;
    for _ in 0..50 {
        usage::apunta(TARIFADO, uso(1, 1), Para::Chat, "9").expect("apuntar");
    }
    assert_eq!(
        usage::resumen(30).expect("resumen").llamadas,
        antes + 50,
        "se perdieron filas por choque de identificador"
    );

    // ── LA CACHÉ, APARTE, Y CON SU AHORRO ───────────────────────────────────
    //
    // El prompt de sistema de Lucy viaja en cada turno y se cachea: desde el
    // segundo turno, la mayor parte de la entrada es una lectura de caché a una
    // décima parte del precio. Apuntándolo todo como entrada normal, la fila
    // decía la verdad en tokens y mentía en dinero — y de ese dinero cuelga el
    // tope que apaga el automático.
    let antes = usage::resumen(30).expect("resumen");
    let leyendo = Uso { entrada: 53, cache_lectura: 20_000, cache_escritura: 0, salida: 140 };
    usage::apunta(TARIFADO, leyendo, Para::Chat, "10").expect("apuntar");
    let r = usage::resumen(30).expect("resumen");

    // Los tokens de entrada siguen siendo TODOS: lo cacheado es un desglose de
    // ellos, no un extra. Si se sumaran aparte, el recuento del mes subiría solo
    // por conectar la caché.
    assert_eq!(r.entrada, antes.entrada + 20_053, "la entrada dejó de contar lo cacheado");
    assert_eq!(r.cache_lectura, antes.cache_lectura + 20_000);

    // Y el dinero: esos 20.000 tokens se cobran a 0,1×, así que la fila cuesta
    // mucho menos que la misma llamada sin caché.
    let con = r.total - antes.total;
    let sin = lucy_core::pricing::cost(TARIFADO, 20_053, 140).expect("tarifa");
    assert!(con < sin / 2.0, "la lectura de caché se cobró casi como entrada: {con} vs {sin}");

    // El ahorro que se enseña es exactamente la diferencia.
    assert!(
        (r.ahorro - antes.ahorro - (sin - con)).abs() < 1e-9,
        "el ahorro no cuadra con lo que se dejó de pagar: {} vs {}",
        r.ahorro - antes.ahorro,
        sin - con
    );

    // Un modelo local también apunta lo que reutilizó, y no cuesta nada.
    let antes = usage::resumen(30).expect("resumen");
    let local = Uso { entrada: 1, cache_lectura: 45, cache_escritura: 0, salida: 308 };
    usage::apunta("qwen3:0.6b", local, Para::Chat, "10").expect("apuntar");
    let r = usage::resumen(30).expect("resumen");
    assert_eq!(r.cache_lectura, antes.cache_lectura + 45);
    assert!((r.total - antes.total).abs() < 1e-9, "un modelo local sumó dinero");
    assert!((r.ahorro - antes.ahorro).abs() < 1e-9, "lo gratis no ahorra dinero");

    // ── HOY ES UN SUBCONJUNTO DEL MES ───────────────────────────────────────
    //
    // `gasto_de_hoy` es lo que hace posible un tope diario: `spend_limit` es por
    // sesión y se reinicia en cada arranque, así que hoy no impide gastar diez
    // veces el tope abriendo Lucy diez veces.
    let hoy = usage::gasto_de_hoy();
    let mes = usage::resumen(30).expect("resumen").total;
    assert!(hoy > 0.0, "todo lo apuntado es de hoy y sale cero");
    assert!(hoy <= mes + 1e-9, "lo de hoy no puede pasar de lo del mes: {hoy} > {mes}");

    // ── EL MODELO LOCAL CUESTA CERO Y AUN ASÍ SE MIDE ───────────────────────
    //
    // Tres cubos —`titulo`, `chips`, `reflexion`— los llena Ollama, que no
    // cobra. Guardarlos igual es lo que separa «no cuesta dinero» de «no se
    // está midiendo», que en una pantalla de coste no pueden leerse iguales: la
    // segunda es un agujero y la primera es una respuesta.
    //
    // La extracción del JSON de Ollama se prueba en `chat.rs`, que es donde
    // vive y donde se llega a un `pub(crate)`.
    let antes = usage::resumen(30).expect("resumen").llamadas;
    usage::apunta("qwen3:0.6b", uso(0, 0), Para::Reflexion, "").expect("apuntar");
    assert_eq!(
        usage::resumen(30).expect("resumen").llamadas,
        antes,
        "una destilación de la que no se sabe el gasto dejó fila"
    );

    usage::apunta("qwen3:0.6b", uso(412, 37), Para::Reflexion, "").expect("apuntar");
    let r = usage::resumen(30).expect("resumen");
    assert_eq!(r.llamadas, antes + 1);
    let refl = r
        .por_para
        .iter()
        .find(|(k, ..)| k == "reflexion")
        .expect("el cubo de la reflexión no existe");
    assert_eq!(refl.2, 1, "la destilación no dejó su fila");
    assert!(refl.1.abs() < 1e-9, "un modelo local sin tarifa sumó dinero: {}", refl.1);
}
