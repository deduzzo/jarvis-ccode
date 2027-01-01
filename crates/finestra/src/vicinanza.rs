//! Quali sessioni stanno accanto a quella scelta, in che ordine e quando si può cambiare.
//!
//! Il posto dipende da quanto di recente una sessione è stata attiva: le recenti stanno sempre dalla
//! parte della scelta, quella appena lasciata per prima. La misura dipende dal lavoro in corso. Ogni
//! cambio ridimensiona dei terminali, perciò si aspetta che lo stato duri e non si tocca niente sotto
//! il mouse.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use protocollo::Sintesi;

/// Chi comincia a lavorare si avvicina quasi subito.
pub const PRESTO: Duration = Duration::from_millis(1500);
/// Chi finisce resta grande per un po': spesso riparte con un altro prompt.
pub const TARDI: Duration = Duration::from_secs(20);
/// Per quanto resta vicina una sessione che ha smesso di lavorare o che l'utente ha lasciato.
pub const RECENTE: Duration = Duration::from_secs(15 * 60);
/// Il mouse dimenticato sopra una tessera non blocca il mosaico per sempre.
pub const MOUSE_FERMO: Duration = Duration::from_secs(60);

pub fn attiva(s: Sintesi, in_discussione: bool) -> bool {
    s != Sintesi::AspettaPrompt || in_discussione
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zona {
    /// Vicina e più grande: lavora, aspetta l'utente o discute.
    AlLavoro,
    /// Vicina: ferma da poco, o appena lasciata dall'utente.
    Recente,
    Lontana,
}

#[derive(Clone, Copy)]
struct Passaggio {
    lasciata: u64,
    scelta: u64,
    /// Quante le stanno davanti, senza contare la scelta.
    posto: usize,
}

#[derive(Default)]
pub struct Vicinanza {
    /// Tutte le sessioni del mosaico, compresa la scelta, dalla più vicina alla più lontana.
    fila: Vec<(u64, Zona)>,
    /// L'ordine di chi non ha una precedenza: chi non cambia stato non cambia posto.
    ordine: Vec<u64>,
    al_lavoro: BTreeSet<u64>,
    /// Da quando lo stato non corrisponde alla misura.
    da: HashMap<u64, Instant>,
    /// Quando ha lavorato, o è stata quella scelta, per l'ultima volta.
    ultima: HashMap<u64, Instant>,
    /// L'ultimo passaggio da una sessione a un'altra: quella lasciata resta accanto alla scelta.
    passaggio: Option<Passaggio>,
    sospesa: bool,
}

impl Vicinanza {
    /// Aggiorna la fila secondo `stati` (id, attiva). Con `bloccata` cambia solo per arrivi e
    /// uscite. Restituisce fra quanto conviene ricontrollare.
    pub fn aggiorna(&mut self, stati: &[(u64, bool)], bloccata: bool, ora: Instant) -> Option<Duration> {
        let c_e = |id: &u64| stati.iter().any(|(i, _)| i == id);
        self.ordine.retain(c_e);
        self.al_lavoro.retain(c_e);
        self.da.retain(|id, _| c_e(id));
        self.ultima.retain(|id, _| c_e(id));
        self.fila.retain(|(id, _)| c_e(id));
        for &(id, attiva) in stati {
            if !self.ordine.contains(&id) {
                self.ordine.push(id);
                let zona = if attiva { Zona::AlLavoro } else { Zona::Lontana };
                if attiva {
                    self.al_lavoro.insert(id);
                    let dopo = self.fila.iter().rposition(|(_, z)| *z == Zona::AlLavoro).map_or(0, |p| p + 1);
                    self.fila.insert(dopo, (id, zona));
                } else {
                    self.fila.push((id, zona));
                }
            }
            if self.al_lavoro.contains(&id) == attiva {
                self.da.remove(&id);
                if attiva {
                    self.ultima.insert(id, ora);
                }
            } else {
                self.da.entry(id).or_insert(ora);
            }
        }
        let passato = |da: &Instant| ora.saturating_duration_since(*da);
        if !bloccata && self.da.iter().any(|(id, da)| passato(da) >= self.attesa(id)) {
            // Un movimento solo invece di due: chi è già a metà dell'attesa cambia insieme.
            let pronte: Vec<u64> = self.ordine.iter().copied().filter(|id| self.da.get(id).is_some_and(|da| passato(da) >= self.attesa(id) / 2)).collect();
            for id in pronte {
                self.da.remove(&id);
                if !self.al_lavoro.remove(&id) {
                    self.al_lavoro.insert(id);
                    self.ultima.insert(id, ora);
                    // In coda a chi lavora già: gli altri restano dove sono.
                    self.ordine.retain(|i| *i != id);
                    self.ordine.push(id);
                }
            }
        }
        let fila = self.in_fila(ora);
        self.sospesa = bloccata && fila != self.fila;
        if bloccata {
            return None;
        }
        if fila != self.fila {
            // Le altre si muovono comunque: quella lasciata torna la prima.
            let altre = |f: &[(u64, Zona)]| f.iter().filter(|(id, _)| self.passaggio.is_none_or(|p| *id != p.lasciata && *id != p.scelta)).copied().collect::<Vec<_>>();
            let mosse = altre(&fila) != altre(&self.fila);
            if let Some(p) = self.passaggio.as_mut().filter(|_| mosse) {
                p.posto = 0;
            }
            self.fila = self.in_fila(ora);
        }
        let cambi = self.da.iter().map(|(id, da)| self.attesa(id).saturating_sub(passato(da)));
        let scadenze = self.fila.iter().filter(|(_, z)| *z == Zona::Recente).filter_map(|(id, _)| self.ultima.get(id)).map(|u| RECENTE.saturating_sub(passato(u)));
        cambi.chain(scadenze).min()
    }

    fn attesa(&self, id: &u64) -> Duration {
        if self.al_lavoro.contains(id) { TARDI } else { PRESTO }
    }

    /// Quella appena lasciata al suo posto, poi chi lavora, poi le altre recenti dalla più recente.
    fn in_fila(&self, ora: Instant) -> Vec<(u64, Zona)> {
        let recente = |id: &u64| self.ultima.get(id).filter(|u| ora.saturating_duration_since(**u) < RECENTE);
        let mut fila: Vec<_> = self
            .ordine
            .iter()
            .map(|id| (*id, if self.al_lavoro.contains(id) { Zona::AlLavoro } else if recente(id).is_some() { Zona::Recente } else { Zona::Lontana }))
            .collect();
        // Stabile: a parità resta l'ordine di prima.
        fila.sort_by_key(|(id, z)| match z {
            Zona::Lontana => (3, None),
            Zona::AlLavoro => (1, None),
            Zona::Recente => (2, recente(id).map(|u| std::cmp::Reverse(*u))),
        });
        if let Some(p) = self.passaggio
            && let Some(da) = fila.iter().position(|(id, _)| *id == p.lasciata).filter(|i| fila[*i].1 != Zona::Lontana)
        {
            let lei = fila.remove(da);
            let vicine = fila.iter().take_while(|(_, z)| *z != Zona::Lontana).count();
            let prima_di: Vec<_> = (0..vicine).filter(|i| fila[*i].0 != p.scelta).collect();
            fila.insert(prima_di.get(p.posto).copied().unwrap_or(vicine), lei);
        }
        fila
    }

    /// L'utente è passato da `prima` a `nuova`. Se `nuova` le stava già accanto si scambiano il
    /// posto, e per ora la misura; altrimenti `prima` va davanti a tutte, mai dall'altro lato.
    pub fn scelta(&mut self, prima: u64, nuova: u64, accanto: bool, ora: Instant) {
        if ![prima, nuova].iter().all(|id| self.ordine.contains(id)) {
            return;
        }
        let vicine = self.fila.iter().filter(|(id, z)| *id != prima && *z != Zona::Lontana);
        let posto = vicine.clone().position(|(id, _)| *id == nuova).filter(|_| accanto);
        self.passaggio = Some(Passaggio { lasciata: prima, scelta: nuova, posto: posto.unwrap_or(0) });
        self.ultima.insert(prima, ora);
        if posto.is_some() && self.al_lavoro.contains(&nuova) && self.al_lavoro.insert(prima) {
            self.da.remove(&prima);
        }
        self.fila = self.in_fila(ora);
    }

    pub fn fila(&self) -> &[(u64, Zona)] {
        &self.fila
    }

    /// Come se fosse passato altro tempo.
    #[cfg(test)]
    pub fn invecchia(&mut self, di: Duration) {
        self.da.values_mut().chain(self.ultima.values_mut()).for_each(|t| *t -= di);
    }

    /// Qualcuno aspetta di cambiare posto o misura.
    pub fn in_attesa(&self) -> bool {
        self.sospesa || !self.da.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn stati(attive: &[u64]) -> Vec<(u64, bool)> {
        (1..=6).map(|id| (id, attive.contains(&id))).collect()
    }

    /// Al lavoro, recenti, lontane.
    fn zone(v: &Vicinanza) -> [Vec<u64>; 3] {
        [Zona::AlLavoro, Zona::Recente, Zona::Lontana].map(|z| v.fila().iter().filter(|(_, q)| *q == z).map(|(id, _)| *id).collect())
    }

    #[test]
    fn attive_vicine_e_ferme_lontane() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        assert_eq!(v.aggiorna(&stati(&[2, 5]), false, t), None);
        assert_eq!(zone(&v), [vec![2, 5], vec![], vec![1, 3, 4, 6]]);
        assert!(attiva(Sintesi::InProduzione, false) && attiva(Sintesi::AspettaTe, false) && attiva(Sintesi::AspettaPrompt, true));
        assert!(!attiva(Sintesi::AspettaPrompt, false));
    }

    #[test]
    fn si_cambia_solo_se_lo_stato_dura() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[2, 5]), false, t);
        assert_eq!(v.aggiorna(&stati(&[2, 4, 5]), false, t), Some(PRESTO));
        assert_eq!(zone(&v)[0], [2, 5], "troppo presto");
        v.aggiorna(&stati(&[2, 4, 5]), false, t + PRESTO);
        assert_eq!(zone(&v), [vec![2, 5, 4], vec![], vec![1, 3, 6]], "gli altri tengono il loro ordine");
        // Finisce e riparte: nessun movimento.
        let t = t + 10 * SEC;
        assert_eq!(v.aggiorna(&stati(&[4, 5]), false, t), Some(TARDI));
        v.aggiorna(&stati(&[2, 4, 5]), false, t + TARDI - SEC);
        assert_eq!(v.aggiorna(&stati(&[4, 5]), false, t + TARDI), Some(TARDI), "l'attesa riparte");
        assert_eq!(zone(&v)[0], [2, 5, 4]);
        v.aggiorna(&stati(&[4, 5]), false, t + 2 * TARDI);
        assert_eq!(zone(&v), [vec![5, 4], vec![2], vec![1, 3, 6]], "più piccola, ma ancora vicina");
    }

    /// Chi ha appena smesso non finisce dall'altro lato: solo dopo un quarto d'ora.
    #[test]
    fn le_recenti_restano_vicine_dalla_piu_recente() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.aggiorna(&stati(&[2, 3]), false, t + 60 * SEC);
        v.aggiorna(&stati(&[2, 3]), false, t + 60 * SEC + TARDI);
        v.aggiorna(&stati(&[3]), false, t + 120 * SEC);
        let dopo = v.aggiorna(&stati(&[3]), false, t + 120 * SEC + TARDI).unwrap();
        assert_eq!(zone(&v), [vec![3], vec![2, 1], vec![4, 5, 6]]);
        assert!(dopo > 12 * 60 * SEC && dopo < RECENTE, "si ricontrolla alla scadenza: {dopo:?}");
        v.aggiorna(&stati(&[3]), false, t + RECENTE + SEC);
        assert_eq!(zone(&v), [vec![3], vec![2], vec![1, 4, 5, 6]]);
        v.aggiorna(&stati(&[3]), false, t + RECENTE + 121 * SEC);
        assert_eq!(zone(&v), [vec![3], vec![], vec![1, 2, 4, 5, 6]]);
    }

    #[test]
    fn sotto_il_mouse_non_cambia_niente_salvo_arrivi_e_uscite() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2]), false, t);
        v.aggiorna(&stati(&[2, 6]), true, t);
        assert_eq!(v.aggiorna(&stati(&[2, 6]), true, t + 60 * SEC), None);
        assert_eq!(zone(&v), [vec![1, 2], vec![], vec![3, 4, 5, 6]]);
        let mut s = stati(&[2, 6]);
        s.retain(|(id, _)| *id != 3);
        s.push((7, true));
        v.aggiorna(&s, true, t + 60 * SEC);
        assert_eq!(zone(&v), [vec![1, 2, 7], vec![], vec![4, 5, 6]]);
        assert!(v.in_attesa());
        // Tolto il mouse si recupera tutto insieme.
        v.aggiorna(&s, false, t + 61 * SEC);
        assert_eq!(zone(&v), [vec![2, 7, 6], vec![1], vec![4, 5]]);
        assert!(!v.in_attesa());
        // Anche una recente che scade aspetta.
        v.aggiorna(&s, true, t + 2 * RECENTE);
        assert!(v.in_attesa() && zone(&v)[1] == [1]);
    }

    /// Scegliendone una lontana, quella lasciata non prende il suo posto: le resta accanto.
    #[test]
    fn quella_appena_lasciata_sta_per_prima() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2]), false, t);
        v.scelta(5, 6, false, t);
        let fila = |v: &Vicinanza, s: u64| v.fila().iter().map(|(id, _)| *id).filter(|id| *id != s).collect::<Vec<_>>();
        assert_eq!(fila(&v, 6), [5, 1, 2, 3, 4]);
        v.aggiorna(&stati(&[1, 2]), false, t + SEC);
        assert_eq!(fila(&v, 6), [5, 1, 2, 3, 4]);
        v.scelta(6, 3, false, t + 2 * SEC);
        assert_eq!(fila(&v, 3), [6, 1, 2, 5, 4], "la penultima resta fra le recenti");
        v.aggiorna(&stati(&[1, 2]), false, t + 3 * SEC);
        assert_eq!(fila(&v, 3), [6, 1, 2, 5, 4]);
        v.scelta(99, 1, true, t);
        assert_eq!(v.fila().len(), 6);
    }

    #[test]
    fn se_stava_gia_accanto_si_scambiano_solo_loro() {
        let t = Instant::now();
        let mut v = Vicinanza::default();
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.scelta(5, 2, true, t);
        let fila = |v: &Vicinanza| v.fila().iter().filter(|(id, _)| *id != 2).copied().collect::<Vec<_>>();
        let [l, r, n] = [Zona::AlLavoro, Zona::Recente, Zona::Lontana];
        assert_eq!(fila(&v), [(1, l), (5, l), (3, l), (4, n), (6, n)], "per ora tiene anche la misura");
        v.aggiorna(&stati(&[1, 2, 3]), false, t);
        v.aggiorna(&stati(&[1, 2, 3]), false, t + TARDI);
        assert_eq!(fila(&v), [(1, l), (5, r), (3, l), (4, n), (6, n)]);
        // Quando si muovono anche le altre, torna la prima.
        v.aggiorna(&stati(&[1, 2, 3, 6]), false, t + 2 * TARDI);
        v.aggiorna(&stati(&[1, 2, 3, 6]), false, t + 2 * TARDI + PRESTO);
        assert_eq!(fila(&v), [(5, r), (1, l), (3, l), (6, l), (4, n)]);
    }
}
