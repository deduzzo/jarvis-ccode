//! Quali sessioni stanno accanto a quella scelta, in che ordine e quando si può cambiare.
//!
//! Le attive stanno vicine e grandi, le ferme lontane e piccole. Ogni cambio di zona ridimensiona
//! dei terminali, perciò si aspetta che lo stato duri e non si tocca niente sotto il mouse.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use protocollo::Sintesi;

/// Chi comincia a lavorare si avvicina quasi subito.
pub const PRESTO: Duration = Duration::from_millis(1500);
/// Chi finisce resta al suo posto per un po': spesso riparte con un altro prompt.
pub const TARDI: Duration = Duration::from_secs(20);
/// Il mouse dimenticato sopra una tessera non blocca il mosaico per sempre.
pub const MOUSE_FERMO: Duration = Duration::from_secs(60);

pub fn attiva(s: Sintesi, in_discussione: bool) -> bool {
    s != Sintesi::AspettaPrompt || in_discussione
}

#[derive(Default)]
pub struct Vicinanza {
    /// Tutte le sessioni del mosaico, compresa la scelta. Chi non cambia zona non cambia posto.
    ordine: Vec<u64>,
    vicine: BTreeSet<u64>,
    /// Da quando lo stato non corrisponde alla zona.
    da: HashMap<u64, Instant>,
}

impl Vicinanza {
    /// Aggiorna le zone secondo `stati` (id, attiva). Con `bloccata` cambiano solo per arrivi e
    /// uscite. Restituisce fra quanto conviene ricontrollare.
    pub fn aggiorna(&mut self, stati: &[(u64, bool)], bloccata: bool, ora: Instant) -> Option<Duration> {
        let c_e = |id: &u64| stati.iter().any(|(i, _)| i == id);
        self.ordine.retain(c_e);
        self.vicine.retain(c_e);
        self.da.retain(|id, _| c_e(id));
        for &(id, attiva) in stati {
            if !self.ordine.contains(&id) {
                self.ordine.push(id);
                if attiva {
                    self.vicine.insert(id);
                }
            }
            if self.vicine.contains(&id) == attiva {
                self.da.remove(&id);
            } else {
                self.da.entry(id).or_insert(ora);
            }
        }
        let attesa = |id: &u64| if self.vicine.contains(id) { TARDI } else { PRESTO };
        let passato = |da: &Instant| ora.saturating_duration_since(*da);
        if bloccata {
            return None;
        }
        if self.da.iter().any(|(id, da)| passato(da) >= attesa(id)) {
            // Un movimento solo invece di due: chi è già a metà dell'attesa cambia insieme.
            let mut pronte: Vec<u64> = self.da.iter().filter(|(id, da)| passato(da) >= attesa(id) / 2).map(|(id, _)| *id).collect();
            pronte.sort_by_key(|id| self.posto(*id));
            self.cambia(&pronte);
        }
        self.da.iter().map(|(id, da)| (if self.vicine.contains(id) { TARDI } else { PRESTO }).saturating_sub(passato(da))).min()
    }

    fn posto(&self, id: u64) -> usize {
        self.ordine.iter().position(|i| *i == id).unwrap_or(usize::MAX)
    }

    /// Chi si avvicina e chi si allontana si scambiano il posto finché si può; gli altri vanno al
    /// confine fra le due zone, così nessun'altra tessera cambia ordine.
    fn cambia(&mut self, pronte: &[u64]) {
        let (mut via, mut su): (Vec<u64>, Vec<u64>) = pronte.iter().partition(|id| self.vicine.contains(id));
        while !via.is_empty() && !su.is_empty() {
            let (a, b) = (self.posto(via.remove(0)), self.posto(su.remove(0)));
            self.ordine.swap(a, b);
        }
        for &id in pronte {
            self.da.remove(&id);
            if !self.vicine.remove(&id) {
                self.vicine.insert(id);
            }
        }
        for id in su {
            self.ordine.retain(|i| *i != id);
            let dopo = self.ordine.iter().rposition(|i| self.vicine.contains(i)).map_or(0, |p| p + 1);
            self.ordine.insert(dopo, id);
        }
        for id in via {
            self.ordine.retain(|i| *i != id);
            let prima = self.ordine.iter().position(|i| !self.vicine.contains(i)).unwrap_or(self.ordine.len());
            self.ordine.insert(prima, id);
        }
    }

    /// L'utente ha scelto `nuova`: la precedente prende il suo posto e, per ora, la sua zona.
    pub fn scelta(&mut self, prima: u64, nuova: u64) {
        let (a, b) = (self.posto(prima), self.posto(nuova));
        if a.max(b) == usize::MAX {
            return;
        }
        self.ordine.swap(a, b);
        if self.vicine.contains(&nuova) && self.vicine.insert(prima) {
            self.da.remove(&prima);
        }
    }

