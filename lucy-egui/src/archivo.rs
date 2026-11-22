//! El archivo de conversaciones: las que se cerraron y se pueden volver a abrir.
//!
//! ── POR QUÉ EXISTE ───────────────────────────────────────────────────────────
//!
//! Hasta la fase 2 de la auditoría UI/UX una conversación era una pestaña, y
//! cerrar una pestaña la borraba: `tabs.remove(i)` y, en el siguiente guardado,
//! fuera de `app.ron`. No había una lista donde volver a encontrarla (hallazgo A3).
//! Para una herramienta que ejecuta comandos en la máquina de alguien, además, la
//! conversación es el rastro de por qué se ejecutó lo que se ejecutó.
//!
//! ── QUÉ GUARDA Y QUÉ NO ──────────────────────────────────────────────────────
//!
//! Las CERRADAS, una por fichero (`{id}.json`), con un índice pequeño
//! (`indice.json`) para pintar la lista sin abrirlas todas. Las ABIERTAS siguen
//! guardándose donde siempre —la clave `lucy.session` de `app.ron`, cada 30 s—:
//! este archivo no toca lo que ya funcionaba.
//!
//! Lo que se guarda de cada una es exactamente lo de `lucy_core::session::SavedTab`
//! —título y mensajes, con sus topes—, así que valen las mismas decisiones:
//!
//! - **el plan no se guarda**: «un plan a medio aprobar restaurado tres días
//!   después es un botón de Ejecutar sobre un comando que ya no viene a cuento»;
//! - **el automático, nunca**: una conversación reabierta lo tiene apagado;
//! - **las imágenes, solo su cuenta**, y la conversación lo dice al volver.
//!
//! ── POR QUÉ FICHEROS Y NO UNA TABLA ──────────────────────────────────────────
//!
//! `app.ron` se reescribe entero cada 30 s, y una conversación puede pesar dos
//! millones de caracteres: meter ahí también las cerradas lo haría crecer sin
//! techo. Una tabla en la base de `lucy-core` habría pedido cambiar el núcleo,
//! que es otro repositorio y otra aplicación; esto es cosa de la cara. Un fichero
//! por conversación se escribe una vez, al cerrarla, y se lee una vez, al abrirla.
//!
//! ── SIN DIRECTORIO, EN MEMORIA ───────────────────────────────────────────────
//!
//! `Archivo::en_memoria()` no toca el disco: es lo que usa el arnés de pruebas
//! (`App::new_con(None, false)`), para que una prueba no escriba en el archivo
//! del operador.

use lucy_core::session::SavedTab;
use std::path::{Path, PathBuf};

/// Lo que la lista necesita saber de una conversación cerrada sin abrirla.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ficha {
    /// Estable entre arranques: es el `sesion` de la pestaña, el mismo con el que
    /// se apuntan sus memorias y su cristal.
    pub id: String,
    pub titulo: String,
    /// Cuándo nació y cuándo se usó por última vez, en segundos desde 1970.
    pub creada: i64,
    pub usada: i64,
    pub mensajes: usize,
}

/// La versión del formato en disco. Un fichero de una versión que no se conoce
/// se ignora, igual que `Session::from_json`: «una conversación restaurada a
/// medias es peor que ninguna».
const VERSION: u64 = 1;

pub(crate) struct Archivo {
    dir: Option<PathBuf>,
    /// Las cerradas, de la más reciente a la más antigua.
    fichas: Vec<Ficha>,
    /// En memoria, para `en_memoria`: lo que en disco serían los ficheros.
    memoria: Vec<(String, SavedTab)>,
}

impl Archivo {
    /// Sin disco. Ver la nota del módulo.
    pub fn en_memoria() -> Self {
        Self { dir: None, fichas: Vec::new(), memoria: Vec::new() }
    }

