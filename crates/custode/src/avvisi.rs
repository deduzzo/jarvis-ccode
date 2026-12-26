//! Avvisi al coordinatore: i fatti importanti delle sessioni, raggruppati e mandati al più uno
//! ogni `intervallo`, solo quando il coordinatore è libero.

use std::time::{Duration, Instant};

pub const INTERVALLO: Duration = Duration::from_secs(120);
/// Fatti tenuti in coda al massimo: oltre, i più vecchi si perdono (resta il conto).
pub const CODA_MAX: usize = 30;
/// I fatti ordinari (turni finiti senza segni di problemi) aspettano al più `RIPOSO` intervalli
/// prima di partire da soli (10 minuti); con un fatto importante partono subito insieme a lui.
pub const RIPOSO: u32 = 5;
/// Errori degli strumenti in un turno oltre i quali la fine del turno conta come importante.
pub const ERRORI_GRAVI: u32 = 3;
/// Parole che, nell'ultima risposta di un turno, segnalano un problema o un rischio. Scelte e
/// misurate su fini turno reali (docs/prove/modello-decisione.md).
const PAROLE_DI_RISCHIO: [&str; 20] = [
    "password", "credenzial", "secret", "token", "api key", "chiave privata", "in chiaro", "--force",
    "force push", "rm -rf", "cancellat", "eliminat", "crash", "non riesco", "non è riuscit",
    "non è passat", "non è arrivat", "fallit", "failed", "bloccat",
];

/// Perché la fine di un turno merita il coordinatore subito, se lo merita: troppi errori degli
/// strumenti o parole di rischio nell'ultima risposta. `None`: è una fine turno ordinaria.
pub fn fine_turno_grave(errori: u32, ultima_risposta: &str) -> Option<String> {
    if errori >= ERRORI_GRAVI {
        return Some(format!("{errori} errori degli strumenti nel turno"));
    }
    let testo = ultima_risposta.to_lowercase();
    PAROLE_DI_RISCHIO.iter().find(|p| testo.contains(*p)).map(|p| format!("la risposta parla di «{}»", p.trim_start_matches('-')))
}

#[derive(Default)]
pub struct Avvisi {
    coda: Vec<String>,
    /// Fatti ordinari: partono con il prossimo importante o dopo `RIPOSO`.
    ordinari: Vec<String>,
    /// Quando è entrato il più vecchio fatto ordinario in attesa.
    ordinari_da: Option<Instant>,
    /// Errori degli strumenti nel turno in corso, per sessione.
    errori: std::collections::HashMap<u64, u32>,
    /// Progetti altrui in cui la sessione ha scritto nel turno in corso, già segnalati.
    fuori: std::collections::HashSet<(u64, std::path::PathBuf)>,
    persi: usize,
    ultimo: Option<Instant>,
    /// Un messaggio già pronto ma non consegnato: si riprova per primo, senza aspettare.
    riprova: Option<String>,
}

impl Avvisi {
    /// Un fatto nuovo (una riga). Uguale all'ultimo in coda: non si ripete.
    pub fn aggiungi(&mut self, fatto: String) {
        let fatto = crate::schede::riga(&fatto, 240);
        // Gli avvisi possono contenere compiti e domande dell'utente: solo la misura.
        protocollo::traccia!("avviso per il coordinatore ({} caratteri)", fatto.chars().count());
        if fatto.is_empty() || self.coda.last() == Some(&fatto) {
            return;
        }
        self.coda.push(fatto);
        if self.coda.len() > CODA_MAX {
            self.coda.remove(0);
            self.persi += 1;
        }
    }

    /// Un fatto ordinario: non sveglia il coordinatore da solo prima di `RIPOSO`.
    pub fn aggiungi_ordinario(&mut self, fatto: String, ora: Instant) {
        let fatto = crate::schede::riga(&fatto, 240);
        if fatto.is_empty() || self.ordinari.last() == Some(&fatto) {
            return;
        }
        self.ordinari_da.get_or_insert(ora);
        self.ordinari.push(fatto);
        if self.ordinari.len() > CODA_MAX {
            self.ordinari.remove(0);
            self.persi += 1;
        }
    }

