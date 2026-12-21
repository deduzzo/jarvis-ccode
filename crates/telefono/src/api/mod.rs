//! Le funzioni che l'app Flutter chiama, attraverso flutter_rust_bridge. Un cliente per Mac,
//! ciascuno con il proprio flusso di notizie verso Dart.

use crate::cliente::{Cliente, Notizia};
use crate::tasti::Tasto;
use crate::{Identita, abbina as abbina_mac};
use flutter_rust_bridge::frb;
use protocollo::Richiesta;
use protocollo::telefono::InvitoQr;
use std::sync::{Mutex, OnceLock};

pub use crate::cliente::StatoCollegamento;
pub use crate::stato::{
    AnteprimaApp, Attesa, CoordinatoreApp, DomandaApp, LineaApp, MessaggioApp, MockupApp, ModelloApp, ProfiliApp, ProfiloApp, ProgettoApp,
    RevisioneApp, RisorseApp, SchermoApp, SessioneApp, StrumentoChatApp, TrattoApp, VoceApp,
};

use crate::frb_generated::StreamSink;

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("jarvis-rete").build().expect("runtime della rete"))
}

/// Il compito dell'abbinamento in corso: si ferma se l'utente chiude la schermata.
fn abbinamento() -> &'static Mutex<Option<tokio::task::JoinHandle<()>>> {
    static A: OnceLock<Mutex<Option<tokio::task::JoinHandle<()>>>> = OnceLock::new();
    A.get_or_init(|| Mutex::new(None))
}

#[frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Una coppia di chiavi nuova per il telefono: 32 byte da tenere nel portachiavi.
#[frb(sync)]
pub fn nuova_identita() -> Vec<u8> {
    Identita::nuova().segreto.to_vec()
}

fn identita(segreto: &[u8]) -> anyhow::Result<Identita> {
    let segreto: [u8; 32] = segreto.try_into().map_err(|_| anyhow::anyhow!("identità del telefono rovinata: abbina di nuovo"))?;
    Ok(Identita { segreto })
}

/// La chiave pubblica del telefono, come la vede il Mac.
#[frb(sync)]
pub fn chiave_pubblica(segreto: Vec<u8>) -> anyhow::Result<String> {
    Ok(identita(&segreto)?.chiave_pubblica())
}

/// Che cosa c'è in un indirizzo di abbinamento, da mostrare prima di abbinare.
#[derive(Clone, Debug, PartialEq)]
pub struct InvitoApp {
    pub nome: String,
    /// I primi caratteri della chiave del Mac.
    pub nodo_breve: String,
    pub relay: Option<String>,
    pub diretti: u32,
}

#[frb(sync)]
pub fn leggi_invito(url: String) -> anyhow::Result<InvitoApp> {
    let q = InvitoQr::da_url(&url).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(InvitoApp { nome: if q.nome.is_empty() { "Mac".into() } else { q.nome }, nodo_breve: q.nodo.chars().take(10).collect(), relay: q.relay, diretti: q.ind.len() as u32 })
}

/// Un passo dell'abbinamento.
#[derive(Clone, Debug, PartialEq)]
pub enum PassoAbbinamento {
    /// Da mostrare: lo stesso codice compare sul Mac, dove l'utente conferma.
    Codice { codice: String },
    /// Abbinato: `mac` è da salvare nel portachiavi e da passare a `collega`.
    Fatto { mac: String },
    Errore { messaggio: String },
}

use crate::mac_da_salvare;

/// Abbina il telefono con l'indirizzo del QR. I passi arrivano su `passi`.
pub fn abbina(segreto: Vec<u8>, url: String, nome_telefono: String, passi: StreamSink<PassoAbbinamento>) -> anyhow::Result<()> {
    let id = identita(&segreto)?;
    let q = InvitoQr::da_url(&url).map_err(|e| anyhow::anyhow!("{e}"))?;
    let compito = runtime().spawn(async move {
        let p2 = passi.clone();
        let esito = abbina_mac(&id, &q, &nome_telefono, move |c| {
            let _ = p2.add(PassoAbbinamento::Codice { codice: c.to_string() });
        })
        .await;
        let passo = match esito {
            Ok(canale) => {
                canale.chiudi().await;
                PassoAbbinamento::Fatto { mac: mac_da_salvare(&q) }
            }
            Err(messaggio) => PassoAbbinamento::Errore { messaggio },
        };
        let _ = passi.add(passo);
    });
    if let Some(vecchio) = abbinamento().lock().unwrap_or_else(|e| e.into_inner()).replace(compito) {
        vecchio.abort();
    }
    Ok(())
}

