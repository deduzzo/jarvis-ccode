//! Risorse del Mac e delle sessioni: memoria libera, quanto pesano le sessioni di Jarvis CCode e i loro
//! server MCP, e le sessioni `claude` aperte fuori da Jarvis CCode.

use std::collections::{HashMap, HashSet};

/// Un processo: pid, padre, nome breve.
#[derive(Clone, Debug, PartialEq)]
pub struct Processo {
    pub pid: i32,
    pub padre: i32,
    pub nome: String,
}

const SHELL: [&str; 4] = ["zsh", "bash", "sh", "fish"];

/// I server MCP di una sessione: i figli diretti di `claude` che non sono shell (le shell sono i
/// comandi che Claude esegue, e durano poco).
pub fn mcp_di(claude: i32, processi: &[Processo]) -> Vec<i32> {
    processi.iter().filter(|p| p.padre == claude && !SHELL.contains(&p.nome.as_str())).map(|p| p.pid).collect()
}

/// Le sessioni `claude` fuori da Jarvis CCode: processi `claude` che non discendono dal custode né da
/// un altro `claude` (i sottoprocessi di una sessione non sono un'altra sessione).
pub fn fuori_da_regia(custode: i32, processi: &[Processo]) -> Vec<i32> {
    let padri: HashMap<i32, &Processo> = processi.iter().map(|p| (p.pid, p)).collect();
    let sotto = |p: &Processo| {
        let mut visti = HashSet::new();
        let mut x = p.padre;
        while x > 1 && visti.insert(x) {
            let Some(q) = padri.get(&x) else { break };
            if x == custode || q.nome == "claude" {
                return true;
            }
            x = q.padre;
        }
        false
    };
    processi.iter().filter(|p| p.nome == "claude" && p.pid != custode && !sotto(p)).map(|p| p.pid).collect()
}

/// Tutti i processi dell'utente visibili: pid, padre e nome.
pub fn processi() -> Vec<Processo> {
    let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if n <= 0 {
        return Vec::new();
    }
    let mut pids = vec![0i32; n as usize + 64];
    let byte = (pids.len() * std::mem::size_of::<i32>()) as i32;
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), byte) };
    pids.truncate(n.max(0) as usize);
    pids.into_iter()
        .filter(|p| *p > 0)
        .filter_map(|pid| {
            // SAFETY: struttura zero-inizializzata del tipo che PROC_PIDTBSDINFO riempie.
            let mut b: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
            let dim = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
            let r = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut b as *mut libc::proc_bsdinfo).cast(), dim) };
            if r != dim {
                return None;
            }
            let nome: Vec<u8> = b.pbi_comm.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
            Some(Processo { pid, padre: b.pbi_ppid as i32, nome: String::from_utf8_lossy(&nome).into_owned() })
        })
        .collect()
}

/// Memoria del Mac in GB e percentuale libera (la stessa di `memory_pressure`).
pub fn memoria_mac() -> (u32, u8) {
    fn leggi<T: Default>(nome: &str) -> T {
        let mut v = T::default();
        let mut dim = std::mem::size_of::<T>();
        let c = std::ffi::CString::new(nome).unwrap();
        unsafe { libc::sysctlbyname(c.as_ptr(), (&mut v as *mut T).cast(), &mut dim, std::ptr::null_mut(), 0) };
        v
    }
    let byte: u64 = leggi("hw.memsize");
    let libera: u32 = leggi("kern.memorystatus_level");
    ((byte >> 30) as u32, libera.min(100) as u8)
}

/// Le risorse da mandare alla finestra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Risorse {
    pub memoria_gb: u32,
    pub libera_pct: u8,
    pub sessioni_mb: u32,
    pub mcp_mb: u32,
    /// Sessioni fuori da Jarvis CCode: pid e memoria.
    pub fuori: Vec<(u32, u32)>,
    pub liberati_mb: u32,
}

/// Vale la pena di dirlo? Cambi di almeno il 2 % o di almeno un punto di memoria libera, o
/// sessioni fuori comparse o sparite.
pub fn da_mandare(prima: Option<&Risorse>, ora: &Risorse) -> bool {
    let Some(p) = prima else { return true };
    let lontano = |a: u32, b: u32| (a as f32 - b as f32).abs() >= a.max(1) as f32 * 0.02;
    p.libera_pct != ora.libera_pct
        || p.memoria_gb != ora.memoria_gb
        || p.liberati_mb != ora.liberati_mb
        || lontano(p.sessioni_mb, ora.sessioni_mb)
        || lontano(p.mcp_mb, ora.mcp_mb)
        || p.fuori.len() != ora.fuori.len()
        || p.fuori.iter().zip(&ora.fuori).any(|(a, b)| a.0 != b.0 || lontano(a.1, b.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: i32, padre: i32, nome: &str) -> Processo {
        Processo { pid, padre, nome: nome.into() }
    }

    #[test]
    fn mcp_sono_i_figli_di_claude() {
        let v = [p(10, 1, "claude"), p(11, 10, "npm"), p(12, 11, "node"), p(13, 10, "zsh"), p(14, 10, "ResolvePython"), p(15, 13, "cargo")];
        assert_eq!(mcp_di(10, &v), vec![11, 14]);
    }

    #[test]
    fn fuori_da_regia_esclude_i_discendenti_del_custode() {
        let v = [
            p(100, 1, "regia-custode"),
            p(101, 100, "claude"),
            p(102, 101, "node"),
            p(200, 50, "claude"),
            p(201, 200, "claude"),
            p(50, 1, "zsh"),
        ];
        assert_eq!(fuori_da_regia(100, &v), vec![200]);
    }

    #[test]
    fn processi_e_memoria_veri() {
        let v = processi();
        let io = std::process::id() as i32;
        assert!(v.iter().any(|p| p.pid == io && p.padre > 0 && !p.nome.is_empty()));
        let (gb, libera) = memoria_mac();
        assert!(gb >= 1 && libera <= 100);
    }

    #[test]
    fn da_mandare_solo_se_cambia() {
        let r = Risorse { memoria_gb: 32, libera_pct: 60, sessioni_mb: 1000, mcp_mb: 300, fuori: vec![(5, 400)], liberati_mb: 0 };
        assert!(da_mandare(None, &r));
        assert!(!da_mandare(Some(&r), &Risorse { sessioni_mb: 1015, ..r.clone() }));
        assert!(da_mandare(Some(&r), &Risorse { sessioni_mb: 1030, ..r.clone() }));
        assert!(da_mandare(Some(&r), &Risorse { libera_pct: 59, ..r.clone() }));
        assert!(da_mandare(Some(&r), &Risorse { fuori: vec![], ..r.clone() }));
        assert!(da_mandare(Some(&r), &Risorse { liberati_mb: 360, ..r.clone() }));
    }
}
