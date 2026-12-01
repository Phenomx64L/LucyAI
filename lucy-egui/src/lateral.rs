//! El lateral: las conversaciones arriba y las herramientas del equipo debajo.
//!
//! ── LO QUE SUSTITUYE ─────────────────────────────────────────────────────────
//!
//! Un carril de 108 px con ocho módulos del mismo rango —Dashboard, Terminal IA,
//! NexShell, Visor de logs, Inventario, Compliance, Memoria, Configuración—, y en
//! Terminal IA una fila de pestañas encima del hilo. La conversación, que es el
//! producto, era el segundo de ocho destinos (hallazgo A1 de la auditoría UI/UX
//! del 13-nov-2026), y cerrar una pestaña la borraba (A3).
//!
//! Las cuatro aplicaciones con las que se comparó Lucy listan conversaciones en
//! el lateral, con «nueva» arriba. La decisión del dueño del producto fue «el
//! agente es la casa», con las herramientas del equipo a un clic: van debajo,
//! bajo «Este equipo», y no desaparecen.
//!
//! ── LOS NOMBRES DE LAS PANTALLAS NO CAMBIAN AQUÍ ─────────────────────────────
//!
//! La auditoría proponía renombrarlas (Tablero, Terminal, Registro, Cumplimiento)
//! y esa decisión sigue sin tomar. El lateral usa los de siempre — `View::label`.

use super::*;
use crate::archivo::Ficha;

/// El ancho del lateral. 248: el título de una conversación son, como mucho, los
/// 32 caracteres que deja `titles::recorta`, que a 13 px con Inter caben en unos
/// 200 px con el punto de estado y el aire.
pub(crate) const LATERAL_W: f32 = 248.0;

/// El alto de una fila del lateral: la de una conversación y la de una pantalla.
const FILA_W: f32 = 30.0;

/// En qué grupo de fecha cae una conversación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grupo {
    Hoy,
    Ayer,
    Semana,
    Antes,
}

impl Grupo {
    pub(crate) fn rotulo(self) -> &'static str {
        match self {
            Grupo::Hoy => i18n::tr("Hoy"),
            Grupo::Ayer => i18n::tr("Ayer"),
            Grupo::Semana => i18n::tr("Últimos 7 días"),
            Grupo::Antes => i18n::tr("Antes"),
        }
    }
}

/// El grupo de `usada` visto desde `ahora`, los dos en segundos desde 1970.
///
/// POR DÍA DEL CALENDARIO Y NO POR HORAS: algo de anoche a las once es «Ayer»
/// aunque sean las nueve de la mañana, que son diez horas. El calendario es el
/// LOCAL —el de la barra de tareas del operador—, y `desfase` son los segundos que
/// el huso añade a UTC; se pasa por argumento para que la cuenta sea pura.
pub(crate) fn grupo_de(usada: i64, ahora: i64, desfase: i64) -> Grupo {
    let dia = |t: i64| (t + desfase).div_euclid(86_400);
    match dia(ahora) - dia(usada) {
        d if d <= 0 => Grupo::Hoy,
        1 => Grupo::Ayer,
        2..=6 => Grupo::Semana,
        _ => Grupo::Antes,
    }
}

/// Los segundos que el huso horario local suma a UTC. Si el sistema no lo dice,
/// cero: los grupos saldrían por el día UTC, que se equivoca en unas horas y no
/// en lo que importa.
fn desfase_local() -> i64 {
    time::UtcOffset::current_local_offset()
        .map(|o| o.whole_seconds() as i64)
        .unwrap_or(0)
}

/// Una fila de la lista: abierta (en `tabs`) o cerrada (en el archivo).
pub(crate) struct Entrada {
    /// Índice en `tabs` si está abierta.
    pub abierta: Option<usize>,
    pub id: String,
    pub titulo: String,
    pub usada: i64,
}

/// Abiertas y cerradas, juntas, de la más reciente a la más antigua.
///
/// LAS ABIERTAS NO VAN APARTE: el lateral es una lista de conversaciones, no de
/// pestañas. Que una esté cargada en memoria es un detalle de cómo funciona Lucy,
/// no algo que el operador tenga que pensar; lo que sí se ve es si trabaja o si
/// espera una aprobación.
pub(crate) fn entradas(tabs: &[ChatTab], cerradas: &[Ficha]) -> Vec<Entrada> {
    let mut v: Vec<Entrada> = tabs
        .iter()
        .enumerate()
        .map(|(i, t)| Entrada {
            abierta: Some(i),
            id: t.sesion.clone(),
            titulo: if t.log.is_empty() {
                i18n::tr("Conversación nueva").to_string()
            } else {
                t.title.clone()
            },
            usada: t.usada,
        })
        .collect();
    // Una cerrada que por lo que sea también está abierta —se reabrió y el índice
    // todavía no se ha reescrito— sale una vez, la abierta.
    v.extend(cerradas.iter().filter(|f| !tabs.iter().any(|t| t.sesion == f.id)).map(|f| Entrada {
        abierta: None,
        id: f.id.clone(),
        titulo: f.titulo.clone(),
        usada: f.usada,
    }));
    v.sort_by_key(|e| std::cmp::Reverse(e.usada));
    v
}

impl App {
    /// La conversación en disco: lo que se guarda al cerrarla.
    fn ficha_de(t: &ChatTab) -> (Ficha, lucy_core::session::SavedTab) {
        // POR `Session::new`, Y NO A MANO: es ahí donde se aplican los topes —120
        // mensajes, 20.000 caracteres por campo—, «para que lo que se prueba sea lo
        // que se guarda». Una conversación cerrada no puede pesar más que una
        // abierta.
        let guardada = lucy_core::session::Session::new(
            vec![lucy_core::session::SavedTab {
                title: t.title.clone(),
                msgs: t.log.iter().map(|m| m.to_saved()).collect(),
            }],
            0,
        )
        .tabs
        .remove(0);
        let ficha = Ficha {
            id: t.sesion.clone(),
            titulo: t.title.clone(),
            creada: t.creada,
            usada: t.usada,
            mensajes: guardada.msgs.len(),
        };
        (ficha, guardada)
    }

    /// Archiva la conversación `i` antes de cerrarla. `Err` si no se pudo
    /// guardar: entonces NO se cierra (ver `cerrar_conversacion`).
    pub(crate) fn archiva(&mut self, i: usize) -> Result<(), String> {
        let Some(t) = self.tabs.get(i) else { return Ok(()) };
        // UNA CONVERSACIÓN SIN MENSAJES NO SE ARCHIVA: no hay nada que volver a
        // encontrar, y el historial se llenaría de «Conversación nueva».
        if t.log.is_empty() {
            return Ok(());
        }
        let (ficha, guardada) = Self::ficha_de(t);
        self.archivo.guarda(ficha, &guardada)
    }

