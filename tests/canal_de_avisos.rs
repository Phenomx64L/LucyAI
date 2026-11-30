//! Que un aviso no se pierda aunque la pantalla no lo enseñe.
//!
//! ES LA MITAD DEL CANAL QUE SÍ SE PUEDE GARANTIZAR. Windows no dice si un toast
//! se entregó —está medido: `CreateToastNotifier` con un AUMID inexistente no
//! lanza, su `.Setting` dice «Enabled» y `.Show()` vuelve limpio, y el aviso no
//! llega a ninguna parte— así que lo único que puede prometer este módulo es que
//! el operador PUEDA enterarse. Eso es el registro, y eso es lo que se prueba
//! aquí.
//!
//! Un solo `#[test]` con secciones, por el `OnceCell` del pool.

use lucy_core::notify::{self, Aviso};
use lucy_core::thresholds::Nivel;

fn arranca() {
    // ANTES QUE NADA, LOS GLOBOS FUERA. `cargo test` corre en la sesión del
    // operador y `envia` lanzaba toasts de verdad: el 28-nov había diecinueve
    // en su centro de notificaciones, todos de esta batería. Ver
    // `notify::sin_globos`.
    notify::sin_globos();
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let p = std::env::temp_dir().join(format!(
            "lucy-avisos-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|x| x.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&p);
        lucy_core::init(&p).expect("init");
        notify::ensure_schema().expect("esquema");
    });
}

