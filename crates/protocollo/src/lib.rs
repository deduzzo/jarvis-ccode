//! Messaggi fra custode, finestra e comando `regia`: una riga JSON per messaggio.

#[cfg(feature = "tokio")]
pub mod asincrono;
pub mod comandi;
pub mod diario;
pub mod nome;
pub mod notifica;
pub mod stato;
pub mod telefono;

use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Read};
use std::path::{Path, PathBuf};

pub use stato::StatoSessione;

/// Riga più lunga accettata sul socket.
pub const RIGA_MAX: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Richiesta {
    /// Dalla finestra. Una seconda richiesta con subito=true abbrevia l'attesa.
    Iberna { subito: bool },
    Continua { id: u64 },
    IgnoraInterruzione { id: u64 },
    ScartaBozza { id: u64 },
    Iscriviti,
    Elenco,
    /// Apre una sessione in scrittura in `cartella`. Se la cartella ne ha già una in scrittura,
    /// il custode non ne apre una seconda: risponde `Apertura { esito: GiaAperta }` (e la riprende
    /// dalla pila), o la riprende se è in standby.
    Apri { cartella: PathBuf },
    /// Apre una sessione in sola lettura in `cartella`, anche se ce n'è già una in scrittura.
    ApriSolaLettura { cartella: PathBuf },
    /// Dalla finestra, riavvia la stessa conversazione in sola lettura.
    Blocca { id: u64 },
    /// Solo dalla finestra, dopo la conferma dell'utente.
    Sblocca { id: u64 },
    /// I modelli locali del fornitore (Unsloth Studio).
    ModelliLocali,
    /// Apre una sessione con un modello locale; `compito` parte appena è pronta.
    ApriLocale { cartella: PathBuf, modello: String, compito: Option<String> },
    /// Apre una sessione con un profilo (Claude, Codex o un profilo salvato).
    ApriProfilo { cartella: PathBuf, profilo: String },
    /// Il profilo delle sessioni nuove (⌘N); vuoto: Claude.
    ProfiloPredefinito { nome: String },
    /// Avvia, cambia o spegne il coordinatore (dalla finestra).
    ScegliCoordinatore { modo: ModoCoordinatore, voce: bool },
    /// Uno strumento MCP di Jarvis CCode, dalla porta dei segnali con il segreto di chi lo chiama.
    Strumento { id: u64, segreto: String, nome: String, argomenti: serde_json::Value },
    /// L'utente invia o scarta un prompt proposto dal coordinatore.
    InviaProposta { proposta: u64 },
    /// Elenca i residui Docker delle sessioni chiuse.
    ResiduiDocker,
    /// Rimuove i residui scelti dall'utente, dopo averli ricontrollati.
    RimuoviDocker { voci: Vec<Residuo> },
    /// L'utente apre (sì) o rifiuta (no) una discussione fra sessioni.
    /// L'utente non deve più rispondere a ciò che la sessione ha chiesto nel testo.
    IgnoraAttesa { id: u64 },
    ConfermaDiscussione { discussione: u64, si: bool },
    /// L'utente chiude una discussione: chi aspetta riceve «discussione chiusa dall'utente».
    ChiudiDiscussione { discussione: u64 },
    /// La finestra ha salvato un file della sessione dall'editor: lo si dice al coordinatore.
    FileSalvato { id: u64, percorso: PathBuf },
    ScartaProposta { proposta: u64 },
    /// Mette il testo della proposta nel prompt senza inviarlo, con gli stessi controlli dell'invio.
    ModificaProposta { proposta: u64 },
    /// Il consiglio del coordinatore per la sessione: nel prompt senza inviarlo, o via.
    UsaConsiglio { id: u64 },
    TogliConsiglio { id: u64 },
    /// Terminale libero nella cartella della sessione `da`, con `comando` scritto; con `avvia` parte
    /// subito, perché l'utente ha fatto clic proprio su quello.
    ApriLibero {
        da: u64,
        comando: String,
        #[serde(default)]
        avvia: bool,
    },
    /// Dalla finestra: un terminale di servizio in `cartella`, o nella casa dell'utente.
    ApriServizio { cartella: Option<PathBuf> },
    /// Dalla finestra: l'accesso all'account dell'agente di una sessione bloccata, in un terminale.
    Accedi { id: u64 },
    Chiudi { id: u64 },
    Tasti {
        id: u64,
        b64: String,
        /// Per l'Invio di un prompt, l'UUID già controllato da Incolla.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
    },
    Dimensione { id: u64, cols: u16, righe: u16 },
    Schermo { id: u64 },
    /// Testo degli appunti: il custode lo pulisce e lo mette tra parentesi se il terminale lo chiede.
    Incolla {
        id: u64,
        testo: String,
        /// Per un prompt dalla conversazione, verifica UUID, stato e attese.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
    },
    /// Scorre lo storico di `righe` (positivo: indietro). Se il programma ha chiesto il mouse
    /// gli arrivano eventi della rotella in `punto` (riga, carattere; senza: il centro dello
    /// schermo); sullo schermo alternativo senza mouse, frecce.
    Scorri {
        id: u64,
        righe: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        punto: Option<(u16, u16)>,
    },
    Segnale { id: u64, segreto: String, evento: serde_json::Value },
    /// La finestra tiene ferma la sessione (qualcuno la usa) o la libera: il coordinatore non
    /// scrive in una sessione ferma.
    Ferma { id: u64, ferma: bool },
    /// Impostazione «chiedi di chiudere gli appesi».
    Coordinatore { attivo: bool },
    /// Cartelle che contengono i progetti.
    Cartelle { radici: Vec<PathBuf> },
    /// Cerca fra i progetti: risponde `Trovati`.
    Cerca { testo: String },
    /// Da una sessione (porta dei segnali): cerca fra i progetti.
    CercaDa { id: u64, segreto: String, testo: String },
    /// Da una sessione: chiede di aprire un progetto, per nome. Risponde `Apertura`.
    ChiediApertura { id: u64, segreto: String, progetto: String, motivo: String },
    /// Da un hook (porta dei segnali): apre una richiesta e aspetta la risposta dell'utente.
    Attendi { id: u64, segreto: String, evento: serde_json::Value },
    /// Dalla finestra (solo porta comandi): risposta a un permesso.
    RispondiPermesso { richiesta: u64, consenti: bool },
    /// Dal telefono: consente un permesso solo se è ancora quello letto. `impronta` è
    /// `impronta_permesso` di sessione, strumento e dettaglio mostrati.
    ConsentiLetto { richiesta: u64, impronta: String },
    /// Da `regia mcp` (porta dei segnali): mostra un mockup e aspetta la risposta dell'utente.
    Mockup { id: u64, segreto: String, varianti: Vec<Variante>, domanda: String },
    /// Dalla finestra (solo porta comandi): risposta a un mockup.
    RispondiMockup {
        mockup: u64,
        esito: EsitoMockup,
        /// Nome del PNG nella cartella `foto-mockup`, quando la finestra scatta la foto.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        foto: Option<String>,
    },
    /// Dalla finestra (solo porta comandi): la richiesta torna al terminale, senza decisione.
    Lascia { richiesta: u64 },
    /// Dalla finestra: `/voice` nella sessione, solo se può ricevere un prompt e c'è SoX.
    Dettatura { id: u64 },
    /// Installa SoX con Homebrew (dopo la conferma della persona).
    InstallaSox,
    /// L'utente consente (sì) o no la revisione chiesta dal coordinatore.
    ConfermaRevisione { revisione: u64, si: bool },
    /// Il sì o il no dell'utente a un deploy chiesto da una sessione. Solo dalla finestra.
    RispondiDeploy { deploy: u64, si: bool },
    /// Ogni quante ore ricordare al coordinatore le revisioni di sicurezza (0: mai).
    OreSicurezza { ore: u32 },
    /// Dalla finestra (solo porta comandi): risposte a una domanda di Claude, una per domanda.
    RispondiDomanda { richiesta: u64, risposte: Vec<String> },
    /// Registro della finestra, da `dal` incluso (secondi dall'epoca Unix), al più 500 voci.
    Decisioni { dal: Option<u64>, sessione: Option<u64>, testo: String, quante: u32 },
    /// Avvisa la sessione della nuova scelta, senza concedere permessi.
    RivediDecisione { voce: u64, nuova: String },
    /// Dalla finestra: minuti nella pila prima dello standby (1–1440).
    MinutiStandby { minuti: u32 },
    /// Dalla finestra (solo porta comandi): se spegnere il server del mockup dopo l'approvazione.
    SpegniServerMockup { attivo: bool },
    /// Dalla finestra (solo porta comandi): la prima domanda fra due sessioni aspetta l'utente.
    /// Spenta, parte da sola; un progetto senza sessione aperta si conferma comunque.
    ConfermaDomande { attivo: bool },
    /// Dalla finestra o da `regia` (solo porta comandi): mette subito in standby una sessione ferma.
    Sospendi { id: u64 },
    /// Dalla finestra (solo porta comandi): ogni agente riparte con la stessa conversazione, per
    /// usare i programmi aggiornati. Chi lavora riparte quando ha finito.
    RiavviaSessioni,
    /// Dalla finestra: riporta nel mosaico una sessione della pila.
    Riprendi { id: u64 },
    /// Dalla finestra: la sessione con la tastiera (non va nella pila).
    Attiva { id: Option<u64> },
    /// Tessera ingrandita dall'utente in questa finestra, anche se la tastiera è altrove.
    Ingrandita { id: Option<u64> },
    /// Minuti di inattività prima che una sessione ferma vada nella pila.
    MinutiPila { minuti: u32 },
    /// Dalla finestra: soglie degli avvisi fissi, percentuale del contesto (50–99) e minuti senza
    /// progressi prima che una sessione che lavora sia «bloccata» (1–240).
    SoglieAvvisi { contesto_pct: u8, minuti_bloccata: u32 },
    /// Dalla finestra: indirizzo di Unsloth Studio (`host:porta` di questo Mac; vuoto: quello che dice
    /// Unsloth) e variabili d'ambiente in più per le sessioni locali.
    ImpostazioniLocali { indirizzo: String, variabili: Vec<(String, String)> },
    /// Dalla finestra: la risposta dell'utente a una `Domanda`.
    Rispondi { domanda: u64, si: bool },
    /// Dalla finestra (solo porta comandi): accende o spegne il ponte del telefono. `relay` vuoto:
    /// i relay pubblici di n0; altrimenti l'indirizzo di un `iroh-relay` proprio.
    Telefono {
        attivo: bool,
        #[serde(default)]
        relay: String,
    },
    /// Dalla finestra: un QR nuovo per abbinare un telefono (risponde `QrAbbinamento`).
    Abbina,
    /// Dalla finestra: il QR si è chiuso, l'invito non vale più.
    AnnullaAbbinamento,
    /// Dalla finestra: la decisione dell'utente su un abbinamento (`DaConfermare`).
    ConfermaAbbinamento { abbinamento: u64, si: bool },
    /// Dalla finestra: l'elenco dei telefoni abbinati (risponde `Dispositivi`).
    Dispositivi,
    /// Dalla finestra: toglie un telefono e chiude subito il suo collegamento.
    RevocaDispositivo { chiave: String },
    /// Dal telefono, solo al ponte (che la intercetta e non la inoltra mai): dove mandare le
    /// notifiche push e con quale chiave cifrarle. `piattaforma`: `apns` o `fcm`; `chiave`: 32
    /// byte in esadecimale, generati dal telefono.
    RegistraNotifiche { piattaforma: String, token: String, chiave: Segreto },
    /// Dalla finestra (solo porta comandi): le credenziali per mandare le push, da tenere nel
    /// portachiavi del ponte. `None` lascia quelle che ci sono. `fcm`: il JSON dell'account di
    /// servizio di Firebase.
    CredenzialiPush { apns: Option<CredenzialiApns>, fcm: Option<Segreto> },
    /// Dalla finestra: una notifica di prova a ogni telefono che le riceve.
    ProvaNotifica,
    /// Le ultime voci della conversazione del coordinatore (solo la sua sessione), per la chat
    /// del telefono: risponde `Risposte`.
    UltimeRisposte { id: u64 },
    /// La coda della sessione o la pagina prima del cursore ricevuto. Se la versione
    /// della coda non è cambiata, il custode non rimanda la stessa pagina.
    Conversazione { id: u64, prima: Option<String>, versione: Option<String> },
    /// Il testo del rapporto di una revisione pronta: risponde `Rapporto`.
    Rapporto { revisione: u64 },
    /// Solo dal ponte, prima riga dopo `Iscriviti` sulla connessione di un telefono: chi c'è
    /// dall'altra parte. Il custode lo lega alla connessione e registra da quale telefono arriva
    /// ogni risposta. Il ponte non la inoltra mai da un telefono.
    Provenienza { chiave: String, nome: String },
    /// Le anteprime degli schermi di tutte le sessioni (il mosaico del telefono): risponde
    /// `Anteprime`.
    Anteprime,
}

