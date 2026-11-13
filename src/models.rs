//! El catálogo de modelos LLM seleccionables.
//!
//! ANTES ERA UN DUPLICADO de `src/lib/models.js`, con un test que leía ese
//! fichero y comparaba entrada por entrada. El fichero se fue con la V1 y el
//! test con él (d86b606); este comentario siguió prometiéndolo. Hoy esto es LA
//! fuente: no hay otra copia con la que pueda derivar.
//!
//! Solo se guarda el nombre en español: el shell nativo no tiene todavía el
//! conmutador de idioma, y guardar una columna que nadie lee es cómo esa columna
//! acaba desactualizada sin que se note.

/// Un modelo seleccionable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelOption {
    /// El id que viaja al backend. El sufijo `::nivel` —cuando lo hay— codifica
    /// el esfuerzo de razonamiento y lo quita el resolvedor del servidor.
    pub id: &'static str,
    /// Glifo geométrico del sistema visual de Lucy: ◆ insignia, ◇ intermedio,
    /// ▸ rápido, ▫ legado, ◐ equilibrado, ◯ económico, ◎ vista previa,
    /// ⌬ código, ⌂ local, ✎ personalizado.
    pub icon: &'static str,
    /// El nombre que ve el operador.
    pub name: &'static str,
}

/// Un proveedor y sus modelos.
#[derive(Debug, Clone, Copy)]
pub struct ModelGroup {
    /// Clave estable del proveedor. Es por lo que se busca y lo que empareja con
    /// la credencial guardada — nunca por la etiqueta, que es texto de interfaz.
    pub provider: &'static str,
    /// Cabecera del grupo en el desplegable.
    pub label: &'static str,
    pub options: &'static [ModelOption],
}

const fn m(id: &'static str, icon: &'static str, name: &'static str) -> ModelOption {
    ModelOption { id, icon, name }
}

