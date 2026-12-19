// Prova tecnica usa e getta, passo 5: il custode.
//
// Processo senza interfaccia che possiede i PTY e i terminali. La finestra può morire e
// tornare: le sessioni restano qui, con il loro contenuto e i loro processi.
//
// Socket: `REGIA_CUSTODE`, altrimenti ~/Library/Application Support/regia-spike/custode.sock,
// permessi 0600 in una cartella 0700. Messaggi a righe JSON:
//   dalla finestra: {"op":"elenco"} {"op":"apri","cwd":"…","cmd":"…"}
//                   {"op":"tasti","id":1,"b64":"…"} {"op":"dimensione","id":1,"cols":80,"righe":24}
//                   {"op":"schermo","id":1}
//   dal custode:    {"ev":"elenco","sessioni":[…]} {"ev":"aperto","id":1,"pid":…}
//                   {"ev":"schermo","id":1,…} {"ev":"cambiato","id":1} {"ev":"uscita","id":1}
//                   {"ev":"errore","messaggio":"…"}
//
// Uso:  custode               serve
//       custode chiedi JSON   manda una richiesta e stampa le risposte per 300 ms
//       custode eco           misura la latenza interna tasto → eco su 100 tasti
use std::{
    borrow::Cow,
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event, EventListener, WindowSize},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::Dimensions,
    sync::FairMutex,
    term::{Config, Term, cell::Flags},
    tty,
    vte::ansi::{Color, NamedColor, Rgb},
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const STORICO: usize = 2000;
const FOTOGRAMMA: Duration = Duration::from_millis(16);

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

/// Colori ANSI di base, come nella finestra.
const TAVOLOZZA: [u32; 16] = [
    0x1b2b44, 0xff6b6b, 0xa6e22e, 0xffd089, 0x6fa8ff, 0xc792ea, 0x5ee0d0, 0xc8d3e6, 0x4a6187,
    0xff8f8f, 0xc3f36a, 0xffe2a8, 0x9cc4ff, 0xdcb6f5, 0x8fe8d6, 0xffffff,
];

fn indice(i: usize) -> u32 {
    match i {
        0..=15 => TAVOLOZZA[i],
        16..=231 => {
            let n = i - 16;
            let liv = |v: usize| if v == 0 { 0 } else { 55 + v as u32 * 40 };
            (liv(n / 36) << 16) | (liv((n / 6) % 6) << 8) | liv(n % 6)
        }
        232..=255 => {
            let g = 8 + (i as u32 - 232) * 10;
            (g << 16) | (g << 8) | g
        }
        256 | 267 => 0xdbe6f8,
        _ => 0x0a1526,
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

/// Riceve gli eventi del terminale: segna la sessione come cambiata o uscita.
#[derive(Clone)]
struct Proxy {
    cambiato: Arc<AtomicBool>,
    uscito: Arc<AtomicBool>,
    tx: Arc<OnceLock<EventLoopSender>>,
    dim: Arc<Mutex<WindowSize>>,
    /// Per la misura dell'eco: momento dell'ultimo risveglio.
    sveglia: Arc<Mutex<Option<mpsc::Sender<Instant>>>>,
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
                if let Some(s) = self.sveglia.lock().unwrap().as_ref() {
                    let _ = s.send(Instant::now());
                }
            }
            Event::ChildExit(_) | Event::Exit => self.uscito.store(true, Ordering::Release),
            Event::PtyWrite(s) => self.scrivi(s),
            Event::TextAreaSizeRequest(f) => self.scrivi(f(*self.dim.lock().unwrap())),
            Event::ColorRequest(i, f) => {
                let c = indice(i);
                self.scrivi(f(Rgb { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8 }));
            }
            _ => {}
        }
    }
}

struct Sessione {
    id: u32,
    pid: u32,
    cwd: String,
    term: Arc<FairMutex<Term<Proxy>>>,
    tx: EventLoopSender,
    proxy: Proxy,
    uscita_annunciata: AtomicBool,
}

/// Una riga dello schermo: testo e tratti con stile (indici in caratteri).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Riga {
    pub t: String,
    /// [inizio, fine, primo piano, sfondo (-1 = nessuno), grassetto]
    pub s: Vec<(u32, u32, u32, i64, bool)>,
}

