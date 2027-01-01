//! La vedetta: guarda gli eventi del custode e decide quando una cosa che aspetta l'utente
//! merita una notifica push. Le attese aperte da più di `ritardo` (20 secondi nell'uso reale: se
//! rispondi dal Mac non suona) escono una volta sola; una richiesta chiusa prima non esce mai.
//!
//! Un custode riavviato riusa i numeri delle richieste: si riconosce ciò che è già stato
//! notificato dal numero *e* dal contenuto, così una richiesta nuova con un numero vecchio suona.

use protocollo::notifica::{ContenutoNotifica, TipoNotifica};
use protocollo::{Evento, StatoRevisione, TipoRichiesta};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// Quante notifiche già mandate si ricordano.
const RICORDO_MAX: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Genere {
    Richiesta,
    Proposta,
    Apertura,
    Revisione,
    Discussione,
    /// Una sessione uscita con un errore: un fatto, non un'attesa che si chiude.
    Uscita,
    /// Il coordinatore fermo: si chiude quando torna (o l'utente lo spegne).
    Coordinatore,
}

impl Genere {
    fn prefisso(self) -> &'static str {
        match self {
            Genere::Richiesta => "r",
            Genere::Proposta => "p",
            Genere::Apertura => "a",
            Genere::Revisione => "v",
            Genere::Discussione => "d",
            Genere::Uscita => "u",
            Genere::Coordinatore => "c",
        }
    }

    /// Un fatto che succede una volta: esce una volta, non si riconsegna e non si riconosce dal
    /// contenuto (due uscite uguali della stessa sessione suonano tutte e due).
    fn fatto(self) -> bool {
        matches!(self, Genere::Uscita)
    }

    /// Si riconosce ciò che è già uscito dal contenuto: serve alle attese che il custode rimanda
    /// a ogni iscrizione. Uscite e coordinatore fermo arrivano una volta sola, e ogni volta valgono.
    fn ricorda(self) -> bool {
        !matches!(self, Genere::Uscita | Genere::Coordinatore)
    }
}

pub struct Vedetta {
    ritardo: Duration,
    nomi: HashMap<u64, String>,
    aperte: BTreeMap<(Genere, u64), (Instant, ContenutoNotifica)>,
    /// Già notificate ma ancora aperte: il ponte le riconsegna ai telefoni che non le hanno
    /// avute (collegati allora, o invio fallito) finché non si chiudono.
    uscite: BTreeMap<(Genere, u64), (String, ContenutoNotifica)>,
    mandate: HashSet<[u8; 32]>,
    ordine: VecDeque<[u8; 32]>,
    /// Numera le uscite con errore: ciascuna ha la sua notifica.
    uscite_con_errore: u64,
}

fn firma(g: Genere, c: &ContenutoNotifica) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(g.prefisso());
    h.update(serde_json::to_vec(c).unwrap_or_default());
    h.finalize().into()
}

impl Vedetta {
    pub fn nuova(ritardo: Duration) -> Vedetta {
        Vedetta { ritardo, nomi: HashMap::new(), aperte: BTreeMap::new(), uscite: BTreeMap::new(), mandate: HashSet::new(), ordine: VecDeque::new(), uscite_con_errore: 0 }
    }

    fn nome(&self, id: u64) -> String {
        self.nomi.get(&id).cloned().unwrap_or_else(|| format!("sessione {id}"))
    }

    /// Il collegamento al custode è caduto: le attese si rileggeranno all'iscrizione, ciò che è
    /// già stato notificato resta ricordato.
    pub fn azzera(&mut self) {
        self.aperte.clear();
        self.uscite.clear();
        self.nomi.clear();
    }

    fn apri(&mut self, g: Genere, numero: u64, da: Instant, c: ContenutoNotifica) {
        self.aperte.insert((g, numero), (da, c));
    }

