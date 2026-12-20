//! Il pannello «Nuova sessione locale»: i modelli di Unsloth Studio, i caricati per primi. Si
//! sceglie un modello, poi la cartella, e parte una sessione di Claude Code con quel modello.

use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px, rgb};
use protocollo::{ModelloLocale, Richiesta};

use crate::Finestra;

/// Il colore delle sessioni locali, nel pannello e nelle tessere.
pub const COLORE_LOCALE: u32 = 0xb69cff;

#[derive(Default)]
pub struct LocaliVista {
    pub modelli: Vec<ModelloLocale>,
    pub errore: Option<String>,
    pub caricando: bool,
}

impl Finestra {
    pub(crate) fn apri_locali(&mut self, cx: &mut Context<Self>) {
        self.locali = Some(LocaliVista { caricando: true, ..Default::default() });
        self.coll.manda(Richiesta::ModelliLocali);
        cx.notify();
    }

    pub(crate) fn modelli_arrivati(&mut self, modelli: Vec<ModelloLocale>, errore: Option<String>) {
        if let Some(p) = self.locali.as_mut() {
            (p.modelli, p.errore, p.caricando) = (modelli, errore, false);
        }
    }

    /// Scelto il modello: la cartella, poi `ApriLocale` al custode.
    fn avvia_locale(&mut self, modello: String, cx: &mut Context<Self>) {
        self.locali = None;
        let scelta = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(format!("Apri qui una sessione con {modello}").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut cartelle))) = scelta.await
                && let Some(cartella) = cartelle.pop()
            {
                let _ = this.update(cx, |this, cx| {
                    this.coll.manda(Richiesta::ApriLocale { cartella, modello, compito: None });
                    this.avviso = Some(("Carico il modello ottimizzato e apro la sessione locale: la prima volta ci vuole un po'.".into(), std::time::Instant::now()));
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn vista_locali(&self, vw: f32, vh: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.locali.as_ref()?;
        let w = (vw * 0.55).clamp(420., 760.);
        let righe: Vec<AnyElement> = p
            .modelli
            .iter()
            .map(|m| {
                let id = m.id.clone();
                let dettagli = [m.quant.clone(), m.contesto.map(|c| format!("contesto {}k", c / 1024))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                div()
                    .px_3()
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(div().flex_none().w(px(10.)).text_color(rgb(if m.caricato { 0x7fd8a8 } else { 0x4b5568 })).child("●"))
                    .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(m.nome.clone()))
                    .child(div().flex_none().text_color(rgb(0x7f8ea8)).child(dettagli))
                    .child(div().flex_none().w(px(76.)).text_color(rgb(if m.caricato { 0x7fd8a8 } else { 0x9fb3d1 })).child(if m.caricato { "caricato" } else { "scaricato" }))
                    .child(div().flex_none().px_2().py(px(2.)).rounded_md().bg(rgb(0x3b2f6e)).text_color(rgb(0xe8e0ff)).child("Avvia…"))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.avvia_locale(id.clone(), cx);
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let stato = if p.caricando {
            Some("Chiedo i modelli a Unsloth Studio…".to_string())
        } else if let Some(e) = &p.errore {
            Some(e.clone())
        } else if p.modelli.is_empty() {
            Some("Unsloth Studio non ha modelli: scaricane uno dalla sua finestra.".to_string())
        } else {
            None
        };
        Some(
            div()
                .absolute()
                .left(px((vw - w) / 2.))
                .top(px((vh * 0.12).max(40.)))
                .w(px(w))
                .max_h(px(vh * 0.76))
                .rounded_lg()
                .bg(rgb(0x0e1a2c))
                .border_1()
                .border_color(rgb(COLORE_LOCALE))
                .font_family(".SystemUIFont")
                .text_size(px(13.))
                .text_color(rgb(0xe8f0ff))
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .flex()
                        .justify_between()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Nuova sessione locale"))
                        .child(div().text_color(rgb(0x9fb0c8)).cursor_pointer().child("✕").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.locali = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )),
                )
                .child(div().px_3().pb_2().text_size(px(12.)).text_color(rgb(0x9fb3d1)).child(
                    "Claude Code con un modello sul Mac, da Unsloth Studio. Solo per questa sessione: la configurazione di Claude non cambia. Jarvis CCode carica il modello ottimizzato (cache KV a 8 bit, uno slot per sessione) e il coordinatore verifica ogni turno.",
                ))
                .children(stato.map(|s| div().px_3().py_2().text_color(rgb(0xc8d3e6)).child(s)))
                .child(div().flex_1().overflow_hidden().pb_2().children(righe))
                .into_any_element(),
        )
    }
}
