//! Ricerca di processi e sottoagenti rimasti appesi in una sessione.
//!
//! Un processo è orfano se era nell'albero della sessione, ora ha come padre `launchd` (1) ed è
//! così da almeno `ATTESA_PROCESSO`. Un sottoagente è appeso se risulta aperto da più di
//! `ATTESA_AGENTE` mentre la sessione aspetta un prompt.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const ATTESA_PROCESSO: Duration = Duration::from_secs(120);
pub const ATTESA_AGENTE: Duration = Duration::from_secs(15 * 60);

/// Quello che il sistema dice di un processo: padre, nome, istante di avvio (per riconoscere un
/// pid riusato da un altro processo).
#[derive(Clone, Debug, PartialEq)]
pub struct Processo {
    pub padre: i32,
    pub nome: String,
    pub avvio: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appesi {
    pub processi: Vec<(i32, String)>,
    pub agenti: Vec<String>,
}

impl Appesi {
    pub fn vuoto(&self) -> bool {
        self.processi.is_empty() && self.agenti.is_empty()
    }
}

pub struct Cercatore {
    attesa_processo: Duration,
    attesa_agente: Duration,
    /// Processi visti nell'albero: istante di avvio.
    visti: HashMap<i32, u64>,
    /// Orfani: da quando.
    fuori: HashMap<i32, Instant>,
    /// Sottoagenti aperti: da quando.
    agenti: HashMap<String, Instant>,
}

impl Default for Cercatore {
    fn default() -> Self {
        Cercatore::con(ATTESA_PROCESSO, ATTESA_AGENTE)
    }
}

impl Cercatore {
    pub fn con(attesa_processo: Duration, attesa_agente: Duration) -> Self {
        Cercatore {
            attesa_processo,
            attesa_agente,
            visti: HashMap::new(),
            fuori: HashMap::new(),
            agenti: HashMap::new(),
        }
    }