    fn chiudi(&mut self, g: Genere, numero: u64) {
        self.aperte.remove(&(g, numero));
        self.uscite.remove(&(g, numero));
    }

    pub fn applica(&mut self, e: &Evento, ora: Instant) {
        match e {
            Evento::Sessioni { sessioni } => {
                self.nomi = sessioni.iter().filter(|i| !i.libera).map(|i| (i.id, i.nome.clone())).collect();
            }
            Evento::Aperta { info } if !info.libera => {
                self.nomi.insert(info.id, info.nome.clone());
            }
            Evento::Uscita { id } => {
                // Ogni attesa di una sessione chiusa: anche aperture, revisioni e discussioni che
                // il custode non chiude subito non devono suonare per una sessione che non c'è più.
                // L'uscita con errore della stessa sessione, arrivata appena prima, resta.
                self.aperte.retain(|(g, _), (_, c)| g.fatto() || c.sessione != *id);
                self.uscite.retain(|_, (_, c)| c.sessione != *id);
                self.nomi.remove(id);
            }
            Evento::RichiestaAperta { info } => {
                let nome = self.nome(info.id);
                // Già aperta da un po' (si rilegge dopo un ricollegamento): conta da quando è nata.
                let da = ora.checked_sub(Duration::from_secs(u64::from(info.aperta_da_s))).unwrap_or(ora);
                let c = match &info.tipo {
                    TipoRichiesta::Permesso { strumento, dettaglio, completo } => ContenutoNotifica::permesso(info.richiesta, info.id, &nome, strumento, dettaglio, *completo),
                    TipoRichiesta::Domanda { domande } => {
                        let testo = domande.first().map(|d| d.testo.as_str()).unwrap_or_default();
                        ContenutoNotifica::semplice(TipoNotifica::Domanda, &format!("{nome} ha una domanda"), testo, info.id, &nome, info.richiesta)
                    }
                };
                self.apri(Genere::Richiesta, info.richiesta, da, c);
            }
            Evento::RichiestaChiusa { richiesta } => self.chiudi(Genere::Richiesta, *richiesta),
            Evento::Proposta { info } => {
                let nome = self.nome(info.id);
                let c = ContenutoNotifica::semplice(TipoNotifica::Proposta, &format!("Proposta per {nome}"), &info.testo, info.id, &nome, info.proposta);
                self.apri(Genere::Proposta, info.proposta, ora, c);
            }
            Evento::PropostaChiusa { proposta, .. } => self.chiudi(Genere::Proposta, *proposta),
            Evento::Domanda { domanda, id, progetto, motivo, .. } => {
                let c = ContenutoNotifica::semplice(TipoNotifica::Apertura, &format!("Aprire {progetto}?"), motivo, *id, &self.nome(*id), *domanda);
                self.apri(Genere::Apertura, *domanda, ora, c);
            }
            Evento::DomandaChiusa { domanda } => self.chiudi(Genere::Apertura, *domanda),
            Evento::Revisione { info } => {
                if info.stato == StatoRevisione::DaConfermare {
                    let progetto = info.cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let revisore = match info.revisore {
                        protocollo::Revisore::Codex => "Codex",
                        protocollo::Revisore::Glm => "GLM",
                    };
                    let testo = format!("Il codice andrebbe a {revisore} per la prima volta. {}", info.motivo);
                    let c = ContenutoNotifica::semplice(TipoNotifica::Revisione, &format!("Revisione su {progetto}"), &testo, info.id, &self.nome(info.id), info.revisione);
                    self.apri(Genere::Revisione, info.revisione, ora, c);
                } else {
                    self.chiudi(Genere::Revisione, info.revisione);
                }
            }
            Evento::Discussione { info } => {
                if info.confermata {
                    self.chiudi(Genere::Discussione, info.discussione);
                } else {
                    let c = ContenutoNotifica::semplice(TipoNotifica::Discussione, &format!("Discussione su {}", info.progetto), &info.argomento, info.da, &self.nome(info.da), info.discussione);
                    self.apri(Genere::Discussione, info.discussione, ora, c);
                }
            }
            Evento::DiscussioneChiusa { discussione } => self.chiudi(Genere::Discussione, *discussione),
            Evento::UscitaConErrore { id, codice } => {
                self.uscite_con_errore += 1;
                let c = ContenutoNotifica::uscita(*id, &self.nome(*id), *codice);
                self.apri(Genere::Uscita, self.uscite_con_errore, ora, c);
            }
            Evento::CoordinatoreFermo { motivo } => {
                self.apri(Genere::Coordinatore, 0, ora, ContenutoNotifica::coordinatore_fermo(motivo));
            }
            // Il coordinatore è tornato, o l'utente l'ha spento: non è più fermo.
            Evento::StatoCoordinatore { modo, id, .. } if id.is_some() || *modo == protocollo::ModoCoordinatore::Nessuno => {
                self.chiudi(Genere::Coordinatore, 0);
            }
            _ => {}
        }
    }

