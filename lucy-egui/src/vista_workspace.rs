//! Espacio de trabajo: pestanas, forks y su estado.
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

impl App {
    /// El panel derecho: los cuatro carriles del agente.
    /// El botón de plegar el carril. Devuelve `true` si se ha pulsado.
    ///
    /// A LA IZQUIERDA DEL TODO Y ARRIBA, pegado al borde que separa el carril de
    /// la conversación: es donde está la mano después de leer el plan, y es el
    /// lado por el que el panel se va a ir.
    pub(crate) fn ws_cabecera_plegar(&mut self, ui: &mut egui::Ui) -> bool {
        let mut pulsado = false;
        let ancho = ui.available_width();
        ui.allocate_ui_with_layout(
            egui::vec2(ancho, 0.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let (r, resp) =
                    ui.allocate_exact_size(egui::vec2(theme::H_MD, theme::H_MD), egui::Sense::click());
                let c = if resp.hovered() { theme::txt() } else { theme::faint() };
                // APUNTA A DONDE SE VA EL CARRIL. Llevaba el chevrón de ABAJO
                // mientras el panel se pliega hacia la DERECHA: una flecha que
                // señala un sitio y hace otra cosa promete un desplegable, y lo
                // que hace es llevarse medio panel.
                icons::draw(ui.painter(), icons::Icon::ChevronRight, r.center(), 13.0, c);
                if resp
                    .on_hover_text(i18n::tr("Plegar el carril — vuelve con el botón de la cabecera"))
                    .clicked()
                {
                    pulsado = true;
                }
            },
        );
        pulsado
    }

