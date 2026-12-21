//! Il ponte su iroh: accetta i telefoni, li abbina o li riconosce, e per ciascuno apre una
//! connessione al custode come fa la finestra, filtrando le richieste e dosando gli schermi.

use crate::archivio::{Archivio, Dispositivo, RegistroPush};
use crate::postino::{Credenziali, Destinazione, ErrorePush, Invio, Piattaforma};
use crate::vedetta::Vedetta;
use protocollo::notifica::{ContenutoNotifica, TipoNotifica};
use crate::coda::{self, Mittente, Ricevente};
use crate::dosatore::Dosatore;
use crate::freno::{Esito, Freno};
use crate::filtro::{Livello, ammessa, evento_al_telefono};
use iroh::endpoint::{Connection, Incoming, RecvStream, SendStream, presets};
use iroh::{Endpoint, RelayMode, RelayUrl, SecretKey};
use protocollo::asincrono::{ErroreRiga, LettoreRighe};
use protocollo::telefono::{ALPN, Accoglienza, ComandoPonte, InvitoQr, NotiziaPonte, Saluto, codice_conferma, nome_pulito, nuovo_invito};
use protocollo::{Evento, InfoDispositivo, RIGA_MAX, Richiesta};
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};

/// Quanto si aspetta la conferma dell'utente sul Mac.
const ATTESA_CONFERMA: Duration = Duration::from_secs(120);
/// Quanto si aspetta il saluto di un telefono appena collegato.
const ATTESA_SALUTO: Duration = Duration::from_secs(10);
/// Il saluto è corto: oltre, chi lo manda non è un telefono di Jarvis CCode.
const SALUTO_MAX: usize = 4096;
/// Motivi di rifiuto che il telefono mostra.
const NON_ABBINATO: &str = "dispositivo non abbinato";
/// All'handshake, senza invito attivo: può essere un telefono nuovo con un QR vecchio.
const NON_ABBINATO_SENZA_INVITO: &str = "dispositivo non abbinato (invito scaduto o già usato: mostra un QR nuovo sul Mac)";
/// Un errore dell'archivio non vuol dire «non abbinato»: il telefono non deve dimenticare il Mac.
const NON_VERIFICABILE: &str = "il Mac non può verificare adesso, riprova";
/// Ogni quanto si riprova il custode caduto.
const RIPROVA_CUSTODE: Duration = Duration::from_millis(500);
/// Le credenziali salvate non si leggono più: si chiede di darle di nuovo tutte e due.
pub const CREDENZIALI_ILLEGGIBILI: &str = "le credenziali salvate nel portachiavi sono illeggibili: inserisci di nuovo sia APNs sia FCM";
/// Ogni quanto riprovare una notifica ancora aperta con i telefoni che non l'hanno avuta.
const RICONSEGNA: Duration = Duration::from_secs(15);

/// Il relay per raggiungere il Mac da fuori.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relay {
    /// Nessun relay: solo indirizzi diretti (prove e rete locale).
    Nessuno,
    /// I relay pubblici di n0.
    Pubblico,
    /// Un `iroh-relay` proprio.
    Proprio(String),
}

pub struct Opzioni {
    /// La cartella dati del custode (`custode.sock`).
    pub dati: PathBuf,
    pub relay: Relay,
    pub nome_mac: String,
    /// Al più uno schermo per sessione ogni `intervallo`.
    pub intervallo: Duration,
    /// Quanto vale un invito (`INVITO_VALIDITA` nell'uso reale).
    pub validita_invito: Duration,
    /// Byte in coda al più per verso e per telefono (`coda::CODA_BYTE` nell'uso reale).
    pub coda_byte: usize,
    /// Porta UDP fissa (solo IPv4); `None`: una qualsiasi, come nell'uso reale.
    pub porta: Option<u16>,
    /// Dopo quanto un'attesa senza risposta diventa una notifica push (20 s nell'uso reale).
    pub ritardo_notifiche: Duration,
    /// Chi consegna le notifiche: il postino vero, quello su file della prova o un finto.
    pub invio: Arc<dyn Invio>,
}

/// Il ritardo delle notifiche nell'uso reale: se rispondi dal Mac non suona.
pub const RITARDO_NOTIFICHE: Duration = Duration::from_secs(20);

/// Un abbinamento che aspetta la decisione dell'utente sul Mac.
pub struct DaConfermare {
    /// Il numero dell'abbinamento, per la risposta della finestra.
    pub abbinamento: u64,
    pub nome: String,
    pub codice: String,
    pub rispondi: oneshot::Sender<bool>,
}

/// Notizie del ponte per chi lo governa (il custode, attraverso `custodito`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Avviso {
    /// Fine di un abbinamento: «abbinato», «rifiutato sul Mac», «il telefono non c'è più», …
    Esito { abbinamento: u64, esito: String },
    /// Un telefono si è collegato o scollegato: l'elenco dei dispositivi è cambiato.
    Dispositivi,
    /// Le notifiche push sono cambiate (credenziali o ultimo errore).
    Push,
}

/// Quanto passa almeno fra due scritture dell'ultimo collegamento nel portachiavi: un telefono che
/// entra ed esce dall'app non riscrive l'elenco ogni volta.
const RICORDA_VISTO: u64 = 600;

/// Ricorda nel portachiavi l'ultimo collegamento di `chiave`, se quello salvato è vecchio (o
/// `sempre`, alla chiusura di un collegamento lungo).
fn ricorda_visto(c: &Condiviso, chiave: &str, breve: &str, diretto: Option<bool>, sempre: bool) {
    let ora = adesso();
    let salvato = c.archivio.cerca(chiave).ok().flatten().and_then(|d| d.ultimo.map(|u| (u, d.diretto)));
    let recente = salvato.is_some_and(|(u, d)| ora.saturating_sub(u) < RICORDA_VISTO && (diretto.is_none() || d == diretto));
    if recente && !sempre {
        return;
    }
    if let Err(e) = c.archivio.visto(chiave, ora, diretto) {
        protocollo::guaio!("telefono {breve}: ultimo collegamento non salvato ({e})");
    }
}

/// Quando e come si è collegato un telefono l'ultima volta, in questa accensione.
#[derive(Clone, Copy, Default)]
struct Visto {
    ultimo: u64,
    diretto: Option<bool>,
}

fn adesso() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn diretto(conn: &Connection) -> Option<bool> {
    conn.paths().iter().find(|p| p.is_selected()).map(|p| p.is_ip())
}

struct Condiviso {
    dati: PathBuf,
    nome_mac: String,
    intervallo: Duration,
    validita: Duration,
    archivio: Arc<dyn Archivio>,
    /// L'invito in corso e quando è nato: uno alla volta.
    invito: Mutex<Option<(String, Instant)>>,
    /// Le connessioni aperte per chiave del telefono, per chiuderle alla revoca.
    collegati: Mutex<HashMap<String, Vec<Connection>>>,
    conferme: mpsc::Sender<DaConfermare>,
    avvisi: mpsc::UnboundedSender<Avviso>,
    /// Numero dell'ultimo abbinamento chiesto.
    abbinamenti: AtomicU64,
    visti: Mutex<HashMap<String, Visto>>,
    /// Il freno delle richieste per chiave del telefono: uno solo per dispositivo, anche con più
    /// connessioni aperte insieme.
    freni: Mutex<HashMap<String, Freno>>,
    coda_byte: usize,
    /// La chiave pubblica del ponte, come nel QR.
    io: String,
    /// Per dire al telefono come raggiungere il Mac adesso (relay attuale e scoperta di n0).
    endpoint: Endpoint,
    n0: bool,
    /// Per le pagine dei mockup, solo verso i server locali delle varianti.
    web: reqwest::Client,
    invio: Arc<dyn Invio>,
    /// L'ultimo errore d'invio delle notifiche (`None`: l'ultima è andata).
    errore_push: Mutex<Option<String>>,
}