    /// El archivo del directorio dado. Si no existe todavía, empieza vacío; si el
    /// índice no se entiende, se reconstruye leyendo los ficheros que haya.
    ///
    /// ── Y LO QUE ESTÁ EN DISCO Y NO EN EL ÍNDICE, TAMBIÉN ──────────────────────
    ///
    /// Reabrir una conversación la saca del índice en el acto (`saca`), y hasta el
    /// siguiente guardado de eframe —cada treinta segundos— la lista de abiertas
    /// de `app.ron` todavía no la tiene. Si la aplicación moría en ese hueco, al
    /// arrancar no estaba en ninguna de las dos listas: el fichero seguía en disco
    /// y nada lo enseñaba. Lo encontró la revisión de la fase 2. Ahora un fichero
    /// que el índice no nombra se lee y se lista; si resulta que está abierta, el
    /// lateral ya no la repite (`lateral::entradas`).
    ///
    /// Lee solo los que faltan: los del índice no se abren.
    pub fn abre(dir: PathBuf) -> Self {
        let mut a = Self { dir: Some(dir), fichas: Vec::new(), memoria: Vec::new() };
        a.fichas = match a.lee_indice() {
            Some(mut f) => {
                let sueltas = a.reconstruye_salvo(&f);
                f.extend(sueltas);
                f
            }
            None => a.reconstruye_salvo(&[]),
        };
        a.ordena();
        a
    }

    /// Dónde vive el de verdad: al lado de `app.ron`.
    pub fn dir_por_defecto() -> Option<PathBuf> {
        dirs::data_dir().map(|d| d.join("lucy-egui").join("data").join("conversaciones"))
    }

    pub fn fichas(&self) -> &[Ficha] {
        &self.fichas
    }

    /// Guarda una conversación cerrada. Si ya estaba —se reabrió y se vuelve a
    /// cerrar—, la sustituye. Devuelve el error de disco si lo hubo: quien cierra
    /// decide si eso merece un aviso.
    pub fn guarda(&mut self, ficha: Ficha, tab: &SavedTab) -> Result<(), String> {
        match &self.dir {
            None => {
                self.memoria.retain(|(id, _)| id != &ficha.id);
                self.memoria.push((ficha.id.clone(), tab.clone()));
            }
            Some(dir) => {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                let cuerpo = serde_json::json!({
                    "version": VERSION,
                    "id": ficha.id,
                    "titulo": ficha.titulo,
                    "creada": ficha.creada,
                    "usada": ficha.usada,
                    "tab": serde_json::to_value(tab).map_err(|e| e.to_string())?,
                });
                escribe(&fichero(dir, &ficha.id)?, &cuerpo.to_string())?;
            }
        }
        self.fichas.retain(|f| f.id != ficha.id);
        self.fichas.push(ficha);
        self.ordena();
        self.escribe_indice()
    }

    /// La conversación entera, para reabrirla. `None` si el fichero falta o no se
    /// entiende —en ese caso la ficha se queda en la lista, y quien llama decide—.
    pub fn carga(&self, id: &str) -> Option<SavedTab> {
        match &self.dir {
            None => self.memoria.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone()),
            Some(dir) => {
                let txt = std::fs::read_to_string(fichero(dir, id).ok()?).ok()?;
                let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
                if v.get("version")?.as_u64()? > VERSION {
                    return None;
                }
                serde_json::from_value(v.get("tab")?.clone()).ok()
            }
        }
    }

    /// La quita de la lista de cerradas porque se ha vuelto a abrir. El fichero
    /// se queda: si la aplicación se cae antes del siguiente guardado, la
    /// conversación sigue en algún sitio.
    pub fn saca(&mut self, id: &str) -> Result<(), String> {
        self.fichas.retain(|f| f.id != id);
        self.escribe_indice()
    }

    /// La borra de verdad: ficha y fichero. Solo lo pide el operador.
    pub fn borra(&mut self, id: &str) -> Result<(), String> {
        // EL FICHERO PRIMERO: con un id que no vale, no se toca ni la lista.
        match &self.dir {
            None => self.memoria.retain(|(i, _)| i != id),
            Some(dir) => {
                let f = fichero(dir, id)?;
                if f.exists() {
                    std::fs::remove_file(&f).map_err(|e| e.to_string())?;
                }
            }
        }
        self.fichas.retain(|f| f.id != id);
        self.escribe_indice()
    }

    fn ordena(&mut self) {
        self.fichas.sort_by(|a, b| b.usada.cmp(&a.usada).then_with(|| a.id.cmp(&b.id)));
    }

    fn lee_indice(&self) -> Option<Vec<Ficha>> {
        let dir = self.dir.as_ref()?;
        let txt = std::fs::read_to_string(dir.join("indice.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
        if v.get("version")?.as_u64()? > VERSION {
            return None;
        }
        v.get("fichas")?.as_array()?.iter().map(ficha_de).collect()
    }

    /// Las fichas de los ficheros que no están en `conocidas`. Sin índice
    /// —borrado, de otra versión, a medio escribir— son todas. Lo que no se
    /// entienda se deja donde está y no se lista.
    fn reconstruye_salvo(&self, conocidas: &[Ficha]) -> Vec<Ficha> {
        let Some(dir) = &self.dir else { return Vec::new() };
        let Ok(entradas) = std::fs::read_dir(dir) else { return Vec::new() };
        entradas
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|x| x == "json")
                    && p.file_name().is_some_and(|n| n != "indice.json")
                    && !p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| conocidas.iter().any(|f| f.id == s))
            })
            .filter_map(|p| {
                let v: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
                if v.get("version")?.as_u64()? > VERSION {
                    return None;
                }
                let tab: SavedTab = serde_json::from_value(v.get("tab")?.clone()).ok()?;
                Some(Ficha {
                    id: v.get("id")?.as_str()?.to_string(),
                    titulo: v.get("titulo")?.as_str()?.to_string(),
                    creada: v.get("creada")?.as_i64()?,
                    usada: v.get("usada")?.as_i64()?,
                    mensajes: tab.msgs.len(),
                })
            })
            .collect()
    }

    fn escribe_indice(&self) -> Result<(), String> {
        let Some(dir) = &self.dir else { return Ok(()) };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let fichas: Vec<serde_json::Value> = self
            .fichas
            .iter()
            .map(|f| {
                serde_json::json!({
                    "id": f.id, "titulo": f.titulo, "creada": f.creada,
                    "usada": f.usada, "mensajes": f.mensajes,
                })
            })
            .collect();
        let v = serde_json::json!({ "version": VERSION, "fichas": fichas });
        escribe(&dir.join("indice.json"), &v.to_string())
    }
}