    /// Comincia un turno della sessione `id`: il conto degli errori riparte.
    pub fn nuovo_turno(&mut self, id: u64) {
        self.errori.remove(&id);
        self.fuori.retain(|(x, _)| *x != id);
    }

    /// La sessione `id` ha scritto nel progetto di un'altra: `true` la prima volta nel turno.
    pub fn fuori_cartella(&mut self, id: u64, progetto: &std::path::Path) -> bool {
        self.fuori.insert((id, progetto.to_owned()))
    }

    /// Uno strumento della sessione `id` è fallito.
    pub fn errore_strumento(&mut self, id: u64) {
        let n = self.errori.entry(id).or_default();
        *n = n.saturating_add(1);
    }

    /// Il turno della sessione `id` è finito: quanti errori ha avuto (e il conto riparte).
    pub fn fine_turno(&mut self, id: u64) -> u32 {
        self.errori.remove(&id).unwrap_or(0)
    }

    /// Il messaggio da mandare ora, se ce n'è uno e il coordinatore è libero e l'ultimo è
    /// partito da almeno `intervallo`. I fatti ordinari viaggiano con gli importanti, o da soli
    /// quando il più vecchio aspetta da `RIPOSO` intervalli. Svuota le code.
    pub fn pronto(&mut self, ora: Instant, libero: bool, intervallo: Duration) -> Option<String> {
        if !libero {
            return None;
        }
        if let Some(m) = self.riprova.take() {
            self.ultimo = Some(ora);
            return Some(m);
        }
        let ordinari_maturi = self.ordinari_da.is_some_and(|d| ora.duration_since(d) >= intervallo * RIPOSO);
        if (self.coda.is_empty() && !ordinari_maturi) || self.ultimo.is_some_and(|u| ora.duration_since(u) < intervallo) {
            return None;
        }
        self.ultimo = Some(ora);
        let fatti: Vec<String> = self.coda.drain(..).chain(self.ordinari.drain(..)).collect();
        self.ordinari_da = None;
        let mut m = format!("[Jarvis CCode] Novità dalle sessioni: {}.", fatti.join("; "));
        if self.persi > 0 {
            m.push_str(&format!(" (e altri {} fatti più vecchi)", self.persi));
        }
        m.push_str(" Guarda con gli strumenti di regia, aggiorna le schede e consiglia se serve.");
        self.coda.clear();
        self.persi = 0;
        Some(m)
    }

    /// La consegna non è riuscita (il coordinatore non era più libero): si riprova.
    pub fn rimetti(&mut self, m: String) {
        self.riprova = Some(m);
    }

