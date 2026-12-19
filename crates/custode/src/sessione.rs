//! Una sessione: PTY, terminale e stato ricavato dagli hook.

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
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use protocollo::{Info, Linea, StatoSessione, Tratto};

use crate::Comando;

pub const STORICO: usize = 2000;
pub const TESTO: u32 = 0xdbe6f8;
pub const FONDO: u32 = 0x0a1526;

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
        256 | 267 => TESTO,
        _ => FONDO,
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
    pub uscito: Arc<AtomicBool>,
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
            Event::Wakeup => self.cambiato.store(true, Ordering::Release),
            Event::ChildExit(_) | Event::Exit => {
                self.uscito.store(true, Ordering::Release);
                self.cambiato.store(true, Ordering::Release);
            }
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

/// Uno schermo: dimensioni, cursore (riga, carattere) e righe.
#[derive(Clone, Debug, PartialEq)]
pub struct Schermo {
    pub cols: u16,
    pub righe: u16,
    pub cursore: Option<(u16, u16)>,
    pub linee: Vec<Linea>,
}

pub struct Sessione {
    pub id: u64,
    pub cartella: PathBuf,
    pub nome: String,
    pub uuid: String,
    pub segreto: String,
    pub stato: Mutex<StatoSessione>,
    term: Arc<FairMutex<Term<Proxy>>>,
    tx: EventLoopSender,
    pub proxy: Proxy,
    pub uscita_annunciata: AtomicBool,
}

/// Come avviare una sessione.
pub struct Avvio<'a> {
    pub id: u64,
    pub cartella: &'a Path,
    pub uuid: &'a str,
    pub segreto: &'a str,
    pub riprendi: bool,
    pub impostazioni: &'a Path,
    pub dati: &'a Path,
    pub comando: &'a Comando,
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
            cambiato: Arc::new(AtomicBool::new(true)),
            uscito: Arc::new(AtomicBool::new(false)),
            tx: Arc::new(OnceLock::new()),
            dim: Arc::new(Mutex::new(ws)),
        };
        let cfg = TermConfig { scrolling_history: STORICO, ..TermConfig::default() };
        let term = Arc::new(FairMutex::new(Term::new(cfg, &Dim { cols, righe }, proxy.clone())));
        let env = HashMap::from([
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
            ("REGIA_SESSIONE".to_string(), a.id.to_string()),
            ("REGIA_SEGRETO".to_string(), a.segreto.to_string()),
            ("REGIA_DATI".to_string(), a.dati.display().to_string()),
            ("COMPOSE_PROJECT_NAME".to_string(), format!("regia-{}", a.id)),
        ]);
        let mut argomenti = vec![
            if a.riprendi { "--resume".to_string() } else { "--session-id".to_string() },
            a.uuid.to_string(),
            "--settings".to_string(),
            a.impostazioni.display().to_string(),
        ];
        let shell = match a.comando {
            Comando::Claude => {
                // Shell di login interattiva: trova `claude` con il PATH dell'utente.
                let mut v = vec!["-ilc".to_string(), "exec claude \"$@\"".to_string(), "zsh".to_string()];
                v.append(&mut argomenti);
                tty::Shell::new("/bin/zsh".into(), v)
            }
            Comando::Shell(c) => tty::Shell::new("/bin/sh".into(), vec!["-c".into(), c.clone()]),
            Comando::Programma(p) => tty::Shell::new(p.display().to_string(), argomenti),
        };
        let opts = tty::Options { shell: Some(shell), working_directory: Some(a.cartella.to_path_buf()), drain_on_exit: true, env };
        let pty = tty::new(&opts, ws, a.id)?;
        let el = EventLoop::new(term.clone(), proxy.clone(), pty, true, false)?;
        let tx = el.channel();
        let _ = proxy.tx.set(tx.clone());
        let filo = el.spawn();
        // Sorveglianza: quando il ciclo del terminale finisce, per qualunque motivo, la sessione è uscita.
        let p = proxy.clone();
        std::thread::spawn(move || {
            let _ = filo.join();
            p.uscito.store(true, Ordering::Release);
            p.cambiato.store(true, Ordering::Release);
        });
        Ok(Sessione {
            id: a.id,
            cartella: a.cartella.to_path_buf(),
            nome: nome_di(a.cartella),
            uuid: a.uuid.to_string(),
            segreto: a.segreto.to_string(),
            stato: Mutex::new(StatoSessione::default()),
            term,
            tx,
            proxy,
            uscita_annunciata: AtomicBool::new(false),
        })
    }

    pub fn info(&self) -> Info {
        Info {
            id: self.id,
            cartella: self.cartella.clone(),
            nome: self.nome.clone(),
            uuid: self.uuid.clone(),
            sintesi: self.stato.lock().unwrap().sintesi(),
        }
    }

    pub fn tasti(&self, b: Vec<u8>) {
        let _ = self.tx.send(Msg::Input(Cow::Owned(b)));
    }

    pub fn chiudi(&self) {
        let _ = self.tx.send(Msg::Shutdown);
    }

    pub fn dimensione(&self, cols: u16, righe: u16) {
        let (cols, righe) = (cols.clamp(2, 1000), righe.clamp(1, 500));
        let ws = WindowSize { num_lines: righe, num_cols: cols, cell_width: 7, cell_height: 15 };
        *self.proxy.dim.lock().unwrap() = ws;
        self.term.lock().resize(Dim { cols: cols as usize, righe: righe as usize });
        let _ = self.tx.send(Msg::Resize(ws));
        self.proxy.cambiato.store(true, Ordering::Release);
    }

    /// Lo schermo visibile. Indici dei tratti e colonna del cursore in caratteri della riga.
    pub fn istantanea(&self) -> Schermo {
        let term = self.term.lock();
        let (cols, righe) = (term.columns(), term.screen_lines());
        let c = term.renderable_content();
        let off = c.display_offset as i32;
        let cur = c.cursor.point;
        let cur_visibile = c.cursor.shape != alacritty_terminal::vte::ansi::CursorShape::Hidden;
        let mut linee: Vec<Linea> = (0..righe).map(|_| Linea { t: String::with_capacity(cols), s: Vec::new() }).collect();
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
            let mut fg = colore(cell.fg).unwrap_or(TESTO);
            let mut bg = colore(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(FONDO), Some(fg));
            }
            let ch = if cell.c == '\0' || cell.c == '\t' || cell.flags.contains(Flags::HIDDEN) { ' ' } else { cell.c };
            linee[r].t.push(ch);
            let i = conta[r];
            conta[r] += 1;
            let grassetto = cell.flags.contains(Flags::BOLD);
            if fg == TESTO && bg.is_none() && !grassetto {
                continue;
            }
            match linee[r].s.last_mut() {
                Some(t) if t.fg == fg && t.bg == bg && t.grassetto == grassetto && t.a == i => t.a = i + 1,
                _ => linee[r].s.push(Tratto { da: i, a: i + 1, fg, bg, grassetto }),
            }
        }
        Schermo { cols: cols as u16, righe: righe as u16, cursore, linee }
    }
}
