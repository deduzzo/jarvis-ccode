//! I processi: chi sono, quanto pesano, come si fermano.
//!
//! | | macOS | Linux | Windows |
//! | --- | --- | --- | --- |
//! | elenco, padre, nome, avvio | `proc_pidinfo` | `/proc/<pid>/stat` | `Toolhelp32`, `GetProcessTimes` |
//! | figli | `proc_listchildpids` | `/proc/<pid>/task/*/children` | `Toolhelp32` |
//! | CPU e memoria | `proc_pid_rusage` | `/proc/<pid>/stat`, `statm` | `GetProcessTimes`, `GetProcessMemoryInfo` |
//! | memoria del computer | `sysctl` | `/proc/meminfo` | `GlobalMemoryStatusEx` |
//! | segnali | `kill` | `kill` | `TerminateProcess` (ogni segnale chiude) |
//! | gruppo di processi | `process_group(0)` | uguale | l'albero dei discendenti |
//! | arresto ordinato | `signal-hook` | uguale | evento della console |

use std::process::Command;

/// Un processo: pid, padre, nome e istante di avvio in microsecondi (0 se non si sa).
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub pid: i32,
    pub padre: i32,
    /// Il nome breve del comando (`claude`, `node`, `zsh`), senza `.exe`.
    pub comando: String,
    /// Il nome lungo dove il sistema lo tiene (su macOS `pbi_name`), altrimenti il comando.
    pub nome: String,
    pub avvio: u64,
}

/// Padre, nome e avvio di un processo.
pub fn info(pid: i32) -> Option<Info> {
    imp::info(pid)
}

