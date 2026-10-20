//! Lo que el marco del sistema daba y `with_decorations(false)` se llevó.
//!
//! ── LO QUE ESTO ARREGLA ──────────────────────────────────────────────────────
//!
//! Contado por quien lo sufrió: «el marco de la ventana es muy cuadrada y rompe
//! mucho la estética». Y no era una impresión: una ventana sin decoraciones en
//! Windows es un RECTÁNGULO EXACTO, con las cuatro esquinas a noventa grados y
//! sin una sombra que la despegue del escritorio.
//!
//! Windows 11 redondea las esquinas de las ventanas por su cuenta, sí — pero lo
//! hace sobre el marco que dibuja el sistema, y aquí ese marco no existe. La
//! cabecera de Lucy ES la barra de título, que es lo correcto y lo que hace que
//! no haya dos cabeceras de distinto color una encima de otra. El precio, que
//! nadie había pagado hasta ahora, es que todo lo que el marco traía hay que
//! reponerlo: los botones, el arrastre, el redimensionado —eso ya estaba— y
//! esto, que es la FORMA de la ventana.
//!
//! ── POR QUÉ A MANO Y NO CON EL CRATE `windows` ───────────────────────────────
//!
//! Son dos funciones de `dwmapi.dll`. El crate `windows` son cientos de megas de
//! metadatos y varios minutos de compilación para poder escribir esas dos
//! declaraciones, que aquí ocupan seis líneas. Es el mismo razonamiento que ya
//! hay escrito en `theme::os_prefers_light`, que lee el tema del sistema con
//! `reg.exe` en vez de arrastrar `winreg` por una consulta.
//!
//! ── LO QUE PASA EN UN WINDOWS QUE NO SEA EL 11 ───────────────────────────────
//!
//! Nada. `DwmSetWindowAttribute` devuelve un error para un atributo que no
//! conoce, y ese error se descarta a propósito: en Windows 10 la ventana se
//! queda cuadrada, que es exactamente como está hoy. Una función decorativa no
//! puede impedir que la aplicación arranque, y menos por una versión del sistema
//! que quien la ejecuta no eligió.

#![cfg(windows)]

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// `DWMWA_WINDOW_CORNER_PREFERENCE`. Windows 11 (compilación 22000) en adelante.
const ESQUINAS: u32 = 33;
/// `DWMWCP_ROUND` — el redondeo grande, el de una ventana de aplicación.
///
/// Y NO `DWMWCP_ROUNDSMALL`, que es el de un menú contextual o un desplegable.
/// Una ventana principal con el radio de un menú se lee como un menú enorme.
const REDONDEO_GRANDE: u32 = 2;

/// `DWMWA_SYSTEMBACKDROP_TYPE`. Windows 11 22H2 (compilación 22621) en adelante.
const FONDO: u32 = 38;
/// `DWMSBT_NONE` — sin material translúcido detrás.
const FONDO_NINGUNO: u32 = 1;
/// `DWMSBT_MAINWINDOW`: el material Mica, el de las ventanas de la propia Windows.
///
/// Y no `DWMSBT_TRANSIENTWINDOW` (3, el acrílico), que es el de los menús y los
/// desplegables: tiñe más y desenfoca más porque está pensado para algo que tapa el
/// contenido un segundo, no para la ventana donde se trabaja una hora.
const FONDO_PRINCIPAL: u32 = 2;

/// `DWM_BLURBEHIND`. Lo que enciende el alfa por píxel de una ventana.
///
/// Los cuatro campos en este orden y con estos tamaños; `BOOL` de Windows es un
/// entero de 32 bits, no un `bool` de Rust.
#[repr(C)]
struct Desenfoque {
    banderas: u32,
    activo: i32,
    region: isize,
    al_maximizar: i32,
}

/// `DWM_BB_ENABLE | DWM_BB_BLURREGION`: se dice que se enciende Y que la región la
/// ponemos nosotros. Sin la segunda, el DWM usa toda la ventana y desenfoca él.
const DESENFOQUE_BANDERAS: u32 = 0x1 | 0x2;

/// `MARGINS`. Los cuatro campos los lee WINDOWS, no este código: sin `repr(C)`
/// Rust puede reordenarlos, y sin el permiso clippy avisa de que nadie los lee.
#[repr(C)]
#[allow(dead_code)]
struct Margenes {
    izquierda: i32,
    derecha: i32,
    arriba: i32,
    abajo: i32,
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: isize,
        atributo: u32,
        valor: *const std::ffi::c_void,
        tamano: u32,
    ) -> i32;

    fn DwmExtendFrameIntoClientArea(hwnd: isize, margenes: *const Margenes) -> i32;
    fn DwmEnableBlurBehindWindow(hwnd: isize, bb: *const Desenfoque) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRectRgn(izq: i32, arriba: i32, der: i32, abajo: i32) -> isize;
    fn DeleteObject(o: isize) -> i32;
}