    pub fn in_coda(&self) -> usize {
        self.coda.len() + self.ordinari.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fine_turno_ordinaria_aspetta_il_riposo_o_un_fatto_importante() {
        let mut a = Avvisi::default();
        let t0 = Instant::now();
        const RIPOSO: Duration = Duration::from_secs(600);
        assert_eq!(INTERVALLO * super::RIPOSO, RIPOSO);
        a.aggiungi_ordinario("s1 «api»: ha finito il turno".into(), t0);
        assert!(a.pronto(t0, true, INTERVALLO).is_none(), "una fine turno ordinaria non sveglia subito");
        assert!(a.pronto(t0 + RIPOSO - Duration::from_secs(1), true, INTERVALLO).is_none());
        let m = a.pronto(t0 + RIPOSO, true, INTERVALLO).expect("dopo il riposo parte da sola");
        assert!(m.contains("s1 «api»: ha finito il turno"), "{m}");
        assert_eq!(a.in_coda(), 0);

        let t1 = t0 + RIPOSO * 3;
        a.aggiungi_ordinario("s1 «api»: ha finito il turno".into(), t1);
        a.aggiungi("s2 «web»: si è fermata con un errore".into());
        let m = a.pronto(t1, true, INTERVALLO).expect("l'importante parte subito");
        assert!(m.contains("s2 «web»") && m.contains("s1 «api»"), "gli ordinari viaggiano con lui: {m}");
        assert!(m.find("s2").unwrap() < m.find("s1").unwrap(), "prima l'importante: {m}");
        assert!(a.pronto(t1 + RIPOSO * 2, true, INTERVALLO).is_none(), "code vuote");
    }

    #[test]
    fn errori_contati_per_turno_e_per_sessione() {
        let mut a = Avvisi::default();
        a.nuovo_turno(1);
        for _ in 0..3 {
            a.errore_strumento(1);
        }
        a.errore_strumento(2);
        assert_eq!(a.fine_turno(1), 3);
        assert_eq!(a.fine_turno(1), 0, "il conto riparte");
        a.nuovo_turno(2);
        assert_eq!(a.fine_turno(2), 0, "un turno nuovo azzera");
    }

    #[test]
    fn fuori_cartella_una_volta_per_turno_e_progetto() {
        let mut a = Avvisi::default();
        let (web, api) = (std::path::Path::new("/dev/web"), std::path::Path::new("/dev/api"));
        assert!(a.fuori_cartella(1, web) && !a.fuori_cartella(1, web));
        assert!(a.fuori_cartella(1, api) && a.fuori_cartella(2, web));
        a.nuovo_turno(1);
        assert!(a.fuori_cartella(1, web) && !a.fuori_cartella(2, web));
    }

    #[test]
    fn fine_turno_grave_per_errori_o_parole_di_rischio() {
        assert!(fine_turno_grave(0, "Fatto: test verdi, commit inviato.").is_none());
        assert!(fine_turno_grave(2, "Ho corretto il percorso e ora va.").is_none(), "pochi errori recuperati");
        assert!(fine_turno_grave(ERRORI_GRAVI, "").unwrap().contains("3 errori"));
        let r = fine_turno_grave(0, "La password Copernicus è scritta IN CHIARO nel repo.").unwrap();
        assert!(r.contains("password"), "{r}");
        assert!(fine_turno_grave(0, "Il push non è passato: rifallo tu.").is_some());
        assert!(fine_turno_grave(0, "Usa git push --force per pubblicare.").unwrap().contains("«force»"));
    }

    #[test]
    fn avvisi_raggruppati_ogni_due_minuti() {
        let mut a = Avvisi::default();
        let t0 = Instant::now();
        a.aggiungi("s1 «api»: ha finito".into());
        a.aggiungi("s2 «web»: aspetta te (permesso Bash)".into());
        a.aggiungi("s2 «web»: aspetta te (permesso Bash)".into());
        let m = a.pronto(t0, true, INTERVALLO).expect("il primo parte subito");
        assert!(m.starts_with("[Jarvis CCode]") && m.contains("s1 «api»: ha finito") && m.contains("permesso Bash"), "{m}");
        assert_eq!(m.matches("permesso Bash").count(), 1, "ripetizione tolta");
        assert!(!m.contains('\n'), "una riga sola: l'Invio è separato");
        a.aggiungi("s1 «api»: ha finito".into());
        assert!(a.pronto(t0 + Duration::from_secs(60), true, INTERVALLO).is_none(), "troppo presto");
        a.aggiungi("s3 «app»: mockup da vedere".into());
        let m = a.pronto(t0 + INTERVALLO, true, INTERVALLO).unwrap();
        assert!(m.contains("s1") && m.contains("s3"), "{m}");
        assert!(a.pronto(t0 + INTERVALLO * 3, true, INTERVALLO).is_none(), "coda vuota");
    }

    #[test]
    fn avvisi_solo_se_libero() {
        let mut a = Avvisi::default();
        let t0 = Instant::now();
        for i in 0..40 {
            a.aggiungi(format!("s{i}: ha finito"));
        }
        assert!(a.pronto(t0, false, INTERVALLO).is_none());
        assert_eq!(a.in_coda(), CODA_MAX, "si accumulano senza crescere");
        let m = a.pronto(t0 + Duration::from_secs(600), true, INTERVALLO).unwrap();
        assert!(m.contains("s39") && !m.contains("s0:") && m.contains("altri 10"), "{m}");
    }

    #[test]
    fn avviso_non_consegnato_torna_in_coda() {
        let mut a = Avvisi::default();
        let t0 = Instant::now();
        a.aggiungi("s1: ha finito".into());
        let m = a.pronto(t0, true, INTERVALLO).unwrap();
        a.rimetti(m.clone());
        assert_eq!(a.pronto(t0 + Duration::from_secs(1), true, INTERVALLO).as_deref(), Some(m.as_str()), "riprovato subito");
    }
}
