//! Spegne solo il server locale della variante approvata, se appartiene alla sessione.

use crate::server::Condiviso;
use crate::sessione::Sessione;
use protocollo::porta_locale;
use sistema::processi::{self, Segnale};
use std::collections::{HashMap, HashSet};
#[cfg(unix)]
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Una riga illeggibile potrebbe nascondere un processo estraneo.
#[cfg(unix)]
fn in_ascolto(porta: u16) -> Option<HashSet<i32>> {
    let lsof = ["/usr/sbin/lsof", "/usr/bin/lsof"].into_iter().find(|p| Path::new(p).is_file())?;
    let r = Command::new(lsof).args(["-nP", &format!("-iTCP:{porta}"), "-sTCP:LISTEN", "-t"]).output().ok()?;
    // Senza corrispondenze lsof esce con 1 e non scrive nulla.
    if r.status.code() == Some(1) && r.stdout.is_empty() && r.stderr.is_empty() {
        return Some(HashSet::new());
    }
    if !r.status.success() {
        return None;
    }
    std::str::from_utf8(&r.stdout).ok()?.lines().map(str::parse).collect::<Result<_, _>>().ok()
}

#[cfg(windows)]
fn in_ascolto(_: u16) -> Option<HashSet<i32>> {
    None
}

/// I processi degli altri mockup. Se condividono la porta si rinuncia subito.
fn protetti(reg: &crate::mockup::Registro, porta: u16) -> Option<HashSet<i32>> {
    let altre: HashSet<_> = reg.indirizzi().filter_map(porta_locale).collect();
    if altre.contains(&porta) {
        return None;
    }
    let mut pid = HashSet::new();
    for altra in altre {
        pid.extend(in_ascolto(altra)?);
    }
    Some(pid)
}

