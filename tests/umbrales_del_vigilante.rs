//! Que el vigilante avise con los umbrales del operador, y no con los de fábrica.
//!
//! EL FALLO QUE ESTA PRUEBA CIERRA no se veía por ninguna parte. La tabla de
//! umbrales se lee con `WHERE host_id = ?1` y `thresholds::de` cae a los valores
//! de fábrica cuando no encuentra fila, así que escribir con una clave y leer con
//! otra NO FALLA: devuelve unos umbrales perfectamente válidos que no son los que
//! el operador puso.
//!
//! Y eso es lo que pasaba. Tres literales sueltos en tres ficheros:
//!
//! ```text
//!   vista_config.rs   guarda("local", …)     ← el panel, el único que escribe
//!   main.rs           de("local")            ← el Dashboard: obedecía
//!   watch.rs          de("")                 ← el vigilante: no obedecía
//! ```
//!
//! El operador bajaba el corte del disco al 70 %, veía la tarjeta ponerse ámbar
//! —esa lee «local»— y la notificación seguía saltando en el 85 de fábrica. La
//! pantalla decía una cosa y el aviso otra.
//!
//! Lo irónico es que `thresholds` existe precisamente para eso: su cabecera
//! cuenta que había TRES ESCALAS para el mismo dato en la misma pantalla. Con
//! este desajuste volvían a ser dos.
//!
//! Se prueba por COMPORTAMIENTO y no comparando constantes: que dos literales
//! sean iguales no dice nada el día que alguien añada un tercer sitio. Lo que
//! esto fija es que guardar un umbral cambia lo que el vigilante decide.

use std::path::PathBuf;

static TURNO: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn turno() -> std::sync::MutexGuard<'static, ()> {
    TURNO.lock().unwrap_or_else(|e| e.into_inner())
}

fn con_base() {
    // `watch::pasada` termina en `notify::envia`, y con la foto inventada de
    // abajo eso era un «Disco C:\ casi lleno» falso en el centro de
    // notificaciones del operador cada vez que corría esta prueba.
    lucy_core::notify::sin_globos();
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let d: PathBuf = std::env::temp_dir().join(format!(
            "lucy-umbrales-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|x| x.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&d).unwrap();
        let _ = lucy_core::schema::init_or_create(&d.join("lucy.db"));
    });
}

/// Una foto del sistema con el disco al `pct` por ciento y todo lo demás en calma.
///
/// CPU y memoria bajas a propósito: lo que se mide aquí es el disco, y un síntoma
/// de CPU colándose en la lista haría pasar la prueba por el motivo equivocado.
fn con_disco_al(pct: f32) -> lucy_core::system::SysSnapshot {
    const TOTAL: u64 = 1_000_000_000_000;
    lucy_core::system::SysSnapshot {
        host: "PRUEBA".into(),
        os: "Windows".into(),
        kernel: String::new(),
        cpu_brand: String::new(),
        cpu_pct: 5.0,
        cpu_medida: true,
        per_core: vec![5.0],
        mem_used: 2_000_000_000,
        mem_total: 16_000_000_000,
        swap_used: 0,
        swap_total: 0,
        uptime_secs: 3_600,
        cores: 1,
        nucleos_fisicos: 1,
        cpu_mhz: 0,
        disks: vec![lucy_core::system::DiskInfo {
            name: "Sistema".into(),
            mount: "C:\\".into(),
            total: TOTAL,
            avail: TOTAL - (TOTAL as f64 * (pct as f64 / 100.0)) as u64,
            soporte: lucy_core::system::Soporte::Ssd,
            fs: "NTFS".into(),
            extraible: false,
        }],
    }
}

fn habla_del_disco(ds: &[lucy_core::watch::Decision]) -> bool {
    ds.iter().any(|d| match d {
        lucy_core::watch::Decision::Avisa(s, _) => s.clave.contains("disco"),
        lucy_core::watch::Decision::Calla(_) => false,
    })
}

#[test]
fn bajar_el_umbral_en_el_panel_cambia_lo_que_avisa_el_vigilante() {
    let _t = turno();
    con_base();

    // Un disco al 75 %. Con los cortes de fábrica —aviso en 80— esto se calla.
    let foto = con_disco_al(75.0);

    let de_fabrica = lucy_core::thresholds::Umbrales::default();
    lucy_core::thresholds::guarda(lucy_core::thresholds::LOCAL, &de_fabrica)
        .expect("guardar los de fábrica");
    lucy_core::watch::olvida_la_sesion();
    assert!(
        !habla_del_disco(&lucy_core::watch::pasada(&foto, None, 1_000)),
        "con el corte en {} un disco al 75 % no es noticia",
        de_fabrica.disco_aviso
    );

    // El operador baja el corte a 70, que es lo que hace el panel de ajustes.
    let suyos = lucy_core::thresholds::Umbrales { disco_aviso: 70.0, ..de_fabrica };
    lucy_core::thresholds::guarda(lucy_core::thresholds::LOCAL, &suyos)
        .expect("guardar los del operador");
    lucy_core::watch::olvida_la_sesion();

    // AQUÍ ES DONDE SE CAÍA. Antes, `pasada` leía la cadena vacía, no encontraba
    // fila, y seguía usando el 80 de fábrica: el mismo silencio que arriba.
    assert!(
        habla_del_disco(&lucy_core::watch::pasada(&foto, None, 2_000)),
        "el vigilante ignoró el umbral que el operador acababa de guardar"
    );
}

