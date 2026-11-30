//! Los atajos de teclado y el buscador de Ctrl+K.
//!
//! ── NO HABÍA NINGUNO ─────────────────────────────────────────────────────────
//!
//! Hasta la fase 2 de la auditoría UI/UX, lo único que miraba la tecla Ctrl en
//! toda la aplicación era pegar (hallazgo E3). Las cuatro aplicaciones con las que
//! se comparó Lucy tienen «nueva conversación» en Ctrl+N y un buscador en Ctrl+K;
//! Claude y Codex, además, una hoja con todos los atajos.
//!
//! ── SE QUITAN DE LOS EVENTOS ANTES DE QUE LOS VEA NADIE ─────────────────────
//!
//! En egui 0.29.1 un campo de texto con el foco BORRA con Ctrl+K (hasta el final
//! del párrafo), con Ctrl+W, Ctrl+H y Ctrl+U. Con la mano en la caja de escribir,
//! un Ctrl+K «para buscar» se llevaría por delante lo escrito. Así que `atajos`
//! corre al principio del fotograma, antes de pintar ningún campo, y quita de la
//! cola de eventos los que son suyos.
//!
//! A MANO Y CON LOS MODIFICADORES UNO A UNO, y no con `consume_shortcut`: ese
//! ayudante compara con `matches_logically`, que da por buenos un Mayús o un Alt
//! de más. Es la misma trampa que ya está escrita en el Intro de la caja.

use super::*;

/// Qué atajo es una tecla pulsada con Ctrl y nada más.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Atajo {
    Nueva,
    Buscar,
    Lateral,
    Ajustes,
    Cerrar,
    Hoja,
    Detalle,
    Conversacion,
}

impl Atajo {
    /// Todos, con su tecla y lo que hacen, para la hoja de atajos.
    pub(crate) const TODOS: [(Atajo, &'static str, &'static str); 8] = [
        (Atajo::Nueva, "Ctrl+N", "Conversación nueva"),
        (Atajo::Buscar, "Ctrl+K", "Buscar conversaciones, pantallas y acciones"),
        (Atajo::Cerrar, "Ctrl+W", "Cerrar la conversación — queda en el historial"),
        (Atajo::Lateral, "Ctrl+B", "Mostrar u ocultar el lateral"),
        // NO SOLO TRACE Y PROMPT: desde la fase 3 es también lo que enseña
        // Resúmenes y Patrones en Memoria (`MemTab::a_la_vista`), y esta hoja era
        // el único sitio donde buscarlo.
        (Atajo::Detalle, "Ctrl+O", "Mostrar u ocultar el detalle: Trace y Prompt, y en Memoria los resúmenes y los patrones"),
        (Atajo::Conversacion, "Ctrl+J", "En una herramienta, mostrar u ocultar la conversación al lado"),
        (Atajo::Ajustes, "Ctrl+,", "Configuración"),
        (Atajo::Hoja, "Ctrl+/", "Esta hoja de atajos"),
    ];

    /// La tecla de este atajo, como la dice la hoja. De la misma tabla, para que
    /// la que enseña el lateral no se separe de la que funciona.
    pub(crate) fn tecla(self) -> &'static str {
        Self::TODOS.iter().find(|(a, _, _)| *a == self).map(|(_, t, _)| *t).unwrap_or("")
    }

    fn de_tecla(k: egui::Key) -> Option<Atajo> {
        Some(match k {
            egui::Key::N => Atajo::Nueva,
            egui::Key::K => Atajo::Buscar,
            egui::Key::B => Atajo::Lateral,
            egui::Key::Comma => Atajo::Ajustes,
            egui::Key::W => Atajo::Cerrar,
            egui::Key::Slash => Atajo::Hoja,
            egui::Key::O => Atajo::Detalle,
            egui::Key::J => Atajo::Conversacion,
            _ => return None,
        })
    }
}

/// Los atajos pulsados en este fotograma, quitados de la cola de eventos.
///
/// SOLO CTRL: ni Mayús, ni Alt, ni la tecla de Windows. Ctrl+Mayús+K no es este
/// atajo, y tragárselo sería quitarle a otro lo que no es nuestro.
///
/// SALVO LA BARRA, que admite Mayús. En un teclado español la «/» es Mayús+7,
/// así que «Ctrl+/» llega como Ctrl+Mayús+/: exigiendo Ctrl a secas, la hoja de
/// atajos no se abría en el teclado del operador. Se vio en la ventana de
/// verdad, no en las pruebas. Ctrl+Mayús+/ no significa otra cosa en Lucy, y un
/// campo de texto no lo usa.
pub(crate) fn recoge(eventos: &mut Vec<egui::Event>) -> Vec<Atajo> {
    let mut v = Vec::new();
    eventos.retain(|e| {
        if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
            let mayus_vale = *key == egui::Key::Slash;
            if modifiers.ctrl && (mayus_vale || !modifiers.shift) && !modifiers.alt && !modifiers.mac_cmd {
                if let Some(a) = Atajo::de_tecla(*key) {
                    // LA REPETICIÓN DEL TECLADO SE QUITA PERO NO CUENTA. Con la
                    // tecla apretada, Windows repite, y cada repetición era el
                    // atajo otra vez: Ctrl+W mantenido cerraba una conversación
                    // tras otra. Se quita igual de la cola, porque si llegara al
                    // campo de texto borraría una palabra.
                    let repite = matches!(e, egui::Event::Key { repeat: true, .. });
                    if !repite {
                        v.push(a);
                    }
                    return false;
                }
            }
        }
        true
    });
    v
}

