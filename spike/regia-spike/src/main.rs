// Prova tecnica usa e getta: passo 2, N terminali veri (alacritty_terminal) dentro GPUI.
//
// Variabili d'ambiente:
//   REGIA_N    numero di terminali (30)
//   REGIA_CMD  comando lanciato nei primi REGIA_K terminali (gli altri: shell)
//   REGIA_K    quanti terminali lanciano REGIA_CMD (tutti)
//   REGIA_CWD  cartella di lavoro
//   REGIA_FONT    font dei terminali (altrimenti il primo con le icone che trova)
//   REGIA_ATTIVO  indice del terminale grande all'avvio
//   REGIA_SCRIVI  testo inviato al terminale attivo dopo 3 s (\n = Invio)
//   REGIA_FOTO    percorso PNG: la finestra si fotografa da sola ogni secondo
// Clic su un terminale: diventa grande e riceve la tastiera. Mentre ci scrivi resta fermo;
// con Invio rientra nel mosaico. Cmd+0: nessun terminale attivo. Cmd+V incolla, Cmd+C copia
// la selezione, trascinare seleziona, la rotella scorre lo storico.
use std::{
    borrow::Cow,
    collections::HashMap,
    ops::Range,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event, EventListener, WindowSize},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point as Cella, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config, Term, TermMode, cell::Flags},
    tty,
    vte::ansi::{Color, NamedColor, Rgb},
};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, FocusHandle,
    FontWeight, HighlightStyle, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    ScrollDelta, ScrollEvent, SharedString, StyledText, TaskExt as _, UTF16Selection, Window,
    WindowBounds, WindowOptions, canvas, div, font, prelude::*, px, rgb, size,
};
use mosaico::{Ferma, Posto, Rett, Tessera, disponi};
use gpui_platform::application;

const FONT: f32 = 10.0;
const FG: u32 = 0xdbe6f8;
const BG: u32 = 0x0a1526;
const TITOLO: f32 = 16.0;
const TAVOLOZZA: [u32; 16] = [
    0x1b2b44, 0xff6b6b, 0xa6e22e, 0xffd089, 0x6fa8ff, 0xc792ea, 0x5ee0d0, 0xc8d3e6, 0x4a6187,
    0xff8f8f, 0xc3f36a, 0xffe2a8, 0x9cc4ff, 0xdcb6f5, 0x8fe8d6, 0xffffff,
];

fn indice(i: usize) -> u32 {
    match i {
        0..=15 => TAVOLOZZA[i],
        16..=231 => {
            let i = i - 16;
            let c = |v: usize| if v == 0 { 0 } else { (55 + v * 40) as u32 };
            (c(i / 36) << 16) | (c((i / 6) % 6) << 8) | c(i % 6)
        }
        232..=255 => {
            let v = (8 + (i - 232) * 10) as u32;
            (v << 16) | (v << 8) | v
        }
        257 => BG,
        _ => FG,
    }
}

/// Colore di una cella; `None` vuol dire «sfondo predefinito».
fn colore(c: Color) -> Option<u32> {
    match c {
        Color::Spec(Rgb { r, g, b }) => Some(((r as u32) << 16) | ((g as u32) << 8) | b as u32),
        Color::Indexed(i) => Some(indice(i as usize)),
        Color::Named(NamedColor::Background) => None,
        Color::Named(n) => Some(indice(n as usize)),
    }
}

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