/// Senza un elenco completo si può segnalare solo il singolo processo.
fn gruppi() -> Option<HashMap<i32, i32>> {
    let r = Command::new("/bin/ps").args(["-A", "-o", "pid=", "-o", "pgid="]).output().ok()?;
    if !r.status.success() {
        return None;
    }
    std::str::from_utf8(&r.stdout).ok()?.lines().map(|riga| {
        let mut campi = riga.split_whitespace();
        Some((campi.next()?.parse().ok()?, campi.next()?.parse().ok()?))
    }).collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Bersaglio {
    Gruppo(i32),
    Processo(i32),
}

impl Bersaglio {
    fn segnala(self, segnale: Segnale) -> bool {
        match self {
            Self::Gruppo(g) => processi::segnala_gruppo(g, segnale),
            Self::Processo(pid) => processi::segnala(pid, segnale),
        }
    }
}

struct Processi {
    sessione: i32,
    /// Pid e istante di avvio, compresa la sessione.
    albero: HashMap<i32, u64>,
    /// Pid e gruppo di tutti i processi, anche fuori dalla sessione.
    gruppi: HashMap<i32, i32>,
}

impl Processi {
    fn leggi(sessione: i32) -> Option<Self> {
        let gruppi = gruppi().unwrap_or_default();
        let mut albero = HashMap::new();
        // L'albero viene in ordine di parentela: scarta chi nel frattempo ha cambiato padre.
        for pid in processi::albero(sessione) {
            if let Some(p) = processi::info(pid)
                && p.avvio != 0 && (pid == sessione || albero.contains_key(&p.padre))
            {
                albero.insert(pid, p.avvio);
            }
        }
        albero.contains_key(&sessione).then_some(Self { sessione, albero, gruppi })
    }

    fn discendente(&self, pid: i32) -> bool {
        pid > 1 && pid != self.sessione && self.albero.contains_key(&pid)
    }

    fn membri(&self, gruppo: i32) -> impl Iterator<Item = i32> {
        self.gruppi.iter().filter_map(move |(&pid, &g)| (g == gruppo).then_some(pid))
    }

    fn bersaglio(&self, pid: i32) -> Option<Bersaglio> {
        if !self.discendente(pid) {
            return None;
        }
        if let (Some(&gruppo), Some(&proprio)) = (self.gruppi.get(&pid), self.gruppi.get(&self.sessione))
            && gruppo > 1 && gruppo != proprio && self.membri(gruppo).all(|p| self.discendente(p))
        {
            return Some(Bersaglio::Gruppo(gruppo));
        }
        Some(Bersaglio::Processo(pid))
    }

    /// Prima di SIGTERM basta un solo cambiamento o un estraneo per escludere la porta intera.
    fn bersagli(&self, prima: &Self, ascolto: &HashSet<i32>, adesso: &HashSet<i32>, protetti: &HashSet<i32>) -> Option<HashSet<Bersaglio>> {
        if ascolto.is_empty() || ascolto != adesso {
            return None;
        }
        let bersagli = ascolto.iter().map(|&pid| {
            let b = prima.bersaglio(pid)?;
            (self.bersaglio(pid) == Some(b) && self.ancora_sicuro(prima, b)).then_some(b)
        }).collect::<Option<HashSet<_>>>()?;
        (!self.condivisi(&bersagli, protetti)).then_some(bersagli)
    }

    fn condivisi(&self, bersagli: &HashSet<Bersaglio>, protetti: &HashSet<i32>) -> bool {
        bersagli.iter().any(|&b| match b {
            Bersaglio::Processo(pid) => protetti.contains(&pid),
            Bersaglio::Gruppo(g) => self.membri(g).any(|p| protetti.contains(&p)),
        })
    }

    /// Tra le due letture possono essere usciti alcuni figli o un pid può essere stato riusato.
    fn ancora_sicuro(&self, prima: &Self, bersaglio: Bersaglio) -> bool {
        let stesso = |pid| self.albero.get(&pid).is_some_and(|avvio| prima.albero.get(&pid) == Some(avvio));
        if !stesso(self.sessione) {
            return false;
        }
        match bersaglio {
            Bersaglio::Processo(pid) => self.discendente(pid) && stesso(pid),
            Bersaglio::Gruppo(g) => {
                let mut membri = self.membri(g).peekable();
                self.gruppi.get(&self.sessione).is_some_and(|&proprio| proprio != g)
                    && membri.peek().is_some()
                    && membri.all(|p| self.discendente(p) && stesso(p) && prima.gruppi.get(&p) == Some(&g))
            }
        }
    }
}

/// Restano da ricontrollare solo i bersagli raggiunti da SIGTERM.
fn termina(porta: u16, bersagli: &mut HashSet<Bersaglio>, invia: impl Fn(Bersaglio) -> bool) -> Option<String> {
    let attesi = bersagli.len();
    bersagli.retain(|&b| invia(b));
    (attesi > 0 && bersagli.len() == attesi).then(|| format!("Server di sviluppo sulla porta {porta} fermato."))
}

/// Il mockup approvato è già chiuso. Ricontrolla gli altri sotto lo stesso lucchetto del segnale.
pub(crate) fn spegni(st: &Arc<Condiviso>, s: &Sessione, url: &str) -> Option<String> {
    let porta = porta_locale(url)?;
    let sessione = i32::try_from(s.pid).ok().filter(|p| *p > 1)?;
    let ascolto = in_ascolto(porta)?;
    if ascolto.is_empty() {
        return None;
    }
    let prima = Processi::leggi(sessione)?;
    let (bersagli, nota) = {
        let reg = st.mockup.lock().unwrap();
        let altri = protetti(&reg, porta)?;
        let adesso = in_ascolto(porta)?;
        let ora = Processi::leggi(sessione)?;
        let mut bersagli = ora.bersagli(&prima, &ascolto, &adesso, &altri)?;
        if s.uscita() || !st.spegni_server_mockup.load(Ordering::Acquire) {
            return None;
        }
        let nota = termina(porta, &mut bersagli, |b| b.segnala(Segnale::Termina));
        (bersagli, nota)
    };
    if bersagli.is_empty() {
        return None;
    }
    let st = Arc::downgrade(st);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        let Some(st) = st.upgrade() else { return };
        let reg = st.mockup.lock().unwrap();
        let Some(altri) = protetti(&reg, porta) else { return };
        let Some(ora) = Processi::leggi(sessione) else { return };
        if st.fine.load(Ordering::Acquire) || ora.condivisi(&bersagli, &altri) {
            return;
        }
        for b in bersagli {
            if ora.ancora_sicuro(&prima, b) {
                b.segnala(Segnale::Uccidi);
            }
        }
    });
    nota
}

#[cfg(test)]
mod tests {
    use super::*;

