//! Recolección de datos del sistema. Corre en un hilo aparte para que la
//! ventana nunca se trabe.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, InterfaceOperationalState, MemoryRefreshKind, Networks,
    ProcessRefreshKind, ProcessesToUpdate, System,
};

#[derive(Clone, Default)]
pub struct Red {
    pub nombre: String,
    pub activa: bool,
    pub ip: String,
    pub subida: f64,
    pub bajada: f64,
    pub total_subida: u64,
    pub total_bajada: u64,
}

#[derive(Clone, Default)]
pub struct Proceso {
    pub nombre: String,
    pub pid: u32,
    pub pct: f32,
}

#[derive(Clone, Default)]
pub struct Disco {
    pub nombre: String,
    pub usado: u64,
    pub total: u64,
}

#[derive(Clone, Default)]
pub struct Datos {
    pub modelo: String,
    pub so: String,
    pub frec: f64,
    pub frec_min: f64,
    pub frec_max: f64,
    pub temp: Option<f32>,
    pub nucleos: Vec<f32>,
    pub cpu: f32,
    pub ram_usada: u64,
    pub ram_total: u64,
    pub swap_usada: u64,
    pub swap_total: u64,
    pub redes: Vec<Red>,
    pub conexiones: usize,
    pub top_cpu: Vec<Proceso>,
    pub top_ram: Vec<Proceso>,
    pub discos: Vec<Disco>,
    pub encendido: u64,
}

pub struct Recolector {
    sys: System,
    redes: Networks,
    discos: Disks,
    #[cfg(target_os = "linux")]
    sensores: sysinfo::Components,
    inicio_red: HashMap<String, (u64, u64)>,
    ultima: Instant,
    ultimo_disco: Option<Instant>,
    modelo: String,
    so: String,
    discos_cache: Vec<Disco>,
    #[cfg(windows)]
    tiempos: Vec<(i64, i64)>,
}

impl Recolector {
    pub fn nuevo() -> Result<Self, String> {
        let e = |x: sysinfo::Error| format!("{x:?}");
        let mut sys = System::new().map_err(e)?;
        // En Windows el uso se mide aparte (ver `uso_nucleos`): sysinfo usaría
        // los contadores PDH, que son más pesados y a veces están dañados.
        let tipo = CpuRefreshKind::nothing().with_frequency();
        #[cfg(not(windows))]
        let tipo = tipo.with_usage();
        sys.refresh_cpu_list(tipo);
        let modelo = sys
            .cpus()
            .first()
            .map(|c| c.brand().split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "N/A".into());
        Ok(Self {
            sys,
            redes: Networks::new_with_refreshed_list().map_err(e)?,
            discos: Disks::new().map_err(e)?,
            #[cfg(target_os = "linux")]
            sensores: sysinfo::Components::new_with_refreshed_list().map_err(e)?,
            inicio_red: HashMap::new(),
            ultima: Instant::now(),
            ultimo_disco: None,
            modelo,
            so: System::name().unwrap_or_else(|_| std::env::consts::OS.into()),
            discos_cache: Vec::new(),
            #[cfg(windows)]
            tiempos: tiempos_cpu(),
        })
    }