    /// Quando scade la prossima attesa, se ce n'è una.
    pub fn prossima(&self) -> Option<Instant> {
        self.aperte.values().map(|(da, _)| *da + self.ritardo).min()
    }

    /// Le attese da notificare adesso, con la chiave di raggruppamento (`apns-collapse-id`).
    pub fn scadute(&mut self, ora: Instant) -> Vec<(String, ContenutoNotifica)> {
        let pronte: Vec<(Genere, u64)> = self.aperte.iter().filter(|(_, (da, _))| ora >= *da + self.ritardo).map(|(k, _)| *k).collect();
        let mut fuori = Vec::new();
        for k in pronte {
            let Some((_, c)) = self.aperte.remove(&k) else { continue };
            let collasso = format!("{}{}", k.0.prefisso(), k.1);
            if k.0.ricorda() {
                let f = firma(k.0, &c);
                if !self.mandate.insert(f) {
                    continue;
                }
                self.ordine.push_back(f);
                if self.ordine.len() > RICORDO_MAX
                    && let Some(vecchia) = self.ordine.pop_front()
                {
                    self.mandate.remove(&vecchia);
                }
            }
            if !k.0.fatto() {
                self.uscite.insert(k, (collasso.clone(), c.clone()));
            }
            fuori.push((collasso, c));
        }
        fuori
    }

    /// Le notifiche già partite per attese ancora aperte.
    pub fn in_consegna(&self) -> Vec<(String, ContenutoNotifica)> {
        self.uscite.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{Info, InfoRichiesta, Sintesi};

    const R: Duration = Duration::from_secs(20);

    fn info(id: u64, nome: &str) -> Info {
        Info { id, cartella: format!("/p/{nome}").into(), nome: nome.into(), uuid: "u".into(), sintesi: Sintesi::AspettaTe, libera: false, coordinatore: false, sola_lettura: false, locale: None, codex: false, goose: false }
    }

    fn permesso(richiesta: u64, dettaglio: &str, da_s: u32) -> Evento {
        Evento::RichiestaAperta { info: InfoRichiesta { richiesta, id: 3, aperta_da_s: da_s, nel_terminale: true, tipo: TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: dettaglio.into(), completo: true } } }
    }

    fn con_sessione() -> (Vedetta, Instant) {
        let mut v = Vedetta::nuova(R);
        let t = Instant::now() + Duration::from_secs(3600);
        v.applica(&Evento::Sessioni { sessioni: vec![info(3, "jarvis-code")] }, t);
        (v, t)
    }

