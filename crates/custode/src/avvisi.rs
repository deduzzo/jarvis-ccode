//! Avvisi al coordinatore: i fatti importanti delle sessioni, raggruppati e mandati al più uno
//! ogni `intervallo`, solo quando il coordinatore è libero.

use std::time::{Duration, Instant};

pub const INTERVALLO: Duration = Duration::from_secs(120);
/// Fatti tenuti in coda al massimo: oltre, i più vecchi si perdono (resta il conto).
pub const CODA_MAX: usize = 30;

#[derive(Default)]
pub struct Avvisi {
    coda: Vec<String>,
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

    /// Il messaggio da mandare ora, se ce n'è uno e il coordinatore è libero e l'ultimo è
    /// partito da almeno `intervallo`. Svuota la coda.
    pub fn pronto(&mut self, ora: Instant, libero: bool, intervallo: Duration) -> Option<String> {
        if !libero {
            return None;
        }
        if let Some(m) = self.riprova.take() {
            self.ultimo = Some(ora);
            return Some(m);
        }
        if self.coda.is_empty() || self.ultimo.is_some_and(|u| ora.duration_since(u) < intervallo) {
            return None;
        }
        self.ultimo = Some(ora);
        let mut m = format!("[Jarvis CCode] Novità dalle sessioni: {}.", self.coda.join("; "));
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
        self.coda.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
