// Prova tecnica usa e getta: passo 2, N terminali veri (alacritty_terminal) dentro GPUI.
//
// Variabili d'ambiente:
//   REGIA_N    numero di terminali (30)
//   REGIA_CMD  comando lanciato nei primi REGIA_K terminali (gli altri: shell)
//   REGIA_K    quanti terminali lanciano REGIA_CMD (tutti)
//   REGIA_CWD  cartella di lavoro
//   REGIA_FONT    font dei terminali (altrimenti quello salvato o il primo con le icone)
//   REGIA_IMPOSTAZIONI  file delle impostazioni (altrimenti in Application Support/Regia)
//   REGIA_ATTIVO  indice del terminale grande all'avvio
//   REGIA_SCRIVI  testo inviato al terminale attivo dopo 3 s (\n = Invio)
//   REGIA_FOTO    percorso PNG: la finestra si fotografa da sola ogni secondo
// Clic su un terminale: diventa grande e riceve la tastiera. Mentre ci scrivi resta fermo;
// con Invio rientra nel mosaico. Cmd+0: nessun terminale attivo. Cmd+, impostazioni,
// Cmd+ e Cmd− dimensione dei caratteri. Cmd+V incolla, Cmd+C copia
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
use gpui::{Animation, AnimationExt as _, BoxShadow, KeyBinding, Menu, MenuItem, actions, ease_out_quint, point};
use impostazioni::{Impostazioni, dimensioni};
use mosaico::{Ferma, Posto, Rett, Tessera, disponi};
use gpui_platform::application;

mod impostazioni;
mod sovrapposto;

actions!(regia, [ApriImpostazioni, Esci, ApriWeb, ApriEditor, Chiudi]);

/// Pannello aperto sopra il mosaico.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sopra {
    Web,
    Editor,
}

/// Le voci del pannello delle impostazioni, nell'ordine in cui compaiono.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Voce {
    Automatica,
    Fattore,
    Minima,
    Fissa,
    Movimento,
    Carattere,
}

fn voci(imp: &Impostazioni) -> &'static [Voce] {
    use Voce::*;
    if imp.automatica { &[Automatica, Fattore, Minima, Movimento, Carattere] } else { &[Automatica, Fissa, Movimento, Carattere] }
}

/// Pannello delle impostazioni aperto: la voce scelta con la tastiera.
struct Pannello {
    riga: usize,
}


const FG: u32 = 0xdbe6f8;
const BG: u32 = 0x0a1526;
/// Spazio attorno al mosaico: lascia vedere il sollevamento anche sui bordi della finestra.
const MARGINE: f32 = 8.0;
/// Il «tavolo» su cui stanno le tessere, più scuro delle tessere stesse.
const TAVOLO: u32 = 0x050b16;
/// Fondo della tessera in primo piano: un filo più chiaro, come una superficie più vicina.
const BG_SOPRA: u32 = 0x13243e;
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