impl Condiviso {
    fn avvisa(&self, a: Avviso) {
        let _ = self.avvisi.send(a);
    }
}

pub struct Ponte {
    endpoint: Endpoint,
    c: Arc<Condiviso>,
    relay: Relay,
    conferme: Option<mpsc::Receiver<DaConfermare>>,
    avvisi: Option<mpsc::UnboundedReceiver<Avviso>>,
    validita: Duration,
    ascolto: tokio::task::JoinHandle<()>,
    vedetta: tokio::task::JoinHandle<()>,
}

fn blocca<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Confronto che non si ferma al primo byte diverso.
fn uguali(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn riga<T: serde::Serialize>(m: &T) -> String {
    let mut j = serde_json::to_string(m).unwrap_or_default();
    j.push('\n');
    j
}

fn errore(messaggio: impl Into<String>) -> String {
    riga(&Evento::Errore { messaggio: messaggio.into() })
}

impl Ponte {
    pub async fn avvia(o: Opzioni, archivio: Arc<dyn Archivio>) -> Result<Ponte, String> {
        let segreto = SecretKey::from_bytes(&archivio.chiave_ponte()?);
        let b = match &o.relay {
            Relay::Nessuno => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
            Relay::Pubblico => Endpoint::builder(presets::N0),
            // Un relay proprio: niente scoperta di n0 (nessun indirizzo pubblicato sui loro DNS).
            Relay::Proprio(u) => {
                let u: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
                Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([u]))
            }
        };
        let b = match o.porta {
            Some(p) => b.clear_ip_transports().bind_addr(SocketAddr::from((Ipv4Addr::UNSPECIFIED, p))).map_err(|e| format!("porta del ponte: {e}"))?,
            None => b,
        };
        let endpoint = b.secret_key(segreto).alpns(vec![ALPN.to_vec()]).bind().await.map_err(|e| format!("rete del ponte: {e}"))?;
        let (tx, rx) = mpsc::channel(4);
        let (tx_avvisi, rx_avvisi) = mpsc::unbounded_channel();
        let c = Arc::new(Condiviso {
            dati: o.dati,
            nome_mac: o.nome_mac,
            intervallo: o.intervallo,
            validita: o.validita_invito,
            archivio,
            invito: Mutex::new(None),
            collegati: Mutex::new(HashMap::new()),
            conferme: tx,
            avvisi: tx_avvisi,
            abbinamenti: AtomicU64::new(0),
            visti: Mutex::new(HashMap::new()),
            freni: Mutex::new(HashMap::new()),
            coda_byte: o.coda_byte,
            io: endpoint.id().to_string(),
            endpoint: endpoint.clone(),
            n0: o.relay == Relay::Pubblico,
            web: crate::mockup::client()?,
            invio: o.invio,
            errore_push: Mutex::new(None),
        });
        // Le credenziali salvate: illeggibili o mancanti, niente notifiche finché l'utente non le dà.
        match c.archivio.credenziali_push() {
            Ok(Some(b)) => match serde_json::from_slice::<Credenziali>(&b) {
                Ok(cr) => c.invio.imposta(cr),
                Err(_) => protocollo::guaio!("credenziali delle notifiche illeggibili: ignorate"),
            },
            Ok(None) => {}
            Err(e) => protocollo::guaio!("credenziali delle notifiche: {e}"),
        }
        let vedetta = tokio::spawn(veglia(c.clone(), o.ritardo_notifiche));
        protocollo::nota!("ponte in ascolto come {} (relay {:?})", endpoint.id().fmt_short(), o.relay);
        let ascolto = tokio::spawn({
            let (endpoint, c) = (endpoint.clone(), c.clone());
            async move {
                while let Some(inc) = endpoint.accept().await {
                    tokio::spawn(servi(c.clone(), inc));
                }
            }
        });
        Ok(Ponte { endpoint, c, relay: o.relay, conferme: Some(rx), avvisi: Some(rx_avvisi), validita: o.validita_invito, ascolto, vedetta })
    }

    /// Un invito nuovo per il QR; quello di prima non vale più.
    pub async fn invito(&self) -> Result<InvitoQr, String> {
        if self.relay != Relay::Nessuno {
            // Con il relay, l'indirizzo del QR lo deve contenere.
            let _ = tokio::time::timeout(Duration::from_secs(10), self.endpoint.online()).await;
        }
        let addr = self.endpoint.addr();
        let ind_tutti: Vec<SocketAddr> = addr.ip_addrs().copied().collect();
        let mut ind: Vec<String> = indirizzi_per_qr(&ind_tutti, self.relay != Relay::Nessuno).iter().map(|a| a.to_string()).collect();
        if ind.is_empty() {
            // Nessuna interfaccia nota: almeno lo stesso Mac.
            for s in self.endpoint.bound_sockets() {
                let ip = if s.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() };
                ind.push(SocketAddr::new(ip, s.port()).to_string());
            }
        }
        let invito = nuovo_invito();
        *blocca(&self.c.invito) = Some((invito.clone(), Instant::now()));
        protocollo::nota!("invito nuovo per l'abbinamento ({} indirizzi diretti)", ind.len());
        Ok(InvitoQr {
            v: 1,
            nodo: self.c.io.clone(),
            relay: addr.relay_urls().next().map(|u| u.to_string()),
            ind,
            invito,
            nome: self.c.nome_mac.clone(),
            n0: self.relay == Relay::Pubblico,
        })
    }

    /// Annulla l'invito in corso (la finestra del QR si chiude).
    pub fn annulla_invito(&self) {
        *blocca(&self.c.invito) = None;
    }

    /// Le richieste di conferma degli abbinamenti; si prende una volta.
    pub fn conferme(&mut self) -> Option<mpsc::Receiver<DaConfermare>> {
        self.conferme.take()
    }

    /// Esiti degli abbinamenti e cambi dell'elenco; si prende una volta.
    pub fn avvisi(&mut self) -> Option<mpsc::UnboundedReceiver<Avviso>> {
        self.avvisi.take()
    }

    /// I telefoni abbinati, con l'ultimo collegamento di questa accensione.
    pub fn dispositivi(&self) -> Vec<InfoDispositivo> {
        let collegati = blocca(&self.c.collegati);
        let visti = blocca(&self.c.visti);
        self.c
            .archivio
            .dispositivi()
            .into_iter()
            .map(|d| {
                let aperte = collegati.get(&d.chiave).map(|v| v.as_slice()).unwrap_or_default();
                // Di questa accensione, se c'è; altrimenti quello ricordato nel portachiavi.
                let visto = visti.get(&d.chiave).copied().or(d.ultimo.map(|ultimo| Visto { ultimo, diretto: d.diretto }));
                InfoDispositivo {
                    collegato: !aperte.is_empty(),
                    diretto: aperte.iter().find_map(diretto).or(visto.and_then(|v| v.diretto)),
                    ultimo: if aperte.is_empty() { visto.map(|v| v.ultimo) } else { Some(adesso()) },
                    chiave: d.chiave,
                    nome: d.nome,
                    abbinato: d.abbinato,
                    azioni: Vec::new(),
                }
            })
            .collect()
    }

    /// Toglie il dispositivo dall'elenco e chiude subito le sue connessioni. `true` se presente.
    /// Le connessioni si chiudono anche se l'archivio dà errore: l'errore arriva a chi revoca.
    pub fn revoca(&self, chiave: &str) -> Result<bool, String> {
        let esito = self.c.archivio.revoca(chiave);
        let aperte = blocca(&self.c.collegati).remove(chiave).unwrap_or_default();
        blocca(&self.c.freni).remove(chiave);
        for conn in &aperte {
            conn.close(2u32.into(), b"revocato");
        }
        match &esito {
            Ok(_) => protocollo::nota!("dispositivo revocato ({} connessioni chiuse)", aperte.len()),
            Err(e) => protocollo::guaio!("revoca non salvata ({e}); {} connessioni chiuse comunque", aperte.len()),
        }
        esito
    }

    /// Le notifiche: credenziali presenti (APNs, FCM) e l'ultimo errore d'invio.
    pub fn stato_push(&self) -> (bool, bool, Option<String>) {
        let (a, f) = self.c.invio.stato();
        (a, f, blocca(&self.c.errore_push).clone())
    }

    /// Le credenziali nuove: controllate, salvate nel portachiavi e date al postino.
    pub fn credenziali(&self, apns: Option<protocollo::CredenzialiApns>, fcm: Option<String>) -> Result<(), String> {
        let attuali = match self.c.archivio.credenziali_push()? {
            Some(b) => match serde_json::from_slice::<Credenziali>(&b) {
                Ok(c) => c,
                // Illeggibili: salvarne una sola cancellerebbe in silenzio l'altra.
                Err(_) if apns.is_some() && fcm.is_some() => Credenziali::default(),
                Err(_) => return Err(CREDENZIALI_ILLEGGIBILI.into()),
            },
            None => Credenziali::default(),
        };
        let nuove = attuali.con(apns, fcm)?;
        let json = serde_json::to_vec(&nuove).map_err(|e| e.to_string())?;
        self.c.archivio.salva_credenziali_push(&json)?;
        self.c.invio.imposta(nuove);
        *blocca(&self.c.errore_push) = None;
        protocollo::nota!("credenziali delle notifiche salvate nel portachiavi");
        Ok(())
    }

    /// Una notifica di prova a ogni telefono registrato, anche se collegato. Il numero di quelle
    /// partite arriva con l'avviso `Push`.
    pub fn prova_notifica(&self) {
        let c = self.c.clone();
        tokio::spawn(async move {
            let cont = ContenutoNotifica::semplice(TipoNotifica::Prova, "Notifica di prova", "Le notifiche di Jarvis CCode arrivano su questo telefono.", 0, "", 0);
            let n = notifica(&c, &cont, "prova", true, &HashSet::new()).await.len();
            if n == 0 && blocca(&c.errore_push).is_none() {
                *blocca(&c.errore_push) = Some("nessun telefono ha chiesto le notifiche".into());
            }
            c.avvisa(Avviso::Push);
        });
    }

    pub async fn ferma(self) {
        self.vedetta.abort();
        self.ascolto.abort();
        self.endpoint.close().await;
    }
}

