//! Quello che aspetta l'utente, come lo vede la finestra: permessi e domande di Claude aperti,
//! domande di apertura dei progetti, in un solo elenco «Da fare» dalla più vecchia.

use protocollo::{Evento, InfoRichiesta, TipoRichiesta};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct RichiesteVista {
    /// Per numero di richiesta: la richiesta e da quando è aperta (nell'orologio della finestra).
    aperte: BTreeMap<u64, (InfoRichiesta, Instant)>,
    /// Quando è comparsa nella finestra.
    comparse: BTreeMap<u64, Instant>,
}

pub const RITARDO_CLIC: Duration = Duration::from_millis(500);

/// Una voce di «Da fare».
#[derive(Clone, Debug, PartialEq)]
pub enum DaFare {
    Richiesta(InfoRichiesta),
    /// Una sessione chiede di aprire un progetto: numero della domanda, sessione, progetto.
    Apertura { domanda: u64, id: u64, progetto: String },
    /// Un mockup che aspetta di essere visto.
    Mockup { mockup: u64, id: u64, domanda: String },
    /// Una sessione vuole chiedere a un'altra: discussione da confermare.
    Discussione { discussione: u64, id: u64, progetto: String, argomento: String },
    /// Un deploy da autorizzare: si decide sulla sessione, dove si legge tutto.
    Deploy { id: u64, comando: String },
    /// Una sessione ha chiesto qualcosa nel testo: si risponde scrivendo.
    Decisione { id: u64, testo: String },
}

impl DaFare {
    pub fn sessione(&self) -> u64 {
        match self {
            DaFare::Richiesta(i) => i.id,
            DaFare::Apertura { id, .. } | DaFare::Mockup { id, .. } | DaFare::Discussione { id, .. } | DaFare::Deploy { id, .. } | DaFare::Decisione { id, .. } => *id,
        }
    }
}

impl RichiesteVista {
    pub fn evento(&mut self, e: &Evento, ora: Instant) {
        match e {
            Evento::RichiestaAperta { info } => {
                // L'età mandata dal custode conta: una finestra arrivata dopo vede l'attesa vera.
                let da = ora.checked_sub(Duration::from_secs(info.aperta_da_s.into())).unwrap_or(ora);
                self.aperte.entry(info.richiesta).or_insert((info.clone(), da));
                self.comparse.entry(info.richiesta).or_insert(ora);
            }
            Evento::RichiestaChiusa { richiesta } => self.risposta(*richiesta, ora),
            _ => {}
        }
    }

    pub fn scollegato(&mut self) {
        self.aperte.clear();
        self.comparse.clear();
    }

    /// La sessione è uscita: le sue richieste non valgono più.
    pub fn uscita(&mut self, id: u64) {
        self.aperte.retain(|_, (i, _)| i.id != id);
        self.comparse.retain(|n, _| self.aperte.contains_key(n));
    }

    /// La richiesta più vecchia della sessione, da mostrare nella sua tessera.
    pub fn della(&self, id: u64) -> Option<&InfoRichiesta> {
        self.aperte.values().filter(|(i, _)| i.id == id).min_by_key(|(i, da)| (*da, i.richiesta)).map(|(i, _)| i)
    }

    /// Risposta data: sparisce subito, senza aspettare il custode.
    pub fn risposta(&mut self, richiesta: u64, ora: Instant) {
        self.comparse.remove(&richiesta);
        if let Some((i, _)) = self.aperte.remove(&richiesta) {
            // La prossima della stessa sessione va in vista adesso: il ritardo riparte da qui.
            if let Some(dopo) = self.della(i.id).map(|x| x.richiesta) {
                self.comparse.insert(dopo, ora);
            }
        }
    }

    /// Tutto ciò che aspetta l'utente, dalla più vecchia. Le aperture non hanno un'età: vanno
    /// dopo le richieste, nell'ordine in cui sono arrivate.
    pub fn da_fare(&self, aperture: &[(u64, u64, String)]) -> Vec<DaFare> {
        let mut r: Vec<(&InfoRichiesta, Instant)> = self.aperte.values().map(|(i, da)| (i, *da)).collect();
        r.sort_by_key(|(i, da)| (*da, i.richiesta));
        r.into_iter()
            .map(|(i, _)| DaFare::Richiesta(i.clone()))
            .chain(aperture.iter().map(|(domanda, id, progetto)| DaFare::Apertura { domanda: *domanda, id: *id, progetto: progetto.clone() }))
            .collect()
    }

    /// Un clic sui suoi pulsanti vale? Non se è comparsa da meno di `RITARDO_CLIC`: un clic
    /// partito prima che comparisse non deve rispondere a una richiesta mai vista.
    pub fn cliccabile(&self, richiesta: u64, ora: Instant) -> bool {
        self.comparse.get(&richiesta).is_some_and(|c| ora.saturating_duration_since(*c) >= RITARDO_CLIC)
    }

