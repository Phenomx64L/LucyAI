//! Memoria del agente: notas, principios, consolidacion y sugerencias.
//!
//! ── POR QUE ESTA AQUI Y NO EN `main.rs` ──────────────────────────────────────
//!
//! `main.rs` llego a 24.912 lineas con un solo `impl App` de 14.240. El nucleo
//! esta repartido en 55 ficheros y el mayor son 1.609, asi que no es el estilo de
//! la casa: es deuda del shell. Y no es estetica — a ese tamaño una busqueda
//! devuelve el mismo fragmento en tres sitios y una edicion no sabe a cual iba.
//!
//! ESTE MODULO ES UN CORTE Y PEGA. Los metodos se movieron ENTEROS, con sus
//! comentarios y sin tocar una linea de logica; la suite verifica que nada
//! cambio. Lo que lo hace posible sin abrir visibilidades es que `App` se declara
//! en la raiz del crate: en Rust un campo privado se ve desde el modulo que lo
//! declara Y DESDE SUS DESCENDIENTES.

use super::*;

/// Lo que le pasa a un hecho del núcleo, dicho por su consecuencia.
///
/// ── EL ENVOLTORIO ESTABA PUESTO Y NO ENVOLVÍA NADA ─────────────────────────
///
/// Aquí había un `i18n::tr(decay_label(...))` con un comentario encima que daba el
/// arreglo por hecho: «se pintaba crudo — tres palabras en inglés en una pantalla
/// en español, portugués o alemán». El envoltorio sí se puso. Lo que nadie miró es
/// que en esta tabla **la columna española es la clave**, y las tres filas la
/// tenían en inglés: `f!("fresh", "fresh", "fresca", "fraîche", "frisch")`. O sea
/// que portugués, francés y alemán quedaron traducidos y español e inglés —los dos
/// idiomas en los que se desarrolla y se prueba esto— seguían enseñando «fresh».
/// Un envoltorio que no envuelve es peor que ninguno: parece resuelto.
///
/// ── Y YA NO SON UNA METÁFORA ───────────────────────────────────────────────
///
/// «Fresca», «rancia» y «a envejecer» describen la MEDIDA. Lo que el operador
/// necesita saber es la CONSECUENCIA, y resulta que es exacta y comprobable:
/// `decay_label` parte en `DECAY_INJECT_THRESHOLD`, que es el mismo umbral con el
/// que `render_core_block` descarta la entrada (lucy-core/src/memory.rs:116). Por
/// debajo de él el hecho no viaja en el prompt — no es que esté viejo, es que Lucy
/// ya no lo lee.
///
/// LA RAMA DESCONOCIDA DEVUELVE LA PALABRA DEL NÚCLEO Y NO UNA DE LAS TRES. Un
/// `_ => "fuera del prompt"` sería cómodo y mentiría: si mañana `decay_label` gana
/// una cuarta variante, esa memoria se rotularía «fuera del prompt» aunque
/// estuviera dentro, y nada fallaría. Devolviéndola cruda, la palabra no está en la
/// tabla y `los_textos_que_vienen_del_core_estan_traducidos` —que barre el rango de
/// puntuaciones por aquí— lo dice.
pub(crate) fn decaimiento(score: f32) -> &'static str {
    match lucy_core::memory::decay_label(score) {
        "fresh" => "en el prompt",
        "aging" => "a punto de caerse del prompt",
        "stale" => "fuera del prompt",
        otro => otro,
    }
}

/// Cómo se dice de dónde salió una memoria.
///
/// El caso lo deduce el núcleo —`memories::procedencia`, la misma función que pone
/// la marca en el prompt— y la palabra se elige aquí, porque el núcleo no sabe de
/// idiomas y no debe.
///
/// LA DE TURNO NO SE DICE. Es el caso por defecto y son casi todas: un rótulo que
/// sale siempre deja de leerse en tres días y encima empuja a las etiquetas fuera
/// de la fila. Lo que hay que poder ver de un vistazo es lo que NO es lo normal.
fn procedencia_dicha(tags: &str, session_id: &str) -> &'static str {
    match lucy_core::memories::procedencia(tags, session_id) {
        lucy_core::memories::Procedencia::Destilada => i18n::tr("la destiló Lucy"),
        lucy_core::memories::Procedencia::DeUnDocumento => i18n::tr("de un documento"),
        lucy_core::memories::Procedencia::SinSaber => i18n::tr("sin procedencia"),
        lucy_core::memories::Procedencia::DeUnTurno => "",
    }
}

impl App {
    /// Carga la lista de la pestaña si aún no se ha mirado. Al entrar y al
    /// recargar — nunca por frame.
    pub(crate) fn mem_carga(&mut self, t: MemTab) {
        match t {
            MemTab::Memorias => {}
            MemTab::Nucleo => {
                if self.nucleo_l.is_none() {
                    self.nucleo_l = Some(lucy_core::memory::nucleo());
                }
            }
            MemTab::Cristales => {
                if self.cristales.is_none() {
                    self.cristales = Some(lucy_core::crystals::list(100));
                }
            }
            MemTab::Insights => {
                if self.insights_l.is_none() {
                    self.recarga_insights();
                }
            }
            MemTab::Documentos => {
                if self.docs_l.is_none() {
                    self.docs_l = Some(lucy_core::docs::list());
                }
            }
            MemTab::Principios => {
                if self.principios_l.is_none() {
                    self.principios_l = Some(lucy_core::principles::list());
                }
            }
            MemTab::Mantenimiento => {
                if self.mant_info.is_none() {
                    self.mant_info = Some(
                        [
                            lucy_core::maintenance::CONSOLIDAR,
                            lucy_core::maintenance::INSIGHTS,
                            lucy_core::maintenance::PODA,
                        ]
                        .into_iter()
                        .map(|j| {
                            (
                                j,
                                lucy_core::maintenance::ultima(j),
                                lucy_core::maintenance::racha_en_blanco(j),
                            )
                        })
                        .collect(),
                    );
                }
            }
        }
    }

