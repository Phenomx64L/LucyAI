//! El sistema de diseño de Lucy, portado del CSS a egui.
//!
//! Va PRIMERO, antes de migrar vistas. Construir veinte vistas con el estilo por
//! defecto de egui y re-tematizarlas después es tirar ese trabajo: en modo
//! inmediato el estilo no es una hoja aparte que se cambia al final, está en
//! cada llamada de dibujo.
//!
//! LA FUENTE DE VERDAD ES `src/lib/styles/cockpit-tokens.css`, no `page.css`.
//! Esto estuvo mal apuntado hasta ahora y explica por qué el prototipo "se
//! parecía pero no era": `page.css` es el tema del Lucy clásico —verde `#10b981`,
//! fondos azulados— y el Cockpit, que es la interfaz de las capturas, tiene su
//! propio juego de tokens: esmeralda desaturada `#3DD6A4`, superficies casi
//! negras y bordes de un blanco translúcido en vez de líneas sólidas. Dos
//! paletas distintas conviviendo en el mismo repo, y el prototipo había copiado
//! la que no era.
//!
//! Cada constante lleva su nombre CSS al lado para que la correspondencia se
//! pueda comprobar de un vistazo en vez de adivinarla.

use eframe::egui::{self, Color32, Rounding, Stroke};

// ── Claro u oscuro ───────────────────────────────────────────────────────────
//
// POR QUÉ LOS COLORES SON FUNCIONES Y NO CONSTANTES. Eran constantes, y era lo
// correcto mientras hubo un solo tema. Con dos, el color deja de ser un dato del
// programa y pasa a ser una consulta: depende de un ajuste que el operador puede
// cambiar en caliente. Una constante no puede contestar a eso.
//
// El coste es una rama por consulta de color, unas cuantas por frame. Al lado de
// lo que cuesta teselar el texto de la ventana, no se mide.

/// Qué tema se está usando.
///
/// ── TRES TEMAS Y «DEL SISTEMA», Y EL FONDO YA NO LO PONE EL ACENTO ──────────
///
/// Eran dos —oscuro y claro— y el TONO del fondo lo decidía la paleta de acento:
/// cada una traía su familia y teñía con ella las cuatro superficies y la
/// escalera de texto. La auditoría del 13-nov-2026 lo midió como hallazgo C3
/// («todo está teñido del mismo tono») y la decisión del dueño del producto fue
/// literal: «deja gris y azul para la modalidad de temas, así como el tema claro».
///
/// Así que el fondo pasa a ser cosa del TEMA y el acento se queda en lo que su
/// nombre dice: lo que se ilumina.
///
/// - `Dark`  es el **Gris**: la misma escalera de luminancias de siempre, sin
///   tono. El de casa.
/// - `Blue`  es el **Azul**: el azul-negro que tenía quien usaba la paleta
///   Grafito. No se parece: ES esa familia, valor por valor — lo clava
///   `el_azul_es_el_grafito_de_antes_valor_por_valor`.
/// - `Light` es el **Claro**, que tampoco se ha movido: la misma familia fría.
///
/// La variante se sigue llamando `Dark` y su clave sigue siendo `"dark"` aunque
/// en pantalla diga «Gris»: es lo que hay guardado en el disco de todo el mundo,
/// y renombrarla dejaría a cada operador en el tema de fábrica sin avisar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// El oscuro sin tono. En pantalla, «Gris».
    Dark,
    /// El oscuro azulado. En pantalla, «Azul».
    Blue,
    Light,
    /// El del sistema. Windows lo publica en el registro.
    Auto,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Gris",
            Self::Blue => "Azul",
            Self::Light => "Claro",
            Self::Auto => "Del sistema",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Blue => "blue",
            Self::Light => "light",
            Self::Auto => "auto",
        }
    }
    pub fn from_key(k: &str) -> Self {
        match k {
            "blue" => Self::Blue,
            "light" => Self::Light,
            "auto" => Self::Auto,
            _ => Self::Dark,
        }
    }
    pub const ALL: [Self; 4] = [Self::Dark, Self::Blue, Self::Light, Self::Auto];

    /// El que viene después, para el mandato que los recorre.
    ///
    /// AQUÍ Y NO EN EL `match` DE QUIEN LO PIDE: aquel estaba escrito a mano con
    /// tres brazos, y al nacer el cuarto tema habría seguido compilando —un
    /// `match` sobre el valor de retorno no es exhaustivo sobre lo que se le
    /// olvida devolver— dejando un tema al que el mandato no llega nunca.
    pub fn siguiente(self) -> Self {
        let i = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// Los tres temas que de verdad se pintan. `Auto` no es uno: se resuelve a uno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resuelto {
    Gris,
    Azul,
    Claro,
}

impl Resuelto {
    /// El nombre que ve el operador. El mismo que el del modo que lo fija.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Gris => Mode::Dark.label(),
            Self::Azul => Mode::Blue.label(),
            Self::Claro => Mode::Light.label(),
        }
    }
}

/// El modo elegido, y el valor YA RESUELTO.
///
/// Se guardan los dos porque `Auto` hay que preguntárselo al sistema, y eso es
/// leer el registro: hacerlo en cada consulta de color serían miles de lecturas
/// por segundo. Se resuelve al cambiar el modo y al arrancar, y lo que se
/// consulta luego es un entero atómico.
static MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static RESUELTO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A cuál de los tres ha resuelto el modo elegido.
pub fn resuelto() -> Resuelto {
    match RESUELTO.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Resuelto::Azul,
        2 => Resuelto::Claro,
        _ => Resuelto::Gris,
    }
}

/// Si el tema resuelto es el claro. Es lo que consultan los colores.
pub fn light() -> bool {
    resuelto() == Resuelto::Claro
}

pub fn mode() -> Mode {
    match MODE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Mode::Light,
        2 => Mode::Auto,
        3 => Mode::Blue,
        _ => Mode::Dark,
    }
}