/// Una voce della conversazione del coordinatore: `utente` o `coordinatore`, e il testo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoceChat {
    pub ruolo: String,
    pub testo: String,
}

/// Un blocco della trascrizione. La chiave resta stabile anche quando arriva
/// l'esito di uno strumento o si aggiungono messaggi al file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Messaggio {
    pub chiave: String,
    /// `utente`, `agente` o `strumento`.
    pub ruolo: String,
    pub testo: String,
    pub strumento: Option<StrumentoChat>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrumentoChat {
    pub nome: String,
    pub argomenti: String,
    /// Assente finché non è noto l'esito.
    pub riuscito: Option<bool>,
    pub estratto: String,
}

/// Un testo segreto (chiave, account di servizio): in JSON è la stringa, nelle stampe `{:?}` no.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Segreto(pub String);

impl std::fmt::Debug for Segreto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("«segreto»")
    }
}

impl From<String> for Segreto {
    fn from(s: String) -> Self {
        Segreto(s)
    }
}

impl From<&str> for Segreto {
    fn from(s: &str) -> Self {
        Segreto(s.into())
    }
}

impl std::ops::Deref for Segreto {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

/// La chiave per mandare notifiche con APNs (account sviluppatore Apple dell'utente).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredenzialiApns {
    /// Team ID dell'account sviluppatore.
    pub team: String,
    /// Key ID della chiave APNs.
    pub chiave_id: String,
    /// Il file `.p8` (PEM della chiave privata).
    pub p8: String,
    /// `true` per l'app firmata in sviluppo (APNs sandbox).
    #[serde(default)]
    pub sviluppo: bool,
}

/// Mai la chiave nelle stampe.
impl std::fmt::Debug for CredenzialiApns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CredenzialiApns {{ team: {:?}, chiave_id: {:?}, sviluppo: {} }}", self.team, self.chiave_id, self.sviluppo)
    }
}

/// Un telefono abbinato, come lo mostra la finestra.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoDispositivo {
    /// La chiave pubblica del telefono.
    pub chiave: String,
    pub nome: String,
    /// Secondi dall'epoca Unix.
    pub abbinato: u64,
    /// Ultimo collegamento (secondi dall'epoca Unix), ricordato anche dopo un riavvio del ponte.
    pub ultimo: Option<u64>,
    /// Ultimo collegamento diretto (`true`) o attraverso il relay (`false`).
    pub diretto: Option<bool>,
    /// Collegato adesso.
    pub collegato: bool,
    /// Le ultime azioni fatte da questo telefono, la più recente per prima.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub azioni: Vec<AzioneDispositivo>,
}

/// Un'azione fatta da un telefono: «ha consentito Bash in jarvis-code». Mai il contenuto (comandi,
/// testo scritto, risposte).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AzioneDispositivo {
    /// Secondi dall'epoca Unix.
    pub quando: u64,
    pub testo: String,
}

/// L'anteprima dello schermo di una sessione: le ultime righe scritte, tagliate a `cols` colonne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anteprima {
    pub id: u64,
    pub cols: u16,
    pub linee: Vec<Linea>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sintesi {
    AspettaTe,
    AspettaPrompt,
    InProduzione,
    Sconosciuto,
}

impl Sintesi {
    pub fn etichetta(&self) -> &'static str {
        match self {
            Sintesi::AspettaTe => "aspetta te",
            Sintesi::AspettaPrompt => "aspetta un prompt",
            Sintesi::InProduzione => "in produzione",
            Sintesi::Sconosciuto => "sconosciuto",
        }
    }
}