/// Quita tildes y pasa a minúsculas: «configuracion» encuentra «Configuración».
pub(crate) fn plano(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Si `texto` casa con lo buscado: cada palabra de la búsqueda tiene que estar,
/// en cualquier orden. «disco serv» encuentra «Servicios caídos en el disco».
pub(crate) fn casa(texto: &str, busqueda: &str) -> bool {
    let t = plano(texto);
    plano(busqueda).split_whitespace().all(|p| t.contains(p))
}

/// Lo que se puede elegir en el buscador.
/// Sin `Debug`: `View` no lo tiene.
#[derive(Clone, PartialEq)]
pub(crate) enum Destino {
    Abierta(usize),
    Cerrada(String),
    Pantalla(View),
    Nueva,
    Lateral,
    Hoja,
    Detalle,
}

/// El buscador de Ctrl+K: abierto o no, lo escrito, y la fila elegida.
#[derive(Default)]
pub(crate) struct Buscador {
    pub abierto: bool,
    pub texto: String,
    pub sel: usize,
    /// Pedir el foco para el campo en el primer fotograma.
    pub enfocar: bool,
}

/// El nombre de la tecla Escape, que es el mismo en todos los idiomas.
const TECLA_ESC: &str = "Esc";

/// Cuántas filas enseña el buscador como mucho.
const MAX_FILAS: usize = 12;

impl App {
    /// Los atajos del fotograma. Lo llama `update` antes de pintar nada.
    pub(crate) fn atajos(&mut self, ctx: &egui::Context) {
        let pulsados = ctx.input_mut(|i| recoge(&mut i.events));
        for a in pulsados {
            match a {
                Atajo::Nueva => {
                    self.buscador.abierto = false;
                    self.nueva_conversacion();
                }
                Atajo::Buscar => {
                    if self.buscador.abierto {
                        self.buscador.abierto = false;
                    } else {
                        self.abre_el_buscador();
                    }
                }
                Atajo::Lateral => self.lateral_plegado = !self.lateral_plegado,
                Atajo::Ajustes => {
                    self.buscador.abierto = false;
                    self.ir_a(View::Configuracion);
                }
                // Cerrar la que se está mirando, si es la conversación: en el
                // tablero, Ctrl+W cerrando una conversación que no se ve sería
                // cerrar a ciegas.
                Atajo::Cerrar => {
                    if self.view == View::TerminalIa {
                        self.cerrar_conversacion(self.tab);
                    }
                }
                Atajo::Detalle => self.detalle = !self.detalle,
                // En la conversación no hay nada que mostrar al lado: ya está en
                // el centro.
                Atajo::Conversacion => {
                    if self.view != View::TerminalIa {
                        self.lucy_plegada = !self.lucy_plegada;
                    }
                }
                // UNA HOJA FLOTANTE CADA VEZ: con el buscador y la hoja abiertos a la
                // vez, el Esc cerraba el de debajo.
                Atajo::Hoja => {
                    self.hoja_abierta = !self.hoja_abierta;
                    if self.hoja_abierta {
                        self.buscador.abierto = false;
                    }
                }
            }
        }
        self.teclas_del_buscador(ctx);
        // La hoja se cierra con Esc. AQUÍ y no al pintarla: al pintarla, la
        // tarjeta de aprobación ya habría leído ese Esc como «rechazar el paso».
        if self.hoja_abierta && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.hoja_abierta = false;
        }
    }

    pub(crate) fn abre_el_buscador(&mut self) {
        self.buscador = Buscador { abierto: true, enfocar: true, ..Default::default() };
        self.hoja_abierta = false;
    }

    /// Las flechas, el Intro y el Esc del buscador abierto, al principio del
    /// fotograma.
    ///
    /// ANTES DE PINTAR NADA, por lo mismo que los atajos: con el buscador pintado
    /// al final, el Intro ya lo habría usado la caja de escribir —mandando lo
    /// que hubiera en ella— y el Esc la tarjeta de aprobación —rechazando el
    /// paso—.
    fn teclas_del_buscador(&mut self, ctx: &egui::Context) {
        if !self.buscador.abierto {
            return;
        }
        let (abajo, arriba, intro, esc) = ctx.input_mut(|i| {
            (
                i.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if esc {
            self.buscador.abierto = false;
            return;
        }
        let res = self.resultados(&self.buscador.texto);
        let n = res.len().min(MAX_FILAS);
        // CONTADAS, y no «si hubo»: con la flecha apretada el sistema repite, y
        // dos repeticiones pueden caer en el mismo fotograma.
        if n > 0 {
            self.buscador.sel = (self.buscador.sel + abajo % n) % n;
            self.buscador.sel = (self.buscador.sel + n - arriba % n) % n;
        }
        self.buscador.sel = self.buscador.sel.min(n.saturating_sub(1));
        if intro {
            if let Some((d, _)) = res.into_iter().nth(self.buscador.sel) {
                self.ve_a(d);
            }
        }
    }

    /// Lo que el buscador ofrece para `busqueda`, en el orden en que se enseña:
    /// conversaciones primero —es lo que más se busca—, luego pantallas, luego
    /// acciones.
    pub(crate) fn resultados(&self, busqueda: &str) -> Vec<(Destino, String)> {
        let mut v: Vec<(Destino, String)> = Vec::new();
        for e in lateral::entradas(&self.tabs, self.archivo.fichas()) {
            if casa(&e.titulo, busqueda) {
                let d = match e.abierta {
                    Some(i) => Destino::Abierta(i),
                    None => Destino::Cerrada(e.id.clone()),
                };
                v.push((d, e.titulo));
            }
        }
        for vista in View::ALL {
            if vista == View::TerminalIa {
                continue;
            }
            if casa(vista.label(), busqueda) {
                v.push((Destino::Pantalla(vista), vista.label().to_string()));
            }
        }
        for (d, t) in [
            (Destino::Nueva, i18n::tr("Conversación nueva")),
            (
                Destino::Lateral,
                if self.lateral_plegado { i18n::tr("Mostrar el lateral") } else { i18n::tr("Ocultar el lateral") },
            ),
            (Destino::Hoja, i18n::tr("Atajos de teclado")),
            (
                Destino::Detalle,
                if self.detalle {
                    i18n::tr("Ocultar el detalle del agente")
                } else {
                    i18n::tr("Mostrar el detalle del agente")
                },
            ),
        ] {
            if casa(t, busqueda) {
                v.push((d, t.to_string()));
            }
        }
        v
    }

    fn ve_a(&mut self, d: Destino) {
        self.buscador.abierto = false;
        match d {
            Destino::Abierta(i) => {
                if i < self.tabs.len() {
                    self.tab = i;
                    self.view = View::TerminalIa;
                }
            }
            Destino::Cerrada(id) => self.reabre(&id),
            Destino::Pantalla(v) => self.ir_a(v),
            Destino::Nueva => self.nueva_conversacion(),
            Destino::Lateral => self.lateral_plegado = !self.lateral_plegado,
            Destino::Hoja => self.hoja_abierta = true,
            Destino::Detalle => self.detalle = !self.detalle,
        }
    }

    /// El buscador, flotando arriba en el centro. Lo llama `update` al final.
    pub(crate) fn pinta_buscador(&mut self, ctx: &egui::Context) {
        if !self.buscador.abierto {
            return;
        }
        let pantalla = ctx.screen_rect();
        let ancho = 520.0_f32.min(pantalla.width() - 40.0);
        // Abierto en ESTE fotograma —con la fila del lateral—: el clic que lo abrió
        // no cuenta como clic fuera.
        let recien = self.buscador.enfocar;
        let res = self.resultados(&self.buscador.texto);
        let n = res.len().min(MAX_FILAS);
        let mut elegido: Option<Destino> = None;
        let mut fuera = false;
        let area = egui::Area::new(egui::Id::new("buscador"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(pantalla.center().x - ancho / 2.0, pantalla.top() + 80.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(theme::bg3())
                    .rounding(egui::Rounding::same(theme::R_LG))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ancho - 20.0);
                        let id = egui::Id::new("buscador-campo");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.buscador.texto)
                                .id(id)
                                .hint_text(i18n::tr("Busca una conversación, una pantalla o una acción…"))
                                .desired_width(f32::INFINITY)
                                .font(egui::FontId::proportional(theme::FS_LECTURA)),
                        );
                        if self.buscador.enfocar {
                            ui.memory_mut(|m| m.request_focus(id));
                            self.buscador.enfocar = false;
                        }
                        // EL TAB SE QUEDA EN EL CAMPO. egui mueve el foco con Tab al
                        // empezar el fotograma, antes de que aquí se pueda quitar
                        // nada; sin esto el foco saltaba a la caja de escribir y lo
                        // que se tecleaba como búsqueda acababa en la conversación
                        // (revisión de la fase 2). `TextEdit::lock_focus` no sirve:
                        // en egui 0.29.1 solo vale para los de varias líneas.
                        ui.memory_mut(|m| {
                            m.set_focus_lock_filter(
                                id,
                                egui::EventFilter { tab: true, ..Default::default() },
                            )
                        });
                        ui.add_space(6.0);
                        if n == 0 {
                            ui.label(
                                egui::RichText::new(i18n::tr("Nada coincide."))
                                    .size(theme::FS_FOOTNOTE)
                                    .color(theme::faint()),
                            );
                        }
                        for (k, (d, t)) in res.iter().take(MAX_FILAS).enumerate() {
                            let (icono, tipo) = match d {
                                Destino::Abierta(_) | Destino::Cerrada(_) => {
                                    (icons::Icon::Sparkles, i18n::tr("Conversación"))
                                }
                                Destino::Pantalla(v) => (v.icon(), i18n::tr("Pantalla")),
                                _ => (icons::Icon::Bolt, i18n::tr("Acción")),
                            };
                            let (r, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 30.0),
                                egui::Sense::click(),
                            );
                            if k == self.buscador.sel || resp.hovered() {
                                ui.painter().rect_filled(r, egui::Rounding::same(theme::R_SM), theme::bg4());
                            }
                            icons::draw(ui.painter(), icono, egui::pos2(r.left() + 14.0, r.center().y), 14.0, theme::txt3());
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                t.clone(),
                                egui::FontId::proportional(theme::FS_BODY),
                                theme::txt(),
                            );
                            job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 140.0).max(40.0));
                            let g = ui.fonts(|f| f.layout_job(job));
                            ui.painter().galley(egui::pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, theme::txt());
                            ui.painter().text(
                                egui::pos2(r.right() - 10.0, r.center().y),
                                egui::Align2::RIGHT_CENTER,
                                tipo,
                                egui::FontId::proportional(theme::FS_CAPTION),
                                theme::faint(),
                            );
                            if resp.clicked() {
                                elegido = Some(d.clone());
                            }
                        }
                    });
            });
        // Un clic fuera lo cierra, como un menú.
        if !recien
            && ctx.input(|i| i.pointer.any_click())
            && !area.response.rect.contains(ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default())
        {
            fuera = true;
        }
        if let Some(d) = elegido {
            self.ve_a(d);
        } else if fuera {
            self.buscador.abierto = false;
        }
    }

    /// La hoja de atajos de Ctrl+/.
    pub(crate) fn pinta_hoja_de_atajos(&mut self, ctx: &egui::Context) {
        if !self.hoja_abierta {
            return;
        }
        let mut abierta = true;
        egui::Window::new(i18n::tr("Atajos de teclado"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .open(&mut abierta)
            .show(ctx, |ui| {
                egui::Grid::new("hoja-de-atajos").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                    for (_, tecla, que) in Atajo::TODOS {
                        ui.label(egui::RichText::new(tecla).monospace().size(theme::FS_FOOTNOTE).color(theme::acc()));
                        ui.label(egui::RichText::new(i18n::tr(que)).size(theme::FS_BODY));
                        ui.end_row();
                    }
                    // Los de la tarjeta de aprobación, que no son de Ctrl pero son
                    // atajos: dichos aquí, con su condición.
                    ui.label(egui::RichText::new(i18n::tr("Intro")).monospace().size(theme::FS_FOOTNOTE).color(theme::acc()));
                    ui.label(
                        egui::RichText::new(i18n::tr(
                            "Con la caja vacía, ejecutar el paso que espera (si no lo marcó el guardarraíl)",
                        ))
                        .size(theme::FS_BODY),
                    );
                    ui.end_row();
                    ui.label(egui::RichText::new(TECLA_ESC).monospace().size(theme::FS_FOOTNOTE).color(theme::acc()));
                    ui.label(egui::RichText::new(i18n::tr("Desde la caja, rechazar el paso que espera")).size(theme::FS_BODY));
                    ui.end_row();
                });
            });
        if !abierta {
            self.hoja_abierta = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tecla(key: egui::Key, ctrl: bool, shift: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers { ctrl, shift, command: ctrl, ..Default::default() },
        }
    }

    #[test]
    fn solo_ctrl_y_la_tecla_es_un_atajo_y_se_quita_de_la_cola() {
        let mut ev = vec![
            tecla(egui::Key::K, true, false),
            tecla(egui::Key::K, true, true),
            tecla(egui::Key::K, false, false),
            tecla(egui::Key::A, true, false),
        ];
        assert_eq!(recoge(&mut ev), vec![Atajo::Buscar]);
        // Lo que no es nuestro se queda: Ctrl+Mayús+K, la K sola y Ctrl+A —que es
        // seleccionar todo en un campo de texto—.
        assert_eq!(ev.len(), 3, "se ha tragado lo que no era suyo");
        // LA REPETICIÓN no es el atajo otra vez, pero tampoco llega al campo.
        let mut ev = vec![egui::Event::Key {
            key: egui::Key::W,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: egui::Modifiers { ctrl: true, command: true, ..Default::default() },
        }];
        assert!(recoge(&mut ev).is_empty(), "la repetición del teclado dispara el atajo");
        assert!(ev.is_empty(), "la repetición llega al campo, que borraría una palabra");
        // La barra, con Mayús o sin ella: en un teclado español «/» es Mayús+7.
        let mut ev = vec![tecla(egui::Key::Slash, true, true), tecla(egui::Key::Slash, true, false)];
        assert_eq!(recoge(&mut ev), vec![Atajo::Hoja, Atajo::Hoja], "Ctrl+/ no se abre desde un teclado español");
        assert!(!ev.contains(&tecla(egui::Key::K, true, false)), "Ctrl+K sigue en la cola: el campo borraría");
    }

    #[test]
    fn el_buscador_no_distingue_tildes_ni_mayusculas_ni_orden() {
        assert!(casa("Configuración", "configuracion"));
        assert!(casa("Servicios caídos en el disco", "DISCO serv"));
        assert!(!casa("Inventario", "disco"));
        assert!(casa("lo que sea", ""), "sin búsqueda sale todo");
    }

    /// Un fotograma con estos eventos, llamando a `atajos` como hace `update`.
    fn pulsa(app: &mut App, ev: Vec<egui::Event>) {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput { events: ev, ..Default::default() }, |ctx| app.atajos(ctx));
    }

    #[test]
    fn cada_atajo_hace_lo_que_dice_la_hoja() {
        let mut app = App::new_con(None, false);
        app.tabs[0].log.push(ChatMsg::new(true, "hola".into()));
        pulsa(&mut app, vec![tecla(egui::Key::N, true, false)]);
        assert_eq!(app.tabs.len(), 2, "Ctrl+N no abre una conversación nueva");
        assert_eq!(app.tab, 1);
        pulsa(&mut app, vec![tecla(egui::Key::B, true, false)]);
        assert!(app.lateral_plegado, "Ctrl+B no pliega el lateral");
        pulsa(&mut app, vec![tecla(egui::Key::O, true, false)]);
        assert!(app.detalle, "Ctrl+O no enciende el detalle");
        // Ctrl+J: en la conversación no hace nada; en una herramienta, pliega.
        app.view = View::TerminalIa;
        let antes = app.lucy_plegada;
        pulsa(&mut app, vec![tecla(egui::Key::J, true, false)]);
        assert_eq!(app.lucy_plegada, antes, "Ctrl+J pliega a Lucy en la conversación");
        app.view = View::Inventario;
        pulsa(&mut app, vec![tecla(egui::Key::J, true, false)]);
        assert_ne!(app.lucy_plegada, antes, "Ctrl+J no muestra ni oculta la conversación al lado");
        app.gasto_hist = Some(lucy_core::usage::Resumen::default());
        pulsa(&mut app, vec![tecla(egui::Key::Comma, true, false)]);
        assert!(app.view == View::Configuracion, "Ctrl+, no lleva a Configuración");
        assert!(app.gasto_hist.is_none(), "Ctrl+, enseña el gasto de una visita anterior");
        pulsa(&mut app, vec![tecla(egui::Key::K, true, false)]);
        assert!(app.buscador.abierto, "Ctrl+K no abre el buscador");
        pulsa(&mut app, vec![tecla(egui::Key::Slash, true, false)]);
        assert!(app.hoja_abierta, "Ctrl+/ no abre la hoja");
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        pulsa(&mut app, vec![esc]);
        assert!(!app.hoja_abierta, "Esc no cierra la hoja");
        // Ctrl+W FUERA DE LA CONVERSACIÓN NO CIERRA NADA: sería cerrar a ciegas.
        pulsa(&mut app, vec![tecla(egui::Key::W, true, false)]);
        assert_eq!(app.tabs.len(), 2, "Ctrl+W ha cerrado una conversación que no se veía");
        app.view = View::TerminalIa;
        app.tab = 0;
        pulsa(&mut app, vec![tecla(egui::Key::W, true, false)]);
        assert_eq!(app.tabs.len(), 1, "Ctrl+W no cierra la conversación que se mira");
        assert_eq!(app.archivo.fichas().len(), 1, "Ctrl+W ha cerrado sin archivar");
    }

    #[test]
    fn el_buscador_encuentra_conversaciones_abiertas_y_cerradas_y_pantallas() {
        let mut app = App::new_con(None, false);
        app.tabs[0].log.push(ChatMsg::new(true, "disco lleno".into()));
        app.tabs[0].title = "El disco C: lleno".into();
        app.tabs.push(ChatTab::new(1));
        app.tabs[1].log.push(ChatMsg::new(true, "x".into()));
        app.tabs[1].title = "Servicios del disco".into();
        app.tabs_opened = 2;
        app.cerrar_conversacion(1);
        let r = app.resultados("disco");
        assert!(r.iter().any(|(d, _)| *d == Destino::Abierta(0)), "no encuentra la abierta");
        assert!(r.iter().any(|(d, _)| matches!(d, Destino::Cerrada(_))), "no encuentra la cerrada");
        assert!(app.resultados("inventario").iter().any(|(d, _)| *d == Destino::Pantalla(View::Inventario)));
        // Y elegir la cerrada la reabre.
        let (d, _) = r.into_iter().find(|(d, _)| matches!(d, Destino::Cerrada(_))).unwrap();
        app.ve_a(d);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.archivo.fichas().is_empty());
    }

    /// La ventana entera, cinco fotogramas, con el foco puesto en la caja en el
    /// segundo; `ev(k)` son los eventos del fotograma `k`.
    ///
    /// Devuelve los textos del último fotograma con su rectángulo: con eso se
    /// sabe dónde hacer clic sin adivinar la maqueta.
    fn ventana_con(app: &mut App, ev: impl Fn(usize) -> Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let pantalla = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
        let mut textos = Vec::new();
        for k in 0..5 {
            let input = egui::RawInput { screen_rect: pantalla, events: ev(k), ..Default::default() };
            let salida = ctx.run(input, |ctx| {
                if k == 1 {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new(("composer", app.tab))));
                }
                app.fotograma(ctx);
            });
            if k == 4 {
                fn recorre(s: &egui::Shape, t: &mut Vec<(String, egui::Rect)>) {
                    match s {
                        egui::Shape::Text(x) => {
                            t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2())))
                        }
                        egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, t)),
                        _ => {}
                    }
                }
                for cs in &salida.shapes {
                    recorre(&cs.shape, &mut textos);
                }
            }
        }
        textos
    }

    #[test]
    fn un_atajo_con_la_mano_en_la_caja_no_le_borra_lo_escrito() {
        // EL FALLO QUE ESTO EVITA: en egui un campo con el foco borra la palabra
        // anterior con Ctrl+W y hasta el final con Ctrl+K. Sin quitar esos eventos
        // antes de pintar, el atajo haría las dos cosas: lo suyo, y borrar.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        app.tabs[0].input = "Get-Service spooler".into();
        let _ = ventana_con(&mut app, |k| if k == 2 { vec![tecla(egui::Key::W, true, false)] } else { vec![] });
        assert_eq!(app.tabs[0].input, "Get-Service spooler", "Ctrl+W ha borrado en la caja");
        assert_eq!(app.tabs.len(), 1, "la única conversación no se cierra");
        // El control de que la prueba mide algo: la misma pulsación con Alt NO es
        // un atajo, llega al campo, y el campo borra.
        let mut control = App::new_con(None, false);
        control.view = View::TerminalIa;
        control.tabs[0].input = "Get-Service spooler".into();
        let _ = ventana_con(&mut control, |k| {
            if k == 2 {
                vec![egui::Event::Key {
                    key: egui::Key::W,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers { ctrl: true, alt: true, command: true, ..Default::default() },
                }]
            } else {
                vec![]
            }
        });
        assert_ne!(control.tabs[0].input, "Get-Service spooler", "la prueba no mide nada: el campo no borra con Ctrl+W");
    }

    #[test]
    fn el_esc_del_buscador_no_rechaza_el_paso_que_espera() {
        // La tarjeta de aprobación rechaza con Esc desde la caja. Con el buscador
        // abierto encima, ese Esc es del buscador: si lo leyera al pintarse —al
        // final del fotograma—, la tarjeta ya lo habría usado para rechazar.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        let t = &mut app.tabs[0];
        t.log.push(ChatMsg::new(true, "mira los servicios".into()));
        t.log.push(ChatMsg::new(false, "Propongo esto.".into()));
        t.ws.plan_append(lucy_core::agent::PlanStep {
            label: "Ejecutar (EXECUTE)".into(),
            detail: "Get-Service".into(),
            ..Default::default()
        });
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ventana_con(&mut app, |k| match k {
            2 => vec![tecla(egui::Key::K, true, false)],
            3 => vec![esc.clone()],
            _ => vec![],
        });
        assert!(!app.buscador.abierto, "Esc no cierra el buscador");
        assert_eq!(
            app.tabs[0].ws.plan[0].status,
            lucy_core::agent::StepStatus::Pending,
            "el Esc del buscador ha rechazado el paso de Lucy"
        );
    }

    #[test]
    fn intro_en_el_buscador_va_a_lo_elegido_y_las_flechas_eligen() {
        let mut app = App::new_con(None, false);
        app.abre_el_buscador();
        app.buscador.texto = "o".into(); // casa con varias pantallas
        let todas = app.resultados("o");
        assert!(todas.len() >= 2);
        let flecha = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        pulsa_y_teclas(&mut app, vec![flecha(egui::Key::ArrowDown)]);
        assert_eq!(app.buscador.sel, 1);
        pulsa_y_teclas(&mut app, vec![flecha(egui::Key::ArrowUp), flecha(egui::Key::ArrowUp)]);
        assert_eq!(app.buscador.sel, todas.len().min(MAX_FILAS) - 1, "subir desde la primera no da la vuelta");
        let (esperado, _) = todas.into_iter().nth(app.buscador.sel).unwrap();
        pulsa_y_teclas(&mut app, vec![flecha(egui::Key::Enter)]);
        assert!(!app.buscador.abierto, "Intro no cierra el buscador");
        // SIN BRAZO `_`: con uno, la acción que se añadió después —el detalle—
        // caía en él, la prueba no comprobaba nada y su mutación sobrevivía. Un
        // destino nuevo tiene que decir aquí qué se espera de él.
        match esperado {
            Destino::Pantalla(v) => assert!(app.view == v, "Intro no lleva a la pantalla elegida"),
            Destino::Hoja => assert!(app.hoja_abierta, "Intro no abre la hoja"),
            Destino::Lateral => assert!(app.lateral_plegado, "Intro no pliega el lateral"),
            Destino::Detalle => assert!(app.detalle, "Intro no enciende el detalle"),
            Destino::Nueva => assert_eq!(app.tabs.len(), 1, "Intro no deja una conversación nueva"),
            Destino::Abierta(i) => assert_eq!(app.tab, i, "Intro no lleva a la conversación"),
            Destino::Cerrada(_) => assert!(app.archivo.fichas().is_empty(), "Intro no reabre la conversación"),
        }
    }

    #[test]
    fn el_clic_que_abre_el_buscador_desde_el_lateral_no_lo_cierra() {
        // El buscador se cierra con un clic fuera de él, y el clic en la fila
        // «Buscar» del lateral ESTÁ fuera. Sin distinguir el fotograma en que se
        // abrió, la fila lo abría y lo cerraba en el mismo clic: no hacía nada.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let textos = ventana_con(&mut App::new_con(None, false), |_| vec![]);
        let fila = textos
            .iter()
            .find(|(s, _)| s == "Buscar")
            .unwrap_or_else(|| panic!("el lateral no pinta «Buscar»"))
            .1
            .center();
        let mut app = App::new_con(None, false);
        // Como un ratón de verdad: llega, aprieta, suelta. egui decide de quién
        // es la pulsación por lo que había bajo el puntero ANTES de apretar.
        let _ = ventana_con(&mut app, |k| match k {
            1 => vec![egui::Event::PointerMoved(fila)],
            2 => vec![egui::Event::PointerButton {
                pos: fila,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            3 => vec![egui::Event::PointerButton {
                pos: fila,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            _ => vec![],
        });
        i18n::set(previo);
        assert!(app.buscador.abierto, "la fila «Buscar» no deja el buscador abierto");
    }

    #[test]
    fn cerrar_no_tira_lo_escrito_ni_deja_un_comando_sin_dueno() {
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        app.tabs.push(ChatTab::new(1));
        app.tabs_opened = 2;
        app.tab = 1;
        // Nueva y sin mensajes, con un borrador: Ctrl+W por costumbre.
        app.tabs[1].input = "un borrador largo que no quiero perder".into();
        pulsa(&mut app, vec![tecla(egui::Key::W, true, false)]);
        assert_eq!(app.tabs.len(), 2, "Ctrl+W ha cerrado una conversación con algo escrito");
        assert_eq!(app.tabs[1].input, "un borrador largo que no quiero perder");
        // Sin borrador pero con su comando corriendo: tampoco.
        app.tabs[1].input.clear();
        app.tabs[1].log.push(ChatMsg::new(true, "para el spooler".into()));
        let (_tx, rx) = std::sync::mpsc::channel();
        app.exec_rx = Some((app.tabs[1].uid, String::new(), rx));
        app.cerrar_conversacion(1);
        assert_eq!(app.tabs.len(), 2, "se ha cerrado con su comando corriendo: la salida no tendría dónde ir");
        // Y cuando termina, sí.
        app.exec_rx = None;
        app.cerrar_conversacion(1);
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn cerrar_una_de_arriba_no_cambia_la_que_se_mira() {
        let mut app = App::new_con(None, false);
        // CUATRO, Y LA QUE SE MIRA EN MEDIO: con la última, el recorte final al
        // número de pestañas tapaba el fallo y la prueba pasaba sin el arreglo.
        for k in 1..4 {
            app.tabs.push(ChatTab::new(k));
        }
        app.tabs_opened = 4;
        for (k, t) in app.tabs.iter_mut().enumerate() {
            t.title = format!("conversación {k}");
            t.log.push(ChatMsg::new(true, "x".into()));
        }
        app.tab = 2;
        app.cerrar_conversacion(0);
        assert_eq!(app.tabs[app.tab].title, "conversación 2", "cerrar otra ha cambiado la que se mira");
    }

    #[test]
    fn el_tab_en_el_buscador_no_ejecuta_la_orden_de_la_caja() {
        // Con «/clear» en la caja, un Tab en el buscador elegía la orden de la
        // paleta de debajo y vaciaba la conversación. Aquí con «/model», que no
        // borra nada si la prueba falla.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        app.tabs[0].input = "/model".into();
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ventana_con(&mut app, |k| match k {
            2 => vec![tecla(egui::Key::K, true, false)],
            3 => vec![tab.clone()],
            _ => vec![],
        });
        assert!(app.buscador.abierto);
        assert_eq!(app.tabs[0].input, "/model", "el Tab del buscador ha ejecutado la paleta de la caja");
    }

    #[test]
    fn el_tab_no_saca_el_foco_del_buscador() {
        // Lo que se escribe después de un Tab sigue yendo a la búsqueda. Sin
        // quitarlo, egui pasa el foco al siguiente campo —la caja—, y lo que se
        // tecleaba como búsqueda acababa escrito en la conversación.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ventana_con(&mut app, |k| match k {
            // El Tab, DOS fotogramas después de abrir: egui solo acepta que un
            // campo se quede el Tab cuando ya tenía el foco en el fotograma
            // anterior. Uno de por medio es más rápido de lo que pulsa nadie.
            1 => vec![tecla(egui::Key::K, true, false)],
            3 => vec![tab.clone()],
            4 => vec![egui::Event::Text("disco".into())],
            _ => vec![],
        });
        assert_eq!(app.buscador.texto, "disco", "tras un Tab, lo tecleado no va a la búsqueda");
        assert!(app.tabs[0].input.is_empty(), "lo tecleado en el buscador ha acabado en la caja");
    }

    #[test]
    fn con_la_hoja_de_atajos_encima_la_paleta_de_la_caja_no_coge_teclas() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        app.view = View::TerminalIa;
        app.tabs[0].input = "/model".into();
        app.hoja_abierta = true;
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ventana_con(&mut app, |k| if k == 3 { vec![tab.clone()] } else { vec![] });
        assert_eq!(app.tabs[0].input, "/model", "con la hoja encima, el Tab ha ejecutado la paleta de la caja");
    }

    #[test]
    fn el_boton_volver_a_proponer_trae_solo_el_comando_y_con_el_clic() {
        // El aviso de una respuesta cuyo paso ya no está lleva «Volver a
        // proponer». Esto lo PULSA, en la ventana entera: que traiga el comando, que
        // pida el clic, y que no traiga lo demás de la respuesta —aquí un fichero
        // propuesto, que solo crea un artefacto en memoria; una memoria se
        // escribiría en la base real, y por eso no se usa—.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let respuesta = "Propongo esto.\n<EXECUTE>Get-Service Spooler</EXECUTE>\n\
            <TOOL>writefile:C:\\temp\\lucy-prueba.txt|||hola</TOOL>";
        let prepara = |app: &mut App| {
            app.view = View::TerminalIa;
            app.tabs[0].log.push(ChatMsg::new(true, "mira el spooler".into()));
            app.tabs[0].log.push(ChatMsg::new(false, respuesta.into()));
        };
        let mut a = App::new_con(None, false);
        prepara(&mut a);
        let textos = ventana_con(&mut a, |_| vec![]);
        let boton = textos
            .iter()
            .find(|(s, _)| s == "Volver a proponer")
            .unwrap_or_else(|| panic!("el aviso no lleva «Volver a proponer»"))
            .1
            .center();
        let mut app = App::new_con(None, false);
        prepara(&mut app);
        let _ = ventana_con(&mut app, |k| match k {
            1 => vec![egui::Event::PointerMoved(boton)],
            2 => vec![egui::Event::PointerButton {
                pos: boton,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            3 => vec![egui::Event::PointerButton {
                pos: boton,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            _ => vec![],
        });
        i18n::set(previo);
        let plan = &app.tabs[0].ws.plan;
        assert_eq!(plan.len(), 1, "el botón no trae el comando: {plan:?}");
        assert!(plan[0].needs_human.is_some(), "el comando vuelto a proponer no pide el clic");
        assert!(app.tabs[0].ws.artifacts.is_empty(), "el botón ha vuelto a proponer el fichero");
    }

    #[test]
    fn preguntar_a_lucy_sin_nada_rellena_la_caja_y_no_manda() {
        // Con la franja vacía, «Preguntar a Lucy» abre una conversación con la
        // pregunta escrita y NO la manda: no gasta un turno que nadie pidió.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let prepara = |app: &mut App| {
            app.view = View::Dashboard;
            app.svc_medidos = true;
            app.lucy_plegada = true;
        };
        let mut a = App::new_con(None, false);
        prepara(&mut a);
        let textos = ventana_con(&mut a, |_| vec![]);
        let boton = textos
            .iter()
            .find(|(s, _)| s == "Preguntar a Lucy")
            .unwrap_or_else(|| panic!("la franja no lleva «Preguntar a Lucy»"))
            .1
            .center();
        let mut app = App::new_con(None, false);
        prepara(&mut app);
        let _ = ventana_con(&mut app, |k| match k {
            1 => vec![egui::Event::PointerMoved(boton)],
            2 => vec![egui::Event::PointerButton {
                pos: boton,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            3 => vec![egui::Event::PointerButton {
                pos: boton,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            _ => vec![],
        });
        i18n::set(previo);
        let t = &app.tabs[app.tab];
        assert!(t.input.starts_with("¿Cómo está "), "la caja no lleva la pregunta: {:?}", t.input);
        assert!(t.log.is_empty(), "ha mandado la pregunta sin que nadie lo pidiera");
        assert!(app.view == View::TerminalIa, "no lleva a la conversación");
    }

    fn pulsa_y_teclas(app: &mut App, ev: Vec<egui::Event>) {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput { events: ev, ..Default::default() }, |ctx| app.atajos(ctx));
    }
}
