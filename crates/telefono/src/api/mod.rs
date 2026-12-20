//! Le funzioni che l'app Flutter chiama, attraverso flutter_rust_bridge. Un solo collegamento
//! per processo; le notizie arrivano a Dart come flusso.

use crate::cliente::{Cliente, Notizia};
use crate::tasti::Tasto;
use crate::{Identita, abbina as abbina_mac};
use flutter_rust_bridge::frb;
use protocollo::Richiesta;
use protocollo::telefono::InvitoQr;
use std::sync::{Mutex, OnceLock};

pub use crate::cliente::StatoCollegamento;
pub use crate::stato::{
    AnteprimaApp, Attesa, CoordinatoreApp, DomandaApp, LineaApp, MockupApp, ModelloApp, ProfiliApp, ProfiloApp, ProgettoApp, RevisioneApp, RisorseApp, SchermoApp, SessioneApp, TrattoApp, VoceApp,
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

fn cliente() -> &'static Mutex<Option<Cliente>> {
    static C: OnceLock<Mutex<Option<Cliente>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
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
        }
    }
}

/// Si collega al Mac salvato e resta collegato (riconnessione automatica) fino a `scollega`.
pub fn collega(segreto: Vec<u8>, mac: String, notizie: StreamSink<NotiziaApp>) -> anyhow::Result<()> {
    let id = identita(&segreto)?;
    let q: InvitoQr = serde_json::from_str(&mac).map_err(|_| anyhow::anyhow!("Mac salvato illeggibile: abbina di nuovo"))?;
    let nuovo = Cliente::avvia(runtime().handle(), id, q, move |n| {
        let _ = notizie.add(NotiziaApp::from(n));
    });
    let vecchio = cliente().lock().unwrap_or_else(|e| e.into_inner()).replace(nuovo);
    if let Some(v) = vecchio {
        runtime().spawn(v.ferma());
    }
    Ok(())
}

/// Chiude il collegamento (l'app va in background o si dimentica il Mac).
pub fn scollega() {
    if let Some(v) = cliente().lock().unwrap_or_else(|e| e.into_inner()).take() {
        runtime().spawn(v.ferma());
    }
}

fn con(f: impl FnOnce(&Cliente)) {
    if let Some(c) = cliente().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        f(c);
    }
}

fn manda(r: Richiesta) {
    con(|c| c.manda(r));
}

/// Apre una sessione di Claude nella cartella del Mac.
#[frb(sync)]
pub fn apri(cartella: String) {
    manda(Richiesta::Apri { cartella: cartella.into() });
}

#[frb(sync)]
pub fn guarda(id: u64) {
    con(|c| c.guarda(id));
}

#[frb(sync)]
pub fn smetti() {
    con(|c| c.smetti());
}