/// Interrompe l'abbinamento in corso (la schermata si chiude con la X): la connessione cade e il
/// Mac vede «il telefono non c'è più». Niente se non ce n'è uno.
#[frb(sync)]
pub fn annulla_abbinamento() {
    if let Some(c) = abbinamento().lock().unwrap_or_else(|e| e.into_inner()).take() {
        c.abort();
    }
}

/// `true` se un abbinamento è ancora in corso (per le prove).
#[frb(sync)]
pub fn abbinamento_in_corso() -> bool {
    abbinamento().lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|c| !c.is_finished())
}

/// Che cosa arriva all'interfaccia dal collegamento.
#[derive(Clone, Debug, PartialEq)]
pub enum NotiziaApp {
    Collegamento { stato: StatoCollegamento, diretto: Option<bool>, messaggio: String },
    Sessioni { sessioni: Vec<SessioneApp> },
    Attese { attese: Vec<Attesa> },
    Schermo { schermo: Option<SchermoApp> },
    Avviso { testo: String },
    Progetti { progetti: Vec<ProgettoApp> },
    Profili { profili: ProfiliApp },
    Coordinatore { coordinatore: CoordinatoreApp },
    /// Il Mac ha cambiato relay: `mac` è il Mac salvato aggiornato, da rimettere nel portachiavi.
    Relay { mac: String },
    Risorse { risorse: RisorseApp },
    Revisioni { revisioni: Vec<RevisioneApp> },
    Mockup { mockup: Vec<MockupApp> },
    /// Le ultime voci della chat del coordinatore `id`.
    Risposte { id: u64, voci: Vec<VoceApp>, errore: Option<String> },
    Rapporto { revisione: u64, testo: String },
    /// Le anteprime degli schermi delle sessioni, per il mosaico.
    Anteprime { anteprime: Vec<AnteprimaApp> },
    /// Una pagina richiesta o una nuova versione dei messaggi più recenti.
    Conversazione {
        id: u64,
        prima: Option<String>,
        versione: String,
        precedente: Option<String>,
        messaggi: Vec<MessaggioApp>,
        errore: Option<String>,
    },
}

impl From<Notizia> for NotiziaApp {
    fn from(n: Notizia) -> Self {
        match n {
            Notizia::Collegamento { stato, diretto, messaggio } => NotiziaApp::Collegamento { stato, diretto, messaggio },
            Notizia::Sessioni(sessioni) => NotiziaApp::Sessioni { sessioni },
            Notizia::Attese(attese) => NotiziaApp::Attese { attese },
            Notizia::Schermo(schermo) => NotiziaApp::Schermo { schermo },
            Notizia::Avviso(testo) => NotiziaApp::Avviso { testo },
            Notizia::Progetti(progetti) => NotiziaApp::Progetti { progetti },
            Notizia::Profili(profili) => NotiziaApp::Profili { profili },
            Notizia::Coordinatore(coordinatore) => NotiziaApp::Coordinatore { coordinatore },
            Notizia::Relay(mac) => NotiziaApp::Relay { mac },
            Notizia::Risorse(risorse) => NotiziaApp::Risorse { risorse },
            Notizia::Revisioni(revisioni) => NotiziaApp::Revisioni { revisioni },
            Notizia::Mockup(mockup) => NotiziaApp::Mockup { mockup },
            Notizia::Risposte { id, voci, errore } => NotiziaApp::Risposte { id, voci, errore },
            Notizia::Rapporto { revisione, testo } => NotiziaApp::Rapporto { revisione, testo },
            Notizia::Anteprime(anteprime) => NotiziaApp::Anteprime { anteprime },
            Notizia::Conversazione(p) => NotiziaApp::Conversazione {
                id: p.id, prima: p.prima, versione: p.versione, precedente: p.precedente, messaggi: p.messaggi, errore: p.errore,
            },
        }
    }
}

