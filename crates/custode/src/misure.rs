//! Misure delle sessioni: CPU e memoria dell'albero dei processi, container Docker.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Il processo `pid` e tutti i suoi discendenti.
pub fn albero(pid: i32) -> Vec<i32> {
    let mut tutti = vec![pid];
    let mut i = 0;
    while i < tutti.len() && tutti.len() < 4096 {
        tutti.extend(figli(tutti[i]));
        i += 1;
    }
    tutti
}

fn figli(pid: i32) -> Vec<i32> {
    let mut buf = vec![0i32; 256];
    loop {
        let byte = (buf.len() * std::mem::size_of::<i32>()) as i32;
        // SAFETY: il buffer è valido per `byte` byte.
        let n = unsafe { libc::proc_listchildpids(pid, buf.as_mut_ptr().cast(), byte) };
        if n <= 0 {
            return Vec::new();
        }
        // Su macOS il risultato è il numero di pid; se riempie il buffer si riprova più grande.
        let n = n as usize;
        if n < buf.len() {
            buf.truncate(n);
            return buf.into_iter().filter(|p| *p > 0).collect();
        }
        if buf.len() >= 65536 {
            return buf;
        }
        buf.resize(buf.len() * 4, 0);
    }
}

/// Fattore da tempo «mach» a nanosecondi (su Apple Silicon un tick non è un nanosecondo).
fn ns_per_tick() -> f64 {
    #[repr(C)]
    struct Base {
        numer: u32,
        denom: u32,
    }
    unsafe extern "C" {
        fn mach_timebase_info(info: *mut Base) -> i32;
    }
    static FATTORE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *FATTORE.get_or_init(|| {
        let mut tb = Base { numer: 0, denom: 0 };
        // SAFETY: struttura con lo stesso layout di `mach_timebase_info_data_t`.
        unsafe { mach_timebase_info(&mut tb) };
        if tb.denom == 0 { 1. } else { tb.numer as f64 / tb.denom as f64 }
    })
}

/// Tempo di CPU (ns) e impronta fisica (byte) di un processo.
fn uso(pid: i32) -> Option<(u64, u64)> {
    // SAFETY: struttura zero-inizializzata del tipo che la versione 4 riempie.
    let mut ri: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    let r = unsafe {
        libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, (&mut ri as *mut libc::rusage_info_v4).cast())
    };
    if r != 0 {
        return None;
    }
    let cpu = ((ri.ri_user_time + ri.ri_system_time) as f64 * ns_per_tick()) as u64;
    Some((cpu, ri.ri_phys_footprint))
}

/// Somma di CPU (ns) e impronta (byte) dei processi indicati; quelli spariti non contano.
pub fn campione(pids: &[i32]) -> (u64, u64) {
    pids.iter().filter_map(|p| uso(*p)).fold((0, 0), |(c, m), (c2, m2)| (c + c2, m + m2))
}

/// Ultime misure di una sessione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Valori {
    pub agenti: u32,
    pub cpu: f32,
    pub memoria_mb: u32,
    pub docker: bool,
}

/// Vale la pena di dirlo alla finestra? Solo cambi visibili: agenti o Docker, CPU di almeno
/// 5 punti, memoria di almeno il 5 %.
pub fn da_mandare(prima: Option<&Valori>, ora: &Valori) -> bool {
    let Some(p) = prima else { return true };
    p.agenti != ora.agenti
        || p.docker != ora.docker
        || (p.cpu - ora.cpu).abs() >= 5.
        || (p.memoria_mb as f32 - ora.memoria_mb as f32).abs() >= p.memoria_mb.max(1) as f32 * 0.05
}

/// CPU in % a partire da due campioni.
#[derive(Default)]
pub struct Cronometro {
    ultimi: HashMap<u64, (Instant, u64)>,
}

impl Cronometro {
    pub fn cpu(&mut self, id: u64, ora: Instant, cpu_ns: u64) -> f32 {
        let pct = match self.ultimi.get(&id) {
            Some((t, c)) if ora > *t => {
                let dt = (ora - *t).as_nanos() as f64;
                (cpu_ns.saturating_sub(*c) as f64 / dt * 100.) as f32
            }
            _ => 0.,
        };
        self.ultimi.insert(id, (ora, cpu_ns));
        pct
    }

    pub fn dimentica(&mut self, vivi: &HashSet<u64>) {
        self.ultimi.retain(|id, _| vivi.contains(id));
    }
}

/// Progetti Compose con almeno un container in esecuzione. Docker assente o spento: nessuno.
/// `None` solo se `docker` non risponde entro `tempo`: chi chiama tiene quello che sapeva.
pub fn progetti_docker(docker: &Path, tempo: Duration) -> Option<HashSet<String>> {
    let mut figlio = Command::new(docker)
        .args(["ps", "--format", "{{.Label \"com.docker.compose.project\"}}"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut figlio) = figlio else { return Some(HashSet::new()) };
    let fine = Instant::now() + tempo;
    loop {
        match figlio.try_wait() {
            Ok(Some(stato)) if stato.success() => break,
            Ok(Some(_)) | Err(_) => return Some(HashSet::new()),
            Ok(None) if Instant::now() >= fine => {
                let _ = figlio.kill();
                let _ = figlio.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let mut testo = String::new();
    std::io::Read::read_to_string(&mut figlio.stdout.take()?, &mut testo).ok()?;
    Some(testo.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn albero_trova_i_nipoti() {
        let mut c = Command::new("/bin/sh").args(["-c", "sleep 30 & sleep 30 & wait"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let a = albero(c.id() as i32);
        let _ = c.kill();
        for p in &a[1..] {
            // SAFETY: figli del processo avviato da questo test.
            unsafe { libc::kill(*p, libc::SIGKILL) };
        }
        let _ = c.wait();
        assert_eq!(a.len(), 3, "{a:?}");
    }

    #[test]
    fn memoria_di_se_stesso() {
        let (_, m) = campione(&[std::process::id() as i32]);
        assert!(m > 1 << 20, "{m}");
    }

    #[test]
    fn soglie() {
        let v = Valori { agenti: 0, cpu: 10., memoria_mb: 100, docker: false };
        assert!(da_mandare(None, &v));
        assert!(!da_mandare(Some(&v), &Valori { cpu: 14., memoria_mb: 104, ..v }));
        assert!(da_mandare(Some(&v), &Valori { cpu: 15., ..v }));
        assert!(da_mandare(Some(&v), &Valori { memoria_mb: 105, ..v }));
        assert!(da_mandare(Some(&v), &Valori { agenti: 1, ..v }));
    }

    /// Docker spento o assente: nessun progetto (l'icona si spegne). Solo un tempo scaduto
    /// lascia le cose come stavano.
    #[test]
    fn docker_assente_o_spento() {
        let vuoto = Some(HashSet::new());
        assert_eq!(progetti_docker(Path::new("/nessun/docker"), Duration::from_secs(1)), vuoto);
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("docker");
        std::fs::write(&f, "#!/bin/sh\necho regia-3\nexit 1\n").unwrap();
        std::fs::set_permissions(&f, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert_eq!(progetti_docker(&f, Duration::from_secs(2)), vuoto);
        std::fs::write(&f, "#!/bin/sh\nsleep 5\n").unwrap();
        assert_eq!(progetti_docker(&f, Duration::from_millis(300)), None);
    }
}