/// Los modelos de Anthropic.
///
/// Los sufijos `::nivel` son niveles de esfuerzo, no modelos distintos: el mismo
/// modelo con más o menos presupuesto de razonamiento. Aparecen como entradas
/// separadas porque la decisión de cuánto gastar se toma ANTES de escribir la
/// orden, no después de ver la factura.
///
/// ── LA GENERACIÓN 5.5, AÑADIDA EL 8 DE NOVIEMBRE DE 2026 ────────────────────
///
/// De la referencia de modelos de Anthropic consultada ese día: Fable 5.1, Opus
/// 5.5, Sonnet 5.5 y Haiku 5.5 son la generación actual, y Opus 5, Sonnet 5 y
/// Fable 5 pasaron a «legacy». Los niveles por defecto CAMBIARON: Opus 5.5 y
/// Haiku 5.5 van a `medium` sin decir nada, Sonnet 5.5 y Fable 5.1 a `high`. Por
/// eso «(predeterminado)» cae en un nivel distinto en cada uno.
///
/// Sonnet 4.5 está DEPRECADO desde el 30-sep-2026 y se retira el 30-nov-2026
/// (página de deprecaciones, mismo día). Se queda en el catálogo hasta entonces
/// porque funciona, con la fecha en el nombre: quitarlo ya haría que una
/// selección guardada cayera en Ollama —`cloud::provider_of` manda ahí todo id
/// desconocido— y contestara «model not found» sobre un modelo que existe.
const ANTHROPIC: &[ModelOption] = &[
    m("claude-opus-5-5::medium", "◆", "Claude Opus 5.5 — Medio (predeterminado)"),
    m("claude-opus-5-5::high", "◆", "Claude Opus 5.5 — Alto"),
    m("claude-opus-5-5::xhigh", "◆", "Claude Opus 5.5 — Extra Alto (coding/agéntico)"),
    m("claude-opus-5-5::max", "◆", "Claude Opus 5.5 — Max (problemas frontera)"),
    m("claude-sonnet-5-5::high", "◇", "Claude Sonnet 5.5 — Alto (predeterminado)"),
    m("claude-sonnet-5-5::medium", "◇", "Claude Sonnet 5.5 — Medio (agéntico y ahorro)"),
    m("claude-sonnet-5-5::low", "◇", "Claude Sonnet 5.5 — Bajo (sensible a latencia)"),
    m("claude-haiku-5-5::medium", "▸", "Claude Haiku 5.5 — Medio (predeterminado)"),
    m("claude-haiku-5-5::low", "▸", "Claude Haiku 5.5 — Bajo (el más rápido)"),
    m("claude-fable-5-1::high", "◆", "Claude Fable 5.1 — Alto (2,5× el costo de Opus 5.5)"),
    m("claude-fable-5-1::xhigh", "◆", "Claude Fable 5.1 — Extra Alto (2,5× el costo de Opus 5.5)"),
    m("claude-opus-5::xhigh", "◆", "Claude Opus 5 — Extra Alto (coding/agéntico)"),
    m("claude-opus-5::high", "◆", "Claude Opus 5 — Alto (predeterminado)"),
    m("claude-opus-5::medium", "◆", "Claude Opus 5 — Medio (sensible al costo)"),
    m("claude-opus-5::max", "◆", "Claude Opus 5 — Max (problemas frontera)"),
    m("claude-sonnet-5::high", "◇", "Claude Sonnet 5 — Alto (predeterminado)"),
    m("claude-sonnet-5::xhigh", "◇", "Claude Sonnet 5 — Extra Alto (tareas más duras)"),
    m("claude-sonnet-5::medium", "◇", "Claude Sonnet 5 — Medio (ahorro de costo)"),
    m("claude-sonnet-5::low", "◇", "Claude Sonnet 5 — Bajo (sensible a latencia)"),
    m("claude-fable-5::xhigh", "◆", "Claude Fable 5 — Extra Alto (2× el costo de Opus 5)"),
    m("claude-fable-5::high", "◆", "Claude Fable 5 — Alto (2× el costo de Opus 5)"),
    m("claude-opus-4-8::high", "◇", "Claude Opus 4.8 — Alto (generación anterior)"),
    m("claude-opus-4-8::xhigh", "◇", "Claude Opus 4.8 — Extra Alto (generación anterior)"),
    m("claude-sonnet-4-6::medium", "◇", "Claude Sonnet 4.6 — Medio (generación anterior)"),
    m("claude-sonnet-4-6::high", "◇", "Claude Sonnet 4.6 — Alto (generación anterior)"),
    m("claude-haiku-4-5", "▸", "Claude Haiku 4.5 — Rápido y Eficiente"),
    m("claude-opus-4-7::high", "▫", "Claude Opus 4.7 — Legado"),
    m("claude-sonnet-4-5", "▫", "Claude Sonnet 4.5 — Se retira el 30-nov-2026 (pasa a Sonnet 5.5)"),
];

const GEMINI: &[ModelOption] = &[
    m("gemini-3.6-flash", "◐", "Gemini 3.6 Flash — Agéntico y multimodal (más reciente)"),
    m("gemini-3.5-flash", "◐", "Gemini 3.5 Flash — Rendimiento de frontera sostenido"),
    m("gemini-3.1-pro-preview::high", "◆", "Gemini 3.1 Pro — Esfuerzo Alto (razonamiento profundo)"),
    m("gemini-3.1-pro-preview::medium", "◆", "Gemini 3.1 Pro — Esfuerzo Medio (balanceado)"),
    m("gemini-3.5-flash-lite", "◯", "Gemini 3.5 Flash-Lite — Alto rendimiento"),
    m("gemini-3.1-flash-lite", "◯", "Gemini 3.1 Flash-Lite — El más barato"),
    m("gemini-3.1-flash-lite-preview", "◎", "Gemini 3.1 Flash-Lite Vista Previa"),
];

const OPENAI: &[ModelOption] = &[
    m("gpt-5.6-sol", "◆", "GPT-5.6 Sol — Frontera (trabajo profesional complejo)"),
    m("gpt-5.6-terra", "◇", "GPT-5.6 Terra — Equilibrio inteligencia/costo"),
    m("gpt-5.6-luna", "◯", "GPT-5.6 Luna — Cargas sensibles al costo"),
    m("gpt-5.5", "▫", "GPT-5.5 — Legado"),
    m("gpt-5.4-mini", "▫", "GPT-5.4 Mini — Legado"),
    m("gpt-5.4-nano", "▫", "GPT-5.4 Nano — Legado"),
    m("gpt-5.3-codex", "▫", "GPT-5.3 Codex — Legado"),
    m("gpt-4o", "▫", "GPT-4o — Legado"),
    m("gpt-4o-mini", "▫", "GPT-4o Mini — Legado"),
];

