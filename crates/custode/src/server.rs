//! Socket, clienti e invio degli schermi.

use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use protocollo::{Evento, Info, Linea, Richiesta, leggi_riga};

use crate::Config;
use crate::hook;
use crate::sessione::{Avvio, Schermo, Sessione};

pub const FOTOGRAMMA: Duration = Duration::from_millis(16);
/// Eventi in coda per un cliente prima di considerarlo perso.
const CODA: usize = 256;
/// Una scrittura bloccata oltre questo tempo disconnette il cliente.
const SCRITTURA_MAX: Duration = Duration::from_secs(2);
/// Byte accettati in un solo invio di tasti.
pub const TASTI_MAX: usize = 1024 * 1024;

pub struct Cliente {
    coda: SyncSender<String>,
    flusso: UnixStream,
    iscritto: AtomicBool,
    morto: AtomicBool,
    /// Ultimo schermo mandato, per le sessioni che questo cliente guarda.
    viste: Mutex<HashMap<u64, Schermo>>,
}

impl Cliente {
    /// Mette in coda un evento. Coda piena: il cliente resta indietro e viene chiuso.
    pub fn manda(&self, e: &Evento) -> bool {
        if self.morto.load(Ordering::Acquire) {
            return false;
        }
        let mut riga = serde_json::to_string(e).expect("evento serializzabile");
        riga.push('\n');
        match self.coda.try_send(riga) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.chiudi();
                false
            }
        }
    }

    fn chiudi(&self) {
        self.morto.store(true, Ordering::Release);
        let _ = self.flusso.shutdown(Shutdown::Both);
    }
}

pub struct Condiviso {
    pub sessioni: Mutex<Vec<Arc<Sessione>>>,
    pub clienti: Mutex<Vec<Arc<Cliente>>>,
    pub prossimo: AtomicU64,
    pub cfg: Config,
    pub fine: AtomicBool,
    /// Chiamata dopo ogni apertura e chiusura, per salvare lo stato.
    pub salva: Box<dyn Fn(&Condiviso) + Send + Sync>,
}

impl Condiviso {
    pub fn sessioni(&self) -> Vec<Arc<Sessione>> {
        self.sessioni.lock().unwrap().clone()
    }

    fn trova(&self, id: u64) -> Option<Arc<Sessione>> {
        self.sessioni.lock().unwrap().iter().find(|s| s.id == id).cloned()
    }

    fn elenco(&self) -> Vec<Info> {
        // Copie degli Arc sotto il mutex globale, lettura fuori.
        self.sessioni().iter().map(|s| s.info()).collect()
    }

    pub fn a_tutti(&self, e: &Evento) {
        let clienti = self.clienti.lock().unwrap().clone();
        for c in clienti.iter().filter(|c| c.iscritto.load(Ordering::Acquire)) {
            c.manda(e);
        }
    }

    /// Apre una sessione con id, uuid e cartella dati; `riprendi` usa `--resume`.
    pub fn apri(&self, id: u64, cartella: &Path, uuid: &str, riprendi: bool) -> std::io::Result<Arc<Sessione>> {
        let segreto = uuid::Uuid::new_v4().simple().to_string();
        let dir = self.cfg.dati.join("sessioni").join(id.to_string());
        let impostazioni = hook::scrivi_impostazioni(&dir, &self.cfg.regia)?;
        let s = Arc::new(Sessione::apri(Avvio {
            id,
            cartella,
            uuid,
            segreto: &segreto,
            riprendi,
            impostazioni: &impostazioni,
            dati: &self.cfg.dati,
            comando: &self.cfg.comando,
        })?);
        self.sessioni.lock().unwrap().push(s.clone());
        Ok(s)
    }
}

fn errore(m: impl Into<String>) -> Evento {
    Evento::Errore { messaggio: m.into() }
}

/// Differenza tra l'ultimo schermo mandato e quello nuovo; `None` se uguali.
fn differenza(id: u64, prima: Option<&Schermo>, ora: &Schermo) -> Option<Evento> {
    let completo = prima.is_none_or(|p| p.cols != ora.cols || p.righe != ora.righe);
    let linee: Vec<(u16, Linea)> = ora
        .linee
        .iter()
        .enumerate()
        .filter(|(i, l)| completo || prima.and_then(|p| p.linee.get(*i)) != Some(*l))
        .map(|(i, l)| (i as u16, l.clone()))
        .collect();
    if !completo && linee.is_empty() && prima.is_some_and(|p| p.cursore == ora.cursore) {
        return None;
    }
    Some(Evento::Righe { id, cols: ora.cols, righe: ora.righe, cursore: ora.cursore, completo, linee })
}

