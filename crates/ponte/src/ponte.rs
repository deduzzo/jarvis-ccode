//! Il ponte su iroh: accetta i telefoni, li abbina o li riconosce, e per ciascuno apre una
//! connessione al custode come fa la finestra, filtrando le richieste e dosando gli schermi.

use crate::archivio::{Archivio, Dispositivo};
use crate::dosatore::Dosatore;
use crate::filtro::{Livello, ammessa};
use iroh::endpoint::{Connection, Incoming, RecvStream, SendStream, presets};
use iroh::{Endpoint, RelayMode, RelayUrl, SecretKey};
use protocollo::asincrono::{ErroreRiga, LettoreRighe};
use protocollo::telefono::{ALPN, Accoglienza, InvitoQr, Saluto, codice_conferma, nuovo_invito};
use protocollo::{Evento, RIGA_MAX, Richiesta};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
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
}

/// Un abbinamento che aspetta la decisione dell'utente sul Mac.
pub struct DaConfermare {
    pub nome: String,
    pub codice: String,
    pub rispondi: oneshot::Sender<bool>,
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
    /// La chiave pubblica del ponte, come nel QR.
    io: String,
}

pub struct Ponte {
    endpoint: Endpoint,
    c: Arc<Condiviso>,
    relay: Relay,
    conferme: Option<mpsc::Receiver<DaConfermare>>,
    ascolto: tokio::task::JoinHandle<()>,
}

