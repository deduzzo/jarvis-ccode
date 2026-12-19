//! Aperture chieste dalle sessioni: se serve davvero il coordinatore apre da solo, se ha dubbi
//! chiede all'utente.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const TETTO: usize = 12;
pub const PER_ORA: usize = 3;
/// Aperture automatiche all'ora in tutto, qualunque sessione le chieda.
pub const GLOBALE: usize = 6;
const ORA: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug, PartialEq)]
pub enum Decisione {
    Apri(PathBuf),
    GiaAperta(u64),
    /// Dubbio: si chiede all'utente.
    Chiedi(PathBuf),
    Rifiuta(String),
}

/// Un progetto candidato: cartella e sessione già aperta.
pub type Candidato = (PathBuf, Option<u64>);

#[derive(Default)]
pub struct Aperture {
    /// Aperture automatiche fatte per conto di ogni sessione.
    fatte: HashMap<u64, Vec<Instant>>,
    /// Tutte le aperture automatiche dell'ultima ora.
    globali: Vec<Instant>,
    /// Sessioni nate da un'apertura automatica: non ne aprono altre da sole.
    automatiche: std::collections::HashSet<u64>,
}

impl Aperture {
    pub fn decidi(&mut self, ora: Instant, chi: u64, candidati: &[Candidato], motivo: &str, aperte: usize) -> Decisione {
        let (cartella, sessione) = match candidati {
            [] => return Decisione::Rifiuta("nessun progetto con questo nome".into()),
            [uno] => uno.clone(),
            // Più progetti con lo stesso nome: sceglie l'utente (il primo come proposta).
            [primo, ..] => return Decisione::Chiedi(primo.0.clone()),
        };
        if let Some(id) = sessione {
            return Decisione::GiaAperta(id);
        }
        let fatte = self.fatte.entry(chi).or_default();
        fatte.retain(|t| ora.duration_since(*t) < ORA);
        self.globali.retain(|t| ora.duration_since(*t) < ORA);
        if motivo_pulito(motivo).is_empty()
            || aperte >= TETTO
            || fatte.len() >= PER_ORA
            || self.globali.len() >= GLOBALE
            || self.automatiche.contains(&chi)
        {
            return Decisione::Chiedi(cartella);
        }
        Decisione::Apri(cartella)
    }

    /// L'apertura decisa per `chi` è riuscita e ha dato la sessione `nuova`: conta nella quota.
    pub fn conferma(&mut self, ora: Instant, chi: u64, nuova: u64) {
        self.fatte.entry(chi).or_default().push(ora);
        self.globali.push(ora);
        self.automatiche.insert(nuova);
    }

    pub fn dimentica(&mut self, vivi: &std::collections::HashSet<u64>) {
        self.fatte.retain(|id, _| vivi.contains(id));
        self.automatiche.retain(|id| vivi.contains(id));
    }
}

/// Il motivo come lo vede l'utente: senza caratteri di controllo, al più 200 caratteri.
pub fn motivo_pulito(m: &str) -> String {
    m.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uno() -> Vec<Candidato> {
        vec![(PathBuf::from("/dev/a"), None)]
    }

    #[test]
    fn decide_apertura() {
        let t = Instant::now();
        let mut a = Aperture::default();
        assert_eq!(a.decidi(t, 1, &uno(), "serve l'API", 2), Decisione::Apri("/dev/a".into()));
        assert_eq!(a.decidi(t, 1, &[("/dev/a".into(), Some(7))], "x", 2), Decisione::GiaAperta(7));
        let due = vec![(PathBuf::from("/dev/a"), None), (PathBuf::from("/opt/a"), None)];
        assert!(matches!(a.decidi(t, 1, &due, "x", 2), Decisione::Chiedi(_)));
        assert_eq!(a.decidi(t, 1, &uno(), "  ", 2), Decisione::Chiedi("/dev/a".into()));
        assert_eq!(a.decidi(t, 1, &uno(), "x", TETTO), Decisione::Chiedi("/dev/a".into()));
        assert!(matches!(a.decidi(t, 1, &[], "x", 2), Decisione::Rifiuta(_)));
    }

    #[test]
    fn al_piu_tre_aperture_all_ora() {
        let t = Instant::now();
        let mut a = Aperture::default();
        for i in 0..3 {
            assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Apri(_)));
            a.conferma(t, 1, 100 + i);
        }
        for _ in 0..7 {
            assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Chiedi(_)));
        }
        // Un'altra sessione ha il suo conto; dopo un'ora il conto riparte.
        assert!(matches!(a.decidi(t, 2, &uno(), "x", 2), Decisione::Apri(_)));
        a.conferma(t, 2, 200);
        assert!(matches!(a.decidi(t + ORA + Duration::from_secs(1), 1, &uno(), "x", 2), Decisione::Apri(_)));
    }

    #[test]
    fn quota_solo_dopo_apertura_riuscita() {
        let t = Instant::now();
        let mut a = Aperture::default();
        // Tre decisioni di aprire non confermate (aperture fallite): la quota resta intera.
        for _ in 0..5 {
            assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Apri(_)));
        }
    }

    #[test]
    fn aperte_dal_coordinatore_non_aprono_da_sole() {
        let t = Instant::now();
        let mut a = Aperture::default();
        assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Apri(_)));
        a.conferma(t, 1, 10);
        // La sessione 10 è nata da un'apertura automatica: le sue richieste vanno all'utente.
        assert!(matches!(a.decidi(t, 10, &uno(), "x", 2), Decisione::Chiedi(_)));
    }

    #[test]
    fn tetto_complessivo_all_ora() {
        let t = Instant::now();
        let mut a = Aperture::default();
        for chi in 1..=GLOBALE as u64 {
            assert!(matches!(a.decidi(t, chi, &uno(), "x", 2), Decisione::Apri(_)), "{chi}");
            a.conferma(t, chi, 100 + chi);
        }
        assert!(matches!(a.decidi(t, 50, &uno(), "x", 2), Decisione::Chiedi(_)));
    }

    #[test]
    fn motivo_senza_controlli() {
        assert_eq!(motivo_pulito("serve\x1b[2J l'API\n"), "serve[2J l'API");
        assert_eq!(motivo_pulito(&"x".repeat(500)).len(), 200);
    }
}
