//! Barra di ricerca: un campo di testo minimo e l'elenco dei risultati (sessioni aperte, sessioni
//! nella pila, progetti chiusi).

use std::path::PathBuf;

pub const RISULTATI: usize = 12;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Campo {
    pub testo: String,
    /// Posizione in byte, sempre al confine di un carattere.
    pub cursore: usize,
}

impl Campo {
    pub fn inserisci(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        self.testo.insert_str(self.cursore, &s);
        self.cursore += s.len();
    }
    pub fn cancella_indietro(&mut self) {
        if let Some((i, _)) = self.testo[..self.cursore].char_indices().next_back() {
            self.testo.replace_range(i..self.cursore, "");
            self.cursore = i;
        }
    }
    pub fn sinistra(&mut self) {
        if let Some((i, _)) = self.testo[..self.cursore].char_indices().next_back() {
            self.cursore = i;
        }
    }
    pub fn destra(&mut self) {
        if let Some(c) = self.testo[self.cursore..].chars().next() {
            self.cursore += c.len_utf8();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Voce {
    Sessione { id: u64, nome: String },
    Pila { id: u64, nome: String },
    Progetto { nome: String, cartella: PathBuf, descrizione: String },
}

/// Sessione aperta: id, nome, se è nella pila.
pub type Aperta<'a> = (u64, &'a str, bool);

/// Prima le sessioni nel mosaico, poi quelle nella pila, poi i progetti non aperti. Una sessione
/// corrisponde se il suo nome contiene tutte le parole; i progetti li filtra il custode.
pub fn unisci(testo: &str, sessioni: &[Aperta], progetti: &[protocollo::ProgettoInfo]) -> Vec<Voce> {
    let parole: Vec<String> = testo.split_whitespace().map(str::to_lowercase).collect();
    let corrisponde = |nome: &str| {
        let n = nome.to_lowercase();
        parole.iter().all(|p| n.contains(p.as_str()))
    };
    let mut v: Vec<Voce> = sessioni
        .iter()
        .filter(|(_, n, pila)| !pila && corrisponde(n))
        .map(|(id, n, _)| Voce::Sessione { id: *id, nome: n.to_string() })
        .collect();
    v.extend(
        sessioni
            .iter()
            .filter(|(_, n, pila)| *pila && corrisponde(n))
            .map(|(id, n, _)| Voce::Pila { id: *id, nome: n.to_string() }),
    );
    v.extend(progetti.iter().filter(|p| p.sessione.is_none()).map(|p| Voce::Progetto {
        nome: p.nome.clone(),
        cartella: p.cartella.clone(),
        descrizione: p.descrizione.clone(),
    }));
    v.truncate(RISULTATI);
    v
}

/// Dove va un tasto: alla ricerca solo se ha il fuoco.
#[derive(Debug, PartialEq)]
pub enum Destinazione {
    Ricerca,
    Terminale,
}

pub fn destinazione(ricerca_aperta: bool) -> Destinazione {
    if ricerca_aperta { Destinazione::Ricerca } else { Destinazione::Terminale }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campo_di_testo() {
        let mut c = Campo::default();
        c.inserisci("città");
        assert_eq!((c.testo.as_str(), c.cursore), ("città", "città".len()));
        c.sinistra();
        c.sinistra();
        c.inserisci("X");
        assert_eq!(c.testo, "citXtà");
        c.cancella_indietro();
        c.cancella_indietro();
        assert_eq!(c.testo, "cità");
        c.destra();
        c.destra();
        c.destra();
        c.cancella_indietro();
        assert_eq!(c.testo, "cit");
        let mut v = Campo::default();
        v.cancella_indietro();
        v.sinistra();
        assert_eq!(v, Campo::default());
    }

    fn progetto(nome: &str, sessione: Option<u64>) -> protocollo::ProgettoInfo {
        protocollo::ProgettoInfo { nome: nome.into(), cartella: format!("/dev/{nome}").into(), descrizione: String::new(), sessione }
    }

    #[test]
    fn risultati_uniti() {
        let sessioni = [(1, "api", false), (2, "api-vecchia", true), (3, "web", false)];
        let progetti = [progetto("api", Some(1)), progetto("api-docs", None)];
        let v = unisci("API", &sessioni, &progetti);
        assert_eq!(
            v,
            vec![
                Voce::Sessione { id: 1, nome: "api".into() },
                Voce::Pila { id: 2, nome: "api-vecchia".into() },
                Voce::Progetto { nome: "api-docs".into(), cartella: "/dev/api-docs".into(), descrizione: String::new() },
            ]
        );
        // Testo vuoto: tutte le sessioni, la pila in fondo; al più RISULTATI voci.
        let molti: Vec<protocollo::ProgettoInfo> = (0..30).map(|i| progetto(&format!("p{i}"), None)).collect();
        let v = unisci("", &sessioni, &molti);
        assert_eq!(v.len(), RISULTATI);
        assert_eq!(v[1], Voce::Sessione { id: 3, nome: "web".into() });
        assert_eq!(v[2], Voce::Pila { id: 2, nome: "api-vecchia".into() });
    }

    #[test]
    fn tasti_al_terminale_senza_fuoco() {
        assert_eq!(destinazione(false), Destinazione::Terminale);
        assert_eq!(destinazione(true), Destinazione::Ricerca);
    }
}

/// Le sessioni nella pila, viste dalla finestra: la più recente per prima.
#[derive(Debug, Default)]
pub struct PilaVista(Vec<u64>);

impl PilaVista {
    pub fn evento(&mut self, id: u64, in_pila: bool) {
        self.0.retain(|x| *x != id);
        if in_pila {
            self.0.insert(0, id);
        }
    }
    /// La sessione è uscita: non è più da nessuna parte.
    pub fn uscita(&mut self, id: u64) {
        self.0.retain(|x| *x != id);
    }
    /// Collegamento perso: il custode rimanda lo stato vero alla prossima iscrizione.
    pub fn scollegato(&mut self) {
        self.0.clear();
    }
    pub fn contiene(&self, id: u64) -> bool {
        self.0.contains(&id)
    }
    pub fn quante(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod test_pila {
    use super::*;

    #[test]
    fn pila_della_finestra() {
        let mut p = PilaVista::default();
        p.evento(1, true);
        p.evento(2, true);
        p.evento(1, true);
        assert_eq!(p.quante(), 2);
        p.evento(2, false);
        assert!(!p.contiene(2) && p.contiene(1));
        p.uscita(1);
        assert_eq!(p.quante(), 0);
        p.evento(3, true);
        p.scollegato();
        assert_eq!(p.quante(), 0);
    }
}
