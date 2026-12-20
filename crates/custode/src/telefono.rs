//! Il ponte del telefono: il custode lo accende quando l'utente attiva il telefono, lo tiene in
//! vita e lo spegne. Parla con lui sui tubi del processo figlio: comandi (`ComandoPonte`) su
//! stdin, notizie (`NotiziaPonte`) da stdout. Nessun altro processo può fingersi il ponte, e la
//! porta dei comandi non cambia.
//!
//! L'impostazione (acceso, relay) si salva in `<dati>/telefono.json`: il telefono funziona anche
//! a finestra chiusa e dopo un riavvio. Accendere il ponte non dà accesso a nessuno: l'elenco dei
//! telefoni abbinati sta nel portachiavi del Mac.

use crate::server::Ordine;
use protocollo::{AzioneDispositivo, Evento, InfoDispositivo};
use std::collections::{HashMap, VecDeque};
use protocollo::telefono::{ComandoPonte, NotiziaPonte};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Come si avvia il ponte.
#[derive(Clone, Debug)]
pub struct AvvioPonte {
    pub programma: PathBuf,
    /// Argomenti in più, dopo `--relay` (le prove: `--archivio-di-prova`, `--relay nessuno`).
    pub argomenti: Vec<String>,
    /// Variabili d'ambiente in più (le prove: `REGIA_DIARI` in una cartella temporanea).
    pub ambiente: Vec<(String, String)>,
}

impl Default for AvvioPonte {
    /// Il ponte vicino all'eseguibile del custode (vedi `ponte_vicino`).
    fn default() -> Self {
        let programma = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(ponte_vicino))
            .unwrap_or_else(|| PathBuf::from("jarvis-ponte"));
        AvvioPonte { programma, argomenti: Vec::new(), ambiente: Vec::new() }
    }
}

/// Dove sta il ponte rispetto alla cartella del custode. Nell'app il ponte ha un pacchetto suo,
/// `Contents/Helpers/Jarvis Ponte.app`, con il profilo di provisioning: macOS concede il diritto
/// del portachiavi solo a un programma con il suo pacchetto. Altrimenti (sviluppo) è accanto.
pub fn ponte_vicino(cartella: &std::path::Path) -> PathBuf {
    let nel_pacchetto = cartella.join("../Helpers/Jarvis Ponte.app/Contents/MacOS/jarvis-ponte");
    if nel_pacchetto.is_file() { nel_pacchetto } else { cartella.join("jarvis-ponte") }
}

/// Il codice d'uscita del ponte quando il portachiavi non si apre.
const SENZA_DIRITTO: i32 = 3;
const MSG_SENZA_DIRITTO: &str = "manca il diritto del portachiavi: il ponte parte solo dall'app firmata";
/// Attesa prima di riaccendere un ponte caduto: raddoppia fino a questo massimo.
const ATTESA_MAX: Duration = Duration::from_secs(30);
/// Quanto si aspetta che il ponte si fermi da solo, chiuso il tubo, prima di ucciderlo.
const ATTESA_FINE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Scelta {
    attivo: bool,
    relay: String,
}

#[derive(Default)]
struct Stato {
    scelta: Scelta,
    acceso: bool,
    errore: Option<String>,
    /// Il tubo verso il ponte acceso.
    ingresso: Option<ChildStdin>,
    /// Cresce a ogni accensione e spegnimento: il sorvegliante di una generazione vecchia esce.
    generazione: u64,
    /// Il custode si ferma: niente più accensioni.
    finito: bool,
    /// L'ultimo `StatoPush` del ponte, per chi si iscrive.
    push: Option<Evento>,
    /// L'ultimo elenco dei dispositivi dal ponte, per rimandarlo quando cambiano le azioni.
    dispositivi: Option<Vec<InfoDispositivo>>,
    /// Le ultime azioni di ogni telefono (per chiave), la più recente davanti.
    azioni: HashMap<String, VecDeque<AzioneDispositivo>>,
}

/// Quante azioni si ricordano per telefono.
pub const AZIONI_MAX: usize = 20;

fn percorso_azioni(dati: &Path) -> PathBuf {
    dati.join("telefono-azioni.json")
}

fn adesso() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Telefono {
    dati: PathBuf,
    avvio: AvvioPonte,
    ordini: Mutex<Sender<Ordine>>,
    stato: Mutex<Stato>,
    sveglia: Condvar,
}

fn percorso(dati: &Path) -> PathBuf {
    dati.join("telefono.json")
}

