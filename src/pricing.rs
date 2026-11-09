//! Lo que cuesta cada turno.
//!
//! Duplica `src/lib/model-pricing.ts` con el mismo trato que el catálogo de
//! modelos: se copia a propósito porque el frontend nativo no puede importar
//! JavaScript, y el test del final compara los dos ficheros para que el
//! duplicado no pueda derivar. Un precio desactualizado no falla — miente, que
//! es peor.
//!
//! Los precios son POR MIL TOKENS, como en el original. La tentación es
//! guardarlos por millón, que es como los publican los proveedores; se guardan
//! como están para que la comparación con el fichero de la app sea literal y no
//! haya que confiar en una conversión al leerla.

/// `(id, entrada por 1K, salida por 1K)`.
///
/// ── ANTHROPIC, REVISADO CONTRA SU TABLA EL 8 DE NOVIEMBRE DE 2026 ───────────
///
/// SONNET 5 COBRABA UN 50 % DE MÁS. Estaba a 3 $/15 $ por millón, la subida que
/// Anthropic anunció para el 1 de septiembre al acabar el precio de lanzamiento;
/// la tabla lleva ahora una nota que dice que esa subida «will not occur» y que
/// los 2 $/10 $ son el precio normal. Con el tope de gasto colgando de esta cifra,
/// el automático se apagaba antes de tiempo con ese modelo.
///
/// Y OPUS 4.5 ESTABA AL TRIPLE: 15 $/75 $, el precio de Opus 4 y 4.1; la tabla lo
/// da a 5 $/25 $. No está en el catálogo, así que hoy no se cobraba con él.
///
/// Haiku 5.5 tiene DOS precios según el largo del prompt —0,10 $/0,50 $ hasta
/// 100.000 tokens, cinco veces más por encima—. Va el bajo: lo que Lucy manda lo
/// limita el tope de bolsillo de `turns`, que se queda en unos 45.000.
pub const PRICES: &[(&str, f64, f64)] = &[
    ("claude-fable-5-1", 0.010, 0.050),
    ("claude-opus-5-5", 0.004, 0.020),
    ("claude-sonnet-5-5", 0.002, 0.010),
    ("claude-haiku-5-5", 0.0001, 0.0005),
    ("claude-opus-5", 0.005, 0.025),
    ("claude-opus-4-8", 0.005, 0.025),
    ("claude-opus-4-7", 0.005, 0.025),
    ("claude-opus-4-6", 0.005, 0.025),
    ("claude-opus-4-5", 0.005, 0.025),
    ("claude-sonnet-5", 0.002, 0.010),
    ("claude-sonnet-4-6", 0.003, 0.015),
    ("claude-sonnet-4-5", 0.003, 0.015),
    ("claude-fable-5", 0.010, 0.050),
    ("claude-haiku-4-5", 0.001, 0.005),
    ("gemini-3.1-pro-preview", 0.0020, 0.012),
    ("gemini-3.6-flash", 0.0015, 0.0075),
    ("gemini-3.5-flash", 0.0015, 0.0090),
    ("gemini-3.5-flash-lite", 0.00030, 0.0025),
    ("gemini-3.1-flash-lite", 0.00025, 0.0015),
    ("gemini-3.1-flash-lite-preview", 0.00025, 0.0015),
    ("gpt-5.6-sol", 0.005, 0.030),
    ("gpt-5.6-terra", 0.0025, 0.015),
    ("gpt-5.6-luna", 0.001, 0.006),
    ("gpt-5.5", 0.005, 0.020),
    ("gpt-5.4-mini", 0.00020, 0.00080),
    ("gpt-5.4-nano", 0.00010, 0.00040),
    ("gpt-5.3-codex", 0.005, 0.020),
    ("gpt-4o", 0.0025, 0.010),
    ("gpt-4o-mini", 0.00015, 0.0006),
    ("grok-4.5", 0.0020, 0.0060),
    ("grok-4.3", 0.00125, 0.0025),
    ("deepseek-v4-flash", 0.00014, 0.00028),
    ("deepseek-v4-pro", 0.000435, 0.00087),
];

