//! Lo stato che l'app mostra, ricomposto dagli eventi del custode: sessioni con la loro scheda,
//! ciò che aspetta l'utente, e lo schermo della sessione aperta con le differenze già applicate.
//! L'interfaccia riceve strutture pronte da disegnare.

use protocollo::{Evento, Linea, Sintesi, StatoRevisione, TipoRichiesta};
use std::collections::{BTreeMap, BTreeSet};

/// Una sessione nell'elenco del telefono.
#[derive(Clone, Debug, PartialEq)]
pub struct SessioneApp {
    pub id: u64,
    pub nome: String,
    pub cartella: String,
    /// `aspetta_te`, `aspetta_prompt`, `in_produzione`, `sconosciuto`.
    pub sintesi: String,
    /// `claude`, `codex`, `goose`, `locale` o `coordinatore`.
    pub tipo: String,
    pub compito: String,
    pub attivita: String,
    pub consiglio: String,
    pub tag: Vec<String>,
    pub agenti: u32,
    pub cpu: f32,
    pub memoria_mb: u32,
    pub in_pila: bool,
}

/// Una domanda di Claude (`AskUserQuestion`).
#[derive(Clone, Debug, PartialEq)]
pub struct DomandaApp {
    pub testo: String,
    pub intestazione: String,
    pub opzioni: Vec<String>,
    pub multipla: bool,
}

/// Qualcosa che aspetta l'utente, con quanto serve per rispondere.
#[derive(Clone, Debug, PartialEq)]
pub enum Attesa {
    Permesso { richiesta: u64, id: u64, sessione: String, strumento: String, dettaglio: String, completo: bool },
    Domanda { richiesta: u64, id: u64, sessione: String, domande: Vec<DomandaApp> },
    Proposta { proposta: u64, id: u64, sessione: String, testo: String, motivo: String },
    /// Una sessione chiede di aprire un progetto e il coordinatore ha un dubbio.
    Apertura { domanda: u64, progetto: String, motivo: String },
    /// Una revisione che manderebbe il codice fuori dal Mac per la prima volta.
    Revisione { revisione: u64, progetto: String, revisore: String, motivo: String },
    /// Due sessioni vogliono parlarsi.
    Discussione { discussione: u64, progetto: String, argomento: String },
}

/// Un tratto di stile: `[da, a)` in unità UTF-16 del testo della riga (come le stringhe di Dart).
#[derive(Clone, Debug, PartialEq)]
pub struct TrattoApp {
    pub da: u32,
    pub a: u32,
    pub fg: u32,
    pub bg: Option<u32>,
    pub grassetto: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineaApp {
    pub testo: String,
    pub tratti: Vec<TrattoApp>,
}

/// Lo schermo della sessione aperta, completo.
#[derive(Clone, Debug, PartialEq)]
pub struct SchermoApp {
    pub id: u64,
    pub cols: u16,
    pub righe: u16,
    /// Riga del cursore, se visibile.
    pub cursore_riga: Option<u16>,
    /// Posizione del cursore nel testo della sua riga (unità UTF-16).
    pub cursore_colonna: u32,
    pub linee: Vec<LineaApp>,
    pub app_cursore: bool,
}

/// Che cosa è cambiato con un evento.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cambi {
    pub sessioni: bool,
    pub attese: bool,
    pub schermo: bool,
    pub avviso: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Sessione {
    info: Option<protocollo::Info>,
    scheda: protocollo::Scheda,
    sintesi: Option<Sintesi>,
    agenti: u32,
    cpu: f32,
    memoria_mb: u32,
}

/// Lo schermo come arriva dal custode: linee e tratti in caratteri.
#[derive(Clone, Debug)]
struct Grezzo {
    id: u64,
    cols: u16,
    righe: u16,
    cursore: Option<(u16, u16)>,
    linee: Vec<Linea>,
    app_cursore: bool,
}

#[derive(Default)]
pub struct StatoApp {
    sessioni: BTreeMap<u64, Sessione>,
    pila: BTreeSet<u64>,
    coordinatore: Option<u64>,
    attese: BTreeMap<(u8, u64), Attesa>,
    guardata: Option<u64>,
    schermo: Option<Grezzo>,
}

fn sintesi(s: Sintesi) -> &'static str {
    match s {
        Sintesi::AspettaTe => "aspetta_te",
        Sintesi::AspettaPrompt => "aspetta_prompt",
        Sintesi::InProduzione => "in_produzione",
        Sintesi::Sconosciuto => "sconosciuto",
    }
}

