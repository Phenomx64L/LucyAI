//! Las salidas de comando que no caben en el hilo.
//!
//! ── EL FALLO QUE ESTO CIERRA ────────────────────────────────────────────────
//!
//! Una salida entra en la conversación como un turno, y la conversación tiene
//! tope (`turns::MAX_HISTORY_CHARS`). Con un volcado de 45.000 caracteres, ese
//! turno no cabía y se tiraba entero: al modelo le llegaba «su salida literal
//! está en el turno anterior» y no la salida. `turns::fit` aprendió después a
//! rescatarlo recortando por el centro, que evita lo peor — pero lo que quita
//! del centro se pierde: el marcador dice «faltan 30.000 caracteres» y no hay
//! dónde pedirlos.
//!
//! ── LO QUE HACE ─────────────────────────────────────────────────────────────
//!
//! Por encima de `LIMITE_SALIDA`, el texto COMPLETO se guarda en disco y al
//! hilo va:
//!
//! - la CABEZA y la COLA, en líneas enteras. PowerShell pone arriba lo que se
//!   listó y abajo el error y el resumen; quedarse con uno de los dos tira lo que
//!   hacía falta la mitad de las veces.
//! - una FICHA, sin modelo: cuántas líneas y caracteres había, cuáles se ven, y
//!   los números de línea donde aparece un error, un fallo, un acceso denegado o
//!   una excepción. Es lo que le dice al modelo adónde saltar.
//! - un PUNTERO: `readlines:RUTA|desde|cuántas`, la herramienta de solo lectura
//!   que ya existe, con la misma forma que usa `readfile` en sus recortes.
//!
//! ¿Y un resumen hecho por un modelo? No. Cuesta una llamada por salida, puede
//! perder justo la línea exacta del error, y quien sabe qué buscar es el modelo
//! del bucle, no uno anterior que no sabe para qué se pidió el comando.
//!
//! ── LO QUE NO PUEDE SER: UNA PUERTA TRASERA ─────────────────────────────────
//!
//! El fichero se escribe con el texto YA DEPURADO por `memories::scrub`, y la
//! depuración ocurre AQUÍ DENTRO, antes de tocar el disco: quien llama pasa la
//! salida cruda y no hay forma de guardarla sin depurar. Lo que devuelve
//! `readlines` después pasa por el guardrail como cualquier lectura. Y una salida
//! que el guardrail RETIENE no llega nunca a esta función: el shell la sustituye
//! por el motivo antes.

use std::path::{Path, PathBuf};

/// Por encima de esto, una salida no entra entera en el hilo.
///
/// Doce mil caracteres son unas ciento cincuenta líneas de tabla: de sobra para
/// lo que se lee de una vez, y lo bastante poco para que tres salidas y la
/// pregunta quepan en el presupuesto de la historia.
pub const LIMITE_SALIDA: usize = 12_000;

/// Lo que se le guarda a la ficha y al puntero dentro del límite. Lo demás se
/// reparte 15 a 7 entre cabeza y cola: los 7.500 y 3.500 de siempre con el
/// límite de las salidas. Lo que llega NUNCA pasa del límite, y hay pruebas que
/// lo fijan.
const FICHA_MAX: usize = 1_000;

/// Por debajo de esto no se recorta a menos: la ficha se comería lo que se
/// enseña.
pub const LIMITE_MINIMO: usize = 2_000;

/// Cuántos números de línea se citan en la ficha. Más serían una lista que el
/// modelo no va a recorrer; el resto se cuenta.
const MAX_MARCAS: usize = 20;

/// Cuántos días se guarda el texto completo. Una sesión restaurada después de
/// eso tiene el puntero, y `readlines` contesta que el fichero no está — que es
/// honesto y no rompe nada.
pub const DIAS: u64 = 7;

/// Las palabras que marcan una línea en la ficha. En los dos idiomas en que
/// escribe Windows aquí: «Access is denied» y «Acceso denegado» son la misma
/// línea para quien busca por qué falló algo.
const MARCAS: &[&str] = &[
    "error", "fail", "denied", "exception", "denegado", "excepción", "excepcion",
];

/// Lo que entra en el hilo por una salida.
#[derive(Debug, Clone, PartialEq)]
pub struct EnElHilo {
    /// El texto, ya depurado, y recortado si hacía falta.
    pub texto: String,
    /// Si se recortó. Quien avisa al modelo de dónde está la salida lo necesita
    /// para decírselo.
    pub recortada: bool,
    /// Dónde quedó el texto completo, si se recortó y se pudo guardar.
    pub ruta: Option<PathBuf>,
}

