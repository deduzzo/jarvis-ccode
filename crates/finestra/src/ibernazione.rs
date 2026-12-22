//! Scelta all’uscita, avanzamento del custode e avvisi per le singole conversazioni.

use std::time::Instant;

use gpui::{AnyElement, ClipboardItem, Context, FontWeight, MouseButton, Role, Window, div, prelude::*, px, rgb};
use protocollo::Richiesta;

use crate::{Chiudi, Esci, Finestra, aggiornamenti, impostazioni::Uscita};

#[derive(Clone, Copy)]
pub enum Dialogo {
    Scelta { ricorda: bool },
    /// Finché il custode non ha risposto il conteggio è sconosciuto.
    /// Solo un'uscita chiesta qui è già passata dalla conferma per l'editor.
    Attesa { restano: Option<usize>, confermata: bool },
    /// Chiudere ogni sessione, senza riaprirla: prima si conferma. Con `esci`, poi si esce.
    Chiusura { esci: bool, in_corso: bool },
}

impl Finestra {
    /// Si arriva qui anche da «Salva ed esci» e «Esci senza salvare».
    pub(crate) fn esci_dopo_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // L'aggiornamento ha già avviato lo script di sostituzione che spegnerà il custode.
        if self.tessere.is_empty() || matches!(self.aggiornamento, Some(aggiornamenti::Stato::Installazione(_))) {
            cx.quit();
            return;
        }
        self.fuoco.focus(window, cx);
        window.activate_window();
        self.scegli_uscita(self.imp.uscita, cx);
    }

    fn scegli_uscita(&mut self, scelta: Uscita, cx: &mut Context<Self>) {
        if matches!(self.dialogo, Some(Dialogo::Scelta { ricorda: true })) {
            self.imp.uscita = scelta;
            self.salva_impostazioni();
        }
        match scelta {
            Uscita::Background => cx.quit(),
            Uscita::Iberna if self.collegato => {
                self.dialogo = Some(Dialogo::Attesa { restano: None, confermata: true });
                self.coll.manda(Richiesta::Iberna { subito: false });
            }
            Uscita::Chiedi | Uscita::Iberna => self.dialogo = Some(Dialogo::Scelta { ricorda: false }),
        }
        cx.notify();
    }

    /// Gli agenti ripartono con la stessa conversazione: serve dopo un aggiornamento dei programmi.
    pub(crate) fn riavvia_tutte(&mut self, cx: &mut Context<Self>) {
        self.avviso = Some(if self.collegato {
            self.coll.manda(Richiesta::RiavviaSessioni);
            ("Riavvio le sessioni…".into(), Instant::now())
        } else {
            ("Custode non raggiungibile: le sessioni non si possono riavviare.".into(), Instant::now())
        });
        cx.notify();
    }

    pub(crate) fn riavvio_avanza(&mut self, restano: usize) {
        let testo = match restano {
            0 => "Sessioni riavviate, con le stesse conversazioni.".into(),
            1 => "Riavvio: aspetto una sessione occupata, riparte appena si libera.".into(),
            n => format!("Riavvio: aspetto {n} sessioni occupate, ripartono appena si liberano."),
        };
        self.avviso = Some((testo, Instant::now()));
    }

    fn di_lavoro(&self) -> Vec<u64> {
        self.tessere.iter().filter(|t| !t.info.coordinatore).map(|t| t.info.id).collect()
    }

    pub(crate) fn chiedi_chiudi_tutte(&mut self, esci: bool, cx: &mut Context<Self>) {
        if !self.collegato || self.di_lavoro().is_empty() {
            self.avviso = Some((if self.collegato { "Nessuna sessione da chiudere." } else { "Custode non raggiungibile." }.into(), Instant::now()));
        } else {
            self.dialogo = Some(Dialogo::Chiusura { esci, in_corso: false });
        }
        cx.notify();
    }

    fn chiudi_tutte(&mut self, esci: bool, cx: &mut Context<Self>) {
        for id in self.di_lavoro() {
            self.coll.manda(Richiesta::Chiudi { id });
        }
        self.dialogo = esci.then_some(Dialogo::Chiusura { esci, in_corso: true });
        self.dopo_chiusura();
        cx.notify();
    }

    /// Uscite tutte, il custode salva uno stato senza sessioni da riaprire e si spegne.
    pub(crate) fn dopo_chiusura(&mut self) {
        if matches!(self.dialogo, Some(Dialogo::Chiusura { in_corso: true, .. })) && self.di_lavoro().is_empty() {
            self.dialogo = Some(Dialogo::Attesa { restano: None, confermata: true });
            self.coll.manda(Richiesta::Iberna { subito: false });
        }
    }

    pub(crate) fn ibernazione_fallita(&mut self, messaggio: String) {
        self.dialogo = None;
        self.avviso = Some((format!("Ibernazione non riuscita. {messaggio}"), Instant::now()));
    }

    fn annulla_uscita(&mut self, cx: &mut Context<Self>) {
        if matches!(self.dialogo, Some(Dialogo::Scelta { .. } | Dialogo::Chiusura { in_corso: false, .. })) {
            self.dialogo = None;
            cx.notify();
        }
    }

    /// Il dialogo sostituisce la vista corrente finché si decide o si aspetta.
    /// Anche un editor, una vista web o un terminale con il fuoco smettono di ricevere tasti.
    pub(crate) fn dialogo_uscita(&self, dialogo: Dialogo, cx: &Context<Self>) -> gpui::Div {
        let bottone = |id: &'static str, testo: &'static str, colore| {
            div().id(id).role(Role::Button).aria_label(testo).debug_selector(move || id.into())
                .cursor_pointer().px_3().py_2().rounded_md().bg(rgb(colore))
                .hover(|d| d.bg(rgb(0x285472))).child(testo)
        };
        let titolo = |testo: &'static str| div().font_weight(FontWeight::SEMIBOLD).text_size(px(18.)).child(testo);
        let pannello = div().id("uscita").role(Role::Dialog).aria_label("Esci da Jarvis CCode")
            .w(px(440.)).max_w_full().max_h_full().overflow_y_scroll()
            .flex().flex_col().gap_3().p_5().rounded_xl()
            .border_1().border_color(rgb(0x58769c)).bg(rgb(0x0e1a2c)).shadow_lg()
            .text_size(px(14.)).text_color(rgb(0xe8f0ff));
        let pannello = match dialogo {
            Dialogo::Scelta { ricorda } => pannello
                .child(titolo("Esci da Jarvis CCode"))
                .when(self.collegato, |d| d
                    .child("Con «Iberna» le sessioni ferme si chiudono subito. Le altre hanno fino a 60 secondi per finire il turno. Alla riapertura ritroverai le conversazioni.")
                    .child(bottone("iberna", "Iberna (consigliato)", 0x1f655b)
                        .on_click(cx.listener(|f, _, _, cx| f.scegli_uscita(Uscita::Iberna, cx)))))
                .when(!self.collegato, |d| d.child("Custode non raggiungibile. Per ibernare, attendi la riconnessione."))
                .child(bottone("background", "Lascia lavorare in background", 0x1d3a63)
                    .on_click(cx.listener(|f, _, _, cx| f.scegli_uscita(Uscita::Background, cx))))
                .when(self.collegato && !self.di_lavoro().is_empty(), |d| d.child(bottone("chiudi-tutto", "Chiudi tutto e riparti da zero…", 0x2a3346)
                    .on_click(cx.listener(|f, _, _, cx| f.chiedi_chiudi_tutte(true, cx)))))
                .child(div().flex().justify_between().items_center()
                    .child(div().id("ricorda-uscita").debug_selector(|| "ricorda-uscita".into())
                        .role(Role::CheckBox).aria_label("Ricorda la scelta")
                        .aria_toggled(if ricorda { gpui::Toggled::True } else { gpui::Toggled::False })
                        .flex().items_center().gap_2().cursor_pointer()
                        .child(div().size(px(17.)).flex().items_center().justify_center().rounded_sm()
                            .border_1().border_color(rgb(0x5ee0d0)).child(if ricorda { "✓" } else { "" }))
                        .child("Ricorda la scelta")
                        .on_click(cx.listener(move |f, _, _, cx| {
                            f.dialogo = Some(Dialogo::Scelta { ricorda: !ricorda });
                            cx.notify();
                        })))
                    .child(bottone("annulla-uscita", "Annulla", 0x2a3346)
                        .on_click(cx.listener(|f, _, _, cx| f.annulla_uscita(cx))))),
            Dialogo::Chiusura { in_corso: true, .. } => pannello
                .child(titolo("Chiudo le sessioni"))
                .child("Jarvis CCode esce appena sono chiuse tutte."),
            Dialogo::Chiusura { esci, .. } => pannello
                .child(titolo("Chiudere tutte le sessioni?"))
                .child(match self.di_lavoro().len() {
                    1 => "Si chiude una sessione, anche se sta lavorando.".to_string(),
                    n => format!("Si chiudono {n} sessioni, anche quelle al lavoro."),
                })
                .child("Non si riaprono da sole: le aprirai tu, con una conversazione nuova. Quelle di Claude Code restano sul disco e si ritrovano con «/resume». Il coordinatore e le sessioni in standby restano.")
                .child(div().flex().justify_between()
                    .child(bottone("conferma-chiudi-tutto", if esci { "Chiudi tutto ed esci" } else { "Chiudi tutto" }, 0x754028)
                        .on_click(cx.listener(move |f, _, _, cx| f.chiudi_tutte(esci, cx))))
                    .child(bottone("annulla-uscita", "Annulla", 0x2a3346)
                        .on_click(cx.listener(|f, _, _, cx| f.annulla_uscita(cx))))),
            Dialogo::Attesa { restano, .. } => pannello
                .child(titolo("Ibernazione in corso"))
                .child(div().debug_selector(move || format!("restano-{}", restano.unwrap_or_default()))
                    .child(match restano {
                        None => "Attendo la risposta del custode…".into(),
                        Some(0) => "Sessioni salvate.".into(),
                        Some(1) => "Resta una sessione al lavoro.".into(),
                        Some(n) => format!("Restano {n} sessioni al lavoro."),
                    }))
                .child("Dopo un’attesa massima di 60 secondi, il custode interrompe i turni ancora in corso.")
                .child(bottone("iberna-subito", "Iberna subito", 0x754028)
                    .on_click(cx.listener(|f, _, _, _| f.coll.manda(Richiesta::Iberna { subito: true })))),
        };
        div().size_full().p_3().flex().items_center().justify_center()
            .bg(rgb(0x070e1b)).font_family(".SystemUIFont").track_focus(&self.fuoco)
            .on_action(cx.listener(|f, _: &Chiudi, _, cx| f.annulla_uscita(cx)))
            .on_action(cx.listener(|_, _: &Esci, _, _| {}))
            .child(pannello)
    }

    /// Le azioni riguardano sempre l'id della riga, anche se la tastiera è altrove.
    /// Solo il custode conferma la rimozione dell'avviso, dopo i controlli sulla sessione.
    pub(crate) fn avvisi_ibernazione(&self, id: u64, cx: &Context<Self>) -> (Option<AnyElement>, f32) {
        let interrotta = self.interrotte.contains(&id);
        let bozza = self.bozze.contains_key(&id);
        if !interrotta && !bozza {
            return (None, 0.);
        }
        let pulsante = |nome: &'static str, testo: &'static str, forte| {
            div().id((nome, id)).role(Role::Button).aria_label(testo)
                .debug_selector(move || format!("{nome}-{id}"))
                .flex_none().px_2().rounded_sm().cursor_pointer()
                .bg(rgb(if forte { 0x1f655b } else { 0x2a3346 }))
                .hover(|d| d.bg(rgb(0x285472))).child(testo)
        };
        const ALTEZZA: f32 = 26.;
        let riga = |testo: &'static str| {
            div().h(px(ALTEZZA)).px_1().flex().items_center().gap_1().bg(rgb(0x182744))
                .child(div().flex_1().min_w_0().overflow_hidden().text_color(rgb(0xffcf85)).child(testo))
        };
        let avvisi = div().font_family(".SystemUIFont").text_size(px(12.)).line_height(px(20.))
            .text_color(rgb(0xe8f0ff)).whitespace_nowrap()
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .when(interrotta, |d| d.child(riga("Interrotta durante il turno")
                .child(pulsante("continua", "Continua", true).on_click(cx.listener(move |f, _, _, cx| {
                    if f.ferma_inviata == Some(id) {
                        f.fermo.libera();
                        f.sincronizza_ferma();
                    }
                    f.coll.manda(Richiesta::Continua { id });
                    cx.notify();
                })))
                .child(pulsante("ignora", "Ignora", false).on_click(cx.listener(move |f, _, _, _| {
                    f.coll.manda(Richiesta::IgnoraInterruzione { id });
                })))))
            .when(bozza, |d| d.child(riga("Bozza non inviata")
                .child(pulsante("copia-bozza", "Copia bozza", true).on_click(cx.listener(move |f, _, _, cx| {
                    if let Some(testo) = f.bozze.get(&id) {
                        cx.write_to_clipboard(ClipboardItem::new_string(testo.clone()));
                        f.avviso = Some(("Bozza copiata negli appunti.".into(), Instant::now()));
                        cx.notify();
                    }
                })))
                .child(pulsante("scarta-bozza", "Scarta", false).on_click(cx.listener(move |f, _, _, _| {
                    f.coll.manda(Richiesta::ScartaBozza { id });
                })))));
        (Some(avvisi.into_any_element()), if interrotta && bozza { 2. * ALTEZZA } else { ALTEZZA })
    }
}
