//! Spegne solo il server locale della variante approvata, se appartiene alla sessione.

use crate::server::Condiviso;
use crate::sessione::Sessione;
use sistema::processi::{self, Segnale};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Solo HTTP e HTTPS: per i file non serve accedere al disco.
fn porta_locale(url: &str) -> Option<u16> {
    let (schema, resto) = url.split_once("://")?;
    let predefinita = match schema {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    protocollo::indirizzo_locale(url, Path::new("")).ok()?;
    let autorita = resto.split(['/', '?', '#']).next()?;
    match autorita.strip_prefix("[::1]").unwrap_or(autorita).split_once(':') {
        Some((_, porta)) => porta.parse().ok().filter(|p| *p != 0),
        None => Some(predefinita),
    }
}

/// Una riga illeggibile potrebbe nascondere un processo estraneo.
#[cfg(unix)]
fn in_ascolto(porta: u16) -> Vec<i32> {
    let Some(lsof) = ["/usr/sbin/lsof", "/usr/bin/lsof"].into_iter().find(|p| Path::new(p).is_file()) else {
        return Vec::new();
    };
    let Ok(r) = Command::new(lsof).args(["-nP", &format!("-iTCP:{porta}"), "-sTCP:LISTEN", "-t"]).output() else {
        return Vec::new();
    };
    if !r.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&r.stdout).lines().map(str::parse).collect::<Result<_, _>>().unwrap_or_default()
}

#[cfg(windows)]
fn in_ascolto(_: u16) -> Vec<i32> {
    Vec::new()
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

    /// Un solo estraneo in ascolto esclude la porta intera.
    fn bersaglio(&self, pid: i32, ascolto: &[i32], porta: u16, altre_porte: &[u16]) -> Option<Bersaglio> {
        if altre_porte.contains(&porta) || !ascolto.contains(&pid) || !ascolto.iter().all(|&p| self.discendente(p)) {
            return None;
        }
        if let (Some(&gruppo), Some(&proprio)) = (self.gruppi.get(&pid), self.gruppi.get(&self.sessione))
            && gruppo > 1 && gruppo != proprio && self.membri(gruppo).all(|p| self.discendente(p))
        {
            return Some(Bersaglio::Gruppo(gruppo));
        }
        Some(Bersaglio::Processo(pid))
    }

    /// Dopo SIGTERM possono essere usciti alcuni figli, o un pid può essere stato riusato.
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
    let ascolto = in_ascolto(porta);
    if ascolto.is_empty() {
        return None;
    }
    let prima = Processi::leggi(sessione)?;
    let (bersagli, nota) = {
        let reg = st.mockup.lock().unwrap();
        if s.uscita() || !st.spegni_server_mockup.load(Ordering::Acquire) {
            return None;
        }
        let altre: Vec<_> = reg.indirizzi().filter_map(porta_locale).collect();
        let mut bersagli = ascolto.iter().map(|&pid| prima.bersaglio(pid, &ascolto, porta, &altre)).collect::<Option<HashSet<_>>>()?;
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
        let Some(ora) = Processi::leggi(sessione) else { return };
        let reg = st.mockup.lock().unwrap();
        if st.fine.load(Ordering::Acquire) || reg.indirizzi().any(|url| porta_locale(url) == Some(porta)) {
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

    #[test]
    fn porte_http_locali() {
        for (url, porta) in [
            ("http://localhost:5173/", 5173),
            ("https://127.0.0.1:8080/a?b=1", 8080),
            ("http://[::1]:3000#titolo", 3000),
            ("http://[::1]/", 80),
            ("http://localhost?q=:42", 80),
            ("https://127.0.0.1", 443),
        ] {
            assert_eq!(porta_locale(url), Some(porta), "{url}");
        }
        for url in [
            "https://example.com:5173/",
            "http://localhost.example.com/",
            "http://localhost:1@evil",
            "http://[::1]@evil",
            "file:///tmp/mockup.html",
            "ftp://localhost:21",
            "http://localhost:65536/",
            "http://localhost:0/",
        ] {
            assert_eq!(porta_locale(url), None, "{url}");
        }
    }

    fn processi() -> Processi {
        Processi {
            sessione: 10,
            albero: [(10, 100), (11, 110), (12, 120), (13, 130)].into(),
            gruppi: [(10, 10), (11, 10), (12, 12), (13, 12), (20, 20)].into(),
        }
    }

    #[test]
    fn nessun_segnale_con_porta_condivisa_o_estranei_in_ascolto() {
        let p = processi();
        assert_eq!(p.bersaglio(12, &[12], 80, &[443, 80]), None);
        assert_eq!(p.bersaglio(12, &[], 80, &[]), None);
        assert_eq!(p.bersaglio(12, &[13], 80, &[]), None);
        assert_eq!(p.bersaglio(20, &[20], 80, &[]), None);
        assert_eq!(p.bersaglio(10, &[10], 80, &[]), None);
        assert_eq!(p.bersaglio(12, &[12, 20], 80, &[]), None);
        assert_eq!(p.bersaglio(12, &[12, 10], 80, &[]), None);
    }

    #[test]
    fn gruppo_solo_se_separato_e_tutto_discendente() {
        let mut p = processi();
        assert_eq!(p.bersaglio(11, &[11], 80, &[]), Some(Bersaglio::Processo(11)));
        assert_eq!(p.bersaglio(13, &[13], 80, &[443]), Some(Bersaglio::Gruppo(12)));
        p.gruppi.insert(20, 12);
        for pid in [12, 13] {
            assert_eq!(p.bersaglio(pid, &[12, 13], 80, &[]), Some(Bersaglio::Processo(pid)));
        }
        p.gruppi.clear();
        assert_eq!(p.bersaglio(13, &[13], 80, &[]), Some(Bersaglio::Processo(13)));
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
