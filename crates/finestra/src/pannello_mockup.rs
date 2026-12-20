//! Il pannello del mockup: sopra il mosaico, con le varianti, le misure, la pagina e la
//! risposta. Esc o un clic fuori lo chiudono senza rispondere: il mockup resta «da vedere».

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, Window, div, prelude::*, px, rgb,
    rgba,
};
use protocollo::{EsitoMockup, InfoMockup, Richiesta};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::mockup::{Misura, Scelta};
use crate::{Chiudi, Finestra, mosaico_vista::CALDO, richieste::accorciato, vista_web};

const TEAL: u32 = 0x5ee0d0;

/// La pagina in vista dev'essere proprio quella scelta nel pannello o nel confronto.
#[cfg(any(target_os = "macos", test))]
fn puo_fotografare(info: &InfoMockup, esito: &EsitoMockup, caricata: bool, indirizzo: &str) -> bool {
    let scelta = match esito {
        EsitoMockup::Approvato { variante } | EsitoMockup::Modifica { variante, .. } => variante,
        EsitoMockup::Rimandato => return false,
    };
    // WebKit aggiunge la barra finale a un indirizzo senza percorso («http://localhost:5173»).
    let uguale = |a: &str, b: &str| a.trim_end_matches('/') == b.trim_end_matches('/');
    caricata && info.varianti.iter().any(|v| &v.nome == scelta && uguale(&v.url, indirizzo))
}

