//! Una sessione: PTY, terminale e stato ricavato dagli hook.

mod bozza;

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::{Config as TermConfig, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use protocollo::{Info, Linea, StatoSessione, Tratto};

use crate::Comando;
use crate::ambiente::Fornitore;
use crate::server::blocca;

pub const STORICO: usize = 2000;
use protocollo::{INDICE, PREDEFINITO_FONDO, PREDEFINITO_TESTO};

struct Dim {
    cols: usize,
    righe: usize,
}

impl Dimensions for Dim {
    fn total_lines(&self) -> usize {
        self.righe
    }
    fn screen_lines(&self) -> usize {
        self.righe
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Un indirizzo più lungo non arriva alla finestra: ogni riga lo ripete.
const LINK_MAX: usize = 2048;

/// I 256 colori: i primi 16 e il testo predefinito restano indici, li risolve il tema della finestra.
fn indice(i: usize) -> u32 {
    match i {
        0..=15 => INDICE | i as u32,
        16..=231 => {
            let n = i - 16;
            let liv = |v: usize| if v == 0 { 0 } else { 55 + v as u32 * 40 };
            (liv(n / 36) << 16) | (liv((n / 6) % 6) << 8) | liv(n % 6)
        }
        232..=255 => {
            let g = 8 + (i as u32 - 232) * 10;
            (g << 16) | (g << 8) | g
        }
        // DimBlack…DimWhite: i colori normali.
        259..=266 => INDICE | (i as u32 - 259),
        _ => PREDEFINITO_TESTO,
    }
}

/// Il colore da dire a un programma che lo chiede (OSC 4/10/11): sempre RGB. Il custode non sa
/// quale tema usa la finestra: risponde con i colori di «Notte», il tema predefinito.
fn risposta_colore(i: usize) -> u32 {
    const NOTTE: [u32; 16] = [
        0x1b2b44, 0xff6b6b, 0xa6e22e, 0xffd089, 0x6fa8ff, 0xc792ea, 0x5ee0d0, 0xc8d3e6, 0x4a6187, 0xff8f8f, 0xc3f36a, 0xffe2a8,
        0x9cc4ff, 0xdcb6f5, 0x8fe8d6, 0xffffff,
    ];
    if i == NamedColor::Background as usize {
        return 0x0a1526;
    }
    let c = indice(i);
    match c {
        PREDEFINITO_TESTO => 0xdbe6f8,
        PREDEFINITO_FONDO => 0x0a1526,
        c if c & INDICE != 0 => NOTTE[(c & 0xf) as usize],
        c => c,
    }
}

fn colore(c: Color) -> Option<u32> {
    match c {
        Color::Spec(Rgb { r, g, b }) => Some(((r as u32) << 16) | ((g as u32) << 8) | b as u32),
        Color::Indexed(i) => Some(indice(i as usize)),
        Color::Named(NamedColor::Background) => None,
        Color::Named(n) => Some(indice(n as usize)),
    }
}

/// Riceve gli eventi del terminale.
#[derive(Clone)]
pub struct Proxy {
    pub cambiato: Arc<AtomicBool>,
    /// Quando il programma ha scritto l'ultima volta: nanosecondi da `nato` più uno (0: mai).
    /// Attività, per la pila.
    pub ultimo_output: Arc<std::sync::atomic::AtomicU64>,
    pub nato: std::time::Instant,
    pub uscito: Arc<AtomicBool>,
    /// Il codice d'uscita del programma, quando il sistema lo dà: il segnale col segno meno.
    pub codice: Arc<Mutex<Option<i32>>>,
    tx: Arc<OnceLock<EventLoopSender>>,
    dim: Arc<Mutex<WindowSize>>,
}

impl Proxy {
    fn scrivi(&self, s: String) {
        if let Some(tx) = self.tx.get() {
            let _ = tx.send(Msg::Input(Cow::Owned(s.into_bytes())));
        }
    }
}

impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        match e {
            Event::Wakeup => {
                self.cambiato.store(true, Ordering::Release);
                let ns = self.nato.elapsed().as_nanos() as u64 + 1;
                self.ultimo_output.store(ns, Ordering::Release);
            }
            // L'uscita vera la segna la sorveglianza, dopo che l'ultimo output è stato letto.
            Event::ChildExit(stato) => {
                *self.codice.lock().unwrap_or_else(|e| e.into_inner()) = codice_uscita(&stato);
                self.cambiato.store(true, Ordering::Release);
            }
            Event::Exit => self.cambiato.store(true, Ordering::Release),
            Event::PtyWrite(s) => self.scrivi(s),
            Event::TextAreaSizeRequest(f) => self.scrivi(f(*self.dim.lock().unwrap())),
            Event::ColorRequest(i, f) => {
                let c = risposta_colore(i);
                self.scrivi(f(Rgb { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8 }));
            }
            _ => {}
        }
    }
}

/// Il codice d'uscita di un processo; se l'ha fermato un segnale, il segnale col segno meno.
fn codice_uscita(stato: &std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        stato.code().or_else(|| stato.signal().map(|s| -s))
    }
    #[cfg(not(unix))]
    {
        stato.code()
    }
}

/// Uno schermo: dimensioni, cursore (riga, carattere) e righe.
#[derive(Clone, Debug, PartialEq)]
pub struct Schermo {
    pub cols: u16,
    pub righe: u16,
    pub cursore: Option<(u16, u16)>,
    pub linee: Vec<Linea>,
    pub app_cursore: bool,
    pub scorrimento: u32,
}

enum Trattenuto {
    Tasti(Vec<u8>),
    Incolla(String),
}

#[derive(Default)]
struct Consegna {
    /// La bozza segue lo stesso ordine dei tasti diretti alla PTY.
    bozza: bozza::Bozza,
    /// Durante la consegna i tasti della persona aspettano, così un annullamento non li cancella.
    trattenuti: Option<Vec<Trattenuto>>,
    /// Invii già scritti nella PTY che l'agente non ha ancora confermato con UserPromptSubmit.
    pendenti: usize,
}

impl Consegna {
    fn in_corso(&self) -> bool {
        self.trattenuti.is_some() || self.pendenti != 0
    }
}

pub struct Sessione {
    pub id: u64,
    pub cartella: PathBuf,
    pub nome: String,
    pub uuid: String,
    /// Sessione Codex: l'id della conversazione lo sceglie Codex e arriva con `SessionStart`.
    pub codex: bool,
    pub uuid_codex: Mutex<Option<String>>,
    /// Con il lucchetto i turni nuovi restano nel profilo della PTY fino alla sua uscita.
    pub(crate) turni_codex: Option<PathBuf>,
    pub goose: bool,
    pub segreto: String,
    /// Processo figlio della PTY: chi ne discende non può comandare il custode.
    pub pid: u32,
    pub stato: Mutex<StatoSessione>,
    /// Serializza i ridimensionamenti: terminale e PTY ricevono le dimensioni nello stesso ordine.
    ridim: Mutex<()>,
    /// Ultimo ridimensionamento: il ridisegno che segue non è attività.
    pub ridimensionata: Mutex<Option<std::time::Instant>>,
    /// L'ultimo output già considerato da `attiva_da_sola`.
    output_visto: std::sync::atomic::AtomicU64,
    term: Arc<FairMutex<Term<Proxy>>>,
    tx: EventLoopSender,
    /// La sorveglianza revoca le ACL all'uscita della PTY. Fino ad allora
    /// SessionStart può completare la concessione della trascrizione.
    #[cfg(windows)]
    gabbia: Arc<Mutex<Option<sistema::gabbia::Gabbia>>>,
    pub proxy: Proxy,
    pub uscita_annunciata: AtomicBool,
    /// La PTY (su Windows, il processo intermedio) non garantisce che l'agente sia partito.
    /// Fino al primo hook conserviamo la voce originale, compresi UUID e profilo.
    pub(crate) ripresa: Mutex<Option<crate::stato_file::InStandby>>,
    /// Chiusa da Jarvis CCode (utente, standby, arresto): l'uscita non è un errore della sessione.
    pub chiusa_da_noi: AtomicBool,
    /// Clienti che la tengono ferma (qualcuno la sta usando).
    pub ferme: Mutex<std::collections::HashSet<usize>>,
    /// Una persona ha scritto dall'ultimo prompt inviato: forse c'è una bozza nella riga.
    pub bozza: AtomicBool,
    /// Da quando la sessione aspetta (un prompt o l'utente): `None` se lavora o non si sa.
    pub attesa_da: Mutex<Option<std::time::Instant>>,
    consegna: Mutex<Consegna>,
    /// Terminale libero (vedi `Libero`).
    pub libera: bool,
    /// La sessione del coordinatore.
    pub coordinatore: bool,
    pub sola_lettura: bool,
    #[cfg(target_os = "macos")]
    pub(crate) open: Option<crate::open::Open>,
    pub(crate) avviso_gabbia: Option<String>,
    /// La gabbia non cambia dopo l'avvio della PTY.
    pub(crate) radici_scrittura: Option<Vec<PathBuf>>,
    pub locale: Option<crate::locale::Locale>,
}