    /// Vuelve a abrir una conversación cerrada y la pone delante.
    ///
    /// LO QUE VUELVE ES LO QUE SE GUARDÓ: título y mensajes. El plan no —es de
    /// aquel turno— y el automático tampoco: `ChatTab::new` lo deja apagado, y
    /// «un modo que ejecuta comandos sin que nadie los apruebe no puede volver
    /// encendido solo». El gasto empieza en cero: el de entonces ya está en el
    /// total de la sesión en la que se gastó.
    ///
    /// CON SU MISMO `sesion`: es el id con el que se apuntaron sus memorias y su
    /// cristal, así que lo que aprenda ahora cuelga de la misma conversación, y no
    /// se destila dos veces.
    pub(crate) fn reabre(&mut self, id: &str) {
        let Some(guardada) = self.archivo.carga(id) else {
            let m = i18n::tr("No se pudo abrir esa conversación: su fichero falta o no se entiende.");
            self.di(m);
            return;
        };
        let creada = self
            .archivo
            .fichas()
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.creada)
            .unwrap_or_else(ahora_epoch);
        let mut c = ChatTab::new(self.tabs_opened);
        self.tabs_opened += 1;
        c.sesion = id.to_string();
        c.creada = creada;
        c.usada = ahora_epoch();
        if !guardada.title.trim().is_empty() {
            c.title = guardada.title.clone();
        }
        c.log = guardada.msgs.iter().map(ChatMsg::from_saved).collect();
        self.tabs.push(c);
        self.tab = self.tabs.len() - 1;
        self.view = View::TerminalIa;
        let _ = self.archivo.saca(id);
    }

    /// Una conversación nueva. Si ya hay una abierta sin mensajes, se va a esa: no
    /// tiene sentido acumular «Conversación nueva» en la lista.
    pub(crate) fn nueva_conversacion(&mut self) {
        self.view = View::TerminalIa;
        if let Some(i) = self.tabs.iter().position(|t| t.log.is_empty() && !t.busy()) {
            self.tab = i;
            return;
        }
        self.tabs.push(ChatTab::new(self.tabs_opened));
        self.tabs_opened += 1;
        self.tab = self.tabs.len() - 1;
    }

    /// El lateral entero. Lo pinta `update` en un `SidePanel` de `LATERAL_W`.
    pub(crate) fn lateral(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;

        // ── LO DE ABAJO SE RESERVA PRIMERO ──────────────────────────────────────
        //
        // Las herramientas del equipo y Configuración tienen alto fijo; la lista
        // de conversaciones se lleva lo que quede y se desplaza. Al revés, cien
        // conversaciones empujarían las herramientas fuera de la ventana.
        egui::TopBottomPanel::bottom("lateral-equipo")
            .frame(egui::Frame::none().inner_margin(egui::Margin { top: 8.0, ..Default::default() }))
            .show_separator_line(false)
            .show_inside(ui, |ui| self.lateral_equipo(ui));

        // ── LA CABECERA DEL LATERAL, A LA ALTURA DE LA BARRA DE TÍTULO ─────────
        //
        // El lateral llega de arriba abajo, así que su franja de arriba es también
        // barra de título: se arrastra la ventana desde ella y el doble clic
        // maximiza, como en el resto de la barra. Lleva la marca y el botón de
        // plegar.
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), BARRA_TITULO), crate::ARRASTRE);
        if resp.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        } else if resp.is_pointer_button_down_on() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.painter().text(
            egui::pos2(r.left() + 10.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            i18n::tr("✦ Lucy"),
            theme::fuente(theme::Peso::Fuerte, theme::FS_BODY),
            theme::acc(),
        );
        let b = egui::Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), egui::vec2(theme::H_MD, theme::H_MD));
        let rb = ui.interact(b, egui::Id::new("lateral-plegar"), egui::Sense::click());
        superficie(ui, &rb, b, theme::capsule(theme::H_MD), theme::bg4());
        ui.painter().text(
            b.center(),
            egui::Align2::CENTER_CENTER,
            "«",
            theme::fuente(theme::Peso::Normal, theme::FS_BODY),
            if rb.hovered() { theme::txt() } else { theme::txt3() },
        );
        if rb.on_hover_text(i18n::tr("Ocultar el lateral")).clicked() {
            self.lateral_plegado = true;
        }
        ui.add_space(6.0);
        if self.fila_lateral(ui, icons::Icon::Plus, i18n::tr("Nueva conversación"), false, theme::txt()).clicked() {
            self.nueva_conversacion();
        }
        // EL BUSCADOR TIENE FILA, y no solo atajo: un atajo que no se ve en ningún
        // sitio no lo descubre nadie. La tecla va a la derecha, en tenue.
        let r = self.fila_lateral(ui, icons::Icon::Search, i18n::tr("Buscar"), self.buscador.abierto, theme::txt2());
        ui.painter().text(
            egui::pos2(r.rect.right() - 12.0, r.rect.center().y),
            egui::Align2::RIGHT_CENTER,
            atajos::Atajo::Buscar.tecla(),
            theme::fuente(theme::Peso::Normal, theme::FS_CAPTION),
            theme::faint(),
        );
        if r.clicked() {
            self.abre_el_buscador();
        }
        ui.add_space(10.0);

        let ahora = ahora_epoch();
        let desfase = desfase_local();
        let lista = entradas(&self.tabs, self.archivo.fichas());
        let mut accion: Option<Accion> = None;
        egui::ScrollArea::vertical()
            .id_salt("lateral-conversaciones")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut grupo: Option<Grupo> = None;
                for e in &lista {
                    let g = grupo_de(e.usada, ahora, desfase);
                    if grupo != Some(g) {
                        if grupo.is_some() {
                            ui.add_space(8.0);
                        }
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(g.rotulo())
                                    .size(theme::FS_CAPTION)
                                    .color(theme::faint()),
                            );
                        });
                        ui.add_space(2.0);
                        grupo = Some(g);
                    }
                    if let Some(a) = self.fila_conversacion(ui, e) {
                        accion = Some(a);
                    }
                }
            });

        match accion {
            Some(Accion::Ir(i)) => {
                self.tab = i;
                self.view = View::TerminalIa;
                self.borrar_pendiente = None;
            }
            Some(Accion::Cerrar(i)) => self.cerrar_conversacion(i),
            Some(Accion::Reabrir(id)) => {
                self.borrar_pendiente = None;
                self.reabre(&id);
            }
            Some(Accion::PedirBorrar(id)) => self.borrar_pendiente = Some(id),
            Some(Accion::Borrar(id)) => {
                self.borrar_pendiente = None;
                if let Err(e) = self.archivo.borra(&id) {
                    let m = i18n::trf("No se pudo borrar la conversación: {e}", &[("e", &e)]);
                    self.di(&m);
                }
            }
            Some(Accion::NoBorrar) => self.borrar_pendiente = None,
            None => {}
        }
    }

    /// Una fila del lateral con icono y texto. Devuelve su respuesta.
    fn fila_lateral(
        &self,
        ui: &mut egui::Ui,
        icono: icons::Icon,
        texto: &str,
        activa: bool,
        color: egui::Color32,
    ) -> egui::Response {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), FILA_W), egui::Sense::click());
        let r = rect.shrink2(egui::vec2(4.0, 1.0));
        if activa {
            ui.painter().rect_filled(r, egui::Rounding::same(theme::R_SM), theme::bg4());
        } else {
            superficie(ui, &resp, r, egui::Rounding::same(theme::R_SM), theme::bg4());
        }
        anillo(ui, &resp, r, egui::Rounding::same(theme::R_SM));
        icons::draw(ui.painter(), icono, egui::pos2(r.left() + 16.0, r.center().y), 15.0, if activa { theme::acc() } else { theme::txt3() });
        ui.painter().text(
            egui::pos2(r.left() + 32.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            texto,
            theme::fuente(if activa { theme::Peso::Medio } else { theme::Peso::Normal }, theme::FS_BODY),
            if activa { theme::txt() } else { color },
        );
        resp
    }

    /// La fila de una conversación. Devuelve lo que el operador pidió con ella.
    fn fila_conversacion(&self, ui: &mut egui::Ui, e: &Entrada) -> Option<Accion> {
        let pantalla = ui.ctx().screen_rect();
        let marca = carril_lucy::marca_de_conversacion(
            e.abierta == Some(self.tab),
            self.view,
            carril_lucy::carril_derecho(
                self.view,
                pantalla.width(),
                pantalla.height(),
                self.ws_plegado,
                true,
                self.lucy_plegada,
            ),
        );
        let activa = marca == carril_lucy::Marca::Centro;
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), FILA_W), egui::Sense::click());
        let r = rect.shrink2(egui::vec2(4.0, 1.0));

        // ¿Confirmando un borrado? Entonces la fila es la pregunta.
        if e.abierta.is_none() && self.borrar_pendiente.as_deref() == Some(e.id.as_str()) {
            ui.painter().rect_filled(r, egui::Rounding::same(theme::R_SM), theme::red_bg());
            let mut accion = None;
            let mut hijo = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(r.shrink2(egui::vec2(8.0, 0.0)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            hijo.label(
                egui::RichText::new(i18n::tr("¿Borrar para siempre?"))
                    .size(theme::FS_FOOTNOTE)
                    .color(theme::red()),
            );
            hijo.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(i18n::tr("No")).small().min_size(egui::vec2(0.0, theme::H_SM))).clicked() {
                    accion = Some(Accion::NoBorrar);
                }
                if ui
                    .add(egui::Button::new(egui::RichText::new(i18n::tr("Borrar")).color(theme::red())).small().min_size(egui::vec2(0.0, theme::H_SM)))
                    .clicked()
                {
                    accion = Some(Accion::Borrar(e.id.clone()));
                }
            });
            return accion;
        }

        if activa {
            ui.painter().rect_filled(r, egui::Rounding::same(theme::R_SM), theme::bg4());
        } else if marca == carril_lucy::Marca::AlLado {
            // AL LADO: con relleno y sin el peso de la que se mira en el centro.
            ui.painter().rect_filled(r, egui::Rounding::same(theme::R_SM), theme::bg3());
        } else {
            superficie(ui, &resp, r, egui::Rounding::same(theme::R_SM), theme::bg4());
        }
        anillo(ui, &resp, r, egui::Rounding::same(theme::R_SM));

        // EL ESTADO, EN UN PUNTO A LA IZQUIERDA: trabajando —el acento— o esperando
        // una aprobación —ámbar—. Es lo que hacía el «●» de la pestaña («sin él,
        // lanzar una tarea y cambiar de pestaña deja al operador sin saber si sigue
        // viva»), y ahora dice además si alguien tiene que decidir algo.
        let estado = e.abierta.and_then(|i| self.tabs.get(i)).and_then(|t| {
            if t.busy() {
                Some((theme::acc(), i18n::tr("Trabajando")))
            } else if paso_que_espera(&t.ws.plan, t.auto).is_some() {
                Some((theme::amber(), i18n::tr("Espera tu aprobación")))
            } else {
                None
            }
        });
        if let Some((c, _)) = estado {
            ui.painter().circle_filled(egui::pos2(r.left() + 10.0, r.center().y), 3.5, c);
        }

        // La acción de la derecha, solo con el ratón encima: cerrar una abierta
        // —queda en el historial— o borrar una cerrada.
        // SIN X CUANDO NO HACE NADA: la última abierta no se cierra, y una X que se
        // resalta y no responde es un control muerto a la vista.
        let puede_cerrar = e.abierta.is_some() && self.tabs.len() > 1;
        let con_accion = e.abierta.is_none() || puede_cerrar;
        let encima = (resp.hovered() || ui.rect_contains_pointer(r)) && con_accion;
        let ancho_accion = if encima { 24.0 } else { 0.0 };
        let mut accion = None;
        if encima {
            let x = egui::Rect::from_center_size(
                egui::pos2(r.right() - 14.0, r.center().y),
                egui::vec2(20.0, 20.0),
            );
            let rx = ui.interact(x, ui.id().with(("lateral-x", &e.id)), egui::Sense::click());
            if rx.hovered() {
                ui.painter().rect_filled(x, egui::Rounding::same(theme::R_XS), theme::bg3());
            }
            icons::draw(ui.painter(), icons::Icon::Close, x.center(), 11.0, theme::txt3());
            {
                let rx = rx.on_hover_text(if e.abierta.is_some() {
                    i18n::tr("Cerrar — queda en el historial")
                } else {
                    i18n::tr("Borrar para siempre")
                });
                if rx.clicked() {
                    accion = Some(match e.abierta {
                        Some(i) => Accion::Cerrar(i),
                        None => Accion::PedirBorrar(e.id.clone()),
                    });
                }
            }
        }

        // El título, truncado con «…» antes de la acción.
        let x0 = r.left() + 20.0;
        let ancho = (r.right() - 8.0 - ancho_accion - x0).max(0.0);
        let color = if activa {
            theme::txt()
        } else if e.abierta.is_some() {
            theme::txt2()
        } else {
            theme::txt3()
        };
        let mut job = egui::text::LayoutJob::simple_singleline(
            e.titulo.clone(),
            theme::fuente(if activa { theme::Peso::Medio } else { theme::Peso::Normal }, theme::FS_FOOTNOTE),
            color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(ancho);
        let galera = ui.fonts(|f| f.layout_job(job));
        let y = r.center().y - galera.size().y / 2.0;
        ui.painter().galley(egui::pos2(x0, y), galera, color);

        let resp = match estado {
            Some((_, que)) => resp.on_hover_text(format!("{} — {}", e.titulo, que)),
            None => resp.on_hover_text(&e.titulo),
        };
        if accion.is_none() && resp.clicked() {
            accion = Some(match e.abierta {
                Some(i) => Accion::Ir(i),
                None => Accion::Reabrir(e.id.clone()),
            });
        }
        accion
    }

    /// Las herramientas del equipo y Configuración, al pie del lateral.
    fn lateral_equipo(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(i18n::tr("Este equipo"))
                    .size(theme::FS_CAPTION)
                    .color(theme::faint()),
            );
        });
        ui.add_space(2.0);
        let mut ir: Option<View> = None;
        for v in View::ALL {
            if matches!(v, View::TerminalIa | View::Configuracion) {
                continue;
            }
            if self.fila_lateral(ui, v.icon(), v.label(), self.view == v, theme::txt2()).clicked() {
                ir = Some(v);
            }
        }
        ui.add_space(6.0);
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.left() + 8.0..=r.right() - 8.0, r.top(), egui::Stroke::new(1.0_f32, theme::filete()));
        ui.add_space(6.0);
        let v = View::Configuracion;
        if self.fila_lateral(ui, v.icon(), v.label(), self.view == v, theme::txt2()).clicked() {
            ir = Some(v);
        }
        ui.add_space(4.0);
        self.lateral_pie(ui);
        ui.add_space(4.0);
        if let Some(v) = ir {
            self.ir_a(v);
        }
    }
}

impl App {
    /// Ir a una pantalla. EL ÚNICO CAMINO, para que todos hagan lo mismo: el
    /// histórico de gasto se vuelve a pedir al entrar —lo que hacía el carril—, y
    /// Ctrl+, se lo saltaba (revisión de la fase 2).
    pub(crate) fn ir_a(&mut self, v: View) {
        // DESDE LA CONVERSACIÓN A UNA HERRAMIENTA, la conversación te sigue: se
        // despliega al lado. Plegar a Lucy es un solo interruptor guardado en
        // disco, y si se plegó en el tablero, abrir el Registro desde la
        // conversación la dejaba atrás. Entre herramientas se respeta lo que haya.
        if self.view == View::TerminalIa && v != View::TerminalIa {
            self.lucy_plegada = false;
        }
        // AL ENTRAR EN MEMORIA SE RELEE LA PESTAÑA QUE ESTUVIERA ABIERTA. «Lo
        // que recuerda» ya no tiene «↻ Recargar», y sin esto las memorias que
        // Lucy apuntó en la conversación de la que se viene no salían hasta
        // cambiar de pestaña y volver.
        if v == View::Memoria && self.view != View::Memoria {
            self.entra_en_pestana_de_memoria(self.mem_tab);
        }
        self.view = v;
        self.gasto_hist = None;
        // Lo que Lucy apuntó del operador puede haber cambiado en la
        // conversación de la que se viene: se relee, como el gasto.
        self.perfil_l = None;
    }