const XAI: &[ModelOption] = &[
    m("grok-4.5", "◆", "Grok 4.5 — Razonamiento insignia"),
    m("grok-4.3", "◇", "Grok 4.3 — 1M de contexto, menor costo"),
];

const DEEPSEEK: &[ModelOption] = &[
    m("deepseek-v4-flash", "◇", "DeepSeek V4 Flash — La nube más barata"),
    m("deepseek-v4-pro", "◆", "DeepSeek V4 Pro — Razonamiento más fuerte"),
];

/// Los modelos alojados por NVIDIA.
///
/// ── SIETE SE QUITARON EL 27 DE SEPTIEMBRE DE 2026 ───────────────────────────
///
/// Estaban ofrecidos y ya no responden: `build.nvidia.com` los marcaba
/// `isDeprecated` con la fecha pasada —los dos Llama 70B el 25/08/2026, Mistral
/// 7B el 17/04/2026, Phi-3.5 Mini el 15/04/2026, Nemotron 4 340B el
/// 02/04/2025— y a Llama 3.1 405B y Mistral Large 2 ya no les queda ni página.
/// Un modelo retirado en el selector no falla al elegirlo: falla con un 404 en
/// mitad de la primera orden.
///
/// Con Nemotron 4 340B se va además el único modelo del catálogo cuya ventana
/// —4.096 tokens— no daba ni para el prompt de sistema. Ver la prueba
/// `ningun_modelo_del_catalogo_se_queda_sin_sitio_para_el_sistema`.
///
/// Los seis nuevos se comprobaron ese mismo día, uno a uno, leyendo el HTML de
/// su ficha: `isDeprecated: false` y la ventana del bloque «Specifications».
const NVIDIA: &[ModelOption] = &[
    m("nvidia/nemotron-3-ultra-550b-a55b", "◆", "Nemotron 3 Ultra 550B — NVIDIA Máximo"),
    m("nvidia/nemotron-3-super-120b-a12b", "◆", "Nemotron 3 Super 120B — NVIDIA Flagship"),
    m("nvidia/nemotron-3.5-lightning-30b-a3b", "▸", "Nemotron 3.5 Lightning 30B — Rápido y Ligero"),
    m("moonshotai/kimi-k3", "◇", "Kimi K3 — 1M de contexto en NVIDIA"),
    m("z-ai/glm-5-3", "◇", "GLM 5.3 — 1M de contexto en NVIDIA"),
    m("deepseek-ai/deepseek-v4.1-flash", "◐", "DeepSeek V4.1 Flash — 1M de contexto en NVIDIA"),
    m("poolside/laguna-xs-2.1", "⌬", "Laguna XS 2.1 — Código y Razonamiento"),
    m("openai/gpt-oss-20b", "◯", "GPT-OSS 20B — Abierto y ligero"),
    m("google/gemma-4-31b-it", "◇", "Gemma 4 31B (NIM) — Google vía NVIDIA"),
    m("nvidia-custom", "✎", "Modelo NVIDIA Personalizado — escribe owner/model"),
];

/// Ollama es el único grupo cuyo contenido REAL se descubre en ejecución
/// (`chat::list_models`). Lo que hay aquí es el respaldo manual, igual que en el
/// JS: sirve cuando Ollama no responde y no hay nada que listar.
const OLLAMA: &[ModelOption] = &[m(
    "local-custom",
    "⌂",
    "Modelo Local Personalizado — ollama pull <model>",
)];