/// PID riservati alle PTY, compresi coordinatore, terminali liberi e sessioni
/// che il regista non ha ancora annunciato. L'uscita è quella del ciclo della PTY.
#[derive(Default)]
pub struct PtyVive(Mutex<HashMap<u32, Arc<AtomicBool>>>);

impl PtyVive {
    pub fn pid(&self) -> std::collections::HashSet<u32> {
        blocca(&self.0).iter().filter_map(|(&pid, uscito)| (!uscito.load(Ordering::Acquire)).then_some(pid)).collect()
    }
}

/// Come avviare una sessione.
pub struct Avvio<'a> {
    pub id: u64,
    pub pty: &'a PtyVive,
    pub cartella: &'a Path,
    /// Anche le cartelle degli altri progetti restano fuori dalle eccezioni di servizio.
    pub progetti: &'a [PathBuf],
    /// Basi scelte nella finestra, anche se non sono ancora indicizzate.
    pub radici: &'a [PathBuf],
    pub uuid: &'a str,
    pub segreto: &'a str,
    pub riprendi: bool,
    pub impostazioni: &'a Path,
    pub segnali: &'a Path,
    pub comando: &'a Comando,
    /// Righe aggiunte al prompt di sistema di Claude.
    pub istruzioni: &'a str,
    /// Configurazione MCP (JSON) con il server di Jarvis CCode; vuota: nessuno.
    pub mcp: &'a str,
    /// Il comando `regia` (per gli argomenti di Codex).
    pub regia: &'a Path,
    /// Terminale libero: la shell dell'utente al posto del comando.
    pub libero: Option<Libero<'a>>,
    pub ruolo: Ruolo,
    /// Sessione con un modello locale: ambiente del fornitore e modello (vedi `locale`).
    pub locale: Option<(&'a [(String, String)], &'a crate::locale::Locale)>,
    /// Sessione Codex al posto di Claude Code: stessi hook, stesso server MCP.
    pub codex: bool,
    /// Per il coordinatore la conversazione è distinta dalla cartella temporanea.
    pub id_coordinatore_codex: Option<&'a str>,
    /// Sessione Goose: il suo ambiente (fornitore, modello). Hook dal plugin di Jarvis CCode.
    pub goose: Option<&'a [(String, String)]>,
}

/// Che cosa fa la sessione in Jarvis CCode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ruolo {
    Normale,
    /// L’intero processo è nella gabbia del sistema. Claude parte anche in modalità piano.
    SolaLettura,
    Coordinatore(protocollo::ModoCoordinatore),
}

impl Ruolo {
    pub(crate) fn usa_codex(self, codex: bool) -> bool {
        codex || self == Self::Coordinatore(protocollo::ModoCoordinatore::Codex)
    }

    /// Vale anche per i modelli locali di Claude. I programmi di prova
    /// sostituiscono Claude senza aver bisogno del suo profilo personale.
    pub(crate) fn in_gabbia(self, comando: &Comando, codex: bool, goose: bool) -> bool {
        self == Self::SolaLettura || self.usa_codex(codex) || goose || matches!(comando, Comando::Claude)
    }
}

/// Argomenti di `codex` per il coordinatore: server MCP di Jarvis CCode, notifiche di fine turno e
/// istruzioni. I valori sono stringhe TOML (JSON è TOML valido per stringhe e array di stringhe).
fn argomenti_codex(regia: &Path, istruzioni: &str) -> Vec<String> {
    let s = |x: &str| serde_json::Value::String(x.to_string()).to_string();
    let mut v = argomenti_codex_mcp(regia, istruzioni, "[\"mcp\",\"--coordinatore\"]");
    v.extend(crate::hook::avvio_codex(regia));
    v.push("-c".into());
    v.push(format!("notify=[{},\"notifica-codex\"]", s(&regia.display().to_string())));
    v
}

fn argomenti_codex_mcp(regia: &Path, istruzioni: &str, mcp: &str) -> Vec<String> {
    let s = |x: &str| serde_json::Value::String(x.to_string()).to_string();
    let r = regia.display().to_string();
    let mut v = Vec::new();
    for c in [
        format!("mcp_servers.regia.command={}", s(&r)),
        format!("mcp_servers.regia.args={mcp}"),
        "mcp_servers.regia.env_vars=[\"REGIA_SESSIONE\",\"REGIA_SEGRETO\",\"REGIA_SEGNALI\"]".to_string(),
        format!("developer_instructions={}", s(istruzioni)),
    ] {
        v.push("-c".into());
        v.push(c);
    }
    v
}

/// Argomenti di `goose` per una sessione del mosaico: la sessione Goose ha il nome `regia-<uuid>`
/// (così si riprende), le istruzioni e il server MCP di Jarvis CCode come estensione.
pub fn argomenti_goose(regia: &Path, istruzioni: &str, uuid: &str, riprendi: bool) -> Vec<String> {
    let mut v = vec!["session".to_string(), "--name".to_string(), format!("regia-{uuid}")];
    if riprendi {
        v.push("--resume".into());
    }
    v.extend(["--system".to_string(), istruzioni.to_string()]);
    // In ripresa la sessione Goose ha già l'estensione: ripassarla sarebbe un nome doppio.
    if !riprendi {
        let r = regia.display().to_string().replace('"', "");
        v.extend(["--with-extension".to_string(), format!("regia:\"{r}\" mcp")]);
    }
    v
}

/// Nella gabbia Goose chiede comunque il permesso per ogni strumento. Il modo `chat`
/// toglierebbe anche la lettura dei file, che è lo scopo della sessione.
pub fn ambiente_goose_sola_lettura(sola_lettura: bool) -> Option<(String, String)> {
    sola_lettura.then(|| ("GOOSE_MODE".to_string(), "approve".to_string()))
}

#[derive(Clone, Copy, PartialEq)]
enum PermessiCodex {
    SolaLettura,
    GabbiaProgetto,
    SenzaGabbia,
}