pub fn set_mode(m: Mode) {
    MODE.store(
        match m {
            Mode::Dark => 0,
            Mode::Light => 1,
            Mode::Auto => 2,
            Mode::Blue => 3,
        },
        std::sync::atomic::Ordering::Relaxed,
    );
    // `Auto` DE NOCHE ES EL GRIS, que es el de casa. Quien quiera seguir a
    // Windows y que su oscuro sea el azul no puede decirlo con un solo ajuste, y
    // se deja así a sabiendas: son dos preguntas —cuándo y cuál— y hacer sitio
    // para la segunda es otra fila en una pantalla que ya tiene demasiadas.
    let r = match m {
        Mode::Dark => Resuelto::Gris,
        Mode::Blue => Resuelto::Azul,
        Mode::Light => Resuelto::Claro,
        Mode::Auto => {
            if os_prefers_light() {
                Resuelto::Claro
            } else {
                Resuelto::Gris
            }
        }
    };
    RESUELTO.store(
        match r {
            Resuelto::Gris => 0,
            Resuelto::Azul => 1,
            Resuelto::Claro => 2,
        },
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Si Windows está en tema claro para las aplicaciones.
///
/// `AppsUseLightTheme` y no `SystemUsesLightTheme`: son dos ajustes distintos y
/// la gente los tiene cruzados a menudo — barra de tareas oscura con
/// aplicaciones claras es una combinación común. El que manda aquí es el de las
/// aplicaciones, porque Lucy es una.
///
/// Si no se puede leer, oscuro. Es el tema de la casa, y adivinar claro dejaría
/// una ventana blanca a quien nunca pidió una.
#[cfg(windows)]
fn os_prefers_light() -> bool {
    use std::process::Command;
    let out = Command::new("reg")
        .args([
            "query",
            r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .split_whitespace()
            .last()
            .map(|v| v == "0x1")
            .unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn os_prefers_light() -> bool {
    false
}

// ── Superficies · escalera de elevación ──────────────────────────────────────
// La profundidad del Cockpit sale de superficies planas apiladas más bordes
// finos, nunca de sombras ni de brillos. Solo los menús flotantes llevan sombra.

// ── LA FAMILIA DE CADA TEMA, DERIVADA ───────────────────────────────────────
//
// Las ocho luminancias y los cuatro cromas de abajo salen de la escalera índigo que
// ya está probada: las familias solo cambian el TONO, nunca la profundidad ni el
// contraste. Por eso el contraste sale igual por construcción — y aun así se
// comprueban todas, que es de lo que va `todas_las_paletas_se_ven_en_los_tres_temas`.
//
// HASTA LA AUDITORÍA DEL 13-NOV-2026 HABÍA UNA FAMILIA POR PALETA DE ACENTO, cinco.
// Hoy hay dos y las pone el tema: `FAMILIA_GRIS` y `FAMILIA_AZUL`. La maquinaria es
// la misma; lo que cambió es quién la alimenta.

/// La luminancia relativa de un color, como la define WCAG.
fn luz(c: Color32) -> f32 {
    let canal = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(c.r()) + 0.7152 * canal(c.g()) + 0.0722 * canal(c.b())
}

/// Lo lejos que está un color de su propio gris. Cuánto TONO lleva.
fn croma(c: Color32) -> u8 {
    let g = ((c.r() as u16 + c.g() as u16 + c.b() as u16) / 3) as u8;
    let d = |v: u8| v.abs_diff(g);
    d(c.r()).max(d(c.g())).max(d(c.b()))
}

fn gris_de(c: Color32) -> Color32 {
    let g = ((c.r() as u16 + c.g() as u16 + c.b() as u16) / 3) as u8;
    Color32::from_rgb(g, g, g)
}

/// El color llevado EXACTAMENTE a esa luminancia, hacia el blanco o hacia el negro.
///
/// Por búsqueda binaria y no con una fórmula: la luminancia pasa por la corrección
/// gamma, así que no hay un factor que la escale. Veinte vueltas bastan para que el
/// error quede por debajo de un valor de canal.
fn a_luz(c: Color32, objetivo: f32) -> Color32 {
    let hacia_blanco = luz(c) < objetivo;
    let destino = if hacia_blanco {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let k = (lo + hi) / 2.0;
        if (luz(mezcla(c, destino, k)) < objetivo) == hacia_blanco {
            lo = k;
        } else {
            hi = k;
        }
    }
    mezcla(c, destino, (lo + hi) / 2.0)
}

/// Una TINTA de la familia: la misma luminancia y el mismo croma que la del índigo.
///
/// Alterna las dos correcciones porque se estorban —acercar un color a su gris le
/// cambia la luminancia— y en seis vueltas convergen.
fn tinta_de(familia: Color32, objetivo: f32, croma_objetivo: u8) -> Color32 {
    let mut c = a_luz(mezcla(Color32::WHITE, familia, 0.5), objetivo);
    for _ in 0..6 {
        let actual = croma(c).max(1);
        let k = (croma_objetivo as f32 / actual as f32).min(1.0);
        c = mezcla(gris_de(c), c, k);
        c = a_luz(c, objetivo);
    }
    c
}

/// Una SUPERFICIE de la familia: el tono entero, escalado hacia el negro.
///
/// Sin corregir el croma, al contrario que las tintas: una superficie desaturada es
/// un gris, y entonces las cuatro paletas vuelven a verse iguales — que es el
/// problema que esto viene a resolver.
fn superficie_de(familia: Color32, objetivo: f32) -> Color32 {
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    let escalado = |k: f32| {
        let e = |v: u8| (v as f32 * k).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgb(e(familia.r()), e(familia.g()), e(familia.b()))
    };
    for _ in 0..20 {
        let k = (lo + hi) / 2.0;
        if luz(escalado(k)) < objetivo {
            lo = k;
        } else {
            hi = k;
        }
    }
    escalado((lo + hi) / 2.0)
}

/// Las ocho de una paleta y un modo: cuatro superficies y cuatro tintas.
struct Derivadas {
    superficies: [Color32; 4],
    tintas: [Color32; 4],
    /// El extremo PROFUNDO del lienzo. El otro extremo es `superficies[0]`.
    abismo: Color32,
}

/// Objetivos del tema OSCURO, leídos de la escalera índigo que ya pasa.
const OBJ_SUP_OSC: [f32; 4] = [0.00896, 0.01350, 0.01865, 0.02910];
const OBJ_TIN_OSC: [f32; 4] = [0.83566, 0.60752, 0.40374, 0.31467];
/// Objetivos del tema CLARO. `bg2` y `bg3` se quedan en blanco puro a propósito: en
/// claro, la tarjeta que flota es la que NO tiene tinte.
const OBJ_SUP_CLA: [f32; 4] = [0.88100, 1.0, 1.0, 0.77747];
const OBJ_TIN_CLA: [f32; 4] = [0.00837, 0.03114, 0.09921, 0.12207];
/// Cuánto tono lleva cada peldaño de la escalera, por modo.
///
/// NO ES EL MISMO EN LOS DOS, y usar el del oscuro en el claro dejaba a `faint` en
/// 4.32 — lo dijo la prueba. Sobre casi-blanco, un texto oscuro necesita más tono
/// para que el tinte se note, y el peldaño más claro de la escalera oscura necesita
/// menos para no parecer de color.
const CROMA_TIN: [u8; 4] = [8, 17, 21, 25];
const CROMA_TIN_CLA: [u8; 4] = [19, 23, 22, 22];
/// Y el de las superficies CLARAS, que sí se corrige: sobre casi-blanco, el tono
/// entero sería un pastel chillón.
const CROMA_SUP_CLA: [u8; 4] = [6, 0, 0, 11];
/// Hasta dónde cae el lienzo en su esquina profunda, por modo.
///
/// ── POR QUÉ CAE Y NO SUBE, QUE ES LO QUE HACÍA ANTES ────────────────────────
///
/// El primer degradado salía HACIA ARRIBA desde la base: `bg` está en 0,00896 y el
/// extremo alto quedaba en 0,01685 — y la tarjeta está en 0,01865. Son el mismo color
/// a ojo: la separación entre tarjeta y lienzo caía a **1,022:1** en la parte alta de
/// la página, que es exactamente donde están las tarjetas de métricas del tablero. En
/// claro era peor y más fácil de ver: la tarjeta es blanco puro y el lienzo EMPEZABA
/// en blanco puro, o sea **1,000:1** — ahí arriba la tarjeta no es que se viera poco,
/// es que no existía. Encender el cristal subía el fondo hasta el nivel de las
/// tarjetas y se las comía; de ahí el «la interfaz sigue igual» con la opción puesta.
///
/// Así que el lienzo empieza EN `bg` —la esquina alta no se mueve ni un valor— y lo
/// único que hace el cristal es abrir un abismo hacia la esquina contraria. Medido con
/// estos números, para las cuatro familias y los dos modos:
///
/// - oscuro: amplitud 1,145:1, separación de la tarjeta 1,164:1 arriba y 1,333:1 en el
///   abismo, y el peor texto que cae sobre el lienzo, 6,12.
/// - claro: amplitud 1,149:1, separación 1,128:1 y 1,296:1, peor texto 4,68.
///
/// CUÁNTO MARGEN QUEDA, medido y no estimado — `cuanto_cae_el_abismo` lo imprime
/// para las cuatro familias y los dos modos:
///
/// - en CLARO hay un suelo de verdad, y está cerca: entre 0,7235 (Esmeralda) y 0,7319
///   (Magenta), según la familia. Debajo de ahí el `faint` que cae directamente sobre
///   el lienzo baja de 4,5. Los 0,76 dejan entre un 19 % y un 23 % del recorrido.
/// - en OSCURO no hay suelo: el barrido llega a 0,0 —negro puro— sin que nada baje de
///   AA ni la tarjeta deje de separarse. Así que 0,00150 no es un límite, es una
///   elección sobre lo hondo que se quiere que SE VEA. Sube o baja sin pedir permiso
///   a nadie; el instrumento lo dirá si eso cambia.
const OBJ_ABISMO: [f32; 2] = [0.00150, 0.76];
/// Y el croma del abismo claro, que sí se corrige por lo mismo que las superficies
/// claras: a esa luminancia el tono entero sería un pastel chillón.
const CROMA_ABISMO_CLA: u8 = 11;

/// La familia SIN TONO: de aquí salen las superficies y las tintas del Gris.
///
/// ── UN GRIS CUALQUIERA SIRVE, Y POR ESO ES EL DEL MEDIO ─────────────────────
///
/// Lo único que la derivación toma de una familia es su DIRECCIÓN: la luminancia
/// la ponen los objetivos de abajo. La dirección de un gris es un gris, sea cual
/// sea, así que `superficie_de` devuelve la misma escalera para `#808080` que
/// para `#101010`. Se escribe el del medio para que nadie lea aquí una decisión
/// de luminosidad que no existe.
///
/// LO QUE SALE, medido con `la_tabla_de_temas`: lienzo `#171717`, cromo
/// `#1E1E1E`, tarjeta `#252525`, hover `#2F2F2F`; texto `#EBEBEB`. Las mismas
/// luminancias que la escalera de siempre —los objetivos no se han tocado—, así
/// que cada contraste que estaba demostrado lo sigue estando por construcción, y
/// aun así se comprueban todos.
const FAMILIA_GRIS: Color32 = Color32::from_rgb(0x80, 0x80, 0x80);

/// La familia del Azul y del Claro: la que traía la paleta Grafito.
///
/// ── NO SE HA ELEGIDO UN AZUL: SE HA CONSERVADO EL QUE HABÍA ─────────────────
///
/// El encargo fue «deja el azul», y el azul-negro que se veía en pantalla era
/// esta familia y ninguna otra — la del dueño del producto estaba en Grafito.
/// Cambiarla por un azul «más azul» habría sido decidir por él algo que no pidió.
/// Es UNA constante: si un día quiere el tema más saturado, se toca aquí y las
/// pruebas de contraste dicen si cabe.
const FAMILIA_AZUL: Color32 = Color32::from_rgb(0x8A, 0x94, 0xA6);

fn derivadas() -> &'static Derivadas {
    static TABLA: std::sync::OnceLock<[Derivadas; 3]> = std::sync::OnceLock::new();
    let t = TABLA.get_or_init(|| {
        let oscuro = |f: Color32| Derivadas {
            superficies: std::array::from_fn(|i| superficie_de(f, OBJ_SUP_OSC[i])),
            tintas: std::array::from_fn(|i| tinta_de(f, OBJ_TIN_OSC[i], CROMA_TIN[i])),
            abismo: superficie_de(f, OBJ_ABISMO[0]),
        };
        let claro = |f: Color32| Derivadas {
            superficies: std::array::from_fn(|i| {
                if CROMA_SUP_CLA[i] == 0 {
                    Color32::WHITE
                } else {
                    tinta_de(f, OBJ_SUP_CLA[i], CROMA_SUP_CLA[i])
                }
            }),
            tintas: std::array::from_fn(|i| tinta_de(f, OBJ_TIN_CLA[i], CROMA_TIN_CLA[i])),
            abismo: tinta_de(f, OBJ_ABISMO[1], CROMA_ABISMO_CLA),
        };
        // EL ORDEN ES EL DEL `match` DE ABAJO, que es quien indexa.
        [oscuro(FAMILIA_GRIS), oscuro(FAMILIA_AZUL), claro(FAMILIA_AZUL)]
    });
    &t[match resuelto() {
        Resuelto::Gris => 0,
        Resuelto::Azul => 1,
        Resuelto::Claro => 2,
    }]
}

/// Si la ventana se pinta con profundidad: degradado, láminas y sombras.
///
/// ── ENCENDIDO DE SERIE, Y ANTES NO ──────────────────────────────────────────
///
/// Mientras esto era una ventana TRANSLÚCIDA de verdad, apagarlo era lo correcto:
/// no cambiaba colores, cambiaba de QUÉ depende el contraste — la superficie pasaba
/// a ser la mezcla con el escritorio del operador, y eso no se demuestra desde aquí.
/// Esa ventana resultó no poder hacerse (ver `pinta_lienzo`), y lo que hay ahora es
/// un fondo que ponemos nosotros: conocido, con dos extremos, y dentro de la misma
/// demostración que el resto. Ver `el_cristal_de_dentro_sigue_siendo_demostrable`.
///
/// Es un global y no un campo porque lo leen el pintado de cada fotograma, el color
/// de limpieza que pide `eframe` y el atributo de la ventana, que viven en tres
/// sitios distintos.
static CRISTAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Si la profundidad del fondo está encendida.
pub fn cristal() -> bool {
    CRISTAL.load(std::sync::atomic::Ordering::Relaxed)
}

/// La enciende o la apaga. Devuelve `true` si ha cambiado.
///
/// EL RETORNO NO LO LEE NADIE, y el doc decía que era «lo que decide si hay que
/// volver a pedirle el material a Windows». No lo decide: los dos llamantes
/// —`vista_config` y el arranque de `main`— lo descartan, y quien pide el material
/// es la comparación `self.cristal_puesto != theme::cristal()` de
/// `App::pide_el_material`, que vive en otro fichero y mira el estado, no este
/// `bool`. Se deja el valor porque es correcto y barato, pero sin prometer que
/// alguien lo use.
pub fn set_cristal(v: bool) -> bool {
    CRISTAL.swap(v, std::sync::atomic::Ordering::Relaxed) != v
}

/// El lienzo de la ventana. Con el cristal encendido, el extremo de ARRIBA del
/// degradado; con él apagado, el color plano de siempre.
///
/// ── POR QUÉ UN DEGRADADO Y NO UNA VENTANA TRANSLÚCIDA ───────────────────────
///
/// Porque lo segundo no se puede, medido: el gestor de escritorio acepta las cuatro
/// llamadas —`DWMWA_SYSTEMBACKDROP_TYPE`, el marco extendido y el alfa por píxel, las
/// tres con `S_OK`— y la ventana se sigue componiendo opaca. El backend de OpenGL de
/// `eframe` no entrega alfa por píxel en Windows; `winit` ya pide el
/// `DwmEnableBlurBehindWindow` al crear la ventana y no basta. Conseguirlo costaría
/// cambiar de backend a `wgpu`, que es otra decisión y otro día.
///
/// Y EL DEGRADADO ES MEJOR INGENIERÍA PARA ESTA APLICACIÓN, no un premio de consolación:
/// lo que hay detrás de cada tarjeta lo ponemos nosotros, así que se CONOCE. La prueba
/// de contraste sigue siendo una demostración —ver `toda_la_escalera_de_texto_se_lee_
/// en_los_tres_temas`, que ahora mide también contra los dos extremos del degradado— y
/// no una esperanza sobre el escritorio que tenga cada uno.
pub fn lienzo() -> Color32 {
    bg()
}

/// El extremo PROFUNDO del lienzo. Igual al otro con el cristal apagado.
pub fn lienzo_abajo() -> Color32 {
    if !cristal() {
        return bg();
    }
    derivadas().abismo
}

/// El relleno del cromo —rail, cabecera, pie y el panel de trabajo— con el cristal
/// encendido. Opaco sin él.
///
/// ── QUE SEA TRANSLÚCIDO ES LO QUE PIDE EL ENCARGO ──────────────────────────
///
/// «Un panel que parece acrílico esmerilado. El color de fondo se intuye a través de
/// la barra». Para que se intuya, el degradado tiene que pasar POR DEBAJO del rail —
/// de ahí que el lienzo se pinte de una vez sobre toda la ventana y no dentro del
/// panel central.
///
/// Y ES TRANSPARENTE DEL TODO, no un velo, porque lo dijo una medida: con `bg2` al
/// 72 % el rail se separaba del lienzo **1,082:1** —lo cantó
/// `la_tarjeta_flota_sobre_el_lienzo_en_toda_la_pagina` en cuanto existió— y 1,08 no
/// es una superficie, es una mancha. Subirlo no se podía: para separarse de verdad
/// habría que llevarlo al nivel de las tarjetas, y entonces el rail compite con ellas.
///
/// LA SALIDA ES QUE NO COMPITA. Una tarjeta FLOTA y tiene que verse que está encima;
/// el cromo ENMARCA y su trabajo es desaparecer. Así que el rail, la cabecera y el pie
/// dejan de tener color propio y se quedan en la raya de separación que egui ya pinta
/// con `bdr()` —blanco al 12 %, que es justo el filo del encargo—. Es además lo que
/// pedía al pie de la letra: «el color de fondo se intuye a través de la barra».
///
/// El texto que va encima no queda sin demostrar: cae sobre el lienzo, y el lienzo
/// está en `el_cristal_de_dentro_sigue_siendo_demostrable` por sus dos extremos.
pub fn relleno_cromo() -> Color32 {
    if cristal() {
        Color32::TRANSPARENT
    } else {
        bg2()
    }
}

/// El fondo de una consola: el PTY de NexShell y cualquier volcado monoespaciado.
///
/// ── NO ES UNA TARJETA, Y POR ESO NO LLEVA SU COLOR ──────────────────────────
///
/// Una tarjeta FLOTA, así que va por encima del lienzo. Una consola es lo contrario:
/// es un hueco en la pantalla donde cae texto de otra máquina, y lo que ayuda ahí es
/// que esté HUNDIDA. Es además lo que pedía el encargo al llegar a NexShell: «el área
/// de comandos usa un cristal mucho más oscuro para no comprometer la legibilidad».
///
/// Se va al mismo sitio que el fondo del abismo, que ya está en la demostración de
/// contraste como «lienzo abajo» — o sea que el texto de la consola no es un caso
/// nuevo que haya que medir aparte, es uno que ya estaba medido.
pub fn relleno_consola() -> Color32 {
    lienzo_abajo()
}

/// Cuánto se separan las dos caras de una tarjeta de su color medio.
///
/// ── EL TECHO LO PUSO LA MEDIDA, Y ESTÁ SEIS VECES POR DEBAJO DE LO PEDIDO ──
///
/// El encargo pedía un degradado interno de `rgba(30,36,46,220)` a
/// `rgba(18,22,28,235)`, que es un salto de luminancia de alrededor del 25 %. No
/// cabe: barrido para las cinco familias y los dos modos, a partir del 6 % el texto
/// más tenue sobre la cara alta baja de 4,5 —da 4,41— y a partir del 14 % la cara
/// baja deja de separarse del lienzo. El 4 % es el último escalón que pasa las dos
/// cosas, y aquí va 3,5 para no vivir en el filo.
///
/// La causa es la misma de siempre en esta aplicación: la escalera de texto ya ocupa
/// lo alto del rango, así que la tarjeta tiene poco sitio hacia arriba, y hacia abajo
/// la espera el lienzo. Un degradado de verdad necesitaría un texto más oscuro, que
/// es una decisión mucho más grande que un degradado.
///
/// Y SE NOTA IGUAL, porque lo que vende la lámina no es el salto: es que el canto de
/// arriba sea más claro que el de abajo. Tres puntos y medio bastan para eso.
const CARA: f32 = 0.035;

/// Las dos caras de UN relleno cualquiera: la alta hacia la luz, la baja a la sombra.
///
/// TOMA EL RELLENO Y NO LO SUPONE, y eso fue una regresion de la primera version: al
/// sacar el degradado de `relleno_tarjeta()` directamente, `marco_continuo` dejaba
/// de usar el color que le pasan y la tarjeta de error —la unica que va en rojo,
/// `card_on(.., red_bg(), ..)`— se pintaba gris como las demas. Lo canto clippy con
/// un «unused variable: relleno», que es un aviso de estilo delatando un fallo.
///
/// En claro la luz entra OSCURECIENDO: la tarjeta ya es casi blanca y subirla mas la
/// dejaria fuera del monitor, asi que el degradado no existiria.
pub fn caras_de(relleno: Color32) -> (Color32, Color32) {
    let (hacia_luz, hacia_sombra) = if light() {
        (Color32::BLACK, Color32::WHITE)
    } else {
        (Color32::WHITE, Color32::BLACK)
    };
    (
        mezcla_alfa(relleno, hacia_luz, CARA),
        mezcla_alfa(relleno, hacia_sombra, CARA),
    )
}

/// Como `mezcla`, pero conservando el alfa del primero.
///
/// `mezcla` devuelve opaco, y el relleno de la tarjeta NO lo es con el cristal
/// encendido: usarla aquí convertía la lámina en una plancha y se perdía el
/// degradado del lienzo por debajo, que es la mitad del efecto.
fn mezcla_alfa(a: Color32, b: Color32, k: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * (1.0 - k) + y as f32 * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), a.a())
}

/// Un anillo de progreso: el arco recorrido sobre el surco entero.
///
/// ── POR QUÉ A MANO Y NO CON UN WIDGET ──────────────────────────────────────
///
/// egui no trae ninguno, y las dos formas de improvisarlo son peores: un
/// `ProgressBar` curvado no existe, y pintar un sector relleno con
/// `circle_filled` encima de otro deja un disco, no un anillo. Un trazo sobre una
/// polilínea de arco es exactamente lo que es.
///
/// EMPIEZA ARRIBA Y GIRA COMO EL RELOJ. Un progreso que arranca a las tres en punto
/// se lee como un gráfico de sectores, que es otra cosa: aquello reparte un total
/// entre categorías y esto dice cuánto se lleva de un camino.
pub fn anillo(
    painter: &egui::Painter,
    centro: egui::Pos2,
    radio: f32,
    grosor: f32,
    frac: f32,
    color: Color32,
    surco: Color32,
) {
    // 64 segmentos para la vuelta entera: por debajo de 48 el arco se ve poligonal
    // a este radio, y por encima no cambia nada en pantalla.
    let arco = |desde: f32, hasta: f32, c: Color32| {
        let n = (((hasta - desde) / std::f32::consts::TAU) * 64.0).abs().ceil().max(2.0) as usize;
        let pts: Vec<egui::Pos2> = (0..=n)
            .map(|i| {
                let a = desde + (hasta - desde) * i as f32 / n as f32;
                egui::pos2(centro.x + radio * a.cos(), centro.y + radio * a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pts, egui::Stroke::new(grosor, c)));
    };
    let arriba = -std::f32::consts::FRAC_PI_2;
    arco(arriba, arriba + std::f32::consts::TAU, surco);
    if frac > 0.0 {
        arco(arriba, arriba + std::f32::consts::TAU * frac.clamp(0.0, 1.0), color);
    }
}

/// La lámina de una tarjeta: su forma, rellena con un degradado vertical.
///
/// UN ABANICO DE TRIÁNGULOS SOBRE LA SUPERELIPSE, y no un rectángulo recortado: la
/// forma ya es convexa, así que abanicarla desde el primer vértice la cubre entera y
/// el color por vértice lo interpola la tarjeta gráfica. Recortar habría pedido una
/// capa de recorte por tarjeta, y hay nueve en el tablero.
pub fn lamina(forma: &[egui::Pos2], arriba: Color32, abajo: Color32) -> egui::Shape {
    let (mut alto, mut bajo) = (f32::INFINITY, f32::NEG_INFINITY);
    for p in forma {
        alto = alto.min(p.y);
        bajo = bajo.max(p.y);
    }
    let h = (bajo - alto).max(1.0);
    let mut malla = egui::Mesh::default();
    for p in forma {
        malla.colored_vertex(*p, mezcla_alfa(arriba, abajo, (p.y - alto) / h));
    }
    for i in 1..forma.len().saturating_sub(1) {
        malla.add_triangle(0, i as u32, i as u32 + 1);
    }
    egui::Shape::mesh(malla)
}

/// El relleno de una tarjeta. Con cristal, translúcida sobre el degradado.
///
/// 232 de 255 son un 9 % de translucidez: lo justo para que el degradado se mueva
/// por debajo de la tarjeta y la haga parecer una lámina, y poco para que el
/// contraste del texto apenas se entere. Lo que se gana no es ver el degradado: es
/// que el borde de la tarjeta deje de ser la única cosa que la separa del fondo.
pub fn relleno_tarjeta() -> Color32 {
    if cristal() {
        Color32::from_rgba_unmultiplied(bg3().r(), bg3().g(), bg3().b(), 232)
    } else {
        bg3()
    }
}

/// Dos colores mezclados, con `k` de 0 a 1 de lo segundo.
///
/// No se llama `tinte` porque ese nombre ya es de otra cosa aqui —el chip
/// premultiplicado— y dos funciones con el mismo nombre para dos operaciones
/// distintas es como se acaban usando la que no era.
/// `mezcla`, abierta a la cascara.
///
/// La tira de hilos necesita apagar el color de una barra hacia su canal para
/// darle degradado, y la mezcla de dos colores es exactamente eso. Escribirla alli
/// seria la quinta copia de una funcion de cuatro lineas que ya existe aqui.
pub fn mezcla_publica(a: Color32, b: Color32, k: f32) -> Color32 {
    mezcla(a, b, k)
}

fn mezcla(a: Color32, b: Color32, k: f32) -> Color32 {
    let m = |x: u8, y: u8| {
        (x as f32 * (1.0 - k) + y as f32 * k)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Pinta el lienzo: un degradado en diagonal con el cristal encendido, un relleno
/// plano sin él.
///
/// UNA MALLA DE CUATRO VÉRTICES y no dos rectángulos: egui no tiene degradados, pero
/// sí mallas con color por vértice, y el interpolado lo hace la tarjeta gráfica. Dos
/// rectángulos dejarían una banda visible justo en la costura.
///
/// EN DIAGONAL Y NO EN VERTICAL porque el resto del vocabulario ya dice de dónde
/// viene la luz: el filo de las tarjetas está ARRIBA. Un degradado vertical deja las
/// dos esquinas altas iguales y no cuenta nada; uno en diagonal pone el foco en la
/// esquina de la que ya cuelgan los filos, y las dos esquinas de en medio se calculan
/// solas como la mitad del camino.
pub fn pinta_lienzo(painter: &egui::Painter, rect: egui::Rect) {
    if !cristal() {
        painter.rect_filled(rect, 0.0, bg());
        return;
    }
    let (a, b) = (lienzo(), lienzo_abajo());
    let medio = mezcla(a, b, 0.5);
    let mut malla = egui::Mesh::default();
    for (p, c) in [
        (rect.left_top(), a),
        (rect.right_top(), medio),
        (rect.right_bottom(), b),
        (rect.left_bottom(), medio),
    ] {
        malla.colored_vertex(p, c);
    }
    malla.add_triangle(0, 1, 2);
    malla.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(malla));
}

/// `--surface-0` — lienzo de la página.
pub fn bg() -> Color32 {
    derivadas().superficies[0]
}
/// `--surface-1` — cromo: rail, cabecera, pie, y los paneles grandes.
pub fn bg2() -> Color32 {
    derivadas().superficies[1]
}
/// `--surface-2` — tarjetas y controles en reposo.
///
/// ⚠ `bg2` Y `bg3` SON EL MISMO BLANCO EN EL TEMA CLARO, y de ahí salió una
/// familia entera de fallos. La escalera tiene cuatro peldaños y en un tema claro
/// no hay cuatro blancos distintos que sigan siendo blancos, así que los dos de
/// en medio coinciden. No es un error: es lo que hace que el tema claro se vea
/// como un tema claro y no como un gris.
///
/// LO QUE SÍ ES UN ERROR es apoyar en esa diferencia una señal de ESTADO. Un
/// hover que pinta `bg3` sobre una superficie que ya es `bg2` no se ve — y no
/// falla, no avisa, simplemente no pasa nada al pasar el ratón. Se encontró en
/// tres sitios: el rail de módulos, la lista de equipos de NexShell y el botón
/// de refresco del dashboard remoto. Los tres eran el elemento más usado de su
/// pantalla.
///
/// LA REGLA: para el estado de un control, el salto va a `bg4`, que es el único
/// peldaño distinto de los otros tres en los DOS temas. `bg3` sobre `bg()` sí
/// vale —ahí la diferencia existe en ambos— y por eso las filas del visor de
/// logs se quedan como están.
pub fn bg3() -> Color32 {
    derivadas().superficies[2]
}
/// `--surface-3` — hover, seleccionado, flotante, y el carril de las barras.
pub fn bg4() -> Color32 {
    derivadas().superficies[3]
}

// ── Bordes ───────────────────────────────────────────────────────────────────
// Blanco translúcido, no un color sólido: así el mismo borde funciona sobre las
// cuatro superficies sin recalcularlo, que es justo lo que hace el CSS.

/// `--border` — `rgba(255,255,255,0.12)`. Premultiplicado: blanco con alfa `a`
/// es `(a,a,a,a)`, y el constructor premultiplicado es el único que es `const`.
///
/// DOBLÓ SU ALFA CON LA PROFUNDIDAD, y el comentario decía 0,06 hasta que lo cazó
/// una revisión. Ahora la raya de 1 px es lo único que separa el cromo del lienzo
/// —ver `relleno_cromo`, que ya no lleva relleno— y es el filo que pedía el encargo
/// («trazos de 1px en blanco con opacidad del 10-15 %»). Dos sitios más razonan
/// sobre ese 12 %: `relleno_cromo` y `pinta_filo`.
pub fn bdr() -> Color32 {
    if light() {
        Color32::from_rgba_premultiplied(2, 2, 5, 26)
    } else {
        Color32::from_rgba_premultiplied(31, 31, 31, 31)
    }
}
/// El filete de una tarjeta o de un panel: la raya de 1 px que los despega del
/// lienzo. Blanco al 7 % en oscuro y negro al 9 % en claro.
///
/// ── POR QUÉ NO ES `bdr`, QUE ES LO QUE LLEVABAN ─────────────────────────────
///
/// `bdr` va al 12 % porque tiene otro trabajo: con la profundidad encendida es LO
/// ÚNICO que separa el cromo —carril, cabecera, pie— del lienzo, que no lleva
/// relleno (ver `relleno_cromo`). Una tarjeta no está en ese caso: ya se separa
/// por su RELLENO, y lo demuestra `la_tarjeta_flota_sobre_el_lienzo_en_toda_la_
/// pagina` con 1,16:1 arriba y 1,33:1 en el abismo. Encima de eso, una raya al
/// 12 % en cada una de las nueve tarjetas del tablero es lo que la auditoría del
/// 13-nov-2026 midió como hallazgo C2: «un borde de 1 px en cada tarjeta», el
/// lenguaje de un panel de operaciones.
///
/// Las cuatro aplicaciones con las que se comparó separan por tono y, si llevan
/// raya, es casi del tono del fondo. Al 7 % la raya afina el canto de la tarjeta
/// sin dibujar una caja.
///
/// NO SE QUITA DEL TODO, y es por los paneles de Configuración: van sobre `bg2`,
/// que se separa del lienzo solo 1,08:1 —es cromo, no tarjeta—, y sin ninguna
/// raya un panel sería una mancha. No lleva texto encima, así que no entra en
/// ninguna demostración de contraste.
pub fn filete() -> Color32 {
    if light() {
        Color32::from_black_alpha(23)
    } else {
        Color32::from_white_alpha(18)
    }
}
/// `--border-strong` — `rgba(255,255,255,0.20)`. Subió con `bdr`, y por lo mismo.
pub fn bdr2() -> Color32 {
    if light() {
        Color32::from_rgba_premultiplied(4, 3, 9, 46)
    } else {
        Color32::from_rgba_premultiplied(51, 51, 51, 51)
    }
}

// ── Texto · escalera de contraste ────────────────────────────────────────────

/// `--text-primary` — títulos, cifras héroe, etiquetas activas.
pub fn txt() -> Color32 {
    derivadas().tintas[0]
}
/// `--text-secondary` — cuerpo, narrativa.
pub fn txt2() -> Color32 {
    derivadas().tintas[1]
}
/// `--text-muted` — etiquetas, chips secundarios, marcas de tiempo.
pub fn txt3() -> Color32 {
    derivadas().tintas[2]
}
/// `--text-faint` — rótulos de instrumento, subtítulos, pistas.
///
/// SUBIDO HASTA QUE SE LEE, y lo que había antes no se leía. Los valores viejos
/// —`#8792A0` en claro, `#5C6672` en oscuro— dan 2.74 y 2.81 de contraste contra
/// el lienzo. El mínimo de la norma para texto pequeño es 4.5, y ni siquiera
/// llegaban al 3.0 que se le pide a una LÍNEA o a un icono.
///
/// No era un color de adorno pagando el precio de serlo: de sus ciento tres
/// usos, prácticamente todos son TEXTO —los rótulos de instrumento («DISCO
/// SISTEMA») y las dos líneas de detalle de cada tarjeta KPI— y ninguno es
/// pintura. O sea que el peldaño más flojo de la escalera llevaba encima las
/// etiquetas que dicen qué es cada número, a diez y once puntos.
///
/// El precio es que se acerca a `txt3`, y se acepta a sabiendas: la escalera
/// pierde algo de separación en el último tramo (4.50 contra 5.32 en claro) y
/// gana que ese tramo exista de verdad. Un peldaño ilegible no es un peldaño.
///
/// Aquello se resolvió moviendo SOLO la luminosidad de dos valores escritos a mano,
/// y hoy ya no hay dos valores: `faint` es el último peldaño de una escalera que
/// cada TEMA deriva de su familia, con la luminancia y el croma fijados por
/// `OBJ_TIN_*` y `CROMA_TIN*`. O sea que no es «el mismo gris azulado de siempre»:
/// son tres —el del Gris, sin tono; el del Azul y el del Claro— y lo que se
/// conserva de aquella decisión es el objetivo de luminancia. (Fueron cinco, uno
/// por paleta de acento, mientras el fondo colgaba del acento.) Lo exige
/// `toda_la_escalera_de_texto_se_lee_en_los_tres_temas`, que recorre las cinco
/// paletas por los tres temas.
pub fn faint() -> Color32 {
    derivadas().tintas[3]
}
/// `--text-disabled` — inactivo.
///
/// ── ESCRITO A MANO Y FUERA DE LA FAMILIA, A SABIENDAS ──────────────────────
///
/// El valor oscuro es un violeta-gris de cuando la base era índigo: no se deriva de
/// la familia, así que en Grafito —que no tiene tono— desentonaría. No se arregla
/// porque **no lo usa nadie**: de ahí el `allow(dead_code)`. Derivarlo sería escribir
/// una derivación que ningún píxel lee, y dejarlo sin esta nota sería dejar una
/// trampa para quien lo estrene.
///
/// Si algún día se usa: su sitio es `derivadas().tintas`, con un objetivo por debajo
/// de `faint`, y entra en `toda_la_escalera_de_texto_se_lee_en_los_tres_temas`.
#[allow(dead_code)]
pub fn disabled() -> Color32 {
    if light() {
        Color32::from_rgb(0xB4, 0xBD, 0xC7)
    } else {
        Color32::from_rgb(0x5C, 0x56, 0x80)
    }
}

// ── La paleta de acento ──────────────────────────────────────────────────────
//
// UN SOLO COLOR GOBIERNA TODO EL ACENTO de Lucy: la navegación activa, la
// actividad del agente, el progreso, lo hecho. Por eso se puede cambiar sin
// tocar nada más — y por eso hay que elegirlo con cuidado.
//
// LO QUE NO SE OFRECE, Y POR QUÉ. Ni rojo ni ámbar. En esta aplicación el rojo
// significa «esto ha fallado» y el ámbar «cuidado con esto», y son colores que
// aparecen sobre comandos destructivos y avisos de seguridad. Un acento del
// mismo color haría que la mitad de la pantalla pareciera una advertencia — y,
// peor, que una advertencia de verdad se leyera como decoración. El azul también
// queda fuera: es el color del operador en el hilo de conversación.

/// Un acento, en sus dos modos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paleta {
    // ── AQUÍ HUBO UN CAMPO `familia`, Y SE FUE CON LA AUDITORÍA DEL 13-NOV ──
    //
    // Era «el tono al que tira TODO el fondo de esta paleta»: de él se derivaban
    // las cuatro superficies y la escalera de texto, y nació de un reporte
    // literal —«cambiar de tema vuelve la interfaz casi del mismo color y eso deja
    // muy monótona la vista»—. Resolvió aquello y trajo lo contrario: con el fondo
    // colgando del acento, fondo, tarjetas, bordes y píldoras tiraban todos al
    // mismo tono (hallazgo C3), y no había forma de pedir «gris con acento verde».
    //
    // Hoy el fondo lo pone el TEMA —ver `Mode` y `derivadas`— y la paleta es lo
    // que su nombre dice. Cambiar de acento vuelve a repintar solo lo que se
    // ilumina: es la consecuencia buscada, no un descuido, y la monotonía de
    // entonces tiene ahora su propio mando, que es elegir entre Gris, Azul y Claro.
    /// El nombre que ve el operador.
    pub nombre: &'static str,
    /// La clave con la que se guarda. Estable: cambiarla dejaría la elección de
    /// todo el mundo en el valor de fábrica sin avisar.
    pub clave: &'static str,
    claro: (u8, u8, u8),
    claro_hover: (u8, u8, u8),
    oscuro: (u8, u8, u8),
    oscuro_hover: (u8, u8, u8),
}

/// Las paletas disponibles. La primera es la de casa.
///
/// LOS DOS ACENTOS CLAROS SE OSCURECIERON UN PASO MÁS, y no es un cambio de
/// gusto: es terminar algo que el CSS ya había empezado. `cockpit-tokens.css`
/// dice al lado del valor «emerald oscurecido para contraste sobre blanco», así
/// que la intención estaba escrita — pero medido, `#12A379` daba 2.78 sobre el
/// lienzo claro. Ni el 4.5 de la norma para texto, ni el 3.0 que se le pide a una
/// barra o a un icono. El oscurecido se había quedado a medio camino.
///
/// Esmeralda y Cian, y solo ellas. Violeta (5.15) y Magenta (4.61) ya pasaban, y
/// los cuatro acentos oscuros pasan de sobra —el más flojo va por 6.10—, porque
/// sobre un lienzo casi negro un color saturado tiene todo el margen del mundo.
///
/// El hover baja lo mismo que bajaba antes, para que la distancia entre reposo y
/// hover siga siendo la que era.
/// ── LOS CUATRO CLAROS BAJARON UN PELDAÑO, Y NO POR GUSTO ────────────────────
///
/// Pasaban el contraste sobre las cuatro superficies, pero por centésimas: 4.51
/// el Cian sobre `bg4`, 4.55 la Esmeralda. Y ahí no acaba la lista de sitios
/// donde el acento hace de texto — `color_nivel` devuelve el par
/// `(acc(), acc_bg())`, o sea ACENTO SOBRE SU PROPIO CHIP, que es la superficie
/// más dura que existe porque el fondo lleva dentro el mismo color de la letra.
///
/// Y ese chip tiene un techo que no depende del tinte: cuando el tinte se
/// desvanece el chip tiende a la superficie, así que el contraste sobre el chip
/// NUNCA pasa del contraste sobre la superficie. Con los valores viejos ese techo
/// era 4.51 —justo el mínimo— y el chip se quedaba debajo por definición. Bajar
/// el alfa no podía arreglarlo; había que darle aire al acento.
///
/// EL HOVER SE MUEVE LO MISMO QUE LA BASE. Oscurecer solo la base habría dejado
/// las dos a tres milésimas de luminosidad en el Cian: un control que no contesta
/// al ratón, que es el mismo fallo mudo que ya documenta `bg3`. La separación de
/// cada pareja se conserva exacta.
pub const PALETAS: &[Paleta] = &[
    Paleta {
        nombre: "Esmeralda",
        clave: "esmeralda",
        claro: (0x0C, 0x66, 0x4C),
        claro_hover: (0x0A, 0x55, 0x3F),
        oscuro: (0x3D, 0xD6, 0xA4),
        oscuro_hover: (0x34, 0xC2, 0x96),
    },
    Paleta {
        nombre: "Cian",
        clave: "cian",
        claro: (0x0A, 0x62, 0x75),
        claro_hover: (0x09, 0x53, 0x64),
        oscuro: (0x4C, 0xD2, 0xE8),
        oscuro_hover: (0x3F, 0xBC, 0xD1),
    },
    Paleta {
        nombre: "Violeta",
        clave: "violeta",
        claro: (0x63, 0x40, 0x9F),
        claro_hover: (0x53, 0x36, 0x86),
        oscuro: (0xBB, 0xA0, 0xFF),
        oscuro_hover: (0xA9, 0x8C, 0xF5),
    },
    Paleta {
        nombre: "Magenta",
        clave: "magenta",
        claro: (0x9A, 0x2C, 0x76),
        claro_hover: (0x81, 0x25, 0x63),
        oscuro: (0xF5, 0x8F, 0xD0),
        oscuro_hover: (0xE2, 0x7C, 0xBC),
    },
    // ── LA SOBRIA, Y VA LA ÚLTIMA A PROPÓSITO ──────────────────────────────
    //
    // Al final de la lista porque el índice 0 es la paleta de quien nunca ha
    // elegido ninguna: meterla delante le cambiaría la aplicación a todo el que
    // no ha tocado nada.
    //
    // POR QUÉ NACIÓ: mientras cada paleta teñía con su familia la pantalla entera,
    // las cuatro primeras eran tonos saturados y no había forma de pedir «oscuro y
    // ya». Ésta lo devolvía, con una familia gris-azulada.
    //
    // ESE PAPEL YA NO ES SUYO. Desde que el fondo lo pone el tema, «oscuro y ya» es
    // el tema Gris, y la familia que esta paleta traía —`#8A94A6`— es hoy
    // `FAMILIA_AZUL`: el azul-negro que se veía con ella puesta es, valor por valor,
    // el tema Azul. Lo que queda aquí es solo su acento, el acero de abajo, que
    // sigue siendo el más callado de los cinco.
    //
    // ── EL ACENTO SÍ LLEVA TONO, Y LO DECIDIÓ UNA MEDIDA ───────────────────
    //
    // Lo coherente habría sido un acento casi blanco: sin color, el énfasis se
    // marca con luz. Medido, no se puede: contra `txt` da **1,03:1**. Son el mismo
    // color. El techo lo pone la escalera de texto, que ya vive en lo más alto del
    // rango —`txt` está en una luminancia de 0,836— así que por arriba no queda
    // sitio y el énfasis tiene que venir del tono. Con este acero, 1,56:1.
    //
    // Croma 37, para situarlo: la escalera de texto va de 8 a 25 y los semánticos
    // andan por 60. O sea, teñido lo justo para no ser texto y lo justo para no
    // competir con un aviso.
    Paleta {
        nombre: "Grafito",
        clave: "grafito",
        claro: (0x2C, 0x47, 0x66),
        claro_hover: (0x22, 0x38, 0x52),
        oscuro: (0x9F, 0xC2, 0xE8),
        oscuro_hover: (0x8C, 0xAF, 0xD6),
    },
];

/// La elegida, por índice en `PALETAS`.
///
/// En un atómico y no en la struct de la aplicación por lo mismo que el modo
/// claro/oscuro: estas funciones las llama cualquier widget en cualquier punto
/// del árbol, y pasarles el estado por parámetro obligaría a atravesar toda la
/// interfaz con un argumento que casi nadie usa.
static ACENTO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// La paleta activa.
pub fn paleta() -> &'static Paleta {
    let i = ACENTO.load(std::sync::atomic::Ordering::Relaxed);
    PALETAS.get(i).unwrap_or(&PALETAS[0])
}

/// Cambia la paleta. Fuera de rango deja la de casa — una clave de una versión
/// futura no puede dejar la aplicación sin acento.
/// El turno del ESTADO GLOBAL del tema: el modo y la paleta.
///
/// ── UN CERROJO, Y NO UNO POR MÓDULO ─────────────────────────────────────────
///
/// `set_paleta` y `set_mode` escriben atómicos de proceso, y las pruebas corren
/// en paralelo en el mismo binario. Había DOS cerrojos —uno en las pruebas de
/// este fichero y otro en las de maquetación— así que cada grupo se serializaba
/// consigo mismo y los dos seguían pisándose: la píldora se pinta con un acento y
/// se busca comparando con el otro, salen CERO píldoras, y el fallo culpa a un
/// test distinto cada vez.
///
/// LO QUE SE SABE Y LO QUE NO. La carrera existe por CONSTRUCCIÓN: dos grupos
/// escribiendo el mismo atómico con un cerrojo cada uno. El síntoma apareció una
/// vez —la píldora, cero formas— y al deshacer este arreglo NO se reprodujo en
/// ocho pasadas, así que no hay un antes y un después medidos y este cerrojo no
/// puede presumir de haberlo arreglado. Se queda porque la carrera es demostrable
/// leyendo, no porque se haya visto morir.
///
/// Vive aquí porque aquí vive lo que protege. Quien mire el acento o el modo pide
/// turno con esto, venga de donde venga.
#[cfg(test)]
pub(crate) fn turno_del_tema() -> std::sync::MutexGuard<'static, ()> {
    static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
    L.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_paleta(i: usize) {
    ACENTO.store(if i < PALETAS.len() { i } else { 0 }, std::sync::atomic::Ordering::Relaxed);
}

/// El índice de una clave guardada. Desconocida = la de casa.
pub fn paleta_de(clave: &str) -> usize {
    PALETAS.iter().position(|p| p.clave == clave).unwrap_or(0)
}

/// El acento base, según modo y paleta.
fn acc_rgb() -> (u8, u8, u8) {
    let p = paleta();
    if light() { p.claro } else { p.oscuro }
}

// ── Acento · la esmeralda de Lucy ────────────────────────────────────────────
// UN acento por vista. Nav activo, actividad del agente, progreso, "hecho".

/// `--accent`.
pub fn acc() -> Color32 {
    let (r, g, b) = acc_rgb();
    Color32::from_rgb(r, g, b)
}
/// `--accent-hover`.
pub fn acc_hover() -> Color32 {
    let p = paleta();
    let (r, g, b) = if light() { p.claro_hover } else { p.oscuro_hover };
    Color32::from_rgb(r, g, b)
}
/// `--accent-ink` — texto SOBRE un relleno de acento sólido.
pub fn acc_ink() -> Color32 {
    if light() {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    } else {
        Color32::from_rgb(0x0B, 0x08, 0x20)
    }
}
/// Un color al `alfa` por ciento, PREMULTIPLICADO EN GAMMA.
///
/// ── POR QUE NO SE USA `from_rgba_unmultiplied`, QUE ES LO NATURAL ───────────
///
/// Porque no hace lo que parece. Ese constructor premultiplica en espacio
/// LINEAL y guarda el resultado en gamma:
///
///     guardado = gamma( lineal(canal) × alfa/255 )
///
/// Para el verde de la Esmeralda oscura —`0xD6`, alfa 31— eso da 81, donde la
/// cuenta ingenua daría 26. El tinte que el comentario llamaba «al 12 %» se
/// pintaba con un 38 % de fuerza, y nadie lo veía porque el número escrito era
/// el correcto: el que mentía era el constructor.
///
/// LO QUE COSTABA. El chip de alerta pinta el texto ENCIMA de su propio tinte
/// —`alerta_chip`, con el par que devuelve `color_nivel`— y con el tinte al 38 %
/// el fondo se acerca tanto a la letra que el contraste caía a 2.77 en el chip
/// CRÍTICO del tema oscuro, que es la cosa más importante que hay en pantalla.
/// Ninguna combinación de alfa lo arreglaba: al 6 % seguía en 4.47.
///
/// `Color32` es gamma con alfa premultiplicado —lo dice su propia documentación,
/// y su `lerp` opera en gamma—, así que multiplicar aquí en gamma es hablar en
/// el idioma del tipo. El chip pasa a valer lo que dice, y de paso queda más
/// discreto, que es hacia donde va esta interfaz.
/// El mismo tinte, pero partiendo de un `Color32` en vez de una terna.
///
/// La cascara necesita teñir colores que ya tiene resueltos —el gris de una capsula
/// de dato, el rojo de un estado— y `tinte` pide `(r, g, b)` porque sus dos usos de
/// dentro vienen de la paleta, que los guarda asi.
pub fn tinte_de(c: Color32, alfa: u8) -> Color32 {
    tinte((c.r(), c.g(), c.b()), alfa)
}

fn tinte(rgb: (u8, u8, u8), alfa: u8) -> Color32 {
    let k = |v: u8| ((v as u16 * alfa as u16) / 255) as u8;
    let (r, g, b) = rgb;
    Color32::from_rgba_premultiplied(k(r), k(g), k(b), alfa)
}

/// `--accent-bg` — el acento al 12 %: chip teñido, píldora activa.
///
/// CALCULADO DEL ACENTO y no escrito a mano como antes. Con cuatro paletas, una
/// tabla de tintes premultiplicados serían veinte números que hay que recalcular
/// a mano cada vez que se toca un color — y que se desincronizan en silencio,
/// dejando un chip verde en una interfaz violeta.
pub fn acc_bg() -> Color32 {
    tinte(acc_rgb(), 31)
}
/// `--accent-line` — el acento al 28 %.
#[allow(dead_code)]
pub fn acc_line() -> Color32 {
    tinte(acc_rgb(), 71)
}

// ── Semánticos ───────────────────────────────────────────────────────────────
// Contenidos, no de neón: el Cockpit se apoya en el contraste, no en el color.
//
// ── LOS TRES DEL TEMA CLARO SE OSCURECIERON, Y ESTA ES LA CUENTA ─────────────
//
// El guardián de contraste medía la escalera de texto y los cuatro acentos, pero
// NO los semánticos. En ese hueco vivían los peores números de toda la interfaz:
//
//     ámbar  #B57614   3.27 sobre `bg4`   (y 3.04 sobre su propio chip)
//     rojo   #D64545   3.79 sobre `bg4`
//     azul   #5162DC   4.41 sobre `bg4`
//
// Y no era un color de adorno pagando el precio de serlo. De los 49 usos de
// `amber` y los 46 de `red`, la inmensa mayoría son TEXTO: `.color(…)`,
// `colored_label`, y los pares `("!", amber())` que rotulan un estado. El listón
// es 4.5, no el 3.0 de una línea.
//
// El tema OSCURO no se tocó: pasaba entero, y con holgura —el ámbar oscuro da
// 10.26 sobre el lienzo—. Esto era un problema del tema claro y de nadie más.
//
// Los tres valores nuevos son el más cercano al original que llega a 4.5 contra
// LA PEOR superficie y contra su propio chip, moviendo SOLO la luminosidad: el
// tono y la saturación no se tocan, así que es el mismo ámbar de siempre, más
// hondo. Es el mismo criterio con el que ya se corrigió `faint()`.

/// `--user` — el operador. También la subida de red.
pub fn blue() -> Color32 {
    if light() {
        Color32::from_rgb(0x46, 0x4C, 0xBE)
    } else {
        Color32::from_rgb(0x93, 0xA7, 0xFF)
    }
}
/// `--warning`.
pub fn amber() -> Color32 {
    if light() {
        Color32::from_rgb(0x7C, 0x50, 0x0C)
    } else {
        Color32::from_rgb(0xE9, 0xBC, 0x72)
    }
}
/// `--warning-bg` — el ámbar al 12 %: chip de aviso.
///
/// CALCULADO DEL COLOR, como `acc_bg`. Antes eran dos constantes premultiplicadas
/// escritas a mano —`(25,17,3,36)` en claro— y el problema no es que estuvieran
/// mal: es que oscurecer `amber()` las habría dejado atrás, pintando texto ámbar
/// nuevo sobre un chip ámbar viejo. Es exactamente la desincronización silenciosa
/// que la nota de `acc_bg` describe, y aquí estaba esperando su turno.
pub fn amber_bg() -> Color32 {
    let c = amber();
    tinte((c.r(), c.g(), c.b()), 31)
}
/// `--danger`.
pub fn red() -> Color32 {
    if light() {
        Color32::from_rgb(0xA9, 0x24, 0x24)
    } else {
        Color32::from_rgb(0xF5, 0x8A, 0x8A)
    }
}
/// `--danger-bg` — el rojo al 12 %: chip crítico. Derivado, ver `amber_bg`.
pub fn red_bg() -> Color32 {
    let c = red();
    tinte((c.r(), c.g(), c.b()), 31)
}

// ── Tipografía ───────────────────────────────────────────────────────────────
// La escala, en puntos. No son números sueltos: cada tamaño tiene un papel, y
// usar el de al lado es lo que convierte un panel en una plantilla.
//
// ── LA ESCALA DE LA AUDITORÍA DEL 13-NOV-2026 ───────────────────────────────
//
// La que había venía del CSS del Cockpit y bajaba hasta 10: micro 10, barra
// 10,5, leyenda 11, nota 12, cuerpo 13. Cinco tamaños en tres puntos, y contado
// sobre el código de producción, de 302 tamaños de texto puestos a mano **280
// eran de 12 o menos y 227 estaban por debajo de 12** (hallazgo C1). Las cuatro
// aplicaciones con las que se comparó no tienen nada por debajo de 12.
//
//     antes                          ahora
//     FS_MICRO     10    ─┐
//     FS_BAR       10,5  ─┴──────►   FS_CAPTION   12   la leyenda
//     FS_CAPTION   11    ─┐
//     FS_FOOTNOTE  12    ─┴──────►   FS_FOOTNOTE  13   el secundario
//     FS_BODY      13    ────────►   FS_BODY      14   la interfaz
//     (no existía)                   FS_LECTURA   15   el cuerpo del hilo
//     FS_HEADING   15    ────────►   FS_HEADING   16
//     FS_TITLE     18    ────────►   FS_TITLE     20
//
// DOS PARES SE FUNDEN, Y ES LA MITAD DEL ARREGLO. Micro y barra por un lado,
// leyenda y nota por otro, se distinguían por medio punto y por uno: no eran
// cuatro papeles, eran dos con cuatro nombres, y la jerarquía que no daba el
// tamaño se pedía con mayúsculas y gris. Hoy la da el PESO —ver `Peso`—, que es
// para lo que se cargaron tres.
//
// Los nombres son los de la escala de Apple, de donde ya venían: allí `caption`
// es 12 y `footnote` es 13.

/// La leyenda: lo más pequeño que se pinta. Una hora, una unidad, un contador,
/// la tira de estado.
///
/// NADA POR DEBAJO. Antes de bajar de aquí, lo que hay que preguntarse es si ese
/// texto hace falta: uno que solo cabe a 10 es uno que sobra o una caja que se
/// ha quedado pequeña.
pub const FS_CAPTION: f32 = 12.0;
/// El secundario: descripciones, metadatos, el segundo renglón de una fila, y los
/// rótulos de sección y de panel (con peso).
pub const FS_FOOTNOTE: f32 = 13.0;
/// La interfaz: botones, etiquetas, campos, el nombre de cada ajuste.
pub const FS_BODY: f32 = 14.0;
/// El cuerpo del hilo: lo que Lucy contesta y lo que el operador escribe.
///
/// UN PUNTO POR ENCIMA DE LA INTERFAZ, porque es lo único de la aplicación que se
/// LEE en vez de mirarse: párrafos, no etiquetas. Las cuatro referencias hacen lo
/// mismo —Claude compone el hilo a 16 con la interfaz a 14—.
pub const FS_LECTURA: f32 = 15.0;
/// Un título dentro de una pantalla: el de una tarjeta, el de un estado vacío.
pub const FS_HEADING: f32 = 16.0;
/// El título de una pantalla.
pub const FS_TITLE: f32 = 20.0;

// ── El tramo de display ──────────────────────────────────────────────────────
//
// LA ESCALA NO LLEGABA HASTA ARRIBA, y por eso el código tenía un `22.0` en tres
// sitios y un `28.0` en el que más se mira de la aplicación. No era gente
// saltándose el sistema: era el sistema quedándose corto. Una cifra héroe no es
// «un título de vista un poco más grande»; es el elemento que ES la tarjeta, y
// no tenía nombre.
//
// Dos y no uno, porque hay dos tamaños de tarjeta: la del panel local, donde la
// cifra manda sobre todo lo demás, y la de un equipo remoto o el saludo, que
// comparten sitio con más cosas.

/// La cifra que ES la tarjeta: el número grande del KPI local.
pub const FS_HERO: f32 = 30.0;
/// La cifra o la frase que manda en una tarjeta compartida: los equipos
/// remotos.
pub const FS_DISPLAY: f32 = 22.0;
/// El saludo de la conversación vacía. El plan de la auditoría UI/UX lo pide a
/// 28 en peso 500: es lo primero que se lee al abrir Lucy, y a 22 competía con
/// las cifras del tablero en vez de mandar en su pantalla.
pub const FS_SALUDO: f32 = 28.0;

// ── Alturas de control ───────────────────────────────────────────────────────
//
// HABÍA ESCALA DE RADIOS Y ESCALA TIPOGRÁFICA, PERO NO DE ALTURAS, y por eso se
// midieron nueve alturas distintas de control en la aplicación. No era gente
// eligiendo mal: era que no había de dónde elegir, así que cada sitio dejaba que
// la altura la decidiera el tamaño de su texto.
//
// De ahí sale el `interact_size` de egui, que Lucy no fijaba: rige el suyo,
// `vec2(40.0, 18.0)`, y con `button_padding` a 6 vertical eso da un botón de
// unos 29-30 px de alto — mientras un `.small()` da 17-18 y un control pintado a
// mano da lo que su autor pusiera. Tres alturas en la misma fila.
//
// LOS NÚMEROS SON MÚLTIPLOS DE CUATRO, que es el ritmo del resto del sistema, y
// cubren los cuatro papeles que de verdad existen aquí.

/// Un control dentro de otra cosa: un chip, una etiqueta pulsable.
pub const H_XS: f32 = 20.0;
/// El control de una fila: un segmentado, un botón secundario.
pub const H_SM: f32 = 24.0;
/// Un botón normal, un campo de texto.
pub const H_MD: f32 = 28.0;
/// Una acción principal, una fila de lista pulsable.
pub const H_LG: f32 = 32.0;

/// Lo que mide de alto una línea de texto de tamaño `fs`.
///
/// EL FACTOR 1,45 NO SALE DE AQUÍ: lo declara ya el cálculo de las alturas de
/// tarjeta del Dashboard —«cada una es la suma de sus filas contando la altura
/// real de línea de la fuente (≈ tamaño × 1.45)»— y estaba escrito ahí y
/// aplicado a mano en cada suma. Con nombre, el día que se cambie la fuente hay
/// UN sitio donde ajustarlo en vez de una arqueología por el fichero.
///
/// Aproximado a propósito: la altura real depende de la fuente concreta y de sus
/// métricas, y para repartir aire sobra con esto. Donde hace falta el valor
/// exacto —¿cabe este texto en esta caja?— está el arnés de `layout::measure`,
/// que se lo pregunta a egui.
/// `const` para poder derivar constantes con ella —`FILA_AIRE` sale de aquí— en
/// vez de escribir el resultado a mano, que es como el factor se vuelve a
/// repartir por el fichero.
pub const fn linea(fs: f32) -> f32 {
    fs * 1.45
}

// LOS GLIFOS NO SON ESTA ESCALA, y por eso no están aquí. Un `●` de estado a 7,
// un `✦` de avatar a 40 o un `⚠` a 12 se miden contra la CAJA que ocupan y
// contra el texto que llevan al lado, no contra un papel tipográfico: son
// dibujos hechos con una fuente. Meterlos en la escala obligaría a inventar un
// nombre por cada tamaño de punto y no haría el código más claro.

// ── Movimiento ───────────────────────────────────────────────────────────────
// En segundos, que es lo que piden las funciones de animación de egui.

/// `--dur-fast` — 120 ms.
pub const DUR_FAST: f32 = 0.12;
/// `--dur-base` — 200 ms.
pub const DUR_BASE: f32 = 0.2;
/// `--dur-slow` — 320 ms.
pub const DUR_SLOW: f32 = 0.32;

// ── LO QUE NO ES UNA TRANSICIÓN ─────────────────────────────────────────────
//
// Los tres de arriba son la escala de TRANSICIONES: algo pasa de un estado a
// otro y hay que acompañarlo. Por eso acaba en 320 ms — más allá, una transición
// deja de leerse como respuesta y empieza a leerse como espera.
//
// Estos dos son otra cosa, y por eso estaban escritos a mano: no acompañan un
// cambio de estado, son el movimiento EN SÍ. Meterlos en la escala de arriba
// habría sido forzarlos a un papel que no hacen; dejarlos sin nombre era dejar
// dos números sueltos en mitad de una vista.

/// `--dur-cifra` — 650 ms: lo que tarda una cifra del Dashboard en llegar a su
/// valor nuevo.
///
/// Es LARGA A PROPÓSITO. El punto no es disimular el cambio sino que se vea que
/// hay uno: una cifra que salta de golpe se lee como texto estático que alguien
/// reemplazó, y entonces nadie se entera de que el número acaba de moverse.
pub const DUR_CIFRA: f32 = 0.65;

/// `--dur-pulso` — 500 ms de ida: medio ciclo del latido de «trabajando».
///
/// No tiene principio ni final, así que no es una duración de transición: es el
/// periodo de una respiración. Un segundo entero por ciclo, que es el ritmo al
/// que un latido se lee como vida y no como parpadeo.
pub const DUR_PULSO: f32 = 0.5;

/// `--ease-out`, la curva de entrada del CSS: rápida al principio y asentándose
/// al final. Un movimiento lineal se nota mecánico justo porque nada en el
/// mundo físico arranca y para de golpe.
///
/// VIVE AQUÍ, CON LAS DURACIONES, y no en `main.rs` como estaba: la curva y el
/// tiempo son la misma decisión partida en dos, y tenerlas en ficheros distintos
/// es cómo se acaba con seis sitios suavizados y cuatro sin suavizar sin que
/// nadie lo haya decidido.
///
/// SOLO PARA PROGRESOS de 0 a 1 —lo que devuelve `animate_bool_with_time`—.
/// NUNCA sobre lo que devuelve `animate_value_with_time`, que ya es el valor
/// interpolado y no una fracción: un medidor parado en 0.5 saldría pintado a
/// 0.875. Los cuatro sitios que animan valores están lineales por obligación, no
/// por olvido.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// ── Radios ───────────────────────────────────────────────────────────────────

/// `--r-xs` — lo pequeño de verdad: un control de veintidós de alto, un
/// rectángulo pintado dentro de una fila.
///
/// EL PELDAÑO QUE FALTABA. La escala empezaba en 8 y por debajo no había nada,
/// así que seis sitios escribían un `6.0` a mano. No es que el 6 estuviera mal
/// —a esa altura el 8 se pasa y se lee como cápsula fallida— es que no tenía
/// nombre, y un número sin nombre es un número que el siguiente copia mal. Ya
/// pasó: la nota de `concentrico` cuenta un segmentado que llevaba 6 donde
/// tocaba 5, y el 6 venía justo de copiar el de al lado.
pub const R_XS: f32 = 6.0;
/// `--r-sm` — controles, chips.
pub const R_SM: f32 = 8.0;
/// `--r-md` — botones, campos, elementos de navegación.
pub const R_MD: f32 = 10.0;
/// `--r-lg` — tarjetas y paneles.
pub const R_LG: f32 = 16.0;

/// La cápsula de un control: el radio que hace sus extremos semicírculos.
///
/// SE PIDE POR EL ALTO Y NO POR EL RADIO porque el radio no es el dato: el dato
/// es «esto es una cápsula», y de un alto solo sale un radio que lo cumpla. Un
/// número escrito a mano se queda atrás en cuanto alguien cambia la altura del
/// control, y lo que sale entonces no es ni cápsula ni rectángulo — es la forma
/// intermedia que se lee como «rectángulo con las esquinas limadas», que es
/// justo lo que hay que evitar.
///
/// La familia de píldoras de Lucy ya era cápsula de verdad —`tag_chip` con 9
/// sobre 18, `insignia` con 11 sobre 22, `meter` con `h / 2.0`, y varios sitios
/// más con un 999 que se pasa de largo a propósito— pero cada una a su manera.
/// Esto es esa misma cuenta, con nombre.
///
/// QUEDAN DOS `999` Y SE QUEDAN. Son dos `Frame` cuya altura la decide el texto
/// que llevan dentro, así que no hay alto que pasarle a esta función: el 999 es
/// ahí la forma correcta de decir «redondea todo lo que puedas», y egui lo recorta
/// a la mitad del lado corto. Los otros dos que había —los del chip de alerta—
/// sí tenían su altura a la vista, `ALERTA_H`, y ahora la usan.
pub fn capsule(alto: f32) -> Rounding {
    Rounding::same(alto / 2.0)
}

/// El radio de algo insertado dentro de otra cosa redondeada.
///
/// CONCÉNTRICO, que es una regla y no una preferencia: para que el aro de aire
/// entre las dos formas tenga el MISMO grosor en todo el contorno, el radio de
/// dentro tiene que ser el de fuera menos la inserción. Con cualquier otro
/// número el aro es más grueso en los lados rectos que en las esquinas, y eso se
/// ve aunque no se sepa nombrar.
///
/// El segmentado lo tenía mal por un píxel: 8 fuera, 3 de inserción, y 6 dentro
/// donde tocaba 5. Un píxel en un control de treinta.
#[allow(dead_code)]
pub fn concentrico(fuera: f32, insercion: f32) -> Rounding {
    Rounding::same((fuera - insercion).max(0.0))
}

/// Radio por defecto de los widgets de egui.
const ROUND: f32 = R_SM;

// ── La fuente ────────────────────────────────────────────────────────────────
//
// SEGOE UI EN TRES PESOS, CON INTER DE RESERVA.
//
// Hasta la auditoría del 13-nov-2026 la interfaz se pintaba con Segoe UI Regular y
// era la única: un solo peso. `.strong()` en egui cambia el COLOR, no el grosor,
// así que toda la jerarquía se hacía con tamaño, mayúsculas y gris (hallazgo C1).
// La fase 0 trajo Inter en tres pesos.
//
// ── Y EL 22-NOV-2026 VOLVIÓ SEGOE UI, ESTA VEZ CON SUS PESOS ─────────────────
//
// El dueño del producto vio el tema claro «en negro, muy oscuro» y la letra
// «extraña». Lo medido:
//
// - LA CAUSA PRINCIPAL NO ERA LA FUENTE, era el pintado: egui 0.29.1 sube el
//   atlas con `coverage^0,55`, que engorda los bordes del texto oscuro sobre
//   claro. Se arregla con un refuerzo por tema (`gamma_del_texto`).
// - CON EL PINTADO YA CORREGIDO, se compararon Inter, Segoe UI y Segoe UI
//   Variable en un banco con el mismo egui y los colores de los dos temas. A igual
//   cuerpo, Segoe UI lleva un 30 % menos de tinta que Inter (0,109 contra 0,154
//   de cobertura percibida en el párrafo de 15), x más baja y más abierta: la
//   «neutra pero limpia» que se pedía. Eligió Segoe UI.
// - Segoe UI Variable se descartó: egui solo lee el peso por defecto de un
//   fichero variable, así que las negritas habrían salido de otra familia.
//
// Segoe UI no se puede redistribuir: se LEE de `C:\Windows\Fonts`, donde está en
// todo Windows 10 y 11. Si falta —otro sistema, una instalación rara—, la
// interfaz sale en Inter, que sigue dentro del ejecutable, y la bitácora lo dice.
// Inter va además detrás de Segoe en cada peso: cubre los glifos que Segoe no
// trae.
//
// ── INTER, DENTRO DEL EJECUTABLE ─────────────────────────────────────────────
//
// Va con `include_bytes!` y no leída del disco porque no está en Windows: es la
// 4.1 publicada por sus autores (github.com/rsms/inter, licencia SIL OFL 1.1).
// La licencia está en el repositorio, en `assets/fonts/Inter-LICENSE.txt`, y
// DENTRO de cada fichero: su tabla `name` lleva el texto de la OFL —comprobado
// buscándolo en los bytes—, y eso es lo que viaja en el ejecutable. Lo que NO
// hace todavía es ir como fichero aparte en el instalador, que solo copia
// `LICENSE`: hay que añadirlo antes de publicar. Son 1,25 MB entre
// los tres ficheros —411, 417 y 420 KB—, no los «unos 900 KB» que se estimaron
// antes de descargarla.
//
// TRES FICHEROS Y NO UNO VARIABLE: egui carga cada fichero como una fuente de un
// solo peso —no lee el eje `wght`—, así que cada peso es una familia con nombre.

/// Los tres pesos de Segoe UI, con el nombre con el que se registran en egui.
///
/// Segoe no tiene Medium: el `Medio` es su Semibold (600) y el `Fuerte` su Bold
/// (700). A estos tamaños el Bold de Segoe no emborrona como el 700 de Inter.
const SEGOE: [(&str, &str); 3] = [
    ("segoe-400", r"C:\Windows\Fonts\segoeui.ttf"),
    ("segoe-600", r"C:\Windows\Fonts\seguisb.ttf"),
    ("segoe-700", r"C:\Windows\Fonts\segoeuib.ttf"),
];

/// Los tres pesos de Inter, con el nombre con el que se registran en egui.
const INTER: [(&str, &[u8]); 3] = [
    ("inter-400", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
    ("inter-500", include_bytes!("../assets/fonts/Inter-Medium.ttf")),
    ("inter-600", include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
];

/// El grosor de un texto. Tres, y no más: es lo que hay cargado.
///
/// - `Normal`: lo que se lee — cuerpo, descripciones, datos.
/// - `Medio`: lo que se pulsa o rotula — botones, rótulos, la opción activa.
/// - `Fuerte`: lo que titula — una pantalla, un panel, quién habla.
///
/// En Segoe UI son 400, 600 y 700; en Inter, cuando hace de reserva, 400, 500 y
/// 600. Ver `SEGOE` e `INTER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peso {
    Normal,
    Medio,
    Fuerte,
}

/// La familia de egui que pinta ese peso.
///
/// `Normal` es `FontFamily::Proportional`, la de siempre: así todo lo que no pide
/// peso —que es casi todo— sale en Inter sin tocar una línea. Los otros dos son
/// familias con nombre, y el nombre se guarda hecho: `FontFamily::Name` lleva un
/// `Arc<str>` y crearlo en cada llamada sería una reserva de memoria por cada
/// texto con peso, en cada fotograma.
pub fn familia(peso: Peso) -> egui::FontFamily {
    static NOMBRES: std::sync::OnceLock<[egui::FontFamily; 2]> = std::sync::OnceLock::new();
    let n = NOMBRES.get_or_init(|| {
        [
            egui::FontFamily::Name(FAMILIA_MEDIO.into()),
            egui::FontFamily::Name(FAMILIA_FUERTE.into()),
        ]
    });
    match peso {
        Peso::Normal => egui::FontFamily::Proportional,
        Peso::Medio => n[0].clone(),
        Peso::Fuerte => n[1].clone(),
    }
}

/// Un tamaño con su peso, listo para un `RichText::font` o un `painter.text`.
pub fn fuente(peso: Peso, tam: f32) -> egui::FontId {
    egui::FontId::new(tam, familia(peso))
}

const FAMILIA_MEDIO: &str = "lucy-medio";
const FAMILIA_FUERTE: &str = "lucy-fuerte";
/// La monoespaciada del hilo. Ver `estilo_del_hilo`.
const FAMILIA_MONO_HILO: &str = "lucy-mono-hilo";
/// El texto del hilo, con su interlineado. Ver `estilo_del_hilo`.
const FAMILIA_HILO: &str = "lucy-hilo";
/// La negrita y los títulos del hilo, con grosor de verdad. Ver `estilo_del_hilo`.
const FAMILIA_HILO_FUERTE: &str = "lucy-hilo-fuerte";

/// El estilo del hilo de la conversación, que es lo único que pinta Markdown: el
/// texto a `FS_LECTURA` y el código en su familia propia.
///
/// ── POR QUÉ EL CÓDIGO DEL HILO TIENE SU PROPIA FAMILIA ──────────────────────
///
/// Cuando un `código` no cabe al final de una fila, egui 0.29.1 lo pasa a la
/// siguiente con la altura de fila de SU fuente —15 px Cascadia a 13— y no con la
/// del texto —21 a 15 con su interlineado—. El texto que le sigue en esa fila se
/// centra en 21, y el código quedaba 3 px por encima (medido al pintar, y 2,7 en
/// la aplicación: «`tasklist` con los filtros», con `tasklist` abriendo línea).
///
/// La familia del hilo es Cascadia con el interlineado que hace su fila igual que
/// la del texto, así que da igual dónde caiga el corte. Solo aquí: el terminal, el
/// registro y la tarjeta de aprobación siguen con la monoespaciada de siempre, que
/// es densa a propósito. Lo que cambia con ello: un bloque de código dentro del
/// hilo sale con más aire entre líneas.
///
/// ── EL INTERLINEADO Y LA NEGRITA DEL HILO ───────────────────────────────────
///
/// El texto va en su propia familia con `INTERLINEA_HILO` (1,55), y la negrita y
/// los títulos del Markdown en otra, con el Semibold. Lo segundo necesita la copia
/// parcheada de `egui_commonmark_backend` (`vendor/…/LUCY.md`): en egui 0.29
/// `strong()` solo cambia el color, y la negrita no pesaba más que el texto.
pub fn estilo_del_hilo(estilo: &mut egui::Style) {
    estilo.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(FS_LECTURA, egui::FontFamily::Name(FAMILIA_HILO.into())),
    );
    estilo.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(FS_FOOTNOTE, egui::FontFamily::Name(FAMILIA_MONO_HILO.into())),
    );
    estilo.text_styles.insert(
        egui::TextStyle::Name("strong".into()),
        egui::FontId::new(FS_LECTURA, egui::FontFamily::Name(FAMILIA_HILO_FUERTE.into())),
    );
}

/// Lo que mide de alto una línea de texto de la interfaz, en cuerpos.
///
/// ── POR QUÉ HAY QUE DECIRLO, Y POR QUÉ NO ES EL DE LA FUENTE ────────────────
///
/// Inter trae 1,21: `hhea` dice ascendente 1984, descendente −494 y hueco 0 sobre
/// 2048 unidades, y `OS/2` dice lo mismo (leído de los tres ficheros). Es el
/// interlineado «natural» de una fuente pensada para que el interlineado se lo
/// ponga quien la usa — en CSS, `line-height`. Segoe UI traía 1,33, y con él se
/// afinó el ritmo vertical de toda la aplicación.
///
/// egui NO TIENE `line-height`. El alto de una fila de texto es
/// `ascendente − descendente + hueco` de la PRIMERA fuente de la familia
/// (`epaint` 0.29.1, `text/font.rs`: `row_height = fonts[0].row_height()`), y ni
/// `Style` ni `FontTweak` tienen dónde cambiarlo. Con Inter sin más, un párrafo
/// de dos líneas —la explicación de un ajuste, una respuesta en el hilo— sale un
/// 9 % más apretado que con Segoe, que es ir justo en contra de lo que se buscaba.
///
/// ASÍ QUE SE LE PONE EL HUECO A LA FUENTE AL CARGARLA: ver `con_interlinea`. Es
/// lo que en CSS hace `line-gap-override` dentro de un `@font-face`.
///
/// 1,4 Y NO 1,33 NI 1,5. Es la convención con la que se compone Inter en una
/// interfaz —14 de cuerpo sobre 20 de línea—; y queda por debajo del 1,45 con el
/// que `linea` reserva sitio en todas las tarjetas de altura fija, así que lo que
/// estaba presupuestado con `linea` sigue cabiendo por construcción.
pub const INTERLINEA: f32 = 1.4;

/// El interlineado del HILO: más aire que la interfaz, porque es lo único que se
/// lee de corrido. Es el que pedía el plan de la auditoría («cuerpo del hilo: 15,
/// interlínea 1,55»); se quedó en 1,4 hasta la verificación del 22-nov-2026. Lo
/// usan las familias del hilo (`estilo_del_hilo`), no los controles.
pub const INTERLINEA_HILO: f32 = 1.55;

/// Los bytes de una fuente con el hueco entre líneas puesto para que la fila
/// mida `interlinea` cuerpos, y cuánto hay que bajar la línea base para que el
/// texto quede centrado en esa fila — en la unidad que egui le aplica, que NO es
/// el cuerpo: ver abajo.
///
/// ── QUÉ TOCA, EXACTAMENTE ───────────────────────────────────────────────────
///
/// Dos números de dieciséis bits de la COPIA EN MEMORIA: `hhea.lineGap` y
/// `OS/2.sTypoLineGap`. El fichero que viaja en el ejecutable es el que
/// publicaron sus autores, byte a byte; lo comprueba
/// `los_ficheros_de_inter_son_los_publicados`.
///
/// Los dos y no uno porque quién manda depende de un bit: con `USE_TYPO_METRICS`
/// encendido en `OS/2.fsSelection` —Inter lo lleva— el lector de fuentes usa las
/// métricas tipográficas, y sin él las de `hhea`. Poniendo las dos, da igual.
///
/// ── Y POR QUÉ HAY QUE BAJAR LA LÍNEA BASE ───────────────────────────────────
///
/// El hueco se suma al alto de la fila, pero el texto se sigue pintando desde
/// arriba: todo el aire nuevo quedaría DEBAJO, y una etiqueta de una línea
/// saldría descentrada hacia arriba dentro de su botón. `baseline_offset_factor`
/// baja la fila entera la mitad del hueco, que es repartirlo arriba y abajo —lo
/// que CSS llama *half-leading*—.
///
/// ── Y EN QUÉ UNIDAD, QUE LA PRIMERA VERSIÓN TENÍA MAL ───────────────────────
///
/// egui NO multiplica el factor por el cuerpo. `epaint` 0.29.1 escala cada fuente
/// para que su CUERPO mida lo pedido, y para eso multiplica la escala de
/// `ab_glyph` —que va por alto de fuente— por `alto / upm` (`fonts.rs`,
/// `font_scaling`); y el desplazamiento sale de esa escala ya multiplicada
/// (`font.rs`: `baseline_offset = scale_in_points × factor`). O sea que el
/// factor se mide en ALTOS DE FUENTE —ascendente menos descendente—, no en
/// cuerpos. Con Inter eso es 1,21 cuerpos.
///
/// La primera versión devolvía `hueco / upm / 2`, en cuerpos, y la línea base
/// bajaba 1,21 veces lo pedido: el hueco quedaba repartido 60/40 en vez de a
/// medias, y a 20 de cuerpo el texto caía un píxel entero bajo. Lo encontró una
/// revisión leyendo `epaint`; la prueba que lo medía lo dejaba pasar por dos
/// centésimas de tolerancia (ver `el_texto_queda_centrado_en_su_fila`).
///
/// `None` SI EL FICHERO NO ES LO QUE SE ESPERA —no es un sfnt, le falta una
/// tabla, una tabla es más corta de lo que dice su formato—. Entonces la fuente
/// se carga TAL CUAL: un texto algo más apretado es mejor que una aplicación sin
/// letras, y un tema no puede impedir que la aplicación arranque.
fn con_interlinea(bytes: &[u8], interlinea: f32) -> Option<(Vec<u8>, f32)> {
    let u16_en = |d: &[u8], p: usize| Some(u16::from_be_bytes([*d.get(p)?, *d.get(p + 1)?]));
    let i16_en = |d: &[u8], p: usize| Some(i16::from_be_bytes([*d.get(p)?, *d.get(p + 1)?]));
    let u32_en = |d: &[u8], p: usize| {
        Some(u32::from_be_bytes([*d.get(p)?, *d.get(p + 1)?, *d.get(p + 2)?, *d.get(p + 3)?]))
    };

    // El directorio de tablas: doce bytes de cabecera y dieciséis por tabla
    // —etiqueta, suma, desplazamiento y longitud—.
    let n = u16_en(bytes, 4)? as usize;
    let tabla = |etiqueta: &[u8; 4], minimo: usize| -> Option<usize> {
        (0..n).find_map(|i| {
            let r = 12 + 16 * i;
            if bytes.get(r..r + 4)? != etiqueta {
                return None;
            }
            let (pos, largo) = (u32_en(bytes, r + 8)? as usize, u32_en(bytes, r + 12)? as usize);
            // Que la tabla quepa en el fichero y sea al menos tan larga como el
            // último campo que se le va a leer.
            (largo >= minimo && pos.checked_add(largo)? <= bytes.len()).then_some(pos)
        })
    };
    let head = tabla(b"head", 20)?;
    let hhea = tabla(b"hhea", 10)?;
    let os2 = tabla(b"OS/2", 74)?;

    let upm = u16_en(bytes, head + 18)? as f32;
    if upm <= 0.0 {
        return None;
    }
    // El hueco que le falta a cada tabla para llegar al interlineado pedido,
    // calculado con el ascendente y el descendente DE ESA tabla.
    let hueco = |asc: i16, desc: i16| -> i16 {
        (interlinea * upm - (asc as f32 - desc as f32)).round().clamp(0.0, i16::MAX as f32) as i16
    };
    let h_hhea = hueco(i16_en(bytes, hhea + 4)?, i16_en(bytes, hhea + 6)?);
    let h_os2 = hueco(i16_en(bytes, os2 + 68)?, i16_en(bytes, os2 + 70)?);

    let mut copia = bytes.to_vec();
    copia[hhea + 8..hhea + 10].copy_from_slice(&h_hhea.to_be_bytes());
    copia[os2 + 72..os2 + 74].copy_from_slice(&h_os2.to_be_bytes());

    // QUÉ TABLA MANDA. `ttf-parser` 0.25 solo hace caso del bit
    // `USE_TYPO_METRICS` si `OS/2` es de la versión 4 en adelante: en una más
    // vieja con el bit puesto se regiría por `hhea` aunque el bit diga otra
    // cosa. Por aquí solo pasa Inter —`OS/2` v4, y las dos tablas dan el mismo
    // hueco—, pero mirar el bit sin la versión sería calcular el reparto con la
    // tabla que no rige el día que entre otra fuente.
    let version_os2 = u16_en(bytes, os2)?;
    let usa_tipograficas = version_os2 >= 4 && u16_en(bytes, os2 + 62)? & 0x80 != 0;
    let (rige, alto) = if usa_tipograficas {
        (h_os2, i16_en(bytes, os2 + 68)? as f32 - i16_en(bytes, os2 + 70)? as f32)
    } else {
        (h_hhea, i16_en(bytes, hhea + 4)? as f32 - i16_en(bytes, hhea + 6)? as f32)
    };
    if alto <= 0.0 {
        return None;
    }
    // La mitad del hueco, en ALTOS DE FUENTE: es la unidad en la que egui aplica
    // el factor. Ver la nota de arriba.
    Some((copia, rige as f32 / alto / 2.0))
}

/// Dónde cae la línea base de una fuente, medida desde el CENTRO de su fila y en
/// cuerpos: la mitad de ascendente más descendente, menos medio hueco entre líneas.
/// `None` si el fichero no se entiende.
///
/// ── POR QUÉ IMPORTA: EL CÓDIGO EN LÍNEA ─────────────────────────────────────
///
/// En una fila que mezcla fuentes —un párrafo de Lucy con `tasklist` dentro—,
/// egui 0.29.1 centra en vertical cada trozo según SU fuente, no por la línea
/// base. Lo que decide si las líneas base coinciden es este número multiplicado
/// por el cuerpo de cada trozo. Segoe UI lo tiene alto —0,414: guarda mucho hueco
/// arriba para las tildes de las mayúsculas— y Cascadia bajo —0,347—, así que con
/// texto a 15 y código a 13 el código salía 2 px por encima (medido al pintar; en
/// la aplicación, con su fondo, 4,7). Con Inter eran 0,364 y el desfase, 0,95 px.
/// Ver `subida_para_el_codigo`.
///
/// Se lee con `ab_glyph`, que es lo que usa egui por debajo: las mismas tablas que
/// rigen al pintar.
pub(crate) fn base_desde_el_centro(bytes: &[u8]) -> Option<f32> {
    use ab_glyph::Font as _;
    let f = ab_glyph::FontRef::try_from_slice(bytes).ok()?;
    let upm = f.units_per_em()?;
    Some((f.ascent_unscaled() + f.descent_unscaled() - f.line_gap_unscaled()) / 2.0 / upm)
}

/// Cuánto hay que subir las letras de una fuente proporcional —en altos de
/// fuente, la unidad de `baseline_offset_factor`— para que su línea base, a
/// `FS_LECTURA`, caiga donde la del código en línea a `FS_FOOTNOTE`.
///
/// A `FS_LECTURA` Y SOLO A ÉL: es el cuerpo del único sitio que pinta Markdown,
/// el hilo (`estilo_del_hilo`), y en Lucy acoplada es el mismo hilo.
///
/// Positivo = subir. Cero si falta alguna de las dos medidas: mejor el desfase de
/// siempre que una corrección inventada.
///
/// DE PASO CENTRA EL TEXTO EN SU CAJA. Con Segoe, la x —que es lo que el ojo usa
/// para centrar— quedaba 0,15 cuerpos por debajo del centro de un botón; con la
/// subida queda a 0,03. El cuerpo de la x no se mueve: lo que cambia es dónde cae
/// dentro de la fila.
pub(crate) fn subida_para_el_codigo(proporcional: &[u8], mono: Option<&[u8]>) -> f32 {
    use ab_glyph::Font as _;
    let (Some(b_prop), Some(b_mono)) = (base_desde_el_centro(proporcional), mono.and_then(base_desde_el_centro))
    else {
        return 0.0;
    };
    let Ok(f) = ab_glyph::FontRef::try_from_slice(proporcional) else { return 0.0 };
    let Some(upm) = f.units_per_em() else { return 0.0 };
    let alto = (f.ascent_unscaled() - f.descent_unscaled()) / upm;
    if alto <= 0.0 {
        return 0.0;
    }
    // Donde tiene que caer, en cuerpos del texto: la del código a su cuerpo.
    let objetivo = b_mono * FS_FOOTNOTE / FS_LECTURA;
    (b_prop - objetivo) / alto
}

/// Carga las fuentes que el tema necesita.
///
/// ── QUÉ SE CARGA Y DE DÓNDE ─────────────────────────────────────────────────
///
///   • Segoe UI, de `C:\Windows\Fonts`, en tres pesos: la de la interfaz.
///   • Inter, de dentro del ejecutable, DETRÁS de Segoe en el mismo peso: pinta
///     la interfaz si Segoe falta, y si no, los glifos que Segoe no trae.
///   • Cascadia Mono —o Consolas— para lo que es salida de máquina. Se lee del
///     disco como siempre: es del sistema, y `--font-mono` ya la listaba.
///   • Segoe UI Symbol al final de todas, para los glifos geométricos.
///
/// Las del sistema se leen en vez de empaquetarse: sin binarios en el repo, sin
/// peso en el ejecutable y sin problema de licencia. Y si un fichero falta, la
/// fuente por defecto de egui sigue detrás en la lista — un tema no debe poder
/// dejar la aplicación sin letras.
fn carga_las_fuentes(ctx: &egui::Context) {
    use eframe::egui::{FontData, FontFamily};

    let mut fonts = egui::FontDefinitions::default();

    // Lo que va DETRÁS de Segoe e Inter en las tres familias proporcionales: lo
    // que egui trae de serie.
    let respaldo: Vec<String> =
        fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    // La monoespaciada se lee PRIMERO: sus medidas deciden cuánto se suben las
    // proporcionales (`subida_para_el_codigo`). Cascadia, o Consolas si no está.
    let mono: Option<(&str, Vec<u8>)> = [
        ("cascadia", r"C:\Windows\Fonts\CascadiaMono.ttf"),
        ("consolas", r"C:\Windows\Fonts\consola.ttf"),
    ]
    .into_iter()
    .find_map(|(nombre, ruta)| std::fs::read(ruta).ok().map(|b| (nombre, b)));
    let mono_bytes = mono.as_ref().map(|(_, b)| b.clone());

    // Con el interlineado de la interfaz puesto; si el fichero no se deja, tal
    // cual —un texto algo más apretado es mejor que una aplicación sin letras—.
    let con_aire = |nombre: &str, bytes: std::borrow::Cow<'static, [u8]>, interlinea: f32| -> FontData {
        let sube = subida_para_el_codigo(&bytes, mono_bytes.as_deref());
        match con_interlinea(&bytes, interlinea) {
            Some((copia, baja)) => FontData::from_owned(copia).tweak(egui::FontTweak {
                baseline_offset_factor: baja - sube,
                ..Default::default()
            }),
            None => {
                crate::bitacora(
                    "WARNING",
                    &format!(
                        "no se pudo poner el interlineado a {nombre}: se carga tal cual \
                         y el texto saldrá más apretado."
                    ),
                );
                match bytes {
                    std::borrow::Cow::Borrowed(b) => FontData::from_static(b),
                    std::borrow::Cow::Owned(v) => FontData::from_owned(v),
                }
            }
        }
    };

    // Las tres de la interfaz, y las dos del hilo —texto y negrita— con su
    // interlineado: `(peso en SEGOE/INTER, familia, interlineado, sufijo)`.
    let mut sin_segoe = Vec::new();
    for (i, familia, interlinea, sufijo) in [
        (0, FontFamily::Proportional, INTERLINEA, ""),
        (1, FontFamily::Name(FAMILIA_MEDIO.into()), INTERLINEA, ""),
        (2, FontFamily::Name(FAMILIA_FUERTE.into()), INTERLINEA, ""),
        (0, FontFamily::Name(FAMILIA_HILO.into()), INTERLINEA_HILO, "-hilo"),
        (1, FontFamily::Name(FAMILIA_HILO_FUERTE.into()), INTERLINEA_HILO, "-hilo"),
    ] {
        let ((segoe, ruta), (inter, bytes)) = (SEGOE[i], INTER[i]);
        let (segoe, inter) = (format!("{segoe}{sufijo}"), format!("{inter}{sufijo}"));
        let mut cadena = Vec::new();
        match std::fs::read(ruta) {
            Ok(b) => {
                fonts.font_data.insert(segoe.clone(), con_aire(&segoe, b.into(), interlinea));
                cadena.push(segoe);
            }
            Err(_) => {
                if !sin_segoe.contains(&ruta) {
                    sin_segoe.push(ruta);
                }
            }
        }
        fonts.font_data.insert(inter.clone(), con_aire(&inter, std::borrow::Cow::Borrowed(bytes), interlinea));
        cadena.push(inter);
        cadena.extend(respaldo.iter().cloned());
        // LAS TRES FAMILIAS SE REGISTRAN SIEMPRE, cargue lo que cargue: pedir una
        // familia con nombre que egui no conoce es un pánico en mitad del
        // pintado, no un texto feo.
        fonts.families.insert(familia, cadena);
    }
    if !sin_segoe.is_empty() {
        crate::bitacora(
            "WARNING",
            &format!(
                "no se pudo leer {}: esos pesos de la interfaz salen en Inter.",
                sin_segoe.join(", ")
            ),
        );
    }

    // Monoespaciada, la que se leyó arriba; y la del hilo, la misma con la fila
    // de su texto (`estilo_del_hilo`). Las dos familias se registran SIEMPRE:
    // pedir una familia con nombre que egui no conoce es un pánico al pintar.
    let mut cadena_hilo: Vec<String> =
        fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    if let Some((nombre, bytes)) = mono {
        let del_hilo = format!("{nombre}-hilo");
        let interlinea = FS_LECTURA * INTERLINEA_HILO / FS_FOOTNOTE;
        if let Some((copia, baja)) = con_interlinea(&bytes, interlinea) {
            fonts.font_data.insert(
                del_hilo.clone(),
                FontData::from_owned(copia)
                    .tweak(egui::FontTweak { baseline_offset_factor: baja, ..Default::default() }),
            );
            cadena_hilo.insert(0, del_hilo);
        }
        fonts.font_data.insert(nombre.into(), FontData::from_owned(bytes));
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, nombre.into());
    }
    fonts.families.insert(FontFamily::Name(FAMILIA_MONO_HILO.into()), cadena_hilo);

    // Símbolos AL FINAL de todas las familias: solo se consulta para los glifos
    // geométricos (`◱ ✦ ▸ ▤ ◈ ◉`) que ninguna de las otras trae, y que sin ella
    // salían como cuadros de tofu en cada entrada del rail.
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert("segoe_symbol".into(), FontData::from_owned(bytes));
        for cadena in fonts.families.values_mut() {
            cadena.push("segoe_symbol".into());
        }
    } else {
        crate::bitacora(
            "WARNING",
            "no se pudo leer C:\\Windows\\Fonts\\seguisym.ttf — \
             los iconos del rail se verán como cuadros vacíos.",
        );
    }

    ctx.set_fonts(fonts);
}