/// Carattere da disegnare per una cella. La tabulazione diventa uno spazio: Alacritty la tiene
/// in una cella sola e lascia vuote le successive, mentre il testo la espanderebbe di nuovo,
/// spostando tutto il resto della riga rispetto alla griglia.
fn glifo(c: char, nascosto: bool) -> char {
    if nascosto || c == '\0' || c == '\t' { ' ' } else { c }
}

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

    /// Restituisce `true` se la griglia o la cella sono cambiate.
    fn ridimensiona(&mut self, cols: usize, righe: usize, cw: f32, ch: f32) -> bool {
        let ws = WindowSize {
            num_lines: righe as u16,
            num_cols: cols as u16,
            cell_width: cw as u16,
            cell_height: ch as u16,
        };
        let prima = *self.dim.lock().unwrap();
        // Anche la sola cella conta: cambiando i caratteri il PTY deve saperlo.
        if cols == self.cols && righe == self.righe && (prima.cell_width, prima.cell_height) == (ws.cell_width, ws.cell_height) {
            return false;
        }
        self.cols = cols;
        self.righe = righe;
        *self.dim.lock().unwrap() = ws;
        self.term.lock().resize(Dim { cols, righe });
        let _ = self.tx.send(Msg::Resize(ws));
        true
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
            let ch = glifo(cell.c, cell.flags.contains(Flags::HIDDEN));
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
    /// Cresce a ogni cambio di tessera attiva: fa ripartire l'animazione del sollevamento.
    generazione: usize,
    /// Rettangoli dell'ultimo fotogramma, per indice di terminale.
    rett: Vec<Rett>,
    /// Larghezza e altezza di una cella, per tessera: ognuna può avere caratteri diversi.
    celle: Vec<(f32, f32)>,
    titolo_h: f32,
    /// La tessera attiva ha una griglia visibile (non è ridotta alla sola barra del titolo).
    attivo_visibile: bool,
    /// Generazione a cui si riferiscono i rettangoli in `rett`.
    rett_generazione: usize,
    /// Il primo tasto è arrivato prima che la nuova tessera attiva fosse disposta:
    /// la ferma si prende appena il mosaico è pronto.
    ferma_in_attesa: bool,
    /// Scorrimento del trackpad non ancora arrivato a una riga intera, per tessera.
    resto_scorrimento: Vec<f32>,
    ancora: Option<Cella>,
    carattere: SharedString,
    /// Font monospaziati presenti sul Mac, tra cui scegliere nelle impostazioni.
    caratteri: Vec<SharedString>,
    imp: Impostazioni,
    pannello: Option<Pannello>,
    /// Cresce a ogni apertura del pannello: fa ripartire la sua animazione d'ingresso.
    aperture: usize,
    sopra: Option<Sopra>,
    /// Creati alla prima apertura, poi tenuti: riaprirli è immediato.
    web: Option<sovrapposto::VistaWeb>,
    editor: Option<(String, gpui::Entity<gpui_component::input::EditorState>)>,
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

/// Quanto la tessera in primo piano sborda oltre il suo spazio, a sollevamento completo.
const SOLLEVO: f32 = 6.0;

/// Stato «sollevato» della tessera attiva, con `e` da 0 a 1.
fn solleva(el: gpui::Div, r: Rett, e: f32) -> gpui::Div {
    let d = SOLLEVO * e;
    let nero = |a: f32| gpui::hsla(0., 0., 0., a * e);
    el.left(px(r.x + 2. - d))
        .top(px(r.y + 2. - d))
        .w(px(r.w - 4. + 2. * d))
        .h(px(r.h - 4. + 2. * d))
        .p(px(d))
        .shadow(vec![
            // Luce dall'alto a sinistra. Ombra di contatto, vicina e netta.
            BoxShadow { color: nero(0.55), offset: point(px(3. * e), px(4. * e)), blur_radius: px(8.), spread_radius: px(0.), inset: false },
            // Ombra lontana, ampia e morbida: dà l'altezza.
            BoxShadow { color: nero(0.48), offset: point(px(10. * e), px(14. * e)), blur_radius: px(28.), spread_radius: px(0.), inset: false },
            // Appena un alone del colore del bordo.
            BoxShadow { color: gpui::hsla(0.47, 0.7, 0.6, 0.06 * e), offset: point(px(0.), px(0.)), blur_radius: px(16.), spread_radius: px(1.), inset: false },
            // Filo di luce sul bordo alto, come se la luce venisse dall'alto.
            BoxShadow { color: gpui::hsla(0., 0., 1., 0.10 * e), offset: point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true },
        ])
}

impl Mosaico {
    fn apri_sopra(&mut self, quale: Sopra, window: &mut Window, cx: &mut Context<Self>) {
        self.pannello = None;
        self.sopra = Some(quale);
        self.aperture += 1;
        match quale {
            Sopra::Web => {
                let web = self.web.get_or_insert_with(|| sovrapposto::VistaWeb::nuova(window, cx));
                // La pagina vede i tasti prima di GPUI: Esc e Cmd+1/2 restano nostri lo stesso.
                web.vista.reserve_action::<Chiudi>();
                web.vista.reserve_action::<ApriEditor>();
                window.focus(&gpui::Focusable::focus_handle(&web.vista, cx), cx);
            }
            Sopra::Editor => {
                let (_, stato) = self.editor.get_or_insert_with(|| {
                    let (percorso, testo) = sovrapposto::file_editor();
                    let stato = cx.new(|cx| {
                        gpui_component::input::EditorState::new(window, cx).language("rust").default_value(testo)
                    });
                    (percorso, stato)
                });
                window.focus(&gpui::Focusable::focus_handle(stato.read(cx), cx), cx);
            }
        }
        cx.notify();
    }

    fn chiudi_sopra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sopra = None;
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    fn vista_sopra(&self, quale: Sopra, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (titolo, corpo): (String, gpui::AnyElement) = match quale {
            Sopra::Web => (
                "Anteprima (solo indirizzi locali)".into(),
                self.web.as_ref().map(|w| w.vista.clone().into_any_element()).unwrap_or_else(|| div().into_any_element()),
            ),
            Sopra::Editor => match &self.editor {
                Some((percorso, stato)) => (
                    percorso.clone(),
                    gpui_component::input::Editor::new(stato).h(gpui::relative(1.)).into_any_element(),
                ),
                None => (String::new(), div().into_any_element()),
            },
        };
        let finestra = div()
            .id("sopra")
            .role(gpui::Role::Dialog)
            .aria_label(titolo.clone())
            .w(gpui::relative(0.84))
            .h(gpui::relative(0.84))
            .flex()
            .flex_col()
            .rounded_xl()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(P_BORDO))
            .bg(rgb(P_FONDO))
            .shadow(vec![BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.6),
                offset: point(px(0.), px(24.)),
                blur_radius: px(60.),
                spread_radius: px(0.),
                inset: false,
            }])
            .font_family(".SystemUIFont")
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(px(34.))
                    .px_4()
                    .text_size(px(12.))
                    .border_b_1()
                    .border_color(rgb(0x1d3354))
                    .child(div().text_color(rgb(P_TESTO)).child(titolo))
                    .child(div().text_color(rgb(P_SPIEGA)).child("Esc o clic fuori per chiudere · Cmd+1 anteprima · Cmd+2 editor")),
            )
            .child(div().flex_1().min_h_0().child(corpo));
        let finestra = if self.movimento_ridotto(cx) {
            finestra.into_any_element()
        } else {
            finestra
                .with_animation(
                    ("sopra-entra", self.aperture),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    |el, e| el.opacity(e).mt(px((1. - e) * 16.)),
                )
                .into_any_element()
        };
        div()
            .id("velo-sopra")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::hsla(0.6, 0.5, 0.02, 0.5))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.chiudi_sopra(window, cx)))
            .child(finestra)
            .into_any_element()
    }

    /// Animazioni spente se lo chiede l'utente qui o nelle impostazioni di accessibilità del Mac.
    fn movimento_ridotto(&self, cx: &App) -> bool {
        self.imp.riduci_movimento || cx.reduce_motion()
    }

    fn apri_impostazioni(&mut self, cx: &mut Context<Self>) {
        if self.pannello.is_none() {
            self.pannello = Some(Pannello { riga: 0 });
            self.ancora = None;
            self.aperture += 1;
            cx.notify();
        }
    }

    fn chiudi_impostazioni(&mut self, cx: &mut Context<Self>) {
        self.pannello = None;
        cx.notify();
    }

    fn tasto_pannello(&mut self, tasto: &str, cx: &mut Context<Self>) {
        let n = voci(&self.imp).len();
        let Some(p) = self.pannello.as_mut() else { return };
        let voce = voci(&self.imp)[p.riga.min(n - 1)];
        match tasto {
            "escape" => return self.chiudi_impostazioni(cx),
            "up" => p.riga = (p.riga + n - 1) % n,
            "down" | "tab" => p.riga = (p.riga + 1) % n,
            "left" | "-" => return self.cambia(voce, -1, cx),
            "right" | "+" | "=" | "space" | "enter" => return self.cambia(voce, 1, cx),
            _ => return,
        }
        cx.notify();
    }

    /// Cambia una voce di un passo (`verso` ±1), salva e ridisegna.
    fn cambia(&mut self, voce: Voce, verso: i32, cx: &mut Context<Self>) {
        let v = verso as f32;
        let (prima, carattere_prima) = (self.imp.clone(), self.carattere.clone());
        match voce {
            Voce::Automatica => self.imp.automatica = !self.imp.automatica,
            Voce::Fattore => self.imp.fattore += 0.1 * v,
            Voce::Minima => self.imp.minima += v,
            Voce::Fissa => self.imp.fissa += v,
            Voce::Movimento => self.imp.riduci_movimento = !self.imp.riduci_movimento,
            Voce::Carattere => {
                if !self.caratteri.is_empty() {
                    let ora = self.caratteri.iter().position(|c| *c == self.carattere).unwrap_or(0) as i32;
                    let n = self.caratteri.len() as i32;
                    self.carattere = self.caratteri[(ora + verso).rem_euclid(n) as usize].clone();
                    self.imp.carattere = Some(self.carattere.to_string());
                }
            }
        }
        self.imp = std::mem::take(&mut self.imp).sistemata();
        if self.imp == prima && self.carattere == carattere_prima {
            return;
        }
        if let Some(p) = self.pannello.as_mut() {
            p.riga = voci(&self.imp).iter().position(|x| *x == voce).unwrap_or(p.riga.min(voci(&self.imp).len() - 1));
        }
        if let Err(e) = self.imp.salva(&impostazioni::percorso()) {
            eprintln!("impostazioni non salvate: {e}");
        }
        cx.notify();
    }

    /// Porta in primo piano la tessera `i`: libera la ferma e fa ripartire il sollevamento.
    fn attiva(&mut self, i: usize) {
        if i < self.term.len() && self.attivo != Some(i) {
            (self.attivo, self.pin, self.ferma_in_attesa) = (Some(i), None, false);
            self.generazione += 1;
            self.ancora = None;
        }
    }

    fn incolla(&mut self, cx: &mut Context<Self>) {
        let Some(testo) = cx.read_from_clipboard().and_then(|i| i.text()) else { return };
        let Some(t) = self.attivo.and_then(|a| self.term.get(a)) else { return };
        let tra_parentesi = t.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        // Un incolla non è un invio: la tessera resta ferma.
        let (pin, attesa) = (self.pin, self.ferma_in_attesa);
        self.invia(prepara_incolla(&testo, tra_parentesi), cx);
        (self.pin, self.ferma_in_attesa) = (pin, attesa);
        if self.pin.is_none() {
            if let Some(a) = self.attivo {
                self.ferma(a);
            }
        }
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
        // Con la finestra troppo piccola la tessera attiva è solo un titolo: chi scrive non
        // vedrebbe cosa manda. Meglio non mandare nulla.
        if !self.attivo_visibile && self.rett_generazione == self.generazione {
            eprintln!("tasti ignorati: il terminale attivo non è visibile");
            return;
        }
        let invio = bytes.contains(&b'\r');
        t.term.lock().scroll_display(Scroll::Bottom);
        let _ = t.tx.send(Msg::Input(Cow::Owned(bytes)));
        if invio {
            (self.pin, self.ferma_in_attesa) = (None, false);
        } else if self.pin.is_none() {
            self.ferma(a);
        }
        cx.notify();
    }

    /// Ferma la tessera `a` dove sta ora, oppure appena il mosaico l'ha disposta.
    fn ferma(&mut self, a: usize) {
        match self.rett.get(a) {
            Some(r) if self.rett_generazione == self.generazione => self.pin = Some((a, *r)),
            _ => self.ferma_in_attesa = true,
        }
    }

    fn cella_sotto(&self, i: usize, p: gpui::Point<Pixels>) -> Option<Cella> {
        let (r, t) = (self.rett.get(i)?, self.term.get(i)?);
        let (cw, ch) = *self.celle.get(i)?;
        let col = ((f32::from(p.x) - r.x - 7.) / cw).floor().clamp(0., t.cols as f32 - 1.) as usize;
        let riga = ((f32::from(p.y) - r.y - 3. - self.titolo_h) / ch).floor().clamp(0., t.righe as f32 - 1.) as i32;
        let off = t.term.lock().grid().display_offset() as i32;
        Some(Cella::new(Line(riga - off), Column(col)))
    }

    fn tasto(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if self.sopra.is_some() {
            // I tasti sono della pagina o dell'editor, mai del terminale sotto.
            return;
        }
        let grandezza = if self.imp.automatica { Voce::Fattore } else { Voce::Fissa };
        if m.platform && matches!(k.key.as_str(), "+" | "=" | "-") {
            self.cambia(grandezza, if k.key == "-" { -1 } else { 1 }, cx);
            cx.stop_propagation();
            return;
        }
        if self.pannello.is_some() {
            let tasto = if k.key == "tab" && m.shift { "up" } else { k.key.as_str() };
            if !m.platform {
                self.tasto_pannello(tasto, cx);
            }
            cx.stop_propagation();
            return;
        }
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
        if !testo.is_empty() && self.pannello.is_none() && self.sopra.is_none() {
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
        // Larghezza di un carattere per punto di dimensione: dipende dal font scelto.
        let rapporto = window
            .text_system()
            .em_advance(fid, px(100.))
            .map(|a| f32::from(a) / 100.)
            .ok()
            .filter(|r| r.is_finite() && (0.3..=1.2).contains(r))
            .unwrap_or(0.6);
        let n = self.term.len();
        let tessere: Vec<Tessera> = (0..n)
            .map(|i| Tessera {
                id: i as u32,
                peso: if self.attivo == Some(i) { impostazioni::PESO_ATTIVO } else { impostazioni::PESO_RIPOSO },
            })
            .collect();
        let ferma = self.pin.map(|(i, rett)| Ferma { id: i as u32, rett });
        let area = Rett { x: MARGINE, y: MARGINE, w: (vw - 2. * MARGINE).max(0.), h: (vh - 2. * MARGINE).max(0.) };
        let posti = disponi(area, &tessere, ferma);
        let largo_primo = self.attivo.and_then(|a| {
            posti.iter().find_map(|(id, p)| match p {
                Posto::Intera(r) if *id as usize == a => Some(r.w),
                _ => None,
            })
        });
        let dim = dimensioni(&self.imp, (area.w, area.h), n, largo_primo, rapporto);
        self.attivo_visibile = largo_primo.is_some();
        self.rett_generazione = self.generazione;
        if self.ferma_in_attesa {
            self.ferma_in_attesa = false;
            if let (Some(a), true) = (self.attivo, self.attivo_visibile) {
                let r = posti.iter().find_map(|(id, p)| match p {
                    Posto::Intera(r) if *id as usize == a => Some(*r),
                    _ => None,
                });
                self.pin = r.map(|r| (a, r));
            }
        }
        let movimento_ridotto = self.movimento_ridotto(cx);
        self.resto_scorrimento.resize(n, 0.);
        let titolo_font = dim.mosaico.clamp(9., 16.);
        let titolo_h = (titolo_font * 1.6).round();
        self.titolo_h = titolo_h;
        self.celle.resize(n, (6., 13.));
        self.rett.resize(n, Rett { x: 0., y: 0., w: 0., h: 0. });
        let mut elementi: Vec<gpui::AnyElement> = Vec::with_capacity(n);
        let mut sopra = None;
        for (id, posto) in posti {
            let i = id as usize;
            let (r, intera) = match posto {
                Posto::Intera(r) => (r, true),
                Posto::SoloTitolo(r) => (r, false),
            };
            self.rett[i] = r;
            let attivo = self.attivo == Some(i);
            let f = if attivo { dim.primo } else { dim.mosaico };
            let (cw, ch) = (rapporto * f, (f * 1.3).round());
            self.celle[i] = (cw, ch);
            let t = &mut self.term[i];
            let mut corpo = Vec::new();
            if intera {
                let cols = (((r.w - 14.) / cw) as usize).max(2);
                let righe = (((r.h - titolo_h - 10.) / ch) as usize).max(1);
                if t.ridimensiona(cols, righe, cw, ch) && attivo {
                    // La selezione in corso puntava a celle che non sono più lì.
                    self.ancora = None;
                }
                corpo = t
                    .righe(attivo)
                    .into_iter()
                    .map(|(testo, hl)| {
                        div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo).with_highlights(hl))
                    })
                    .collect();
            }
            let tessera = div()
                    .absolute()
                    .left(px(r.x + 2.))
                    .top(px(r.y + if intera { 2. } else { 0. }))
                    .w(px(r.w - 4.))
                    .h(px(r.h - if intera { 4. } else { 1. }))
                    .bg(rgb(if attivo { BG_SOPRA } else { BG }))
                    .text_size(px(f))
                    .line_height(px(ch))
                    .border_1()
                    .border_color(rgb(if attivo { 0x5ee0d0 } else { 0x294366 }))
                    .rounded_md()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            if this.attivo != Some(i) {
                                this.attiva(i);
                            } else {
                                let nel_corpo = this.rett.get(i).is_some_and(|r| f32::from(ev.position.y) > r.y + 3. + this.titolo_h);
                                this.ancora = if nel_corpo { this.cella_sotto(i, ev.position) } else { None };
                            }
                            if let Some(t) = this.term.get(i) {
                                t.term.lock().selection = None;
                            }
                            this.fuoco.focus(window, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                        let righe = match ev.delta {
                            ScrollDelta::Lines(p) => p.y,
                            ScrollDelta::Pixels(p) => f32::from(p.y) / this.celle.get(i).map_or(13., |c| c.1),
                        };
                        cx.stop_propagation();
                        // Il trackpad manda pochi punti alla volta: con caratteri grandi nessun
                        // evento arriva da solo a una riga. Si accumula il resto.
                        let Some(resto) = this.resto_scorrimento.get_mut(i) else { return };
                        *resto += righe;
                        let intere = resto.trunc();
                        if intere != 0. {
                            *resto -= intere;
                            if let Some(t) = this.term.get(i) {
                                t.term.lock().scroll_display(Scroll::Delta(intere as i32));
                            }
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .h(px(titolo_h))
                            .text_size(px(titolo_font))
                            .line_height(px(titolo_h))
                            .px_1()
                            .bg(rgb(0x14294a))
                            .text_color(rgb(0xe8f0ff))
                            .whitespace_nowrap()
                            .child(if intera { format!("{}  {}×{}", t.nome, t.cols, t.righe) } else { t.nome.clone() }),
                    )
                    .child(div().px_1().children(corpo));
            if attivo {
                // In primo piano: la tessera si solleva sopra le vicine. Il contenuto resta
                // fermo (il margine interno cresce quanto il bordo esterno), quindi il
                // terminale non cambia dimensione durante l'animazione.
                sopra = Some(if movimento_ridotto {
                    solleva(tessera, r, 1.).into_any_element()
                } else {
                    tessera
                        .with_animation(
                            ("sopra", self.generazione),
                            Animation::new(Duration::from_millis(220)).with_easing(|t: f32| t * t * (3. - 2. * t)),
                            move |el, e| solleva(el, r, e),
                        )
                        .into_any_element()
                });
            } else {
                // Le altre arretrano: più scure, con un'ombra appena accennata.
                elementi.push(tessera.opacity(if self.attivo.is_some() { 0.8 } else { 1. }).into_any_element());
            }
        }
        elementi.extend(sopra);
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
        let pannello_aperto = self.pannello.is_some() || self.sopra.is_some();
        div()
            .size_full()
            .relative()
            .bg(rgb(TAVOLO))
            .font_family(self.carattere.clone())
            .text_color(rgb(FG))
            .on_action(cx.listener(|this, _: &ApriImpostazioni, _, cx| this.apri_impostazioni(cx)))
            .on_action(cx.listener(|this, _: &ApriWeb, window, cx| this.apri_sopra(Sopra::Web, window, cx)))
            .on_action(cx.listener(|this, _: &ApriEditor, window, cx| this.apri_sopra(Sopra::Editor, window, cx)))
            .on_action(cx.listener(|this, _: &Chiudi, window, cx| {
                if this.pannello.is_some() {
                    this.chiudi_impostazioni(cx);
                } else if this.sopra.is_some() {
                    this.chiudi_sopra(window, cx);
                } else {
                    // Esc senza nulla da chiudere è del terminale (vim, Claude Code…).
                    cx.propagate();
                }
            }))
            .track_focus(&self.fuoco)
            .on_key_down(cx.listener(Self::tasto))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.ancora = None))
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
                        if !pannello_aperto {
                            window.handle_input(&fuoco, ElementInputHandler::new(bounds, entita), cx);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(elementi)
            .children(self.sopra.map(|s| self.vista_sopra(s, cx)))
            .children(self.pannello.as_ref().map(|p| self.vista_pannello(p.riga, dim, vp.height, cx)))
    }
}

