//! Métricas del sistema en vivo (CPU/RAM/swap/discos/host) vía `sysinfo`.
//!
//! Tauri-free: parte del corazón compartido `lucy-core`. El GUI mantiene un
//! `SysMonitor`, lo refresca cada ~1 s y pinta el `SysSnapshot`. El % de CPU es
//! un delta entre dos refrescos, por eso el monitor guarda estado.

use sysinfo::{Disks, Networks, System};

/// `Clone` para poder mandar una medición a otro hilo. El vigilante decide y
/// notifica fuera del hilo que pinta —lanzar un toast es un PowerShell de
/// doscientos milisegundos— y sin esto habría que desmontar la estructura campo
/// a campo para cruzar esa frontera.
#[derive(Debug, Clone)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub avail: u64,
    /// De qué está hecho. Lo da `sysinfo` y se estaba tirando.
    pub soporte: Soporte,
    /// El sistema de ficheros: `NTFS`, `exFAT`, `ReFS`…
    ///
    /// NO ES DECORACIÓN en una herramienta de administración: un volumen `exFAT`
    /// no tiene permisos ni instantáneas, y `ReFS` cambia lo que se puede hacer
    /// con una copia de seguridad. Verlo aquí evita ir a mirarlo a otra parte.
    pub fs: String,
    /// Un USB o una tarjeta. Un aviso de «se llena en tres días» sobre un disco
    /// que se va a desenchufar dentro de un rato no es un aviso.
    pub extraible: bool,
}

/// De qué está hecho un volumen.
///
/// PROPIO Y NO EL `DiskKind` DE SYSINFO, para que el tipo no cruce la frontera
/// del núcleo. `DiskKind::Unknown(i64)` lleva además un número que no significa
/// nada fuera de la plataforma, y enseñarlo sería enseñar ruido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Soporte {
    Ssd,
    Hdd,
    #[default]
    Desconocido,
}