    pub(crate) fn mem_tab_memorias(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.mems = load_memories();
            }
            // ── Duplicados ───────────────────────────────────────────────────
            //
            // EN SECO PRIMERO, SIEMPRE. La pasada existía desde hace tiempo en la
            // app y nunca la llamaba nadie, así que sobre esta base de datos no
            // ha corrido jamás: lo primero que haga tiene que ser enseñar qué
            // fundiría, no fundirlo. El botón de aplicar solo aparece después,
            // y solo si encontró algo.
            // En un hilo, por el pool: si el mantenimiento está consolidando en
            // ese momento, esperar aquí su conexión congela la ventana.
            let girando = self.dedup_rx.is_some();
            if ui.add_enabled(!girando, egui::Button::new(i18n::tr(if girando { "Buscando…" } else { "Buscar duplicados" }))).clicked() {
                self.lanza_dedup(true);
            }
            if let Some(Ok(r)) = &self.dedup {
                if r.clusters_found > 0 && r.dry_run {
                    let puede = !girando;
                    if ui.add_enabled(puede, egui::Button::new(i18n::tr("Fundir"))).clicked() {
                        self.lanza_dedup(false);
                    }
                }
            }
        });
        // El informe, junto al botón que lo pidió.
        match &self.dedup {
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(r)) if r.clusters_found == 0 => {
                ui.label(
                    egui::RichText::new(i18n::trf(
                        "Ninguna repetida entre las {n} más recientes.",
                        &[("n", &r.scanned.to_string())],
                    ))
                    .size(theme::FS_FOOTNOTE)
                    .color(theme::faint()),
                );
            }
            Some(Ok(r)) => {
                ui.label(
                    egui::RichText::new(if r.dry_run {
                        i18n::trf(
                            "{grupos} grupos · {memorias} memorias se fundirían en otra, de \
                             {miradas} miradas. No se ha tocado nada todavía.",
                            &[
                                ("grupos", &r.clusters_found.to_string()),
                                ("memorias", &r.memories_merged.to_string()),
                                ("miradas", &r.scanned.to_string()),
                            ],
                        )
                    } else {
                        i18n::trf(
                            "{grupos} grupos fundidos · {memorias} memorias marcadas. No se \
                             borró ninguna: quedan etiquetadas y fuera de las consultas vivas.",
                            &[
                                ("grupos", &r.clusters_found.to_string()),
                                ("memorias", &r.memories_merged.to_string()),
                            ],
                        )
                    })
                    .size(theme::FS_FOOTNOTE)
                    .color(if r.dry_run { theme::amber() } else { theme::acc() }),
                );
                // Cuáles, con nombre. Un contador sin la lista pide fiarse de un
                // número, y de lo que hay que fiarse es del criterio.
                for c in r.clusters.iter().take(8) {
                    ui.label(
                        egui::RichText::new(format!(
                            "· «{}» absorbe {} — parecido {:.0} %",
                            c.canonical_title,
                            if c.merged_ids.len() == 1 {
                                "1 memoria".to_string()
                            } else {
                                format!("{} memorias", c.merged_ids.len())
                            },
                            c.overlap_score * 100.0
                        ))
                        .size(theme::FS_CAPTION)
                        .color(theme::txt3()),
                    );
                }
            }
            None => {}
        }
        // La búsqueda se PIDE dentro del match (que tiene prestado `self.mems`)
        // y se EJECUTA al salir. `run_semantic_search` necesita `&mut self`, así
        // que llamarla ahí dentro no compila — y forzarlo con un clon de las
        // memorias sería copiar un vector entero por frame para evitar un
        // booleano.
        let mut pedir_semantica = false;
        // El borrado, por lo mismo: dentro del préstamo solo se ANOTA.
        let confirmado = self.mem_confirm;
        let mut armar: Option<i64> = None;
        let mut borrar_id: Option<i64> = None;
        // ASÍ PROPONE EL MODELO. Una memoria la escribe Lucy con `<REMEMBER>` y
        // caduca; un hecho del núcleo lo afirma en todos los turnos y no caduca
        // si se fija. El salto de lo uno a lo otro es una decisión del operador, y
        // este botón es esa decisión.
        let mut al_nucleo: Option<(String, String)> = None;
        let mut fijar: Option<(i64, bool)> = None;
        // La etiqueta que se acaba de pulsar, para filtrar por ella. Fuera del
        // bucle porque cambiar el filtro dentro sería reordenar la lista que se
        // está recorriendo.
        let mut nuevo_filtro: Option<String> = None;

        match &self.mems {
            Err(e) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Abre Lucy al menos una vez para crear la DB, o corre desde el mismo usuario.",
                    ))
                    .weak(),
                );
            }
            Ok(mems) => {
                let q = self.mem_search.to_lowercase();
                // DE DERECHA A IZQUIERDA: EL BOTÓN MIDE LO QUE MIDE Y EL CAMPO SE
                // QUEDA CON EL RESTO. Aquí se le restaban 108 px fijos al campo
                // —lo que medía «◈ Semántica» a 13 con Segoe—, y con la letra del
                // 13-nov el botón mide más: a 1600 de ancho acababa en 1604, fuera
                // de su recorte. Lo cazó `ningun_texto_se_sale_de_lo_que_lo_recorta`.
                // Reservar otro número habría durado hasta el siguiente idioma:
                // «◈ Semantisch» es más largo que «◈ Semántica».
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pulsado = ui.button(i18n::tr("◈ Semántica")).clicked();
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut self.mem_search)
                                .hint_text(i18n::tr(
                                    "filtrar por texto — Intro para búsqueda semántica",
                                ))
                                .desired_width(ui.available_width()),
                        );
                        let enter =
                            te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if pulsado || enter {
                            pedir_semantica = true;
                        }
                    });
                });

                // ── resultado semántico ───────────────────────────────────────
                // Se enseña ENCIMA del filtro de texto, no en su lugar: son dos
                // preguntas distintas. "Filtrar" busca una palabra que recuerdas;
                // "semántica" busca un tema que no sabes cómo escribiste.
                if let Some(res) = &self.sem_result {
                    match res {
                        Err(e) => {
                            ui.add_space(4.0);
                            ui.colored_label(theme::amber(), format!("⚠ {e}"));
                            ui.label(
                                egui::RichText::new(i18n::tr(
                                    "La búsqueda semántica necesita Ollama con un modelo de \
                                     embeddings (ollama pull nomic-embed-text).",
                                ))
                                .small()
                                .color(theme::txt3()),
                            );
                        }
                        Ok((hits, notes)) => {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(i18n::trf("{n} por similitud", &[("n", &hits.len().to_string())]))
                                    .small()
                                    .color(theme::acc()),
                            );
                            // Las filas descartadas se DICEN. Enseñar menos
                            // resultados sin explicar por qué es el fallo que
                            // este proyecto lleva persiguiendo toda la semana.
                            for n in notes {
                                ui.label(
                                    egui::RichText::new(format!("⚠ {n}"))
                                        .small()
                                        .color(theme::amber()),
                                );
                            }
                            for h in hits {
                                egui::Frame::group(ui.style()).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("{:.0}%", h.score * 100.0))
                                                .small()
                                                // Un parecido NO es un uso: en
                                                // la paleta de uso, más es peor,
                                                // y aquí más es mejor. Pintaba
                                                // de rojo justo los aciertos
                                                // buenos.
                                                .color(theme::match_color(h.score)),
                                        );
                                        ui.label(
                                            egui::RichText::new(
                                                h.text.chars().take(140).collect::<String>(),
                                            )
                                            .color(theme::txt2()),
                                        );
                                    });
                                });
                            }
                            ui.separator();
                        }
                    }
                }
                let filtered: Vec<&AgentMemory> = mems
                    .iter()
                    .filter(|m| {
                        q.is_empty()
                            || m.title.to_lowercase().contains(&q)
                            || m.content.to_lowercase().contains(&q)
                            || m.tags.to_lowercase().contains(&q)
                            // POR EL NÚMERO TAMBIÉN. Cada tarjeta pinta su id
                            // abajo —«#468»— y el carril de Trace dice «memoria
                            // 468» al guardarla. Con las dos cosas a la vista, lo
                            // natural es escribir ese número aquí; y como el
                            // filtro solo miraba texto, la respuesta era una
                            // lista vacía. Que es indistinguible de «esa memoria
                            // no existe», y llevó a pensar que Lucy mentía al
                            // decir que la había guardado.
                            //
                            // Se acepta con y sin almohadilla: se copia de los
                            // dos sitios y en uno la lleva.
                            || {
                                let n = q.trim_start_matches('#');
                                !n.is_empty()
                                    && n.chars().all(|c| c.is_ascii_digit())
                                    && m.id.to_string() == n
                            }
                    })
                    .collect();
                ui.label(
                    egui::RichText::new(i18n::trf(
                        "{vivas} de {total} memorias vivas",
                        &[
                            ("vivas", &filtered.len().to_string()),
                            ("total", &mems.len().to_string()),
                        ],
                    ))
                    .small()
                    .weak(),
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // ── LA RAMA QUE NO ESTABA ───────────────────────────
                        //
                        // Con `filtered` vacio el bucle no itera y nadie dice
                        // nada: el panel sale EN BLANCO. Este fichero ya tiene
                        // escrito, treinta lineas mas arriba, lo que cuesta eso
                        // —«la respuesta era una lista vacia. Que es
                        // indistinguible de ‹esa memoria no existe›, y llevo a
                        // pensar que Lucy mentia al decir que la habia
                        // guardado»— y se arreglo solo para el filtro por
                        // numero. El hueco de verdad seguia aqui: con la base
                        // recien hecha, la primera pantalla del modulo de
                        // memoria es un panel vacio sin una palabra.
                        //
                        // DOS CASOS Y NO UNO. «Todavia no hay ninguna» y
                        // «ninguna casa con lo que buscas» son cosas distintas,
                        // y mezclarlas es exactamente la confusion contra la que
                        // avisa ese comentario.
                        if filtered.is_empty() {
                            if mems.is_empty() {
                                estado_vacio(
                                    ui,
                                    icons::Icon::Memory,
                                    i18n::tr("Sin memorias todavía"),
                                    i18n::tr(
                                        "Lucy todavía no ha guardado ninguna memoria. Las \
                                         apunta sola cuando algo le va a servir otro día.",
                                    ),
                                );
                            } else {
                                lista_vacia(ui, i18n::tr("Sin coincidencias."));
                            }
                            return;
                        }
                        // Escalonadas: la lista se posa en vez de aparecer de
                        // golpe. Solo las seis primeras llevan retraso — ver
                        // `entrada_lista`.
                        for (n, m) in filtered.iter().enumerate() {
                            let t = entrada_lista(ui.ctx(), egui::Id::new(("mem-fila", m.id)), n);
                            ui.scope(|ui| {
                            ui.multiply_opacity(t);
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // Los puntos toman el color del NIVEL, no
                                    // el acento fijo: así una memoria de
                                    // importancia 3 se distingue de un vistazo
                                    // sin tener que contar puntos.
                                    // LA CHINCHETA SE DEDUCE DE LA IMPORTANCIA,
                                    // y no es un atajo: `memories::set_pinned`
                                    // escribe las dos columnas a la vez y es el
                                    // único escritor de `pinned` en las dos
                                    // aplicaciones. Leerla haría falta añadir el
                                    // campo a `AgentMemory`, que es el tipo que
                                    // cruza el puente IPC de la app en
                                    // producción. Hay un test de integración que
                                    // fija el invariante.
                                    let fija = m.importance >= lucy_core::memories::FIJADA;
                                    let pin = ui.add(
                                        egui::Button::new(
                                            egui::RichText::new(if fija { "📌" } else { "○" })
                                                .size(11.0)
                                                .color(if fija {
                                                    theme::amber()
                                                } else {
                                                    theme::faint()
                                                }),
                                        )
                                        .frame(false),
                                    );
                                    if pin
                                        .on_hover_text(i18n::tr(if fija {
                                            "Fijada: entra en TODOS los prompts. Pulsa para soltarla."
                                        } else {
                                            "Fijar: que Lucy la tenga presente siempre, venga o no al caso"
                                        }))
                                        .clicked()
                                    {
                                        fijar = Some((m.id, !fija));
                                    }
                                    // LOS PUNTOS DICEN QUÉ SON AL SEÑALARLOS.
                                    // Tres puntos de colores sin leyenda son un
                                    // adorno: se ven en cada fila y no se sabe
                                    // si cuentan algo, miden algo o marcan algo.
                                    // Y aquí importa saberlo, porque la
                                    // importancia decide qué recuerda Lucy
                                    // cuando no cabe todo.
                                    let dots = "●".repeat(m.importance.clamp(1, 3) as usize);
                                    ui.label(
                                        egui::RichText::new(dots)
                                            .color(theme::importance_color(m.importance))
                                            .small(),
                                    )
                                    .on_hover_text(i18n::tr(match m.importance {
                                        i if i >= lucy_core::memories::FIJADA => {
                                            "Fijada · entra en todos los prompts"
                                        }
                                        3 => "Importancia alta · se recuerda antes que las demás",
                                        2 => "Importancia normal",
                                        _ => "Importancia baja · la última en entrar si no cabe todo",
                                    }));
                                    let title = if m.title.trim().is_empty() {
                                        m.content.chars().take(64).collect::<String>()
                                    } else {
                                        m.title.clone()
                                    };
                                    ui.label(egui::RichText::new(title).strong().family(theme::familia(theme::Peso::Fuerte)));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let armado =
                                                confirmado == Some((MemTab::Memorias, m.id));
                                            let b = if armado {
                                                egui::Button::new(
                                                    egui::RichText::new(i18n::tr("¿borrar?"))
                                                        .color(theme::red())
                                                        .small(),
                                                )
                                            } else {
                                                egui::Button::new(
                                                    egui::RichText::new("🗑").small(),
                                                )
                                            };
                                            if ui.add(b).clicked() {
                                                if armado {
                                                    borrar_id = Some(m.id);
                                                } else {
                                                    armar = Some(m.id);
                                                }
                                            }
                                            if ui
                                                .add(egui::Button::new(
                                                    egui::RichText::new(i18n::tr("⬆ núcleo"))
                                                        .small(),
                                                ))
                                                .on_hover_text(i18n::tr(
                                                    "súbelo al núcleo: entrará en todos los turnos",
                                                ))
                                                .clicked()
                                            {
                                                al_nucleo = Some((
                                                    if m.title.trim().is_empty() {
                                                        m.content.chars().take(48).collect()
                                                    } else {
                                                        m.title.clone()
                                                    },
                                                    m.content.clone(),
                                                ));
                                            }
                                            ui.label(
                                                egui::RichText::new(rel_time(m.created_at))
                                                    .small()
                                                    .weak(),
                                            );
                                        },
                                    );
                                });
                                if !m.content.trim().is_empty() {
                                    // DOS RENGLONES Y NO 220 CARACTERES: ver
                                    // `adelanto`. La tarjeta tiene que medir lo
                                    // mismo con una memoria de una línea que con
                                    // la cabecera de un PDF ingerido, o la lista
                                    // no se puede recorrer.
                                    adelanto(ui, &m.content, 2);
                                }
                                // ETIQUETAS COMO CHIPS Y NO COMO UNA CADENA.
                                // Salían tal cual venían de la base —
                                // `crystal,leccion`, en AZUL— y eso tenía dos
                                // problemas. El azul es el color del OPERADOR en
                                // esta aplicación: usarlo para datos hace que una
                                // etiqueta parezca algo que escribiste tú. Y una
                                // lista separada por comas no se puede pulsar,
                                // así que la pregunta obvia al ver una etiqueta
                                // —«enséñame las demás de esto»— había que
                                // teclearla en el filtro.
                                // DE DÓNDE SALIÓ, con la MISMA deducción que usa
                                // el prompt: `memories::procedencia` sobre las
                                // etiquetas y el `session_id` que esta fila ya
                                // trae. Dos deducciones parecidas acaban
                                // discrepando, y entonces la pantalla y el modelo
                                // dirían cosas distintas de la misma memoria.
                                //
                                // La palabra se traduce AQUÍ: el núcleo no sabe de
                                // idiomas y devuelve el caso, no el rótulo.
                                ui.label(
                                    egui::RichText::new(procedencia_dicha(
                                        &m.tags,
                                        &m.session_id,
                                    ))
                                    .size(theme::FS_CAPTION)
                                    .color(theme::faint()),
                                );
                                for t in mem_tags(&m.tags) {
                                    if tag_chip(ui, &t) {
                                        nuevo_filtro = Some(t.clone());
                                    }
                                }
                                ui.label(egui::RichText::new(format!("#{}", m.id)).small().weak());
                            });
                            });
                        }
                    });
            }
        }

        // Fuera del préstamo de `self.mems`.
        if let Some((clave, valor)) = al_nucleo {
            // En `context`, que es la sección de vida media más corta: lo que
            // sube de una memoria es lo que está pasando ahora, y si sigue siendo
            // verdad dentro de dos meses el operador ya lo habrá movido o fijado.
            match lucy_core::memory::pon("context", &clave, &valor, true) {
                Ok(()) => {
                    self.nucleo_l = None;
                    self.mem_tab = MemTab::Nucleo;
                }
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        if let Some(t) = nuevo_filtro {
            self.mem_search = t;
            // El filtro por texto ya casa contra las etiquetas, así que no hace
            // falta un modo aparte: pulsar una etiqueta es escribirla.
        }
        if let Some((id, on)) = fijar {
            match lucy_core::memories::set_pinned(id, on) {
                Ok(()) => self.mems = load_memories(),
                Err(e) => self.mems = Err(e),
            }
        }
        if let Some(id) = armar {
            self.mem_confirm = Some((MemTab::Memorias, id));
        }
        if let Some(id) = borrar_id {
            self.mem_confirm = None;
            match lucy_core::memories::delete(id) {
                Ok(()) => self.mems = load_memories(),
                Err(e) => self.mems = Err(e),
            }
        }
        if pedir_semantica {
            self.run_semantic_search();
        }
    }

    /// El NÚCLEO de memoria: lo que Lucy da por sabido en todos los turnos.
    ///
    /// ── POR QUÉ ESTA PANTALLA EXISTE ────────────────────────────────────────
    ///
    /// `memory_core` estaba entera —decaimiento por sección, tope de caracteres,
    /// render determinista para no romper la caché— y con CERO filas, porque no
    /// había forma de escribir una desde ninguna cara. Lucy llegaba a cada turno
    /// sin saber el dominio ni cómo quiere el operador que se le hable, y lo
    /// volvía a preguntar.
    ///
    /// EL DUEÑO ES EL OPERADOR, y es la decisión de fondo: esto es lo único que
    /// Lucy afirma sin haberlo comprobado en el turno, así que una frase inventada
    /// aquí se repite en cada petición durante meses. El modelo propone por donde
    /// ya proponía —una memoria recordada, con su confianza y su caducidad— y de
    /// ahí se sube con el botón de la pestaña de al lado.
    pub(crate) fn mem_tab_nucleo(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(i18n::tr(
                "Lo que Lucy da por sabido en todos los turnos. Lo escribe el operador: el \
                 modelo solo propone, recordando.",
            ))
            .size(theme::FS_FOOTNOTE)
            .color(theme::faint()),
        );
        ui.add_space(4.0);

        // ── AÑADIR ──────────────────────────────────────────────────────────
        let mut recargar = false;
        ui.horizontal(|ui| {
            let ancho = ((ui.available_width() - 110.0) / 3.0).max(60.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.nuc_nuevo.0)
                    .hint_text(i18n::tr("sección"))
                    .desired_width(ancho),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.nuc_nuevo.1)
                    .hint_text(i18n::tr("clave"))
                    .desired_width(ancho),
            );
            let te = ui.add(
                egui::TextEdit::singleline(&mut self.nuc_nuevo.2)
                    .hint_text(i18n::tr("valor"))
                    .desired_width(ancho),
            );
            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button(i18n::tr("＋ Añadir")).clicked() || enter {
                let (s, k, v) = &self.nuc_nuevo;
                match lucy_core::memory::pon(s, k, v, true) {
                    Ok(()) => {
                        self.nuc_nuevo = (String::new(), String::new(), String::new());
                        recargar = true;
                    }
                    // El error se enseña donde se mira la lista: es donde está el
                    // hueco que acaba de quedar sin llenar.
                    Err(e) => self.nucleo_l = Some(Err(e)),
                }
            }
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                recargar = true;
            }
        });
        ui.add_space(4.0);

        // ── LA LISTA, POR SECCIONES ─────────────────────────────────────────
        //
        // Las acciones se apuntan y se cumplen FUERA del préstamo de la lista:
        // editar una fila mientras se recorre es lo que no deja recargarla.
        let mut guardar: Option<(String, String, String, bool)> = None;
        let mut fijar: Option<(String, bool)> = None;
        let mut borrar: Option<String> = None;
        let mut armar: Option<String> = None;
        let armado = self.nuc_confirm.clone();
        match &self.nucleo_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
                if ui.button(i18n::tr("↻ Reintentar")).clicked() {
                    recargar = true;
                }
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Todavía no hay nada en el núcleo. Pon aquí lo que Lucy tenga que \
                         saber siempre, o súbelo desde una memoria.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut seccion_actual = String::new();
                    for f in v {
                        if f.section != seccion_actual {
                            seccion_actual = f.section.clone();
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(format!("[{}]", f.section))
                                    .small()
                                    .color(theme::faint()),
                            );
                        }
                        ui.horizontal(|ui| {
                            // FIJADO ES LO QUE DECIDE SI CADUCA, y por eso se ve
                            // aquí: un hecho suelto deja de inyectarse cuando
                            // envejece, sin decir nada, y es justo lo que el
                            // operador tiene que poder distinguir de un olvido.
                            let pin = if f.pinned { "📌" } else { "◦" };
                            if ui
                                .button(egui::RichText::new(pin).small())
                                .on_hover_text(i18n::tr(if f.pinned {
                                    "fijado · no caduca"
                                } else {
                                    "caduca por su sección"
                                }))
                                .clicked()
                            {
                                fijar = Some((f.id.clone(), !f.pinned));
                            }
                            ui.label(egui::RichText::new(&f.key).strong().family(theme::familia(theme::Peso::Fuerte)));
                            let valor = self
                                .nuc_edit
                                .get(&f.id)
                                .cloned()
                                .unwrap_or_else(|| f.value.clone());
                            let mut buf = valor;
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut buf)
                                    .desired_width(ui.available_width() - 70.0),
                            );
                            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if te.changed() {
                                self.nuc_edit.insert(f.id.clone(), buf.clone());
                            }
                            // Se guarda al pulsar Enter o al salir del campo: un
                            // botón por fila sería otra cosa que aprender, y un
                            // guardado por tecla escribiría en la base a cada
                            // letra.
                            if (enter || te.lost_focus()) && buf.trim() != f.value {
                                guardar =
                                    Some((f.section.clone(), f.key.clone(), buf.clone(), f.pinned));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let armada = armado.as_deref() == Some(f.id.as_str());
                                    let b = if armada {
                                        egui::Button::new(
                                            egui::RichText::new(i18n::tr("¿borrar?"))
                                                .color(theme::red())
                                                .small(),
                                        )
                                    } else {
                                        egui::Button::new(egui::RichText::new("🗑").small())
                                    };
                                    if ui.add(b).clicked() {
                                        if armada {
                                            borrar = Some(f.id.clone());
                                        } else {
                                            armar = Some(f.id.clone());
                                        }
                                    }
                                    // Lo que el decaimiento dice de este hecho, en
                                        // una frase. Es la diferencia entre «Lucy no lo
                                        // sabe» y «Lucy ya no se lo cree».
                                        ui.label(
                                            egui::RichText::new(i18n::tr(decaimiento(
                                                f.decay_score.unwrap_or(1.0),
                                            )))
                                            .small()
                                            .weak(),
                                        );
                                    },
                                );
                            });
                        }
                    });
            }
        }

        if let Some((s, k, v, fijado)) = guardar {
            match lucy_core::memory::pon(&s, &k, &v, fijado) {
                Ok(()) => {
                    self.nuc_edit.clear();
                    recargar = true;
                }
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        if let Some((id, on)) = fijar {
            match lucy_core::memory::fija(&id, on) {
                Ok(()) => recargar = true,
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        if let Some(id) = armar {
            self.nuc_confirm = Some(id);
        }
        if let Some(id) = borrar {
            self.nuc_confirm = None;
            match lucy_core::memory::quita(&id) {
                Ok(()) => recargar = true,
                Err(e) => self.nucleo_l = Some(Err(e)),
            }
        }
        if recargar {
            self.nucleo_l = Some(lucy_core::memory::nucleo());
        }
    }

    pub(crate) fn mem_tab_cristales(&mut self, ui: &mut egui::Ui) {
        // MEDIDO: esta cabecera pedía 790 px pasara lo que pasara. Con la
        // ventana a 520 se salía por 270, y con ella se iba el ancho del
        // contenido del `ScrollArea` de más abajo — el mismo mecanismo que
        // rompía los títulos de los cristales.
        //
        // La frase va DEBAJO del botón y no a su lado. En un `horizontal` un
        // `Label` no parte, así que ponerla ahí obliga a elegir entre truncar una
        // explicación —que entonces no explica— o dejar que empuje. Debajo
        // envuelve, que es lo que hace la prosa.
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.cristales = Some(lucy_core::crystals::list(100));
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(i18n::tr(
                "Cada cristal es una sesión destilada. Se escriben solos al cerrar turnos; \
                 sus lecciones ya son memorias y sobreviven aunque borres el cristal.",
            ))
            .size(theme::FS_FOOTNOTE)
            .color(theme::faint()),
        );
        ui.add_space(4.0);
        let mut borrar: Option<i64> = None;
        let mut armar: Option<i64> = None;
        let confirmado = self.mem_confirm;
        match &self.cristales {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Todavía no hay ninguno. Salen solos: una conversación con al menos \
                         cuatro turnos y tres comandos o lecturas se destila al cerrar el turno.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for c in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            // EL ANCHO SE REPARTE ANTES DE DIBUJAR NADA, que es
                            // el patrón que ya usa `fila` y por el mismo motivo.
                            //
                            // Aquí había un `ui.label` con la narrativa entera
                            // dentro de un `ui.horizontal`, y un `Label` en un
                            // horizontal HEREDA «no partas»: crecía hasta donde
                            // hiciera falta. Con una narrativa de dos líneas, el
                            // título se salía por el borde derecho de la ventana
                            // y empujaba fuera el botón de borrar y la hora.
                            //
                            // Y NO SE QUEDABA AHÍ. Ese desbordamiento infla el
                            // ancho del CONTENIDO del `ScrollArea`, y ese ancho
                            // persiste al fotograma siguiente: a partir de
                            // entonces `available_width()` viene inflado para
                            // todo lo de dentro, así que los hitos y las
                            // lecciones —que sí envuelven— envolvían a un ancho
                            // mayor que la ventana y también se salían. Un solo
                            // desborde envenenaba la lista entera, que es lo que
                            // se veía en el pantallazo: los cuatro cristales
                            // cortados por la misma vertical.
                            let total = ui.available_width();
                            let w_der = 96.0;
                            let w_tit = (total - w_der - GAP).max(160.0);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(w_tit, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&c.narrativa).strong().family(theme::familia(theme::Peso::Fuerte)),
                                            )
                                            .wrap(),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado == Some((MemTab::Cristales, c.id));
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(c.id);
                                            } else {
                                                armar = Some(c.id);
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(rel_time(c.creado)).small().weak(),
                                        );
                                    },
                                );
                            });
                            for h in &c.hitos {
                                ui.label(
                                    egui::RichText::new(format!("· {h}"))
                                        .small()
                                        .color(theme::txt2()),
                                );
                            }
                            for l in &c.lecciones {
                                ui.label(
                                    egui::RichText::new(format!("→ {l}"))
                                        .small()
                                        .color(theme::acc()),
                                );
                            }
                            if !c.archivos.is_empty() {
                                ui.label(
                                    egui::RichText::new(c.archivos.join(" · "))
                                        .size(theme::FS_CAPTION)
                                        .color(theme::txt3()),
                                );
                            }
                            ui.label(
                                egui::RichText::new(i18n::trf(
                                    "#{id} · sesión {sesion} · {chars} caracteres leídos",
                                    &[
                                        ("id", &c.id.to_string()),
                                        ("sesion", &c.session_id),
                                        ("chars", &c.caracteres.to_string()),
                                    ],
                                ))
                                .size(theme::FS_CAPTION)
                                .weak(),
                            );
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.mem_confirm = Some((MemTab::Cristales, id));
        }
        if let Some(id) = borrar {
            self.mem_confirm = None;
            match lucy_core::crystals::delete(id) {
                Ok(()) => self.cristales = Some(lucy_core::crystals::list(100)),
                Err(e) => self.cristales = Some(Err(e)),
            }
        }
    }

    pub(crate) fn mem_tab_insights(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.recarga_insights();
            }
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Un patrón es lo que se repite entre memorias que nadie escribió juntas. \
                     Reencontrarlo lo refuerza: la confianza sube con cada vez.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
        });
        // LOS QUE EL OPERADOR HA DESMENTIDO. Es la única señal de que la
        // destilación está produciendo basura: las filas descartadas
        // desaparecen de la lista por definición, así que sin este contador un
        // corpus que genera diez perogrulladas por semana se ve exactamente
        // igual que uno que genera un patrón bueno al mes. Si sube deprisa, lo
        // que hay que tocar es el agrupado (`MIN_PARECIDO`, `MIN_GRUPO`), no
        // seguir descartando a mano.
        let n_desc = self.insights_desc;
        if n_desc > 0 {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(if n_desc == 1 {
                    i18n::tr("1 patrón descartado — no volverá").to_string()
                } else {
                    i18n::trf(
                        "{n} patrones descartados — no volverán",
                        &[("n", &n_desc.to_string())],
                    )
                })
                .size(theme::FS_CAPTION)
                .color(theme::faint()),
            )
            .on_hover_text(i18n::tr(
                "Un patrón descartado deja su huella puesta, así que la reflexión de cada noche \
                 no puede volver a darlo de alta. Si este número sube deprisa, lo que falla es el \
                 agrupado, no los patrones.",
            ));
        }
        ui.add_space(4.0);
        let mut borrar: Option<i64> = None;
        let mut armar: Option<i64> = None;
        let confirmado = self.mem_confirm;
        match &self.insights_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Todavía no hay ninguno. Hacen falta al menos cuatro memorias del mismo \
                         asunto con más de cinco días — la reflexión corre sola cada día, o \
                         desde Mantenimiento → Reflexionar ahora.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                // CUÁLES ESTÁN DIRIGIENDO A LUCY AHORA MISMO. De los cien que
                // lista el panel, solo los primeros que pasan el listón entran
                // en el prompt de cada turno; el resto está guardado y callado.
                // Sin la marca, el operador que ve un patrón equivocado no sabe
                // si está corrigiendo algo que importa o borrando una fila que
                // no se manda — y desde que los insights llegan al prompt, esa
                // diferencia es la que hace útil el botón de borrar.
                //
                // Sale de `seleccion`, la misma función que monta el bloque, para
                // que el panel no pueda señalar unos y el prompt llevar otros.
                let en_prompt: std::collections::HashSet<i64> =
                    lucy_core::insights::seleccion().into_iter().map(|(id, _)| id).collect();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for i in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{:.0}%", i.confianza * 100.0))
                                        .strong().family(theme::familia(theme::Peso::Fuerte))
                                        .color(theme::match_color(i.confianza as f32)),
                                );
                                if en_prompt.contains(&i.id) {
                                    ui.label(
                                        egui::RichText::new(i18n::tr("· en uso"))
                                            .small()
                                            .color(theme::acc()),
                                    )
                                    .on_hover_text(i18n::tr(
                                        "Este patrón viaja en el prompt de cada turno. Bórralo si \
                                         está equivocado.",
                                    ));
                                }
                                ui.label(egui::RichText::new(&i.contenido).color(theme::txt2()));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado == Some((MemTab::Insights, i.id));
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(i.id);
                                            } else {
                                                armar = Some(i.id);
                                            }
                                        }
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if i.refuerzos == 1 {
                                        i18n::tr("visto 1 vez").to_string()
                                    } else {
                                        i18n::trf("visto {n} veces", &[("n", &i.refuerzos.to_string())])
                                    })
                                    .small()
                                    .weak(),
                                );
                                ui.label(
                                    egui::RichText::new(i18n::trf("{n} memorias detrás", &[("n", &i.fuentes.to_string())]))
                                        .small()
                                        .weak(),
                                );
                                if !i.conceptos.is_empty() {
                                    ui.label(
                                        egui::RichText::new(i.conceptos.join(" · "))
                                            .small()
                                            .color(theme::blue()),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(rel_time(i.actualizado)).small().weak(),
                                );
                            });
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.mem_confirm = Some((MemTab::Insights, id));
        }
        if let Some(id) = borrar {
            self.mem_confirm = None;
            // DESCARTAR Y NO BORRAR. Lo que el operador quiere decir con este
            // botón es «este patrón es falso», y borrar la fila no lo conseguía:
            // sin ella no había choque de huella, así que la pasada de
            // mantenimiento de esa misma noche destilaba el mismo grupo de
            // memorias y lo volvía a meter a 0,50 como si fuera nuevo. Desde
            // que los insights llegan al prompt, eso es un patrón desmentido
            // dirigiendo cada turno otra vez.
            match lucy_core::insights::descarta(id) {
                Ok(()) => self.recarga_insights(),
                Err(e) => self.insights_l = Some(Err(e)),
            }
        }
    }

    pub(crate) fn mem_tab_documentos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let ingiriendo = self.doc_rx.is_some();
            if ui
                .add_enabled(
                    !ingiriendo,
                    egui::Button::new(i18n::tr(if ingiriendo { "Ingiriendo…" } else { "＋ Ingerir documento" })),
                )
                .clicked()
            {
                // El diálogo es MODAL del sistema: bloquea este hilo mientras
                // está abierto, igual que el de adjuntos. Aceptable porque lo
                // abre un clic — no pasa solo.
                if let Some(ruta) = rfd::FileDialog::new()
                    .add_filter("Documentos", &{
                        let mut exts: Vec<&str> = vec!["pdf"];
                        exts.extend_from_slice(lucy_core::docs::TEXTO_PLANO);
                        exts
                    })
                    .pick_file()
                {
                    self.doc_stop =
                        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let stop = self.doc_stop.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        lucy_core::docs::ingest(&ruta, &tx, &stop);
                    });
                    self.doc_rx = Some(rx);
                    self.doc_estado = Some((i18n::tr("Extrayendo texto…").into(), false));
                }
            }
            if ingiriendo && ui.button(i18n::tr("Cancelar")).clicked() {
                self.doc_stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if ui.button(i18n::tr("↻ Recargar")).clicked() {
                self.docs_l = Some(lucy_core::docs::list());
            }
            ui.label(
                egui::RichText::new(i18n::tr(
                    "Lo ingerido alimenta el recuerdo y a pdf_search. Los secretos se \
                     redactan al entrar.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
        });
        if let Some((linea, es_error)) = &self.doc_estado {
            ui.label(
                egui::RichText::new(linea)
                    .size(theme::FS_FOOTNOTE)
                    .color(if *es_error { theme::red() } else { theme::amber() }),
            );
        }
        ui.add_space(4.0);
        let mut borrar: Option<String> = None;
        let mut armar: Option<String> = None;
        let confirmado = self.doc_confirm.clone();
        match &self.docs_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr(
                        "Ningún documento todavía. Un manual ingerido contesta preguntas sin \
                         que nadie lo mencione — es la fuente principal de la memoria.",
                    ))
                    .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for d in v {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&d.nombre).strong().family(theme::familia(theme::Peso::Fuerte)));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let armado =
                                            confirmado.as_deref() == Some(d.id.as_str());
                                        let b = if armado {
                                            egui::Button::new(
                                                egui::RichText::new(i18n::tr("¿borrar?"))
                                                    .color(theme::red())
                                                    .small(),
                                            )
                                        } else {
                                            egui::Button::new(egui::RichText::new("🗑").small())
                                        };
                                        if ui.add(b).clicked() {
                                            if armado {
                                                borrar = Some(d.id.clone());
                                            } else {
                                                armar = Some(d.id.clone());
                                            }
                                        }
                                        ui.label(
                                            egui::RichText::new(rel_time(d.creado)).small().weak(),
                                        );
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(i18n::trf(
                                        "{n} trozos",
                                        &[("n", &d.trozos.to_string())],
                                    ))
                                        .small()
                                        .weak(),
                                );
                                // MENOS VECTORES QUE TROZOS SE DICE EN ÁMBAR: ese
                                // documento solo se encuentra por palabras, y si
                                // nadie lo ve, «Lucy no encuentra el manual» no
                                // tiene diagnóstico.
                                if d.vectorizados < d.trozos {
                                    ui.label(
                                        egui::RichText::new(i18n::trf(
                                            "{con} de {total} con vector — el resto solo \
                                             se encuentra por palabras",
                                            &[
                                                ("con", &d.vectorizados.to_string()),
                                                ("total", &d.trozos.to_string()),
                                            ],
                                        ))
                                        .small()
                                        .color(theme::amber()),
                                    );
                                } else {
                                    ui.label(
                                        egui::RichText::new(i18n::tr("buscable por significado"))
                                            .small()
                                            .color(theme::acc()),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(&d.ruta)
                                        .size(theme::FS_CAPTION)
                                        .color(theme::txt3()),
                                );
                            });
                        });
                    }
                });
            }
        }
        if let Some(id) = armar {
            self.doc_confirm = Some(id);
        }
        if let Some(id) = borrar {
            self.doc_confirm = None;
            match lucy_core::docs::delete(&id) {
                Ok(()) => self.docs_l = Some(lucy_core::docs::list()),
                Err(e) => self.docs_l = Some(Err(e)),
            }
        }
    }

    pub(crate) fn mem_tab_principios(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(i18n::tr(
                "Un principio entra en TODOS los turnos, venga o no al caso — su valor está \
                 justo en los turnos donde a nadie se le habría ocurrido recordarlo. Por eso \
                 son pocos.",
            ))
            .size(theme::FS_FOOTNOTE)
            .color(theme::faint()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut self.princ_nueva)
                    .hint_text(i18n::tr("en producción avisa antes de reiniciar un servicio"))
                    .desired_width(ui.available_width() - 96.0),
            );
            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(i18n::tr("＋ Añadir")).clicked() || enter) && !self.princ_nueva.trim().is_empty() {
                match lucy_core::principles::add("", self.princ_nueva.trim(), None) {
                    Ok(_) => {
                        self.princ_nueva.clear();
                        self.principios_l = Some(lucy_core::principles::list());
                    }
                    Err(e) => self.principios_l = Some(Err(e)),
                }
            }
        });
        ui.add_space(4.0);
        let mut borrar: Option<i64> = None;
        let mut armar: Option<i64> = None;
        let mut cambiar: Option<(i64, bool)> = None;
        let confirmado = self.mem_confirm;
        match &self.principios_l {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(theme::red(), format!("⚠ {e}"));
                if ui.button(i18n::tr("↻ Reintentar")).clicked() {
                    self.principios_l = Some(lucy_core::principles::list());
                }
            }
            Some(Ok(v)) if v.is_empty() => {
                ui.label(
                    egui::RichText::new(i18n::tr("Todavía no hay ninguno. También se dictan con /principio."))
                        .color(theme::txt3()),
                );
            }
            Some(Ok(v)) => {
                let activos = v.iter().filter(|p| p.activo).count();
                if activos >= lucy_core::principles::MAX_ACTIVOS {
                    ui.label(
                        egui::RichText::new(i18n::trf(
                            "Hay {activos} activos y en el prompt entran {caben}: los que \
                             sobren no se aplican. Apaga los que ya no manden.",
                            &[
                                ("activos", &activos.to_string()),
                                ("caben", &lucy_core::principles::MAX_ACTIVOS.to_string()),
                            ],
                        ))
                        .small()
                        .color(theme::amber()),
                    );
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (n, p) in v.iter().enumerate() {
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let mut activo = p.activo;
                                    if ui.checkbox(&mut activo, "").changed() {
                                        cambiar = Some((p.id, activo));
                                    }
                                    ui.label(
                                        egui::RichText::new(format!("[P{}]", n + 1))
                                            .small()
                                            .color(theme::blue()),
                                    );
                                    let texto = egui::RichText::new(&p.regla);
                                    ui.label(if p.activo {
                                        texto.color(theme::txt2())
                                    } else {
                                        texto.weak().strikethrough()
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let armado =
                                                confirmado == Some((MemTab::Principios, p.id));
                                            let b = if armado {
                                                egui::Button::new(
                                                    egui::RichText::new(i18n::tr("¿borrar?"))
                                                        .color(theme::red())
                                                        .small(),
                                                )
                                            } else {
                                                egui::Button::new(egui::RichText::new("🗑").small())
                                            };
                                            if ui.add(b).clicked() {
                                                if armado {
                                                    borrar = Some(p.id);
                                                } else {
                                                    armar = Some(p.id);
                                                }
                                            }
                                        },
                                    );
                                });
                            });
                        }
                    });
                }
            }
            if let Some((id, activo)) = cambiar {
                let _ = lucy_core::principles::set_enabled(id, activo);
                self.principios_l = Some(lucy_core::principles::list());
            }
            if let Some(id) = armar {
                self.mem_confirm = Some((MemTab::Principios, id));
            }
            if let Some(id) = borrar {
                self.mem_confirm = None;
                match lucy_core::principles::delete(id) {
                    Ok(()) => self.principios_l = Some(lucy_core::principles::list()),
                    Err(e) => self.principios_l = Some(Err(e)),
                }
            }
        }

        pub(crate) fn mem_tab_mantenimiento(&mut self, ui: &mut egui::Ui) {
            let corriendo = self.mant_rx.is_some();
            let mut forzar: Option<&'static str> = None;
            // CON SCROLL, COMO LAS OTRAS CINCO. Ésta era la única de las seis
            // pestañas de Memoria sin él, y no se notaba porque en español, con la
            // ventana ancha y las dos pasadas saliendo bien, cabe justo.
            //
            // Deja de caber en cuanto pasa cualquiera de estas: una nota de
            // `Cifras::Fallo`, que guarda el mensaje de error ENTERO y envuelve a
            // varias líneas; una nota vieja por `Cifras::Prosa`, que es texto libre;
            // el aviso de racha en blanco en los dos trabajos; o el alemán, que
            // alarga cada línea. Sin scroll, lo que se sale del panel no está
            // recortado: está fuera del alcance, y no hay forma de llegar a ello.
            //
            // `auto_shrink` a falso en los dos ejes, igual que las hermanas: sin eso
            // el área encoge al contenido y el ancho que calcula la fila de arriba
            // baila entre pintadas.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // LO QUE HAY, ANTES DE LO QUE SE LE HACE: el recuento dice sobre qué
            // van a correr los trabajos de debajo. La frase de los plazos baja
            // con ellos, que es de lo que habla.
            self.mem_en_disco(ui);
            ui.add_space(GAP_SECCION);
            ui.label(
                // Traducida a los cinco idiomas desde que se escribió la pantalla, y
                // sin usar: faltaba el `tr`.
                egui::RichText::new(i18n::tr(
                    "Los dos trabajos corren solos por vencimiento — también si el programa \
                     estuvo cerrado cuando tocaba. Esto es para no esperar al plazo.",
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::faint()),
            );
            ui.add_space(6.0);
            if let Some(info) = &self.mant_info {
                for (job, ultima, racha) in info {
                    let (titulo, cada, boton, explica) = match *job {
                        lucy_core::maintenance::CONSOLIDAR => (
                            "Consolidación",
                            lucy_core::maintenance::CADA_CONSOLIDAR,
                            "Consolidar ahora",
                            "funde memorias que dicen lo mismo; nada se borra",
                        ),
                        // EXPLÍCITO Y NO POR DESCARTE. Esta rama era el `_`, y con
                        // dos trabajos daba igual; con tres, la poda habría salido
                        // rotulada «Reflexión» y con el plazo de los insights, sin
                        // que nada fallara. Un `match` por descarte sobre una lista
                        // que crece es una etiqueta equivocada esperando su turno.
                        lucy_core::maintenance::PODA => (
                            "Poda",
                            lucy_core::maintenance::CADA_PODA,
                            "Podar ahora",
                            "quita lo vencido: un año de auditoría, tres meses de avisos ya vistos",
                        ),
                        _ => (
                            "Reflexión",
                            lucy_core::maintenance::CADA_INSIGHTS,
                            "Reflexionar ahora",
                            "busca patrones entre memorias con más de cinco días",
                        ),
                    };
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        // ── LOS DOS ANCHOS, ANTES DE DIBUJAR NADA ───────────────
                        //
                        // Esto era un `ui.horizontal` con las dos etiquetas y luego
                        // el botón por `right_to_left`, que es EXACTAMENTE el reparto
                        // que `fila` documenta como roto: un `Label` dentro de un
                        // `horizontal` hereda «no envolver», así que se extiende por
                        // encima del ancho disponible y el botón se queda sin sitio.
                        // Allí se midió: la fila empezaba setenta y seis píxeles
                        // fuera del panel y las etiquetas salían cortadas por delante.
                        //
                        // Aquí no se había arreglado porque `fila` no pasa por esta
                        // pantalla — tiene su propio marco y su propia altura.
                        //
                        // Y AGUANTA LOS CINCO IDIOMAS. «funde memorias que dicen lo
                        // mismo; nada se borra» son 46 caracteres en español y 68 en
                        // alemán; «Consolidar ahora» pasa a «Jetzt konsolidieren».
                        // Con el reparto de antes, el idioma decidía si el botón
                        // cabía.
                        //
                        // Quien cede es el texto, que envuelve sin perder nada. Un
                        // botón encogido deja de poder pulsarse.
                        let total = ui.available_width();
                        let w_texto = ancho_texto_mant(total);
                        let alto = theme::H_MD;
                        ui.allocate_ui_with_layout(
                            egui::vec2(total, alto),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_height(alto);
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(w_texto, alto),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.set_max_width(w_texto);
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(
                                            egui::RichText::new(i18n::tr(titulo)).strong().family(theme::familia(theme::Peso::Fuerte)),
                                        );
                                        ui.label(
                                            egui::RichText::new(i18n::tr(explica))
                                                .size(theme::FS_FOOTNOTE)
                                                .color(theme::faint()),
                                        );
                                    },
                                );
                                ui.add_space(GAP);
                                // POR `right`, no por un reparto propio: la nota de
                                // `fila` dice que un `set_max_width` dentro del
                                // reparto de derecha a izquierda mueve el borde desde
                                // el que ese reparto cuenta, y los controles dejan de
                                // llegar a su lado.
                                right(ui, alto, |ui| {
                                    if ui
                                        .add_enabled(
                                            !corriendo,
                                            egui::Button::new(i18n::tr(if corriendo {
                                                "Corriendo…"
                                            } else {
                                                boton
                                            })),
                                        )
                                        .clicked()
                                    {
                                        forzar = Some(job);
                                    }
                                });
                            },
                        );
                        match ultima {
                            None => {
                                ui.label(
                                    egui::RichText::new(i18n::tr(
                                        "Nunca ha corrido en esta base — correrá en la próxima \
                                         comprobación.",
                                    ))
                                    .small()
                                    .color(theme::amber()),
                                );
                            }
                            Some((cuando, nota)) => {
                                let faltan = (cuando + cada) - ahora_epoch();
                                ui.label(
                                    egui::RichText::new(i18n::trf(
                                        "Última vez {cuando} · {plazo}",
                                        &[
                                            ("cuando", &rel_time(*cuando)),
                                            (
                                                "plazo",
                                                &if faltan <= 0 {
                                                    i18n::tr(
                                                        "vencido: correrá en la próxima comprobación",
                                                    )
                                                    .to_string()
                                                } else {
                                                    i18n::trf(
                                                        "próxima en {plazo}",
                                                        &[("plazo", &dentro_de(faltan))],
                                                    )
                                                },
                                            ),
                                        ],
                                    ))
                                    .small()
                                    .weak(),
                                );
                                if !nota.is_empty() {
                                    ui.label(
                                        egui::RichText::new(nota_en_palabras(nota))
                                            .small()
                                            .color(theme::txt3()),
                                    );
                                }
                            }
                        }
                        // LA SERIE, QUE ES LO QUE LA NOTA SUELTA NO PUEDE DECIR.
                        // «0 elegibles · corpus demasiado pequeño» se lee igual si
                        // pasó ayer que si lleva pasando un mes, y son dos
                        // diagnósticos opuestos: el primero no es nada, el segundo
                        // dice que los umbrales del agrupado están mal calibrados
                        // para este corpus y que la reflexión lleva semanas
                        // gastando llamadas a Ollama para no producir nada.
                        //
                        // Desde TRES: una o dos pasadas en blanco son ruido normal
                        // —hay días sin memorias nuevas— y avisar de eso enseñaría a
                        // ignorar el aviso.
                        let (veces, desde) = *racha;
                        if veces >= 3 {
                            ui.label(
                                egui::RichText::new(i18n::trf(
                                    "Lleva {n} pasadas sin sacar nada, desde {cuando}",
                                    &[("n", &veces.to_string()), ("cuando", &rel_time(desde))],
                                ))
                                .small()
                                .color(theme::amber()),
                            )
                            .on_hover_text(i18n::tr(
                                "Una pasada en blanco no dice nada; muchas seguidas sí. Suele \
                                 significar que el corpus no da para agrupar todavía, o que los \
                                 umbrales de parecido están puestos para otro tamaño de corpus.",
                            ));
                        }
                    });
                    ui.add_space(4.0);
                }
            }
        });
        if let Some(job) = forzar {
            let stop = self.mant_stop.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let nota = lucy_core::maintenance::corre(job, &stop);
                let mut t = lucy_core::maintenance::Tanda::default();
                // Por NOMBRE y no por descarte, por lo mismo que el rótulo de
                // arriba: con dos trabajos un `else` acertaba siempre, y con tres
                // la poda forzada a mano se reportaba como una reflexión.
                match job {
                    lucy_core::maintenance::CONSOLIDAR => t.consolidado = Some(nota),
                    lucy_core::maintenance::PODA => t.podado = Some(nota),
                    _ => t.reflexionado = Some(nota),
                }
                let _ = tx.send(t);
            });
            // El mismo canal que la tanda automática: la nota llega por
            // `pump_mantenimiento`, que la anota en el Trace y refresca esta
            // pestaña.
            self.mant_rx = Some(rx);
        }
    }

    /// «La memoria en disco»: cuánto hay de cada cosa, la copia de seguridad y
    /// las purgas.
    ///
    /// VIVÍA EN CONFIGURACIÓN, y aquí es donde se consolida, se poda y se
    /// reflexiona sobre la misma base: lo que decide qué borrar estaba en una
    /// pantalla y lo que cuenta cuánto hay, en otra. Se mudó entera, con la ruta
    /// de la base que estaba en «Este equipo».
    ///
    /// ES LA ÚNICA PESTAÑA QUE LEE LA BASE AL PINTARSE —el recuento y los sin
    /// vector, una vez por visita: `recuento` en `None` es «hay que contar»—. Al
    /// entrar en Mantenimiento se pone a `None`, ver `memoria` en `main.rs`.
    pub(crate) fn mem_en_disco(&mut self, ui: &mut egui::Ui) {
        // TODA LA MEMORIA DE LUCY VIVE EN UN FICHERO, y la pantalla de ajustes
        // enseñaba su ruta y nada más. Enseñar dónde está algo irreemplazable
        // sin ofrecer copiarlo es dar media instrucción.
        if self.recuento.is_none() {
            if let Some(p) = db_path() {
                self.recuento = Some(lucy_core::upkeep::recuento(&p));
                self.sin_vector = lucy_core::upkeep::sin_vector(upkeep::Clase::Trozo);
                self.sin_vector_mem = lucy_core::upkeep::sin_vector(upkeep::Clase::Memoria);
            }
        }
        let r = self.recuento.clone().unwrap_or_default();
        let armada = self.purga_armada;
        let reembebiendo = self.reembeber_rx.is_some();
        let sin_vec = self.sin_vector;
        let sin_vec_mem = self.sin_vector_mem;
        let mut copiar = false;
        let mut recargar = false;
        let mut reembeber: Option<upkeep::Clase> = None;
        let mut purgar: Option<lucy_core::upkeep::Purga> = None;
        let mut copiar_ruta = false;
        let db = db_path().map(|p| p.display().to_string()).unwrap_or_default();
        let col = ui.available_width();
        panel(
            ui,
            col,
            icons::Icon::Database,
            "La memoria en disco",
            |ui| {
                let mb = r.bytes as f64 / 1_048_576.0;
                insignia(ui, &format!("{mb:.1} MB"), true);
            },
            |ui| {
                // El recuento por tipo es lo que convierte «ocupa 7 MB» en
                // «casi todo es un PDF que ingeriste en abril» — que es una
                // frase sobre la que se puede decidir algo.
                for (etiqueta, n, explica) in [
                    ("Memorias", r.memorias, "hechos que Lucy recuerda"),
                    ("· de ellas, automáticas", r.automaticas, "escritas al cerrar un turno"),
                    ("· fijadas", r.fijadas, "entran en todos los prompts"),
                    ("Cristales", r.cristales, "sesiones destiladas"),
                    ("Patrones", r.patrones, "lo que se repite entre memorias"),
                    ("Trozos de documento", r.trozos, "de los manuales ingeridos"),
                    ("Retiradas", r.retiradas, "fundidas por la consolidación; ya no se leen"),
                ] {
                    fila(ui, etiqueta, Some(explica), false, |ui| {
                        ui.label(
                            egui::RichText::new(n.to_string())
                                .size(theme::FS_FOOTNOTE)
                                .monospace()
                                .color(if n == 0 { theme::faint() } else { theme::txt2() }),
                        );
                    });
                }
                // Sin vector: solo se encuentran por palabras. Cada fila aparece
                // únicamente cuando hay algo que arreglar — una fila fija que
                // dice «0» todos los días es ruido que se deja de leer, y el día
                // que ponga «6» tampoco se leerá.
                //
                // Y SON DOS FILAS, no una suma. Rehacer los vectores de 797
                // trozos de PDF y de 6 memorias son dos trabajos de duración muy
                // distinta, y quien pulsa tiene derecho a saber en cuál se está
                // metiendo. Sumarlos daría un botón que a veces tarda un segundo
                // y a veces varios minutos, sin nada que lo anticipe.
                for (clase, n, etiqueta, explica) in [
                    (
                        upkeep::Clase::Memoria,
                        sin_vec_mem,
                        "Memorias sin vector",
                        "solo se encuentran por palabras — pasó si Ollama estaba caído al guardarlas",
                    ),
                    (
                        upkeep::Clase::Trozo,
                        sin_vec,
                        "Trozos sin vector",
                        "solo se encuentran por palabras — pasó si Ollama estaba caído al ingerir",
                    ),
                ] {
                    if n == 0 {
                        continue;
                    }
                    fila(ui, etiqueta, Some(explica), false, |ui| {
                        if ui
                            .add_enabled(
                                !reembebiendo,
                                egui::Button::new(i18n::tr(if reembebiendo {
                                    "Rehaciendo…"
                                } else {
                                    "Rehacer"
                                }))
                                .small().min_size(egui::vec2(0.0, theme::H_SM)),
                            )
                            .clicked()
                        {
                            reembeber = Some(clase);
                        }
                        ui.add_space(6.0);
                        insignia(ui, &n.to_string(), false);
                    });
                }
                // LA RUTA, AL LADO DE LA COPIA: es el fichero que la copia
                // copia. Vivía en «Este equipo», en otra pantalla.
                fila(ui, "Base de datos", None, false, |ui| {
                    copiar_ruta = ghost_icon(ui, icons::Icon::Copy)
                        .on_hover_text(i18n::tr("Copiar la ruta"))
                        .clicked();
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&db)
                                .size(theme::FS_CAPTION)
                                .monospace()
                                .color(theme::txt3()),
                        )
                        .truncate(),
                    );
                });
                fila(ui, "Copia de seguridad", Some("consistente, aunque Lucy esté escribiendo"), false, |ui| {
                    copiar = ui.add(egui::Button::new(i18n::tr("Guardar copia…")).small().min_size(egui::vec2(0.0, theme::H_SM))).clicked();
                });
                // LA ETIQUETA ESTABA VACÍA, y la banda se pintaba igual: `fila`
                // mide 50 px cuando hay subtítulo (ver su `base` en `main.rs`),
                // así que eran cincuenta píxeles de alto sin una sola palabra en
                // la mitad izquierda. El nombre va en singular y en sustantivo
                // como el de la fila de encima —«Copia de seguridad»—, que es la
                // otra acción de este panel.
                fila(ui, "Recuento", Some("vuelve a contar lo de arriba"), true, |ui| {
                    recargar = ui.add(egui::Button::new(i18n::tr("↻ Recontar")).small().min_size(egui::vec2(0.0, theme::H_SM))).clicked();
                });
                // ── purgas ───────────────────────────────────────────────────
                //
                // EN DOS TIEMPOS Y DICIENDO QUÉ SE PIERDE. «Se borrarán 14
                // filas» no permite decidir; lo que hace falta saber es qué deja
                // de poder hacerse después.
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(i18n::tr("Quitar en lote"))
                        .size(theme::FS_FOOTNOTE)
                        .color(theme::faint()),
                );
                ui.add_space(4.0);
                for (p, nombre, n) in [
                    (lucy_core::upkeep::Purga::Retiradas, "Retiradas", r.retiradas),
                    (lucy_core::upkeep::Purga::Automaticas, "Memorias automáticas", r.automaticas),
                    (lucy_core::upkeep::Purga::Documentos, "Documentos ingeridos", r.documentos),
                ] {
                    let lista = armada == Some(p);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                n > 0,
                                egui::Button::new(
                                    egui::RichText::new(if lista {
                                        i18n::trf(
                                            "¿Borrar {nombre}?",
                                            &[("nombre", i18n::tr(nombre))],
                                        )
                                    } else {
                                        i18n::tr(nombre).to_string()
                                    })
                                    .size(theme::FS_FOOTNOTE)
                                    .color(if lista { theme::red() } else { theme::txt3() }),
                                )
                                .small().min_size(egui::vec2(0.0, theme::H_SM)),
                            )
                            .on_hover_text(p.describe(&r))
                            .clicked()
                        {
                            purgar = Some(p);
                        }
                        ui.label(
                            egui::RichText::new(format!("{n}"))
                                .size(theme::FS_CAPTION)
                                .color(theme::faint()),
                        );
                    });
                    if lista {
                        ui.label(
                            egui::RichText::new(p.describe(&r))
                                .size(theme::FS_CAPTION)
                                .color(theme::amber()),
                        );
                    }
                }
                if !self.upkeep_msg.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(&self.upkeep_msg)
                            .size(theme::FS_FOOTNOTE)
                            .color(theme::txt3()),
                    );
                }
            },
        );
        if copiar_ruta {
            ui.ctx().copy_text(db.clone());
        }
        if recargar {
            self.recuento = None;
        }
        if let Some(clase) = reembeber {
            let (tx, rx) = std::sync::mpsc::channel();
            let stop = self.mant_stop.clone();
            std::thread::spawn(move || {
                let _ = tx.send(lucy_core::upkeep::reembeber(clase, &stop));
            });
            self.reembeber_rx = Some(rx);
            self.upkeep_msg = i18n::tr("Rehaciendo los vectores que faltaban…").into();
        }
        if copiar {
            // El diálogo del sistema es modal: bloquea mientras está abierto, y
            // lo abre un clic — no pasa solo.
            if let Some(d) = rfd::FileDialog::new()
                .set_title(i18n::tr("Dónde guardar la copia"))
                .set_file_name(format!("lucy-{}.db", ahora_epoch()))
                .add_filter(i18n::tr("Base de datos"), &["db"])
                .save_file()
            {
                self.upkeep_msg = match lucy_core::upkeep::backup(&d) {
                    Ok(b) => format!(
                        "Copia guardada: {:.1} MB en {}",
                        b as f64 / 1_048_576.0,
                        d.display()
                    ),
                    Err(e) => e,
                };
            }
        }
        if let Some(p) = purgar {
            if armada == Some(p) {
                self.purga_armada = None;
                self.upkeep_msg = match lucy_core::upkeep::purga(p) {
                    Ok(n) => format!("{n} filas quitadas."),
                    Err(e) => e,
                };
                self.recuento = None;
                self.sin_vector = lucy_core::upkeep::sin_vector(upkeep::Clase::Trozo);
                self.sin_vector_mem = lucy_core::upkeep::sin_vector(upkeep::Clase::Memoria);
                self.mems = load_memories();
            } else {
                self.purga_armada = Some(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::las_ocho_vistas::pinta_con;

    /// El centro de la ventana del operador: 1707×1019 lógicos, menos la barra
    /// de 36, el lateral de 248 y Lucy acoplada a 384.
    const ANCHO: f32 = 1075.0;
    const ALTO: f32 = 983.0;

    type Textos = Vec<(String, egui::Rect, egui::Rect)>;

    /// Unas memorias que imitan las de la máquina del operador el 22-nov, con
    /// las proporciones que midió el estudio de la fase 3 sobre una copia de su
    /// base: 105 vivas; 72 de turno («auto»), de las que unas 31 empiezan por
    /// «Se ejecutó:»; 16 «Sesión:» y 17 «Lección:»; 88 títulos distintos, con
    /// 14 grupos repetidos que suman 31; y 14 usadas en los últimos 7 días.
    ///
    /// FABRICADAS Y NO COPIADAS: ninguna prueba puede leer la base del operador,
    /// y lo que se mide es la forma de la pantalla, no estas frases.
    ///
    /// Devuelve las memorias de la más nueva a la más vieja —el orden de
    /// `navegar_memorias`— y lo que diría `memories::usadas_desde` de la última
    /// semana: (id, último uso, veces).
    pub(crate) fn como_las_de_la_maquina(ahora: i64) -> (Vec<AgentMemory>, Vec<(i64, i64, i64)>) {
        // Los 14 títulos que se repiten: 11 dos veces y 3 tres veces.
        let repetidos = [
            "verifrica si mi sistema tiene actualizaciones pendientes",
            "revisa los servicios que no arrancaron",
            "cuanto espacio libre queda en C:",
            "mira el visor de eventos de sistema",
            "por que va lento el equipo",
            "comprueba el estado de la imagen de windows",
            "lista los programas que arrancan con windows",
            "que puertos estan a la escucha",
            "revisa la cola de impresion",
            "dime la version de windows",
            "Get-Service | Where-Object Status -eq Stopped",
            "comprueba si el antivirus esta al dia",
            "revisa el uso de memoria",
            "que tareas programadas fallaron",
        ];
        let verbos = ["revisa", "mira", "dime", "comprueba", "lista", "explica", "busca"];
        let cosas = [
            "los certificados del equipo",
            "los usuarios locales",
            "la configuración de red",
            "los discos y su salud",
            "las directivas aplicadas",
            "los controladores con problemas",
        ];
        let mut sueltos: Vec<String> = Vec::new();
        for c in cosas {
            for v in verbos {
                sueltos.push(format!("{v} {c}"));
            }
        }
        sueltos.truncate(41);
        let comandos = [
            "Get-Service | Where-Object {$_.StartType -eq 'Automatic' -and $_.Status -ne 'Running'}",
            "dism /online /cleanup-image /scanhealth",
            "Get-PSDrive -PSProvider FileSystem | Select-Object Name,Used,Free",
            "Get-HotFix | Sort-Object InstalledOn -Descending | Select-Object -First 5",
            "Get-WinEvent -LogName System -MaxEvents 20 | Where-Object Level -le 2",
        ];
        let respuestas = [
            "**Servicios detenidos**: hay 3 automáticos parados. El más importante es `Spooler`.\n\n- Spooler\n- wuauserv",
            "## Resultado\nEl almacén de componentes está **sano** y no hace falta repararlo.",
            "Tienes `16 GB` de RAM y el uso ronda el 62 %. No hace falta ampliar.",
            "La unidad C: tiene **41 GB** libres de 476.amp;nbsp;Sobra sitio para las actualizaciones.",
            "No hay nada pendiente. La última actualización se instaló hace tres días.",
        ];
        // Las de turno, con las repetidas juntas: la misma pregunta hecha dos
        // veces seguidas, que es como salen en la base.
        let mut de_turno: Vec<(String, String)> = Vec::new();
        let mut j = 0usize;
        let cuerpo = |j: usize| -> String {
            let r = respuestas[j % respuestas.len()];
            if j % 9 < 4 {
                let mut c = String::from("Se ejecutó:\n");
                c.push_str(&format!("- {}\n", comandos[j % comandos.len()]));
                if j % 2 == 0 {
                    c.push_str(&format!("- {}  (con error)\n", comandos[(j + 1) % comandos.len()]));
                }
                c.push('\n');
                c.push_str(r);
                c
            } else {
                r.to_string()
            }
        };
        let mut sueltos_it = sueltos.into_iter();
        for (n, t) in repetidos.iter().enumerate() {
            let veces = if n < 11 { 2 } else { 3 };
            for _ in 0..veces {
                de_turno.push((t.to_string(), cuerpo(j)));
                j += 1;
            }
            // Entre grupo y grupo, unas sueltas: 41 repartidas en 14 huecos.
            for _ in 0..3 {
                if let Some(s) = sueltos_it.next() {
                    de_turno.push((s, cuerpo(j)));
                    j += 1;
                }
            }
        }
        for s in sueltos_it {
            de_turno.push((s, cuerpo(j)));
            j += 1;
        }
        assert_eq!(de_turno.len(), 72);
        let mut destiladas: Vec<(String, String, &str)> = Vec::new();
        for k in 0..17 {
            destiladas.push((
                format!("Lección: {}", [
                    "Vaciar la carpeta PRINTERS exige parar el spooler antes",
                    "Un disco por encima del noventa por ciento tira el servicio",
                    "Renovar el certificado de WinRM antes de que caduque",
                    "El relay SMTP rechaza los mensajes sin registro SPF",
                ][k % 4].to_string() + &format!(" ({k})")),
                "Lo que se aprendió en la sesión, dicho en una frase.".to_string(),
                r#"["crystal","leccion"]"#,
            ));
        }
        for k in 0..16 {
            destiladas.push((
                format!("Sesión: Se revisaron los servicios y el disco del equipo ({k})"),
                "Se miraron los servicios caídos, se reinició el spooler y se liberó sitio en C:.".to_string(),
                r#"["crystal","sesion"]"#,
            ));
        }
        // Se intercalan: una destilada de cada tres a partir de la quinta, para
        // que las cuatro primeras sean dos pares repetidos, como en la máquina.
        let mut v: Vec<AgentMemory> = Vec::new();
        let (mut a, mut d) = (de_turno.into_iter(), destiladas.into_iter());
        for i in 0..105usize {
            let toca_destilada = i >= 4 && (i - 4) % 3 == 2;
            let (title, content, tags) = match (toca_destilada, d.len() > 0, a.len() > 0) {
                (true, true, _) | (_, true, false) => {
                    let (t, c, g) = d.next().unwrap();
                    (t, c, g.to_string())
                }
                _ => {
                    let (t, c) = a.next().unwrap();
                    (t, c, r#"["auto"]"#.to_string())
                }
            };
            v.push(AgentMemory {
                id: 930 - i as i64,
                session_id: String::new(),
                title,
                content,
                tags,
                files: "[]".into(),
                importance: if i % 17 == 0 { 3 } else if i % 7 == 3 { 1 } else { 2 },
                created_at: ahora - (i as i64) * 5 * 3600 - 1800,
            });
        }
        let usadas: Vec<(i64, i64, i64)> = [0usize, 2, 5, 7, 9, 12, 15, 20, 25, 31, 40, 52, 64, 80]
            .iter()
            .enumerate()
            .map(|(k, &i)| (v[i].id, ahora - (k as i64) * 9 * 3600 - 600, 15 - k as i64))
            .collect();
        (v, usadas)
    }

    /// Lo que cae dentro de la ventana Y de su recorte.
    ///
    /// LAS DOS COSAS, porque `tag_chip` pinta con su propio recorte —el de la
    /// cápsula— y egui no descarta ese texto aunque quede debajo del pliegue: el
    /// estudio contó 196 formas donde a la vista había 62.
    fn a_la_vista(t: &Textos) -> Vec<&str> {
        let pantalla = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ANCHO, ALTO));
        t.iter()
            .filter(|(_, r, clip)| {
                let dentro = clip.intersect(*r);
                dentro.width() > 0.0 && dentro.height() > 0.0 && pantalla.intersects(*r)
            })
            .map(|(s, _, _)| s.as_str())
            .collect()
    }

    /// Lo que solo entiende quien conoce la base: los nombres de sus tablas, los
    /// ids, las etiquetas, los puntos de importancia, y el contenido tal como se
    /// guarda —markdown sin pintar y comandos volcados—.
    fn es_de_la_base(s: &str) -> bool {
        let t = s.trim();
        let id = t.strip_prefix('#').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        id || [
            "Núcleo", "Cristales", "Patrones", "Principios", "○", "●", "●●", "●●●", "⬆ núcleo", "auto",
            "crystal", "sesion", "leccion",
        ]
        .contains(&t)
            || t.starts_with("Se ejecutó")
            || t.contains("**")
            || t.contains('`')
            || t.contains("amp;")
            || t.starts_with("## ")
            || t.contains("Where-Object")
            || t.contains("Get-")
            || t.contains("dism ")
    }

    /// Los títulos que puede llevar una memoria en pantalla: el suyo, y sin el
    /// prefijo de las destiladas.
    fn titulos(v: &[AgentMemory]) -> std::collections::HashSet<String> {
        let mut s = std::collections::HashSet::new();
        for m in v {
            s.insert(m.title.clone());
            for p in ["Lección: ", "Sesión: "] {
                if let Some(t) = m.title.strip_prefix(p) {
                    s.insert(t.to_string());
                }
            }
        }
        s
    }

    /// Pinta Memoria con esas memorias, sin animaciones.
    ///
    /// SIN MOVIMIENTO Y CON SU CERROJO. Con las animaciones encendidas, el
    /// arnés pinta una sola tarjeta: `entrada_lista` parte del tiempo del primer
    /// fotograma y las dos pasadas tienen el mismo, así que todas salen con
    /// opacidad cero (medido en el estudio: 1 tarjeta con animación, 105 sin
    /// ella). Y el interruptor es un global del proceso.
    fn pinta_la_memoria(alto: f32, prepara: impl FnOnce(&mut App)) -> Textos {
        let _g = crate::layout::turno_del_movimiento();
        set_motion(false);
        let t = pinta_con(View::Memoria, ANCHO, alto, prepara);
        set_motion(true);
        t
    }

    /// INSTRUMENTO. La métrica del estudio de la fase 3: qué ve el operador al
    /// abrir Memoria, a 1075×983 y con memorias como las suyas.
    #[test]
    #[ignore]
    fn cuanto_se_lee_al_abrir_la_memoria() {
        let ahora = ahora_epoch();
        let (mems, _usadas) = como_las_de_la_maquina(ahora);
        let tit = titulos(&mems);
        let m2 = mems.clone();
        let t = pinta_la_memoria(ALTO, move |a| {
            a.mems = Ok(m2);
        });
        let vis = a_la_vista(&t);
        let de_titulo: Vec<&&str> = vis.iter().filter(|s| tit.contains(**s)).collect();
        let mut distintos: Vec<&&str> = de_titulo.clone();
        distintos.sort();
        distintos.dedup();
        let base: Vec<&&str> = vis.iter().filter(|s| es_de_la_base(s)).collect();
        let vacias = vis.iter().filter(|s| s.trim().is_empty()).count();
        let pestanas = [
            "Memorias", "Núcleo", "Cristales", "Patrones", "Documentos", "Principios", "Mantenimiento",
            "Lo que recuerda", "Resúmenes",
        ];
        let n_pestanas = vis.iter().filter(|s| pestanas.contains(*s)).count();
        let ejecuto = mems.iter().filter(|m| m.content.starts_with("Se ejecutó")).count();
        println!();
        println!("  datos: {} memorias, {} con «Se ejecutó»", mems.len(), ejecuto);
        println!("  formas de texto a la vista      {:>4}", vis.len());
        println!("  títulos de memoria a la vista   {:>4} ({} distintos)", de_titulo.len(), distintos.len());
        println!("  vocabulario de la base          {:>4}", base.len());
        println!("  formas vacías                   {:>4}", vacias);
        println!("  pestañas                        {:>4}", n_pestanas);
        println!("  de la base: {base:?}");
        println!();
    }
}