#[derive(Clone)]
struct Proxy {
    sporco: Arc<AtomicBool>,
    sveglia: mpsc::UnboundedSender<()>,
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
            // Un solo risveglio per fotogramma, qualunque sia il numero di terminali che scrivono.
            Event::Wakeup => {
                if !self.sporco.swap(true, Ordering::AcqRel) {
                    let _ = self.sveglia.unbounded_send(());
                }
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

struct Terminale {
    nome: String,
    term: Arc<FairMutex<Term<Proxy>>>,
    tx: EventLoopSender,
    dim: Arc<Mutex<WindowSize>>,
    cols: usize,
    righe: usize,
}

type Riga = (SharedString, Vec<(Range<usize>, HighlightStyle)>);

impl Terminale {
    fn apri(
        i: usize,
        cmd: Option<&str>,
        cwd: &PathBuf,
        sporco: &Arc<AtomicBool>,
        sveglia: &mpsc::UnboundedSender<()>,
    ) -> Self {
        let (cols, righe) = (80, 24);
        let ws = WindowSize { num_lines: righe as u16, num_cols: cols as u16, cell_width: 6, cell_height: 13 };
        let dim = Arc::new(Mutex::new(ws));
        let txc = Arc::new(OnceLock::new());
        let proxy =
            Proxy { sporco: sporco.clone(), sveglia: sveglia.clone(), tx: txc.clone(), dim: dim.clone() };
        let cfg = Config { scrolling_history: 2000, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(cfg, &Dim { cols, righe }, proxy.clone())));
        let mut env = HashMap::new();
        env.insert("TERM".to_string(), "xterm-256color".to_string());
        env.insert("COLORTERM".to_string(), "truecolor".to_string());
        let opts = tty::Options {
            shell: cmd.map(|c| tty::Shell::new("/bin/zsh".into(), vec!["-ilc".into(), c.into()])),
            working_directory: Some(cwd.clone()),
            drain_on_exit: false,
            env,
        };
        let pty = tty::new(&opts, ws, i as u64).expect("apertura pty");
        let el = EventLoop::new(term.clone(), proxy, pty, false, false).expect("event loop");
        let tx = el.channel();
        let _ = txc.set(tx.clone());
        el.spawn();
        Terminale { nome: format!("istanza-{:02}", i + 1), term, tx, dim, cols, righe }
    }

    fn ridimensiona(&mut self, cols: usize, righe: usize, cw: f32, ch: f32) {
        if cols == self.cols && righe == self.righe {
            return;
        }
        self.cols = cols;
        self.righe = righe;
        let ws = WindowSize {
            num_lines: righe as u16,
            num_cols: cols as u16,
            cell_width: cw as u16,
            cell_height: ch as u16,
        };
        *self.dim.lock().unwrap() = ws;
        self.term.lock().resize(Dim { cols, righe });
        let _ = self.tx.send(Msg::Resize(ws));
    }

    fn righe(&self, attivo: bool) -> Vec<Riga> {
        let term = self.term.lock();
        let c = term.renderable_content();
        let off = c.display_offset as i32;
        let cur = c.cursor.point;
        let sel = c.selection;
        let mut testo: Vec<String> = (0..self.righe).map(|_| String::with_capacity(self.cols)).collect();
        let mut stili: Vec<Vec<(Range<usize>, (u32, Option<u32>, bool))>> = vec![Vec::new(); self.righe];
        for ic in c.display_iter {
            let r = ic.point.line.0 + off;
            if r < 0 || r as usize >= self.righe {
                continue;
            }
            let r = r as usize;
            let cell = ic.cell;
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let mut fg = colore(cell.fg).unwrap_or(FG);
            let mut bg = colore(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(BG), Some(fg));
            }
            if sel.is_some_and(|s| s.contains(ic.point)) {
                (fg, bg) = (BG, Some(0x9cc4ff));
            }
            if attivo && ic.point == cur {
                (fg, bg) = (BG, Some(FG));
            }
            let ch = if cell.c == '\0' || cell.flags.contains(Flags::HIDDEN) { ' ' } else { cell.c };
            let da = testo[r].len();
            testo[r].push(ch);
            let chiave = (fg, bg, cell.flags.contains(Flags::BOLD));
            if chiave == (FG, None, false) {
                continue;
            }
            match stili[r].last_mut() {
                Some((rg, k)) if *k == chiave && rg.end == da => rg.end = testo[r].len(),
                _ => stili[r].push((da..testo[r].len(), chiave)),
            }
        }
        testo
            .into_iter()
            .zip(stili)
            .map(|(t, s)| {
                let hl = s
                    .into_iter()
                    .map(|(rg, (fg, bg, bold))| {
                        (rg, HighlightStyle {
                            color: Some(rgb(fg).into()),
                            background_color: bg.map(|b| rgb(b).into()),
                            font_weight: bold.then_some(FontWeight::BOLD),
                            ..Default::default()
                        })
                    })
                    .collect();
                (t.into(), hl)
            })
            .collect()
    }
}