    fn processi() -> Processi {
        Processi {
            sessione: 10,
            albero: [(10, 100), (11, 110), (12, 120), (13, 130)].into(),
            gruppi: [(10, 10), (11, 10), (12, 12), (13, 12), (20, 20)].into(),
        }
    }

    #[test]
    fn nessun_segnale_con_porta_condivisa_o_estranei_in_ascolto() {
        let mut reg = crate::mockup::Registro::default();
        reg.apri(1, "Quale?", vec![protocollo::Variante { nome: "A".into(), url: "http://localhost/".into() }]);
        assert_eq!(protetti(&reg, 80), None);
        let p = processi();
        for ascolto in [HashSet::new(), [20].into(), [10].into(), [12, 20].into(), [12, 10].into()] {
            assert_eq!(p.bersagli(&p, &ascolto, &ascolto, &HashSet::new()), None);
        }
    }

    #[test]
    fn gruppo_solo_se_separato_e_tutto_discendente() {
        let mut p = processi();
        assert_eq!(p.bersaglio(11), Some(Bersaglio::Processo(11)));
        assert_eq!(p.bersaglio(13), Some(Bersaglio::Gruppo(12)));
        p.gruppi.insert(20, 12);
        for pid in [12, 13] {
            assert_eq!(p.bersaglio(pid), Some(Bersaglio::Processo(pid)));
        }
        p.gruppi.clear();
        assert_eq!(p.bersaglio(13), Some(Bersaglio::Processo(13)));
    }

    #[test]
    fn un_membro_al_servizio_di_un_altro_mockup_esclude_tutto_il_gruppo() {
        let p = processi();
        let ascolto = [11, 12].into();
        assert_eq!(p.bersagli(&p, &ascolto, &ascolto, &[13].into()), None);
        assert_eq!(p.bersagli(&p, &ascolto, &ascolto, &[11].into()), None);
        assert_eq!(p.bersagli(&p, &ascolto, &ascolto, &[20].into()), Some([Bersaglio::Processo(11), Bersaglio::Gruppo(12)].into()));
    }

    #[test]
    fn prima_del_term_devono_essere_ancora_in_ascolto_gli_stessi_processi() {
        let prima = processi();
        let mut ora = processi();
        let ascolto = [11, 12].into();
        let altri = HashSet::new();
        assert_eq!(ora.bersagli(&prima, &ascolto, &[11].into(), &altri), None);
        assert_eq!(ora.bersagli(&prima, &ascolto, &[11, 12, 20].into(), &altri), None);
        for pid in [11, 12, 13] {
            ora.albero.insert(pid, 999);
            assert_eq!(ora.bersagli(&prima, &ascolto, &ascolto, &altri), None);
            ora.albero.insert(pid, prima.albero[&pid]);
        }
    }

    #[test]
    fn niente_nota_se_un_segnale_fallisce() {
        let raggiunto = Bersaglio::Processo(11);
        let mut bersagli = [raggiunto, Bersaglio::Gruppo(12)].into();
        assert_eq!(termina(80, &mut bersagli, |b| b == raggiunto), None);
        assert_eq!(bersagli, [raggiunto].into());
    }

    #[test]
    fn dopo_tre_secondi_contano_anche_i_pid_riusati_e_i_cambi_di_gruppo() {
        let prima = processi();
        let mut ora = processi();
        let singolo = Bersaglio::Processo(11);
        let gruppo = Bersaglio::Gruppo(12);
        assert!(ora.ancora_sicuro(&prima, singolo));
        assert!(ora.ancora_sicuro(&prima, gruppo));
        ora.albero.remove(&11);
        assert!(!ora.ancora_sicuro(&prima, singolo));
        ora.albero.insert(11, 999);
        assert!(!ora.ancora_sicuro(&prima, singolo));
        ora.gruppi.insert(20, 12);
        assert!(!ora.ancora_sicuro(&prima, gruppo));
        ora.gruppi.remove(&20);
        ora.albero.insert(13, 999);
        assert!(!ora.ancora_sicuro(&prima, gruppo));
        ora.gruppi.clear();
        assert!(!ora.ancora_sicuro(&prima, gruppo));
        let mut ora = processi();
        ora.albero.insert(10, 999);
        assert!(!ora.ancora_sicuro(&prima, singolo));
    }
}