/// Un indice in caratteri → in unità UTF-16, nella stringa `t`.
fn utf16(t: &str, caratteri: u16) -> u32 {
    t.chars().take(caratteri as usize).map(|c| c.len_utf16() as u32).sum()
}

fn linea_app(l: &Linea) -> LineaApp {
    LineaApp {
        testo: l.t.clone(),
        tratti: l.s.iter().map(|t| TrattoApp { da: utf16(&l.t, t.da), a: utf16(&l.t, t.a), fg: t.fg, bg: t.bg, grassetto: t.grassetto }).collect(),
    }
}

// Chiavi delle attese: tipo e numero, così l'ordine è stabile.
const PERMESSO: u8 = 0;
const PROPOSTA: u8 = 1;
const APERTURA: u8 = 2;
const REVISIONE: u8 = 3;
const DISCUSSIONE: u8 = 4;

impl StatoApp {
    fn nome(&self, id: u64) -> String {
        self.sessioni.get(&id).and_then(|s| s.info.as_ref()).map(|i| i.nome.clone()).unwrap_or_else(|| format!("sessione {id}"))
    }

    /// Il telefono apre lo schermo della sessione `id`.
    pub fn guarda(&mut self, id: u64) {
        if self.guardata != Some(id) {
            self.schermo = None;
        }
        self.guardata = Some(id);
    }

    /// Il telefono chiude lo schermo.
    pub fn smetti(&mut self) {
        self.guardata = None;
        self.schermo = None;
    }

    pub fn guardata(&self) -> Option<u64> {
        self.guardata
    }

    /// Dimentica sessioni, attese e schermo (ricollegamento: il custode rimanda tutto), ma
    /// ricorda quale sessione era aperta.
    pub fn azzera(&mut self) {
        let guardata = self.guardata;
        *self = StatoApp { guardata, ..Default::default() };
    }

