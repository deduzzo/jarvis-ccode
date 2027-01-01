//! Il suggerimento del coordinatore: un messaggio pronto per la sessione. A riposo è una riga sola
//! sul bordo del prompt, dove non copre testo e non cambia la misura del terminale; un clic la apre
//! in una scheda con il testo intero, il motivo e i pulsanti. Compare solo quando la sessione ha
//! finito e l'utente non sta scrivendo.

use std::time::Instant;

use gpui::{AnyElement, BoxShadow, Context, FontWeight, MouseButton, Window, div, hsla, point, prelude::*, px, rgb};
use protocollo::{InfoProposta, Linea, Richiesta, Sintesi};

use crate::{Finestra, Suggerimento, richieste::{RITARDO_CLIC, accorciato}};

const VIOLA: u32 = 0xc4b5fd;
const BORDO: u32 = 0x6f5fb8;
const FONDO: u32 = 0x1d1838;
/// Sotto questa larghezza nella riga resta solo il titolo.
const STRETTA: f32 = 420.;

/// Una riga di bordo: almeno dieci `─` e quasi solo bordo (Claude Code a volte ci scrive un'etichetta).
fn bordo(r: &str) -> bool {
    let t = r.trim();
    let linee = t.chars().filter(|c| matches!(c, '─' | '━')).count();
    t.starts_with(['─', '━', '╭', '╰']) && linee >= 10 && linee * 2 >= t.chars().count()
}

/// La riga del bordo sopra il prompt di Claude Code. `None` se il riquadro non c'è (un dialogo, un
/// menu). È la regola con cui il custode toglie la bozza da `leggi_schermo` (`strumenti::taglio_bozza`).
pub fn bordo_del_prompt(linee: &[Linea]) -> Option<usize> {
    let mut bordi = (0..linee.len()).rev().filter(|&i| bordo(&linee[i].t));
    let (giu, su) = (bordi.next()?, bordi.next()?);
    let prima = linee.get(su + 1)?.t.trim_start().trim_start_matches('│').trim_start();
    let scelta = prima.trim_start_matches(['❯', '>']).trim_start();
    let cifre = scelta.chars().take_while(char::is_ascii_digit).count();
    let dialogo = cifre > 0 && scelta[cifre..].starts_with('.');
    let piede = linee[giu + 1..].iter().filter(|l| !l.t.trim().is_empty()).count();
    (giu > su + 1 && prima.starts_with(['❯', '>']) && !dialogo && piede <= 8).then_some(su)
}

impl Finestra {
    /// Codex e Goose non hanno un bordo riconoscibile: la riga sta sotto il loro terminale.
    fn suggerimento_sotto(&self, id: u64) -> bool {
        self.tessera(id).is_some_and(|t| t.info.codex || t.info.goose)
    }

    /// Lo spazio da riservare sotto il terminale c'è per tutta la vita della proposta: seguendo lo
    /// stato, il terminale cambierebbe misura a ogni turno.
    pub(crate) fn suggerimento_riserva(&self, id: u64) -> bool {
        self.suggerimento_sotto(id) && self.proposte.values().any(|p| p.id == id)
    }

    /// Il suggerimento da mostrare adesso, se è il momento.
    fn suggerimento_di(&self, id: u64) -> Option<&InfoProposta> {
        let p = self.proposte.values().find(|p| p.id == id)?;
        let t = self.tessera(id)?;
        let libera = t.info.sintesi == Sintesi::AspettaPrompt
            && t.griglia.scorrimento == 0
            && !self.scrive_in.contains(&id)
            && self.da_chiudere != Some(id)
            // Il suggerimento può essere proprio la risposta a ciò che la sessione chiede nel testo.
            && self.attesa_di(id).is_none_or(|a| a.tipo == crate::attese::DECISIONE);
        libera.then_some(p)
    }

    /// Esc richiude la scheda. `false` se non era in vista: allora Esc è per la sessione.
    pub(crate) fn chiudi_suggerimento(&mut self) -> bool {
        let Some((n, _)) = self.suggerimento_aperto.take() else { return false };
        self.proposte.get(&n).and_then(|p| self.suggerimento_di(p.id)).is_some()
    }

    /// I tasti mandati alla sessione lasciano una bozza nel prompt?
    pub(crate) fn segna_bozza(&mut self, id: u64, tasti: &[u8]) {
        if tasti.contains(&b'\r') || matches!(tasti, [0x03] | [0x15]) {
            self.scrive_in.remove(&id);
        } else if tasti.first() != Some(&0x1b) && tasti.iter().any(|c| *c >= 0x20 && *c != 0x7f) {
            self.scrive_in.insert(id);
        }
    }

    /// I pulsanti che scrivono nella sessione valgono solo se la scheda è aperta da un po': il
    /// secondo clic di un doppio clic cadrebbe su «Invia».
    fn scheda_pronta(&self, n: u64) -> bool {
        self.suggerimento_aperto.is_some_and(|(a, da)| a == n && da.elapsed() >= RITARDO_CLIC)
    }

    /// Mette il testo nel prompt senza inviarlo: lo finisce e lo manda l'utente. Il custode
    /// ricontrolla la sessione e chiude la proposta solo se il testo è entrato.
    fn modifica_suggerimento(&mut self, n: u64, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(id) = self.proposte.get(&n).map(|p| p.id).filter(|_| self.scheda_pronta(n)) else { return };
        self.clic_tessera(id, window, cx);
        self.coll.manda(Richiesta::ModificaProposta { proposta: n });
    }

    fn scarta_suggerimento(&mut self, n: u64, cx: &mut Context<Self>) {
        self.proposte.remove(&n);
        self.coll.manda(Richiesta::ScartaProposta { proposta: n });
        cx.stop_propagation();
        cx.notify();
    }

