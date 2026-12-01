//! Volver a proponer los comandos de una respuesta.
//!
//! ── POR QUÉ HACE FALTA ──────────────────────────────────────────────────────
//!
//! El plan no se guarda entre arranques, y a propósito: un paso lleva dentro su
//! visto bueno, y devolver al arranque siguiente una aprobación dada antes de un
//! cierre —que a lo mejor fue un cuelgue— es lo que no se debe hacer. Así que tras
//! un reinicio, una respuesta con un comando se queda con el aviso «ya no espera
//! aprobación» y sin forma de recuperarlo más que pidiéndoselo otra vez a Lucy.
//!
//! El plan de la auditoría UI/UX lo pedía así: «un comando que quedó sin aprobar
//! se enseña como "propuesto, no ejecutado" con un botón para volver a
//! proponerlo: ninguna aprobación se guarda». Quedó pendiente de la fase 1; lo
//! encontró la verificación del plan del 22-nov-2026.
//!
//! ── SOLO LOS COMANDOS, Y CON EL CLIC ────────────────────────────────────────
//!
//! Una respuesta lleva más que comandos: ficheros que escribir, memorias,
//! sub-agentes. Volver a pasarla entera por `absorb_tags` repetiría todo eso. Se
//! le pasa una respuesta RECORTADA, con cada comando, su porqué y su comprobación
//! y nada más (`solo_los_comandos`): el guardarraíl los juzga otra vez como si
//! llegaran ahora.
//!
//! Y cada paso vuelto a proponer PIDE EL CLIC, aunque el guardarraíl no dijera
//! nada: tras un reinicio no se sabe si llegó a ejecutarse. Así no lo toma el
//! automático ni el Intro con la caja vacía.

use super::*;
use lucy_core::agent::{StepStatus, TraceEntry};
use lucy_core::tags;

/// Un comando de una respuesta tal como lo lee `absorb_tags`: la etiqueta, el
/// cuerpo, el equipo, y el porqué y la comprobación que se le pegan.
#[derive(Clone, Debug, PartialEq)]
struct Comando {
    kind: tags::TagKind,
    content: String,
    target: Option<String>,
    porque: Option<String>,
    comprobacion: Option<String>,
}

/// La respuesta recortada y cuántos comandos de la original se quedaron fuera.
pub(crate) struct Recortada {
    pub(crate) texto: String,
    pub(crate) fuera: usize,
}

/// Los comandos de `texto`, en el orden de `extract_tags`, con lo que se les pega.
fn comandos_de(texto: &str) -> Vec<Comando> {
    let porques = tags::porques(texto);
    let comprobaciones = tags::comprobaciones(texto);
    let de = |v: &[(usize, String)], i: usize| v.iter().find(|(k, _)| *k == i).map(|(_, s)| s.clone());
    tags::extract_tags(texto)
        .into_iter()
        .filter(|t| t.kind.is_execute())
        .enumerate()
        .map(|(i, t)| Comando {
            kind: t.kind,
            target: t.attrs.get("target").cloned(),
            content: t.content,
            porque: de(&porques, i),
            comprobacion: de(&comprobaciones, i),
        })
        .collect()
}

/// Lo que `absorb_tags` sacaría de `texto`, si lo ÚNICO que hay en él son
/// comandos con su porqué y su comprobación. `None` en cuanto aparece cualquier
/// otra etiqueta —TOOL, CANCEL, REMEMBER, LEARN, FILECONTENT, THOUGHT— o un
/// porqué o una comprobación que no se pegan a ningún comando.
///
/// ES LA MISMA LECTURA QUE HARÁ `absorb_tags`, y por eso sirve de prueba: lo que
/// aquí sale igual es lo que allí se va a cumplir, y nada más.
fn lee(texto: &str) -> Option<Vec<Comando>> {
    use tags::TagKind;
    let etiquetas = tags::extract_tags(texto);
    if etiquetas.iter().any(|t| !(t.kind.is_execute() || matches!(t.kind, TagKind::Why | TagKind::Verify))) {
        return None;
    }
    // Un porqué o una comprobación de más se quedaría sin paso, o se pegaría al
    // de al lado: lo vuelto a proponer ya no sería lo que se propuso.
    let cuantas = |k: TagKind| etiquetas.iter().filter(|t| t.kind == k).count();
    if cuantas(TagKind::Why) != tags::porques(texto).len()
        || cuantas(TagKind::Verify) != tags::comprobaciones(texto).len()
    {
        return None;
    }
    Some(comandos_de(texto))
}