/// El refuerzo de bordes del texto para el tema que se ve: `None` es el de serie
/// de egui (0,55), y en el tema claro, `GAMMA_TEXTO_CLARO`.
///
/// ── POR QUÉ HACE FALTA ──────────────────────────────────────────────────────
///
/// egui 0.29.1 sube el atlas de letras con `cobertura^0,55`. Ese refuerzo engorda
/// los bordes de cada letra: sobre fondo oscuro compensa que el texto claro se vea
/// flaco, y sobre fondo claro ennegrece y emborrona el oscuro. Con la misma tinta
/// medida en los dos temas —0,154 y 0,162 de cobertura percibida en el párrafo de
/// 15—, el claro se veía más pesado: los trazos verticales salían con un borde
/// oscuro que el oscuro no tiene. Lo aplica la copia parcheada de `egui_glow`
/// (`vendor/egui_glow/LUCY.md`), que vuelve a subir el atlas cuando cambia.
pub fn gamma_del_texto() -> Option<f32> {
    light().then_some(GAMMA_TEXTO_CLARO)
}

/// El refuerzo del tema claro: la cobertura tal cual, sin engordar. Elegido entre
/// 0,55, 0,8, 1,0 y 1,25 pintados con el mismo egui: a 1,0 los trazos quedan
/// limpios, y 1,25 ya adelgaza el texto pequeño.
pub const GAMMA_TEXTO_CLARO: f32 = 1.0;