/// Nome della voce, per lo schermo e per VoiceOver.
fn etichetta(voce: Voce) -> &'static str {
    match voce {
        Voce::Automatica => "Dimensione automatica dei caratteri",
        Voce::Fattore => "Fattore di ingrandimento",
        Voce::Minima => "Dimensione minima",
        Voce::Fissa => "Dimensione dei caratteri",
        Voce::Movimento => "Riduci il movimento",
        Voce::Carattere => "Carattere dei terminali",
    }
}

/// Valore, minimo, massimo e passo delle voci numeriche, per VoiceOver.
fn limiti(imp: &Impostazioni, voce: Voce) -> Option<(f64, f64, f64, f64)> {
    let (v, (min, max), passo) = match voce {
        Voce::Fattore => (imp.fattore * 100., impostazioni::FATTORE, 10.),
        Voce::Minima => (imp.minima, impostazioni::MINIMA, 1.),
        Voce::Fissa => (imp.fissa, impostazioni::FISSA, 1.),
        _ => return None,
    };
    let scala = if voce == Voce::Fattore { 100. } else { 1. };
    Some((v as f64, (min * scala) as f64, (max * scala) as f64, passo))
}

// Colori del pannello delle impostazioni.
const P_FONDO: u32 = 0x0e1a2c;
const P_BORDO: u32 = 0x58769c;
const P_SCELTA: u32 = 0x15294a;
const P_ACCENTO: u32 = 0x5ee0d0;
const P_TESTO: u32 = 0xe8f0ff;
const P_SPIEGA: u32 = 0x9fb3d1;