/// Il relay scelto è un indirizzo accettabile? Vuoto: quello pubblico.
pub fn relay_valido(r: &str) -> bool {
    r.is_empty() || ((r.starts_with("https://") || r.starts_with("http://")) && r.len() > 8 && !r.chars().any(|c| c.is_whitespace() || c.is_control()))
}

impl Telefono {
    pub fn nuovo(dati: &Path, avvio: AvvioPonte, ordini: Sender<Ordine>) -> Arc<Telefono> {
        let scelta = std::fs::read(percorso(dati)).ok().and_then(|b| serde_json::from_slice::<Scelta>(&b).ok()).unwrap_or_default();
        let scelta = if relay_valido(&scelta.relay) { scelta } else { Scelta { relay: String::new(), ..scelta } };
        let azioni = std::fs::read(percorso_azioni(dati)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Arc::new(Telefono {
            dati: dati.to_path_buf(),
            avvio,
            ordini: Mutex::new(ordini),
            stato: Mutex::new(Stato { scelta, azioni, ..Default::default() }),
            sveglia: Condvar::new(),
        })
    }

    fn blocca(&self) -> std::sync::MutexGuard<'_, Stato> {
        self.stato.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn pubblica(&self, e: Evento) {
        let _ = self.ordini.lock().unwrap_or_else(|e| e.into_inner()).send(Ordine::Tutti(e));
    }

    fn evento(s: &Stato) -> Evento {
        Evento::StatoTelefono { attivo: s.scelta.attivo, relay: s.scelta.relay.clone(), acceso: s.acceso, errore: s.errore.clone() }
    }

    /// `StatoTelefono`, per chi si iscrive.
    pub fn stato(&self) -> Evento {
        Self::evento(&self.blocca())
    }

    /// L'ultimo `StatoPush` del ponte, se è arrivato.
    pub fn stato_push(&self) -> Option<Evento> {
        self.blocca().push.clone()
    }

    /// All'avvio del custode: riaccende il ponte se l'utente lo aveva acceso.
    pub fn riprendi(self: &Arc<Self>) {
        let attivo = self.blocca().scelta.attivo;
        if attivo {
            self.accendi();
        }
    }

    /// L'utente accende o spegne il telefono, o cambia relay. Si salva la scelta; un ponte
    /// acceso con un altro relay si riavvia.
    pub fn imposta(self: &Arc<Self>, attivo: bool, relay: String) -> Result<(), String> {
        let relay = relay.trim().to_string();
        if !relay_valido(&relay) {
            return Err("indirizzo del relay non valido: deve cominciare con https://".into());
        }
        let nuova = Scelta { attivo, relay };
        let cambiata = {
            let mut s = self.blocca();
            let cambiata = s.scelta != nuova;
            s.scelta = nuova.clone();
            cambiata
        };
        if let Ok(j) = serde_json::to_vec_pretty(&nuova)
            && let Err(e) = std::fs::write(percorso(&self.dati), j)
        {
            protocollo::guaio!("telefono: impostazione non salvata ({e})");
        }
        if !cambiata {
            self.pubblica(self.stato());
            return Ok(());
        }
        self.spegni(false);
        if attivo {
            self.accendi();
        } else {
            protocollo::nota!("telefono spento dall'utente");
        }
        Ok(())
    }

    /// Un'azione del telefono `chiave`: si ricorda (anche dopo un riavvio) e la finestra la vede
    /// nell'elenco dei dispositivi.
    pub fn azione(&self, chiave: &str, testo: String) {
        let (ev, salva) = {
            let mut s = self.blocca();
            let v = s.azioni.entry(chiave.to_string()).or_default();
            v.push_front(AzioneDispositivo { quando: adesso(), testo });
            v.truncate(AZIONI_MAX);
            let salva = serde_json::to_vec(&s.azioni).ok();
            (s.dispositivi.clone().map(|d| Evento::Dispositivi { dispositivi: Self::con_azioni(&s, d) }), salva)
        };
        if let Some(j) = salva
            && let Err(e) = std::fs::write(percorso_azioni(&self.dati), j)
        {
            protocollo::guaio!("telefono: azioni non salvate ({e})");
        }
        if let Some(ev) = ev {
            self.pubblica(ev);
        }
    }

    /// Le ultime azioni del telefono `chiave`, la più recente per prima.
    pub fn azioni(&self, chiave: &str) -> Vec<AzioneDispositivo> {
        self.blocca().azioni.get(chiave).map(|v| v.iter().cloned().collect()).unwrap_or_default()
    }

    fn con_azioni(s: &Stato, mut d: Vec<InfoDispositivo>) -> Vec<InfoDispositivo> {
        for x in &mut d {
            x.azioni = s.azioni.get(&x.chiave).map(|v| v.iter().cloned().collect()).unwrap_or_default();
        }
        d
    }

    /// Un comando per il ponte; errore se il telefono è spento o il ponte non è ancora pronto.
    pub fn comanda(&self, c: ComandoPonte) -> Result<(), String> {
        if let ComandoPonte::Revoca { chiave } = &c {
            // Revocato: le sue azioni non servono più.
            let salva = {
                let mut s = self.blocca();
                s.azioni.remove(chiave).map(|_| serde_json::to_vec(&s.azioni).ok()).flatten()
            };
            if let Some(j) = salva {
                let _ = std::fs::write(percorso_azioni(&self.dati), j);
            }
        }
        let mut s = self.blocca();
        if !s.scelta.attivo {
            return Err("telefono spento: accendilo nelle impostazioni".into());
        }
        let acceso = s.acceso;
        let Some(ingresso) = s.ingresso.as_mut().filter(|_| acceso) else {
            return Err("il ponte del telefono non è ancora pronto, riprova fra poco".into());
        };
        let mut j = serde_json::to_string(&c).map_err(|e| e.to_string())?;
        j.push('\n');
        if ingresso.write_all(j.as_bytes()).and_then(|_| ingresso.flush()).is_err() {
            return Err("il ponte del telefono non risponde".into());
        }
        Ok(())
    }

    /// Il custode si ferma: il ponte si spegne, la scelta salvata resta.
    pub fn ferma(&self) {
        self.blocca().finito = true;
        self.spegni(true);
    }

    fn spegni(&self, silenzioso: bool) {
        let ev = {
            let mut s = self.blocca();
            s.generazione += 1;
            // Chiudere il tubo è il segnale di fermarsi: il sorvegliante aspetta e poi uccide.
            s.ingresso = None;
            s.acceso = false;
            s.errore = None;
            Self::evento(&s)
        };
        self.sveglia.notify_all();
        if !silenzioso {
            self.pubblica(ev);
        }
    }

    fn accendi(self: &Arc<Self>) {
        let generazione = {
            let mut s = self.blocca();
            if s.finito {
                return;
            }
            s.generazione += 1;
            s.generazione
        };
        let t = self.clone();
        std::thread::spawn(move || t.sorveglia(generazione));
    }

    fn vivo(&self, generazione: u64) -> bool {
        let s = self.blocca();
        s.generazione == generazione && s.scelta.attivo && !s.finito
    }

    /// Tiene acceso il ponte della `generazione`: lo avvia, legge le notizie, lo riavvia se cade.
    fn sorveglia(self: Arc<Self>, generazione: u64) {
        let mut attesa = Duration::from_secs(1);
        while self.vivo(generazione) {
            let relay = self.blocca().scelta.relay.clone();
            let mut cmd = Command::new(&self.avvio.programma);
            cmd.arg("--dati").arg(&self.dati).arg("--relay").arg(if relay.is_empty() { "pubblico" } else { relay.as_str() });
            cmd.args(&self.avvio.argomenti).arg("custodito");
            cmd.envs(self.avvio.ambiente.iter().map(|(k, v)| (k, v)));
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
            let pronto = match cmd.spawn() {
                Err(e) => {
                    self.fermato(generazione, Some(format!("il ponte del telefono non parte: {e}")));
                    false
                }
                Ok(figlio) => self.segui(generazione, figlio),
            };
            if pronto {
                attesa = Duration::from_secs(1);
            }
            // Attesa prima di riprovare, interrotta da spegnimento o arresto.
            let fino = Instant::now() + attesa;
            let mut s = self.blocca();
            while s.generazione == generazione && s.scelta.attivo && !s.finito {
                let ora = Instant::now();
                if ora >= fino {
                    break;
                }
                s = self.sveglia.wait_timeout(s, fino - ora).unwrap_or_else(|e| e.into_inner()).0;
            }
            drop(s);
            attesa = (attesa * 2).min(ATTESA_MAX);
        }
    }

    /// Segue un ponte avviato fino alla sua fine. `true` se è arrivato a dire «pronto».
    fn segui(self: &Arc<Self>, generazione: u64, mut figlio: Child) -> bool {
        let uscita = figlio.stdout.take().expect("stdout a tubo");
        {
            let mut s = self.blocca();
            if s.generazione != generazione {
                drop(s);
                let _ = figlio.kill();
                let _ = figlio.wait();
                return false;
            }
            s.ingresso = figlio.stdin.take();
        }
        protocollo::nota!("ponte del telefono avviato (pid {})", figlio.id());
        let pronto = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let lettore = {
            let (t, pronto) = (self.clone(), pronto.clone());
            std::thread::spawn(move || {
                for riga in BufReader::new(uscita).lines() {
                    let Ok(riga) = riga else { break };
                    match serde_json::from_str::<NotiziaPonte>(&riga) {
                        Ok(n) => t.notizia(generazione, n, &pronto),
                        Err(_) => protocollo::guaio!("ponte del telefono: notizia non valida"),
                    }
                }
            })
        };
        let esito = loop {
            match figlio.try_wait() {
                Ok(Some(s)) => break Some(s),
                Err(_) => break None,
                Ok(None) => {}
            }
            if !self.vivo(generazione) {
                // Spento: tubo chiuso (in `spegni`), un attimo per fermarsi da solo, poi basta.
                let fino = Instant::now() + ATTESA_FINE;
                while Instant::now() < fino && matches!(figlio.try_wait(), Ok(None)) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                let _ = figlio.kill();
                let _ = figlio.wait();
                let _ = lettore.join();
                protocollo::nota!("ponte del telefono spento");
                return pronto.load(std::sync::atomic::Ordering::Acquire);
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let _ = lettore.join();
        let errore = match esito.and_then(|s| s.code()) {
            Some(SENZA_DIRITTO) => MSG_SENZA_DIRITTO.to_string(),
            Some(c) => format!("il ponte del telefono si è fermato (codice {c}), lo riaccendo"),
            None => "il ponte del telefono si è fermato, lo riaccendo".to_string(),
        };
        protocollo::guaio!("{errore}");
        self.fermato(generazione, Some(errore));
        pronto.load(std::sync::atomic::Ordering::Acquire)
    }

    fn fermato(&self, generazione: u64, errore: Option<String>) {
        let ev = {
            let mut s = self.blocca();
            if s.generazione != generazione {
                return;
            }
            s.ingresso = None;
            s.acceso = false;
            s.errore = errore;
            Self::evento(&s)
        };
        self.pubblica(ev);
    }

    fn notizia(&self, generazione: u64, n: NotiziaPonte, pronto: &std::sync::atomic::AtomicBool) {
        let e = match n {
            NotiziaPonte::Pronto => {
                pronto.store(true, std::sync::atomic::Ordering::Release);
                let mut s = self.blocca();
                if s.generazione != generazione {
                    return;
                }
                s.acceso = true;
                s.errore = None;
                protocollo::nota!("ponte del telefono pronto");
                Self::evento(&s)
            }
            // Gli errori del ponte restano sul Mac: nello stato del telefono, non in un `Errore`
            // che arriverebbe anche ai telefoni collegati.
            NotiziaPonte::Errore { messaggio } => {
                let mut s = self.blocca();
                s.errore = Some(messaggio);
                Self::evento(&s)
            }
            NotiziaPonte::Invito { url, scade_s } => Evento::QrAbbinamento { url, scade_s },
            NotiziaPonte::DaConfermare { abbinamento, nome, codice } => Evento::DaConfermare { abbinamento, nome, codice },
            NotiziaPonte::AbbinamentoChiuso { abbinamento, esito } => Evento::AbbinamentoChiuso { abbinamento, esito },
            NotiziaPonte::Dispositivi { dispositivi } => {
                let mut s = self.blocca();
                s.dispositivi = Some(dispositivi.clone());
                Evento::Dispositivi { dispositivi: Self::con_azioni(&s, dispositivi) }
            }
            NotiziaPonte::StatoPush { apns, fcm, errore } => {
                let e = Evento::StatoPush { apns, fcm, errore };
                self.blocca().push = Some(e.clone());
                e
            }
        };
        self.pubblica(e);
    }
}

#[cfg(test)]
mod prove_percorso {
    use super::ponte_vicino;

    #[test]
    fn il_ponte_nel_suo_pacchetto_vince_su_quello_accanto() {
        let d = tempfile::tempdir().unwrap();
        let macos = d.path().join("Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        assert_eq!(ponte_vicino(&macos), macos.join("jarvis-ponte"), "sviluppo: accanto");
        let h = d.path().join("Contents/Helpers/Jarvis Ponte.app/Contents/MacOS");
        std::fs::create_dir_all(&h).unwrap();
        std::fs::write(h.join("jarvis-ponte"), "").unwrap();
        assert!(ponte_vicino(&macos).ends_with("Helpers/Jarvis Ponte.app/Contents/MacOS/jarvis-ponte"));
    }
}
