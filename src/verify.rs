//! Comprobar que un cambio OCURRIÓ, y no solo que el comando salió con cero.
//!
//! ── LO QUE «HECHO» SIGNIFICABA ──────────────────────────────────────────────
//!
//! Que PowerShell devolvió cero. Y eso no es lo mismo que haber cambiado algo:
//! `Stop-Service` sobre un servicio ya parado sale con cero, `Set-ItemProperty`
//! sobre una rama equivocada sale con cero, y un `New-Item` sobre una ruta que
//! ya existía —con `-Force`— también. Un agente que no comprueba es un generador
//! de comandos con buena educación.
//!
//! ── CÓMO SE COMPRUEBA ───────────────────────────────────────────────────────
//!
//! Lo dice el MODELO, que es quien sabe qué hay que mirar: escribe un `<VERIFY>`
//! junto al `<EXECUTE>`, y el arnés corre esa comprobación ANTES del cambio y
//! DESPUÉS, y compara las dos salidas. Si cambian, el paso hizo algo; si son
//! iguales, no — y eso es un resultado, no un fallo.
//!
//! ── LO QUE ESTO NO PUEDE DECIR ──────────────────────────────────────────────
//!
//! Que el cambio sea el que se quería. Dos salidas distintas prueban que algo se
//! movió, no que se movió bien; y una comprobación que incluya un reloj o un
//! contador cambia sola. Por eso el prompt le pide al modelo una comprobación
//! ESTABLE, y por eso lo que se guarda es «cambió» y no «salió bien».

/// Lo que se sabe del efecto de un paso.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Efecto {
    /// Salió con cero y nadie miró nada. Es lo que había antes de esto, y sigue
    /// siendo lo normal: no todo cambio se puede comprobar con un comando.
    #[default]
    SinComprobar,
    /// Se miró antes y después, y cambió.
    Verificado,
    /// Se miró antes y después, y está igual. El comando no falló: es que no
    /// cambió nada — ya estaba así, o no hizo lo que se creía.
    SinCambio,
    /// No se pudo comprobar, y por qué. Una comprobación que cambia cosas, o que
    /// no llegó a correr.
    NoComprobable(String),
}

impl Efecto {
    /// Una palabra para el operador y para el modelo.
    pub fn etiqueta(&self) -> &'static str {
        match self {
            Self::SinComprobar => "sin comprobar",
            Self::Verificado => "verificado",
            Self::SinCambio => "sin cambio",
            Self::NoComprobable(_) => "no se pudo comprobar",
        }
    }
}

/// Si esta comprobación se puede correr sola: tiene que MIRAR y nada más.
///
/// El arnés la corre DOS VECES y sin que nadie la apruebe —ése es el trato—, así
/// que una comprobación que cambie algo sería un comando destructivo colado por
/// la puerta de al lado, ejecutado dos veces y sin confirmación. Lo decide
/// `destructive::solo_lectura`, que es el mismo criterio con el que el automático
/// decide qué puede correr sin que nadie lo lea, y que ya sabe que una tubería
/// vale lo que su eslabón más caro.
pub fn comprobacion_valida(cmd: &str) -> Result<(), String> {
    let c = cmd.trim();
    if c.is_empty() {
        return Err("la comprobación venía vacía".into());
    }
    // Una comprobación es una mirada, no un script. Con varias líneas no se sabe
    // cuál es la que mira, y `solo_lectura` mira los encadenados de una línea.
    if c.lines().count() > 1 {
        return Err("una comprobación es un comando, no un script de varias líneas".into());
    }
    if !crate::destructive::solo_lectura(c) {
        return Err(format!("«{}» no es de solo lectura, y se corre dos veces sin preguntar", recorta(c)));
    }
    Ok(())
}

/// El efecto, comparando lo que se vio antes y después.
///
/// Se comparan las salidas NORMALIZADAS —espacios del final de cada línea y
/// líneas vacías de los extremos—, porque PowerShell mete relleno distinto según
/// el ancho de la consola y eso haría «cambió» de cualquier cosa.
pub fn efecto(antes: &str, despues: &str) -> Efecto {
    if normaliza(antes) == normaliza(despues) {
        Efecto::SinCambio
    } else {
        Efecto::Verificado
    }
}

/// El efecto cuando además se sabe si la comprobación PUDO correr.
///
/// UNA COMPROBACIÓN QUE FALLA LAS DOS VECES NO DICE «SIGUE IGUAL». Un
/// `Get-Service` con el nombre mal escrito falla antes y después con el mismo
/// texto, y comparar esas dos salidas daría `SinCambio`: una afirmación sobre el
/// sistema sacada de un comando que no llegó a mirarlo. Eso es exactamente la
/// mentira que este módulo viene a quitar, un piso más abajo.
///
/// Fallar solo UNA de las dos veces sí es un cambio, y de los buenos: un
/// `Get-ItemProperty` sobre una clave que no existía falla antes y funciona
/// después justo porque el paso la creó.
pub fn efecto_con(antes: (&str, bool), despues: (&str, bool)) -> Efecto {
    if !antes.1 && !despues.1 {
        let porque = antes.0.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        return Efecto::NoComprobable(if porque.is_empty() {
            "la comprobación falló las dos veces".to_string()
        } else {
            format!("la comprobación falló las dos veces: {}", recorta(porque))
        });
    }
    efecto(antes.0, despues.0)
}