impl Mosaico {
    /// Interruttore acceso/spento: il pallino scorre da una parte all'altra.
    fn interruttore(&self, voce: Voce, acceso: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let pallino = div().absolute().top(px(2.)).size(px(14.)).rounded_full().bg(rgb(P_TESTO));
        let (da, a) = if acceso { (2., 18.) } else { (18., 2.) };
        let pallino = if self.movimento_ridotto(cx) {
            pallino.left(px(a)).into_any_element()
        } else {
            pallino
                .with_animation(
                    ("pallino", voce as usize * 2 + acceso as usize),
                    Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                    move |el, e| el.left(px(da + (a - da) * e)),
                )
                .into_any_element()
        };
        let entita = cx.entity().downgrade();
        div()
            .id(("interruttore", voce as usize))
            .role(gpui::Role::Switch)
            .aria_label(etichetta(voce))
            .aria_toggled(if acceso { gpui::Toggled::True } else { gpui::Toggled::False })
            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                entita.update(cx, |this, cx| this.cambia(voce, 1, cx)).ok();
            })
            .relative()
            .w(px(36.))
            .h(px(20.))
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(rgb(if acceso { P_ACCENTO } else { P_BORDO }))
            .bg(rgb(if acceso { 0x1f7f76 } else { 0x1a2b45 }))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.cambia(voce, 1, cx)))
            .child(pallino)
            .into_any_element()
    }

    /// Valore con i due pulsanti per diminuirlo e aumentarlo.
    fn passi(&self, voce: Voce, valore: String, meno: &'static str, piu: &'static str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let bottone = |id: &'static str, segno: &'static str, verso: i32, cx: &mut Context<Self>| {
            div()
                .id((id, voce as usize))
                .role(gpui::Role::Button)
                .aria_label(format!("{} {}", if verso < 0 { "Diminuisci" } else { "Aumenta" }, etichetta(voce).to_lowercase()))
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .border_1()
                .border_color(rgb(P_BORDO))
                .bg(rgb(0x13223a))
                .text_color(rgb(P_TESTO))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x1d3354)).border_color(rgb(P_ACCENTO)))
                .on_click(cx.listener(move |this, _, _, cx| this.cambia(voce, verso, cx)))
                .child(segno)
        };
        let (su, giu) = (cx.entity().downgrade(), cx.entity().downgrade());
        let mut valore_el = div()
            .id(("valore", voce as usize))
            .role(if voce == Voce::Carattere { gpui::Role::ComboBox } else { gpui::Role::SpinButton })
            .aria_label(etichetta(voce))
            .aria_value(valore.clone())
            .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| {
                su.update(cx, |this, cx| this.cambia(voce, 1, cx)).ok();
            })
            .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| {
                giu.update(cx, |this, cx| this.cambia(voce, -1, cx)).ok();
            });
        if let Some((v, min, max, passo)) = limiti(&self.imp, voce) {
            valore_el = valore_el
                .aria_numeric_value(v)
                .aria_min_numeric_value(min)
                .aria_max_numeric_value(max)
                .aria_numeric_value_step(passo);
        }
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(bottone("meno", meno, -1, cx))
            .child(valore_el.min_w(px(64.)).flex().justify_center().text_color(rgb(P_TESTO)).child(valore))
            .child(bottone("piu", piu, 1, cx))
            .into_any_element()
    }

    fn vista_pannello(&self, scelta: usize, dim: impostazioni::Dimensioni, window_h: Pixels, cx: &mut Context<Self>) -> gpui::AnyElement {
        let imp = &self.imp;
        let punti = |v: f32| if v.fract() == 0. { format!("{v:.0} pt") } else { format!("{v:.1} pt") };
        let mut righe: Vec<gpui::AnyElement> = Vec::new();
        let sezione = |nome: &'static str| {
            div().pt_3().pb_1().px_4().text_size(px(11.)).text_color(rgb(P_ACCENTO)).child(nome).into_any_element()
        };
        righe.push(sezione("Accessibilità"));
        for (i, &voce) in voci(imp).iter().enumerate() {
            if voce == Voce::Carattere {
                righe.push(sezione("Generali"));
            }
            let (titolo, spiega, controllo): (&str, String, gpui::AnyElement) = match voce {
                Voce::Automatica => (
                    etichetta(voce),
                    "Si adatta al numero di terminali e alla grandezza della finestra".into(),
                    self.interruttore(voce, imp.automatica, cx),
                ),
                Voce::Fattore => (
                    etichetta(voce),
                    format!("Ora {} in primo piano e {} nel mosaico", punti(dim.primo), punti(dim.mosaico)),
                    self.passi(voce, format!("{:.0}%", imp.fattore * 100.), "−", "+", cx),
                ),
                Voce::Minima => (
                    etichetta(voce),
                    "I caratteri non scendono mai sotto questa misura".into(),
                    self.passi(voce, punti(imp.minima), "−", "+", cx),
                ),
                Voce::Fissa => (
                    etichetta(voce),
                    "Uguale per tutti i terminali".into(),
                    self.passi(voce, punti(imp.fissa), "−", "+", cx),
                ),
                Voce::Movimento => (
                    etichetta(voce),
                    "Il primo piano e il pannello compaiono senza animazione".into(),
                    self.interruttore(voce, imp.riduci_movimento, cx),
                ),
                Voce::Carattere => (
                    etichetta(voce),
                    "Meglio uno con le icone (Nerd Font)".into(),
                    self.passi(voce, self.carattere.to_string(), "‹", "›", cx),
                ),
            };
            let scelto = i == scelta;
            righe.push(
                div()
                    .id(("voce", i))
                    .role(gpui::Role::Group)
                    .aria_label(titolo)
                    .aria_description(spiega.clone())
                    .aria_selected(scelto)
                    .when(scelto, |d| d.aria_active_descendant())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .mx_2()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(if scelto { gpui::hsla(0.47, 0.67, 0.62, 0.55) } else { gpui::hsla(0., 0., 0., 0.) })
                    .when(scelto, |d| d.bg(rgb(P_SCELTA)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(p) = this.pannello.as_mut() {
                            p.riga = i;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().text_size(px(13.)).text_color(rgb(P_TESTO)).child(titolo))
                            .child(div().text_size(px(12.)).text_color(rgb(P_SPIEGA)).child(spiega)),
                    )
                    .child(controllo)
                    .into_any_element(),
            );
        }
        let pannello = div()
            .id("pannello")
            .role(gpui::Role::Dialog)
            .aria_label("Impostazioni")
            .aria_description("Frecce su e giù per scegliere, destra e sinistra per cambiare, Esc per chiudere")
            .w(px(560.))
            .max_h(px((f32::from(window_h) - 40.).max(200.)))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pb_3()
            .rounded_xl()
            .border_1()
            .border_color(rgb(P_BORDO))
            .bg(rgb(P_FONDO))
            .shadow(vec![
                BoxShadow { color: gpui::hsla(0., 0., 0., 0.6), offset: point(px(0.), px(24.)), blur_radius: px(60.), spread_radius: px(0.), inset: false },
                BoxShadow { color: gpui::hsla(0., 0., 1., 0.06), offset: point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true },
            ])
            .font_family(".SystemUIFont")
            .line_height(px(17.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .pt_4()
                    .pb_1()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(P_TESTO)).child("Impostazioni"))
                    .child(div().text_size(px(11.)).text_color(rgb(P_SPIEGA)).child("Esc per chiudere")),
            )
            .children(righe)
            .child(
                div()
                    .px_5()
                    .pt_3()
                    .text_size(px(11.))
                    .text_color(rgb(P_SPIEGA))
                    .child("Frecce su e giù per scegliere, destra e sinistra per cambiare. Cmd + e Cmd − regolano la dimensione anche a pannello chiuso."),
            );
        let pannello = if self.movimento_ridotto(cx) {
            pannello.into_any_element()
        } else {
            pannello
                .with_animation(
                    ("entra", self.aperture),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    |el, e| el.opacity(e).mt(px((1. - e) * 16.)),
                )
                .into_any_element()
        };
        div()
            .id("velo")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::hsla(0.6, 0.5, 0.02, 0.55))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.chiudi_impostazioni(cx)))
            .child(pannello)
            .into_any_element()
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
        cx.on_action(|_: &Esci, cx| cx.quit());
        gpui_component::init(cx);
        gpui_component::Theme::change(gpui_component::ThemeMode::Dark, None, cx);
        cx.bind_keys([
            KeyBinding::new("cmd-,", ApriImpostazioni, None),
            KeyBinding::new("cmd-q", Esci, None),
            KeyBinding::new("cmd-1", ApriWeb, None),
            KeyBinding::new("cmd-2", ApriEditor, None),
            KeyBinding::new("escape", Chiudi, None),
        ]);
        cx.set_menus([Menu::new("Regia").items([
            MenuItem::action("Impostazioni…", ApriImpostazioni),
            MenuItem::separator(),
            MenuItem::action("Anteprima web", ApriWeb),
            MenuItem::action("Editor", ApriEditor),
            MenuItem::separator(),
            MenuItem::action("Esci da Regia", Esci),
        ])]);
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
                    // Canale di prova: righe «incolla», «copia» o «attiva N» scritte in REGIA_COMANDI eseguono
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
                                    // «naviga URL» prova il filtro della vista web senza cliccare.
                                    c if c.starts_with("naviga ") => match &this.web {
                                        Some(w) => w.naviga(c["naviga ".len()..].trim()),
                                        None => eprintln!("vista web non ancora aperta"),
                                    },
                                    // «attiva 3» porta in primo piano istanza-03.
                                    c if c.starts_with("attiva ") => {
                                        match c["attiva ".len()..].trim().parse::<usize>() {
                                            Ok(n) if n >= 1 => {
                                                this.attiva(n - 1);
                                                cx.notify();
                                            }
                                            _ => eprintln!("numero non valido: {c}"),
                                        }
                                    }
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
                    let imp = Impostazioni::carica(&impostazioni::percorso());
                    let presenti = cx.text_system().all_font_names();
                    let caratteri: Vec<SharedString> = [
                        "JetBrainsMono Nerd Font", "MesloLGS NF", "Hack Nerd Font", "FiraCode Nerd Font",
                        "SF Mono", "Menlo", "Monaco", "Courier New",
                    ]
                    .into_iter()
                    .filter(|f| presenti.iter().any(|p| p == f))
                    .map(SharedString::from)
                    .collect();
                    // Ordine: REGIA_FONT, poi quello salvato se c'è ancora, poi il primo con le icone.
                    let carattere: SharedString = font_scelto
                        .clone()
                        .or_else(|| imp.carattere.clone().filter(|c| caratteri.iter().any(|x| x == c)))
                        .map(SharedString::from)
                        .or_else(|| caratteri.first().cloned())
                        .unwrap_or_else(|| "Menlo".into());
                    eprintln!("font: {carattere}");
                    let fuoco = cx.focus_handle();
                    fuoco.focus(window, cx);
                    Mosaico {
                        term,
                        attivo,
                        pin: None,
                        generazione: 0,
                        rett: Vec::new(),
                        celle: Vec::new(),
                        titolo_h: 16.,
                        attivo_visibile: false,
                        rett_generazione: usize::MAX,
                        ferma_in_attesa: false,
                        resto_scorrimento: Vec::new(),
                        ancora: None,
                        carattere,
                        caratteri,
                        imp,
                        pannello: None,
                        aperture: 0,
                        sopra: None,
                        web: None,
                        editor: None,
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
    use super::{glifo, prepara_incolla};

    #[test]
    fn incolla_toglie_i_controlli() {
        let b = prepara_incolla("ls\x03\x1b[201~rm -rf x\x07\nok\tfine", true);
        let t = String::from_utf8(b).unwrap();
        assert_eq!(t, "\x1b[200~ls[201~rm -rf x\rok\tfine\x1b[201~");
    }

    #[test]
    fn tabulazione_e_celle_vuote_sono_spazi() {
        assert_eq!(glifo('\t', false), ' ');
        assert_eq!(glifo('\0', false), ' ');
        assert_eq!(glifo('x', true), ' ');
        assert_eq!(glifo('é', false), 'é');
    }

    #[test]
    fn incolla_senza_parentesi() {
        assert_eq!(prepara_incolla("a\r\nb\nc", false), b"a\rb\rc".to_vec());
    }
}
