//! Il consiglio del coordinatore: che cosa fare o controllare adesso in una sessione. Sotto il
//! terminale è una riga leggibile anche quando il mosaico è minuscolo; un clic la apre in una scheda
//! con il testo intero, che si può mettere nel prompt o togliere. Il messaggio già pronto è invece
//! il `suggerimento`.

use std::time::Instant;

use gpui::{AnyElement, Context, FontWeight, MouseButton, Role, div, prelude::*, px, rgb};
use protocollo::Richiesta;

use crate::{Finestra, Suggerimento, richieste::RITARDO_CLIC};

const VIOLA: u32 = 0xc4b5fd;

fn carattere(f: f32) -> f32 {
    f.clamp(11., 14.)
}

/// L'altezza della riga, con il testo del terminale a `f` punti e righe alte `ch`.
pub fn altezza(f: f32, ch: f32) -> f32 {
    ch.max((carattere(f) * 1.6).round())
}

impl Finestra {
    fn consiglio_di(&self, id: u64) -> Option<&str> {
        self.schede.get(&id).map(|s| s.consiglio.as_str()).filter(|c| !c.is_empty())
    }

    fn togli_consiglio(&mut self, id: u64, cx: &mut Context<Self>) {
        // Subito, senza aspettare il custode; se il coordinatore ne scrive un altro, ricompare.
        if let Some(s) = self.schede.get_mut(&id) {
            s.consiglio.clear();
        }
        self.consiglio_aperto = None;
        self.coll.manda(Richiesta::TogliConsiglio { id });
        cx.stop_propagation();
        cx.notify();
    }

    /// Esc richiude la scheda. `false` se non c'era: allora Esc è per la sessione.
    pub(crate) fn chiudi_consiglio(&mut self) -> bool {
        self.consiglio_aperto.take().is_some_and(|(id, _)| self.consiglio_di(id).is_some())
    }

    pub(crate) fn riga_consiglio(&self, id: u64, f: f32, ch: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let testo = self.consiglio_di(id)?.to_string();
        let h = altezza(f, ch);
        Some(
            div()
                .id(("consiglio", id))
                .debug_selector(move || format!("consiglio-{id}"))
                .role(Role::Button)
                .occlude()
                .h(px(h))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .overflow_hidden()
                .whitespace_nowrap()
                .font_family(".SystemUIFont")
                .text_size(px(carattere(f)))
                .line_height(px(h))
                .bg(rgb(0x1d1838))
                .text_color(rgb(0xe9e4ff))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(0x2b2452)))
                .tooltip(|_, cx| cx.new(|_| Suggerimento("Consiglio del coordinatore. Clic per leggerlo tutto e usarlo.".into())).into())
                .child(div().flex_none().text_color(rgb(VIOLA)).child("◆ Consiglio"))
                .child(div().flex_1().min_w(px(0.)).overflow_hidden().text_ellipsis().child(testo))
                .child(
                    div()
                        .flex_none()
                        .debug_selector(move || format!("consiglio-via-{id}"))
                        .px(px(4.))
                        .text_color(rgb(0xb9accf))
                        .hover(|d| d.text_color(rgb(0xffffff)))
                        .child("×")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.togli_consiglio(id, cx))),
                )
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.consiglio_aperto = match this.consiglio_aperto {
                        Some((a, _)) if a == id => None,
                        _ => Some((id, Instant::now())),
                    };
                    cx.stop_propagation();
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// La scheda aperta, da mettere sopra la riga: si allunga verso l'alto finché c'è posto.
    pub(crate) fn scheda_consiglio(&self, id: u64, f: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let (_, da) = self.consiglio_aperto.filter(|(a, _)| *a == id)?;
        let testo = self.consiglio_di(id)?.to_string();
        let car = carattere(f);
        let bottone = |nome: &'static str, scritta: &'static str, colore: u32| {
            div()
                .id((nome, id))
                .debug_selector(move || format!("consiglio-{nome}-{id}"))
                .role(Role::Button)
                .px(px(10.))
                .py(px(2.))
                .rounded_sm()
                .bg(rgb(colore))
                .cursor_pointer()
                .hover(|d| d.opacity(0.85))
                .child(scritta)
        };
        Some(
            div()
                .debug_selector(move || format!("consiglio-scheda-{id}"))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .max_h_full()
                .max_w(px(560.))
                .m(px(4.))
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded_md()
                .border_1()
                .border_color(rgb(0x6f5fb8))
                .bg(rgb(0x1d1838))
                .shadow_lg()
                .font_family(".SystemUIFont")
                .text_size(px(car))
                .line_height(px((car * 1.4).round()))
                .text_color(rgb(0xe9e4ff))
                .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(rgb(VIOLA)).child("◆ Consiglio del coordinatore"))
                .child(div().id(("testo-consiglio", id)).flex_1().min_h(px(0.)).overflow_y_scroll().child(testo))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(bottone("usa", "Metti nel prompt", 0x1f5f57).on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            // Il secondo clic di un doppio clic sulla riga non scrive niente.
                            if da.elapsed() >= RITARDO_CLIC {
                                this.clic_tessera(id, window, cx);
                                this.coll.manda(Richiesta::UsaConsiglio { id });
                            }
                        })))
                        .child(bottone("tolto", "Togli", 0x3a2a3a).on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.togli_consiglio(id, cx)))),
                )
                .into_any_element(),
        )
    }
}