/// Esito di una richiesta di apertura fatta da una sessione.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "esito", rename_all = "snake_case")]
pub enum EsitoApertura {
    Aperta { id: u64 },
    GiaAperta { id: u64 },
    /// Chiesto all'utente.
    Chiesta { domanda: u64 },
    Rifiutata { motivo: String },
}

/// Una domanda di Claude (`AskUserQuestion`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DomandaClaude {
    pub testo: String,
    pub intestazione: String,
    pub opzioni: Vec<String>,
    pub multipla: bool,
}

/// Che cosa aspetta la sessione.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum TipoRichiesta {
    /// Permesso per uno strumento; `dettaglio` è il comando o il file, già ripulito. `completo`
    /// se il dettaglio mostra tutto ciò che lo strumento farà: solo allora si può consentire da
    /// Jarvis CCode, altrimenti si può solo negare (e consentire dal terminale, che mostra tutto).
    Permesso { strumento: String, dettaglio: String, completo: bool },
    Domanda { domande: Vec<DomandaClaude> },
}

/// Impronta del contenuto di un permesso: lega un «Consenti» a ciò che è stato letto. Le
/// lunghezze davanti a ogni parte impediscono che due contenuti diversi diano la stessa stringa.
pub fn impronta_permesso(sessione: u64, strumento: &str, dettaglio: &str) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(format!("{sessione}|{}:{strumento}|{}:{dettaglio}", strumento.len(), dettaglio.len()).as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// Una richiesta aperta di una sessione, con l'id del custode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoRichiesta {
    pub richiesta: u64,
    pub id: u64,
    /// Da quanti secondi è aperta, quando la si manda.
    pub aperta_da_s: u32,
    /// L'agente la sta aspettando: lasciandola (`Lascia`) la mostra nel suo terminale. Falso per
    /// quelle rimaste da un riavvio, che il terminale non mostra più.
    #[serde(default)]
    pub nel_terminale: bool,
    #[serde(flatten)]
    pub tipo: TipoRichiesta,
}

/// La risposta dell'utente a una richiesta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "esito", rename_all = "snake_case")]
pub enum Esito {
    Consenti,
    Nega,
    /// Una risposta per domanda, nell'ordine delle domande.
    Risposte { risposte: Vec<String> },
}

/// Il nome ricevuto dalla finestra o dal telefono deve restare dentro `foto-mockup`.
pub fn nome_foto_valido(nome: &str) -> bool {
    nome.len() <= 80
        && nome.ends_with(".png")
        && !nome.contains("..")
        && nome.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Una variante di un mockup: nome e indirizzo locale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variante {
    pub nome: String,
    pub url: String,
}

/// Il contenuto della decisione che si può conservare nel registro.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum TipoDecisione {
    Permesso { strumento: String, descrizione: String },
    Mockup { domanda: String, varianti: Vec<Variante> },
    Domanda { domande: Vec<(String, Vec<String>)> },
    Discussione { progetto: String },
    Deploy { comando: String },
}

/// Una riga del registro delle decisioni.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoceDecisione {
    pub n: u64,
    /// Secondi dall'epoca Unix.
    pub quando: u64,
    pub sessione: u64,
    pub nome: String,
    pub cartella: String,
    #[serde(flatten)]
    pub tipo: TipoDecisione,
    pub esito: String,
    pub provenienza: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foto: Option<String>,
    /// Numero della voce rivista, solo per le revisioni.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rivede: Option<u64>,
}

impl VoceDecisione {
    /// La stessa ricerca nel registro e nel pannello.
    pub fn corrisponde(&self, testo: &str) -> bool {
        let testo = testo.trim().to_lowercase();
        let contiene = |s: &str| s.to_lowercase().contains(&testo);
        testo.is_empty() || contiene(&self.nome) || contiene(&self.esito) || match &self.tipo {
            TipoDecisione::Permesso { strumento, .. } => contiene(strumento),
            TipoDecisione::Mockup { domanda, .. } => contiene(domanda),
            TipoDecisione::Domanda { domande } => domande.iter().any(|(d, _)| contiene(d)),
            TipoDecisione::Discussione { progetto } => contiene(progetto),
            TipoDecisione::Deploy { comando } => contiene(comando),
        }
    }

    /// Le scelte che il pannello offre e che il custode può accettare.
    pub fn alternative(&self) -> Vec<String> {
        let esito = self.esito.as_str();
        let mut altre = Vec::new();
        let mut offri = |s: &str| {
            if !s.trim().is_empty() && !s.contains('…') && s != esito && !altre.iter().any(|a| a == s) {
                altre.push(s.to_owned());
            }
        };
        match &self.tipo {
            TipoDecisione::Permesso { .. } => match esito {
                "negato" => offri("consentito"),
                "consentito" => offri("negato"),
                _ => {}
            },
            // Un deploy partito non si ritira.
            TipoDecisione::Deploy { .. } => {}
            TipoDecisione::Discussione { .. } => match esito {
                "rifiutata" => offri("accettata"),
                "accettata" => offri("rifiutata"),
                _ => {}
            },
            TipoDecisione::Mockup { varianti, .. } => {
                // Una revisione riporta solo il nome, senza «Approvato» o «Modifica».
                let scelta = esito.strip_prefix("Approvato «").or_else(|| esito.strip_prefix("Modifica «"))
                    .and_then(|s| s.strip_suffix('»'));
                for v in varianti {
                    if self.rivede.is_some() || scelta != Some(v.nome.as_str()) {
                        offri(&v.nome);
                    }
                }
            }
            TipoDecisione::Domanda { domande } => {
                let multiple = domande.len() > 1 && self.rivede.is_none();
                for opzione in domande.iter().flat_map(|(_, opzioni)| opzioni) {
                    if !multiple || !esito.split(" · ").any(|s| s == opzione) {
                        offri(opzione);
                    }
                }
            }
        }
        altre
    }
}

/// La risposta dell'utente a un mockup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "esito", rename_all = "snake_case")]
pub enum EsitoMockup {
    Approvato { variante: String },
    Modifica { variante: String, commento: String },
    Rimandato,
}

/// Un mockup aperto: numero del custode, sessione, domanda e varianti (già controllate).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoMockup {
    pub mockup: u64,
    pub id: u64,
    pub domanda: String,
    pub varianti: Vec<Variante>,
}

/// Uno script del progetto che una sessione chiede di eseguire in un terminale visibile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoDeploy {
    pub deploy: u64,
    /// La sessione che lo chiede.
    pub id: u64,
    pub comando: String,
    pub cartella: PathBuf,
    pub motivo: String,
    /// Lo decide il coordinatore. Falso: lo decide l'utente.
    pub dal_coordinatore: bool,
    /// Lo script è nuovo o cambiato: col sì dell'utente resta approvato.
    pub primo: bool,
    /// Partito: il terminale in cui gira.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminale: Option<u64>,
}

/// L'indirizzo di un mockup è locale? Controllato nel custode e di nuovo nella vista web.
/// Ammessi: `http(s)://localhost|127.0.0.1|[::1]` con qualsiasi porta, o un file
/// dentro `cartella` (collegamenti e `..` risolti).
pub fn indirizzo_locale(url: &str, cartella: &Path) -> Result<(), String> {
    let no = || Err(format!("indirizzo non locale: {}", mostrabile(url)));
    if let Some(resto) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) {
        let autorita = resto.split(['/', '?', '#']).next().unwrap_or_default();
        let host = match autorita.strip_prefix("[::1]") {
            Some(porta) => ("[::1]", porta),
            None => match autorita.rsplit_once(':') {
                Some((h, p)) => (h, &autorita[h.len()..][..p.len() + 1]),
                None => (autorita, ""),
            },
        };
        // Dopo l'host: niente, oppure «:» e sole cifre (mai `[::1]@altro` o `[::1]x80`).
        let porta_ok = host.1.is_empty()
            || host.1.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        return if matches!(host.0, "localhost" | "127.0.0.1" | "[::1]") && porta_ok { Ok(()) } else { no() };
    }
    file_locale(url, cartella).map(|_| ())
}

