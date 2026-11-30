//! El canal por el que Lucy puede decirte algo cuando no la estás mirando.
//!
//! LA MITAD QUE FALTABA PARA QUE VIGILAR SIRVIERA DE ALGO. La cara nueva no
//! tiene ni toast, ni bandeja, ni nada: todo lo que Lucy sabe hay que ir a
//! buscarlo abriendo una pestaña. La V1 sí tenía —`tauri-plugin-notification`—
//! y al cambiar de cara se quedó atrás. Un vigilante por muy listo que sea no
//! sirve de nada sin por dónde hablar, así que esto va ANTES que el vigilante.
//!
//! ── EL TOAST ES LA ENTREGA, NO EL REGISTRO ──────────────────────────────────
//!
//! Es la decisión que ordena todo lo demás. Un aviso se ANOTA EN DISCO primero y
//! se intenta enseñar después, y en ese orden exacto:
//!
//! ```text
//!   1. se escribe la fila           <- pase lo que pase, el operador puede enterarse
//!   2. se intenta el toast          <- puede fallar por seis motivos distintos
//!   3. se anota cómo fue la entrega <- para poder mirar si el canal va bien
//! ```
//!
//! Porque un toast se pierde por motivos que no son culpa de nadie: el Asistente
//! de concentración está puesto, las notificaciones de la aplicación están
//! apagadas, la sesión está bloqueada, o el operador no estaba delante. Si el
//! toast fuera el único registro, «Lucy no avisó» y «Lucy avisó y no había nadie
//! mirando» serían indistinguibles — y la primera vez que pasara lo segundo, el
//! operador dejaría de fiarse del vigilante entero.
//!
//! Con la fila puesta, un aviso sigue estando aunque nadie lo viera pasar, y
//! aunque el centro de notificaciones de Windows lo borre —lo hace: tiene tope
//! por aplicación y el operador puede vaciarlo con un botón.
//!
//! ── LO QUE HACE WINDOWS, MEDIDO ─────────────────────────────────────────────
//!
//! El globo aparece y ADEMÁS queda archivado en el centro de notificaciones,
//! atribuido a «Lucy», sin instalar nada y sin que el AUMID esté declarado por
//! ningún acceso directo. Comprobado en el propio `wpndatabase.db`: handler
//! `IvanEduardoLuna.Lucy` y sus filas.
//!
//! Esto costó dos conclusiones equivocadas antes de salir bien, y las dos por lo
//! mismo, así que queda escrito: esa base va en modo WAL, y copiar solo el
//! `.db` sin su `-wal` no da un error ni una base rota — da una base
//! PERFECTAMENTE VÁLIDA con los datos de hace horas. Así que la comprobación
//! contestaba «no llegó» mirando una foto anterior a mandarlo. El peor modo de
//! fallo que hay es el que no se parece a un fallo.
//!
//! Lo que sigue sin poder comprobarse desde código es si el globo se VE: las
//! tres vías de la API contestan lo mismo pase lo que pase. Por eso
//! `diagnostico` acaba preguntándoselo a quien está delante.
//!
//! ── POR QUÉ POWERSHELL Y NO UN CRATE DE WINRT ───────────────────────────────
//!
//! Por lo mismo que `elevate` lanza el UAC con PowerShell en vez de traerse una
//! biblioteca de COM, y que `health` mide por CIM: la casa ya tiene un canal al
//! sistema que está probado, y meter enlaces de WinRT en un crate que compila
//! también fuera de Windows cuesta más de lo que ahorra. Son doscientos
//! milisegundos por aviso, y esto se dispara unas cuantas veces al día.
//!
//! El script viaja en base64 UTF-16LE dentro de `-EncodedCommand`, igual que el
//! de la elevación y el de WinRM, para que ni un nombre de servicio con comillas
//! pueda cerrar lo que lo rodea.
//!
//! ── EL CANAL ENTREGA, NO DECIDE ─────────────────────────────────────────────
//!
//! Aquí NO se decide si un aviso merece salir. No hay silencio nocturno, ni
//! antirrepetición, ni prioridades. Eso es de la capa de arriba, y mezclarlo
//! aquí haría imposible probar las dos cosas por separado — además de que un
//! canal que se calla cosas por su cuenta es un canal en el que no se confía.
//!
//! Lo único que este módulo aporta a esa decisión es memoria: guarda la `clave`
//! de cada aviso y `ultimo_de` dice cuándo se mandó por última vez uno con esa
//! clave. Con eso, quien decide puede decidir.

use crate::thresholds::Nivel;

/// La identidad con la que Windows atribuye el toast.
///
/// TIENE QUE COINCIDIR CON LA DEL INSTALADOR, letra por letra. Windows no
/// enseña un toast de un AUMID que no conozca, y solo lo conoce si hay un
/// acceso directo en el menú de inicio que lo declare — por eso el `.wxs` y el
/// `.nsi` le ponen `System.AppUserModel.ID` al suyo con esta misma cadena. Si
/// las dos dejan de coincidir, el toast deja de salir y no hay ningún error que
/// lo explique: simplemente no aparece.
///
/// Un test comprueba que el instalador la sigue llevando.
pub const AUMID: &str = "IvanEduardoLuna.Lucy";

/// Lo que se quiere decir.
#[derive(Debug, Clone, PartialEq)]
pub struct Aviso {
    pub titulo: String,
    pub cuerpo: String,
    /// Reutiliza la escala de `thresholds` A PROPÓSITO. Ese módulo existe porque
    /// había tres escalas distintas para el mismo dato en la misma pantalla;
    /// inventar aquí una cuarta para los avisos sería repetir el error con más
    /// convicción.
    pub nivel: Nivel,
    /// De qué equipo habla. Vacío = éste.
    pub equipo: String,
    /// De qué va, para que quien decide pueda saber si ya lo dijo. No se enseña.
    ///
    /// Algo estable y estrecho: `disco:C:` y no `disco al 94 %`, porque la
    /// segunda cambia con cada medida y entonces todo aviso es nuevo.
    pub clave: String,
}

impl Aviso {
    pub fn nuevo(titulo: impl Into<String>, cuerpo: impl Into<String>) -> Self {
        Self {
            titulo: titulo.into(),
            cuerpo: cuerpo.into(),
            nivel: Nivel::Aviso,
            equipo: String::new(),
            clave: String::new(),
        }
    }

    pub fn con_nivel(mut self, n: Nivel) -> Self {
        self.nivel = n;
        self
    }

    pub fn en_equipo(mut self, e: &str) -> Self {
        self.equipo = e.to_string();
        self
    }

    pub fn con_clave(mut self, c: &str) -> Self {
        self.clave = c.to_string();
        self
    }
}

/// Cómo acabó el intento de enseñarlo.
///
/// NO HAY UN «ENSEÑADO» Y ES A PROPÓSITO. Windows no dice si un toast apareció
/// en pantalla, y lo he comprobado de las tres maneras que hay:
///
/// ```text
///   CreateToastNotifier con un AUMID que no existe   NO lanza
///   .Setting sobre ese mismo notificador             dice «Enabled»
///   .Show(toast)                                     vuelve sin error
/// ```
///
/// Las tres dicen lo mismo pase lo que pase, así que ninguna sirve para
/// distinguir un aviso que salió de uno que no. Un `Enseñado` en este enum sería
/// una afirmación que nadie ha comprobado, y en un canal de avisos esa mentira
/// es cara: el operador dejaría de mirar el registro creyendo que ya se le
/// avisó.
///
/// Lo único que se puede afirmar es que la llamada se hizo, y eso es lo que dice
/// `Intentado`. Si además el aviso QUEDA en el centro de notificaciones lo
/// contesta `diagnostico`, que es otra pregunta —ver su cabecera— y demasiado
/// cara para hacerla en cada aviso.
#[derive(Debug, Clone, PartialEq)]
pub enum Entrega {
    /// El sistema aceptó la llamada sin quejarse. NO garantiza que se viera.
    Intentado,
    /// Ni siquiera se pudo intentar, y por qué. El aviso sigue en el registro.
    NoSePudo(String),
}

