//! Il nucleo del telefono: identità, abbinamento e canale verso il ponte del Mac. Dalla Fase 1
//! è collegato all'app Flutter (modulo `api`); lo usa anche `telefono-prova` dal terminale.
// Il ponte verso Dart, scritto da flutter_rust_bridge_codegen: non modificarlo a mano.
#[allow(clippy::all, unexpected_cfgs, unused)]
mod frb_generated;
pub mod api;

pub mod cliente;
pub mod mockup;
pub mod stato;
pub mod tasti;

use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayMode, RelayUrl, SecretKey};
use protocollo::asincrono::LettoreRighe;
use protocollo::telefono::{ALPN, Accoglienza, InvitoQr, Saluto, codice_conferma};
use protocollo::{Evento, RIGA_MAX, Richiesta};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::Duration;
use tokio::sync::OnceCell;

/// Quanto si aspetta la conferma sul Mac (il ponte aspetta 2 minuti).
const ATTESA_CONFERMA: Duration = Duration::from_secs(150);
/// Quanto si aspetta il collegamento e la risposta al saluto.
const ATTESA_COLLEGAMENTO: Duration = Duration::from_secs(30);

/// La coppia di chiavi del telefono (Ed25519). Il telefono vero la tiene nel portachiavi, non
/// esportabile e fuori dai backup.
#[derive(Clone)]
pub struct Identita {
    pub segreto: [u8; 32],
}

impl Identita {
    pub fn nuova() -> Self {
        Identita { segreto: SecretKey::generate().to_bytes() }
    }

    pub fn chiave_pubblica(&self) -> String {
        SecretKey::from_bytes(&self.segreto).public().to_string()
    }
}

/// Il canale aperto con il ponte: righe JSON del protocollo nei due sensi.
pub struct Canale {
    endpoint: Arc<OnceCell<Endpoint>>,
    conn: Connection,
    send: SendStream,
    recv: LettoreRighe<RecvStream>,
    /// Come il Mac dice di essere raggiungibile adesso (relay e scoperta di n0), dal benvenuto.
    pub indirizzo: Option<(Option<String>, bool)>,
}

impl Canale {
    pub async fn manda(&mut self, r: &Richiesta) -> Result<(), String> {
        let mut j = serde_json::to_string(r).map_err(|e| e.to_string())?;
        j.push('\n');
        self.manda_grezzo(j.as_bytes()).await
    }

    /// La connessione, per aprire stream in più (le pagine dei mockup).
    pub fn connessione(&self) -> Connection {
        self.conn.clone()
    }

    /// Byte così come sono (per le prove di righe sbagliate).
    pub async fn manda_grezzo(&mut self, b: &[u8]) -> Result<(), String> {
        self.send.write_all(b).await.map_err(|e| format!("invio: {e}"))
    }

    /// L'evento successivo; `None` se il canale è chiuso.
    pub async fn ricevi(&mut self) -> Option<Evento> {
        loop {
            let riga = self.recv.riga().await.ok()??;
            // Eventi di versioni più nuove del ponte: si saltano.
            if let Ok(e) = serde_json::from_str(&riga) {
                return Some(e);
            }
        }
    }

    /// `Some(true)` se il percorso scelto è diretto, `Some(false)` se passa dal relay.
    pub fn diretto(&self) -> Option<bool> {
        self.conn.paths().iter().find(|p| p.is_selected()).map(|p| p.is_ip())
    }

    /// Tempo di andata e ritorno stimato sul percorso scelto.
    pub fn rtt(&self) -> Option<Duration> {
        self.conn.paths().iter().find(|p| p.is_selected()).map(|p| p.rtt())
    }

    /// Il motivo scritto dal Mac quando ha chiuso la connessione, se l'ha chiusa lui.
    pub fn motivo_chiusura(&self) -> Option<String> {
        match self.conn.close_reason()? {
            iroh::endpoint::ConnectionError::ApplicationClosed(a) => Some(String::from_utf8_lossy(&a.reason).into_owned()),
            _ => None,
        }
    }