/// Precio de respaldo para NVIDIA NIM.
///
/// El catálogo lista diez modelos alojados de terceros y el original no les pone
/// precio uno a uno: cobra por alojamiento, no por modelo. Una media es más
/// honesta que inventar diez cifras distintas.
///
/// SOLO PARA LOS DE NVIDIA, y hacía falta decirlo: se elegía por la BARRA del
/// id, y los modelos de Ollama la llevan también —`hf.co/…`, `usuario/modelo`—.
/// Con el recuento del chat local, un modelo gratis empezaba a cobrar céntimos
/// por turno y podía disparar el tope de gasto que apaga el automático.
pub const NVIDIA_FALLBACK: (f64, f64) = (0.0008, 0.0024);

/// Lo que cuestan `input` y `output` tokens con un modelo, en dólares.
///
/// El sufijo `::nivel` se quita antes de buscar: el esfuerzo cambia cuántos
/// tokens se generan, no lo que cuesta cada uno.
///
/// Un modelo sin precio conocido devuelve `None` y NO cero. Cero se sumaría al
/// total como si fuera gratis, y un contador que dice 0,00 $ después de una hora
/// de trabajo es peor que uno que no está.
///
/// LO LOCAL SÍ TIENE PRECIO, Y ES CERO. Todo id que no está en el catálogo va a
/// Ollama —`cloud::provider_of`—, así que si hay tokens que tarifar, los contó
/// la máquina del operador. Devolver `None` ahí dejaba el coste de la pestaña
/// en «no se sabe» con el primer recuento del chat local, y la pestaña salía
/// del total de la sesión. Solo el id vacío sigue siendo «no se sabe»: es una
/// tarea que murió antes de saber con qué iba a hablar.
/// Lo que cuesta un token de caché frente a uno de entrada normal: `(lectura,
/// escritura)`, por id base, para las casas que NO lo cobran igual en toda su
/// familia.
///
/// De la tabla de precios de cada proveedor, dividiendo dos celdas de la MISMA
/// fila, el 26 de septiembre de 2026. Una lectura de caché nunca es gratis y casi
/// nunca cuesta lo mismo: en xAI son cuatro multiplicadores distintos según el
/// modelo, y en DeepSeek dos. Con una constante para todos, el descuento de unos
/// se le aplicaría a otros.
const CACHE: &[(&str, f64, f64)] = &[
    // xAI: «Cached input / 1M tokens» contra «Input / 1M tokens», y el
    // multiplicador es el mismo por debajo y por encima de 200K de prompt.
    ("grok-4.5", 0.15, 1.0),  // $0,30 sobre $2,00
    ("grok-4.3", 0.16, 1.0),  // $0,20 sobre $1,25
    // DeepSeek: «CACHE HIT» contra «CACHE MISS». Los multiplicadores se
    // conservan en horario punta y fuera de él, porque los dos precios suben
    // igual.
    ("deepseek-v4-flash", 0.02, 1.0),          // $0,003 sobre $0,15 — 1/50
    ("deepseek-v4-pro", 1.0 / 30.0, 1.0),      // $0,022 sobre $0,66 — 1/30
    // OpenAI cobra la ESCRITURA solo en GPT-5.6 y posteriores: «Cache write
    // charge | 1.25x the uncached input-token rate» para esa columna, y «No
    // additional cache-write charge» para GPT-5.5 y los anteriores.
    ("gpt-5.6-sol", 0.1, 1.25),
    ("gpt-5.6-terra", 0.1, 1.25),
    ("gpt-5.6-luna", 0.1, 1.25),
    // Anthropic: las tres excepciones al 0,1× de la casa, con la escritura de
    // cinco minutos al 1,25× de siempre. Notas 1 y 2 de su tabla, el 8-nov-2026:
    // «0.025x the base input price» en Fable 5.1 —0,25 $ sobre 10 $— y «0.05x» en
    // Opus 5.5 y Sonnet 5.5 —0,20 $ sobre 4 $ y 0,10 $ sobre 2 $—.
    ("claude-fable-5-1", 0.025, 1.25),
    ("claude-opus-5-5", 0.05, 1.25),
    ("claude-sonnet-5-5", 0.05, 1.25),
];

