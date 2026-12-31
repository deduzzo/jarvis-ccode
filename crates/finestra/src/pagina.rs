//! Una pagina web aperta da un link: sopra il mosaico, oppure staccata in una finestra di Jarvis
//! CCode legata a quella principale (la segue, le resta davanti e si chiude con lei).
//! Le pagine di accesso vanno invece nel browser di sistema (vedi `apri_link`), e da qui ci si passa
//! con «Apri nel browser».

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, FocusHandle, KeyDownEvent, MouseButton, Role, TitlebarOptions, WeakEntity, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};

use crate::sovrapposta::Sopra;
use crate::vista_web::VistaWeb;
use crate::{ChiudiSessione, Esci, Finestra, Suggerimento, richieste::accorciato, scorciatoie};

pub struct Pagina {
    /// L'indirizzo del link.
    aperta: String,
    /// Quello della pagina in vista, dopo le navigazioni.
    corrente: String,
    vista: Option<VistaWeb>,
    preparata: bool,
    nota: Option<String>,
}

impl Pagina {
    pub fn nuova(indirizzo: String) -> Self {
        Pagina { corrente: indirizzo.clone(), aperta: indirizzo, vista: None, preparata: false, nota: None }
    }

    /// L'indirizzo mostrato all'utente: sempre quello vero della pagina.
    pub fn indirizzo(&self) -> &str {
        &self.corrente
    }

    /// Crea la vista web, una volta sola. Dove non c'è resta la spiegazione.
    fn prepara<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<V>) {
        if std::mem::replace(&mut self.preparata, true) {
            return;
        }
        self.vista = VistaWeb::pagina(window, cx);
        if let Some(v) = &self.vista {
            // ⌘W e ⌘Q restano di Jarvis CCode anche con la tastiera nella pagina; Esc no: serve
            // alle pagine, e arriva qui solo se non lo usano.
            v.riserva::<ChiudiSessione>();
            v.riserva::<Esci>();
            v.mostra(&self.aperta, Default::default());
        }
    }

    /// Rilegge dalla vista l'indirizzo e gli errori. `true` se è cambiato qualcosa.
    fn aggiorna(&mut self) -> bool {
        let Some(v) = &self.vista else { return false };
        let mut cambiata = false;
        let ora = v.indirizzo();
        if !ora.is_empty() && ora != "about:blank" && ora != self.corrente {
            self.corrente = ora;
            self.nota = None;
            cambiata = true;
        }
        if let Some(r) = v.rifiutato() {
            self.nota = Some(accorciato(&r, 160));
            cambiata = true;
        }
        cambiata
    }

    /// Indietro, avanti, ricarica, l'indirizzo, «Apri nel browser» e «Copia».
    fn barra(&self) -> gpui::Div {
        let comando = |nome: &'static str, testo: &'static str, spiega: &'static str, fai: fn(&VistaWeb)| {
            let v = self.vista.clone();
            bottone(nome, testo).tooltip(move |_, cx| cx.new(|_| Suggerimento(spiega.into())).into()).on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                if let Some(v) = &v {
                    fai(v);
                }
            })
        };
        let copia = self.corrente.clone();
        let url = self.corrente.clone();
        div()
            .flex()
            .items_center()
            .gap_2()
            .when(self.vista.is_some(), |d| {
                d.child(comando("pagina-indietro", "‹", "Indietro", VistaWeb::indietro))
                    .child(comando("pagina-avanti", "›", "Avanti", VistaWeb::avanti))
                    .child(comando("pagina-ricarica", "⟳", "Ricarica", VistaWeb::ricarica))
            })
            .child(
                div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().px_2().py(px(3.)).rounded_md()
                    .bg(rgb(0x0a1426)).text_color(rgb(0xc8d3e6)).child(self.corrente.clone()),
            )
            // Una pagina può portare a un accesso che qui i siti rifiutano: serve sempre un'uscita.
            .child(bottone("pagina-nel-browser", "Apri nel browser").on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                crate::vista_web::apri_nel_browser(&url);
            }))
            .child(bottone("pagina-copia", "Copia indirizzo").on_mouse_down(MouseButton::Left, move |_, _, cx| {
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(copia.clone()));
            }))
    }

    /// La pagina, con l'eventuale avviso sotto.
    fn corpo(&self) -> AnyElement {
        let nota = self.nota.clone().map(|n| div().flex_none().text_size(px(12.)).text_color(rgb(0xffc078)).child(n));
        let pagina = match &self.vista {
            Some(v) => {
                let web = v.clone();
                // Senza un menu Modifica il sistema non dà alla pagina ⌘C, ⌘V, ⌘X e ⌘A.
                div()
                    .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                        if scorciatoie::comando(&ev.keystroke.modifiers) && web.modifica(&ev.keystroke.key.to_ascii_lowercase()) {
                            cx.stop_propagation();
                        }
                    })
                    .size_full()
                    .child(v.elemento())
                    .into_any_element()
            }
            None => {
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .text_color(rgb(0xc8d3e6))
                    .child("Le pagine web dentro Jarvis CCode per ora ci sono solo su macOS.")
                    .into_any_element()
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex_1().min_h_0().rounded_md().overflow_hidden().child(pagina))
            .children(nota)
            .into_any_element()
    }
}