/// Un tasto speciale, per l'interfaccia (con nomi semplici in Dart).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TastoApp {
    Invio,
    Esc,
    Tab,
    ShiftTab,
    Su,
    Giu,
    Sinistra,
    Destra,
    CtrlC,
}

impl From<TastoApp> for Tasto {
    fn from(t: TastoApp) -> Tasto {
        match t {
            TastoApp::Invio => Tasto::Invio,
            TastoApp::Esc => Tasto::Esc,
            TastoApp::Tab => Tasto::Tab,
            TastoApp::ShiftTab => Tasto::ShiftTab,
            TastoApp::Su => Tasto::Su,
            TastoApp::Giu => Tasto::Giu,
            TastoApp::Sinistra => Tasto::Sinistra,
            TastoApp::Destra => Tasto::Destra,
            TastoApp::CtrlC => Tasto::CtrlC,
        }
    }
}

/// Una chiave nuova per cifrare le notifiche: 32 byte da tenere nel portachiavi.
#[frb(sync)]
pub fn nuova_chiave_notifiche() -> Vec<u8> {
    protocollo::notifica::nuova_chiave().to_vec()
}

/// Il contenuto di una notifica, decifrato.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificaApp {
    /// `permesso`, `domanda`, `proposta`, `apertura`, `revisione`, `discussione`, `prova`,
    /// `uscita` (sessione uscita con un errore), `coordinatore` (coordinatore fermo).
    pub tipo: String,
    pub titolo: String,
    pub testo: String,
    pub sessione: u64,
    pub nome: String,
    pub numero: u64,
    pub strumento: String,
    pub dettaglio: String,
    pub consentibile: bool,
}

#[frb(sync)]
pub fn apri_notifica(chiave: Vec<u8>, blob: String) -> anyhow::Result<NotificaApp> {
    let c = protocollo::notifica::decifra(&chiave, &blob).map_err(|e| anyhow::anyhow!("{e}"))?;
    let tipo = serde_json::to_value(c.tipo).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    Ok(NotificaApp { tipo, titolo: c.titolo, testo: c.testo, sessione: c.sessione, nome: c.nome, numero: c.numero, strumento: c.strumento, dettaglio: c.dettaglio, consentibile: c.consentibile })
}

/// Il Mac salvato con un relay scelto sul telefono (un `iroh-relay` proprio). Vuoto: nessun
/// cambio. Il relay proprio spegne la scoperta di n0, come sul Mac.
#[frb(sync)]
pub fn imposta_relay(mac: String, relay: String) -> anyhow::Result<String> {
    let mut q: InvitoQr = serde_json::from_str(&mac).map_err(|_| anyhow::anyhow!("Mac salvato illeggibile"))?;
    let relay = relay.trim();
    if relay.is_empty() {
        return Ok(mac);
    }
    let u: iroh::RelayUrl = relay.parse().map_err(|e| anyhow::anyhow!("relay non valido: {e}"))?;
    if !relay.starts_with("https://") {
        anyhow::bail!("il relay deve essere un indirizzo https://");
    }
    q.relay = Some(u.to_string());
    q.n0 = false;
    Ok(mac_da_salvare(&q))
}

/// Il relay del Mac salvato, da mostrare (vuoto: nessuno).
#[frb(sync)]
pub fn relay_del_mac(mac: String) -> String {
    serde_json::from_str::<InvitoQr>(&mac).ok().and_then(|q| q.relay).unwrap_or_default()
}

/// Il nome e la chiave breve del Mac salvato, per l'elenco dei Mac.
#[frb(sync)]
pub fn nome_del_mac(mac: String) -> anyhow::Result<InvitoApp> {
    let q: InvitoQr = serde_json::from_str(&mac).map_err(|_| anyhow::anyhow!("Mac salvato illeggibile"))?;
    Ok(InvitoApp { nome: if q.nome.is_empty() { "Mac".into() } else { q.nome }, nodo_breve: q.nodo.chars().take(10).collect(), relay: q.relay, diretti: q.ind.len() as u32 })
}