/// Las filas del disco que hay en la bandeja.
fn filas_del_disco() -> Vec<lucy_core::notify::Registrado> {
    lucy_core::notify::sin_ver(50).into_iter().filter(|r| r.clave.contains("disco")).collect()
}

fn vacia_la_bandeja() {
    // La tabla la crea `notify` al usarla, no el esquema: sin esto, corrida
    // sola, la prueba caía aquí, y una mutación de `manda_con` parecía cazada
    // cuando la prueba no había llegado a mirar.
    lucy_core::notify::ensure_schema().expect("la tabla de avisos");
    lucy_core::with_db(|c| {
        c.execute("DELETE FROM avisos", []).map_err(|e| e.to_string())?;
        Ok(())
    })
    .expect("vaciar avisos");
}

#[test]
fn sin_globo_el_aviso_se_apunta_callado_y_cuenta_como_dicho() {
    // EL SILENCIO DEL ARRANQUE, EN EL NÚCLEO. El shell pasa `globos = false` los
    // dos primeros minutos y `manda_con` elige entre `notify::envia` y
    // `notify::apunta`. Nada probaba esa rama: con `if globos` cambiado por
    // `if true`, abrir Lucy volvía a ser dos notificaciones en el primer minuto
    // —el hallazgo E1— y la batería entera seguía en verde.
    //
    // Se distingue por la FILA, que es lo que la bandeja enseña: lo apuntado
    // lleva `CALLADO_AL_ARRANCAR`; lo enviado, el motivo con que no salió el
    // globo (aquí `GLOBOS_APAGADOS`, el cerrojo de `con_base`: con él la rama
    // del globo se ejercita sin lanzar ninguno).
    let _t = turno();
    con_base();
    lucy_core::thresholds::guarda(
        lucy_core::thresholds::LOCAL,
        &lucy_core::thresholds::Umbrales::default(),
    )
    .expect("guardar los de fábrica");
    // Al 97 % salta con cualquier corte de fábrica.
    let foto = con_disco_al(97.0);
    let t0 = lucy_core::notify::ahora_epoch();

    // ── SIN GLOBO: SE APUNTA, Y CONSTA QUE SE CALLÓ ─────────────────────────
    lucy_core::watch::olvida_la_sesion();
    vacia_la_bandeja();
    assert!(
        habla_del_disco(&lucy_core::watch::pasada_con(&foto, None, t0, false)),
        "un disco al 97 % no es noticia"
    );
    let f = filas_del_disco();
    assert_eq!(f.len(), 1, "lo callado no se apuntó: {f:?}");
    assert!(f[0].se_callo(), "sin globo, la fila no dice que se calló: {:?}", f[0].motivo);

    // ── Y CUENTA COMO DICHO: AL ACABAR EL SILENCIO NO SALTA DE GOLPE ────────
    //
    // Un minuto después y ya con globos, lo mismo no se vuelve a decir. Si lo
    // callado no contara, al cumplirse los dos minutos saldrían de una vez todos
    // los globos que el silencio se había ahorrado.
    assert!(
        !habla_del_disco(&lucy_core::watch::pasada_con(&foto, None, t0 + 60, true)),
        "al acabar el silencio se repitió lo que ya estaba en la bandeja"
    );
    assert_eq!(filas_del_disco().len(), 1, "lo callado se volvió a mandar");

    // ── CON GLOBO: SE INTENTA ENSEÑAR, Y NO CONSTA COMO CALLADO ─────────────
    lucy_core::watch::olvida_la_sesion();
    vacia_la_bandeja();
    assert!(habla_del_disco(&lucy_core::watch::pasada_con(&foto, None, t0, true)));
    let f = filas_del_disco();
    assert_eq!(f.len(), 1, "lo dicho con globo no se anotó: {f:?}");
    assert!(!f[0].se_callo(), "con globo, la fila dice que se calló");
    assert_eq!(f[0].motivo, lucy_core::notify::GLOBOS_APAGADOS, "no se intentó enseñar");
}