    #[test]
    fn permesso_dopo_il_ritardo() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 0), t);
        assert_eq!(v.prossima(), Some(t + R));
        assert!(v.scadute(t + Duration::from_secs(19)).is_empty());
        let s = v.scadute(t + R);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].0, "r7");
        assert_eq!((s[0].1.titolo.as_str(), s[0].1.nome.as_str(), s[0].1.consentibile), ("jarvis-code: permesso per Bash", "jarvis-code", true));
        assert_eq!(v.prossima(), None);
    }

    #[test]
    fn gia_vecchia_esce_subito() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 30), t);
        assert_eq!(v.scadute(t).len(), 1);
    }

    #[test]
    fn chiusa_prima_niente() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 0), t);
        v.applica(&Evento::RichiestaChiusa { richiesta: 7 }, t + Duration::from_secs(5));
        assert!(v.scadute(t + R * 3).is_empty());
    }

    #[test]
    fn una_volta_sola() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 0), t);
        assert_eq!(v.scadute(t + R).len(), 1);
        // Ricollegamento al custode: la stessa richiesta torna, ma non suona di nuovo.
        v.azzera();
        v.applica(&Evento::Sessioni { sessioni: vec![info(3, "jarvis-code")] }, t + R);
        v.applica(&permesso(7, "ls", 25), t + R);
        assert!(v.scadute(t + R * 3).is_empty());
    }

    #[test]
    fn stesso_numero_altro_contenuto() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 0), t);
        assert_eq!(v.scadute(t + R).len(), 1);
        // Custode riavviato: il numero 7 torna con un altro comando.
        v.azzera();
        v.applica(&Evento::Sessioni { sessioni: vec![info(3, "jarvis-code")] }, t + R);
        v.applica(&permesso(7, "rm -rf build", 0), t + R);
        let s = v.scadute(t + R * 2);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].1.dettaglio, "rm -rf build");
    }

    #[test]
    fn proposta_e_apertura_e_revisione_e_discussione() {
        let (mut v, t) = con_sessione();
        v.applica(&Evento::Proposta { info: protocollo::InfoProposta { proposta: 2, id: 3, testo: "fai i test".into(), motivo: "m".into() } }, t);
        v.applica(&Evento::Domanda { domanda: 4, id: 3, progetto: "gamma".into(), cartella: "/p/gamma".into(), motivo: "serve".into() }, t);
        let rev = protocollo::InfoRevisione {
            revisione: 5,
            id: 3,
            cartella: "/p/beta".into(),
            revisore: protocollo::Revisore::Codex,
            tipo: protocollo::TipoRevisione::Sicurezza,
            focus: "f".into(),
            motivo: "m".into(),
            stato: StatoRevisione::DaConfermare,
        };
        v.applica(&Evento::Revisione { info: rev }, t);
        let disc = protocollo::InfoDiscussione { discussione: 6, da: 3, a: 0, progetto: "delta".into(), argomento: "api".into(), confermata: false, attesa: None };
        v.applica(&Evento::Discussione { info: disc }, t);
        let mut s: Vec<(String, TipoNotifica)> = v.scadute(t + R).into_iter().map(|(k, c)| (k, c.tipo)).collect();
        s.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            s,
            vec![("a4".into(), TipoNotifica::Apertura), ("d6".into(), TipoNotifica::Discussione), ("p2".into(), TipoNotifica::Proposta), ("v5".into(), TipoNotifica::Revisione)]
        );
    }

    #[test]
    fn uscita_toglie_le_attese() {
        let (mut v, t) = con_sessione();
        v.applica(&permesso(7, "ls", 0), t);
        v.applica(&Evento::Proposta { info: protocollo::InfoProposta { proposta: 2, id: 3, testo: "x".into(), motivo: String::new() } }, t);
        v.applica(&Evento::Uscita { id: 3 }, t);
        assert!(v.scadute(t + R).is_empty());
    }

    #[test]
    fn uscita_toglie_ogni_attesa() {
        let (mut v, t) = con_sessione();
        v.applica(&Evento::Domanda { domanda: 4, id: 3, progetto: "gamma".into(), cartella: "/p/gamma".into(), motivo: "serve".into() }, t);
        let disc = protocollo::InfoDiscussione { discussione: 6, da: 3, a: 0, progetto: "delta".into(), argomento: "api".into(), confermata: false, attesa: None };
        v.applica(&Evento::Discussione { info: disc }, t);
        let rev = protocollo::InfoRevisione {
            revisione: 5,
            id: 3,
            cartella: "/p/beta".into(),
            revisore: protocollo::Revisore::Codex,
            tipo: protocollo::TipoRevisione::Sicurezza,
            focus: "f".into(),
            motivo: "m".into(),
            stato: StatoRevisione::DaConfermare,
        };
        v.applica(&Evento::Revisione { info: rev }, t);
        // Una già partita e ancora da riconsegnare.
        v.applica(&permesso(7, "ls", 30), t);
        assert_eq!(v.scadute(t).len(), 1);
        v.applica(&Evento::Uscita { id: 3 }, t);
        assert!(v.scadute(t + R * 2).is_empty());
        assert!(v.in_consegna().is_empty());
    }

    #[test]
    fn uscita_con_errore_dopo_il_ritardo() {
        let (mut v, t) = con_sessione();
        v.applica(&Evento::UscitaConErrore { id: 3, codice: 1 }, t);
        // Subito dopo arriva l'uscita vera: la notifica dell'errore resta.
        v.applica(&Evento::Uscita { id: 3 }, t);
        assert!(v.scadute(t + Duration::from_secs(19)).is_empty());
        let s = v.scadute(t + R);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].1.tipo, s[0].1.titolo.as_str(), s[0].1.sessione), (TipoNotifica::Uscita, "jarvis-code si è chiusa con un errore", 3));
        assert!(v.in_consegna().is_empty(), "un fatto non si riconsegna");
        // Un'altra uscita uguale (sessione ripresa e caduta di nuovo) suona ancora.
        v.applica(&Evento::Sessioni { sessioni: vec![info(3, "jarvis-code")] }, t + R);
        v.applica(&Evento::UscitaConErrore { id: 3, codice: 1 }, t + R);
        assert_eq!(v.scadute(t + R * 2).len(), 1);
    }

    #[test]
    fn coordinatore_fermo_e_ripartito() {
        let (mut v, t) = con_sessione();
        v.applica(&Evento::CoordinatoreFermo { motivo: "si è chiuso tre volte".into() }, t);
        let s = v.scadute(t + R);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].0.as_str(), s[0].1.tipo), ("c0", TipoNotifica::Coordinatore));
        // Rimesso in piedi prima dei 20 secondi: niente notifica.
        v.applica(&Evento::CoordinatoreFermo { motivo: "non riparte: x".into() }, t + R);
        v.applica(&Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false, id: Some(9) }, t + R + Duration::from_secs(5));
        assert!(v.scadute(t + R * 3).is_empty());
        // Fermo di nuovo, con lo stesso motivo della prima volta: suona ancora. Lo stato senza
        // sessione (modo scelto, nessun id) non lo chiude.
        v.applica(&Evento::CoordinatoreFermo { motivo: "si è chiuso tre volte".into() }, t + R * 3);
        v.applica(&Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false, id: None }, t + R * 3);
        assert_eq!(v.scadute(t + R * 4).len(), 1);
    }

    #[test]
    fn in_consegna_finche_aperta() {
        let mut v = Vedetta::nuova(R);
        let t0 = Instant::now();
        v.applica(&permesso(7, "ls", 0), t0);
        assert_eq!(v.scadute(t0 + R).len(), 1);
        assert_eq!(v.in_consegna().len(), 1, "partita ma ancora aperta");
        assert!(v.scadute(t0 + R * 2).is_empty(), "una volta sola dalle scadute");
        v.applica(&Evento::RichiestaChiusa { richiesta: 7 }, t0 + R * 2);
        assert!(v.in_consegna().is_empty(), "chiusa: niente più da riconsegnare");
    }

}