/// Los multiplicadores de `modelo`: los suyos si los tiene, y si no los de su
/// casa.
///
/// ── LO QUE DICE CADA UNA ────────────────────────────────────────────────────
///
/// - **Anthropic**: «Cache read tokens are 0.1 times the base input tokens
///   price» y «5-minute cache write tokens are 1.25 times the base input tokens
///   price». Lucy escribe caché de cinco minutos (`ephemeral`), no de una hora,
///   que serían 2×. Las excepciones publicadas —0,025× en Fable 5.1, 0,05× en
///   Opus 5.5 y Sonnet 5.5— entraron en el catálogo el 8-nov-2026 y tienen su
///   fila en `CACHE`; el resto de Anthropic va al 0,1×.
/// - **OpenAI**: 0,1×, que en GPT-5.6 y posteriores es una regla escrita
///   —«0.1x the uncached input-token rate»— y en los anteriores sale de dividir
///   su fila. La escritura, arriba.
/// - **Gemini**: 0,1× en todos, comprobado fila a fila en el nivel estándar. Sin
///   cargo de escritura; la caché explícita cobra almacenamiento por hora, y
///   Lucy no la usa.
/// - **NVIDIA y Ollama**: sin descuento conocido, y da igual. NVIDIA no publica
///   precio por token —su endpoint alojado se mide en créditos— y no devuelve
///   ningún campo de tokens cacheados; Ollama es local y cuesta cero.
///
/// Sin multiplicador conocido se cobra COMO ENTRADA NORMAL: un techo honesto,
/// que es lo que había antes de separar la caché.
fn multiplicadores(base: &str) -> (f64, f64) {
    if let Some((_, lectura, escritura)) = CACHE.iter().find(|(id, _, _)| *id == base) {
        return (*lectura, *escritura);
    }
    match crate::cloud::provider_of(base) {
        crate::cloud::Provider::Anthropic => (0.1, 1.25),
        crate::cloud::Provider::OpenAi | crate::cloud::Provider::Gemini => (0.1, 1.0),
        _ => (1.0, 1.0),
    }
}

/// Lo que cuesta una llamada con su uso desglosado, en dólares.
///
/// ── POR QUÉ NO VALE MULTIPLICAR LA ENTRADA ENTERA ───────────────────────────
///
/// El prompt de sistema de Lucy viaja en CADA turno y se cachea, así que desde el
/// segundo turno la mayor parte de la entrada es una lectura de caché a una
/// décima parte del precio. Cobrándolo todo a precio de entrada, la cifra era un
/// techo —nunca por debajo de la factura— pero un techo que en una conversación
/// larga con Opus se va al triple de lo cobrado. Y de ese número cuelga el tope
/// que apaga el automático.
pub fn cost_uso(model: &str, u: crate::cloud::Uso) -> Option<f64> {
    let base = model.split_once("::").map_or(model, |(b, _)| b);
    let (pin, pout) = precio(base)?;
    let (lectura, escritura) = multiplicadores(base);
    let por_mil = |t: u32, p: f64| f64::from(t) / 1000.0 * p;
    Some(
        por_mil(u.entrada, pin)
            + por_mil(u.cache_lectura, pin * lectura)
            + por_mil(u.cache_escritura, pin * escritura)
            + por_mil(u.salida, pout),
    )
}

pub fn cost(model: &str, input: u32, output: u32) -> Option<f64> {
    cost_uso(model, crate::cloud::Uso { entrada: input, salida: output, ..Default::default() })
}

/// El precio por mil tokens de `base`: `(entrada, salida)`.
///
/// `None` no es lo mismo que cero: un modelo de la nube sin fila no se sabe lo
/// que cuesta, y lo que va a Ollama cuesta cero de verdad. Ver `cost`.
fn precio(base: &str) -> Option<(f64, f64)> {
    PRICES
        .iter()
        .find(|(id, _, _)| *id == base)
        .map(|(_, i, o)| (*i, *o))
        .or_else(|| {
            (base.contains('/')
                && crate::cloud::provider_of(base) == crate::cloud::Provider::Nvidia)
                .then_some(NVIDIA_FALLBACK)
        })
        .or_else(|| {
            (!base.trim().is_empty()
                && crate::cloud::provider_of(base) == crate::cloud::Provider::Ollama)
                .then_some((0.0, 0.0))
        })
}

