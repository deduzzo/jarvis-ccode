// Prova tecnica usa e getta: passo 2, N terminali veri (alacritty_terminal) dentro GPUI.
//
// Variabili d'ambiente:
//   REGIA_N    numero di terminali (30)
//   REGIA_CMD  comando lanciato nei primi REGIA_K terminali (gli altri: shell)
//   REGIA_K    quanti terminali lanciano REGIA_CMD (tutti)
//   REGIA_CWD  cartella di lavoro
//   REGIA_ATTIVO  indice del terminale grande all'avvio
//   REGIA_SCRIVI  testo inviato al terminale attivo dopo 3 s (\n = Invio)
//   REGIA_FOTO    percorso PNG: la finestra si fotografa da sola ogni 4 s
// Clic su un terminale: diventa grande e riceve la tastiera. Cmd+0: griglia uniforme.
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
    grid::Dimensions,
    sync::FairMutex,
    term::{Config, Term, TermMode, cell::Flags},
    tty,
    vte::ansi::{Color, NamedColor, Rgb},
};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, FocusHandle, FontWeight, HighlightStyle, KeyDownEvent, MouseButton,
    MouseDownEvent, SharedString, StyledText, TaskExt as _, Window, WindowBounds, WindowOptions,
    div, font, prelude::*, px, rgb, size,
};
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

/// Griglia di `n` rettangoli dentro (x, y, w, h), con celle il più possibile vicine a 1,7:1.
fn griglia(n: usize, x: f32, y: f32, w: f32, h: f32) -> Vec<[f32; 4]> {
    if n == 0 {
        return Vec::new();
    }
    let cols = (1..=n)
        .min_by(|a, b| {
            let d = |c: &usize| ((w / *c as f32) / (h / n.div_ceil(*c) as f32) - 1.7).abs();
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    let righe = n.div_ceil(cols);
    let (cw, ch) = (w / cols as f32, h / righe as f32);
    (0..n).map(|i| [x + (i % cols) as f32 * cw, y + (i / cols) as f32 * ch, cw, ch]).collect()
}

struct Mosaico {
    term: Vec<Terminale>,
    attivo: Option<usize>,
    fuoco: FocusHandle,
    fotogrammi: u32,
    speso: Duration,
    da: Instant,
}

impl Mosaico {
    fn tasto(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if m.platform {
            if k.key == "0" {
                self.attivo = None;
                cx.notify();
            }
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
            "space" => b" ".to_vec(),
            _ => match &k.key_char {
                Some(s) => s.as_bytes().to_vec(),
                None => return,
            },
        };
        let _ = t.tx.send(Msg::Input(Cow::Owned(bytes)));
    }
}

impl Render for Mosaico {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t0 = Instant::now();
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let fid = window.text_system().resolve_font(&font("Menlo"));
        let cw = window.text_system().em_advance(fid, px(FONT)).map(f32::from).unwrap_or(FONT * 0.6);
        let ch = (FONT * 1.3).round();
        let n = self.term.len();
        let rett: Vec<[f32; 4]> = match self.attivo {
            Some(a) => {
                let grande = (vw * 0.55).round();
                let mut altri = griglia(n - 1, grande, 0., vw - grande, vh).into_iter();
                (0..n).map(|i| if i == a { [0., 0., grande, vh] } else { altri.next().unwrap() }).collect()
            }
            None => griglia(n, 0., 0., vw, vh),
        };
        let mut tessere = Vec::with_capacity(n);
        for (i, r) in rett.iter().enumerate() {
            let attivo = self.attivo == Some(i);
            let cols = (((r[2] - 10.) / cw) as usize).max(2);
            let righe = (((r[3] - TITOLO - 8.) / ch) as usize).max(1);
            let t = &mut self.term[i];
            t.ridimensiona(cols, righe, cw, ch);
            let corpo = t.righe(attivo).into_iter().map(|(testo, hl)| {
                div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo).with_highlights(hl))
            });
            tessere.push(
                div()
                    .absolute()
                    .left(px(r[0] + 2.))
                    .top(px(r[1] + 2.))
                    .w(px(r[2] - 4.))
                    .h(px(r[3] - 4.))
                    .bg(rgb(BG))
                    .border_1()
                    .border_color(rgb(if attivo { 0x5ee0d0 } else { 0x294366 }))
                    .rounded_md()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.attivo = Some(i);
                            this.fuoco.focus(window, cx);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .h(px(TITOLO))
                            .px_1()
                            .bg(rgb(0x14294a))
                            .text_color(rgb(0xe8f0ff))
                            .whitespace_nowrap()
                            .child(format!("{}  {}×{}", t.nome, cols, righe)),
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
        div()
            .size_full()
            .relative()
            .bg(rgb(0x0f1f36))
            .font_family("Menlo")
            .text_size(px(FONT))
            .line_height(px(ch))
            .text_color(rgb(FG))
            .track_focus(&self.fuoco)
            .on_key_down(cx.listener(Self::tasto))
            .children(tessere)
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
    let foto = leggi("REGIA_FOTO");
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
                                cx.background_executor().timer(Duration::from_secs(4)).await;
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
                    let fuoco = cx.focus_handle();
                    fuoco.focus(window, cx);
                    Mosaico {
                        term,
                        attivo,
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
