//! La configurazione iniziale, al primo avvio su un Mac: la cartella dei progetti, il
//! coordinatore (Claude o ChatGPT/Codex) e i progetti da aprire subito. Un passo alla volta;
//! finita, non ricompare (si rifà dal menu Aiuto).
//!
//! Qui anche il «+» della barra in alto: un progetto nuovo è una cartella vuota nella cartella
//! dei progetti, poi si sceglie con che terminale aprirla.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{Animation, AnimationExt as _, AnyElement, BoxShadow, Context, FontWeight, MouseButton, div, ease_out_quint, point, prelude::*, px, rgb};
use protocollo::{ModoCoordinatore, Richiesta};

use crate::{Finestra, impostazioni, progetto_nuovo, ricerca};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Passo {
    Cartella,
    Coordinatore,
    Progetti,
}

impl Passo {
    fn numero(self) -> usize {
        match self {
            Passo::Cartella => 1,
            Passo::Coordinatore => 2,
            Passo::Progetti => 3,
        }
    }
}

pub struct Benvenuto {
    pub passo: Passo,
    /// `claude` e `codex` ci sono su questo Mac; `None` finché il controllo non finisce.
    pub programmi: Option<(bool, bool)>,
    /// I progetti scelti da aprire a «Fatto».
    pub scelti: BTreeSet<PathBuf>,
    /// Cresce a ogni cambio di passo: fa ripartire la transizione.
    pub giro: usize,
}

impl Benvenuto {
    pub fn nuovo() -> Self {
        Benvenuto { passo: Passo::Cartella, programmi: None, scelti: BTreeSet::new(), giro: 0 }
    }
}

/// Il campo del nome di un progetto nuovo, con l'errore dell'ultimo tentativo.
#[derive(Default)]
pub struct NuovoProgetto {
    pub campo: ricerca::Campo,
    pub errore: Option<String>,
}

const FONDO: u32 = 0x0e1a2c;
const BORDO: u32 = 0x58769c;
const ACCENTO: u32 = 0x5ee0d0;
const TESTO: u32 = 0xe8f0ff;
const SPIEGA: u32 = 0x9fb3d1;
const SPENTO: u32 = 0x4b5568;
const ERRORE: u32 = 0xff8f8f;

fn bottone(testo: impl Into<gpui::SharedString>, primario: bool) -> gpui::Div {
    div()
        .flex_none()
        .px_3()
        .py(px(5.))
        .rounded_md()
        .border_1()
        .border_color(rgb(if primario { ACCENTO } else { 0x2c4466 }))
        .bg(rgb(if primario { 0x12403f } else { 0x16263f }))
        .text_color(rgb(if primario { 0xdffcf7 } else { 0xc8d3e6 }))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(if primario { 0x17534f } else { 0x1d3a63 })))
        .child(testo.into())
}

