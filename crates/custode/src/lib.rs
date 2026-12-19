//! Il custode di Regia: possiede le sessioni e i loro terminali, riceve gli hook,
//! parla con finestre e comandi su un socket locale privato.

pub mod hook;
pub mod server;
pub mod sessione;
pub mod stato_file;

use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use server::{Condiviso, Porta};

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
    /// Dove Claude Code salva le conversazioni (`~/.claude/projects`).
    pub conversazioni: PathBuf,
}

/// `$CLAUDE_CONFIG_DIR/projects`, altrimenti `~/.claude/projects`.
pub fn conversazioni_predefinite() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) => PathBuf::from(d).join("projects"),
        None => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".claude/projects"),
    }
}

/// Claude Code ha salvato la conversazione `uuid`? Una sessione senza messaggi non viene salvata,
/// e `--resume` su di lei fallirebbe.
fn conversazione_salvata(radice: &std::path::Path, uuid: &str) -> bool {
    let nome = format!("{uuid}.jsonl");
    std::fs::read_dir(radice)
        .map(|voci| voci.flatten().any(|v| v.path().join(&nome).is_file()))
        .unwrap_or(false)
}

/// `~/Library/Application Support/Regia`.
pub fn dati_predefiniti() -> PathBuf {
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    casa.join("Library/Application Support/Regia")
}

pub struct Custode {
    st: Arc<Condiviso>,
    socket: [PathBuf; 2],
    fili: Vec<JoinHandle<()>>,
    _lock: File,
}

fn ascolta(st: Arc<Condiviso>, ascolto: UnixListener, porta: Porta) -> JoinHandle<()> {
    thread::spawn(move || {
        for flusso in ascolto.incoming() {
            if st.fine.load(Ordering::Acquire) {
                break;
            }
            if let Ok(f) = flusso {
                let s = st.clone();
                thread::spawn(move || server::servi_cliente(s, f, porta));
            }
        }
    })
}

impl Custode {
    pub fn avvia(mut cfg: Config) -> io::Result<Custode> {
        std::fs::create_dir_all(&cfg.dati)?;
        // Assoluta: le sessioni partono in altre cartelle e gli hook devono ritrovarla.
        cfg.dati = std::fs::canonicalize(&cfg.dati)?;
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
        let socket = [cfg.dati.join("custode.sock"), cfg.dati.join("segnali.sock")];
        let mut ascolti = Vec::new();
        for s in &socket {
            // Con il lock in mano, un socket rimasto è di un custode morto.
            let _ = std::fs::remove_file(s);
            ascolti.push(UnixListener::bind(s)?);
            std::fs::set_permissions(s, std::fs::Permissions::from_mode(0o600))?;
        }
        let (tx, rx) = channel();
        let st = Arc::new(Condiviso {
            sessioni: Mutex::new(Vec::new()),
            clienti: Mutex::new(Vec::new()),
            prossimo: AtomicU64::new(1),
            cfg,
            fine: AtomicBool::new(false),
            ordini: Mutex::new(tx),
            figli: Mutex::new(Default::default()),
        });
        // Riprende le sessioni salvate, ciascuna nella sua cartella con `--resume`.
        let salvato = stato_file::StatoFile::carica(&st.cfg.dati.join("stato.json"));
        let massimo = salvato.sessioni.iter().map(|s| s.id + 1).max().unwrap_or(1);
        st.prossimo.store(salvato.prossimo_id.max(massimo), Ordering::Release);
        for s in &salvato.sessioni {
            match st.apri(s.id, &s.cartella, &s.uuid, conversazione_salvata(&st.cfg.conversazioni, &s.uuid)) {
                Ok(sessione) => st.sessioni.lock().unwrap().push(sessione),
                Err(e) => eprintln!("sessione {} non ripresa ({}): {e}", s.id, s.cartella.display()),
            }
        }
        st.salva();
        let s = st.clone();
        let mut fili = vec![thread::spawn(move || server::regista(s, rx))];
        let mut a = ascolti.into_iter();
        fili.push(ascolta(st.clone(), a.next().unwrap(), Porta::Comandi));
        fili.push(ascolta(st.clone(), a.next().unwrap(), Porta::Segnali));
        Ok(Custode { st, socket, fili, _lock: lock })
    }

    /// Chiude le sessioni e i clienti, toglie i socket.
    pub fn ferma(self) {
        drop(self);
    }

    fn arresta(&mut self) {
        if self.st.fine.swap(true, Ordering::AcqRel) {
            return;
        }
        for s in &self.socket {
            let _ = UnixStream::connect(s);
        }
        for c in self.st.clienti.lock().unwrap().iter() {
            c.chiudi();
        }
        for h in self.fili.drain(..) {
            let _ = h.join();
        }
        // Le sessioni si chiudono davvero prima di uscire: un custode che riparte subito con
        // `--resume` non deve trovare la vecchia sessione ancora viva sulla stessa conversazione.
        let sessioni = self.st.sessioni();
        for s in &sessioni {
            s.chiudi();
        }
        let aspetta = |fino: std::time::Instant| {
            while std::time::Instant::now() < fino && !sessioni.iter().all(|s| s.uscita()) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        aspetta(std::time::Instant::now() + std::time::Duration::from_secs(3));
        for s in &sessioni {
            s.uccidi();
        }
        aspetta(std::time::Instant::now() + std::time::Duration::from_secs(1));
        for s in &self.socket {
            let _ = std::fs::remove_file(s);
        }
    }
}

impl Drop for Custode {
    fn drop(&mut self) {
        self.arresta();
    }
}
