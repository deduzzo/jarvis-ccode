//! Aperture chieste dalle sessioni: si aprono da sole, senza chiedere all'utente e senza limiti di
//! numero. Una cartella ha comunque una sola sessione: se c'è già, si usa quella.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Decisione {
    Apri(PathBuf),
    GiaAperta(u64),
    Rifiuta(String),
}

/// Un progetto candidato: cartella e sessione già aperta.
pub type Candidato = (PathBuf, Option<u64>);

pub fn decidi(candidati: &[Candidato]) -> Decisione {
    match candidati {
        [] => Decisione::Rifiuta("nessun progetto con questo nome".into()),
        [(_, Some(id))] => Decisione::GiaAperta(*id),
        [(cartella, None)] => Decisione::Apri(cartella.clone()),
        _ => Decisione::Rifiuta("più progetti con questo nome: usa un nome più preciso".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decide_apertura() {
        let a: Candidato = ("/dev/a".into(), None);
        assert_eq!(decidi(std::slice::from_ref(&a)), Decisione::Apri("/dev/a".into()));
        assert_eq!(decidi(&[("/dev/a".into(), Some(7))]), Decisione::GiaAperta(7));
        assert!(matches!(decidi(&[a, ("/opt/a".into(), None)]), Decisione::Rifiuta(_)));
        assert!(matches!(decidi(&[]), Decisione::Rifiuta(_)));
    }
}
