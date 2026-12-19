//! Assistenza per SoX: la dettatura di Claude Code registra con `rec`. Se manca, Jarvis CCode lo
//! propone e, con il consenso, lo installa con Homebrew.

use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px, rgb};
use protocollo::Richiesta;

use crate::Finestra;

pub enum Sox {
    /// Manca: si propone l'installazione (`brew`) o si spiega come farla.
    Manca { brew: bool },
    Installo,
    Fallita(String),
}

impl Finestra {
    pub(crate) fn vista_sox(&self, vw: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let stato = self.sox.as_ref()?;
        let w = (vw * 0.5).clamp(380., 620.);
        let bottone = |testo: &'static str, colore: u32| {
            div().flex_none().px_2().py(px(3.)).rounded_md().bg(rgb(colore)).text_color(rgb(0xe8f0ff)).cursor_pointer().child(testo)
        };
        let chiudi = bottone("Chiudi", 0x2a3a55).on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.sox = None;
                cx.stop_propagation();
                cx.notify();
            }),
        );
        let (testo, azioni): (String, Vec<AnyElement>) = match stato {
            Sox::Manca { brew: true } => (
                "La dettatura di Claude Code registra la voce con SoX, che su questo Mac manca. Jarvis CCode può installarlo con Homebrew (brew install sox)."
                    .into(),
                vec![
                    bottone("Installa SoX", 0x1f5f57)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.coll.manda(Richiesta::InstallaSox);
                                this.sox = Some(Sox::Installo);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .into_any_element(),
                    bottone("Non ora", 0x2a3a55)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.sox = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .into_any_element(),
                ],
            ),
            Sox::Manca { brew: false } => (
                "La dettatura di Claude Code registra la voce con SoX, che su questo Mac manca, e manca anche Homebrew per installarlo. Installa Homebrew da brew.sh, poi «brew install sox»."
                    .into(),
                vec![chiudi.into_any_element()],
            ),
            Sox::Installo => ("Installo SoX con Homebrew… può volerci qualche minuto.".into(), vec![]),
            Sox::Fallita(m) => (format!("SoX non installato: {m}"), vec![chiudi.into_any_element()]),
        };
        Some(
            div()
                .absolute()
                .top(px(56.))
                .left(px((vw - w) / 2.))
                .w(px(w))
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(rgb(0x3b5a8a))
                .bg(rgb(0x0f1e36))
                .text_color(rgb(0xdbe6f8))
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_2()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(div().font_weight(FontWeight::BOLD).child("Dettatura"))
                .child(div().child(testo))
                .child(div().flex().justify_end().gap_2().children(azioni))
                .into_any_element(),
        )
    }
}
