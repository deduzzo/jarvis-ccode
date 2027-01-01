//! Discussioni fra sessioni: fra sessioni aperte le domande passano da sole, salvo che l'utente
//! voglia confermare la prima. Verso un progetto senza sessione l'apertura si conferma sempre. Niente domande a se stessi, niente giri d'attesa.

use protocollo::InfoDiscussione;
use std::collections::BTreeMap;

pub const DOMANDA_MAX: usize = 4000;

#[derive(Clone, Debug, PartialEq)]
pub enum StatoDomanda {
    /// La discussione aspetta la conferma dell'utente.
    DaConfermare,
    /// Confermata: va scritta nella sessione interpellata appena è libera.
    DaConsegnare,
    /// Scritta: si aspetta `rispondi_a_sessione`.
    Consegnata,
}

#[derive(Clone, Debug)]
pub struct Domanda {
    pub n: u64,
    pub discussione: u64,
    pub chi: u64,
    pub a: u64,
    pub testo: String,
    pub stato: StatoDomanda,
}

#[derive(Default)]
pub struct Discussioni {
    /// La prima domanda fra due sessioni aperte aspetta la conferma dell'utente.
    pub conferma_prima: bool,
    prossima: u64,
    discussioni: BTreeMap<u64, InfoDiscussione>,
    domande: BTreeMap<u64, Domanda>,
}

impl Discussioni {
    /// `chi` chiede a `a`. Restituisce la domanda (e se la discussione è nuova, da confermare).
    /// `a` è 0 se il progetto non ha una sessione aperta: si apre alla conferma (`assegna`).
    pub fn chiedi(&mut self, chi: u64, a: u64, progetto: &str, testo: &str) -> Result<Domanda, String> {
        if chi == a {
            return Err("è la tua stessa sessione: rispondi da te".into());
        }
        let testo = crate::schede::riga(testo, DOMANDA_MAX);
        if testo.is_empty() {
            return Err("la domanda è vuota".into());
        }
        if a != 0 && self.raggiunge(a, chi) {
            let sua = self.domande.values().find(|q| q.chi == a && q.a == chi).map_or(String::new(), |q| format!(" alla domanda {}", q.n));
            return Err(format!("la sessione {a} aspetta già (direttamente o no) una risposta da te: niente giri. Rispondi prima{sua} con rispondi_a_sessione, e metti lì il tuo dubbio; oppure mandale un messaggio con scrivi_a_sessione, che non aspetta risposta"));
        }
        if self.domande.values().any(|q| q.chi == chi && q.a == a && a != 0 && q.testo == testo) {
            return Err("l'hai già chiesto: la risposta arriva da sola. Intanto prosegui".into());
        }
        let d = self.collega(chi, a, progetto, &testo).discussione;
        let info = self.discussioni.get_mut(&d).unwrap();
        info.attesa = Some((chi, a));
        let stato = if info.confermata { StatoDomanda::DaConsegnare } else { StatoDomanda::DaConfermare };
        self.prossima += 1;
        let q = Domanda { n: self.prossima, discussione: d, chi, a, testo, stato };
        self.domande.insert(q.n, q.clone());
        Ok(q)
    }

    /// La discussione fra le due sessioni, nuova se non c'era. Per un messaggio senza risposta
    /// basta questa: nessuno aspetta.
    pub fn collega(&mut self, chi: u64, a: u64, progetto: &str, argomento: &str) -> InfoDiscussione {
        let esistente = self.discussioni.values().find(|x| a != 0 && ((x.da == chi && x.a == a) || (x.da == a && x.a == chi)));
        if let Some(x) = esistente {
            return x.clone();
        }
        self.prossima += 1;
        let info = InfoDiscussione {
            discussione: self.prossima, da: chi, a, progetto: crate::schede::riga(progetto, 80),
            argomento: crate::schede::riga(argomento, 300), confermata: a != 0 && !self.conferma_prima, attesa: None,
        };
        self.discussioni.insert(info.discussione, info.clone());
        info
    }

    /// Da `da`, seguendo chi aspetta chi, si arriva a `a`.
    fn raggiunge(&self, da: u64, a: u64) -> bool {
        let mut visti = vec![da];
        let mut i = 0;
        while i < visti.len() {
            let x = visti[i];
            if x == a {
                return true;
            }
            for q in self.domande.values().filter(|q| q.chi == x && q.a != 0) {
                if !visti.contains(&q.a) {
                    visti.push(q.a);
                }
            }
            i += 1;
        }
        false
    }

    /// La sessione aperta alla conferma per una discussione verso un progetto senza sessione.
    pub fn assegna(&mut self, d: u64, a: u64) {
        if let Some(x) = self.discussioni.get_mut(&d) {
            x.a = a;
            if let Some((c, 0)) = x.attesa {
                x.attesa = Some((c, a));
            }
        }
        for q in self.domande.values_mut().filter(|q| q.discussione == d) {
            q.a = a;
        }
    }