fn normaliza(s: &str) -> String {
    s.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
}

fn recorta(s: &str) -> String {
    if s.chars().count() <= 60 {
        return s.to_string();
    }
    s.chars().take(60).collect::<String>() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_comprobacion_tiene_que_mirar_y_nada_mas() {
        // El arnés la corre DOS VECES y sin que nadie la apruebe: una que cambie
        // algo sería un destructivo colado por la puerta de al lado.
        assert!(comprobacion_valida("Get-Service Spooler").is_ok());
        assert!(comprobacion_valida("Test-Path C:\\temp\\app.log").is_ok());
        assert!(comprobacion_valida("ipconfig /all").is_ok());

        for malo in [
            "Stop-Service Spooler",
            "Get-Service Spooler | Stop-Service",
            "Remove-Item C:\\tmp -Recurse",
            "",
            "   ",
        ] {
            assert!(comprobacion_valida(malo).is_err(), "pasó «{malo}»");
        }
        // UNA RUTA PROTEGIDA TAMPOCO, aunque solo se mire: la lista negra de la
        // casa marca cualquier mención a `System32` —porque lo que se escribe ahí
        // rompe el equipo— y aquí se hereda a propósito. El arnés no va a correr
        // dos veces, y sin que nadie lo apruebe, un comando que la casa considera
        // digno de una persona delante. Comprobarlo a mano sigue siendo posible.
        assert!(comprobacion_valida("Test-Path C:\\Windows\\System32\\drivers").is_err());

        // Y un script de varias líneas no: no se sabe cuál es la que mira, y el
        // criterio de solo lectura trabaja sobre una línea.
        assert!(comprobacion_valida("Get-Service\nStop-Service Spooler").is_err());
    }

    #[test]
    fn el_efecto_sale_de_comparar_antes_y_despues() {
        assert_eq!(efecto("Status: Stopped", "Status: Running"), Efecto::Verificado);
        assert_eq!(efecto("Status: Running", "Status: Running"), Efecto::SinCambio);
        // El relleno de PowerShell cambia con el ancho de la consola: sin
        // normalizar, cualquier cosa «cambiaría».
        assert_eq!(efecto("Name   Status  \nSpooler  Running", "Name   Status\nSpooler  Running "), Efecto::SinCambio);
        assert_eq!(efecto("\n\nStopped\n", "Stopped"), Efecto::SinCambio);
        // Dos vacíos no son un cambio: es lo que pasa cuando la comprobación no
        // encuentra nada ni antes ni después.
        assert_eq!(efecto("", ""), Efecto::SinCambio);
    }

    #[test]
    fn una_comprobacion_que_falla_las_dos_veces_no_comprueba_nada() {
        // El caso real es el nombre mal escrito: dos fallos idénticos comparados
        // dan «sin cambio», que suena a medida y no lo es.
        let e = efecto_con(
            ("Cannot find any service with name 'Spooller'", false),
            ("Cannot find any service with name 'Spooller'", false),
        );
        assert_eq!(e.etiqueta(), "no se pudo comprobar");
        let Efecto::NoComprobable(m) = &e else { panic!("{e:?}") };
        assert!(m.contains("Spooller"), "el motivo no dice qué pasó: {m}");

        // Fallar SOLO antes es el cambio bueno: la clave no existía y el paso la
        // creó.
        assert_eq!(efecto_con(("no existe", false), ("Valor: 1", true)), Efecto::Verificado);
        assert_eq!(efecto_con(("Stopped", true), ("Running", true)), Efecto::Verificado);
        assert_eq!(efecto_con(("Running", true), ("Running", true)), Efecto::SinCambio);
        // Y sin nada que decir se dice igual: lo que no vale es callarlo.
        let e = efecto_con(("", false), ("", false));
        assert_eq!(e.etiqueta(), "no se pudo comprobar");
        let Efecto::NoComprobable(m) = &e else { panic!("{e:?}") };
        assert!(!m.is_empty());
    }

    #[test]
    fn cada_efecto_se_dice_en_una_palabra() {
        // Va al plan, al carril y al turno que vuelve al modelo: los cuatro
        // estados tienen que poder leerse sin abrir nada.
        assert_eq!(Efecto::default(), Efecto::SinComprobar);
        assert_eq!(Efecto::Verificado.etiqueta(), "verificado");
        assert_eq!(Efecto::SinCambio.etiqueta(), "sin cambio");
        assert_eq!(Efecto::NoComprobable("x".into()).etiqueta(), "no se pudo comprobar");
    }
}