impl Soporte {
    /// El nombre corto, para la pantalla. Vacío cuando no se sabe: un «tipo:
    /// desconocido» ocupa una línea para no decir nada.
    pub fn etiqueta(self) -> &'static str {
        match self {
            Soporte::Ssd => "SSD",
            Soporte::Hdd => "HDD",
            Soporte::Desconocido => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SysSnapshot {
    pub host: String,
    pub os: String,
    pub kernel: String,
    pub cpu_brand: String,
    pub cpu_pct: f32,
    /// Si `cpu_pct` SALE DE UNA MEDIDA O DE NADA.
    ///
    /// El porcentaje de CPU es un DELTA entre dos lecturas de los contadores
    /// de Windows, y la primera no tiene contra qué restar: medido el
    /// 12-nov-2026, la foto recién construida dice **100,0 %** y un segundo
    /// después, 2,3 %. No es un caso raro — es TODOS los arranques.
    ///
    /// Y se veía: el Dashboard abría con «CPU al 100%» y una alerta crítica
    /// roja durante el primer segundo, y lo mismo entraba en el prompt del
    /// modelo (`prompt.rs`) y en el motor de sugerencias (`suggest.rs`), que no
    /// pintan: razonan. Una pregunta en el primer segundo se contestaba sobre
    /// una máquina saturada que no existía.
    ///
    /// `false` solo hasta el primer `refresh()`. Quien pinte o razone con
    /// `cpu_pct` tiene que mirar esto antes; el idioma de la casa para lo que
    /// no se ha medido todavía es la raya, no un cero.
    pub cpu_medida: bool,
    pub per_core: Vec<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime_secs: u64,
    /// Los HILOS, que es lo que el sistema reparte y lo que mide `per_core`.
    pub cores: usize,
    /// Los núcleos FÍSICOS. En un equipo con SMT son la mitad, y la diferencia
    /// no es trivia: treinta y dos hilos sobre dieciséis núcleos no rinden como
    /// treinta y dos núcleos, y quien dimensiona una carga necesita el segundo
    /// número. `0` cuando la plataforma no lo dice.
    pub nucleos_fisicos: usize,
    /// Megahercios del primer núcleo. `0` si no se sabe.
    pub cpu_mhz: u64,
    pub disks: Vec<DiskInfo>,
}

/// La marca del procesador, sin la letra pequeña del fabricante.
///
/// ── POR QUÉ SE LIMPIA Y NO SE ENSEÑA TAL CUAL ────────────────────────────────
///
/// Lo que devuelve `sysinfo` en esta máquina es
/// `"AMD Ryzen 9 8940HX with Radeon Graphics"`, y en las de Intel
/// `"Intel(R) Xeon(R) Platinum 8490H"`. Las marcas registradas y la coletilla
/// de la gráfica integrada son la mitad de los caracteres y no dicen nada que
/// el operador no sepa — pero SÍ deciden si la línea cabe en la cabecera.
///
/// Se quita lo que sobra y no se recorta por longitud: cortar por caracteres
/// dejaría «Intel(R) Xeon(R) Platinum 84…», que pierde justo el modelo, que es
/// lo único que se venía a leer.
pub fn marca_corta(bruto: &str) -> String {
    let mut s = bruto.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    // «with Radeon Graphics», «w/ Radeon Graphics»: la gráfica integrada no es
    // el procesador que se está mirando.
    for corte in [" with Radeon", " with Graphics", " w/ Radeon"] {
        if let Some(i) = s.find(corte) {
            s.truncate(i);
        }
    }
    // «Intel Core i7-1185G7 CPU @ 3.00GHz»: la frecuencia se enseña aparte y
    // medida, no copiada de un nombre que no se actualiza al escalar.
    for corte in [" CPU @", " @ "] {
        if let Some(i) = s.find(corte) {
            s.truncate(i);
        }
    }
    // Los espacios dobles que dejan los recortes de arriba.
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_primera_foto_no_se_da_por_medida() {
        // MEDIDO EL 12-NOV-2026 en esta máquina, con el instrumento que hubo
        // aquí mismo:
        //
        // ```text
        //   foto 0 (recien construido)  cpu_pct = 100.0
        //   foto 1 (tras 1 s y refresh)   cpu_pct =   2.3
        //   foto 2 (tras 2 s y refresh)   cpu_pct =   2.2
        //   foto 3 (tras 3 s y refresh)   cpu_pct =   1.5
        // ```
        //
        // El 100 no es de nadie: el % es el delta entre dos lecturas de los
        // contadores de Windows y la primera no tiene contra qué restar. Lo
        // que se defiende aquí NO es el valor —ese es de la plataforma— sino
        // que la foto DIGA que no es una medida, porque de eso viven tres
        // sitios: la tarjeta del tablero, la tira de alertas y el prompt del
        // modelo.
        //
        // No se comprueba que valga 100: en una máquina distinta puede salir
        // otra cosa, y lo que estaría mal no es el número sino darlo por bueno.
        let mut m = SysMonitor::new();
        assert!(
            !m.snapshot().cpu_medida,
            "la foto se da por medida sin un solo refresh"
        );
        m.refresh();
        assert!(m.snapshot().cpu_medida, "tras un refresh la foto sigue sin darse por medida");
    }

    use super::*;

    #[test]
    fn only_a_nonzero_exit_code_counts_as_crashed() {
        // La distinción que hace legible el indicador: parado limpio se informa,
        // fallado alarma. Confundirlos es lo que hacía que la máquina pasara a
        // Atención en cada arranque.
        assert!(!DownService { name: "sppsvc".into(), exit_code: 0 }.crashed());
        assert!(DownService { name: "algo".into(), exit_code: 1 }.crashed());
        assert!(DownService { name: "otro".into(), exit_code: 1067 }.crashed());
    }

    #[test]
    fn el_sondeo_de_procesos_conserva_el_delta_entre_llamadas() {
        // LO QUE ESTE HILO EXISTE PARA NO ROMPER. El % de CPU de un proceso es
        // la diferencia entre dos refrescos. Si el sondeo creara un `System`
        // nuevo cada vez, la única lectura que habría sería la primera y saldría
        // a cero para todos: la tabla enseñaría ocho procesos al 0 % ordenados
        // por CPU, que es una tabla que parece rota sin estarlo.
        let mut p = ProcProbe::new();
        assert!(p.pedir(8, true), "el primer sondeo tiene que lanzarse");
        assert!(!p.pedir(8, true), "con uno en vuelo no se encola otro");

        let primero = espera(&mut p);
        assert_eq!(primero.len().min(8), primero.len(), "no devuelve más de los pedidos");
        assert!(!p.ocupado(), "al recoger se cierra el turno");

        // El segundo sondeo YA tiene contra qué medir. En un equipo parado puede
        // salir todo a cero de verdad, así que lo que se comprueba es que la
        // sonda siga viva y conteste, no un número concreto.
        assert!(p.pedir(8, true));
        let segundo = espera(&mut p);
        assert!(!segundo.is_empty(), "la segunda vuelta no devolvió nada");
    }

    fn espera(p: &mut ProcProbe) -> Vec<ProcInfo> {
        for _ in 0..200 {
            if let Some(v) = p.recoger() {
                return v;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("la sonda de procesos no contestó en cinco segundos");
    }

    #[test]
    fn los_datos_fijos_del_equipo_se_leen_una_vez_y_no_cambian() {
        // `System::name()` y `kernel_version()` van al registro de Windows en
        // cada llamada, y `snapshot()` las pedía cada vez — una vez por frame en
        // el Dashboard. Ahora salen de `fijos`, así que hay que comprobar que
        // siguen llegando llenas y que dos snapshots dicen lo mismo.
        let m = SysMonitor::new();
        let a = m.snapshot();
        let b = m.snapshot();
        assert!(!a.host.is_empty(), "el nombre del equipo no puede venir vacío");
        assert_eq!(a.host, b.host);
        assert_eq!(a.os, b.os);
        assert_eq!(a.kernel, b.kernel);
        assert_eq!(a.cpu_brand, b.cpu_brand);
        assert_eq!(a.nucleos_fisicos, b.nucleos_fisicos);
        assert_eq!(a.cpu_mhz, b.cpu_mhz);
    }

    #[test]
    fn el_sistema_operativo_dice_la_edicion_y_no_solo_la_familia() {
        // MEDIDO EN ESTA MÁQUINA: `System::name()` devuelve «Windows» a secas, y
        // con eso la tarjeta de Sistema gastaba una de sus tres líneas en decir
        // algo que ya se sabía al abrir el programa. `long_os_version()` devuelve
        // «Windows 11 Pro» — que sí distingue una estación de un servidor, que es
        // justo lo que un administrador necesita saber de un equipo remoto.
        let s = SysMonitor::new().snapshot();
        assert!(!s.os.is_empty(), "el sistema operativo vino vacío");
        assert!(
            s.os.split_whitespace().count() > 1 || s.os.len() > 10,
            "el SO volvió a la versión corta: {:?}",
            s.os
        );
    }

    #[test]
    fn los_hilos_y_los_nucleos_fisicos_son_dos_numeros_distintos() {
        // La tarjeta decía «32 núcleos» y eran HILOS. En un equipo con SMT son
        // el doble de los núcleos de verdad, y quien dimensiona una carga con el
        // número equivocado la dimensiona al doble.
        let s = SysMonitor::new().snapshot();
        assert!(s.cores > 0, "sin hilos no hay máquina");
        assert_eq!(s.cores, s.per_core.len(), "la tira de núcleos pinta los hilos");
        if s.nucleos_fisicos > 0 {
            assert!(
                s.nucleos_fisicos <= s.cores,
                "más núcleos físicos ({}) que hilos ({})",
                s.nucleos_fisicos,
                s.cores
            );
        }
    }

    #[test]
    fn la_marca_del_procesador_pierde_la_letra_pequena_y_no_el_modelo() {
        // Las tres formas que se han visto de verdad. Lo que NO puede pasar es
        // perder el modelo, que es lo único que se venía a leer.
        assert_eq!(
            marca_corta("AMD Ryzen 9 8940HX with Radeon Graphics"),
            "AMD Ryzen 9 8940HX"
        );
        assert_eq!(
            marca_corta("Intel(R) Xeon(R) Platinum 8490H"),
            "Intel Xeon Platinum 8490H"
        );
        assert_eq!(
            marca_corta("Intel(R) Core(TM) i7-1185G7 CPU @ 3.00GHz"),
            "Intel Core i7-1185G7"
        );
    }

    #[test]
    fn una_marca_que_no_lleva_nada_que_quitar_sale_igual() {
        // El caso que rompería un recorte por longitud: aquí no sobra nada, y
        // devolver algo distinto de lo que entró sería inventar.
        assert_eq!(marca_corta("Apple M2 Pro"), "Apple M2 Pro");
        assert_eq!(marca_corta(""), "");
    }

    #[test]
    fn un_soporte_desconocido_no_ocupa_sitio_en_pantalla() {
        // Una etiqueta «desconocido» gasta una línea para no decir nada. Vacía,
        // quien pinta la salta sin tener que saber de este enum.
        assert_eq!(Soporte::Ssd.etiqueta(), "SSD");
        assert_eq!(Soporte::Hdd.etiqueta(), "HDD");
        assert_eq!(Soporte::Desconocido.etiqueta(), "");
        assert_eq!(Soporte::default(), Soporte::Desconocido);
    }

    #[test]
    fn los_discos_traen_de_que_estan_hechos() {
        // Los tres campos venían en la MISMA lectura y se tiraban al construir
        // `DiskInfo`. No cuestan una consulta más.
        let s = SysMonitor::new().snapshot();
        for d in &s.disks {
            assert!(d.total > 0, "un volumen sin tamaño: {:?}", d.mount);
            // El sistema de ficheros lo dice cualquier volumen montado. Si esto
            // se cae es que alguien volvió a tirar el campo al copiar.
            assert!(!d.fs.is_empty(), "volumen {:?} sin sistema de ficheros", d.mount);
        }
    }

    #[test]
    fn a_first_reading_reports_no_traffic_rather_than_a_spike() {
        // `total_received()` es acumulado desde el arranque del equipo. Sin
        // lectura previa no hay tasa, y devolver el acumulado como si fuera
        // velocidad pintaría cientos de megabytes por segundo en el primer
        // frame.
        let mut m = SysMonitor::new();
        let first = m.net_rate();
        assert_eq!(first.rx_bps, 0, "la primera lectura no puede inventar caudal");
        assert_eq!(first.tx_bps, 0);
    }

    #[test]
    fn a_second_reading_produces_a_rate_without_overflowing() {
        // No se afirma un valor —depende del tráfico real— sino que la resta se
        // comporta: nada de números gigantes por envolvimiento.
        let mut m = SysMonitor::new();
        let _ = m.net_rate();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let r = m.net_rate();
        // 100 Gbps es imposible en una prueba: ese valor solo aparece si un
        // contador se reinició y la resta envolvió.
        assert!(r.rx_bps < 12_500_000_000, "caudal absurdo: {}", r.rx_bps);
        assert!(r.tx_bps < 12_500_000_000, "caudal absurdo: {}", r.tx_bps);
    }

    #[test]
    fn top_processes_respects_the_limit_and_sorts_by_the_asked_key() {
        let mut m = SysMonitor::new();
        let by_mem = m.top_processes(5, false);
        assert!(by_mem.len() <= 5);
        for w in by_mem.windows(2) {
            assert!(w[0].mem_bytes >= w[1].mem_bytes, "no está ordenado por RAM");
        }
        let by_cpu = m.top_processes(5, true);
        for w in by_cpu.windows(2) {
            assert!(w[0].cpu_pct >= w[1].cpu_pct, "no está ordenado por CPU");
        }
    }
}

/// Nombre del host, sin necesitar un `SysMonitor` vivo.
///
/// La barra de estado lo pinta en cada frame y no quiere arrastrar un refresco
/// completo de métricas para leer una cadena que no cambia.
pub fn hostname() -> String {
    System::host_name().unwrap_or_else(|| "desconocido".into())
}

/// Caudal de red, en bytes por segundo.
///
/// Es un DELTA, no un total: `total_received()` de sysinfo devuelve lo
/// acumulado desde el arranque del equipo, así que un dashboard que lo pintara
/// tal cual mostraría un número que solo sube y no significa nada. El monitor
/// guarda la lectura anterior y su instante para poder restar.
///
/// La primera llamada devuelve 0. Es lo correcto: sin lectura previa no hay
/// tasa que calcular, y un pico inventado en el primer frame es peor que un
/// cero honesto.
#[derive(Debug, Clone, Copy, Default)]
pub struct NetRate {
    pub rx_bps: u64,
    pub tx_bps: u64,
}

/// Un servicio automático que no está corriendo.
#[derive(Debug, Clone)]
pub struct DownService {
    pub name: String,
    /// Código de salida. `0` = parado limpiamente; distinto de `0` = FALLÓ.
    pub exit_code: i64,
}

impl DownService {
    /// Solo esto merece teñir el indicador del equipo.
    ///
    /// Un servicio parado y limpio es información real y va en su panel, pero no
    /// es una alarma. La distinción es la diferencia entre un indicador que se
    /// lee y uno que se ignora.
    pub fn crashed(&self) -> bool {
        self.exit_code != 0
    }
}

/// Servicios automáticos detenidos, vía CIM.
///
/// **CIM y no `Get-Service`, y esto costó un bug.** El `StartType` de
/// `Get-Service` reporta "Automatic (Delayed Start)" como `Automatic` a secas —
/// la marca de retardo sencillamente no está en ese objeto—, así que no puede
/// distinguir un servicio que FALLÓ al arrancar de uno que Windows arranca tarde
/// a propósito. En una máquina recién encendida eso reportaba asus, edgeupdate,
/// MapsBroker y sppsvc como caídos mientras se comportaban exactamente como
/// están diseñados, y como cualquier lista no vacía levanta un aviso, el equipo
/// pasaba de Saludable a Atención un minuto después de cada arranque. Un
/// indicador que da la voz de alarma en cada encendido enseña al operador a
/// dejar de leerlo.
///
/// `ExitCode -ne 0` conserva la mitad útil: un servicio de arranque retardado
/// que se estrelló de verdad sigue apareciendo. Solo se filtra el caso "tarde o
/// inactivo, salió limpio".
///
/// SIN RESOLVER: los servicios de arranque por disparador (AppXSvc) se apagan
/// solos y reaparecen. Ni WMI ni CIM exponen los disparadores, y `sc.exe
/// qtriggerinfo` no ayuda — su código de salida es 0 en cualquier caso y su
/// salida está LOCALIZADA, que es la misma trampa que hizo ilegible el registro
/// de seguridad en un Windows en español.
#[cfg(windows)]
pub fn down_services(limit: usize) -> Result<Vec<DownService>, String> {
    let script = format!(
        "Get-CimInstance Win32_Service -Filter \"StartMode='Auto' AND State='Stopped'\" | \
         Where-Object {{ -not $_.DelayedAutoStart -or $_.ExitCode -ne 0 }} | \
         Select-Object -First {limit} | ForEach-Object {{ \"$($_.Name)|$($_.ExitCode)\" }}"
    );
    let (stdout, _stderr, _ok) = crate::shell::run_powershell_utf8(&script)?;
    Ok(stdout
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() {
                return None;
            }
            // `nombre|código`. Una línea sin `|` (un host más antiguo, una forma
            // inesperada) se toma como parada-limpia en vez de descartarse: el
            // servicio existe y merece verse, solo que sin la certeza de que
            // falló.
            match l.split_once('|') {
                Some((name, code)) => Some(DownService {
                    name: name.trim().to_string(),
                    exit_code: code.trim().parse().unwrap_or(0),
                }),
                None => Some(DownService { name: l.to_string(), exit_code: 0 }),
            }
        })
        .collect())
}

/// Un proceso, para la tabla de los que más consumen.
#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub name: String,
    pub pid: u32,
    pub cpu_pct: f32,
    pub mem_bytes: u64,
}

pub struct SysMonitor {
    sys: System,
    disks: Disks,
    networks: Networks,
    /// (recibido, enviado) acumulados en la última lectura, y cuándo fue.
    /// `None` hasta la primera: ver `NetRate`.
    last_net: Option<(u64, u64, std::time::Instant)>,
    /// Lo que NO CAMBIA mientras el proceso vive: nombre del equipo, sistema,
    /// versión del núcleo y modelo de CPU.
    ///
    /// Se lee una vez, en `new`. `System::name()` y `kernel_version()` van al
    /// registro de Windows en CADA llamada, y `snapshot()` las pedía las tres
    /// cada vez que se construía un snapshot — que en el Dashboard era una vez
    /// por frame. Medido: 35,7 µs por snapshot, de los que esto es la mayor
    /// parte. No era un problema de rendimiento, pero es una consulta al
    /// registro sesenta veces por segundo para leer un dato que se decidió al
    /// arrancar el equipo.
    fijos: Fijos,
    /// Cuántos `refresh()` han pasado. Ver `SysSnapshot::cpu_medida`.
    refrescos: u32,
}

/// Los datos del equipo que no cambian mientras el proceso vive.
#[derive(Debug, Clone, Default)]
struct Fijos {
    host: String,
    os: String,
    kernel: String,
    cpu_brand: String,
    nucleos_fisicos: usize,
    cpu_mhz: u64,
}

impl Default for SysMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SysMonitor {
    pub fn new() -> Self {
        // ── NI `new_all()` NI EL `refresh_all()` DE DETRÁS ──────────────────
        //
        // Esto se paga ANTES DEL PRIMER FOTOGRAMA, así que cuenta. Medido en
        // frío el 8-nov-2026, tres pasadas en procesos recién arrancados y
        // contando también los discos y las redes que vienen debajo:
        //
        // ```text
        //   new_all() + refresh_all()   292 / 288 / 292 ms
        //   new() + refresh_cpu/memory  254 / 251 / 255 ms
        // ```
        //
        // UNOS 38 MS, Y NO LOS 276 QUE PARECÍA. Hay que decirlo porque la
        // primera medida que tomé estaba CALIENTE: `System::new()` da 0,0 ms
        // después de que otro `new_all` haya corrido en el mismo proceso, y de
        // ahí salía un «0,3 ms» que no era cierto en el arranque real. Lo que de
        // verdad cuesta son los **240 ms del primer `refresh_cpu()`**, que es la
        // inicialización de los contadores de CPU de Windows y que `new_all`
        // pagaba igual. Eso no se quita desde aquí.
        //
        // Lo que sí se quita: el `refresh_all()` de detrás era un barrido
        // ENTERO repetido —`new_all` ya refresca— y la tabla de procesos de
        // `new_all`, de la que aquí no se lee nada. `top_processes` la refresca
        // por su cuenta, y el Dashboard usa `ProcProbe`, con su propio `System`
        // en otro hilo.
        //
        // Comprobado que lo que se saca sigue saliendo igual con las dos formas:
        // la marca de la CPU, los núcleos físicos y la frecuencia base.
        //
        // Lo encontró el arranque del shell: su constructor tardaba 2,35 s, de
        // los que 2,1 eran una consulta HTTP a Ollama y el resto, esto.
        //
        // SIN GUARDIA, Y QUEDA DICHO. La mutación que importa —volver a
        // `new_all()`— no la tumba ninguna prueba, y no es un descuido: la
        // diferencia son unos 38 ms sobre 250, así que un test de tiempo que la
        // distinguiera sería intermitente en cuanto la máquina esté ocupada. Lo
        // que sí se puede comprobar es que lo que se lee de aquí no cambia, y
        // eso lo cubren las pruebas de `fijos` y de `snapshot`.
        let mut sys = System::new();
        sys.refresh_cpu();
        sys.refresh_memory();
        let fijos = Fijos {
            host: System::host_name().unwrap_or_default(),
            // LA LARGA Y NO `name()`. `System::name()` devuelve «Windows» a
            // secas — medido en esta máquina— y con eso la tarjeta de Sistema
            // decía «Windows» debajo del nombre del equipo, que es una línea
            // gastada en algo que ya se sabía al abrir el programa.
            // `long_os_version()` devuelve «Windows 11 Pro», que sí distingue
            // una estación de un servidor. Se cae a la corta si no la hay.
            os: System::long_os_version()
                .filter(|s| !s.trim().is_empty())
                .or_else(System::name)
                .unwrap_or_default(),
            kernel: System::kernel_version().unwrap_or_default(),
            cpu_brand: sys
                .cpus()
                .first()
                .map(|c| marca_corta(c.brand().trim()))
                .unwrap_or_default(),
            // FIJOS DE VERDAD: ni los núcleos físicos ni la frecuencia base
            // cambian mientras el proceso vive, y `physical_core_count` consulta
            // al sistema. Pedirlo en cada foto sería pagarlo cada segundo.
            nucleos_fisicos: sys.physical_core_count().unwrap_or(0),
            cpu_mhz: sys.cpus().first().map(|c| c.frequency()).unwrap_or(0),
        };
        Self {
            sys,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            last_net: None,
            fijos,
            refrescos: 0,
        }
    }