/// Le opzioni di esecuzione valgono per la tessera e per il coordinatore.
/// Mai delegare i comandi a un demone avviato fuori dalla gabbia.
fn argomenti_sessione_codex(
    regia: &Path, istruzioni: &str, cartella: &Path, permessi: PermessiCodex, riprendi: Option<&str>, coordinatore: bool,
) -> Vec<String> {
    let mut v = Vec::new();
    let hook_progetto = crate::hook::progetto_con_hook_codex(cartella);
    if permessi == PermessiCodex::GabbiaProgetto && !hook_progetto {
        // Solo per questa invocazione e per una cartella senza configurazione
        // propria. Il primo avvio altrimenti attende la scelta di fiducia.
        let percorso = serde_json::Value::from(cartella.canonicalize().unwrap_or_else(|_| cartella.to_owned()).display().to_string());
        v.extend(["-c".into(), format!(r#"projects={{{percorso}={{trust_level="trusted"}}}}"#)]);
    }
    if coordinatore {
        v.extend(argomenti_codex(regia, istruzioni));
    } else {
        // La fiducia negli hook di un progetto resta una decisione dell'utente.
        if !hook_progetto && permessi != PermessiCodex::SenzaGabbia {
            v.push("--dangerously-bypass-hook-trust".to_string());
        }
        v.extend(crate::hook::argomenti_codex(regia));
        v.extend(argomenti_codex_mcp(regia, istruzioni, "[\"mcp\"]"));
    }
    v.extend(["-c".into(), "check_for_update_on_startup=false".into()]);
    if let Some(id) = riprendi.filter(|id| uuid::Uuid::try_parse(id).is_ok()) {
        v.extend(["resume".into(), id.to_string()]);
    }
    match permessi {
        PermessiCodex::SolaLettura => v.extend(["-s".into(), "read-only".into()]),
        PermessiCodex::GabbiaProgetto => v.extend(["--no-daemon".into(), "--dangerously-bypass-approvals-and-sandbox".into()]),
        PermessiCodex::SenzaGabbia => v.extend([
            "--no-daemon", "-a", "never", "-s", "workspace-write", "-c", "sandbox_workspace_write.network_access=true",
        ].map(String::from)),
    }
    v
}

/// Solo in scrittura, quando manca il motore su Linux o Windows.
/// Un percorso rifiutato o una sessione bloccata non possono allentare la protezione.
fn esito_gabbia(
    protetto: std::io::Result<(PathBuf, Vec<String>)>,
    ripiego_per: Option<Fornitore<'_>>,
    cartella: &Path,
    ripiego: impl FnOnce() -> std::io::Result<(PathBuf, Vec<String>)>,
) -> std::io::Result<(PathBuf, Vec<String>, Option<String>)> {
    match protetto {
        Ok((p, args)) => Ok((p, args, None)),
        Err(e) if ripiego_ammesso(&e) => {
            let senza_gabbia = |agente: &str| format!(
                "{agente} ({}) parte senza la gabbia di sistema. Comandi e hook possono scrivere anche negli altri progetti e nei dati di Jarvis CCode. Restano i permessi di {agente}.",
                nome_di(cartella)
            );
            let avviso = match ripiego_per {
                Some(Fornitore::Claude) => senza_gabbia("Claude Code"),
                Some(Fornitore::Goose(_)) => senza_gabbia("Goose"),
                Some(Fornitore::Codex) => format!(
                    "Codex ({}) usa solo il proprio sandbox workspace-write, con rete e senza conferme. Jarvis CCode non può proteggere gli altri progetti e i propri dati. Su Windows, su volumi senza ACL, anche questi limiti potrebbero non funzionare. Git potrebbe non riuscire a scrivere in .git.",
                    nome_di(cartella),
                ),
                _ => return Err(e),
            };
            protocollo::diario::scrivi("WARN", &format!("{avviso} {e}"));
            let (p, args) = ripiego()?;
            // ConPTY non rimuove variabili ereditate. Il processo intermedio
            // toglie solo le variabili del custode e mantiene agenti e login.
            #[cfg(windows)]
            let (p, args) = {
                let programma = p.into_os_string().into_string().map_err(|_| std::io::Error::other("percorso del programma non Unicode"))?;
                let mut v = vec!["--programma-sessione".into(), "scrittura".into(), programma];
                v.extend(args);
                (std::env::current_exe()?, v)
            };
            Ok((p, args, Some(avviso)))
        }
        Err(e) => Err(e),
    }
}

/// Il ripiego senza gabbia vale solo quando il motore della gabbia non c'è, segnalato da
/// `sistema::scrittura::MotoreAssente`; mai su macOS.
fn ripiego_ammesso(e: &std::io::Error) -> bool {
    !cfg!(target_os = "macos") && sistema::scrittura::motore_assente(e)
}

pub(crate) fn avviso_assenti(assenti: &[PathBuf]) -> Option<String> {
    if assenti.is_empty() {
        return None;
    }
    let nomi = assenti.iter().map(|p| format!("«{}»", p.display())).collect::<Vec<_>>().join(", ");
    Some(format!(
        "Cartelle dei progetti non disponibili all’avvio e senza protezione ({nomi}). Quando tornano disponibili, riavvia le sessioni in scrittura e il coordinatore."
    ))
}

/// Come avviare un terminale libero.
pub struct Libero<'a> {
    pub shell: &'a Path,
    /// Con zsh: la cartella dei file che scrivono il comando nella riga (`print -z`).
    pub zdotdir: Option<&'a Path>,
    pub comando: &'a str,
    /// Un copione da eseguire subito, al posto della shell pronta.
    pub esegui: Option<&'a Path>,
}

/// Variabili del custode che i processi figli non devono vedere: dicono dove stanno i dati, i
/// diari e le impostazioni di Jarvis CCode (nelle prove, cartelle temporanee).
pub const VARIABILI_DEL_CUSTODE: [&str; 3] = ["REGIA_DATI", "REGIA_DIARI", "REGIA_IMPOSTAZIONI"];

/// Il programma della sessione, avviato senza `VARIABILI_DEL_CUSTODE`. Il terminale eredita
/// l'ambiente del custode e sa solo aggiungere variabili: su Unix le toglie `env -u`, che poi
/// esegue il programma al suo posto (stesso processo, stesso pid).
fn shell(programma: String, argomenti: Vec<String>, _filtro: Option<Fornitore<'_>>) -> std::io::Result<tty::Shell> {
    // Un percorso con `=` env lo leggerebbe come variabile: avvio diretto, come prima.
    #[cfg(unix)]
    if !programma.contains('=') {
        let mut v = Vec::new();
        for (k, _) in std::env::vars_os() {
            let Some(k) = k.to_str() else {
                if _filtro.is_some() {
                    return Err(std::io::Error::other("nome di variabile non UTF-8 nell'ambiente della gabbia"));
                }
                continue;
            };
            if VARIABILI_DEL_CUSTODE.contains(&k) || _filtro.is_some_and(|f| !f.ammette_sessione(k, false)) {
                v.extend(["-u".to_owned(), k.to_owned()]);
            }
        }
        v.push(programma);
        v.extend(argomenti);
        return Ok(tty::Shell::new("/usr/bin/env".into(), v));
    }
    // Su Windows filtra il processo intermedio, anche nel ripiego senza AppContainer.
    Ok(tty::Shell::new(programma, argomenti))
}

/// Dopo gli script di login, che possono aver esportato nuove chiavi, o dopo
/// l'ereditarietà della PTY su Windows. Non passa ai figli variabili di avvio.
pub fn ambiente_sessione(nome: &str) -> std::io::Result<Vec<(String, String)>> {
    let goose = std::env::var("GOOSE_PROVIDER").unwrap_or_default();
    let f = Fornitore::sessione(nome, &goose)?;
    Ok(std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .filter(|(k, _)| f.ammette_sessione(k, cfg!(windows)))
        .collect())
}

/// Dopo la shell di login in sola lettura su Unix o nel ripiego di ConPTY su Windows.
pub fn programma_sessione(nome: &str, eseguibile: impl AsRef<std::ffi::OsStr>) -> std::io::Result<std::process::Command> {
    let mut comando = std::process::Command::new(eseguibile);
    #[cfg(windows)]
    if nome == "scrittura" {
        for k in VARIABILI_DEL_CUSTODE {
            comando.env_remove(k);
        }
        return Ok(comando);
    }
    comando.env_clear().envs(ambiente_sessione(nome)?);
    // Senza AppContainer Windows non assegna la sua cartella temporanea.
    #[cfg(windows)]
    if let Some(tmp) = std::env::var_os("TMPDIR") {
        comando.env("TMP", &tmp).env("TEMP", tmp);
    }
    Ok(comando)
}

/// Sceglie il programma prima di applicare la gabbia, che comprende anche la shell di login.
fn programma(comando: &Comando, nome: &str, argomenti: Vec<String>, _filtra: bool) -> std::io::Result<(PathBuf, Vec<String>)> {
    match comando {
        #[cfg(unix)]
        Comando::Claude if _filtra => {
            let binario = std::env::current_exe()?;
            let mut v = vec!["-ilc".into(), r#"exec "$@""#.into(), "regia".into(),
                binario.display().to_string(), "--programma-sessione".into(), nome.into()];
            v.extend(argomenti);
            Ok((sistema::programmi::shell_di_login(), v))
        }
        Comando::Claude => sistema::programmi::nella_shell_di_login(nome, argomenti),
        Comando::Programma(p) => Ok((p.clone(), argomenti)),
        Comando::Shell(c) => {
            let mut v = vec!["-c".into(), c.clone()];
            if nome != "claude" {
                v.push(nome.into());
                v.extend(argomenti);
            }
            Ok(("/bin/sh".into(), v))
        }
    }
}

fn nome_di(cartella: &Path) -> String {
    cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| cartella.display().to_string())
}

impl Sessione {
    pub fn apri(a: Avvio) -> std::io::Result<Sessione> {
        if !a.cartella.is_dir() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("cartella inesistente: {}", a.cartella.display())));
        }
        let (cols, righe) = (80, 24);
        let ws = WindowSize { num_lines: righe as u16, num_cols: cols as u16, cell_width: 7, cell_height: 15 };
        let proxy = Proxy {
            ultimo_output: Default::default(),
            nato: std::time::Instant::now(),
            cambiato: Arc::new(AtomicBool::new(true)),
            uscito: Arc::new(AtomicBool::new(false)),
            codice: Arc::new(Mutex::new(None)),
            tx: Arc::new(OnceLock::new()),
            dim: Arc::new(Mutex::new(ws)),
        };
        let cfg = TermConfig { scrolling_history: STORICO, ..TermConfig::default() };
        let term = Arc::new(FairMutex::new(Term::new(cfg, &Dim { cols, righe }, proxy.clone())));
        let mut env = HashMap::from([
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
        ]);
        if let Some(l) = &a.libero {
            // Niente segreto né socket: è la shell dell'utente, non una sessione di Jarvis CCode.
            if let Some(z) = l.zdotdir {
                env.insert("ZDOTDIR".into(), z.display().to_string());
                env.insert("REGIA_COMANDO".into(), l.comando.to_string());
            }
        }
        let env = if a.libero.is_some() { env } else { HashMap::from([
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
            ("REGIA_SESSIONE".to_string(), a.id.to_string()),
            ("REGIA_SEGRETO".to_string(), a.segreto.to_string()),
            // Solo il socket dei segnali: la sessione non riceve la cartella dei dati.
            ("REGIA_SEGNALI".to_string(), a.segnali.display().to_string()),
            ("COMPOSE_PROJECT_NAME".to_string(), format!("regia-{}", a.id)),
            // `mostra_mockup` aspetta l'utente: la chiamata non va in sottofondo.
            ("CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS".to_string(), "0".to_string()),
        ]) };
        let mut env = env;
        if let Some((amb, _)) = a.locale {
            env.extend(amb.iter().cloned());
        }
        let sola = a.ruolo == Ruolo::SolaLettura;
        let coordinatore_codex = a.ruolo == Ruolo::Coordinatore(protocollo::ModoCoordinatore::Codex);
        let usa_codex = a.ruolo.usa_codex(a.codex);
        let in_gabbia = a.libero.is_none() && a.ruolo.in_gabbia(a.comando, a.codex, a.goose.is_some());
        let claude = in_gabbia && !usa_codex && a.goose.is_none();
        // Il file degli hook è nei dati del custode. In gabbia Claude riceve
        // il JSON direttamente, senza alcuna eccezione di lettura per quel file.
        let impostazioni = if claude {
            let file = sistema::file::apri_senza_collegamenti(a.impostazioni)?;
            serde_json::from_reader::<_, serde_json::Value>(file)?.to_string()
        } else {
            a.impostazioni.display().to_string()
        };
        let mut argomenti = vec![
            if a.riprendi { "--resume".to_string() } else { "--session-id".to_string() },
            a.uuid.to_string(),
            "--settings".to_string(),
            impostazioni,
        ];
        // Anche il programma di prova li riceve: così si prova `claude` con altre opzioni.
        if !a.mcp.is_empty() {
            argomenti.push("--mcp-config".into());
            argomenti.push(a.mcp.to_string());
        }
        if !a.istruzioni.is_empty() {
            argomenti.push("--append-system-prompt".into());
            argomenti.push(a.istruzioni.to_string());
        }
        if a.locale.is_some() {
            argomenti.extend(crate::locale::ARGOMENTI_CLAUDE.iter().map(|x| x.to_string()));
        }
        if sola {
            argomenti.push("--permission-mode".into());
            argomenti.push("plan".into());
        }
        if let Some(amb) = a.goose {
            env.extend(amb.iter().cloned());
            env.extend(ambiente_goose_sola_lettura(sola));
        }
        // Solo il lucchetto richiede profili privati e filtro prima e dopo
        // la shell di login. In scrittura gli agenti usano i profili reali.
        let isolamento = sola.then(|| crate::isolamento::Isolamento::prepara(&a, &mut env)).transpose()?;
        let nome = if a.goose.is_some() { "goose" } else if usa_codex { "codex" } else { "claude" };
        let goose = env.get("GOOSE_PROVIDER").cloned().unwrap_or_default();
        let fornitore = Fornitore::sessione(nome, &goose)?;
        let filtro = sola.then_some(fornitore);
        if let Some(f) = filtro {
            env.retain(|k, _| f.ammette_sessione(k, cfg!(windows)));
        }
        let coordinatore = matches!(a.ruolo, Ruolo::Coordinatore(_));
        let lavoro = if coordinatore {
            let dati = a.segnali.parent().ok_or_else(|| std::io::Error::other("presa senza cartella"))?;
            Some(crate::temporanee::Temporanea::coordinatore(dati, a.uuid, a.radici)?)
        } else {
            None
        };
        let cartella_sessione = if let Some(t) = &lavoro {
            let p = t.path().join("coordinatore");
            std::fs::create_dir(&p)?;
            p
        } else {
            a.cartella.to_path_buf()
        };
        let cartella = cartella_sessione.as_path();
        // Comando::Claude sceglie la shell di login anche per Codex e Goose.
        // I programmi di prova, invece, si avviano direttamente.
        #[cfg(target_os = "macos")]
        let open = (in_gabbia && !sola && matches!(a.comando, Comando::Claude))
            .then(|| crate::open::Open::prepara(cartella, a.segnali, a.regia)).transpose()?;
        let avvia = |permessi_codex| {
            let argomenti = if a.goose.is_some() {
                argomenti_goose(a.regia, a.istruzioni, a.uuid, a.riprendi)
            } else if usa_codex {
                let ripresa = if coordinatore_codex { a.id_coordinatore_codex } else { a.riprendi.then_some(a.uuid) };
                let mut v = argomenti_sessione_codex(a.regia, a.istruzioni, cartella, permessi_codex, ripresa, coordinatore_codex);
                if let Some(g) = &isolamento {
                    let tmp = serde_json::Value::from(g.tmp.display().to_string());
                    v.splice(0..0, ["-c".into(), format!("sqlite_home={tmp}"), "-c".into(), format!("log_dir={tmp}")]);
                }
                v
            } else {
                argomenti.clone()
            };
            #[cfg(target_os = "macos")]
            if let Some(open) = &open {
                return open.nella_shell(nome, argomenti);
            }
            programma(a.comando, nome, argomenti, sola)
        };
        let (p, args) = if let Some(l) = &a.libero {
            // La shell di login dà allo script il `PATH` dell'utente.
            let copione = l.esegui.map(|c| format!("exec /bin/sh '{}'", c.display().to_string().replace('\'', "'\\''")));
            (l.shell.to_path_buf(), std::iter::once("-il".to_string()).chain(copione.into_iter().flat_map(|c| ["-c".to_string(), c])).collect())
        } else {
            avvia(if sola { PermessiCodex::SolaLettura } else { PermessiCodex::GabbiaProgetto })?
        };
        #[cfg(windows)]
        let mut gabbia = None;
        let (p, args, avviso_gabbia) = if let Some(g) = &isolamento {
            #[cfg(unix)]
            let protetto = sistema::sola_lettura::comando(cartella, &g.tmp, &g.scritture, a.segnali, &p, args);
            #[cfg(windows)]
            let protetto = {
                let mut letture = vec![a.regia];
                letture.extend(g.leggibili.iter().map(PathBuf::as_path));
                sistema::gabbia::sessione(&p, args, cartella, &g.tmp, &g.scritture, &letture, a.segnali).and_then(|(p, args, profilo)| {
                    // Solo il custode intermedio lo riceve, il filtro dell'agente lo esclude.
                    env.insert(sistema::gabbia::PROFILO_SESSIONE.into(), profilo.autorizzazione_avvio()?);
                    gabbia = Some(profilo);
                    Ok((p, args))
                })
            };
            let (p, args) = protetto?;
            (p, args, None)
        } else if in_gabbia {
            let mut assenti = Vec::new();
            let protetto = sistema::scrittura::comando(a.radici, (!coordinatore).then_some(cartella), a.segnali, &p, args, |radice| {
                assenti.push(radice.to_owned());
            });
            let avviso = avviso_assenti(&assenti);
            if let Some(m) = &avviso {
                protocollo::diario::scrivi("WARN", &format!("Sessione {}. {m}", a.id));
            }
            // Ricostruisci l'intero comando, senza recuperare argomenti del bypass.
            let (p, args, ripiego) = esito_gabbia(protetto, Some(fornitore), cartella, || {
                avvia(PermessiCodex::SenzaGabbia)
            })?;
            (p, args, ripiego.or(avviso))
        } else {
            (p, args, None)
        };
        #[cfg(windows)]
        if gabbia.is_some() {
            env.insert("REGIA_PROGRAMMA_SESSIONE".into(), nome.into());
        }
        // ConPTY cita gli argomenti ma non il percorso del custode intermedio.
        #[cfg(windows)]
        let p = if in_gabbia { PathBuf::from(format!("\"{}\"", p.display())) } else { p };
        #[cfg(windows)]
        let cartella = isolamento.as_ref().filter(|_| gabbia.is_some()).map_or(cartella, |g| g.tmp.as_path());
        let opts = tty::Options {
            shell: Some(shell(p.display().to_string(), args, filtro)?),
            working_directory: Some(cartella.to_path_buf()),
            drain_on_exit: true,
            env,
            // Su Windows gli argomenti passano alla riga di comando con le virgolette giuste.
            #[cfg(windows)]
            escape_args: true,
        };
        // Chi accetta una connessione non deve vedere la PTY fra la nascita
        // del processo e la registrazione del PID. Il profilo è già pronto.
        let mut vive = blocca(&a.pty.0);
        let pty = tty::new(&opts, ws, a.id)?;
        #[cfg(unix)]
        let pid = pty.child().id();
        #[cfg(windows)]
        let pid = pty.child_watcher().pid().map_or(0, |p| p.get());
        vive.retain(|_, uscito| !uscito.load(Ordering::Acquire));
        vive.insert(pid, proxy.uscito.clone());
        drop(vive);
        let el = EventLoop::new(term.clone(), proxy.clone(), pty, true, false)?;
        let tx = el.channel();
        let _ = proxy.tx.set(tx.clone());
        let filo = el.spawn();
        let turni_codex = usa_codex.then(|| {
            isolamento.as_ref().map_or_else(crate::trascrizione::radice_codex, |g| g.turni_codex())
        });
        // Sorveglianza: quando il ciclo del terminale finisce, per qualunque motivo, la sessione è uscita.
        let p = proxy.clone();
        #[cfg(windows)]
        let gabbia = Arc::new(Mutex::new(gabbia));
        #[cfg(windows)]
        let da_chiudere = gabbia.clone();
        std::thread::spawn(move || {
            let _ = filo.join();
            // Il profilo e i file temporanei restano vivi fino alla chiusura della PTY.
            #[cfg(windows)]
            drop(blocca(&da_chiudere).take());
            drop(isolamento);
            drop(lavoro);
            p.uscito.store(true, Ordering::Release);
            p.cambiato.store(true, Ordering::Release);
        });
        Ok(Sessione {
            id: a.id,
            nome: nome_di(&cartella_sessione),
            cartella: cartella_sessione,
            #[cfg(target_os = "macos")]
            open,
            avviso_gabbia,
            radici_scrittura: (cfg!(unix) && a.libero.is_none() && !sola).then(|| a.radici.to_vec()),
            uuid: a.uuid.to_string(),
            segreto: a.segreto.to_string(),
            pid,
            stato: Mutex::new(StatoSessione::default()),
            ridim: Mutex::new(()),
            ridimensionata: Mutex::new(None),
            output_visto: Default::default(),
            term,
            tx,
            #[cfg(windows)]
            gabbia,
            proxy,
            uscita_annunciata: AtomicBool::new(false),
            ripresa: Mutex::default(),
            chiusa_da_noi: AtomicBool::new(false),
            ferme: Mutex::new(Default::default()),
            bozza: AtomicBool::new(false),
            attesa_da: Mutex::new(None),
            consegna: Mutex::default(),
            libera: a.libero.is_some(),
            coordinatore: matches!(a.ruolo, Ruolo::Coordinatore(_)),
            sola_lettura: a.ruolo == Ruolo::SolaLettura,
            locale: a.locale.map(|(_, l)| l.clone()),
            codex: a.codex,
            turni_codex,
            goose: a.goose.is_some(),
            // In ripresa l'id è già quello della conversazione Codex.
            uuid_codex: Mutex::new((a.codex && a.riprendi && !a.uuid.is_empty()).then(|| a.uuid.to_string())),
        })
    }

    #[cfg(windows)]
    pub(crate) fn prepara_trascrizioni(&self) -> std::io::Result<()> {
        if let Some(gabbia) = blocca(&self.gabbia).as_mut() {
            gabbia.prepara_trascrizioni()?;
        }
        Ok(())
    }

    /// Dopo un evento degli hook: se la sintesi cambia, l'attesa ricomincia (o finisce).
    pub fn segna_sintesi(&self, prima: protocollo::Sintesi, dopo: protocollo::Sintesi) {
        use protocollo::Sintesi;
        if prima != dopo {
            *self.attesa_da.lock().unwrap() = matches!(dopo, Sintesi::AspettaTe | Sintesi::AspettaPrompt).then(std::time::Instant::now);
        }
    }

    /// Da quanti secondi la sessione aspetta; `None` se non aspetta.
    pub fn attesa_s(&self) -> Option<u64> {
        self.attesa_da.lock().unwrap().map(|t| t.elapsed().as_secs())
    }

    /// L'id con cui riprendere la conversazione: per Codex quello di Codex (vuoto se non ancora noto).
    pub fn uuid_ripresa(&self) -> String {
        if self.codex { self.uuid_codex.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default() } else { self.uuid.clone() }
    }

    pub fn info(&self) -> Info {
        Info {
            id: self.id,
            cartella: self.cartella.clone(),
            nome: self.nome.clone(),
            uuid: self.uuid.clone(),
            sintesi: self.stato.lock().unwrap_or_else(|e| e.into_inner()).sintesi(),
            libera: self.libera,
            coordinatore: self.coordinatore,
            sola_lettura: self.sola_lettura,
            locale: self.locale.as_ref().map(|l| l.etichetta()),
            codex: self.codex,
            goose: self.goose,
        }
    }

    /// Scrive nel terminale e torna in fondo allo storico. Un invio vuoto si scarta:
    /// alacritty lo rimetterebbe in testa alla coda e bloccherebbe quelli dopo.
    pub fn tasti(&self, b: Vec<u8>) {
        if b.is_empty() {
            return;
        }
        {
            let mut t = self.term.lock();
            if t.grid().display_offset() != 0 {
                t.scroll_display(Scroll::Bottom);
                self.proxy.cambiato.store(true, Ordering::Release);
            }
        }
        let _ = self.tx.send(Msg::Input(Cow::Owned(b)));
    }

    pub fn incolla(&self, testo: &str) {
        let tra_parentesi = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.tasti(protocollo::prepara_incolla(testo, tra_parentesi));
    }

    /// Tasti di una persona: subito, o dopo la consegna in corso.
    pub fn tasti_persona(&self, b: Vec<u8>) -> bool {
        // Come negli hook, si legge lo stato prima di prendere il lucchetto della consegna.
        let raccogli = self.accetta_bozza();
        let mut c = blocca(&self.consegna);
        if self.chiusa_da_noi.load(Ordering::Acquire) {
            return false;
        }
        if raccogli {
            c.bozza.tasti(&b);
        }
        match c.trattenuti.as_mut() {
            Some(v) => v.push(Trattenuto::Tasti(b)),
            None => self.tasti(b),
        }
        true
    }

    /// Incolla di una persona: subito, o dopo la consegna in corso.
    pub fn incolla_persona(&self, testo: &str) -> bool {
        let raccogli = self.accetta_bozza();
        let mut c = blocca(&self.consegna);
        if self.chiusa_da_noi.load(Ordering::Acquire) {
            return false;
        }
        if raccogli {
            c.bozza.incolla(testo);
        }
        match c.trattenuti.as_mut() {
            Some(v) => v.push(Trattenuto::Incolla(testo.to_string())),
            None => self.incolla(testo),
        }
        true
    }

    /// Nella chat l'unico Invio deve arrivare dopo il secondo controllo.
    /// Senza incolla protetto anche un a capo diventerebbe un Invio.
    pub(crate) fn incolla_prompt(&self, testo: &str) -> bool {
        let c = blocca(&self.consegna);
        if c.trattenuti.is_some() || self.chiusa_da_noi.load(Ordering::Acquire) {
            return false;
        }
        let protetto = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        let mut byte = protocollo::prepara_incolla(testo, protetto);
        if !protetto {
            for b in &mut byte {
                if *b == b'\r' {
                    *b = b' ';
                }
            }
        }
        self.bozza.store(true, Ordering::Release);
        self.tasti(byte);
        true
    }

    /// Consegna di Jarvis CCode (testo, pausa, ricontrollo, Invio): intanto i tasti delle persone
    /// aspettano, poi si scrivono nell'ordine in cui sono arrivati.
    pub fn consegna(&self, testo: &str, ricontrolla: impl Fn() -> bool, pausa: std::time::Duration) -> bool {
        {
            let mut c = blocca(&self.consegna);
            if c.trattenuti.is_some() || self.chiusa_da_noi.load(Ordering::Acquire) {
                // Un'altra consegna è in corso: non si mescolano.
                return false;
            }
            c.trattenuti = Some(Vec::new());
        }
        let scrivi = |b: &[u8]| {
            // Prima di Invio, perché l'hook può già arrivare mentre si liberano i tasti.
            // Il comando locale /voice non apre un turno e il coordinatore non si sospende.
            if b == b"\r" && !self.coordinatore && testo != "/voice" {
                blocca(&self.consegna).pendenti += 1;
            }
            self.tasti(b.to_vec());
        };
        let fatto = crate::coordinatore::consegna(testo, ricontrolla, scrivi, pausa);
        let mut c = blocca(&self.consegna);
        for x in c.trattenuti.take().unwrap_or_default() {
            match x {
                Trattenuto::Tasti(b) => self.tasti(b),
                Trattenuto::Incolla(s) => self.incolla(&s),
            }
        }
        fatto
    }

    pub(crate) fn conferma_prompt(&self) {
        let mut c = blocca(&self.consegna);
        let da_jarvis = c.pendenti != 0;
        let resta = c.bozza.conferma(da_jarvis);
        self.bozza.store(resta, Ordering::Release);
        // Anche un prompt scritto direttamente dall'utente genera l'hook.
        c.pendenti = c.pendenti.saturating_sub(1);
    }

    pub(crate) fn prompt_in_attesa(&self) -> bool {
        blocca(&self.consegna).in_corso()
    }

    /// Storico indietro (`righe` > 0) o avanti. Al programma che ha chiesto il mouse (Claude Code
    /// a tutto schermo) arrivano eventi della rotella in `punto` (riga, carattere; senza: il
    /// centro). Sullo schermo alternativo senza mouse (vim, less) frecce.
    pub fn scorri(&self, righe: i32, punto: Option<(u16, u16)>) {
        let (alternativo, frecce, app, mouse, sgr, lato) = {
            let t = self.term.lock();
            let m = t.mode();
            (
                m.contains(TermMode::ALT_SCREEN),
                m.contains(TermMode::ALTERNATE_SCROLL) && !m.intersects(TermMode::MOUSE_MODE),
                m.contains(TermMode::APP_CURSOR),
                m.intersects(TermMode::MOUSE_MODE),
                m.contains(TermMode::SGR_MOUSE),
                (t.screen_lines() as u16, t.columns() as u16),
            )
        };
        if mouse {
            let (riga, car) = punto.unwrap_or((lato.0 / 2, lato.1 / 2));
            let (riga, car) = (riga.min(lato.0.saturating_sub(1)), car.min(lato.1.saturating_sub(1)));
            let n = righe.unsigned_abs().min(50) as usize;
            let _ = self.tx.send(Msg::Input(Cow::Owned(rotella(righe > 0, riga, car, sgr).repeat(n))));
            return;
        }
        if alternativo && !frecce {
            // Il programma non vuole frecce dalla rotella: niente, e niente storico da scorrere.
        } else if alternativo {
            let freccia: &[u8] = match (righe > 0, app) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1b[A",
                (false, true) => b"\x1bOB",
                (false, false) => b"\x1b[B",
            };
            let n = righe.unsigned_abs().min(50) as usize;
            let _ = self.tx.send(Msg::Input(Cow::Owned(freccia.repeat(n))));
        } else {
            self.term.lock().scroll_display(Scroll::Delta(righe));
            self.proxy.cambiato.store(true, Ordering::Release);
        }
    }

    /// Esclude una consegna in corso o non ancora confermata e impedisce nuovi invii.
    pub(crate) fn prenota_chiusura(&self) -> bool {
        let c = blocca(&self.consegna);
        !c.in_corso() && !self.bozza.load(Ordering::Acquire) && !self.uscita() && !self.chiusa_da_noi.swap(true, Ordering::AcqRel)
    }

    /// Chiede la chiusura; se il programma ignora SIGHUP, dopo 3 s lo termina.
    /// Chiude come un terminale che si chiude: SIGHUP al gruppo della sessione, continuando a
    /// leggere l'output (Claude, uscendo, ripristina lo schermo: senza lettore resterebbe bloccato
    /// a scrivere). Poi SIGKILL; fermare il ciclo è solo l'ultima risorsa.
    pub fn chiudi(&self) {
        self.chiusa_da_noi.store(true, Ordering::Release);
        let (pid, uscito, tx) = (self.pid as i32, self.proxy.uscito.clone(), self.tx.clone());
        if pid <= 1 {
            return;
        }
        // Segnali al gruppo di processi di questa sessione, di cui `pid` è il capo.
        use sistema::processi::{Segnale, segnala_gruppo};
        segnala_gruppo(pid, Segnale::Riaggancia);
        std::thread::spawn(move || {
            for (attesa, ultimo) in [(3, false), (3, true)] {
                std::thread::sleep(std::time::Duration::from_secs(attesa));
                if uscito.load(Ordering::Acquire) {
                    return;
                }
                if ultimo {
                    let _ = tx.send(Msg::Shutdown);
                } else {
                    segnala_gruppo(pid, Segnale::Uccidi);
                }
            }
        });
    }

    /// Il processo della sessione è uscito?
    /// Il coordinatore non deve scriverci: tenuta ferma o con una bozza di una persona.
    pub fn occupata(&self) -> bool {
        !self.ferme.lock().unwrap_or_else(|e| e.into_inner()).is_empty() || self.bozza.load(Ordering::Acquire)
    }

    pub fn uscita(&self) -> bool {
        self.proxy.uscito.load(Ordering::Acquire)
    }

    /// Uscita da sola con un errore: il codice (o il segnale col segno meno). Non per i terminali
    /// liberi, il coordinatore (ha il suo avviso) e le sessioni chiuse da Jarvis CCode.
    pub fn uscita_con_errore(&self) -> Option<i32> {
        if self.libera || self.coordinatore || self.chiusa_da_noi.load(Ordering::Acquire) {
            return None;
        }
        self.proxy.codice.lock().unwrap_or_else(|e| e.into_inner()).filter(|c| *c != 0)
    }

    /// Ultima risorsa, quando la chiusura gentile non è bastata.
    pub fn uccidi(&self) {
        self.chiusa_da_noi.store(true, Ordering::Release);
        if !self.uscita() {
            // Il processo figlio di questa sessione.
            sistema::processi::segnala(self.pid as i32, sistema::processi::Segnale::Uccidi);
        }
    }

    pub fn dimensione(&self, cols: u16, righe: u16) {
        let (cols, righe) = (cols.clamp(2, 1000), righe.clamp(1, 500));
        let _uno_alla_volta = self.ridim.lock().unwrap();
        let ws = WindowSize { num_lines: righe, num_cols: cols, cell_width: 7, cell_height: 15 };
        *self.proxy.dim.lock().unwrap() = ws;
        self.term.lock().resize(Dim { cols: cols as usize, righe: righe as usize });
        let _ = self.tx.send(Msg::Resize(ws));
        *self.ridimensionata.lock().unwrap() = Some(std::time::Instant::now());
        self.proxy.cambiato.store(true, Ordering::Release);
    }

    /// Il programma ha scritto qualcosa di nuovo che non sia il ridisegno nei 2 s dopo un
    /// ridimensionamento. Conta l'istante dell'output, non quello in cui lo si guarda.
    pub fn attiva_da_sola(&self) -> bool {
        let u = self.proxy.ultimo_output.load(Ordering::Acquire);
        if u == 0 || self.output_visto.swap(u, Ordering::AcqRel) == u {
            return false;
        }
        let quando = self.proxy.nato + std::time::Duration::from_nanos(u - 1);
        match *self.ridimensionata.lock().unwrap() {
            Some(r) => quando > r + std::time::Duration::from_secs(2) || quando < r,
            None => true,
        }
    }

    /// Lo schermo visibile. Indici dei tratti e colonna del cursore in caratteri della riga.
    pub fn istantanea(&self) -> Schermo {
        let term = self.term.lock();
        let (cols, righe) = (term.columns(), term.screen_lines());
        let c = term.renderable_content();
        let off = c.display_offset as i32;
        let cur = c.cursor.point;
        let cur_visibile = c.cursor.shape != alacritty_terminal::vte::ansi::CursorShape::Hidden;
        let mut linee: Vec<Linea> = (0..righe).map(|_| Linea { t: String::with_capacity(cols), ..Default::default() }).collect();
        let mut conta = vec![0u16; righe];
        let mut cursore = None;
        for ic in c.display_iter {
            let r = ic.point.line.0 + off;
            if r < 0 || r as usize >= righe {
                continue;
            }
            let r = r as usize;
            let cell = ic.cell;
            if cur_visibile && ic.point.line == cur.line && ic.point.column == cur.column {
                cursore = Some((r as u16, conta[r]));
            }
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let mut fg = colore(cell.fg).unwrap_or(PREDEFINITO_TESTO);
            let mut bg = colore(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(PREDEFINITO_FONDO), Some(fg));
            }
            let nascosto = cell.flags.contains(Flags::HIDDEN);
            let ch = if cell.c == '\0' || cell.c == '\t' || nascosto { ' ' } else { cell.c };
            let i = conta[r];
            linee[r].t.push(ch);
            conta[r] += 1;
            // I caratteri combinanti restano attaccati al loro carattere e contano negli indici.
            if !nascosto && let Some(zw) = cell.zerowidth() {
                for z in zw {
                    linee[r].t.push(*z);
                    conta[r] += 1;
                }
            }
            let fine = conta[r];
            if !nascosto && let Some(h) = cell.hyperlink() {
                let url = h.uri();
                match linee[r].l.last_mut() {
                    Some(l) if l.a == i && l.url == url => l.a = fine,
                    _ if url.len() <= LINK_MAX && sistema::link::apribile(url) => {
                        linee[r].l.push(protocollo::Collegamento { da: i, a: fine, url: url.to_string() });
                    }
                    _ => {}
                }
            }
            let grassetto = cell.flags.contains(Flags::BOLD);
            // Il carattere sotto un cursore disegnato dal programma (inverso) resta pieno.
            let tenue = cell.flags.contains(Flags::DIM) && !cell.flags.contains(Flags::INVERSE);
            if fg == PREDEFINITO_TESTO && bg.is_none() && !grassetto && !tenue {
                continue;
            }
            match linee[r].s.last_mut() {
                Some(t) if t.fg == fg && t.bg == bg && t.grassetto == grassetto && t.tenue == tenue && t.a == i => t.a = fine,
                _ => linee[r].s.push(Tratto { da: i, a: fine, fg, bg, grassetto, tenue }),
            }
        }
        let modi = term.mode();
        Schermo {
            cols: cols as u16,
            righe: righe as u16,
            cursore,
            linee,
            app_cursore: modi.contains(TermMode::APP_CURSOR),
            scorrimento: off as u32,
        }
    }
}