impl Entrega {
    pub fn se_intento(&self) -> bool {
        matches!(self, Entrega::Intentado)
    }
}

/// Una fila del registro de avisos.
#[derive(Debug, Clone, PartialEq)]
pub struct Registrado {
    pub id: i64,
    pub ts: i64,
    pub titulo: String,
    pub cuerpo: String,
    pub nivel: Nivel,
    pub equipo: String,
    pub clave: String,
    /// `true` si el toast salió. `false` = está solo en el registro.
    pub enseñado: bool,
    /// Por qué no se pudo enseñar. Vacío si salió. `CALLADO_AL_ARRANCAR` si no
    /// se intentó a propósito: ver `se_callo`.
    pub motivo: String,
    pub visto: bool,
}

/// El `motivo` de un aviso que se apuntó SIN GLOBO A PROPÓSITO, por el silencio
/// del arranque. Ver `apunta`.
pub const CALLADO_AL_ARRANCAR: &str = "callado al arrancar";

impl Registrado {
    /// El globo no salió porque se calló a propósito: no es un fallo.
    ///
    /// EN EL DATO Y NO EN LA VISTA. `apunta` dejaba la fila con `enseñado = 0` y
    /// el motivo vacío —los DEFAULT del esquema—, que es exactamente como queda
    /// un globo que falló sin decir por qué. La bandeja de Configuración y el
    /// texto del ticket leían las dos cosas igual, y cada aviso encontrado en los
    /// dos primeros minutos salía como «el globo no llegó: —», en ámbar y en el
    /// portapapeles. El núcleo decía «callado» con un cero y el shell leía
    /// «falló».
    pub fn se_callo(&self) -> bool {
        !self.enseñado && self.motivo == CALLADO_AL_ARRANCAR
    }

    /// Se intentó enseñar y no salió: lo que merece el «el globo no llegó».
    pub fn fallo_el_globo(&self) -> bool {
        !self.enseñado && !self.se_callo()
    }
}

pub fn ensure_schema() -> Result<(), String> {
    crate::with_db(|c| {
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS avisos (
                 id       INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts       INTEGER NOT NULL,
                 titulo   TEXT    NOT NULL,
                 cuerpo   TEXT    NOT NULL DEFAULT '',
                 nivel    INTEGER NOT NULL DEFAULT 1,
                 equipo   TEXT    NOT NULL DEFAULT '',
                 clave    TEXT    NOT NULL DEFAULT '',
                 enseñado INTEGER NOT NULL DEFAULT 0,
                 motivo   TEXT    NOT NULL DEFAULT '',
                 visto    INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS idx_avisos_ts ON avisos(ts DESC);
             CREATE INDEX IF NOT EXISTS idx_avisos_clave ON avisos(clave, ts DESC);
             CREATE INDEX IF NOT EXISTS idx_avisos_sin_ver ON avisos(visto, ts DESC);",
        )
        .map_err(|e| format!("notify: esquema: {e}"))
    })
}

fn ahora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn a_num(n: Nivel) -> i64 {
    match n {
        Nivel::Ok => 0,
        Nivel::Aviso => 1,
        Nivel::Critico => 2,
    }
}

fn de_num(n: i64) -> Nivel {
    match n {
        0 => Nivel::Ok,
        2 => Nivel::Critico,
        _ => Nivel::Aviso,
    }
}

/// Anota el aviso y trata de enseñarlo. BLOQUEANTE: quien llama ya está en un
/// hilo, porque el toast lanza un PowerShell.
///
/// EL ORDEN IMPORTA Y ES EL DE LA CABECERA. Primero la fila, después la
/// pantalla. Si esto se invirtiera, un fallo del toast se llevaría por delante
/// el aviso entero y nadie se enteraría nunca de que hubo algo que contar.
pub fn envia(a: &Aviso) -> Entrega {
    // Si ni siquiera se puede escribir la fila, se sigue intentando el toast: un
    // aviso en pantalla sin registro es peor que con él, pero muchísimo mejor
    // que ningún aviso. De ahí el `.ok()` en vez de un `?`.
    let id = anota(a).ok();
    let entrega = enseña(a);
    if let Some(id) = id {
        let _ = marca_entrega(id, &entrega);
    }
    entrega
}

/// Anota el aviso SIN enseñarlo: queda en la bandeja, sin globo.
///
/// PARA EL SILENCIO DEL ARRANQUE. Al abrir, Lucy lanzaba dos notificaciones de
/// Windows en el primer minuto (hallazgo E1 de la auditoría UI/UX): todo lo que el
/// vigilante encontraba en su primera pasada, que suele ser lo que ya estaba así
/// antes de abrirla. Lo que se encuentra al abrir se cuenta en la pantalla —la
/// franja «Atención» del tablero—, no con globos. Quien decide cuándo callar es el
/// shell (`watch::manda_con`).
///
/// LA FILA DICE QUE SE CALLÓ, con `CALLADO_AL_ARRANCAR` en el motivo y en el
/// mismo INSERT. Sin él quedaba igual que un globo fallido —ver
/// `Registrado::se_callo`— y la bandeja lo pintaba como tal.
pub fn apunta(a: &Aviso) -> Result<i64, String> {
    anota_con(a, CALLADO_AL_ARRANCAR)
}

fn anota(a: &Aviso) -> Result<i64, String> {
    anota_con(a, "")
}

fn anota_con(a: &Aviso, motivo: &str) -> Result<i64, String> {
    ensure_schema()?;
    crate::with_db(|c| {
        c.execute(
            "INSERT INTO avisos (ts, titulo, cuerpo, nivel, equipo, clave, motivo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                ahora(),
                a.titulo,
                a.cuerpo,
                a_num(a.nivel),
                a.equipo,
                a.clave,
                motivo
            ],
        )
        .map_err(|e| format!("notify: anotar: {e}"))?;
        Ok(c.last_insert_rowid())
    })
}

fn marca_entrega(id: i64, e: &Entrega) -> Result<(), String> {
    let (ok, motivo) = match e {
        Entrega::Intentado => (1_i64, String::new()),
        Entrega::NoSePudo(m) => (0, m.clone()),
    };
    crate::with_db(|c| {
        c.execute(
            "UPDATE avisos SET enseñado = ?2, motivo = ?3 WHERE id = ?1",
            rusqlite::params![id, ok, motivo],
        )
        .map_err(|e| format!("notify: entrega: {e}"))?;
        Ok(())
    })
}