/// Un telefono appena collegato: saluto, abbinamento o riconoscimento, poi la sessione.
async fn servi(c: Arc<Condiviso>, inc: Incoming) {
    let conn = match inc.await {
        Ok(conn) => conn,
        Err(e) => {
            protocollo::traccia!("collegamento non riuscito: {e}");
            return;
        }
    };
    let chiave = conn.remote_id().to_string();
    let breve = conn.remote_id().fmt_short().to_string();
    // Prima di leggere un solo messaggio: una chiave sconosciuta passa solo mentre c'è un
    // invito valido (l'abbinamento la porta per forza).
    let noto = c.archivio.cerca(&chiave);
    let invito_attivo = blocca(&c.invito).as_ref().is_some_and(|(_, nato)| nato.elapsed() < c.validita);
    if !invito_attivo {
        match &noto {
            Ok(Some(_)) => {}
            Ok(None) => {
                protocollo::nota!("telefono {breve}: rifiutato all'handshake (non abbinato)");
                conn.close(3u32.into(), NON_ABBINATO_SENZA_INVITO.as_bytes());
                return;
            }
            Err(e) => {
                protocollo::guaio!("telefono {breve}: archivio illeggibile ({e}), rifiutato");
                conn.close(4u32.into(), NON_VERIFICABILE.as_bytes());
                return;
            }
        }
    }
    let Ok(Ok((mut send, recv))) = tokio::time::timeout(ATTESA_SALUTO, conn.accept_bi()).await else {
        conn.close(1u32.into(), b"nessun saluto");
        return;
    };
    let mut lettore = LettoreRighe::nuovo(recv, SALUTO_MAX);
    let saluto = match tokio::time::timeout(ATTESA_SALUTO, lettore.riga()).await {
        Ok(Ok(Some(r))) => serde_json::from_str::<Saluto>(&r).ok(),
        _ => None,
    };
    let livello = match saluto {
        None => return rifiuta(&conn, send, &breve, "saluto non valido: aggiorna l'app").await,
        Some(Saluto::Abbina { invito, nome }) => {
            // L'invito si brucia appena letto, prima della conferma: chi arriva dopo trova niente.
            let preso = {
                let mut g = blocca(&c.invito);
                match g.as_ref() {
                    Some((i, nato)) if uguali(i, &invito) && nato.elapsed() < c.validita => g.take().is_some(),
                    _ => false,
                }
            };
            if !preso {
                return rifiuta(&conn, send, &breve, "invito non valido o scaduto: mostra un QR nuovo").await;
            }
            let codice = codice_conferma(&c.io, &chiave, &invito);
            if send.write_all(riga(&Accoglienza::Conferma { codice: codice.clone() }).as_bytes()).await.is_err() {
                return;
            }
            let nome = nome_pulito(&nome);
            let numero = c.abbinamenti.fetch_add(1, Ordering::AcqRel) + 1;
            let esito = |e: &str| c.avvisa(Avviso::Esito { abbinamento: numero, esito: e.into() });
            protocollo::nota!("telefono {breve}: abbinamento {numero} chiesto, aspetto la conferma sul Mac");
            let (tx, rx) = oneshot::channel();
            if c.conferme.send(DaConfermare { abbinamento: numero, nome: nome.clone(), codice, rispondi: tx }).await.is_err() {
                esito("il Mac non può confermare adesso");
                return rifiuta(&conn, send, &breve, "il Mac non può confermare adesso").await;
            }
            // Si aspetta l'utente, ma anche il telefono: se se ne va, un «sì» dopo non vale più.
            let risposta = tokio::select! {
                r = tokio::time::timeout(ATTESA_CONFERMA, rx) => Some(matches!(r, Ok(Ok(true)))),
                _ = conn.closed() => None,
            };
            match risposta {
                None => {
                    protocollo::nota!("telefono {breve}: andato via prima della conferma");
                    esito("il telefono non c'è più");
                    return;
                }
                Some(false) => {
                    esito("rifiutato sul Mac");
                    return rifiuta(&conn, send, &breve, "abbinamento non confermato sul Mac").await;
                }
                Some(true) => {}
            }
            // Il telefono può essersene andato proprio mentre arrivava il sì.
            if conn.close_reason().is_some() {
                esito("il telefono non c'è più");
                return;
            }
            // Decisione dell'utente: ogni telefono abbinato ha il controllo completo.
            if let Err(e) = c.archivio.aggiungi(Dispositivo { chiave: chiave.clone(), nome, livello: Livello::Completo, abbinato: adesso(), push: None, ultimo: None, diretto: None }) {
                protocollo::guaio!("abbinamento non salvato: {e}");
                esito("il Mac non è riuscito a salvare l'abbinamento");
                return rifiuta(&conn, send, &breve, "il Mac non è riuscito a salvare l'abbinamento").await;
            }
            esito("abbinato");
            protocollo::nota!("telefono {breve}: abbinato");
            Livello::Completo
        }
        Some(Saluto::Ciao) => match c.archivio.cerca(&chiave) {
            Ok(Some(d)) => d.livello,
            Ok(None) => return rifiuta(&conn, send, &breve, NON_ABBINATO).await,
            Err(e) => {
                protocollo::guaio!("telefono {breve}: archivio illeggibile ({e})");
                return rifiuta(&conn, send, &breve, NON_VERIFICABILE).await;
            }
        },
    };
    let relay = c.endpoint.addr().relay_urls().next().map(|u| u.to_string());
    if send.write_all(riga(&Accoglienza::Benvenuto { nome_mac: c.nome_mac.clone(), relay, n0: c.n0 }).as_bytes()).await.is_err() {
        return;
    }
    lettore.limite(RIGA_MAX);
    sessione(c, conn, send, lettore, chiave, breve, livello).await;
}

