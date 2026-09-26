//! El núcleo de memoria, con dueño: el operador escribe y el modelo propone.
//!
//! LA PIEZA ESTABA CONSTRUIDA Y SIN CONECTAR. `memory::render_core` sabía
//! renderizar el bloque con su decaimiento por sección, su tope de caracteres y
//! su nota de lo que se filtró por viejo — y no lo llamaba nadie, ni había forma
//! de escribir una fila desde la cara nueva. La tabla `memory_core` existe desde
//! la V1 con cero filas.
//!
//! Un solo `#[test]` con secciones, por el `OnceCell` del pool.

use lucy_core::memory;

fn arranca() {
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let p = std::env::temp_dir().join(format!(
            "lucy-nucleo-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|x| x.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&p);
        // `init_or_create` y no `init`: la tabla `memory_core` la pone el esquema,
        // y una base recién creada no la tiene.
        lucy_core::schema::init_or_create(&p).expect("init");
    });
}

#[test]
fn el_operador_escribe_el_nucleo_y_lo_que_escribe_llega_al_prompt() {
    arranca();

    // ── VACÍO: NI BLOQUE NI SECCIÓN ─────────────────────────────────────────
    assert!(memory::nucleo().expect("leer").is_empty());
    assert!(memory::render_core().is_empty(), "sin hechos no puede haber bloque");

    // ── UN HECHO, Y VIAJA ───────────────────────────────────────────────────
    memory::pon("environment", "dominio", "CONTOSO.LOCAL", true).expect("poner");
    let filas = memory::nucleo().expect("leer");
    assert_eq!(filas.len(), 1);
    assert_eq!(filas[0].value, "CONTOSO.LOCAL");
    assert!(filas[0].pinned);
    // Fijado = no decae: puntúa 1.0 para siempre.
    assert_eq!(filas[0].decay_score, Some(1.0));
    let bloque = memory::render_core();
    assert!(bloque.contains("dominio = CONTOSO.LOCAL"), "{bloque}");

    // ── LA MISMA CLAVE SE SUSTITUYE, NO SE ACUMULA ──────────────────────────
    //
    // Un hecho del núcleo es el valor ACTUAL de algo. Dos valores para la misma
    // clave dejarían al modelo eligiendo uno, y en cada turno podría elegir otro.
    memory::pon("environment", "dominio", "FABRIKAM.LOCAL", true).expect("poner");
    let filas = memory::nucleo().expect("leer");
    assert_eq!(filas.len(), 1, "se acumuló en vez de sustituir: {filas:?}");
    assert_eq!(filas[0].value, "FABRIKAM.LOCAL");
    assert!(memory::render_core().contains("FABRIKAM.LOCAL"));

    // Los espacios de sobra no crean una clave distinta.
    memory::pon("  environment  ", " dominio ", " FABRIKAM.LOCAL ", true).expect("poner");
    assert_eq!(memory::nucleo().expect("leer").len(), 1, "un espacio creó otra fila");

    // ── LO VACÍO NO ES UN HECHO ─────────────────────────────────────────────
    //
    // Una fila sin valor se inyectaría como «clave = » en cada turno, que es una
    // afirmación sobre nada.
    assert!(memory::pon("environment", "dominio", "   ", true).is_err());
    assert!(memory::pon("", "clave", "valor", true).is_err());
    assert!(memory::pon("seccion", "", "valor", true).is_err());
    assert_eq!(memory::nucleo().expect("leer")[0].value, "FABRIKAM.LOCAL", "lo vacío pisó lo bueno");

    // ── SOLTAR UN HECHO LE DEVUELVE SU CADUCIDAD ────────────────────────────
    let id = memory::nucleo().expect("leer")[0].id.clone();
    memory::fija(&id, false).expect("soltar");
    let filas = memory::nucleo().expect("leer");
    assert!(!filas[0].pinned);
    // Recién escrito sigue fresco; lo que cambia es que ahora PUEDE envejecer.
    assert!(filas[0].decay_score.unwrap_or(0.0) > 0.9, "{:?}", filas[0].decay_score);
    memory::fija(&id, true).expect("fijar");
    assert!(memory::nucleo().expect("leer")[0].pinned);

    // ── SECCIONES DISTINTAS SON HECHOS DISTINTOS ────────────────────────────
    memory::pon("preferences", "tono", "directo, sin rodeos", true).expect("poner");
    memory::pon("user_facts", "nombre", "Iván", true).expect("poner");
    let bloque = memory::render_core();
    for esperado in ["[environment]", "[preferences]", "[user_facts]", "nombre = Iván"] {
        assert!(bloque.contains(esperado), "falta {esperado} en:\n{bloque}");
    }

    // ── Y LO QUE SE QUITA DEJA DE AFIRMARSE ─────────────────────────────────
    memory::quita(&id).expect("quitar");
    let bloque = memory::render_core();
    assert!(!bloque.contains("FABRIKAM"), "lo borrado sigue viajando: {bloque}");
    assert_eq!(memory::nucleo().expect("leer").len(), 2);

    // Borrar algo que no está no es un error: dos pulsaciones del mismo botón.
    memory::quita("no-existe").expect("quitar lo que no hay");
}