    /// Quando è comparsa nella finestra.
    pub fn comparsa(&self, richiesta: u64) -> Option<Instant> {
        self.comparse.get(&richiesta).copied()
    }

    pub fn aperta_da(&self, richiesta: u64) -> Option<Instant> {
        self.aperte.get(&richiesta).map(|(_, da)| *da)
    }

    /// Da quanti secondi è aperta.
    pub fn eta(&self, richiesta: u64, ora: Instant) -> Option<u64> {
        self.aperte.get(&richiesta).map(|(_, da)| ora.saturating_duration_since(*da).as_secs())
    }

    pub fn quante(&self) -> usize {
        self.aperte.len()
    }
}

/// Testo accorciato a `n` caratteri, con «…» se tagliato.
pub fn accorciato(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    s.chars().take(n.saturating_sub(1)).chain(std::iter::once('…')).collect()
}

/// Il titolo breve di una richiesta, per la tessera e per «Da fare».
pub fn titolo(t: &TipoRichiesta) -> String {
    match t {
        TipoRichiesta::Permesso { strumento, dettaglio, .. } => format!("{strumento}: {dettaglio}"),
        TipoRichiesta::Domanda { domande } => domande.first().map(|d| d.testo.clone()).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(richiesta: u64, id: u64, aperta_da_s: u32) -> InfoRichiesta {
        InfoRichiesta {
            richiesta,
            id,
            aperta_da_s,
            nel_terminale: true,
            tipo: TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "ls".into(), completo: true },
        }
    }

    #[test]
    fn richieste_della_finestra() {
        let t = Instant::now();
        let mut v = RichiesteVista::default();
        v.evento(&Evento::RichiestaAperta { info: info(1, 7, 0) }, t);
        v.evento(&Evento::RichiestaAperta { info: info(2, 7, 0) }, t + Duration::from_secs(1));
        assert_eq!(v.della(7).map(|i| i.richiesta), Some(1));
        v.evento(&Evento::RichiestaChiusa { richiesta: 1 }, t);
        assert_eq!(v.della(7).map(|i| i.richiesta), Some(2));
        v.uscita(7);
        assert_eq!(v.della(7), None);
        v.evento(&Evento::RichiestaAperta { info: info(3, 8, 0) }, t);
        v.scollegato();
        assert_eq!(v.quante(), 0);
    }

    #[test]
    fn da_fare_in_ordine_di_attesa() {
        let t = Instant::now();
        let mut v = RichiesteVista::default();
        // Arrivata dopo, ma aperta da più tempo (finestra collegata dopo).
        v.evento(&Evento::RichiestaAperta { info: info(1, 1, 0) }, t + Duration::from_secs(10));
        v.evento(&Evento::RichiestaAperta { info: info(2, 2, 30) }, t + Duration::from_secs(12));
        let aperture = [(5, 3, "magazzino".to_string())];
        let d = v.da_fare(&aperture);
        assert_eq!(d.iter().map(DaFare::sessione).collect::<Vec<_>>(), vec![2, 1, 3]);
    }

    #[test]
    fn clic_troppo_presto_ignorato() {
        let t = Instant::now();
        let mut v = RichiesteVista::default();
        // Aperta da tempo nel custode, ma appena comparsa qui: conta quando è comparsa.
        v.evento(&Evento::RichiestaAperta { info: info(1, 1, 30) }, t);
        assert!(!v.cliccabile(1, t + Duration::from_millis(200)));
        assert!(v.cliccabile(1, t + Duration::from_millis(600)));
        assert!(!v.cliccabile(9, t + Duration::from_secs(5)));
        // Due richieste della stessa sessione: la seconda va in vista solo quando la prima è
        // risolta, e da lì riparte il ritardo (niente doppio clic che le risolve entrambe).
        v.evento(&Evento::RichiestaAperta { info: info(2, 1, 0) }, t);
        let dopo = t + Duration::from_secs(3);
        v.risposta(1, dopo);
        assert_eq!(v.della(1).map(|i| i.richiesta), Some(2));
        assert!(!v.cliccabile(2, dopo + Duration::from_millis(100)));
        assert!(v.cliccabile(2, dopo + Duration::from_millis(600)));
        v.evento(&Evento::RichiestaAperta { info: info(3, 1, 0) }, dopo);
        v.evento(&Evento::RichiestaChiusa { richiesta: 2 }, dopo + Duration::from_secs(1));
        assert!(!v.cliccabile(3, dopo + Duration::from_millis(1200)));
    }

    #[test]
    fn dettaglio_accorciato() {
        assert_eq!(accorciato("abc", 5), "abc");
        assert_eq!(accorciato("abcdef", 4), "abc…");
        assert_eq!(accorciato("città", 3), "ci…");
    }
}