/// Un comando escrito otra vez, con su porqué delante y su comprobación detrás.
///
/// LAS COMILLAS DEL EQUIPO SE ELIGEN POR EL VALOR. `tags::attr` acepta las dos y
/// lee hasta la siguiente igual, así que `target='SRV-PRUEBAS" x'` es el equipo
/// `SRV-PRUEBAS" x`. Escrito siempre con comillas dobles salía
/// `target="SRV-PRUEBAS" x"`, que se lee `SRV-PRUEBAS`: el original iba a un
/// equipo que no está dado de alta —`run_step` se negaba con «Equipo
/// desconocido»— y el vuelto a proponer, a uno que sí. Con las dos comillas
/// dentro no hay forma de escribirlo que se lea igual, y no se escribe.
fn escribe(c: &Comando) -> Option<String> {
    let nombre = c.kind.name();
    let abre = match &c.target {
        None => format!("<{nombre}>"),
        Some(h) if !h.contains('"') => format!("<{nombre} target=\"{h}\">"),
        Some(h) if !h.contains('\'') => format!("<{nombre} target='{h}'>"),
        Some(_) => return None,
    };
    let mut s = String::new();
    if let Some(p) = &c.porque {
        s.push_str(&format!("<WHY>{p}</WHY>\n"));
    }
    s.push_str(&format!("{abre}{}</{nombre}>\n", c.content));
    if let Some(v) = &c.comprobacion {
        s.push_str(&format!("<VERIFY>{v}</VERIFY>\n"));
    }
    Some(s)
}

/// Una respuesta con los comandos de `texto` —cada uno con su porqué delante y su
/// comprobación detrás— y nada más. Vacía si no hay comandos.
///
/// SE RECONSTRUYE A PARTIR DE LO QUE LEE `extract_tags`, que es lo mismo que
/// leerá `absorb_tags`: así lo que se vuelve a proponer es exactamente lo que se
/// propuso, y no lo que una búsqueda de texto aparte creyera ver.
///
/// ── Y SE VUELVE A LEER LO ESCRITO, DOS VECES ────────────────────────────────
///
/// Copiar el cuerpo tal cual no bastaba: `extract_tags` busca cada clase de
/// etiqueta por separado y encuentra también las que van DENTRO de un comando.
/// `<EXECUTE>Get-Date <TOOL>readfile:…</TOOL></EXECUTE>` volvía de aquí con su
/// `TOOL`, y `absorb_tags` la cumplía con cada pulsación: leía el fichero y abría
/// un turno de pago; un `<CANCEL>` metido caducaba una cola ya aprobada; un
/// `<REMEMBER>` escribía en el perfil. Todo con un botón que promete «No se
/// ejecuta nada sin tu clic».
///
/// Así que cada comando se escribe aparte y se vuelve a leer: si no sale
/// EXACTAMENTE él, con su porqué y su comprobación y nada más, se queda fuera
/// (la construcción). Y al final se lee la respuesta entera contra la lista de
/// los que entraron (la red): un tramo de código que un comando abre y que en la
/// original cerraba la prosa de en medio esconde los de detrás, y eso solo se ve
/// juntándolos. Si la red no casa, no se vuelve a proponer nada.
pub(crate) fn solo_los_comandos(texto: &str) -> Recortada {
    let todos = comandos_de(texto);
    let mut dentro: Vec<Comando> = Vec::new();
    let mut fuera = String::new();
    for c in &todos {
        let Some(s) = escribe(c) else { continue };
        if lee(&s).as_deref() == Some(std::slice::from_ref(c)) {
            fuera.push_str(&s);
            dentro.push(c.clone());
        }
    }
    if lee(&fuera).as_deref() != Some(dentro.as_slice()) {
        return Recortada { texto: String::new(), fuera: todos.len() };
    }
    Recortada { texto: fuera, fuera: todos.len() - dentro.len() }
}

