//! Lo schermo di una sessione come lo manda il custode, più la selezione locale.

use std::ops::Range;

use protocollo::{Evento, Linea};

use crate::link::{self, Link};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Griglia {
    pub cols: u16,
    pub righe: u16,
    pub linee: Vec<Linea>,
    /// I link visibili, ricalcolati quando cambiano le righe.
    pub link: Vec<Link>,
    /// (riga, carattere)
    pub cursore: Option<(u16, u16)>,
    pub app_cursore: bool,
    pub scorrimento: u32,
    /// Ha ricevuto almeno uno schermo completo.
    pub pronta: bool,
}

/// Punto della griglia: riga e carattere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Punto {
    pub riga: u16,
    pub car: u16,
}

impl Griglia {
    /// Applica un evento `Righe`. Uno parziale prima del primo completo si scarta.
    pub fn applica(&mut self, ev: &Evento) {
        let Evento::Righe { cols, righe, cursore, completo, linee, app_cursore, scorrimento, .. } = ev else { return };
        if !*completo && !self.pronta {
            return;
        }
        if *completo || *cols != self.cols || *righe != self.righe {
            self.cols = *cols;
            self.righe = *righe;
            self.linee = vec![Linea::default(); *righe as usize];
            self.pronta = *completo;
        }
        for (i, l) in linee {
            if let Some(dove) = self.linee.get_mut(*i as usize) {
                *dove = l.clone();
            }
        }
        if *completo || !linee.is_empty() {
            self.link = link::trova(&self.linee, self.cols);
            let occupa = |a: &Link, b: &Link| a.tratti.iter().any(|(r, t)| b.tratti.iter().any(|(q, u)| r == q && t.start < u.end && u.start < t.end));
            let comandi = crate::comandi::trova(&self.linee, self.cols);
            // Un link dentro un comando ne farebbe parte: vale il comando intero.
            self.link.retain(|l| !comandi.iter().any(|c| occupa(c, l)));
            self.link.extend(comandi);
        }
        self.cursore = *cursore;
        self.app_cursore = *app_cursore;
        self.scorrimento = *scorrimento;
    }

    /// I caratteri della riga `r` che fanno parte di un link, e se è un comando.
    pub fn link_in_riga(&self, r: u16) -> Vec<(Range<usize>, bool)> {
        let tratti = self.link.iter().flat_map(|l| l.tratti.iter().map(|t| (t, l.comando)));
        tratti.filter(|(t, _)| t.0 == r).map(|(t, c)| (t.1.start as usize..t.1.end as usize, c)).collect()
    }

    /// Estremi inclusivi della parola sotto il puntatore, nella stessa riga.
    pub fn parola(&self, p: Punto) -> Option<(Punto, Punto)> {
        let riga = self.linee.get(p.riga as usize)?;
        let caratteri: Vec<char> = riga.t.chars().collect();
        let nella_parola = |i: u16| caratteri.get(i as usize).is_some_and(|c| c.is_alphanumeric() || *c == '_');
        if !nella_parola(p.car) {
            return None;
        }
        let (mut da, mut a) = (p, p);
        while da.car > 0 && nella_parola(da.car - 1) {
            da.car -= 1;
        }
        while a.car < u16::MAX && nella_parola(a.car + 1) {
            a.car += 1;
        }
        Some((da, a))
    }

    /// Testo tra due punti (inclusi), con a capo tra le righe e senza spazi in coda.
    pub fn testo(&self, a: Punto, b: Punto) -> String {
        let (da, a) = if a <= b { (a, b) } else { (b, a) };
        let mut out = Vec::new();
        for r in da.riga..=a.riga {
            let Some(l) = self.linee.get(r as usize) else { break };
            let car: Vec<char> = l.t.chars().collect();
            let inizio = if r == da.riga { da.car as usize } else { 0 };
            let fine = if r == a.riga { (a.car as usize + 1).min(car.len()) } else { car.len() };
            let pezzo: String = car.get(inizio.min(fine)..fine).map(|c| c.iter().collect()).unwrap_or_default();
            out.push(pezzo.trim_end().to_string());
        }
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn righe(completo: bool, cols: u16, n: u16, linee: &[(u16, &str)]) -> Evento {
        Evento::Righe {
            id: 1,
            cols,
            righe: n,
            cursore: Some((0, 0)),
            completo,
            linee: linee.iter().map(|(i, t)| (*i, Linea { t: t.to_string(), s: vec![], l: vec![] })).collect(),
            app_cursore: false,
            scorrimento: 0,
        }
    }

    #[test]
    fn griglia_applica_righe_parziali() {
        let mut g = Griglia::default();
        g.applica(&righe(false, 10, 3, &[(0, "persa")]));
        assert!(!g.pronta, "un parziale prima del completo si scarta");
        g.applica(&righe(true, 10, 3, &[(0, "uno"), (1, "due"), (2, "tre")]));
        assert_eq!(g.linee.iter().map(|l| l.t.as_str()).collect::<Vec<_>>(), ["uno", "due", "tre"]);
        g.applica(&righe(false, 10, 3, &[(1, "DUE")]));
        assert_eq!(g.linee.iter().map(|l| l.t.as_str()).collect::<Vec<_>>(), ["uno", "DUE", "tre"]);
        g.applica(&righe(true, 12, 2, &[(0, "a"), (1, "b")]));
        assert_eq!((g.cols, g.righe, g.linee.len()), (12, 2, 2));
        // Dimensioni nuove in un parziale: la griglia si ricostruisce e aspetta un completo.
        g.applica(&righe(false, 20, 4, &[(0, "x")]));
        assert_eq!((g.cols, g.righe, g.pronta), (20, 4, false));
    }

    #[test]
    fn parola_include_lettere_accentate_cifre_e_trattini_bassi() {
        let mut g = Griglia::default();
        g.applica(&righe(true, 20, 2, &[(1, "è.caffè_2!fine")]));
        let p = |car| Punto { riga: 1, car };
        for car in 2..=8 {
            assert_eq!(g.parola(p(car)), Some((p(2), p(8))));
        }
        assert_eq!(g.parola(p(0)), Some((p(0), p(0))));
        let (da, a) = g.parola(p(13)).unwrap();
        assert_eq!(g.testo(da, a), "fine");
    }

    #[test]
    fn parola_assente_su_separatori_e_fuori_dal_testo() {
        let mut g = Griglia::default();
        g.applica(&righe(true, 20, 2, &[(0, "uno, due")]));
        for (riga, car) in [(0, 3), (0, 4), (0, 8), (1, 0), (2, 0)] {
            assert_eq!(g.parola(Punto { riga, car }), None);
        }
    }

    #[test]
    fn testo_selezionato() {
        let mut g = Griglia::default();
        g.applica(&righe(true, 10, 3, &[(0, "ciao mondo"), (1, "àèì   "), (2, "fine")]));
        assert_eq!(g.testo(Punto { riga: 0, car: 5 }, Punto { riga: 1, car: 1 }), "mondo\nàè");
        assert_eq!(g.testo(Punto { riga: 1, car: 1 }, Punto { riga: 0, car: 5 }), "mondo\nàè");
        assert_eq!(g.testo(Punto { riga: 2, car: 0 }, Punto { riga: 2, car: 99 }), "fine");
    }
}