/// Los avisos que el operador no ha marcado como vistos, el más reciente
/// primero.
pub fn sin_ver(limite: usize) -> Vec<Registrado> {
    if ensure_schema().is_err() {
        return Vec::new();
    }
    crate::with_db(|c| {
        let mut st = c
            .prepare(
                "SELECT id, ts, titulo, cuerpo, nivel, equipo, clave, enseñado, motivo, visto
                 FROM avisos WHERE visto = 0 ORDER BY ts DESC, id DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let v = st
            .query_map([limite.clamp(1, 500) as i64], |r| {
                Ok(Registrado {
                    id: r.get(0)?,
                    ts: r.get(1)?,
                    titulo: r.get(2)?,
                    cuerpo: r.get(3)?,
                    nivel: de_num(r.get(4)?),
                    equipo: r.get(5)?,
                    clave: r.get(6)?,
                    enseñado: r.get::<_, i64>(7)? != 0,
                    motivo: r.get(8)?,
                    visto: r.get::<_, i64>(9)? != 0,
                })
            })
            .map_err(|e| e.to_string())?
            .filter_map(|x| x.ok())
            .collect();
        Ok(v)
    })
    .unwrap_or_default()
}

/// Cuántos hay sin ver. Es lo que pinta la insignia.
pub fn cuantos_sin_ver() -> usize {
    if ensure_schema().is_err() {
        return 0;
    }
    crate::with_db(|c| {
        c.query_row("SELECT COUNT(*) FROM avisos WHERE visto = 0", [], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())
    })
    .map(|n| n as usize)
    .unwrap_or(0)
}

/// Marca como vistos los avisos de `ids` — los que se le han ENSEÑADO.
///
/// ── POR QUÉ POR LISTA Y NO «TODOS» ──────────────────────────────────────────
///
/// Antes esto aceptaba `None` con el sentido de «todos», y el único botón que lo
/// llamaba decía «Marcar leídos» al lado de un CONTADOR: el operador veía un
/// número y lo ponía a cero sin haber leído ninguno. El vigilante detecta un
/// disco lleno, el globo de Windows se va de la pantalla —y Windows no dice si
/// se entregó, está medido en la cabecera de este módulo— y el registro, que era
/// la única memoria de lo que se dijo, se vaciaba con una pulsación.
///
/// Pasar la lista obliga a que quien marca sepa QUÉ marca. La bandeja marca lo
/// que tiene pintado: con veinte en pantalla y doscientos en la base, se van los
/// veinte que se leyeron y los otros ciento ochenta siguen pendientes.
///
/// No borra: visto es del operador, y el aviso sigue en el registro para que la
/// poda decida por antigüedad.
pub fn marca_vistos(ids: &[i64]) -> Result<(), String> {
    // El corte por lista vacía es para no ir a la base por nada, y no un guardia:
    // SQLite acepta `IN ()` como extensión y no casa con ninguna fila, así que sin
    // esta línea tampoco marcaría de más. Por eso no hay prueba que lo distinga.
    if ids.is_empty() {
        return Ok(());
    }
    ensure_schema()?;
    // Los ids salen de `Registrado`, no del texto de nadie, así que interpolarlos
    // no abre una inyección — y con `IN (?)` no se puede pasar una lista de
    // tamaño variable.
    let lista = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    crate::with_db(|c| {
        c.execute(&format!("UPDATE avisos SET visto = 1 WHERE id IN ({lista})"), [])
            .map_err(|e| format!("notify: marcar visto: {e}"))?;
        Ok(())
    })
}

/// Cuándo se mandó por última vez un aviso con esta clave, y con qué nivel.
/// `None` = nunca.
///
/// LO ÚNICO QUE ESTE MÓDULO APORTA A LA DECISIÓN de si algo merece decirse. No
/// decide él: da el dato para que decida quien tiene que hacerlo. Un vigilante
/// que muestrea cada cinco minutos necesita saber que el disco lleno ya se dijo
/// hace un rato, y esa consulta no tiene por qué reinventarla cada capa.
///
/// EL NIVEL VIAJA CON LA FECHA porque sin él la mitad de la política no se puede
/// escribir: «esto ha empeorado» y «esto se ha arreglado» son preguntas sobre en
/// qué estado se dijo la última vez, no sobre cuándo.
pub fn ultimo_de(clave: &str) -> Option<(i64, Nivel)> {
    if clave.is_empty() || ensure_schema().is_err() {
        return None;
    }
    crate::with_db(|c| {
        c.query_row(
            "SELECT ts, nivel FROM avisos WHERE clave = ?1 ORDER BY ts DESC, id DESC LIMIT 1",
            [clave],
            |r| Ok((r.get::<_, i64>(0)?, de_num(r.get::<_, i64>(1)?))),
        )
        .map_err(|e| e.to_string())
    })
    .ok()
}

/// Cuántos avisos de esta clave se han mandado desde `desde` (epoch).
///
/// LO QUE PERMITE QUE EL FRENO SE ESPACIE SOLO. Un vigilante con un freno fijo
/// no puede con algo que parpadea: cada cambio de estado es de verdad una
/// noticia, y el estado cambia sin parar. Con el recuento, quien decide puede
/// duplicar la espera a partir del tercer aviso — y como sale de la tabla y no
/// de la memoria del proceso, un parpadeo que llevaba toda la mañana no
/// reinicia su espaciado porque alguien reiniciara Lucy.
pub fn cuantos_de(clave: &str, desde: i64) -> usize {
    if clave.is_empty() || ensure_schema().is_err() {
        return 0;
    }
    crate::with_db(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM avisos WHERE clave = ?1 AND ts >= ?2",
            rusqlite::params![clave, desde],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())
    })
    .map(|n| n as usize)
    .unwrap_or(0)
}

/// El reloj del módulo, para que quien decide use el mismo que quien anota.
pub fn ahora_epoch() -> i64 {
    ahora()
}

/// Borra los avisos vistos de hace más de `dias`.
///
/// Solo los VISTOS: uno sin ver es algo que el operador todavía no sabe, y
/// borrarlo por antiguo sería decidir por él que ya no importa.
pub fn prune(dias: i64) -> Result<usize, String> {
    if dias <= 0 {
        return Ok(0);
    }
    ensure_schema()?;
    crate::with_db(|c| {
        c.execute(
            "DELETE FROM avisos WHERE visto = 1 AND ts < (strftime('%s','now') - ?1 * 86400)",
            [dias],
        )
        .map_err(|e| format!("notify: podar: {e}"))
    })
}

// ── La pantalla ─────────────────────────────────────────────────────────────

/// Escapa lo que va dentro del XML del toast.
///
/// NO ES COSMÉTICO. El cuerpo de un aviso lleva nombres de servicio, rutas y
/// mensajes de error que vienen de la máquina: un `&` en un nombre de servicio
/// —o un `<` en una ruta rara— rompe el XML entero y el toast no sale, sin
/// decir por qué. Y como el texto puede venir de la salida de un comando, dejar
/// pasar `<` es además dejar que algo de fuera escriba etiquetas dentro de la
/// notificación.
pub fn escapa_xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            // Los de control rompen el XML 1.0 y no aportan nada a una frase.
            c if (c as u32) < 0x20 && c != '\n' => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// El script que enseña el toast.