/// La chiave pubblica completa del Mac salvato: lo identifica nell'elenco dei Mac.
#[frb(sync)]
pub fn nodo_del_mac(mac: String) -> anyhow::Result<String> {
    let q: InvitoQr = serde_json::from_str(&mac).map_err(|_| anyhow::anyhow!("Mac salvato illeggibile"))?;
    Ok(q.nodo)
}

/// Un oggetto di Dart possiede un solo cliente. Nessun comando cerca un Mac «corrente».
#[frb(opaque)]
#[derive(Default)]
pub struct ClienteApp {
    cliente: Option<Cliente>,
    server_mockup: Option<crate::mockup::ServerMockup>,
}

impl ClienteApp {
    #[frb(sync)]
    pub fn nuovo() -> Self {
        Self::default()
    }

    /// Avvia solo il compito, senza aspettare la rete. Al ritorno il cliente può già
    /// ricevere comandi, in particolare la chiave delle notifiche del suo Mac.
    #[frb(sync)]
    pub fn collega(&mut self, segreto: Vec<u8>, mac: String, notizie: StreamSink<NotiziaApp>) -> anyhow::Result<()> {
        self.scollega();
        let id = identita(&segreto)?;
        let q: InvitoQr = serde_json::from_str(&mac).map_err(|_| anyhow::anyhow!("Mac salvato illeggibile: abbina di nuovo"))?;
        self.cliente = Some(Cliente::avvia(runtime().handle(), id, q, move |n| {
            let _ = notizie.add(NotiziaApp::from(n));
        }));
        Ok(())
    }

    /// Chiude solo il collegamento e la vista web di questo Mac.
    #[frb(sync)]
    pub fn scollega(&mut self) {
        self.chiudi_mockup();
        if let Some(v) = self.cliente.take() {
            runtime().spawn(v.ferma());
        }
    }

    fn con(&self, f: impl FnOnce(&Cliente)) {
        if let Some(c) = &self.cliente {
            f(c);
        }
    }

    fn manda(&self, r: Richiesta) {
        self.con(|c| c.manda(r));
    }

    /// Apre una sessione di Claude nella cartella del Mac.
    #[frb(sync)]
    pub fn apri(&self, cartella: String) {
        self.manda(Richiesta::Apri { cartella: cartella.into() });
    }

    #[frb(sync)]
    pub fn guarda(&self, id: u64) {
        self.con(|c| c.guarda(id));
    }

    #[frb(sync)]
    pub fn smetti(&self) {
        self.con(|c| c.smetti());
    }

    /// Testo nel terminale, come un incolla: il custode toglie i caratteri di controllo.
    #[frb(sync)]
    pub fn scrivi(&self, id: u64, testo: String, prompt: Option<String>) {
        self.manda(Richiesta::Incolla { id, testo, prompt });
    }

    #[frb(sync)]
    pub fn tasto(&self, id: u64, t: TastoApp, prompt: Option<String>) {
        self.con(|c| c.tasto_con_prompt(id, t.into(), prompt));
    }

    #[frb(sync)]
    pub fn consenti(&self, richiesta: u64, sessione: u64, strumento: String, dettaglio: String) {
        let impronta = protocollo::impronta_permesso(sessione, &strumento, &dettaglio);
        self.manda(Richiesta::ConsentiLetto { richiesta, impronta });
    }

    #[frb(sync)]
    pub fn nega(&self, richiesta: u64) {
        self.manda(Richiesta::RispondiPermesso { richiesta, consenti: false });
    }

    /// La richiesta torna al terminale, senza decisione.
    #[frb(sync)]
    pub fn lascia(&self, richiesta: u64) {
        self.manda(Richiesta::Lascia { richiesta });
    }

    #[frb(sync)]
    pub fn rispondi_domanda(&self, richiesta: u64, risposte: Vec<String>) {
        self.manda(Richiesta::RispondiDomanda { richiesta, risposte });
    }

    #[frb(sync)]
    pub fn invia_proposta(&self, proposta: u64) {
        self.manda(Richiesta::InviaProposta { proposta });
    }