fn ficha_de(v: &serde_json::Value) -> Option<Ficha> {
    Some(Ficha {
        id: v.get("id")?.as_str()?.to_string(),
        titulo: v.get("titulo")?.as_str()?.to_string(),
        creada: v.get("creada")?.as_i64()?,
        usada: v.get("usada")?.as_i64()?,
        mensajes: v.get("mensajes")?.as_u64()? as usize,
    })
}

/// El fichero de una conversación. El id lo fabrica Lucy (`egui-{ms}-{n}`), pero
/// se comprueba igual: un id con `..` o con una barra sería un nombre de fichero
/// fuera del directorio, y eso no se escribe ni se borra nunca.
fn fichero(dir: &Path, id: &str) -> Result<PathBuf, String> {
    let limpio = !id.is_empty()
        && id.len() <= 80
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !limpio {
        return Err(format!("id de conversación no válido: {id:?}"));
    }
    Ok(dir.join(format!("{id}.json")))
}

/// Escribe de una vez: a un temporal y luego encima. Una caída a mitad deja el
/// fichero de antes, no uno cortado.
fn escribe(destino: &Path, texto: &str) -> Result<(), String> {
    let tmp = destino.with_extension("json.tmp");
    std::fs::write(&tmp, texto).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, destino).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucy_core::session::{SavedMsg, SavedRole};

    /// Un directorio propio por prueba, dentro del temporal del sistema: nunca el
    /// archivo del operador.
    fn dir_de_prueba(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "lucy-archivo-{nombre}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn tab(titulo: &str, n: usize) -> SavedTab {
        SavedTab {
            title: titulo.into(),
            msgs: (0..n)
                .map(|k| SavedMsg {
                    role: if k % 2 == 0 { SavedRole::User } else { SavedRole::Lucy },
                    text: format!("mensaje {k}"),
                    stamp: "10:00".into(),
                    images: 0,
                })
                .collect(),
        }
    }

    fn ficha(id: &str, usada: i64) -> Ficha {
        Ficha { id: id.into(), titulo: format!("t-{id}"), creada: 1, usada, mensajes: 3 }
    }

    #[test]
    fn una_conversacion_cerrada_vuelve_entera_tras_reabrir_el_archivo() {
        let d = dir_de_prueba("ida-y-vuelta");
        let mut a = Archivo::abre(d.clone());
        a.guarda(ficha("egui-1-0", 100), &tab("los servicios", 3)).unwrap();
        // Otro arranque: el archivo se abre de cero y la encuentra.
        let b = Archivo::abre(d.clone());
        assert_eq!(b.fichas().len(), 1);
        assert_eq!(b.fichas()[0].titulo, "t-egui-1-0");
        assert_eq!(b.carga("egui-1-0"), Some(tab("los servicios", 3)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_lista_va_de_la_mas_reciente_a_la_mas_antigua() {
        let mut a = Archivo::en_memoria();
        a.guarda(ficha("a", 10), &tab("a", 1)).unwrap();
        a.guarda(ficha("b", 30), &tab("b", 1)).unwrap();
        a.guarda(ficha("c", 20), &tab("c", 1)).unwrap();
        let ids: Vec<&str> = a.fichas().iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["b", "c", "a"]);
        // Volver a cerrar una que ya estaba la sustituye, no la duplica.
        a.guarda(ficha("a", 40), &tab("a", 2)).unwrap();
        assert_eq!(a.fichas().len(), 3);
        assert_eq!(a.fichas()[0].id, "a");
        assert_eq!(a.carga("a").unwrap().msgs.len(), 2);
    }

    #[test]
    fn sin_indice_la_lista_sale_de_los_ficheros() {
        let d = dir_de_prueba("sin-indice");
        let mut a = Archivo::abre(d.clone());
        a.guarda(ficha("x", 5), &tab("x", 2)).unwrap();
        std::fs::remove_file(d.join("indice.json")).unwrap();
        let b = Archivo::abre(d.clone());
        assert_eq!(b.fichas().len(), 1, "sin índice se pierde la lista");
        assert_eq!(b.fichas()[0].mensajes, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_indice_ilegible_no_tumba_el_arranque() {
        let d = dir_de_prueba("roto");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("indice.json"), "{esto no es json").unwrap();
        std::fs::write(d.join("basura.json"), "tampoco").unwrap();
        let a = Archivo::abre(d.clone());
        assert!(a.fichas().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn borrar_quita_la_ficha_y_el_fichero() {
        let d = dir_de_prueba("borrar");
        let mut a = Archivo::abre(d.clone());
        a.guarda(ficha("q", 1), &tab("q", 1)).unwrap();
        assert!(d.join("q.json").exists());
        a.borra("q").unwrap();
        assert!(!d.join("q.json").exists(), "el fichero sigue ahí");
        assert!(a.fichas().is_empty());
        assert!(Archivo::abre(d.clone()).fichas().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn una_reabierta_que_no_llego_a_app_ron_vuelve_a_salir_al_arrancar() {
        // La reabierta sale del índice en el acto; si la aplicación muere antes
        // de que eframe guarde, al arrancar no estaba en ninguna lista.
        let d = dir_de_prueba("reabierta-perdida");
        let mut a = Archivo::abre(d.clone());
        a.guarda(ficha("r", 1), &tab("r", 4)).unwrap();
        a.guarda(ficha("s", 2), &tab("s", 2)).unwrap();
        a.saca("r").unwrap();
        let otra = Archivo::abre(d.clone());
        let ids: Vec<&str> = otra.fichas().iter().map(|f| f.id.as_str()).collect();
        assert!(ids.contains(&"r"), "la reabierta se ha perdido: {ids:?}");
        assert_eq!(ids.len(), 2, "alguna sale dos veces: {ids:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sacar_de_la_lista_deja_el_fichero_por_si_acaso() {
        let mut a = Archivo::en_memoria();
        a.guarda(ficha("r", 1), &tab("r", 4)).unwrap();
        a.saca("r").unwrap();
        assert!(a.fichas().is_empty());
        assert!(a.carga("r").is_some(), "reabrir no puede perder la conversación");
    }

    #[test]
    fn un_id_que_sale_del_directorio_no_se_escribe_ni_se_borra() {
        let d = dir_de_prueba("id-malo");
        let mut a = Archivo::abre(d.clone());
        for malo in ["../fuera", "a/b", "c:\\x", "", "con espacio"] {
            assert!(a.guarda(ficha(malo, 1), &tab("m", 1)).is_err(), "acepta {malo:?}");
            assert!(a.borra(malo).is_err(), "borra {malo:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