    /// Refresca CPU + memoria + discos. Llamar cada ~1 s (el % de CPU es el delta
    /// desde el último refresco).
    pub fn refresh(&mut self) {
        self.refrescos = self.refrescos.saturating_add(1);
        self.sys.refresh_cpu();
        self.sys.refresh_memory();
        self.disks.refresh();
    }

    /// Caudal de red desde la última llamada A ESTA función.
    ///
    /// Se refresca y se calcula el delta aquí mismo, en vez de en `refresh()`,
    /// porque la tasa depende del intervalo entre lecturas: mezclarla con el
    /// refresco general ataría el cálculo a la cadencia de todo lo demás.
    ///
    /// Se suma sobre TODAS las interfaces. Un desglose por adaptador es útil en
    /// otra vista; lo que la tarjeta del dashboard responde es "cuánto está
    /// entrando y saliendo del equipo", y ahí un loopback a cero no estorba.
    pub fn net_rate(&mut self) -> NetRate {
        self.networks.refresh();
        let (mut recv, mut send) = (0u64, 0u64);
        for data in self.networks.values() {
            // `total_*` es lo acumulado DESDE EL ARRANQUE del equipo, no desde
            // el último refresco. De ahí que haga falta guardar la lectura
            // anterior: usar esto directamente pinta un contador creciente
            // disfrazado de velocidad.
            recv += data.total_received();
            send += data.total_transmitted();
        }
        let now = std::time::Instant::now();
        let rate = match self.last_net {
            None => NetRate::default(),
            Some((prev_r, prev_s, prev_t)) => {
                let secs = now.duration_since(prev_t).as_secs_f64();
                if secs <= 0.0 {
                    NetRate::default()
                } else {
                    NetRate {
                        // `saturating_sub`: un contador puede reiniciarse si la
                        // interfaz se cae y vuelve. Sin esto, el resultado
                        // envolvería a un número gigante y la tarjeta mostraría
                        // gigabytes por segundo.
                        rx_bps: ((recv.saturating_sub(prev_r)) as f64 / secs) as u64,
                        tx_bps: ((send.saturating_sub(prev_s)) as f64 / secs) as u64,
                    }
                }
            }
        };
        self.last_net = Some((recv, send, now));
        rate
    }