    /// Chi aspettava ha smesso (chiamata interrotta): la domanda si toglie.
    /// Vero se così la discussione, mai confermata e ormai vuota, si chiude.
    pub fn annulla(&mut self, n: u64) -> bool {
        let Some(q) = self.domande.remove(&n) else { return false };
        let vuota = !self.domande.values().any(|x| x.discussione == q.discussione);
        if vuota && self.discussioni.get(&q.discussione).is_some_and(|d| !d.confermata) {
            self.discussioni.remove(&q.discussione);
            return true;
        }
        self.ricalcola(q.discussione);
        false
    }

    /// La domanda `n` è ancora aperta.
    pub fn esiste(&self, n: u64) -> bool {
        self.domande.contains_key(&n)
    }

    fn ricalcola(&mut self, d: u64) {
        let attesa = self.domande.values().filter(|q| q.discussione == d).last().map(|q| (q.chi, q.a));
        if let Some(x) = self.discussioni.get_mut(&d) {
            x.attesa = attesa;
        }
    }

    /// L'utente conferma o rifiuta: le domande che aspettavano diventano da consegnare, o si
    /// restituiscono rifiutate.
    pub fn conferma(&mut self, d: u64, si: bool) -> Result<Vec<Domanda>, String> {
        match self.discussioni.get(&d) {
            None => return Err("discussione già chiusa".into()),
            Some(x) if x.confermata => return Err("discussione già confermata".into()),
            Some(_) => {}
        }
        if !si {
            return Ok(self.chiudi(d));
        }
        self.discussioni.get_mut(&d).unwrap().confermata = true;
        let mut v = Vec::new();
        for q in self.domande.values_mut().filter(|q| q.discussione == d && q.stato == StatoDomanda::DaConfermare) {
            q.stato = StatoDomanda::DaConsegnare;
            v.push(q.clone());
        }
        Ok(v)
    }

    pub fn consegnata(&mut self, n: u64) {
        if let Some(q) = self.domande.get_mut(&n) {
            q.stato = StatoDomanda::Consegnata;
        }
    }

    /// `chi` risponde alla domanda `n`: deve essere la sessione interpellata.
    pub fn rispondi(&mut self, chi: u64, n: u64) -> Result<Domanda, String> {
        match self.domande.get(&n) {
            None => Err(format!("nessuna domanda {n} in attesa")),
            Some(q) if q.a != chi => Err("questa domanda non è rivolta a te".into()),
            Some(q) if q.stato != StatoDomanda::Consegnata => Err("questa domanda non ti è ancora arrivata".into()),
            Some(_) => {
                let q = self.domande.remove(&n).unwrap();
                self.ricalcola(q.discussione);
                Ok(q)
            }
        }
    }

    /// Chiude la discussione: restituisce le domande ancora aperte (chi le aspetta va sbloccato).
    pub fn chiudi(&mut self, d: u64) -> Vec<Domanda> {
        self.discussioni.remove(&d);
        let ns: Vec<u64> = self.domande.values().filter(|q| q.discussione == d).map(|q| q.n).collect();
        ns.into_iter().filter_map(|n| self.domande.remove(&n)).collect()
    }

    /// Una sessione è uscita: le sue discussioni si chiudono. Restituisce discussioni e domande.
    pub fn chiudi_sessione(&mut self, id: u64) -> (Vec<u64>, Vec<Domanda>) {
        let ds: Vec<u64> = self.discussioni.values().filter(|x| x.da == id || x.a == id).map(|x| x.discussione).collect();
        let mut q = Vec::new();
        for d in &ds {
            q.extend(self.chiudi(*d));
        }
        (ds, q)
    }

    /// `id` riparte senza aver risposto: le domande già scritte si riscrivono quando torna.
    pub fn riconsegna(&mut self, id: u64) {
        for q in self.domande.values_mut().filter(|q| q.a == id && q.stato == StatoDomanda::Consegnata) {
            q.stato = StatoDomanda::DaConsegnare;
        }
    }

    pub fn da_consegnare(&self) -> Vec<Domanda> {
        self.domande.values().filter(|q| q.stato == StatoDomanda::DaConsegnare).cloned().collect()
    }

    pub fn info(&self, d: u64) -> Option<InfoDiscussione> {
        self.discussioni.get(&d).cloned()
    }

    pub fn tutte(&self) -> Vec<InfoDiscussione> {
        self.discussioni.values().cloned().collect()
    }