/// Dónde se guardan: `%LOCALAPPDATA%\Lucy\salidas`. El mismo sitio que usa el
/// resto de Lucy para lo que es de esta máquina y no viaja.
pub fn carpeta() -> Option<PathBuf> {
    // EN LAS PRUEBAS, NUNCA LA DEL OPERADOR. `turns::prepara` y los sub-agentes
    // guardan aquí sin que quien los prueba lo pida, y una prueba que deja
    // ficheros en %LOCALAPPDATA% ensucia la máquina en la que corre. Una sola
    // carpeta y no una por proceso: la poda de siete días la mantiene, y con el
    // número de proceso en el nombre cada pasada dejaba una nueva en %TEMP%.
    if cfg!(test) {
        return Some(std::env::temp_dir().join("lucy_salidas_pruebas"));
    }
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Lucy").join("salidas"))
}

/// Lo que entra en el hilo por la salida CRUDA de un comando.
///
/// `nombre` identifica la salida en el nombre del fichero —la pestaña y el
/// paso—; se le quita todo lo que no sea letra, número, guion o subrayado.
pub fn al_hilo(nombre: &str, cruda: &str) -> EnElHilo {
    recorta_a(nombre, cruda, LIMITE_SALIDA)
}

/// Igual, guardando en `dir`. Aparte para poder probarlo sin tocar la carpeta
/// del operador.
pub fn al_hilo_en(dir: &Path, nombre: &str, cruda: &str) -> EnElHilo {
    recorta_a_en(Some(dir), nombre, cruda, LIMITE_SALIDA)
}

/// Lo mismo con otro límite: el último turno, cuando no cabe en la ventana de
/// un modelo pequeño.
pub fn recorta_a(nombre: &str, cruda: &str, limite: usize) -> EnElHilo {
    recorta_a_en(carpeta().as_deref(), nombre, cruda, limite)
}

/// Igual, guardando en `dir`. Sin carpeta —un entorno sin LOCALAPPDATA— se
/// recorta igual, y la ficha dice que lo omitido no se puede pedir en vez de dar
/// un puntero falso.
pub fn recorta_a_en(dir: Option<&Path>, nombre: &str, cruda: &str, limite: usize) -> EnElHilo {
    // PRIMERO SE DEPURA. Todo lo de abajo —el disco incluido— trabaja sobre la
    // versión limpia.
    let depurada = crate::memories::scrub(cruda);
    if depurada.chars().count() <= limite {
        return EnElHilo { texto: depurada, recortada: false, ruta: None };
    }
    let ruta = dir.and_then(|d| guarda(d, nombre, &depurada).ok());
    // La poda va aquí y no en el mantenimiento programado: solo hay ficheros
    // cuando se guarda uno, así que barrer al guardar basta, y la carpeta es
    // entera de este módulo.
    if let Some(d) = dir {
        let _ = poda(d, DIAS);
    }
    EnElHilo { texto: para_el_hilo_con(&depurada, ruta.as_deref(), limite), recortada: true, ruta }
}