/// Solo il padre. Su macOS la scheda completa può essere inaccessibile per
/// un antenato di sistema anche se il kernel ne espone la parentela.
#[cfg(target_os = "macos")]
pub fn padre(pid: i32) -> Option<i32> {
    let mut dati = std::mem::MaybeUninit::<libc::proc_bsdshortinfo>::uninit();
    let dim = std::mem::size_of_val(&dati) as i32;
    // SAFETY: il buffer è della dimensione attesa, lo si legge solo se riempito.
    unsafe {
        let n = libc::proc_pidinfo(pid, libc::PROC_PIDT_SHORTBSDINFO, 0, dati.as_mut_ptr().cast(), dim);
        (n == dim).then(|| dati.assume_init().pbsi_ppid as i32)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn padre(pid: i32) -> Option<i32> {
    info(pid).map(|p| p.padre)
}

#[cfg(windows)]
pub(crate) use imp::eseguibile;

/// Capo della sessione Unix cui appartiene il processo, anche se il padre è uscito.
#[cfg(unix)]
pub fn capo_sessione(pid: i32) -> Option<u32> {
    // SAFETY: getsid interroga il kernel senza usare memoria del chiamante.
    let sid = unsafe { libc::getsid(pid) };
    (sid > 0).then_some(sid as u32)
}

/// Tutti i processi visibili.
pub fn tutti() -> Vec<Info> {
    imp::tutti()
}

/// I figli diretti di un processo.
pub fn figli(pid: i32) -> Vec<i32> {
    imp::figli(pid)
}

/// La shell `pid` aspetta un comando? Falso se ne sta eseguendo uno o ha lavori in sottofondo. Gli
/// aiutanti del prompt (`gitstatusd`, altre copie della shell) non contano.
pub fn shell_ferma(pid: i32) -> bool {
    let Some(shell) = info(pid) else { return false };
    let aiutante = |p: &i32| info(*p).is_none_or(|i| i.comando == shell.comando || i.comando.starts_with("gitstatus"));
    imp::in_primo_piano(pid).is_none_or(|p| p == pid) && albero(pid)[1..].iter().all(aiutante)
}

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

/// Tempo di CPU (ns) e memoria fisica (byte) di un processo.
pub fn uso(pid: i32) -> Option<(u64, u64)> {
    imp::uso(pid)
}

/// Memoria del computer in GB e percentuale libera.
pub fn memoria() -> (u32, u8) {
    imp::memoria()
}

/// Che cosa chiedere a un processo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segnale {
    /// Come la chiusura del terminale (SIGHUP): il programma può salvare e uscire.
    Riaggancia,
    /// Chiusura ordinata (SIGTERM).
    Termina,
    /// Chiusura immediata (SIGKILL).
    Uccidi,
}

/// Manda il segnale al processo. Su Windows ogni segnale chiude subito: senza gruppo non c'è un
/// modo sicuro di chiedere la chiusura a un processo solo.
pub fn segnala(pid: i32, s: Segnale) -> bool {
    pid > 1 && imp::segnala(pid, s)
}

/// Manda il segnale al gruppo di processi di cui `capo` è il capo (creato con [`nuovo_gruppo`]).
/// Su Windows [`Segnale::Riaggancia`] e [`Segnale::Termina`] mandano Ctrl-Break al gruppo, che
/// il programma può gestire per chiudere in ordine; se il gruppo non è nella console di chi
/// chiama (Ctrl-Break non parte) chiude `capo` e tutti i suoi discendenti, come
/// [`Segnale::Uccidi`].
pub fn segnala_gruppo(capo: i32, s: Segnale) -> bool {
    capo > 1 && imp::segnala_gruppo(capo, s)
}

/// Il comando parte in un gruppo di processi suo: [`segnala_gruppo`] lo ferma con i figli.
pub fn nuovo_gruppo(c: &mut Command) -> &mut Command {
    imp::nuovo_gruppo(c)
}

/// Il comando parte staccato da chi lo avvia: sopravvive alla sua chiusura (il custode).
pub fn staccato(c: &mut Command) -> &mut Command {
    imp::staccato(c)
}

/// Lega a questo processo tutti i discendenti che avvierà: su Windows un job object che li chiude
/// quando questo processo finisce, anche se crolla (i figli orfani non restano in giro, come quelli
/// dei terminali chiusi su macOS e Linux). Su macOS e Linux non fa nulla. Vero se è fatto.
pub fn lega_i_discendenti() -> bool {
    imp::lega_i_discendenti()
}

/// L'arresto ordinato del processo: SIGTERM, SIGINT o SIGHUP su macOS e Linux; Ctrl-C, chiusura
/// della console o uscita dell'utente su Windows. [`prepara_arresto`] va chiamata all'inizio,
/// prima di creare thread; [`Arresto::aspetta`] blocca finché arriva.
pub struct Arresto(imp::Arresto);

/// Si prepara a ricevere l'arresto: da chiamare prima di creare qualunque thread.
pub fn prepara_arresto() -> Arresto {
    Arresto(imp::prepara_arresto())
}

impl Arresto {
    /// Aspetta l'arresto e dice quale (il numero del segnale, o dell'evento su Windows).
    pub fn aspetta(&mut self) -> i32 {
        imp::aspetta(&mut self.0)
    }
}

#[cfg(unix)]
mod unix {
    use super::Segnale;
    use std::process::Command;

    fn numero(s: Segnale) -> i32 {
        match s {
            Segnale::Riaggancia => libc::SIGHUP,
            Segnale::Termina => libc::SIGTERM,
            Segnale::Uccidi => libc::SIGKILL,
        }
    }

    pub fn segnala(pid: i32, s: Segnale) -> bool {
        // SAFETY: un segnale a un processo, nessuna memoria coinvolta.
        unsafe { libc::kill(pid, numero(s)) == 0 }
    }

    pub fn segnala_gruppo(capo: i32, s: Segnale) -> bool {
        // SAFETY: un segnale a un gruppo di processi, nessuna memoria coinvolta.
        unsafe { libc::kill(-capo, numero(s)) == 0 }
    }

    pub fn nuovo_gruppo(c: &mut Command) -> &mut Command {
        std::os::unix::process::CommandExt::process_group(c, 0)
    }

    pub fn staccato(c: &mut Command) -> &mut Command {
        nuovo_gruppo(c)
    }

    pub fn lega_i_discendenti() -> bool {
        true
    }

    pub type Arresto = signal_hook::iterator::Signals;

    pub fn prepara_arresto() -> Arresto {
        // Una maschera con SIG_BLOCK verrebbe ereditata dalle PTY anche dopo
        // exec: non riceverebbero SIGHUP e perderebbero la chiusura ordinata.
        Arresto::new([libc::SIGTERM, libc::SIGINT, libc::SIGHUP])
            .expect("impossibile ascoltare i segnali di arresto")
    }

    pub fn aspetta(a: &mut Arresto) -> i32 {
        a.forever().next().expect("ascolto dei segnali terminato")
    }
}

#[cfg(target_os = "macos")]
mod imp {
    pub use super::unix::*;
    use super::Info;

    fn bsd(pid: i32) -> Option<libc::proc_bsdinfo> {
        // SAFETY: struttura semplice riempita dal kernel, dimensione passata esplicitamente.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let n = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                (&mut info as *mut libc::proc_bsdinfo).cast(),
                std::mem::size_of::<libc::proc_bsdinfo>() as i32,
            )
        };
        (n as usize == std::mem::size_of::<libc::proc_bsdinfo>()).then_some(info)
    }

    fn testo(b: &[std::ffi::c_char]) -> String {
        let b: Vec<u8> = b.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
        String::from_utf8_lossy(&b).into_owned()
    }

    fn da_bsd(pid: i32, info: &libc::proc_bsdinfo) -> Info {
        let comando = testo(&info.pbi_comm);
        let mut nome = testo(&info.pbi_name);
        if nome.is_empty() {
            nome = comando.clone();
        }
        Info {
            pid,
            padre: info.pbi_ppid as i32,
            comando,
            nome,
            avvio: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
        }
    }

    pub fn info(pid: i32) -> Option<Info> {
        bsd(pid).map(|b| da_bsd(pid, &b))
    }

    /// Il gruppo di processi in primo piano nel terminale di `pid`.
    pub fn in_primo_piano(pid: i32) -> Option<i32> {
        bsd(pid).map(|b| b.e_tpgid as i32).filter(|p| *p > 0)
    }

    pub fn tutti() -> Vec<Info> {
        // SAFETY: con buffer nullo dice solo quanti sono.
        let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
        if n <= 0 {
            return Vec::new();
        }
        let mut pids = vec![0i32; n as usize + 64];
        let byte = (pids.len() * std::mem::size_of::<i32>()) as i32;
        // SAFETY: il buffer è valido per `byte` byte.
        let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), byte) };
        pids.truncate(n.max(0) as usize);
        pids.into_iter().filter(|p| *p > 0).filter_map(info).collect()
    }

    pub fn figli(pid: i32) -> Vec<i32> {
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

    pub fn uso(pid: i32) -> Option<(u64, u64)> {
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

    /// La stessa percentuale di `memory_pressure`.
    pub fn memoria() -> (u32, u8) {
        fn leggi<T: Default>(nome: &str) -> T {
            let mut v = T::default();
            let mut dim = std::mem::size_of::<T>();
            let c = std::ffi::CString::new(nome).unwrap();
            // SAFETY: `v` è grande `dim` byte.
            unsafe { libc::sysctlbyname(c.as_ptr(), (&mut v as *mut T).cast(), &mut dim, std::ptr::null_mut(), 0) };
            v
        }
        let byte: u64 = leggi("hw.memsize");
        let libera: u32 = leggi("kern.memorystatus_level");
        ((byte >> 30) as u32, libera.min(100) as u8)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    pub use super::unix::*;
    use super::Info;
    use std::sync::OnceLock;

    fn tick_al_secondo() -> u64 {
        static V: OnceLock<u64> = OnceLock::new();
        // SAFETY: sysconf legge solo una costante del sistema.
        *V.get_or_init(|| (unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).max(1) as u64)
    }

    fn pagina() -> u64 {
        static V: OnceLock<u64> = OnceLock::new();
        // SAFETY: come sopra.
        *V.get_or_init(|| (unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).max(1) as u64)
    }

    /// L'avvio del sistema, in secondi dal 1970 (`btime` di `/proc/stat`).
    fn avvio_sistema() -> u64 {
        static V: OnceLock<u64> = OnceLock::new();
        *V.get_or_init(|| {
            std::fs::read_to_string("/proc/stat")
                .ok()
                .and_then(|s| s.lines().find_map(|l| l.strip_prefix("btime ").and_then(|v| v.trim().parse().ok())))
                .unwrap_or(0)
        })
    }

    /// `/proc/<pid>/stat`: il comando (tra parentesi, può contenere spazi) e i campi dopo.
    fn stat(pid: i32) -> Option<(String, Vec<String>)> {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (a, b) = (s.find('(')?, s.rfind(')')?);
        let comando = s[a + 1..b].to_string();
        let campi = s[b + 1..].split_whitespace().map(String::from).collect();
        Some((comando, campi))
    }

    pub fn info(pid: i32) -> Option<Info> {
        let (comando, c) = stat(pid)?;
        // Dopo il comando: stato(0) padre(1) … utime(11) stime(12) … starttime(19).
        let padre = c.get(1)?.parse().ok()?;
        let partenza: u64 = c.get(19)?.parse().ok()?;
        let avvio = avvio_sistema() * 1_000_000 + partenza * 1_000_000 / tick_al_secondo();
        Some(Info { pid, padre, nome: comando.clone(), comando, avvio })
    }

    /// Il gruppo di processi in primo piano nel terminale di `pid`.
    pub fn in_primo_piano(pid: i32) -> Option<i32> {
        stat(pid)?.1.get(5)?.parse().ok().filter(|p| *p > 0)
    }

    fn pid_in_proc() -> Vec<i32> {
        let Ok(d) = std::fs::read_dir("/proc") else { return Vec::new() };
        d.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).filter(|p: &i32| *p > 0).collect()
    }

    pub fn tutti() -> Vec<Info> {
        pid_in_proc().into_iter().filter_map(info).collect()
    }

    pub fn figli(pid: i32) -> Vec<i32> {
        // Il kernel tiene i figli di ogni thread; se il file non c'è si guarda tutto /proc.
        if let Ok(d) = std::fs::read_dir(format!("/proc/{pid}/task")) {
            let mut v = Vec::new();
            let mut letto = false;
            for t in d.flatten() {
                if let Ok(s) = std::fs::read_to_string(t.path().join("children")) {
                    letto = true;
                    v.extend(s.split_whitespace().filter_map(|x| x.parse::<i32>().ok()));
                }
            }
            if letto {
                return v;
            }
        }
        tutti().into_iter().filter(|p| p.padre == pid && p.pid != pid).map(|p| p.pid).collect()
    }

    pub fn uso(pid: i32) -> Option<(u64, u64)> {
        let (_, c) = stat(pid)?;
        let tick: u64 = c.get(11)?.parse::<u64>().ok()? + c.get(12)?.parse::<u64>().ok()?;
        let cpu = tick * 1_000_000_000 / tick_al_secondo();
        let statm = std::fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
        let residenti: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        Some((cpu, residenti * pagina()))
    }

    pub fn memoria() -> (u32, u8) {
        let s = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let kb = |k: &str| -> u64 {
            s.lines()
                .find_map(|l| l.strip_prefix(k).and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok()))
                .unwrap_or(0)
        };
        let (tot, libera) = (kb("MemTotal:"), kb("MemAvailable:"));
        let pct = if tot == 0 { 0 } else { (libera * 100 / tot).min(100) as u8 };
        ((tot >> 20) as u32, pct)
    }
}