    /// Da mettere nel corpo della tessera `id`, largo `w`, con righe alte `ch` e carattere `f`.
    pub(crate) fn suggerimento(&self, id: u64, w: f32, ch: f32, f: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.suggerimento_di(id)?;
        let linee = &self.tessera(id)?.griglia.linee;
        let righe = if self.suggerimento_sotto(id) { linee.len() + 1 } else { bordo_del_prompt(linee)? + 1 };
        let n = p.proposta;
        let car = f.clamp(11., 14.);
        let alta = ch.max((car * 1.5).round());
        let fondo = righe as f32 * ch;
        let w = w - 8.;
        let base = || div().occlude().font_family(".SystemUIFont").text_size(px(car)).border_1().border_color(rgb(BORDO)).bg(rgb(FONDO)).text_color(rgb(0xe9e4ff));
        let contenuto = if self.suggerimento_aperto.is_some_and(|(a, _)| a == n) {
            let bottone = |nome: &'static str, testo: &'static str, colore: u32| {
                div()
                    .debug_selector(move || format!("suggerimento-{nome}-{id}"))
                    .px(px(10.))
                    .py(px(2.))
                    .rounded_sm()
                    .bg(rgb(colore))
                    .cursor_pointer()
                    .hover(|d| d.opacity(0.85))
                    .child(testo)
            };
            let ombra = BoxShadow { color: hsla(0., 0., 0., 0.5), offset: point(px(0.), px(4.)), blur_radius: px(16.), spread_radius: px(0.), inset: false };
            base()
                .debug_selector(move || format!("suggerimento-scheda-{id}"))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .w(px(w.min(560.)))
                .max_h(px(fondo - 4.))
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .rounded_md()
                .line_height(px((car * 1.4).round()))
                .shadow(vec![ombra])
                .child(
                    div()
                        .flex_none()
                        .cursor_pointer()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(VIOLA))
                        .child("◆ Il coordinatore suggerisce il prossimo messaggio ▾")
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.suggerimento_aperto = None;
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .child(div().id(("testo-suggerimento", n)).flex_1().min_h(px(0.)).overflow_y_scroll().child(p.testo.clone()))
                .when(!p.motivo.is_empty(), |d| d.child(div().flex_none().text_color(rgb(0xb9accf)).child(format!("Perché: {}", accorciato(&p.motivo, 200)))))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .child(bottone("invia", "Invia", 0x1f5f57).on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if this.scheda_pronta(n) {
                                this.coll.manda(Richiesta::InviaProposta { proposta: n });
                            }
                        })))
                        .child(bottone("modifica", "Modifica", 0x1d3a63).on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| this.modifica_suggerimento(n, window, cx))))
                        .child(bottone("scarta", "Scarta", 0x3a2a3a).on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.scarta_suggerimento(n, cx)))),
                )
                .into_any_element()
        } else {
            let riga = p.testo.split_whitespace().collect::<Vec<_>>().join(" ");
            base()
                .id(("suggerimento", n))
                .debug_selector(move || format!("suggerimento-{id}"))
                .h(px(alta))
                .max_w(px(w))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .line_height(px(alta - 2.))
                .whitespace_nowrap()
                .overflow_hidden()
                .cursor_pointer()
                .hover(|d| d.border_color(rgb(VIOLA)))
                .tooltip(|_, cx| cx.new(|_| Suggerimento("Un messaggio pronto per questa sessione. Clic per leggerlo: non parte da solo.".into())).into())
                .child(div().flex_none().text_color(rgb(VIOLA)).child("◆ Suggerimento"))
                .when(w >= STRETTA, |d| d.child(div().flex_1().min_w(px(0.)).overflow_hidden().text_ellipsis().child(accorciato(&riga, 70))))
                .child(
                    div()
                        .flex_none()
                        .debug_selector(move || format!("suggerimento-via-{id}"))
                        .px(px(3.))
                        .text_color(rgb(0xb9accf))
                        .hover(|d| d.text_color(rgb(0xffffff)))
                        .child("×")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.scarta_suggerimento(n, cx))),
                )
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.suggerimento_aperto = Some((n, Instant::now()));
                    cx.stop_propagation();
                    cx.notify();
                }))
                .into_any_element()
        };
        Some(div().absolute().top_0().left(px(4.)).w(px(w)).h(px(fondo)).flex().flex_col().justify_end().items_start().child(contenuto).into_any_element())
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn linee(r: &[&str]) -> Vec<Linea> {
        r.iter().map(|t| Linea { t: (*t).into(), s: vec![], l: vec![] }).collect()
    }

    const B: &str = "────────────────────────────────";

    #[test]
    fn trova_il_bordo_sopra_il_prompt() {
        assert_eq!(bordo_del_prompt(&linee(&["⏺ Fatto.", "", B, "❯ ", B, "  ⏵⏵ auto mode on"])), Some(2));
        assert_eq!(bordo_del_prompt(&linee(&["⏺ Fatto.", "╭──────────────╮", "│ > ", "╰──────────────╯"])), Some(1));
        // Una bozza su più righe.
        assert_eq!(bordo_del_prompt(&linee(&["x", B, "❯ uno", "  due", B])), Some(1));
    }

    #[test]
    fn senza_prompt_non_si_mostra() {
        assert_eq!(bordo_del_prompt(&linee(&["⏺ Fatto.", ""])), None);
        assert_eq!(bordo_del_prompt(&linee(&[B, "❯ 1. Yes", "  2. No", B])), None, "un dialogo");
        assert_eq!(bordo_del_prompt(&linee(&[B, "testo citato", B])), None);
    }
}