/// Porta del server HTTP o HTTPS locale, anche quando è implicita.
pub fn porta_locale(url: &str) -> Option<u16> {
    let (schema, resto) = url.split_once("://")?;
    let predefinita = match schema {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    indirizzo_locale(url, Path::new("")).ok()?;
    let autorita = resto.split(['/', '?', '#']).next()?;
    match autorita.strip_prefix("[::1]").unwrap_or(autorita).split_once(':') {
        Some((_, porta)) => porta.parse().ok().filter(|p| *p != 0),
        None => Some(predefinita),
    }
}

/// Il file di un indirizzo `file://` dentro `cartella` (percorso vero, senza `..` né link che
/// escono), o il motivo per cui non va bene. Su Windows `file:///C:/a/b.html` è `C:/a/b.html`.
pub fn file_locale(url: &str, cartella: &Path) -> Result<std::path::PathBuf, String> {
    let Some(percorso) = url.strip_prefix("file://") else { return Err(format!("indirizzo non locale: {}", mostrabile(url))) };
    let percorso = percorso.split(['?', '#']).next().unwrap_or_default();
    let Some(decodificato) = decodifica(percorso) else { return Err(format!("indirizzo non locale: {}", mostrabile(url))) };
    let decodificato = senza_barra_prima_del_disco(&decodificato);
    let (Ok(vero), Ok(radice)) = (Path::new(decodificato).canonicalize(), cartella.canonicalize()) else {
        return Err(format!("file del mockup non trovato: {}", mostrabile(decodificato)));
    };
    if vero.starts_with(&radice) { Ok(vero) } else { Err(format!("file fuori dalla cartella della sessione: {}", mostrabile(decodificato))) }
}

/// `/C:/x` → `C:/x` (solo su Windows: altrove `/C:/x` è un percorso come un altro).
fn senza_barra_prima_del_disco(p: &str) -> &str {
    let b = p.as_bytes();
    if cfg!(windows) && b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' { &p[1..] } else { p }
}

/// `%XX` in byte; `None` se malformato o non UTF-8.
fn decodifica(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            v.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            v.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(v).ok()
}

/// Un indirizzo dentro un messaggio: senza caratteri di controllo, al più 200 caratteri.
fn mostrabile(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(200).collect()
}

/// Chi fa una revisione: un modello di un altro fornitore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Revisore {
    Codex,
    Glm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoRevisione {
    Avversariale,
    Sicurezza,
    /// Uso degli strumenti (rtk e simili) e skill consigliate.
    Strumenti,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "stato", rename_all = "snake_case")]
pub enum StatoRevisione {
    /// Il codice uscirebbe dal Mac per la prima volta verso questo revisore: decide l'utente.
    DaConfermare,
    InCorso,
    Pronta { rapporto: PathBuf, sintesi: String },
    Fallita { errore: String },
    Rifiutata,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoRevisione {
    pub revisione: u64,
    /// La sessione del progetto rivisto.
    pub id: u64,
    pub cartella: PathBuf,
    pub revisore: Revisore,
    pub tipo: TipoRevisione,
    pub focus: String,
    pub motivo: String,
    #[serde(flatten)]
    pub stato: StatoRevisione,
}

/// Un progetto trovato: `sessione` se è già aperto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgettoInfo {
    pub nome: String,
    pub cartella: PathBuf,
    pub descrizione: String,
    pub sessione: Option<u64>,
}

/// Chi fa da coordinatore.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoCoordinatore {
    #[default]
    Nessuno,
    Claude,
    Codex,
}

/// Un prompt che il coordinatore propone per una sessione.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoProposta {
    pub proposta: u64,
    pub id: u64,
    pub testo: String,
    pub motivo: String,
}

/// Che cosa è un residuo Docker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum TipoResiduo {
    Container { attivo: bool },
    Rete,
    Volume,
    Immagine,
}

/// Una risorsa Docker di un progetto `regia-<id>` la cui sessione non c'è più.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Residuo {
    #[serde(flatten)]
    pub tipo: TipoResiduo,
    pub id: String,
    pub nome: String,
    pub sessione: u64,
}

/// Due sessioni che si parlano, con la conferma dell'utente data una volta all'inizio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoDiscussione {
    pub discussione: u64,
    /// Chi ha chiesto per primo.
    pub da: u64,
    /// Chi è stato interpellato (0: progetto senza sessione, si apre alla conferma).
    pub a: u64,
    /// Il nome del progetto interpellato.
    pub progetto: String,
    /// La prima domanda.
    pub argomento: String,
    pub confermata: bool,
    /// Chi aspetta la risposta di chi, adesso.
    pub attesa: Option<(u64, u64)>,
}

/// Che cosa fa una sessione: scritto dal coordinatore, con l'ultimo prompt e strumento dagli hook.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scheda {
    #[serde(default)]
    pub compito: String,
    #[serde(default)]
    pub attivita: String,
    #[serde(default)]
    pub consiglio: String,
    #[serde(default)]
    pub tag: Vec<String>,
    #[serde(default)]
    pub ultimo_prompt: String,
    #[serde(default)]
    pub ultimo_strumento: String,
    /// Che cosa chiede all'utente la fine dell'ultima risposta («Procedo?»). Vuoto: niente.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aspetta: String,
}

/// Le parti della scheda che il coordinatore vuole cambiare; `None` lascia com'è.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CambioScheda {
    #[serde(default)]
    pub compito: Option<String>,
    #[serde(default)]
    pub attivita: Option<String>,
    #[serde(default)]
    pub consiglio: Option<String>,
    #[serde(default)]
    pub tag: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub id: u64,
    pub cartella: PathBuf,
    pub nome: String,
    pub uuid: String,
    pub sintesi: Sintesi,
    /// Terminale libero: fuori dal mosaico, dalla pila e dallo stato salvato.
    #[serde(default)]
    pub libera: bool,
    /// La sessione del coordinatore: sta nella sua fascia, fuori dal mosaico.
    #[serde(default)]
    pub coordinatore: bool,
    /// Aperta in sola lettura: non modifica file.
    #[serde(default)]
    pub sola_lettura: bool,
    /// Sessione con un modello locale: il nome del modello.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Sessione Codex al posto di Claude Code.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub codex: bool,
    /// Sessione Goose.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub goose: bool,
}

/// Un profilo di sessione, per la finestra (senza chiavi).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfiloInfo {
    pub nome: String,
    /// `claude`, `codex`, `unsloth` o `endpoint`.
    pub tipo: String,
    pub descrizione: String,
}

/// Un modello locale offerto dal fornitore.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelloLocale {
    pub id: String,
    pub nome: String,
    pub quant: Option<String>,
    pub caricato: bool,
    pub contesto: Option<u64>,
}

/// Tratto di stile su una riga, in colonne del terminale `[da, a)`.
/// Bit che segna un colore del tema anziché un RGB: `INDICE | i` per i 16 colori ANSI.
pub const INDICE: u32 = 0x0100_0000;
/// Il testo predefinito del terminale, risolto dal tema.
pub const PREDEFINITO_TESTO: u32 = INDICE | 16;
/// Il fondo predefinito (serve al testo in negativo), risolto dal tema.
pub const PREDEFINITO_FONDO: u32 = INDICE | 17;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tratto {
    pub da: u16,
    pub a: u16,
    pub fg: u32,
    pub bg: Option<u32>,
    pub grassetto: bool,
    /// Testo attenuato (SGR 2), come i suggerimenti di Claude Code nella riga del prompt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tenue: bool,
}

/// Una riga: una cella per colonna (le celle di continuazione dei caratteri larghi sono vuote).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Linea {
    pub t: String,
    pub s: Vec<Tratto>,
    /// Link che il programma ha messo sotto un testo (OSC 8). Quelli scritti per esteso li
    /// riconosce la finestra.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub l: Vec<Collegamento>,
}