/// El `HWND` de la ventana, si es que hay uno.
///
/// `Result` y no `unwrap`: en una compilación cruzada o bajo un backend que no
/// sea Win32 esto no existe, y quedarse sin arrancar por no poder redondear una
/// esquina sería un mal negocio.
fn hwnd_de(w: &impl HasWindowHandle) -> Option<isize> {
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// El `HWND` de la ventana, guardado al crearla.
///
/// ── POR QUÉ NO SE VUELVE A PREGUNTAR ────────────────────────────────────────
///
/// `redondea` lo consigue del `CreationContext` —las esquinas redondeadas salen,
/// así que ahí funciona—, pero el material hay que pedirlo DESPUÉS, cuando el
/// operador mueve el interruptor, y entonces lo único que hay a mano es
/// `eframe::Frame`, que es otro tipo. Si ése no da un handle de Win32, el
/// `let … else { return }` se calla y no pasa nada: el interruptor se mueve, la
/// ventana no cambia, y no hay forma de saber por qué.
///
/// Guardado una vez, el material no depende de quién pregunte.
static VENTANA: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Le pide a Windows que redondee las esquinas y devuelva la sombra.
///
/// Se llama UNA VEZ, al crear la ventana. Los dos atributos son propiedades de
/// la ventana y el gestor de escritorio los conserva: repetirlo en cada
/// fotograma serían dos llamadas al sistema sesenta veces por segundo para
/// contestar lo mismo.
pub fn redondea(w: &impl HasWindowHandle) {
    let Some(hwnd) = hwnd_de(w) else { return };
    VENTANA.store(hwnd, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        // ── Las esquinas ─────────────────────────────────────────────────────
        let v = REDONDEO_GRANDE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            ESQUINAS,
            std::ptr::addr_of!(v).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        // ── La sombra ────────────────────────────────────────────────────────
        //
        // UNA VENTANA SIN MARCO NO PROYECTA SOMBRA, y sin ella Lucy no se
        // despega del escritorio: sobre un fondo oscuro, la ventana en tema
        // oscuro se funde con lo que tenga detrás y el borde deja de saberse
        // dónde está. La sombra no es adorno; es lo que dice dónde acaba la
        // ventana.
        //
        // UN PÍXEL Y NO CERO. `DwmExtendFrameIntoClientArea` con todo a cero
        // significa «no extiendas nada» y no hace nada; con un margen, el
        // gestor de escritorio vuelve a tratar la ventana como una ventana con
        // marco a efectos de composición —sombra incluida— aunque el marco no se
        // dibuje. Un píxel es lo mínimo que lo consigue y lo que menos se ve.
        //
        // El margen lo pide `fondo`, porque cambia con el cristal: ver allí.
    }
    // ── Y LO QUE HAYA DETRÁS ────────────────────────────────────────────────
    //
    // Mica y Acrílico exigen que la ventana sea transparente para que se vea el
    // material, y Lucy pintaba un lienzo opaco: encenderlos así era pagar el
    // trabajo de composición para que no se viera nada. Ahora el lienzo sabe
    // volverse translúcido —ver `theme::lienzo`— así que el material se pide
    // cuando esa vista previa está encendida, y se quita cuando no.
    fondo(w, crate::theme::cristal());
}

/// Deja una línea en `%TEMP%\lucy-cristal.log`.
///
/// A UN FICHERO Y NO A LA SALIDA DE ERROR: el binario se compila con
/// `windows_subsystem = "windows"`, o sea sin consola, y lo que escriba por ahí no
/// lo lee nadie. Es la misma clase de fallo que esto viene a diagnosticar.
fn apunta(linea: String) {
    use std::io::Write;
    let p = std::env::temp_dir().join("lucy-cristal.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = writeln!(f, "{linea}");
    }
}

/// Le pide a Windows el material de fondo, o le dice que ninguno.
///
/// APARTE DE `redondea` Y NO DENTRO, porque esto SÍ cambia en caliente: el
/// operador enciende la vista previa y la ventana tiene que cambiar sin reiniciar.
/// Las esquinas y la sombra se piden una vez; esto, cada vez que el interruptor se
/// mueve.
///
/// Se pide `NONE` explícitamente en vez de dejar el `AUTO` de fábrica porque `AUTO`
/// deja que el sistema decida, y esa decisión ha cambiado entre versiones de Windows
/// 11. Un aspecto que depende de la compilación del sistema no se puede probar.
/// ── Y EL MARGEN DEL MARCO VA AQUÍ, QUE ES LO QUE FALTABA ────────────────────
///
/// El material de fondo **se pinta en el marco**, no en el área de cliente. Con el
/// margen de un píxel que Lucy pedía para recuperar la sombra, Mica se encendía y
/// se veía en una banda de un píxel: desde fuera, exactamente lo mismo que no
/// encenderla. Era el fallo del primer intento, y el comentario que estaba aquí al
/// lado ya lo decía sin querer.
///
/// `-1` en los cuatro extiende el marco a TODA el área de cliente, que es la receta
/// documentada para el cristal. Ese mismo comentario avisaba de que sobre un lienzo
/// OPACO eso deja un borde claro alrededor del contenido — cierto, y por eso el `-1`
/// solo se pide con el cristal encendido: al apagarlo se vuelve al píxel, que es lo
/// mínimo que le devuelve la sombra a una ventana sin marco.
pub fn fondo(w: &impl HasWindowHandle, cristal: bool) {
    // El de la creación primero, y el del llamante como respaldo: ver `VENTANA`.
    let guardado = VENTANA.load(std::sync::atomic::Ordering::Relaxed);
    let hwnd = if guardado != 0 {
        guardado
    } else {
        hwnd_de(w).unwrap_or(0)
    };
    if hwnd == 0 {
        apunta("no hay HWND: el material no se puede pedir".into());
        return;
    }
    let f = if cristal {
        FONDO_PRINCIPAL
    } else {
        FONDO_NINGUNO
    };
    let m = if cristal {
        Margenes {
            izquierda: -1,
            derecha: -1,
            arriba: -1,
            abajo: -1,
        }
    } else {
        Margenes {
            izquierda: 1,
            derecha: 1,
            arriba: 1,
            abajo: 1,
        }
    };
    unsafe {
        let a = DwmSetWindowAttribute(
            hwnd,
            FONDO,
            std::ptr::addr_of!(f).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let b = DwmExtendFrameIntoClientArea(hwnd, &m);
        // ── Y EL ALFA POR PÍXEL, QUE ES LO QUE FALTABA ──────────────────────
        //
        // En Windows una ventana de OpenGL se compone OPACA aunque su framebuffer
        // tenga canal alfa: `with_transparent(true)` basta en Linux y en macOS, y
        // aquí no. Medido: el gestor de escritorio aceptaba las dos llamadas de
        // arriba —las dos con `S_OK`— y la ventana seguía sin dejar pasar nada.
        //
        // LA REGIÓN VA VACÍA, que es el truco entero. `CreateRectRgn(0,0,-1,-1)` es
        // un rectángulo imposible, o sea ninguna región: así no se desenfoca nada
        // —el desenfoque lo pone Mica, que para eso se pide— y lo único que se
        // consigue es que el DWM respete el alfa que pintamos.
        let region = CreateRectRgn(0, 0, -1, -1);
        let bb = Desenfoque {
            banderas: DESENFOQUE_BANDERAS,
            activo: i32::from(cristal),
            region,
            al_maximizar: 0,
        };
        let c = DwmEnableBlurBehindWindow(hwnd, &bb);
        // La región es un objeto de GDI y el DWM se queda una copia: la nuestra se
        // suelta o se filtra un objeto por cada vez que se toca el interruptor.
        let _ = DeleteObject(region);
        // SE DEJA ESCRITO, y no es depuración olvidada: un atributo del gestor de
        // escritorio que falla no rompe nada ni pinta nada, así que sin esto la
        // única señal de que algo va mal es que el operador mire la ventana y vea
        // lo de siempre. Es exactamente lo que pasó.
        apunta(format!(
            "hwnd={hwnd:#x} material={} backdrop={a:#x} marco={b:#x} alfa={c:#x}",
            if cristal { "mica" } else { "ninguno" }
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_atributos_son_los_que_documenta_windows() {
        // Los números no se pueden deducir leyendo el código: son constantes de
        // `dwmapi.h` y un dígito cambiado no da error —`DwmSetWindowAttribute`
        // devuelve un fallo que aquí se descarta— sino que no hace nada. Esto no
        // los comprueba contra Windows; los deja escritos al lado de su nombre
        // para que la próxima persona no tenga que ir a buscarlos.
        assert_eq!(ESQUINAS, 33, "DWMWA_WINDOW_CORNER_PREFERENCE");
        assert_eq!(REDONDEO_GRANDE, 2, "DWMWCP_ROUND");
        assert_eq!(FONDO, 38, "DWMWA_SYSTEMBACKDROP_TYPE");
        assert_eq!(FONDO_NINGUNO, 1, "DWMSBT_NONE");
    }

    #[test]
    fn los_margenes_van_en_el_orden_de_win32() {
        // `MARGINS` es izquierda, DERECHA, arriba, abajo — y no el orden de las
        // agujas del reloj que uno escribiría de memoria. Con los campos
        // cruzados la estructura sigue midiendo dieciséis bytes y la llamada
        // sigue devolviendo éxito: el fallo no se ve hasta que alguien mira la
        // sombra de cerca.
        let m = Margenes { izquierda: 1, derecha: 2, arriba: 3, abajo: 4 };
        let bytes: [i32; 4] =
            unsafe { std::mem::transmute_copy::<Margenes, [i32; 4]>(&m) };
        assert_eq!(bytes, [1, 2, 3, 4], "el orden de MARGINS no es el de Win32");
        assert_eq!(std::mem::size_of::<Margenes>(), 16);
    }
}