/// Il token di un telefono: finisce nell'indirizzo di APNs, quindi solo caratteri innocui.
fn token_valido(t: &str) -> bool {
    !t.is_empty() && t.len() <= 4096 && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'.'))
}

fn registra_notifiche(c: &Condiviso, chiave: &str, piattaforma: &str, token: &str, k: &str) -> Result<(), String> {
    let piattaforma = Piattaforma::da_nome(piattaforma).ok_or("piattaforma delle notifiche sconosciuta")?;
    if !token_valido(token) {
        return Err("token delle notifiche non valido".into());
    }
    let r = RegistroPush { piattaforma, token: token.into(), chiave: k.to_ascii_lowercase() };
    if r.chiave().is_none() {
        return Err("chiave delle notifiche non valida".into());
    }
    match c.archivio.registra_push(chiave, Some(r)) {
        Ok(true) => Ok(()),
        Ok(false) => Err("dispositivo non abbinato".into()),
        Err(e) => {
            protocollo::guaio!("notifiche non registrate: {e}");
            Err("il Mac non è riuscito a salvare le notifiche".into())
        }
    }
}

/// Manda `cont` a ogni telefono che ha chiesto le notifiche e non è in `gia`; quelli collegati
/// adesso (l'app è aperta e lo mostra già) solo se `anche_collegati`. Restituisce i telefoni
/// serviti: notifica partita, o token dimenticato perché non più registrato.
async fn notifica(c: &Arc<Condiviso>, cont: &ContenutoNotifica, collasso: &str, anche_collegati: bool, gia: &HashSet<String>) -> HashSet<String> {
    let collegati: HashSet<String> = blocca(&c.collegati).iter().filter(|(_, v)| !v.is_empty()).map(|(k, _)| k.clone()).collect();
    let mut serviti = HashSet::new();
    let mut errore = None;
    for d in c.archivio.dispositivi() {
        let Some(p) = d.push.clone() else { continue };
        if gia.contains(&d.chiave) {
            continue;
        }
        if !anche_collegati && collegati.contains(&d.chiave) {
            continue;
        }
        let breve: String = d.chiave.chars().take(10).collect();
        let Some(k) = p.chiave() else { continue };
        let blob = match protocollo::notifica::cifra(&k, cont) {
            Ok(b) => b,
            Err(e) => {
                protocollo::guaio!("notifica non cifrata: {e}");
                continue;
            }
        };
        let dest = Destinazione { piattaforma: p.piattaforma, token: p.token.clone() };
        // Ad Apple e Google solo un valore opaco: né il tipo né il numero dell'attesa.
        let opaco = protocollo::notifica::collasso(&k, &c.io, collasso);
        match c.invio.manda(&dest, &blob, &opaco).await {
            Ok(()) => {
                serviti.insert(d.chiave.clone());
                protocollo::nota!("telefono {breve}: notifica {collasso} mandata ({:?})", p.piattaforma);
            }
            Err(ErrorePush::TokenScaduto) => {
                // Solo se nel frattempo il telefono non ne ha registrato uno nuovo: controllo e
                // cancellazione insieme, sotto il blocco dell'archivio.
                if let Err(e) = c.archivio.dimentica_push(&d.chiave, &p.token) {
                    protocollo::guaio!("telefono {breve}: token scaduto non dimenticato ({e})");
                }
                serviti.insert(d.chiave.clone());
                protocollo::nota!("telefono {breve}: token delle notifiche scaduto, dimenticato");
            }
            Err(e) => {
                protocollo::guaio!("telefono {breve}: notifica {collasso} non mandata ({e})");
                errore = Some(e.to_string());
            }
        }
    }
    let cambiato = {
        let mut g = blocca(&c.errore_push);
        let nuovo = if !serviti.is_empty() || errore.is_some() { errore } else { g.clone() };
        let cambiato = *g != nuovo;
        *g = nuovo;
        cambiato
    };
    if cambiato {
        c.avvisa(Avviso::Push);
    }
    serviti
}

/// Le consegne in corso della vedetta: per ogni notifica ancora aperta, i telefoni già serviti e
/// se un invio è in volo.
type Consegne = Arc<Mutex<HashMap<String, (HashSet<String>, bool)>>>;

/// Manda (o rimanda) una notifica ai telefoni che non l'hanno ancora avuta, uno invio per volta.
fn consegna(c: &Arc<Condiviso>, consegne: &Consegne, collasso: String, cont: ContenutoNotifica) {
    let gia = {
        let mut g = blocca(consegne);
        let voce = g.entry(collasso.clone()).or_default();
        if voce.1 {
            return;
        }
        voce.1 = true;
        voce.0.clone()
    };
    let (c, consegne) = (c.clone(), consegne.clone());
    tokio::spawn(async move {
        let nuovi = notifica(&c, &cont, &collasso, false, &gia).await;
        let mut g = blocca(&consegne);
        if let Some(voce) = g.get_mut(&collasso) {
            voce.0.extend(nuovi);
            voce.1 = false;
        }
    });
}

/// La connessione al custode: un socket Unix. Su Windows tokio non ha i socket Unix e il ponte
/// vero lì non parte (solo `--archivio-di-prova`): la connessione non riesce e il ponte riprova.
#[cfg(unix)]
async fn connetti_custode(dati: &std::path::Path) -> std::io::Result<tokio::net::UnixStream> {
    let mut s = tokio::net::UnixStream::connect(dati.join("custode.sock")).await?;
    s.write_all(protocollo::comandi::saluto(dati)?.as_bytes()).await?;
    Ok(s)
}

#[cfg(not(unix))]
async fn connetti_custode(_sock: &std::path::Path) -> std::io::Result<tokio::io::DuplexStream> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "custode solo su socket Unix"))
}

/// La vedetta: una connessione al custode tutta sua, che guarda le attese e manda le notifiche
/// ai telefoni non collegati. Se il custode cade riprova ogni mezzo secondo.
async fn veglia(c: Arc<Condiviso>, ritardo: Duration) {
    let mut v = Vedetta::nuova(ritardo);
    let consegne: Consegne = Arc::default();
    let mut avvisato = false;
    loop {
        let s = match connetti_custode(&c.dati).await {
            Ok(s) => s,
            Err(e) => {
                if !avvisato {
                    protocollo::guaio!("vedetta delle notifiche: custode non raggiungibile ({e}), riprovo");
                    avvisato = true;
                }
                tokio::time::sleep(RIPROVA_CUSTODE).await;
                continue;
            }
        };
        avvisato = false;
        let (rd, mut wr) = tokio::io::split(s);
        let mut rd = LettoreRighe::nuovo(rd, RIGA_MAX);
        if wr.write_all(riga(&Richiesta::Iscriviti).as_bytes()).await.is_err() {
            tokio::time::sleep(RIPROVA_CUSTODE).await;
            continue;
        }
        v.azzera();
        blocca(&consegne).clear();
        let mut riconsegna = tokio::time::interval(RICONSEGNA.min(ritardo.max(Duration::from_millis(100))));
        riconsegna.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let prossima = v.prossima();
            tokio::select! {
                r = rd.riga() => match r {
                    Ok(Some(l)) => {
                        if let Ok(e) = serde_json::from_str::<Evento>(&l)
                            && !protocollo::diario::frequente_evento(&e)
                        {
                            v.applica(&e, Instant::now());
                        }
                    }
                    _ => break,
                },
                _ = async {
                    match prossima {
                        Some(t) => tokio::time::sleep_until(t.into()).await,
                        None => std::future::pending().await,
                    }
                } => {}
                _ = riconsegna.tick() => {
                    // Ai telefoni che erano collegati (o con l'invio fallito) quando è partita.
                    let aperte = v.in_consegna();
                    blocca(&consegne).retain(|k, _| aperte.iter().any(|(a, _)| a == k));
                    for (collasso, cont) in aperte {
                        consegna(&c, &consegne, collasso, cont);
                    }
                }
            }
            for (collasso, cont) in v.scadute(Instant::now()) {
                consegna(&c, &consegne, collasso, cont);
            }
        }
        tokio::time::sleep(RIPROVA_CUSTODE).await;
    }
}