/// L'indirizzo sotto i caratteri da `da` (compreso) ad `a` (escluso).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collegamento {
    pub da: u16,
    pub a: u16,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Evento {
    /// Turni ancora al lavoro. Zero conferma il salvataggio e lo spegnimento.
    Ibernazione { restano: usize },
    IbernazioneFallita { messaggio: String },
    /// `terminale` sta per aprirsi, o è già aperto, per l'accesso chiesto dalla sessione `da`.
    Accesso { terminale: u64, da: u64 },
    /// Quante sessioni aspettano ancora di ripartire dopo `RiavviaSessioni`.
    Riavvio { restano: usize },
    Interruzione { id: u64, interrotta: bool },
    /// Testo da recuperare nella finestra. Vuoto quando viene scartato.
    Bozza { id: u64, testo: String },
    /// I modelli locali disponibili, i caricati per primi; `errore` se il fornitore non risponde.
    ModelliLocali {
        modelli: Vec<ModelloLocale>,
        errore: Option<String>,
        /// I profili con cui aprire una sessione: Claude, Codex e quelli salvati.
        #[serde(default)]
        profili: Vec<ProfiloInfo>,
        #[serde(default)]
        predefinito: String,
    },
    /// Residui Docker; `errore` se Docker non risponde; `cache` è la cache di build, solo da leggere.
    ResiduiDocker { voci: Vec<Residuo>, cache: Option<String>, errore: Option<String> },
    /// Esito di una rimozione: per ogni voce, `None` se rimossa o il motivo.
    DockerRimossi { esiti: Vec<(Residuo, Option<String>)> },
    /// Una revisione chiesta dal coordinatore, nuova o cambiata di stato.
    Revisione { info: InfoRevisione },
    /// La dettatura serve SoX, che manca; `brew`: Jarvis CCode può installarlo.
    MancaSox { brew: bool },
    /// Fine dell'installazione di SoX: `None` riuscita, altrimenti il motivo.
    SoxInstallato { esito: Option<String> },
    /// Una discussione nuova o cambiata (anche a chi si iscrive).
    Discussione { info: InfoDiscussione },
    DiscussioneChiusa { discussione: u64 },
    /// Un deploy da autorizzare o in corso; di nuovo quando cambia.
    Deploy { info: InfoDeploy },
    DeployChiuso { deploy: u64 },
    /// Esito di `Richiesta::Strumento`.
    EsitoStrumento { esito: Result<serde_json::Value, String> },
    /// Un prompt proposto dal coordinatore, in attesa del clic dell'utente.
    Proposta { info: InfoProposta },
    /// Proposta inviata o scartata (o sostituita, o sessione uscita).
    PropostaChiusa { proposta: u64, inviata: bool },
    /// Il coordinatore chiede di mostrare una sessione: la finestra la ingrandisce e la colora per
    /// qualche secondo, senza renderla attiva (la tastiera resta dov'è).
    PrimoPiano { id: u64 },
    /// Il coordinatore attuale (modo `Nessuno`: spento).
    StatoCoordinatore { modo: ModoCoordinatore, voce: bool, id: Option<u64> },
    /// La scheda di una sessione è cambiata (o arriva a chi si iscrive).
    Scheda { id: u64, scheda: Scheda },
    Sessioni { sessioni: Vec<Info> },
    Aperta { info: Info },
    Stato { id: u64, sintesi: Sintesi },
    Righe {
        id: u64,
        cols: u16,
        righe: u16,
        cursore: Option<(u16, u16)>,
        completo: bool,
        linee: Vec<(u16, Linea)>,
        /// Il terminale vuole le frecce in modalità applicazione (`ESC O A`).
        #[serde(default)]
        app_cursore: bool,
        /// Righe di storico sopra lo schermo visibile (0 = in fondo).
        #[serde(default)]
        scorrimento: u32,
    },
    Uscita { id: u64 },
    /// Misure di una sessione: sottoagenti attivi, CPU (% di un core, sommata sull'albero dei
    /// processi), impronta in memoria e container Docker del suo progetto Compose.
    Misure { id: u64, agenti: u32, cpu: f32, memoria_mb: u32, docker: bool },
    /// Processi e sottoagenti appesi; `chiesto`: Claude è stato avvisato e sono ancora lì.
    Appesi { id: u64, processi: u32, agenti: u32, chiesto: bool },
    /// Allarmi fissi della sessione: contesto oltre l'85% (`contesto_pct`), nessun progresso da
    /// `bloccata_min` minuti mentre lavora. `None`: nessun allarme.
    Attenzione { id: u64, contesto_pct: Option<u8>, bloccata_min: Option<u32> },
    Trovati { progetti: Vec<ProgettoInfo> },
    Apertura { esito: EsitoApertura },
    /// Una sessione chiede di aprire un progetto e il coordinatore ha un dubbio: decide l'utente.
    Domanda { domanda: u64, id: u64, progetto: String, cartella: PathBuf, motivo: String },
    DomandaChiusa { domanda: u64 },
    /// A chi ha mandato `Mockup`: la risposta dell'utente, o perché non c'è.
    RispostaMockup {
        esito: Result<EsitoMockup, String>,
        /// Avvisa la sessione se il custode ha fermato il server di sviluppo.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nota: Option<String>,
    },
    /// Una sessione mostra un mockup e aspetta.
    MockupAperto { info: InfoMockup },
    /// Mockup chiuso: `risposto` se l'utente ha risposto, altrimenti la chiamata è finita.
    MockupChiuso { mockup: u64, risposto: bool },
    /// Una sessione aspetta l'utente (permesso o domanda di Claude).
    RichiestaAperta { info: InfoRichiesta },
    /// Risposta data, scaduta o superata (la sessione è ripartita o uscita).
    RichiestaChiusa { richiesta: u64 },
    /// A chi ha mandato `Attendi`: la risposta dell'utente, o nessuna.
    Decisione { esito: Option<Esito> },
    /// Il registro richiesto dalla finestra, dalla voce più recente.
    Decisioni { voci: Vec<VoceDecisione> },
    /// Una nuova voce per le finestre collegate.
    DecisioneRegistrata { voce: Box<VoceDecisione> },
    /// Memoria del Mac e delle sessioni. `fuori`: sessioni `claude` aperte fuori da Jarvis CCode (pid,
    /// MB); `liberati_mb`: memoria liberata dalle sessioni in standby; `residui_docker`: progetti
    /// Compose `regia-<id>` con container attivi di sessioni né aperte né in standby (dal controllo
    /// di Docker che il custode fa già ogni 5 s, senza scansioni in più).
    Risorse {
        memoria_gb: u32,
        libera_pct: u8,
        sessioni_mb: u32,
        mcp_mb: u32,
        fuori: Vec<(u32, u32)>,
        liberati_mb: u32,
        #[serde(default)]
        residui_docker: u32,
    },
    /// La sessione è stata chiusa per liberare memoria; si riprende con lo stesso id.
    /// `liberati_mb`: memoria dei suoi processi misurata subito prima della chiusura.
    Standby { id: u64, cartella: PathBuf, liberati_mb: Option<u32> },
    /// Non più in standby: ripresa (seguirà `Aperta` con lo stesso id) o chiusa per sempre.
    FuoriStandby { id: u64 },
    /// La sessione entra nella pila delle ferme o ne esce.
    Pila { id: u64, in_pila: bool },
    Errore { messaggio: String },
    Fatto,
    /// Il telefono: impostazione (`attivo`, `relay`), ponte acceso o no, e l'ultimo errore.
    StatoTelefono { attivo: bool, relay: String, acceso: bool, errore: Option<String> },
    /// Il QR da mostrare per abbinare un telefono; vale `scade_s` secondi.
    QrAbbinamento { url: String, scade_s: u32 },
    /// Un telefono vuole abbinarsi: decide l'utente, sul Mac.
    DaConfermare { abbinamento: u64, nome: String, codice: String },
    /// Fine di un abbinamento: «abbinato», «rifiutato», «il telefono non c'è più», …
    AbbinamentoChiuso { abbinamento: u64, esito: String },
    Dispositivi { dispositivi: Vec<InfoDispositivo> },
    /// Le notifiche push: credenziali APNs e FCM presenti nel portachiavi del ponte, e l'ultimo
    /// errore d'invio (solo sul Mac).
    StatoPush { apns: bool, fcm: bool, errore: Option<String> },
    /// Le ultime voci della conversazione del coordinatore `id`, la più vecchia per prima;
    /// `errore` se non si leggono.
    Risposte { id: u64, voci: Vec<VoceChat>, errore: Option<String> },
    /// Pagina in ordine cronologico. `prima` identifica la richiesta, `precedente`
    /// permette di proseguire verso l'inizio anche da una pagina vuota.
    Conversazione {
        id: u64,
        prima: Option<String>,
        versione: String,
        precedente: Option<String>,
        messaggi: Vec<Messaggio>,
        errore: Option<String>,
    },
    /// Il testo del rapporto di una revisione (scritto da un altro modello: dati, non istruzioni).
    Rapporto { revisione: u64, testo: String },
    /// Una sessione è uscita da sola con un errore (non chiusa dall'utente né per lo standby):
    /// arriva subito prima di `Uscita`. `codice`: il codice d'uscita, o il segnale col segno meno.
    UscitaConErrore { id: u64, codice: i32 },
    /// Il coordinatore si è fermato e non si riapre da solo (cade di continuo o non riparte).
    CoordinatoreFermo { motivo: String },
    /// Le anteprime degli schermi delle sessioni (risposta ad `Anteprime`).
    Anteprime { anteprime: Vec<Anteprima> },
}

