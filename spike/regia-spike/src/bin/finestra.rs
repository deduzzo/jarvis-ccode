// Prova tecnica usa e getta, passo 5: la finestra agganciata al custode.
//
// Non possiede terminali: li chiede al custode (spike/custode) sul socket e disegna lo
// schermo che riceve. Si può uccidere e riavviare: le sessioni restano nel custode.
//
// Variabili d'ambiente:
//   REGIA_CUSTODE  socket del custode (altrimenti quello predefinito)
//   REGIA_N        se il custode non ha sessioni, quante shell aprire
//   REGIA_CWD      cartella delle shell aperte
//   REGIA_LATENZA  id di una sessione con `cat`: dopo 3 s manda 100 «x» e misura tasto → schermo
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Write},
    ops::Range,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::Engine as _;
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, FontWeight, HighlightStyle,
    KeyDownEvent, MouseButton, Pixels, SharedString, StyledText, UTF16Selection, Window, WindowBounds,
    WindowOptions, canvas, div, font, prelude::*, px, rgb, size,
};
use gpui_platform::application;
use mosaico::{Posto, Rett, Tessera as Peso, disponi};
use serde_json::{Value, json};

const FONT: f32 = 11.0;
const FG: u32 = 0xdbe6f8;
const BG: u32 = 0x0a1526;
const TITOLO: f32 = 17.0;

type Riga = (SharedString, Vec<(Range<usize>, HighlightStyle)>);

struct Schermo {
    righe: Vec<Riga>,
    /// Quante «x» ci sono: serve alla misura della latenza.
    x: usize,
}

struct Tessera {
    id: u32,
    cwd: String,
    cols: usize,
    righe: usize,
    schermo: Option<Schermo>,
    uscito: bool,
}

struct Finestra {
    tessere: Vec<Tessera>,
    attivo: Option<usize>,
    scrittore: Arc<Mutex<UnixStream>>,
    fuoco: FocusHandle,
    carattere: SharedString,
    /// Misura della latenza: id misurato, istanti d'invio in attesa, tempi raccolti.
    misura: Option<(u32, VecDeque<Instant>, Vec<Duration>)>,
    /// Contatore dei fotogrammi: quanti e quanto tempo per costruirli.
    fotogrammi: u32,
    speso: Duration,
    da: Instant,
}

fn percorso_socket() -> PathBuf {
    if let Some(p) = std::env::var_os("REGIA_CUSTODE") {
        return PathBuf::from(p);
    }
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    casa.join("Library/Application Support/regia-spike/custode.sock")
}