/// Un evento della rotella per il programma: 64 su, 65 giù. Riga e carattere da 0; nel
/// terminale contano da 1. La codifica classica sta in un byte: oltre 223 si ferma lì.
fn rotella(su: bool, riga: u16, car: u16, sgr: bool) -> Vec<u8> {
    let pulsante: u16 = if su { 64 } else { 65 };
    if sgr {
        format!("\x1b[<{pulsante};{};{}M", car + 1, riga + 1).into_bytes()
    } else {
        let b = |v: u16| (32 + v).min(255) as u8;
        vec![0x1b, b'[', b'M', b(pulsante), b(car + 1), b(riga + 1)]
    }
}

#[cfg(test)]
mod prove_colori {
    use super::*;

    #[test]
    fn gabbia_per_tutte_le_sessioni_di_lavoro() {
        let prova = Comando::Shell("cat".into());
        assert!(Ruolo::Normale.in_gabbia(&Comando::Claude, false, false));
        assert!(Ruolo::Normale.in_gabbia(&Comando::Claude, false, true));
        assert!(Ruolo::Normale.in_gabbia(&prova, false, true));
        assert!(Ruolo::Normale.in_gabbia(&prova, true, false));
        assert!(!Ruolo::Normale.in_gabbia(&prova, false, false));
        assert!(Ruolo::SolaLettura.in_gabbia(&prova, false, false));
        assert!(Ruolo::SolaLettura.in_gabbia(&prova, false, true));
    }

