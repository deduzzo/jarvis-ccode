//! Cambio di ruolo della sessione dalla barra del titolo.

use gpui::{AnyElement, Context, MouseButton, PromptButton, PromptLevel, Window, div, prelude::*, px, rgb};
use protocollo::{Info, Richiesta};

use crate::{Finestra, Suggerimento};

/// La conferma vale solo per la conversazione mostrata nel dialogo. Il custode
/// potrebbe essersi ricollegato e aver riusato l'id prima della risposta.
fn sblocco(prima: &Info, ora: &Info, risposta: usize) -> Option<Richiesta> {
    (risposta == 1
        && prima.id == ora.id
        && prima.uuid == ora.uuid
        && prima.cartella == ora.cartella
        && prima.sola_lettura
        && ora.sola_lettura
        && !ora.libera
        && !ora.coordinatore)
        .then_some(Richiesta::Sblocca { id: ora.id })
}

impl Finestra {
    /// La barra è stretta e su Linux può mancare il carattere del lucchetto.
    /// Disegniamo l'arco e il corpo con il colore del tema, anche nelle tessere ridotte.
    pub(crate) fn lucchetto(info: &Info, colore: u32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if info.coordinatore || info.libera {
            return None;
        }
        let id = info.id;
        let chiuso = info.sola_lettura;
        let suggerimento = if chiuso { "Bloccata: sola lettura. Clic per sbloccare" } else { "Blocca: sola lettura\nSbloccata: può modificare" };
        let arco = div()
            .absolute()
            .left(px(if chiuso { 5. } else { 10. }))
            .top_0()
            .w(px(8.))
            .h(px(7.))
            .rounded_t(px(4.))
            .border_l_2()
            .border_t_2()
            .border_r_2()
            .border_color(rgb(colore));
        let corpo = div().absolute().left(px(3.)).bottom_0().w(px(12.)).h(px(8.)).rounded(px(2.)).bg(rgb(colore));
        Some(
            div()
                .id(("lucchetto", id))
                .flex_none()
                .flex()
                .items_center()
                .cursor_pointer()
                .aria_label(suggerimento)
                .tooltip(move |_, cx| cx.new(|_| Suggerimento(suggerimento.into())).into())
                .child(div().relative().w(px(18.)).h(px(14.)).child(arco).child(corpo))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.cambia_ruolo(id, chiuso, window, cx);
                    }),
                )
                .into_any_element(),
        )
    }

    fn cambia_ruolo(&self, id: u64, chiuso: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.tessera(id).filter(|t| self.collegato && t.info.sola_lettura == chiuso) else { return };
        if !chiuso {
            self.coll.manda(Richiesta::Blocca { id });
            return;
        }
        let prima = t.info.clone();
        let risposta = window.prompt(
            PromptLevel::Warning,
            &format!("Sbloccare «{}»?", t.info.nome),
            Some(&format!("La sessione riprenderà la conversazione e potrà modificare i file in {}.", t.info.cartella.display())),
            &[PromptButton::cancel("Annulla"), PromptButton::ok("Sblocca")],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if let Ok(scelta) = risposta.await {
                let _ = this.update(cx, |this, _| {
                    if this.collegato
                        && let Some(r) = this.tessera(id).and_then(|t| sblocco(&prima, &t.info, scelta))
                    {
                        this.coll.manda(r);
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serve_la_conferma_per_la_stessa_conversazione() {
        let i = Info {
            id: 8,
            cartella: "/p".into(),
            nome: "p".into(),
            uuid: "abc".into(),
            sintesi: protocollo::Sintesi::AspettaPrompt,
            libera: false,
            coordinatore: false,
            sola_lettura: true,
            locale: None,
            codex: false,
            goose: false,
        };
        assert_eq!(sblocco(&i, &i, 0), None);
        assert_eq!(sblocco(&i, &i, 1), Some(Richiesta::Sblocca { id: 8 }));
        assert_eq!(sblocco(&i, &Info { uuid: "def".into(), ..i.clone() }, 1), None);
        assert_eq!(sblocco(&i, &Info { sola_lettura: false, ..i.clone() }, 1), None);
        assert_eq!(sblocco(&i, &Info { coordinatore: true, ..i.clone() }, 1), None);
        assert_eq!(sblocco(&i, &Info { libera: true, ..i.clone() }, 1), None);
    }
}