    #[frb(sync)]
    pub fn scarta_proposta(&self, proposta: u64) {
        self.manda(Richiesta::ScartaProposta { proposta });
    }

    #[frb(sync)]
    pub fn rispondi_apertura(&self, domanda: u64, si: bool) {
        self.manda(Richiesta::Rispondi { domanda, si });
    }

    #[frb(sync)]
    pub fn conferma_revisione(&self, revisione: u64, si: bool) {
        self.manda(Richiesta::ConfermaRevisione { revisione, si });
    }

    #[frb(sync)]
    pub fn conferma_discussione(&self, discussione: u64, si: bool) {
        self.manda(Richiesta::ConfermaDiscussione { discussione, si });
    }

    /// Tiene ferma la sessione mentre si scrive: il coordinatore non ci scrive sopra. Dopo un
    /// ricollegamento si rimanda da sola.
    #[frb(sync)]
    pub fn tieni_ferma(&self, id: u64, ferma: bool) {
        self.con(|c| c.tieni_ferma(id, ferma));
    }

    /// Cerca fra i progetti del Mac (come ⌘K): risponde `NotiziaApp::Progetti`.
    #[frb(sync)]
    pub fn cerca(&self, testo: String) {
        self.manda(Richiesta::Cerca { testo });
    }

    /// Chiede profili e modelli locali: risponde `NotiziaApp::Profili`.
    #[frb(sync)]
    pub fn chiedi_profili(&self) {
        self.manda(Richiesta::ModelliLocali);
    }

    #[frb(sync)]
    pub fn apri_profilo(&self, cartella: String, profilo: String) {
        self.manda(Richiesta::ApriProfilo { cartella: cartella.into(), profilo });
    }

    #[frb(sync)]
    pub fn apri_locale(&self, cartella: String, modello: String) {
        self.manda(Richiesta::ApriLocale { cartella: cartella.into(), modello, compito: None });
    }

    /// Riporta una sessione dalla pila o dallo standby.
    #[frb(sync)]
    pub fn riprendi(&self, id: u64) {
        self.manda(Richiesta::Riprendi { id });
    }

    /// `modo`: `claude`, `codex` o `nessuno` (spento).
    #[frb(sync)]
    pub fn scegli_coordinatore(&self, modo: String, voce: bool) {
        let modo = match modo.as_str() {
            "claude" => protocollo::ModoCoordinatore::Claude,
            "codex" => protocollo::ModoCoordinatore::Codex,
            _ => protocollo::ModoCoordinatore::Nessuno,
        };
        self.manda(Richiesta::ScegliCoordinatore { modo, voce });
    }

    /// Dove mandare le notifiche (`apns` o `fcm`) e con che chiave cifrarle: si manda al Mac adesso
    /// e a ogni collegamento.
    #[frb(sync)]
    pub fn registra_notifiche(&self, piattaforma: String, token: String, chiave: Vec<u8>) {
        let chiave = chiave.iter().map(|b| format!("{b:02x}")).collect::<String>().into();
        self.con(|c| c.notifiche(Richiesta::RegistraNotifiche { piattaforma, token, chiave }));
    }

    /// Le ultime voci della conversazione del coordinatore `id`: risponde `NotiziaApp::Risposte`.
    #[frb(sync)]
    pub fn ultime_risposte(&self, id: u64) {
        self.manda(Richiesta::UltimeRisposte { id });
    }

    /// Con `prima` si risale nella storia, con `versione` si chiedono solo aggiornamenti.
    #[frb(sync)]
    pub fn conversazione(&self, id: u64, prima: Option<String>, versione: Option<String>) {
        self.manda(Richiesta::Conversazione { id, prima, versione });
    }

    /// Il testo del rapporto di una revisione pronta: risponde `NotiziaApp::Rapporto`.
    #[frb(sync)]
    pub fn rapporto(&self, revisione: u64) {
        self.manda(Richiesta::Rapporto { revisione });
    }

