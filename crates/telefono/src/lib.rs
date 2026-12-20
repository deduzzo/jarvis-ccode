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
use std::net::SocketAddr;
use std::time::Duration;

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
    endpoint: Endpoint,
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
        self.endpoint.close().await;
    }
}

async fn endpoint(id: &Identita, qr: &InvitoQr) -> Result<Endpoint, String> {
    let b = match &qr.relay {
        None => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        // Il relay pubblico: con la scoperta di n0 il telefono ritrova il Mac anche se cambia rete.
        Some(u) if qr.n0 => {
            let u: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
            Endpoint::builder(presets::N0).relay_mode(RelayMode::custom([u]))
        }
        // Un relay proprio: niente server di n0, il Mac si trova attraverso il suo relay.
        Some(u) => {
            let u: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
            Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([u]))
        }
    };
    b.secret_key(SecretKey::from_bytes(&id.segreto)).bind().await.map_err(|e| format!("rete del telefono: {e}"))
}

/// Il Mac da salvare: l'invito senza il segreto, che non vale più.
pub fn mac_da_salvare(q: &InvitoQr) -> String {
    serde_json::to_string(&InvitoQr { invito: String::new(), ..q.clone() }).unwrap_or_default()
}

/// Si collega al ponte del QR e manda il saluto.
async fn saluta(id: &Identita, qr: &InvitoQr, saluto: &Saluto) -> Result<Canale, String> {
    let nodo: PublicKey = qr.nodo.parse().map_err(|e| format!("chiave del Mac non valida: {e}"))?;
    let mut addr = EndpointAddr::new(nodo);
    if let Some(u) = &qr.relay {
        addr = addr.with_relay_url(u.parse().map_err(|e| format!("relay non valido: {e}"))?);
    }
    for i in &qr.ind {
        if let Ok(a) = i.parse::<SocketAddr>() {
            addr = addr.with_ip_addr(a);
        }
    }
    let endpoint = endpoint(id, qr).await?;
    let conn = tokio::time::timeout(ATTESA_COLLEGAMENTO, endpoint.connect(addr, ALPN))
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