/// El catálogo, en el mismo orden en que se muestra.
pub const GROUPS: &[ModelGroup] = &[
    ModelGroup { provider: "anthropic", label: "Anthropic Claude", options: ANTHROPIC },
    ModelGroup { provider: "gemini", label: "Google Gemini", options: GEMINI },
    ModelGroup { provider: "openai", label: "OpenAI", options: OPENAI },
    ModelGroup { provider: "xai", label: "xAI Grok", options: XAI },
    ModelGroup { provider: "deepseek", label: "DeepSeek", options: DEEPSEEK },
    ModelGroup { provider: "nvidia", label: "NVIDIA NIM", options: NVIDIA },
    ModelGroup { provider: "ollama", label: "Local (Ollama)", options: OLLAMA },
];

/// La ventana de contexto de cada modelo del catálogo, en tokens de entrada.
///
/// ── POR QUÉ HACE FALTA ──────────────────────────────────────────────────────
///
/// El tope de historia era el mismo para todos —40.000 caracteres— y el prompt
/// de sistema completo mide 8.610 con solo el equipo (medido; las memorias y
/// los skills lo alargan). Con material denso —1,5 caracteres por token, lo
/// medido en `netstat`— son unos 32.400 tokens antes de contestar: lo que le
/// cabe entero al Mistral 7B de NVIDIA (32.768) y ocho veces lo de Nemotron 4
/// 340B (4.096). Esas peticiones volvían con un 400. Con la ventana,
/// `turns::Medidas` ajusta la historia y el último turno a cada modelo.
///
/// ── DE DÓNDE SALE CADA CIFRA ────────────────────────────────────────────────
///
/// De la documentación de cada proveedor, consultada el 21 de septiembre de
/// 2026, salvo donde se dice otra cosa. Donde no se encontró, el modelo NO está
/// en la tabla y cuenta como `turns::VENTANA_DESCONOCIDA`, que es pequeña a
/// propósito: quedarse corto recorta historia, pasarse da un error.
///
/// La precisión solo importa por abajo. Manda el tope de bolsillo para
/// cualquier ventana de más de unos 45.000 tokens, así que entre 128K y un
/// millón la cifra exacta no cambia nada de lo que se manda.
const VENTANAS: &[(&str, u32)] = &[
    // Anthropic — la referencia de modelos de la API. Sonnet 4.5 son 200K de
    // fábrica; el millón solo se abre con una cabecera beta que Lucy no manda.
    // La generación 5.5, de la misma referencia el 8 de noviembre de 2026.
    ("claude-fable-5-1", 1_000_000),
    ("claude-opus-5-5", 1_000_000),
    ("claude-sonnet-5-5", 1_000_000),
    ("claude-haiku-5-5", 1_000_000),
    ("claude-opus-5", 1_000_000),
    ("claude-sonnet-5", 1_000_000),
    ("claude-fable-5", 1_000_000),
    ("claude-opus-4-8", 1_000_000),
    ("claude-sonnet-4-6", 1_000_000),
    ("claude-haiku-4-5", 200_000),
    ("claude-opus-4-7", 1_000_000),
    ("claude-sonnet-4-5", 200_000),
    // Google — las fichas de modelo de Gemini.
    ("gemini-3.6-flash", 1_048_576),
    ("gemini-3.5-flash", 1_048_576),
    ("gemini-3.1-pro-preview", 1_048_576),
    ("gemini-3.5-flash-lite", 1_048_576),
    ("gemini-3.1-flash-lite", 1_048_576),
    ("gemini-3.1-flash-lite-preview", 1_048_576),
    // OpenAI — las páginas de modelo de la API. Las de GPT-4o no se volvieron a
    // consultar: son los 128K que publica desde su lanzamiento.
    //
    // GPT-5.5 INSTANT SE QUITÓ DEL CATÁLOGO el 27 de septiembre de 2026: no
    // existe en la API. La lista de modelos no lo trae y su página da 404. Lo que
    // sí existe es `chat-latest`, «Latest Instant model used in ChatGPT», que es
    // un alias móvil y ya no apunta a Instant, así que tampoco sirve para fijar
    // un modelo. No era una ventana desconocida: era un id que devolvía 404 en
    // mitad de la primera orden.
    ("gpt-5.6-sol", 1_050_000),
    ("gpt-5.6-terra", 1_050_000),
    ("gpt-5.6-luna", 1_050_000),
    ("gpt-5.5", 1_050_000),
    ("gpt-5.4-mini", 400_000),
    ("gpt-5.4-nano", 400_000),
    ("gpt-5.3-codex", 400_000),
    ("gpt-4o", 128_000),
    ("gpt-4o-mini", 128_000),
    // xAI.
    ("grok-4.5", 500_000),
    ("grok-4.3", 1_000_000),
    // DeepSeek — el anuncio de la V4 en su documentación.
    ("deepseek-v4-flash", 1_000_000),
    ("deepseek-v4-pro", 1_000_000),
    // NVIDIA NIM. NVIDIA no publica lo que aguanta su alojamiento —ni la
    // referencia de la API ni la documentación de NIM dan un `max_model_len` del
    // servidor—, así que estas cifras salen del bloque «Specifications» de la
    // ficha de cada modelo en build.nvidia.com, leído del HTML el 27 de
    // septiembre de 2026 junto con su bandera de deprecación. Si un alojamiento
    // aguanta menos que su ficha, lo recoge `cloud::es_desbordamiento`.
    ("nvidia/nemotron-3-ultra-550b-a55b", 1_048_576),
    ("nvidia/nemotron-3-super-120b-a12b", 1_048_576),
    ("nvidia/nemotron-3.5-lightning-30b-a3b", 1_048_576),
    ("moonshotai/kimi-k3", 1_048_576),
    ("z-ai/glm-5-3", 1_048_576),
    ("deepseek-ai/deepseek-v4.1-flash", 1_048_576),
    ("poolside/laguna-xs-2.1", 262_144),
    ("openai/gpt-oss-20b", 131_072),
    ("google/gemma-4-31b-it", 262_144),
];