impl Finestra {
    /// Mostra il mockup `n` nel pannello.
    pub(crate) fn apri_mockup(&mut self, n: u64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.mockup.apri(n, Instant::now()) {
            return;
        }
        self.ricerca = None;
        self.da_fare_aperto = false;
        self.rifiutato = None;
        let web = self.web.get_or_insert_with(|| vista_web::VistaWeb::nuova(window, cx));
        // Esc resta di Jarvis CCode anche quando la tastiera è nella pagina.
        web.riserva::<Chiudi>();
        self.mostra_variante();
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    fn mostra_variante(&mut self) {
        let Some((m, url)) = self.mockup.pagina() else { return };
        if let Some(w) = &self.web {
            w.mostra(url, self.cartella_mockup(m.id));
        }
    }

    pub(crate) fn cartella_mockup(&self, id: u64) -> std::path::PathBuf {
        #[cfg(feature = "foto")]
        if let Some(d) = &self.prova_affianca {
            return d.path().to_owned();
        }
        self.tessera(id).map(|t| t.info.cartella.clone()).unwrap_or_default()
    }

    pub(crate) fn chiudi_mockup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mockup.chiudi();
        self.web = None;
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn rispondi_mockup(&mut self, scelta: Scelta, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((info, esito)) = self.mockup.rispondi(scelta, Instant::now()) {
            let web = match scelta {
                Scelta::ApprovaColonna(i) => self.confronto.as_ref().and_then(|c| c.vista(i)),
                _ => self.web.as_ref(),
            };
            let foto = self.foto_mockup(&info, &esito, web);
            self.coll.manda(Richiesta::RispondiMockup { mockup: info.mockup, esito, foto });
            self.confronto = None;
            self.web = None;
            self.fuoco.focus(window, cx);
        }
        cx.notify();
    }

    fn nome_sessione_mockup(&self, id: u64) -> String {
        self.tessera(id).map_or_else(|| format!("s{id:02}"), |t| t.info.nome.clone())
    }

    /// Salva la scheda e chiede la foto prima di togliere la vista web.
    fn foto_mockup(&self, info: &InfoMockup, esito: &EsitoMockup, web: Option<&vista_web::VistaWeb>) -> Option<String> {
        let ora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let nome = self.nome_sessione_mockup(info.id);
        let mockup = info.mockup;
        let percorso = match crate::foto_mockup::prepara(&crate::dati(), info, &nome, esito, ora) {
            Ok(percorso) => percorso?,
            Err(e) => {
                protocollo::guaio!("mockup {mockup}: scheda non salvata: {e}");
                return None;
            }
        };
        let Some(web) = web else {
            protocollo::guaio!("mockup {mockup}: vista web assente, resta la scheda");
            return None;
        };
        #[cfg(target_os = "macos")]
        if !puo_fotografare(info, esito, web.caricata(), &web.indirizzo()) {
            protocollo::guaio!("mockup {mockup}: variante scelta non ancora caricata o pagina diversa, resta la scheda");
            return None;
        }
        let foto = percorso.file_name()?.to_str()?.to_owned();
        web.fotografa(percorso, move |ok| {
            if cfg!(target_os = "macos") && !ok {
                protocollo::guaio!("mockup {mockup}: foto non riuscita, resta la scheda");
            }
        });
        cfg!(target_os = "macos").then_some(foto)
    }

    /// Tasti con il pannello aperto: vanno al commento se lo si sta scrivendo, altrimenti a
    /// nessuno (mai al terminale che sta sotto).
    pub(crate) fn tasto_mockup(&mut self, tasto: &str, cmd: bool, cx: &mut Context<Self>) {
        let Some(v) = self.mockup.in_vista.as_mut() else { return };
        if !v.scrivendo {
            return;
        }
        match (tasto, cmd) {
            ("v", true) => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    v.commento.inserisci(&t);
                }
            }
            (_, true) => {}
            ("backspace", _) => v.commento.cancella_indietro(),
            ("left", _) => v.commento.sinistra(),
            ("right", _) => v.commento.destra(),
            ("enter", _) => v.commento.inserisci("\n"),
            _ => {}
        }
        cx.notify();
    }

    /// Il segno nella tessera di una sessione con un mockup che aspetta.
    pub(crate) fn segno_mockup(mockup: &crate::mockup::MockupVista, id: u64, cx: &mut Context<Self>) -> Option<AnyElement> {
        let n = mockup.della(id)?.mockup;
        let in_vista = mockup.in_vista.as_ref().is_some_and(|v| v.mockup == n);
        Some(
            div()
                .flex_none()
                .px_1()
                .rounded_sm()
                .bg(rgb(0x3a2c18))
                .text_color(rgb(CALDO))
                .cursor_pointer()
                .child(if in_vista { "◆ mockup in vista" } else { "◆ mockup da vedere" })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.apri_mockup(n, window, cx);
                    }),
                )
                .into_any_element(),
        )
    }

    /// Il pannello, se c'è un mockup in vista.
    pub(crate) fn vista_mockup(&mut self, vw: f32, vh: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(r) = self.web.as_ref().and_then(|web| web.rifiutato()) {
            self.rifiutato = Some(r);
        }
        let v = self.mockup.in_vista.as_ref()?;
        let (info, _) = self.mockup.pagina()?;
        let (n, variante, misura, scrivendo) = (v.mockup, v.variante, v.misura, v.scrivendo);
        let commento = v.commento.clone();
        let nome = self.nome_sessione_mockup(info.id);
        let domanda = info.domanda.clone();
        let varianti: Vec<String> = info.varianti.iter().map(|x| x.nome.clone()).collect();
        let url = info.varianti.get(variante).map(|x| x.url.clone()).unwrap_or_default();

        let (x0, y0) = ((vw * 0.04).max(12.), (vh * 0.05).max(12.));
        let (w, h) = (vw - 2. * x0, vh - 2. * y0);
        let interno = w - 32.;
        let larga = misura.larghezza(interno);

        let pillola = |attiva: bool| {
            div()
                .px_2()
                .py(px(3.))
                .rounded_md()
                .border_1()
                .border_color(rgb(if attiva { TEAL } else { 0x294366 }))
                .bg(rgb(if attiva { 0x1d3a63 } else { 0x13223a }))
                .text_color(rgb(if attiva { 0xe8f0ff } else { 0x9fb0c8 }))
                .cursor_pointer()
        };
        let schede: Vec<_> = varianti.iter().enumerate().map(|(i, nome)| {
            pillola(i == variante).child(nome.clone()).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(v) = this.mockup.in_vista.as_mut() {
                        v.variante = i;
                    }
                    this.rifiutato = None;
                    this.mostra_variante();
                    cx.notify();
                }),
            )
        }).collect();
        let affianca = (varianti.len() >= 2).then(|| {
            pillola(false)
                .id("affianca")
                .role(gpui::Role::Button)
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEAL))
                .hover(|d| d.border_color(rgb(TEAL)))
                .child("Affianca")
                .on_click(cx.listener(|this, _, window, cx| this.affianca_mockup(window, cx)))
        });
        let misure = Misura::TUTTE.into_iter().map(|m| {
            pillola(m == misura).child(m.nome()).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(v) = this.mockup.in_vista.as_mut() {
                        v.misura = m;
                    }
                    cx.notify();
                }),
            )
        });
        let pagina = self.web.as_ref().map(|w| w.elemento()).unwrap_or_else(|| div().into_any_element());

        let campo_testo = if commento.testo.is_empty() && !scrivendo {
            div().text_color(rgb(0x6f7f99)).child("Che cosa cambiare? Scrivilo qui per chiedere una modifica.")
        } else if scrivendo {
            let (prima, dopo) = commento.testo.split_at(commento.cursore);
            div().child(format!("{prima}▏{dopo}"))
        } else {
            div().child(commento.testo.clone())
        };
        let campo = div()
            .flex_1()
            .min_w(px(0.))
            .max_h(px(96.))
            .overflow_hidden()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(0x0a1426))
            .border_1()
            .border_color(rgb(if scrivendo { TEAL } else { 0x294366 }))
            .cursor_text()
            .child(campo_testo)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(v) = this.mockup.in_vista.as_mut() {
                        v.scrivendo = true;
                    }
                    this.fuoco.focus(window, cx);
                    cx.notify();
                }),
            );
        let ha_commento = !commento.testo.trim().is_empty();
        let bottone = |testo: String, sfondo: u32, attivo: bool, scelta: Scelta| {
            div()
                .flex_none()
                .px_3()
                .py_1()
                .rounded_md()
                .bg(rgb(sfondo))
                .text_color(rgb(0xe8f0ff))
                .font_weight(FontWeight::SEMIBOLD)
                .when(!attivo, |d| d.opacity(0.4))
                .cursor_pointer()
                .child(testo)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.rispondi_mockup(scelta, window, cx);
                    }),
                )
        };
        let nome_variante = varianti.get(variante).cloned().unwrap_or_default();

        let pannello = div()
            .absolute()
            .left(px(x0))
            .top(px(y0))
            .w(px(w))
            .h(px(h))
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded_lg()
            .bg(rgb(0x0f1c33))
            .border_1()
            .border_color(rgb(0x5a4220))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .text_color(rgb(0xe8f0ff))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.stop_propagation()))
            // Testa: di chi è, che cosa chiede, come si chiude.
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(div().flex_none().text_color(rgb(CALDO)).text_size(px(16.)).child("◆"))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(format!("Mockup di {nome}")))
                            .child(div().text_color(rgb(0xc8d3e6)).child(domanda)),
                    )
                    .child(div().flex_none().text_color(rgb(0x6f7f99)).child("Esc chiude senza rispondere"))
                    .child(div().flex_none().px_2().rounded_sm().cursor_pointer().text_color(rgb(0x9fb0c8)).child("✕").on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.chiudi_mockup(window, cx);
                        }),
                    )),
            )
            // Varianti a sinistra, misure a destra.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex().flex_wrap().gap_2().min_w_0().children(schede))
                    .children(affianca)
                    .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_color(rgb(0x6f7f99)).child(accorciato(&url, 80)))
                    .children(misure),
            )
            // La pagina, alla misura scelta.
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .justify_center()
                    .rounded_md()
                    .bg(rgb(0x0a1426))
                    .child(div().w(px(larga)).h_full().rounded_md().overflow_hidden().child(pagina)),
            )
            .children(self.rifiutato.clone().map(|r| {
                // L'host si mostra sempre intero: è quello che il browser aprirà.
                let host = crate::mockup::host_esterno(&r);
                let testo = match &host {
                    Some(h) => format!("Bloccato un link a {h} (qui solo pagine locali)"),
                    None => format!("Bloccato: {} (qui solo pagine locali)", accorciato(&r, 90)),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_color(rgb(0xff8f8f)).child(testo))
                    .children(host.map(|h| {
                        div()
                            .flex_none()
                            .px_2()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(0x294366))
                            .cursor_pointer()
                            .child(format!("Apri {h} nel browser"))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    vista_web::apri_nel_browser(&r);
                                    this.rifiutato = None;
                                    cx.notify();
                                }),
                            )
                    }))
            }))
            // La risposta.
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(campo)
                    .child(bottone("Chiedi modifica".into(), 0x5a4220, ha_commento, Scelta::Modifica))
                    .child(bottone("Rimanda".into(), 0x2a3346, true, Scelta::Rimanda))
                    .child(bottone(format!("Approva «{}»", accorciato(&nome_variante, 24)), 0x1f5f57, true, Scelta::Approva)),
            )
            .with_animation(("mockup", n), Animation::new(Duration::from_millis(160)), |d, t| d.opacity(0.4 + 0.6 * t));

        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(rgba(0x050b16c0))
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let (x, y) = (f32::from(ev.position.x), f32::from(ev.position.y));
                        // Un clic fuori dal pannello lo chiude; dentro (anche sulla pagina) no.
                        if x < x0 || x > x0 + w || y < y0 || y > y0 + h {
                            this.chiudi_mockup(window, cx);
                        }
                    }),
                )
                .child(pannello)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::Variante;

    #[test]
    fn foto_solo_della_variante_scelta_a_caricamento_finito() {
        let a = "http://localhost:5173/?tema=chiaro";
        let b = "http://localhost:5173/?tema=scuro";
        let info = InfoMockup {
            mockup: 1,
            id: 2,
            domanda: "Quale tema?".into(),
            varianti: vec![Variante { nome: "A".into(), url: a.into() }, Variante { nome: "B".into(), url: b.into() }],
        };
        for esito in [
            EsitoMockup::Approvato { variante: "B".into() },
            EsitoMockup::Modifica { variante: "B".into(), commento: "Più contrasto".into() },
        ] {
            assert!(!puo_fotografare(&info, &esito, false, b));
            assert!(!puo_fotografare(&info, &esito, true, a));
            assert!(puo_fotografare(&info, &esito, true, b));
        }
        assert!(!puo_fotografare(&info, &EsitoMockup::Rimandato, true, a));
        let senza_percorso = InfoMockup { varianti: vec![Variante { nome: "C".into(), url: "http://localhost:5173".into() }], ..info };
        assert!(puo_fotografare(&senza_percorso, &EsitoMockup::Approvato { variante: "C".into() }, true, "http://localhost:5173/"));
    }
}
