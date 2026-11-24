//! Lucy acoplada a la derecha.
//!
//! ── POR QUÉ UN CARRIL Y NO UNA PANTALLA ──────────────────────────────────────
//!
//! Lucy tenía su vista, Terminal IA, y para preguntarle algo había que irse de
//! donde estabas. Eso convierte al copiloto en un destino: se va a él cuando ya
//! se ha decidido preguntar, y no se pregunta mientras se mira. Justo al revés
//! de lo que hace falta — la pregunta nace DELANTE del dato que la provoca, de
//! un servicio caído en el tablero o de un control CIS que falla.
//!
//! La maqueta lo pone así y tiene razón: el rail de módulos a la izquierda, el
//! contenido en medio y el agente a la derecha, siempre.
//!
//! ── NO EN TERMINAL IA, Y NO ES UNA EXCEPCIÓN CAPRICHOSA ──────────────────────
//!
//! Ahí el carril derecho ya es el workspace del agente —el plan, las ejecuciones
//! y el trace—, y meter la conversación al lado sería ponerla junto a sí misma.
//! En las otras siete vistas ese sitio estaba vacío.
//!
//! ES LA MISMA CONVERSACIÓN, no una copia. Pinta `self.tabs[self.tab]`, que es
//! exactamente lo que enseña Terminal IA: lo que se escribe aquí está allí al
//! cambiar de vista, y al revés. Dos hilos de conversación con la misma cara
//! sería la peor forma posible de resolver esto.

use super::*;

/// Lo que mide el carril al abrirse por primera vez.
///
/// 384, que es el `w-96` de la maqueta. Cae dentro del rango de abajo y es lo
/// que da para que una respuesta de Lucy se lea en renglones de unas sesenta
/// letras, que es la medida de lectura cómoda de toda la vida.
pub(crate) const LUCY_W: f32 = 384.0;

/// Los topes del carril, arrastrando el borde.
///
/// EL MÍNIMO ES MÁS ALTO QUE EL DEL WORKSPACE (280) a propósito: aquel enseña
/// comandos en monoespaciada, que se pueden partir, y éste enseña prosa. Por
/// debajo de 320 la burbuja del operador —que va alineada a la derecha y con su
/// retrato al lado— se queda sin sitio y cada mensaje sale en columna de tres
/// palabras.
pub(crate) const LUCY_MIN: f32 = 320.0;
pub(crate) const LUCY_MAX: f32 = 620.0;

/// El retrato de la cabecera.
const CARA: f32 = 32.0;

/// Cómo se marca una conversación en el lateral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marca {
    /// La que se mira, en el centro.
    Centro,
    /// La que va al lado de una herramienta, en el carril de la derecha.
    AlLado,
    Ninguna,
}

/// Cómo marca el lateral la conversación `es_la_activa`, en la vista `v` con el
/// carril derecho en `derecha`.
///
/// ── LA CONVERSACIÓN AL LADO NO SE MARCABA ───────────────────────────────────
///
/// En Inventario, con la conversación a la derecha, el lateral resaltaba
/// «Inventario» y ninguna conversación: la que se estaba usando no se veía en la
/// lista. Lo encontró el estudio de la fase 3.
pub(crate) fn marca_de_conversacion(es_la_activa: bool, v: View, derecha: Derecha) -> Marca {
    match (es_la_activa, v, derecha) {
        (false, _, _) => Marca::Ninguna,
        (true, View::TerminalIa, _) => Marca::Centro,
        (true, _, Derecha::Lucy) => Marca::AlLado,
        _ => Marca::Ninguna,
    }
}

/// Si soltar ficheros —o pegarlos— los adjunta a la conversación: en ella, y
/// con ella al lado de una herramienta. Plegada, no se ve, y adjuntar ahí sería
/// meter algo en una conversación que no se está mirando.
pub(crate) fn acepta_soltar(v: View, derecha: Derecha) -> bool {
    v == View::TerminalIa || derecha == Derecha::Lucy
}