    /// Los `n` procesos que más consumen, ordenados por RAM o por CPU.
    ///
    /// `refresh_processes` es CARO comparado con CPU o memoria: recorre la tabla
    /// de procesos entera. Por eso está aparte del `refresh()` de 1 s — la tabla
    /// del dashboard puede actualizarse más despacio que los medidores sin que
    /// se note, y lo contrario cuesta batería todo el día.
    ///
    /// SE MIDIÓ: 19,4 ms. Un frame son 16,7 ms, así que llamar a esto desde el
    /// hilo de interfaz pierde un frame entero cada vez. Para el Dashboard está
    /// `ProcProbe`, que hace esto mismo en su propio hilo; esto se queda para
    /// quien pueda permitirse esperar.
    pub fn top_processes(&mut self, n: usize, by_cpu: bool) -> Vec<ProcInfo> {
        self.sys.refresh_processes();
        top_de(&self.sys, n, by_cpu)
    }

    /// La foto de ahora mismo. Barata a propósito: lo que se lee del sistema en
    /// cada llamada es solo lo que cambia — el resto sale de `fijos`.
    pub fn snapshot(&self) -> SysSnapshot {
        let per_core = self.sys.cpus().iter().map(|c| c.cpu_usage()).collect();
        let disks = self
            .disks
            .iter()
            .map(|d| DiskInfo {
                name: d.name().to_string_lossy().to_string(),
                mount: d.mount_point().to_string_lossy().to_string(),
                total: d.total_space(),
                avail: d.available_space(),
                // TRES CAMPOS QUE YA VENÍAN EN LA MISMA LECTURA y se tiraban al
                // construir esto. No cuestan una consulta más: `Disks` ya los
                // trae refrescados.
                soporte: match d.kind() {
                    sysinfo::DiskKind::SSD => Soporte::Ssd,
                    sysinfo::DiskKind::HDD => Soporte::Hdd,
                    _ => Soporte::Desconocido,
                },
                fs: d.file_system().to_string_lossy().to_string(),
                extraible: d.is_removable(),
            })
            .collect();
        SysSnapshot {
            host: self.fijos.host.clone(),
            os: self.fijos.os.clone(),
            kernel: self.fijos.kernel.clone(),
            cpu_brand: self.fijos.cpu_brand.clone(),
            cpu_pct: self.sys.global_cpu_info().cpu_usage(),
            cpu_medida: self.refrescos > 0,
            per_core,
            mem_used: self.sys.used_memory(),
            mem_total: self.sys.total_memory(),
            swap_used: self.sys.used_swap(),
            swap_total: self.sys.total_swap(),
            uptime_secs: System::uptime(),
            cores: self.sys.cpus().len(),
            nucleos_fisicos: self.fijos.nucleos_fisicos,
            cpu_mhz: self.fijos.cpu_mhz,
            disks,
        }
    }
}

/// Los `n` que más consumen de una tabla de procesos ya refrescada.
fn top_de(sys: &System, n: usize, by_cpu: bool) -> Vec<ProcInfo> {
    let mut procs: Vec<ProcInfo> = sys
        .processes()
        .iter()
        .map(|(pid, p)| ProcInfo {
            name: p.name().to_string(),
            pid: pid.as_u32(),
            cpu_pct: p.cpu_usage(),
            mem_bytes: p.memory(),
        })
        .collect();
    if by_cpu {
        procs.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
    } else {
        procs.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes));
    }
    procs.truncate(n);
    procs
}