    #[test]
    fn codex_bypass_solo_in_gabbia_anche_alla_ripresa() {
        use PermessiCodex::*;
        let d = tempfile::tempdir().unwrap();
        let id = "0aa1b2c3-0000-4000-8000-000000000001";
        for (coordinatore, ripresa) in [(false, None), (false, Some(id)), (true, None)] {
            let args = |modo| argomenti_sessione_codex(Path::new("/x/regia"), "", d.path(), modo, ripresa, coordinatore);
            let bypass = "--dangerously-bypass-approvals-and-sandbox";
            let v = args(GabbiaProgetto);
            assert!(v.contains(&bypass.into()) && v.contains(&"--no-daemon".into()));
            assert!(!v.iter().any(|a| a == "-s" || a == "-a" || a == "--approve-for-me"));
            assert_eq!(v.iter().any(|a| a.starts_with("notify=")), coordinatore);
            assert_eq!(v.windows(2).any(|p| p == ["resume", id]), ripresa.is_some());
            let v = args(SenzaGabbia);
            assert!(!v.iter().any(|a| a.starts_with("--dangerously-bypass")));
            assert!(v.windows(2).any(|p| p == ["-s", "workspace-write"]));
            assert!(v.windows(2).any(|p| p == ["-a", "never"]));
            assert!(v.windows(2).any(|p| p == ["-c", "sandbox_workspace_write.network_access=true"]));
            assert_eq!(v.windows(2).any(|p| p == ["resume", id]), ripresa.is_some());
            let v = args(SolaLettura);
            assert!(!v.iter().any(|a| a == bypass || a == "-a" || a.contains("network_access")));
            assert!(v.windows(2).any(|p| p == ["-s", "read-only"]));
        }
    }

