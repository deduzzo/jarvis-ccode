//! Il pannello «Nuova sessione»: i profili (Claude, Codex, quelli salvati dal coordinatore) e i
//! modelli di Unsloth Studio, i caricati per primi. Si sceglie, poi la cartella (se non è già
//! decisa, come per un progetto nuovo), e la sessione parte. La stella sceglie il profilo delle
//! sessioni nuove (⌘N).

use std::path::PathBuf;

use gpui::{AnyElement, App, Context, Entity, Focusable as _, FontWeight, MouseButton, Subscription, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputEvent, InputState};
use protocollo::{ModelloLocale, ProfiloInfo, Richiesta};

use crate::{Finestra, impostazioni};

/// Il colore delle sessioni locali, nel pannello e nelle tessere.
pub const COLORE_LOCALE: u32 = 0xb69cff;

/// Quello che vale con il campo dell'indirizzo vuoto.
pub const INDIRIZZO_DI_SERIE: &str = "127.0.0.1:8888 (di serie)";

/// `host:porta` di questo Mac, con o senza `http://`: il custode non manda la chiave altrove.
pub fn indirizzo_locale(s: &str) -> bool {
    let s = s.trim().trim_start_matches("http://").trim_end_matches('/');
    s.rsplit_once(':').is_some_and(|(h, p)| matches!(h, "127.0.0.1" | "localhost" | "[::1]") && p.parse::<u16>().is_ok_and(|p| p > 0))
}

#[derive(Default)]
pub struct LocaliVista {
    pub profili: Vec<ProfiloInfo>,
    pub predefinito: String,
    pub modelli: Vec<ModelloLocale>,
    pub errore: Option<String>,
    pub caricando: bool,
    /// La cartella già decisa (un progetto appena creato): non si chiede.
    pub cartella: Option<PathBuf>,
    /// I campi di Unsloth Studio (indirizzo e variabili), creati al primo disegno: serve la finestra.
    pub campi: Option<CampiUnsloth>,
}

pub struct CampiUnsloth {
    pub indirizzo: Entity<InputState>,
    pub variabili: Entity<InputState>,
    _iscrizioni: [Subscription; 2],
}

impl LocaliVista {
    /// Un campo di Unsloth ha il fuoco: i tasti sono suoi.
    pub fn scrive(&self, window: &Window, cx: &App) -> bool {
        self.campi.as_ref().is_some_and(|c| [&c.indirizzo, &c.variabili].into_iter().any(|s| s.read(cx).focus_handle(cx).is_focused(window)))
    }
}

impl Finestra {
    pub(crate) fn apri_locali(&mut self, cx: &mut Context<Self>) {
        self.apri_locali_in(None, cx);
    }

    /// Il pannello con la cartella già decisa: scelto il profilo, la sessione parte lì.
    pub(crate) fn apri_locali_in(&mut self, cartella: Option<PathBuf>, cx: &mut Context<Self>) {
        self.locali = Some(LocaliVista { caricando: true, cartella, ..Default::default() });
        self.coll.manda(Richiesta::ModelliLocali);
        cx.notify();
    }