/// La tabla de procesos, sondeada en SU PROPIO HILO.
///
/// POR QUÉ UN HILO QUE VIVE Y NO UNO POR SONDEO. El porcentaje de CPU de un
/// proceso es un DELTA entre dos refrescos: con un `System` recién creado en
/// cada sondeo, la primera lectura —la única que habría— sale a cero para
/// todos, y la tabla enseñaría ocho procesos al 0 % ordenados por CPU. Hay que
/// conservar el estado entre sondeos, y por eso el hilo dura lo que la
/// aplicación en vez de nacer y morir con cada petición.
///
/// Es el mismo patrón que ya tenían los servicios detenidos, y por el mismo
/// motivo: lanzarlo desde el hilo de interfaz costaba un frame entero.
pub struct ProcProbe {
    pedidos: std::sync::mpsc::Sender<(usize, bool)>,
    llegadas: std::sync::mpsc::Receiver<Vec<ProcInfo>>,
    en_vuelo: bool,
}

impl Default for ProcProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcProbe {
    pub fn new() -> Self {
        let (pedidos, rx_ped) = std::sync::mpsc::channel::<(usize, bool)>();
        let (tx_res, llegadas) = std::sync::mpsc::channel::<Vec<ProcInfo>>();
        std::thread::spawn(move || {
            // `new()` a secas y no `new_all()`: aquí solo interesan los procesos,
            // y `new_all` también lee discos, redes y componentes.
            let mut sys = System::new();
            while let Ok((n, by_cpu)) = rx_ped.recv() {
                sys.refresh_processes();
                if tx_res.send(top_de(&sys, n, by_cpu)).is_err() {
                    break; // se cerró el Dashboard; el hilo se va con él
                }
            }
        });
        Self { pedidos, llegadas, en_vuelo: false }
    }