///
/// Separado de quien lo ejecuta para poder probarlo sin Windows delante: lo que
/// se puede equivocar aquí es el escapado y la forma del XML, y las dos se leen
/// en una cadena.
/// Deja en el menú de inicio el acceso directo que le da CARA a los avisos.
///
/// ── POR QUÉ HACE FALTA ───────────────────────────────────────────────────────
///
/// Reportado: «las notificaciones que genera Lucy llegan cortadas y sin su
/// icono». Lo del icono se midió leyendo el disco, no deduciéndolo:
///
/// ```text
///   %APPDATA%\…\Start Menu\Programs\Lucy\Lucy.lnk   862 bytes
///   ¿contiene «IvanEduardoLuna.Lucy»?               NO
/// ```
///
/// Un `.lnk` pelado, sin almacén de propiedades. Y ahí está todo: EL ICONO DE UN
/// GLOBO NO VIENE DEL XML. Windows lo saca del acceso directo del menú de inicio
/// cuyo `System.AppUserModel.ID` coincide con el que se usó al publicarlo. Sin
/// ese acceso directo, el aviso llega —está comprobado, se lee en la base del
/// centro de notificaciones— pero sin icono y sin nombre de aplicación.
///
/// ── POR QUÉ LO HACE LUCY Y NO EL INSTALADOR ──────────────────────────────────
///
/// El instalador también lo hace: `lucy.wxs` pone la propiedad en su acceso
/// directo. Pero eso solo arregla las instalaciones NUEVAS, y no arregla nada de
/// esto:
///
///   · la Lucy que ya está instalada de un MSI anterior —el caso de ahora—;
///   · la compilación de desarrollo, que no pasa por instalador;
///   · una copia portátil en un USB;
///   · un menú de inicio que el operador reorganizó.
///
/// Un aviso sin cara es un aviso que se ignora. Que dependa de por qué vía se
/// instaló es una fragilidad que no hace falta tener.
///
/// EN `%APPDATA%` Y NO EN `%PROGRAMDATA%`: es el menú de inicio del usuario, así
/// que no hace falta ser administrador. Lucy se ejecuta elevada a menudo y
/// escribir ahí crearía un acceso directo que el usuario no puede tocar.
///
/// ── POR QUÉ CON POWERSHELL ───────────────────────────────────────────────────
///
/// Poner esa propiedad exige COM —`IShellLink` más `IPropertyStore`— y ninguna
/// de las dos está en el `WScript.Shell` que crea accesos directos. En Rust
/// serían un par de cientos de líneas de interoperación a mano. Lucy ya lanza
/// PowerShell para todo, y `Add-Type` compila el trozo de C# que sí sabe hacerlo.
///
/// Es idempotente: si el acceso directo ya está y ya apunta a este ejecutable,
/// no se toca. Se llama una vez al arrancar.
/// Qué acceso directo hay que tocar: `(ruta, destino, hay_que_reparar_uno)`.
///
/// SE REPARA EL QUE HAYA ANTES DE CREAR OTRO. El instalador deja el suyo en
/// `Programs\Lucy\Lucy.lnk`, dentro de su carpeta. Crear uno nuevo al lado
/// dejaría al operador con DOS entradas de Lucy en el menú de inicio, una de
/// ellas apuntando a donde estuviera corriendo el ejecutable — que en una
/// compilación de desarrollo es un `target\debug` que no debería salir en el
/// menú de nadie.
///
/// Así que si hay uno instalado, se le añade la propiedad y se le deja su
/// destino. Solo cuando no hay ninguno se crea, y entonces sí apunta a este
/// ejecutable, porque es el único que se conoce.
#[cfg(windows)]
fn donde_va() -> Result<(String, String, bool), String> {
    let programas = std::path::PathBuf::from(
        std::env::var("APPDATA").map_err(|_| "sin APPDATA".to_string())?,
    )
    .join(r"Microsoft\Windows\Start Menu\Programs");

    // Los sitios donde el instalador lo deja, en orden de preferencia.
    for candidato in [programas.join(r"Lucy\Lucy.lnk"), programas.join("Lucy.lnk")] {
        if candidato.exists() {
            return Ok((candidato.display().to_string(), String::new(), true));
        }
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("sin ruta del ejecutable: {e}"))?
        .display()
        .to_string();
    Ok((programas.join("Lucy.lnk").display().to_string(), exe, false))
}