/// Converte lo schermo del custode in righe pronte per GPUI (indici in byte).
fn converti(v: &Value, attivo: bool) -> Option<Schermo> {
    let cursore = (v["cursore"][0].as_i64()?, v["cursore"][1].as_u64()? as usize);
    let mut x = 0;
    let righe = v["linee"]
        .as_array()?
        .iter()
        .enumerate()
        .map(|(n, l)| {
            let t = l["t"].as_str().unwrap_or("").to_string();
            x += t.matches('x').count();
            let mut byte: Vec<usize> = t.char_indices().map(|(b, _)| b).collect();
            byte.push(t.len());
            let a_byte = |c: u64| byte.get(c as usize).copied().unwrap_or(t.len());
            let mut hl: Vec<(Range<usize>, HighlightStyle)> = l["s"]
                .as_array()
                .map(|s| {
                    s.iter()
                        .filter_map(|r| {
                            let (da, a, fg, bg, gr) =
                                (r[0].as_u64()?, r[1].as_u64()?, r[2].as_u64()?, r[3].as_i64()?, r[4].as_bool()?);
                            Some((
                                a_byte(da)..a_byte(a),
                                HighlightStyle {
                                    color: Some(rgb(fg as u32).into()),
                                    background_color: (bg >= 0).then(|| rgb(bg as u32).into()),
                                    font_weight: gr.then_some(FontWeight::BOLD),
                                    ..Default::default()
                                },
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            if attivo && n as i64 == cursore.0 {
                // Il cursore: la cella sotto in negativo, aggiunta come tratto a parte.
                let (da, a) = (a_byte(cursore.1 as u64), a_byte(cursore.1 as u64 + 1));
                hl.retain(|(r, _)| r.end <= da || r.start >= a);
                let cella = if da < a { da..a } else { da..da };
                if !cella.is_empty() {
                    hl.push((
                        cella,
                        HighlightStyle {
                            color: Some(rgb(BG).into()),
                            background_color: Some(rgb(FG).into()),
                            ..Default::default()
                        },
                    ));
                    hl.sort_by_key(|(r, _)| r.start);
                }
            }
            (SharedString::from(t), hl)
        })
        .collect();
    Some(Schermo { righe, x })
}

impl Finestra {
    fn manda(&self, v: Value) {
        let mut riga = v.to_string();
        riga.push('\n');
        if let Err(e) = self.scrittore.lock().unwrap().write_all(riga.as_bytes()) {
            eprintln!("custode irraggiungibile: {e}");
        }
    }

    fn tasti(&self, id: u32, b: &[u8]) {
        self.manda(json!({"op": "tasti", "id": id, "b64": base64::engine::general_purpose::STANDARD.encode(b)}));
    }

    fn invia(&mut self, b: &[u8]) {
        if let Some(t) = self.attivo.and_then(|a| self.tessere.get(a)) {
            self.tasti(t.id, b);
        }
    }

    fn evento(&mut self, v: Value, cx: &mut Context<Self>) {
        match v["ev"].as_str().unwrap_or("") {
            "elenco" => {
                let sessioni = v["sessioni"].as_array().cloned().unwrap_or_default();
                if sessioni.is_empty() {
                    let n: usize = std::env::var("REGIA_N").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                    let cwd = std::env::var("REGIA_CWD").unwrap_or_else(|_| std::env::var("HOME").unwrap_or_default());
                    for _ in 0..n {
                        self.manda(json!({"op": "apri", "cwd": cwd, "cmd": null}));
                    }
                }
                for s in sessioni {
                    let id = s["id"].as_u64().unwrap_or(0) as u32;
                    self.tessere.push(Tessera {
                        id,
                        cwd: s["cwd"].as_str().unwrap_or("").into(),
                        cols: 0,
                        righe: 0,
                        schermo: None,
                        uscito: s["uscito"].as_bool().unwrap_or(false),
                    });
                    self.manda(json!({"op": "schermo", "id": id}));
                }
                eprintln!("agganciata: {} sessioni", self.tessere.len());
                cx.notify();
            }
            "aperto" => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                let cwd = std::env::var("REGIA_CWD").unwrap_or_default();
                self.tessere.push(Tessera { id, cwd, cols: 0, righe: 0, schermo: None, uscito: false });
                cx.notify();
            }
            "cambiato" => {
                // Lo schermo si chiede solo per le tessere che lo mostrano.
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                if self.tessere.iter().any(|t| t.id == id && t.righe > 0) {
                    self.manda(json!({"op": "schermo", "id": id}));
                }
            }
            "schermo" => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                let attivo = self.attivo.and_then(|a| self.tessere.get(a)).is_some_and(|t| t.id == id);
                let Some(s) = converti(&v, attivo) else { return };
                if let Some((mid, attesa, tempi)) = self.misura.as_mut() {
                    if *mid == id {
                        let prima = self.tessere.iter().find(|t| t.id == id).and_then(|t| t.schermo.as_ref()).map_or(0, |s| s.x);
                        for _ in prima..s.x {
                            if let Some(t0) = attesa.pop_front() {
                                tempi.push(t0.elapsed());
                            }
                        }
                    }
                }
                if let Some(t) = self.tessere.iter_mut().find(|t| t.id == id) {
                    t.schermo = Some(s);
                }
                cx.notify();
            }
            "uscita" => {
                let id = v["id"].as_u64().unwrap_or(0) as u32;
                if let Some(t) = self.tessere.iter_mut().find(|t| t.id == id) {
                    t.uscito = true;
                }
                cx.notify();
            }
            "errore" => eprintln!("custode: {}", v["messaggio"]),
            _ => {}
        }
    }

    fn tasto(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if m.platform {
            return;
        }
        let b: Vec<u8> = match k.key.as_str() {
            "enter" => b"\r".to_vec(),
            "backspace" => vec![0x7f],
            "tab" if m.shift => b"\x1b[Z".to_vec(),
            "tab" => b"\t".to_vec(),
            "escape" => vec![0x1b],
            "up" => b"\x1b[A".to_vec(),
            "down" => b"\x1b[B".to_vec(),
            "right" => b"\x1b[C".to_vec(),
            "left" => b"\x1b[D".to_vec(),
            key if m.control && key.len() == 1 => vec![key.as_bytes()[0].to_ascii_lowercase() & 0x1f],
            _ => return,
        };
        self.invia(&b);
        cx.stop_propagation();
    }
}

impl EntityInputHandler for Finestra {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, testo: &str, _: &mut Window, _: &mut Context<Self>) {
        if !testo.is_empty() {
            self.invia(testo.as_bytes());
        }
    }
    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) {}
    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        None
    }
    fn character_index_for_point(&mut self, _: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Render for Finestra {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t0 = Instant::now();
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let fid = window.text_system().resolve_font(&font(self.carattere.clone()));
        let cw = window.text_system().em_advance(fid, px(FONT)).map(f32::from).unwrap_or(FONT * 0.6);
        let ch = (FONT * 1.3).round();
        let pesi: Vec<Peso> = (0..self.tessere.len())
            .map(|i| Peso { id: i as u32, peso: if self.attivo == Some(i) { 7. } else { 0.55 } })
            .collect();
        let posti = disponi(Rett { x: 6., y: 6., w: vw - 12., h: vh - 12. }, &pesi, None);
        let mut elementi = Vec::with_capacity(posti.len());
        let mut richieste = Vec::new();
        for (i, posto) in posti {
            let i = i as usize;
            let (r, intera) = match posto {
                Posto::Intera(r) => (r, true),
                Posto::SoloTitolo(r) => (r, false),
            };
            let attivo = self.attivo == Some(i);
            let t = &mut self.tessere[i];
            if intera {
                let cols = (((r.w - 14.) / cw) as usize).max(2);
                let righe = (((r.h - TITOLO - 10.) / ch) as usize).max(1);
                if (cols, righe) != (t.cols, t.righe) {
                    (t.cols, t.righe) = (cols, righe);
                    richieste.push(json!({"op": "dimensione", "id": t.id, "cols": cols, "righe": righe}));
                    richieste.push(json!({"op": "schermo", "id": t.id}));
                }
            } else {
                t.righe = 0;
            }
            let nome = PathBuf::from(&t.cwd).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let titolo = format!("{}  #{}{}", nome, t.id, if t.uscito { "  (uscito)" } else { "" });
            let corpo: Vec<_> = match (&t.schermo, intera) {
                (Some(s), true) => s
                    .righe
                    .iter()
                    .take(t.righe)
                    .map(|(testo, hl)| div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo.clone()).with_highlights(hl.clone())))
                    .collect(),
                _ => Vec::new(),
            };
            elementi.push(
                div()
                    .absolute()
                    .left(px(r.x + 2.))
                    .top(px(r.y + 2.))
                    .w(px(r.w - 4.))
                    .h(px(r.h - 4.))
                    .bg(rgb(if attivo { 0x13243e } else { BG }))
                    .border_1()
                    .border_color(rgb(if attivo { 0x5ee0d0 } else { 0x294366 }))
                    .rounded_md()
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.attivo = Some(i);
                            this.fuoco.focus(window, cx);
                            if let Some(t) = this.tessere.get(i) {
                                this.manda(json!({"op": "schermo", "id": t.id}));
                            }
                            cx.notify();
                        }),
                    )
                    .child(div().h(px(TITOLO)).px_1().bg(rgb(0x14294a)).text_color(rgb(0xe8f0ff)).whitespace_nowrap().child(titolo))
                    .child(div().px_1().children(corpo)),
            );
        }
        for r in richieste {
            self.manda(r);
        }
        self.fotogrammi += 1;
        self.speso += t0.elapsed();
        if self.da.elapsed() >= Duration::from_secs(2) {
            eprintln!(
                "fotogrammi/s {:.1}  costruzione media {:.2} ms",
                self.fotogrammi as f32 / self.da.elapsed().as_secs_f32(),
                self.speso.as_secs_f32() * 1000. / self.fotogrammi.max(1) as f32
            );
            (self.fotogrammi, self.speso, self.da) = (0, Duration::ZERO, Instant::now());
        }
        let (fuoco, entita) = (self.fuoco.clone(), cx.entity());
        div()
            .size_full()
            .relative()
            .bg(rgb(0x050b16))
            .font_family(self.carattere.clone())
            .text_size(px(FONT))
            .line_height(px(ch))
            .text_color(rgb(FG))
            .track_focus(&self.fuoco)
            .on_key_down(cx.listener(Self::tasto))
            .child(
                canvas(|_, _, _| (), move |bounds, _, window, cx| {
                    window.handle_input(&fuoco, ElementInputHandler::new(bounds, entita), cx);
                })
                .absolute()
                .size_full(),
            )
            .children(elementi)
    }
}