    pub fn applica(&mut self, e: Evento) -> Cambi {
        let mut c = Cambi::default();
        match e {
            Evento::Sessioni { sessioni } => {
                let vive: BTreeSet<u64> = sessioni.iter().filter(|i| !i.libera).map(|i| i.id).collect();
                self.sessioni.retain(|id, _| vive.contains(id));
                for i in sessioni.into_iter().filter(|i| !i.libera) {
                    let s = self.sessioni.entry(i.id).or_default();
                    s.sintesi = Some(i.sintesi);
                    s.info = Some(i);
                }
                if let Some(g) = self.guardata
                    && !self.sessioni.contains_key(&g)
                {
                    c.avviso = Some("La sessione aperta si è chiusa".into());
                    self.smetti();
                    c.schermo = true;
                }
                c.sessioni = true;
            }
            Evento::Aperta { info } => {
                if !info.libera {
                    let s = self.sessioni.entry(info.id).or_default();
                    s.sintesi = Some(info.sintesi);
                    s.info = Some(info);
                    c.sessioni = true;
                }
            }
            Evento::Stato { id, sintesi } => {
                if let Some(s) = self.sessioni.get_mut(&id) {
                    s.sintesi = Some(sintesi);
                    c.sessioni = true;
                }
            }
            Evento::Scheda { id, scheda } => {
                self.sessioni.entry(id).or_default().scheda = scheda;
                c.sessioni = true;
            }
            Evento::Misure { id, agenti, cpu, memoria_mb, .. } => {
                if let Some(s) = self.sessioni.get_mut(&id) {
                    (s.agenti, s.cpu, s.memoria_mb) = (agenti, cpu, memoria_mb);
                    c.sessioni = true;
                }
            }
            Evento::Pila { id, in_pila } => {
                if in_pila {
                    self.pila.insert(id);
                } else {
                    self.pila.remove(&id);
                }
                c.sessioni = true;
            }
            Evento::StatoCoordinatore { id, .. } => {
                self.coordinatore = id;
                c.sessioni = true;
            }
            Evento::Uscita { id } => {
                let nome = self.nome(id);
                self.sessioni.remove(&id);
                self.pila.remove(&id);
                let prima = self.attese.len();
                self.attese.retain(|_, a| !matches!(a, Attesa::Permesso { id: i, .. } | Attesa::Domanda { id: i, .. } | Attesa::Proposta { id: i, .. } if *i == id));
                c.attese = prima != self.attese.len();
                if self.guardata == Some(id) {
                    self.smetti();
                    c.schermo = true;
                    c.avviso = Some(format!("La sessione {nome} si è chiusa"));
                }
                c.sessioni = true;
            }
            Evento::Righe { id, cols, righe, cursore, completo, linee, app_cursore, .. } => {
                if self.guardata != Some(id) {
                    return c;
                }
                let base = match self.schermo.take() {
                    Some(s) if s.id == id && !completo => s,
                    _ => Grezzo { id, cols, righe, cursore: None, linee: Vec::new(), app_cursore },
                };
                let mut s = Grezzo { cols, righe, cursore, app_cursore, ..base };
                s.linee.resize(righe as usize, Linea::default());
                for (r, l) in linee {
                    if let Some(x) = s.linee.get_mut(r as usize) {
                        *x = l;
                    }
                }
                self.schermo = Some(s);
                c.schermo = true;
            }
            Evento::RichiestaAperta { info } => {
                let sessione = self.nome(info.id);
                let a = match info.tipo {
                    TipoRichiesta::Permesso { strumento, dettaglio, completo } => {
                        Attesa::Permesso { richiesta: info.richiesta, id: info.id, sessione, strumento, dettaglio, completo }
                    }
                    TipoRichiesta::Domanda { domande } => Attesa::Domanda {
                        richiesta: info.richiesta,
                        id: info.id,
                        sessione,
                        domande: domande.into_iter().map(|d| DomandaApp { testo: d.testo, intestazione: d.intestazione, opzioni: d.opzioni, multipla: d.multipla }).collect(),
                    },
                };
                self.attese.insert((PERMESSO, info.richiesta), a);
                c.attese = true;
            }
            Evento::RichiestaChiusa { richiesta } => c.attese = self.attese.remove(&(PERMESSO, richiesta)).is_some(),
            Evento::Proposta { info } => {
                let sessione = self.nome(info.id);
                self.attese.insert((PROPOSTA, info.proposta), Attesa::Proposta { proposta: info.proposta, id: info.id, sessione, testo: info.testo, motivo: info.motivo });
                c.attese = true;
            }
            Evento::PropostaChiusa { proposta, .. } => c.attese = self.attese.remove(&(PROPOSTA, proposta)).is_some(),
            Evento::Domanda { domanda, progetto, motivo, .. } => {
                self.attese.insert((APERTURA, domanda), Attesa::Apertura { domanda, progetto, motivo });
                c.attese = true;
            }
            Evento::DomandaChiusa { domanda } => c.attese = self.attese.remove(&(APERTURA, domanda)).is_some(),
            Evento::Revisione { info } => {
                let chiave = (REVISIONE, info.revisione);
                if info.stato == StatoRevisione::DaConfermare {
                    let progetto = info.cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let revisore = match info.revisore {
                        protocollo::Revisore::Codex => "Codex",
                        protocollo::Revisore::Glm => "GLM",
                    };
                    self.attese.insert(chiave, Attesa::Revisione { revisione: info.revisione, progetto, revisore: revisore.into(), motivo: info.motivo });
                    c.attese = true;
                } else {
                    c.attese = self.attese.remove(&chiave).is_some();
                }
            }
            Evento::Discussione { info } => {
                let chiave = (DISCUSSIONE, info.discussione);
                if info.confermata {
                    c.attese = self.attese.remove(&chiave).is_some();
                } else {
                    self.attese.insert(chiave, Attesa::Discussione { discussione: info.discussione, progetto: info.progetto, argomento: info.argomento });
                    c.attese = true;
                }
            }
            Evento::DiscussioneChiusa { discussione } => c.attese = self.attese.remove(&(DISCUSSIONE, discussione)).is_some(),
            Evento::Errore { messaggio } => c.avviso = Some(messaggio),
            _ => {}
        }
        c
    }

