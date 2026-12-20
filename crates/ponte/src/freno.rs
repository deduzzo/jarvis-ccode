//! Il freno delle richieste di un telefono: un secchio di gettoni per collegamento. Ogni riga ne
//! consuma uno; il secchio si riempie a ritmo costante fino alla sua capienza. Un telefono
//! abbinato che manda più di così non inonda il custode: le righe in più si rifiutano e il
//! collegamento resta aperto.

use std::time::{Duration, Instant};

/// Richieste di fila concesse a un telefono (un'apertura dell'app, un incolla a pezzi).
pub const CAPIENZA: u32 = 120;

/// Richieste al secondo concesse di continuo: molto più di quante ne faccia una persona.
pub const AL_SECONDO: u32 = 40;

/// Al più un avviso al telefono ogni tanto, anche se continua a esagerare.
pub const PAUSA_AVVISI: Duration = Duration::from_secs(1);

/// Che cosa fare di una richiesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Esito {
    Passa,
    /// Rifiutata; `avvisa`: è la prima dopo un po', si dice al telefono di rallentare.
    Rifiuta { avvisa: bool },
}

pub struct Freno {
    capienza: f64,
    al_secondo: f64,
    gettoni: f64,
    ultimo: Instant,
    avvisato: Option<Instant>,
    /// Le richieste rifiutate dall'ultimo avviso (per il diario).
    pub rifiutate: u64,
}

impl Freno {
    pub fn nuovo(capienza: u32, al_secondo: u32, ora: Instant) -> Self {
        Freno { capienza: capienza as f64, al_secondo: al_secondo as f64, gettoni: capienza as f64, ultimo: ora, avvisato: None, rifiutate: 0 }
    }

    /// Il freno di ogni telefono.
    pub fn telefono(ora: Instant) -> Self {
        Self::nuovo(CAPIENZA, AL_SECONDO, ora)
    }

    /// Una richiesta arrivata adesso.
    pub fn richiesta(&mut self, ora: Instant) -> Esito {
        let passati = ora.saturating_duration_since(self.ultimo).as_secs_f64();
        self.ultimo = self.ultimo.max(ora);
        self.gettoni = (self.gettoni + passati * self.al_secondo).min(self.capienza);
        if self.gettoni >= 1.0 {
            self.gettoni -= 1.0;
            return Esito::Passa;
        }
        self.rifiutate += 1;
        let avvisa = self.avvisato.is_none_or(|a| ora.saturating_duration_since(a) >= PAUSA_AVVISI);
        if avvisa {
            self.avvisato = Some(ora);
        }
        Esito::Rifiuta { avvisa }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raffica_poi_rifiuto() {
        let t = Instant::now();
        let mut f = Freno::nuovo(5, 10, t);
        for _ in 0..5 {
            assert_eq!(f.richiesta(t), Esito::Passa);
        }
        assert_eq!(f.richiesta(t), Esito::Rifiuta { avvisa: true });
        assert_eq!(
            f.richiesta(t),
            Esito::Rifiuta { avvisa: false },
            "un avviso solo"
        );
        assert_eq!(f.rifiutate, 2);
    }

    #[test]
    fn si_riempie_col_tempo_fino_alla_capienza() {
        let t = Instant::now();
        let mut f = Freno::nuovo(5, 10, t);
        for _ in 0..5 {
            f.richiesta(t);
        }
        // 10 al secondo: dopo 100 ms c'è un gettone, non due.
        let dopo = t + Duration::from_millis(100);
        assert_eq!(f.richiesta(dopo), Esito::Passa);
        assert!(matches!(f.richiesta(dopo), Esito::Rifiuta { .. }));
        // Dopo un'ora il secchio è pieno, ma non oltre la capienza.
        let ora = t + Duration::from_secs(3600);
        let passate = (0..20).filter(|_| f.richiesta(ora) == Esito::Passa).count();
        assert_eq!(passate, 5);
    }

    #[test]
    fn avviso_di_nuovo_dopo_una_pausa() {
        let t = Instant::now();
        let mut f = Freno::nuovo(1, 1, t);
        f.richiesta(t);
        assert_eq!(f.richiesta(t), Esito::Rifiuta { avvisa: true });
        let poco = t + Duration::from_millis(500);
        // Mezzo gettone: ancora rifiutata, senza un secondo avviso.
        assert_eq!(f.richiesta(poco), Esito::Rifiuta { avvisa: false });
        let dopo = t + PAUSA_AVVISI + Duration::from_millis(1);
        assert_eq!(f.richiesta(dopo), Esito::Passa, "il gettone è tornato");
        assert_eq!(f.richiesta(dopo), Esito::Rifiuta { avvisa: true });
    }

    #[test]
    fn ritmo_sostenuto_passa() {
        let t = Instant::now();
        let mut f = Freno::telefono(t);
        // Un minuto a 30 richieste al secondo: tutte passano.
        for i in 0..(60 * 30) {
            let ora = t + Duration::from_millis(i * 1000 / 30);
            assert_eq!(f.richiesta(ora), Esito::Passa, "richiesta {i}");
        }
    }

    #[test]
    fn orologio_che_torna_indietro_non_regala_gettoni() {
        let t = Instant::now() + Duration::from_secs(10);
        let mut f = Freno::nuovo(1, 1, t);
        f.richiesta(t);
        assert!(matches!(
            f.richiesta(t - Duration::from_secs(5)),
            Esito::Rifiuta { .. }
        ));
        assert!(matches!(f.richiesta(t), Esito::Rifiuta { .. }));
    }
}