/// Testo nel terminale, come un incolla: il custode toglie i caratteri di controllo.
#[frb(sync)]
pub fn scrivi(id: u64, testo: String) {
    manda(Richiesta::Incolla { id, testo });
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

#[frb(sync)]
pub fn tasto(id: u64, t: TastoApp) {
    con(|c| c.tasto(id, t.into()));
}

#[frb(sync)]
pub fn consenti(richiesta: u64, sessione: u64, strumento: String, dettaglio: String) {
    let impronta = protocollo::impronta_permesso(sessione, &strumento, &dettaglio);
    manda(Richiesta::ConsentiLetto { richiesta, impronta });
}

#[frb(sync)]
pub fn nega(richiesta: u64) {
    manda(Richiesta::RispondiPermesso { richiesta, consenti: false });
}

/// La richiesta torna al terminale, senza decisione.
#[frb(sync)]
pub fn lascia(richiesta: u64) {
    manda(Richiesta::Lascia { richiesta });
}

#[frb(sync)]
pub fn rispondi_domanda(richiesta: u64, risposte: Vec<String>) {
    manda(Richiesta::RispondiDomanda { richiesta, risposte });
}

#[frb(sync)]
pub fn invia_proposta(proposta: u64) {
    manda(Richiesta::InviaProposta { proposta });
}

#[frb(sync)]
pub fn scarta_proposta(proposta: u64) {
    manda(Richiesta::ScartaProposta { proposta });
}

#[frb(sync)]
pub fn rispondi_apertura(domanda: u64, si: bool) {
    manda(Richiesta::Rispondi { domanda, si });
}

#[frb(sync)]
pub fn conferma_revisione(revisione: u64, si: bool) {
    manda(Richiesta::ConfermaRevisione { revisione, si });
}

#[frb(sync)]
pub fn conferma_discussione(discussione: u64, si: bool) {
    manda(Richiesta::ConfermaDiscussione { discussione, si });
}

/// Tiene ferma la sessione mentre si scrive: il coordinatore non ci scrive sopra. Dopo un
/// ricollegamento si rimanda da sola.
#[frb(sync)]
pub fn tieni_ferma(id: u64, ferma: bool) {
    con(|c| c.tieni_ferma(id, ferma));
}

/// Cerca fra i progetti del Mac (come ⌘K): risponde `NotiziaApp::Progetti`.
#[frb(sync)]
pub fn cerca(testo: String) {
    manda(Richiesta::Cerca { testo });
}

/// Chiede profili e modelli locali: risponde `NotiziaApp::Profili`.
#[frb(sync)]
pub fn chiedi_profili() {
    manda(Richiesta::ModelliLocali);
}

#[frb(sync)]
pub fn apri_profilo(cartella: String, profilo: String) {
    manda(Richiesta::ApriProfilo { cartella: cartella.into(), profilo });
}

#[frb(sync)]
pub fn apri_locale(cartella: String, modello: String) {
    manda(Richiesta::ApriLocale { cartella: cartella.into(), modello, compito: None });
}

/// Riporta una sessione dalla pila o dallo standby.
#[frb(sync)]
pub fn riprendi(id: u64) {
    manda(Richiesta::Riprendi { id });
}

/// `modo`: `claude`, `codex` o `nessuno` (spento).
#[frb(sync)]
pub fn scegli_coordinatore(modo: String, voce: bool) {
    let modo = match modo.as_str() {
        "claude" => protocollo::ModoCoordinatore::Claude,
        "codex" => protocollo::ModoCoordinatore::Codex,
        _ => protocollo::ModoCoordinatore::Nessuno,
    };
    manda(Richiesta::ScegliCoordinatore { modo, voce });
}

/// Una chiave nuova per cifrare le notifiche: 32 byte da tenere nel portachiavi.
#[frb(sync)]
pub fn nuova_chiave_notifiche() -> Vec<u8> {
    protocollo::notifica::nuova_chiave().to_vec()
}

/// Dove mandare le notifiche (`apns` o `fcm`) e con che chiave cifrarle: si manda al Mac adesso
/// e a ogni collegamento.
#[frb(sync)]
pub fn registra_notifiche(piattaforma: String, token: String, chiave: Vec<u8>) {
    let chiave = chiave.iter().map(|b| format!("{b:02x}")).collect::<String>().into();
    con(|c| c.notifiche(Richiesta::RegistraNotifiche { piattaforma, token, chiave }));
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

/// Le ultime voci della conversazione del coordinatore `id`: risponde `NotiziaApp::Risposte`.
#[frb(sync)]
pub fn ultime_risposte(id: u64) {
    manda(Richiesta::UltimeRisposte { id });
}

/// Il testo del rapporto di una revisione pronta: risponde `NotiziaApp::Rapporto`.
#[frb(sync)]
pub fn rapporto(revisione: u64) {
    manda(Richiesta::Rapporto { revisione });
}

/// La risposta dell'utente a un mockup: `approvato` o `modifica` (con `commento`) per una
/// variante, oppure `rimandato`.
#[frb(sync)]
pub fn rispondi_mockup(mockup: u64, esito: String, variante: String, commento: String) {
    let esito = match esito.as_str() {
        "approvato" => protocollo::EsitoMockup::Approvato { variante },
        "modifica" => protocollo::EsitoMockup::Modifica { variante, commento },
        _ => protocollo::EsitoMockup::Rimandato,
    };
    manda(Richiesta::RispondiMockup { mockup, esito, foto: None });
}

fn server_mockup() -> &'static Mutex<Option<crate::mockup::ServerMockup>> {
    static S: OnceLock<Mutex<Option<crate::mockup::ServerMockup>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

/// Apre la variante `variante` del mockup `mockup` per la vista web: l'indirizzo da caricare
/// (un server su 127.0.0.1 con un biscotto casuale; le pagine arrivano dal ponte). Ne resta
/// aperta una alla volta.
pub fn apri_mockup(mockup: u64, variante: u32) -> anyhow::Result<String> {
    let mut slot = None;
    con(|c| slot = Some(c.slot()));
    let slot = slot.ok_or_else(|| anyhow::anyhow!("Non collegato al Mac"))?;
    let srv = runtime().block_on(crate::mockup::ServerMockup::avvia(slot, mockup, variante)).map_err(|e| anyhow::anyhow!("{e}"))?;
    let url = srv.indirizzo();
    *server_mockup().lock().unwrap_or_else(|e| e.into_inner()) = Some(srv);
    Ok(url)
}

/// Chiude il server del mockup (la vista web si chiude).
#[frb(sync)]
pub fn chiudi_mockup() {
    server_mockup().lock().unwrap_or_else(|e| e.into_inner()).take();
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

/// Le anteprime degli schermi di tutte le sessioni (il mosaico): risponde
/// `NotiziaApp::Anteprime`.
#[frb(sync)]
pub fn anteprime() {
    manda(Richiesta::Anteprime);
}

#[frb(sync)]
pub fn scorri(id: u64, righe: i32) {
    manda(Richiesta::Scorri { id, righe });
}

#[cfg(test)]
mod tests {
    use super::*;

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