    pub(crate) fn ws_plan(&mut self, ui: &mut egui::Ui) {
        use lucy_core::agent::{ForkStatus, StepStatus};
        use lucy_core::elevate::Elevation;
        // Se consulta una vez por sesión y se cachea dentro.
        let elev = lucy_core::elevate::state();
        let busy = self.exec_rx.is_some();
        // Los pasos que corrieron en este equipo y murieron por permisos. Se mira
        // la SALIDA real y no se adivina por el texto del comando: `Start-Service`
        // funciona sin elevar en muchos servicios y falla en otros. Y POR PASO, no
        // por el texto: ver `ChatTab::denegados_aqui`.
        let denegado: Vec<String> = self.tabs[self.tab].denegados_aqui.clone();
        // LO QUE YA FALLÓ AQUÍ ANTES. Se resuelve fuera del bucle porque dentro
        // `self` está prestado, y se cachea porque esto se repinta sesenta veces
        // por segundo. Solo los pendientes: en uno que ya corrió, el resultado
        // de verdad está a la vista y un historial al lado sobra.
        let pendientes: Vec<(String, String)> = self.tabs[self.tab]
            .ws
            .plan
            .iter()
            .filter(|s| s.status == StepStatus::Pending)
            .map(|s| (s.detail.clone(), s.host.clone()))
            .collect();
        for (cmd, host) in pendientes {
            let clave = format!("{host}\u{1}{cmd}");
            // `entry` y no `contains_key` + `insert`: son dos búsquedas en el
            // mapa por cada paso pendiente y en cada fotograma. La consulta solo
            // corre cuando la clave falta, igual que antes.
            self.fallos.entry(clave).or_insert_with(|| {
                lucy_core::audit::fallos_recientes(&cmd, &host, lucy_core::audit::DIAS_FALLOS)
                    .unwrap_or(0)
            });
        }
        // ── APROBAR UN TRAMO, NO UN PASO ────────────────────────────────────
        //
        // Lo que faltaba entre «un clic por paso» y «el automático lo lanza todo».
        // El botón va ARRIBA del plan y no en una fila: lo que se aprueba son
        // varios pasos, así que no pertenece a ninguno.
        //
        // Y dice CUÁNTOS y DÓNDE PARA. «Aprobar estos 3 y parar» con el motivo del
        // corte debajo es una decisión que se puede tomar leyendo; sin el motivo,
        // el operador no sabe si la cadena se acaba o se detiene, que es
        // exactamente lo que vino a preguntar.
        let tramo = tramo_aprobable(&self.tabs[self.tab].ws.plan);
        let sin_visto = tramo
            .ids
            .iter()
            .filter(|id| {
                self.tabs[self.tab]
                    .ws
                    .plan
                    .iter()
                    .any(|s| s.id == **id && !s.aprobado)
            })
            .count();
        // DESDE DOS. Con uno, su propio botón ya hace eso y mejor.
        if tramo.ids.len() >= 2 && sin_visto > 0 {
            let b = egui::Button::new(
                egui::RichText::new(i18n::trf(
                    "▸ Aprobar estos {n} y parar",
                    &[("n", &tramo.ids.len().to_string())],
                ))
                .size(theme::FS_FOOTNOTE)
                .color(theme::acc()),
            )
            .fill(theme::bg3())
            .stroke(egui::Stroke::new(1.0_f32, theme::acc().linear_multiply(0.4)))
            .rounding(egui::Rounding::same(theme::R_XS))
            .min_size(egui::vec2(0.0, 22.0));
            // SIN `busy`: aprobar no lanza nada. Con un comando en vuelo la cola
            // arranca en cuanto el carril se libera —ver `reintentar_auto`—, y
            // deshabilitar el botón mientras corre el primero obligaría a esperar
            // para decir algo que ya se ha decidido.
            if ui
                .add(b)
                .on_hover_text(i18n::tr(
                    // EN UNA SOLA LÍNEA. Partida con la continuación de Rust, el
                    // rascador de la guardia de i18n la lee cortada y con la sangría
                    // dentro, mientras `tr` recibe en ejecución la frase unida: en la
                    // tabla acabaría una clave que nunca se busca.
                    "Corren uno tras otro, sin más clics, y la cadena para en el siguiente",
                ))
                .clicked()
            {
                let n = self.tabs[self.tab].ws.plan_aprueba(&tramo.ids);
                self.tabs[self.tab].ws.trace_push(lucy_core::agent::TraceEntry {
                    phase: "info".into(),
                    label: i18n::tr("Tramo aprobado").into(),
                    detail: i18n::trf(
                        "{n} pasos corren seguidos sin otro clic.",
                        &[("n", &n.to_string())],
                    ),
                    ..Default::default()
                });
            }
            if let Some(motivo) = &tramo.corte {
                // ETIQUETA SUELTA, NO UN `row`, y van tres veces con el mismo
                // tropiezo: una fila de altura fija es un `left_to_right`, donde
                // la etiqueta no reflowa. El motivo acotado a 60 caracteres mide
                // 384 px con el rótulo delante —medido—, y el carril más estrecho son 252.
                // Sin icono a propósito: el ámbar ya dice que es un aviso y el
                // escudo obligaba a la fila horizontal que no cabía.
                ui.label(
                    egui::RichText::new(i18n::trf(
                        "Para antes del siguiente: {motivo}",
                        &[("motivo", &recorta_visual(motivo, 60))],
                    ))
                    .size(theme::FS_CAPTION)
                    .color(theme::amber()),
                );
            }
            ui.add_space(4.0);
        }

        // `(id, comando, elevado)`. Se llama `lanzar` y no `aprobado` desde que
        // existe el campo `PlanStep::aprobado`: son dos cosas distintas —esto es
        // «corre ahora», y el campo es «puede correr sin otro clic»— y el mismo
        // nombre para las dos haría que una lectura rápida leyera lo contrario.
        let mut lanzar: Option<(String, String, bool)> = None;
        // El paso al que se le quita el visto bueno, por la misma razón que
        // `lanzar`: dentro del bucle `self` está prestado.
        let mut quitar: Option<String> = None;

        for s in &self.tabs[self.tab].ws.plan {
            let (glyph, col) = match s.status {
                // «HECHO» NO ERA UNA SOLA COSA, y el mismo tic verde lo tapaba:
                // un paso que salió con cero y cuya comprobación dice que nada se
                // movió no puede pintarse igual que uno verificado. Ver
                // `lucy_core::verify`.
                StepStatus::Done => match &s.efecto {
                    lucy_core::verify::Efecto::SinCambio => ("=", theme::amber()),
                    lucy_core::verify::Efecto::NoComprobable(_) => ("✓", theme::amber()),
                    _ => ("✓", theme::acc()),
                },
                StepStatus::Running => ("▸", theme::acc()),
                StepStatus::Error => ("✕", theme::red()),
                // EN COLA NO ES PENDIENTE. Un círculo apagado dice «esto espera
                // a que alguien decida» y un paso aprobado ya está decidido: lo
                // que espera es su turno. Con el mismo glifo, el operador que
                // acaba de aprobar tres no ve que haya pasado nada.
                StepStatus::Pending if s.aprobado => ("◉", theme::acc()),
                StepStatus::Pending => ("○", theme::disabled()),
            };
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(egui::RichText::new(glyph).size(12.0).color(col));
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&s.label)
                            .size(theme::FS_BODY)
                            .color(if s.status == StepStatus::Pending {
                                theme::txt3()
                            } else {
                                theme::txt()
                            }),
                    );
                    // ── POR QUÉ ESTE PASO, ENTRE LA ETIQUETA Y EL COMANDO ──
                    //
                    // ARRIBA DEL COMANDO Y NO DEBAJO, y el sitio es la decisión.
                    // Debajo está todo lo que ya se midió —el efecto, el motivo
                    // de la pausa, los fallos anteriores— y el botón; una razón
                    // metida ahí se lee como un resultado, y además se lee
                    // DESPUÉS de pulsar, que es cuando ya no sirve. Vale el mismo
                    // argumento que ya está escrito para el aviso de fallos.
                    //
                    // Etiqueta suelta, nunca un `row`: es prosa del modelo, de
                    // largo desconocido. Ver la nota de la frase del efecto —291
                    // px en un carril de 252—. Y en gris neutro, no en ámbar: es
                    // lo que Lucy pretende, no un aviso.
                    if let Some(frase) = frase_porque(&s.porque) {
                        ui.label(
                            egui::RichText::new(&frase)
                                .size(theme::FS_CAPTION)
                                .color(theme::txt3()),
                        )
                        .on_hover_text(&s.porque);
                    }
                    if !s.detail.is_empty() {
                        // El comando ENTERO y en monoespaciada. Es lo que se va
                        // a correr en la máquina, y aprobar algo recortado con
                        // puntos suspensivos no es aprobar nada.
                        ui.label(
                            egui::RichText::new(&s.detail)
                                .size(theme::FS_FOOTNOTE)
                                .monospace()
                                .color(theme::txt2()),
                        );
                    }
                    // QUÉ EFECTO TUVO, PEGADO AL PASO. El glifo de la
                    // izquierda dice que el comando terminó; esta línea dice si el
                    // sistema se movió, y con qué se miró — que es lo que permite
                    // no creérselo.
                    //
                    // ETIQUETA SUELTA Y NO UNA FILA DE ALTURA FIJA, que es lo
                    // que llevaba: `row` monta un `left_to_right`, donde una
                    // etiqueta NO reflowa. Medido en el carril más estrecho que
                    // permite la aplicación —252 px—: 291 px con un comando de 24
                    // caracteres y 1.044 con uno de 200, o sea que se salía
                    // siempre. Así reflowa igual que la línea del comando de
                    // arriba, y cabe: 246 px.
                    if let Some(frase) = frase_efecto(&s.efecto, &s.comprobacion) {
                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new(&frase)
                                .size(theme::FS_CAPTION)
                                .color(match &s.efecto {
                                    lucy_core::verify::Efecto::Verificado => theme::acc(),
                                    _ => theme::amber(),
                                }),
                        );
                    }
                    // Por qué ESTE paso no lo va a dar Lucy sola.
                    //
                    // Sin esta línea, el automático encendido y parado se ve
                    // igual que el automático que todavía no ha empezado: el
                    // operador espera a que siga, y no va a seguir. Decirlo aquí
                    // —pegado al comando, no en el trace— es lo que convierte
                    // una pausa en una decisión que se puede tomar.
                    if let Some(motivo) = &s.needs_human {
                        ui.add_space(3.0);
                        row(ui, 15.0, |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            icons::show(ui, icons::Icon::Shield, 12.0, theme::amber());
                            ui.label(
                                egui::RichText::new(motivo)
                                    .size(theme::FS_CAPTION)
                                    .color(theme::amber()),
                            );
                        });
                    }
                    // ESTO YA FALLÓ AQUÍ. La señal llevaba versiones en disco
                    // —`exit_code` se escribe en cada fila, con índice por fecha
                    // y por equipo— y no la agregaba nadie: el visor enseña una
                    // lista cronológica, que contesta «qué pasó el martes» y no
                    // «esto viene fallando». Así que Lucy podía proponer por
                    // tercera vez un comando que ya había fallado dos, y el
                    // operador aprobarlo sin más pista que su memoria.
                    //
                    // Va DELANTE del botón a propósito: un aviso que aparece
                    // debajo de lo que hay que pulsar se lee después de pulsar.
                    if s.status == StepStatus::Pending {
                        let clave = format!("{}\u{1}{}", s.host, s.detail);
                        if let Some(&n) = self.fallos.get(&clave).filter(|&&n| n > 0) {
                            ui.add_space(3.0);
                            row(ui, 15.0, |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                // El mismo glifo con el que este panel marca un
                                // paso fallido: es literalmente lo que dice.
                                ui.label(
                                    egui::RichText::new("✕")
                                        .size(theme::FS_CAPTION)
                                        .color(theme::red()),
                                );
                                ui.label(
                                    egui::RichText::new(if n == 1 {
                                        i18n::tr("Este mismo comando ya falló aquí una vez").to_string()
                                    } else {
                                        i18n::trf(
                                            "Este mismo comando ya falló aquí {n} veces",
                                            &[("n", &n.to_string())],
                                        )
                                    })
                                    .size(theme::FS_CAPTION)
                                    .color(theme::red()),
                                );
                            });
                        }
                    }
                    // El botón SOLO existe en los pasos pendientes. Con el
                    // automático apagado —que es como viene— nada corre sin que
                    // alguien lo pulse, y esa persona leyendo el comando ERA el
                    // guardrail. Encendido, el guardrail es `lucy_core::guard` y
                    // este botón queda para lo que él manda mirar.
                    // Tras un fallo por permisos se OFRECE la elevación, no antes.
                    // Un UAC que salta sin saber si hace falta enseña a
                    // aceptarlo sin leerlo, y ese hábito es peor que el comando
                    // que se quería correr.
                    //
                    // Y SOLO A UN PASO QUE CORRIÓ: `denegado` casa por el TEXTO
                    // del comando, y un rechazado —el original que «Editar»
                    // sustituye— lleva el mismo texto que el que falló antes.
                    // Ver `corrio_y_fallo`.
                    //
                    // Y SOLO EL PASO QUE FALLÓ, EN ESTE EQUIPO: la elevación es de
                    // esta máquina. Casando por el texto, un remoto denegado y un
                    // local que había fallado por otra causa recibían el botón.
                    if crate::corrio_y_fallo(s) && s.host.is_empty() && denegado.contains(&s.id) {
                        ui.add_space(4.0);
                        match elev {
                            // El único caso en que el botón puede cumplir.
                            Elevation::CanPrompt => {
                                let b = egui::Button::new(
                                    egui::RichText::new(i18n::tr("⇈ Reintentar como administrador"))
                                        .size(theme::FS_FOOTNOTE)
                                        .color(theme::amber()),
                                )
                                .fill(theme::amber_bg())
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    theme::amber().linear_multiply(0.4),
                                ))
                                .rounding(egui::Rounding::same(theme::R_XS))
                                .min_size(egui::vec2(0.0, 22.0));
                                if ui
                                    .add_enabled(!busy, b)
                                    .on_hover_text(i18n::tr("Windows pedirá confirmación (UAC)"))
                                    .clicked()
                                {
                                    lanzar = Some((s.id.clone(), s.detail.clone(), true));
                                }
                            }
                            // Lucy YA manda en esta máquina. Ofrecer elevación
                            // sería una promesa falsa: el reintento fallaría
                            // igual, porque lo que falló no fueron los
                            // permisos. `gpsvc` es el ejemplo — Windows
                            // restringe su control manual hasta al
                            // administrador.
                            Elevation::Already => {
                                ui.label(
                                    egui::RichText::new(
                                        // SIN EL SALTO NI LA SANGRÍA que llevaba
                                        // dentro. El literal estaba partido en
                                        // dos líneas SIN la barra de
                                        // continuación, así que la cadena
                                        // contenía un salto y cuarenta y un
                                        // espacios de verdad: se pintaba con un
                                        // escalón enorme en medio de la frase.
                                        "Lucy ya corre como administrador: esto no es un \
                                         problema de privilegios.",
                                    )
                                    .size(theme::FS_FOOTNOTE)
                                    .color(theme::faint()),
                                );
                            }
                            // Cuenta estándar y consentimiento apagado: no hay
                            // mecanismo que pedir. Decirlo es más útil que un
                            // botón que no puede funcionar.
                            Elevation::Unavailable => {
                                ui.label(
                                    egui::RichText::new(
                                        "Sin privilegios y con UAC desactivado: hay que \
                                         abrir Lucy con una cuenta de administrador.",
                                    )
                                    .size(theme::FS_FOOTNOTE)
                                    .color(theme::amber()),
                                );
                            }
                        }
                    }
                    if s.status == StepStatus::Pending && !s.detail.is_empty() {
                        ui.add_space(4.0);
                        // YA APROBADO: el botón sobra y lo que hace falta es poder
                        // SACARLO. Aprobar varios de golpe sin poder deshacerlo
                        // antes de que corran sería peor que aprobarlos de uno en
                        // uno. Misma forma que el «escrito» de Artefactos.
                        if s.aprobado {
                            row(ui, 20.0, |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    egui::RichText::new(i18n::tr("aprobado — en cola"))
                                        .size(theme::FS_CAPTION)
                                        .color(theme::acc()),
                                );
                                if ui
                                    .add(egui::Button::new(i18n::tr("Quitar")).small().min_size(egui::vec2(0.0, theme::H_SM)))
                                    .on_hover_text(i18n::tr("Sacarlo de la cola; sigue pendiente"))
                                    .clicked()
                                {
                                    quitar = Some(s.id.clone());
                                }
                            });
                        } else {
                            let b = egui::Button::new(
                                egui::RichText::new(i18n::tr("▸ Ejecutar"))
                                    .size(theme::FS_FOOTNOTE)
                                    .color(theme::acc_ink()),
                            )
                            .fill(theme::acc())
                            .stroke(egui::Stroke::NONE)
                            .rounding(egui::Rounding::same(theme::R_XS))
                            .min_size(egui::vec2(0.0, 22.0));
                            if ui
                                .add_enabled(!busy, b)
                                .on_hover_text(i18n::tr("Correr este comando en este equipo"))
                                .clicked()
                            {
                                lanzar = Some((s.id.clone(), s.detail.clone(), false));
                            }
                        }
                    }
                });
            });
        }
        if let Some(id) = quitar {
            self.tabs[self.tab].ws.plan_quita_visto(&id);
        }
        if let Some((id, cmd, elev)) = lanzar {
            // Lo propuso Lucy y lo sancionó una persona con el botón.
            self.run_step(self.tab, id, cmd, elev, "ai");
        }
        // Los forks van DESPUÉS del plan y fuera de su estado vacío: con un
        // sub-agente corriendo el panel no está vacío, solo no tiene plan.
        if !self.tabs[self.tab].ws.forks.is_empty() {
            ui.add_space(10.0);
            ui.add(egui::Label::new(theme::rotulo(
                "Sub-agentes",
                theme::faint(),
            )));
            for f in &self.tabs[self.tab].ws.forks {
                let (txt, col) = match f.status {
                    ForkStatus::Running => ("en curso", theme::acc()),
                    ForkStatus::Done => ("terminado", theme::txt3()),
                    ForkStatus::Error => ("error", theme::red()),
                    ForkStatus::Collected => ("recogido", theme::faint()),
                };
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⇉").size(11.0).color(col));
                    ui.label(
                        egui::RichText::new(&f.id)
                            .size(theme::FS_FOOTNOTE)
                            .monospace()
                            .color(theme::txt2()),
                    );
                    ui.label(egui::RichText::new(txt).size(theme::FS_FOOTNOTE).color(col));
                });
            }
        }
    }

    /// El carril de Ejecución: qué se corrió y qué contestó.
    ///
    /// EL COMANDO SE PARTE Y LA SALIDA NO, y son dos decisiones distintas sobre
    /// el mismo problema. Los dos se salían del panel y se recortaban contra su
    /// borde —el operador lo reportó como «se pierde texto»— pero no valen el
    /// mismo arreglo:
    ///
    ///   · UN COMANDO se lee igual partido en tres líneas, y así se ve entero.
    ///     Es lo que ya hace el carril de Plan.
    ///
    ///   · UNA SALIDA suele ser una TABLA. `Get-WinEvent` devuelve columnas
    ///     alineadas con espacios, y partirlas por el ancho del panel destruye
    ///     justo lo que las hace legibles: las columnas dejan de estar debajo de
    ///     su cabecera. Se desplaza en horizontal, que conserva la forma.
    pub(crate) fn ws_exec(&mut self, ui: &mut egui::Ui) {
        let ancho = ui.available_width();
        for (i, e) in self.tabs[self.tab].ws.exec.iter().enumerate() {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(theme::bg3())
                .stroke(egui::Stroke::new(1.0_f32, theme::bdr()))
                .rounding(egui::Rounding::same(theme::R_SM))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_max_width((ancho - 20.0).max(160.0));
                    ui.horizontal_top(|ui| {
                        ui.label(
                            egui::RichText::new(if e.ok { "✓" } else { "✕" })
                                .size(11.0)
                                .color(if e.ok { theme::acc() } else { theme::red() }),
                        );
                        // `wrap()` explícito: en un `horizontal`, un `Label`
                        // hereda «no partas» y crece hasta donde haga falta.
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&e.cmd)
                                    .size(theme::FS_FOOTNOTE)
                                    .monospace()
                                    .color(theme::txt()),
                            )
                            .wrap(),
                        );
                    });
                    if !e.output.is_empty() {
                        ui.add_space(4.0);
                        egui::ScrollArea::horizontal()
                            .id_salt(("exec-out", i))
                            // Sin encogerse: si no, el área toma el ancho del
                            // texto y volvemos a empujar el panel.
                            .auto_shrink([false, true])
                            .max_height(260.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&e.output)
                                            .size(theme::FS_FOOTNOTE)
                                            .monospace()
                                            .color(theme::txt3()),
                                    )
                                    // NO se parte: es lo que conserva las
                                    // columnas alineadas.
                                    .wrap_mode(egui::TextWrapMode::Extend),
                                );
                            });
                    }
                });
        }
    }

    /// Qué se le mandó a Lucy en el último turno de esta pestaña.
    ///
    /// ── LO QUE EL OPERADOR NO PODÍA VER DE NINGUNA FORMA ────────────────────
    ///
    /// El prompt de sistema se arma por secciones con prioridad y estabilidad, y de
    /// eso no salía nada a la pantalla: ni qué viaja en cada petición, ni cuánto
    /// pesa cada trozo, ni qué parte cae del lado que la caché cobra más barato. La
    /// medida existía —`build` la calculaba y la tiraba— y ahora vuelve con el
    /// turno. Ver `prompt::build_con_informe`.
    ///
    /// NO SE PINTA EL TEXTO, solo los nombres y los tamaños. El prompt lleva dentro
    /// las memorias del operador, su núcleo y su perfil; enseñarlo aquí es defendible
    /// —es su propia máquina y su propio panel— pero mete ese texto en una
    /// estructura que se guarda por pestaña, y de ahí a un volcado al portapapeles o
    /// a una línea de log hay un paso. Lo que falta para enseñarlo es decidir dónde
    /// NO puede acabar, y eso es otro trabajo.
    pub(crate) fn ws_prompt(&mut self, ui: &mut egui::Ui) {
        let Some(inf) = self.tabs[self.tab].prompt.clone() else { return };
        let total: usize = inf.trozos.iter().map(|t| t.chars).sum();
        let (estable, volatil) = inf.reparto();

        // ── LA CABECERA: LOS DOS LADOS DE LA MARCA ──────────────────────────
        //
        // EL REPARTO ES UN HECHO DEL PROMPT —caracteres contados— Y LA CACHÉ NO. Lo
        // que la marca de corte consiga lo dice el proveedor en su factura, y eso se
        // enseña debajo con la cifra medida. Lo único que se dice aquí del proveedor
        // es cuándo la marca ni se le manda: la aprovecha Anthropic, que recibe el
        // prompt en dos bloques, y a los demás se les manda la cadena sin marca. Se
        // mira el modelo del TURNO y no el del selector: el selector no se bloquea
        // mientras un turno corre, y ése es el mismo fallo de retarifar que ya se
        // cerró una vez.
        let cachea = matches!(
            lucy_core::cloud::provider_of(&self.tabs[self.tab].modelo_turno),
            lucy_core::cloud::Provider::Anthropic
        );
        ui.label(
            egui::RichText::new(i18n::trf(
                "{n} secciones · {total} caracteres",
                &[("n", &inf.trozos.len().to_string()), ("total", &fmt_chars(total))],
            ))
            .size(theme::FS_BODY)
            .color(theme::txt2()),
        );
        if inf.corte.is_some() {
            ui.label(
                egui::RichText::new(if cachea {
                    i18n::trf(
                        "{est} estables · {vol} que cambian cada turno",
                        &[("est", &fmt_chars(estable)), ("vol", &fmt_chars(volatil))],
                    )
                } else {
                    i18n::trf(
                        "{est} estables · {vol} que cambian cada turno — este proveedor no \
                         cachea por secciones",
                        &[("est", &fmt_chars(estable)), ("vol", &fmt_chars(volatil))],
                    )
                })
                .size(theme::FS_CAPTION)
                .color(theme::faint()),
            );
        }
        // LO QUE DE VERDAD SALIÓ DE CACHÉ, debajo del reparto y con la misma letra.
        // Pegadas se leen como lo que son: arriba cuánto del prompt NO cambia, abajo
        // qué hizo el proveedor con eso. Leerlas juntas es lo que convierte la marca
        // de corte en algo comprobable en vez de un acto de fe.
        //
        // Y SIN COLOR DE AVISO. El cero es el caso normal de este equipo —la marca de
        // corte solo se le manda a Anthropic y aquí no se usa— así que pintarlo en
        // ámbar sería un aviso en cada turno de algo que el operador no puede
        // arreglar desde aquí.
        if let Some(f) = frase_cache(self.tabs[self.tab].uso) {
            ui.label(egui::RichText::new(f).size(theme::FS_CAPTION).color(theme::faint()));
        }
        ui.add_space(6.0);

        // ── UNA FILA POR SECCIÓN, EN EL ORDEN EN QUE VIAJAN ─────────────────
        //
        // El nombre va CRUDO y sin traducir: `Section::name` no es texto de
        // interfaz —lo dice su propio comentario— y es el mismo criterio que el
        // chip de fase del carril de Trace.
        let mayor = inf.trozos.iter().map(|t| t.chars).max().unwrap_or(1).max(1);
        for (i, t) in inf.trozos.iter().enumerate() {
            // LA LÍNEA DE LA MARCA, DONDE ESTÁ. Sin ella, las dos mitades se leen
            // como una lista plana y el reparto de la cabecera no se puede
            // comprobar con los ojos.
            if Some(i) == inf.corte {
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(i18n::tr("— de aquí abajo cambia en cada turno —"))
                        .size(theme::FS_CAPTION)
                        .color(theme::amber()),
                );
                ui.add_space(2.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    egui::RichText::new(t.nombre)
                        .size(theme::FS_CAPTION)
                        .monospace()
                        .color(if t.estable { theme::txt3() } else { theme::amber() }),
                );
                // EL HUECO QUE QUEDA DESPUÉS DEL NOMBRE, y no uno calculado
                // antes. Los nombres de sección van de «Log» a «MemoryCore», así
                // que su ancho es variable: con el hueco fijado antes de pintarlo
                // —copiado del carril de Trace, donde el chip mide siempre lo
                // mismo— la fila se salía 22 px en el carril más estrecho, medido.
                let resto = ui.available_width();
                ui.allocate_ui_with_layout(
                    egui::vec2(resto, 0.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_max_width(resto);
                        ui.label(
                            egui::RichText::new(fmt_chars(t.chars))
                                .size(theme::FS_CAPTION)
                                .color(theme::txt3()),
                        );
                        // La barra, proporcional a la sección MÁS GRANDE y no al
                        // total: con el total, las doce secciones pequeñas salen
                        // todas a cero y el carril deja de decir cuál pesa.
                        let w = (ui.available_width() - 8.0).max(24.0);
                        meter(ui, w, 4.0, t.chars as f32 / mayor as f32, theme::acc(), t.nombre, 0.0);
                    },
                );
            });
            ui.add_space(3.0);
        }
    }

    pub(crate) fn ws_trace(&mut self, ui: &mut egui::Ui) {
        // EL ANCHO, PORQUE AHORA ENTRAN COMANDOS. El detalle de una entrada era
        // media línea —«578 caracteres en 9.1 s»— y con eso nada se salía. Desde
        // que el carril anota «Comando lanzado» con el comando dentro, el detalle
        // puede medir doscientos caracteres, y un `vertical` dentro de un
        // `horizontal` no tiene tope: se recortaría contra el borde del panel,
        // que es el mismo fallo que ya se arregló en la conversación.
        //
        // 46 es el chip de la fase más las dos separaciones.
        let ancho = (ui.available_width() - 46.0).max(140.0);
        for t in &self.tabs[self.tab].ws.trace {
            ui.add_space(5.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // La fase va en su propio chip: en una lista larga es por lo
                // que se busca, no por la etiqueta.
                egui::Frame::none()
                    .fill(theme::bg4())
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(6.0, 1.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&t.phase)
                                .size(theme::FS_FOOTNOTE)
                                .monospace()
                                .color(theme::txt3()),
                        );
                    });
                ui.allocate_ui_with_layout(
                    egui::vec2(ancho, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_max_width(ancho);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&t.label)
                                    .size(theme::FS_FOOTNOTE)
                                    .color(theme::txt2()),
                            )
                            .wrap(),
                        );
                        if !t.detail.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&t.detail)
                                        .size(theme::FS_FOOTNOTE)
                                        .color(theme::faint()),
                                )
                                .wrap(),
                            );
                        }
                    },
                );
            });
        }
    }

    pub(crate) fn ws_artifacts(&mut self, ui: &mut egui::Ui) {
        let mut escribir: Option<String> = None;
        for a in &self.tabs[self.tab].ws.artifacts {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(theme::bg3())
                .stroke(egui::Stroke::new(1.0_f32, theme::bdr()))
                .rounding(egui::Rounding::same(theme::R_SM))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(i18n::tr(a.kind.label()))
                                .size(theme::FS_FOOTNOTE)
                                .color(theme::acc()),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&a.path)
                                    .size(theme::FS_FOOTNOTE)
                                    .monospace()
                                    .color(theme::txt()),
                            )
                            .truncate(),
                        );
                    });
                    if !a.summary.is_empty() {
                        ui.label(
                            egui::RichText::new(&a.summary)
                                .size(theme::FS_FOOTNOTE)
                                .color(theme::faint()),
                        );
                    }
                    // Por qué no se puede aplicar, si no se puede. En rojo y
                    // sin botón: un botón que va a fallar es peor que ninguno.
                    if !a.blocked.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&a.blocked)
                                .size(theme::FS_CAPTION)
                                .color(theme::red()),
                        );
                        return;
                    }
                    // EL DIFF. Es lo que hace que el botón signifique algo:
                    // aprobar una ruta y la palabra de Lucy sobre lo que le va
                    // a hacer no es aprobar nada. Las líneas que cambian, con
                    // su signo, hasta un tope — un fichero entero en el carril
                    // no se lee, y para eso está abrirlo.
                    let d = diff_lineas(&a.before, &a.after, DIFF_MAX);
                    if !d.is_empty() {
                        ui.add_space(5.0);
                        egui::Frame::none()
                            .fill(theme::bg())
                            .rounding(egui::Rounding::same(theme::R_SM))
                            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                for (signo, linea) in &d {
                                    ui.label(
                                        egui::RichText::new(format!("{signo} {linea}"))
                                            .size(theme::FS_CAPTION)
                                            .monospace()
                                            .color(match signo {
                                                '+' => theme::acc(),
                                                '-' => theme::red(),
                                                _ => theme::faint(),
                                            }),
                                    );
                                }
                            });
                    }
                    if !a.applied {
                        ui.add_space(6.0);
                        if ui
                            .button(i18n::tr("Escribir"))
                            .on_hover_text(i18n::trf("Aplicar el cambio en {ruta}", &[("ruta", &a.path)]))
                            .clicked()
                        {
                            escribir = Some(a.id.clone());
                        }
                    } else {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("escrito")
                                .size(theme::FS_CAPTION)
                                .color(theme::acc()),
                        );
                    }
                });
        }
        // Fuera del bucle: aplicar toca el mismo vector que se está recorriendo.
        if let Some(id) = escribir {
            self.aplicar_artefacto(&id);
        }
    }
}