fn blocca<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Confronto che non si ferma al primo byte diverso.
fn uguali(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Il nome del telefono come lo mostra il Mac: senza caratteri di controllo, al più 64 caratteri.
fn nome_pulito(n: &str) -> String {
    let n: String = n.chars().filter(|c| !c.is_control()).take(64).collect();
    if n.trim().is_empty() { "telefono".into() } else { n }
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
            Relay::Proprio(u) => {
                let u: RelayUrl = u.parse().map_err(|e| format!("relay non valido: {e}"))?;
                Endpoint::builder(presets::N0).relay_mode(RelayMode::custom([u]))
            }
        };
        let endpoint = b.secret_key(segreto).alpns(vec![ALPN.to_vec()]).bind().await.map_err(|e| format!("rete del ponte: {e}"))?;
        let (tx, rx) = mpsc::channel(4);
        let c = Arc::new(Condiviso {
            dati: o.dati,
            nome_mac: o.nome_mac,
            intervallo: o.intervallo,
            validita: o.validita_invito,
            archivio,
            invito: Mutex::new(None),
            collegati: Mutex::new(HashMap::new()),
            conferme: tx,
            io: endpoint.id().to_string(),
        });
        protocollo::nota!("ponte in ascolto come {} (relay {:?})", endpoint.id().fmt_short(), o.relay);
        let ascolto = tokio::spawn({
            let (endpoint, c) = (endpoint.clone(), c.clone());
            async move {
                while let Some(inc) = endpoint.accept().await {
                    tokio::spawn(servi(c.clone(), inc));
                }
            }
        });
        Ok(Ponte { endpoint, c, relay: o.relay, conferme: Some(rx), ascolto })
    }

    /// Un invito nuovo per il QR; quello di prima non vale più.
    pub async fn invito(&self) -> Result<InvitoQr, String> {
        if self.relay != Relay::Nessuno {
            // Con il relay, l'indirizzo del QR lo deve contenere.
            let _ = tokio::time::timeout(Duration::from_secs(10), self.endpoint.online()).await;
        }
        let addr = self.endpoint.addr();
        let mut ind: Vec<String> = addr.ip_addrs().map(|a| a.to_string()).collect();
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

    /// Toglie il dispositivo dall'elenco e chiude subito le sue connessioni. `true` se presente.
    /// Le connessioni si chiudono anche se l'archivio dà errore: l'errore arriva a chi revoca.
    pub fn revoca(&self, chiave: &str) -> Result<bool, String> {
        let esito = self.c.archivio.revoca(chiave);
        let aperte = blocca(&self.c.collegati).remove(chiave).unwrap_or_default();
        for conn in &aperte {
            conn.close(2u32.into(), b"revocato");
        }
        match &esito {
            Ok(_) => protocollo::nota!("dispositivo revocato ({} connessioni chiuse)", aperte.len()),
            Err(e) => protocollo::guaio!("revoca non salvata ({e}); {} connessioni chiuse comunque", aperte.len()),
        }
        esito
    }

    pub async fn ferma(self) {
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
            protocollo::nota!("telefono {breve}: abbinamento chiesto, aspetto la conferma sul Mac");
            let (tx, rx) = oneshot::channel();
            if c.conferme.send(DaConfermare { nome: nome.clone(), codice, rispondi: tx }).await.is_err() {
                return rifiuta(&conn, send, &breve, "il Mac non può confermare adesso").await;
            }
            if !matches!(tokio::time::timeout(ATTESA_CONFERMA, rx).await, Ok(Ok(true))) {
                return rifiuta(&conn, send, &breve, "abbinamento non confermato sul Mac").await;
            }
            let abbinato = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            // Decisione dell'utente: ogni telefono abbinato ha il controllo completo.
            if let Err(e) = c.archivio.aggiungi(Dispositivo { chiave: chiave.clone(), nome, livello: Livello::Completo, abbinato }) {
                protocollo::guaio!("abbinamento non salvato: {e}");
                return rifiuta(&conn, send, &breve, "il Mac non è riuscito a salvare l'abbinamento").await;
            }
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
    if send.write_all(riga(&Accoglienza::Benvenuto { nome_mac: c.nome_mac.clone() }).as_bytes()).await.is_err() {
        return;
    }
    lettore.limite(RIGA_MAX);
    sessione(c, conn, send, lettore, chiave, breve, livello).await;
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

/// Un telefono riconosciuto: righe del telefono → filtro → custode; eventi del custode →
/// dosatore → telefono.
async fn sessione(c: Arc<Condiviso>, conn: Connection, mut send: SendStream, mut lettore: LettoreRighe<RecvStream>, chiave: String, breve: String, livello: Livello) {
    blocca(&c.collegati).entry(chiave.clone()).or_default().push(conn.clone());
    // Revocato fra il controllo e la registrazione: si chiude qui.
    if !matches!(c.archivio.cerca(&chiave), Ok(Some(_))) {
        conn.close(2u32.into(), b"revocato");
    }
    protocollo::nota!("telefono {breve}: collegato (livello {livello:?})");

    let (tx_tel, mut rx_tel) = mpsc::channel::<String>(1024);
    let scrittore = tokio::spawn(async move {
        while let Some(l) = rx_tel.recv().await {
            if send.write_all(l.as_bytes()).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });
    let (tx_cu, rx_cu) = mpsc::channel::<String>(1024);
    let ricordo = Arc::new(Mutex::new(Ricordo::default()));
    let custode = tokio::spawn(collega_custode(c.dati.join("custode.sock"), c.intervallo, rx_cu, tx_tel.clone(), breve.clone(), ricordo.clone()));

    let chiusura = loop {
        tokio::select! {
            _ = conn.closed() => break None,
            r = lettore.riga() => match r {
                Ok(None) => break None,
                Err(ErroreRiga::TroppoLunga) => break Some("riga troppo lunga: collegamento chiuso"),
                Err(ErroreRiga::Flusso(_)) => break None,
                Ok(Some(l)) => match serde_json::from_str::<Richiesta>(&l) {
                    Err(_) => break Some("richiesta non valida: collegamento chiuso"),
                    Ok(r) => {
                        let nome = op(&r);
                        let id = sessione_di(&r).map(|i| format!(" sessione {i}")).unwrap_or_default();
                        if !ammessa(&r, livello) {
                            protocollo::nota!("telefono {breve}: {nome}{id} rifiutata dal filtro");
                            let _ = tx_tel.send(errore(format!("Dal telefono non si può: {nome}"))).await;
                            continue;
                        }
                        if protocollo::diario::frequente_richiesta(&r) {
                            protocollo::traccia!("telefono {breve}: {nome}{id} lunghezza {}", l.len());
                        } else {
                            protocollo::nota!("telefono {breve}: {nome}{id} lunghezza {}", l.len());
                        }
                        blocca(&ricordo).nota(&r);
                        if tx_cu.send(riga(&r)).await.is_err() {
                            break None;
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
        let _ = tx_tel.send(errore(m)).await;
    }
    drop(tx_tel);
    let _ = tokio::time::timeout(Duration::from_secs(2), scrittore).await;
    // Il telefono legge l'ultimo messaggio e chiude lui; altrimenti si chiude qui.
    let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
    conn.close(0u32.into(), b"fine");
    if let Some(v) = blocca(&c.collegati).get_mut(&chiave) {
        v.retain(|x| x.stable_id() != conn.stable_id());
    }
    protocollo::nota!("telefono {breve}: scollegato");
}

/// Ciò che il custode lega alla connessione e dimentica quando cade: le sessioni guardate
/// (`Schermo`) e quelle tenute ferme (`Ferma`). Dopo una nuova iscrizione si rimandano.
#[derive(Default)]
struct Ricordo {
    guardate: std::collections::BTreeSet<u64>,
    ferme: std::collections::BTreeSet<u64>,
}

impl Ricordo {
    fn nota(&mut self, r: &Richiesta) {
        match r {
            Richiesta::Schermo { id } => {
                self.guardate.insert(*id);
            }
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
        self.guardate.remove(&id);
        self.ferme.remove(&id);
    }

    /// Le richieste da rimandare dopo `Iscriviti`.
    fn da_rimandare(&self) -> String {
        let mut s = String::new();
        for &id in &self.ferme {
            s.push_str(&riga(&Richiesta::Ferma { id, ferma: true }));
        }
        for &id in &self.guardate {
            s.push_str(&riga(&Richiesta::Schermo { id }));
        }
        s
    }
}

/// La connessione al custode per un telefono: si iscrive, inoltra, e se il custode cade riprova
/// ogni mezzo secondo, si iscrive di nuovo e torna a guardare le stesse sessioni.
async fn collega_custode(sock: PathBuf, intervallo: Duration, mut rx_cu: mpsc::Receiver<String>, tx_tel: mpsc::Sender<String>, breve: String, ricordo: Arc<Mutex<Ricordo>>) {
    let mut avvisato = false;
    loop {
        let s = match tokio::net::UnixStream::connect(&sock).await {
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
        let (rd, mut wr) = s.into_split();
        let mut rd = LettoreRighe::nuovo(rd, RIGA_MAX);
        let iscrizione = riga(&Richiesta::Iscriviti) + &blocca(&ricordo).da_rimandare();
        if wr.write_all(iscrizione.as_bytes()).await.is_err() {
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
                            if let Evento::Uscita { id } = e {
                                blocca(&ricordo).dimentica(id);
                            }
                            dos.metti(e, Instant::now())
                        }
                        // Un evento che questa versione non conosce: si salta.
                        Err(_) => Vec::new(),
                    },
                    _ => break,
                },
                r = rx_cu.recv() => match r {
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
                if tx_tel.send(riga(&e)).await.is_err() {
                    return;
                }
            }
        }
        protocollo::nota!("telefono {breve}: il custode si è chiuso, riprovo");
        tokio::time::sleep(RIPROVA_CUSTODE).await;
    }
}
