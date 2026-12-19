//! Aperture chieste dalle sessioni: se serve davvero il coordinatore apre da solo, se ha dubbi
//! chiede all'utente.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const TETTO: usize = 12;
pub const PER_ORA: usize = 3;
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
        if motivo_pulito(motivo).is_empty() || aperte >= TETTO || fatte.len() >= PER_ORA {
            return Decisione::Chiedi(cartella);
        }
        fatte.push(ora);
        Decisione::Apri(cartella)
    }

    pub fn dimentica(&mut self, vivi: &std::collections::HashSet<u64>) {
        self.fatte.retain(|id, _| vivi.contains(id));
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
        for _ in 0..3 {
            assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Apri(_)));
        }
        for _ in 0..7 {
            assert!(matches!(a.decidi(t, 1, &uno(), "x", 2), Decisione::Chiedi(_)));
        }
        // Un'altra sessione ha il suo conto; dopo un'ora il conto riparte.
        assert!(matches!(a.decidi(t, 2, &uno(), "x", 2), Decisione::Apri(_)));
        assert!(matches!(a.decidi(t + ORA + Duration::from_secs(1), 1, &uno(), "x", 2), Decisione::Apri(_)));
    }

    #[test]
    fn motivo_senza_controlli() {
        assert_eq!(motivo_pulito("serve\x1b[2J l'API\n"), "serve[2J l'API");
        assert_eq!(motivo_pulito(&"x".repeat(500)).len(), 200);
    }
}