    pub async fn chiudi(self) {
        self.conn.close(0u32.into(), b"ciao");
        // Chiudere l'endpoint chiuderebbe anche i canali degli altri Mac.
        if let Some(ep) = Arc::into_inner(self.endpoint).and_then(OnceCell::into_inner) {
            ep.close().await;
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Rete {
    Diretta,
    Pubblica,
    Privata(RelayUrl),
}

/// Un relay iroh accetta un solo endpoint attivo per identità. Si condivide il trasporto,
/// mai il canale QUIC. Tutti i relay di n0 usano la stessa scoperta pubblica, ogni relay
/// privato ne resta separato. I riferimenti deboli non tengono la rete accesa in background.
fn trasporto(telefono: PublicKey, rete: Rete) -> Arc<OnceCell<Endpoint>> {
    type Trasporti = HashMap<(PublicKey, Rete), Weak<OnceCell<Endpoint>>>;
    static RETI: LazyLock<Mutex<Trasporti>> = LazyLock::new(Mutex::default);
    let mut reti = RETI.lock().unwrap_or_else(|e| e.into_inner());
    reti.retain(|_, ep| ep.strong_count() > 0);
    let posto = reti.entry((telefono, rete)).or_default();
    posto.upgrade().unwrap_or_else(|| {
        let ep = Arc::new(OnceCell::new());
        *posto = Arc::downgrade(&ep);
        ep
    })
}

/// Il Mac da salvare: l'invito senza il segreto, che non vale più.
pub fn mac_da_salvare(q: &InvitoQr) -> String {
    serde_json::to_string(&InvitoQr { invito: String::new(), ..q.clone() }).unwrap_or_default()
}

/// Si collega al ponte del QR e manda il saluto.
async fn saluta(id: &Identita, qr: &InvitoQr, saluto: &Saluto) -> Result<Canale, String> {
    let nodo: PublicKey = qr.nodo.parse().map_err(|e| format!("chiave del Mac non valida: {e}"))?;
    let mut addr = EndpointAddr::new(nodo);
    let rete = if let Some(u) = &qr.relay {
        let relay: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
        addr = addr.with_relay_url(relay.clone());
        if qr.n0 { Rete::Pubblica } else { Rete::Privata(relay) }
    } else {
        Rete::Diretta
    };
    for i in &qr.ind {
        if let Ok(a) = i.parse::<SocketAddr>() {
            addr = addr.with_ip_addr(a);
        }
    }
    let chiave = SecretKey::from_bytes(&id.segreto);
    let endpoint = trasporto(chiave.public(), rete.clone());
    // L'apertura della rete si fa una volta sola. Ogni connect ha il suo timeout.
    let ep = endpoint.get_or_try_init(|| async {
        let b = match rete {
            Rete::Diretta => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
            Rete::Pubblica => Endpoint::builder(presets::N0),
            Rete::Privata(u) => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([u])),
        };
        b.secret_key(chiave).bind().await.map_err(|e| format!("rete del telefono: {e}"))
    }).await?;
    let conn = tokio::time::timeout(ATTESA_COLLEGAMENTO, ep.connect(addr, ALPN))
        .await
        .map_err(|_| "il Mac non risponde".to_string())?
        .map_err(|e| format!("collegamento al Mac: {e}"))?;
    let (send, recv) = conn.open_bi().await.map_err(|e| format!("canale: {e}"))?;
    let mut c = Canale { endpoint, conn, send, recv: LettoreRighe::nuovo(recv, RIGA_MAX), indirizzo: None };
    let mut j = serde_json::to_string(saluto).map_err(|e| e.to_string())?;
    j.push('\n');
    // Il ponte può rifiutare e chiudere prima che il saluto parta: conta il suo motivo.
    if let Err(e) = c.manda_grezzo(j.as_bytes()).await {
        return Err(c.motivo_chiusura().unwrap_or(e));
    }
    Ok(c)
}

async fn accoglienza(c: &mut Canale, attesa: Duration) -> Result<Accoglienza, String> {
    let letta = tokio::time::timeout(attesa, c.recv.riga()).await.map_err(|_| "il Mac non ha risposto in tempo".to_string())?;
    let riga = match letta {
        Ok(Some(r)) => r,
        // Il ponte può chiudere subito dopo l'handshake: il motivo sta nella chiusura.
        _ => return Err(c.motivo_chiusura().unwrap_or_else(|| "il Mac ha chiuso il collegamento".into())),
    };
    serde_json::from_str(&riga).map_err(|_| "risposta del Mac incomprensibile: aggiorna l'app".to_string())
}

/// Abbina il telefono con l'invito del QR. `al_codice` riceve il codice da mostrare, che deve
/// essere uguale a quello sul Mac.
pub async fn abbina(id: &Identita, qr: &InvitoQr, nome: &str, al_codice: impl FnOnce(&str)) -> Result<Canale, String> {
    let mut c = saluta(id, qr, &Saluto::Abbina { invito: qr.invito.clone(), nome: nome.into() }).await?;
    match accoglienza(&mut c, ATTESA_COLLEGAMENTO).await? {
        Accoglienza::Conferma { codice } => {
            // Il codice si calcola anche qui: se il Mac ne mostra un altro, qualcosa non va.
            if codice != codice_conferma(&qr.nodo, &id.chiave_pubblica(), &qr.invito) {
                c.chiudi().await;
                return Err("il codice del Mac non torna: abbinamento interrotto".into());
            }
            al_codice(&codice);
        }
        Accoglienza::Rifiutato { motivo } => return Err(motivo),
        Accoglienza::Benvenuto { .. } => return Err("risposta inattesa del Mac".into()),
    }
    match accoglienza(&mut c, ATTESA_CONFERMA).await? {
        Accoglienza::Benvenuto { relay, n0, .. } => {
            c.indirizzo = Some((relay, n0));
            Ok(c)
        }
        Accoglienza::Rifiutato { motivo } => Err(motivo),
        Accoglienza::Conferma { .. } => Err("risposta inattesa del Mac".into()),
    }
}

/// Si ricollega a un Mac già abbinato, con nodo, relay e indirizzi salvati dal QR.
pub async fn collega(id: &Identita, qr: &InvitoQr) -> Result<Canale, String> {
    let mut c = saluta(id, qr, &Saluto::Ciao).await?;
    match accoglienza(&mut c, ATTESA_COLLEGAMENTO).await? {
        Accoglienza::Benvenuto { relay, n0, .. } => {
            c.indirizzo = Some((relay, n0));
            Ok(c)
        }
        Accoglienza::Rifiutato { motivo } => Err(motivo),
        Accoglienza::Conferma { .. } => Err("risposta inattesa del Mac".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trasporto_condiviso_solo_fra_mac_sulla_stessa_rete() {
        let id = SecretKey::generate().public();
        let rete = Rete::Privata("https://uno.example/".parse().unwrap());
        let ep = trasporto(id, rete.clone());
        assert!(Arc::ptr_eq(&ep, &trasporto(id, rete.clone())));
        assert!(!Arc::ptr_eq(&ep, &trasporto(SecretKey::generate().public(), rete)));
        assert!(!Arc::ptr_eq(&ep, &trasporto(id, Rete::Privata("https://due.example/".parse().unwrap()))));
        assert!(!Arc::ptr_eq(&ep, &trasporto(id, Rete::Pubblica)));
        assert!(!Arc::ptr_eq(&ep, &trasporto(id, Rete::Diretta)));
        assert!(Arc::into_inner(ep).is_some());
    }
}