fn rispondi(st: &Condiviso, cliente: &Arc<Cliente>, r: Richiesta) -> Option<Evento> {
    match r {
        Richiesta::Iscriviti => {
            cliente.iscritto.store(true, Ordering::Release);
            Some(Evento::Sessioni { sessioni: st.elenco() })
        }
        Richiesta::Elenco => Some(Evento::Sessioni { sessioni: st.elenco() }),
        Richiesta::Apri { cartella } => {
            let id = st.prossimo.fetch_add(1, Ordering::AcqRel);
            let uuid = uuid::Uuid::new_v4().to_string();
            match st.apri(id, &cartella, &uuid, false) {
                Ok(s) => {
                    (st.salva)(st);
                    let e = Evento::Aperta { info: s.info() };
                    st.a_tutti(&e);
                    // Chi l'ha chiesta e non è iscritto riceve comunque la risposta.
                    (!cliente.iscritto.load(Ordering::Acquire)).then_some(e)
                }
                Err(e) => Some(errore(format!("apertura di {}: {e}", cartella.display()))),
            }
        }
        Richiesta::Chiudi { id } => match st.trova(id) {
            Some(s) => {
                s.chiudi();
                Some(Evento::Fatto)
            }
            None => Some(errore(format!("sessione {id} inesistente"))),
        },
        Richiesta::Tasti { id, b64 } => {
            let Some(s) = st.trova(id) else { return Some(errore(format!("sessione {id} inesistente"))) };
            match base64::engine::general_purpose::STANDARD.decode(b64) {
                Ok(b) if b.len() > crate::server::TASTI_MAX => Some(errore("troppi tasti in un solo invio")),
                Ok(b) => {
                    s.tasti(b);
                    None
                }
                Err(e) => Some(errore(format!("base64: {e}"))),
            }
        }
        Richiesta::Dimensione { id, cols, righe } => match st.trova(id) {
            Some(s) => {
                s.dimensione(cols, righe);
                None
            }
            None => Some(errore(format!("sessione {id} inesistente"))),
        },
        Richiesta::Schermo { id } => match st.trova(id) {
            Some(s) => {
                let ora = s.istantanea();
                let e = differenza(id, None, &ora);
                cliente.viste.lock().unwrap().insert(id, ora);
                e
            }
            None => Some(errore(format!("sessione {id} inesistente"))),
        },
        Richiesta::Segnale { id, segreto, evento } => {
            let Some(s) = st.trova(id) else { return Some(errore("segnale rifiutato")) };
            if s.segreto.len() != segreto.len() || !s.segreto.bytes().zip(segreto.bytes()).fold(true, |ok, (a, b)| ok & (a == b)) {
                return Some(errore("segnale rifiutato"));
            }
            let (prima, dopo) = {
                let mut stato = s.stato.lock().unwrap();
                let prima = stato.sintesi();
                stato.applica(&evento);
                (prima, stato.sintesi())
            };
            if prima != dopo {
                st.a_tutti(&Evento::Stato { id, sintesi: dopo });
            }
            Some(Evento::Fatto)
        }
    }
}

pub fn servi_cliente(st: Arc<Condiviso>, flusso: UnixStream) {
    let (Ok(lettura), Ok(scrittura)) = (flusso.try_clone(), flusso.try_clone()) else { return };
    let _ = scrittura.set_write_timeout(Some(SCRITTURA_MAX));
    let (tx, rx) = sync_channel::<String>(CODA);
    let cliente = Arc::new(Cliente {
        coda: tx,
        flusso,
        iscritto: AtomicBool::new(false),
        morto: AtomicBool::new(false),
        viste: Mutex::new(HashMap::new()),
    });
    // Scrittore dedicato: chi legge le richieste non si blocca mai su una finestra lenta.
    let c = cliente.clone();
    thread::spawn(move || {
        let mut w = scrittura;
        for riga in rx {
            if w.write_all(riga.as_bytes()).is_err() {
                c.chiudi();
                break;
            }
        }
    });
    st.clienti.lock().unwrap().push(cliente.clone());
    let mut r = BufReader::new(lettura);
    while let Ok(Some(riga)) = leggi_riga(&mut r) {
        if riga.trim().is_empty() {
            continue;
        }
        let risposta = match serde_json::from_str::<Richiesta>(&riga) {
            Ok(q) => rispondi(&st, &cliente, q),
            Err(e) => Some(errore(format!("richiesta non valida: {e}"))),
        };
        if let Some(e) = risposta
            && !cliente.manda(&e)
        {
            break;
        }
    }
    cliente.chiudi();
    st.clienti.lock().unwrap().retain(|c| !Arc::ptr_eq(c, &cliente));
}

/// Ogni 16 ms: righe cambiate a chi le guarda, uscite a tutti.
pub fn fotogrammi(st: Arc<Condiviso>) {
    while !st.fine.load(Ordering::Acquire) {
        thread::sleep(FOTOGRAMMA);
        let clienti: Vec<Arc<Cliente>> = st.clienti.lock().unwrap().clone();
        let mut uscite = Vec::new();
        for s in st.sessioni() {
            if s.proxy.cambiato.swap(false, Ordering::AcqRel) {
                let guardano: Vec<&Arc<Cliente>> =
                    clienti.iter().filter(|c| c.viste.lock().unwrap().contains_key(&s.id)).collect();
                if !guardano.is_empty() {
                    let ora = s.istantanea();
                    for c in guardano {
                        let e = {
                            let mut viste = c.viste.lock().unwrap();
                            let e = differenza(s.id, viste.get(&s.id), &ora);
                            viste.insert(s.id, ora.clone());
                            e
                        };
                        if let Some(e) = e {
                            c.manda(&e);
                        }
                    }
                }
            }
            if s.proxy.uscito.load(Ordering::Acquire) && !s.uscita_annunciata.swap(true, Ordering::AcqRel) {
                uscite.push(s.id);
            }
        }
        if !uscite.is_empty() {
            st.sessioni.lock().unwrap().retain(|s| !uscite.contains(&s.id));
            (st.salva)(&st);
            for id in uscite {
                for c in &clienti {
                    c.viste.lock().unwrap().remove(&id);
                }
                st.a_tutti(&Evento::Uscita { id });
            }
        }
        st.clienti.lock().unwrap().retain(|c| !c.morto.load(Ordering::Acquire));
    }
}