    pub fn leer(&mut self) -> Datos {
        let tipo = CpuRefreshKind::nothing().with_frequency();
        #[cfg(not(windows))]
        let tipo = tipo.with_usage();
        self.sys.refresh_cpu_specifics(tipo);
        self.sys
            .refresh_memory_specifics(MemoryRefreshKind::everything());
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        self.redes.refresh(true);
        let dt = self.ultima.elapsed().as_secs_f64().max(0.05);
        self.ultima = Instant::now();

        #[cfg(windows)]
        let nucleos = self.uso_nucleos();
        #[cfg(not(windows))]
        let nucleos: Vec<f32> = self
            .sys
            .cpus()
            .iter()
            .map(|c| c.usage().clamp(0.0, 100.0))
            .collect();
        let n = nucleos.len().max(1) as f32;
        let cpu = nucleos.iter().sum::<f32>() / n;
        let frec_sys =
            self.sys.cpus().iter().map(|c| c.frequency() as f64).sum::<f64>() / n as f64;
        let (frec, frec_min, frec_max) = frecuencias(frec_sys, nucleos.len());

        // Procesos: una sola pasada sirve para los dos rankings.
        let ram_total = self.sys.total_memory();
        let mut procs: Vec<(&std::ffi::OsStr, u32, f32, u64)> = self
            .sys
            .processes()
            .values()
            // Windows: el "proceso inactivo" (PID 0) no es carga real.
            .filter(|p| p.pid().as_u32() != 0 && p.thread_kind().is_none())
            .map(|p| (p.name(), p.pid().as_u32(), p.cpu_usage() / n, p.memory()))
            .collect();
        let arma = |v: &[(&std::ffi::OsStr, u32, f32, u64)], ram: bool| {
            v.iter()
                .take(5)
                .map(|p| Proceso {
                    nombre: p.0.to_string_lossy().into_owned(),
                    pid: p.1,
                    pct: if ram {
                        p.3 as f32 * 100.0 / ram_total.max(1) as f32
                    } else {
                        p.2
                    },
                })
                .collect::<Vec<_>>()
        };
        procs.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.3.cmp(&a.3)));
        let top_cpu = arma(&procs, false);
        procs.sort_by(|a, b| b.3.cmp(&a.3));
        let top_ram = arma(&procs, true);

        let mut redes = Vec::new();
        for (nombre, d) in self.redes.iter() {
            let nombre = nombre.to_string_lossy().into_owned();
            let min = nombre.to_lowercase();
            if min == "lo" || min.contains("loopback") || nombre.contains('*') {
                continue;
            }
            let (up, down) = (d.total_transmitted(), d.total_received());
            let ini = *self.inicio_red.entry(nombre.clone()).or_insert((up, down));
            let ip = d
                .ip_networks()
                .iter()
                .find(|i| i.addr.is_ipv4())
                .map(|i| i.addr.to_string())
                .unwrap_or_default();
            let activa = match d.operational_state() {
                InterfaceOperationalState::Up => true,
                // Las interfaces virtuales (VPN, etc.) informan "Unknown".
                InterfaceOperationalState::Unknown => !ip.is_empty(),
                _ => false,
            };
            redes.push(Red {
                nombre,
                activa,
                ip,
                subida: d.transmitted() as f64 / dt,
                bajada: d.received() as f64 / dt,
                total_subida: up.saturating_sub(ini.0),
                total_bajada: down.saturating_sub(ini.1),
            });
        }
        redes.sort_by(|a, b| {
            (b.activa, !b.ip.is_empty())
                .cmp(&(a.activa, !a.ip.is_empty()))
                .then(a.nombre.cmp(&b.nombre))
        });
        redes.truncate(3);

        // El espacio en disco cambia lento: se consulta cada 15 s.
        if self
            .ultimo_disco
            .map_or(true, |t| t.elapsed() > Duration::from_secs(15))
        {
            self.ultimo_disco = Some(Instant::now());
            self.discos_cache = self.leer_discos();
        }

        Datos {
            modelo: self.modelo.clone(),
            so: self.so.clone(),
            frec,
            frec_min,
            frec_max,
            temp: self.temperatura(),
            nucleos,
            cpu,
            ram_usada: ram_total.saturating_sub(self.sys.available_memory()),
            ram_total,
            swap_usada: self.sys.used_swap(),
            swap_total: self.sys.total_swap(),
            redes,
            conexiones: conexiones(),
            top_cpu,
            top_ram,
            discos: self.discos_cache.clone(),
            encendido: System::uptime().unwrap_or(0),
        }
    }

    #[cfg(windows)]
    fn uso_nucleos(&mut self) -> Vec<f32> {
        let t = tiempos_cpu();
        let uso = t
            .iter()
            .enumerate()
            .map(|(i, &(inactivo, total))| {
                let (i0, t0) = self.tiempos.get(i).copied().unwrap_or((inactivo, total));
                let dt = (total - t0) as f32;
                if dt <= 0.0 {
                    return 0.0;
                }
                (100.0 - (inactivo - i0) as f32 * 100.0 / dt).clamp(0.0, 100.0)
            })
            .collect();
        self.tiempos = t;
        uso
    }

    fn leer_discos(&mut self) -> Vec<Disco> {
        self.discos
            .refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
        let mut vistos = Vec::new();
        let mut v: Vec<Disco> = Vec::new();
        for d in self.discos.iter() {
            let punto = d.mount_point().to_string_lossy().into_owned();
            if d.total_space() == 0
                || punto.starts_with("/boot")
                || punto.starts_with("/snap")
                || punto.starts_with("/var/snap")
                || (cfg!(unix) && vistos.contains(&d.name().to_owned()))
            {
                continue;
            }
            vistos.push(d.name().to_owned());
            v.push(Disco {
                nombre: punto,
                usado: d.total_space().saturating_sub(d.available_space()),
                total: d.total_space(),
            });
        }
        v.sort_by(|a, b| a.nombre.cmp(&b.nombre));
        v.truncate(4);
        v
    }

    #[cfg(target_os = "linux")]
    fn temperatura(&mut self) -> Option<f32> {
        self.sensores.refresh(false);
        let claves = ["tctl", "tdie", "package", "k10temp", "coretemp", "cpu", "x86_pkg"];
        claves.iter().find_map(|k| {
            self.sensores
                .iter()
                .find(|c| c.label().to_lowercase().contains(k))
                .and_then(|c| c.temperature())
                .filter(|t| t.is_finite() && *t > 0.0)
        })
    }

    // En Windows la temperatura exige permisos de administrador.
    #[cfg(not(target_os = "linux"))]
    fn temperatura(&mut self) -> Option<f32> {
        None
    }
}

