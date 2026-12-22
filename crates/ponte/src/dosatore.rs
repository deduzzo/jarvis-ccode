//! Dosa gli schermi verso il telefono: al più un `Righe` per sessione ogni `intervallo`, con le
//! differenze intermedie unite.

use protocollo::Evento;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Default)]
struct PerSessione {
    /// Quando è uscito l'ultimo schermo.
    ultimo: Option<Instant>,
    /// Lo schermo che aspetta il suo turno (sempre un `Evento::Righe`).
    attesa: Option<Evento>,
}

pub struct Dosatore {
    intervallo: Duration,
    sessioni: HashMap<u64, PerSessione>,
}

impl Dosatore {
    pub fn nuovo(intervallo: Duration) -> Self {
        Dosatore { intervallo, sessioni: HashMap::new() }
    }

    /// Un evento del custode: ciò che va al telefono adesso.
    pub fn metti(&mut self, e: Evento, ora: Instant) -> Vec<Evento> {
        match e {
            Evento::Righe { id, .. } => {
                let s = self.sessioni.entry(id).or_default();
                s.attesa = Some(match s.attesa.take() {
                    None => e,
                    Some(prima) => unisci(prima, e),
                });
                if s.ultimo.is_none_or(|u| ora >= u + self.intervallo) {
                    s.ultimo = Some(ora);
                    s.attesa.take().into_iter().collect()
                } else {
                    Vec::new()
                }
            }
            Evento::Uscita { id } => {
                self.sessioni.remove(&id);
                vec![e]
            }
            e => vec![e],
        }
    }

    /// Gli schermi in attesa il cui turno è arrivato.
    pub fn scadute(&mut self, ora: Instant) -> Vec<Evento> {
        let mut fuori = Vec::new();
        for s in self.sessioni.values_mut() {
            if s.attesa.is_some() && s.ultimo.is_none_or(|u| ora >= u + self.intervallo) {
                s.ultimo = Some(ora);
                fuori.extend(s.attesa.take());
            }
        }
        fuori
    }

    /// Quando scade il primo schermo in attesa.
    pub fn prossima(&self) -> Option<Instant> {
        self.sessioni
            .values()
            .filter(|s| s.attesa.is_some())
            .map(|s| s.ultimo.map_or_else(Instant::now, |u| u + self.intervallo))
            .min()
    }
}

/// Unisce due `Righe` della stessa sessione: le linee del più recente vincono, il resto (cursore,
/// dimensioni, modi) è del più recente. Un `completo` nuovo sostituisce tutto.
fn unisci(prima: Evento, dopo: Evento) -> Evento {
    let (Evento::Righe { completo: prima_completo, linee: prima_linee, .. }, Evento::Righe { id, cols, righe, cursore, completo, linee, app_cursore, scorrimento }) = (prima, dopo) else {
        unreachable!("il dosatore unisce solo schermi");
    };
    if completo {
        return Evento::Righe { id, cols, righe, cursore, completo, linee, app_cursore, scorrimento };
    }
    let mut tutte: std::collections::BTreeMap<u16, protocollo::Linea> = prima_linee.into_iter().collect();
    // Un cambio di dimensioni arriva sempre con uno schermo completo; le righe fuori misura si
    // scartano comunque.
    tutte.retain(|n, _| *n < righe);
    tutte.extend(linee);
    Evento::Righe { id, cols, righe, cursore, completo: prima_completo, linee: tutte.into_iter().collect(), app_cursore, scorrimento }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{Linea, Sintesi};

    const I: Duration = Duration::from_millis(100);

    fn righe(id: u64, completo: bool, linee: &[(u16, &str)], cursore: (u16, u16)) -> Evento {
        Evento::Righe {
            id,
            cols: 80,
            righe: 24,
            cursore: Some(cursore),
            completo,
            linee: linee.iter().map(|(n, t)| (*n, Linea { t: t.to_string(), s: vec![], l: vec![] })).collect(),
            app_cursore: false,
            scorrimento: 0,
        }
    }

    #[test]
    fn non_schermi_passano_subito() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        let e = Evento::Stato { id: 1, sintesi: Sintesi::AspettaTe };
        assert_eq!(d.metti(e.clone(), t), vec![e]);
        assert_eq!(d.prossima(), None);
    }

    #[test]
    fn primo_schermo_subito_poi_attesa() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        let a = righe(1, true, &[(0, "a")], (0, 0));
        assert_eq!(d.metti(a.clone(), t), vec![a]);
        let b = righe(1, false, &[(1, "b")], (1, 1));
        assert!(d.metti(b.clone(), t + Duration::from_millis(30)).is_empty());
        assert_eq!(d.prossima(), Some(t + I));
        assert!(d.scadute(t + Duration::from_millis(99)).is_empty());
        assert_eq!(d.scadute(t + I), vec![b]);
        assert_eq!(d.prossima(), None);
    }

    #[test]
    fn differenze_unite() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        d.metti(righe(1, true, &[], (0, 0)), t);
        d.metti(righe(1, false, &[(1, "uno"), (2, "due")], (1, 1)), t);
        d.metti(righe(1, false, &[(2, "DUE"), (3, "tre")], (5, 6)), t);
        let mut fuori = d.scadute(t + I);
        assert_eq!(fuori.len(), 1);
        let Evento::Righe { completo, cursore, mut linee, .. } = fuori.remove(0) else { panic!() };
        assert!(!completo);
        assert_eq!(cursore, Some((5, 6)));
        linee.sort_by_key(|l| l.0);
        let testi: Vec<_> = linee.iter().map(|(n, l)| (*n, l.t.as_str())).collect();
        assert_eq!(testi, vec![(1, "uno"), (2, "DUE"), (3, "tre")]);
    }

    #[test]
    fn completo_sostituisce() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        d.metti(righe(1, true, &[], (0, 0)), t);
        d.metti(righe(1, false, &[(1, "vecchia")], (1, 1)), t);
        let c = righe(1, true, &[(0, "tutto")], (2, 2));
        d.metti(c.clone(), t);
        assert_eq!(d.scadute(t + I), vec![c]);
    }

    #[test]
    fn sessioni_indipendenti() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        d.metti(righe(1, true, &[], (0, 0)), t);
        let b = righe(2, true, &[], (0, 0));
        assert_eq!(d.metti(b.clone(), t + Duration::from_millis(10)), vec![b]);
        d.metti(righe(1, false, &[(1, "x")], (0, 0)), t + Duration::from_millis(20));
        d.metti(righe(2, false, &[(1, "y")], (0, 0)), t + Duration::from_millis(20));
        assert_eq!(d.scadute(t + I).len(), 1, "solo la sessione 1 è scaduta");
        assert_eq!(d.scadute(t + I + Duration::from_millis(10)).len(), 1);
    }

    #[test]
    fn uscita_svuota() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        d.metti(righe(1, true, &[], (0, 0)), t);
        d.metti(righe(1, false, &[(1, "x")], (0, 0)), t);
        let u = Evento::Uscita { id: 1 };
        assert_eq!(d.metti(u.clone(), t), vec![u]);
        assert!(d.scadute(t + I).is_empty());
        assert_eq!(d.prossima(), None);
    }

    #[test]
    fn scaduto_esce_anche_da_metti() {
        let mut d = Dosatore::nuovo(I);
        let t = Instant::now();
        d.metti(righe(1, true, &[], (0, 0)), t);
        let b = righe(1, false, &[(1, "b")], (1, 1));
        assert_eq!(d.metti(b.clone(), t + I), vec![b]);
    }
}