    /// Le sessioni: il coordinatore per primo, poi quelle che aspettano te, poi per nome.
    pub fn sessioni(&self) -> Vec<SessioneApp> {
        let mut v: Vec<SessioneApp> = self
            .sessioni
            .iter()
            .filter_map(|(id, s)| {
                let i = s.info.as_ref()?;
                let tipo = if i.coordinatore || self.coordinatore == Some(*id) {
                    "coordinatore"
                } else if i.codex {
                    "codex"
                } else if i.goose {
                    "goose"
                } else if i.locale.is_some() {
                    "locale"
                } else {
                    "claude"
                };
                Some(SessioneApp {
                    id: *id,
                    nome: i.nome.clone(),
                    cartella: i.cartella.display().to_string(),
                    sintesi: sintesi(s.sintesi.unwrap_or(i.sintesi)).into(),
                    tipo: tipo.into(),
                    compito: s.scheda.compito.clone(),
                    attivita: s.scheda.attivita.clone(),
                    consiglio: s.scheda.consiglio.clone(),
                    tag: s.scheda.tag.clone(),
                    agenti: s.agenti,
                    cpu: s.cpu,
                    memoria_mb: s.memoria_mb,
                    in_pila: self.pila.contains(id),
                })
            })
            .collect();
        let peso = |s: &SessioneApp| match (s.tipo.as_str(), s.sintesi.as_str()) {
            ("coordinatore", _) => 0,
            (_, "aspetta_te") => 1,
            _ => 2,
        };
        v.sort_by(|a, b| peso(a).cmp(&peso(b)).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())).then(a.id.cmp(&b.id)));
        v
    }

    pub fn attese(&self) -> Vec<Attesa> {
        self.attese.values().cloned().collect()
    }

    pub fn schermo(&self) -> Option<SchermoApp> {
        let s = self.schermo.as_ref()?;
        let linee: Vec<LineaApp> = s.linee.iter().map(linea_app).collect();
        let (cursore_riga, cursore_colonna) = match s.cursore {
            Some((r, col)) => (Some(r), s.linee.get(r as usize).map(|l| utf16(&l.t, col)).unwrap_or(0)),
            None => (None, 0),
        };
        Some(SchermoApp { id: s.id, cols: s.cols, righe: s.righe, cursore_riga, cursore_colonna, linee, app_cursore: s.app_cursore })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{Info, InfoRichiesta, Tratto};

    fn info(id: u64, nome: &str, sintesi: Sintesi) -> Info {
        Info { id, cartella: format!("/p/{nome}").into(), nome: nome.into(), uuid: "u".into(), sintesi, libera: false, coordinatore: false, sola_lettura: false, locale: None, codex: false, goose: false }
    }

    fn righe(id: u64, completo: bool, linee: &[(u16, &str)]) -> Evento {
        Evento::Righe {
            id,
            cols: 10,
            righe: 3,
            cursore: Some((1, 2)),
            completo,
            linee: linee.iter().map(|(r, t)| (*r, Linea { t: (*t).into(), s: vec![] })).collect(),
            app_cursore: false,
            scorrimento: 0,
        }
    }

    #[test]
    fn differenze_sullo_schermo() {
        let mut s = StatoApp::default();
        s.guarda(1);
        assert!(s.applica(righe(1, true, &[(0, "uno"), (1, "due"), (2, "tre")])).schermo);
        s.applica(righe(1, false, &[(1, "DUE")]));
        let sc = s.schermo().unwrap();
        let testi: Vec<&str> = sc.linee.iter().map(|l| l.testo.as_str()).collect();
        assert_eq!(testi, ["uno", "DUE", "tre"]);
        assert_eq!((sc.cursore_riga, sc.cursore_colonna), (Some(1), 2));
        // Uno schermo completo ricomincia da capo.
        s.applica(righe(1, true, &[(2, "solo")]));
        let testi: Vec<String> = s.schermo().unwrap().linee.iter().map(|l| l.testo.clone()).collect();
        assert_eq!(testi, ["", "", "solo"]);
    }

    #[test]
    fn tratti_in_utf16() {
        let mut s = StatoApp::default();
        s.guarda(1);
        let l = Linea { t: "😀ab".into(), s: vec![Tratto { da: 1, a: 3, fg: 0xff0000, bg: None, grassetto: true }] };
        s.applica(Evento::Righe { id: 1, cols: 4, righe: 1, cursore: Some((0, 2)), completo: true, linee: vec![(0, l)], app_cursore: true, scorrimento: 0 });
        let sc = s.schermo().unwrap();
        assert_eq!((sc.linee[0].tratti[0].da, sc.linee[0].tratti[0].a), (2, 4));
        assert_eq!(sc.cursore_colonna, 3);
        assert!(sc.app_cursore);
    }

    #[test]
    fn uscita_chiude_lo_schermo() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(1, "alfa", Sintesi::InProduzione)] });
        s.guarda(1);
        s.applica(righe(1, true, &[(0, "x")]));
        let c = s.applica(Evento::Uscita { id: 1 });
        assert!(c.schermo);
        assert!(s.schermo().is_none());
        assert!(c.avviso.unwrap().contains("si è chiusa"));
        assert_eq!(s.guardata(), None);
        assert!(s.sessioni().is_empty());
    }

    #[test]
    fn righe_di_altre_sessioni_ignorate() {
        let mut s = StatoApp::default();
        s.guarda(1);
        assert!(!s.applica(righe(2, true, &[(0, "altra")])).schermo);
        assert!(s.schermo().is_none());
        s.smetti();
        assert!(!s.applica(righe(1, true, &[(0, "x")])).schermo);
    }

    #[test]
    fn attese_aperte_e_chiuse() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(3, "beta", Sintesi::AspettaTe)] });
        let permesso = InfoRichiesta { richiesta: 7, id: 3, aperta_da_s: 0, tipo: TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "ls".into(), completo: true } };
        assert!(s.applica(Evento::RichiestaAperta { info: permesso }).attese);
        assert_eq!(s.attese(), vec![Attesa::Permesso { richiesta: 7, id: 3, sessione: "beta".into(), strumento: "Bash".into(), dettaglio: "ls".into(), completo: true }]);
        assert!(s.applica(Evento::RichiestaChiusa { richiesta: 7 }).attese);
        assert!(s.attese().is_empty());

        s.applica(Evento::Proposta { info: protocollo::InfoProposta { proposta: 2, id: 3, testo: "fai".into(), motivo: "m".into() } });
        assert!(matches!(&s.attese()[0], Attesa::Proposta { proposta: 2, .. }));
        s.applica(Evento::PropostaChiusa { proposta: 2, inviata: true });
        s.applica(Evento::Domanda { domanda: 4, id: 3, progetto: "gamma".into(), cartella: "/p/gamma".into(), motivo: "serve".into() });
        assert!(matches!(&s.attese()[0], Attesa::Apertura { domanda: 4, .. }));
        s.applica(Evento::DomandaChiusa { domanda: 4 });
        let rev = |stato| protocollo::InfoRevisione {
            revisione: 5,
            id: 3,
            cartella: "/p/beta".into(),
            revisore: protocollo::Revisore::Glm,
            tipo: protocollo::TipoRevisione::Sicurezza,
            focus: "f".into(),
            motivo: "m".into(),
            stato,
        };
        s.applica(Evento::Revisione { info: rev(StatoRevisione::DaConfermare) });
        assert!(matches!(&s.attese()[0], Attesa::Revisione { revisione: 5, revisore, progetto, .. } if revisore == "GLM" && progetto == "beta"));
        s.applica(Evento::Revisione { info: rev(StatoRevisione::InCorso) });
        let disc = |confermata| protocollo::InfoDiscussione { discussione: 6, da: 3, a: 0, progetto: "delta".into(), argomento: "api".into(), confermata, attesa: None };
        s.applica(Evento::Discussione { info: disc(false) });
        assert!(matches!(&s.attese()[0], Attesa::Discussione { discussione: 6, .. }));
        s.applica(Evento::DiscussioneChiusa { discussione: 6 });
        assert!(s.attese().is_empty());
        // Domanda di Claude, chiusa dall'uscita della sessione.
        let domanda = InfoRichiesta {
            richiesta: 8,
            id: 3,
            aperta_da_s: 0,
            tipo: TipoRichiesta::Domanda { domande: vec![protocollo::DomandaClaude { testo: "quale?".into(), intestazione: "h".into(), opzioni: vec!["a".into(), "b".into()], multipla: true }] },
        };
        s.applica(Evento::RichiestaAperta { info: domanda });
        assert!(matches!(&s.attese()[0], Attesa::Domanda { domande, .. } if domande[0].multipla && domande[0].opzioni.len() == 2));
        assert!(s.applica(Evento::Uscita { id: 3 }).attese);
        assert!(s.attese().is_empty());
    }

    #[test]
    fn ordine_delle_sessioni() {
        let mut s = StatoApp::default();
        let mut coord = info(9, "coordinatore", Sintesi::InProduzione);
        coord.coordinatore = true;
        let mut codex = info(4, "Zeta", Sintesi::InProduzione);
        codex.codex = true;
        s.applica(Evento::Sessioni { sessioni: vec![info(1, "beta", Sintesi::InProduzione), info(2, "alfa", Sintesi::InProduzione), info(3, "gamma", Sintesi::AspettaTe), coord, codex] });
        let nomi: Vec<String> = s.sessioni().iter().map(|x| x.nome.clone()).collect();
        assert_eq!(nomi, ["coordinatore", "gamma", "alfa", "beta", "Zeta"]);
        s.applica(Evento::Stato { id: 1, sintesi: Sintesi::AspettaTe });
        assert_eq!(s.sessioni()[1].nome, "beta");
        s.applica(Evento::Scheda { id: 2, scheda: protocollo::Scheda { compito: "c".into(), attivita: "a".into(), tag: vec!["t".into()], ..Default::default() } });
        s.applica(Evento::Misure { id: 2, agenti: 2, cpu: 12.5, memoria_mb: 300, docker: false });
        s.applica(Evento::Pila { id: 2, in_pila: true });
        let alfa = s.sessioni().into_iter().find(|x| x.id == 2).unwrap();
        assert_eq!((alfa.compito.as_str(), alfa.agenti, alfa.memoria_mb, alfa.in_pila, alfa.tag.len()), ("c", 2, 300, true, 1));
        assert_eq!(s.sessioni().iter().find(|x| x.id == 4).unwrap().tipo, "codex");
        assert_eq!(s.sessioni()[0].tipo, "coordinatore");
    }
}