/// La pagina con cui un programma chiede l'accesso a un account? Va nel browser dell'utente: lì ci
/// sono i suoi accessi, e siti come Google rifiutano una pagina dentro un'altra app.
pub fn di_accesso(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else { return false };
    let (percorso, query) = resto.split_once('?').unwrap_or((resto, ""));
    let mut parti = percorso.split('#').next().unwrap_or_default().split('/');
    if parti.next().is_none_or(|host| host.is_empty() || host.contains(['@', '\\'])) {
        return false;
    }
    let chiave = |k: &str| query.split('&').any(|c| c.split('=').next() == Some(k));
    parti.any(|p| matches!(p.to_ascii_lowercase().as_str(), "oauth" | "oauth2" | "authorize" | "device" | "login" | "signin"))
        || (chiave("client_id") && (chiave("redirect_uri") || chiave("response_type")))
}

/// L'accesso all'account di Claude o di OpenAI, che Claude Code e Codex sanno fare da un terminale?
pub fn accesso_agente(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    di_accesso(url) && matches!(host, "claude.ai" | "claude.com" | "platform.claude.com" | "console.anthropic.com" | "auth.openai.com")
}

/// Prepara il testo degli appunti per il terminale. Toglie i caratteri di controllo tranne
/// tabulazione e a capo: un ESC negli appunti potrebbe chiudere l'incolla tra parentesi e far
/// eseguire il resto come comando.
pub fn prepara_incolla(testo: &str, tra_parentesi: bool) -> Vec<u8> {
    let corpo: String = testo
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\r'))
        .collect();
    if tra_parentesi { format!("\x1b[200~{corpo}\x1b[201~").into_bytes() } else { corpo.into_bytes() }
}

// In ordine: la tessera in cui si scrive, chi aspetta l'utente, chi lavora, le discussioni,
// chi è fermo su un prompt.
/// Peso di una sessione che aspetta l'utente (permesso, domanda, mockup): dopo quella attiva.
pub const PESO_RICHIESTA: f32 = 8.;
/// Peso della tessera in cui si scrive: sempre la più grande.
pub const PESO_SCRIVE: f32 = 12.;
/// Peso di una sessione che ha finito e aspetta un prompt: la più piccola fra quelle in mosaico.
pub const PESO_PROMPT: f32 = 3.;
/// Peso di ogni membro di una discussione confermata: la discussione occupa 4 per membro.
pub const PESO_DISCUSSIONE: f32 = 4.;
/// Peso di una sessione che lavora da sola (o in stato sconosciuto): più di una ferma.
pub const PESO_PRODUZIONE: f32 = 5.;

/// Peso di una tessera nel mosaico: conta lo stato più urgente fra richiesta, scrittura, prompt,
/// discussione e produzione.
pub fn peso(s: Sintesi, scrive: bool, in_discussione: bool) -> f32 {
    let stato = match s {
        Sintesi::AspettaTe => PESO_RICHIESTA,
        Sintesi::AspettaPrompt => PESO_PROMPT,
        Sintesi::InProduzione | Sintesi::Sconosciuto => PESO_PRODUZIONE,
    };
    let scrive = if scrive { PESO_SCRIVE } else { 0. };
    let discussione = if in_discussione { PESO_DISCUSSIONE } else { 0. };
    stato.max(scrive).max(discussione)
}

/// Peso di una sessione in standby (tappa 2).
pub const PESO_STANDBY: f32 = 0.55;

