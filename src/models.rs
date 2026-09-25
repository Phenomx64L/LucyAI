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
const ANTHROPIC: &[ModelOption] = &[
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
    m("claude-sonnet-4-5", "▫", "Claude Sonnet 4.5 — Legado"),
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
    m("gpt-5.5-instant", "▫", "GPT-5.5 Instant — Legado"),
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

const NVIDIA: &[ModelOption] = &[
    m("meta/llama-3.1-70b-instruct", "◇", "Llama 3.1 70B — Potencia Equilibrada"),
    m("meta/llama-3.3-70b-instruct", "◇", "Llama 3.3 70B — Llama más Reciente"),
    m("meta/llama-3.1-405b-instruct", "◆", "Llama 3.1 405B — Máxima Inteligencia"),
    m("nvidia/nemotron-3-super-120b-a12b", "◆", "Nemotron 3 Super 120B — NVIDIA Flagship"),
    m("nvidia/nemotron-4-340b-instruct", "◆", "Nemotron 4 340B — NVIDIA Máximo"),
    m("mistralai/mistral-large-2-instruct", "◇", "Mistral Large 2 — Código y Razonamiento"),
    m("mistralai/mistral-7b-instruct-v0.3", "◯", "Mistral 7B — Rápido y Ligero"),
    m("google/gemma-4-31b-it", "◇", "Gemma 4 31B (NIM) — Google vía NVIDIA"),
    m("microsoft/phi-3.5-mini-instruct", "◯", "Phi-3.5 Mini — Rápido y Eficiente"),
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
    // GPT-5.5 INSTANT NO EXISTE EN LA API, y no es que le falte la ventana: el
    // 25 de septiembre de 2026, la lista de modelos de la API no lo trae, y su
    // página da 404. Lo que sí trae es `chat-latest`, «Latest Instant model used
    // in ChatGPT», que es un alias móvil y hoy ya no apunta a Instant. Así que
    // `gpt-5.5-instant` no es una ventana desconocida: es un id que devuelve 404
    // cuando el operador lo elige. Queda fuera de la tabla y en el catálogo,
    // porque quitar un modelo del catálogo es una decisión del operador.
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
    // NVIDIA NIM. Las dos que importan de verdad son las pequeñas: Nemotron 4
    // 340B, entrenado a 4.096 según su ficha, y Mistral 7B v0.3, cuyo
    // `max_position_embeddings` es 32.768 en su `config.json`. Las de Llama,
    // Mistral Large y Phi son las 128K de la ficha del modelo.
    //
    // NVIDIA NO PUBLICA lo que aguanta su alojamiento: ni la referencia de la
    // API ni la documentación de NIM dan un `max_model_len` del servidor. Lo
    // único propio del alojamiento es el bloque «Specifications» de
    // build.nvidia.com, que solo existe en cuatro de los nueve y repite la
    // ventana de la ficha. De ahí salen los 131.072 de los dos Llama 70B, el
    // 1.048.576 de Nemotron 3 Super y los 262.144 de Gemma 4. Si un alojamiento
    // aguanta menos, lo recoge `cloud::es_desbordamiento`.
    //
    // Y SIETE DE LOS NUEVE ESTÁN DEPRECADOS O YA NO TIENEN PÁGINA. Comprobado
    // en build.nvidia.com el 25 de septiembre de 2026, leyendo el HTML:
    //
    //   llama-3.1-70b-instruct     isDeprecated, «deprecated on 08/25/2026»
    //   llama-3.3-70b-instruct     isDeprecated, «deprecated on 08/25/2026»
    //   mistral-7b-instruct-v0.3   isDeprecated, «deprecated on 04/17/2026»
    //   phi-3.5-mini-instruct      «deprecated on 04/15/2026»
    //   nemotron-4-340b-instruct   «deprecated on 04/02/2025»
    //   llama-3.1-405b-instruct    su página ya no existe
    //   mistral-large-2-instruct   su página ya no existe
    //   nemotron-3-super-120b      activa
    //   gemma-4-31b-it             activa
    //
    // Las fechas ya pasaron todas, así que esos ids probablemente contestan 404
    // en `integrate.api.nvidia.com` — con una clave se confirmaría en un
    // segundo, y sin ella no. Se quedan porque el catálogo es del operador; las
    // ventanas siguen siendo las correctas para el día en que se retiren.
    ("meta/llama-3.1-70b-instruct", 131_072),
    ("meta/llama-3.3-70b-instruct", 131_072),
    ("meta/llama-3.1-405b-instruct", 131_072),
    ("nvidia/nemotron-3-super-120b-a12b", 1_048_576),
    ("nvidia/nemotron-4-340b-instruct", 4_096),
    ("mistralai/mistral-large-2-instruct", 131_072),
    ("mistralai/mistral-7b-instruct-v0.3", 32_768),
    ("google/gemma-4-31b-it", 262_144),
    ("microsoft/phi-3.5-mini-instruct", 131_072),
];

/// La ventana de un modelo del catálogo, en tokens. `None` = no se sabe.
///
/// El sufijo `::nivel` no cambia la ventana: es el mismo modelo pensando más o
/// menos.
pub fn ventana(id: &str) -> Option<u32> {
    let base = id.split_once("::").map_or(id, |(b, _)| b);
    VENTANAS.iter().find(|(m, _)| *m == base).map(|(_, v)| *v)
}

/// Busca un modelo por su id.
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
        // Y salen SEIS, no cuatro: las dos entradas de Fable 5 dicen "2× el
        // costo de Opus 5" y la búsqueda es por subcadena. No es un fallo — es
        // justo lo que quiere quien busca "opus 5" para decidir cuánto gastar.
        assert_eq!(ids.len(), 6);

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
        const SIN_FICHA: &[&str] = &["gpt-5.5-instant", "nvidia-custom", "local-custom"];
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
    fn las_ventanas_que_importan_son_las_de_la_ficha() {
        // Solo las pequeñas cambian lo que se manda. Estas dos son las que
        // fallaban con el tope fijo: Nemotron 4 340B entrenado a 4.096, y el
        // `max_position_embeddings` de Mistral 7B v0.3.
        assert_eq!(ventana("nvidia/nemotron-4-340b-instruct"), Some(4_096));
        assert_eq!(ventana("mistralai/mistral-7b-instruct-v0.3"), Some(32_768));
        assert_eq!(ventana("claude-haiku-4-5"), Some(200_000));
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