/// Manda il rifiuto, lascia al telefono il tempo di leggerlo e chiude.
async fn rifiuta(conn: &Connection, mut send: SendStream, breve: &str, motivo: &str) {
    protocollo::nota!("telefono {breve}: rifiutato ({motivo})");
    let _ = send.write_all(riga(&Accoglienza::Rifiutato { motivo: motivo.into() }).as_bytes()).await;
    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
    conn.close(1u32.into(), b"rifiutato");
}

/// Il nome di una richiesta per il diario (`op`), senza il contenuto.
fn op(r: &Richiesta) -> String {
    serde_json::to_value(r).ok().and_then(|v| v.get("op").and_then(|o| o.as_str()).map(str::to_string)).unwrap_or_default()
}

fn sessione_di(r: &Richiesta) -> Option<u64> {
    serde_json::to_value(r).ok().and_then(|v| v.get("id").and_then(|i| i.as_u64()))
}

/// Perché si chiude un telefono, scritto nell'ultimo `Errore` e nel motivo della chiusura.
const LENTO: &str = "il telefono non tiene il passo: collegamento chiuso";
const TROPPE: &str = "troppe richieste in coda: collegamento chiuso";
/// Il freno ha scartato delle richieste: il collegamento resta aperto.
const TROPPO_SVELTO: &str = "troppe richieste dal telefono: alcune non sono state eseguite, rallenta";

/// Una richiesta del telefono `chiave` passa dal suo freno, comune a tutte le sue connessioni.
/// Con l'avviso, anche quante ne sono state rifiutate dall'avviso prima.
fn frena(c: &Condiviso, chiave: &str) -> (Esito, u64) {
    let ora = std::time::Instant::now();
    let mut freni = blocca(&c.freni);
    let f = freni.entry(chiave.to_string()).or_insert_with(|| Freno::telefono(ora));
    let e = f.richiesta(ora);
    let n = if e == (Esito::Rifiuta { avvisa: true }) { std::mem::take(&mut f.rifiutate) } else { 0 };
    (e, n)
}

