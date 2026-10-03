//! Que un hecho que CONTRADICE a otro deje de confirmarlo.
//!
//! ── LO QUE PASABA, Y POR QUÉ ES AL REVÉS DE LO QUE DEBERÍA ──────────────────
//!
//! Los dos caminos de duplicado —el de texto y el vectorial— decidían con un solo
//! umbral dos preguntas que no valen lo mismo: «¿esto es un duplicado?» y «¿esto
//! CONFIRMA al que ya estaba?». Descartar de más cuesta una redacción perdida.
//! Confirmar de más sube la confianza del hecho viejo y, a la cuarta, le quita la
//! caducidad y lo mete en el prompt con el listón rebajado.
//!
//! O sea que «el servidor de ficheros es SRV-DATA2», escrito cuatro veces contra un
//! «es SRV-FS01» que ya estaba, hacía PERMANENTE el SRV-FS01. La contradicción
//! reforzaba lo contradicho.
//!
//! Va en `tests/` porque necesita base de datos: el pool es un `OnceLock` global y
//! cada fichero de aquí corre en su propio proceso.

use lucy_core::memories::{save, New};

fn arranca() {
    let p = std::env::temp_dir().join("lucy_core_contradicen_test.db");
    let _ = std::fs::remove_file(&p);
    lucy_core::init(&p).expect("init");
}

/// `(confianza, accesos)` de una fila.
fn estado(id: i64) -> (f64, i64) {
    lucy_core::with_db(|c| {
        c.query_row(
            "SELECT COALESCE(confidence, 0.0), COALESCE(access_count, 0)
             FROM agent_memories WHERE id = ?1",
            [id],
            |r| Ok((r.get::<_, f64>(0)?, r.get::<_, i64>(1)?)),
        )
        .map_err(|e| e.to_string())
    })
    .expect("leer la fila")
}

#[test]
fn un_hecho_con_otro_valor_no_confirma_al_que_contradice() {
    arranca();

    // EL HECHO VIEJO, que puede ser el equivocado.
    let viejo = save(&New::nueva(
        "Servidor de ficheros",
        "El servidor de ficheros del departamento es SRV-FS01",
    ))
    .expect("guardar");
    let antes = estado(viejo.id);

    // Y EL NUEVO, QUE DICE OTRA COSA. Comparte casi todas las palabras —y en el
    // espacio de vectores es casi el mismo punto—, así que los dos caminos de
    // duplicado lo reconocen. Lo que no puede hacer es CONFIRMAR al viejo.
    let r = save(&New::nueva(
        "Servidor de ficheros",
        "El servidor de ficheros del departamento es SRV-DATA2",
    ))
    .expect("guardar");
    assert_eq!(
        estado(viejo.id),
        antes,
        "un hecho que contradice subió la confianza del que contradice"
    );
    // Y se dice por qué: sin esto, el operador lee «coincide con la memoria N» y
    // no sabe que lo que acaba de deducir Lucy no cuadra con lo que ya sabía.
    if let lucy_core::memories::Accion::Duplicada { motivo } = &r.accion {
        assert!(motivo.contains("dice otra cosa"), "el motivo no lo cuenta: {motivo}");
    }

    // ── Y LA CONFIRMACIÓN BUENA SIGUE FUNCIONANDO ──────────────────────────
    //
    // Que Lucy llegue a lo mismo con otra redacción es la confirmación que este
    // módulo llama «la más valiosa»: prueba que entendió el hecho, no que repitió
    // una frase. Un arreglo que la apagara cambiaría un fallo por otro, y sin esta
    // comprobación no habría nada que lo dijera.
    let otra = save(&New::nueva(
        "Impresora del almacén",
        "La impresora del almacén se atasca con papel reciclado",
    ))
    .expect("guardar");
    let antes = estado(otra.id);
    let _ = save(&New::nueva(
        "Impresora del almacén",
        "El papel reciclado hace que la impresora del almacén se atasque",
    ))
    .expect("guardar");
    let (conf, _) = estado(otra.id);
    assert!(
        conf > antes.0,
        "la misma cosa dicha con otras palabras dejó de confirmar: {} → {conf}",
        antes.0
    );
}