    /// La risposta dell'utente a un mockup: `approvato` o `modifica` (con `commento`) per una
    /// variante, oppure `rimandato`.
    #[frb(sync)]
    pub fn rispondi_mockup(&self, mockup: u64, esito: String, variante: String, commento: String) {
        let esito = match esito.as_str() {
            "approvato" => protocollo::EsitoMockup::Approvato { variante },
            "modifica" => protocollo::EsitoMockup::Modifica { variante, commento },
            _ => protocollo::EsitoMockup::Rimandato,
        };
        self.manda(Richiesta::RispondiMockup { mockup, esito, foto: None });
    }

    /// Apre la variante `variante` del mockup `mockup` per la vista web: l'indirizzo da caricare
    /// (un server su 127.0.0.1 con un biscotto casuale; le pagine arrivano dal ponte). Ne resta
    /// aperta una alla volta per Mac.
    pub fn apri_mockup(&mut self, mockup: u64, variante: u32) -> anyhow::Result<String> {
        let slot = self.cliente.as_ref().map(Cliente::slot).ok_or_else(|| anyhow::anyhow!("Non collegato al Mac"))?;
        let srv = runtime().block_on(crate::mockup::ServerMockup::avvia(slot, mockup, variante)).map_err(|e| anyhow::anyhow!("{e}"))?;
        let url = srv.indirizzo();
        self.server_mockup = Some(srv);
        Ok(url)
    }

    /// Chiude il server del mockup (la vista web si chiude).
    #[frb(sync)]
    pub fn chiudi_mockup(&mut self) {
        self.server_mockup = None;
    }

    /// Le anteprime degli schermi di tutte le sessioni (il mosaico): risponde
    /// `NotiziaApp::Anteprime`.
    #[frb(sync)]
    pub fn anteprime(&self) {
        self.manda(Richiesta::Anteprime);
    }