/// Escribe el texto completo y devuelve su ruta.
fn guarda(dir: &Path, nombre: &str, texto: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let limpio: String = nombre
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(60)
        .collect();
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    // SIN PISAR. El último turno se guarda siempre como `ultimo-turno`, y dos
    // pestañas que lo recorten en el mismo milisegundo escribían el mismo
    // fichero: el `readlines` de una llevaba al texto de la otra. `create_new`
    // falla si ya existe, y entonces se prueba con el siguiente sufijo.
    for n in 0.. {
        let ruta = if n == 0 {
            dir.join(format!("salida-{limpio}-{ms}.log"))
        } else {
            dir.join(format!("salida-{limpio}-{ms}-{n}.log"))
        };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&ruta) {
            Ok(mut f) => {
                std::io::Write::write_all(&mut f, texto.as_bytes())?;
                return Ok(ruta);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1_000 => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("el bucle devuelve o falla")
}

/// Borra lo guardado hace más de `dias`. Devuelve cuántos ficheros quitó.
///
/// Solo los `salida-*.log`: la carpeta es de este módulo, pero borrar por
/// nombre es lo que impide que un error de ruta se lleve otra cosa por delante.
pub fn poda(dir: &Path, dias: u64) -> usize {
    let Ok(entradas) = std::fs::read_dir(dir) else { return 0 };
    let limite = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(dias * 86_400))
        .unwrap_or(std::time::UNIX_EPOCH);
    let mut quitados = 0;
    for e in entradas.flatten() {
        let p = e.path();
        let nombre = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !(nombre.starts_with("salida-") && nombre.ends_with(".log")) {
            continue;
        }
        let viejo = e.metadata().and_then(|m| m.modified()).map(|t| t < limite).unwrap_or(false);
        if viejo && std::fs::remove_file(&p).is_ok() {
            quitados += 1;
        }
    }
    quitados
}

/// Cabeza, ficha con puntero, y cola, de un texto que no cabe.
///
/// Recorre el texto en vez de indexarlo: una salida puede tener cientos de miles
/// de líneas cortas, y un `Vec<&str>` con todas son megas de punteros para
/// enseñar ciento cincuenta.
pub fn para_el_hilo(texto: &str, ruta: Option<&Path>) -> String {
    para_el_hilo_con(texto, ruta, LIMITE_SALIDA)
}

/// Lo mismo, recortado a `limite`.
pub fn para_el_hilo_con(texto: &str, ruta: Option<&Path>, limite: usize) -> String {
    let cuerpo = limite.saturating_sub(FICHA_MAX);
    let cabeza_max = cuerpo * 15 / 22;
    let cola_max = cuerpo - cabeza_max;
    let total_lineas = texto.lines().count();
    let total_chars = texto.chars().count();

    // ── la cabeza, en líneas enteras ────────────────────────────────────────
    let mut cabeza = String::new();
    let mut hasta = 0usize; // líneas enseñadas arriba
    let mut en_cabeza = 0usize; // sin volver a contar la cabeza en cada línea
    for l in texto.lines() {
        let c = l.chars().count() + 1;
        if en_cabeza + c > cabeza_max {
            break;
        }
        cabeza.push_str(l);
        cabeza.push('\n');
        en_cabeza += c;
        hasta += 1;
    }
    // Una primera línea más larga que la cabeza entera —un JSON minificado— se
    // corta por caracteres: sin esto la cabeza saldría vacía.
    if hasta == 0 {
        cabeza = texto.chars().take(cabeza_max).collect();
        cabeza.push('\n');
        hasta = 1;
    }

    // ── la cola, en líneas enteras, sin solaparse con la cabeza ─────────────
    let mut cola: Vec<&str> = Vec::new();
    let mut usados = 0usize;
    for (i, l) in texto.lines().rev().enumerate() {
        let n = total_lineas - i; // número de línea, desde 1
        if n <= hasta {
            break;
        }
        let c = l.chars().count() + 1;
        if usados + c > cola_max {
            break;
        }
        cola.push(l);
        usados += c;
    }
    cola.reverse();
    let desde_cola = total_lineas - cola.len() + 1;

    // ── la ficha ─────────────────────────────────────────────────────────────
    let mut marcas: Vec<usize> = Vec::new();
    let mut otras = 0usize;
    for (i, l) in texto.lines().enumerate() {
        let bajo = l.to_lowercase();
        if MARCAS.iter().any(|m| bajo.contains(m)) {
            if marcas.len() < MAX_MARCAS {
                marcas.push(i + 1);
            } else {
                otras += 1;
            }
        }
    }
    let vistas = if cola.is_empty() {
        format!("aquí van las líneas 1–{hasta}")
    } else {
        format!("aquí van las líneas 1–{hasta} y {desde_cola}–{total_lineas}")
    };
    let errores = if marcas.is_empty() {
        "Ninguna línea menciona un error, un fallo, un acceso denegado ni una excepción.".to_string()
    } else {
        let lista: Vec<String> = marcas.iter().map(|n| n.to_string()).collect();
        let mas = if otras > 0 { format!(" (y {otras} más)") } else { String::new() };
        format!(
            "Líneas con error, fallo, acceso denegado o excepción: {}{mas}.",
            lista.join(", ")
        )
    };
    // EL PUNTERO VA SOLO EN SU LÍNEA. Pegado a la puntuación de la ficha
    // —`…|128|200…]`— un modelo que lo copia tal cual le pasa a `readlines`
    // «200…]» como número de líneas, que no se lee y cae al valor por defecto
    // sin decir nada.
    let puntero = match ruta {
        Some(r) => format!(
            "El texto completo está guardado. Para el resto:\nreadlines:{}|{}|200",
            r.display(),
            hasta + 1
        ),
        // SIN PUNTERO FALSO. Si no se pudo guardar, se dice, y se dice qué hacer.
        None => "No se pudo guardar el texto completo, así que lo omitido no se puede pedir: \
                 repite el comando filtrando (Select-String, Select-Object -First/-Last)."
            .to_string(),
    };
    let ficha = format!(
        "[…salida recortada: {total_lineas} líneas y {total_chars} caracteres; {vistas}.\n\
         {errores}\n{puntero}\n…]"
    );

    if cola.is_empty() {
        format!("{cabeza}\n{ficha}")
    } else {
        format!("{cabeza}\n{ficha}\n\n{}", cola.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lucy_salidas_{nombre}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn volcado(lineas: usize) -> String {
        (1..=lineas).map(|i| format!("2026-09-21 08:{:02} linea {i:05} del volcado\n", i % 60)).collect()
    }

    #[test]
    fn una_salida_corta_ni_se_toca_ni_se_guarda() {
        // Lo normal es que quepa, y entonces no puede cambiar nada: ni el texto
        // ni el disco.
        let d = tmp("corta");
        let r = al_hilo_en(&d, "t1-p1", "Status   Name\n------   ----\nRunning  Spooler\n");
        assert!(!r.recortada && r.ruta.is_none());
        assert!(r.texto.contains("Running  Spooler"));
        assert!(!d.exists(), "se creo la carpeta por una salida que cabia");
    }

    #[test]
    fn el_final_de_la_salida_llega() {
        // PowerShell pone el error y el resumen ABAJO. Un recorte solo por
        // cabeza —el de `readfile`— los tira siempre.
        let d = tmp("final");
        let mut t = volcado(3_000);
        t.push_str("ERROR FINAL: el servicio no arranco\n");
        let r = al_hilo_en(&d, "t1-p2", &t);
        let _ = std::fs::remove_dir_all(&d);
        assert!(r.recortada);
        assert!(r.texto.contains("ERROR FINAL"), "la cola no llega");
        assert!(r.texto.contains("linea 00001"), "la cabeza no llega");
    }

    #[test]
    fn lo_que_llega_al_hilo_nunca_pasa_del_limite() {
        // Si el recorte se pasara, el tope sería decorativo — que es de lo que
        // venimos. Líneas cortas, largas, una sola gigante, y muchas con error
        // para inflar la ficha.
        let d = tmp("limite");
        let casos = [
            volcado(20_000),
            "x".repeat(200_000),
            (0..5_000).map(|i| format!("Error {i}: Access is denied {}\n", "z".repeat(40))).collect(),
            (0..400).map(|_| format!("{}\n", "y".repeat(600))).collect(),
        ];
        for (i, c) in casos.iter().enumerate() {
            let r = al_hilo_en(&d, &format!("caso{i}"), c);
            let n = r.texto.chars().count();
            assert!(n <= LIMITE_SALIDA, "caso {i}: {n} caracteres");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn depura_antes_de_tocar_el_disco() {
        // El fichero no puede ser una puerta trasera para lo que el depurado
        // quita del hilo: ni el hilo ni el fichero pueden llevar la contraseña.
        let d = tmp("depura");
        let mut t = volcado(2_000);
        t.push_str("Server=db01;User Id=sa;Password=hunter2;\n");
        t.push_str(&volcado(2_000));
        let r = al_hilo_en(&d, "t1-p3", &t);
        let ruta = r.ruta.clone().expect("no se guardo");
        let en_disco = std::fs::read_to_string(&ruta).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert!(!r.texto.contains("hunter2"), "el hilo lleva la contraseña");
        assert!(!en_disco.contains("hunter2"), "el FICHERO lleva la contraseña");
        assert!(en_disco.contains("Password=[REDACTADO]"), "se ha perdido el resto de la linea");
    }

    #[test]
    fn el_puntero_lleva_a_lo_que_se_omitio() {
        // El puntero no vale nada si no funciona: seguirlo tiene que traer la
        // primera línea que la cabeza no enseñó, y no otra.
        let d = tmp("puntero");
        let r = al_hilo_en(&d, "t1-p4", &volcado(5_000));
        let marca = "readlines:";
        let i = r.texto.find(marca).expect("no hay puntero") + marca.len();
        let resto = &r.texto[i..];
        let arg = &resto[..resto.find('\n').unwrap_or(resto.len())];
        // Y la línea del puntero no lleva nada detrás que se pueda copiar con él.
        assert!(!arg.contains('…') && !arg.contains(']'), "el puntero lleva puntuacion: {arg:?}");
        let desde: usize = arg.split('|').nth(1).unwrap().parse().unwrap();
        let leido = crate::tools::run("readlines", arg.trim()).expect("readlines no despacha");
        let _ = std::fs::remove_dir_all(&d);
        assert!(leido.ok, "{}", leido.body);
        assert!(
            leido.body.contains(&format!("linea {desde:05}")),
            "el puntero no apunta a la primera linea omitida ({desde}): {}",
            leido.body.chars().take(200).collect::<String>()
        );
        assert!(
            !r.texto.contains(&format!("linea {desde:05}")),
            "la linea a la que apunta ya estaba en la cabeza"
        );
    }

    #[test]
    fn la_ficha_dice_donde_estan_los_errores() {
        // Es lo que le dice al modelo adónde saltar sin leerse todo.
        let d = tmp("ficha");
        let t: String = (1..=4_000)
            .map(|i| match i {
                12 => "Get-Service : Access is denied\n".to_string(),
                2_981 => "Acceso denegado a la ruta C:\\Windows\\Temp\n".to_string(),
                _ => format!("linea normal {i}\n"),
            })
            .collect();
        let r = al_hilo_en(&d, "t1-p5", &t);
        let _ = std::fs::remove_dir_all(&d);
        assert!(r.texto.contains("12, 2981"), "la ficha no cita las lineas: {}", ficha(&r.texto));
        assert!(r.texto.contains("4000 líneas"), "{}", ficha(&r.texto));
    }

    fn ficha(t: &str) -> &str {
        let i = t.find("[…salida recortada").unwrap_or(0);
        &t[i..(i + 400).min(t.len())]
    }

    #[test]
    fn una_salida_enorme_no_se_lleva_la_orden() {
        // La forma exacta en que llega al modelo: la orden, la respuesta con el
        // comando, la salida y el turno que apunta a ella. Con la salida entera
        // —45.000 caracteres— `fit` la rescataba recortada y la orden ya no
        // cabía; con lo que manda este módulo cabe todo, y el puntero llega.
        use crate::turns::{fit, Turn, MAX_HISTORY_CHARS};
        let d = tmp("orden");
        let r = al_hilo_en(&d, "t1-p6", &"L".repeat(120).repeat(375).replace("LLLL", "LLL\n"));
        let h = vec![
            Turn::user("¿por qué no arranca el servicio de colas en SRV-04?"),
            Turn::assistant("<EXECUTE>Get-WinEvent -LogName System</EXECUTE>"),
            Turn::user(format!("[salida del comando `Get-WinEvent` · correcto]\n{}", r.texto)),
            Turn::user("He ejecutado el comando. Su salida literal está en el turno anterior, recortada."),
        ];
        let v = fit("sistema", &h, MAX_HISTORY_CHARS);
        let _ = std::fs::remove_dir_all(&d);
        let todo: String = v.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join("\n");
        assert!(todo.contains("SRV-04"), "la orden no llega");
        assert!(todo.contains("readlines:"), "el puntero no llega");
        assert!(!todo.contains("recortado para que quepa"), "tuvo que actuar el rescate de fit");
    }

    #[test]
    fn un_ultimo_turno_mayor_que_la_ventana_se_recorta_con_puntero() {
        // Un adjunto de unos 200.000 caracteres para un modelo de 16K. `fit`
        // manda el último turno entero, así que si no se recorta ANTES no cabe:
        // en la nube, un 400.
        let d = tmp("ultimo");
        let m = crate::turns::Medidas::para(Some(16_384), 8_610);
        let r = recorta_a_en(Some(&d), "ultimo", &volcado(4_900), m.ultimo);
        // Y uno que cabría como salida —8.200 caracteres, menos de
        // `LIMITE_SALIDA`— pero no en esta ventana. Es el que se colaba si el
        // límite de las salidas se usaba para decidir si recortar.
        let medio = recorta_a_en(Some(&d), "ultimo", &volcado(200), m.ultimo);
        let _ = std::fs::remove_dir_all(&d);
        assert!(r.recortada);
        assert!(r.texto.chars().count() <= m.ultimo, "{} > {}", r.texto.chars().count(), m.ultimo);
        assert!(r.texto.contains("readlines:"), "no deja como pedir el resto");
        assert!(r.texto.contains("linea 00001"), "se pierde el principio, que es lo que se tecleo");
        assert!(medio.recortada, "8.200 caracteres pasan enteros a una ventana de {}", m.ultimo);
        assert!(medio.texto.chars().count() <= m.ultimo);
    }

    #[test]
    fn dos_guardados_en_el_mismo_milisegundo_no_se_pisan() {
        // Cincuenta seguidos con el mismo nombre caen varios por milisegundo.
        // Cada puntero tiene que llevar a SU texto.
        let d = tmp("pisar");
        let rutas: Vec<PathBuf> = (0..50).map(|i| guarda(&d, "ultimo-turno", &format!("texto {i}")).unwrap()).collect();
        for (i, r) in rutas.iter().enumerate() {
            assert_eq!(std::fs::read_to_string(r).unwrap(), format!("texto {i}"), "{r:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn las_pruebas_no_escriben_en_la_carpeta_del_operador() {
        // `turns::prepara` y los sub-agentes guardan por `carpeta()` sin que la
        // prueba lo pida. Sin el desvío, cada pasada dejaba ficheros en el
        // %LOCALAPPDATA% de quien la corre.
        let c = carpeta().expect("sin carpeta");
        assert!(c.starts_with(std::env::temp_dir()), "{c:?}");
    }

    #[test]
    fn a_cualquier_limite_lo_que_sale_cabe() {
        // Con la ruta de verdad —la de la carpeta temporal es más larga que la
        // de LOCALAPPDATA— y con una marca por línea, que es la ficha más larga.
        let d = tmp("limites_con_un_nombre_largo_para_que_la_ruta_pese");
        let t: String = (1..=20_000).map(|i| format!("error {i:05} en el paso\n")).collect();
        for limite in [LIMITE_MINIMO, 2_500, 3_000, 8_000, LIMITE_SALIDA, 40_000] {
            let r = recorta_a_en(Some(&d), &"n".repeat(60), &t, limite);
            assert!(r.ruta.is_some());
            assert!(r.texto.chars().count() <= limite, "{limite}: {}", r.texto.chars().count());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn con_el_limite_de_las_salidas_se_reparte_como_siempre() {
        // Generalizar el límite no puede mover lo que ya llegaba: 7.500 de
        // cabeza y 3.500 de cola. Con líneas de 41 caracteres son las 182
        // primeras y las 85 últimas — mirado en lo que sale, no recalculando la
        // fórmula aquí, que cambiaría junto con la de producción.
        let t = para_el_hilo(&volcado(3_000), None);
        assert!(t.contains("aquí van las líneas 1–182 y 2916–3000"), "{}", &t[7_300..7_700]);
    }

    #[test]
    fn sin_disco_no_promete_un_puntero() {
        // Un puntero a un fichero que no existe es peor que ninguno: el modelo
        // lo sigue, falla, y no sabe si lo pidió mal.
        let t = para_el_hilo(&volcado(5_000), None);
        assert!(!t.contains("readlines:"), "promete un fichero que no hay");
        assert!(t.contains("no se puede pedir"), "no dice que lo omitido se ha perdido");
    }

    #[test]
    fn la_poda_solo_se_lleva_lo_viejo_y_lo_suyo() {
        let d = tmp("poda");
        std::fs::create_dir_all(&d).unwrap();
        let viejo = d.join("salida-a-1.log");
        let nuevo = d.join("salida-b-2.log");
        let ajeno = d.join("notas.txt");
        for p in [&viejo, &nuevo, &ajeno] {
            std::fs::write(p, "x").unwrap();
        }
        let hace_un_mes = std::time::SystemTime::now() - std::time::Duration::from_secs(30 * 86_400);
        for p in [&viejo, &ajeno] {
            std::fs::File::options().write(true).open(p).unwrap().set_modified(hace_un_mes).unwrap();
        }
        let n = poda(&d, DIAS);
        let quedan = (viejo.exists(), nuevo.exists(), ajeno.exists());
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(n, 1);
        assert_eq!(quedan, (false, true, true), "(viejo, nuevo, ajeno)");
    }
}