fn bottone(nome: &'static str, testo: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(nome)
        .debug_selector(move || nome.into())
        .role(Role::Button)
        .flex_none()
        .px_2()
        .py(px(3.))
        .rounded_md()
        .bg(rgb(0x1d3a63))
        .text_color(rgb(0xe8f0ff))
        .cursor_pointer()
        .child(testo)
}

/// Ogni quanto si rilegge l'indirizzo della pagina in vista.
const OGNI: Duration = Duration::from_millis(400);

impl Finestra {
    /// Apre `indirizzo` sopra il mosaico. Un editor aperto non si copre.
    pub(crate) fn apri_pagina(&mut self, indirizzo: String, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Editor { .. })) {
            self.avviso = Some(("Chiudi prima l'editor, poi apri il link.".into(), Instant::now()));
        } else if crate::mockup::apribile_nel_browser(&indirizzo) {
            let gia_aperta = matches!(self.sopra, Some(Sopra::Pagina(_)));
            self.sopra = Some(Sopra::Pagina(Pagina::nuova(indirizzo)));
            if !gia_aperta {
                self.sorveglia_pagina(cx);
            }
        }
        cx.notify();
    }

    fn sorveglia_pagina(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(OGNI).await;
                let viva = this.update(cx, |f, cx| match &mut f.sopra {
                    Some(Sopra::Pagina(p)) => {
                        if p.aggiorna() {
                            cx.notify();
                        }
                        true
                    }
                    _ => false,
                });
                if !viva.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Prima del disegno: la vista web nasce qui, dove c'è la finestra.
    pub(crate) fn prepara_pagina(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Sopra::Pagina(p)) = &mut self.sopra {
            p.prepara(window, cx);
        }
    }

    /// Il contenuto del riquadro sopra il mosaico: barra, «Stacca» e pagina.
    pub(crate) fn corpo_pagina(p: &Pagina, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(p.barra().children(p.vista.is_some().then(|| {
                bottone("pagina-stacca", "Stacca")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Sposta la pagina in una finestra di Jarvis CCode, legata a questa".into())).into())
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.stacca_pagina(window, cx);
                    }))
            })))
            .child(p.corpo())
            .into_any_element()
    }

    /// La pagina passa in una finestra sua. L'accesso ai siti è condiviso: si resta collegati.
    fn stacca_pagina(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sopra::Pagina(p)) = &self.sopra else { return };
        let indirizzo = p.corrente.clone();
        self.sopra = None;
        self.rifocalizza = true;
        let principale = (cx.weak_entity(), window.window_handle());
        let genitore = crate::livello::Genitore::di(window);
        let bounds = Bounds::centered(window.display(cx).map(|d| d.id()), size(px(1100.), px(800.)), cx);
        let apertura = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(420.), px(300.))),
                titlebar: Some(TitlebarOptions { title: Some(titolo(&indirizzo).into()), ..Default::default() }),
                ..Default::default()
            },
            move |window, cx| {
                if let Some(g) = genitore {
                    g.adotta(window);
                }
                cx.new(|cx| Staccata::nuova(indirizzo, principale, window, cx))
            },
        );
        cx.spawn(async move |this, cx| {
            if let Err(e) = apertura.await {
                let _ = this.update(cx, |f, cx| {
                    f.avviso = Some((format!("Impossibile aprire la finestra della pagina ({e})"), Instant::now()));
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
}

fn titolo(indirizzo: &str) -> String {
    format!("{} · Jarvis CCode", crate::mockup::host_esterno(indirizzo).unwrap_or_else(|| "Pagina".into()))
}

/// La finestra di una pagina staccata.
struct Staccata {
    pagina: Pagina,
    fuoco: FocusHandle,
    principale: (WeakEntity<Finestra>, gpui::AnyWindowHandle),
}

impl Staccata {
    fn nuova(indirizzo: String, principale: (WeakEntity<Finestra>, gpui::AnyWindowHandle), window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fuoco = cx.focus_handle();
        fuoco.focus(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(OGNI).await;
                let viva = this.update_in(cx, |s: &mut Self, window, cx| {
                    if s.pagina.aggiorna() {
                        window.set_window_title(&titolo(&s.pagina.corrente));
                        cx.notify();
                    }
                });
                if viva.is_err() {
                    break;
                }
            }
        })
        .detach();
        Staccata { pagina: Pagina::nuova(indirizzo), fuoco, principale }
    }

    fn esci(&self, cx: &mut App) {
        let (finestra, handle) = self.principale.clone();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                window.activate_window();
                let _ = finestra.update(cx, |f, cx| f.esci(window, cx));
            });
        });
    }
}

impl Render for Staccata {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.pagina.prepara(window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .bg(rgb(0x0d1a2e))
            .text_color(rgb(0xe8f0ff))
            .text_size(px(13.))
            .font_family(".SystemUIFont")
            .track_focus(&self.fuoco)
            .on_action(|_: &ChiudiSessione, window, _| window.remove_window())
            .on_action(cx.listener(|s, _: &Esci, _, cx| s.esci(cx)))
            .child(self.pagina.barra())
            .child(self.pagina.corpo())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_titolo_dice_il_sito() {
        assert_eq!(titolo("https://claude.ai/artifact/X"), "claude.ai · Jarvis CCode");
        assert_eq!(titolo("http://localhost:3000/a"), "localhost:3000 · Jarvis CCode");
    }
}