#[test]
fn el_registro_de_avisos() {
    arranca();

    // ── SIN AVISOS, CERO Y SIN REVENTAR ─────────────────────────────────────
    assert_eq!(notify::cuantos_sin_ver(), 0);
    assert!(notify::sin_ver(10).is_empty());
    assert_eq!(notify::ultimo_de("disco:C:"), None);

    // ── SE ANOTA AUNQUE LA PANTALLA NO LO ENSEÑE ────────────────────────────
    //
    // Es la decisión que ordena el módulo entero. Un toast se pierde por seis
    // motivos que no son culpa de nadie —concentración activada, sesión
    // bloqueada, AUMID sin registrar—, y si el toast fuera el único registro,
    // «Lucy no avisó» y «Lucy avisó y Windows se lo tragó» serían
    // indistinguibles. La primera vez que pasara lo segundo, el operador
    // dejaría de fiarse del vigilante entero.
    //
    // Con los globos apagados —`arranca`—, esto es justamente el caso malo: se
    // llama a `envia`, el globo no sale, y el aviso tiene que estar igual. (Aquí
    // ponía «en los tests no hay escritorio interactivo», y sí lo había: era la
    // sesión del operador, y el globo le llegaba.)
    let e = notify::envia(
        &Aviso::nuevo("Disco casi lleno", "C: al 94 %, subiendo desde el martes")
            .con_nivel(Nivel::Critico)
            .con_clave("disco:C:"),
    );
    // Y SE DICE POR QUÉ NO SALIÓ: la fila lleva el motivo del cerrojo, no un
    // hueco. Si esto cae, o el cerrojo no actuó —y el globo salió de verdad—
    // o la entrega dejó de anotarse.
    assert_eq!(e, notify::Entrega::NoSePudo(notify::GLOBOS_APAGADOS.into()), "el globo se intentó");

    assert_eq!(notify::cuantos_sin_ver(), 1, "el aviso no se anotó");
    let v = notify::sin_ver(10);
    assert_eq!(v[0].titulo, "Disco casi lleno");
    assert_eq!(v[0].nivel, Nivel::Critico, "el nivel no sobrevivió a la base");
    assert_eq!(v[0].clave, "disco:C:");

    // ── LA MEMORIA QUE EL CANAL LE PRESTA A QUIEN DECIDE ────────────────────
    //
    // El canal NO decide si algo merece decirse: no hay silencio nocturno ni
    // antirrepetición, porque un canal que se calla cosas por su cuenta es un
    // canal en el que no se confía. Lo único que aporta es saber cuándo se dijo
    // por última vez algo con esta clave — con eso, quien decide puede decidir.
    let (t, n) = notify::ultimo_de("disco:C:").expect("no recuerda cuándo lo dijo");
    assert!(t > 0);
    // EL NIVEL VIAJA CON LA FECHA. Sin él, «esto ha empeorado» y «esto se ha
    // arreglado» no se pueden preguntar, y esas dos son media política del
    // vigilante.
    assert_eq!(n, Nivel::Critico, "no recuerda en qué estado lo dijo");
    assert_eq!(notify::ultimo_de("cpu"), None, "una clave que no se ha usado no tiene fecha");
    assert_eq!(notify::ultimo_de(""), None, "la clave vacía no puede casar con todo");

    // ── VISTO ES DEL OPERADOR, NO DEL SISTEMA ───────────────────────────────
    let id = v[0].id;
    notify::marca_vistos(&[id]).expect("marcar");
    assert_eq!(notify::cuantos_sin_ver(), 0);
    // Y sigue estando: marcarlo visto no lo borra.
    assert!(notify::ultimo_de("disco:C:").is_some());

    // ── LA PODA NO SE LLEVA LO QUE NADIE HA VISTO ───────────────────────────
    //
    // Un aviso sin ver es algo que el operador todavía no sabe, y borrarlo por
    // antiguo sería decidir por él que ya no importa.
    notify::envia(&Aviso::nuevo("Sin ver", "esto no lo ha leído nadie").con_clave("x"));
    lucy_core::with_db(|c| {
        // Los dos al pasado, lejos del corte.
        c.execute("UPDATE avisos SET ts = strftime('%s','now') - 99*86400", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
    .expect("envejecer");

    let fuera = notify::prune(30).expect("podar");
    assert_eq!(fuera, 1, "la poda se llevó algo que no era el visto");
    assert_eq!(notify::cuantos_sin_ver(), 1, "la poda borró un aviso que nadie había visto");

    // Un plazo de cero o negativo no vacía la tabla: sería demasiado fácil
    // perderlo todo con un cero de más en la configuración.
    assert_eq!(notify::prune(0).expect("podar"), 0);
    assert_eq!(notify::prune(-5).expect("podar"), 0);

    // ── SOLO SE MARCA LO QUE SE HA ENSEÑADO ─────────────────────────────────
    //
    // Ya no hay «marcar todos»: el botón que lo llamaba ponía el contador a cero
    // sin haber enseñado un solo aviso, y con el globo de Windows perdido eso era
    // borrar la única memoria de lo que se dijo. Se marca lo que la bandeja tiene
    // pintado, y lo que no entró en la pantalla sigue pendiente.
    notify::envia(&Aviso::nuevo("Otro sin ver", "tampoco lo ha leído nadie").con_clave("y"));
    let pendientes = notify::sin_ver(50);
    assert_eq!(pendientes.len(), 2, "no hay dos pendientes que marcar");

    // Solo el primero, que es lo que haría una bandeja que enseña uno.
    notify::marca_vistos(&[pendientes[0].id]).expect("marcar");
    assert_eq!(notify::cuantos_sin_ver(), 1, "marcó más de lo que se le dio");

    // Y una lista vacía no marca nada: la bandeja sin nada pintado no puede
    // vaciar la base por pulsar el botón.
    notify::marca_vistos(&[]).expect("marcar nada");
    assert_eq!(notify::cuantos_sin_ver(), 1);

    notify::marca_vistos(&[pendientes[1].id]).expect("marcar");
    assert_eq!(notify::cuantos_sin_ver(), 0);

    // ── LO CALLADO A PROPÓSITO NO ES UN GLOBO QUE FALLÓ ─────────────────────
    //
    // `apunta` es el silencio del arranque: el aviso va a la bandeja sin globo.
    // Dejaba la fila con `enseñado = 0` y el motivo vacío, igual que un globo
    // que falló sin decir por qué, y la bandeja de Configuración y el ticket la
    // pintaban como «el globo no llegó: —». Lo distingue el dato, no la vista.
    let id = notify::apunta(
        &Aviso::nuevo("Disco casi lleno", "estaba así al abrir Lucy").con_clave("disco:D:"),
    )
    .expect("apuntar");
    let v = notify::sin_ver(10);
    let callado = v.iter().find(|r| r.id == id).expect("lo apuntado no está en la bandeja");
    assert!(!callado.enseñado, "sin globo no puede constar como enseñado");
    assert_eq!(callado.motivo, notify::CALLADO_AL_ARRANCAR);
    assert!(callado.se_callo(), "lo callado no consta como callado");
    assert!(!callado.fallo_el_globo(), "lo callado sale como un globo que falló");

    // Y al revés: lo que `envia` intentó y no salió sigue siendo un fallo, con
    // su motivo. Si `se_callo` mirara solo `enseñado`, esto caería.
    notify::envia(&Aviso::nuevo("Servicio caído", "Spooler").con_clave("svc:spooler"));
    let fallido = notify::sin_ver(10)
        .into_iter()
        .find(|r| r.clave == "svc:spooler")
        .expect("lo enviado no está en la bandeja");
    assert!(fallido.fallo_el_globo(), "un globo que no salió dejó de contar como fallo");
    assert!(!fallido.se_callo());
}