/// Qué ocupa el carril derecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Derecha {
    /// El workspace del agente: el plan, las ejecuciones y el trace.
    Workspace,
    /// Lucy, abierta.
    Lucy,
    /// Lucy, plegada a una tira con su botón de volver.
    LucyPlegada,
    /// Nada: el workspace plegado, en su propia vista.
    Nada,
}

/// La decisión, en un sitio y no repartida en dos `if` del fotograma.
///
/// ── SON EXCLUYENTES, Y ESO NO SE VE EN DOS `if` SEGUIDOS ────────────────────
///
/// El carril derecho es el workspace en Terminal IA y Lucy en las otras siete, y
/// las dos condiciones estaban escritas aparte: `== TerminalIa` en una y
/// `!= TerminalIa` en la otra. Mientras sean exactamente contrarias no hay dos
/// paneles a la vez. En cuanto alguien añada un matiz —«en NexShell tampoco»,
/// que es una petición razonable— tocará una y no la otra, y el día que las dos
/// digan que sí, egui apila los dos carriles y la ventana se queda sin centro.
///
/// Devolviendo UNA cosa eso deja de poder pasar, y además hay algo a lo que una
/// prueba pueda preguntar por las ocho vistas.
///
/// ── Y NINGUNO CON LA VENTANA HECHA UN TOCÓN ─────────────────────────────────
///
/// Esto no es prudencia: es un fallo medido. `app.ron` guardaba
/// `"lucy.lucy_width": "320"` habiendo pedido 384, y 320 es exactamente
/// [`LUCY_MIN`]. La cadena es:
///
///  1. el Dashboard es la vista de arranque, así que el carril se estrena en el
///     PRIMER fotograma;
///  2. en esa máquina —escala del 150 %— la ventana sin decoraciones a veces
///     nace como una tira de ~230×90 antes de que winit le aplique el tamaño
///     pedido. Es el mismo caso que cura `ventana_enana` unas líneas más
///     arriba de este fichero;
///  3. egui recorta el panel a lo que hay —`panel.rs:243`,
///     `width.at_most(available_rect.width())`— y guarda ESE ancho en su estado;
///  4. el fotograma siguiente lo sube al suelo del `width_range` y ahí se queda;
///  5. y como el shell copia el ancho medido a disco, el estrangulamiento
///     sobrevive al reinicio.
///
/// Con la ventana enana no se abre NINGÚN carril: tampoco el workspace, que
/// tiene el mismo agujero latente y hoy se libra solo porque nadie abre Terminal
/// IA en el primer fotograma. Un fotograma sin carril no se ve —la ventana se
/// está curando en ese mismo frame— y es lo que impide que el ancho malo nazca.
///
/// ── EL PANEL DE TRABAJO, SOLO CON ALGO DENTRO ───────────────────────────────
///
/// `ws_con_algo` es si alguna de sus pestañas tiene qué enseñar (ver
/// `App::pestanas_del_panel`). Sin nada, el panel no se abre: eran 373 px que
/// decían «Sin plan todavía» desde el primer segundo, al lado de una
/// conversación que todavía no había pedido nada (hallazgo de la auditoría
/// UI/UX: «Plan, Ejecución, Trace, Artefactos y Prompt, abiertos desde el
/// primer segundo»).
pub(crate) fn carril_derecho(
    v: View,
    ancho_ventana: f32,
    alto_ventana: f32,
    ws_plegado: bool,
    ws_con_algo: bool,
    lucy_plegada: bool,
) -> Derecha {
    if ventana_enana(ancho_ventana, alto_ventana) {
        return Derecha::Nada;
    }
    // Terminal IA se queda con su workspace, plegado o no: la conversación ya
    // está en el centro de esa vista y Lucy al lado sería Lucy junto a Lucy.
    if v == View::TerminalIa {
        return if ws_plegado || !ws_con_algo { Derecha::Nada } else { Derecha::Workspace };
    }
    if lucy_plegada {
        Derecha::LucyPlegada
    } else {
        Derecha::Lucy
    }
}