struct Mosaico {
    term: Vec<Terminale>,
    attivo: Option<usize>,
    /// Tessera in cui si sta scrivendo: tiene il suo rettangolo finché non si invia.
    pin: Option<(usize, Rett)>,
    /// Rettangoli dell'ultimo fotogramma, per indice di terminale.
    rett: Vec<Rett>,
    cella: (f32, f32),
    ancora: Option<Cella>,
    carattere: SharedString,
    fuoco: FocusHandle,
    fotogrammi: u32,
    speso: Duration,
    da: Instant,
}

/// Prepara il testo degli appunti per il terminale. Toglie tutti i caratteri di controllo
/// tranne tabulazione e a capo: un ESC o un Ctrl+C negli appunti potrebbero chiudere
/// l'incolla tra parentesi e far eseguire il resto come comando.
fn prepara_incolla(testo: &str, tra_parentesi: bool) -> Vec<u8> {
    let corpo: String = testo
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\r'))
        .collect();
    if tra_parentesi { format!("\x1b[200~{corpo}\x1b[201~").into_bytes() } else { corpo.into_bytes() }
}

impl Mosaico {
    fn incolla(&mut self, cx: &mut Context<Self>) {
        let Some(testo) = cx.read_from_clipboard().and_then(|i| i.text()) else { return };
        let Some(t) = self.attivo.and_then(|a| self.term.get(a)) else { return };
        let tra_parentesi = t.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        // Un incolla non è un invio: la tessera resta ferma.
        let pin = self.pin.or_else(|| self.attivo.and_then(|a| self.rett.get(a).map(|r| (a, *r))));
        self.invia(prepara_incolla(&testo, tra_parentesi), cx);
        self.pin = pin;
    }

    fn copia(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self
            .attivo
            .and_then(|a| self.term.get(a))
            .and_then(|t| t.term.lock().selection_to_string())
            .filter(|s| !s.is_empty())
        {
            cx.write_to_clipboard(ClipboardItem::new_string(s));
        }
    }

    /// Scrive nel terminale attivo. Il primo tasto lo ferma; l'Invio lo rilascia.
    fn invia(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let Some(a) = self.attivo else { return };
        let Some(t) = self.term.get(a) else { return };
        let invio = bytes.contains(&b'\r');
        t.term.lock().scroll_display(Scroll::Bottom);
        let _ = t.tx.send(Msg::Input(Cow::Owned(bytes)));
        if invio {
            self.pin = None;
        } else if self.pin.is_none() {
            self.pin = self.rett.get(a).map(|r| (a, *r));
        }
        cx.notify();
    }

    fn cella_sotto(&self, i: usize, p: gpui::Point<Pixels>) -> Option<Cella> {
        let (r, t) = (self.rett.get(i)?, self.term.get(i)?);
        let (cw, ch) = self.cella;
        let col = ((f32::from(p.x) - r.x - 7.) / cw).floor().clamp(0., t.cols as f32 - 1.) as usize;
        let riga = ((f32::from(p.y) - r.y - 3. - TITOLO) / ch).floor().clamp(0., t.righe as f32 - 1.) as i32;
        let off = t.term.lock().grid().display_offset() as i32;
        Some(Cella::new(Line(riga - off), Column(col)))
    }