    pub fn ordine(&self) -> &[u64] {
        &self.ordine
    }

    pub fn vicina(&self, id: u64) -> bool {
        self.vicine.contains(&id)
    }

    /// Come se fosse passato altro tempo dall'ultimo cambio di stato.
    #[cfg(test)]
    pub fn invecchia(&mut self, di: Duration) {
        self.da.values_mut().for_each(|t| *t -= di);
    }

    /// Qualcuno aspetta di cambiare zona.
    pub fn in_attesa(&self) -> bool {
        !self.da.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn stati(attive: &[u64]) -> Vec<(u64, bool)> {
        (1..=6).map(|id| (id, attive.contains(&id))).collect()
    }

    fn zone(v: &Vicinanza) -> (Vec<u64>, Vec<u64>) {
        v.ordine().iter().partition(|id| v.vicina(**id))
    }

    #[test]
    fn attive_vicine_e_ferme_lontane() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        assert_eq!(v.aggiorna(&stati(&[2, 5]), false, t), None);
        assert_eq!(zone(&v), (vec![2, 5], vec![1, 3, 4, 6]));
        assert!(attiva(Sintesi::InProduzione, false) && attiva(Sintesi::AspettaTe, false) && attiva(Sintesi::AspettaPrompt, true));
        assert!(!attiva(Sintesi::AspettaPrompt, false));
    }

    #[test]
    fn si_cambia_zona_solo_se_lo_stato_dura() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[2, 5]), false, t);
        assert_eq!(v.aggiorna(&stati(&[2, 4, 5]), false, t), Some(PRESTO));
        assert_eq!(zone(&v).0, [2, 5], "troppo presto");
        v.aggiorna(&stati(&[2, 4, 5]), false, t + PRESTO);
        assert_eq!(zone(&v), (vec![2, 5, 4], vec![1, 3, 6]), "gli altri tengono il loro ordine");
        // Finisce e riparte: nessun movimento.
        let t = t + 10 * SEC;
        assert_eq!(v.aggiorna(&stati(&[4, 5]), false, t), Some(TARDI));
        v.aggiorna(&stati(&[2, 4, 5]), false, t + TARDI - SEC);
        assert_eq!(v.aggiorna(&stati(&[4, 5]), false, t + TARDI), Some(TARDI), "l'attesa riparte");
        assert_eq!(zone(&v).0, [2, 5, 4]);
        v.aggiorna(&stati(&[4, 5]), false, t + 2 * TARDI);
        assert_eq!(zone(&v), (vec![5, 4], vec![2, 1, 3, 6]), "si ferma al confine");
    }

    #[test]
    fn chi_parte_prende_il_posto_di_chi_ha_finito() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.aggiorna(&stati(&[1, 3]), false, t);
        // Quando la 5 parte, la 2 ha finito da abbastanza: si scambiano, le altre non si muovono.
        v.aggiorna(&stati(&[1, 3, 5]), false, t + 11 * SEC);
        v.aggiorna(&stati(&[1, 3, 5]), false, t + 11 * SEC + PRESTO);
        assert_eq!(v.ordine(), [1, 5, 3, 4, 2, 6]);
        assert_eq!(zone(&v), (vec![1, 5, 3], vec![4, 2, 6]));
        assert!(!v.in_attesa());
    }

    #[test]
    fn sotto_il_mouse_non_cambia_niente_salvo_arrivi_e_uscite() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2]), false, t);
        v.aggiorna(&stati(&[2, 6]), true, t);
        assert_eq!(v.aggiorna(&stati(&[2, 6]), true, t + 60 * SEC), None);
        assert_eq!(zone(&v), (vec![1, 2], vec![3, 4, 5, 6]));
        let mut s = stati(&[2, 6]);
        s.retain(|(id, _)| *id != 3);
        s.push((7, true));
        v.aggiorna(&s, true, t + 60 * SEC);
        assert_eq!(zone(&v), (vec![1, 2, 7], vec![4, 5, 6]));
        // Tolto il mouse si recupera tutto insieme.
        v.aggiorna(&s, false, t + 61 * SEC);
        assert_eq!(zone(&v), (vec![6, 2, 7], vec![4, 5, 1]));
    }

    #[test]
    fn scegliendo_un_altra_le_due_si_scambiano_il_posto() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.scelta(5, 2);
        assert_eq!(v.ordine(), [1, 5, 3, 4, 2, 6]);
        assert!(v.vicina(5), "tiene il posto grande finché non si vede che è ferma");
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.aggiorna(&stati(&[1, 2, 3]), false, t + TARDI);
        assert!(!v.vicina(5));
        v.scelta(99, 1);
        assert_eq!(v.ordine().len(), 6);
    }
}