    /// La sessione `id` è in una discussione.
    pub fn in_discussione(&self, id: u64) -> bool {
        self.discussioni.values().any(|x| x.da == id || x.a == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discussione_da_confermare() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        let q = r.chiedi(1, 2, "p", "come si chiama l'endpoint?").unwrap();
        assert_eq!(q.stato, StatoDomanda::DaConfermare);
        let info = r.info(q.discussione).unwrap();
        assert!(!info.confermata && info.da == 1 && info.a == 2 && info.attesa == Some((1, 2)));
        assert!(r.da_consegnare().is_empty(), "niente prima della conferma");
        let v = r.conferma(q.discussione, true).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(r.da_consegnare()[0].n, q.n);
        assert!(r.conferma(q.discussione, true).is_err(), "una conferma sola");
    }

    /// Di serie fra sessioni aperte si parla subito; aprire un progetto lo decide l'utente.
    #[test]
    fn senza_conferma_solo_fra_sessioni_aperte() {
        let mut r = Discussioni::default();
        let q = r.chiedi(1, 2, "p", "x").unwrap();
        assert_eq!(q.stato, StatoDomanda::DaConsegnare);
        assert!(r.info(q.discussione).unwrap().confermata);
        let chiuso = r.chiedi(1, 0, "chiuso", "y").unwrap();
        assert_eq!(chiuso.stato, StatoDomanda::DaConfermare);
        assert!(!r.info(chiuso.discussione).unwrap().confermata);
        // Chi riattiva la conferma non interrompe le discussioni già in corso.
        r.conferma_prima = true;
        r.consegnata(q.n);
        r.rispondi(2, q.n).unwrap();
        assert_eq!(r.chiedi(1, 2, "p", "z").unwrap().stato, StatoDomanda::DaConsegnare);
        assert_eq!(r.chiedi(3, 2, "p", "z").unwrap().stato, StatoDomanda::DaConfermare);
    }

    #[test]
    fn rifiutata() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        let q = r.chiedi(1, 2, "p", "x").unwrap();
        let v = r.conferma(q.discussione, false).unwrap();
        assert_eq!(v[0].n, q.n);
        assert!(r.info(q.discussione).is_none() && !r.in_discussione(1));
    }

    #[test]
    fn domande_seguenti_senza_conferma() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        let q = r.chiedi(1, 2, "p", "uno").unwrap();
        r.conferma(q.discussione, true).unwrap();
        r.consegnata(q.n);
        assert!(r.rispondi(3, q.n).is_err(), "solo l'interpellata risponde");
        assert_eq!(r.rispondi(2, q.n).unwrap().chi, 1);
        assert!(r.rispondi(2, q.n).is_err(), "una risposta sola");
        assert_eq!(r.info(q.discussione).unwrap().attesa, None);
        let q2 = r.chiedi(1, 2, "p", "due").unwrap();
        assert_eq!((q2.discussione, q2.stato), (q.discussione, StatoDomanda::DaConsegnare));
        // Anche al contrario, nella stessa discussione, quando nessuno aspetta.
        r.consegnata(q2.n);
        r.rispondi(2, q2.n).unwrap();
        let q3 = r.chiedi(2, 1, "p", "tre").unwrap();
        assert_eq!((q3.discussione, q3.stato), (q.discussione, StatoDomanda::DaConsegnare));
    }

    #[test]
    fn niente_giri() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        assert!(r.chiedi(1, 1, "p", "a me").is_err());
        let q = r.chiedi(1, 2, "p", "a").unwrap();
        r.conferma(q.discussione, true).unwrap();
        assert!(r.chiedi(2, 1, "p", "b").unwrap_err().contains("aspetta"), "1 aspetta 2");
        let q = r.chiedi(2, 3, "p", "c").unwrap();
        r.conferma(q.discussione, true).unwrap();
        assert!(r.chiedi(3, 1, "p", "d").is_err(), "3 → 1 → 2 → 3");
        assert!(r.chiedi(1, 3, "p", "e").is_ok(), "si possono interpellare più sessioni");
        assert!(r.chiedi(1, 2, "p", "a").unwrap_err().contains("già chiesto"), "non due volte la stessa domanda");
        assert!(r.chiedi(1, 2, "p", "e").is_ok(), "un'altra domanda non aspetta la prima");
        assert!(r.chiedi(4, 3, "p", "f").is_ok(), "un altro può chiedere");
    }

    #[test]
    fn chiusura_sblocca_chi_aspetta() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        let q = r.chiedi(1, 2, "p", "a").unwrap();
        r.conferma(q.discussione, true).unwrap();
        let aperte = r.chiudi(q.discussione);
        assert_eq!(aperte.iter().map(|x| x.n).collect::<Vec<_>>(), vec![q.n]);
        assert!(r.rispondi(2, q.n).is_err());
        assert!(!r.in_discussione(1));
        let q = r.chiedi(5, 6, "p", "b").unwrap();
        let (ds, qs) = r.chiudi_sessione(6);
        assert_eq!((ds, qs.len()), (vec![q.discussione], 1));
    }

    #[test]
    fn annullata_la_prima_la_discussione_sparisce() {
        let mut r = Discussioni { conferma_prima: true, ..Default::default() };
        let q = r.chiedi(1, 2, "p", "vecchia").unwrap();
        assert!(r.annulla(q.n), "discussione mai confermata e vuota: chiusa");
        assert!(r.info(q.discussione).is_none());
        let q2 = r.chiedi(1, 2, "p", "nuova").unwrap();
        assert_eq!(r.info(q2.discussione).unwrap().argomento, "nuova");
        r.conferma(q2.discussione, true).unwrap();
        assert!(!r.annulla(q2.n), "confermata: resta");
        assert!(!r.esiste(q2.n));
    }
}