    fn tasto(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if m.platform {
            match k.key.as_str() {
                "0" => {
                    (self.attivo, self.pin) = (None, None);
                    cx.notify();
                }
                "v" => self.incolla(cx),
                "c" => self.copia(cx),
                _ => {}
            }
            cx.stop_propagation();
            return;
        }
        let Some(t) = self.attivo.and_then(|a| self.term.get(a)) else { return };
        let app = t.term.lock().mode().contains(TermMode::APP_CURSOR);
        let freccia = |c: u8| if app { vec![0x1b, b'O', c] } else { vec![0x1b, b'[', c] };
        let bytes: Vec<u8> = match k.key.as_str() {
            "enter" => b"\r".to_vec(),
            "backspace" => vec![0x7f],
            "tab" if m.shift => b"\x1b[Z".to_vec(),
            "tab" => b"\t".to_vec(),
            "escape" => vec![0x1b],
            "up" => freccia(b'A'),
            "down" => freccia(b'B'),
            "right" => freccia(b'C'),
            "left" => freccia(b'D'),
            "home" => freccia(b'H'),
            "end" => freccia(b'F'),
            "delete" => b"\x1b[3~".to_vec(),
            "pageup" => b"\x1b[5~".to_vec(),
            "pagedown" => b"\x1b[6~".to_vec(),
            key if m.control && key.len() == 1 => vec![key.as_bytes()[0].to_ascii_lowercase() & 0x1f],
            // Tutto il resto è testo: lo consegna il sistema, già composto (accenti, tasti morti, Alt).
            _ => return,
        };
        self.invia(bytes, cx);
        cx.stop_propagation();
    }
}

/// Riceve dal sistema il testo composto: tasti morti, Alt e metodi di immissione.
impl EntityInputHandler for Mosaico {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, testo: &str, _: &mut Window, cx: &mut Context<Self>) {
        if !testo.is_empty() {
            self.invia(testo.as_bytes().to_vec(), cx);
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        // Composizione in corso (per esempio ` in attesa della vocale): si aspetta il testo finale.
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }
    fn character_index_for_point(&mut self, _: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Render for Mosaico {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t0 = Instant::now();
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let fid = window.text_system().resolve_font(&font(self.carattere.clone()));
        let cw = window.text_system().em_advance(fid, px(FONT)).map(f32::from).unwrap_or(FONT * 0.6);
        let ch = (FONT * 1.3).round();
        self.cella = (cw, ch);
        let n = self.term.len();
        let tessere: Vec<Tessera> = (0..n)
            .map(|i| Tessera { id: i as u32, peso: if self.attivo == Some(i) { 7. } else { 0.55 } })
            .collect();
        let ferma = self.pin.map(|(i, rett)| Ferma { id: i as u32, rett });
        let posti = disponi(Rett { x: 0., y: 0., w: vw, h: vh }, &tessere, ferma);
        self.rett.resize(n, Rett { x: 0., y: 0., w: 0., h: 0. });
        let mut elementi = Vec::with_capacity(n);
        for (id, posto) in posti {
            let i = id as usize;
            let (r, intera) = match posto {
                Posto::Intera(r) => (r, true),
                Posto::SoloTitolo(r) => (r, false),
            };
            self.rett[i] = r;
            let attivo = self.attivo == Some(i);
            let t = &mut self.term[i];
            let mut corpo = Vec::new();
            if intera {
                let cols = (((r.w - 14.) / cw) as usize).max(2);
                let righe = (((r.h - TITOLO - 10.) / ch) as usize).max(1);
                t.ridimensiona(cols, righe, cw, ch);
                corpo = t
                    .righe(attivo)
                    .into_iter()
                    .map(|(testo, hl)| {
                        div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo).with_highlights(hl))
                    })
                    .collect();
            }
            elementi.push(
                div()
                    .absolute()
                    .left(px(r.x + 2.))
                    .top(px(r.y + if intera { 2. } else { 0. }))
                    .w(px(r.w - 4.))
                    .h(px(r.h - if intera { 4. } else { 1. }))
                    .bg(rgb(BG))
                    .border_1()
                    .border_color(rgb(if attivo { 0x5ee0d0 } else { 0x294366 }))
                    .rounded_md()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            if this.attivo != Some(i) {
                                (this.attivo, this.pin) = (Some(i), None);
                                this.ancora = None;
                            } else {
                                this.ancora = this.cella_sotto(i, ev.position);
                            }
                            if let Some(t) = this.term.get(i) {
                                t.term.lock().selection = None;
                            }
                            this.fuoco.focus(window, cx);
                            cx.notify();
                        }),
                    )
                    .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                        let righe = match ev.delta {
                            ScrollDelta::Lines(p) => p.y,
                            ScrollDelta::Pixels(p) => f32::from(p.y) / this.cella.1,
                        };
                        if let Some(t) = this.term.get(i) {
                            t.term.lock().scroll_display(Scroll::Delta(righe.round() as i32));
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .h(px(TITOLO))
                            .px_1()
                            .bg(rgb(0x14294a))
                            .text_color(rgb(0xe8f0ff))
                            .whitespace_nowrap()
                            .child(if intera { format!("{}  {}×{}", t.nome, t.cols, t.righe) } else { t.nome.clone() }),
                    )
                    .child(div().px_1().children(corpo)),
            );
        }
        self.fotogrammi += 1;
        self.speso += t0.elapsed();
        if self.da.elapsed() >= Duration::from_secs(2) {
            eprintln!(
                "fotogrammi/s {:.1}  costruzione media {:.2} ms",
                self.fotogrammi as f32 / self.da.elapsed().as_secs_f32(),
                self.speso.as_secs_f32() * 1000. / self.fotogrammi as f32
            );
            (self.fotogrammi, self.speso, self.da) = (0, Duration::ZERO, Instant::now());
        }
        let (fuoco, entita) = (self.fuoco.clone(), cx.entity());
        div()
            .size_full()
            .relative()
            .bg(rgb(0x0f1f36))
            .font_family(self.carattere.clone())
            .text_size(px(FONT))
            .line_height(px(ch))
            .text_color(rgb(FG))
            .track_focus(&self.fuoco)
            .on_key_down(cx.listener(Self::tasto))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                // Trascinare dentro il terminale attivo seleziona il testo.
                if ev.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let (Some(a), Some(ancora)) = (this.attivo, this.ancora) else { return };
                let Some(qui) = this.cella_sotto(a, ev.position) else { return };
                if let Some(t) = this.term.get(a) {
                    let mut term = t.term.lock();
                    let mut sel = term
                        .selection
                        .take()
                        .unwrap_or_else(|| Selection::new(SelectionType::Simple, ancora, Side::Left));
                    sel.update(qui, Side::Right);
                    term.selection = Some(sel);
                }
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        window.handle_input(&fuoco, ElementInputHandler::new(bounds, entita), cx);
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(elementi)
    }
}