impl App {
    /// El carril entero. Devuelve `true` si han pulsado el botón de plegar.
    pub(crate) fn carril_lucy(&mut self, ui: &mut egui::Ui) -> bool {
        let mut plegar = false;
        let mut al_centro = false;

        // ── LA CABECERA DEL AGENTE ──────────────────────────────────────────
        //
        // Retrato, nombre y estado, como la maqueta. El estado es el que ya
        // calcula la pestaña —`busy`, que cuenta el stream abierto, la cola de
        // revelado y la espera de un sub-agente—, así que aquí no se inventa
        // ninguna señal nueva: se enseña la que ya mueve el cursor de la
        // conversación.
        if self.face.is_none() {
            self.face = avatar::load(ui.ctx());
        }
        let face = self.face.clone();
        let pensando = self.tabs[self.tab].busy();
        row_align(ui, CARA, egui::Align::Center, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            match &face {
                Some(t) => avatar::show(ui, t, CARA),
                // Sin retrato el carril sigue en pie: el glifo de siempre.
                None => {
                    ui.label(
                        egui::RichText::new("✦").size(CARA * 0.6).color(theme::acc()),
                    );
                }
            }
            // ── LA CONVERSACIÓN, Y NO «LUCY · AGENTE ACTIVO» ────────────────
            //
            // El carril es la misma conversación que el centro, y no decía cuál:
            // «Lucy» y «Agente activo». Ahora dice su título, y «Pensando…» solo
            // cuando trabaja, que es cuando hay algo que decir.
            let t = &self.tabs[self.tab];
            let titulo = if t.log.is_empty() {
                i18n::tr("Conversación nueva").to_string()
            } else {
                t.title.clone()
            };
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.set_max_width((ui.available_width() - 56.0).max(60.0));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(titulo)
                            .font(theme::fuente(theme::Peso::Medio, theme::FS_BODY))
                            .color(theme::txt()),
                    )
                    .truncate(),
                );
                if pensando {
                    row_align(ui, 12.0, egui::Align::Center, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(egui::RichText::new("●").size(6.0).color(theme::acc()));
                        ui.label(
                            egui::RichText::new(i18n::tr("Pensando…"))
                                .size(theme::FS_FOOTNOTE)
                                .color(theme::faint()),
                        );
                    });
                }
            });
            // El botón de plegar, pegado al borde: es donde la mano ya está
            // cuando se acaba de leer y se quiere el sitio de vuelta. Mismo
            // chevrón y mismo rótulo que el del workspace, porque es el mismo
            // gesto sobre el mismo lado de la ventana.
            right(ui, CARA, |ui| {
                // 28 Y NO 22: ver el hallazgo E4 en `msg_actions`.
                let (r, resp) =
                    ui.allocate_exact_size(egui::vec2(theme::H_MD, theme::H_MD), egui::Sense::click());
                let c = if resp.hovered() { theme::txt() } else { theme::faint() };
                icons::draw(ui.painter(), icons::Icon::ChevronRight, r.center(), 13.0, c);
                if resp
                    .on_hover_text(i18n::tr("Plegar el carril — vuelve con el botón de la cabecera"))
                    .clicked()
                {
                    plegar = true;
                }
                // LLEVARLA AL CENTRO. No había forma visible de volver a la
                // conversación en grande, salvo adivinar su fila en el lateral.
                let (r, resp) = ui.allocate_exact_size(egui::vec2(theme::H_MD, theme::H_MD), egui::Sense::click());
                let c = if resp.hovered() { theme::txt() } else { theme::faint() };
                icons::draw(ui.painter(), icons::Icon::Maximize, r.center(), 12.0, c);
                if resp.on_hover_text(i18n::tr("Llevar la conversación al centro")).clicked() {
                    al_centro = true;
                }
            });
        });
        // EL PLAN NO DESAPARECE EN SILENCIO. En una herramienta el carril de la
        // derecha es la conversación, no el panel de trabajo, y nada decía que hubiera
        // un plan en marcha.
        if !self.pestanas_del_panel().is_empty() {
            ui.add_space(4.0);
            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(i18n::tr("Hay un plan en marcha — verlo"))
                            .size(theme::FS_FOOTNOTE)
                            .color(theme::acc()),
                    )
                    .sense(egui::Sense::click()),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                al_centro = true;
                self.ws_plegado = false;
            }
        }
        if al_centro {
            self.ir_a(View::TerminalIa);
        }
        ui.add_space(10.0);
        // UNA LÍNEA Y NO `pinta_filo`. Aquello es el canto de luz de una lámina
        // de cristal —se apaga por las puntas y NO EXISTE con el cristal
        // apagado—, así que la primera versión de esta separación no se veía en
        // el tema claro. Esto es un filete de separación, que es otra cosa y la
        // misma que usan la tabla de procesos y el visor de registros.
        {
            let r = ui.max_rect();
            let y = ui.cursor().top();
            ui.painter().hline(
                r.left()..=r.right(),
                y,
                egui::Stroke::new(1.0_f32, theme::bdr()),
            );
        }
        ui.add_space(10.0);

        // EL COMPOSITOR SE RESERVA ABAJO antes de dibujar la conversación, por
        // lo mismo que en Terminal IA: con el orden natural, una conversación
        // larga lo empuja fuera de la ventana justo cuando hace falta escribir.
        egui::TopBottomPanel::bottom("lucy-composer")
            .frame(egui::Frame::none().inner_margin(egui::Margin {
                top: 10.0,
                ..Default::default()
            }))
            .show_separator_line(false)
            .show_inside(ui, |ui| self.composer(ui, false));

        // El ancho se mide AQUÍ FUERA y no dentro del `ScrollArea`: ahí dentro
        // `available_width` devuelve el del contenido, que egui deja inflado si
        // algo lo desbordó en el fotograma anterior. Es la misma trampa que
        // documenta Terminal IA, y los 12 son la barra de desplazamiento.
        let ancho = (ui.available_width() - 12.0).max(200.0);
        egui::ScrollArea::vertical()
            .id_salt("lucy-scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.tabs[self.tab].log.is_empty() {
                    self.lucy_sin_nada(ui);
                    return;
                }
                self.transcript(ui, ancho);
            });
        plegar
    }

    /// Lo que enseña el carril cuando no se ha hablado todavía.
    ///
    /// NO ES `empty_state`, Y NO POR GUSTO. Aquél es el de Terminal IA: reserva
    /// sesenta píxeles arriba, un retrato de 84 y cuatro tareas de un clic en
    /// dos filas de dos. En un carril de 384 eso es una pantalla entera de
    /// bienvenida delante de una caja de texto que cabe en tres líneas.
    ///
    /// Y NO ES UNA SEXTA MAQUETACIÓN DE «no hay nada»: las dos que hay —
    /// `lista_vacia` para un renglón y `estado_vacio` para una vista entera— son
    /// para listas y para módulos, y esto no es ninguna de las dos. Es la
    /// primera línea de una conversación que aún no ha empezado, y por eso dice
    /// para qué sirve el sitio en vez de decir que está vacío.
    fn lucy_sin_nada(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width((ui.available_width() - 24.0).max(160.0));
            ui.label(
                egui::RichText::new(greeting(&user_name()))
                    .size(theme::FS_HEADING)
                    .color(theme::txt()),
            );
            ui.add_space(6.0);
            ui.label(
                // NO PROMETE VER LA PANTALLA. Decía «Pregúntame sobre lo que tienes
                // delante», y a Lucy no le llega qué pantalla está abierta: ve el
                // mismo equipo, no lo que se mira.
                egui::RichText::new(i18n::trf(
                    "Pregúntame mientras miras {pantalla}: veo el mismo equipo que tú.",
                    &[("pantalla", self.view.label())],
                ))
                .size(theme::FS_BODY)
                .color(theme::txt3()),
            );
        });
    }
}
