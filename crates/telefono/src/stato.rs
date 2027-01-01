//! Lo stato che l'app mostra, ricomposto dagli eventi del custode: sessioni con la loro scheda,
//! ciò che aspetta l'utente, e lo schermo della sessione aperta con le differenze già applicate.
//! L'interfaccia riceve strutture pronte da disegnare.

use protocollo::{Evento, Linea, Sintesi, StatoRevisione, TipoRichiesta};
use std::collections::{BTreeMap, BTreeSet};

/// Una sessione nell'elenco del telefono.
#[derive(Clone, Debug, PartialEq)]
pub struct SessioneApp {
    pub id: u64,
    /// Distingue due conversazioni con lo stesso numero. Vuoto in standby.
    pub uuid: String,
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
    /// Chiusa per liberare memoria: si riprende con lo stesso id (`Riprendi`).
    pub in_standby: bool,
    /// Processi e sottoagenti appesi (rimasti dopo la fine del lavoro).
    pub appesi: u32,
    /// Container Docker del suo progetto attivi.
    pub docker: bool,
    /// Allarme: il contesto della conversazione è pieno a questa percentuale (dall'85%).
    pub contesto_pct: Option<u8>,
    /// Allarme: lavora senza progressi da questi minuti (da 10).
    pub bloccata_min: Option<u32>,
}

/// L'anteprima dello schermo di una sessione, per il mosaico: le ultime righe scritte.
#[derive(Clone, Debug, PartialEq)]
pub struct AnteprimaApp {
    pub id: u64,
    pub cols: u16,
    pub linee: Vec<LineaApp>,
}

/// Memoria del Mac e delle sessioni.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RisorseApp {
    pub memoria_gb: u32,
    pub libera_pct: u8,
    pub sessioni_mb: u32,
    pub mcp_mb: u32,
}

/// Una revisione chiesta dal coordinatore, in qualunque stato.
#[derive(Clone, Debug, PartialEq)]
pub struct RevisioneApp {
    pub revisione: u64,
    /// La sessione del progetto rivisto.
    pub id: u64,
    pub progetto: String,
    /// `Codex` o `GLM`.
    pub revisore: String,
    /// `avversariale`, `sicurezza`, `strumenti`.
    pub tipo: String,
    /// `da_confermare`, `in_corso`, `pronta`, `fallita`, `rifiutata`.
    pub stato: String,
    pub motivo: String,
    /// La prima riga utile del rapporto (pronta) o l'errore (fallita).
    pub sintesi: String,
}

/// Un mockup aperto da una sessione: si guarda dal telefono e si risponde.
#[derive(Clone, Debug, PartialEq)]
pub struct MockupApp {
    pub mockup: u64,
    pub id: u64,
    pub sessione: String,
    pub domanda: String,
    /// I nomi delle varianti, nell'ordine.
    pub varianti: Vec<String>,
}

/// Una voce della chat del coordinatore.
#[derive(Clone, Debug, PartialEq)]
pub struct VoceApp {
    /// `utente` o `coordinatore`.
    pub ruolo: String,
    pub testo: String,
}

