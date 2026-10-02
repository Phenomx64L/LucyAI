//! Que volver a deducir un hecho signifique algo.
//!
//! EL CALLEJÓN QUE ESTO ABRE. Cuando Lucy vuelve a concluir algo que ya sabía,
//! el módulo descarta el duplicado y sube `access_count`. Ese contador NO LO LEE
//! NADIE en todo el núcleo — cero apariciones en un `WHERE` o un `ORDER BY`. Y
//! `confidence`, que sí tiene un consumidor en la V1 (la promoción a cristal,
//! con listón en 0,80), nacía en su valor por defecto y no se movía nunca porque
//! la escribía el modelo de una vez.
//!
//! O sea que la señal más valiosa del sistema de memoria —que Lucy llegue DOS
//! VECES por su cuenta al mismo sitio— se tiraba entera.
//!
//! Va en `tests/` porque necesita base de datos y el pool es un `OnceLock`
//! global: un proceso para él solo.

// Varias aserciones de este fichero comparan CONSTANTES entre sí. Clippy las ve
// evaluables en compilación y avisa; no son aserciones muertas sino guardas de
// invariante — fijan una relación de diseño (que el listón rebajado esté por
// debajo del normal, que el techo proteja el 1,0) para que cambiar un número
// rompa el test en vez de cambiar el comportamiento en silencio. Mismo criterio
// y mismo `allow` que `maintenance` y `principles`.
#![allow(clippy::assertions_on_constants)]

use std::path::PathBuf;

/// De uno en uno: los tests de este fichero comparten la tabla.
static TURNO: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn turno() -> std::sync::MutexGuard<'static, ()> {
    TURNO.lock().unwrap_or_else(|e| e.into_inner())
}