/// Cambia la paleta de acento Y VUELVE A APLICAR LOS VISUALES.
///
/// LO SEGUNDO ES LA MITAD QUE FALTABA, y el fallo se veía. Los colores que se
/// consultan al dibujar —todo lo que llama a `acc()` en un `painter`— siguen la
/// paleta al instante, pero hay CUATRO que se copian dentro de los `Visuals` de
/// egui y se quedan ahí hasta que alguien los vuelva a poner:
///
///   · `selection.bg_fill`  — el relleno de un `selectable_label`
///   · `selection.stroke`
///   · `widgets.active.bg_stroke` — el anillo de foco de los widgets de egui
///   · `hyperlink_color`
///
/// Con `set_paleta` a secas, cambiar de acento dejaba esos cuatro en el color
/// anterior. Se veía sin buscarlo: en la vista de Memoria, con la paleta puesta
/// en Violeta, la pestaña activa seguía saliendo VERDE — es un
/// `selectable_label`, y su relleno es `selection.bg_fill`.
///
/// Y PASABA TAMBIÉN AL ARRANCAR, que es lo que lo hacía permanente. La paleta
/// guardada se lee en `App::new`, que corre DESPUÉS de `apply`; así que quien no
/// usara la esmeralda abría Lucy con esos cuatro en esmeralda todos los días, y
/// solo se arreglaban de rebote si tocaba el modo claro/oscuro —lo único que
/// volvía a llamar a `apply_visuals`—.
///
/// Es la misma forma que `switch` para el modo, y por eso vive al lado: dos
/// funciones que hacen «cambia esto y vuelve a aplicar», para que no se pueda
/// hacer lo uno sin lo otro.
pub fn cambia_paleta(ctx: &egui::Context, i: usize) {
    set_paleta(i);
    apply_visuals(ctx);
}

/// Cambia el tema y lo vuelve a aplicar. Un solo sitio, para que no se pueda
/// hacer lo uno sin lo otro.
pub fn switch(ctx: &egui::Context, m: Mode) {
    set_mode(m);
    // SOLO los colores, no las fuentes. `apply` lee tres ficheros TTF del disco
    // y llama a `set_fonts`, que tira el atlas entero y obliga a volver a
    // teselar cada letra de la ventana. Hacerlo por cambiar de tema es un tirón
    // visible a cambio de nada: las fuentes son las mismas en claro y en oscuro.
    apply_visuals(ctx);
}

/// Aplica el tema completo al contexto: fuentes y colores. Al arrancar.
pub fn apply(ctx: &egui::Context) {
    carga_las_fuentes(ctx);
    apply_visuals(ctx);
}

/// Los colores, y nada más.
///
/// Al arrancar y CADA VEZ QUE CAMBIA EL MODO. Los que se consultan al dibujar se
/// resuelven solos, pero éstos no: se copian dentro de
/// los `Visuals` de egui y se quedan ahí hasta que alguien los vuelva a poner.
/// Sin la segunda llamada, pasar a claro dejaba los widgets propios de egui
/// —desplegables, barras de scroll, campos— en negro sobre blanco.
fn apply_visuals(ctx: &egui::Context) {
    // La base la elige el modo. No es cosmético: de ahí salen decenas de colores
    // que este fichero no toca uno a uno, y partir de la base oscura en tema
    // claro deja rincones negros donde nadie los ha puesto.
    let mut visuals = if light() { egui::Visuals::light() } else { egui::Visuals::dark() };

    visuals.override_text_color = Some(txt2());
    visuals.panel_fill = bg();
    visuals.window_fill = bg3();
    // `extreme_bg_color` es el fondo de los campos de texto Y el CARRIL de las
    // barras de progreso. Con el color del panel, la parte vacía de la barra
    // desaparecía: un 1 % de CPU se veía como un puntito verde suelto en vez de
    // como una barra casi vacía. `--surface-3` es lo que usa el CSS.
    visuals.extreme_bg_color = bg4();
    visuals.faint_bg_color = bg2();
    visuals.code_bg_color = bg3();
    visuals.hyperlink_color = acc();
    visuals.window_stroke = Stroke::new(1.0_f32, bdr2());
    visuals.window_rounding = Rounding::same(R_LG);
    // La ÚNICA sombra suave permitida: menús y popovers flotantes. Todo lo demás
    // plano — `--shadow-pop`. Sale de `sombra_flotante` para que los menús que
    // Lucy monta a mano sobre un `Area` —que no pasan por aquí— usen exactamente
    // la misma y no una copia con otros números.
    visuals.popup_shadow = sombra_flotante();

    // Los cinco estados de widget. egui los usa TODOS: dejarlos por defecto es
    // lo que hace que una app se vea "de egui" en vez de tuya.
    let w = &mut visuals.widgets;

    // Inactivo — la mayoría de lo que se ve en pantalla.
    w.inactive.bg_fill = bg3();
    w.inactive.weak_bg_fill = bg3();
    w.inactive.bg_stroke = Stroke::new(1.0_f32, bdr());
    w.inactive.fg_stroke = Stroke::new(1.0_f32, txt3());
    w.inactive.rounding = Rounding::same(ROUND);

    // Con el cursor encima — sube un escalón de fondo, el borde se aclara.
    w.hovered.bg_fill = bg4();
    w.hovered.weak_bg_fill = bg4();
    w.hovered.bg_stroke = Stroke::new(1.0_f32, bdr2());
    w.hovered.fg_stroke = Stroke::new(1.0_f32, txt());
    w.hovered.rounding = Rounding::same(ROUND);

    // Pulsado / activo — aquí entra el acento, y solo aquí.
    w.active.bg_fill = bg4();
    w.active.weak_bg_fill = bg4();
    w.active.bg_stroke = Stroke::new(1.0_f32, acc());
    w.active.fg_stroke = Stroke::new(1.0_f32, txt());
    w.active.rounding = Rounding::same(ROUND);

    // No interactivo — texto plano, etiquetas.
    w.noninteractive.bg_fill = bg();
    w.noninteractive.weak_bg_fill = bg();
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, bdr());
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, txt2());
    w.noninteractive.rounding = Rounding::same(ROUND);

    // Abierto (desplegables desplegados).
    w.open.bg_fill = bg3();
    w.open.weak_bg_fill = bg3();
    w.open.bg_stroke = Stroke::new(1.0_f32, bdr2());
    w.open.fg_stroke = Stroke::new(1.0_f32, txt());
    w.open.rounding = Rounding::same(ROUND);

    visuals.selection.bg_fill = acc().linear_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, acc());

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();

    // La escala tipográfica de Lucy, no la de egui. Los valores por defecto
    // (12.5 / 18 / 9) no son ninguno de los tamaños del sistema.
    //
    // CON PESO, que antes no había de dónde sacarlo. Un título va en `Fuerte` y lo
    // que se pulsa en `Medio`: es la jerarquía que hasta ahora se pedía con
    // versalitas y con un gris más claro. Por el estilo `Button` pasan los botones,
    // las opciones de un desplegable y las casillas — o sea, todo lo que egui
    // pinta como «algo que se puede accionar»—.
    //
    // LA MONOESPACIADA SUBE CON EL SECUNDARIO, de 12 a 13: es el tamaño de un
    // comando dentro de una frase y el de `.monospace()` sin más. Las dos
    // pantallas que viven de la densidad —el terminal y el registro— piden el
    // suyo a mano y no pasan por aquí.
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Heading, fuente(Peso::Fuerte, FS_TITLE)),
        (TextStyle::Body, FontId::new(FS_BODY, FontFamily::Proportional)),
        (TextStyle::Button, fuente(Peso::Medio, FS_BODY)),
        (TextStyle::Small, FontId::new(FS_CAPTION, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(FS_FOOTNOTE, FontFamily::Monospace)),
    ]
    .into();

    // ESTO NO FUNDE NINGÚN HOVER, y el comentario que había aquí decía que sí.
    //
    // Decía que «las transiciones que egui hace por su cuenta —el fundido de un
    // control al pasar el cursor— pasan a durar lo que dura una transición de
    // hover en el CSS». Ese fundido NO EXISTE: `Widgets::style` (egui 0.29.1,
    // style.rs) elige `hovered`, `active` o `inactive` con un `if` seco y
    // devuelve una referencia, sin interpolar nada. Comprobado leyendo la
    // función, no supuesto.
    //
    // Lo que sí gobierna este valor es `Context::animate_bool` y compañía —los
    // desplegables que se abren, y las animaciones que Lucy pide a mano—, así
    // que la línea se queda y el número es bueno. Lo que se va es la promesa.
    //
    // Consecuencia que conviene tener escrita: los controles que Lucy pinta ella
    // misma cambian de color en UN fotograma, y ninguna constante de duración va
    // a arreglar eso. Hace falta interpolar en el sitio, como ya hace el
    // segmentado con la posición de su píldora.
    style.animation_time = DUR_FAST;

    // Espaciado. Los valores por defecto de egui son más apretados que el CSS
    // de Lucy, que respira bastante más.
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    // EL SUELO DE UN CONTROL, que no lo ponía nadie.
    //
    // Sin esto rige el de egui —`vec2(40.0, 18.0)`— y la altura de cada botón la
    // decide el tamaño de su propio texto más el relleno. En la práctica eso son
    // tres alturas conviviendo: un botón normal ronda los 29-30, uno `.small()`
    // se queda en 17-18, y los pintados a mano miden lo que pusiera cada uno.
    //
    // Se fija SOLO EL ALTO. El ancho mínimo de 40 px de egui está bien y tocarlo
    // ensancharía todos los botones cortos —«Sí», «OK», los de un glifo— sin que
    // nadie lo haya pedido.
    //
    // Y es un MÍNIMO, no una altura: un botón con texto más alto sigue creciendo.
    // Lo que hace es que los pequeños dejen de quedarse por debajo del ritmo.
    style.spacing.interact_size.y = H_SM;
    style.spacing.menu_margin = egui::Margin::same(6.0);
    style.spacing.indent = 16.0;
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_style(style);
}

