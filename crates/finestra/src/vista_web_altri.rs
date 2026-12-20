//! La vista web dei mockup su Linux e Windows. Dentro la finestra per ora non c'è (su macOS è
//! WKWebView; qui sarà `wry`): il pannello lo dice chiaramente e mostra dove si trova la pagina,
//! così la si apre a mano. Le varianti, le misure e la risposta funzionano come sul Mac.

use std::cell::RefCell;
use std::path::PathBuf;

use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, rgb};

/// Su questi sistemi la vista non rifiuta niente: non carica niente.
pub fn rifiutato() -> Option<String> {
    None
}

pub struct VistaWeb {
    indirizzo: RefCell<Option<String>>,
}

impl VistaWeb {
    pub fn nuova<V: 'static>(_window: &mut Window, _cx: &mut gpui::Context<V>) -> Self {
        VistaWeb { indirizzo: RefCell::new(None) }
    }

    /// Nessuna vista nativa che prenda la tastiera: niente da riservare.
    pub fn riserva<A: gpui::Action>(&self) {}

    /// L'avviso al posto della pagina.
    pub fn elemento(&self) -> AnyElement {
        let dove = self.indirizzo.borrow().clone().unwrap_or_default();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .p_4()
            .text_color(rgb(0xc8d3e6))
            .child("L'anteprima del mockup dentro Jarvis CCode per ora c'è solo su macOS.")
            .child(div().text_color(rgb(0x6f7f99)).child("Apri la pagina nel browser per vederla, poi scegli e rispondi qui:"))
            .child(div().text_color(rgb(0x5ee0d0)).child(dove))
            .into_any_element()
    }

    /// Si ricorda solo l'indirizzo, per mostrarlo.
    pub fn mostra(&self, indirizzo: &str, _cartella: PathBuf) {
        *self.indirizzo.borrow_mut() = Some(indirizzo.to_string());
    }
}

/// Apre un indirizzo nel browser predefinito (dopo il clic dell'utente, solo http(s)).
pub fn apri_nel_browser(indirizzo: &str) {
    if crate::mockup::apribile_nel_browser(indirizzo) {
        sistema::link::apri_nel_browser(indirizzo);
    }
}