/// Lo más que puede escribir cada modelo de Anthropic en una respuesta, en tokens.
///
/// ── POR QUÉ HACE FALTA, Y POR QUÉ NO VALÍAN LOS 4.096 DE ANTES ──────────────
///
/// La petición pedía `max_tokens: 4096` fijo, y era el ÚNICO tope de salida de
/// todo el código: a Gemini y a los compatibles con OpenAI no se les manda
/// ninguno. O sea que el modelo más capaz del catálogo era el único con techo.
///
/// Y en la generación 5 el techo era todavía más bajo de lo que parecía. El
/// pensamiento adaptativo va ENCENDIDO DE SERIE en Opus 5, Sonnet 5 y Fable 5
/// —y no se puede apagar en Opus 5.5 ni en Fable 5.1—, y la referencia lo dice
/// con estas palabras: «thinking tokens count toward max_tokens, so a long
/// thinking pass can consume the budget before the text response completes».
/// Con 4.096, un Opus 5 en `high` podía gastárselo pensando y devolver un
/// `max_tokens` sin una línea de respuesta.
///
/// ── DE DÓNDE SALE CADA CIFRA ────────────────────────────────────────────────
///
/// De la ficha de cada modelo en la referencia de Anthropic, consultada el 8 de
/// noviembre de 2026: «Max output» del Messages API síncrono. Sonnet 4.5 no está:
/// su ficha ya no se publica —está deprecado— y sin cifra se usa
/// [`SALIDA_DESCONOCIDA`], que es pequeña a propósito: quedarse corto recorta una
/// respuesta, pasarse es un 400 en cada petición.
///
/// NO ENTRA EN LA VENTANA. La API rechaza `prompt + max_tokens` por encima de la
/// ventana, y aquí no hay riesgo: lo que Lucy manda lo limita el tope de
/// bolsillo de `turns` —unos 45.000 tokens—, y la ventana más pequeña de esta
/// tabla son 200.000 con 64.000 de salida.
const SALIDAS: &[(&str, u32)] = &[
    ("claude-fable-5-1", 128_000),
    ("claude-opus-5-5", 128_000),
    ("claude-sonnet-5-5", 128_000),
    ("claude-haiku-5-5", 128_000),
    ("claude-opus-5", 128_000),
    ("claude-sonnet-5", 128_000),
    ("claude-fable-5", 128_000),
    ("claude-opus-4-8", 128_000),
    ("claude-opus-4-7", 128_000),
    ("claude-sonnet-4-6", 128_000),
    ("claude-haiku-4-5", 64_000),
];