fn con_base() {
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let d: PathBuf = std::env::temp_dir().join(format!(
            "lucy-confirma-{}-{}",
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

/// Mete una fila directa, sin pasar por `save`: aquí se prueba la confirmación,
/// no la deduplicación.
fn siembra(titulo: &str) -> i64 {
    lucy_core::with_db(|c| {
        c.execute(
            "INSERT INTO agent_memories (session_id, title, content, tags, files, importance)
             VALUES ('prueba', ?1, 'contenido de prueba', '[]', '[]', 2)",
            rusqlite::params![titulo],
        )
        .map_err(|e| e.to_string())?;
        Ok(c.last_insert_rowid())
    })
    .expect("insertar")
}

fn lee(id: i64) -> (i64, f64) {
    lucy_core::with_db(|c| {
        c.query_row(
            "SELECT access_count, confidence FROM agent_memories WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())
    })
    .expect("leer")
}

#[test]
fn cada_confirmacion_sube_la_confianza_y_el_contador() {
    let _t = turno();
    con_base();
    let id = siembra("el servidor de impresión es SRV-04");

    let (n0, c0) = lee(id);
    let (antes, despues) = lucy_core::memories::confirma(id).expect("confirmar");

    assert_eq!(antes, c0, "el «antes» que devuelve no es el que había");
    let (n1, c1) = lee(id);
    assert_eq!(n1, n0 + 1, "el contador de accesos no subió");
    assert!(c1 > c0, "la confianza no se movió: {c0} → {c1}");
    assert_eq!(c1, despues, "el «después» que devuelve no es el que quedó");
}

#[test]
fn el_rendimiento_es_decreciente_y_no_llega_al_uno() {
    let _t = turno();
    con_base();
    let id = siembra("la copia de seguridad corre a las 02:00");

    // LAS DOS PROPIEDADES QUE HACEN QUE ESTO SIRVA.
    //
    // Decreciente: la primera confirmación dice mucho —Lucy llegó dos veces por
    // su cuenta al mismo sitio— y la décima no dice casi nada, porque ya lo
    // sabíamos. Con un incremento fijo, veinte repeticiones de una anécdota
    // pesarían lo mismo que veinte de un hecho de verdad.
    let mut saltos = Vec::new();
    let mut previo = lee(id).1;
    for _ in 0..6 {
        lucy_core::memories::confirma(id).expect("confirmar");
        let ahora = lee(id).1;
        saltos.push(ahora - previo);
        previo = ahora;
    }
    for par in saltos.windows(2) {
        assert!(
            par[1] < par[0] + 1e-9,
            "un salto fue mayor que el anterior: {:?}",
            saltos
        );
    }

    // Y NO LLEGA AL 1,0 NUNCA. El uno queda para que lo diga una persona, igual
    // que la importancia 10. Lucy confirmándose seis veces es una buena señal,
    // no una certeza: puede haber leído el mismo dato equivocado seis veces.
    //
    // Se comprueba contra el TECHO y no también contra 1,0: el techo ya está por
    // debajo del uno, así que la segunda comparación no puede fallar sin que
    // falle la primera. La invariante «el techo protege el uno» es lo que hay
    // que fijar, y se fija abajo con las dos constantes a la vista.
    assert!(
        previo <= lucy_core::memories::TECHO_CONFIRMACION,
        "la confianza automática pasó de su techo: {previo}"
    );
    assert!(
        lucy_core::memories::TECHO_CONFIRMACION < 1.0,
        "el techo dejó de proteger el 1,0, y con él la única forma de decir «esto es seguro»"
    );
}

#[test]
fn cuatro_confirmaciones_cruzan_el_listón_de_la_promocion() {
    let _t = turno();
    con_base();
    let id = siembra("el dominio es corp.local");

    // EL NÚMERO NO ES ARBITRARIO. La promoción a cristal de la V1 exige
    // `confidence >= 0.80`, y el paso de 0,25 está elegido para que cuatro
    // confirmaciones lo crucen desde el valor por defecto. Si alguien mueve la
    // constante sin mirar, este test lo dice.
    for _ in 0..4 {
        lucy_core::memories::confirma(id).expect("confirmar");
    }
    let (accesos, conf) = lee(id);
    assert!(conf >= 0.80, "cuatro confirmaciones dejan la confianza en {conf}, y hace falta 0.80");
    assert_eq!(accesos, 4);
}

#[test]
fn lo_que_una_persona_marcó_no_se_baja_al_confirmarlo() {
    let _t = turno();
    con_base();
    let id = siembra("en producción se avisa antes de tocar nada");
    // Por encima del techo automático: eso solo lo pone un operador.
    lucy_core::with_db(|c| {
        c.execute("UPDATE agent_memories SET confidence = 1.0 WHERE id = ?1", [id])
            .map_err(|e| e.to_string())
    })
    .unwrap();

    lucy_core::memories::confirma(id).expect("confirmar");
    let (accesos, conf) = lee(id);
    assert_eq!(conf, 1.0, "confirmar BAJÓ una confianza puesta a mano: quedó en {conf}");
    // El acceso sí se cuenta: se ha usado, aunque no cambie la confianza.
    assert_eq!(accesos, 1);
}

#[test]
fn el_liston_rebajado_esta_por_debajo_del_normal_y_por_encima_del_ruido() {
    let _t = turno();
    // LOS TRES NÚMEROS TIENEN QUE ESTAR EN ESTE ORDEN o la fase 2 no hace nada
    // —o hace demasiado— y ninguna de las dos cosas daría error en ninguna
    // parte: simplemente entraría lo que no debe, o no entraría nada.
    //
    // El suelo de ruido son las mediciones que documenta `MIN_DOCUMENTO`: lo que
    // no tenía NADA que ver puntuaba entre 0,53 y 0,56.
    const RUIDO: f32 = 0.56;
    assert!(
        lucy_core::memories::MIN_CONFIRMADA < lucy_core::memories::MIN_MEMORIA,
        "el listón rebajado no rebaja nada"
    );
    assert!(
        lucy_core::memories::MIN_CONFIRMADA > RUIDO,
        "el listón rebajado cae en el suelo de ruido: entraría cualquier cosa"
    );
}

#[test]
fn el_umbral_de_confianza_es_alcanzable_desde_el_valor_por_defecto() {
    let _t = turno();
    con_base();
    let id = siembra("el servidor de ficheros es FS-01");

    // QUE LAS DOS CONSTANTES NO SE SEPAREN. `UMBRAL_CONFIRMADA` decide quién
    // entra con el listón bajo y `PASO_CONFIRMACION` decide cuánto sube cada
    // confirmación. Si alguien baja el paso o sube el umbral sin mirar al otro,
    // el listón rebajado deja de alcanzarse y la fase 2 se apaga sola, en
    // silencio, sin que ningún test hable — que es exactamente como estaba el
    // sistema antes de todo esto.
    //
    // Ocho confirmaciones es holgado a propósito: lo que se fija es que sea
    // ALCANZABLE, no cuántas hacen falta.
    for _ in 0..8 {
        lucy_core::memories::confirma(id).expect("confirmar");
    }
    let (_, conf) = lee(id);
    assert!(
        conf >= lucy_core::memories::UMBRAL_CONFIRMADA,
        "ocho confirmaciones dejan la confianza en {conf} y el umbral pide {}: \
         las dos constantes se han separado",
        lucy_core::memories::UMBRAL_CONFIRMADA
    );
}

fn caducidad(id: i64) -> i64 {
    lucy_core::with_db(|c| {
        c.query_row("SELECT expires_at FROM agent_memories WHERE id = ?1", [id], |r| r.get(0))
            .map_err(|e| e.to_string())
    })
    .expect("leer caducidad")
}

#[test]
fn lo_automatico_nace_con_plazo_y_lo_demas_no() {
    let _t = turno();
    con_base();

    // SOLO LO AUTOMÁTICO CADUCA. Lo que guarda la escritura de turno es la
    // pregunta y la respuesta entera, con sus cifras dentro: «CPU al 22 %» es
    // cierto la noche que se mide y deja de serlo al día siguiente. Lo que dictó
    // el operador no es una foto de la máquina y no lleva plazo.
    let auto = lucy_core::memories::save(&
        lucy_core::memories::New::nueva(
            "una consulta automática",
            "Se ejecutó:\n- Get-Service\n\nEl equipo está al 22 % de CPU y con 10 GB libres.",
        )
        .con_tags(&["auto"]),
    )
    .expect("guardar");

    let dictada = lucy_core::memories::save(&lucy_core::memories::New::nueva(
        "el dominio de la casa",
        "El dominio de Active Directory de esta oficina es corp.local y el controlador es DC-01.",
    ))
    .expect("guardar");

    assert!(caducidad(auto.id) > 0, "una memoria automática nació sin plazo");
    assert_eq!(caducidad(dictada.id), 0, "se le puso plazo a algo que no es automático");
}

#[test]
fn confirmar_renueva_el_plazo_y_al_final_lo_quita() {
    let _t = turno();
    con_base();
    let g = lucy_core::memories::save(&
        lucy_core::memories::New::nueva(
            "el servicio de impresión se reinicia solo",
            "Se ejecutó:\n- Get-Service Spooler\n\nEl Spooler estaba detenido y se reinició sin \
             incidencias tras aplicar la acción de recuperación configurada.",
        )
        .con_tags(&["auto"]),
    )
    .expect("guardar");
    let id = g.id;
    let inicial = caducidad(id);
    assert!(inicial > 0);

    // LA PODA VA POR EL CRITERIO CORRECTO —lo que no vuelve, se va— y no por
    // antigüedad a secas, que borraría igual lo que se escribió hace tiempo y
    // sigue siendo cierto. Cada confirmación renueva el plazo desde hoy.
    for _ in 0..3 {
        lucy_core::memories::confirma(id).expect("confirmar");
        assert!(caducidad(id) > 0, "el plazo se quitó antes de tiempo");
    }

    // Y EN CUANTO CRUZA EL UMBRAL, se le quita la fecha: ya no es la foto de una
    // noche, es algo que ha resistido cuatro conversaciones distintas.
    lucy_core::memories::confirma(id).expect("confirmar");
    let (_, conf) = lee(id);
    assert!(conf >= lucy_core::memories::UMBRAL_CONFIRMADA, "no cruzó el umbral: {conf}");
    assert_eq!(
        caducidad(id),
        0,
        "cruzó el umbral de confirmada y sigue con fecha de caducidad"
    );
}

#[test]
fn confirmar_no_le_pone_plazo_a_lo_que_no_lo_tenia() {
    let _t = turno();
    con_base();
    // Una memoria dictada por el operador no caduca. Confirmarla no puede
    // ponerle una fecha que nunca tuvo — seria el olvido entrando por la puerta
    // de atras, y justo sobre lo unico que no se puede volver a medir.
    let g = lucy_core::memories::save(&lucy_core::memories::New::nueva(
        "en producción se avisa antes de reiniciar nada",
        "Regla de la casa: cualquier reinicio en producción se anuncia antes en el canal del \
         equipo, aunque sea fuera de horario.",
    ))
    .expect("guardar");
    assert_eq!(caducidad(g.id), 0);
    lucy_core::memories::confirma(g.id).expect("confirmar");
    assert_eq!(caducidad(g.id), 0, "confirmar le puso plazo a una memoria que no caducaba");
}

#[test]
fn confirmar_una_memoria_que_no_existe_no_revienta() {
    let _t = turno();
    con_base();
    assert_eq!(
        lucy_core::memories::confirma(999_999),
        None,
        "una fila que no está tiene que devolver None, no fingir un movimiento"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// USAR NO ES CONFIRMAR
//
// La fase del olvido tenía un agujero por el medio, y este bloque es el que lo
// cierra. Una memoria automática nacía con sesenta días y solo los renovaba al
// CONFIRMARSE, o sea cuando Lucy volvía a deducirla por su cuenta. Una que
// entrase en el prompt todos los días sin volver a deducirse caducaba
// exactamente igual que una que no hubiese mirado nadie: el plazo estaba
// midiendo si Lucy REDESCUBRE, no si USA.
//
// Pero las dos cosas no pueden valer lo mismo. Si recuperar subiera la
// confianza, bastaría con preguntar cuatro veces lo mismo para que cualquier
// cosa cruzase el umbral y se volviera permanente por repetición del operador.
// Por eso son dos funciones y por eso hay tests: `usadas` mantiene viva,
// `confirma` además da crédito.
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn recuperar_una_memoria_la_mantiene_viva_pero_no_la_hace_mas_creible() {
    let _t = turno();
    con_base();

    let m = lucy_core::memories::save(
        &lucy_core::memories::New::nueva(
            "cuántos discos tiene el servidor de ficheros",
            "Se ejecutó:\n- Get-Disk\n\nFS-01 tiene tres discos, dos de ellos en espejo.",
        )
        .con_tags(&["auto"]),
    )
    .expect("guardar");

    let (accesos_antes, confianza_antes) = lee(m.id);

    // Entra en el prompt cuatro veces: son cuatro turnos en los que la pregunta
    // se parecía a esta memoria. Con `confirma` eso cruzaría el listón de
    // promoción — lo prueba `cuatro_confirmaciones_cruzan_el_listón_de_la_promocion`.
    for _ in 0..4 {
        lucy_core::memories::usadas(&[m.id]);
    }

    let (accesos, confianza) = lee(m.id);
    assert_eq!(accesos, accesos_antes + 4, "recuperarla cuatro veces no contó como cuatro usos");
    assert_eq!(
        confianza, confianza_antes,
        "recuperar una memoria le subió la confianza: preguntar cuatro veces lo mismo no es \
         corroborar nada, y si contase, «confirmada» dejaría de significar algo"
    );
}

#[test]
fn usar_una_memoria_le_corre_el_plazo_desde_hoy() {
    let _t = turno();
    con_base();

    let m = lucy_core::memories::save(
        &lucy_core::memories::New::nueva(
            "qué versión de Windows corre el controlador",
            "Se ejecutó:\n- Get-ComputerInfo\n\nDC-01 va con Windows Server 2019, 17763.5576.",
        )
        .con_tags(&["auto"]),
    )
    .expect("guardar");

    // Se le envejece el plazo a mano hasta dejarlo a dos días de vencer: es una
    // memoria escrita hace casi dos meses y no vuelta a deducir nunca.
    let casi = lucy_core::memories::ahora() + 2 * 86_400;
    lucy_core::with_db(|c| {
        c.execute("UPDATE agent_memories SET expires_at = ?1 WHERE id = ?2", rusqlite::params![casi, m.id])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
    .expect("envejecer");

    lucy_core::memories::usadas(&[m.id]);

    assert!(
        caducidad(m.id) > casi,
        "una memoria que acaba de entrar en el prompt seguía a dos días de caducar: el olvido \
         estaría borrando justo lo que se está usando"
    );
    assert!(lucy_core::memories::viva(m.id), "la dio por muerta después de usarla");
}

#[test]
fn usar_no_le_pone_plazo_a_lo_que_no_caducaba() {
    let _t = turno();
    con_base();

    // La misma puerta de atrás que ya se cerró en `confirma`. Lo que dictó el
    // operador no caduca, y recuperarlo no puede ser la forma de que empiece a
    // hacerlo.
    let g = lucy_core::memories::save(&lucy_core::memories::New::nueva(
        "la ventana de mantenimiento",
        "Los parches se aplican los domingos de 02:00 a 05:00, nunca en horario de oficina.",
    ))
    .expect("guardar");

    assert_eq!(caducidad(g.id), 0);
    lucy_core::memories::usadas(&[g.id]);
    assert_eq!(caducidad(g.id), 0, "usar una memoria dictada le puso fecha de caducidad");
}

#[test]
fn una_memoria_que_se_acaba_de_ensenar_no_se_confirma_a_si_misma() {
    let _t = turno();
    con_base();

    // LA PUERTA POR LA QUE UNA MEMORIA SE VOLVÍA INMORTAL. `confirma` vale porque
    // es una SEGUNDA observación: Lucy llegó otra vez por su cuenta al mismo
    // sitio. Pero si el hecho viajaba en el prompt de ese turno —lo puso
    // `recall`—, lo que el modelo ha hecho es repetir lo que se le acababa de
    // decir. Contándolo como confirmación, cuatro preguntas sobre lo mismo
    // cruzaban el umbral y le quitaban la fecha de caducidad para siempre.
    let id = siembra("el firewall de DC-01 bloquea el 445");
    let (n0, c0) = lee(id);

    // Se le enseña, que es lo que hace `recall` al final.
    lucy_core::memories::usadas(&[id]);
    assert!(lucy_core::memories::es_eco(id), "no quedó anotada como enseñada");

    // Y ahora «vuelve a deducirla».
    assert!(lucy_core::memories::confirma(id).is_none(), "el eco se contó como confirmación");
    let (n1, c1) = lee(id);
    assert_eq!(c1, c0, "la confianza se movió con un eco: {c0} → {c1}");
    assert!(n1 > n0, "el acceso sí se cuenta: pasó por aquí");
}

#[test]
fn cuando_ya_no_es_de_las_ultimas_ensenadas_vuelve_a_poder_confirmarse() {
    let _t = turno();
    con_base();

    // El eco no puede desactivar la confirmación para siempre: unos turnos más
    // allá la conversación ya es otra, y volver a deducir lo mismo es otra vez una
    // observación. Se le enseñan otras hasta que sale de la cola.
    let id = siembra("el disco D: de SRV-02 se llena cada lunes");
    let (_, c0) = lee(id);
    lucy_core::memories::usadas(&[id]);
    assert!(lucy_core::memories::es_eco(id));

    let otras: Vec<i64> = (0..lucy_core::memories::ECOS_RECORDADOS)
        .map(|i| siembra(&format!("otra memoria cualquiera {i}")))
        .collect();
    lucy_core::memories::usadas(&otras);
    assert!(!lucy_core::memories::es_eco(id), "nunca sale de la cola de enseñadas");

    let (antes, despues) = lucy_core::memories::confirma(id).expect("confirmar");
    assert_eq!(antes, c0);
    assert!(despues > antes, "fuera de la cola, la confirmación no movió nada");
}

#[test]
fn una_memoria_que_entra_en_todos_los_turnos_no_echa_a_las_demas() {
    let _t = turno();
    con_base();

    // La cola de enseñadas guarda las últimas treinta y dos. Si la que se repite
    // ocupara un sitio nuevo cada vez, una memoria fijada —que entra en TODOS los
    // turnos— vaciaría la cola de las demás en siete turnos, y entonces sus ecos
    // volverían a contar como confirmaciones.
    let vieja = siembra("la impresora de contabilidad es la HP del pasillo");
    let insistente = siembra("el operador se llama Iván");
    lucy_core::memories::usadas(&[vieja]);
    for _ in 0..lucy_core::memories::ECOS_RECORDADOS {
        lucy_core::memories::usadas(&[insistente]);
    }
    assert!(
        lucy_core::memories::es_eco(vieja),
        "una memoria que entra en todos los turnos echó a las demás de la cola"
    );
}

#[test]
fn usar_una_memoria_no_la_hace_eterna() {
    let _t = turno();
    con_base();

    // La otra puerta: el plazo se renovaba en CADA recuerdo, sin tope. Una memoria
    // equivocada que casa con lo que el operador pregunta todos los días se
    // renovaba sola para siempre sin que nadie la hubiese vuelto a deducir.
    let g = lucy_core::memories::save(
        &lucy_core::memories::New::nueva(
            "cuántos discos tiene el controlador",
            "Se ejecutó:\n- Get-Disk\n\nDC-01 tiene dos discos, 240 GB y 2 TB.",
        )
        .con_tags(&["auto"]),
    )
    .expect("guardar");

    // Se la envejece: nació hace doscientos días y nadie la volvió a deducir, pero
    // se ha ido recordando, así que su plazo llegó hasta mañana.
    let nacio = lucy_core::memories::ahora() - 200 * 86_400;
    lucy_core::with_db(|c| {
        c.execute(
            "UPDATE agent_memories SET created_at = ?1, expires_at = ?2 WHERE id = ?3",
            rusqlite::params![nacio, lucy_core::memories::ahora() + 86_400, g.id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .expect("envejecer");

    lucy_core::memories::usadas(&[g.id]);

    let techo = nacio + lucy_core::memories::TECHO_SIN_CONFIRMAR_DIAS * 86_400;
    assert!(
        caducidad(g.id) <= techo,
        "el uso le corrió el plazo por encima del techo: {} > {techo}",
        caducidad(g.id)
    );
    assert!(
        !lucy_core::memories::viva(g.id),
        "medio año sin que nadie la vuelva a deducir y sigue viva por haberla mirado"
    );
}

#[test]
fn no_recuperar_nada_no_toca_la_base() {
    let _t = turno();
    con_base();

    // El caso de todos los turnos en los que la pregunta no se parece a nada.
    // Sin esta salida temprana la lista vacía arma un `IN ()`, que es un error
    // de sintaxis de SQLite.
    lucy_core::memories::usadas(&[]);
}

/// Lee el plazo y el contador de accesos de una fila.
fn plazo_y_accesos(id: i64) -> (i64, i64) {
    lucy_core::with_db(|c| {
        let f = c.query_row(
            "SELECT COALESCE(expires_at, 0), COALESCE(access_count, 0)
             FROM agent_memories WHERE id = ?1",
            [id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        );
        f.map_err(|e| e.to_string())
    })
    .expect("leer la fila")
}

#[test]
fn hojear_una_memoria_no_le_renueva_el_plazo_ni_le_suma_un_acceso() {
    let _t = turno();
    con_base();

    // ── HOJEAR NO ES USAR ───────────────────────────────────────────────────
    //
    // `/recall` corre LA MISMA recuperacion que el prompt —a proposito: ensenar
    // algo parecido a lo que se inyecta no serviria de nada— y de ahi salia con el
    // plazo corrido desde hoy y un acceso mas. O sea que veinte memorias hojeadas
    // para averiguar por que Lucy dijo algo raro se quedaban vivas veinte veces, y
    // el olvido dejaba de medir si una memoria SIRVE para medir si el operador
    // habia buscado cerca.
    let id = siembra("hojear no es usar");
    lucy_core::with_db(|c| {
        c.execute(
            "UPDATE agent_memories SET expires_at = 1000, access_count = 7 WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .expect("sembrar el plazo");

    lucy_core::memories::usadas_con(&[id], lucy_core::memories::Huella::DeUnaConsulta);
    assert_eq!(
        plazo_y_accesos(id),
        (1000, 7),
        "hojear le movio el plazo o el contador"
    );

    // Y por el camino de la maquina SI: es la mitad que tiene que seguir
    // funcionando, y sin esta comprobacion el arreglo se podria haber hecho
    // apagando las dos.
    lucy_core::memories::usadas_con(&[id], lucy_core::memories::Huella::DeLaMaquina);
    let (plazo, accesos) = plazo_y_accesos(id);
    assert!(plazo > 1000, "usarla no le renovo el plazo: {plazo}");
    assert_eq!(accesos, 8, "usarla no le sumo el acceso");
}

#[test]
fn lo_que_se_hojea_tambien_se_le_ensena_asi_que_su_eco_no_confirma() {
    let _t = turno();
    con_base();

    // LA OTRA MITAD, Y VA AL CONTRARIO. El resultado de `/recall` se mete en la
    // conversacion de la pestaña, y la conversacion viaja en cada peticion
    // siguiente: a Lucy se le ENSEÑAN igual que si hubieran entrado por el prompt.
    // Asi que si «vuelve a deducir» una de ellas en el turno siguiente, eso es el
    // eco de lo que acaba de leer y no una confirmacion independiente.
    //
    // Es la razon por la que estas dos mitades estaban juntas, y es correcta: lo
    // que no era correcto es que la de usar viniera con ella.
    let id = siembra("un eco de lo hojeado no confirma");
    lucy_core::memories::usadas_con(&[id], lucy_core::memories::Huella::DeUnaConsulta);
    assert!(
        lucy_core::memories::es_eco(id),
        "lo hojeado no se apunto como ensenado, asi que su eco contaria como confirmacion"
    );
}