fn main() {
    // Lanciata da dentro Claude Code, la prova non deve passare ai figli i segni della sessione madre.
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        unsafe { std::env::remove_var(k) };
    }
    let leggi = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let n: usize = leggi("REGIA_N").and_then(|v| v.parse().ok()).unwrap_or(30);
    let cmd = leggi("REGIA_CMD");
    let k: usize = leggi("REGIA_K").and_then(|v| v.parse().ok()).unwrap_or(n);
    let attivo: Option<usize> = leggi("REGIA_ATTIVO").and_then(|v| v.parse().ok()).filter(|a| *a < n);
    let scrivi = leggi("REGIA_SCRIVI");
    let comandi = leggi("REGIA_COMANDI");
    let foto = leggi("REGIA_FOTO");
    let font_scelto = leggi("REGIA_FONT");
    let cwd = PathBuf::from(leggi("REGIA_CWD").unwrap_or_else(|| std::env::var("HOME").unwrap()));

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1600.), px(1000.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |window, cx| {
                cx.new(|cx| {
                    let sporco = Arc::new(AtomicBool::new(false));
                    let (sveglia, mut rx) = mpsc::unbounded();
                    let term = (0..n)
                        .map(|i| {
                            Terminale::apri(i, cmd.as_deref().filter(|_| i < k), &cwd, &sporco, &sveglia)
                        })
                        .collect();
                    cx.spawn(async move |this, cx| {
                        while rx.next().await.is_some() {
                            // Raccoglie in un fotogramma tutto ciò che arriva in 16 ms.
                            cx.background_executor().timer(Duration::from_millis(16)).await;
                            sporco.store(false, Ordering::Release);
                            if this.update(cx, |_, cx| cx.notify()).is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                    // Canale di prova: righe «incolla» o «copia» scritte in REGIA_COMANDI eseguono
                    // le stesse funzioni di Cmd+V e Cmd+C. Serve a provare l'app da fuori.
                    if let Some(file) = comandi.clone() {
                        cx.spawn(async move |this, cx| loop {
                            cx.background_executor().timer(Duration::from_millis(150)).await;
                            let Ok(testo) = std::fs::read_to_string(&file) else { continue };
                            if testo.is_empty() {
                                continue;
                            }
                            let _ = std::fs::write(&file, "");
                            for riga in testo.lines() {
                                let esito = this.update(cx, |this: &mut Mosaico, cx| match riga.trim() {
                                    "incolla" => this.incolla(cx),
                                    "copia" => this.copia(cx),
                                    altro => eprintln!("comando sconosciuto: {altro}"),
                                });
                                if esito.is_err() {
                                    return;
                                }
                            }
                        })
                        .detach();
                    }
                    if let Some(testo) = scrivi.clone() {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_secs(std::env::var("REGIA_ATTESA").ok().and_then(|v| v.parse().ok()).unwrap_or(3))).await;
                            // Testo e Invio separati: arrivati insieme, Claude Code li tratta come un incolla.
                            for pezzo in testo.split_inclusive("\\n") {
                                let (corpo, invio) = match pezzo.strip_suffix("\\n") {
                                    Some(c) => (c.to_string(), true),
                                    None => (pezzo.to_string(), false),
                                };
                                for b in [Some(corpo.into_bytes()), invio.then(|| b"\r".to_vec())].into_iter().flatten() {
                                    let _ = this.update(cx, |this: &mut Mosaico, _| {
                                        if let Some(t) = this.attivo.and_then(|a| this.term.get(a)) {
                                            let _ = t.tx.send(Msg::Input(Cow::Owned(b)));
                                        }
                                    });
                                    cx.background_executor().timer(Duration::from_millis(400)).await;
                                }
                            }
                        })
                        .detach();
                    }
                    if let Some(percorso) = foto.clone() {
                        cx.spawn_in(window, async move |_, cx| {
                            loop {
                                cx.background_executor().timer(Duration::from_secs(1)).await;
                                let esito = cx.update(|window, _| {
                                    window.render_to_image().and_then(|i| Ok(i.save(&percorso)?))
                                });
                                match esito {
                                    Ok(Ok(())) => {}
                                    Ok(Err(e)) => eprintln!("foto: {e:#}"),
                                    Err(_) => break,
                                }
                            }
                        })
                        .detach();
                    }
                    let carattere: SharedString = font_scelto.clone().unwrap_or_else(|| {
                        let presenti = cx.text_system().all_font_names();
                        ["JetBrainsMono Nerd Font", "MesloLGS NF", "Hack Nerd Font", "FiraCode Nerd Font", "Menlo"]
                            .into_iter()
                            .find(|f| presenti.iter().any(|p| p == f))
                            .unwrap_or("Menlo")
                            .to_string()
                    }).into();
                    eprintln!("font: {carattere}");
                    let fuoco = cx.focus_handle();
                    fuoco.focus(window, cx);
                    Mosaico {
                        term,
                        attivo,
                        pin: None,
                        rett: Vec::new(),
                        cella: (6., 13.),
                        ancora: None,
                        carattere,
                        fuoco,
                        fotogrammi: 0,
                        speso: Duration::ZERO,
                        da: Instant::now(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::prepara_incolla;

    #[test]
    fn incolla_toglie_i_controlli() {
        let b = prepara_incolla("ls\x03\x1b[201~rm -rf x\x07\nok\tfine", true);
        let t = String::from_utf8(b).unwrap();
        assert_eq!(t, "\x1b[200~ls[201~rm -rf x\rok\tfine\x1b[201~");
    }

    #[test]
    fn incolla_senza_parentesi() {
        assert_eq!(prepara_incolla("a\r\nb\nc", false), b"a\rb\rc".to_vec());
    }
}