impl Sessione {
    fn apri(id: u32, cwd: &str, cmd: Option<&str>) -> std::io::Result<Self> {
        let (cols, righe) = (80, 24);
        let ws = WindowSize { num_lines: righe as u16, num_cols: cols as u16, cell_width: 6, cell_height: 13 };
        let proxy = Proxy {
            cambiato: Arc::new(AtomicBool::new(true)),
            uscito: Arc::new(AtomicBool::new(false)),
            tx: Arc::new(OnceLock::new()),
            dim: Arc::new(Mutex::new(ws)),
            sveglia: Arc::new(Mutex::new(None)),
        };
        let cfg = Config { scrolling_history: STORICO, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(cfg, &Dim { cols, righe }, proxy.clone())));
        let env = HashMap::from([
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
        ]);
        let opts = tty::Options {
            shell: cmd.map(|c| tty::Shell::new("/bin/zsh".into(), vec!["-ilc".into(), c.into()])),
            working_directory: Some(PathBuf::from(cwd)),
            // Legge tutto l'output rimasto prima di dichiarare la sessione uscita.
            drain_on_exit: true,
            env,
        };
        let pty = tty::new(&opts, ws, id as u64)?;
        let pid = pty.child().id();
        let el = EventLoop::new(term.clone(), proxy.clone(), pty, true, false)?;
        let tx = el.channel();
        let _ = proxy.tx.set(tx.clone());
        el.spawn();
        Ok(Sessione { id, pid, cwd: cwd.to_string(), term, tx, proxy, uscita_annunciata: AtomicBool::new(false) })
    }

    fn dimensione(&self, cols: usize, righe: usize) {
        let (cols, righe) = (cols.clamp(2, 1000), righe.clamp(1, 500));
        let ws = WindowSize { num_lines: righe as u16, num_cols: cols as u16, cell_width: 6, cell_height: 13 };
        *self.proxy.dim.lock().unwrap() = ws;
        self.term.lock().resize(Dim { cols, righe });
        let _ = self.tx.send(Msg::Resize(ws));
    }

    /// Lo schermo intero: righe con stile, cursore, dimensioni.
    fn schermo(&self) -> Value {
        let term = self.term.lock();
        let (cols, righe) = (term.columns(), term.screen_lines());
        let c = term.renderable_content();
        let off = c.display_offset as i32;
        let cur = c.cursor.point;
        let mut out: Vec<Riga> = (0..righe).map(|_| Riga { t: String::with_capacity(cols), s: Vec::new() }).collect();
        let mut conta = vec![0u32; righe];
        for ic in c.display_iter {
            let r = ic.point.line.0 + off;
            if r < 0 || r as usize >= righe {
                continue;
            }
            let r = r as usize;
            let cell = ic.cell;
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let mut fg = colore(cell.fg).unwrap_or(0xdbe6f8);
            let mut bg = colore(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(0x0a1526), Some(fg));
            }
            let ch = if cell.c == '\0' || cell.c == '\t' || cell.flags.contains(Flags::HIDDEN) { ' ' } else { cell.c };
            out[r].t.push(ch);
            let i = conta[r];
            conta[r] += 1;
            let chiave = (fg, bg.map_or(-1, |b| b as i64), cell.flags.contains(Flags::BOLD));
            if chiave == (0xdbe6f8, -1, false) {
                continue;
            }
            match out[r].s.last_mut() {
                Some(t) if (t.2, t.3, t.4) == chiave && t.1 == i => t.1 = i + 1,
                _ => out[r].s.push((i, i + 1, chiave.0, chiave.1, chiave.2)),
            }
        }
        json!({
            "ev": "schermo", "id": self.id, "cols": cols, "righe": righe,
            "cursore": [cur.line.0 + off, cur.column.0], "linee": out,
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Richiesta {
    Elenco,
    Apri { cwd: String, cmd: Option<String> },
    Tasti { id: u32, b64: String },
    Dimensione { id: u32, cols: usize, righe: usize },
    Schermo { id: u32 },
}

#[derive(Default)]
struct Stato {
    sessioni: Vec<Arc<Sessione>>,
    prossimo: u32,
    clienti: Vec<Arc<Mutex<UnixStream>>>,
}

type Condiviso = Arc<Mutex<Stato>>;

fn percorso_socket() -> PathBuf {
    if let Some(p) = std::env::var_os("REGIA_CUSTODE") {
        return PathBuf::from(p);
    }
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    casa.join("Library/Application Support/regia-spike/custode.sock")
}

fn manda(cliente: &Mutex<UnixStream>, v: &Value) -> bool {
    let mut riga = v.to_string();
    riga.push('\n');
    cliente.lock().unwrap().write_all(riga.as_bytes()).is_ok()
}

fn rispondi(stato: &Condiviso, r: Richiesta) -> Value {
    let trova = |id: u32| stato.lock().unwrap().sessioni.iter().find(|s| s.id == id).cloned();
    match r {
        Richiesta::Elenco => {
            let st = stato.lock().unwrap();
            let sessioni: Vec<Value> = st
                .sessioni
                .iter()
                .map(|s| {
                    let t = s.term.lock();
                    json!({"id": s.id, "pid": s.pid, "cwd": s.cwd, "cols": t.columns(), "righe": t.screen_lines(),
                           "uscito": s.proxy.uscito.load(Ordering::Acquire)})
                })
                .collect();
            json!({"ev": "elenco", "sessioni": sessioni})
        }
        Richiesta::Apri { cwd, cmd } => {
            let id = {
                let mut st = stato.lock().unwrap();
                st.prossimo += 1;
                st.prossimo
            };
            match Sessione::apri(id, &cwd, cmd.as_deref()) {
                Ok(s) => {
                    let pid = s.pid;
                    stato.lock().unwrap().sessioni.push(Arc::new(s));
                    json!({"ev": "aperto", "id": id, "pid": pid})
                }
                Err(e) => json!({"ev": "errore", "messaggio": format!("apertura: {e}")}),
            }
        }
        Richiesta::Tasti { id, b64 } => match (trova(id), base64::engine::general_purpose::STANDARD.decode(b64)) {
            (Some(s), Ok(b)) => {
                let _ = s.tx.send(Msg::Input(Cow::Owned(b)));
                Value::Null
            }
            (None, _) => json!({"ev": "errore", "messaggio": format!("sessione {id} inesistente")}),
            (_, Err(e)) => json!({"ev": "errore", "messaggio": format!("base64: {e}")}),
        },
        Richiesta::Dimensione { id, cols, righe } => match trova(id) {
            Some(s) => {
                s.dimensione(cols, righe);
                Value::Null
            }
            None => json!({"ev": "errore", "messaggio": format!("sessione {id} inesistente")}),
        },
        Richiesta::Schermo { id } => match trova(id) {
            Some(s) => s.schermo(),
            None => json!({"ev": "errore", "messaggio": format!("sessione {id} inesistente")}),
        },
    }
}

fn servi_cliente(stato: Condiviso, flusso: UnixStream) {
    let Ok(lettura) = flusso.try_clone() else { return };
    // Prima di registrarlo: una finestra che non legge non può bloccare gli avvisi alle altre.
    let _ = flusso.set_write_timeout(Some(Duration::from_millis(200)));
    let cliente = Arc::new(Mutex::new(flusso));
    stato.lock().unwrap().clienti.push(cliente.clone());
    for riga in BufReader::new(lettura).lines() {
        let Ok(riga) = riga else { break };
        if riga.trim().is_empty() {
            continue;
        }
        let risposta = match serde_json::from_str::<Richiesta>(&riga) {
            Ok(r) => rispondi(&stato, r),
            Err(e) => json!({"ev": "errore", "messaggio": format!("richiesta non valida: {e}")}),
        };
        if !risposta.is_null() && !manda(&cliente, &risposta) {
            break;
        }
    }
    // Finestra chiusa o morta: il custode la dimentica e continua.
    stato.lock().unwrap().clienti.retain(|c| !Arc::ptr_eq(c, &cliente));
}

/// Al più un avviso per sessione ogni 16 ms, a tutte le finestre agganciate.
fn avvisi(stato: Condiviso) {
    loop {
        thread::sleep(FOTOGRAMMA);
        let (sessioni, clienti) = {
            let st = stato.lock().unwrap();
            (st.sessioni.clone(), st.clienti.clone())
        };
        let mut eventi = Vec::new();
        for s in &sessioni {
            if s.proxy.cambiato.swap(false, Ordering::AcqRel) {
                eventi.push(json!({"ev": "cambiato", "id": s.id}));
            }
            if s.proxy.uscito.load(Ordering::Acquire) && !s.uscita_annunciata.swap(true, Ordering::AcqRel) {
                eventi.push(json!({"ev": "uscita", "id": s.id}));
            }
        }
        if eventi.is_empty() || clienti.is_empty() {
            continue;
        }
        let mut morti = Vec::new();
        for c in &clienti {
            if !eventi.iter().all(|e| manda(c, e)) {
                morti.push(c.clone());
            }
        }
        if !morti.is_empty() {
            stato.lock().unwrap().clienti.retain(|c| !morti.iter().any(|m| Arc::ptr_eq(c, m)));
        }
    }
}

fn servi() -> std::io::Result<()> {
    let percorso = percorso_socket();
    if let Some(cartella) = percorso.parent() {
        std::fs::create_dir_all(cartella)?;
        std::fs::set_permissions(cartella, std::fs::Permissions::from_mode(0o700))?;
    }
    if percorso.exists() {
        if UnixStream::connect(&percorso).is_ok() {
            eprintln!("custode già in ascolto su {}", percorso.display());
            std::process::exit(1);
        }
        std::fs::remove_file(&percorso)?;
    }
    let ascolto = UnixListener::bind(&percorso)?;
    std::fs::set_permissions(&percorso, std::fs::Permissions::from_mode(0o600))?;
    eprintln!("custode in ascolto su {}", percorso.display());
    let stato: Condiviso = Arc::default();
    let s = stato.clone();
    thread::spawn(move || avvisi(s));
    for flusso in ascolto.incoming() {
        match flusso {
            Ok(f) => {
                let s = stato.clone();
                thread::spawn(move || servi_cliente(s, f));
            }
            Err(e) => eprintln!("connessione: {e}"),
        }
    }
    Ok(())
}

fn chiedi(richiesta: &str) -> std::io::Result<()> {
    let mut f = UnixStream::connect(percorso_socket())?;
    f.write_all(format!("{richiesta}\n").as_bytes())?;
    // Gli avvisi «cambiato» arrivano di continuo se qualcuno scrive: si aspetta la prima
    // risposta vera, al più 300 ms in tutto.
    let fine = Instant::now() + Duration::from_millis(300);
    let mut lettore = BufReader::new(f);
    let mut riga = String::new();
    while let Some(resta) = fine.checked_duration_since(Instant::now()) {
        lettore.get_ref().set_read_timeout(Some(resta.max(Duration::from_millis(1))))?;
        riga.clear();
        match lettore.read_line(&mut riga) {
            Ok(0) | Err(_) => break,
            Ok(_) if riga.contains("\"cambiato\"") => {}
            Ok(_) => {
                print!("{riga}");
                break;
            }
        }
    }
    Ok(())
}

/// Latenza interna: tasto mandato al PTY → risveglio del terminale con l'eco, su `cat`.
fn eco() -> std::io::Result<()> {
    let s = Sessione::apri(1, "/tmp", Some("cat"))?;
    thread::sleep(Duration::from_millis(800));
    let (tx, rx) = mpsc::channel();
    *s.proxy.sveglia.lock().unwrap() = Some(tx);
    let mut tempi = Vec::new();
    for _ in 0..100 {
        while rx.try_recv().is_ok() {}
        let t0 = Instant::now();
        let _ = s.tx.send(Msg::Input(Cow::Borrowed(b"x")));
        if let Ok(t) = rx.recv_timeout(Duration::from_secs(1)) {
            tempi.push(t.duration_since(t0));
        }
        thread::sleep(Duration::from_millis(20));
    }
    tempi.sort();
    if tempi.is_empty() {
        eprintln!("eco: nessun campione raccolto");
        std::process::exit(1);
    }
    let us = |d: Duration| d.as_micros();
    println!(
        "eco interna su {} tasti: mediana {} µs, 90° percentile {} µs",
        tempi.len(),
        us(tempi[tempi.len() / 2]),
        us(tempi[tempi.len() * 9 / 10])
    );
    let _ = s.tx.send(Msg::Shutdown);
    Ok(())
}

fn main() -> std::io::Result<()> {
    // Avviato da dentro Claude Code, il custode non deve passare alle sessioni i segni della
    // sessione madre: le farebbe sentire annidate.
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        // SAFETY: all'avvio, prima di creare thread.
        unsafe { std::env::remove_var(k) };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("servi") => servi(),
        Some("chiedi") => chiedi(args.get(1).map(String::as_str).unwrap_or(r#"{"op":"elenco"}"#)),
        Some("eco") => eco(),
        Some(altro) => {
            eprintln!("comando sconosciuto: {altro}");
            std::process::exit(2);
        }
    }
}
