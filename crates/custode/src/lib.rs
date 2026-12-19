//! Il custode di Regia: possiede le sessioni e i loro terminali, riceve gli hook,
//! parla con finestre e comandi su un socket locale privato.

pub mod hook;
pub mod server;
pub mod sessione;

use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use server::Condiviso;

/// Che cosa gira in una sessione.
#[derive(Clone, Debug)]
pub enum Comando {
    /// `claude --session-id <uuid> --settings <file>` (o `--resume <uuid>`), da una shell di login.
    Claude,
    /// Comando di shell senza argomenti, per le prove.
    Shell(String),
    /// Programma avviato con gli stessi argomenti di `claude`, per le prove.
    Programma(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Cartella dei dati: socket, lock, stato, impostazioni delle sessioni.
    pub dati: PathBuf,
    pub comando: Comando,
    /// Percorso del comando `regia`, chiamato dagli hook.
    pub regia: PathBuf,
}

/// `~/Library/Application Support/Regia`.
pub fn dati_predefiniti() -> PathBuf {
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    casa.join("Library/Application Support/Regia")
}

pub struct Custode {
    st: Arc<Condiviso>,
    socket: PathBuf,
    ascolto: Option<JoinHandle<()>>,
    fotogrammi: Option<JoinHandle<()>>,
    _lock: File,
}

impl Custode {
    pub fn avvia(cfg: Config) -> io::Result<Custode> {
        std::fs::create_dir_all(&cfg.dati)?;
        // Solo la cartella dei dati di Regia, che Regia crea e possiede.
        std::fs::set_permissions(&cfg.dati, std::fs::Permissions::from_mode(0o700))?;
        let lock = File::create(cfg.dati.join("custode.lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(io::ErrorKind::AddrInUse, "custode già in esecuzione"));
            }
            Err(TryLockError::Error(e)) => return Err(e),
        }
        let socket = cfg.dati.join("custode.sock");
        // Con il lock in mano, un socket rimasto è di un custode morto.
        let _ = std::fs::remove_file(&socket);
        let ascolto = UnixListener::bind(&socket)?;
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        let st = Arc::new(Condiviso {
            sessioni: Mutex::new(Vec::new()),
            clienti: Mutex::new(Vec::new()),
            prossimo: AtomicU64::new(1),
            cfg,
            fine: AtomicBool::new(false),
            salva: Box::new(|_| {}),
        });
        let s = st.clone();
        let fotogrammi = thread::spawn(move || server::fotogrammi(s));
        let s = st.clone();
        let filo = thread::spawn(move || {
            for flusso in ascolto.incoming() {
                if s.fine.load(Ordering::Acquire) {
                    break;
                }
                if let Ok(f) = flusso {
                    let s = s.clone();
                    thread::spawn(move || server::servi_cliente(s, f));
                }
            }
        });
        Ok(Custode { st, socket, ascolto: Some(filo), fotogrammi: Some(fotogrammi), _lock: lock })
    }

    /// Chiude le sessioni e i clienti, toglie il socket.
    pub fn ferma(mut self) {
        self.st.fine.store(true, Ordering::Release);
        let _ = UnixStream::connect(&self.socket);
        if let Some(h) = self.ascolto.take() {
            let _ = h.join();
        }
        if let Some(h) = self.fotogrammi.take() {
            let _ = h.join();
        }
        for s in self.st.sessioni() {
            s.chiudi();
        }
        for c in self.st.clienti.lock().unwrap().iter() {
            let _ = c.manda(&protocollo::Evento::Fatto);
        }
        let _ = std::fs::remove_file(&self.socket);
    }
}