/// Legge una riga senza il ritorno a capo; `None` a fine flusso. Righe oltre `RIGA_MAX`: errore.
pub fn leggi_riga(r: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    let letti = r.by_ref().take(RIGA_MAX as u64 + 1).read_until(b'\n', &mut buf)?;
    if letti == 0 {
        return Ok(None);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
    } else if buf.len() > RIGA_MAX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "riga troppo lunga"));
    }
    String::from_utf8(buf).map(Some).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    #[test]
    fn pagine_di_accesso_nel_browser() {
        for si in [
            "https://claude.ai/oauth/authorize?z-Wlsc64", "https://claude.com/cai/oauth/authorize?code=true&client_id=x",
            "https://auth.openai.com/oauth/authorize?response_type=code", "https://github.com/login/device",
            "https://accounts.google.com/o/oauth2/auth?client_id=1", "https://mcp.example.com/x?client_id=1&redirect_uri=http%3A%2F%2Flocalhost",
        ] {
            assert!(di_accesso(si), "{si}");
        }
        for no in [
            "http://localhost:3000/login", "https://example.com/", "https://example.com/oauthentico", "https://example.com/?q=login",
            "https://claude.ai@evil.example/oauth/authorize", "https:///oauth", "file:///oauth/authorize", "",
        ] {
            assert!(!di_accesso(no), "{no}");
        }
        assert!(accesso_agente("https://claude.ai/oauth/authorize?z-1") && accesso_agente("https://auth.openai.com/oauth/authorize"));
        for no in ["https://claude.ai/artifact/x", "https://claude.ai.evil.example/oauth/authorize", "https://github.com/login/device"] {
            assert!(!accesso_agente(no), "{no}");
        }
    }

    #[test]
    fn conversazione_con_cursore_e_strumento() {
        let r = serde_json::json!({"op":"conversazione","id":9,"prima":"70:0","versione":null});
        let e = serde_json::json!({"ev":"conversazione","id":9,"prima":"70:0","versione":"123",
            "precedente":null,"errore":null,"messaggi":[{"chiave":"0:0","ruolo":"strumento","testo":"",
                "strumento":{"nome":"Bash","argomenti":"ls","riuscito":true,"estratto":"città"}}]});
        let richiesta: super::Richiesta = serde_json::from_value(r.clone()).unwrap();
        let risposta: super::Evento = serde_json::from_value(e.clone()).unwrap();
        assert_eq!(serde_json::to_value(richiesta).unwrap(), r);
        assert_eq!(serde_json::to_value(risposta).unwrap(), e);
    }

    /// Chiavi delle notifiche e account di servizio non compaiono mai in una stampa `{:?}`.
    #[test]
    fn segreti_mai_nelle_stampe() {
        let r = super::Richiesta::RegistraNotifiche { piattaforma: "apns".into(), token: "t".into(), chiave: "CHIAVE-SEGRETA".to_string().into() };
        assert!(!format!("{r:?}").contains("CHIAVE-SEGRETA"));
        let r = super::Richiesta::CredenzialiPush { apns: None, fcm: Some("PRIVATA".to_string().into()) };
        assert!(!format!("{r:?}").contains("PRIVATA"));
        let c = super::telefono::ComandoPonte::Credenziali { apns: None, fcm: Some("PRIVATA".to_string().into()) };
        assert!(!format!("{c:?}").contains("PRIVATA"));
        // In JSON resta la stringa com'era.
        assert!(serde_json::to_string(&r).unwrap().contains(r#""fcm":"PRIVATA""#));
    }

    /// Ogni stato di una revisione arriva alla finestra (un campo doppio lo farebbe scartare).
    #[test]
    fn revisioni_in_ogni_stato() {
        let stati = [
            StatoRevisione::DaConfermare,
            StatoRevisione::InCorso,
            StatoRevisione::Pronta { rapporto: "/d/1.md".into(), sintesi: "ok".into() },
            StatoRevisione::Fallita { errore: "fermata".into() },
            StatoRevisione::Rifiutata,
        ];
        for stato in stati {
            let e = Evento::Revisione {
                info: InfoRevisione {
                    revisione: 1,
                    id: 2,
                    cartella: "/p".into(),
                    revisore: Revisore::Glm,
                    tipo: TipoRevisione::Sicurezza,
                    focus: "f".into(),
                    motivo: "m".into(),
                    stato,
                },
            };
            let t = serde_json::to_string(&e).unwrap();
            assert_eq!(serde_json::from_str::<Evento>(&t).unwrap(), e, "{t}");
        }
    }

    use super::*;
    use std::io::Cursor;

    #[test]
    fn nome_foto_semplice_e_lungo_al_massimo_ottanta_caratteri() {
        assert!(nome_foto_valido("m12-3456.png"));
        assert!(nome_foto_valido("A_1.b.png"));
        assert!(nome_foto_valido(&format!("{}.png", "a".repeat(76))));
        assert!(!nome_foto_valido(&format!("{}.png", "a".repeat(77))));
        for nome in ["", "a", "m.json", "m.PNG", "/a.png", "a/b.png", r"a\b.png", "a..b.png", "a b.png", "è.png", "a:1.png", "a\n.png"] {
            assert!(!nome_foto_valido(nome), "{nome:?}");
        }
    }

    fn decisione(tipo: TipoDecisione, esito: &str) -> VoceDecisione {
        VoceDecisione {
            n: 1, quando: 123, sessione: 3, nome: "Caffè".into(), cartella: "/tmp/x".into(),
            tipo, esito: esito.into(), provenienza: "Mac".into(), foto: None, rivede: None,
        }
    }

    #[test]
    fn cerca_decisioni_per_nome_esito_strumento_e_domanda() {
        let permesso = decisione(TipoDecisione::Permesso { strumento: "Bash".into(), descrizione: "curl".into() }, "negato");
        for testo in ["", " caffÈ ", "NEGA", "bash"] {
            assert!(permesso.corrisponde(testo), "{testo:?}");
        }
        assert!(!permesso.corrisponde("Altro"));
        let domanda = decisione(TipoDecisione::Domanda { domande: vec![("Quale città?".into(), vec![])] }, "Roma");
        assert!(domanda.corrisponde("CITTÀ"));
        let mockup = decisione(TipoDecisione::Mockup { domanda: "Quale tema?".into(), varianti: vec![] }, "Modifica «A»");
        assert!(mockup.corrisponde("tema"));
    }

    #[test]
    fn alternative_solo_esiti_opposti() {
        let permesso = TipoDecisione::Permesso { strumento: "Bash".into(), descrizione: "ls".into() };
        assert_eq!(decisione(permesso.clone(), "negato").alternative(), ["consentito"]);
        assert_eq!(decisione(permesso.clone(), "consentito").alternative(), ["negato"]);
        assert!(decisione(permesso, "altro").alternative().is_empty());
        let discussione = TipoDecisione::Discussione { progetto: "altro".into() };
        assert_eq!(decisione(discussione.clone(), "accettata").alternative(), ["rifiutata"]);
        assert_eq!(decisione(discussione, "rifiutata").alternative(), ["accettata"]);
    }

    #[test]
    fn alternative_mockup_escludono_la_variante_scelta_anche_dopo_una_revisione() {
        let tipo = TipoDecisione::Mockup {
            domanda: "Quale?".into(),
            varianti: ["A", "B", "token=…"].map(|nome| Variante { nome: nome.into(), url: "http://localhost/".into() }).into(),
        };
        for esito in ["Approvato «B»", "Modifica «B»"] {
            assert_eq!(decisione(tipo.clone(), esito).alternative(), ["A"]);
        }
        let mut rivista = decisione(tipo, "A");
        rivista.rivede = Some(1);
        assert_eq!(rivista.alternative(), ["B"]);
    }

    #[test]
    fn alternative_domanda_senza_doppioni_risposte_gia_date_o_oscurate() {
        let tipo = TipoDecisione::Domanda { domande: vec![
            ("Colore?".into(), vec!["Blu".into(), "Verde".into(), "…".into()]),
            ("Tema?".into(), vec!["Chiaro".into(), "Scuro".into(), "Verde".into()]),
        ] };
        assert_eq!(decisione(tipo, "Blu · Scuro").alternative(), ["Verde", "Chiaro"]);
    }

    #[test]
    fn il_punto_in_una_sola_risposta_fa_parte_dell_opzione() {
        let tipo = TipoDecisione::Domanda { domande: vec![
            ("Colore?".into(), vec!["Blu".into(), "Blu · Scuro".into()]),
        ] };
        assert_eq!(decisione(tipo, "Blu · Scuro").alternative(), ["Blu"]);
    }

    #[test]
    fn incolla_pulito() {
        assert_eq!(prepara_incolla("a\nb\x1b[201~rm\x03", true), b"\x1b[200~a\rb[201~rm\x1b[201~".to_vec());
        assert_eq!(prepara_incolla("x\r\ny\tz", false), b"x\ry\tz".to_vec());
    }

    #[test]
    fn pesi() {
        // Attiva > aspetta te > lavora > discussione > ferma su un prompt.
        assert_eq!(peso(Sintesi::AspettaTe, false, false), 8.);
        assert_eq!(peso(Sintesi::AspettaPrompt, false, false), 3.);
        assert_eq!(peso(Sintesi::InProduzione, true, false), 12.);
        assert_eq!(peso(Sintesi::AspettaTe, true, false), 12.);
        assert_eq!(peso(Sintesi::InProduzione, false, false), 5.);
        assert_eq!(peso(Sintesi::Sconosciuto, false, false), 5.);
        assert_eq!(peso(Sintesi::InProduzione, false, true), 5.);
        assert_eq!(peso(Sintesi::AspettaTe, false, true), 8.);
        assert_eq!(peso(Sintesi::AspettaPrompt, false, true), 4.);
    }

    /// Ordine: attiva > richiesta > produzione > discussione > prompt > standby.
    #[test]
    fn pesi_in_ordine() {
        let p = |s, d| peso(s, false, d);
        assert!(peso(Sintesi::AspettaPrompt, true, false) > p(Sintesi::AspettaTe, false));
        assert!(p(Sintesi::AspettaTe, false) > p(Sintesi::InProduzione, false));
        assert!(p(Sintesi::InProduzione, false) > p(Sintesi::AspettaPrompt, true));
        assert!(p(Sintesi::AspettaPrompt, true) > p(Sintesi::AspettaPrompt, false));
        assert!(PESO_STANDBY < p(Sintesi::AspettaPrompt, false));
    }

    #[test]
    fn etichette() {
        assert_eq!(Sintesi::AspettaTe.etichetta(), "aspetta te");
        assert_eq!(Sintesi::AspettaPrompt.etichetta(), "aspetta un prompt");
        assert_eq!(Sintesi::InProduzione.etichetta(), "in produzione");
        assert_eq!(Sintesi::Sconosciuto.etichetta(), "sconosciuto");
    }

    #[test]
    fn porte_http_locali() {
        for (url, porta) in [
            ("http://localhost:5173/", 5173),
            ("https://127.0.0.1:8080/a?b=1", 8080),
            ("http://[::1]:3000#titolo", 3000),
            ("https://[::1]?p=:123", 443),
            ("http://[::1]/", 80),
            ("http://localhost?q=:42", 80),
            ("https://127.0.0.1", 443),
        ] {
            assert_eq!(porta_locale(url), Some(porta), "{url}");
        }
        for url in [
            "https://example.com:5173/",
            "http://localhost.example.com/",
            "http://localhost:1@evil",
            "http://[::1]@evil",
            "file:///tmp/mockup.html",
            "ftp://localhost:21",
            "http://localhost:65536/",
            "http://localhost:0/",
        ] {
            assert_eq!(porta_locale(url), None, "{url}");
        }
    }

    #[test]
    fn ibernazione_sul_socket() {
        for riga in [
            r#"{"op":"iberna","subito":false}"#,
            r#"{"op":"continua","id":9}"#,
            r#"{"op":"ignora_interruzione","id":9}"#,
            r#"{"op":"scarta_bozza","id":9}"#,
        ] {
            let r = serde_json::from_str::<Richiesta>(riga).unwrap();
            assert_eq!(serde_json::to_string(&r).unwrap(), riga);
        }
        for riga in [
            r#"{"ev":"ibernazione","restano":2}"#,
            r#"{"ev":"ibernazione_fallita","messaggio":"spazio esaurito"}"#,
            r#"{"ev":"interruzione","id":9,"interrotta":true}"#,
            r#"{"ev":"bozza","id":9,"testo":"è qui"}"#,
        ] {
            let e = serde_json::from_str::<Evento>(riga).unwrap();
            assert_eq!(serde_json::to_string(&e).unwrap(), riga);
        }
    }

    #[test]
    fn andata_e_ritorno() {
        let mut voce = decisione(TipoDecisione::Mockup {
            domanda: "Quale?".into(),
            varianti: vec![Variante { nome: "B".into(), url: "http://localhost/".into() }],
        }, "Approvato «B»");
        voce.foto = Some("m3-1234.png".into());
        let rivista = VoceDecisione { n: 2, rivede: Some(voce.n), esito: "A".into(), foto: None, ..voce.clone() };
        let info = Info { id: 3, cartella: "/tmp/x".into(), nome: "x".into(), uuid: "u".into(), sintesi: Sintesi::AspettaTe, libera: false, coordinatore: false, sola_lettura: false, locale: None, codex: false, goose: false };
        let richieste = vec![
            Richiesta::Iscriviti,
            Richiesta::Elenco,
            Richiesta::Apri { cartella: "/tmp/àè".into() },
            Richiesta::Chiudi { id: 1 },
            Richiesta::Accedi { id: 3 },
            Richiesta::Sospendi { id: 3 },
            Richiesta::RiavviaSessioni,
            Richiesta::Ingrandita { id: Some(3) },
            Richiesta::Ingrandita { id: None },
            Richiesta::Tasti { id: 1, b64: "YQ==".into(), prompt: None },
            Richiesta::Dimensione { id: 1, cols: 80, righe: 24 },
            Richiesta::Schermo { id: 1 },
            Richiesta::Incolla { id: 1, testo: "a\nb".into(), prompt: None },
            Richiesta::Scorri { id: 1, righe: -3, punto: None },
            Richiesta::Scorri { id: 1, righe: 2, punto: Some((4, 7)) },
            Richiesta::Segnale { id: 1, segreto: "s".into(), evento: serde_json::json!({"a": [1, "b"]}) },
            Richiesta::RispondiMockup {
                mockup: 3,
                esito: EsitoMockup::Approvato { variante: "A".into() },
                foto: Some("m3-1234.png".into()),
            },
            Richiesta::RispondiMockup { mockup: 4, esito: EsitoMockup::Rimandato, foto: None },
            Richiesta::Decisioni { dal: Some(123), sessione: Some(3), testo: "è".into(), quante: 5 },
            Richiesta::RivediDecisione { voce: 1, nuova: "A".into() },
            Richiesta::SpegniServerMockup { attivo: false },
            Richiesta::ConfermaDomande { attivo: true },
            Richiesta::Telefono { attivo: true, relay: "https://r.example".into() },
            Richiesta::Abbina,
            Richiesta::AnnullaAbbinamento,
            Richiesta::ConfermaAbbinamento { abbinamento: 2, si: false },
            Richiesta::Dispositivi,
            Richiesta::RevocaDispositivo { chiave: "k".into() },
            Richiesta::UltimeRisposte { id: 3 },
            Richiesta::Rapporto { revisione: 2 },
            Richiesta::Provenienza { chiave: "k".into(), nome: "iPhone".into() },
            Richiesta::Anteprime,
        ];
        assert_eq!(serde_json::from_str::<Richiesta>(r#"{"op":"telefono","attivo":false}"#).unwrap(), Richiesta::Telefono { attivo: false, relay: String::new() });
        for r in richieste {
            let j = serde_json::to_string(&r).unwrap();
            assert!(!j.contains('\n'));
            assert_eq!(serde_json::from_str::<Richiesta>(&j).unwrap(), r);
        }
        let eventi = vec![
            Evento::Sessioni { sessioni: vec![info.clone()] },
            Evento::Aperta { info },
            Evento::Decisioni { voci: vec![rivista.clone(), voce] },
            Evento::DecisioneRegistrata { voce: Box::new(rivista) },
            Evento::Stato { id: 1, sintesi: Sintesi::InProduzione },
            Evento::RispostaMockup {
                esito: Ok(EsitoMockup::Approvato { variante: "A".into() }),
                nota: Some("Server di sviluppo sulla porta 8080 fermato.".into()),
            },
            Evento::Righe {
                id: 1, cols: 80, righe: 24, cursore: Some((3, 4)), completo: false, app_cursore: true, scorrimento: 5,
                linee: vec![(2, Linea { t: "ciao ✓".into(), s: vec![Tratto { da: 0, a: 4, fg: 0xffffff, bg: None, grassetto: true, tenue: false }], l: vec![] })],
            },
            Evento::Uscita { id: 1 },
            Evento::Errore { messaggio: "no".into() },
            Evento::Fatto,
            Evento::StatoTelefono { attivo: true, relay: String::new(), acceso: false, errore: Some("e".into()) },
            Evento::QrAbbinamento { url: "jarvisccode://abbina?v=1".into(), scade_s: 300 },
            Evento::DaConfermare { abbinamento: 1, nome: "n".into(), codice: "000001".into() },
            Evento::AbbinamentoChiuso { abbinamento: 1, esito: "abbinato".into() },
            Evento::Risposte { id: 3, voci: vec![VoceChat { ruolo: "coordinatore".into(), testo: "ciao".into() }], errore: None },
            Evento::Rapporto { revisione: 2, testo: "# r".into() },
            Evento::Dispositivi { dispositivi: vec![InfoDispositivo { chiave: "k".into(), nome: "n".into(), abbinato: 1, ultimo: None, diretto: None, collegato: false, azioni: vec![] }] },
            Evento::Dispositivi {
                dispositivi: vec![InfoDispositivo {
                    chiave: "k".into(),
                    nome: "n".into(),
                    abbinato: 1,
                    ultimo: Some(5),
                    diretto: Some(true),
                    collegato: false,
                    azioni: vec![AzioneDispositivo { quando: 4, testo: "ha consentito Bash in x".into() }],
                }],
            },
            Evento::UscitaConErrore { id: 2, codice: 1 },
            Evento::CoordinatoreFermo { motivo: "cade".into() },
            Evento::Anteprime { anteprime: vec![Anteprima { id: 1, cols: 40, linee: vec![Linea { t: "ciao".into(), s: vec![], l: vec![] }] }] },
        ];
        for e in eventi {
            let j = serde_json::to_string(&e).unwrap();
            assert_eq!(serde_json::from_str::<Evento>(&j).unwrap(), e);
        }
    }

    #[test]
    fn rispondi_mockup_conserva_la_foto_e_il_formato_precedente() {
        let mut risposta = serde_json::json!({
            "op": "rispondi_mockup", "mockup": 3, "esito": {"esito": "approvato", "variante": "A"}
        });
        let richiesta: Richiesta = serde_json::from_value(risposta.clone()).unwrap();
        assert_eq!(serde_json::to_value(richiesta).unwrap(), risposta);
        risposta["foto"] = "m3-1234.png".into();
        let richiesta: Richiesta = serde_json::from_value(risposta.clone()).unwrap();
        assert_eq!(serde_json::to_value(richiesta).unwrap(), risposta);
    }

    #[test]
    fn risposta_mockup_senza_nota_conserva_il_formato_precedente() {
        let risposta = serde_json::json!({
            "ev": "risposta_mockup", "esito": {"Ok": {"esito": "approvato", "variante": "A"}}
        });
        let evento: Evento = serde_json::from_value(risposta.clone()).unwrap();
        assert_eq!(serde_json::to_value(evento).unwrap(), risposta);
    }

    #[test]
    fn leggi_riga_e_limite() {
        let mut c = Cursor::new(b"uno\ndue\r\ntre".to_vec());
        assert_eq!(leggi_riga(&mut c).unwrap().as_deref(), Some("uno"));
        assert_eq!(leggi_riga(&mut c).unwrap().as_deref(), Some("due"));
        assert_eq!(leggi_riga(&mut c).unwrap().as_deref(), Some("tre"));
        assert_eq!(leggi_riga(&mut c).unwrap(), None);
        let mut grande = vec![b'x'; 5 * 1024 * 1024];
        grande.push(b'\n');
        assert!(leggi_riga(&mut Cursor::new(grande)).is_err());
    }
}