/// El techo de salida de un modelo de Anthropic sin cifra publicada.
pub const SALIDA_DESCONOCIDA: u32 = 16_384;

/// Lo que se pide como `max_tokens` a Anthropic para `id`. El sufijo `::nivel`
/// no cambia nada: es el mismo modelo pensando más o menos.
pub fn techo_de_salida(id: &str) -> u32 {
    let base = id.split_once("::").map_or(id, |(b, _)| b);
    SALIDAS.iter().find(|(m, _)| *m == base).map_or(SALIDA_DESCONOCIDA, |(_, s)| *s)
}

/// La ventana de un modelo del catálogo, en tokens. `None` = no se sabe.
///
/// El sufijo `::nivel` no cambia la ventana: es el mismo modelo pensando más o
/// menos.
pub fn ventana(id: &str) -> Option<u32> {
    let base = id.split_once("::").map_or(id, |(b, _)| b);
    VENTANAS.iter().find(|(m, _)| *m == base).map(|(_, v)| *v)
}

/// Busca un modelo por su id.
/// De qué proveedor es este modelo, con el mismo nombre que usan `keys::has`
/// y el caché de claves del shell: `"anthropic"`, `"gemini"`, `"ollama"`…
///
/// `None` cuando el id no está en el catálogo, que es el caso de los modelos
/// de Ollama: se DESCUBREN preguntando a la máquina, así que no hay lista que
/// consultar. Quien pregunte por una clave tiene que leer ese `None` como «no
/// hace falta ninguna», no como «falta».
pub fn proveedor_de(id: &str) -> Option<&'static str> {
    // SE COMPARA LA BASE, SIN EL ::ESFUERZO. Los ids del catalogo lo llevan
    // —`claude-opus-5-5::medium`— y `chat_model` guarda el id entero, asi que
    // una comparacion exacta funcionaria hoy. Pero el modo de fallar seria
    // MUDO: un id sin sufijo devolveria `None`, que quien pregunta por la
    // clave lee como «es local, no hace falta», y el aviso no saldria nunca.
    let base = |s: &str| s.split_once("::").map_or(s, |(b, _)| b).to_string();
    let b = base(id);
    GROUPS
        .iter()
        .find(|g| g.options.iter().any(|o| base(o.id) == b))
        .map(|g| g.provider)
}

pub fn find(id: &str) -> Option<&'static ModelOption> {
    GROUPS
        .iter()
        .flat_map(|g| g.options.iter())
        .find(|o| o.id == id)
}

/// Nombre legible de un modelo. Un id desconocido se devuelve tal cual: un chat
/// guardado con un modelo ya retirado debe seguir diciendo con qué se escribió.
pub fn describe(id: &str) -> &str {
    find(id).map_or(id, |o| o.name)
}

/// Glifo de un modelo, con un círculo neutro como respaldo.
pub fn icon(id: &str) -> &'static str {
    find(id).map_or("◉", |o| o.icon)
}