/// El rótulo de una sección o de una tarjeta: «Disco del sistema», «Equipos».
///
/// ── DEJÓ LAS VERSALITAS, Y POR QUÉ ──────────────────────────────────────────
///
/// Se llamaba `instrument_label` y era el detalle que más separaba una «tarjeta de
/// plantilla» de un «instrumento»: mayúsculas, espaciado entre letras y gris
/// apagado, a 11 puntos. La auditoría del 13-nov-2026 lo midió al revés (hallazgo
/// C2): dieciséis sitios de llamada más los títulos de los once paneles, y es la
/// firma de un panel de operaciones de hace cinco años. Las mayúsculas además se
/// leen peor —todas las palabras tienen la misma silueta— justo en el texto que
/// dice qué es cada número.
///
/// Lo que hacían las versalitas —separar el rótulo de su dato— lo hace ahora el
/// PESO: 500 sobre el 400 del texto, que es para lo que se cargó la fuente con
/// tres. Se queda el color apagado que le pasen y el tamaño de secundario.
///
/// SIGUE DEVOLVIENDO UN `LayoutJob` aunque ya no haga falta para el espaciado:
/// lo consumen veintitantos sitios como `Label::new(theme::rotulo(..))` y
/// cambiarles el tipo era tocarlos todos para pintar lo mismo.
pub fn rotulo(text: &str, color: Color32) -> egui::text::LayoutJob {
    // TRADUCE AQUÍ, como `fila` y `panel`. Por esta función pasan TODOS los
    // rótulos de sección de la aplicación —«Disco sistema», «Servicios
    // detenidos», «Top procesos», «Conversación», «Equipos»— y estaban saliendo
    // en español en cualquier idioma. Envolverlos uno a uno eran veintitantos
    // sitios; aquí es una línea, y los que se añadan mañana entran solos.
    //
    // `theme` pasa a depender de `i18n`, que es una capa por encima de lo que
    // este módulo hacía. Se acepta a sabiendas: los dos son la interfaz del
    // mismo binario, y la alternativa —repetir el envoltorio en cada sitio— es
    // justo la que ya fallo una vez.
    let mut job = egui::text::LayoutJob::default();
    job.append(
        crate::i18n::tr(text),
        0.0,
        egui::TextFormat {
            // PROPORCIONAL, que ya lo era: en esta aplicación la monoespaciada
            // significa «esto es una salida de máquina, carácter a carácter», y
            // un rótulo de sección no lo es.
            font_id: fuente(Peso::Medio, FS_FOOTNOTE),
            color,
            ..Default::default()
        },
    );
    job
}

/// El contorno de un rectángulo de esquinas CONTINUAS.
///
/// ── QUÉ ES ESTO Y POR QUÉ NO LO DA egui ─────────────────────────────────────
///
/// `Rounding` en egui son cuatro radios, y el teselador los dibuja con
/// `add_circle_quadrant`: la esquina es un arco de circunferencia. Comprobado en
/// el código de epaint 0.29.1, y buscando `continuous`, `squircle` o
/// `superellipse` en todo el crate no hay una sola coincidencia. No es que esté
/// mal puesto: es que no existe la opción.
///
/// Un arco de circunferencia entra en la recta con un salto de curvatura — pasa
/// de cero a 1/r de golpe. El ojo lo registra aunque no sepa nombrarlo, y es
/// exactamente la diferencia entre un rectángulo redondeado y una esquina de
/// macOS: desde Big Sur, Apple usa una superelipse, donde la curvatura sube
/// progresivamente y la esquina «entra» en el lado en vez de pegarse a él.
///
/// ── LA CUENTA ────────────────────────────────────────────────────────────────
///
/// La superelipse es |x/a|^n + |y/b|^n = 1. Con n = 2 sale una elipse —el arco de
/// siempre—; según sube n, la forma se acerca al rectángulo y la transición se
/// reparte por más tramo del lado. Cinco es el valor que se usa habitualmente
/// para aproximar la esquina de Apple.
///
/// Se muestrea SOLO LA ESQUINA y no la figura entera: los lados son rectas y
/// gastar puntos en ellas es teselar de más para dibujar lo mismo.
///
/// ── DÓNDE USARLA Y DÓNDE NO ─────────────────────────────────────────────────
///
/// En las cuatro superficies GRANDES: una tarjeta, un panel, la burbuja del
/// operador y el compositor. En un chip de veinte píxeles la diferencia entre
/// una superelipse y un arco es menos de un píxel, así que se paga un polígono
/// de sesenta y cuatro vértices para dibujar lo mismo — ahí `Rounding` está bien.
///
/// El radio se acota a la mitad del lado corto: por encima de eso la figura deja
/// de tener lados rectos y las dos esquinas de un mismo lado se pisan.
pub fn superelipse(rect: egui::Rect, radio: f32) -> Vec<egui::Pos2> {
    /// Cuántos puntos por esquina. Dieciséis es donde deja de verse el polígono
    /// en una esquina de veinte píxeles; más es teselar para nadie.
    const POR_ESQUINA: usize = 16;
    /// El exponente. 2 sería una elipse —el arco de toda la vida—; 5 es la
    /// aproximación habitual de la esquina continua de Apple.
    const N: f32 = 5.0;

    let r = radio.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    if r <= 0.0 {
        let (a, b) = (rect.min, rect.max);
        return vec![a, egui::pos2(b.x, a.y), b, egui::pos2(a.x, b.y)];
    }

    // Un cuadrante en coordenadas locales, del lado hacia el vértice.
    let cuadrante: Vec<(f32, f32)> = (0..=POR_ESQUINA)
        .map(|i| {
            let t = i as f32 / POR_ESQUINA as f32 * std::f32::consts::FRAC_PI_2;
            // Forma paramétrica: x = cos(t)^(2/n), y = sin(t)^(2/n). Da un
            // reparto de puntos mucho más regular que despejar y de x, que los
            // amontona en los extremos justo donde no hacen falta.
            let e = 2.0 / N;
            (t.cos().abs().powf(e) * r, t.sin().abs().powf(e) * r)
        })
        .collect();

    let (x0, y0, x1, y1) = (rect.min.x, rect.min.y, rect.max.x, rect.max.y);
    let mut p = Vec::with_capacity(POR_ESQUINA * 4 + 4);

    // EL SENTIDO DE GIRO TIENE QUE SER EL MISMO EN LAS CUATRO ESQUINAS Y EN EL
    // RECORRIDO, y aquí no lo era: las esquinas se visitaban en horario y cada
    // una se trazaba en antihorario. El resultado es un LAZO en cada esquina —el
    // contorno se cruza consigo mismo— y lo que se veía eran muescas diagonales
    // y picos triangulares saliendo de las tarjetas del Dashboard.
    //
    // `convex_polygon` no reordena nada ni avisa: da por hecho que los puntos
    // vienen en orden. Un polígono cruzado no es un error para él, es una figura
    // rara que tesela sin quejarse.
    //
    // Horario en coordenadas de pantalla —con la Y hacia abajo— es: por el borde
    // de arriba hacia la derecha, bajar por el derecho, por el de abajo hacia la
    // izquierda, y subir por el izquierdo. Cada esquina se recorre en ese mismo
    // sentido, y por eso dos van al derecho y dos al revés: `cuadrante` va de
    // (r,0) a (0,r), y según en qué esquina se aplique eso avanza con el giro o
    // en contra.
    //
    // Se entra por el borde de arriba, justo antes de la esquina derecha.
    for (dx, dy) in cuadrante.iter().rev() {
        p.push(egui::pos2(x1 - r + dx, y0 + r - dy));
    }
    for (dx, dy) in &cuadrante {
        p.push(egui::pos2(x1 - r + dx, y1 - r + dy));
    }
    for (dx, dy) in cuadrante.iter().rev() {
        p.push(egui::pos2(x0 + r - dx, y1 - r + dy));
    }
    for (dx, dy) in &cuadrante {
        p.push(egui::pos2(x0 + r - dx, y0 + r - dy));
    }
    p
}

/// El área con signo de un polígono. Positiva si va en horario con la Y hacia
/// abajo, que es como se dibuja en pantalla.
///
/// SIRVE PARA DETECTAR UN CONTORNO CRUZADO, que es lo que ninguno de los otros
/// tests veía: un lazo cancela área contra sí mismo, así que un polígono que se
/// cruza mide mucho menos de lo que ocupa su silueta. Comprobar que el área es
/// la que debería ser es comprobar que no hay lazo.
#[cfg(test)]
fn area_con_signo(p: &[egui::Pos2]) -> f32 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        s += a.x * b.y - b.x * a.y;
    }
    s / 2.0
}

/// La sombra de lo que FLOTA, en una sola función.
///
/// ESTABA ESCRITA TRES VECES CON DOS VALORES. La de `popup_shadow` —que es la
/// que reciben los desplegables que construye egui— va a 0/12/32/115; los dos
/// menús de equipo que Lucy monta a mano sobre un `Area` llevaban su propia
/// copia a 0/6/18/90, la mitad de profundidad; y otros dos menús del mismo tipo
/// no llevaban ninguna. Cuatro menús que hacen lo mismo, flotando a tres alturas
/// distintas sobre la misma pantalla.
///
/// La profundidad es lo que dice QUÉ ESTÁ ENCIMA DE QUÉ. Con tres valores, esa
/// información deja de ser información: pasa a ser una decoración que varía.
///
/// Sigue siendo la ÚNICA sombra permitida —el resto de la profundidad del
/// Cockpit sale de superficies planas apiladas más bordes finos— y por eso vive
/// aquí y no en cada sitio que la quiera.
pub fn sombra_flotante() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: egui::vec2(0.0, 12.0),
        blur: 32.0,
        spread: 0.0,
        color: Color32::from_black_alpha(115),
    }
}

/// La sombra que lleva una tarjeta con el cristal encendido. `None` sin él.
///
/// ── ESTO CONTRADICE UNA DECISIÓN ESCRITA, Y A PROPÓSITO ─────────────────────
///
/// Tres párrafos más arriba está escrito que la flotante «sigue siendo la ÚNICA
/// sombra permitida — el resto de la profundidad del Cockpit sale de superficies
/// planas apiladas más bordes finos». Esa decisión SIGUE EN PIE: con la vista previa
/// apagada no hay ninguna sombra nueva, y ése es el aspecto de serie.
///
/// Lo que la vista previa enseña es la otra respuesta a la misma pregunta: una
/// tarjeta que FLOTA sobre el lienzo en vez de apoyarse en un borde. Y es mucho más
/// corta que la flotante —la mitad de desenfoque y un tercio de desplazamiento—
/// porque no está diciendo «esto está por encima de la pantalla» como un menú: está
/// diciendo «esto es una lámina sobre el fondo», que es un escalón, no un salto.
///
/// ANCHA Y FLOJA, Y NO ESTRECHA Y FUERTE. Nació en 10 de desenfoque sobre un lienzo
/// plano, donde una sombra corta era lo único que se veía. Desde que el lienzo cae
/// hacia el abismo, una sombra corta se confunde con el propio degradado; lo que
/// separa es que se extienda MÁS que el gradiente local, y eso es desenfoque, no
/// opacidad. Es también lo que pedía el encargo: «sombras paralelas difusas y
/// amplias».
pub fn sombra_tarjeta() -> Option<egui::epaint::Shadow> {
    cristal().then(|| egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if light() { 24 } else { 72 }),
    })
}

/// El filo de luz del borde SUPERIOR de una tarjeta. `None` sin cristal.
///
/// ── ES LO QUE HACE QUE UNA LÁMINA PAREZCA UNA LÁMINA ────────────────────────
///
/// Un borde entero del mismo color es un contorno: dice dónde acaba la tarjeta. Un
/// filo claro ARRIBA y el borde normal en el resto es otra cosa: dice que hay un
/// canto, y que la luz viene de arriba. Es el truco más barato de todo el
/// vocabulario del cristal y el que más trabaja — las maquetas lo llevan en todas
/// las superficies.
///
/// En claro apenas se tiñe: sobre una superficie casi blanca, un filo blanco no se
/// ve, así que lo que marca el canto es la sombra de abajo.
pub fn filo_superior() -> Option<Color32> {
    cristal().then(|| {
        if light() {
            Color32::from_white_alpha(140)
        } else {
            // 45 Y NO 26, que es lo que pedía el encargo: el borde general va al
            // 12 % y el filo al 18 %, o sea que el canto de arriba se lee como
            // canto y no como «el borde, un poco». No toca ninguna demostración:
            // es una raya de 1 px, no una superficie con texto encima.
            Color32::from_white_alpha(45)
        }
    })
}

/// Pinta el filo en el borde de arriba de `rect`. No hace nada sin cristal.
///
/// ── SE APAGA POR LAS PUNTAS, Y ANTES SE CORTABA EN SECO ─────────────────────
///
/// El filo era un segmento recto de punta a punta, metido el radio por cada lado, y
/// a ojo no parecía un canto: parecía una COSTURA, una raya clara flotando encima de
/// la tarjeta y sin relación con su contorno. El contorno va al 12 % de blanco y el
/// filo al 10 %, o sea que el problema nunca fue el brillo — fue que empezaba y
/// acababa de golpe, y un filo de luz no hace eso.
///
/// Apagándolo hacia las puntas desaparece el principio y el final, que es lo que se
/// veía. La luz entra por el medio del canto, que es por donde entra en cualquier
/// lámina que se haya mirado nunca.
pub fn pinta_filo(painter: &egui::Painter, rect: egui::Rect) {
    let Some(c) = filo_superior() else { return };
    let apagado = Color32::from_rgba_premultiplied(0, 0, 0, 0);
    let y = rect.top() + 0.5;
    let (i, d) = (rect.left() + 2.0, rect.right() - 2.0);
    if d - i < 8.0 {
        return;
    }
    // El cuarto por cada lado es lo que tarda en encenderse; la mitad de en medio va
    // entera. Con menos, el apagado no se ve y vuelve la costura.
    let cuarto = (d - i) / 4.0;
    let mut malla = egui::Mesh::default();
    for (x, col) in [(i, apagado), (i + cuarto, c), (d - cuarto, c), (d, apagado)] {
        malla.colored_vertex(egui::pos2(x, y), col);
        malla.colored_vertex(egui::pos2(x, y + 1.0), col);
    }
    for k in 0..3_u32 {
        let v = k * 2;
        malla.add_triangle(v, v + 1, v + 3);
        malla.add_triangle(v, v + 3, v + 2);
    }
    painter.add(egui::Shape::mesh(malla));
}

/// El velo que se pone encima de una superficie mientras se la tiene pulsada.
///
/// UN SOLO NÚMERO PARA TODA LA APLICACIÓN, porque «pulsado» es un estado del
/// sistema visual y no de cada control: con un valor por sitio, dos botones
/// contiguos se hunden distinto y el que se hunde menos parece que no responde.
///
/// OSCURECE EN CLARO Y ACLARA EN OSCURO. Un velo negro sobre una superficie ya
/// oscura no se ve —#131A22 con un diez por ciento de negro sigue siendo casi
/// #131A22— así que en el tema de casa el hundido no existiría. Lo que dice
/// «esto se está pulsando» no es el color, es que la superficie CAMBIE; hacia
/// dónde cambia depende de dónde parta.
pub fn hundido() -> Color32 {
    if light() { Color32::from_black_alpha(20) } else { Color32::from_white_alpha(16) }
}

/// Color del texto según el nivel de importancia de una memoria (1-3), igual
/// que el navegador de memoria de la app.
pub fn importance_color(importance: i64) -> Color32 {
    match importance {
        i if i >= 3 => amber(),
        2 => acc(),
        _ => faint(),
    }
}

// AQUÍ ESTABAN `meter_color` Y `disk_color`, y se han ido.
//
// Repartían color por umbral —uno saltaba a rojo en 90 sin ámbar, el otro avisaba
// en ámbar desde 80— mientras la tira de alertas usaba 86 y la tarjeta del mismo
// volumen otro más. Tres cortes para el mismo número en la misma pantalla, y el
// mismo disco al 85 % salía verde, ámbar y sin avisar a la vez.
//
// Los sustituyó `main::color_nivel`, que solo PINTA lo que ya decidió
// `lucy_core::thresholds`. El compilador las daba por muertas hace tiempo y sus
// tests las mantenían vivas lo justo para que nadie lo notara. Se borran en vez
// de dejarlas con un `#[allow(dead_code)]`: mientras existan, son dos funciones
// con nombre razonable esperando a que alguien las llame y reponga el bug.

/// Color de un acierto de búsqueda semántica, por su parecido (0-1).
///
/// Escala PROPIA y no la de uso: en aquella más es peor, y aquí más es mejor —
/// usarla pintaba de rojo justo los resultados buenos. Los cortes son los de
/// `vectors::search`: por debajo de 0.25 ni se devuelve.
pub fn match_color(score: f32) -> Color32 {
    if score >= 0.6 {
        acc()
    } else if score >= 0.4 {
        txt2()
    } else {
        faint()
    }
}