    #[frb(sync)]
    pub fn scorri(&self, id: u64, righe: i32) {
        self.manda(Richiesta::Scorri { id, righe, punto: None });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::Endpoint;
    use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
    use protocollo::asincrono::LettoreRighe;
    use protocollo::telefono::{ALPN, Accoglienza, Saluto};
    use std::time::Duration;

    /// Un ponte di prova su loopback. Mantiene aperti entrambi i versi del canale.
    struct Mac {
        _ep: Endpoint,
        conn: Connection,
        invio: SendStream,
        righe: LettoreRighe<RecvStream>,
        notizie: tokio::sync::mpsc::UnboundedReceiver<NotiziaApp>,
    }

    impl Mac {
        async fn ricevi(&mut self) -> Richiesta {
            let r = self.righe.riga().await.unwrap().unwrap();
            serde_json::from_str(&r).unwrap()
        }

        async fn collega(id: &Identita, k: u8) -> (ClienteApp, Self) {
            let ep = Endpoint::builder(presets::Minimal)
                .relay_mode(iroh::RelayMode::Disabled)
                .clear_ip_transports().bind_addr("127.0.0.1:0").unwrap()
                .alpns(vec![ALPN.to_vec()]).bind().await.unwrap();
            let ind = ep.bound_sockets().iter().map(ToString::to_string).collect();
            let q = InvitoQr { v: 1, nodo: ep.id().to_string(), relay: None, ind, invito: String::new(), nome: "Mac".into(), n0: false };
            let mut app = ClienteApp::nuovo();
            let (tx, notizie) = tokio::sync::mpsc::unbounded_channel();
            app.cliente = Some(Cliente::avvia(runtime().handle(), id.clone(), q, move |n| {
                let _ = tx.send(n.into());
            }));
            let conn = ep.accept().await.unwrap().await.unwrap();
            let (mut invio, recv) = conn.accept_bi().await.unwrap();
            let mut righe = LettoreRighe::nuovo(recv, protocollo::RIGA_MAX);
            let saluto = righe.riga().await.unwrap().unwrap();
            assert_eq!(serde_json::from_str::<Saluto>(&saluto).unwrap(), Saluto::Ciao);
            // Come alla riapertura dell'app, la registrazione può arrivare prima del benvenuto.
            app.registra_notifiche("apns".into(), "telefono".into(), vec![k; 32]);
            let risposta = Accoglienza::Benvenuto { nome_mac: "Mac".into(), relay: None, n0: false };
            invio.write_all((serde_json::to_string(&risposta).unwrap() + "\n").as_bytes()).await.unwrap();
            let mut mac = Self { _ep: ep, conn, invio, righe, notizie };
            assert_eq!(mac.ricevi().await, Richiesta::Iscriviti);
            assert_eq!(mac.ricevi().await, Richiesta::RegistraNotifiche {
                piattaforma: "apns".into(), token: "telefono".into(), chiave: format!("{k:02x}").repeat(32).into(),
            });
            (app, mac)
        }
    }

    #[test]
    fn conversazione_del_mac_conserva_cursori_e_aggiorna_lo_strumento() {
        runtime().block_on(async {
            tokio::time::timeout(Duration::from_secs(8), async {
                let (mut app, mut mac) = Mac::collega(&Identita::nuova(), 1).await;
                for (versione, riuscito, estratto) in [("v1", None, ""), ("v2", Some(false), "1 errore")] {
                    let prima = riuscito.is_none().then(|| "12".to_string());
                    let nota = riuscito.is_some().then(|| "v1".to_string());
                    app.conversazione(7, prima.clone(), nota.clone());
                    assert_eq!(mac.ricevi().await, Richiesta::Conversazione { id: 7, prima: prima.clone(), versione: nota });
                    let pagina = protocollo::Evento::Conversazione {
                        id: 7, prima: prima.clone(), versione: versione.into(), precedente: Some("3".into()), errore: None,
                        messaggi: vec![protocollo::Messaggio {
                            chiave: "4".into(), ruolo: "strumento".into(), testo: "".into(),
                            strumento: Some(protocollo::StrumentoChat { nome: "Bash".into(), argomenti: "cargo test".into(), riuscito, estratto: estratto.into() }),
                        }],
                    };
                    mac.invio.write_all((serde_json::to_string(&pagina).unwrap() + "\n").as_bytes()).await.unwrap();
                    let ricevuta = loop {
                        if let n @ NotiziaApp::Conversazione { .. } = mac.notizie.recv().await.unwrap() {
                            break n;
                        }
                    };
                    assert_eq!(ricevuta, NotiziaApp::Conversazione {
                        id: 7, prima, versione: versione.into(), precedente: Some("3".into()), errore: None,
                        messaggi: vec![MessaggioApp {
                            chiave: "4".into(), ruolo: "strumento".into(), testo: "".into(),
                            strumento: Some(StrumentoChatApp { nome: "Bash".into(), argomenti: "cargo test".into(), riuscito, estratto: estratto.into() }),
                        }],
                    });
                }
                app.scollega();
            }).await.unwrap();
        });
    }

    #[test]
    fn prompt_separato_dal_terminale_con_uuid_anche_sull_invio() {
        runtime().block_on(async {
            tokio::time::timeout(Duration::from_secs(8), async {
                let (mut app, mut mac) = Mac::collega(&Identita::nuova(), 1).await;
                for prompt in [Some("sessione-orto".to_string()), None] {
                    app.scrivi(7, "ciao".into(), prompt.clone());
                    app.tasto(7, TastoApp::Invio, prompt.clone());
                    assert_eq!(mac.ricevi().await, Richiesta::Incolla { id: 7, testo: "ciao".into(), prompt: prompt.clone() });
                    assert_eq!(mac.ricevi().await, Richiesta::Tasti { id: 7, b64: "DQ==".into(), prompt });
                }
                app.scollega();
            }).await.unwrap();
        });
    }

    #[test]
    fn due_mac_stesso_id_chiavi_e_comandi_separati() {
        runtime().block_on(async {
            tokio::time::timeout(Duration::from_secs(12), async {
                let id = Identita::nuova();
                let ((mut a, mut primo), (mut b, mut secondo)) = tokio::join!(Mac::collega(&id, 1), Mac::collega(&id, 2));
                a.scrivi(7, "uno".into(), None);
                b.scrivi(7, "due".into(), None);
                assert_eq!(primo.ricevi().await, Richiesta::Incolla { id: 7, testo: "uno".into(), prompt: None });
                assert_eq!(secondo.ricevi().await, Richiesta::Incolla { id: 7, testo: "due".into(), prompt: None });
                a.scollega();
                primo.conn.closed().await;
                b.guarda(7);
                assert_eq!(secondo.ricevi().await, Richiesta::Schermo { id: 7 });
                b.scollega();
                secondo.conn.closed().await;
            }).await.unwrap();
        });
    }

    #[test]
    fn invito_leggibile() {
        let q = InvitoQr { v: 1, nodo: "a".repeat(64), relay: None, ind: vec!["127.0.0.1:1".into()], invito: "i".into(), nome: "Mac di prova".into(), n0: false };
        let i = leggi_invito(q.in_url()).unwrap();
        assert_eq!((i.nome.as_str(), i.diretti, i.nodo_breve.len()), ("Mac di prova", 1, 10));
        let e = leggi_invito("https://x".into()).unwrap_err().to_string();
        assert!(e.contains("non è un invito"), "{e}");
    }

    #[test]
    fn apri_notifica_decifra() {
        let k = nuova_chiave_notifiche();
        let c = protocollo::notifica::ContenutoNotifica::permesso(7, 3, "alfa", "Bash", "ls", true);
        let k32: [u8; 32] = k.clone().try_into().unwrap();
        let blob = protocollo::notifica::cifra(&k32, &c).unwrap();
        let n = apri_notifica(k, blob.clone()).unwrap();
        assert_eq!((n.tipo.as_str(), n.numero, n.sessione, n.dettaglio.as_str(), n.consentibile), ("permesso", 7, 3, "ls", true));
        assert!(apri_notifica(nuova_chiave_notifiche(), blob).is_err());
    }

    #[test]
    fn annulla_abbinamento_ferma_il_compito() {
        // Un Mac che non risponde: il compito resterebbe in attesa per 30 secondi.
        let q = InvitoQr { v: 1, nodo: Identita::nuova().chiave_pubblica(), relay: None, ind: vec!["127.0.0.1:9".into()], invito: "i".into(), nome: "Mac".into(), n0: false };
        let segreto = nuova_identita();
        let id = identita(&segreto).unwrap();
        let compito = runtime().spawn(async move {
            let _ = abbina_mac(&id, &q, "x", |_| {}).await;
        });
        *abbinamento().lock().unwrap() = Some(compito);
        assert!(abbinamento_in_corso());
        annulla_abbinamento();
        assert!(!abbinamento_in_corso());
        annulla_abbinamento();
    }

    #[test]
    fn identita_e_chiave() {
        let s = nuova_identita();
        assert_eq!(s.len(), 32);
        assert_eq!(chiave_pubblica(s).unwrap().len(), 64);
        assert!(chiave_pubblica(vec![1, 2]).unwrap_err().to_string().contains("rovinata"));
    }

    #[test]
    fn relay_proprio_dal_telefono() {
        let q = InvitoQr { v: 1, nodo: "n".into(), relay: Some("https://euc1-1.relay.n0.iroh.link./".into()), ind: vec![], invito: String::new(), nome: "Mac".into(), n0: true };
        let m = mac_da_salvare(&q);
        assert_eq!(imposta_relay(m.clone(), "  ".into()).unwrap(), m);
        let nuovo = imposta_relay(m.clone(), "https://relay.example.org".into()).unwrap();
        let r: InvitoQr = serde_json::from_str(&nuovo).unwrap();
        assert_eq!((r.relay.as_deref(), r.n0, r.nodo.as_str()), (Some("https://relay.example.org/"), false, "n"));
        assert_eq!(relay_del_mac(nuovo), "https://relay.example.org/");
        assert!(imposta_relay(m.clone(), "http://relay.example.org".into()).is_err(), "solo https");
        assert!(imposta_relay(m, "non un indirizzo".into()).is_err());
    }

    #[test]
    fn mac_salvato_senza_invito() {
        let q = InvitoQr { v: 1, nodo: "n".into(), relay: Some("https://r/".into()), ind: vec![], invito: "segreto".into(), nome: "Mac".into(), n0: true };
        let m = mac_da_salvare(&q);
        assert!(!m.contains("segreto"));
        let r: InvitoQr = serde_json::from_str(&m).unwrap();
        assert!(r.n0 && r.relay.is_some());
    }
}