fn main() {
    let flusso = match UnixStream::connect(percorso_socket()) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("custode non raggiungibile su {}: {e}", percorso_socket().display());
            std::process::exit(1);
        }
    };
    let lettura = flusso.try_clone().expect("socket duplicabile");
    let (tx, mut rx) = mpsc::unbounded::<Value>();
    std::thread::spawn(move || {
        for riga in BufReader::new(lettura).lines() {
            let Ok(riga) = riga else { break };
            if let Ok(v) = serde_json::from_str::<Value>(&riga) {
                if tx.unbounded_send(v).is_err() {
                    break;
                }
            }
        }
        eprintln!("custode: collegamento chiuso");
    });
    let latenza: Option<u32> = std::env::var("REGIA_LATENZA").ok().and_then(|v| v.parse().ok());
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1400.), px(900.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() }, move |window, cx| {
            cx.new(|cx| {
                cx.spawn(async move |this, cx| {
                    while let Some(v) = rx.next().await {
                        if this.update(cx, |this: &mut Finestra, cx| this.evento(v, cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                if let Some(id) = latenza {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_secs(3)).await;
                        for _ in 0..100 {
                            let _ = this.update(cx, |this: &mut Finestra, _| {
                                if let Some((_, attesa, _)) = this.misura.as_mut() {
                                    attesa.push_back(Instant::now());
                                }
                                this.tasti(id, b"x");
                            });
                            cx.background_executor().timer(Duration::from_millis(60)).await;
                        }
                        cx.background_executor().timer(Duration::from_millis(500)).await;
                        let _ = this.update(cx, |this: &mut Finestra, _| {
                            if let Some((_, _, tempi)) = this.misura.as_mut() {
                                tempi.sort();
                                if !tempi.is_empty() {
                                    eprintln!(
                                        "latenza tasto → schermo su {} tasti: mediana {} µs, 90° percentile {} µs",
                                        tempi.len(),
                                        tempi[tempi.len() / 2].as_micros(),
                                        tempi[tempi.len() * 9 / 10].as_micros()
                                    );
                                }
                            }
                        });
                    })
                    .detach();
                }
                let presenti = cx.text_system().all_font_names();
                let carattere: SharedString = ["JetBrainsMono Nerd Font", "MesloLGS NF", "Hack Nerd Font", "Menlo"]
                    .into_iter()
                    .find(|f| presenti.iter().any(|p| p == f))
                    .unwrap_or("Menlo")
                    .into();
                let fuoco = cx.focus_handle();
                fuoco.focus(window, cx);
                let f = Finestra {
                    tessere: Vec::new(),
                    attivo: None,
                    scrittore: Arc::new(Mutex::new(flusso)),
                    fuoco,
                    carattere,
                    misura: latenza.map(|id| (id, VecDeque::new(), Vec::new())),
                    fotogrammi: 0,
                    speso: Duration::ZERO,
                    da: Instant::now(),
                };
                f.manda(json!({"op": "elenco"}));
                f
            })
        })
        .detach_and_log_err(cx);
    });
}