    /// Crea i campi di Unsloth alla prima apertura del pannello: Invio salva e manda al custode.
    pub(crate) fn campi_locali(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.locali.as_ref().is_none_or(|p| p.campi.is_some()) {
            return;
        }
        let (ind, var) = (self.imp.unsloth_indirizzo.clone(), impostazioni::scrivi_variabili(&self.imp.unsloth_variabili));
        let indirizzo = cx.new(|cx| InputState::new(window, cx).placeholder(crate::locali_vista::INDIRIZZO_DI_SERIE).default_value(ind));
        let variabili = cx.new(|cx| InputState::new(window, cx).placeholder("NOME=valore NOME2=valore").default_value(var));
        let i1 = cx.subscribe_in(&indirizzo, window, |this: &mut Finestra, stato, e: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = e {
                let testo = stato.read(cx).value().trim().to_string();
                this.salva_unsloth(Some(testo), None, cx);
            }
        });
        let i2 = cx.subscribe_in(&variabili, window, |this: &mut Finestra, stato, e: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = e {
                let testo = stato.read(cx).value().to_string();
                this.salva_unsloth(None, Some(testo), cx);
            }
        });
        if let Some(p) = self.locali.as_mut() {
            p.campi = Some(CampiUnsloth { indirizzo, variabili, _iscrizioni: [i1, i2] });
        }
    }

    /// Salva indirizzo o variabili di Unsloth, li manda al custode e lo dice nella fascia.
    fn salva_unsloth(&mut self, indirizzo: Option<String>, variabili: Option<String>, cx: &mut Context<Self>) {
        let detto = if let Some(i) = indirizzo {
            if !i.is_empty() && !indirizzo_locale(&i) {
                self.avviso = Some((format!("«{i}» non è un indirizzo di questo Mac (per esempio 127.0.0.1:8888): non salvato"), std::time::Instant::now()));
                cx.notify();
                return;
            }
            self.imp.unsloth_indirizzo = i.trim_start_matches("http://").trim_end_matches('/').to_string();
            format!("Indirizzo di Unsloth Studio: {}", if self.imp.unsloth_indirizzo.is_empty() { INDIRIZZO_DI_SERIE } else { &self.imp.unsloth_indirizzo })
        } else {
            match impostazioni::analizza_variabili(&variabili.unwrap_or_default()) {
                Ok(v) => {
                    let n = v.len();
                    self.imp.unsloth_variabili = v;
                    format!("Variabili delle sessioni locali: {n}")
                }
                Err(e) => {
                    self.avviso = Some((format!("Variabili non salvate: {e}"), std::time::Instant::now()));
                    cx.notify();
                    return;
                }
            }
        };
        if let Err(e) = self.imp.salva(&impostazioni::percorso()) {
            protocollo::guaio!("impostazioni non salvate: {e}");
        }
        self.coll.manda(self.imp.impostazioni_locali());
        // L'elenco dei modelli si richiede: con l'indirizzo nuovo può cambiare.
        self.coll.manda(Richiesta::ModelliLocali);
        if let Some(p) = self.locali.as_mut() {
            p.caricando = true;
        }
        self.avviso = Some((format!("{detto}. Vale per le sessioni locali che apri da ora."), std::time::Instant::now()));
        cx.notify();
    }

    pub(crate) fn modelli_arrivati(&mut self, modelli: Vec<ModelloLocale>, errore: Option<String>, profili: Vec<ProfiloInfo>, predefinito: String) {
        if let Some(p) = self.locali.as_mut() {
            (p.modelli, p.errore, p.caricando, p.profili, p.predefinito) = (modelli, errore, false, profili, predefinito);
        }
    }

    /// Scelto il profilo: la cartella, poi `ApriProfilo` al custode.
    fn avvia_profilo(&mut self, profilo: String, cx: &mut Context<Self>) {
        if let Some(cartella) = self.locali.take().and_then(|p| p.cartella) {
            self.chiedi_apertura(Richiesta::ApriProfilo { cartella, profilo });
            cx.notify();
            return;
        }
        let scelta = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(format!("Apri qui una sessione {profilo}").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut cartelle))) = scelta.await
                && let Some(cartella) = cartelle.pop()
            {
                let _ = this.update(cx, |this, cx| {
                    this.chiedi_apertura(Richiesta::ApriProfilo { cartella, profilo });
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Scelto il modello: la cartella, poi `ApriLocale` al custode.
    fn avvia_locale(&mut self, modello: String, cx: &mut Context<Self>) {
        if let Some(cartella) = self.locali.take().and_then(|p| p.cartella) {
            self.chiedi_apertura(Richiesta::ApriLocale { cartella, modello, compito: None });
            self.avviso = Some(("Carico il modello ottimizzato e apro la sessione locale: la prima volta ci vuole un po'.".into(), std::time::Instant::now()));
            cx.notify();
            return;
        }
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
                    this.chiedi_apertura(Richiesta::ApriLocale { cartella, modello, compito: None });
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
        // Con la cartella già decisa si parte subito: niente puntini.
        let avvia = if p.cartella.is_some() { "Avvia" } else { "Avvia…" };
        let w = (vw * 0.55).clamp(420., 760.);
        let titolo = |t: &'static str| div().px_3().pt_2().pb_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0x9fb3d1)).child(t).into_any_element();
        let mut profili: Vec<AnyElement> = vec![titolo("Profili")];
        for pr in &p.profili {
            let (nome, nome2) = (pr.nome.clone(), pr.nome.clone());
            let predefinito = pr.nome.eq_ignore_ascii_case(&p.predefinito);
            let colore = match pr.tipo.as_str() {
                "codex" => crate::mosaico_vista::COLORE_CODEX,
                "goose" => crate::mosaico_vista::COLORE_GOOSE,
                "claude" => 0xe0a07a,
                _ => COLORE_LOCALE,
            };
            profili.push(
                div()
                    .px_3()
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(
                        div()
                            .flex_none()
                            .w(px(16.))
                            .cursor_pointer()
                            .text_color(rgb(if predefinito { 0xffd479 } else { 0x4b5568 }))
                            .child(if predefinito { "★" } else { "☆" })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.coll.manda(Richiesta::ProfiloPredefinito { nome: nome2.clone() });
                                    if let Some(p) = this.locali.as_mut() {
                                        p.predefinito = nome2.clone();
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(div().flex_none().w(px(10.)).text_color(rgb(colore)).child("●"))
                    .child(div().flex_none().child(pr.nome.clone()))
                    .child(div().flex_1().min_w(px(0.)).overflow_hidden().text_color(rgb(0x7f8ea8)).child(pr.descrizione.clone()))
                    .child(
                        div().flex_none().px_2().py(px(2.)).rounded_md().bg(rgb(0x3b2f6e)).text_color(rgb(0xe8e0ff)).cursor_pointer().child(avvia).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.avvia_profilo(nome.clone(), cx);
                            }),
                        ),
                    )
                    .into_any_element(),
            );
        }
        profili.push(titolo("Modelli di Unsloth Studio"));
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
                    .child(div().flex_none().px_2().py(px(2.)).rounded_md().bg(rgb(0x3b2f6e)).text_color(rgb(0xe8e0ff)).child(avvia))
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
            Some("Chiedo profili e modelli…".to_string())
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
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(match &p.cartella {
                            Some(c) => format!("Nuova sessione in {}", c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                            None => "Nuova sessione".to_string(),
                        }))
                        .child(div().text_color(rgb(0x9fb0c8)).cursor_pointer().child("✕").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.locali = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )),
                )
                .children(p.cartella.as_ref().map(|c| {
                    div().px_3().pb_1().text_size(px(12.)).text_color(rgb(0x7fd8a8)).child(format!(
                        "Cartella creata: {}. Scegli il terminale: la sessione si apre lì e ci scrivi per inizializzare il progetto.",
                        c.display()
                    ))
                }))
                .child(div().px_3().pb_1().text_size(px(12.)).text_color(rgb(0x9fb3d1)).child(
                    crate::scorciatoie::etichetta("Con che cosa parte la sessione. ★ sceglie il profilo di ⌘N. I profili per un server (per esempio un'IA aziendale) li aggiunge il coordinatore: dagli indirizzo e modello. I modelli locali valgono solo per quella sessione e il coordinatore ne verifica ogni turno.").into_owned(),
                ))
                .child(div().flex_1().overflow_hidden().pb_2().children(profili).children(stato.map(|s| div().px_3().py_2().text_color(rgb(0xc8d3e6)).child(s))).children(righe))
                .children(p.campi.as_ref().map(|c| {
                    let riga = |nome: &'static str, campo: AnyElement| {
                        div().px_3().py(px(3.)).flex().items_center().gap_2().child(div().flex_none().w(px(150.)).text_color(rgb(0x9fb3d1)).child(nome)).child(div().flex_1().min_w(px(0.)).child(campo))
                    };
                    div()
                        .border_t_1()
                        .border_color(rgb(0x24344f))
                        .pt_1()
                        .pb_2()
                        .child(titolo("Unsloth Studio"))
                        .child(riga("Indirizzo", Input::new(&c.indirizzo).into_any_element()))
                        .child(riga("Variabili in più", Input::new(&c.variabili).into_any_element()))
                        .child(div().px_3().pt_1().text_size(px(11.)).text_color(rgb(0x7f8ea8)).child(
                            "Invio salva. Solo indirizzi di questo Mac. Le variabili valgono solo per le sessioni locali; attribuzione, traffico non essenziale, cache e contesto li imposta già Jarvis CCode.",
                        ))
                }))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn indirizzo_di_unsloth_solo_locale() {
        assert!(indirizzo_locale("127.0.0.1:8888"));
        assert!(indirizzo_locale("http://localhost:9000/"));
        assert!(!indirizzo_locale("192.168.1.5:8888"));
        assert!(!indirizzo_locale("127.0.0.1"));
        assert!(!indirizzo_locale("127.0.0.1:porta"));
    }
}
