//! Il pannello «Pulizia Docker»: i residui delle sessioni chiuse, scelti uno per uno e rimossi
//! solo dopo una conferma con il conto.

use std::collections::BTreeSet;

use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px, rgb};
use protocollo::{Residuo, Richiesta, TipoResiduo};

use crate::{Finestra, mosaico_vista};

#[derive(Default)]
pub struct PuliziaVista {
    pub voci: Vec<Residuo>,
    pub scelte: BTreeSet<usize>,
    pub cache: Option<String>,
    pub errore: Option<String>,
    pub caricando: bool,
    pub conferma: bool,
    pub esiti: Vec<(Residuo, Option<String>)>,
}

fn tipo(r: &Residuo) -> &'static str {
    match r.tipo {
        TipoResiduo::Container { .. } => "container",
        TipoResiduo::Rete => "rete",
        TipoResiduo::Volume => "volume",
        TipoResiduo::Immagine => "immagine",
    }
}

impl Finestra {
    pub(crate) fn apri_pulizia(&mut self, cx: &mut Context<Self>) {
        self.pulizia = Some(PuliziaVista { caricando: true, ..Default::default() });
        self.coll.manda(Richiesta::ResiduiDocker);
        cx.notify();
    }

    pub(crate) fn residui_arrivati(&mut self, voci: Vec<Residuo>, cache: Option<String>, errore: Option<String>) {
        if let Some(p) = self.pulizia.as_mut() {
            // Le scelte valgono per le voci che ci sono ancora.
            let scelti: Vec<String> = p.scelte.iter().filter_map(|i| p.voci.get(*i)).map(|r| r.id.clone()).collect();
            p.scelte = voci.iter().enumerate().filter(|(_, r)| scelti.contains(&r.id)).map(|(i, _)| i).collect();
            (p.voci, p.cache, p.errore, p.caricando, p.conferma) = (voci, cache, errore, false, false);
        }
    }

    pub(crate) fn vista_pulizia(&self, vw: f32, vh: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pulizia.as_ref()?;
        let w = (vw * 0.6).clamp(420., 820.);
        let n = p.scelte.len();
        let volumi = p.scelte.iter().filter(|i| matches!(p.voci.get(**i).map(|r| &r.tipo), Some(TipoResiduo::Volume))).count();
        let bottone = |testo: String, colore: u32| {
            div().flex_none().px_2().py(px(3.)).rounded_md().bg(rgb(colore)).text_color(rgb(0xe8f0ff)).cursor_pointer().child(testo)
        };
        let righe: Vec<AnyElement> = p
            .voci
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let scelto = p.scelte.contains(&i);
                let nota = match r.tipo {
                    TipoResiduo::Volume => Some(("i dati si perdono", 0xff8f8f)),
                    TipoResiduo::Container { attivo: true } => Some(("in esecuzione", mosaico_vista::CALDO)),
                    _ => None,
                };
                div()
                    .px_3()
                    .py_1()
                    .flex()
                    .gap_2()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(div().flex_none().w(px(16.)).text_color(rgb(0x5ee0d0)).child(if scelto { "☑" } else { "☐" }))
                    .child(div().flex_none().w(px(70.)).text_color(rgb(0x9fb3d1)).child(tipo(r)))
                    .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(r.nome.clone()))
                    .child(div().flex_none().text_color(rgb(0x7f8ea8)).child(format!("sessione {}", r.sessione)))
                    .children(nota.map(|(t, c)| div().flex_none().text_color(rgb(c)).child(t)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(p) = this.pulizia.as_mut() {
                                if !p.scelte.remove(&i) {
                                    p.scelte.insert(i);
                                }
                                p.conferma = false;
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let falliti: Vec<AnyElement> = p
            .esiti
            .iter()
            .filter_map(|(r, e)| e.as_ref().map(|e| (r, e)))
            .map(|(r, e)| div().px_3().text_color(rgb(0xff8f8f)).child(format!("{} {}: {e}", tipo(r), r.nome)).into_any_element())
            .collect();
        let rimossi = p.esiti.iter().filter(|(_, e)| e.is_none()).count();
        let stato = if p.caricando {
            Some("Cerco i residui…".to_string())
        } else if let Some(e) = &p.errore {
            Some(format!("Docker: {e}"))
        } else if p.voci.is_empty() {
            Some("Nessun residuo: le sessioni chiuse non hanno lasciato niente.".to_string())
        } else {
            None
        };
        let piede = if p.conferma {
            let avviso = match volumi {
                0 => String::new(),
                1 => " C'è un volume: i suoi dati si perdono.".to_string(),
                n => format!(" Ci sono {n} volumi: i loro dati si perdono."),
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().text_color(rgb(mosaico_vista::CALDO)).child(format!("Rimuovere {n} risorse? Non si torna indietro.{avviso}")))
                .child(bottone("Rimuovi".into(), 0x5a2a33).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(p) = this.pulizia.as_mut() {
                            let voci: Vec<Residuo> = p.scelte.iter().filter_map(|i| p.voci.get(*i).cloned()).collect();
                            p.caricando = true;
                            p.conferma = false;
                            p.esiti.clear();
                            this.coll.manda(Richiesta::RimuoviDocker { voci });
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ))
                .child(bottone("Annulla".into(), 0x2a3346).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(p) = this.pulizia.as_mut() {
                            p.conferma = false;
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ))
        } else {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().text_color(rgb(0x7f8ea8)).child(match &p.cache {
                    Some(c) => format!("Cache di build: {c} (solo da leggere: si pulisce con docker builder prune)"),
                    None => String::new(),
                }))
                .when(n > 0 && !p.caricando, |d| {
                    d.child(bottone(format!("Rimuovi {n}…"), 0x5a2a33).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(p) = this.pulizia.as_mut() {
                                p.conferma = true;
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ))
                })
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
                .border_color(rgb(0x58769c))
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
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Pulizia Docker"))
                        .child(div().text_color(rgb(0x9fb0c8)).cursor_pointer().child("✕").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.pulizia = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )),
                )
                .child(div().px_3().pb_2().text_size(px(12.)).text_color(rgb(0x9fb3d1)).child(
                    "Risorse lasciate da sessioni chiuse (progetti Compose regia-N). Quelle delle sessioni aperte o in standby, e quelle senza etichetta, non compaiono.",
                ))
                .children(stato.map(|s| div().px_3().py_2().text_color(rgb(0xc8d3e6)).child(s)))
                .child(div().flex_1().overflow_hidden().children(righe))
                .when(rimossi > 0, |d| d.child(div().px_3().pt_1().text_color(rgb(0x7fd8a8)).child(format!("Rimosse {rimossi} risorse."))))
                .children(falliti)
                .child(div().px_3().py_2().border_t_1().border_color(rgb(0x294366)).child(piede))
                .into_any_element(),
        )
    }
}