/// Color de la barra de UN núcleo, que depende también de la carga del equipo.
///
/// UN núcleo al 100 % es normal: cualquier tarea de un solo hilo lo hace, y en
/// una máquina de 32 núcleos es el 3 % del equipo. El CSS pintaba peligro desde
/// el 85 % —el mismo rojo que un disco al 93 %— y una máquina sana enseñaba un
/// color de emergencia por trabajo rutinario. Ámbar desde 95, y rojo solo si el
/// EQUIPO también está cargado, que es el estado que de verdad significa
/// contención.
pub fn core_color(core_pct: f32, host_cpu: f32) -> Color32 {
    if core_pct >= 95.0 && host_cpu >= 78.0 {
        red()
    } else if core_pct >= 95.0 {
        amber()
    } else {
        acc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los tres temas que se pintan, por el modo que los fija.
    ///
    /// SIN `Auto`: no es un tema, se resuelve a uno de estos segun lo que diga
    /// Windows, y una prueba que dependa del registro del equipo donde corre no
    /// prueba el tema, prueba el equipo.
    ///
    /// CON NOMBRE Y NO ESCRITO EN CADA BUCLE, que es como estaba: quince bucles
    /// decian `[Mode::Dark, Mode::Light]` a mano, y el dia que nacio el tercer tema
    /// los quince habrian seguido en verde demostrando dos.
    const TEMAS: [Mode; 3] = [Mode::Dark, Mode::Blue, Mode::Light];

    /// La tabla derivada de los tres temas, para mirarla.
    ///
    /// Se llamaba `la_tabla_de_familias` y recorría las cinco paletas por los dos
    /// modos, de cuando cada paleta traía su familia. De esa tabla —la última vez
    /// que se imprimió, el 14-nov-2026— salen los valores que clava
    /// `el_azul_es_el_grafito_de_antes_valor_por_valor`.
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored la_tabla_de_temas --nocapture"]
    fn la_tabla_de_temas() {
        let _t = serie();
        for m in TEMAS {
            set_mode(m);
            let d = derivadas();
            let h = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
            println!(
                "{:<6} sup {} {} {} {}   tin {} {} {} {}   abismo {}",
                resuelto().nombre(),
                h(d.superficies[0]),
                h(d.superficies[1]),
                h(d.superficies[2]),
                h(d.superficies[3]),
                h(d.tintas[0]),
                h(d.tintas[1]),
                h(d.tintas[2]),
                h(d.tintas[3]),
                h(d.abismo)
            );
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_azul_es_el_grafito_de_antes_valor_por_valor() {
        // ── LA PROMESA DEL TEMA AZUL, ESCRITA COMO ASERCIÓN ─────────────────
        //
        // El encargo fue «deja el azul», no «pon un azul». Lo que se veía en
        // pantalla con la paleta Grafito puesta eran estos dieciséis colores, y
        // están copiados de la tabla que imprimía el código ANTES de que el fondo
        // pasara del acento al tema — no de la de después, que sería comparar una
        // cosa consigo misma.
        //
        // Si alguien toca `FAMILIA_AZUL` o un objetivo de luminancia, esto salta, y
        // hay que decidir a sabiendas que el tema que el dueño del producto pidió
        // conservar deja de ser el que conservó.
        let _t = serie();
        let h = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
        let ocho = || {
            [bg(), bg2(), bg3(), bg4(), txt(), txt2(), txt3(), faint()].map(h)
        };
        set_mode(Mode::Blue);
        assert_eq!(
            ocho(),
            ["#16171A", "#1C1F22", "#23262A", "#2C3035", "#EBECEC", "#C8CDD6", "#A9A9B0", "#96999A"],
            "el Azul ya no es el Grafito oscuro de antes"
        );
        set_mode(Mode::Light);
        assert_eq!(
            ocho(),
            ["#F1F1F4", "#FFFFFF", "#FFFFFF", "#E4E4E7", "#161616", "#303232", "#57595A", "#626263"],
            "el Claro ya no es el Grafito claro de antes"
        );
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_gris_no_lleva_tono() {
        // Lo que lo distingue del Azul, y lo único: si una superficie o una tinta
        // del Gris tuviera un canal distinto de los otros dos, serían dos temas
        // azulados con nombres distintos.
        //
        // EL ABISMO TAMBIÉN, que es el extremo del degradado y sale de otra llamada
        // a la misma derivación: un lienzo gris cayendo hacia un fondo teñido se
        // vería como una mancha de color en la esquina de abajo.
        let _t = serie();
        set_mode(Mode::Dark);
        set_cristal(true);
        for (nombre, c) in [
            ("bg", bg()),
            ("bg2", bg2()),
            ("bg3", bg3()),
            ("bg4", bg4()),
            ("txt", txt()),
            ("txt2", txt2()),
            ("txt3", txt3()),
            ("faint", faint()),
            ("abismo", lienzo_abajo()),
        ] {
            assert!(
                c.r() == c.g() && c.g() == c.b(),
                "{nombre} lleva tono en el tema Gris: {c:?}"
            );
        }
        set_cristal(false);
    }

    #[test]
    fn el_fondo_lo_pone_el_tema_y_no_el_acento() {
        // LA DECISIÓN DE LA AUDITORÍA, COMO ASERCIÓN. Mientras cada paleta traía su
        // familia, `bg()` valía una cosa en Esmeralda y otra en Magenta. Hoy tiene
        // que valer lo mismo en las cinco, en cada uno de los tres temas — y las
        // tintas, que salían de la misma familia, igual.
        //
        // Lo que SÍ tiene que cambiar con la paleta es el acento, y se comprueba
        // en la misma pasada: una prueba que solo dijera «nada cambia» pasaría
        // también con `set_paleta` roto.
        let _t = serie();
        let h = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
        for m in TEMAS {
            set_mode(m);
            set_paleta(0);
            let de_casa = [bg(), bg2(), bg3(), bg4(), txt(), txt2(), txt3(), faint()].map(h);
            let acento_de_casa = acc();
            for (i, p) in PALETAS.iter().enumerate().skip(1) {
                set_paleta(i);
                assert_eq!(
                    [bg(), bg2(), bg3(), bg4(), txt(), txt2(), txt3(), faint()].map(h),
                    de_casa,
                    "{m:?}: el fondo cambia al poner el acento {}",
                    p.nombre
                );
                assert_ne!(acc(), acento_de_casa, "{m:?}: {} no cambia el acento", p.nombre);
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_mandato_de_tema_pasa_por_los_cuatro() {
        // `/theme` recorre los temas con `siguiente`. Escrito a mano tenía tres
        // brazos y habría seguido compilando con cuatro temas, dejando uno al que
        // el mandato no llega: partiendo de cualquiera, en cuatro pasos hay que
        // haber pisado los cuatro y estar de vuelta.
        for inicio in Mode::ALL {
            let mut vistos = vec![inicio];
            let mut m = inicio;
            for _ in 0..Mode::ALL.len() - 1 {
                m = m.siguiente();
                assert!(!vistos.contains(&m), "desde {inicio:?} se repite {m:?}");
                vistos.push(m);
            }
            assert_eq!(m.siguiente(), inicio, "desde {inicio:?} no se vuelve");
        }
    }

    #[test]
    fn the_palette_matches_the_cockpit_tokens() {
        // NACIÓ COMPARANDO CONTRA `src/lib/styles/cockpit-tokens.css` de la V1,
        // para que las dos caras no divergieran en silencio. Esa cara ya no
        // existe: el repositorio se reestructuró y no queda una línea de Svelte,
        // así que el cotejo se quedó sin la otra mitad.
        //
        // Se conserva por lo que hace HOY, que sigue valiendo: clava los valores
        // del tema oscuro. Un retoque accidental —un dedo en un dígito hex— no se
        // ve mirando la pantalla, y aquí sí se ve. El nombre se deja para no
        // romper la traza con los commits que lo mencionan.
        let _t = serie();
        set_mode(Mode::Dark);
        // ── EN INDIGO DESDE LA PASADA DE LA CARA ────────────────────────
        //
        // Los cuatro valores cambiaron a la vez y a proposito: la base dejo de ser
        // #0A0E14 —casi negro— porque con ella no cabia ninguna profundidad. Medido
        // antes de tocarlos: aclarar el lienzo tenia un techo del 10 % y oscurecerlo
        // no se podia porque no quedaba hacia donde. Con #171334 el techo sube al
        // 16 %, y la escalera entera se recalculo encima: los 32 pares pasan 4.5 y
        // el cuello sube de 4.55 a 4.61.
        //
        // SE FIJABA LA PALETA, porque el color dependia de ella: cada una traia su
        // familia de fondo y `bg()` valia `#061B14` en Esmeralda. Desde la auditoria
        // del 13-nov-2026 el fondo lo pone el TEMA, y lo que se clava aqui es el de
        // casa, el Gris: los valores son los que DERIVA el codigo de `FAMILIA_GRIS`
        // con los mismos objetivos de luminancia. Si alguien toca un objetivo, esto
        // salta. La paleta se sigue fijando por el acento, que si es suyo.
        set_paleta(0);
        assert_eq!(bg(), Color32::from_rgb(0x17, 0x17, 0x17), "--surface-0");
        assert_eq!(bg3(), Color32::from_rgb(0x25, 0x25, 0x25), "--surface-2");
        assert_eq!(acc(), Color32::from_rgb(0x3D, 0xD6, 0xA4), "--accent");
        assert_eq!(txt(), Color32::from_rgb(0xEB, 0xEB, 0xEB), "--text-primary");
        // `--text-faint` va con el valor SUBIDO, en los dos ficheros. El de la
        // hoja de estilos —`#5C6672`— daba 2.81 de contraste y no se leía; se
        // corrigió allí y aquí a la vez, que es de lo que va este test: que las
        // dos caras digan lo mismo. Si alguien lo baja en uno de los dos, esto
        // salta antes de que las interfaces diverjan.
        // `faint` ES EL COLOR QUE PINTA LA CASA ENTERA, y por eso subio con la base.
        // Con #7C8895 la superficie mas clara NO PODIA pasar de L=0.0146: ese era el
        // cepo que ataba `bg4` al gris oscuro y la escalera entera al suelo. Con
        // #9B93BC el techo sube a L=0.0291 y `bg4` puede ser un indigo de verdad.
        //
        // HOY ES `#999999`: la misma luminancia —0,315, el objetivo no se ha
        // movido— sin el tono que le ponia la familia.
        assert_eq!(faint(), Color32::from_rgb(0x99, 0x99, 0x99), "--text-faint");
        assert_eq!(amber(), Color32::from_rgb(0xE9, 0xBC, 0x72), "--warning");
        assert_eq!(red(), Color32::from_rgb(0xF5, 0x8A, 0x8A), "--danger");
        assert_eq!(blue(), Color32::from_rgb(0x93, 0xA7, 0xFF), "--user");
    }

    /// El modo es estado GLOBAL y los tests corren en paralelo en el mismo
    /// proceso. Sin esto, el que pone claro se lo cambia por debajo al que está
    /// comprobando el oscuro — un fallo intermitente que sale una vez de cada
    /// cincuenta y cuesta una tarde.
    ///
    /// EL CERROJO ES EL DE `turno_del_tema` y no uno de aquí: con uno propio, este
    /// grupo de pruebas se serializaba consigo mismo y seguía pisándose con el de
    /// maquetación, que mira el acento desde el otro lado del crate.
    fn serie() -> std::sync::MutexGuard<'static, ()> {
        let g = turno_del_tema();
        set_mode(Mode::Dark);
        g
    }

    #[test]
    fn el_tema_claro_es_el_de_la_v2_y_no_el_oscuro_invertido() {
        // Los mismos NOMBRES de token con la escala de luminosidad al revés, no
        // una inversión aritmética. Y el detalle que el CSS deja escrito: la
        // esmeralda de identidad NO pasa contraste como texto sobre blanco, así
        // que en claro se oscurece.
        //
        // HASTA `#0E7B5B`, Y NO HASTA `#12A379` COMO DECÍA ANTES. La frase del
        // CSS era correcta y el número no la cumplía: `#12A379` da 2.78 sobre el
        // lienzo claro, o sea que el oscurecido se quedó a medio camino y el
        // comentario lo daba por hecho. Quien lo comprueba es
        // `todas_las_paletas_se_ven_en_los_tres_temas`; aquí solo se fija el
        // valor para que las dos caras no se separen.
        let _t = serie();
        set_mode(Mode::Light);
        set_paleta(0);
        assert!(light());
        // EN LAVANDA DESDE LA PASADA DE LA CARA, igual que el oscuro: el claro no
        // estaba comodo, estaba AL BORDE —`faint` en 4.50 y el azul en 4.51, cero
        // margen— y por eso su techo de degradado eran 4,5 %. Teñirlo bajo la
        // luminancia de `bg4` de 0.860 a 0.777, asi que las tintas bajaron con el:
        // el cuello acabo en 4.81, con mas sitio que antes ademas de tener color.
        //
        // AQUEL LAVANDA ERA EL DE LA ESMERALDA (`#EBF4F0`). El claro de hoy sale de
        // `FAMILIA_AZUL`, la que traia Grafito, y es `#F1F1F4`: mismas luminancias,
        // otro tono. Los dieciseis valores estan en
        // `el_azul_es_el_grafito_de_antes_valor_por_valor`.
        assert_eq!(
            bg(),
            Color32::from_rgb(0xF1, 0xF1, 0xF4),
            "--surface-0 claro"
        );
        // `#0C664C`, DOS PELDAÑOS POR DEBAJO DEL `#0E7B5B` ORIGINAL. El primer
        // escalón —`#0D6E52`— se bajó porque aquel pasaba sobre las cuatro
        // superficies por centésimas y no llegaba sobre su propio chip teñido, que
        // es donde `color_nivel` lo pone; lo comprueba
        // `un_chip_tenido_es_una_superficie_mas`. El segundo lo pidió el tema claro
        // en lavanda: al teñir `bg4` su luminancia baja, y con `#0D6E52` la
        // Esmeralda caía a 4,36 sobre su propio tinte.
        //
        // Los tres hexadecimales van juntos a propósito: el comentario llegó a
        // razonar sobre dos colores que ya no estaban en el código, y entonces la
        // cadena «aquel pasaba por centésimas, éste es un peldaño más abajo» no se
        // podía seguir desde aquí.
        assert_eq!(acc(), Color32::from_rgb(0x0C, 0x66, 0x4C), "--accent claro");
        assert_eq!(
            txt(),
            Color32::from_rgb(0x16, 0x16, 0x16),
            "--text-primary claro"
        );
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_texto_se_ve_sobre_su_fondo_en_los_tres_temas() {
        // La prueba de que el tema claro no es un pegote: en cada modo, el texto
        // principal y el lienzo tienen que estar en extremos opuestos de la
        // luminosidad. Invertir uno y olvidar el otro deja gris sobre gris, y
        // eso no lo detecta ninguna comparación de valores sueltos.
        let _t = serie();
        let luz = |c: Color32| {
            0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
        };
        for m in TEMAS {
            set_mode(m);
            let (f, t) = (luz(bg()), luz(txt()));
            assert!(
                (f - t).abs() > 120.0,
                "{m:?}: fondo {f:.0} y texto {t:.0} se parecen demasiado"
            );
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_modo_va_y_vuelve_por_su_clave() {
        // Es lo que se guarda en disco. Una clave que no redondea deja al
        // operador con el tema que no eligió en cada arranque.
        for m in Mode::ALL {
            assert_eq!(Mode::from_key(m.key()), m, "{m:?}");
        }
        // Y algo que no se entiende cae en el Gris, que es el tema de la casa:
        // adivinar claro le pondría una ventana blanca a quien nunca la pidió.
        //
        // «azul» INCLUIDO, y no es un descuido: la clave del tema Azul es `blue`,
        // en inglés como las otras tres. Lo que se guarda en disco es la clave, no
        // el rótulo, y el rótulo se traduce.
        assert_eq!(Mode::from_key("azul"), Mode::Dark);
        assert_eq!(Mode::from_key(""), Mode::Dark);
        // LO QUE HAY GUARDADO EN EL DISCO DE TODO EL MUNDO SIGUE VALIENDO: quien
        // tenía «dark» abre en el Gris, y «light» y «auto» no se han movido.
        assert_eq!(Mode::from_key("dark"), Mode::Dark);
        assert_eq!(Mode::from_key("light"), Mode::Light);
        assert_eq!(Mode::from_key("auto"), Mode::Auto);
        assert_eq!(Mode::from_key("blue"), Mode::Blue);
    }

    #[test]
    fn un_solo_nucleo_al_maximo_no_es_una_emergencia() {
        // La lección que el CSS lleva escrita: en una máquina de 32 núcleos, uno
        // clavado al 100 % es una tarea de un hilo, no un incidente.
        assert_eq!(core_color(100.0, 12.0), amber(), "el equipo está tranquilo");
        assert_eq!(core_color(100.0, 80.0), red(), "el equipo TAMBIÉN está cargado");
        assert_eq!(core_color(94.9, 90.0), acc(), "por debajo de 95 no se tiñe");
        assert_eq!(core_color(60.0, 12.0), acc());
    }

    // ── Contraste ────────────────────────────────────────────────────────────
    //
    // ESTE ES EL TEST QUE FALTABA, y su ausencia es la razón de que hubiera que
    // arreglar nada. El que sí había —`el_texto_se_ve_sobre_su_fondo_en_los_tres_
    // temas`— compara la luminancia de `bg` con la de `txt` y pide 120 de
    // diferencia: pasaba holgado mientras `faint` iba por 2.74 y el acento claro
    // por 2.78. Comprobaba el peldaño más fácil de la escalera y ninguno de los
    // que fallaban.

    /// La fórmula de contraste de la WCAG. Es aritmética, no una opinión.
    fn contraste(a: Color32, b: Color32) -> f32 {
        let canal = |c: u8| {
            let c = c as f32 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let lum = |c: Color32| {
            0.2126 * canal(c.r()) + 0.7152 * canal(c.g()) + 0.0722 * canal(c.b())
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Las cuatro superficies sobre las que puede caer algo.
    fn superficies() -> [Color32; 4] {
        [bg(), bg2(), bg3(), bg4()]
    }

    /// Un color translúcido resuelto SOBRE una superficie opaca.
    ///
    /// Hace falta porque los chips teñidos son una superficie más y no estaban en
    /// la lista. `amber_bg()` no es un color: es ámbar al 12 % esperando a que
    /// algo se vea por debajo, y `contraste` sobre el valor crudo compara contra
    /// un alfa que nadie llega a ver nunca.
    fn compuesto(frente: Color32, fondo: Color32) -> Color32 {
        let a = frente.a() as f32 / 255.0;
        // `Color32` guarda SIEMPRE premultiplicado, venga de `from_rgba_unmultiplied`
        // o de `from_rgba_premultiplied`. Sobre premultiplicado la mezcla es una
        // suma —el canal ya trae su alfa dentro— y no el `f*a + b*(1-a)` de toda
        // la vida, que lo aplicaría dos veces y dejaría el chip más pálido de lo
        // que se ve.
        let mezcla = |f: u8, b: u8| {
            (f as f32 + b as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(
            mezcla(frente.r(), fondo.r()),
            mezcla(frente.g(), fondo.g()),
            mezcla(frente.b(), fondo.b()),
        )
    }

    /// El mínimo de la norma para texto normal. Todo lo que se lee tiene que
    /// llegar aquí, contra CUALQUIERA de las superficies — no contra la mejor.
    const AA: f32 = 4.5;

    /// Cuanta transparencia aguantaria la ventana si alguna vez pudiera serlo.
    ///
    /// ── MIDE EL CAMINO QUE NO SE TOMO, Y POR ESO SIGUE AQUI ─────────────────
    ///
    /// ESTO NO ES EL CRISTAL QUE TIENE LUCY. El de hoy es un degradado que pintamos
    /// nosotros, con el fondo conocido y demostrado — ver
    /// `el_cristal_de_dentro_sigue_siendo_demostrable`. La ventana translucida de
    /// verdad no se pudo hacer: el gestor de escritorio acepta las cuatro llamadas
    /// con `S_OK` y el backend de OpenGL de `eframe` no entrega alfa por pixel en
    /// Windows. Conseguirla costaria cambiar a `wgpu`.
    ///
    /// Se queda porque es exactamente el numero que haria falta para decidir si ese
    /// cambio de backend merece la pena, y volver a derivarlo no es gratis. Lo que
    /// mide, por tanto, es una HIPOTESIS, no el tema. Quien lo lea sin esto creeria
    /// que el cristal de Lucy depende del escritorio del operador, y no depende.
    ///
    /// Hoy esta DEMOSTRADO que cada par texto/superficie pasa 4.5. Sobre cristal eso
    /// deja de ser una propiedad del tema: la superficie que hay debajo del texto es
    /// la mezcla de la nuestra con el escritorio del operador, que puede ser
    /// cualquier cosa. Asi que el peor caso no es una superficie, es un INTERVALO —y
    /// su peor punto no esta en los extremos, sino donde la mezcla se acerca mas a
    /// la luminancia del propio texto, que es donde el contraste se hunde.
    ///
    /// Se barre el escritorio en gris de 0 a 255 y no en color: el contraste solo
    /// depende de la luminancia relativa, y los grises cubren todas.
    ///
    /// DOS ESCENARIOS, porque cuestan cosas muy distintas:
    ///
    /// - TODO DE CRISTAL: las cuatro superficies se vuelven translucidas. Es lo que
    ///   mas se parece a las maquetas y lo que mas cuesta.
    /// - SOLO EL LIENZO: `bg` es cristal y las tarjetas siguen opacas encima. El
    ///   texto que cae directamente sobre el lienzo es el unico expuesto.
    ///
    /// `cargo test -- --ignored cuanta_transparencia --nocapture`
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored cuanta_transparencia --nocapture"]
    fn cuanta_transparencia_aguanta_el_cristal() {
        let _t = serie();
        /// El texto de la mezcla de `superficie` al alfa dado sobre un escritorio
        /// gris: el peor contraste y el escritorio que lo produce.
        fn peor(color: Color32, superficie: Color32, alfa: f32) -> (f32, u8) {
            let mut peor = (f32::MAX, 0u8);
            for b in 0..=255u8 {
                let mezcla = |c: u8| {
                    (c as f32 * alfa + b as f32 * (1.0 - alfa))
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                let s = Color32::from_rgb(
                    mezcla(superficie.r()),
                    mezcla(superficie.g()),
                    mezcla(superficie.b()),
                );
                let r = contraste(color, s);
                if r < peor.0 {
                    peor = (r, b);
                }
            }
            peor
        }
        for m in TEMAS {
            set_mode(m);
            let tintas: Vec<(&str, Color32)> = vec![
                ("txt", txt()),
                ("txt2", txt2()),
                ("txt3", txt3()),
                ("faint", faint()),
                ("amber", amber()),
                ("red", red()),
                ("blue", blue()),
                ("acc", acc()),
            ];
            for (etiqueta, caras) in [
                ("todo de cristal", vec![bg(), bg2(), bg3(), bg4()]),
                ("solo el lienzo", vec![bg()]),
            ] {
                // El alfa mas BAJO —o sea el cristal mas transparente— con el que
                // todo sigue pasando.
                let mut limite = None;
                for paso in 0..=100 {
                    let alfa = 1.0 - paso as f32 / 100.0;
                    let ok = tintas
                        .iter()
                        .all(|(_, c)| caras.iter().all(|s| peor(*c, *s, alfa).0 >= AA));
                    if ok {
                        limite = Some(alfa);
                    } else {
                        break;
                    }
                }
                match limite {
                    Some(a) => {
                        // Y qué par es el que manda, que es lo que se puede tocar.
                        let mut cuello = ("", f32::MAX, 0u8);
                        for (n, c) in &tintas {
                            for s in &caras {
                                let (r, b) = peor(*c, *s, a);
                                if r < cuello.1 {
                                    cuello = (n, r, b);
                                }
                            }
                        }
                        println!(
                            "{m:?} · {etiqueta:<16} alfa minimo {:.2} ({:.0}% translucido) \
                             · manda {} con {:.2} sobre un escritorio en {}",
                            a,
                            (1.0 - a) * 100.0,
                            cuello.0,
                            cuello.1,
                            cuello.2
                        );
                    }
                    None => println!("{m:?} · {etiqueta:<16} NI OPACO pasa (algo esta roto)"),
                }
            }
        }
        // ── Y LA PREGUNTA AL REVES ──────────────────────────────────────────
        //
        // Con un cristal que se VEA —25 % y 15 %— quien se rompe y por cuanto. Es lo
        // que dice si el aspecto se compra subiendo la escalera de texto o si hay que
        // cambiar el sitio donde cae el texto.
        for alfa in [0.75f32, 0.85] {
            println!();
            println!(
                "--- con el lienzo al {:.0}% translucido ---",
                (1.0 - alfa) * 100.0
            );
            for m in TEMAS {
                set_mode(m);
                for (n, c) in [
                    ("txt", txt()),
                    ("txt2", txt2()),
                    ("txt3", txt3()),
                    ("faint", faint()),
                    ("amber", amber()),
                    ("red", red()),
                    ("blue", blue()),
                    ("acc", acc()),
                ] {
                    let opaco = contraste(c, bg());
                    let (p, b) = peor(c, bg(), alfa);
                    println!(
                        "  {m:?} {n:<6} opaco {opaco:5.2} → sobre cristal {p:5.2} \
                         (escritorio {b:>3}) {}",
                        if p >= AA { "" } else { "✗ ROMPE" }
                    );
                }
            }
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn toda_la_escalera_de_texto_se_lee_en_los_tres_temas() {
        // ── Y EN TODAS LAS PALETAS, QUE ANTES NO ────────────────────────────
        //
        // Esta prueba no recorria las paletas, y durante mucho tiempo estuvo bien:
        // con los colores escritos como constantes, la escalera de texto era LA
        // MISMA para las cuatro y lo unico que cambiaba era el acento —que si tiene
        // su prueba recorriendolas, `todas_las_paletas_se_ven_en_los_tres_temas`—.
        //
        // Dejo de ser cierto el dia que cada paleta paso a derivar sus superficies y
        // sus tintas de su familia, y nadie movio la prueba. Desde entonces
        // demostraba la paleta ACTIVA, o sea la de casa, y las otras cuatro —cinco,
        // desde Grafito— iban sin guardia: tocar una direccion de familia o un
        // objetivo de croma podia hundir cuatro temas enteros con la bateria en
        // verde.
        let _t = serie();
        for (p, paleta) in PALETAS.iter().enumerate() {
            set_paleta(p);
            for m in TEMAS {
                set_mode(m);
                for (nombre, color) in
                    [("txt", txt()), ("txt2", txt2()), ("txt3", txt3()), ("faint", faint())]
                {
                    for (i, s) in superficies().iter().enumerate() {
                        let r = contraste(color, *s);
                        assert!(
                            r >= AA,
                            "{} en {m:?}: {nombre} sobre la superficie {i} da {r:.2}, \
                             y hace falta {AA}",
                            paleta.nombre
                        );
                    }
                }
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    /// Hasta donde puede caer el abismo antes de que algo baje de AA.
    ///
    /// ── SUSTITUYE A UN INSTRUMENTO QUE MEDIA OTRO DEGRADADO ─────────────────
    ///
    /// Aqui habia un `cuanto_tinte_aguanta_el_degradado` que barria la mezcla del
    /// lienzo HACIA EL ACENTO. Esa pregunta tuvo sentido dos diseños atras: el
    /// primer degradado se teñia con el acento del operador y el techo lo ponia esa
    /// mezcla. Hoy el lienzo no mezcla con nada — cae por luminancia dentro de su
    /// propia familia— asi que el instrumento barria un parametro que ya no existe
    /// y devolvia un numero que no decidia nada.
    ///
    /// LA PREGUNTA DE VERDAD ES ESTA: `OBJ_ABISMO` son dos constantes, y lo unico
    /// que sostiene sus valores es una medida que se hizo una vez fuera del
    /// repositorio. Esto la trae dentro, para las cuatro familias y los dos modos,
    /// y ademas mide las tres cosas a la vez que el abismo puede romper: el texto
    /// que cae sobre el, el texto de una tarjeta apoyada sobre el, y que esa
    /// tarjeta siga separandose.
    ///
    /// `cargo test -- --ignored cuanto_cae_el_abismo --nocapture`
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored cuanto_cae_el_abismo --nocapture"]
    fn cuanto_cae_el_abismo() {
        let _t = serie();
        // POR TEMA Y NO POR PALETA: el abismo sale de la familia, y la familia la
        // pone hoy el tema. La paleta se recorre igual porque de ella no depende
        // el suelo —los semánticos y la escalera no la miran— pero sí el nombre de
        // la fila, y un instrumento que calla una dimensión parece que la midió.
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                let f = if resuelto() == Resuelto::Gris { FAMILIA_GRIS } else { FAMILIA_AZUL };
                set_cristal(true);
                let tintas = [txt(), txt2(), txt3(), faint(), amber(), red(), blue()];
                // El barrido empieza en el lienzo alto y baja. El suelo del claro no
                // es el blanco invertido: por debajo de 0.40 el tono ya es un color
                // y no un fondo, y ahi la pregunta deja de ser de contraste.
                let (arriba, tope) = if light() {
                    (OBJ_SUP_CLA[0], 0.40_f32)
                } else {
                    (OBJ_SUP_OSC[0], 0.0_f32)
                };
                let mut hondo = arriba;
                for paso in 0..=400 {
                    let l = arriba - (arriba - tope) * paso as f32 / 400.0;
                    let abismo = if light() {
                        tinta_de(f, l, CROMA_ABISMO_CLA)
                    } else {
                        superficie_de(f, l)
                    };
                    let tarjeta = compuesto(relleno_tarjeta(), abismo);
                    let se_lee = tintas
                        .iter()
                        .all(|c| contraste(*c, abismo) >= AA && contraste(*c, tarjeta) >= AA);
                    if se_lee && contraste(tarjeta, abismo) >= SEPARACION {
                        hondo = l;
                    } else {
                        break;
                    }
                }
                let puesto = OBJ_ABISMO[usize::from(light())];
                println!(
                    "{:<10} {m:?}: suelo {:.5}, puesto {:.5} — sobra {:.1} % del recorrido",
                    p.nombre,
                    hondo,
                    puesto,
                    100.0 * (puesto - hondo) / (arriba - hondo).max(f32::EPSILON)
                );
            }
        }
        set_cristal(false);
        set_mode(Mode::Dark);
        set_paleta(0);
    }

    /// Los tintes de la tira de auditoria, en las cinco paletas y los dos modos.
    ///
    /// ── LOS ELEGI MIRANDO UNA CAPTURA, Y ESO NO ES UNA MEDIDA ──────────────
    ///
    /// Los alfas de las filas de la tira del tablero —5 en reposo, 10 en hover,
    /// 10 en el error, 38 en la capsula de nivel— salieron de mirar UNA pantalla:
    /// tema claro, paleta Grafito. Hay diez combinaciones y ninguna prueba las
    /// miraba. Llegue a reimplementar el tema en Python para medirlas y lo hice
    /// mal —mi copia de `superficie_de` solo sabia escalar hacia el negro, que en
    /// claro no llega—, asi que lo que medi fue mi propia copia. Esto llama a las
    /// funciones DE VERDAD.
    ///
    /// `cargo test -- --ignored cuanto_tiñe_la_tira --nocapture`
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored cuanto_tine_la_tira --nocapture"]
    fn cuanto_tine_la_tira() {
        let _t = serie();
        println!(
            "{:<10} {:<6} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9}",
            "paleta", "modo", "reposo", "hover", "error", "capsula", "texto", "hov/rep", "err/rep"
        );
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                set_cristal(true);
                let t = tintes_de_la_tira();
                println!(
                    "{:<10} {:<6} {:>8.4} {:>8.4} {:>8.4} {:>8.4} {:>8.4} {:>9.4} {:>9.4}",
                    p.nombre, format!("{m:?}"),
                    t.reposo, t.hover, t.error, t.capsula, t.texto, t.hover_vs_reposo, t.error_vs_reposo
                );
            }
        }
        set_cristal(false);
        set_mode(Mode::Dark);
        set_paleta(0);
    }

    /// Lo que de verdad se apila en una fila de la tira, con el tema puesto.
    ///
    /// Devuelve las cinco separaciones que importan: cada fondo de fila contra la
    /// tarjeta que tiene debajo, y el texto contra el fondo mas claro de los tres
    /// —el del hover, que es el que menos contraste le deja—.
    /// Las separaciones de una fila de la tira. Ver `cuanto_tine_la_tira`.
    struct Tira {
        /// Cada fondo de fila contra la tarjeta que tiene debajo.
        reposo: f32,
        hover: f32,
        error: f32,
        capsula: f32,
        /// El texto contra el fondo que menos contraste le deja.
        texto: f32,
        /// Y LO QUE DE VERDAD SE PREGUNTA al pasar el ratón: si esta fila se
        /// distingue de las de al lado. Contra la tarjeta no basta — las dos la
        /// tienen debajo.
        hover_vs_reposo: f32,
        error_vs_reposo: f32,
    }

    fn tintes_de_la_tira() -> Tira {
        // LA TARJETA NO ES OPACA: `relleno_tarjeta` es `bg3` con alfa 232, así
        // que primero se compone sobre el lienzo y ESO es lo que la fila tiene
        // debajo. Y el orden importa — `compuesto(frente, fondo)`. La primera
        // versión de esto pasaba la tarjeta como FRENTE y daba 1.0000 exacto en
        // las diez combinaciones, que es lo que sale de componer algo opaco
        // sobre cualquier cosa: no era un hallazgo, era el argumento al revés.
        let tarjeta = compuesto(relleno_tarjeta(), lienzo());
        let sobre = |c: Color32| compuesto(c, tarjeta);
        let reposo = sobre(tinte_de(txt(), 5));
        let hover = sobre(tinte_de(txt(), 10));
        let error = sobre(tinte_de(red(), 10));
        let capsula = sobre(tinte_de(red(), 38));
        Tira {
            reposo: contraste(reposo, tarjeta),
            hover: contraste(hover, tarjeta),
            error: contraste(error, tarjeta),
            capsula: contraste(capsula, tarjeta),
            texto: contraste(txt2(), hover),
            hover_vs_reposo: contraste(hover, reposo),
            error_vs_reposo: contraste(error, reposo),
        }
    }

    #[test]
    fn la_tira_de_auditoria_se_lee_en_las_quince_combinaciones() {
        // LOS SUELOS SALEN DEL INSTRUMENTO DE ARRIBA, no de una norma: la norma
        // habla de texto y de controles, no de una banda teñida sobre una
        // tarjeta. Medidos el 8-nov-2026 en las cinco paletas por los dos modos,
        // y puestos un pelo por debajo del peor para que esto sea un trinquete
        // —que no empeore— y no una copia de la medida.
        //
        // ── Y UN NÚMERO QUE NO ES UNA BENDICIÓN ────────────────────────────
        //
        // `error_vs_reposo` baja a **1.0068** en Esmeralda y Cian oscuro: una
        // fila de error se distingue de una normal menos de lo que se distingue
        // una con el ratón encima (1.05). O sea que el tinte rojo de la fila no
        // está diciendo casi nada ahí, y lo que distingue un error es la palabra
        // «ERROR» de su cápsula —que sí se lee, 8,6:1 el texto y 1,26 la
        // cápsula— y no el fondo. Eso está bien: la información no es solo
        // color. Pero el fondo es decoración que no decora, y cuando se rehaga
        // la tira es lo primero que hay que mirar.
        //
        // El suelo de 1.006 está puesto en lo medido A PROPÓSITO: no dice que
        // 1.0068 esté bien, dice que no puede ir a peor sin que alguien lo vea.
        let _t = serie();
        let mut peor = (f32::MAX, String::new());
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                set_cristal(true);
                let t = tintes_de_la_tira();
                let donde = format!("{} {m:?}", p.nombre);
                for (que, v, suelo) in [
                    ("la fila en reposo no se ve sobre la tarjeta", t.reposo, 1.03),
                    ("el hover no se ve sobre la tarjeta", t.hover, 1.08),
                    ("el hover no se distingue del reposo", t.hover_vs_reposo, 1.04),
                    ("la cápsula de nivel no se ve", t.capsula, 1.25),
                    ("la fila de error no se distingue de una normal", t.error_vs_reposo, 1.006),
                    ("el texto de la fila no se lee", t.texto, AA),
                ] {
                    assert!(v >= suelo, "{donde}: {que} — {v:.4} < {suelo}");
                }
                if t.hover_vs_reposo < peor.0 {
                    peor = (t.hover_vs_reposo, donde);
                }
            }
        }
        set_cristal(false);
        set_mode(Mode::Dark);
        set_paleta(0);
        // SUELO DEL SUELO: si alguien deja el instrumento midiendo una lista
        // vacía, todo lo de arriba pasa recorriendo cero combinaciones.
        assert!(peor.0 < f32::MAX, "no se midió ninguna paleta");
    }

    /// Lo minimo que tienen que diferenciarse dos superficies apiladas para que la
    /// de arriba se LEA como una lamina y no como una mancha.
    ///
    /// No sale de ninguna norma: la norma habla de texto y de controles, no de dos
    /// fondos. Sale de la medida — con el degradado cayendo desde `bg`, la peor
    /// separacion real es 1.128:1 — y de lo que paso cuando no habia suelo: 1.022:1 en
    /// oscuro y 1.000:1 EXACTO en claro.
    ///
    /// SOLO SE LE EXIGE A LO QUE FLOTA. El cromo —rail, cabecera, pie— no esta aqui
    /// porque no tiene que flotar: enmarca, y se separa con la raya de `bdr()` en vez
    /// de con su relleno. Esta prueba fue la que lo demostro, dando 1.082:1 cuando el
    /// cromo todavia llevaba un velo de `bg2`.
    const SEPARACION: f32 = 1.10;

    #[test]
    fn la_tarjeta_flota_sobre_el_lienzo_en_toda_la_pagina() {
        // ── ESTA ES LA PRUEBA QUE FALTABA, Y POR ESO SE COLO EL FALLO ──────────
        //
        // Habia siete pruebas vigilando el contraste del TEXTO y ni una sola midiendo
        // lo unico para lo que existe una tarjeta: que se vea que esta ahi. Asi que
        // cuando el degradado subio hasta el nivel de las tarjetas y se las comio, el
        // texto siguio pasando 4.5 sobre todo y la bateria entera se quedo en verde.
        // Lo reporto el operador mirando la pantalla: «la interfaz sigue igual».
        //
        // Se mide en LOS DOS EXTREMOS del degradado porque el fallo no era un color
        // malo: era que el lienzo se MOVIA y la tarjeta no, asi que la tarjeta
        // desaparecia solo en una parte de la pagina.
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                set_cristal(true);
                for (donde, fondo) in [("arriba", lienzo()), ("abajo", lienzo_abajo())] {
                    let encima = compuesto(relleno_tarjeta(), fondo);
                    let r = contraste(encima, fondo);
                    assert!(
                        r >= SEPARACION,
                        "{} en {m:?}: la tarjeta {donde} se separa del lienzo                          {r:.3}:1, y hace falta {SEPARACION}",
                        p.nombre
                    );
                }
            }
        }
        set_cristal(false);
        set_mode(Mode::Dark);
        set_paleta(0);
    }

    #[test]
    fn el_cristal_de_dentro_sigue_siendo_demostrable() {
        // ── LA DIFERENCIA CON EL CRISTAL DE FUERA, Y ES TODA LA RAZON DE ESTO ──
        //
        // Con la ventana translucida, lo que hay debajo del texto es el escritorio
        // del operador y el contraste deja de poder demostrarse: solo acotarse. Con
        // el degradado, el fondo lo ponemos nosotros, asi que se CONOCE — y la
        // prueba sigue siendo una demostracion, con dos superficies mas.
        //
        // Las dos superficies nuevas son los extremos del degradado; lo de en medio
        // esta entre ellos por construccion, asi que no hace falta barrerlo.
        // Y EN TODAS LAS PALETAS, que es lo que faltaba. El lienzo y el abismo se
        // derivan de la familia, asi que cada paleta tiene los SUYOS: demostrar el
        // degradado de una y dar por buenos los otros cuatro es justo lo que esta
        // prueba existe para no hacer.
        let _t = serie();
        for (p, paleta) in PALETAS.iter().enumerate() {
            set_paleta(p);
        for m in TEMAS {
            set_mode(m);
            set_cristal(true);
            let caras = [
                ("lienzo arriba", lienzo()),
                ("lienzo abajo", lienzo_abajo()),
                // Y LA TARJETA SOBRE CADA EXTREMO: es translucida, asi que no es un
                // color sino una mezcla — la misma trampa que ya tenian los chips
                // teñidos, y se resuelve igual.
                ("tarjeta arriba", compuesto(relleno_tarjeta(), lienzo())),
                (
                    "tarjeta abajo",
                    compuesto(relleno_tarjeta(), lienzo_abajo()),
                ),
                // LAS DOS CARAS DEL DEGRADADO INTERNO. Desde que la tarjeta no es un
                // color plano, el texto cae sobre un RANGO y no sobre un valor: la
                // cara alta es la superficie mas clara que existe bajo un texto en
                // toda la aplicacion, o sea el peor caso del tema oscuro. Medirla es
                // lo que sostiene el techo del 4 % que lleva escrito `CARA` — y
                // dejarla fuera seria repetir el hueco que acaba de cerrarse con
                // `acc_ink`: una superficie con texto encima que nadie mira.
                ("cara alta de la tarjeta", compuesto(caras_de(relleno_tarjeta()).0, lienzo())),
                (
                    "cara baja de la tarjeta",
                    compuesto(caras_de(relleno_tarjeta()).1, lienzo_abajo()),
                ),
            ];
            for (nombre, color) in [
                ("txt", txt()),
                ("txt2", txt2()),
                ("txt3", txt3()),
                ("faint", faint()),
                ("amber", amber()),
                ("red", red()),
                ("blue", blue()),
            ] {
                for (cara, s) in caras {
                    let r = contraste(color, s);
                    assert!(
                        r >= AA,
                        "{} en {m:?}: {nombre} sobre «{cara}» da {r:.2}, y hace falta {AA}",
                        paleta.nombre
                    );
                }
            }
            set_cristal(false);
            // Y APAGADO NO HAY DEGRADADO: los dos extremos son el mismo color, que
            // es la forma de decir que el cristal no se cuela cuando esta apagado.
            assert_eq!(
                lienzo_abajo(),
                lienzo(),
                "el lienzo se abre con el cristal apagado"
            );
            assert_eq!(
                relleno_tarjeta(),
                bg3(),
                "la tarjeta cambia con el cristal apagado"
            );
            assert_eq!(
                relleno_cromo(),
                bg2(),
                "el cromo cambia con el cristal apagado"
            );
            set_cristal(true);
            // Y CON EL CRISTAL, EL CROMO NO TIENE COLOR: por eso no hace falta
            // demostrarlo aparte — lo que hay bajo ese texto es el lienzo, que son
            // las dos caras de arriba.
            assert_eq!(
                relleno_cromo(),
                Color32::TRANSPARENT,
                "el cromo deja de dejar pasar el lienzo"
            );
            set_cristal(false);
        }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn los_semanticos_tambien_son_texto() {
        // EL HUECO POR EL QUE SE COLARON LOS PEORES NÚMEROS DE LA INTERFAZ. El
        // guardián medía la escalera de texto y los cuatro acentos; el ámbar, el
        // rojo y el azul no los miraba nadie. En claro daban 3.27, 3.79 y 4.41
        // sobre `bg4` mientras todo lo demás pasaba.
        //
        // Y son texto: de los 49 usos de `amber` y los 46 de `red`, la mayoría
        // son `.color(…)`, `colored_label` o pares `(rótulo, color)`. Ninguno
        // pinta un relleno.
        // Y EN TODAS LAS PALETAS, por lo mismo que la escalera: ambar, rojo y azul
        // son fijos, pero las SUPERFICIES contra las que se miden dejaron de serlo
        // cuando cada paleta paso a derivar las suyas.
        let _t = serie();
        for (p, paleta) in PALETAS.iter().enumerate() {
            set_paleta(p);
            for m in TEMAS {
                set_mode(m);
                for (nombre, color) in [("amber", amber()), ("red", red()), ("blue", blue())] {
                    for (i, s) in superficies().iter().enumerate() {
                        let r = contraste(color, *s);
                        assert!(
                            r >= AA,
                            "{} en {m:?}: {nombre} sobre la superficie {i} da {r:.2},                              y hace falta {AA}",
                            paleta.nombre
                        );
                    }
                }
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn un_chip_tenido_es_una_superficie_mas() {
        // LA SUPERFICIE MÁS DURA QUE EXISTE, y por eso se le olvida a todo el
        // mundo: el fondo del chip lleva dentro el mismo color que la letra, así
        // que el contraste sale mucho más bajo que sobre el lienzo. `color_nivel`
        // devuelve exactamente estos tres pares —el chip de nivel de disco— y
        // daban 3.04 el ámbar, 3.44 el rojo y 3.85–4.37 los acentos.
        //
        // El chip se resuelve sobre CADA superficie, porque un mismo chip cae
        // sobre el lienzo en el panel y sobre `bg4` dentro de una fila.
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                for (nombre, tinta, tinte) in [
                    ("acento", acc(), acc_bg()),
                    ("aviso", amber(), amber_bg()),
                    ("crítico", red(), red_bg()),
                ] {
                    for (j, s) in superficies().iter().enumerate() {
                        let chip = compuesto(tinte, *s);
                        let r = contraste(tinta, chip);
                        assert!(
                            r >= AA,
                            "{} en {m:?}: {nombre} sobre su chip en la superficie {j} \
                             da {r:.2}, y hace falta {AA}",
                            p.nombre
                        );
                    }
                }
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn los_tintes_salen_de_su_color_y_no_de_una_tabla() {
        // Las tres parejas color/chip se calculan del color. Escritas a mano
        // —como estaban `amber_bg` y `red_bg`— sobreviven intactas a un retoque
        // del color y dejan letra nueva sobre fondo viejo, sin avisar. Es la
        // misma trampa que ya se cerró para el acento, y aquí seguía abierta.
        let _t = serie();
        for m in TEMAS {
            set_mode(m);
            for (nombre, tinta, tinte) in [
                ("acento", acc(), acc_bg()),
                ("aviso", amber(), amber_bg()),
                ("crítico", red(), red_bg()),
            ] {
                assert!(tinte.a() < 255, "{m:?}: el chip de {nombre} es opaco");
                // Exacto, sin tolerancia: la premultiplicación en gamma es una
                // multiplicación entera, así que el canal guardado TIENE que ser
                // el producto. Si alguien vuelve a `from_rgba_unmultiplied` —que
                // multiplica en lineal— esto salta, y salta por el motivo justo.
                let a = tinte.a() as u16;
                for (canal, x, y) in [
                    ('r', tinte.r(), tinta.r()),
                    ('g', tinte.g(), tinta.g()),
                    ('b', tinte.b(), tinta.b()),
                ] {
                    let esperado = ((y as u16 * a) / 255) as u8;
                    assert_eq!(
                        x, esperado,
                        "{m:?}: el chip de {nombre} no sale de su color (canal {canal})"
                    );
                }
            }
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn la_escalera_sigue_siendo_una_escalera() {
        // Subir `faint` hasta que se lea lo acerca a `txt3`. Que llegue a
        // ADELANTARLO sería otra cosa: entonces el peldaño flojo pintaría más
        // fuerte que el de encima y la jerarquía diría lo contrario de lo que
        // significa. Con margen, para que un retoque futuro no los cruce por
        // centésimas.
        let _t = serie();
        for m in TEMAS {
            set_mode(m);
            let c = |x: Color32| contraste(x, bg());
            assert!(c(txt()) > c(txt2()) + 0.5, "{m:?}: txt no manda sobre txt2");
            assert!(c(txt2()) > c(txt3()) + 0.5, "{m:?}: txt2 no manda sobre txt3");
            assert!(c(txt3()) > c(faint()) + 0.5, "{m:?}: txt3 no manda sobre faint");
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn todas_las_paletas_se_ven_en_los_tres_temas() {
        // EL ACENTO NO ES SOLO DECORACIÓN. De sus noventa y seis usos, seis son
        // texto —el nombre de Lucy en la cabecera, el chip «privado» a diez
        // puntos y medio— así que el listón es el de texto y no el de gráfico.
        //
        // Y se comprueban TODAS: el operador elige, y una paleta que solo
        // se ha mirado en oscuro es una paleta que falla el día que alguien pasa
        // a claro. Violeta y Magenta ya pasaban; Esmeralda y Cian no, y por eso
        // se tocaron.
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            // EL AZUL USA EL MISMO PAR QUE EL GRIS: el acento tiene dos valores
            // —uno para fondo oscuro y otro para fondo claro—, no tres. Lo que sí
            // es distinto es la superficie sobre la que cae, y por eso se mide.
            for (m, base, hover) in [
                (Mode::Dark, p.oscuro, p.oscuro_hover),
                (Mode::Blue, p.oscuro, p.oscuro_hover),
                (Mode::Light, p.claro, p.claro_hover),
            ] {
                set_mode(m);
                set_paleta(i);
                for (que, (r, g, b)) in [("acento", base), ("hover", hover)] {
                    let c = Color32::from_rgb(r, g, b);
                    for (j, s) in superficies().iter().enumerate() {
                        let v = contraste(c, *s);
                        assert!(
                            v >= AA,
                            "{} en {m:?}: el {que} sobre la superficie {j} da {v:.2}, \
                             y hace falta {AA}",
                            p.nombre
                        );
                    }
                }
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_texto_sobre_el_acento_tambien_se_lee() {
        // ── `acc_ink` ES TEXTO Y NO LO MEDIA NADIE ──────────────────────────
        //
        // Es el color de lo que se escribe ENCIMA de un relleno de acento solido:
        // el boton primario, la pildora del modulo activo, las insignias. Cinco
        // usos en cuatro ficheros, y no aparecia en ninguna de las ocho pruebas de
        // contraste — todas miran texto contra SUPERFICIE, y un relleno de acento no
        // es una superficie de la escalera.
        //
        // Importa mas desde las familias: el relleno cambia con la paleta, asi que
        // el par (tinta, relleno) son diez combinaciones, no una.
        //
        // Tambien contra el hover, que es el color que tiene el relleno justo
        // mientras el dedo esta encima — o sea, el momento en el que se lee.
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                for (que, relleno) in [("acento", acc()), ("hover", acc_hover())] {
                    let r = contraste(acc_ink(), relleno);
                    assert!(
                        r >= AA,
                        "{} en {m:?}: el texto sobre el {que} da {r:.2}, y hace \
                         falta {AA}",
                        p.nombre
                    );
                }
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_acento_no_se_confunde_con_el_texto_normal() {
        // ── ESTA PRUEBA LA PIDIO UNA MEDIDA, NO UNA SOSPECHA ────────────────
        //
        // Con cuatro paletas de color nadie tenia que comprobar esto: un verde
        // esmeralda no se parece a un gris claro. Al añadir Grafito —sin tono en
        // las superficies— el primer acento que se probo fue el logico, un casi
        // blanco, y contra `txt` daba 1.03:1. Son el mismo color: el nombre de
        // Lucy en la cabecera, el chip de privacidad y el modulo activo se leian
        // exactamente igual que el texto de al lado, y ninguna de las siete
        // pruebas de contraste se entera, porque todas miran texto CONTRA FONDO.
        //
        // El liston no es el 4.5 de la norma —eso es para leer, y aqui los dos se
        // leen— sino el minimo para que se vea que uno de los dos esta marcado.
        // 1.20 deja fuera el caso que fallo con margen y no aprieta a ninguna de
        // las cinco paletas: la peor real es 1.56.
        const DISTINTO: f32 = 1.20;
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                let r = contraste(acc(), txt());
                assert!(
                    r >= DISTINTO,
                    "{} en {m:?}: el acento sobre el texto normal da {r:.2}, y hace \
                     falta {DISTINTO} para que se vea cual esta marcado",
                    p.nombre
                );
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn el_hover_del_acento_se_distingue_del_reposo() {
        // Si el hover empatara con el reposo, el control no contestaría al ratón
        // — y al oscurecer los dos acentos claros para ganar contraste, el hover
        // es justo lo que se podía haber quedado plano.
        let _t = serie();
        for (i, p) in PALETAS.iter().enumerate() {
            set_paleta(i);
            for m in TEMAS {
                set_mode(m);
                assert_ne!(acc(), acc_hover(), "{} en {m:?}", p.nombre);
            }
        }
        set_paleta(0);
        set_mode(Mode::Dark);
    }

    #[test]
    fn la_superelipse_se_queda_dentro_de_su_rectangulo() {
        // Un contorno que se sale pinta por encima de lo que tenga al lado, y en
        // una rejilla de tarjetas eso es un borde que invade a su vecina.
        let r = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(200.0, 120.0));
        let p = superelipse(r, 14.0);
        assert!(p.len() > 32, "muy pocos puntos para una curva: {}", p.len());
        for q in &p {
            assert!(
                r.contains(*q),
                "el punto {q:?} se sale de {r:?}"
            );
        }
    }

    #[test]
    fn el_contorno_no_se_cruza_consigo_mismo() {
        // EL TEST QUE FALTABA, y su ausencia costó una regresión que se vio en
        // pantalla: las esquinas se visitaban en horario y cada una se trazaba
        // en antihorario, así que el contorno hacía un LAZO en cada esquina. En
        // el Dashboard salían muescas diagonales y picos triangulares.
        //
        // Los otros cuatro tests pasaban tan contentos: comprobaban que los
        // puntos están dentro del rect, que tocan los cuatro lados y que la
        // esquina llega cerca del vértice. Un contorno cruzado cumple las tres.
        //
        // El área con signo sí lo ve. Un lazo cancela área contra sí mismo, así
        // que la figura mide mucho menos que su silueta; y el signo, además,
        // dice el sentido de giro.
        let lado = 200.0_f32;
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(lado, lado));
        let radio = 24.0_f32;
        let a = area_con_signo(&superelipse(r, radio));

        assert!(a > 0.0, "el contorno va en sentido antihorario: área {a}");
        // Una superelipse de exponente 5 recorta muy poco de cada esquina: menos
        // del 4 % del área total con este radio. Con un lazo se perdería mucho
        // más que eso.
        let total = lado * lado;
        assert!(
            a > total * 0.94,
            "el área es {a:.0} de {total:.0}: falta demasiada, el contorno se cruza"
        );
        assert!(a <= total, "el área es mayor que el rectángulo que la contiene");
    }

    #[test]
    fn el_sentido_de_giro_no_depende_del_radio() {
        // El orden de los cuatro tramos es fijo, pero el de dentro de cada uno
        // cambia según la esquina. Un radio distinto no debería poder invertir
        // nada — y si algún día alguien toca el bucle, esto lo dice.
        let r = egui::Rect::from_min_size(egui::pos2(5.0, 7.0), egui::vec2(160.0, 90.0));
        for radio in [1.0_f32, 6.0, 12.0, 24.0, 45.0] {
            let a = area_con_signo(&superelipse(r, radio));
            assert!(a > 0.0, "con radio {radio} el giro se invierte: área {a}");
            assert!(
                a > r.width() * r.height() * 0.85,
                "con radio {radio} el área cae a {a:.0}: hay lazo"
            );
        }
    }

    #[test]
    fn la_superelipse_toca_los_cuatro_lados() {
        // Si no llegara a los lados, la figura sería más pequeña que su rect y
        // las tarjetas encogerían visualmente sin que nadie lo hubiera pedido.
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 60.0));
        let p = superelipse(r, 12.0);
        let cerca = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(p.iter().any(|q| cerca(q.x, r.min.x)), "no toca el lado izquierdo");
        assert!(p.iter().any(|q| cerca(q.x, r.max.x)), "no toca el derecho");
        assert!(p.iter().any(|q| cerca(q.y, r.min.y)), "no toca el de arriba");
        assert!(p.iter().any(|q| cerca(q.y, r.max.y)), "no toca el de abajo");
    }

    #[test]
    fn la_esquina_continua_es_mas_llena_que_un_arco() {
        // LO QUE DISTINGUE LA FIGURA. En el punto medio de la esquina, un arco de
        // circunferencia está a r·(1−√2/2) ≈ 0.293·r del vértice. La superelipse
        // se acerca más —la curvatura se reparte por el lado en vez de
        // concentrarse— y eso es exactamente la diferencia que se ve.
        //
        // Sin esta comprobación, un exponente puesto en 2 por error daría una
        // elipse: la misma esquina de siempre, con el coste de teselar sesenta y
        // cuatro puntos para nada, y nadie lo notaría leyendo el código.
        let lado = 100.0_f32;
        let radio = 20.0_f32;
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(lado, lado));
        let p = superelipse(r, radio);
        let vertice = egui::pos2(lado, 0.0); // la esquina superior derecha
        let mas_cerca = p
            .iter()
            .map(|q| q.distance(vertice))
            .fold(f32::INFINITY, f32::min);
        let arco = radio * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
        assert!(
            mas_cerca < arco * 0.85,
            "la esquina se queda a {mas_cerca:.2} del vértice y un arco llega a \
             {arco:.2}: esto no es una superelipse, es un arco"
        );
    }

    #[test]
    fn un_radio_imposible_no_deforma_la_figura() {
        // Un radio mayor que la mitad del lado corto haría que las dos esquinas
        // de un mismo lado se pisaran. Se acota, y lo que sale sigue estando
        // dentro del rect.
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(40.0, 20.0));
        for q in superelipse(r, 999.0) {
            assert!(r.contains(q), "{q:?} fuera de {r:?}");
        }
        // Y con radio cero salen las cuatro esquinas y nada más.
        assert_eq!(superelipse(r, 0.0).len(), 4);
    }

    #[test]
    fn una_capsula_es_media_altura() {
        assert_eq!(capsule(24.0), Rounding::same(12.0));
        assert_eq!(capsule(30.0), Rounding::same(15.0));
    }

    #[test]
    fn la_capsula_sale_concentrica_sola() {
        // ESTA ES LA RAZÓN DE QUE `capsule` EXISTA, y no que ahorre una
        // división. Si el grupo es la cápsula del alto TOTAL y la píldora es la
        // cápsula del alto INTERIOR, el aro de aire sale del mismo grosor en
        // todo el contorno sin que nadie tenga que calcularlo:
        //
        //     capsule(H + 2P) - P  =  (H + 2P)/2 - P  =  H/2  =  capsule(H)
        //
        // Con los radios escritos a mano no salía: el segmentado tenía 8 fuera,
        // 3 de inserción y 6 dentro, donde tocaba 5. Un píxel en un control de
        // treinta, y se ve — el aro era más grueso en los lados rectos que en
        // las esquinas.
        for (h, p) in [(24.0_f32, 3.0_f32), (18.0, 2.0), (32.0, 4.0), (40.0, 6.0)] {
            assert_eq!(
                concentrico(capsule(h + p * 2.0).nw, p),
                capsule(h),
                "con alto {h} e inserción {p} el aro no es constante"
            );
        }
    }

    #[test]
    fn bg3_no_sirve_como_estado_de_una_superficie_bg2() {
        // LA REGLA, ESCRITA COMO ASERCIÓN. No se puede comprobar desde aquí
        // sobre qué superficie cae cada control —eso vive en `main.rs`— pero sí
        // se puede dejar clavado el HECHO del que salió la familia de fallos:
        // en el tema claro, `bg2` y `bg3` son el mismo color. Quien vaya a
        // apoyar un hover en esa diferencia se encuentra esto.
        //
        // Si algún día se separan, este test falla y hay que venir a leer por
        // qué existía — que es exactamente lo que se quiere de un test así.
        let _t = serie();
        set_mode(Mode::Light);
        assert_eq!(bg2(), bg3(), "en claro eran el mismo blanco; si ya no lo son, relee la nota de bg3");
        assert_ne!(bg2(), bg4(), "bg4 es el único peldaño que sirve de estado en los dos temas");
        set_mode(Mode::Dark);
        assert_ne!(bg2(), bg3(), "en oscuro sí se distinguen");
        assert_ne!(bg2(), bg4());
    }

    #[test]
    fn el_rail_y_su_hover_no_son_el_mismo_color_en_ningun_tema() {
        // EL FALLO QUE ESTO CIERRA. El rail se rellena con `bg2()` y su hover
        // pintaba `bg3()` — y en el tema claro los dos son `#FFFFFF` EXACTO, así
        // que pasar el ratón por los ocho módulos no hacía absolutamente nada.
        // Era el único de los once hover de la aplicación que no se veía, y
        // estaba en el elemento que más se usa.
        //
        // Que `bg2` y `bg3` coincidan en claro no es un error: la escalera de
        // superficies tiene cuatro peldaños y en un tema claro no hay cuatro
        // blancos distintos que sigan siendo blancos. Lo que era un error es
        // apoyar una señal en una diferencia que ese tema no tiene.
        let _t = serie();
        for m in TEMAS {
            set_mode(m);
            assert_ne!(bg2(), bg4(), "{m:?}: el hover del rail sería invisible");
        }
        set_mode(Mode::Dark);
    }

    #[test]
    fn la_escala_de_alturas_esta_ordenada_y_va_de_cuatro_en_cuatro() {
        let escala = [("XS", H_XS), ("SM", H_SM), ("MD", H_MD), ("LG", H_LG)];
        for par in escala.windows(2) {
            let ((na, a), (nb, b)) = (par[0], par[1]);
            assert!(a < b, "{na} ({a}) no va por debajo de {nb} ({b})");
        }
        // EL RITMO DE CUATRO no es decoración: es lo que hace que dos controles
        // de peldaños distintos sigan alineando sus bordes cuando se apilan, y
        // lo que evita que aparezca un «casi» —un 26, un 30— que rompe la rejilla
        // sin que nadie sepa por qué.
        for (n, h) in escala {
            assert_eq!(h % 4.0, 0.0, "{n} ({h}) no es múltiplo de cuatro");
        }
        // Y el mínimo que Lucy le impone a egui tiene que SER uno de ellos: si
        // se le pone un número suelto, todos los botones de la aplicación se
        // quedan a una altura que no está en la escala.
        assert_eq!(H_SM, 24.0);
    }

    #[test]
    fn una_capsula_de_la_escala_de_alturas_es_media_altura() {
        // Los chips y las píldoras piden su radio como `capsule(H_*)`. Si algún
        // día una altura deja de ser par, el radio cae en medio píxel y el
        // teselador redondea distinto arriba que abajo.
        for (n, h) in [("XS", H_XS), ("SM", H_SM), ("MD", H_MD), ("LG", H_LG)] {
            assert_eq!(capsule(h), Rounding::same(h / 2.0), "{n}");
            assert_eq!(h % 2.0, 0.0, "{n} ({h}) es impar: su cápsula cae en medio píxel");
        }
    }

    #[test]
    fn la_escala_tipografica_esta_ordenada_y_sin_empates() {
        // Dos papeles con el mismo número no son dos papeles: son uno con dos
        // nombres, y el segundo se usa creyendo que cambia algo.
        let escala = [
            ("CAPTION", FS_CAPTION),
            ("FOOTNOTE", FS_FOOTNOTE),
            ("BODY", FS_BODY),
            ("LECTURA", FS_LECTURA),
            ("HEADING", FS_HEADING),
            ("TITLE", FS_TITLE),
            ("DISPLAY", FS_DISPLAY),
            ("SALUDO", FS_SALUDO),
            ("HERO", FS_HERO),
        ];
        for par in escala.windows(2) {
            let ((na, a), (nb, b)) = (par[0], par[1]);
            assert!(a < b, "{na} ({a}) no va por debajo de {nb} ({b})");
        }
        // Y EL SUELO, que es la mitad de la auditoría: de los 302 tamaños puestos
        // a mano, 227 estaban por debajo de 12. Quien añada un peldaño por debajo
        // —«solo para esta barra, que no cabe»— se encuentra esto.
        assert!(
            escala[0].1 >= 12.0,
            "{} baja a {}: nada por debajo de 12",
            escala[0].0,
            escala[0].1
        );
    }

    #[test]
    fn importance_maps_the_three_levels_and_clamps_outside_them() {
        assert_eq!(importance_color(3), amber());
        assert_eq!(importance_color(9), amber(), "por encima de 3 sigue siendo alta");
        assert_eq!(importance_color(2), acc());
        assert_eq!(importance_color(1), faint());
        assert_eq!(importance_color(0), faint(), "un 0 inesperado no debe teñirse de alta");
    }

    #[test]
    fn el_filete_de_una_tarjeta_es_mas_callado_que_el_borde_del_cromo() {
        // La raya de una tarjeta va por debajo de la del cromo en los tres temas.
        // Si alguien las iguala —«para que se vea mejor»— vuelve el hallazgo C2 de
        // la auditoría: una caja dibujada alrededor de cada una de las nueve
        // tarjetas del tablero. Y no puede ser cero: los paneles de Configuración
        // van sobre `bg2`, que del lienzo se separa 1,08:1, y sin raya no se ven.
        let _t = serie();
        for m in TEMAS {
            set_mode(m);
            assert!(
                filete().a() < bdr().a(),
                "{m:?}: el filete ({}) ya no es más callado que el borde ({})",
                filete().a(),
                bdr().a()
            );
            assert!(filete().a() > 0, "{m:?}: el filete ha desaparecido");
        }
        set_mode(Mode::Dark);
    }

    // ── La fuente ────────────────────────────────────────────────────────────

    /// Un contexto con el tema puesto y un fotograma pintado: las fuentes de egui
    /// no existen hasta la primera pasada, y medirlas antes es un pánico.
    fn con_fuentes<R>(medir: impl FnOnce(&egui::Ui) -> R) -> R {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut medir = Some(medir);
        let mut salida = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(m) = medir.take() {
                    salida = Some(m(ui));
                }
            });
        });
        salida.expect("el fotograma no llegó a pintarse")
    }

    /// Lo que mide un texto, a cada tamaño de la escala y en cada peso.
    ///
    /// EL INSTRUMENTO QUE FALTABA PARA PONER UN ANCHO FIJO SIN ADIVINARLO. Media
    /// docena de constantes de `main.rs` llevan en su comentario una cuenta del
    /// estilo «"Configuración" suma 6,19 cuerpos» hecha a ojo con la letra de
    /// entonces; al cambiar de fuente se quedaron viejas todas a la vez. Esto se
    /// lo pregunta a egui.
    ///
    /// Los textos se pasan por la variable `LUCY_MIDE`, separados por `|`; sin
    /// ella mide los rótulos del carril de módulos en los cinco idiomas, que es
    /// para lo que se escribió.
    ///
    /// `cargo test -- --ignored cuanto_mide_un_texto --nocapture`
    #[test]
    #[ignore = "instrumento: cargo test -- --ignored cuanto_mide_un_texto --nocapture"]
    fn cuanto_mide_un_texto() {
        let pedidos = std::env::var("LUCY_MIDE").unwrap_or_else(|_| {
            "Dashboard|Terminal IA|NexShell|Visor de logs|Inventario|Compliance|Memoria|\
             Configuración|Einstellungen|Configuração|Paramètres|Log Viewer"
                .to_string()
        });
        con_fuentes(|ui| {
            println!("{:<34} {:>8} {:>8} {:>8} {:>8}", "texto · peso", "12", "13", "14", "15");
            for t in pedidos.split('|') {
                for peso in [Peso::Normal, Peso::Medio, Peso::Fuerte] {
                    let a = |tam: f32| {
                        ui.fonts(|f| {
                            f.layout_no_wrap(t.to_string(), fuente(peso, tam), Color32::WHITE)
                                .size()
                                .x
                        })
                    };
                    println!(
                        "{:<34} {:>8.1} {:>8.1} {:>8.1} {:>8.1}",
                        format!("{t} · {peso:?}"),
                        a(FS_CAPTION),
                        a(FS_FOOTNOTE),
                        a(FS_BODY),
                        a(FS_LECTURA)
                    );
                }
            }
        });
    }

    #[test]
    fn los_ficheros_de_inter_son_los_publicados() {
        // LO QUE VIAJA EN EL EJECUTABLE ES LO QUE PUBLICARON SUS AUTORES. El
        // interlineado se le pone a una COPIA en memoria (`con_interlinea`); si
        // alguien lo «arregla» guardando la copia en `assets/`, la aplicación
        // pasaría a distribuir una fuente modificada sin decirlo, y esto salta.
        //
        // Las huellas son FNV-1a de 64 bits de los tres ficheros de
        // `extras/ttf/` de Inter-4.1.zip (github.com/rsms/inter, 33.707.794
        // bytes), calculadas el 14-nov-2026 al sacarlos del zip. No es una firma
        // criptográfica ni pretende serlo: es para notar un cambio, no para
        // resistir a quien quiera esconderlo.
        let huella = |d: &[u8]| {
            d.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3)
            })
        };
        for ((nombre, bytes), (largo, esperada)) in INTER.iter().zip([
            (411_640, 0xC97B_4992_2F93_865A_u64),
            (417_300, 0x528F_DA65_DB72_8092),
            (419_744, 0x4BA3_21D9_59BF_B994),
        ]) {
            assert_eq!(bytes.len(), largo, "{nombre}: no mide lo que el publicado");
            assert_eq!(huella(bytes), esperada, "{nombre}: no es el fichero publicado");
        }
    }

    #[test]
    fn el_hueco_se_pone_en_la_copia_y_solo_donde_toca() {
        // 1,4 × 2048 − (1984 + 494) = 389,2 → 389 unidades de hueco, en las dos
        // tablas. La mitad, medida en altos de fuente (1984 + 494 = 2478
        // unidades), es el factor: egui lo multiplica por el alto, no por el
        // cuerpo. Ver `con_interlinea`.
        for (nombre, bytes) in INTER {
            let (copia, baja) = con_interlinea(bytes, INTERLINEA).expect(nombre);
            assert!(
                (baja - 389.0 / 2478.0 / 2.0).abs() < 1e-6,
                "{nombre}: baja la línea base {baja}"
            );
            assert_eq!(copia.len(), bytes.len(), "{nombre}: la copia cambia de tamaño");
            // 389 es 0x0185: dos bytes por tabla, dos tablas. Ni uno más — si el
            // parche tocara otra cosa, la fuente que se pinta no sería Inter.
            let distintos = copia.iter().zip(bytes.iter()).filter(|(a, b)| a != b).count();
            assert_eq!(distintos, 4, "{nombre}: cambian {distintos} bytes y tenían que ser 4");
            // Y pedir el interlineado que la fuente YA tiene no cambia nada: el
            // hueco no puede ser negativo, que sería solapar las líneas.
            let (igual, cero) = con_interlinea(bytes, 1.0).expect(nombre);
            assert_eq!(igual.as_slice(), bytes, "{nombre}: 1,0 cabe en 1,21 y aun así cambia");
            assert_eq!(cero, 0.0);
        }
    }

    #[test]
    fn una_fuente_que_no_se_entiende_se_carga_tal_cual() {
        // `None` y no un pánico: `carga_las_fuentes` cae entonces en el fichero
        // sin tocar. Un fichero vacío, uno cortado a la mitad del directorio de
        // tablas, uno cortado dentro de una tabla, y uno que no es una fuente.
        let entera = INTER[0].1;
        assert!(con_interlinea(&[], INTERLINEA).is_none(), "vacío");
        assert!(con_interlinea(&entera[..40], INTERLINEA).is_none(), "directorio cortado");
        assert!(con_interlinea(&entera[..4096], INTERLINEA).is_none(), "tablas cortadas");
        assert!(con_interlinea(&[0x4C; 4096], INTERLINEA).is_none(), "no es un sfnt");

        // Y EL CORTE QUE DE VERDAD PONE A PRUEBA LA COMPROBACIÓN DE LONGITUD: un
        // byte antes de acabar el último campo que se ESCRIBE. Los cuatro de arriba
        // se rechazan solos —alguna LECTURA se sale del fichero y devuelve `None`—
        // y por eso la mutación que quitaba la comprobación sobrevivía. Aquí todas
        // las lecturas caben y lo que no cabe es la escritura del hueco: sin la
        // comprobación, eso es un pánico al arrancar la aplicación.
        let u32_en = |p: usize| {
            u32::from_be_bytes([entera[p], entera[p + 1], entera[p + 2], entera[p + 3]]) as usize
        };
        let n = u16::from_be_bytes([entera[4], entera[5]]) as usize;
        let pos = |etiqueta: &[u8; 4]| {
            (0..n)
                .map(|i| 12 + 16 * i)
                .find(|r| &entera[*r..*r + 4] == etiqueta)
                .map(|r| u32_en(r + 8))
                .expect("Inter trae esa tabla")
        };
        // El final del último campo que se escribe: `hhea.lineGap` acaba en +10 y
        // `OS/2.sTypoLineGap` en +74. El que quede más adelante en el fichero.
        let fin = (pos(b"hhea") + 10).max(pos(b"OS/2") + 74);
        assert!(
            con_interlinea(&entera[..fin - 1], INTERLINEA).is_none(),
            "un fichero cortado a un byte del campo que se escribe no se rechaza"
        );
        // Y cortado justo DESPUÉS del campo, lo que salga, pero sin pánico.
        let _ = con_interlinea(&entera[..fin], INTERLINEA);
    }

    #[test]
    fn la_fila_de_texto_mide_el_interlineado_en_los_tres_pesos() {
        // LA MEDIDA, HECHA POR egui Y NO POR LA CUENTA: es lo único que demuestra
        // que el lector de fuentes lee el hueco de la tabla que se ha parcheado.
        // Sin `con_interlinea`, una fila de 20 mide 24,2 (1,21); con él, 28.
        //
        // MEDIO PÍXEL DE TOLERANCIA, que sobra: `epaint` escala las métricas sin
        // redondear y la fila sale exacta. Lo único que redondea es la clave de
        // la caché de cada fuente —dos cuerpos que caigan en el mismo píxel
        // entero comparten métricas—, y eso mueve la fila centésimas.
        con_fuentes(|ui| {
            for peso in [Peso::Normal, Peso::Medio, Peso::Fuerte] {
                for tam in [FS_CAPTION, FS_BODY, 20.0, 30.0] {
                    let alto = ui.fonts(|f| f.row_height(&fuente(peso, tam)));
                    assert!(
                        (alto - tam * INTERLINEA).abs() <= 0.5,
                        "{peso:?} a {tam}: la fila mide {alto} y tenían que ser {}",
                        tam * INTERLINEA
                    );
                }
            }
        });
    }

    #[test]
    fn los_tres_pesos_son_tres_fuentes_distintas() {
        // Que las familias con nombre existan no dice que cada una pinte SU
        // peso: con los tres nombres apuntando al mismo fichero todo compila, no
        // hay pánico y la interfaz sigue teniendo un solo grosor — que es
        // exactamente el hallazgo que esto venía a cerrar.
        //
        // Un texto en un peso mayor es más ancho: se mide.
        con_fuentes(|ui| {
            let ancho = |peso: Peso| {
                ui.fonts(|f| {
                    f.layout_no_wrap(
                        "Configuración del equipo".into(),
                        fuente(peso, 20.0),
                        Color32::WHITE,
                    )
                    .size()
                    .x
                })
            };
            let (n, m, f) = (ancho(Peso::Normal), ancho(Peso::Medio), ancho(Peso::Fuerte));
            assert!(n < m && m < f, "anchos {n} / {m} / {f}: no son tres pesos crecientes");
        });
    }

    #[test]
    fn el_texto_queda_centrado_en_su_fila() {
        // EL HUECO VA REPARTIDO ARRIBA Y ABAJO. Sin `baseline_offset_factor`, los
        // 0,19 cuerpos de aire quedan todos debajo del texto y una etiqueta de una
        // línea sale 1,3 px alta dentro de su botón a 14 de cuerpo.
        //
        // Se mide DÓNDE CAE LA LÍNEA BASE, que egui deja en `pos.y` medida desde lo
        // alto de la fila: tiene que ser el ascendente más justo la mitad del
        // hueco, y no más.
        //
        // ── LAS MEDIDAS, DE LA FUENTE QUE PINTA ─────────────────────────────
        //
        // Estaban escritas a mano —1984/2048 de ascendente y 389/2048 de hueco, las
        // de Inter— y al pasar a Segoe UI la prueba falló sin que nada estuviera
        // mal: Segoe tiene 2210 y 143. Ahora se leen del fichero que pinta el peso
        // normal —Segoe si está en el disco, Inter si no—, con `ab_glyph`, que es
        // como las lee egui.
        //
        // ── MEDIO PÍXEL Y TRES CUERPOS, Y NO 0,75 Y UNO ─────────────────────
        //
        // La primera versión medía solo a 20 con 0,75 px de tolerancia, y el factor
        // estaba mal —egui lo aplicaba 1,21 veces—: a 20 la línea base caía en 22
        // en vez de en 21,27, a 0,73 px. Pasaba por dos centésimas. 30 es el cuerpo
        // donde el error de antes se ve de lejos: 33 contra 31,9.
        use ab_glyph::Font as _;
        let bytes = std::fs::read(SEGOE[0].1).unwrap_or_else(|_| INTER[0].1.to_vec());
        let f = ab_glyph::FontRef::try_from_slice(&bytes).expect("la fuente de la interfaz no se lee");
        let upm = f.units_per_em().expect("sin unidades por cuerpo");
        let (asc, desc) = (f.ascent_unscaled(), f.descent_unscaled());
        let hueco = (INTERLINEA * upm - (asc - desc)).round().max(0.0);
        // Y LO QUE SE SUBE PARA EL CÓDIGO EN LÍNEA, en cuerpos: ver
        // `subida_para_el_codigo`. Sin código que medir, cero.
        let mono = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\consola.ttf"))
            .ok();
        let sube = subida_para_el_codigo(&bytes, mono.as_deref()) * (asc - desc) / upm;
        // A 150 %, LA ESCALA DEL OPERADOR, Y UN PÍXEL FÍSICO DE JUEGO. egui redondea
        // a píxel el alto de la fila y la línea base; a escala 1 los dos redondeos
        // llegan a sumar 0,85 (a 14), y a 150 % no pasan de un píxel físico, 0,67.
        // El fallo que esta prueba cazó la primera vez se iba 1,1 a 30: sigue fuera.
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.5);
        apply(&ctx);
        let mut medir = Some(|ui: &egui::Ui| {
            for tam in [14.0_f32, 20.0, 30.0] {
                let galera = ui.fonts(|f| {
                    f.layout_no_wrap("x".into(), fuente(Peso::Normal, tam), Color32::WHITE)
                });
                let glifo = galera.rows[0].glyphs[0];
                let esperada = tam * (asc / upm + hueco / upm / 2.0 - sube);
                assert!(
                    (glifo.pos.y - esperada).abs() <= 1.0 / 1.5 + 0.01,
                    "a {tam}: la línea base cae en {} y tenía que caer en {esperada:.2}",
                    glifo.pos.y
                );
            }
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(m) = medir.take() {
                    m(ui);
                }
            });
        });
        assert!(medir.is_none(), "el fotograma no llegó a pintarse");
    }

    #[test]
    fn la_interfaz_se_pinta_en_segoe_ui_con_inter_justo_detras() {
        // La decisión del 22-nov-2026: Segoe UI en sus tres pesos, e Inter del
        // mismo peso detrás —para los glifos que Segoe no trae, y para pintarlo
        // todo si Segoe falta—. Sin Segoe en el disco, Inter va primera.
        let hay_segoe = SEGOE.iter().all(|(_, r)| std::path::Path::new(r).exists());
        con_fuentes(|ui| {
            ui.fonts(|f| {
                let d = f.lock().fonts.definitions().clone();
                for (peso, (segoe, inter)) in
                    [Peso::Normal, Peso::Medio, Peso::Fuerte].into_iter().zip(SEGOE.iter().zip(INTER.iter()))
                {
                    let cadena = &d.families[&familia(peso)];
                    if hay_segoe {
                        assert_eq!(cadena[0], segoe.0, "{peso:?} no se pinta en Segoe UI: {cadena:?}");
                        assert_eq!(cadena[1], inter.0, "{peso:?} no tiene Inter justo detrás: {cadena:?}");
                    } else {
                        assert_eq!(cadena[0], inter.0, "{peso:?} sin Segoe no cae a Inter: {cadena:?}");
                    }
                }
            })
        });
    }

    #[test]
    fn el_refuerzo_del_texto_solo_se_quita_en_el_tema_claro() {
        // En el claro, la cobertura tal cual; en los oscuros, el de serie de egui,
        // que es para lo que egui lo eligió.
        let _t = turno_del_tema();
        let previo = mode();
        for (m, esperado) in [
            (Mode::Light, Some(GAMMA_TEXTO_CLARO)),
            (Mode::Dark, None),
            (Mode::Blue, None),
        ] {
            set_mode(m);
            assert_eq!(gamma_del_texto(), esperado, "{m:?}");
        }
        set_mode(previo);
        assert!(GAMMA_TEXTO_CLARO > 0.55, "el claro vuelve a engordar el texto");
    }

    /// Las líneas base de un párrafo de Markdown pintado con el visor de Lucy:
    /// `(texto, y de la línea base)` de cada trozo de la primera fila.
    fn bases_del_markdown(md: &str, escala: f32) -> Vec<(String, f32)> {
        let ctx = egui::Context::default();
        // egui coloca cada línea base en un píxel FÍSICO: la escala decide con qué
        // resolución se mide.
        ctx.set_pixels_per_point(escala);
        apply(&ctx);
        let mut cache = egui_commonmark::CommonMarkCache::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 400.0))),
            ..Default::default()
        };
        let mut bases = Vec::new();
        for _ in 0..2 {
            bases.clear();
            let salida = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.scope(|ui| {
                        estilo_del_hilo(ui.style_mut());
                        egui_commonmark::CommonMarkViewer::new().show(ui, &mut cache, md);
                    });
                });
            });
            fn recorre(s: &egui::Shape, bases: &mut Vec<(String, f32)>) {
                match s {
                    egui::Shape::Text(t) => {
                        if let Some(g) = t.galley.rows.first().and_then(|r| r.glyphs.first()) {
                            bases.push((t.galley.text().to_string(), t.pos.y + g.pos.y));
                        }
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, bases)),
                    _ => {}
                }
            }
            for cs in &salida.shapes {
                recorre(&cs.shape, &mut bases);
            }
        }
        bases
    }

    #[test]
    fn el_codigo_en_linea_va_en_la_linea_base_del_texto() {
        // `tasklist` salía 2 px por encima de las palabras de al lado al pintar, y
        // 4,7 en la aplicación con su fondo: egui centra cada trozo por su fuente y
        // Segoe tiene mucho hueco arriba. Ver `subida_para_el_codigo`.
        //
        // CON LUPA: A ESCALA 8. egui coloca la línea base en un píxel físico, y a
        // 150 % —la escala del operador— eso es 0,67 lógicos: una subida medida en
        // la unidad equivocada, o con el descendente restado, se quedaba dentro y
        // la prueba pasaba con el fallo puesto (sus mutaciones sobrevivieron). A
        // escala 8 el píxel es 0,125.
        let bases = bases_del_markdown("Usa `tasklist` con los filtros", 8.0);
        let de = |t: &str| {
            bases
                .iter()
                .find(|(s, _)| s.trim() == t)
                .unwrap_or_else(|| panic!("no se pinta «{t}»: {bases:?}"))
                .1
        };
        let (codigo, texto) = (de("tasklist"), de("Usa"));
        assert!(
            (codigo - texto).abs() <= 1.0 / 8.0 + 0.001,
            "el código en línea cae en {codigo} y el texto en {texto}"
        );
    }

    #[test]
    fn el_hilo_se_lee_a_1_55_y_su_negrita_pesa() {
        // Lo que pedía el plan para el cuerpo del hilo y quedó pendiente de la
        // fase 1: interlínea 1,55, y una negrita que pese más que el texto —en
        // egui 0.29 `strong()` solo cambia el color—.
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut cache = egui_commonmark::CommonMarkCache::default();
        let mut alto_fila = 0.0;
        let mut familias: Vec<(String, egui::FontFamily)> = Vec::new();
        for _ in 0..2 {
            familias.clear();
            let salida = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    estilo_del_hilo(ui.style_mut());
                    egui_commonmark::CommonMarkViewer::new().show(ui, &mut cache, "Texto y **negrita** juntos.\n\n## Un título");
                });
            });
            fn recorre(s: &egui::Shape, f: &mut Vec<(String, egui::FontFamily)>, alto: &mut f32) {
                match s {
                    egui::Shape::Text(t) => {
                        if let Some(x) = t.galley.job.sections.first() {
                            f.push((t.galley.text().trim().to_string(), x.format.font_id.family.clone()));
                        }
                        if t.galley.text().starts_with("Texto") {
                            *alto = t.galley.rows[0].rect.height();
                        }
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, f, alto)),
                    _ => {}
                }
            }
            for cs in &salida.shapes {
                recorre(&cs.shape, &mut familias, &mut alto_fila);
            }
        }
        // CON EL NÚMERO DEL PLAN, no con la constante: comparar con
        // `INTERLINEA_HILO` dejaba pasar que alguien la bajara (su mutación
        // sobrevivió). Y más alta que una fila de la interfaz.
        const DEL_PLAN: f32 = 1.55;
        assert!(
            (alto_fila - FS_LECTURA * DEL_PLAN).abs() <= 1.0,
            "la fila del hilo mide {alto_fila} y el plan pide {}",
            FS_LECTURA * DEL_PLAN
        );
        assert!(alto_fila > FS_LECTURA * INTERLINEA + 1.0, "el hilo no tiene más aire que la interfaz");
        let de = |t: &str| familias.iter().find(|(s, _)| s == t).map(|(_, f)| f.clone());
        let fuerte = Some(egui::FontFamily::Name(FAMILIA_HILO_FUERTE.into()));
        assert_eq!(de("negrita"), fuerte, "la negrita no pesa: {familias:?}");
        assert_eq!(de("Un título"), fuerte, "el título no pesa: {familias:?}");
        assert_eq!(de("Texto y"), Some(egui::FontFamily::Name(FAMILIA_HILO.into())), "{familias:?}");
        // Y QUE LA FAMILIA FUERTE SEA EL SEMIBOLD, no el regular con otro nombre.
        let d = ctx.fonts(|f| f.lock().fonts.definitions().clone());
        let primera = |fam: &str| d.families[&egui::FontFamily::Name(fam.into())][0].clone();
        let hay_segoe = std::path::Path::new(SEGOE[1].1).exists();
        let (normal, semibold) = if hay_segoe { (SEGOE[0].0, SEGOE[1].0) } else { (INTER[0].0, INTER[1].0) };
        assert!(primera(FAMILIA_HILO).starts_with(normal), "el texto del hilo no es el peso normal");
        assert!(primera(FAMILIA_HILO_FUERTE).starts_with(semibold), "la negrita del hilo no es el Semibold");
    }

    #[test]
    fn el_codigo_no_se_sale_de_su_fila_caiga_donde_caiga_el_corte() {
        // Con `tasklist` ABRIENDO LÍNEA, egui lo pasaba de fila con la altura de su
        // fuente y no con la del texto: 3 px por encima de lo que le seguía. Ver
        // `estilo_del_hilo`. Se pinta el mismo párrafo en muchos anchos, para que
        // el corte caiga en sitios distintos, y en cada fila todas las líneas base
        // tienen que coincidir.
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(8.0);
        apply(&ctx);
        let mut cache = egui_commonmark::CommonMarkCache::default();
        let md = "Para ver los procesos en ejecución propongo ejecutar `tasklist` con los filtros \
                  de `Get-Service` y luego `Restart-Service -Name Spooler` si hace falta.";
        let mut con_codigo_al_principio = 0;
        for ancho in (260..=560).step_by(12) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(ancho as f32, 600.0))),
                ..Default::default()
            };
            let mut trozos: Vec<(String, f32, f32)> = Vec::new();
            for _ in 0..2 {
                trozos.clear();
                let salida = ctx.run(input.clone(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        estilo_del_hilo(ui.style_mut());
                        egui_commonmark::CommonMarkViewer::new().show(ui, &mut cache, md);
                    });
                });
                fn recorre(s: &egui::Shape, t: &mut Vec<(String, f32, f32)>) {
                    match s {
                        egui::Shape::Text(x) => {
                            for r in &x.galley.rows {
                                if let Some(g) = r.glyphs.first() {
                                    let txt: String = r.glyphs.iter().map(|g| g.chr).collect();
                                    t.push((txt, x.pos.x + g.pos.x, x.pos.y + g.pos.y));
                                }
                            }
                        }
                        egui::Shape::Vec(v) => v.iter().for_each(|s| recorre(s, t)),
                        _ => {}
                    }
                }
                for cs in &salida.shapes {
                    recorre(&cs.shape, &mut trozos);
                }
            }
            // Las filas: trozos cuyas líneas base están a menos de media fila.
            trozos.sort_by(|a, b| a.2.total_cmp(&b.2));
            let mut filas: Vec<Vec<&(String, f32, f32)>> = Vec::new();
            for t in &trozos {
                match filas.last_mut() {
                    Some(f) if (t.2 - f[0].2).abs() < FS_LECTURA * 0.6 => f.push(t),
                    _ => filas.push(vec![t]),
                }
            }
            for f in &filas {
                let primero = f.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if ["tasklist", "Get-Service", "Restart-Service -Name Spooler"].contains(&primero.0.trim()) {
                    con_codigo_al_principio += 1;
                }
                let (min, max) = f.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.2), b.max(t.2)));
                assert!(
                    max - min <= 1.0 / 8.0 + 0.001,
                    "a {ancho} px, una fila con las líneas base de {min} a {max}: {f:?}"
                );
            }
        }
        // Y QUE EL CASO QUE IMPORTA HAYA SALIDO: si ningún ancho deja código
        // abriendo línea, la prueba no ha medido nada.
        assert!(con_codigo_al_principio > 0, "en ningún ancho el código abrió una línea");
    }

    #[test]
    fn el_rotulo_va_en_minuscula_con_peso_y_sin_espaciado() {
        // LO CONTRARIO DE LO QUE ESTA PRUEBA DEFENDÍA, y a propósito: se llamaba
        // `el_rotulo_de_instrumento_va_en_versalitas_y_con_tracking`. Las
        // versalitas con espaciado eran el hallazgo C2 de la auditoría.
        let job = rotulo("Disco sistema", faint());
        assert_eq!(job.text, "Disco sistema", "el rótulo vuelve a gritar");
        let f = &job.sections[0].format;
        assert_eq!(f.extra_letter_spacing, 0.0, "vuelve el espaciado entre letras");
        // EL PESO ES LO QUE AHORA LO SEPARA DE SU DATO. Sin él, un rótulo en
        // minúscula y del mismo gris que el texto de al lado no es un rótulo.
        assert_eq!(f.font_id.family, familia(Peso::Medio), "el rótulo ha perdido el peso");
        assert_eq!(f.font_id.size, FS_FOOTNOTE);
        // Y sigue sin ser monoespaciada, que aquí significa salida de máquina.
        assert_ne!(f.font_id.family, egui::FontFamily::Monospace);
    }
}