    /// Un passo: `albero` sono i processi della sessione ora, `info` dice del sistema,
    /// `agenti` i sottoagenti aperti secondo gli hook.
    pub fn passo(
        &mut self,
        ora: Instant,
        albero: &[i32],
        info: impl Fn(i32) -> Option<Processo>,
        agenti: &[String],
        aspetta_prompt: bool,
    ) -> Appesi {
        let mut appesi = Appesi::default();
        let nell_albero: std::collections::HashSet<i32> = albero.iter().copied().collect();
        for (i, &pid) in albero.iter().enumerate() {
            // Solo se il padre è nell'albero: un pid riusato fra l'elenco dei figli e questa
            // lettura è di un altro processo.
            if let Some(p) = info(pid)
                && (i == 0 || nell_albero.contains(&p.padre))
            {
                self.visti.insert(pid, p.avvio);
            }
            self.fuori.remove(&pid);
        }
        let usciti: Vec<i32> = self.visti.keys().copied().filter(|p| !nell_albero.contains(p)).collect();
        for pid in usciti {
            match info(pid) {
                // Lo stesso processo di prima, ora figlio di launchd: orfano da quando lo si vede.
                Some(p) if p.avvio == self.visti[&pid] && p.padre == 1 => {
                    let da = *self.fuori.entry(pid).or_insert(ora);
                    if ora.duration_since(da) >= self.attesa_processo {
                        appesi.processi.push((pid, p.nome));
                    }
                }
                // Adottato da un altro processo: non è di launchd, si continua a guardarlo.
                Some(p) if p.avvio == self.visti[&pid] => {
                    self.fuori.remove(&pid);
                }
                // Morto, o pid riusato da un altro processo: dimenticato.
                _ => {
                    self.visti.remove(&pid);
                    self.fuori.remove(&pid);
                }
            }
        }
        self.agenti.retain(|id, _| agenti.contains(id));
        for id in agenti {
            let da = self.agenti.entry(id.clone()).or_insert(ora);
            // Conta solo l'attesa continua al prompt: il lavoro normale non fa un appeso.
            if !aspetta_prompt {
                *da = ora;
            }
            let da = *da;
            if aspetta_prompt && ora.duration_since(da) >= self.attesa_agente {
                appesi.agenti.push(id.clone());
            }
        }
        appesi.processi.sort();
        appesi
    }
}

/// Padre, nome e istante di avvio di un processo, dal kernel.
pub fn info_di(pid: i32) -> Option<Processo> {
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
    if n as usize != std::mem::size_of::<libc::proc_bsdinfo>() {
        return None;
    }
    let nome = |b: &[std::ffi::c_char]| {
        let b: Vec<u8> = b.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
        String::from_utf8_lossy(&b).into_owned()
    };
    let mut n = nome(&info.pbi_name);
    if n.is_empty() {
        n = nome(&info.pbi_comm);
    }
    Some(Processo {
        padre: info.pbi_ppid as i32,
        nome: n,
        avvio: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(padre: i32, avvio: u64) -> Option<Processo> {
        Some(Processo { padre, nome: "node".into(), avvio })
    }

    #[test]
    fn orfano_dopo_due_minuti() {
        let t0 = Instant::now();
        let mut c = Cercatore::default();
        // Visto nell'albero della sessione (10 → 20).
        c.passo(t0, &[10, 20], |pid| if pid == 20 { p(10, 7) } else { p(1, 1) }, &[], false);
        // Ora 20 è fuori dall'albero, con padre 1.
        let fuori = |pid: i32| if pid == 20 { p(1, 7) } else { p(1, 1) };
        assert!(c.passo(t0 + Duration::from_secs(1), &[10], fuori, &[], false).vuoto());
        assert!(c.passo(t0 + Duration::from_secs(61), &[10], fuori, &[], false).vuoto());
        let a = c.passo(t0 + Duration::from_secs(122), &[10], fuori, &[], false);
        assert_eq!(a.processi, vec![(20, "node".to_string())]);
        // Morto: non più appeso.
        let morto = |pid: i32| if pid == 20 { None } else { p(1, 1) };
        assert!(c.passo(t0 + Duration::from_secs(130), &[10], morto, &[], false).vuoto());
    }

    #[test]
    fn mai_visto_non_e_orfano() {
        let t0 = Instant::now();
        let mut c = Cercatore::default();
        c.passo(t0, &[10], |_| p(1, 1), &[], false);
        assert!(c.passo(t0 + Duration::from_secs(300), &[10], |_| p(1, 1), &[], false).vuoto());
    }

    #[test]
    fn pid_riusato_non_e_orfano() {
        let t0 = Instant::now();
        let mut c = Cercatore::default();
        c.passo(t0, &[10, 20], |pid| if pid == 20 { p(10, 7) } else { p(1, 1) }, &[], false);
        // Il 20 di prima è morto e il pid ora è di un altro processo, avviato più tardi.
        let altro = |pid: i32| if pid == 20 { p(1, 99) } else { p(1, 1) };
        c.passo(t0 + Duration::from_secs(1), &[10], altro, &[], false);
        assert!(c.passo(t0 + Duration::from_secs(300), &[10], altro, &[], false).vuoto());
    }

    #[test]
    fn info_di_se_stesso() {
        let p = info_di(std::process::id() as i32).unwrap();
        assert!(p.avvio > 0 && !p.nome.is_empty(), "{p:?}");
        assert_eq!(info_di(-5), None);
    }

    /// Un pid nell'elenco dei figli ma con un padre fuori dall'albero è già un altro processo.
    #[test]
    fn padre_estraneo_non_entra() {
        let t0 = Instant::now();
        let mut c = Cercatore::default();
        c.passo(t0, &[10, 20], |pid| if pid == 20 { p(1, 7) } else { p(1, 1) }, &[], false);
        c.passo(t0 + Duration::from_secs(1), &[10], |_| p(1, 7), &[], false);
        assert!(c.passo(t0 + Duration::from_secs(300), &[10], |_| p(1, 7), &[], false).vuoto());
    }

    #[test]
    fn agente_appeso() {
        let t0 = Instant::now();
        let mut c = Cercatore::default();
        let a = vec!["agent-1".to_string()];
        c.passo(t0, &[10], |_| p(1, 1), &a, false);
        // Mentre la sessione lavora non è mai appeso, e il conto parte da quando aspetta.
        assert!(c.passo(t0 + Duration::from_secs(20 * 60), &[10], |_| p(1, 1), &a, false).vuoto());
        assert!(c.passo(t0 + Duration::from_secs(20 * 60), &[10], |_| p(1, 1), &a, true).vuoto());
        let r = c.passo(t0 + Duration::from_secs(36 * 60), &[10], |_| p(1, 1), &a, true);
        assert_eq!(r.agenti, a);
        // Prima dei 15 minuti no.
        let mut c = Cercatore::default();
        c.passo(t0, &[10], |_| p(1, 1), &a, true);
        assert!(c.passo(t0 + Duration::from_secs(10 * 60), &[10], |_| p(1, 1), &a, true).vuoto());
        // Finito: dimenticato.
        assert!(c.passo(t0 + Duration::from_secs(30 * 60), &[10], |_| p(1, 1), &[], true).vuoto());
    }
}