#[cfg(target_os = "linux")]
fn frecuencias(actual: f64, _n: usize) -> (f64, f64, f64) {
    let lee = |a: &str| {
        std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu0/cpufreq/{a}"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map_or(0.0, |k| k / 1000.0)
    };
    (actual, lee("cpuinfo_min_freq"), lee("cpuinfo_max_freq"))
}

#[cfg(windows)]
fn frecuencias(actual: f64, n: usize) -> (f64, f64, f64) {
    use windows_sys::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
    // PROCESSOR_POWER_INFORMATION: Number, MaxMhz, CurrentMhz, MhzLimit, MaxIdle, CurrentIdle
    let mut buf = vec![[0u32; 6]; n.max(1)];
    let r = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            std::ptr::null(),
            0,
            buf.as_mut_ptr().cast(),
            (buf.len() * 24) as u32,
        )
    };
    if r != 0 {
        return (actual, 0.0, 0.0);
    }
    let f = if actual > 0.0 { actual } else { buf[0][2] as f64 };
    (f, 0.0, buf[0][1] as f64)
}

#[cfg(target_os = "linux")]
fn conexiones() -> usize {
    ["tcp", "tcp6", "udp", "udp6"]
        .iter()
        .filter_map(|f| std::fs::read(format!("/proc/net/{f}")).ok())
        .map(|b| b.iter().filter(|c| **c == b'\n').count().saturating_sub(1))
        .sum()
}

#[cfg(windows)]
fn conexiones() -> usize {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    // Todas estas tablas empiezan con un DWORD con la cantidad de filas.
    fn contar(f: impl Fn(*mut core::ffi::c_void, *mut u32) -> u32) -> usize {
        let mut tam = 0u32;
        f(std::ptr::null_mut(), &mut tam);
        for _ in 0..3 {
            tam += 4096;
            let mut buf = vec![0u32; tam as usize / 4 + 1];
            if f(buf.as_mut_ptr().cast(), &mut tam) == 0 {
                return buf[0] as usize;
            }
        }
        0
    }
    [2u32, 23] // AF_INET, AF_INET6
        .iter()
        .map(|&af| unsafe {
            contar(|p, t| GetExtendedTcpTable(p, t, 0, af, TCP_TABLE_OWNER_PID_ALL, 0))
                + contar(|p, t| GetExtendedUdpTable(p, t, 0, af, UDP_TABLE_OWNER_PID, 0))
        })
        .sum()
}

/// Por núcleo: (tiempo inactivo, tiempo total). Mismo método que psutil.
#[cfg(windows)]
fn tiempos_cpu() -> Vec<(i64, i64)> {
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQuerySystemInformation(c: i32, p: *mut core::ffi::c_void, n: u32, r: *mut u32) -> i32;
    }
    // SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION (48 bytes): Idle, Kernel
    // (incluye Idle), User, Dpc, Interrupt, InterruptCount.
    let mut buf = vec![[0i64; 6]; 256];
    let mut escrito = 0u32;
    let r = unsafe {
        NtQuerySystemInformation(8, buf.as_mut_ptr().cast(), (buf.len() * 48) as u32, &mut escrito)
    };
    if r < 0 {
        return Vec::new();
    }
    buf.truncate(escrito as usize / 48);
    buf.iter().map(|b| (b[0], b[1] + b[2])).collect()
}