/// Un telefono riconosciuto: righe del telefono → filtro → custode; eventi del custode →
/// dosatore → telefono.
async fn sessione(c: Arc<Condiviso>, conn: Connection, mut send: SendStream, mut lettore: LettoreRighe<RecvStream>, chiave: String, breve: String, livello: Livello) {
    blocca(&c.collegati).entry(chiave.clone()).or_default().push(conn.clone());
    // Revocato fra il controllo e la registrazione: si chiude qui.
    if !matches!(c.archivio.cerca(&chiave), Ok(Some(_))) {
        conn.close(2u32.into(), b"revocato");
    }
    let inizio = adesso();
    blocca(&c.visti).insert(chiave.clone(), Visto { ultimo: inizio, diretto: diretto(&conn) });
    ricorda_visto(&c, &chiave, &breve, diretto(&conn), false);
    c.avvisa(Avviso::Dispositivi);
    protocollo::nota!("telefono {breve}: collegato (livello {livello:?})");

    // Code limitate in byte: un telefono che non legge (o che manda troppo) non riempie la memoria.
    let (tx_tel, mut rx_tel) = coda::coda(c.coda_byte);
    let lento = Arc::new(tokio::sync::Notify::new());
    let scrittore = tokio::spawn(async move {
        while let Some(l) = rx_tel.ricevi().await {
            if send.write_all(l.as_bytes()).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });
    let (tx_cu, rx_cu) = coda::coda(c.coda_byte);
    let ricordo = Arc::new(Mutex::new(Ricordo::default()));
    // Chi è, per il custode: registra da quale telefono arriva ogni risposta.
    let nome = c.archivio.cerca(&chiave).ok().flatten().map(|d| d.nome).unwrap_or_default();
    let provenienza = riga(&Richiesta::Provenienza { chiave: chiave.clone(), nome });
    let custode = tokio::spawn(collega_custode(c.dati.clone(), c.intervallo, rx_cu, tx_tel.clone(), lento.clone(), breve.clone(), ricordo.clone(), provenienza));

    let pagine = Arc::new(tokio::sync::Semaphore::new(PAGINE_INSIEME));
    let chiusura = loop {
        tokio::select! {
            _ = conn.closed() => break None,
            s = conn.accept_bi() => match s {
                // Uno stream in più: una pagina di un mockup aperto.
                Ok((send, recv)) => match pagine.clone().try_acquire_owned() {
                    Ok(permesso) => {
                        tokio::spawn(pagina_mockup(c.clone(), send, recv, ricordo.clone(), breve.clone(), permesso));
                    }
                    Err(_) => {
                        let mut send = send;
                        let _ = send.reset(7u32.into());
                    }
                },
                Err(_) => break None,
            },
            _ = lento.notified() => break Some(LENTO),
            r = lettore.riga() => match r {
                Ok(None) => break None,
                Err(ErroreRiga::TroppoLunga) => break Some("riga troppo lunga: collegamento chiuso"),
                Err(ErroreRiga::Flusso(_)) => break None,
                // Troppe richieste: questa si scarta, il collegamento resta aperto.
                Ok(Some(_)) if let (Esito::Rifiuta { avvisa }, rifiutate) = frena(&c, &chiave) => {
                    if avvisa {
                        protocollo::nota!("telefono {breve}: troppe richieste, {rifiutate} rifiutate");
                        if tx_tel.manda(errore(TROPPO_SVELTO)).is_err() {
                            break Some(LENTO);
                        }
                    }
                }
                Ok(Some(l)) => match serde_json::from_str::<Richiesta>(&l) {
                    Err(_) => break Some("richiesta non valida: collegamento chiuso"),
                    // La registrazione delle notifiche resta qui: il custode non la vede mai.
                    Ok(Richiesta::RegistraNotifiche { piattaforma, token, chiave: k }) => {
                        let esito = registra_notifiche(&c, &chiave, &piattaforma, &token, &k);
                        match &esito {
                            Ok(()) => protocollo::nota!("telefono {breve}: notifiche registrate ({piattaforma})"),
                            Err(m) => protocollo::nota!("telefono {breve}: registrazione delle notifiche rifiutata ({m})"),
                        }
                        if let Err(m) = esito
                            && tx_tel.manda(errore(m)).is_err()
                        {
                            break Some(LENTO);
                        }
                    }
                    Ok(r) => {
                        let nome = op(&r);
                        let id = sessione_di(&r).map(|i| format!(" sessione {i}")).unwrap_or_default();
                        if !ammessa(&r, livello) {
                            protocollo::nota!("telefono {breve}: {nome}{id} rifiutata dal filtro");
                            if tx_tel.manda(errore(format!("Dal telefono non si può: {nome}"))).is_err() {
                                break Some(LENTO);
                            }
                            continue;
                        }
                        if protocollo::diario::frequente_richiesta(&r) {
                            protocollo::traccia!("telefono {breve}: {nome}{id} lunghezza {}", l.len());
                        } else {
                            protocollo::nota!("telefono {breve}: {nome}{id} lunghezza {}", l.len());
                        }
                        blocca(&ricordo).nota(&r);
                        // `Schermo { id: 0 }`: nessuna sessione aperta sul telefono; resta qui.
                        if matches!(r, Richiesta::Schermo { id: 0 }) {
                            continue;
                        }
                        if tx_cu.manda(riga(&r)).is_err() {
                            break Some(TROPPE);
                        }
                    }
                },
            },
        }
    };
    custode.abort();
    let _ = custode.await;
    if let Some(m) = chiusura {
        protocollo::nota!("telefono {breve}: {m}");
        let _ = tx_tel.manda(errore(m));
    }
    drop(tx_tel);
    if chiusura == Some(LENTO) {
        // Chi non legge non leggerà nemmeno il saluto: si chiude subito.
        scrittore.abort();
        conn.close(5u32.into(), LENTO.as_bytes());
    } else {
        let _ = tokio::time::timeout(Duration::from_secs(2), scrittore).await;
        // Il telefono legge l'ultimo messaggio e chiude lui; altrimenti si chiude qui.
        let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
        conn.close(0u32.into(), b"fine");
    }
    if let Some(v) = blocca(&c.collegati).get_mut(&chiave) {
        v.retain(|x| x.stable_id() != conn.stable_id());
    }
    let fine = {
        let mut visti = blocca(&c.visti);
        visti.get_mut(&chiave).map(|v| {
            v.ultimo = adesso();
            v.diretto
        })
    };
    // Un collegamento lungo: alla chiusura si ricorda quando è finito.
    if let Some(d) = fine
        && adesso().saturating_sub(inizio) >= RICORDA_VISTO
    {
        ricorda_visto(&c, &chiave, &breve, d, true);
    }
    c.avvisa(Avviso::Dispositivi);
    protocollo::nota!("telefono {breve}: scollegato");
}

/// Pagine di mockup servite insieme per telefono: le altre si rifiutano.
const PAGINE_INSIEME: usize = 8;

/// Una pagina di mockup su uno stream suo: la richiesta (una riga), il controllo contro i mockup
/// aperti e le varianti approvate, la risposta (una riga e il corpo). Mai il percorso nel diario.
async fn pagina_mockup(c: Arc<Condiviso>, mut send: SendStream, recv: RecvStream, ricordo: Arc<Mutex<Ricordo>>, breve: String, _permesso: tokio::sync::OwnedSemaphorePermit) {
    use protocollo::telefono::{ChiestaMockup, MOCKUP_RIGA_MAX};
    let mut lettore = LettoreRighe::nuovo(recv, MOCKUP_RIGA_MAX);
    let chiesta = match tokio::time::timeout(ATTESA_SALUTO, lettore.riga()).await {
        Ok(Ok(Some(r))) => serde_json::from_str::<ChiestaMockup>(&r).ok(),
        _ => None,
    };
    let Some(chiesta) = chiesta else {
        let _ = send.reset(1u32.into());
        return;
    };
    let trovata = blocca(&ricordo).variante(chiesta.mockup, chiesta.variante);
    let (testa, corpo) = match trovata {
        Some((v, cartella)) => crate::mockup::rispondi(&c.web, &v, &cartella, &chiesta).await,
        None => {
            let m = "mockup chiuso o variante sconosciuta";
            (protocollo::telefono::TestaMockup { stato: 404, tipo: "text/plain; charset=utf-8".into(), lunghezza: m.len() as u64, posizione: None }, m.as_bytes().to_vec())
        }
    };
    protocollo::traccia!("telefono {breve}: pagina del mockup {} variante {}: {} ({} byte)", chiesta.mockup, chiesta.variante, testa.stato, corpo.len());
    if send.write_all(riga(&testa).as_bytes()).await.is_ok() && send.write_all(&corpo).await.is_ok() {
        let _ = send.finish();
    }
}

/// Ciò che il custode lega alla connessione e dimentica quando cade: la sessione aperta sul
/// telefono (`Schermo`) e quelle tenute ferme (`Ferma`). Dopo una nuova iscrizione si rimandano,
/// ma solo alle sessioni che sono ancora le stesse: un custode riavviato riusa gli id, e una
/// «ferma» non deve finire su un'altra sessione.
#[derive(Default)]
struct Ricordo {
    /// La sessione aperta sul telefono: solo i suoi schermi escono verso il telefono.
    guardata: Option<u64>,
    ferme: std::collections::BTreeSet<u64>,
    /// Chi è ogni sessione nota (uuid e cartella), dagli eventi del custode.
    chi: HashMap<u64, String>,
    /// Dopo una nuova iscrizione: che cosa rimandare, con chi era, finché non arriva `Sessioni`.
    da_verificare: Option<DaVerificare>,
    /// Le cartelle delle sessioni (per le varianti file dei mockup).
    cartelle: HashMap<u64, PathBuf>,
    /// I mockup aperti adesso: sessione e varianti approvate. Solo da qui escono pagine.
    mockup: HashMap<u64, (u64, Vec<protocollo::Variante>)>,
}

/// Dopo un ricollegamento: la sessione guardata e quelle ferme, ciascuna con chi era.
type DaVerificare = (Option<(u64, String)>, Vec<(u64, String)>);

/// Chi è una sessione: lo stesso id con un'altra conversazione o cartella è un'altra sessione.
fn chi_e(i: &protocollo::Info) -> String {
    format!("{}|{}", i.uuid, i.cartella.display())
}

impl Ricordo {
    fn nota(&mut self, r: &Richiesta) {
        match r {
            Richiesta::Schermo { id: 0 } => self.guardata = None,
            Richiesta::Schermo { id } => self.guardata = Some(*id),
            Richiesta::Ferma { id, ferma: true } => {
                self.ferme.insert(*id);
            }
            Richiesta::Ferma { id, ferma: false } => {
                self.ferme.remove(id);
            }
            Richiesta::Chiudi { id } => self.dimentica(*id),
            _ => {}
        }
    }

    fn dimentica(&mut self, id: u64) {
        if self.guardata == Some(id) {
            self.guardata = None;
        }
        self.ferme.remove(&id);
    }

    /// Una nuova iscrizione: si annota chi erano le sessioni da rimandare. Nulla parte finché il
    /// custode non dice quali sessioni ha (`Sessioni`).
    fn iscritto(&mut self) {
        let chi = |id: u64| self.chi.get(&id).cloned().unwrap_or_default();
        let guardata = self.guardata.map(|g| (g, chi(g)));
        let ferme = self.ferme.iter().map(|&f| (f, chi(f))).collect();
        self.da_verificare = Some((guardata, ferme));
        self.chi.clear();
        // Il custode rimanda i mockup ancora aperti: quelli di prima non valgono più.
        self.mockup.clear();
    }

    /// Un evento del custode: tiene aggiornato chi è chi e, al primo `Sessioni` dopo
    /// un'iscrizione, restituisce le richieste da rimandare alle sessioni rimaste le stesse.
    fn osserva(&mut self, e: &Evento) -> String {
        match e {
            Evento::Sessioni { sessioni } => {
                self.chi = sessioni.iter().map(|i| (i.id, chi_e(i))).collect();
                self.cartelle = sessioni.iter().map(|i| (i.id, i.cartella.clone())).collect();
                let Some((guardata, ferme)) = self.da_verificare.take() else { return String::new() };
                let stessa = |(id, chi): &(u64, String)| !chi.is_empty() && self.chi.get(id) == Some(chi);
                let mut s = String::new();
                self.ferme.clear();
                for f in ferme.iter().filter(|f| stessa(f)) {
                    self.ferme.insert(f.0);
                    s.push_str(&riga(&Richiesta::Ferma { id: f.0, ferma: true }));
                }
                self.guardata = guardata.filter(|g| stessa(g)).map(|g| g.0);
                if let Some(id) = self.guardata {
                    s.push_str(&riga(&Richiesta::Schermo { id }));
                }
                s
            }
            Evento::Aperta { info } => {
                self.chi.insert(info.id, chi_e(info));
                self.cartelle.insert(info.id, info.cartella.clone());
                String::new()
            }
            Evento::MockupAperto { info } => {
                self.mockup.insert(info.mockup, (info.id, info.varianti.clone()));
                String::new()
            }
            Evento::MockupChiuso { mockup, .. } => {
                self.mockup.remove(mockup);
                String::new()
            }
            Evento::Uscita { id } => {
                self.chi.remove(id);
                self.cartelle.remove(id);
                self.mockup.retain(|_, (s, _)| s != id);
                self.dimentica(*id);
                String::new()
            }
            _ => String::new(),
        }
    }

    /// La variante `variante` del mockup aperto `mockup`, con la cartella della sua sessione.
    fn variante(&self, mockup: u64, variante: u32) -> Option<(protocollo::Variante, PathBuf)> {
        let (id, varianti) = self.mockup.get(&mockup)?;
        Some((varianti.get(variante as usize)?.clone(), self.cartelle.get(id)?.clone()))
    }

    /// L'evento del custode può andare al telefono? Mai ciò che resta sul Mac, e degli schermi
    /// solo quelli della sessione aperta.
    fn esce(&self, e: &Evento) -> bool {
        match e {
            Evento::Righe { id, .. } => self.guardata == Some(*id),
            e => evento_al_telefono(e),
        }
    }
}

/// La connessione al custode per un telefono: si iscrive, inoltra, e se il custode cade riprova
/// ogni mezzo secondo, si iscrive di nuovo e torna a guardare la stessa sessione.
#[allow(clippy::too_many_arguments)]
async fn collega_custode(
    dati: PathBuf,
    intervallo: Duration,
    mut rx_cu: Ricevente,
    tx_tel: Mittente,
    lento: Arc<tokio::sync::Notify>,
    breve: String,
    ricordo: Arc<Mutex<Ricordo>>,
    provenienza: String,
) {
    let mut avvisato = false;
    loop {
        let s = match connetti_custode(&dati).await {
            Ok(s) => s,
            Err(e) => {
                if !avvisato {
                    protocollo::guaio!("telefono {breve}: custode non raggiungibile ({e}), riprovo");
                    avvisato = true;
                }
                tokio::time::sleep(RIPROVA_CUSTODE).await;
                continue;
            }
        };
        avvisato = false;
        let (rd, mut wr) = tokio::io::split(s);
        let mut rd = LettoreRighe::nuovo(rd, RIGA_MAX);
        blocca(&ricordo).iscritto();
        // Prima la provenienza: ogni richiesta del telefono arriva dopo, già legata a lui.
        if wr.write_all(provenienza.as_bytes()).await.is_err() || wr.write_all(riga(&Richiesta::Iscriviti).as_bytes()).await.is_err() {
            tokio::time::sleep(RIPROVA_CUSTODE).await;
            continue;
        }
        let mut dos = Dosatore::nuovo(intervallo);
        loop {
            let prossima = dos.prossima();
            let fuori = tokio::select! {
                r = rd.riga() => match r {
                    Ok(Some(l)) => match serde_json::from_str::<Evento>(&l) {
                        Ok(e) => {
                            let (rimanda, passa) = {
                                let mut g = blocca(&ricordo);
                                let rimanda = g.osserva(&e);
                                // `Uscita` passa sempre: svuota anche l'attesa del dosatore.
                                (rimanda, matches!(e, Evento::Uscita { .. }) || g.esce(&e))
                            };
                            let fuori = if passa { dos.metti(e, Instant::now()) } else { Vec::new() };
                            if !rimanda.is_empty() && wr.write_all(rimanda.as_bytes()).await.is_err() {
                                break;
                            }
                            fuori
                        }
                        // Un evento che questa versione non conosce: si salta.
                        Err(_) => Vec::new(),
                    },
                    _ => break,
                },
                r = rx_cu.ricevi() => match r {
                    None => return,
                    Some(l) => {
                        if wr.write_all(l.as_bytes()).await.is_err() {
                            break;
                        }
                        Vec::new()
                    }
                },
                _ = async {
                    match prossima {
                        Some(t) => tokio::time::sleep_until(t.into()).await,
                        None => std::future::pending().await,
                    }
                } => dos.scadute(Instant::now()),
            };
            for e in fuori {
                // Lo schermo in attesa nel dosatore può essere di una sessione non più aperta.
                if matches!(e, Evento::Righe { .. }) && !blocca(&ricordo).esce(&e) {
                    continue;
                }
                if tx_tel.manda(riga(&e)).is_err() {
                    lento.notify_one();
                    return;
                }
            }
        }
        protocollo::nota!("telefono {breve}: il custode si è chiuso, riprovo");
        tokio::time::sleep(RIPROVA_CUSTODE).await;
    }
}

/// Il ponte governato dal custode sui tubi: comandi (`ComandoPonte`) da `ingresso`, notizie
/// (`NotiziaPonte`) su `uscita`, una riga JSON ciascuno. A fine ingresso (il custode ha chiuso
/// il tubo o non c'è più) il ponte si ferma.
pub async fn custodito(mut p: Ponte, ingresso: impl AsyncRead + Unpin, mut uscita: impl AsyncWrite + Unpin) {
    let mut conferme = p.conferme().expect("conferme del ponte già prese");
    let mut avvisi = p.avvisi().expect("avvisi del ponte già presi");
    let mut lettore = LettoreRighe::nuovo(ingresso, 64 * 1024);
    let mut attese: HashMap<u64, oneshot::Sender<bool>> = HashMap::new();
    let scade_s = p.validita.as_secs().min(u64::from(u32::MAX)) as u32;
    let mut manda = async |n: NotiziaPonte| uscita.write_all(riga(&n).as_bytes()).await.is_ok() && uscita.flush().await.is_ok();
    let push = |p: &Ponte| {
        let (apns, fcm, errore) = p.stato_push();
        NotiziaPonte::StatoPush { apns, fcm, errore }
    };
    if !manda(NotiziaPonte::Pronto).await || !manda(push(&p)).await {
        return p.ferma().await;
    }
    loop {
        let n = tokio::select! {
            r = lettore.riga() => match r {
                Ok(Some(l)) => match serde_json::from_str::<ComandoPonte>(&l) {
                    Err(_) => Some(NotiziaPonte::Errore { messaggio: "comando del ponte non valido".into() }),
                    Ok(ComandoPonte::Invito) => Some(match p.invito().await {
                        Ok(q) => NotiziaPonte::Invito { url: q.in_url(), scade_s },
                        Err(e) => NotiziaPonte::Errore { messaggio: e },
                    }),
                    Ok(ComandoPonte::AnnullaInvito) => {
                        p.annulla_invito();
                        None
                    }
                    Ok(ComandoPonte::Conferma { abbinamento, si }) => match attese.remove(&abbinamento) {
                        // Il telefono può essere già andato: l'esito arriva dal ponte stesso.
                        Some(tx) => {
                            let _ = tx.send(si);
                            None
                        }
                        None => Some(NotiziaPonte::AbbinamentoChiuso { abbinamento, esito: "abbinamento già chiuso".into() }),
                    },
                    Ok(ComandoPonte::Dispositivi) => Some(NotiziaPonte::Dispositivi { dispositivi: p.dispositivi() }),
                    Ok(ComandoPonte::Revoca { chiave }) => match p.revoca(&chiave) {
                        Ok(_) => Some(NotiziaPonte::Dispositivi { dispositivi: p.dispositivi() }),
                        Err(e) => Some(NotiziaPonte::Errore { messaggio: format!("revoca non salvata: {e}") }),
                    },
                    Ok(ComandoPonte::Credenziali { apns, fcm }) => Some(match p.credenziali(apns, fcm.map(|s| s.0)) {
                        Ok(()) => push(&p),
                        Err(e) => {
                            let (apns, fcm, _) = p.stato_push();
                            NotiziaPonte::StatoPush { apns, fcm, errore: Some(e) }
                        }
                    }),
                    Ok(ComandoPonte::ProvaNotifica) => {
                        p.prova_notifica();
                        None
                    }
                },
                // Tubo chiuso o rotto: il custode non c'è più.
                _ => break,
            },
            Some(d) = conferme.recv() => {
                attese.insert(d.abbinamento, d.rispondi);
                Some(NotiziaPonte::DaConfermare { abbinamento: d.abbinamento, nome: d.nome, codice: d.codice })
            }
            Some(a) = avvisi.recv() => match a {
                Avviso::Esito { abbinamento, esito } => {
                    attese.remove(&abbinamento);
                    Some(NotiziaPonte::AbbinamentoChiuso { abbinamento, esito })
                }
                Avviso::Dispositivi => Some(NotiziaPonte::Dispositivi { dispositivi: p.dispositivi() }),
                Avviso::Push => Some(push(&p)),
            },
        };
        if let Some(n) = n
            && !manda(n).await
        {
            break;
        }
    }
    protocollo::nota!("ponte: tubo del custode chiuso, mi fermo");
    p.ferma().await;
}

/// Gli indirizzi diretti che vanno nel QR. Tutti insieme (IPv6 compresi) rendono il QR così fitto
/// che la fotocamera del telefono non lo legge. Con il relay bastano pochi IPv4 della rete di casa:
/// gli altri il telefono li scopre da solo dopo il primo contatto. Senza relay servono gli
/// indirizzi diretti: prima gli IPv4 privati, poi gli altri IPv4, gli IPv6 solo se non c'è altro.
pub(crate) fn indirizzi_per_qr(tutti: &[SocketAddr], con_relay: bool) -> Vec<SocketAddr> {
    let quanti = if con_relay { 2 } else { 4 };
    let privato = |a: &SocketAddr| matches!(a.ip(), std::net::IpAddr::V4(ip) if ip.is_private());
    let mut scelti: Vec<SocketAddr> = tutti.iter().filter(|a| privato(a)).copied().collect();
    if !con_relay {
        scelti.extend(tutti.iter().filter(|a| a.is_ipv4() && !privato(a)).copied());
        if scelti.is_empty() {
            scelti.extend(tutti.iter().filter(|a| a.is_ipv6()).copied());
        }
    }
    scelti.dedup();
    scelti.truncate(quanti);
    scelti
}

#[cfg(test)]
mod prove_qr {
    use super::*;

    fn tanti() -> Vec<SocketAddr> {
        [
            "[2a01:e11:5004:1a90:1c2b:3d4e:5f60:7182]:53211",
            "[2a01:e11:5004:1a90:aaaa:bbbb:cccc:dddd]:53211",
            "[fd00::1c2b:3d4e:5f60:7182]:53211",
            "[fe80::1c2b:3d4e:5f60:7182%7]:53211",
            "[2a01:e11:5004:1a90::1]:53211",
            "[fd7a:115c:a1e0::1]:53211",
            "192.168.1.23:53210",
            "100.101.102.103:53210",
            "10.0.0.5:53210",
            "172.17.0.1:53210",
            "93.40.1.2:53210",
        ]
        .iter()
        .filter_map(|s| s.parse().ok())
        .collect()
    }

    #[test]
    fn con_il_relay_solo_due_ipv4_privati() {
        let s = indirizzi_per_qr(&tanti(), true);
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|a| matches!(a.ip(), std::net::IpAddr::V4(ip) if ip.is_private())), "{s:?}");
    }

    #[test]
    fn senza_relay_ipv4_prima_e_ipv6_solo_se_non_c_e_altro() {
        let s = indirizzi_per_qr(&tanti(), false);
        assert_eq!(s.len(), 4);
        assert!(s.iter().all(SocketAddr::is_ipv4), "{s:?}");
        let solo6: Vec<SocketAddr> = tanti().into_iter().filter(SocketAddr::is_ipv6).collect();
        assert!(!indirizzi_per_qr(&solo6, false).is_empty());
    }

    /// Il QR con tutti gli indirizzi era oltre la versione 25: la fotocamera non lo leggeva.
    #[test]
    fn il_qr_resta_leggibile() {
        let q = InvitoQr {
            v: 1,
            nodo: "8f3c2a91d0e4b7c65a1f9e2d3c4b5a6978877665544332211ffeeddccbbaa99".into(),
            relay: Some("https://euc1-1.relay.n0.iroh-canary.iroh.link./".into()),
            ind: indirizzi_per_qr(&tanti(), true).iter().map(|a| a.to_string()).collect(),
            invito: "4d2f9a7c1e8b3d6f0a5c2e9b7d4f1a8c".into(),
            nome: "MacBook Pro dello studio".into(),
            n0: true,
        };
        let codice = qrcode::QrCode::new(q.in_url().as_bytes()).expect("QR");
        assert!(codice.width() <= 65, "QR troppo fitto: {} moduli per lato", codice.width());
    }
}

