//! Que el techo de `num_ctx` cubra el turno más grande que Lucy puede armar.
//!
//! ── POR QUÉ ESTO ES UNA PRUEBA Y NO UN COMENTARIO ───────────────────────────
//!
//! El techo se puso primero en 32768 razonando que «el caso peor de Lucy cabe».
//! No cabía, y no se vio hasta medirlo: el prompt de sistema bien cargado llega
//! a más de 27.000 caracteres, y con `MAX_HISTORY_CHARS` detrás pasa de 67.000.
//!
//! Y equivocarse aquí no da error. Da un `num_ctx` por debajo de lo que hace
//! falta, o sea que Ollama descarta por el principio, o sea que Lucy pierde su
//! prompt de sistema — que es exactamente el fallo que ese techo venía a
//! cerrar, reintroducido por el arreglo. Peor aún en una máquina con
//! `OLLAMA_CONTEXT_LENGTH` grande, donde antes del arreglo funcionaba.
//!
//! Esta prueba ata tres cosas que viven en ficheros distintos: lo que ocupa el
//! prompt, el tope de historia y el techo de contexto. Subir cualquiera de las
//! dos primeras sin mirar la tercera la hace saltar, que es justo lo que hace
//! falta que pase.

use lucy_core::turns::MAX_HISTORY_CHARS;

/// Un sistema lleno MUY por encima de lo que esta aplicación lo llena hoy.
///
/// A propósito: el margen se quiere comprobar contra un operador con muchos
/// skills, mucha memoria y mucho equipo remoto, no contra una instalación
/// recién hecha.
fn sistema_cargado() -> String {
    let skills = "- skill de ejemplo con su descripcion entera y larga\n".repeat(60);
    let principles = "- un principio permanente del operador, escrito entero\n".repeat(40);
    let insights = "- un patron destilado del historial de este equipo\n".repeat(30);
    let memories = "- un recuerdo con su contenido entero, su equipo y su fecha\n".repeat(60);
    let profile = "- algo que Lucy aprendio del operador y conviene recordar\n".repeat(30);
    let preset = "un preajuste con sus instrucciones propias, parrafo entero\n".repeat(30);
    let hosts = "WIN-AD (10.0.0.5) alcanzable por WinRM, certificado propio\n".repeat(30);
    let log: Vec<String> = (0..80)
        .map(|i| format!("2026-09-20 08:{i:02} una linea del log de la aplicacion"))
        .collect();

    lucy_core::prompt::build(&lucy_core::prompt::Ctx {
        user_name: "Operador",
        user_profile: &profile,
        working_dir: "C:\\Users\\operador\\Documents",
        presupuesto: Some((8, 3)),
        machine: None,
        services: &[],
        log: &log,
        hosts: &hosts,
        skills: &skills,
        preset: &preset,
        memories: &memories,
        principles: &principles,
        insights: &insights,
        tono: Default::default(),
        weak_model: false,
        can_execute: true,
        auto: true,
        idioma: Default::default(),
    })
}

#[test]
fn el_turno_mas_grande_que_lucy_arma_no_toca_el_techo() {
    let sistema = sistema_cargado().chars().count();
    let peor = sistema + MAX_HISTORY_CHARS;
    let pedido = lucy_core::chat::num_ctx(peor);

    // Lo que `num_ctx` promete: los tokens estimados más sitio para responder.
    // Si el techo recorta por debajo de esto, Ollama descarta el sistema.
    let necesario = (peor / 2) as u32 + 2_048;

    eprintln!("sistema cargado : {sistema} caracteres");
    eprintln!("+ historia      : {peor}");
    eprintln!("hacen falta     : {necesario} tokens");
    eprintln!("se pide         : {pedido}");

    assert!(
        pedido >= necesario,
        "el techo recorta el caso peor: hacen falta {necesario} tokens y se piden {pedido}. \
         En un servidor con OLLAMA_CONTEXT_LENGTH mayor esto es una REGRESION: Lucy pierde \
         el prompt de sistema donde antes no lo perdia."
    );
}

#[test]
fn un_turno_normal_sigue_sin_pagar_el_techo() {
    // La otra mitad, y la que impide «arreglarlo» subiendo el suelo: el contexto
    // se paga en memoria aunque no se use —0,93 GB a 4096 contra 5,40 GB en el
    // maximo de `qwen3:0.6b`— asi que quien escribe una linea tiene que seguir
    // pidiendo 4096.
    assert_eq!(lucy_core::chat::num_ctx(0), 4_096);
    assert_eq!(lucy_core::chat::num_ctx(3_000), 4_096);
    // Y un turno con una captura adjunta tampoco se va al techo: la imagen se
    // cuenta como la cuenta `turns::weight`, no por su base64.
    let con_captura = 1_200 + lucy_core::turns::IMAGE_COST_CHARS;
    assert!(
        lucy_core::chat::num_ctx(con_captura) <= 8_192,
        "una captura vuelve a disparar el contexto: {}",
        lucy_core::chat::num_ctx(con_captura)
    );
}