    /// La bandeja de avisos, en Configuración › Avanzado.
    ///
    /// LA PESTAÑA TAMBIÉN, y es lo que hace que el clic sirva. Desde que
    /// Configuración tiene dos, la bandeja vive en «Avanzado», y esto solo
    /// cambiaba de vista: si la última pestaña usada era «Esencial», el
    /// «◆ N sin leer» del lateral abría la bandeja donde no se pinta. Y el
    /// scroll: «Avanzado» recuerda el suyo, así que el panel pide que lo lleven
    /// a la vista la primera vez que se pinta. Ver `avisos_a_la_vista`.
    pub(crate) fn abre_los_avisos(&mut self) {
        self.ir_a(View::Configuracion);
        self.pestana_ajustes = PestanaAjustes::Avanzado;
        self.avisos_abiertos = true;
        self.avisos_a_la_vista = true;
        self.avisos_l = None;
    }

    /// Lo del pie del lateral, en pequeño, para la barra de título con el lateral
    /// plegado: los avisos sin leer, un punto del color del estado del equipo
    /// —el nombre, el estado y cuánto lleva encendido, al pasar el ratón— y el PTY
    /// si no arrancó.
    ///
    /// PLEGADO NO ES ESCONDIDO. Sin esto, con el lateral plegado —y se guarda
    /// plegado entre arranques— los avisos del vigilante no se veían en ningún
    /// sitio. Lo encontró la revisión de la fase 2.
    pub(crate) fn estado_compacto(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = 8.0;
        if self.avisos_sin_ver > 0 {
            let texto = i18n::trf("◆ {n} sin leer", &[("n", &self.avisos_sin_ver.to_string())]);
            if ui
                .add(
                    egui::Label::new(egui::RichText::new(texto).size(theme::FS_FOOTNOTE).color(theme::amber()))
                        .sense(egui::Sense::click()),
                )
                .on_hover_text(i18n::tr(
                    "Avisos del vigilante que no has marcado como leídos. Se gestionan en Configuración.",
                ))
                .clicked()
            {
                self.abre_los_avisos();
            }
        }
        use lucy_core::thresholds::Nivel;
        let (color, _) = color_nivel(self.salud.nivel);
        let estado = match self.salud.nivel {
            Nivel::Critico => "Crítico",
            Nivel::Aviso => "Atención",
            Nivel::Ok => "Saludable",
        };
        let encendido = self.sys.snapshot().uptime_secs;
        let (p, resp) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(p.center(), 3.5, color);
        resp.on_hover_text(format!(
            "{} · {} · {}",
            lucy_core::system::hostname(),
            i18n::tr(estado),
            i18n::trf("Encendido hace {t}", &[("t", &fmt_uptime(encendido))])
        ));
        if self.pty.is_none() {
            ui.label(egui::RichText::new("✕ PTY").size(theme::FS_CAPTION).color(theme::amber()))
                .on_hover_text(i18n::tr("El terminal de este equipo no arrancó: la pantalla Terminal no está disponible."));
        }
    }

    /// Lo de la línea de bajo la caja que es de todo el programa —el modo privado,
    /// el fijado, el automático de la conversación—, en la barra de título cuando
    /// la caja no se ve: en el tablero con Lucy plegada, por ejemplo. Lo decía la
    /// barra de estado en todas las vistas, y al quitarla se quedó sin sitio.
    ///
    /// Se pinta de derecha a izquierda, dentro de la zona derecha de la barra.
    pub(crate) fn marcas_de_la_barra(&self, ui: &mut egui::Ui) {
        let t = &self.tabs[self.tab];
        let marca = |ui: &mut egui::Ui, texto: String, color: egui::Color32| {
            ui.label(egui::RichText::new(texto).size(theme::FS_CAPTION).color(color))
        };
        if self.privacy {
            marca(ui, i18n::tr("privado").to_string(), theme::acc()).on_hover_text(i18n::tr(
                "Modo privacidad: nada sale de este equipo. Solo modelos locales de Ollama. Se apaga con /privacy.",
            ));
        }
        if let Some(p) = &self.preset {
            marca(ui, i18n::trf("modo {p}", &[("p", p)]), theme::acc()).on_hover_text(i18n::tr(
                "Un skill fijado enmarca todas las respuestas. Se quita con /preset clear.",
            ));
        }
        if t.auto {
            let (usados, tope) = (t.loops, self.max_loops);
            marca(ui, format!("auto {usados}/{tope}"), if usados >= tope { theme::amber() } else { theme::acc() })
                .on_hover_text(i18n::tr(
                    "Pasos que Lucy ha encadenado sola en esta orden. Al llegar al tope se apaga y sigue aprobando el operador.",
                ));
        }
    }

    /// El pie del lateral: los avisos sin leer, y el equipo con su estado.
    ///
    /// ── LO QUE ERA DE LA BARRA DE ESTADO Y DE LA CABECERA ──────────────────────
    ///
    /// El nombre del equipo salía DOS veces —en la cabecera y en la barra de
    /// estado, en mayúsculas—, su estado en la cabecera, «Encendido hace 23m» al
    /// lado, el PTY y los avisos sin leer en la barra (hallazgo A5: el mismo dato en
    /// tres y cuatro sitios). Aquí va una vez: un punto del color del estado, el
    /// nombre y la palabra; lo de cuánto lleva encendido, al pasar el ratón; y el
    /// PTY solo si NO arrancó, que es cuando hay algo que decir.
    fn lateral_pie(&mut self, ui: &mut egui::Ui) {
        if self.avisos_sin_ver > 0 {
            let texto = i18n::trf("◆ {n} sin leer", &[("n", &self.avisos_sin_ver.to_string())]);
            let r = ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(egui::RichText::new(texto).size(theme::FS_FOOTNOTE).color(theme::amber()))
                        .sense(egui::Sense::click()),
                )
            });
            if r.inner
                .on_hover_text(i18n::tr(
                    "Avisos del vigilante que no has marcado como leídos. Se gestionan en Configuración.",
                ))
                .clicked()
            {
                self.abre_los_avisos();
            }
        }
        use lucy_core::thresholds::Nivel;
        let (color, _) = color_nivel(self.salud.nivel);
        let estado = match self.salud.nivel {
            Nivel::Critico => "Crítico",
            Nivel::Aviso => "Atención",
            Nivel::Ok => "Saludable",
        };
        let encendido = self.sys.snapshot().uptime_secs;
        let r = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(10.0);
            let (p, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(p.center(), 3.5, color);
            ui.label(
                egui::RichText::new(lucy_core::system::hostname())
                    .size(theme::FS_FOOTNOTE)
                    .color(theme::txt3()),
            );
            ui.label(egui::RichText::new(i18n::tr(estado)).size(theme::FS_FOOTNOTE).color(color));
            if self.pty.is_none() {
                ui.label(egui::RichText::new("✕ PTY").size(theme::FS_CAPTION).color(theme::amber()))
                    .on_hover_text(i18n::tr(
                        "El terminal de este equipo no arrancó: la pantalla Terminal no está disponible.",
                    ));
            }
        });
        r.response
            .on_hover_text(i18n::trf("Encendido hace {t}", &[("t", &fmt_uptime(encendido))]));
    }
}

/// Lo que el operador pidió desde el lateral en este fotograma. Se aplica al
/// final, fuera del pintado: dentro, `self` está prestado.
enum Accion {
    Ir(usize),
    Cerrar(usize),
    Reabrir(String),
    PedirBorrar(String),
    Borrar(String),
    NoBorrar,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_grupos_van_por_dia_del_calendario_y_no_por_horas() {
        // 9-nov-2026 a las 09:00 en México central (UTC-6), o sea 15:00 UTC.
        let ahora = 1_794_236_400_i64;
        let mx = -6 * 3600;
        // Anoche a las 23:00 locales son diez horas, y es «Ayer», no «Hoy». EN UTC
        // ES EL MISMO DÍA —las 05:00 del 9—: si el huso no se aplicara, saldría
        // «Hoy». La primera versión de esta prueba escogió una hora que daba «Ayer»
        // en los dos calendarios y sobrevivía a quitar el huso.
        let anoche = ahora - 10 * 3600;
        assert_eq!(grupo_de(anoche, ahora, mx), Grupo::Ayer);
        assert_eq!(grupo_de(anoche, ahora, 0), Grupo::Hoy, "el caso no distingue el huso");
        // Esta mañana, «Hoy».
        assert_eq!(grupo_de(ahora - 3600, ahora, mx), Grupo::Hoy);
        assert_eq!(grupo_de(ahora - 3 * 86_400, ahora, mx), Grupo::Semana);
        assert_eq!(grupo_de(ahora - 30 * 86_400, ahora, mx), Grupo::Antes);
        // Y una fecha del futuro —un reloj que se movió— no rompe nada: es de hoy.
        assert_eq!(grupo_de(ahora + 86_400, ahora, mx), Grupo::Hoy);
    }

    /// Una `App` de prueba con dos conversaciones abiertas, la primera con algo
    /// dentro. `vivo = false`: el archivo va en memoria y nada toca el disco.
    fn app_con_dos() -> App {
        let mut app = App::new_con(None, false);
        app.tabs[0].log.push(ChatMsg::new(true, "mira los servicios".into()));
        app.tabs[0].log.push(ChatMsg::new(false, "Los he mirado.".into()));
        app.tabs[0].title = "los servicios".into();
        app.tabs.push(ChatTab::new(1));
        app.tabs_opened = 2;
        app
    }

    /// La máquina del operador, vedada mientras viva lo que devuelve, y lo que
    /// Configuración leería de ella al pintar, ya dado.
    ///
    /// LAS GUARDIAS DE LA FASE 4 PINTABAN CONFIGURACIÓN CON EL CREDENTIAL
    /// MANAGER DE VERDAD: «Esencial» pregunta por la pista de cada proveedor y,
    /// sin máquina de prueba puesta, eso es `keys::hint`. Y «Probar» y «Quitar»,
    /// que solo salen por clave guardada, son justo los que 0a47fad subió a 24:
    /// en una máquina sin claves la guardia no los medía, y en la del operador
    /// medía lo que él tuviera guardado (revisión final, hallazgo 11). CON LAS
    /// SEIS GUARDADAS, para que salgan todos se corra donde se corra. Lo demás
    /// que se lee al pintar —el gasto, lo apuntado del operador— lo da
    /// `da_lo_leido`, y lo que quedara sin dar cae con su nombre.
    fn sin_la_maquina(app: &mut App) -> crate::maquina_de_prueba::Turno {
        let t = crate::maquina_de_prueba::Turno::toma();
        crate::las_ocho_vistas::da_lo_leido(app);
        let todas: Vec<&'static str> = lucy_core::keys::PROVIDERS.iter().map(|(k, _, _)| *k).collect();
        crate::maquina_de_prueba::sin_maquina(&todas);
        t
    }

    /// Lo que tiene el foco, como se compara entre la ida y la vuelta.
    fn donde(p: &Option<Parada>) -> String {
        match p {
            Some(p) => format!("«{}» en ({:.0},{:.0})", p.nombre, p.caja.min.x, p.caja.min.y),
            None => "nada".into(),
        }
    }