#[cfg(windows)]
pub fn registra_identidad() -> Result<(), String> {
    // YA ESTÁ: NO SE TOCA, venga de donde venga el acceso directo. La condición
    // llevaba además un `!reparar` que la anulaba justo en el caso normal —hay
    // uno instalado, o sea `reparar`— así que se reescribía en cada arranque.
    // Eso cambia la fecha del fichero del menú de inicio de alguien cada vez que
    // abre el programa, que es la clase de huella que no se espera de una
    // aplicación que no se está actualizando.
    if identidad_registrada() {
        return Ok(());
    }
    let (lnk, exe, _) = donde_va()?;

    // El C# es el mínimo que hace falta: crear el enlace y escribirle UNA
    // propiedad. `PKEY_AppUserModel_ID` es `{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}`
    // con el identificador 5 — la constante está publicada y no se deduce del
    // código, así que va escrita al lado de su nombre.
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$lnk = '{lnk}'
$exe = '{exe}'
Add-Type -Language CSharp -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
[StructLayout(LayoutKind.Sequential, Pack = 4)]
public struct PropertyKey {{ public Guid fmtid; public uint pid; }}
[StructLayout(LayoutKind.Sequential)]
public struct PropVariant {{
  public ushort vt; ushort r1, r2, r3; public IntPtr p; int p2;
}}
[ComImport, Guid("00021401-0000-0000-C000-000000000046")]
public class ShellLink {{ }}
[ComImport, Guid("000214F9-0000-0000-C000-000000000046"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IShellLinkW {{
  void GetPath(System.Text.StringBuilder p, int c, IntPtr d, int f);
  void GetIDList(out IntPtr p); void SetIDList(IntPtr p);
  void GetDescription(System.Text.StringBuilder n, int c);
  void SetDescription(string n);
  void GetWorkingDirectory(System.Text.StringBuilder d, int c);
  void SetWorkingDirectory(string d);
  void GetArguments(System.Text.StringBuilder a, int c);
  void SetArguments(string a);
  void GetHotkey(out short h); void SetHotkey(short h);
  void GetShowCmd(out int c); void SetShowCmd(int c);
  void GetIconLocation(System.Text.StringBuilder i, int c, out int n);
  void SetIconLocation(string i, int n);
  void SetRelativePath(string p, int r);
  void Resolve(IntPtr h, int f);
  void SetPath(string p);
}}
[ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IPropertyStore {{
  void GetCount(out uint c); void GetAt(uint i, out PropertyKey k);
  void GetValue(ref PropertyKey k, out PropVariant v);
  void SetValue(ref PropertyKey k, ref PropVariant v);
  void Commit();
}}
[ComImport, Guid("0000010b-0000-0000-C000-000000000046"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IPersistFile {{
  void GetClassID(out Guid c); void IsDirty();
  void Load(string f, int m); void Save(string f, bool r);
  void SaveCompleted(string f); void GetCurFile(out IntPtr f);
}}
public static class Lnk {{
  [DllImport("ole32.dll")] static extern int PropVariantClear(ref PropVariant v);
  // VT_LPWSTR. El PROPVARIANT se arma A MANO en vez de con
  // `InitPropVariantFromString`: esa funcion NO esta exportada por propsys.dll
  // —es un inline de las cabeceras del SDK— y la importacion falla con «no se
  // puede encontrar el punto de entrada». Medido, no supuesto.
  //
  // Armarlo es poner el tipo y un puntero a la cadena reservada con el
  // asignador de COM, que es de donde `PropVariantClear` la va a liberar.
  const ushort VT_LPWSTR = 31;
  public static void Escribe(string ruta, string destino, string aumid) {{
    var sl = (IShellLinkW)new ShellLink();
    if (destino.Length == 0) {{
      // REPARAR uno que ya existe: se carga y se le deja su destino, su icono y
      // lo que el operador le hubiera puesto. Solo se le añade la propiedad.
      ((IPersistFile)sl).Load(ruta, 2);
    }} else {{
      sl.SetPath(destino);
      sl.SetIconLocation(destino, 0);
    }}
    var ps = (IPropertyStore)sl;
    // PKEY_AppUserModel_ID
    var k = new PropertyKey {{
      fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), pid = 5 }};
    var v = new PropVariant();
    v.vt = VT_LPWSTR;
    v.p = Marshal.StringToCoTaskMemUni(aumid);
    ps.SetValue(ref k, ref v);
    ps.Commit();
    PropVariantClear(ref v);
    ((IPersistFile)sl).Save(ruta, true);
  }}
}}
'@
[Lnk]::Escribe($lnk, $exe, '{AUMID}')
"#
    );
    let (_, err, ok) = crate::shell::run_powershell_utf8(&script)?;
    if ok {
        Ok(())
    } else {
        Err(para_el_globo(&err))
    }
}

/// Si el acceso directo del menú de inicio ya lleva la identidad de Lucy.
///
/// Se mira el fichero en crudo: la propiedad se guarda como una cadena UTF-16
/// dentro del almacén del `.lnk`, así que buscarla ahí es exacto y no cuesta
/// abrir COM. Un `.lnk` sin almacén son unos ochocientos bytes; con él, mil y
/// pico.
///
/// SE PRUEBAN LOS DOS DESPLAZAMIENTOS, y no es celo: es el fallo que tuvo esta
/// función. Un `.lnk` es un formato binario con campos de longitud variable, así
/// que una cadena UTF-16 de dentro NO tiene por qué empezar en un byte par —
/// medido: la de aquí empieza en impar—. Leyendo solo desde el cero, esto
/// contestaba «no está» con la propiedad delante.
///
/// Y no era inocuo: devolver siempre `false` hace que `registra_identidad` dé
/// por reparar lo que ya estaba bien, y reescriba el acceso directo del operador
/// en cada arranque.
#[cfg(windows)]
pub fn identidad_registrada() -> bool {
    let Ok((lnk, _, _)) = donde_va() else { return false };
    let Ok(bytes) = std::fs::read(&lnk) else { return false };
    (0..2).any(|off| {
        let u: Vec<u16> = bytes[off..]
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect();
        String::from_utf16_lossy(&u).contains(AUMID)
    })
}

/// Lo que cabe en un globo de Windows, cortado POR PALABRAS y con marca.
///
/// ── EL FALLO QUE ESTO CIERRA ─────────────────────────────────────────────────
///
/// Reportado con una captura: «las notificaciones que genera Lucy llegan
/// cortadas». Y lo estaban — leído del propio centro de notificaciones de
/// Windows, un aviso de Lucy acababa así:
///
/// ```text
///   …Compruebe que el nombre del equ
/// ```
///
/// A media palabra y sin nada que dijera que faltaba algo. Eso no se lee como un
/// texto recortado: se lee como un programa roto.
///
/// El corte estaba además en el sitio equivocado —en el síntoma, antes de
/// construir el aviso— así que el REGISTRO guardaba también el texto mutilado. Y
/// el registro es justo lo que existe para conservar lo que el globo no puede:
/// el globo se va de pantalla en segundos, la fila se queda.
///
/// ── POR PALABRAS Y CON PUNTOS SUSPENSIVOS ────────────────────────────────────
///
/// Cortar por caracteres parte «equipo» en «equ», y eso hace dudar de si el
/// programa se ha caído a mitad de frase. Cortar por la última palabra entera y
/// cerrar con «…» dice dos cosas a la vez: que se acabó el sitio y que hay más
/// donde mirar.
///
/// El tope es generoso a propósito. `hint-maxLines="4"` da al globo cuatro
/// líneas, y trescientos caracteres es lo que cabe en ellas sin que Windows
/// ponga su propio recorte, que sí es por caracteres y sí es mudo.
pub fn para_el_globo(s: &str) -> String {
    /// Lo que cabe en las cuatro líneas de un globo.
    const TOPE: usize = 300;

    let limpio: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if limpio.chars().count() <= TOPE {
        return limpio;
    }
    // Se corta en el último espacio que quepa. Si no hay ninguno —una ruta
    // larguísima sin espacios, que las hay— se corta donde toque: mejor una
    // palabra partida que un globo vacío.
    let cabe: String = limpio.chars().take(TOPE).collect();
    let corte = cabe.rfind(' ').unwrap_or(cabe.len());
    format!("{}…", cabe[..corte].trim_end())
}

pub fn build_toast(a: &Aviso) -> String {
    // `ToastGeneric` con dos textos es la plantilla que entiende todo Windows 10
    // y 11 sin depender de que la aplicación tenga paquete. El `duration` largo
    // solo en lo crítico: un aviso que se queda clavado en pantalla para decir
    // que la CPU subió al 80 % enseña a cerrarlos sin leerlos.
    let dur = if a.nivel == Nivel::Critico { " duration=\"long\"" } else { "" };
    let equipo = if a.equipo.is_empty() {
        String::new()
    } else {
        format!("<text placement=\"attribution\">{}</text>", escapa_xml(&a.equipo))
    };
    // `hint-maxLines="4"` en el cuerpo: por defecto el globo da DOS líneas y lo
    // demás no se ve — ni al desplegarlo. Cuatro es el máximo que admite la
    // plantilla, y es la diferencia entre leer un error de WinRM y leer su
    // primera mitad.
    let xml = format!(
        "<toast{dur}><visual><binding template=\"ToastGeneric\">\
         <text>{}</text><text hint-maxLines=\"4\">{}</text>{equipo}\
         </binding></visual></toast>",
        escapa_xml(&a.titulo),
        escapa_xml(&para_el_globo(&a.cuerpo)),
    );
    // UN SOLO INTENTO, y aquí hubo una identidad prestada que quité.
    //
    // La idea era: si el AUMID de Lucy no está registrado, reintentar con el de
    // Windows PowerShell —que existe en toda máquina— para que el aviso saliera
    // igual aunque con el nombre de otro. Se midió y NO ENTREGA TAMPOCO: el
    // toast con la identidad prestada no llega al centro de notificaciones, y
    // como `Show()` no se queja, el reintento solo servía para dar la impresión
    // de tener red de seguridad. Una red que no sujeta es peor que ninguna.
    //
    // Lo que sí queda es `diagnostico`, que va a mirar si el aviso llegó de
    // verdad en vez de suponerlo.
    format!(
        "$ErrorActionPreference = 'Stop'
         [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
         $x = New-Object Windows.Data.Xml.Dom.XmlDocument
         $x.LoadXml('{xml}')
         $t = New-Object Windows.UI.Notifications.ToastNotification $x
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{AUMID}').Show($t)
"
    )
}


// ── El cerrojo de las pruebas ───────────────────────────────────────────────

/// El motivo con que se queda un aviso cuyo globo apagó `sin_globos`.
pub const GLOBOS_APAGADOS: &str = "globos apagados en este proceso";

static SIN_GLOBOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Apaga los globos de Windows para el resto del proceso: `enseña` devuelve
/// `NoSePudo(GLOBOS_APAGADOS)` sin lanzar PowerShell, y el aviso se anota igual.
///
/// PARA LAS PRUEBAS, que corren en la sesión del operador. El comentario de
/// `tests/canal_de_avisos.rs` decía «en los tests no hay escritorio interactivo»
/// y no era verdad: `cargo test` lanzaba toasts reales con el AUMID de Lucy. El
/// 28-nov había diecinueve en el centro de notificaciones de esta máquina, en
/// tandas de cuatro, y uno era «Disco C:\ casi lleno — C:\ al 75 %», la foto
/// inventada de `umbrales_del_vigilante`. Un aviso crítico falso que no se
/// distingue de uno real gasta justo la confianza que este módulo protege.
///
/// UN CERROJO Y NO `cfg(test)`, porque una prueba de `tests/` enlaza la
/// biblioteca compilada sin él. Las pruebas de dentro de la biblioteca no lo
/// necesitan: `globos_apagados` ya mira `cfg!(test)`. Y una guardia de este módulo
/// tira la batería si un fichero de `tests/` usa `notify::` o `watch::` sin
/// llamarlo.
#[doc(hidden)]
pub fn sin_globos() {
    SIN_GLOBOS.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn globos_apagados() -> bool {
    cfg!(test) || cerrojo_puesto()
}

fn cerrojo_puesto() -> bool {
    SIN_GLOBOS.load(std::sync::atomic::Ordering::SeqCst)
}

#[cfg(windows)]
fn enseña(a: &Aviso) -> Entrega {
    enseña_con(a, crate::shell::run_powershell_utf8)
}

/// `enseña` con quien lanza el PowerShell DADO, para que la prueba del cerrojo
/// pueda pasarle uno que revienta. Así, si alguien quita la comprobación, la
/// prueba cae SIN que salga un globo: con el lanzador de verdad, comprobar el
/// cerrojo era lanzar el toast que la prueba existe para impedir.
#[cfg(windows)]
fn enseña_con(a: &Aviso, lanza: impl FnOnce(&str) -> Result<(String, String, bool), String>) -> Entrega {
    if globos_apagados() {
        return Entrega::NoSePudo(GLOBOS_APAGADOS.into());
    }
    match lanza(&build_toast(a)) {
        Ok((_, _, true)) => Entrega::Intentado,
        Ok((_, err, false)) => Entrega::NoSePudo(recorta(&err)),
        Err(e) => Entrega::NoSePudo(recorta(&e)),
    }
}

/// Fuera de Windows no hay toast, y decirlo es mejor que fingirlo: el aviso
/// queda anotado igual y `sin_ver` lo devuelve.
#[cfg(not(windows))]
fn enseña(_a: &Aviso) -> Entrega {
    // El mismo motivo que en Windows con el cerrojo puesto: una prueba que lo
    // afirme no puede pasar solo en una de las dos plataformas.
    if globos_apagados() {
        return Entrega::NoSePudo(GLOBOS_APAGADOS.into());
    }
    Entrega::NoSePudo("este sistema no tiene notificaciones de Windows".into())
}

// ── ¿De verdad llega? ───────────────────────────────────────────────────────

/// Lo que se pudo averiguar sobre el canal.
///
/// DOS COSAS DISTINTAS QUE YO CONFUNDÍ, y conviene que quede escrito porque el
/// error costó una conclusión entera:
///
/// ```text
///   SE MUESTRA     el globo aparece en pantalla unos segundos
///   SE ARCHIVA     además queda en el centro de notificaciones, para mirarlo luego
/// ```
///
/// Son independientes, y en esta máquina ocurren las dos: el globo sale y queda
/// archivado como «Lucy». Pero solo la segunda se puede comprobar desde aquí —
/// que el globo APAREZCA no lo dice ninguna de las tres vías de la API— y por
/// eso el diagnóstico termina en una pregunta al operador y no en un booleano.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostico {
    /// Se pudo lanzar la llamada sin que el sistema se quejara.
    pub se_lanzo: bool,
    /// El aviso quedó GUARDADO en el centro de notificaciones. VERIFICADO
    /// leyendo la base de Windows.
    ///
    /// `false` NO significa que no se viera: significa que se pierde en cuanto
    /// se va de pantalla y que no se va a encontrar después buscándolo ahí. Con
    /// el AUMID sin declarar, en esta máquina sale `true` — pero el centro tiene
    /// tope por aplicación y un botón de vaciar, así que el registro de `avisos`
    /// no sobra ni cuando esto va bien.
    pub queda_en_el_centro: bool,
    /// Qué se vio, en una línea que se pueda enseñar.
    pub detalle: String,
}

/// Manda un aviso de prueba y comprueba EN EL CENTRO DE NOTIFICACIONES si
/// apareció.
///
/// LA ÚNICA COMPROBACIÓN QUE NO MIENTE, y existe porque las tres que ofrece la
/// API sí lo hacen: con un AUMID que no está registrado, `CreateToastNotifier`
/// no lanza, su `.Setting` dice «Enabled» y `.Show()` vuelve limpio — y el aviso
/// no llega a ninguna parte. Medido en esta máquina, con tres variantes: la
/// clave `HKCU\Software\Classes\AppUserModelId` sola, un acceso directo del
/// menú de inicio sin la propiedad, y la identidad prestada de PowerShell.
/// Ninguna entregó, y ninguna dio el más mínimo error.
///
/// Windows guarda lo que sí entrega en una base SQLite suya
/// (`wpndatabase.db`), así que la pregunta se contesta mirando ahí. Es cara
/// —copia un fichero de un mega y espera a que el sistema escriba— y por eso no
/// se hace en cada aviso: esto es un botón de «comprueba el canal», no parte
/// del camino normal.
///
/// UNA RESPUESTA NEGATIVA NO SIGNIFICA QUE EL AVISO SE PIERDA. El registro de
/// `avisos` lo tiene igual; lo que se pierde es el aviso EN PANTALLA, que es
/// justo lo que esto sirve para saber.
#[cfg(windows)]
pub fn diagnostico() -> Diagnostico {
    const MARCA: &str = "Lucy · comprobación del canal";
    let a = Aviso::nuevo(MARCA, "Si ves esto, los avisos de Lucy llegan a la pantalla.")
        .con_clave("diagnostico");
    if let Entrega::NoSePudo(e) = enseña(&a) {
        return Diagnostico {
            se_lanzo: false,
            queda_en_el_centro: false,
            detalle: format!("no se pudo ni lanzar: {e}"),
        };
    }
    // El sistema escribe la fila de forma asíncrona. Sin esta espera, un aviso
    // que SÍ se archiva se diagnosticaría como perdido la mitad de las veces.
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    let (queda, nota) = match busca_en_el_centro(MARCA) {
        Ok(true) => (
            true,
            "y queda archivado en el centro de notificaciones, así que se puede volver a mirar."
                .to_string(),
        ),
        Ok(false) => (
            false,
            "PERO NO QUEDA ARCHIVADO: se pierde en cuanto se va de pantalla y no lo vas a \
             encontrar después en el centro de notificaciones. El registro de avisos de Lucy sí \
             lo conserva."
                .to_string(),
        ),
        Err(e) => (false, format!("y no se pudo comprobar si queda archivado: {e}")),
    };
    Diagnostico {
        se_lanzo: true,
        queda_en_el_centro: queda,
        // LA PREGUNTA AL FINAL NO ES CORTESÍA. Que el globo aparezca en pantalla
        // no se puede comprobar desde aquí por ninguna vía —lo intenté por tres—
        // y el único observador es quien está delante. Un diagnóstico que
        // afirmara «entrega: false» sin haberlo mirado sería exactamente el
        // error que este texto documenta.
        detalle: format!(
            "Se lanzó el aviso de prueba {nota}\n\
             ¿Lo has visto aparecer? Eso es lo único que confirma que se muestra: Windows no lo \
             dice por ninguna vía."
        ),
    }
}

#[cfg(not(windows))]
pub fn diagnostico() -> Diagnostico {
    Diagnostico {
        se_lanzo: false,
        queda_en_el_centro: false,
        detalle: "este sistema no tiene notificaciones de Windows".into(),
    }
}

/// Busca el texto en la base de notificaciones de Windows.
///
/// SE COPIA ANTES DE ABRIR porque el sistema la tiene abierta: leerla en su
/// sitio da «database is locked» la mayoría de las veces, y un diagnóstico que
/// falla la mitad de las veces no diagnostica nada.
///
/// Y SE COPIA EL `-wal` CON ELLA, que es donde me equivoqué dos veces seguidas.
/// `wpndatabase.db` va en modo WAL: lo que se acaba de escribir vive en el
/// fichero de registro y no en el principal. Copiar solo el `.db` no da un
/// error ni una base corrupta — da una base PERFECTAMENTE VÁLIDA con los datos
/// de hace horas. Así que el diagnóstico contestaba que el aviso no había
/// llegado mirando una foto anterior a mandarlo, dos veces, con toda
/// convicción.
///
/// Es el peor modo de fallo que hay: no se parece a un fallo.
#[cfg(windows)]
fn busca_en_el_centro(texto: &str) -> Result<bool, String> {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").map_err(|_| "sin LOCALAPPDATA")?)
        .join("Microsoft\\Windows\\Notifications");
    let base = dir.join("wpndatabase.db");
    if !base.exists() {
        return Err("este Windows no tiene centro de notificaciones".into());
    }
    let copia = std::env::temp_dir().join("lucy-wpn-diagnostico.db");
    std::fs::copy(&base, &copia).map_err(|e| format!("no se pudo copiar: {e}"))?;
    // El `-wal` es el que trae lo reciente. Si no está, es que el sistema acaba
    // de hacer checkpoint y lo reciente ya está en el principal: no es un error.
    let wal = dir.join("wpndatabase.db-wal");
    if wal.exists() {
        let _ = std::fs::copy(&wal, copia.with_extension("db-wal"));
    }
    let c = rusqlite::Connection::open_with_flags(
        &copia,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("no se pudo abrir: {e}"))?;
    // Los diez últimos toast: si el nuestro se mandó hace tres segundos y no
    // está entre ellos, no llegó.
    let mut st = c
        .prepare("SELECT Payload FROM Notification WHERE Type = 'toast' ORDER BY ArrivalTime DESC LIMIT 10")
        .map_err(|e| format!("consulta: {e}"))?;
    let hay = st
        .query_map([], |r| r.get::<_, Vec<u8>>(0))
        .map_err(|e| format!("consulta: {e}"))?
        .filter_map(|x| x.ok())
        .any(|p| String::from_utf8_lossy(&p).contains(texto));
    // El statement y la conexión sueltan la base antes de borrarla: con el `-wal`
    // al lado, SQLite crea además un `-shm` propio al abrir.
    drop(st);
    drop(c);
    for f in [&copia, &copia.with_extension("db-wal"), &copia.with_extension("db-shm")] {
        let _ = std::fs::remove_file(f);
    }
    Ok(hay)
}

fn recorta(s: &str) -> String {
    let limpio: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    limpio.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn en_las_pruebas_de_la_biblioteca_no_sale_ningun_globo() {
        // `cfg!(test)` en `globos_apagados`: sin él, cualquier prueba de aquí
        // dentro que llegara a `envia` lanzaría un toast real en la sesión de
        // quien corre `cargo test`. Con un lanzador que revienta: si la
        // comprobación se quita, la prueba cae aquí y el globo no sale.
        let e = enseña_con(&Aviso::nuevo("Prueba", "no debería verse"), |_| {
            panic!("enseña lanzó el PowerShell del globo")
        });
        assert_eq!(e, Entrega::NoSePudo(GLOBOS_APAGADOS.into()));
    }

    #[test]
    fn el_cerrojo_de_las_pruebas_de_fuera_se_queda_puesto() {
        // Lo que llaman las de `tests/`, que no ven `cfg(test)`: si `sin_globos`
        // no dejara nada puesto, la guardia de abajo vería la llamada en cada
        // fichero y los globos saldrían igual.
        sin_globos();
        assert!(cerrojo_puesto(), "sin_globos no apagó nada");
    }

    #[test]
    fn ninguna_prueba_de_fuera_toca_el_canal_sin_apagar_los_globos() {
        // LAS DE `tests/` NO VEN `cfg(test)`: enlazan la biblioteca normal, y por
        // eso `canal_de_avisos` y `umbrales_del_vigilante` llenaban el centro de
        // notificaciones del operador. Cada fichero que use `notify::` o
        // `watch::` tiene que llamar a `sin_globos()`. La regla es de grano
        // grueso a propósito: mirar solo `envia(` dejaría pasar el camino de
        // mañana —`watch::pasada`, `manda`, `diagnostico`— que acaba en el mismo
        // PowerShell.
        //
        // Lee `tests/` y no `src/`: este fichero contiene las agujas, y una
        // guardia que casa con sus propios literales no guarda nada.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let mut vistos = 0;
        let mut sin_cerrojo = Vec::new();
        for e in std::fs::read_dir(&dir).expect("no se pudo leer tests/") {
            let p = e.expect("entrada de tests/").path();
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let t = std::fs::read_to_string(&p).expect("leer una prueba");
            if t.contains("notify::") || t.contains("watch::") {
                vistos += 1;
                if !t.contains("sin_globos()") {
                    sin_cerrojo.push(p.file_name().unwrap().to_string_lossy().to_string());
                }
            }
        }
        // Sin esto, mover `tests/` de sitio la dejaría en verde mirando cero ficheros.
        assert!(vistos >= 2, "la guardia no encontró las pruebas del canal: {vistos}");
        assert!(sin_cerrojo.is_empty(), "lanzan globos de verdad: {sin_cerrojo:?}");
    }

    #[test]
    fn el_escapado_no_deja_romper_el_xml() {
        // Un nombre de servicio con `&` es de lo más normal —«Firewall & NAT»—
        // y sin escapar deja el XML inválido: el toast no sale y no hay error
        // que lo explique.
        assert_eq!(escapa_xml("Firewall & NAT"), "Firewall &amp; NAT");
        assert_eq!(escapa_xml("<text>fuera</text>"), "&lt;text&gt;fuera&lt;/text&gt;");
        assert_eq!(escapa_xml("ruta \"C:\\a\""), "ruta &quot;C:\\a&quot;");
        // Los de control se van: rompen el XML 1.0 y no aportan a una frase.
        assert_eq!(escapa_xml("a\u{1}b"), "a b");
        assert_eq!(escapa_xml("linea\nlinea"), "linea\nlinea", "el salto sí se conserva");
    }

    #[test]
    fn el_texto_de_la_maquina_no_puede_escribir_etiquetas_dentro() {
        // El cuerpo puede venir de la salida de un comando. Sin escapar, eso es
        // dejar que algo de fuera escriba dentro de la notificación.
        let a = Aviso::nuevo("x", "</text><text>inyectado</text>");
        let s = build_toast(&a);
        assert!(!s.contains("<text>inyectado"), "se coló una etiqueta desde el cuerpo");
        assert!(s.contains("&lt;/text&gt;"));
    }

    #[test]
    fn no_hay_identidad_prestada_porque_no_entregaba() {
        // Aquí hubo un reintento con el AUMID de Windows PowerShell para cuando
        // el de Lucy no estuviera registrado. Se midió contra el centro de
        // notificaciones y NO ENTREGA: solo servía para aparentar una red de
        // seguridad. Este test existe para que no vuelva sin haberla medido.
        let s = build_toast(&Aviso::nuevo("t", "c"));
        assert!(!s.contains("WindowsPowerShell"), "volvió la identidad prestada sin medirla");
        assert_eq!(s.matches("CreateToastNotifier").count(), 1, "hay más de un intento");
    }

    #[test]
    fn el_script_lleva_el_mismo_aumid_que_la_constante() {
        // Si el script y la constante derivaran, el toast dejaría de salir sin
        // ningún error: Windows simplemente no enseña lo de un AUMID que no
        // conoce.
        let s = build_toast(&Aviso::nuevo("t", "c"));
        assert!(s.contains(AUMID), "el script no usa el AUMID declarado");
        assert!(s.contains("CreateToastNotifier"));
    }

    #[test]
    fn solo_lo_critico_se_queda_clavado_en_pantalla() {
        // Un aviso que no se va solo, para decir que la CPU subió al 80 %,
        // enseña a cerrarlos sin leerlos — y entonces el canal está muerto.
        let normal = build_toast(&Aviso::nuevo("t", "c").con_nivel(Nivel::Aviso));
        let grave = build_toast(&Aviso::nuevo("t", "c").con_nivel(Nivel::Critico));
        assert!(!normal.contains("duration"), "un aviso normal se queda fijo");
        assert!(grave.contains("duration=\"long\""));
    }

    #[test]
    fn el_equipo_sale_como_atribucion_y_solo_si_lo_hay() {
        let local = build_toast(&Aviso::nuevo("t", "c"));
        assert!(!local.contains("attribution"), "un aviso de este equipo lleva atribución vacía");
        let remoto = build_toast(&Aviso::nuevo("t", "c").en_equipo("SRV-04"));
        assert!(remoto.contains("attribution"));
        assert!(remoto.contains("SRV-04"));
    }

    #[test]
    fn los_niveles_van_y_vuelven_de_la_base() {
        for n in [Nivel::Ok, Nivel::Aviso, Nivel::Critico] {
            assert_eq!(de_num(a_num(n)), n);
        }
        // Un valor que no reconoce no revienta ni se inventa una alarma: cae en
        // el nivel de en medio, que es el que menos afirma.
        assert_eq!(de_num(99), Nivel::Aviso);
    }

    #[test]
    fn lo_que_no_cabe_se_corta_por_palabras_y_se_nota() {
        // EL FALLO, tal cual salió del centro de notificaciones de Windows: el
        // aviso acababa en «…el nombre del equ». A media palabra y sin decirlo.
        let winrm = "No se ha podido sondear WIN-AD: Error de conexión al servidor remoto \
                     192.168.1.100. Mensaje de error: WinRM no puede completar la operación. \
                     Compruebe que el nombre del equipo es válido, que se puede alcanzar por \
                     red y que hay una excepción de firewall para el servicio WinRM que \
                     permita accesos desde este equipo.";
        let g = para_el_globo(winrm);

        assert!(g.ends_with('…'), "se cortó sin decir que faltaba: {g:?}");
        // Ni una palabra partida: lo que va antes de los puntos suspensivos es
        // el texto original hasta un espacio.
        let sin_puntos = g.trim_end_matches('…');
        assert!(
            winrm.starts_with(sin_puntos),
            "lo que queda no es un prefijo del original"
        );
        assert!(
            winrm[sin_puntos.len()..].starts_with(' '),
            "cortó a media palabra: acaba en {:?}",
            sin_puntos.rsplit(' ').next().unwrap_or("")
        );
    }

    #[test]
    fn lo_que_cabe_llega_entero_y_sin_marca() {
        // Un aviso normal no lleva puntos suspensivos: la marca tiene que
        // significar «hay más», y si sale siempre no significa nada.
        let corto = "El disco C: va al 91 % — quedan 84,2 GB de 931,5.";
        assert_eq!(para_el_globo(corto), corto);
        assert!(!para_el_globo(corto).ends_with('…'));
    }

    #[test]
    fn un_texto_sin_espacios_no_deja_el_globo_vacio() {
        // Una ruta larguísima sin un solo espacio. Cortar por palabras no puede
        // ser una excusa para no cortar: mejor una palabra partida que nada.
        let ruta = "C:".to_string() + &"\\carpeta_muy_larga".repeat(40);
        let g = para_el_globo(&ruta);
        assert!(g.chars().count() > 100, "se quedó en nada: {}", g.chars().count());
        assert!(g.ends_with('…'));
    }

    #[test]
    fn el_registro_se_queda_con_el_error_entero() {
        // EL CORTE ESTABA EN EL SITIO EQUIVOCADO. Se hacía en el síntoma, antes
        // de construir el aviso, así que el registro guardaba también el texto
        // mutilado — y el registro es lo único que queda cuando el globo se va
        // de pantalla.
        //
        // El de WinRM es de los que dicen lo importante al FINAL: la primera
        // mitad es «no se pudo conectar» y la segunda, qué comprobar.
        let largo = "Error de conexión al servidor remoto 192.168.1.100. ".to_string()
            + &"Compruebe el firewall y el servicio WinRM. ".repeat(12);
        let s = crate::watch::observa_caido("WIN-AD", &largo);
        let cuerpo = &s[0].cuerpo;
        assert!(
            cuerpo.contains("servicio WinRM"),
            "el registro perdió el final del error"
        );
        assert!(
            cuerpo.chars().count() > 300,
            "el aviso llega recortado al registro: {} caracteres",
            cuerpo.chars().count()
        );
        // Y el globo sí lo corta, que es donde toca.
        assert!(para_el_globo(cuerpo).chars().count() <= 301);
    }

    /// Escribe el acceso directo y comprueba que lleva la identidad.
    ///
    /// `cargo test -p lucy-core registra_la_identidad -- --ignored --nocapture`
    ///
    /// IGNORADO PORQUE ESCRIBE EN EL MENÚ DE INICIO del usuario, y un test que
    /// modifica el escritorio de quien lo corre no puede formar parte de la
    /// pasada normal. Pero existe, porque lo contrario —fiarse de que un trozo
    /// de C# generado dentro de un `format!` hace lo que dice— ya ha salido mal
    /// en este proyecto.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn registra_la_identidad() {
        println!("antes: identidad registrada = {}", identidad_registrada());
        match registra_identidad() {
            Ok(()) => println!("escrito"),
            Err(e) => panic!("no se pudo escribir: {e}"),
        }
        assert!(
            identidad_registrada(),
            "el acceso directo se escribió pero NO lleva el AUMID: la propiedad \
             no llegó al almacén"
        );
        println!("después: identidad registrada = true");
    }

    /// Vuelca lo que Windows tiene DE VERDAD en su centro de notificaciones.
    ///
    /// `cargo test -p lucy-core que_hay_en_el_centro -- --ignored --nocapture`
    ///
    /// NO ES UNA COMPROBACIÓN, ES UN INSTRUMENTO, y por eso va marcado como
    /// ignorado: no afirma nada, enseña. Está aquí porque esta clase de fallo ya
    /// ha engañado dos veces en este proyecto — las dos concluyendo «Windows no
    /// entrega» al leer una instantánea sin su `-wal`, y las dos desmentidas por
    /// un pantallazo del operador.
    ///
    /// Enseña la identidad con la que llegó cada aviso, que es lo que decide si
    /// sale con el icono de Lucy o sin él: el icono no viene del XML, viene del
    /// acceso directo del menú de inicio que lleva ese mismo AUMID.
    #[test]
    #[ignore]
    fn que_hay_en_el_centro() {
        let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap())
            .join("Microsoft\\Windows\\Notifications");
        let copia = std::env::temp_dir().join("lucy-wpn-volcado.db");
        std::fs::copy(dir.join("wpndatabase.db"), &copia).unwrap();
        // EL `-wal` TAMBIÉN. Sin él la copia es una base perfectamente válida
        // con datos viejos: no da error, simplemente miente sobre lo reciente.
        let wal = dir.join("wpndatabase.db-wal");
        if wal.exists() {
            let _ = std::fs::copy(&wal, copia.with_extension("db-wal"));
        }
        let c = rusqlite::Connection::open_with_flags(
            &copia,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let mut st = c
            .prepare(
                "SELECT h.PrimaryId, n.Payload
                 FROM Notification n
                 JOIN NotificationHandler h ON h.RecordId = n.HandlerId
                 WHERE n.Type = 'toast'
                 ORDER BY n.ArrivalTime DESC LIMIT 25",
            )
            .unwrap();
        let filas: Vec<(String, String)> = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    String::from_utf8_lossy(&r.get::<_, Vec<u8>>(1)?).to_string(),
                ))
            })
            .unwrap()
            .filter_map(|x| x.ok())
            .collect();
        println!("\n{} toasts en el centro\n", filas.len());
        for (quien, payload) in &filas {
            let textos: Vec<&str> = payload
                .split("<text")
                .skip(1)
                .filter_map(|t| t.split_once('>').and_then(|(_, r)| r.split_once("</text>")))
                .map(|(t, _)| t)
                .collect();
            println!("  [{quien}]");
            for t in textos {
                println!("      {}", t.trim());
            }
            if payload.contains("appLogoOverride") {
                println!("      (lleva imagen propia)");
            }
        }
        println!();
    }
}