fn scheda(larghezza: f32) -> gpui::Div {
    div()
        .w(px(larghezza))
        .flex()
        .flex_col()
        .rounded_xl()
        .border_1()
        .border_color(rgb(BORDO))
        .bg(rgb(FONDO))
        .shadow(vec![
            BoxShadow { color: gpui::hsla(0., 0., 0., 0.6), offset: point(px(0.), px(24.)), blur_radius: px(60.), spread_radius: px(0.), inset: false },
            BoxShadow { color: gpui::hsla(0.47, 0.7, 0.6, 0.10), offset: point(px(0.), px(0.)), blur_radius: px(40.), spread_radius: px(2.), inset: false },
        ])
        .font_family(".SystemUIFont")
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(rgb(TESTO))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Il velo scuro sopra tutto: i clic non arrivano a ciò che sta sotto.
fn velo(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::hsla(0.6, 0.5, 0.02, 0.62))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

impl Finestra {
    /// Apre la configurazione iniziale dal primo passo e controlla quali programmi ci sono.
    pub(crate) fn apri_benvenuto(&mut self, cx: &mut Context<Self>) {
        self.ricerca = None;
        self.pannello = None;
        self.benvenuto = Some(Benvenuto::nuovo());
        Self::controlla_programmi(cx);
        cx.notify();
    }

    /// Cerca `claude` e `codex` fuori dal filo dell'interfaccia; il risultato va al passo 2.
    pub(crate) fn controlla_programmi(cx: &mut Context<Self>) {
        let controllo = cx.background_executor().spawn(async {
            (sistema::programmi::presente("claude"), sistema::programmi::presente("codex"))
        });
        cx.spawn(async move |this, cx| {
            let trovati = controllo.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(b) = this.benvenuto.as_mut() {
                    b.programmi = Some(trovati);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn vai_al_passo(&mut self, passo: Passo) {
        let Some(b) = self.benvenuto.as_mut() else { return };
        b.passo = passo;
        b.giro += 1;
        if passo == Passo::Progetti {
            self.coll.manda(Richiesta::Cerca { testo: String::new() });
        }
    }

    /// La cartella dei progetti scelta (Finder o proposta): salvata, mandata al custode e,
    /// durante la configurazione iniziale, si passa al coordinatore.
    pub(crate) fn imposta_cartella_progetti(&mut self, cartella: String, cx: &mut Context<Self>) {
        self.imp.cartelle = vec![cartella];
        if let Err(e) = self.imp.salva(&impostazioni::percorso()) {
            protocollo::guaio!("impostazioni non salvate: {e}");
        }
        self.coll.manda(Richiesta::Cartelle { radici: self.imp.radici() });
        if self.benvenuto.as_ref().is_some_and(|b| b.passo == Passo::Cartella) {
            self.vai_al_passo(Passo::Coordinatore);
        }
        cx.notify();
    }

    /// La cartella da proporre: quella in uso se esiste, altrimenti ~/dev se c'è.
    fn cartella_proposta(&self) -> Option<String> {
        let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        if let (Some(c), Some(r)) = (self.imp.cartelle.first(), self.imp.radici().first())
            && r.is_dir()
        {
            return Some(c.clone());
        }
        casa.join("dev").is_dir().then(|| "~/dev".to_string())
    }

    fn scegli_coordinatore_iniziale(&mut self, modo: ModoCoordinatore, cx: &mut Context<Self>) {
        // Lo stesso già in uso non si riavvia.
        if self.coord.0 != modo {
            self.coord.0 = modo;
            self.coll.manda(Richiesta::ScegliCoordinatore { modo, voce: self.coord.1 });
        }
        self.vai_al_passo(Passo::Progetti);
        cx.notify();
    }

    /// «Fatto»: apre i progetti scelti e non ricompare più.
    fn finisci_benvenuto(&mut self, cx: &mut Context<Self>) {
        let Some(b) = self.benvenuto.take() else { return };
        for cartella in b.scelti {
            let aperto = self.trovati.iter().any(|p| p.cartella == cartella && p.sessione.is_some());
            if !aperto {
                self.coll.manda(Richiesta::Apri { cartella });
            }
        }
        self.imp.configurata = true;
        if let Err(e) = self.imp.salva(&impostazioni::percorso()) {
            protocollo::guaio!("impostazioni non salvate: {e}");
        }
        self.rifocalizza = true;
        cx.notify();
    }

    /// Il «+»: chiede il nome del progetto nuovo.
    pub(crate) fn apri_nuovo_progetto(&mut self, cx: &mut Context<Self>) {
        if self.sopra.is_some() {
            self.avviso = Some(("Chiudi prima ciò che è aperto sopra le sessioni.".into(), std::time::Instant::now()));
        } else {
            self.ricerca = None;
            self.nuovo = Some(NuovoProgetto::default());
        }
        cx.notify();
    }

    /// Crea la cartella vuota e apre la scelta del terminale, già con la cartella.
    pub(crate) fn conferma_nuovo_progetto(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.nuovo.as_mut() else { return };
        let Some(radice) = self.imp.radici().into_iter().next() else {
            n.errore = Some("Scegli prima la cartella dei progetti con 📁.".into());
            cx.notify();
            return;
        };
        match progetto_nuovo::crea(&radice, &n.campo.testo) {
            Ok(cartella) => {
                protocollo::nota!("progetto nuovo: {}", cartella.display());
                self.nuovo = None;
                // L'indice dei progetti si rifà: il nuovo compare subito anche in ⌘K e nella configurazione.
                self.coll.manda(Richiesta::Cartelle { radici: self.imp.radici() });
                self.coll.manda(Richiesta::Cerca { testo: String::new() });
                self.apri_locali_in(Some(cartella), cx);
            }
            Err(e) => n.errore = Some(e),
        }
        cx.notify();
    }

    /// Un tasto con il campo del nome aperto. Le lettere arrivano come testo (immissione).
    /// Vero se il tasto è stato usato qui. Le lettere no: arrivano come testo da
    /// `replace_text_in_range`, che le mette nel campo; fermarle qui le perderebbe.
    pub(crate) fn tasto_nuovo(&mut self, tasto: &str, cmd: bool, cx: &mut Context<Self>) -> bool {
        let Some(n) = self.nuovo.as_mut() else { return false };
        match (tasto, cmd) {
            ("v", true) => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    n.campo.inserisci(&t.replace(['\n', '\r'], " "));
                    n.errore = None;
                }
            }
            (_, true) => return true,
            ("backspace", _) => {
                n.campo.cancella_indietro();
                n.errore = None;
            }
            ("left", _) => n.campo.sinistra(),
            ("right", _) => n.campo.destra(),
            ("enter", _) => {
                self.conferma_nuovo_progetto(cx);
                return true;
            }
            ("escape", _) => {
                self.nuovo = None;
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(crate) fn vista_nuovo_progetto(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let n = self.nuovo.as_ref()?;
        let radice = self.imp.cartelle.first().cloned().unwrap_or_else(|| "?".into());
        // Nel campo solo l'ultima parte della cartella dei progetti: il percorso intero sta sotto.
        let breve = std::path::Path::new(&radice).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| radice.clone());
        let (prima, dopo) = n.campo.testo.split_at(n.campo.cursore);
        let campo = div()
            .mx_5()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(if n.errore.is_some() { ERRORE } else { ACCENTO }))
            .bg(rgb(0x0a1424))
            .flex()
            .items_center()
            .text_size(px(15.))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(div().flex_none().text_color(rgb(SPIEGA)).child(format!("{breve}/")))
            .child(div().child(prima.to_string()))
            .child(div().w(px(1.5)).h(px(18.)).bg(rgb(ACCENTO)))
            .child(div().child(dopo.to_string()))
            .children(n.campo.testo.is_empty().then(|| div().text_color(rgb(SPENTO)).child("nome-del-progetto")));
        let piede = div()
            .px_5()
            .pt_4()
            .pb_4()
            .flex()
            .justify_end()
            .gap_2()
            .child(bottone("Annulla", false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.nuovo = None;
                    cx.stop_propagation();
                    cx.notify();
                }),
            ))
            .child(bottone("Crea e scegli il terminale", true).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.conferma_nuovo_progetto(cx);
                }),
            ));
        let corpo = scheda(480.)
            .child(div().px_5().pt_4().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("Progetto nuovo"))
            .child(div().px_5().pt_1().pb_3().text_size(px(12.)).text_color(rgb(SPIEGA)).child(
                "Si crea solo la cartella vuota; poi scegli il terminale e ci scrivi per inizializzare il progetto.",
            ))
            .child(campo)
            .child(div().px_5().pt_1().text_size(px(11.)).text_color(rgb(SPENTO)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(format!("in {radice}")))
            .children(n.errore.clone().map(|e| div().px_5().pt_2().text_size(px(12.)).text_color(rgb(ERRORE)).child(e)))
            .child(piede);
        Some(velo("velo-nuovo").child(corpo).into_any_element())
    }

    pub(crate) fn vista_benvenuto(&self, vh: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let b = self.benvenuto.as_ref()?;
        let n = b.passo.numero();
        let pallini = div().flex().gap_2().items_center().children((1..=3).map(|i| {
            div()
                .h(px(6.))
                .w(px(if i == n { 22. } else { 6. }))
                .rounded_full()
                .bg(rgb(if i < n { 0x2f8f86 } else if i == n { ACCENTO } else { 0x2a3a55 }))
        }));
        let testa = div()
            .px_6()
            .pt_5()
            .flex()
            .justify_between()
            .items_center()
            .child(div().text_size(px(11.)).text_color(rgb(SPIEGA)).child(format!("Configurazione iniziale · passo {n} di 3")))
            .child(pallini);
        let (titolo, spiega, contenuto, piede) = match b.passo {
            Passo::Cartella => self.passo_cartella(cx),
            Passo::Coordinatore => self.passo_coordinatore(b, cx),
            Passo::Progetti => self.passo_progetti(b, vh, cx),
        };
        let corpo = div()
            .flex()
            .flex_col()
            .child(div().px_6().pt_3().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(titolo))
            .child(div().px_6().pt_1().pb_4().text_size(px(13.)).text_color(rgb(SPIEGA)).child(crate::scorciatoie::etichetta(spiega).into_owned()))
            .child(contenuto)
            .child(div().px_6().pt_5().pb_5().flex().items_center().justify_between().gap_2().child(piede));
        let corpo = if self.movimento_ridotto(cx) {
            corpo.into_any_element()
        } else {
            corpo
                .with_animation(("benvenuto", b.giro), Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()), |el, e| {
                    el.opacity(e).ml(px((1. - e) * 24.))
                })
                .into_any_element()
        };
        Some(
            velo("velo-benvenuto")
                .child(scheda(620.).child(testa).child(corpo))
                .into_any_element(),
        )
    }

    fn passo_cartella(&self, cx: &mut Context<Self>) -> (&'static str, &'static str, AnyElement, AnyElement) {
        let proposta = self.cartella_proposta();
        let mut scelte = div().px_6().flex().flex_col().gap_2();
        if let Some(c) = proposta.clone() {
            scelte = scelte.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(ACCENTO))
                    .bg(rgb(0x10283a))
                    .child(div().text_size(px(22.)).child("📁"))
                    .child(div().flex_1().min_w_0().overflow_hidden().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().text_ellipsis().child(c.clone())).child(
                        div().text_size(px(12.)).text_color(rgb(SPIEGA)).child("Trovata su questo Mac"),
                    ))
                    .child(bottone("Usa questa", true).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.imposta_cartella_progetti(c.clone(), cx);
                        }),
                    )),
            );
        } else {
            scelte = scelte.child(
                div()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(0x2c4466))
                    .text_color(rgb(SPIEGA))
                    .child("Nessuna cartella dei progetti ancora: sceglila nel Finder (puoi crearla lì con «Nuova cartella»)."),
            );
        }
        let piede = div()
            .flex()
            .w_full()
            .justify_end()
            .child(
                bottone(if proposta.is_some() { "Scegli un'altra cartella…" } else { "Scegli la cartella…" }, proposta.is_none()).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.scegli_cartella_progetti(cx);
                    }),
                ),
            )
            .into_any_element();
        (
            "La cartella dei progetti",
            "Qui stanno i tuoi progetti, una cartella ciascuno: Jarvis CCode li cerca qui (⌘K) e qui crea quelli nuovi con il «+» in alto.",
            scelte.into_any_element(),
            piede,
        )
    }

    fn passo_coordinatore(&self, b: &Benvenuto, cx: &mut Context<Self>) -> (&'static str, &'static str, AnyElement, AnyElement) {
        let attuale = self.coord.0;
        let carta = |modo: ModoCoordinatore, nome: &'static str, comando: &'static str, descrizione: &'static str, presente: Option<bool>, colore: u32| {
            let scelto = attuale == modo;
            let usabile = presente != Some(false);
            let stato = match presente {
                None => ("Controllo se è installato…".to_string(), SPIEGA),
                Some(true) => (format!("Installato (comando «{comando}»)"), 0x7fd8a8),
                Some(false) => (format!("Non installato: manca il comando «{comando}»"), ERRORE),
            };
            let mut d = div()
                .id(nome)
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .px_4()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(rgb(if scelto { ACCENTO } else if usabile { 0x2c4466 } else { 0x223047 }))
                .bg(rgb(if scelto { 0x10283a } else { 0x111f35 }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(rgb(colore)).child("●"))
                        .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(nome))
                        .children(scelto.then(|| div().ml_auto().text_size(px(11.)).text_color(rgb(ACCENTO)).child("✓ in uso"))),
                )
                .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(descrizione))
                .child(div().pt_1().text_size(px(12.)).text_color(rgb(stato.1)).child(stato.0));
            if usabile {
                d = d.cursor_pointer().hover(|d| d.border_color(rgb(ACCENTO))).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.scegli_coordinatore_iniziale(modo, cx);
                    }),
                );
            } else {
                d = d.opacity(0.6);
            }
            d
        };
        let (claude, codex) = match b.programmi {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        };
        let carte = div()
            .px_6()
            .flex()
            .gap_3()
            .child(carta(ModoCoordinatore::Claude, "Claude", "claude", "Claude Code di Anthropic.", claude, 0xe0a07a))
            .child(carta(ModoCoordinatore::Codex, "ChatGPT (Codex)", "codex", "Codex di OpenAI.", codex, 0x7fd8a8))
            .into_any_element();
        let avanti = if attuale == ModoCoordinatore::Nessuno { "Più tardi" } else { "Avanti" };
        let piede = div()
            .flex()
            .w_full()
            .justify_between()
            .child(bottone("← Indietro", false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.vai_al_passo(Passo::Cartella);
                    cx.notify();
                }),
            ))
            .child(bottone(avanti, attuale != ModoCoordinatore::Nessuno).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.vai_al_passo(Passo::Progetti);
                    cx.notify();
                }),
            ))
            .into_any_element();
        (
            "Il coordinatore",
            "Il coordinatore segue tutte le sessioni: risponde alle domande, propone i prossimi passi, apre i progetti. Scegli chi lo fa: parte subito. Si cambia quando vuoi dalla sua barra.",
            carte,
            piede,
        )
    }

    fn passo_progetti(&self, b: &Benvenuto, vh: f32, cx: &mut Context<Self>) -> (&'static str, &'static str, AnyElement, AnyElement) {
        let righe: Vec<AnyElement> = self
            .trovati
            .iter()
            .map(|p| {
                let scelto = b.scelti.contains(&p.cartella);
                let aperto = p.sessione.is_some();
                let cartella = p.cartella.clone();
                div()
                    .id(gpui::SharedString::from(p.cartella.to_string_lossy().into_owned()))
                    .px_3()
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x15294a)))
                    .child(
                        div()
                            .flex_none()
                            .size(px(16.))
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(if scelto || aperto { ACCENTO } else { 0x58769c }))
                            .bg(rgb(if scelto { ACCENTO } else { 0x0a1424 }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(rgb(0x062a28))
                            .child(if scelto { "✓" } else { "" }),
                    )
                    .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(p.nome.clone()))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(12.)).text_color(rgb(SPIEGA)).child(if aperto {
                        "già aperto".to_string()
                    } else {
                        p.descrizione.clone()
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(b) = this.benvenuto.as_mut()
                                && !b.scelti.remove(&cartella)
                            {
                                b.scelti.insert(cartella.clone());
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let vuoto = righe.is_empty().then(|| {
            div().px_3().py_3().text_color(rgb(SPIEGA)).child(format!(
                "Nessun progetto in {} per ora: creane uno con «+ Progetto nuovo».",
                self.imp.etichetta_cartelle()
            ))
        });
        let elenco = div()
            .mx_6()
            .rounded_lg()
            .border_1()
            .border_color(rgb(0x223a5c))
            .bg(rgb(0x0b1626))
            .child(
                div()
                    .id("progetti-iniziali")
                    .max_h(px((vh * 0.42).clamp(140., 420.)))
                    .overflow_y_scroll()
                    .py_1()
                    .children(righe)
                    .children(vuoto),
            )
            .into_any_element();
        let quanti = b.scelti.len();
        let fatto = match quanti {
            0 => "Fatto".to_string(),
            1 => "Apri 1 progetto e finisci".to_string(),
            n => format!("Apri {n} progetti e finisci"),
        };
        let piede = div()
            .flex()
            .w_full()
            .justify_between()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(bottone("← Indietro", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.vai_al_passo(Passo::Coordinatore);
                            cx.notify();
                        }),
                    ))
                    .child(bottone("+ Progetto nuovo", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.apri_nuovo_progetto(cx);
                        }),
                    )),
            )
            .child(bottone(fatto, true).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.finisci_benvenuto(cx);
                }),
            ))
            .into_any_element();
        (
            "I progetti",
            "Spunta quelli da aprire subito, ognuno in una sessione, o creane uno nuovo. Gli altri li trovi sempre con ⌘K.",
            elenco,
            piede,
        )
    }
}
