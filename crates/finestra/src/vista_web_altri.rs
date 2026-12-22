//! La vista web dei mockup su Linux e Windows. Dentro la finestra per ora non c'è (su macOS è
//! WKWebView): il pannello lo dice, mostra dove si trova la pagina e «Apri nel browser» la apre
//! nel browser predefinito, solo se è locale (`localhost` o un file `.html`/`.htm`/`.svg` della
//! cartella della sessione). Le varianti, le misure e la risposta funzionano come sul Mac.
//!
//! Perché non `wry`, come dice la spec: GPUI su Linux disegna direttamente su X11/Wayland, mentre
//! WebKitGTK vuole una finestra GTK e il suo ciclo di eventi, che GPUI non ha; sotto Wayland una
//! vista figlia non si può proprio agganciare. Su Windows WebView2 come figlia dell'HWND di GPUI
//! sarebbe possibile, ma non si può provare senza un PC Windows: resta il prossimo passo.

use std::cell::RefCell;
use std::path::PathBuf;

use gpui::{AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, Window, div, rgb};

#[derive(Clone)]
pub struct VistaWeb {
    indirizzo: RefCell<Option<String>>,
    cartella: RefCell<PathBuf>,
}

impl VistaWeb {
    /// La vista non carica niente e quindi non rifiuta indirizzi.
    pub fn rifiutato(&self) -> Option<String> {
        None
    }

    pub fn nuova<V: 'static>(_window: &mut Window, _cx: &mut gpui::Context<V>) -> Self {
        VistaWeb { indirizzo: RefCell::new(None), cartella: RefCell::new(PathBuf::new()) }
    }

    /// Fuori dal Mac una pagina di un link non si può mostrare nella finestra.
    pub fn pagina<V: 'static>(_window: &mut Window, _cx: &mut gpui::Context<V>) -> Option<Self> {
        None
    }

    /// L'indirizzo da aprire nel browser.
    pub fn indirizzo(&self) -> String {
        self.indirizzo.borrow().clone().unwrap_or_default()
    }

    pub fn indietro(&self) {}

    pub fn avanti(&self) {}

    pub fn ricarica(&self) {}

    pub fn modifica(&self, _tasto: &str) -> bool {
        false
    }

    /// Nessuna vista nativa che prenda la tastiera: niente da riservare.
    pub fn riserva<A: gpui::Action>(&self) {}

    /// Senza anteprima incorporata resta solo la scheda.
    pub fn fotografa(&self, _percorso: PathBuf, fatto: impl FnOnce(bool) + 'static) {
        fatto(false);
    }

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
            .child(div().text_color(rgb(0x5ee0d0)).child(dove.clone()))
            .child(
                div()
                    .mt_2()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x1f5f57))
                    .text_color(rgb(0xd8fff6))
                    .cursor_pointer()
                    .child("Apri nel browser")
                    .on_mouse_down(MouseButton::Left, {
                        let cartella = self.cartella.borrow().clone();
                        move |_, _, cx| {
                            if !apri_pagina(&dove, &cartella) {
                                protocollo::guaio!("mockup: pagina non apribile nel browser");
                            }
                            cx.stop_propagation();
                        }
                    }),
            )
            .into_any_element()
    }

    /// Si ricorda solo l'indirizzo, per mostrarlo.
    pub fn mostra(&self, indirizzo: &str, cartella: PathBuf) {
        *self.indirizzo.borrow_mut() = Some(indirizzo.to_string());
        *self.cartella.borrow_mut() = cartella;
    }
}

/// La pagina del mockup nel browser: solo se è locale, con le stesse regole della vista web del Mac.
fn apri_pagina(indirizzo: &str, cartella: &std::path::Path) -> bool {
    match pagina_da_aprire(indirizzo, cartella) {
        Some(Pagina::Rete(u)) => sistema::link::apri_nel_browser(&u),
        Some(Pagina::File(f)) => sistema::link::apri_pagina_locale(&f),
        None => false,
    }
}

#[derive(Debug, PartialEq)]
enum Pagina {
    Rete(String),
    File(PathBuf),
}

fn pagina_da_aprire(indirizzo: &str, cartella: &std::path::Path) -> Option<Pagina> {
    if indirizzo.starts_with("file://") {
        let f = protocollo::file_locale(indirizzo, cartella).ok()?;
        return sistema::link::pagina_locale_apribile(&f).then_some(Pagina::File(f));
    }
    (protocollo::indirizzo_locale(indirizzo, cartella).is_ok() && sistema::link::apribile(indirizzo)).then(|| Pagina::Rete(indirizzo.to_string()))
}

/// Apre un indirizzo nel browser predefinito (dopo il clic dell'utente, solo http(s)).
pub fn apri_nel_browser(indirizzo: &str) {
    if crate::mockup::apribile_nel_browser(indirizzo) {
        sistema::link::apri_nel_browser(indirizzo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mockup_senza_anteprima_non_produce_foto() {
        let d = tempfile::tempdir().unwrap();
        let web = VistaWeb { indirizzo: RefCell::default(), cartella: RefCell::default() };
        let (tx, rx) = std::sync::mpsc::channel();
        web.fotografa(d.path().join("prova.png"), move |ok| tx.send(ok).unwrap());
        assert_eq!(rx.try_recv(), Ok(false));
        assert!(!d.path().join("prova.png").exists());
    }

    #[test]
    fn solo_pagine_della_sessione() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("progetto");
        std::fs::create_dir_all(c.join("ui")).unwrap();
        std::fs::write(c.join("ui/a b.html"), "x").unwrap();
        std::fs::write(c.join("ui/x.sh"), "x").unwrap();
        std::fs::write(d.path().join("fuori.html"), "x").unwrap();
        let url = |p: &std::path::Path| format!("file://{}", p.display().to_string().replace(' ', "%20"));
        assert_eq!(pagina_da_aprire(&url(&c.join("ui/a b.html")), &c), Some(Pagina::File(c.join("ui/a b.html").canonicalize().unwrap())));
        assert_eq!(pagina_da_aprire("http://localhost:5173/", &c), Some(Pagina::Rete("http://localhost:5173/".into())));
        for no in [url(&c.join("ui/x.sh")), url(&d.path().join("fuori.html")), url(&c.join("ui/../../fuori.html")), "https://esempio.it/".into(), "file:///etc/passwd".into()] {
            assert_eq!(pagina_da_aprire(&no, &c), None, "{no}");
        }
    }
}