    /// INSTRUMENTO. Las paradas del tabulador por vista, con los saltos que
    /// metió la app para llegar a cada una: dónde están las superficies.
    #[test]
    #[ignore]
    fn instrumento_tabulador() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        i18n::set(i18n::Lang::Es);
        for v in View::ALL {
            let mut app = app_con_dos();
            for i in 0..40 {
                app.tabs[0].log.push(ChatMsg::new(i % 2 == 0, "Una línea de la conversación que ocupa su sitio.".into()));
            }
            app.view = v;
            let _m = sin_la_maquina(&mut app);
            let t = Tabulador::nuevo(&mut app);
            println!("== {}", v.label());
            for k in 0..70 {
                let p = t.paso(&mut app, false);
                println!("  {k:>2} {} saltos={}", donde(&p), p.as_ref().map(|p| p.saltos).unwrap_or(0));
            }
        }
    }

    #[test]
    fn el_tabulador_de_mas_no_se_salta_el_control_de_al_lado_en_ningun_sentido() {
        // Revisión final, hallazgo 1. El tabulador de más que salta una
        // superficie se pedía dos veces, y el segundo se llevaba el foco del
        // control bueno al siguiente: hacia delante se saltaba el control de
        // detrás de cada superficie, y hacia atrás el de delante.
        //
        // SE MIRA COMO IDA Y VUELTA: unos pasos con Tab y los mismos menos uno
        // con Mayús+Tab tienen que volver por las mismas paradas, en orden
        // inverso. Un salto de más en cualquiera de los dos sentidos descuadra
        // las dos listas. Y TIENE QUE HABER UNA SUPERFICIE POR MEDIO, con al
        // menos dos controles detrás en la ida —el que se saltaba y el que
        // ganaba el foco en su lugar— y uno delante, o esto pasaría en verde sin
        // probar nada.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut malos = Vec::new();
        let mut con_superficie = 0;
        for v in View::ALL {
            let mut app = app_con_dos();
            for i in 0..40 {
                app.tabs[0].log.push(ChatMsg::new(i % 2 == 0, "Una línea de la conversación que ocupa su sitio.".into()));
            }
            app.view = v;
            let _m = sin_la_maquina(&mut app);
            let t = Tabulador::nuevo(&mut app);
            // TREINTA Y NO VEINTICUATRO: la primera superficie de cada vista —el
            // historial de la conversación de Lucy— cae en la parada 22, y con
            // 24 no le quedaban dos controles detrás. Así la prueba no veía
            // ninguna y caía por «ninguna vista tiene una superficie».
            const N: usize = 30;
            let ida: Vec<Option<Parada>> = (0..N).map(|_| t.paso(&mut app, false)).collect();
            let vuelta: Vec<Option<Parada>> = (0..N - 1).map(|_| t.paso(&mut app, true)).collect();
            let esperado: Vec<String> = ida[..N - 1].iter().rev().map(donde).collect();
            let visto: Vec<String> = vuelta.iter().map(donde).collect();
            if esperado != visto {
                let ida: Vec<String> = ida.iter().map(donde).collect();
                malos.push(format!("{}:\n    ida    {}\n    vuelta {}", v.label(), ida.join(" → "), visto.join(" → ")));
            }
            if ida.iter().enumerate().any(|(k, p)| k >= 1 && k + 2 < N && p.as_ref().is_some_and(|p| p.saltos > 0)) {
                con_superficie += 1;
            }
        }
        i18n::set(previo);
        assert!(malos.is_empty(), "la vuelta no deshace la ida:\n  {}", malos.join("\n  "));
        // LA MITAD DE LAS VISTAS AL MENOS: hoy son las ocho. Si una superficie
        // deja de estar entre dos controles en una vista, la prueba sigue
        // mirando las otras; si dejan de estarlo casi todas, ya no prueba nada.
        assert!(
            con_superficie * 2 >= View::ALL.len(),
            "solo {con_superficie} vistas tienen una superficie con controles a los dos lados"
        );
    }

    #[test]
    fn cerrar_archiva_y_reabrir_devuelve_la_conversacion_sin_plan_ni_automatico() {
        let mut app = app_con_dos();
        let id = app.tabs[0].sesion.clone();
        // Lo que NO tiene que volver: el automático encendido y un paso esperando.
        app.tabs[0].auto = true;
        app.tabs[0].ws.plan_append(lucy_core::agent::PlanStep {
            detail: "Stop-Service Spooler".into(),
            ..Default::default()
        });
        app.cerrar_conversacion(0);
        assert_eq!(app.tabs.len(), 1, "no se ha cerrado");
        assert_eq!(app.archivo.fichas().len(), 1, "cerrar no la ha archivado: se ha perdido");
        assert_eq!(app.archivo.fichas()[0].id, id);

        app.reabre(&id);
        let t = app.tabs.last().unwrap();
        assert_eq!(app.tab, app.tabs.len() - 1, "la reabierta no se pone delante");
        assert_eq!(t.sesion, id, "vuelve con otro id: sus memorias quedarían huérfanas");
        assert_eq!(t.title, "los servicios");
        assert_eq!(t.log.len(), 2);
        assert!(!t.auto, "una conversación reabierta vuelve con el automático encendido");
        assert!(t.ws.plan.is_empty(), "una conversación reabierta trae su plan de entonces");
        assert!(app.archivo.fichas().is_empty(), "abierta y en el historial a la vez");
    }

    #[test]
    fn nunca_se_queda_sin_ninguna_abierta_y_una_vacia_no_se_archiva() {
        let mut app = App::new_con(None, false);
        app.tabs[0].log.push(ChatMsg::new(true, "hola".into()));
        app.cerrar_conversacion(0);
        assert_eq!(app.tabs.len(), 1, "se ha cerrado la única: no queda dónde escribir");
        // Con dos, cerrar la VACÍA no llena el historial de «Conversación nueva».
        app.tabs.push(ChatTab::new(1));
        app.cerrar_conversacion(1);
        assert_eq!(app.tabs.len(), 1);
        assert!(app.archivo.fichas().is_empty(), "una conversación vacía se ha archivado");
    }

    #[test]
    fn nueva_conversacion_reutiliza_la_vacia_en_vez_de_apilar() {
        let mut app = app_con_dos();
        app.tab = 0;
        app.nueva_conversacion();
        assert_eq!(app.tabs.len(), 2, "abre otra teniendo una vacía");
        assert_eq!(app.tab, 1, "no se va a la vacía");
        // Sin ninguna vacía, sí abre una.
        app.tabs[1].log.push(ChatMsg::new(true, "otra".into()));
        app.nueva_conversacion();
        assert_eq!(app.tabs.len(), 3);
        assert_eq!(app.tab, 2);
        assert!(app.view == View::TerminalIa, "nueva conversación no lleva a la conversación");
    }

    /// Un almacén de eframe en memoria: lo que `save` escribe y `new_con` lee.
    #[derive(Default)]
    struct Almacen(std::collections::HashMap<String, String>);
    impl eframe::Storage for Almacen {
        fn get_string(&self, k: &str) -> Option<String> {
            self.0.get(k).cloned()
        }
        fn set_string(&mut self, k: &str, v: String) {
            self.0.insert(k.to_string(), v);
        }
        fn flush(&mut self) {}
    }

    #[test]
    fn una_conversacion_abierta_conserva_su_id_y_sus_fechas_al_reiniciar() {
        // EL FALLO QUE ESTO CIERRA: cada arranque le daba a la misma conversación
        // otro `sesion` —el id de sus memorias y su cristal— y la fecha del
        // arranque. Con el id cambiado, una conversación que ya tenía cristal se
        // podía destilar otra vez; con la fecha cambiada, el lateral la ponía en
        // «Hoy» aunque fuera de la semana pasada.
        let mut app = app_con_dos();
        app.tabs[0].sesion = "egui-1794214800-0".into();
        app.tabs[0].creada = 1_000;
        app.tabs[0].usada = 2_000;
        let mut almacen = Almacen::default();
        eframe::App::save(&mut app, &mut almacen);
        let otra = App::new_con(Some(&almacen), false);
        assert_eq!(otra.tabs.len(), 2);
        assert_eq!(otra.tabs[0].sesion, "egui-1794214800-0", "el id no sobrevive al reinicio");
        assert_eq!((otra.tabs[0].creada, otra.tabs[0].usada), (1_000, 2_000));
        assert_eq!(otra.tabs[0].log.len(), 2);
    }

    #[test]
    fn el_id_y_las_fechas_de_las_abiertas_hacen_el_viaje_de_ida_y_vuelta() {
        let mut a = ChatTab::new(0);
        a.sesion = "egui-1794214800-0".into();
        a.creada = 100;
        a.usada = 200;
        let j = escribe_abiertas(std::slice::from_ref(&a));
        assert_eq!(lee_abiertas(&j), vec![("egui-1794214800-0".to_string(), 100, 200)]);
        // Lo que no se entiende no tumba nada: sale vacío, y entonces no casa.
        assert!(lee_abiertas("{roto").is_empty());
        assert!(lee_abiertas("[{\"id\":3}]").is_empty());
    }

    #[test]
    fn el_lateral_pinta_conversaciones_arriba_y_el_equipo_debajo() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut app = app_con_dos();
        // Una cerrada de hace un mes, en el historial.
        let (ficha, tab) = App::ficha_de(&app.tabs[0]);
        app.archivo
            .guarda(Ficha { id: "egui-1-9".into(), titulo: "la vieja".into(), usada: 1, ..ficha }, &tab)
            .unwrap();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(LATERAL_W, 800.0))),
            ..Default::default()
        };
        let mut textos: Vec<(String, egui::Rect)> = Vec::new();
        for _ in 0..2 {
            textos.clear();
            let salida = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| app.lateral(ui));
            });
            fn recorre(s: &egui::Shape, t: &mut Vec<(String, egui::Rect)>) {
                match s {
                    egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, t)),
                    _ => {}
                }
            }
            for cs in &salida.shapes {
                recorre(&cs.shape, &mut textos);
            }
        }
        i18n::set(previo);
        let y = |aguja: &str| {
            textos
                .iter()
                .find(|(s, _)| s == aguja)
                .unwrap_or_else(|| panic!("el lateral no pinta «{aguja}»: {:?}", textos.iter().map(|(s, _)| s).collect::<Vec<_>>()))
                .1
                .top()
        };
        // Arriba «nueva», luego las conversaciones con su grupo, la cerrada en
        // el suyo, y debajo de todo el equipo y Configuración.
        assert!(y("Nueva conversación") < y("Buscar") && y("Buscar") < y("Hoy"), "falta la fila del buscador");
        assert!(y("Hoy") < y("los servicios"));
        assert!(y("los servicios") < y("Antes") && y("Antes") < y("la vieja"));
        assert!(y("la vieja") < y("Este equipo"), "las herramientas no van debajo");
        assert!(y("Este equipo") < y("Dashboard") && y("Dashboard") < y("Configuración"));
        // LOS NOMBRES DE LA FASE 3: cada pantalla por lo que es. «NexShell» era el
        // terminal y «Terminal IA» la conversación, al revés de lo que decían.
        for nuevo in ["Terminal", "Registro", "Cumplimiento"] {
            assert!(textos.iter().any(|(s, _)| s == nuevo), "el lateral no dice «{nuevo}»");
        }
        for viejo in ["NexShell", "Visor de logs", "Compliance", "Terminal IA"] {
            assert!(!textos.iter().any(|(s, _)| s == viejo), "el lateral sigue diciendo «{viejo}»");
        }
        // La vacía sale como lo que es, no como «Terminal 2».
        assert!(textos.iter().any(|(s, _)| s == "Conversación nueva"));
        assert!(!textos.iter().any(|(s, _)| s.starts_with("Terminal 2")));
    }

    /// La ventana entera, pintada con `fotograma` como la pinta `update`, a
    /// 1280×800: cada texto con su rectángulo.
    fn ventana(app: &mut App) -> Vec<(String, egui::Rect)> {
        ventana_de(app, 1280.0)
    }

    /// Lo mismo, a `ancho`×800.
    fn ventana_de(app: &mut App, ancho: f32) -> Vec<(String, egui::Rect)> {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ancho, 800.0))),
            ..Default::default()
        };
        let mut textos: Vec<(String, egui::Rect)> = Vec::new();
        for _ in 0..3 {
            textos.clear();
            let salida = ctx.run(input.clone(), |ctx| app.fotograma(ctx));
            fn recorre(s: &egui::Shape, t: &mut Vec<(String, egui::Rect)>) {
                match s {
                    egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, t)),
                    _ => {}
                }
            }
            for cs in &salida.shapes {
                recorre(&cs.shape, &mut textos);
            }
        }
        textos
    }

    /// Lo que se puede pulsar en la ventana entera, con su caja y su nombre,
    /// leído del árbol de accesibilidad que egui monta para los lectores de
    /// pantalla: cada widget que siente el clic lleva el verbo «Click».
    ///
    /// Y SI ES UN ICONO, que se mira en lo PINTADO y no en el árbol: un icono es
    /// lo que no lleva dentro ni una letra ni una cifra. Ver `es_icono`.
    fn objetivos(app: &mut App, ancho: f32) -> Vec<(egui::Rect, String, bool)> {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ancho, 800.0))),
            ..Default::default()
        };
        fn textos(s: &egui::Shape, t: &mut Vec<(String, egui::Rect)>) {
            match s {
                egui::Shape::Text(x) => t.push((x.galley.text().to_string(), x.galley.rect.translate(x.pos.to_vec2()))),
                egui::Shape::Vec(v) => v.iter().for_each(|s| textos(s, t)),
                _ => {}
            }
        }
        let mut fuera = Vec::new();
        for _ in 0..3 {
            fuera.clear();
            let salida = ctx.run(input.clone(), |ctx| app.fotograma(ctx));
            let mut pintado = Vec::new();
            for cs in &salida.shapes {
                textos(&cs.shape, &mut pintado);
            }
            let Some(arbol) = salida.platform_output.accesskit_update else { continue };
            for (_, n) in &arbol.nodes {
                // El texto de una etiqueta se puede seleccionar, así que siente
                // el clic: no es un objetivo.
                if n.default_action_verb().is_none() || n.is_disabled() || n.role() == egui::accesskit::Role::Label {
                    continue;
                }
                let Some(b) = n.bounds() else { continue };
                let r = egui::Rect::from_min_max(
                    egui::pos2(b.x0 as f32, b.y0 as f32),
                    egui::pos2(b.x1 as f32, b.y1 as f32),
                );
                fuera.push((r, format!("{:?} {}", n.role(), n.name().unwrap_or_default()), es_icono(r, &pintado)));
            }
        }
        fuera
    }

    /// Si el objetivo de caja `r` es un icono: menos de 40 de lado y nada
    /// pintado dentro que lleve una letra o una cifra.
    ///
    /// ANTES ERA «SIN ROL Y SIN NOMBRE» en el árbol de accesibilidad, y así solo
    /// contaban los `allocate_exact_size` sin `widget_info`. Un
    /// `Button::new("⌫")` lleva rol y su glifo como nombre, y «⋯» de Memoria se
    /// llama «Más acciones»: a los dos se les pedía 24 en vez de 28, y bajar los
    /// glifos de Terminal a 24 pasaba en verde (revisión final, hallazgo 12). Y
    /// al revés: darle nombre a un icono para el lector de pantalla —lo que
    /// pide la accesibilidad— lo sacaba de la regla. Lo que hace difícil
    /// acertarle es lo que se VE, así que se mira lo que se ve.
    fn es_icono(r: egui::Rect, pintado: &[(String, egui::Rect)]) -> bool {
        r.width().max(r.height()) < 40.0
            && !pintado.iter().any(|(s, t)| r.contains(t.center()) && s.chars().any(char::is_alphanumeric))
    }

    /// Los objetivos de `o` que no llegan a su suelo: 28 un icono, 24 lo demás.
    /// Las asas de redimensionar —el borde de la ventana, la raya entre
    /// paneles— miden 6 px o menos a propósito y egui ensancha su zona de
    /// agarre por su cuenta, así que no cuentan.
    fn pequenos(o: &[(egui::Rect, String, bool)]) -> Vec<String> {
        let mut malos = Vec::new();
        for (r, n, icono) in o {
            let lado = r.width().min(r.height());
            let suelo = if *icono { theme::H_MD } else { theme::H_SM };
            if lado > 8.0 && lado + 0.5 < suelo {
                malos.push(format!("«{n}» {:.0}×{:.0} en ({:.0},{:.0}) (pide {suelo})", r.width(), r.height(), r.min.x, r.min.y));
            }
        }
        malos
    }

    /// Lo que miden las guardias de objetivos: las ocho vistas como se abren, y
    /// los estados que solo salen tocando algo.
    ///
    /// UN SOLO ESTADO POR VISTA DEJABA FUERA lo que no se pinta al abrir: la
    /// tira de Lucy plegada, con un icono de 22, y las etiquetas de una memoria
    /// desplegada con el detalle (Ctrl+O), de 20 de alto (revisión final,
    /// hallazgo 20). Y «Avanzado» de Configuración, que no se pintaba nunca:
    /// sus «×», sus «−» y «+», y la casilla de la redacción.
    fn estados_a_medir() -> Vec<(String, App)> {
        let mut fuera: Vec<(String, App)> = View::ALL
            .iter()
            .map(|v| {
                let mut app = app_con_dos();
                app.view = *v;
                (v.label().to_string(), app)
            })
            .collect();
        let mut app = app_con_dos();
        app.view = View::Configuracion;
        app.pestana_ajustes = crate::PestanaAjustes::Avanzado;
        fuera.push(("Configuración, Avanzado".into(), app));
        let mut app = app_con_dos();
        app.view = View::Dashboard;
        app.lucy_plegada = true;
        fuera.push(("Dashboard, Lucy plegada".into(), app));
        // Y con «Siempre presente» lleno: con el detalle, cada principio lleva
        // su casilla y cada hecho del núcleo su chincheta, y ninguno de los dos
        // salía en la Memoria vacía de las ocho vistas.
        let mut app = app_con_memorias();
        app.mem_abierta = Some(format!("u:{}", 930));
        app.detalle = true;
        app.principios_l = Some(Ok(vec![lucy_core::principles::Principio {
            id: 1,
            nombre: String::new(),
            regla: "En producción, avisa antes de reiniciar".into(),
            ambito: None,
            prioridad: 1,
            activo: true,
        }]));
        app.nucleo_l = Some(Ok(vec![lucy_core::memory::CoreMemoryEntry {
            id: "n1".into(),
            section: "environment".into(),
            key: "dominio".into(),
            value: "corp.local".into(),
            pinned: true,
            created_at: 0,
            updated_at: 0,
            decay_score: Some(1.0),
        }]));
        fuera.push(("Memoria, desplegada con el detalle".into(), app));
        fuera
    }

    #[test]
    fn todo_lo_que_se_pulsa_mide_24_y_un_icono_suelto_28() {
        // Hallazgo E4 de la auditoría UI/UX: los iconos bajo cada mensaje y los de
        // la cabecera rondaban los 16 px, y un `small_button` de egui mide lo que
        // su texto, unos 20. El plan pide objetivos de 28: un icono sin rótulo
        // pide 28 —es el que más cuesta acertar— y un botón con texto, el suelo
        // de control de la escala, `H_SM`.
        //
        // SE MIDE LO QUE EGUI LE DA AL LECTOR DE PANTALLA: cada widget que siente
        // el clic, con su caja. Ver `objetivos`, `es_icono` y `pequenos`.
        //
        // SIN LA MÁQUINA DEL OPERADOR: Configuración pintada aquí leía el
        // Credential Manager. Ver `sin_la_maquina`.
        //
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut malos = Vec::new();
        let mut medidos = std::collections::BTreeMap::new();
        for (estado, mut app) in estados_a_medir() {
            let _m = sin_la_maquina(&mut app);
            let o = objetivos(&mut app, 1280.0);
            medidos.insert(estado.clone(), o.iter().map(|(_, n, i)| (n.clone(), *i)).collect::<Vec<_>>());
            malos.extend(pequenos(&o).into_iter().map(|m| format!("{estado}: {m}")));
        }
        i18n::set(previo);
        // QUE DE VERDAD SE MIDIÓ LO QUE ESTO PROMETE, o la guardia pasaría en
        // verde sin mirarlo: «Probar» y «Quitar» salen solo con clave guardada,
        // la casilla sin texto solo en «Avanzado», la tira plegada solo plegada,
        // las etiquetas solo con el detalle, y los glifos de Terminal, «⋯» y esa
        // casilla tienen que contar como iconos.
        let hay = |estado: &str, que: &dyn Fn(&(String, bool)) -> bool, dicho: &str| {
            let o = &medidos[estado];
            assert!(o.iter().any(que), "{estado}: no se midió {dicho}: {o:?}");
        };
        hay("Configuración", &|(n, _)| n == "Button Probar", "«Probar»");
        hay("Configuración", &|(n, _)| n == "Button Quitar", "«Quitar»");
        hay("Configuración", &|(n, _)| n == "Button ↻ Redetectar", "«Redetectar»");
        hay("Configuración, Avanzado", &|(n, i)| *i && n == "CheckBox ", "la casilla sin texto como icono");
        hay("Dashboard, Lucy plegada", &|(n, i)| *i && n.contains("Volver a abrir el carril"), "la tira plegada como icono");
        hay("Memoria, desplegada con el detalle", &|(n, i)| !*i && n == "Button auto", "la etiqueta «auto»");
        hay("Terminal", &|(n, i)| *i && n == "Button ⌫", "«⌫» como icono");
        hay("Memoria, desplegada con el detalle", &|(n, i)| *i && n.contains("Más acciones"), "«⋯» como icono");
        hay("Memoria, desplegada con el detalle", &|(n, i)| *i && n == "Button 📌", "la chincheta como icono");
        hay("Memoria, desplegada con el detalle", &|(n, i)| *i && n == "CheckBox ", "la casilla del principio como icono");
        malos.sort();
        malos.dedup();
        assert!(malos.is_empty(), "objetivos de clic pequeños:
  {}", malos.join("
  "));
    }

    /// Recorre la ventana con el tabulador: por cada paso, el widget con el foco
    /// (rol, nombre, caja) y si hay pintado un anillo del acento a su alrededor.
    fn tabula(app: &mut App, pasos: usize) -> Vec<(String, egui::Rect, bool)> {
        let t = Tabulador::nuevo(app);
        (0..pasos).filter_map(|_| t.paso(app, false)).map(|p| (p.nombre, p.caja, p.visto)).collect()
    }

    /// Una parada del tabulador: lo que tiene el foco cuando se asienta, si
    /// lleva anillo, y cuántos tabuladores de más metió la app para llegar.
    struct Parada {
        nombre: String,
        caja: egui::Rect,
        visto: bool,
        saltos: usize,
    }

    /// Un contexto de egui con la ventana ya pintada, al que se le pulsa el
    /// tabulador una vez por `paso`, en el sentido que se pida.
    struct Tabulador {
        ctx: egui::Context,
        base: egui::RawInput,
    }

    impl Tabulador {
        fn nuevo(app: &mut App) -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            ctx.enable_accesskit();
            let base = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                ..Default::default()
            };
            for _ in 0..2 {
                let _ = ctx.run(base.clone(), |ctx| app.fotograma(ctx));
            }
            Tabulador { ctx, base }
        }

        /// Un tabulador de la persona (con Mayús si `atras`) y los fotogramas
        /// que hagan falta hasta que el foco se asienta.
        ///
        /// EL GANCHO EN TODOS LOS FOTOGRAMAS, como eframe, que llama a
        /// `raw_input_hook` en cada `update`. La primera versión metía entre dos
        /// saltos un fotograma sin él, ése tiraba el tabulador de más que la app
        /// había pedido de nuevo, y la app que se saltaba el control de detrás
        /// de cada superficie pasaba en verde (revisión final, hallazgo 1).
        ///
        /// MAYÚS SOLO EN EL FOTOGRAMA DE LA PULSACIÓN: lo que haría quien la
        /// suelta enseguida. Hacia atrás el foco llega a la superficie un
        /// fotograma después, y el salto tiene que seguir yendo hacia atrás.
        fn paso(&self, app: &mut App, atras: bool) -> Option<Parada> {
            fn anillos(s: &egui::Shape, acc: egui::Color32, fuera: &mut Vec<egui::Rect>) {
                match s {
                    egui::Shape::Rect(r) if r.stroke.width > 0.0 && r.stroke.color == acc => fuera.push(r.rect),
                    egui::Shape::Circle(c) if c.stroke.width > 0.0 && c.stroke.color == acc => {
                        fuera.push(egui::Rect::from_center_size(c.center, egui::Vec2::splat(c.radius * 2.0)))
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| anillos(s, acc, fuera)),
                    _ => {}
                }
            }
            let mut input = self.base.clone();
            input.modifiers.shift = atras;
            input.events.push(egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers { shift: atras, ..Default::default() },
            });
            app.antes_del_fotograma(&mut input);
            let mut salida = self.ctx.run(input, |ctx| app.fotograma(ctx));
            // Fotogramas sin teclas de la persona hasta que el foco se asienta
            // —lo que haría eframe, que vuelve a pintar mientras alguien lo
            // pida—: DOS SEGUIDOS sin tabulador de más, porque el que sigue a
            // uno con salto todavía no mira (`salta_lo_que_no_es_un_control`).
            let mut saltos = 0;
            let mut quietos = 0;
            for _ in 0..80 {
                let mut i = self.base.clone();
                app.antes_del_fotograma(&mut i);
                if i.events.is_empty() {
                    quietos += 1;
                } else {
                    saltos += 1;
                    quietos = 0;
                }
                salida = self.ctx.run(i, |ctx| app.fotograma(ctx));
                if quietos >= 2 {
                    break;
                }
            }
            let arbol = salida.platform_output.accesskit_update?;
            let (_, n) = arbol.nodes.iter().find(|(id, _)| *id == arbol.focus)?;
            let b = n.bounds()?;
            let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            let mut rs = Vec::new();
            for cs in &salida.shapes {
                anillos(&cs.shape, theme::acc(), &mut rs);
            }
            let visto = rs.iter().any(|a| a.expand(4.0).contains_rect(r) && r.expand(4.0).contains_rect(*a));
            Some(Parada { nombre: format!("{:?} {}", n.role(), n.name().unwrap_or_default()), caja: r, visto, saltos })
        }
    }

    #[test]
    fn al_tabular_se_ve_donde_esta_el_foco_y_solo_se_para_en_controles() {
        // Fase 4, «foco visible». Se recorre cada vista con el tabulador y en cada
        // parada se busca, en lo pintado, un trazo del acento alrededor de lo que
        // tiene el foco. Los campos de texto no lo llevan: su señal es el cursor.
        //
        // Y CADA PARADA ES UN CONTROL: ni los bordes de la ventana ni la barra de
        // título, que se paraban en el orden del tabulador. Las rayas de
        // redimensionar paneles de egui —de 10 px— son suyas y no se pueden
        // sacar; se saltan.
        //
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut malos = std::collections::BTreeSet::new();
        for v in View::ALL {
            let mut app = app_con_dos();
            // UNA CONVERSACIÓN QUE NO CABE: su `ScrollArea` se puede arrastrar, y
            // eso es lo que egui mete en el orden del tabulador. Sin esto la
            // superficie solo salía cuando otra prueba había llenado algo antes.
            for i in 0..40 {
                app.tabs[0].log.push(ChatMsg::new(i % 2 == 0, "Una línea de la conversación que ocupa su sitio.".into()));
            }
            app.view = v;
            // Sin la máquina del operador: Configuración pintada aquí leía el
            // Credential Manager. Ver `sin_la_maquina`.
            let _m = sin_la_maquina(&mut app);
            let pasos = tabula(&mut app, 50);
            assert!(pasos.len() > 10, "{}: el tabulador no recorre nada", v.label());
            for (n, r, visto) in pasos {
                let lado = r.width().min(r.height());
                if lado <= 12.0 && r.width().max(r.height()) > 100.0 {
                    continue;
                }
                let donde = format!("{}: «{n}» {:.0}×{:.0} en ({:.0},{:.0})", v.label(), r.width(), r.height(), r.min.x, r.min.y);
                // Una superficie, no un control: el borde de 6 px de la ventana o un
                // área grande sin nada que hacer. Un campo ancho de una línea —el
                // buscador de Memoria, 676×24— sí es un control.
                if lado <= 8.0 || (r.width() > 600.0 && r.height() > 100.0) {
                    malos.insert(format!("{donde}: no es un control"));
                // Los campos de texto no llevan anillo: su señal es el cursor. Un
                // número arrastrable (`DragValue`, «SpinButton») con el foco del
                // teclado se vuelve un campo de texto con su cursor.
                } else if !visto && !n.contains("TextInput") && !n.contains("SpinButton") {
                    malos.insert(format!("{donde}: sin anillo"));
                }
            }
        }
        i18n::set(previo);
        assert!(malos.is_empty(), "al tabular:\n  {}", malos.into_iter().collect::<Vec<_>>().join("\n  "));
    }

    #[test]
    fn el_pie_no_dice_saludable_con_un_servicio_caido_en_ninguna_pantalla() {
        // La salud se observaba solo al pintar el tablero: desde la conversación,
        // el pie del lateral seguía en «Saludable» con el Spooler caído.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        for v in [View::TerminalIa, View::NexShell, View::Inventario] {
            let mut app = app_con_dos();
            app.view = v;
            app.services = vec![lucy_core::system::DownService { name: "Spooler".into(), exit_code: 1067 }];
            app.svc_medidos = true;
            // El plazo de `Salud` (tres segundos de un estado peor) ya cumplido.
            app.salud.candidato = Some((
                lucy_core::thresholds::Nivel::Aviso,
                std::time::Instant::now() - std::time::Duration::from_secs(10),
            ));
            let textos = ventana(&mut app);
            assert!(
                !textos.iter().any(|(t, _)| t.contains("Saludable")),
                "{}: el pie dice «Saludable» con el Spooler caído",
                v.label()
            );
            assert!(textos.iter().any(|(t, _)| t.contains("Atención")), "{}: el pie no dice «Atención»", v.label());
        }
        i18n::set(previo);
    }

    #[test]
    fn el_anillo_es_del_teclado_y_el_raton_lo_apaga() {
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let clic = egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(crate::foco_por_teclado(false, std::slice::from_ref(&tab)));
        assert!(!crate::foco_por_teclado(true, std::slice::from_ref(&clic)), "el ratón no lo apaga");
        assert!(crate::foco_por_teclado(true, &[]), "se apaga solo, sin que nadie toque nada");
        assert!(!crate::foco_por_teclado(false, &[]), "se enciende solo");
        // El tabulador de más que salta una superficie va en el MISMO sentido:
        // con Mayús, hacia atrás. Y uno solo.
        let mut app = App::new_con(None, false);
        app.saltar_foco = Some(egui::Modifiers::SHIFT);
        let mut entrada = egui::RawInput::default();
        app.antes_del_fotograma(&mut entrada);
        assert!(
            matches!(entrada.events.as_slice(), [egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. }] if modifiers.shift),
            "{:?}",
            entrada.events
        );
        let mut otra = egui::RawInput::default();
        app.antes_del_fotograma(&mut otra);
        assert!(otra.events.is_empty(), "el salto se repite");
    }

    /// Memoria con memorias como las del operador: lo que «Lo que recuerda»
    /// necesita leído, dado.
    fn app_con_memorias() -> App {
        let mut app = app_con_dos();
        let (m, u) = crate::vista_memoria::tests::como_las_de_la_maquina(crate::ahora_epoch());
        app.view = View::Memoria;
        app.mems = Ok(m);
        app.mem_usadas = Some(Ok(u));
        app
    }

    #[test]
    fn lo_que_recuerda_con_memorias_cumple_los_objetivos_y_el_foco() {
        // LAS DOS GUARDIAS DE ARRIBA PASAN POR MEMORIA VACÍA: la `App` inerte no
        // tiene ni una memoria, así que las filas de «Lo que recuerda» —pintadas
        // a mano, con su «⋯» que aparece con el foco— no las veía ninguna. Aquí,
        // con las ciento cinco.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_memorias();
        // Sin la máquina del operador, como las guardias de arriba.
        let _m = sin_la_maquina(&mut app);
        let o = objetivos(&mut app, 1280.0);
        let mut malos = pequenos(&o);
        // Y que de verdad se recorrieron filas, o esto pasaría en verde vacío.
        let filas = o.iter().filter(|(_, n, _)| n.contains("verifrica si mi sistema")).count();
        // «⋯» SOLO CON LA FILA A MANO: sin el ratón encima, sin foco y sin
        // desplegar, ninguna fila lo pinta. Si saliera siempre serían cien
        // botones iguales a la derecha de la lista.
        assert!(!o.iter().any(|(_, n, _)| n.contains("Más acciones")), "«⋯» sale en filas que nadie toca");
        // CON UNA FILA DESPLEGADA, que es el camino del teclado hasta «⋯»: Intro
        // la despliega y el tabulador sigue a su «⋯». Con la fila solo enfocada
        // no se llega —en el fotograma del tabulador el foco ya se ha ido de la
        // fila y «⋯» no se pinta—, y la siguiente parada es la fila de debajo.
        let mut app = app_con_memorias();
        app.mem_abierta = Some(format!("u:{}", 930));
        let _m = sin_la_maquina(&mut app);
        let pasos = tabula(&mut app, 50);
        i18n::set(previo);
        for (n, r, visto) in &pasos {
            if !visto && !n.contains("TextInput") && !n.contains("SpinButton") && r.width().min(r.height()) > 12.0 {
                malos.push(format!("«{n}» {:.0}×{:.0}: sin anillo", r.width(), r.height()));
            }
        }
        assert!(filas > 0, "no se pintó ninguna fila de memoria: {o:?}");
        assert!(pasos.iter().any(|(n, _, _)| n.contains("Más acciones")), "el tabulador no llega a «⋯»");
        assert!(malos.is_empty(), "Memoria con memorias:\n  {}", malos.join("\n  "));
    }

    /// INSTRUMENTO. Qué se queda sin anillo al tabular, por vista.
    #[test]
    #[ignore]
    fn foco_sin_anillo_por_vista() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        for v in View::ALL {
            let mut app = app_con_dos();
            app.view = v;
            let pasos = tabula(&mut app, 60);
            let sin: Vec<_> = pasos.iter().filter(|(_, _, visto)| !visto).collect();
            let distintos: std::collections::BTreeSet<String> = pasos.iter().map(|(n, r, _)| format!("{n} {:.0},{:.0}", r.min.x, r.min.y)).collect();
            println!("{:<14} {:>3} paradas distintas, {:>3} pasos sin anillo", v.label(), distintos.len(), sin.len());
            let mut vistos = std::collections::BTreeSet::new();
            for (n, r, _) in sin {
                if vistos.insert(format!("{n}{:.0}{:.0}", r.min.x, r.min.y)) {
                    println!("      {:>5.0} x {:<5.0} en ({:>5.0},{:>5.0})  «{}»", r.width(), r.height(), r.min.x, r.min.y, n);
                }
            }
        }
        i18n::set(previo);
    }

    /// INSTRUMENTO. Los objetivos de clic de menos de 24 px de lado, por vista.
    #[test]
    #[ignore]
    fn objetivos_pequenos_por_vista() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        for (estado, mut app) in estados_a_medir() {
            let _m = sin_la_maquina(&mut app);
            let o = objetivos(&mut app, 1280.0);
            let chicos: Vec<_> = o
                .iter()
                .filter(|(r, _, i)| {
                    let lado = r.width().min(r.height());
                    lado > 8.0 && lado + 0.5 < if *i { theme::H_MD } else { theme::H_SM }
                })
                .collect();
            println!("{estado:<36} {:>3} objetivos, {:>3} por debajo de su suelo", o.len(), chicos.len());
            for (r, n, i) in o.iter() {
                let marca = if chicos.iter().any(|(c, m, _)| c == r && m == n) { "!!" } else { "  " };
                println!("   {marca} {:>5.1} x {:<5.1} en ({:>6.1},{:>6.1}) {} «{}»", r.width(), r.height(), r.min.x, r.min.y, if *i { "icono" } else { "     " }, n);
            }
        }
        i18n::set(previo);
    }

    #[test]
    fn la_ventana_lleva_una_sola_barra_arriba_y_ninguna_abajo() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_dos();
        app.view = View::TerminalIa;
        app.tab = 0;
        let textos = ventana(&mut app);
        let plegado = {
            let mut otra = app_con_dos();
            otra.view = View::TerminalIa;
            otra.lateral_plegado = true;
            ventana(&mut otra)
        };
        i18n::set(previo);
        let busca = |t: &[(String, egui::Rect)], aguja: &str| -> Vec<egui::Rect> {
            t.iter().filter(|(s, _)| s == aguja).map(|(_, r)| *r).collect()
        };
        let todos = |t: &[(String, egui::Rect)]| t.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>();

        // LA BARRA DE TÍTULO MIDE 36 y lleva el título de la conversación,
        // centrado en ella. Eran 44 de cabecera más 26 de barra de estado.
        let titulo = busca(&textos, "los servicios");
        let en_barra = titulo.iter().find(|r| r.top() < BARRA_TITULO);
        let r = en_barra.unwrap_or_else(|| panic!("el título no está en la barra: {titulo:?}"));
        assert!((r.center().y - BARRA_TITULO / 2.0).abs() < 1.0, "la barra no mide {BARRA_TITULO}: el título está en {r:?}");

        // EL LATERAL LLEGA DE ARRIBA ABAJO: su marca está a la altura de la barra.
        let marca = busca(&textos, "✦ Lucy");
        assert!(
            marca.iter().any(|r| r.top() < BARRA_TITULO && r.right() < LATERAL_W),
            "la marca del lateral no está arriba a la izquierda: {marca:?}"
        );

        // EL EQUIPO SALE UNA VEZ, al pie del lateral, y no en una barra abajo a lo
        // ancho de la ventana —que lo ponía en mayúsculas—.
        let equipo = lucy_core::system::hostname();
        let veces: Vec<&egui::Rect> =
            textos.iter().filter(|(s, _)| s.eq_ignore_ascii_case(&equipo)).map(|(_, r)| r).collect();
        assert_eq!(veces.len(), 1, "el nombre del equipo sale {} veces: {veces:?}", veces.len());
        assert!(veces[0].right() < LATERAL_W && veces[0].top() > 600.0, "el equipo no está al pie del lateral: {:?}", veces[0]);

        // LO DE LA CONVERSACIÓN, BAJO LA CAJA: el gasto, en el centro y abajo.
        let gasto = textos
            .iter()
            .find(|(s, _)| s == "coste n/d" || s.starts_with('$'))
            .unwrap_or_else(|| panic!("no hay línea bajo la caja: {:?}", todos(&textos)));
        assert!(gasto.1.left() > LATERAL_W && gasto.1.top() > 600.0, "el gasto no está bajo la caja: {:?}", gasto.1);

        // PLEGADO, la barra recoge la marca, y las conversaciones no se pintan.
        assert!(
            busca(&plegado, "✦ Lucy").iter().any(|r| r.top() < BARRA_TITULO),
            "plegado, la marca no está en la barra: {:?}",
            todos(&plegado)
        );
        assert!(busca(&plegado, "Nueva conversación").is_empty(), "plegado, el lateral sigue pintado");
    }

    #[test]
    fn el_panel_de_trabajo_solo_se_abre_con_algo_y_solo_con_lo_que_tiene() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let con = |preparar: &dyn Fn(&mut App)| {
            let mut app = app_con_dos();
            app.view = View::TerminalIa;
            app.tab = 0;
            preparar(&mut app);
            ventana(&mut app).into_iter().map(|(s, _)| s).collect::<Vec<_>>()
        };
        let empieza = |t: &[String], p: &str| t.iter().any(|s| s.starts_with(p));
        let traza = |app: &mut App| {
            let _ = app.tabs[0].ws.trace_push(lucy_core::agent::TraceEntry {
                phase: "info".into(),
                label: "Respuesta completa".into(),
                ..Default::default()
            });
        };

        // SIN NADA, NO HAY PANEL: ni su estado vacío ni sus pestañas.
        let vacio = con(&|_| {});
        assert!(!empieza(&vacio, "Sin plan todavía"), "el panel se abre vacío");
        assert!(!empieza(&vacio, "Ejecución"), "el panel se abre vacío");

        // UN PASO: sale el panel, con la pestaña del plan y sin las vacías.
        let con_plan = con(&|app| {
            let _ = app.tabs[0].ws.plan_append(lucy_core::agent::PlanStep {
                label: "Ejecutar (EXECUTE)".into(),
                detail: "Get-Service".into(),
                ..Default::default()
            });
        });
        assert!(empieza(&con_plan, "Plan  1"), "con un paso no sale la pestaña del plan");
        for vacia in ["Ejecución", "Artefactos", "Trace", "Prompt"] {
            assert!(!empieza(&con_plan, vacia), "se pinta «{vacia}», que está vacía");
        }

        // LA TRAZA ES DETALLE: sola, no abre el panel; con el detalle, sí.
        assert!(!empieza(&con(&traza), "Trace"), "la traza abre el panel sin pedir el detalle");
        let con_detalle = con(&|app| {
            traza(app);
            app.detalle = true;
        });
        assert!(empieza(&con_detalle, "Trace  1"), "con el detalle encendido no sale la traza");
        // Y LO QUE SE VE ES LA TRAZA, no el estado vacío de la pestaña que estaba
        // elegida —el plan, que no tiene nada—.
        assert!(!empieza(&con_detalle, "Sin plan todavía"), "la pestaña elegida se quedó en una vacía");

        // PLEGADO, el botón de la barra solo si hay algo detrás.
        let plegado_vacio = con(&|app| app.ws_plegado = true);
        assert!(!empieza(&plegado_vacio, "Plan ▸"), "el botón del plan abre un panel que no tiene nada");
        let plegado_con_plan = con(&|app| {
            app.ws_plegado = true;
            let _ = app.tabs[0].ws.plan_append(lucy_core::agent::PlanStep {
                label: "Ejecutar (EXECUTE)".into(),
                detail: "Get-Service".into(),
                ..Default::default()
            });
        });
        assert!(empieza(&plegado_con_plan, "Plan ▸ 1"), "plegado con un plan, no hay cómo volver a abrirlo");
        i18n::set(previo);
    }

    /// Los textos que empiezan por `p`, con su rectángulo.
    fn los(t: &[(String, egui::Rect)], p: &str) -> Vec<egui::Rect> {
        t.iter().filter(|(s, _)| s.starts_with(p)).map(|(_, r)| *r).collect()
    }

    #[test]
    fn plegado_el_lateral_los_avisos_siguen_en_la_barra() {
        // Lo que llevaba el pie del lateral no se veía en ningún sitio con el
        // lateral plegado, y se guarda plegado entre arranques.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_dos();
        app.lateral_plegado = true;
        app.avisos_sin_ver = 3;
        let t = ventana(&mut app);
        i18n::set(previo);
        let avisos = los(&t, "◆ 3 sin leer");
        assert!(avisos.iter().any(|r| r.top() < BARRA_TITULO), "plegado, los avisos no se ven: {avisos:?}");
    }

    #[test]
    fn sin_la_caja_a_la_vista_el_modo_privado_sale_en_la_barra() {
        // En el tablero con Lucy plegada no hay caja, ni línea debajo: «privado»
        // lo decía la barra de estado en todas las vistas.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut tablero = app_con_dos();
        tablero.view = View::Dashboard;
        tablero.lucy_plegada = true;
        tablero.privacy = true;
        let t = ventana(&mut tablero);
        let mut charla = app_con_dos();
        charla.view = View::TerminalIa;
        charla.privacy = true;
        let c = ventana(&mut charla);
        i18n::set(previo);
        assert!(los(&t, "privado").iter().any(|r| r.top() < BARRA_TITULO), "sin caja, «privado» no se ve");
        // Y con la caja a la vista, una vez y bajo la caja: no dos.
        let en_charla = los(&c, "privado");
        assert_eq!(en_charla.len(), 1, "«privado» sale {} veces en la conversación", en_charla.len());
        assert!(en_charla[0].top() > BARRA_TITULO);
    }

    #[test]
    fn las_pestanas_del_panel_caben_y_el_detalle_no_se_monta_encima() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_dos();
        app.view = View::TerminalIa;
        app.tab = 0;
        app.detalle = true;
        app.ws_width = 0.0; // al mínimo que deje el panel
        let ws = &mut app.tabs[0].ws;
        let _ = ws.plan_append(lucy_core::agent::PlanStep {
            label: "Ejecutar (EXECUTE)".into(),
            detail: "Get-Service".into(),
            ..Default::default()
        });
        ws.exec_push(lucy_core::agent::ExecEntry { cmd: "Get-Service".into(), ..Default::default() });
        ws.trace_push(lucy_core::agent::TraceEntry { phase: "info".into(), label: "x".into(), ..Default::default() });
        // LAS CINCO, que son las que no caben en una fila: con tres, sí.
        ws.artifact_push(lucy_core::agent::Artifact {
            id: String::new(),
            kind: lucy_core::agent::ArtifactKind::Memory,
            path: "nota".into(),
            summary: "una nota".into(),
            before: String::new(),
            after: "x".into(),
            ts: 0,
            applied: false,
            blocked: String::new(),
        });
        app.tabs[0].prompt = Some(lucy_core::prompt::Informe::default());
        let ancho = 1000.0;
        let t = ventana_de(&mut app, ancho);
        i18n::set(previo);
        let mut pestanas = Vec::new();
        for p in ["Plan  ", "Ejecución  ", "Trace  ", "Artefactos  ", "Prompt"] {
            let r = los(&t, p);
            assert!(!r.is_empty(), "no se pinta la pestaña «{p}»");
            pestanas.extend(r);
        }
        for r in &pestanas {
            assert!(r.right() <= ancho + 0.5, "una pestaña se sale del panel: {r:?}");
        }
        let detalle = los(&t, "Detalle");
        assert_eq!(detalle.len(), 1, "«Detalle» no está, o está dos veces");
        let abajo = pestanas.iter().map(|r| r.bottom()).fold(0.0_f32, f32::max);
        assert!(detalle[0].top() >= abajo, "«Detalle» se monta sobre las pestañas: {:?} y {abajo}", detalle[0]);
        assert!(detalle[0].right() <= ancho, "«Detalle» se sale del panel");
    }

    #[test]
    fn el_titulo_no_se_mete_debajo_del_boton_del_plan() {
        // A 900 de ventana, con el lateral abierto y el plan plegado, el título se
        // recortaba dejando 190 px fijos a la derecha, y el botón ocupa más.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_dos();
        app.view = View::TerminalIa;
        app.tab = 0;
        app.ws_plegado = true;
        app.tabs[0].title = "Diagnosticar Windows Update en los equipos de la planta baja".into();
        let _ = app.tabs[0].ws.plan_append(lucy_core::agent::PlanStep {
            label: "Ejecutar (EXECUTE)".into(),
            detail: "Get-Service".into(),
            ..Default::default()
        });
        let t = ventana_de(&mut app, 900.0);
        i18n::set(previo);
        let boton = los(&t, "Plan ▸");
        assert_eq!(boton.len(), 1, "no está el botón del plan");
        // El de la barra; el lateral lo lleva también, en su fila.
        let titulo: Vec<egui::Rect> =
            los(&t, "Diagnosticar").into_iter().filter(|r| r.top() < BARRA_TITULO).collect();
        assert_eq!(titulo.len(), 1, "no está el título en la barra");
        assert!(
            titulo[0].right() < boton[0].left(),
            "el título acaba en {} y el botón empieza en {}",
            titulo[0].right(),
            boton[0].left()
        );
    }

    #[test]
    fn cada_fotograma_pide_el_refuerzo_del_texto_del_tema_que_se_ve() {
        // El tema claro se veía negro y pesado por el refuerzo de bordes de egui;
        // la copia parcheada de `egui_glow` lo cambia, pero solo si se le pide.
        // Cada fotograma, porque el modo Auto cambia de tema solo.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = theme::mode();
        let mut app = app_con_dos();
        theme::set_mode(theme::Mode::Light);
        let _ = ventana(&mut app);
        let claro = egui_glow::gamma_del_texto();
        theme::set_mode(theme::Mode::Dark);
        let _ = ventana(&mut app);
        let oscuro = egui_glow::gamma_del_texto();
        theme::set_mode(previo);
        assert_eq!(claro, Some(theme::GAMMA_TEXTO_CLARO), "en el tema claro no se pide el refuerzo");
        assert_eq!(oscuro, None, "en el oscuro no se vuelve al de serie");
    }

    #[test]
    fn el_hilo_pinta_su_codigo_en_la_familia_del_hilo() {
        // Con la monoespaciada de siempre, un `código` que abría línea quedaba 3 px
        // por encima del texto (ver `theme::estilo_del_hilo`). Esto mira la
        // conversación DE VERDAD, no una copia: que el código de un mensaje sale en
        // esa familia.
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut app = app_con_dos();
        app.view = View::TerminalIa;
        app.tab = 0;
        app.tabs[0].log.push(ChatMsg::new(false, "Propongo `tasklist` con los filtros.".into()));
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let mut familia = None;
        for _ in 0..3 {
            let salida = ctx.run(input.clone(), |ctx| app.fotograma(ctx));
            fn busca(s: &egui::Shape, f: &mut Option<egui::FontFamily>) {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == "tasklist" => {
                        *f = t.galley.job.sections.first().map(|x| x.format.font_id.family.clone());
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| busca(s, f)),
                    _ => {}
                }
            }
            for cs in &salida.shapes {
                busca(&cs.shape, &mut familia);
            }
        }
        assert_eq!(
            familia,
            Some(egui::FontFamily::Name("lucy-mono-hilo".into())),
            "el código del hilo no sale en su familia"
        );
    }

    #[test]
    fn la_conversacion_al_lado_se_marca_en_el_lateral() {
        use carril_lucy::{marca_de_conversacion as marca, Derecha, Marca};
        for v in View::ALL {
            for d in [Derecha::Lucy, Derecha::LucyPlegada, Derecha::Nada, Derecha::Workspace] {
                let m = marca(true, v, d);
                if v == View::TerminalIa {
                    assert_eq!(m, Marca::Centro, "{}: la que se mira no es la del centro", v.label());
                } else if d == Derecha::Lucy {
                    assert_eq!(m, Marca::AlLado, "{}: la conversación al lado no se marca", v.label());
                } else {
                    assert_eq!(m, Marca::Ninguna, "{}: se marca una conversación que no se ve", v.label());
                }
                assert_eq!(marca(false, v, d), Marca::Ninguna, "se marca una que no es la activa");
            }
        }
    }

    #[test]
    fn soltar_ficheros_vale_con_la_conversacion_a_la_vista() {
        use carril_lucy::{acepta_soltar, Derecha};
        assert!(acepta_soltar(View::TerminalIa, Derecha::Nada));
        assert!(acepta_soltar(View::Inventario, Derecha::Lucy), "con la conversación al lado no se acepta");
        assert!(!acepta_soltar(View::Inventario, Derecha::LucyPlegada), "se adjunta a una conversación plegada");
    }

    #[test]
    fn un_fichero_soltado_sobre_una_herramienta_va_a_la_conversacion_de_al_lado() {
        // El fotograma de verdad, con un fichero soltado sobre Inventario y la
        // conversación al lado: se adjunta. Plegada, no.
        let fichero = std::env::temp_dir().join("lucy-prueba-soltar.txt");
        std::fs::write(&fichero, "hola").unwrap();
        let suelta = |plegada: bool| {
            let mut app = app_con_dos();
            app.tab = 0;
            app.view = View::Inventario;
            app.lucy_plegada = plegada;
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1707.0, 1000.0))),
                dropped_files: vec![egui::DroppedFile { path: Some(fichero.clone()), ..Default::default() }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.fotograma(ctx));
            app.tabs[0].attachments.len()
        };
        let al_lado = suelta(false);
        let plegada = suelta(true);
        let _ = std::fs::remove_file(&fichero);
        assert_eq!(al_lado, 1, "con la conversación al lado, el fichero no se adjunta");
        assert_eq!(plegada, 0, "con la conversación plegada, se adjunta a una que no se ve");
    }

    #[test]
    fn ir_desde_la_conversacion_despliega_a_lucy_y_entre_herramientas_se_respeta() {
        let mut app = app_con_dos();
        app.view = View::TerminalIa;
        app.lucy_plegada = true;
        app.ir_a(View::LogViewer);
        assert!(!app.lucy_plegada, "la conversación no sigue al operador a la herramienta");
        app.lucy_plegada = true;
        app.ir_a(View::Inventario);
        assert!(app.lucy_plegada, "entre herramientas se despliega lo que estaba plegado");
    }

    #[test]
    fn el_carril_dice_que_conversacion_es_y_si_hay_un_plan() {
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        let mut app = app_con_dos();
        app.tab = 0;
        app.view = View::Inventario;
        app.lucy_plegada = false;
        let _ = app.tabs[0].ws.plan_append(lucy_core::agent::PlanStep {
            label: "Ejecutar (EXECUTE)".into(),
            detail: "Get-Service".into(),
            ..Default::default()
        });
        let t = ventana_de(&mut app, 1707.0);
        i18n::set(previo);
        let titulo = app.tabs[0].title.clone();
        assert!(los(&t, &titulo).iter().any(|r| r.left() > 1100.0), "el carril no dice qué conversación es");
        assert!(!los(&t, "Agente activo").iter().any(|_| true), "el carril sigue diciendo «Agente activo»");
        assert!(!los(&t, "Hay un plan en marcha").is_empty(), "el plan desaparece en silencio");
    }

    #[test]
    fn el_carril_no_dice_que_hay_un_plan_cuando_no_lo_hay() {
        // La frase salía con que el panel tuviera algo que enseñar: un comando
        // ya terminado —el historial no se vacía al acabar el turno—, un plan con
        // todos sus pasos hechos, o Ctrl+O encendido tras el primer mensaje, que
        // en Memoria es lo que enseña Resúmenes y Patrones. Las tres a la vez y
        // por separado, en una herramienta y en Memoria: en ninguna hay plan.
        use lucy_core::agent::{ExecEntry, PlanStep, StepStatus};
        let _t = crate::layout::turno_del_acento();
        let _i = i18n::turno_del_idioma();
        let previo = i18n::lang();
        i18n::set(i18n::Lang::Es);
        type Prepara = fn(&mut App);
        let casos: [(&str, Prepara); 3] = [
            ("un comando ya terminado", |a| {
                a.tabs[0].ws.exec_push(ExecEntry {
                    cmd: "Get-Service".into(),
                    output: "Running  Spooler".into(),
                    ok: true,
                    ..Default::default()
                });
            }),
            ("un plan con todos sus pasos hechos", |a| {
                let _ = a.tabs[0].ws.plan_append(PlanStep {
                    label: "Ejecutar (EXECUTE)".into(),
                    detail: "Get-Service".into(),
                    status: StepStatus::Done,
                    ..Default::default()
                });
            }),
            ("Ctrl+O con un turno ya mandado", |a| {
                a.detalle = true;
                a.tabs[0].prompt = Some(lucy_core::prompt::Informe::default());
            }),
        ];
        let mut mal = Vec::new();
        for v in [View::Inventario, View::Memoria] {
            // Y QUE EN ESA VISTA LA FRASE PUEDE SALIR: con un paso por hacer, sí.
            // Sin esto, una vista sin carril daría la negativa por buena.
            let mut app = app_con_dos();
            app.tab = 0;
            app.view = v;
            app.lucy_plegada = false;
            let _ = app.tabs[0].ws.plan_append(PlanStep {
                label: "Ejecutar (EXECUTE)".into(),
                detail: "Get-Service".into(),
                ..Default::default()
            });
            let t = ventana_de(&mut app, 1707.0);
            assert!(!los(&t, "Hay un plan en marcha").is_empty(), "{}: con un paso por hacer no lo dice", v.label());
            for (que, prepara) in casos {
                let mut app = app_con_dos();
                app.tab = 0;
                app.view = v;
                app.lucy_plegada = false;
                prepara(&mut app);
                // Que el caso es de verdad uno de los que engañaban: el panel
                // tiene algo que enseñar.
                assert!(!app.pestanas_del_panel().is_empty(), "{que}: el panel no tiene nada, el caso no prueba nada");
                let t = ventana_de(&mut app, 1707.0);
                if !los(&t, "Hay un plan en marcha").is_empty() {
                    mal.push(format!("{} con {que}", v.label()));
                }
            }
        }
        i18n::set(previo);
        assert!(mal.is_empty(), "el carril afirma un plan que no existe: {mal:?}");
    }

    #[test]
    fn el_detalle_sigue_como_estaba_al_reiniciar() {
        let mut app = app_con_dos();
        app.detalle = true;
        let mut almacen = Almacen::default();
        eframe::App::save(&mut app, &mut almacen);
        assert!(App::new_con(Some(&almacen), false).detalle);
    }

    #[test]
    fn el_lateral_plegado_sigue_plegado_al_reiniciar() {
        let mut app = app_con_dos();
        app.lateral_plegado = true;
        let mut almacen = Almacen::default();
        eframe::App::save(&mut app, &mut almacen);
        assert!(App::new_con(Some(&almacen), false).lateral_plegado);
    }

    #[test]
    fn abiertas_y_cerradas_van_juntas_por_fecha_y_sin_repetirse() {
        let mut a = ChatTab::new(0);
        a.sesion = "egui-1-0".into();
        a.usada = 50;
        a.log.push(ChatMsg::new(true, "hola".into()));
        a.title = "hola".into();
        let cerradas = [
            Ficha { id: "egui-0-9".into(), titulo: "vieja".into(), creada: 1, usada: 10, mensajes: 2 },
            Ficha { id: "egui-0-8".into(), titulo: "reciente".into(), creada: 1, usada: 90, mensajes: 2 },
            // La misma que está abierta: se reabrió y el índice aún la lista.
            Ficha { id: "egui-1-0".into(), titulo: "hola".into(), creada: 1, usada: 5, mensajes: 2 },
        ];
        let e = entradas(std::slice::from_ref(&a), &cerradas);
        let t: Vec<(&str, bool)> = e.iter().map(|e| (e.titulo.as_str(), e.abierta.is_some())).collect();
        assert_eq!(t, [("reciente", false), ("hola", true), ("vieja", false)]);
    }
}