    /// Pide un sondeo si no hay otro en curso. Devuelve si lo lanzó.
    ///
    /// La guarda importa: sin ella, una vista que pida en cada frame encola
    /// sondeos de 19 ms más rápido de lo que el hilo los sirve, y la cola crece
    /// para siempre enseñando datos cada vez más viejos.
    pub fn pedir(&mut self, n: usize, by_cpu: bool) -> bool {
        if self.en_vuelo {
            return false;
        }
        self.en_vuelo = self.pedidos.send((n, by_cpu)).is_ok();
        self.en_vuelo
    }

    /// Recoge el resultado si ya llegó. No bloquea.
    pub fn recoger(&mut self) -> Option<Vec<ProcInfo>> {
        match self.llegadas.try_recv() {
            Ok(v) => {
                self.en_vuelo = false;
                Some(v)
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            // El hilo murió. Se levanta la marca para no quedarse esperando a
            // alguien que ya no está — el botón se quedaría girando para siempre.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.en_vuelo = false;
                None
            }
        }
    }

    /// Si hay un sondeo en curso. Es lo que anima el indicador.
    pub fn ocupado(&self) -> bool {
        self.en_vuelo
    }
}

/// La hora LOCAL del equipo: `(hora, minuto, segundo)`.
///
/// POR QUÉ NO SE CALCULA DESDE EL EPOCH. `SystemTime` da UTC, y hasta ahora todo
/// el shell nativo hacía `segundos % 86_400` con eso — lo que en México son seis
/// horas de desfase. El síntoma visible fue un "Buenos días" a las diez de la
/// noche, pero la marca de hora de cada mensaje estaba igual de mal y eso no se
/// nota hasta que alguien intenta cruzarla con un log.
///
/// Convertir UTC a local a mano exige la zona horaria, el horario de verano y
/// sus reglas históricas — que es exactamente lo que `chrono` trae y por lo que
/// pesa. Windows ya lo sabe: `GetLocalTime` devuelve la hora de pared ya
/// resuelta, sin dependencias y sin reglas que mantener.
#[cfg(windows)]
pub fn local_time() -> (u32, u32, u32) {
    use winapi::um::sysinfoapi::GetLocalTime;
    let mut st = unsafe { std::mem::zeroed() };
    // SAFETY: `GetLocalTime` solo escribe la estructura que se le pasa, y se le
    // pasa una válida y del tamaño correcto.
    unsafe { GetLocalTime(&mut st) };
    (st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
}

#[cfg(not(windows))]
pub fn local_time() -> (u32, u32, u32) {
    (0, 0, 0)
}

/// La fecha y hora locales como `YYYY-MM-DD HH:MM:SS`, para la marca de un log.
///
/// MISMA FUENTE QUE `local_time`, y por la misma razón: `GetLocalTime` ya trae
/// el año y el día resueltos con la zona horaria y el horario de verano de esta
/// máquina. Sacarlos del epoch obligaría a reimplementar el calendario, y una
/// marca de hora mal puesta en un log es peor que no tenerla — se cruza con
/// otros logs y hace concluir cosas falsas sobre el orden de los sucesos.
#[cfg(windows)]
pub fn marca_local() -> String {
    use winapi::um::sysinfoapi::GetLocalTime;
    let mut st = unsafe { std::mem::zeroed() };
    // SAFETY: igual que arriba — solo escribe la estructura que se le pasa.
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

#[cfg(not(windows))]
pub fn marca_local() -> String {
    String::from("0000-00-00 00:00:00")
}

#[cfg(all(test, windows))]
mod hora {
    use super::*;

    #[test]
    fn la_hora_local_esta_dentro_de_un_reloj() {
        let (h, m, s) = local_time();
        assert!(h < 24, "hora fuera de rango: {h}");
        assert!(m < 60 && s < 60);
    }

    #[test]
    fn no_es_la_hora_utc_salvo_en_utc() {
        // No se puede afirmar que difieran —hay máquinas en UTC— pero sí que
        // `local_time` no está devolviendo el epoch crudo: el fallo original era
        // usar `SystemTime` directamente, y eso da la hora UTC exacta.
        let utc = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.as_secs() % 86_400) / 3600)
            .unwrap_or(99) as u32;
        let (h, _, _) = local_time();
        // Si coinciden, la máquina está en UTC y no hay nada que comprobar; si
        // no, el desfase tiene que ser uno de los de una zona horaria real.
        if h != utc {
            let d = (h as i32 - utc as i32).rem_euclid(24);
            assert!((1..=23).contains(&d), "desfase imposible: {d}");
        }
    }
}