    /// Su Linux senza bubblewrap gli agenti partono con un avviso, su macOS mai.
    #[cfg(unix)]
    #[test]
    fn scrittura_senza_gabbia_solo_se_manca_bubblewrap() {
        use std::io::ErrorKind;
        let d = tempfile::tempdir().unwrap();
        let cartella = d.path().join("repo");
        std::fs::create_dir(&cartella).unwrap();
        let manca = || Err(std::io::Error::new(ErrorKind::NotFound, sistema::scrittura::MotoreAssente("bwrap assente")));
        let ripiego = || Ok(("codex".into(), argomenti_sessione_codex(Path::new("/x/regia"), "", &cartella, PermessiCodex::SenzaGabbia, None, false)));
        let esito = esito_gabbia(manca(), Some(Fornitore::Codex), &cartella, ripiego);
        if cfg!(target_os = "macos") {
            assert!(esito.is_err());
        } else {
            let (_, args, avviso) = esito.unwrap();
            assert!(!args.iter().any(|a| a.contains("bypass-approvals")), "{args:?}");
            assert!(avviso.unwrap().contains("altri progetti"));
        }
        for (fornitore, nome) in [(Fornitore::Claude, "Claude Code"), (Fornitore::Goose("openai"), "Goose")] {
            let esito = esito_gabbia(manca(), Some(fornitore), &cartella, || Ok(("agente".into(), vec![])));
            if cfg!(target_os = "macos") {
                assert!(esito.is_err());
            } else {
                let avviso = esito.unwrap().2.unwrap();
                assert!(avviso.contains(nome) && avviso.contains("repo") && avviso.contains("altri progetti"), "{avviso}");
            }
        }
        for fornitore in [Fornitore::Claude, Fornitore::Codex, Fornitore::Goose("")] {
            // Lo stesso tipo di errore senza il marcatore (es. un percorso mancante) non basta.
            for k in [ErrorKind::Unsupported, ErrorKind::PermissionDenied, ErrorKind::NotFound] {
                assert!(esito_gabbia(Err(k.into()), Some(fornitore), &cartella, || panic!("non deve partire senza gabbia")).is_err());
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn ripiego_in_scrittura_solo_se_manca_il_motore_e_avvisa() {
        use std::io::{Error, ErrorKind};
        let d = tempfile::tempdir().unwrap();
        let cartella = d.path().join("repo");
        std::fs::create_dir(&cartella).unwrap();
        let ripiego = || {
            let regia = Path::new("/x/regia");
            Ok(("C:/Program Files/codex.exe".into(), argomenti_sessione_codex(regia, "", &cartella, PermessiCodex::SenzaGabbia, None, false)))
        };
        let manca = || Err(Error::new(ErrorKind::Unsupported, sistema::scrittura::MotoreAssente("AppContainer non supportato")));
        let (_, args, avviso) = esito_gabbia(manca(), Some(Fornitore::Codex), &cartella, ripiego).unwrap();
        assert_eq!(&args[..3], ["--programma-sessione", "scrittura", "C:/Program Files/codex.exe"]);
        assert!(args.contains(&"workspace-write".into()));
        assert!(!args.iter().any(|a| a.contains("bypass-approvals") || a.contains("trust_level")));
        let avviso = avviso.unwrap();
        assert!(avviso.contains("repo") && avviso.contains("workspace-write"));
        assert!(avviso.contains("altri progetti"));
        assert!(avviso.contains("Windows") && avviso.contains("senza ACL"));
        assert!(esito_gabbia(manca(), None, &cartella, ripiego).is_err());
        for fornitore in [Fornitore::Claude, Fornitore::Codex, Fornitore::Goose("")] {
            assert!(esito_gabbia(Err(ErrorKind::PermissionDenied.into()), Some(fornitore), &cartella, ripiego).is_err());
            assert!(esito_gabbia(Err(ErrorKind::Unsupported.into()), Some(fornitore), &cartella, ripiego).is_err());
        }
        let (_, args, avviso) = esito_gabbia(manca(), Some(Fornitore::Goose("claude-code")), &cartella,
            || Ok(("goose.exe".into(), argomenti_goose(Path::new("regia.exe"), "", "id", true)))).unwrap();
        assert_eq!(&args[..7], ["--programma-sessione", "scrittura", "goose.exe", "session", "--name", "regia-id", "--resume"]);
        let avviso = avviso.unwrap();
        assert!(avviso.contains("Goose") && avviso.contains("repo") && avviso.contains("altri progetti"), "{avviso}");
        let (_, args, avviso) = esito_gabbia(manca(), Some(Fornitore::Claude), &cartella.join("coordinatore"),
            || Ok(("claude".into(), vec!["--resume".into()]))).unwrap();
        assert_eq!(args.last().unwrap(), "--resume");
        let avviso = avviso.unwrap();
        assert!(avviso.contains("Claude Code") && avviso.contains("coordinatore"));
        assert!(avviso.contains("senza la gabbia") && avviso.contains("altri progetti"));
        let (p, _, avviso) = esito_gabbia(Ok(("gabbia".into(), vec![])), Some(Fornitore::Codex), &cartella, || panic!()).unwrap();
        assert!(p.ends_with("gabbia") && avviso.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn intermedio_in_scrittura_rimuove_solo_le_variabili_del_custode() {
        let comando = programma_sessione("scrittura", "codex.exe").unwrap();
        let eliminate: std::collections::BTreeSet<_> = comando.get_envs()
            .map(|(k, v)| { assert!(v.is_none()); k.to_str().unwrap() }).collect();
        assert_eq!(eliminate, VARIABILI_DEL_CUSTODE.into_iter().collect());
        let errore = sistema::scrittura::comando(&[], None, Path::new(""), Path::new("codex.exe"), vec![], |_| {}).unwrap_err();
        assert_eq!(errore.kind(), std::io::ErrorKind::Unsupported);
    }

    #[test]
    fn intermedio_del_lucchetto_rimuove_le_variabili_estranee() {
        use std::env::{current_exe, var_os};
        // Leggi le variabili direttamente nel figlio. Anche una variabile
        // vuota sarebbe presente, senza dipendere dalla shell o dalla sua codifica.
        if var_os("REGIA_PROVA_FIGLIO_RIPIEGO").is_some() {
            assert_eq!(var_os("OPENAI_PROVA").unwrap(), "codex");
            for nome in ["ANTHROPIC_AUTH_TOKEN", "REGIA_DATI", "REGIA_DIARI", "REGIA_PROVA_RIPIEGO"] {
                assert!(var_os(nome).is_none(), "{nome}");
            }
            #[cfg(windows)]
            for nome in ["TMP", "TEMP"] {
                assert_eq!(var_os(nome).unwrap(), var_os("TMPDIR").unwrap());
            }
            return;
        }
        let d;
        let eseguibile = current_exe().unwrap();
        let mut prova = if var_os("REGIA_PROVA_RIPIEGO").is_some() {
            let mut figlio = programma_sessione("codex", eseguibile).unwrap();
            figlio.env("REGIA_PROVA_FIGLIO_RIPIEGO", "1");
            figlio
        } else {
            // Simula le variabili ereditate dalla PTY senza cambiare quelle degli altri test.
            d = tempfile::tempdir().unwrap();
            let privata = d.path().join("privata");
            std::fs::create_dir(&privata).unwrap();
            let mut intermedio = std::process::Command::new(eseguibile);
            intermedio.env_clear().env("REGIA_PROVA_RIPIEGO", "1")
                .env("REGIA_DATI", d.path()).env("REGIA_DIARI", d.path()).env("TMPDIR", privata)
                .env("OPENAI_PROVA", "codex").env("ANTHROPIC_AUTH_TOKEN", "estranea");
            #[cfg(windows)]
            intermedio.env("SystemRoot", var_os("SystemRoot").unwrap()).env("TEMP", d.path()).env("TMP", d.path());
            intermedio
        };
        let nome = std::thread::current().name().unwrap().to_string();
        let esito = prova.args(["--exact", &nome]).output().unwrap();
        assert!(esito.status.success() && String::from_utf8_lossy(&esito.stdout).contains("1 passed"), "{esito:?}");
    }

    #[test]
    fn colori_chiesti_in_rgb() {
        assert_eq!(risposta_colore(1), 0xff6b6b);
        assert_eq!(risposta_colore(15), 0xffffff);
        assert_eq!(risposta_colore(256), 0xdbe6f8, "testo");
        assert_eq!(risposta_colore(257), 0x0a1526, "fondo");
        assert_eq!(risposta_colore(16), 0x000000);
        assert_eq!(risposta_colore(232), 0x080808);
        assert_eq!(risposta_colore(259), 0x1b2b44, "dim nero: il nero");
    }
}
