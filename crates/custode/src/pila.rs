//! Pila delle sessioni ferme: aspettano un prompt, non hanno compiti e non fanno niente da tempo.
//! Escono dal mosaico ma restano vive; tornano alla prima attività o quando l'utente le riprende.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const ATTESA: Duration = Duration::from_secs(30 * 60);
/// Nella pila da tanto così, la sessione va in standby (scelta dell'utente: 2 ore).
pub const STANDBY: Duration = Duration::from_secs(2 * 60 * 60);

#[derive(Default)]
pub struct Pila {
    /// Per sessione: ultima attività e se è nella pila.
    sessioni: HashMap<u64, (Instant, bool)>,
}

impl Pila {
    /// Qualcosa è successo nella sessione (evento degli hook, schermo cambiato). `Some(false)`
    /// se esce dalla pila.
    pub fn attivita(&mut self, id: u64, ora: Instant) -> Option<bool> {
        let s = self.sessioni.entry(id).or_insert((ora, false));
        s.0 = ora;
        std::mem::replace(&mut s.1, false).then_some(false)
    }

    /// `ferma_senza_compiti`: aspetta un prompt, nessun sottoagente né appeso, la finestra non
    /// la tiene ferma né attiva. Restituisce il cambio, se c'è.
    pub fn passo(&mut self, id: u64, ora: Instant, ferma_senza_compiti: bool, attesa: Duration) -> Option<bool> {
        let s = self.sessioni.entry(id).or_insert((ora, false));
        if !ferma_senza_compiti {
            // Il tempo conta solo mentre è ferma e senza compiti.
            s.0 = ora;
            return std::mem::replace(&mut s.1, false).then_some(false);
        }
        if !s.1 && ora.duration_since(s.0) >= attesa {
            s.1 = true;
            return Some(true);
        }
        None
    }

    /// L'utente la riprende: torna nel mosaico e il tempo riparte.
    pub fn riprendi(&mut self, id: u64, ora: Instant) -> Option<bool> {
        self.attivita(id, ora)
    }

    /// Nella pila da almeno `standby` (dopo l'`attesa` per entrarci): va chiusa davvero.
    pub fn da_standby(&self, id: u64, ora: Instant, attesa: Duration, standby: Duration) -> bool {
        self.sessioni.get(&id).is_some_and(|s| s.1 && ora.duration_since(s.0) >= attesa + standby)
    }

    pub fn in_pila(&self, id: u64) -> bool {
        self.sessioni.get(&id).is_some_and(|s| s.1)
    }

    pub fn dimentica(&mut self, vivi: &HashSet<u64>) {
        self.sessioni.retain(|id, _| vivi.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Duration = Duration::from_secs(60);

    #[test]
    fn entra_dopo_trenta_minuti() {
        let t = Instant::now();
        let mut p = Pila::default();
        assert_eq!(p.passo(1, t, true, ATTESA), None);
        assert_eq!(p.passo(1, t + 29 * M, true, ATTESA), None);
        assert_eq!(p.passo(1, t + 31 * M, true, ATTESA), Some(true));
        assert!(p.in_pila(1));
        assert_eq!(p.passo(1, t + 40 * M, true, ATTESA), None);
    }

    #[test]
    fn standby_dopo_due_ore_nella_pila() {
        let t = Instant::now();
        let mut p = Pila::default();
        let due_ore = 120 * M;
        p.passo(1, t, true, ATTESA);
        assert_eq!(p.passo(1, t + 31 * M, true, ATTESA), Some(true));
        assert!(!p.da_standby(1, t + 149 * M, ATTESA, due_ore));
        assert!(p.da_standby(1, t + 151 * M, ATTESA, due_ore));
        // Un'attività la riporta nel mosaico e il conto riparte.
        p.attivita(1, t + 151 * M);
        assert!(!p.da_standby(1, t + 160 * M, ATTESA, due_ore));
    }

    #[test]
    fn mai_standby_fuori_dalla_pila() {
        let t = Instant::now();
        let mut p = Pila::default();
        p.passo(1, t, false, ATTESA);
        assert!(!p.da_standby(1, t + 600 * M, ATTESA, 120 * M));
        assert!(!p.da_standby(9, t + 600 * M, ATTESA, 120 * M));
    }

    #[test]
    fn mai_se_lavora_o_ha_agenti() {
        let t = Instant::now();
        let mut p = Pila::default();
        p.passo(1, t, false, ATTESA);
        assert_eq!(p.passo(1, t + 90 * M, false, ATTESA), None);
        assert!(!p.in_pila(1));
    }

    #[test]
    fn esce_alla_prima_attivita() {
        let t = Instant::now();
        let mut p = Pila::default();
        p.passo(1, t, true, ATTESA);
        p.passo(1, t + 31 * M, true, ATTESA);
        assert_eq!(p.attivita(1, t + 32 * M), Some(false));
        assert_eq!(p.attivita(1, t + 33 * M), None);
        // Il tempo riparte dall'attività.
        assert_eq!(p.passo(1, t + 50 * M, true, ATTESA), None);
        assert_eq!(p.passo(1, t + 64 * M, true, ATTESA), Some(true));
        // In pila ma ora non più ferma (per esempio la finestra la tiene): esce.
        assert_eq!(p.passo(1, t + 65 * M, false, ATTESA), Some(false));
    }

    #[test]
    fn riprendi() {
        let t = Instant::now();
        let mut p = Pila::default();
        p.passo(2, t, true, ATTESA);
        p.passo(2, t + 31 * M, true, ATTESA);
        assert_eq!(p.riprendi(2, t + 32 * M), Some(false));
        assert!(!p.in_pila(2));
    }
}