/// Un messaggio mantiene la sua chiave anche dopo l'arrivo dell'esito.
#[derive(Clone, Debug, PartialEq)]
pub struct MessaggioApp {
    pub chiave: String,
    pub ruolo: String,
    pub testo: String,
    pub strumento: Option<StrumentoChatApp>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrumentoChatApp {
    pub nome: String,
    pub argomenti: String,
    pub riuscito: Option<bool>,
    pub estratto: String,
}

impl From<protocollo::Messaggio> for MessaggioApp {
    fn from(m: protocollo::Messaggio) -> Self {
        Self {
            chiave: m.chiave,
            ruolo: m.ruolo,
            testo: m.testo,
            strumento: m.strumento.map(|s| StrumentoChatApp {
                nome: s.nome,
                argomenti: s.argomenti,
                riuscito: s.riuscito,
                estratto: s.estratto,
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaginaConversazione {
    pub id: u64,
    pub prima: Option<String>,
    pub versione: String,
    pub precedente: Option<String>,
    pub messaggi: Vec<MessaggioApp>,
    pub errore: Option<String>,
}

/// Un progetto trovato cercando (come ⌘K); `sessione` se è già aperto.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgettoApp {
    pub nome: String,
    pub cartella: String,
    pub descrizione: String,
    pub sessione: Option<u64>,
}

/// Un profilo con cui aprire una sessione (Claude, Codex, profili salvati).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfiloApp {
    pub nome: String,
    /// `claude`, `codex`, `unsloth` o `endpoint`.
    pub tipo: String,
    pub descrizione: String,
}

/// Un modello locale (Unsloth Studio).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelloApp {
    pub id: String,
    pub nome: String,
    pub caricato: bool,
}

/// Profili e modelli per aprire una sessione.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfiliApp {
    pub profili: Vec<ProfiloApp>,
    pub predefinito: String,
    pub modelli: Vec<ModelloApp>,
    pub errore: Option<String>,
}

/// Il coordinatore: `claude`, `codex` o `nessuno`, con la voce e la sua sessione.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoordinatoreApp {
    pub modo: String,
    pub voce: bool,
    pub id: Option<u64>,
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
    pub progetti: Option<Vec<ProgettoApp>>,
    pub profili: Option<ProfiliApp>,
    pub coordinatore: bool,
    pub risorse: bool,
    pub revisioni: bool,
    pub mockup: bool,
    /// Le voci della chat del coordinatore appena arrivate: (id, voci, errore).
    pub risposte: Option<(u64, Vec<VoceApp>, Option<String>)>,
    pub conversazione: Option<PaginaConversazione>,
    /// Il testo di un rapporto chiesto.
    pub rapporto: Option<(u64, String)>,
    /// Le anteprime degli schermi chieste per il mosaico.
    pub anteprime: Option<Vec<AnteprimaApp>>,
    /// Dopo un ricollegamento o un cambio di ruolo, lo schermo e le ferme da ripristinare.
    pub rimanda: Vec<protocollo::Richiesta>,
}

#[derive(Clone, Debug, Default)]
struct Sessione {
    info: Option<protocollo::Info>,
    scheda: protocollo::Scheda,
    sintesi: Option<Sintesi>,
    agenti: u32,
    cpu: f32,
    memoria_mb: u32,
    appesi: u32,
    docker: bool,
    contesto_pct: Option<u8>,
    bloccata_min: Option<u32>,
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
    /// Sessioni in standby: id e cartella.
    standby: BTreeMap<u64, String>,
    coordinatore: Option<u64>,
    coord: CoordinatoreApp,
    /// Sessioni tenute ferme dal telefono: si rimandano dopo ogni ricollegamento.
    ferme: BTreeSet<u64>,
    attese: BTreeMap<(u8, u64), Attesa>,
    guardata: Option<u64>,
    schermo: Option<Grezzo>,
    risorse: Option<RisorseApp>,
    revisioni: BTreeMap<u64, RevisioneApp>,
    mockup: BTreeMap<u64, MockupApp>,
    /// Dopo un ricollegamento, finché non arriva `Sessioni`: chi erano la sessione guardata e
    /// quelle ferme (un custode riavviato riusa gli id).
    da_verificare: Option<DaVerificare>,
}

/// Dopo un ricollegamento: la sessione guardata e quelle ferme, ciascuna con chi era.
type DaVerificare = (Option<(u64, String)>, Vec<(u64, String)>);

/// Chi è una sessione: lo stesso id con un'altra conversazione o cartella è un'altra sessione.
fn chi_e(i: &protocollo::Info) -> String {
    format!("{}|{}", i.uuid, i.cartella.display())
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

fn revisione_app(info: &protocollo::InfoRevisione) -> RevisioneApp {
    let (stato, sintesi) = match &info.stato {
        StatoRevisione::DaConfermare => ("da_confermare", String::new()),
        StatoRevisione::InCorso => ("in_corso", String::new()),
        StatoRevisione::Pronta { sintesi, .. } => ("pronta", sintesi.clone()),
        StatoRevisione::Fallita { errore } => ("fallita", errore.clone()),
        StatoRevisione::Rifiutata => ("rifiutata", String::new()),
    };
    let tipo = match info.tipo {
        protocollo::TipoRevisione::Avversariale => "avversariale",
        protocollo::TipoRevisione::Sicurezza => "sicurezza",
        protocollo::TipoRevisione::Strumenti => "strumenti",
    };
    RevisioneApp {
        revisione: info.revisione,
        id: info.id,
        progetto: info.cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        revisore: match info.revisore {
            protocollo::Revisore::Codex => "Codex".into(),
            protocollo::Revisore::Glm => "GLM".into(),
        },
        tipo: tipo.into(),
        stato: stato.into(),
        motivo: info.motivo.clone(),
        sintesi,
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
        let chi = |id: u64| self.sessioni.get(&id).and_then(|s| s.info.as_ref()).map(chi_e).unwrap_or_default();
        let verifica = match self.da_verificare.take() {
            // Due ricollegamenti di fila senza `Sessioni`: vale ancora la prima annotazione.
            Some(v) => v,
            None => (self.guardata.map(|g| (g, chi(g))), self.ferme.iter().map(|&f| (f, chi(f))).collect()),
        };
        let (guardata, ferme) = (self.guardata, std::mem::take(&mut self.ferme));
        *self = StatoApp { guardata, ferme, da_verificare: Some(verifica), ..Default::default() };
    }

    /// Il telefono tiene ferma (o libera) una sessione.
    pub fn ferma(&mut self, id: u64, ferma: bool) {
        if ferma {
            self.ferme.insert(id);
        } else {
            self.ferme.remove(&id);
        }
    }

    /// Le sessioni da tenere ferme di nuovo dopo un ricollegamento.
    pub fn ferme(&self) -> Vec<u64> {
        self.ferme.iter().copied().collect()
    }

    pub fn coordinatore(&self) -> CoordinatoreApp {
        self.coord.clone()
    }

    pub fn applica(&mut self, e: Evento) -> Cambi {
        let mut c = Cambi::default();
        match e {
            Evento::Sessioni { sessioni } => {
                if let Some((guardata, ferme)) = self.da_verificare.take() {
                    let stessa = |(id, chi): &(u64, String)| !chi.is_empty() && sessioni.iter().any(|i| i.id == *id && chi_e(i) == *chi);
                    let buone: BTreeSet<u64> = ferme.iter().filter(|f| stessa(f)).map(|f| f.0).collect();
                    c.rimanda.extend(buone.iter().map(|&id| protocollo::Richiesta::Ferma { id, ferma: true }));
                    // Quelle chieste dopo il ricollegamento sono già partite e restano.
                    self.ferme.retain(|id| buone.contains(id) || !ferme.iter().any(|f| f.0 == *id));
                    match guardata {
                        Some(g) if stessa(&g) => c.rimanda.push(protocollo::Richiesta::Schermo { id: g.0 }),
                        Some(_) => {
                            c.avviso = Some("La sessione aperta si è chiusa".into());
                            self.smetti();
                            c.schermo = true;
                        }
                        None => {}
                    }
                }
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
                    let id = info.id;
                    let s = self.sessioni.entry(id).or_default();
                    if s.info.is_some() {
                        // Cambio di ruolo: rimane aperta la stessa conversazione, cambia la PTY.
                        if self.ferme.contains(&id) {
                            c.rimanda.push(protocollo::Richiesta::Ferma { id, ferma: true });
                        }
                        if self.guardata == Some(id) {
                            self.schermo = None;
                            c.schermo = true;
                            c.rimanda.push(protocollo::Richiesta::Schermo { id });
                        }
                    }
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
            Evento::Misure { id, agenti, cpu, memoria_mb, docker } => {
                if let Some(s) = self.sessioni.get_mut(&id) {
                    (s.agenti, s.cpu, s.memoria_mb, s.docker) = (agenti, cpu, memoria_mb, docker);
                    c.sessioni = true;
                }
            }
            Evento::Appesi { id, processi, agenti, .. } => {
                if let Some(s) = self.sessioni.get_mut(&id) {
                    s.appesi = processi + agenti;
                    c.sessioni = true;
                }
            }
            Evento::Attenzione { id, contesto_pct, bloccata_min } => {
                if let Some(s) = self.sessioni.get_mut(&id) {
                    c.sessioni = (s.contesto_pct, s.bloccata_min) != (contesto_pct, bloccata_min);
                    (s.contesto_pct, s.bloccata_min) = (contesto_pct, bloccata_min);
                }
            }
            Evento::Anteprime { anteprime } => {
                c.anteprime = Some(
                    anteprime
                        .into_iter()
                        .filter(|a| self.sessioni.contains_key(&a.id))
                        .map(|a| AnteprimaApp { id: a.id, cols: a.cols, linee: a.linee.iter().map(linea_app).collect() })
                        .collect(),
                );
            }
            Evento::Risorse { memoria_gb, libera_pct, sessioni_mb, mcp_mb, .. } => {
                let r = RisorseApp { memoria_gb, libera_pct, sessioni_mb, mcp_mb };
                c.risorse = self.risorse.as_ref() != Some(&r);
                self.risorse = Some(r);
            }
            Evento::Risposte { id, voci, errore } => {
                c.risposte = Some((id, voci.into_iter().map(|v| VoceApp { ruolo: v.ruolo, testo: v.testo }).collect(), errore));
            }
            Evento::Conversazione { id, prima, versione, precedente, messaggi, errore } => {
                let messaggi = messaggi.into_iter().map(MessaggioApp::from).collect();
                c.conversazione = Some(PaginaConversazione { id, prima, versione, precedente, messaggi, errore });
            }
            Evento::Rapporto { revisione, testo } => c.rapporto = Some((revisione, testo)),
            Evento::MockupAperto { info } => {
                let sessione = self.nome(info.id);
                self.mockup.insert(info.mockup, MockupApp { mockup: info.mockup, id: info.id, sessione, domanda: info.domanda, varianti: info.varianti.into_iter().map(|v| v.nome).collect() });
                c.mockup = true;
            }
            Evento::MockupChiuso { mockup, .. } => c.mockup = self.mockup.remove(&mockup).is_some(),
            Evento::Pila { id, in_pila } => {
                if in_pila {
                    self.pila.insert(id);
                } else {
                    self.pila.remove(&id);
                }
                c.sessioni = true;
            }
            Evento::StatoCoordinatore { modo, voce, id } => {
                self.coordinatore = id;
                let modo = match modo {
                    protocollo::ModoCoordinatore::Nessuno => "nessuno",
                    protocollo::ModoCoordinatore::Claude => "claude",
                    protocollo::ModoCoordinatore::Codex => "codex",
                };
                self.coord = CoordinatoreApp { modo: modo.into(), voce, id };
                c.sessioni = true;
                c.coordinatore = true;
            }
            Evento::Standby { id, cartella, .. } => {
                self.standby.insert(id, cartella.display().to_string());
                c.sessioni = true;
            }
            Evento::FuoriStandby { id } => {
                c.sessioni = self.standby.remove(&id).is_some();
            }
            Evento::Trovati { progetti } => {
                c.progetti = Some(
                    progetti
                        .into_iter()
                        .map(|p| ProgettoApp { nome: p.nome, cartella: p.cartella.display().to_string(), descrizione: p.descrizione, sessione: p.sessione })
                        .collect(),
                );
            }
            Evento::ModelliLocali { modelli, errore, profili, predefinito } => {
                c.profili = Some(ProfiliApp {
                    profili: profili.into_iter().map(|p| ProfiloApp { nome: p.nome, tipo: p.tipo, descrizione: p.descrizione }).collect(),
                    predefinito,
                    modelli: modelli.into_iter().map(|m| ModelloApp { id: m.id, nome: m.nome, caricato: m.caricato }).collect(),
                    errore,
                });
            }
            Evento::Uscita { id } => {
                let nome = self.nome(id);
                self.sessioni.remove(&id);
                self.pila.remove(&id);
                self.ferme.remove(&id);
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
                self.revisioni.insert(info.revisione, revisione_app(&info));
                c.revisioni = true;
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
            // La cartella ha già una sessione in scrittura: il Mac non ne apre una seconda.
            Evento::Apertura { esito: protocollo::EsitoApertura::GiaAperta { id } } => {
                let nome = self.sessioni.get(&id).and_then(|s| s.info.as_ref()).map(|i| i.nome.clone()).unwrap_or_else(|| format!("s{id}"));
                c.avviso = Some(format!("«{nome}» ha già una sessione in scrittura: aprila dall'elenco."));
            }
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
                    uuid: i.uuid.clone(),
                    // Nella sintesi mostrata dal telefono il ruolo accompagna il nome.
                    // `sintesi` resta il codice che determina ordine, stato e avvisi in Flutter.
                    nome: if i.sola_lettura { format!("{} (sola lettura)", i.nome) } else { i.nome.clone() },
                    cartella: i.cartella.display().to_string(),
                    sintesi: match s.sintesi.unwrap_or(i.sintesi) {
                        // Ha chiuso il turno chiedendo qualcosa nel testo: aspetta l'utente.
                        Sintesi::AspettaPrompt if !s.scheda.aspetta.is_empty() => "aspetta_te",
                        altra => sintesi(altra),
                    }
                    .into(),
                    tipo: tipo.into(),
                    compito: s.scheda.compito.clone(),
                    attivita: s.scheda.attivita.clone(),
                    consiglio: s.scheda.consiglio.clone(),
                    tag: s.scheda.tag.clone(),
                    agenti: s.agenti,
                    cpu: s.cpu,
                    memoria_mb: s.memoria_mb,
                    in_pila: self.pila.contains(id),
                    in_standby: false,
                    appesi: s.appesi,
                    docker: s.docker,
                    contesto_pct: s.contesto_pct,
                    bloccata_min: s.bloccata_min,
                })
            })
            .collect();
        // Le sessioni in standby, in fondo: non sono più vive ma si riprendono con un tocco.
        for (id, cartella) in &self.standby {
            if self.sessioni.contains_key(id) {
                continue;
            }
            let nome = std::path::Path::new(cartella).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("sessione {id}"));
            v.push(SessioneApp {
                id: *id,
                uuid: String::new(),
                nome,
                cartella: cartella.clone(),
                sintesi: "standby".into(),
                tipo: "claude".into(),
                compito: String::new(),
                attivita: String::new(),
                consiglio: String::new(),
                tag: Vec::new(),
                agenti: 0,
                cpu: 0.0,
                memoria_mb: 0,
                in_pila: false,
                in_standby: true,
                appesi: 0,
                docker: false,
                contesto_pct: None,
                bloccata_min: None,
            });
        }
        let peso = |s: &SessioneApp| match (s.tipo.as_str(), s.sintesi.as_str()) {
            _ if s.in_standby => 3,
            ("coordinatore", _) => 0,
            (_, "aspetta_te") => 1,
            _ => 2,
        };
        v.sort_by(|a, b| peso(a).cmp(&peso(b)).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())).then(a.id.cmp(&b.id)));
        v
    }

    pub fn risorse(&self) -> Option<RisorseApp> {
        self.risorse.clone()
    }

    /// Le revisioni, le più recenti per prime.
    pub fn revisioni(&self) -> Vec<RevisioneApp> {
        self.revisioni.values().rev().cloned().collect()
    }

    pub fn mockup(&self) -> Vec<MockupApp> {
        self.mockup.values().cloned().collect()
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
            linee: linee.iter().map(|(r, t)| (*r, Linea { t: (*t).into(), s: vec![], l: vec![] })).collect(),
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
        let l = Linea { t: "😀ab".into(), s: vec![Tratto { da: 1, a: 3, fg: 0xff0000, bg: None, grassetto: true, tenue: false }], l: vec![] };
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
    fn allarmi_della_sessione() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(3, "alfa", Sintesi::InProduzione)] });
        assert_eq!((s.sessioni()[0].contesto_pct, s.sessioni()[0].bloccata_min), (None, None));
        assert!(s.applica(Evento::Attenzione { id: 3, contesto_pct: Some(91), bloccata_min: None }).sessioni);
        assert!(!s.applica(Evento::Attenzione { id: 3, contesto_pct: Some(91), bloccata_min: None }).sessioni, "uguale: niente da ridisegnare");
        s.applica(Evento::Attenzione { id: 3, contesto_pct: Some(92), bloccata_min: Some(12) });
        assert_eq!((s.sessioni()[0].contesto_pct, s.sessioni()[0].bloccata_min), (Some(92), Some(12)));
        // Finiti gli allarmi: si tolgono.
        assert!(s.applica(Evento::Attenzione { id: 3, contesto_pct: None, bloccata_min: None }).sessioni);
        assert_eq!((s.sessioni()[0].contesto_pct, s.sessioni()[0].bloccata_min), (None, None));
        // Di una sessione che non c'è: ignorato.
        assert!(!s.applica(Evento::Attenzione { id: 9, contesto_pct: Some(99), bloccata_min: None }).sessioni);
    }

    #[test]
    fn anteprime_del_mosaico() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(3, "alfa", Sintesi::InProduzione)] });
        let linea = Linea { t: "è ok".into(), s: vec![protocollo::Tratto { da: 1, a: 4, fg: 7, bg: None, grassetto: false, tenue: false }], l: vec![] };
        let c = s.applica(Evento::Anteprime {
            anteprime: vec![protocollo::Anteprima { id: 3, cols: 40, linee: vec![linea] }, protocollo::Anteprima { id: 8, cols: 40, linee: vec![] }],
        });
        let a = c.anteprime.expect("anteprime");
        assert_eq!(a.len(), 1, "solo le sessioni note");
        assert_eq!((a[0].id, a[0].cols, a[0].linee[0].testo.as_str()), (3, 40, "è ok"));
        assert_eq!((a[0].linee[0].tratti[0].da, a[0].linee[0].tratti[0].a), (1, 4));
    }

    #[test]
    fn risorse_revisioni_mockup_e_risposte() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(3, "alfa", Sintesi::InProduzione)] });
        let c = s.applica(Evento::Risorse { memoria_gb: 16, libera_pct: 40, sessioni_mb: 900, mcp_mb: 100, fuori: vec![], liberati_mb: 0, residui_docker: 0 });
        assert!(c.risorse);
        assert!(!s.applica(Evento::Risorse { memoria_gb: 16, libera_pct: 40, sessioni_mb: 900, mcp_mb: 100, fuori: vec![], liberati_mb: 0, residui_docker: 0 }).risorse, "uguali: niente da ridisegnare");
        assert_eq!(s.risorse().unwrap().libera_pct, 40);
        s.applica(Evento::Appesi { id: 3, processi: 2, agenti: 1, chiesto: false });
        s.applica(Evento::Misure { id: 3, agenti: 1, cpu: 50.0, memoria_mb: 300, docker: true });
        let v = s.sessioni();
        assert_eq!((v[0].appesi, v[0].docker, v[0].memoria_mb), (3, true, 300));
        let rev = |stato| protocollo::InfoRevisione {
            revisione: 5,
            id: 3,
            cartella: "/p/alfa".into(),
            revisore: protocollo::Revisore::Codex,
            tipo: protocollo::TipoRevisione::Sicurezza,
            focus: "f".into(),
            motivo: "m".into(),
            stato,
        };
        assert!(s.applica(Evento::Revisione { info: rev(StatoRevisione::InCorso) }).revisioni);
        s.applica(Evento::Revisione { info: rev(StatoRevisione::Pronta { rapporto: "/d/r.md".into(), sintesi: "2 problemi".into() }) });
        let r = s.revisioni();
        assert_eq!((r.len(), r[0].stato.as_str(), r[0].sintesi.as_str(), r[0].progetto.as_str(), r[0].tipo.as_str()), (1, "pronta", "2 problemi", "alfa", "sicurezza"));
        assert!(s.attese().is_empty(), "una revisione pronta non aspetta te");
        let m = protocollo::InfoMockup { mockup: 4, id: 3, domanda: "Quale?".into(), varianti: vec![protocollo::Variante { nome: "A".into(), url: "http://localhost:5173/".into() }] };
        assert!(s.applica(Evento::MockupAperto { info: m }).mockup);
        assert_eq!(s.mockup()[0], MockupApp { mockup: 4, id: 3, sessione: "alfa".into(), domanda: "Quale?".into(), varianti: vec!["A".into()] });
        assert!(s.applica(Evento::MockupChiuso { mockup: 4, risposto: true }).mockup);
        assert!(s.mockup().is_empty());
        let c = s.applica(Evento::Risposte { id: 9, voci: vec![protocollo::VoceChat { ruolo: "coordinatore".into(), testo: "ciao".into() }], errore: None });
        assert_eq!(c.risposte, Some((9, vec![VoceApp { ruolo: "coordinatore".into(), testo: "ciao".into() }], None)));
        let c = s.applica(Evento::Rapporto { revisione: 5, testo: "# Rapporto".into() });
        assert_eq!(c.rapporto, Some((5, "# Rapporto".into())));
    }

    #[test]
    fn ferme_solo_con_lo_stesso_uuid() {
        use protocollo::Richiesta;
        let mut s = StatoApp::default();
        let con = |id: u64, uuid: &str| Info { uuid: uuid.into(), ..info(id, "x", Sintesi::AspettaTe) };
        s.applica(Evento::Sessioni { sessioni: vec![con(1, "a"), con(2, "b")] });
        s.ferma(1, true);
        s.ferma(2, true);
        s.guarda(2);
        // Il Mac si riavvia: l'id 2 è adesso un'altra sessione.
        s.azzera();
        let c = s.applica(Evento::Sessioni { sessioni: vec![con(1, "a"), con(2, "nuova")] });
        assert_eq!(c.rimanda, vec![Richiesta::Ferma { id: 1, ferma: true }]);
        assert_eq!(s.ferme(), vec![1]);
        assert_eq!(s.guardata(), None);
        assert!(c.avviso.is_some());
        // La stessa sessione si ritrova.
        s.guarda(1);
        s.azzera();
        let c = s.applica(Evento::Sessioni { sessioni: vec![con(1, "a")] });
        assert_eq!(c.rimanda, vec![Richiesta::Ferma { id: 1, ferma: true }, Richiesta::Schermo { id: 1 }]);
        // Un secondo elenco non rimanda niente.
        assert!(s.applica(Evento::Sessioni { sessioni: vec![con(1, "a")] }).rimanda.is_empty());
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
        let permesso = InfoRichiesta { richiesta: 7, id: 3, aperta_da_s: 0, nel_terminale: true, tipo: TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "ls".into(), completo: true } };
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
            nel_terminale: true,
            tipo: TipoRichiesta::Domanda { domande: vec![protocollo::DomandaClaude { testo: "quale?".into(), intestazione: "h".into(), opzioni: vec!["a".into(), "b".into()], multipla: true }] },
        };
        s.applica(Evento::RichiestaAperta { info: domanda });
        assert!(matches!(&s.attese()[0], Attesa::Domanda { domande, .. } if domande[0].multipla && domande[0].opzioni.len() == 2));
        assert!(s.applica(Evento::Uscita { id: 3 }).attese);
        assert!(s.attese().is_empty());
    }

    #[test]
    fn nuova_conversazione_nella_stessa_cartella_con_lo_stesso_id() {
        let mut s = StatoApp::default();
        let mut sessione = info(1, "orto", Sintesi::AspettaPrompt);
        s.applica(Evento::Sessioni { sessioni: vec![sessione.clone()] });
        let prima = s.sessioni();
        sessione.uuid = "nuova".into();
        s.azzera();
        s.applica(Evento::Sessioni { sessioni: vec![sessione] });
        assert_eq!(prima[0].uuid, "u");
        assert_eq!(s.sessioni()[0].uuid, "nuova");
    }

    #[test]
    fn standby_e_ripresa() {
        let mut s = StatoApp::default();
        s.applica(Evento::Sessioni { sessioni: vec![info(1, "alfa", Sintesi::InProduzione)] });
        assert!(s.applica(Evento::Standby { id: 2, cartella: "/p/beta".into(), liberati_mb: Some(300) }).sessioni);
        let v = s.sessioni();
        assert_eq!(v.len(), 2);
        assert_eq!((v[1].nome.as_str(), v[1].in_standby, v[1].sintesi.as_str()), ("beta", true, "standby"));
        assert!(v[1].uuid.is_empty());
        assert!(s.applica(Evento::FuoriStandby { id: 2 }).sessioni);
        assert_eq!(s.sessioni().len(), 1);
    }

    #[test]
    fn trovati_e_profili() {
        let mut s = StatoApp::default();
        let c = s.applica(Evento::Trovati { progetti: vec![protocollo::ProgettoInfo { nome: "alfa".into(), cartella: "/p/alfa".into(), descrizione: "d".into(), sessione: Some(4) }] });
        assert_eq!(c.progetti.unwrap()[0], ProgettoApp { nome: "alfa".into(), cartella: "/p/alfa".into(), descrizione: "d".into(), sessione: Some(4) });
        let c = s.applica(Evento::ModelliLocali {
            modelli: vec![protocollo::ModelloLocale { id: "m1".into(), nome: "Qwen".into(), quant: None, caricato: true, contesto: None }],
            errore: None,
            profili: vec![protocollo::ProfiloInfo { nome: "Codex".into(), tipo: "codex".into(), descrizione: "x".into() }],
            predefinito: "Codex".into(),
        });
        let p = c.profili.unwrap();
        assert_eq!((p.predefinito.as_str(), p.profili[0].tipo.as_str(), p.modelli[0].caricato), ("Codex", "codex", true));
    }

    #[test]
    fn coordinatore_modo() {
        let mut s = StatoApp::default();
        let c = s.applica(Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: true, id: Some(9) });
        assert!(c.coordinatore);
        assert_eq!(s.coordinatore(), CoordinatoreApp { modo: "codex".into(), voce: true, id: Some(9) });
    }

    #[test]
    fn ferme_sopravvivono_al_ricollegamento() {
        let mut s = StatoApp::default();
        s.ferma(3, true);
        s.ferma(4, true);
        s.ferma(4, false);
        s.azzera();
        assert_eq!(s.ferme(), vec![3]);
        s.applica(Evento::Uscita { id: 3 });
        assert!(s.ferme().is_empty());
    }

    #[test]
    fn lucchetto_visibile_senza_perdere_lo_stato() {
        let mut s = StatoApp::default();
        let mut i = info(1, "api", Sintesi::AspettaTe);
        i.sola_lettura = true;
        s.applica(Evento::Sessioni { sessioni: vec![i.clone()] });
        let v = s.sessioni();
        assert_eq!(v[0].nome, "api (sola lettura)");
        assert_eq!(v[0].sintesi, "aspetta_te");
        s.ferma(1, true);
        s.guarda(1);
        i.sola_lettura = false;
        let c = s.applica(Evento::Aperta { info: i });
        assert!(c.sessioni && c.schermo);
        assert_eq!(c.rimanda, vec![protocollo::Richiesta::Ferma { id: 1, ferma: true }, protocollo::Richiesta::Schermo { id: 1 }]);
        assert_eq!(s.sessioni()[0].nome, "api");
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
        // Ha finito il turno chiedendo qualcosa nel testo: per il telefono aspetta l'utente.
        s.applica(Evento::Stato { id: 1, sintesi: Sintesi::AspettaPrompt });
        assert_eq!(s.sessioni().iter().find(|x| x.id == 1).unwrap().sintesi, "aspetta_prompt");
        s.applica(Evento::Scheda { id: 1, scheda: protocollo::Scheda { aspetta: "Procedo?".into(), ..Default::default() } });
        assert_eq!(s.sessioni().iter().find(|x| x.id == 1).unwrap().sintesi, "aspetta_te");
        s.applica(Evento::Scheda { id: 2, scheda: protocollo::Scheda { compito: "c".into(), attivita: "a".into(), tag: vec!["t".into()], ..Default::default() } });
        s.applica(Evento::Misure { id: 2, agenti: 2, cpu: 12.5, memoria_mb: 300, docker: false });
        s.applica(Evento::Pila { id: 2, in_pila: true });
        let alfa = s.sessioni().into_iter().find(|x| x.id == 2).unwrap();
        assert_eq!((alfa.compito.as_str(), alfa.agenti, alfa.memoria_mb, alfa.in_pila, alfa.tag.len()), ("c", 2, 300, true, 1));
        assert_eq!(s.sessioni().iter().find(|x| x.id == 4).unwrap().tipo, "codex");
        assert_eq!(s.sessioni()[0].tipo, "coordinatore");
    }
}
