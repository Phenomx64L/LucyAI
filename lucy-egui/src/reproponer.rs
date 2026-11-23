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

/// Una respuesta con los comandos de `texto` —cada uno con su porqué delante y su
/// comprobación detrás— y nada más. Vacía si no hay comandos.
///
/// SE RECONSTRUYE A PARTIR DE LO QUE LEE `extract_tags`, que es lo mismo que
/// leerá `absorb_tags`: así lo que se vuelve a proponer es exactamente lo que se
/// propuso, y no lo que una búsqueda de texto aparte creyera ver.
pub(crate) fn solo_los_comandos(texto: &str) -> String {
    let porques = tags::porques(texto);
    let comprobaciones = tags::comprobaciones(texto);
    let de = |v: &[(usize, String)], i: usize| v.iter().find(|(k, _)| *k == i).map(|(_, s)| s.clone());
    let mut fuera = String::new();
    for (i, t) in tags::extract_tags(texto).into_iter().filter(|t| t.kind.is_execute()).enumerate() {
        if let Some(p) = de(&porques, i) {
            fuera.push_str(&format!("<WHY>{p}</WHY>\n"));
        }
        let nombre = t.kind.name();
        match t.attrs.get("target") {
            Some(h) => fuera.push_str(&format!("<{nombre} target=\"{h}\">{}</{nombre}>\n", t.content)),
            None => fuera.push_str(&format!("<{nombre}>{}</{nombre}>\n", t.content)),
        }
        if let Some(c) = de(&comprobaciones, i) {
            fuera.push_str(&format!("<VERIFY>{c}</VERIFY>\n"));
        }
    }
    fuera
}

impl App {
    /// Vuelve a proponer los comandos de `texto` en la conversación `ti`.
    /// Devuelve cuántos pasos nuevos hay en el plan.
    pub(crate) fn vuelve_a_proponer(&mut self, ti: usize, texto: &str) -> usize {
        let recortada = solo_los_comandos(texto);
        if recortada.is_empty() || ti >= self.tabs.len() {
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
        let r = solo_los_comandos(RESPUESTA);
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
        assert!(solo_los_comandos("Sin comandos, solo texto.").is_empty());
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