/// Filtra el catálogo por texto, como el buscador del desplegable.
///
/// Busca en el nombre, en el id Y en el proveedor — el último importa: escribir
/// "anthropic" enseña los de Anthropic aunque ninguno lleve esa palabra en el
/// nombre. Los grupos que se quedan sin resultados desaparecen en vez de
/// aparecer vacíos.
pub fn filter(query: &str) -> Vec<(&'static ModelGroup, Vec<&'static ModelOption>)> {
    let q = query.trim().to_lowercase();
    GROUPS
        .iter()
        .filter_map(|g| {
            let hits: Vec<&ModelOption> = g
                .options
                .iter()
                .filter(|o| {
                    q.is_empty()
                        || o.name.to_lowercase().contains(&q)
                        || o.id.to_lowercase().contains(&q)
                        || g.provider.contains(&q)
                })
                .collect();
            (!hits.is_empty()).then_some((g, hits))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_modelo_de_ollama_no_tiene_proveedor_en_el_catalogo() {
        // LA DIFERENCIA ENTRE «NO HACE FALTA CLAVE» Y «FALTA LA CLAVE», que es
        // de lo que vive el aviso de la píldora del shell. Los modelos de Ollama
        // se descubren preguntando a la máquina, así que no hay ninguno en
        // `GROUPS` con ese id: `None` tiene que leerse como local.
        assert_eq!(proveedor_de("claude-opus-5-5"), Some("anthropic"));
        assert_eq!(proveedor_de("gemini-3.5-flash"), Some("gemini"));
        // Un nombre de los que devuelve `ollama list`, con su etiqueta.
        assert_eq!(proveedor_de("llama3.1:8b-instruct-q5_K_M"), None);
        assert_eq!(proveedor_de(""), None);
        // Y todo lo que SÍ está en el catálogo tiene el suyo: sin esto, un
        // grupo nuevo entraría sin proveedor y sus modelos no avisarían nunca.
        for (g, opts) in filter("") {
            for o in opts {
                assert_eq!(
                    proveedor_de(o.id),
                    Some(g.provider),
                    "{} no encuentra su proveedor",
                    o.id
                );
            }
        }
    }

    #[test]
    fn todo_claude_del_catalogo_tiene_su_techo_de_salida() {
        // Sin fila, `techo_de_salida` cae a SALIDA_DESCONOCIDA: no rompe nada,
        // pero un modelo nuevo de 128.000 se quedaría escribiendo a 16.000 sin
        // que nadie lo viera. Sonnet 4.5 es la excepción dicha en `SALIDAS`: su
        // ficha ya no se publica.
        let sin: Vec<&str> = ANTHROPIC
            .iter()
            .map(|o| o.id.split_once("::").map_or(o.id, |(b, _)| b))
            .filter(|b| *b != "claude-sonnet-4-5")
            .filter(|b| !SALIDAS.iter().any(|(m, _)| m == b))
            .collect();
        assert!(sin.is_empty(), "sin techo de salida: {sin:?}");
    }

    #[test]
    fn el_buscador_mira_nombre_id_y_proveedor() {
        // Por nombre.
        let r = filter("opus 5");
        assert_eq!(r.len(), 1, "solo Anthropic tiene Opus");
        let ids: Vec<&str> = r[0].1.iter().map(|o| o.id).collect();
        for lvl in ["xhigh", "high", "medium", "max"] {
            assert!(
                ids.contains(&&*format!("claude-opus-5::{lvl}")),
                "falta el nivel {lvl}"
            );
        }
        // Y salen DOCE, no cuatro: la búsqueda es por subcadena, así que «opus
        // 5» casa también con Opus 5.5 (cuatro niveles), con las dos de Fable 5
        // —«2× el costo de Opus 5»— y con las dos de Fable 5.1 —«2,5× el costo
        // de Opus 5.5»—. No es un fallo: es justo lo que quiere quien busca
        // «opus 5» para decidir cuánto gastar, y la generación nueva sale con él.
        for lvl in ["medium", "high", "xhigh", "max"] {
            assert!(
                ids.contains(&&*format!("claude-opus-5-5::{lvl}")),
                "falta Opus 5.5 en {lvl}"
            );
        }
        assert_eq!(ids.len(), 12);

        // Por id, que es lo que se escribe cuando uno sabe lo que busca.
        assert!(filter("gpt-5.6-sol")
            .iter()
            .any(|(_, o)| o.iter().any(|m| m.id == "gpt-5.6-sol")));

        // Y por proveedor, aunque la palabra no salga en ningún nombre: ningún
        // modelo de Anthropic se llama "anthropic".
        let a = filter("anthropic");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].1.len(), ANTHROPIC.len(), "el grupo entero");

        // Sin texto, el catálogo completo.
        assert_eq!(filter("").len(), GROUPS.len());
        // Y los grupos vacíos no se enseñan.
        assert!(filter("no-existe-este-modelo").is_empty());
    }

    #[test]
    fn todo_el_catalogo_tiene_su_ventana_y_la_tabla_no_tiene_fantasmas() {
        // Un modelo que se añade al catálogo sin su ventana cuenta como
        // desconocido y se le da una historia pequeña sin que nadie lo decida;
        // una fila de la tabla que no está en el catálogo es una cifra que ya
        // nadie revisa. Las dos cosas fallan aquí, con el nombre.
        const SIN_FICHA: &[&str] = &["nvidia-custom", "local-custom"];
        for g in GROUPS {
            for o in g.options {
                let base = o.id.split_once("::").map_or(o.id, |(b, _)| b);
                if SIN_FICHA.contains(&base) {
                    assert!(ventana(base).is_none(), "{base} tiene ventana y figura como sin ficha");
                    continue;
                }
                assert!(ventana(o.id).is_some(), "{} no tiene ventana en la tabla", o.id);
            }
        }
        for (m, _) in VENTANAS {
            assert!(
                GROUPS.iter().flat_map(|g| g.options).any(|o| o.id.split_once("::").map_or(o.id, |(b, _)| b) == *m),
                "{m} esta en la tabla de ventanas y no en el catalogo"
            );
        }
    }

    #[test]
    fn los_modelos_retirados_no_vuelven_por_la_puerta_de_atras() {
        // Siete de NVIDIA que su propia ficha marcaba deprecados con la fecha ya
        // pasada, y un id de OpenAI que devuelve 404. Un id retirado no falla al
        // ofrecerlo: falla en mitad de la primera orden, cuando el operador ya
        // escribió lo que queria. Si alguien los recupera de un diff viejo o de
        // una captura, esto lo dice antes de que llegue a una pantalla.
        const RETIRADOS: &[&str] = &[
            "meta/llama-3.1-70b-instruct",
            "meta/llama-3.3-70b-instruct",
            "meta/llama-3.1-405b-instruct",
            "nvidia/nemotron-4-340b-instruct",
            "mistralai/mistral-large-2-instruct",
            "mistralai/mistral-7b-instruct-v0.3",
            "microsoft/phi-3.5-mini-instruct",
            "gpt-5.5-instant",
        ];
        for id in RETIRADOS {
            assert!(find(id).is_none(), "{id} volvio al catalogo, y ya no responde");
            assert!(ventana(id).is_none(), "{id} sigue en la tabla de ventanas");
        }
        // Y el que los sustituye si esta: sin esto, la prueba pasaria con el
        // grupo de NVIDIA vacio.
        assert!(find("nvidia/nemotron-3-ultra-550b-a55b").is_some());
        assert!(find("openai/gpt-oss-20b").is_some());
    }

    #[test]
    fn las_ventanas_que_importan_son_las_de_la_ficha() {
        // Las pequeñas son las que cambian lo que se manda: con el tope fijo de
        // 40.000 caracteres, un modelo de 128K va sobrado y uno de 200K también,
        // pero por debajo de unos 45.000 tokens el presupuesto lo manda la
        // ventana. Éstas son las más pequeñas que quedan en el catálogo.
        assert_eq!(ventana("openai/gpt-oss-20b"), Some(131_072));
        assert_eq!(ventana("gpt-4o-mini"), Some(128_000));
        assert_eq!(ventana("claude-haiku-4-5"), Some(200_000));
        // Y la de NVIDIA sale de su propio bloque «Specifications», no de un
        // millón redondo.
        assert_eq!(ventana("nvidia/nemotron-3-super-120b-a12b"), Some(1_048_576));
        // Y el nivel de esfuerzo no la cambia.
        assert_eq!(ventana("claude-opus-5::xhigh"), ventana("claude-opus-5"));
        assert_eq!(ventana("un-modelo-que-no-existe"), None);
    }

    #[test]
    fn un_id_desconocido_se_devuelve_tal_cual() {
        // Un chat guardado con un modelo ya retirado tiene que seguir diciendo
        // con qué se escribió, no "(desconocido)".
        assert_eq!(describe("modelo-retirado-hace-un-año"), "modelo-retirado-hace-un-año");
        assert_eq!(icon("modelo-retirado-hace-un-año"), "◉");
        assert_eq!(describe("claude-opus-5::high"), "Claude Opus 5 — Alto (predeterminado)");
    }
}