#[cfg(windows)]
mod imp {
    use super::{Info, Segnale};
    use std::process::Command;
    use std::sync::{Condvar, Mutex};
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS, GetCurrentProcess, GetProcessTimes, OpenProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
    };

    /// Un handle che si chiude da solo.
    struct Maniglia(HANDLE);
    impl Drop for Maniglia {
        fn drop(&mut self) {
            // SAFETY: handle aperto da noi e chiuso una volta sola.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn apri(pid: i32, diritti: u32) -> Option<Maniglia> {
        // SAFETY: OpenProcess non tocca memoria nostra; un handle nullo è un errore.
        let h = unsafe { OpenProcess(diritti, 0, pid as u32) };
        (!h.is_null()).then_some(Maniglia(h))
    }

    pub(crate) fn eseguibile(pid: i32) -> Option<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};

        let h = apri(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut nome = vec![0u16; 32768];
        let mut n = nome.len() as u32;
        // SAFETY: handle del processo ancora aperto e spazio per n caratteri UTF-16.
        let ok = unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, nome.as_mut_ptr(), &mut n) };
        (ok != 0).then(|| std::ffi::OsString::from_wide(&nome[..n as usize]).into())
    }

    /// Tutti i processi dall'istantanea: pid, padre, nome dell'eseguibile senza `.exe`.
    fn istantanea() -> Vec<(i32, i32, String)> {
        let mut v = Vec::new();
        // SAFETY: istantanea dei processi; la si chiude con `Maniglia`.
        let h = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if h == INVALID_HANDLE_VALUE {
            return v;
        }
        let _h = Maniglia(h);
        // SAFETY: struttura semplice con la dimensione impostata come chiede l'API.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = unsafe { Process32FirstW(h, &mut e) } != 0;
        while ok {
            let fine = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let mut nome = String::from_utf16_lossy(&e.szExeFile[..fine]);
            if nome.to_ascii_lowercase().ends_with(".exe") {
                nome.truncate(nome.len() - 4);
            }
            v.push((e.th32ProcessID as i32, e.th32ParentProcessID as i32, nome));
            // SAFETY: come sopra.
            ok = unsafe { Process32NextW(h, &mut e) } != 0;
        }
        v
    }

    fn cento_ns(f: &FILETIME) -> u64 {
        ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
    }

    /// Avvio (µs dal 1970) e CPU (ns) di un processo.
    fn tempi(pid: i32) -> Option<(u64, u64)> {
        let h = apri(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut a, mut b, mut k, mut u) = (z, z, z, z);
        // SAFETY: quattro FILETIME validi da riempire.
        if unsafe { GetProcessTimes(h.0, &mut a, &mut b, &mut k, &mut u) } == 0 {
            return None;
        }
        // FILETIME conta da 1601 in unità di 100 ns.
        let avvio = (cento_ns(&a) / 10).saturating_sub(11_644_473_600_000_000);
        Some((avvio, (cento_ns(&k) + cento_ns(&u)) * 100))
    }

    pub fn info(pid: i32) -> Option<Info> {
        let (_, padre, nome) = istantanea().into_iter().find(|p| p.0 == pid)?;
        let avvio = tempi(pid).map_or(0, |t| t.0);
        Some(Info { pid, padre, comando: nome.clone(), nome, avvio })
    }

    /// L'avvio resta 0: aprire ogni processo costa, e chi elenca tutto non lo usa.
    pub fn tutti() -> Vec<Info> {
        istantanea()
            .into_iter()
            .filter(|p| p.0 > 0)
            .map(|(pid, padre, nome)| Info { pid, padre, comando: nome.clone(), nome, avvio: 0 })
            .collect()
    }

    /// La console non lo dice: decidono i figli.
    pub fn in_primo_piano(_: i32) -> Option<i32> {
        None
    }

    pub fn figli(pid: i32) -> Vec<i32> {
        istantanea().into_iter().filter(|p| p.1 == pid && p.0 != pid && p.0 > 0).map(|p| p.0).collect()
    }

    pub fn uso(pid: i32) -> Option<(u64, u64)> {
        let (_, cpu) = tempi(pid)?;
        let h = apri(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        // SAFETY: struttura semplice con la dimensione passata esplicitamente.
        let mut m: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        let dim = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        m.cb = dim;
        if unsafe { K32GetProcessMemoryInfo(h.0, &mut m, dim) } == 0 {
            return None;
        }
        Some((cpu, m.WorkingSetSize as u64))
    }

    pub fn memoria() -> (u32, u8) {
        // SAFETY: struttura semplice con la dimensione impostata come chiede l'API.
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 || m.ullTotalPhys == 0 {
            return (0, 0);
        }
        ((m.ullTotalPhys >> 30) as u32, (m.ullAvailPhys * 100 / m.ullTotalPhys).min(100) as u8)
    }

    pub fn segnala(pid: i32, _s: Segnale) -> bool {
        let Some(h) = apri(pid, PROCESS_TERMINATE) else { return false };
        // SAFETY: handle valido con il diritto di chiudere il processo.
        unsafe { TerminateProcess(h.0, 1) != 0 }
    }

    pub fn segnala_gruppo(capo: i32, s: Segnale) -> bool {
        // Chiusura ordinata: Ctrl-Break al gruppo (il capo è nato con CREATE_NEW_PROCESS_GROUP,
        // quindi il suo pid è l'id del gruppo). Parte solo se il gruppo condivide la console di chi
        // chiama; se no si chiude come con `Uccidi`.
        // SAFETY: nessuna memoria coinvolta; `capo` è un id di gruppo.
        if s != Segnale::Uccidi && unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, capo as u32) } != 0 {
            return true;
        }
        // Prima i discendenti (dal più lontano), poi il capo: nessuno resta orfano a metà.
        let albero = super::albero(capo);
        for p in albero.iter().rev().filter(|p| **p != capo) {
            segnala(*p, s);
        }
        segnala(capo, s)
    }

    pub fn nuovo_gruppo(c: &mut Command) -> &mut Command {
        std::os::windows::process::CommandExt::creation_flags(c, CREATE_NEW_PROCESS_GROUP)
    }

    pub fn staccato(c: &mut Command) -> &mut Command {
        std::os::windows::process::CommandExt::creation_flags(c, CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
    }

    pub fn lega_i_discendenti() -> bool {
        // SAFETY: job senza nome e con la sicurezza predefinita (l'handle non si eredita); la
        // struttura dei limiti è semplice e ha la dimensione passata esplicitamente. L'handle del
        // job resta aperto per tutta la vita del processo: chiuso (all'uscita), chiude i figli.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return false;
            }
            let mut limiti: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limiti.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let dim = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            if SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limiti).cast(), dim) == 0 {
                CloseHandle(job);
                return false;
            }
            if AssignProcessToJobObject(job, GetCurrentProcess()) == 0 {
                CloseHandle(job);
                return false;
            }
            true
        }
    }

    pub struct Arresto;

    static CHIESTO: (Mutex<Option<i32>>, Condvar) = (Mutex::new(None), Condvar::new());

    unsafe extern "system" fn gestore(evento: u32) -> i32 {
        *CHIESTO.0.lock().unwrap() = Some(evento as i32);
        CHIESTO.1.notify_all();
        // Per la chiusura della console Windows ferma il processo appena il gestore torna:
        // si lascia il tempo al thread principale di chiudere le sessioni.
        std::thread::sleep(std::time::Duration::from_secs(10));
        1
    }

    pub fn prepara_arresto() -> Arresto {
        // SAFETY: registra una funzione `extern "system"` valida per tutta la vita del processo.
        unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(gestore), 1) };
        Arresto
    }

    pub fn aspetta(_a: &mut Arresto) -> i32 {
        let mut g = CHIESTO.0.lock().unwrap();
        loop {
            if let Some(e) = *g {
                return e;
            }
            g = CHIESTO.1.wait(g).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_stesso() {
        let io = std::process::id() as i32;
        let i = info(io).expect("il processo stesso si legge");
        assert_eq!(i.pid, io);
        assert!(i.padre > 0 && !i.comando.is_empty() && i.avvio > 0, "{i:?}");
        assert!(tutti().iter().any(|p| p.pid == io));
        // La CPU può essere ancora 0: su Linux si conta a scatti di 10 ms.
        let (_cpu, mem) = uso(io).unwrap();
        assert!(mem > 0);
        let (gb, pct) = memoria();
        assert!(gb > 0 && pct <= 100);
    }

    /// Su Windows: la cartella dove il figlio di prova scrive, se questo processo è quel figlio.
    #[cfg(windows)]
    fn figlio(variabile: &str) -> Option<std::path::PathBuf> {
        std::env::var_os(variabile).map(std::path::PathBuf::from)
    }

    /// Lancia questo stesso eseguibile di prova, solo con la prova `nome`, come figlio di prova.
    #[cfg(windows)]
    fn lancia_figlio(nome: &str, variabile: &str, cartella: &std::path::Path, gruppo: bool) -> std::process::Child {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args([nome, "--exact", "--nocapture", "--test-threads=1"]).env(variabile, cartella);
        if gruppo {
            nuovo_gruppo(&mut c);
        }
        c.spawn().unwrap()
    }

    #[cfg(windows)]
    fn aspetta_file(p: &std::path::Path) -> bool {
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !p.exists() && std::time::Instant::now() < fino {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        p.exists()
    }

    /// Il figlio di `chiusura_ordinata_su_windows`: a Ctrl-Break scrive «pulito» ed esce con 0.
    /// Lanciato da solo (senza la variabile) non fa nulla.
    #[cfg(windows)]
    #[test]
    fn figlio_che_chiude_in_ordine() {
        let Some(d) = figlio("REGIA_FIGLIO_ORDINATO") else { return };
        static CARTELLA: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        CARTELLA.set(d.clone()).unwrap();
        unsafe extern "system" fn gestore(_: u32) -> i32 {
            let _ = std::fs::write(CARTELLA.get().unwrap().join("pulito"), "sì");
            std::process::exit(0);
        }
        // SAFETY: funzione `extern "system"` valida per tutta la vita del processo.
        unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(gestore), 1) };
        std::fs::write(d.join("pronto"), "sì").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(60));
        std::process::exit(3);
    }

    /// Termina e Riaggancia chiedono la chiusura con Ctrl-Break: il programma la gestisce ed esce
    /// da solo, con il suo codice (non 1 di TerminateProcess).
    #[cfg(windows)]
    #[test]
    fn chiusura_ordinata_su_windows() {
        use windows_sys::Win32::System::Console::{AllocConsole, GetConsoleCP};
        // Il figlio usa la console di chi lo lancia: senza (come nei server della CI) se ne crea una.
        // SAFETY: funzioni della console senza memoria nostra.
        if unsafe { GetConsoleCP() } == 0 {
            unsafe { AllocConsole() };
        }
        let d = tempfile::tempdir().unwrap();
        let mut c = lancia_figlio("processi::tests::figlio_che_chiude_in_ordine", "REGIA_FIGLIO_ORDINATO", d.path(), true);
        assert!(aspetta_file(&d.path().join("pronto")), "il figlio non è partito");
        assert!(segnala_gruppo(c.id() as i32, Segnale::Termina));
        let esito = c.wait().unwrap();
        assert_eq!(esito.code(), Some(0), "chiuso senza passare dal gestore");
        assert!(d.path().join("pulito").exists());
    }

    /// Il figlio di `figli_legati_su_windows`: si lega i discendenti, avvia un nipote che dura,
    /// ne scrive il pid ed esce.
    #[cfg(windows)]
    #[test]
    fn figlio_che_lega_i_discendenti() {
        let Some(d) = figlio("REGIA_FIGLIO_LEGATO") else { return };
        assert!(lega_i_discendenti());
        let sistema = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let nipote = Command::new(sistema.join("System32").join("PING.EXE")).args(["-n", "120", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::fs::write(d.join("nipote"), nipote.id().to_string()).unwrap();
        std::process::exit(0);
    }

    /// Un processo legato con `lega_i_discendenti` si porta via i discendenti quando esce: il
    /// nipote, rimasto orfano, si chiude.
    #[cfg(windows)]
    #[test]
    fn figli_legati_su_windows() {
        let d = tempfile::tempdir().unwrap();
        let mut c = lancia_figlio("processi::tests::figlio_che_lega_i_discendenti", "REGIA_FIGLIO_LEGATO", d.path(), false);
        assert!(aspetta_file(&d.path().join("nipote")), "il figlio non ha avviato il nipote");
        let nipote: i32 = std::fs::read_to_string(d.path().join("nipote")).unwrap().trim().parse().unwrap();
        assert_eq!(c.wait().unwrap().code(), Some(0));
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while info(nipote).is_some() && std::time::Instant::now() < fino {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(info(nipote).is_none(), "il nipote {nipote} è rimasto vivo");
    }

    #[cfg(unix)]
    #[test]
    fn figli_e_gruppo() {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "sleep 30 & sleep 30 & wait"]);
        nuovo_gruppo(&mut c);
        let mut c = c.spawn().unwrap();
        let pid = c.id() as i32;
        // Un figlio appena nato è ancora una copia di `sh` finché non fa `exec sleep`: su Linux
        // `/proc` lo mostra con il nome vecchio per un attimo. Si aspetta che lo siano tutti e due.
        let pronti = || {
            let f = figli(pid);
            f.len() == 2 && f.iter().all(|p| info(*p).is_some_and(|i| i.padre == pid && i.comando == "sleep"))
        };
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !pronti() && std::time::Instant::now() < fino {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let f = figli(pid);
        assert!(pronti(), "{f:?} {:?}", f.iter().map(|p| info(*p)).collect::<Vec<_>>());
        assert_eq!(albero(pid).len(), 3);
        assert!(segnala_gruppo(pid, Segnale::Uccidi));
        c.wait().unwrap();
    }
}