/// El total, como se enseña en la barra de estado.
///
/// Cuatro decimales por debajo de un céntimo: con dos, una conversación entera
/// con Flash se ve como 0,00 $ y el contador parece roto. Por encima, dos bastan
/// y más solo ensucian.
pub fn fmt_usd(total: f64) -> String {
    // EL CERO NEGATIVO EXISTE Y SE IMPRIME. `{:.2}` sobre `-0.0` escribe
    // «-0.00», y eso salía en la vista de Configuración: «llevas $-0.00». Un
    // contador a cero con signo hace dudar de todas las demás cifras de la
    // pantalla, que es mucho daño para un carácter. Sumar cero costes puede
    // producirlo, así que se normaliza aquí y no en cada sitio que suma.
    let total = if total == 0.0 { 0.0 } else { total };
    if total > 0.0 && total < 0.01 {
        format!("${total:.4}")
    } else {
        format!("${total:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los ids del catalogo que se cobran, ya sin el sufijo de esfuerzo.
    ///
    /// Fuera: Ollama —que corre en la maquina y no cobra— y las dos entradas de
    /// escribir a mano, que no son modelos sino un hueco donde teclear uno.
    fn los_de_pago() -> Vec<&'static str> {
        crate::models::GROUPS
            .iter()
            .filter(|g| g.provider != "ollama")
            .flat_map(|g| g.options.iter())
            .map(|o| o.id.split("::").next().unwrap_or(o.id))
            .filter(|id| !id.ends_with("-custom"))
            .collect()
    }

    #[test]
    fn todo_modelo_que_se_ofrece_tiene_precio() {
        // ESTE TEST SUSTITUYE AL QUE COMPARABA CON `model-pricing.ts` DE LA V1.
        // Aquel vigilaba que dos tablas de precios —una en Rust, otra en
        // JavaScript— no se separaran. Ya no hay dos tablas, asi que el test se
        // saltaba solo y ocupaba el sitio de uno que mirara.
        //
        // Lo que queda por vigilar es la otra mitad del mismo fallo: el menu de
        // modelos y la tabla de precios siguen siendo dos listas en dos ficheros
        // distintos. Un modelo que se pueda elegir y no tenga fila aqui hace que
        // `cost()` devuelva `None`, y esa conversacion suma CERO. El contador no
        // se rompe: se equivoca en silencio, solo para ese modelo, y nadie lo
        // reporta porque no hay nada roto que ver.
        let sin_precio: Vec<&str> =
            los_de_pago().into_iter().filter(|id| cost(id, 1000, 1000).is_none()).collect();
        assert!(
            sin_precio.is_empty(),
            "se pueden elegir y no cuestan nada: {sin_precio:?}"
        );
    }

    #[test]
    fn el_vigilante_de_precios_no_esta_mirando_una_lista_vacia() {
        // SUELO. Si `los_de_pago` deja de encontrar modelos —porque cambio la
        // forma del catalogo, o el sufijo, o el nombre del grupo local— el test
        // de arriba pasaria siempre recorriendo cero elementos. Un test que se
        // apaga solo es peor que no tenerlo.
        //
        // 40 Y NO 20, QUE ERA LO QUE PONIA. Hoy son 47, asi que un suelo de 20
        // solo cazaba el desastre —un rascador que devuelve cero— y dejaba pasar
        // el fallo realista: que se caiga un grupo entero del catalogo. NVIDIA
        // son diez modelos; sin ellos quedan 37, y con el suelo viejo esto seguia
        // en verde. Un margen de siete deja sitio para retirar un par de modelos
        // sin tocar el test.
        //
        // Y NO SE FIJA EN 47 EXACTO a proposito: un suelo que hay que subir cada
        // vez que se añade un modelo es un suelo que alguien acaba borrando.
        let n = los_de_pago().len();
        assert!(n >= 40, "el catalogo solo dio {n} modelos de pago: ya no lo esta leyendo");
    }

    #[test]
    fn lo_que_sale_de_la_cache_cuesta_una_fraccion() {
        use crate::cloud::Uso;
        // El turno real que se midió con Opus 5: 53 tokens frescos, 2.022 leídos
        // de la caché y 140 de salida. Cobrando la entrada entera a precio de
        // entrada —lo que se hacía— ese turno salía por casi el triple de su
        // parte de entrada.
        let leyendo = Uso { entrada: 53, cache_lectura: 2_022, cache_escritura: 0, salida: 140 };
        let entero = Uso { entrada: 2_075, cache_lectura: 0, cache_escritura: 0, salida: 140 };
        let (con, sin) = (
            cost_uso("claude-opus-5::high", leyendo).expect("precio"),
            cost_uso("claude-opus-5::high", entero).expect("precio"),
        );
        assert!(con < sin, "{con} !< {sin}");
        // La diferencia es exactamente el 90 % de lo que costaban esos 2.022
        // tokens: 0,1× de la tarifa de entrada.
        let (pin, _) = precio("claude-opus-5").expect("precio");
        let ahorro = f64::from(2_022u32) / 1000.0 * pin * 0.9;
        assert!((sin - con - ahorro).abs() < 1e-9, "{} vs {ahorro}", sin - con);

        // Y la ESCRITURA cuesta MÁS que un token normal: 1,25× en Anthropic.
        let escribiendo = Uso { entrada: 53, cache_lectura: 0, cache_escritura: 2_022, salida: 140 };
        assert!(
            cost_uso("claude-opus-5::high", escribiendo).expect("precio") > sin,
            "escribir en la caché sale igual o más barato que no usarla"
        );
    }

    #[test]
    fn sonnet_5_se_cobra_a_su_precio_y_no_a_la_subida_que_no_llego() {
        // 1.000 de entrada y 1.000 de salida a 2 $/10 $ por millón son 0,012 $.
        // Con la fila vieja —3 $/15 $, la subida anunciada para septiembre y
        // cancelada— salían 0,018 $: un 50 % de más en cada turno, y el tope de
        // gasto apagando el automático antes de tiempo.
        let c = cost("claude-sonnet-5::high", 1_000, 1_000).expect("precio");
        assert!((c - 0.012).abs() < 1e-12, "{c}");
    }

    #[test]
    fn la_cache_de_la_generacion_55_es_mas_barata_que_la_de_la_casa() {
        use crate::cloud::Uso;
        // Notas 1 y 2 de la tabla de Anthropic: 0,05× en Opus 5.5 y Sonnet 5.5,
        // 0,025× en Fable 5.1. Con el 0,1× de la casa, la lectura de caché —que
        // es la mayor parte de la entrada desde el segundo turno— se cobraba al
        // doble o al cuádruple.
        let lee = Uso { cache_lectura: 1_000_000, ..Uso::default() };
        let por_millon = |m: &str| cost_uso(m, lee).expect("precio");
        assert!((por_millon("claude-opus-5-5::medium") - 0.20).abs() < 1e-9);
        assert!((por_millon("claude-sonnet-5-5::high") - 0.10).abs() < 1e-9);
        assert!((por_millon("claude-fable-5-1::high") - 0.25).abs() < 1e-9);
        // Y Haiku 5.5 se queda en la regla de la casa: 0,01 $ sobre 0,10 $.
        assert!((por_millon("claude-haiku-5-5::medium") - 0.01).abs() < 1e-9);
    }

    #[test]
    fn sin_cache_cuesta_lo_mismo_que_siempre() {
        use crate::cloud::Uso;
        // La cuenta de dos números es la de cuatro con los dos de la caché a
        // cero: si esto cambiara, todas las cifras guardadas dejarían de ser
        // comparables con las nuevas.
        for m in ["claude-opus-5::high", "gpt-5.6-sol", "gemini-3.5-flash", "qwen3:4b"] {
            assert_eq!(
                cost(m, 1_000, 500),
                cost_uso(m, Uso { entrada: 1_000, salida: 500, ..Uso::default() }),
                "{m}"
            );
        }
    }

    #[test]
    fn ningun_modelo_de_pago_cobra_la_cache_a_precio_completo() {
        // Un modelo nuevo de una casa con descuento se cobraría al 1,0 sin que
        // nada lo dijera: la factura saldría por encima, y el tope que apaga el
        // automático saltaría antes de tiempo. NVIDIA es la excepción de verdad:
        // no publica precio por token —su endpoint se mide en créditos— y no
        // manda ningún campo de tokens cacheados.
        let sin_descuento: Vec<&str> = los_de_pago()
            .into_iter()
            .filter(|id| crate::cloud::provider_of(id) != crate::cloud::Provider::Nvidia)
            .filter(|id| multiplicadores(id).0 >= 1.0)
            .collect();
        assert!(sin_descuento.is_empty(), "cobran la caché entera: {sin_descuento:?}");
    }

    #[test]
    fn cada_casa_con_su_multiplicador_y_no_el_del_vecino() {
        // xAI son cuatro multiplicadores distintos y DeepSeek dos: con una
        // constante para todos, el descuento de uno se le aplica a otro.
        assert_eq!(multiplicadores("grok-4.5").0, 0.15);
        assert_eq!(multiplicadores("grok-4.3").0, 0.16);
        assert_eq!(multiplicadores("deepseek-v4-flash").0, 0.02);
        assert!((multiplicadores("deepseek-v4-pro").0 - 1.0 / 30.0).abs() < 1e-12);
        // Anthropic cobra la escritura de cinco minutos a 1,25×; OpenAI solo en
        // GPT-5.6 y posteriores, y Gemini no la cobra.
        assert_eq!(multiplicadores("claude-haiku-4-5"), (0.1, 1.25));
        assert_eq!(multiplicadores("gpt-5.6-terra"), (0.1, 1.25));
        assert_eq!(multiplicadores("gpt-5.5"), (0.1, 1.0));
        assert_eq!(multiplicadores("gemini-3.5-flash"), (0.1, 1.0));
        // Y lo que no se sabe se cobra como entrada normal: un techo.
        assert_eq!(multiplicadores("nvidia/nemotron-3-super-120b-a12b"), (1.0, 1.0));
    }

    #[test]
    fn el_sufijo_de_esfuerzo_no_cambia_el_precio() {
        // El esfuerzo cambia cuántos tokens se generan, no lo que cuesta cada
        // uno. Buscar con el sufijo puesto no encontraría nada y el turno
        // saldría gratis.
        let a = cost("claude-opus-5", 1000, 1000).unwrap();
        let b = cost("claude-opus-5::xhigh", 1000, 1000).unwrap();
        assert!((a - b).abs() < 1e-12);
        assert!((a - 0.030).abs() < 1e-9, "1K+1K de Opus 5 son 0.005+0.025");
    }

    #[test]
    fn lo_local_vale_cero_y_lo_que_no_se_sabe_no() {
        // Lo que va a Ollama lo cuenta la máquina del operador: cero es su
        // precio, no un hueco. Con `None`, el primer recuento del chat local
        // dejaba la pestaña en «no se sabe» y fuera del total.
        assert_eq!(cost("qwen3:4b", 1000, 1000), Some(0.0));
        // Un id fuera del catálogo también va a Ollama: si hay tokens, fue local.
        assert_eq!(cost("modelo-que-no-existe", 1000, 1000), Some(0.0));
        // El vacío sigue sin saberse: una tarea que murió antes de empezar.
        assert_eq!(cost("", 1000, 1000), None);
        // Un modelo de la nube del catálogo sin fila sigue sin valer cero: lo
        // vigila `todo_modelo_que_se_ofrece_tiene_precio`, y esto es su suelo.
        for id in los_de_pago() {
            assert_ne!(cost(id, 1000, 1000), Some(0.0), "{id} sale gratis");
        }
        // Los de NVIDIA van por id con barra y caen al respaldo.
        assert!(cost("nvidia/nemotron-3-super-120b-a12b", 1000, 0).is_some_and(|c| c > 0.0));
        // Pero un modelo de Ollama con barra NO es de NVIDIA: los nombres de
        // Ollama la llevan, y el respaldo se elegía solo por eso. Con el
        // recuento del chat local, un modelo gratis cobraba céntimos por turno.
        assert_eq!(cost("hf.co/bartowski/Qwen2.5-7B-Instruct-GGUF:Q4_K_M", 30_000, 1_000), Some(0.0));
        assert_eq!(cost("huihui_ai/qwen3-abliterated:4b", 30_000, 1_000), Some(0.0));
    }

    #[test]
    fn por_debajo_de_un_centimo_se_ven_cuatro_decimales() {
        // Con dos, una conversación entera con Flash se ve como 0,00 $ y el
        // contador parece roto.
        assert_eq!(fmt_usd(0.0), "$0.00");
        assert_eq!(fmt_usd(0.0007), "$0.0007");
        assert_eq!(fmt_usd(0.42), "$0.42");
        assert_eq!(fmt_usd(12.5), "$12.50");
    }
}

#[cfg(test)]
mod tests_cero {
    use super::*;

    #[test]
    fn el_cero_no_sale_con_signo_menos() {
        // «llevas $-0.00» es lo que se veía en la vista de Configuración. Un
        // contador a cero con signo negativo hace dudar de todas las demás
        // cifras de la pantalla, que es mucho daño para un carácter.
        assert_eq!(fmt_usd(0.0), "$0.00");
        // Y el caso que lo produce: la suma de una lista vacía de modelos SIN
        // precio puede dar cero negativo, que `{:.2}` imprime con el signo.
        let vacio: f64 = [].iter().sum();
        assert_eq!(fmt_usd(vacio), "$0.00");
        assert_eq!(fmt_usd(-0.0), "$0.00", "el cero negativo se imprime con signo");
    }
}