#[cfg(test)]
mod prove_ricordo {
    use super::*;
    use protocollo::{Info, Sintesi};

    fn info(id: u64, uuid: &str) -> Info {
        Info { id, cartella: "/p/x".into(), nome: "x".into(), uuid: uuid.into(), sintesi: Sintesi::AspettaTe, libera: false, coordinatore: false, sola_lettura: false, locale: None, codex: false, goose: false }
    }

    #[test]
    fn ferme_solo_alle_stesse_sessioni() {
        let mut r = Ricordo::default();
        r.osserva(&Evento::Sessioni { sessioni: vec![info(1, "a"), info(2, "b")] });
        r.nota(&Richiesta::Ferma { id: 1, ferma: true });
        r.nota(&Richiesta::Ferma { id: 2, ferma: true });
        r.nota(&Richiesta::Schermo { id: 2 });
        // Il custode si riavvia: l'id 1 è la stessa sessione, il 2 è un'altra.
        r.iscritto();
        assert_eq!(r.osserva(&Evento::Fatto), "");
        let s = r.osserva(&Evento::Sessioni { sessioni: vec![info(1, "a"), info(2, "altra")] });
        assert_eq!(s, riga(&Richiesta::Ferma { id: 1, ferma: true }));
        assert_eq!(r.guardata, None, "lo schermo di un'altra sessione non si riapre");
        assert!(!r.ferme.contains(&2));
        // Un secondo `Sessioni` non rimanda di nuovo.
        assert_eq!(r.osserva(&Evento::Sessioni { sessioni: vec![info(1, "a")] }), "");
    }

    #[test]
    fn stessa_sessione_ritrovata() {
        let mut r = Ricordo::default();
        r.osserva(&Evento::Aperta { info: info(3, "c") });
        r.nota(&Richiesta::Schermo { id: 3 });
        r.iscritto();
        let s = r.osserva(&Evento::Sessioni { sessioni: vec![info(3, "c")] });
        assert_eq!(s, riga(&Richiesta::Schermo { id: 3 }));
        assert_eq!(r.guardata, Some(3));
    }
}