impl App {
    /// Vuelve a proponer los comandos de `texto` en la conversación `ti`.
    /// Devuelve cuántos pasos nuevos hay en el plan.
    pub(crate) fn vuelve_a_proponer(&mut self, ti: usize, texto: &str) -> usize {
        if ti >= self.tabs.len() {
            return 0;
        }
        let Recortada { texto: recortada, fuera } = solo_los_comandos(texto);
        // LO QUE SE QUEDA FUERA SE DICE. Sin esto, pulsar el botón sobre una
        // respuesta cuyo único comando lleva otra etiqueta dentro no hacía nada
        // visible, y el operador volvería a pulsarlo.
        if fuera > 0 {
            self.tabs[ti].ws.trace_push(TraceEntry {
                phase: "info".into(),
                label: i18n::tr("Comandos que no se vuelven a proponer").into(),
                detail: i18n::trf(
                    "{n} no se pueden volver a escribir tal cual: llevan dentro otra etiqueta, o su equipo se leería distinto.",
                    &[("n", &fuera.to_string())],
                ),
                ..Default::default()
            });
        }
        if recortada.is_empty() {
            return 0;
        }
        let antes = self.tabs[ti].ws.plan.len();
        let uid = self.tabs[ti].uid;
        self.absorb_tags(uid, &recortada);
        let motivo = i18n::tr(
            "Vuelto a proponer: no se sabe si llegó a ejecutarse antes, así que se aprueba con el clic.",
        );
        let t = &mut self.tabs[ti];
        let nuevos = t.ws.plan.len().saturating_sub(antes);
        for p in t.ws.plan.iter_mut().skip(antes) {
            if p.status == StepStatus::Pending && p.needs_human.is_none() {
                p.needs_human = Some(motivo.to_string());
            }
        }
        t.ws.trace_push(TraceEntry {
            phase: "info".into(),
            label: i18n::tr("Vuelto a proponer por el operador").into(),
            detail: i18n::trf("{n} pasos", &[("n", &nuevos.to_string())]),
            ..Default::default()
        });
        nuevos
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucy_core::tags::TagKind;

    const RESPUESTA: &str = "Miro los servicios.\n<WHY>ver cuáles están parados</WHY>\n\
        <EXECUTE>Get-Service | Where Status -eq Stopped</EXECUTE>\n\
        <VERIFY>Get-Service Spooler</VERIFY>\n\
        <REMEMBER>el spooler falla los lunes</REMEMBER>\n\
        <TOOL>writefile:C:\\temp\\x.txt|||hola</TOOL>\n\
        <EXECUTE_REMOTE target=\"SRV-DC01\">Restart-Service W3SVC</EXECUTE_REMOTE>";

    #[test]
    fn la_respuesta_recortada_lleva_los_mismos_comandos_y_nada_mas() {
        let Recortada { texto: r, fuera } = solo_los_comandos(RESPUESTA);
        assert_eq!(fuera, 0, "se queda fuera un comando limpio: {r}");
        let original: Vec<_> = tags::extract_tags(RESPUESTA).into_iter().filter(|t| t.kind.is_execute()).collect();
        let recortada = tags::extract_tags(&r);
        assert!(recortada.iter().all(|t| t.kind.is_execute() || matches!(t.kind, TagKind::Why | TagKind::Verify)),
            "la recortada lleva algo que no es un comando: {r}");
        let comandos: Vec<_> = recortada.iter().filter(|t| t.kind.is_execute()).collect();
        assert_eq!(comandos.len(), original.len());
        for (a, b) in original.iter().zip(comandos) {
            assert_eq!((a.kind, &a.content, a.attrs.get("target")), (b.kind, &b.content, b.attrs.get("target")));
        }
        // El porqué y la comprobación van con el mismo comando.
        assert_eq!(tags::porques(&r), tags::porques(RESPUESTA));
        assert_eq!(tags::comprobaciones(&r), tags::comprobaciones(RESPUESTA));
        assert!(solo_los_comandos("Sin comandos, solo texto.").texto.is_empty());
    }

    #[test]
    fn el_equipo_vuelto_a_proponer_es_el_mismo_aunque_lleve_comillas() {
        // EL CASO DE LA REVISIÓN: comillas simples con una doble dentro. Escrito
        // con comillas dobles se leía `SRV-PRUEBAS`, que sí está dado de alta.
        let original = "<EXECUTE_REMOTE target='SRV-PRUEBAS\" x'>Restart-Service W3SVC</EXECUTE_REMOTE>\n\
             <EXECUTE_REMOTE target=\"SRV-'WEB\">Get-Date</EXECUTE_REMOTE>";
        let destinos = |t: &str| -> Vec<Option<String>> {
            tags::extract_tags(t).into_iter().filter(|t| t.kind.is_execute()).map(|t| t.attrs.get("target").cloned()).collect()
        };
        let quiero = vec![Some("SRV-PRUEBAS\" x".to_string()), Some("SRV-'WEB".to_string())];
        assert_eq!(destinos(original), quiero, "el arnés no prueba nada: la original no lleva esos equipos");
        let r = solo_los_comandos(original);
        assert_eq!(r.fuera, 0, "se queda fuera un comando que se puede escribir igual: {}", r.texto);
        assert_eq!(destinos(&r.texto), quiero, "el equipo cambia al volver a proponerlo:\n{}", r.texto);
        // Y el paso que nace va a ESE equipo, no al que se lee recortando.
        let mut app = App::new_con(None, false);
        assert_eq!(app.vuelve_a_proponer(0, original), 2);
        assert_eq!(app.tabs[0].ws.plan[0].host, "SRV-PRUEBAS\" x", "el paso va a otro equipo");
        assert_eq!(app.tabs[0].ws.plan[1].host, "SRV-'WEB");
        // CON LAS DOS COMILLAS no se puede escribir de forma que se lea igual: no
        // se escribe. `extract_tags` no devuelve nunca un equipo así, así que se
        // prueba la pieza que escribe.
        let c = Comando {
            kind: TagKind::ExecuteRemote,
            content: "Get-Date".into(),
            target: Some("SRV\"'x".into()),
            porque: None,
            comprobacion: None,
        };
        assert_eq!(escribe(&c), None);
    }

    /// Una respuesta con cuatro comandos que llevan otra etiqueta dentro y uno
    /// limpio al final.
    const CON_ETIQUETAS_DENTRO: &str = "<EXECUTE>Get-Date <TOOL>readfile:C:\\no-existe\\secreto.txt</TOOL></EXECUTE>\n\
        <EXECUTE>Get-Service # <CANCEL>ya no</CANCEL></EXECUTE>\n\
        <EXECUTE>Get-Volume <REMEMBER>servidor: sql01</REMEMBER></EXECUTE>\n\
        <EXECUTE>Get-Item x <TOOL>writefile:C:\\no-existe\\y.txt</TOOL><FILECONTENT>hola</FILECONTENT></EXECUTE>\n\
        <WHY>ver la hora</WHY>\n<EXECUTE>Get-Date -Format o</EXECUTE>\n<VERIFY>Get-Date</VERIFY>";

    #[test]
    fn un_comando_con_otra_etiqueta_dentro_no_se_vuelve_a_proponer() {
        // La lectura de `absorb_tags` ve, además de los cinco comandos, la TOOL,
        // el CANCEL, el REMEMBER y la FILECONTENT de dentro: es lo que se repetía.
        let todas = tags::extract_tags(CON_ETIQUETAS_DENTRO);
        for k in [TagKind::Tool, TagKind::Cancel, TagKind::Remember, TagKind::FileContent] {
            assert!(todas.iter().any(|t| t.kind == k), "el arnés no prueba nada: no hay {k:?} dentro");
        }
        let r = solo_los_comandos(CON_ETIQUETAS_DENTRO);
        assert_eq!(r.fuera, 4, "{}", r.texto);
        let quedan = tags::extract_tags(&r.texto);
        assert!(
            quedan.iter().all(|t| t.kind.is_execute() || matches!(t.kind, TagKind::Why | TagKind::Verify)),
            "la recortada lleva algo que no es un comando: {}",
            r.texto
        );
        let comandos: Vec<_> = quedan.iter().filter(|t| t.kind.is_execute()).map(|t| t.content.as_str()).collect();
        assert_eq!(comandos, ["Get-Date -Format o"], "{}", r.texto);
        // EL LIMPIO SIGUE, con su porqué y su comprobación.
        assert_eq!(tags::porques(&r.texto), [(0, "ver la hora".to_string())]);
        assert_eq!(tags::comprobaciones(&r.texto), [(0, "Get-Date".to_string())]);
        // Y LO MISMO DENTRO DEL PORQUÉ O DE LA COMPROBACIÓN, que viajan con el
        // comando: el comando se queda fuera con ellos.
        for otra in [
            "<EXECUTE>Get-Date</EXECUTE>\n<VERIFY>Get-Date <TOOL>readfile:C:\\no-existe\\x</TOOL></VERIFY>",
            "<WHY>mirar <CANCEL>ya no</CANCEL></WHY>\n<EXECUTE>Get-Date</EXECUTE>",
        ] {
            let r = solo_los_comandos(otra);
            assert!(r.texto.is_empty() && r.fuera == 1, "«{otra}» vuelve como: {}", r.texto);
        }
    }

    #[test]
    fn volver_a_proponer_no_cumple_las_etiquetas_de_dentro_de_un_comando() {
        // LO QUE SE CUMPLÍA, mirado en la aplicación: una cola ya aprobada que un
        // CANCEL caducaba, un turno que una TOOL de lectura abría, una memoria y un
        // fichero propuesto. Con el idioma fijo: las trazas van traducidas.
        let _i = i18n::turno_del_idioma();
        let mut app = App::new_con(None, false);
        let uid = app.tabs[0].uid;
        app.absorb_tags(uid, "<EXECUTE>Get-Process</EXECUTE>");
        let cola = app.tabs[0].ws.plan[0].id.clone();
        assert_eq!(app.tabs[0].ws.plan_aprueba(std::slice::from_ref(&cola)), 1);
        // SIN RED: con las vueltas de herramienta agotadas, `mandar_resultados`
        // deja el resultado en el hilo y no abre el turno. El hilo es lo que se
        // mira.
        app.tabs[0].tool_loops = app.max_loops;
        let hilo = app.tabs[0].log.len();
        let ficheros = app.tabs[0].ws.artifacts.len();
        let trazas = app.tabs[0].ws.trace.len();
        let n = app.vuelve_a_proponer(0, CON_ETIQUETAS_DENTRO);
        let t = &app.tabs[0];
        assert_eq!(n, 1, "{:?}", t.ws.plan);
        let p = t.ws.plan.iter().find(|p| p.id == cola).unwrap();
        assert!(p.status == StepStatus::Pending && p.aprobado, "un CANCEL de dentro ha caducado la cola: {p:?}");
        assert_eq!(t.log.len(), hilo, "una TOOL de dentro ha leído un fichero y lo ha mandado a Lucy");
        assert_eq!(t.ws.artifacts.len(), ficheros, "una TOOL de dentro ha propuesto un fichero");
        // EN EL CARRIL, solo lo de volver a proponer: lo que se quedó fuera y lo
        // que entró. Ni «Aprendido», ni «Pasos retirados», ni la herramienta.
        let nuevas: Vec<_> = t.ws.trace[trazas..].iter().map(|e| e.label.as_str()).collect();
        assert_eq!(
            nuevas,
            [i18n::tr("Comandos que no se vuelven a proponer"), i18n::tr("Vuelto a proponer por el operador")],
            "se ha cumplido algo más que los comandos"
        );
    }

    #[test]
    fn la_red_no_deja_pasar_lo_que_solo_se_ve_al_juntarlos() {
        // Cada comando, escrito solo, se lee igual. Juntos no: el tramo de código
        // que abre el primero lo cerraba la prosa de en medio, y en la recortada
        // ya no hay prosa, así que esconde el segundo.
        let original = "<EXECUTE>echo ```</EXECUTE> y luego ``` cierra.\n<EXECUTE>Get-Date</EXECUTE>";
        assert_eq!(comandos_de(original).len(), 2, "el arnés no prueba nada: la original no lleva dos");
        for c in comandos_de(original) {
            let s = escribe(&c).unwrap();
            assert_eq!(lee(&s), Some(vec![c]), "el arnés no prueba la red: uno solo ya no se lee igual");
        }
        let r = solo_los_comandos(original);
        assert!(r.texto.is_empty(), "se vuelve a proponer algo que no es lo que se propuso: {}", r.texto);
        assert_eq!(r.fuera, 2);
        // Y la lectura de la red ve lo que se cuela: con una etiqueta de más, nada.
        assert_eq!(lee("<EXECUTE>Get-Date</EXECUTE>\n<CANCEL>x</CANCEL>"), None);
        assert_eq!(lee("<VERIFY>Get-Date</VERIFY>\n<EXECUTE>Get-Date</EXECUTE>"), None, "una comprobación suelta");
    }

    #[test]
    fn volver_a_proponer_da_pasos_que_piden_el_clic_y_no_toca_nada_mas() {
        let mut app = App::new_con(None, false);
        let memorias = app.tabs[0].ws.artifacts.len();
        let n = app.vuelve_a_proponer(0, RESPUESTA);
        assert_eq!(n, 2, "no se proponen los dos comandos");
        let plan = app.tabs[0].ws.plan.clone();
        assert!(plan.iter().all(|p| p.status == StepStatus::Pending), "{plan:?}");
        // CON EL CLIC: ni el automático ni el Intro los toman.
        assert!(plan.iter().all(|p| p.needs_human.is_some()), "un paso vuelto a proponer no pide el clic");
        assert!(plan.iter().all(|p| !se_aprueba_con_intro(p)));
        app.tabs[0].auto = true;
        assert!(paso_que_espera(&app.tabs[0].ws.plan, true).is_some(), "con el automático, la tarjeta desaparece");
        // Y NADA MÁS: ni el fichero ni la memoria de la respuesta.
        assert_eq!(app.tabs[0].ws.artifacts.len(), memorias, "se ha vuelto a proponer el fichero");
        assert_eq!(plan[0].porque, "ver cuáles están parados", "el porqué no viaja");
        assert!(!plan[0].comprobacion.is_empty(), "la comprobación no viaja");
        assert_eq!(plan[1].host, "SRV-DC01");
    }

    #[test]
    fn lo_que_el_guardarrail_bloquea_sigue_bloqueado() {
        let mut app = App::new_con(None, false);
        // Uno que el guardarraíl bloquea para Lucy, sacado de sus propias pruebas
        // (`lucy_core::guard`): el juicio se repite, no se hereda.
        app.vuelve_a_proponer(0, "<EXECUTE>%COMSPEC% /c whoami</EXECUTE>");
        assert!(
            app.tabs[0].ws.plan.iter().all(|p| p.status != StepStatus::Pending),
            "un comando bloqueado ha vuelto como pendiente: {:?}",
            app.tabs[0].ws.plan
        );
    }
}
