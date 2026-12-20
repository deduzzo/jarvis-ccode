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
pub use crate::stato::{Attesa, DomandaApp, LineaApp, SchermoApp, SessioneApp, TrattoApp};

use crate::frb_generated::StreamSink;

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("jarvis-rete").build().expect("runtime della rete"))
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

/// Il Mac salvato: l'invito senza il segreto, che non vale più.
fn mac_da_salvare(q: &InvitoQr) -> String {
    serde_json::to_string(&InvitoQr { invito: String::new(), ..q.clone() }).unwrap_or_default()
}

/// Abbina il telefono con l'indirizzo del QR. I passi arrivano su `passi`.
pub fn abbina(segreto: Vec<u8>, url: String, nome_telefono: String, passi: StreamSink<PassoAbbinamento>) -> anyhow::Result<()> {
    let id = identita(&segreto)?;
    let q = InvitoQr::da_url(&url).map_err(|e| anyhow::anyhow!("{e}"))?;
    runtime().spawn(async move {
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
    Ok(())
}

/// Che cosa arriva all'interfaccia dal collegamento.
#[derive(Clone, Debug, PartialEq)]
pub enum NotiziaApp {
    Collegamento { stato: StatoCollegamento, diretto: Option<bool>, messaggio: String },
    Sessioni { sessioni: Vec<SessioneApp> },
    Attese { attese: Vec<Attesa> },
    Schermo { schermo: Option<SchermoApp> },
    Avviso { testo: String },
}

impl From<Notizia> for NotiziaApp {
    fn from(n: Notizia) -> Self {
        match n {
            Notizia::Collegamento { stato, diretto, messaggio } => NotiziaApp::Collegamento { stato, diretto, messaggio },
            Notizia::Sessioni(sessioni) => NotiziaApp::Sessioni { sessioni },
            Notizia::Attese(attese) => NotiziaApp::Attese { attese },
            Notizia::Schermo(schermo) => NotiziaApp::Schermo { schermo },
            Notizia::Avviso(testo) => NotiziaApp::Avviso { testo },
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

/// Tiene ferma la sessione mentre si scrive: il coordinatore non ci scrive sopra.
#[frb(sync)]
pub fn tieni_ferma(id: u64, ferma: bool) {
    manda(Richiesta::Ferma { id, ferma });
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
    fn identita_e_chiave() {
        let s = nuova_identita();
        assert_eq!(s.len(), 32);
        assert_eq!(chiave_pubblica(s).unwrap().len(), 64);
        assert!(chiave_pubblica(vec![1, 2]).unwrap_err().to_string().contains("rovinata"));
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
