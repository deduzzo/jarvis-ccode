//! Le finestre sopra il mosaico aperte con ⌘+clic: editor di un file della sessione, anteprima
//! di un'immagine, terminale libero con il comando già scritto. Una per volta.

use gpui::{
    AnyElement, Context, Entity, FontWeight, MouseButton, MouseDownEvent, StyledText, Window, div, img, prelude::*, px, rgb,
    rgba,
};
use gpui_component::input::{Editor, EditorState, Position};
use protocollo::Richiesta;
use std::path::PathBuf;
use std::time::Instant;

use crate::bersaglio::{self, Bersaglio};
use crate::griglia::Punto;
use crate::{Finestra, Tessera, editor, richieste::accorciato};

const TEAL: u32 = 0x5ee0d0;

pub(crate) enum Sopra {
    Editor {
        /// La sessione dal cui terminale si è aperto il file.
        sessione: u64,
        percorso: PathBuf,
        /// Il nome relativo alla cartella della sessione.
        nome: String,
        /// Il testo sul disco all'apertura o all'ultimo salvataggio.
        originale: String,
        stato: Entity<EditorState>,
        /// Esito dell'ultimo salvataggio: testo e se è un errore.
        nota: Option<(String, bool)>,
        /// Chiusura chiesta con modifiche non salvate: si aspetta la scelta.
        chiudendo: bool,
        /// Il file è cambiato sul disco: si aspetta «Sovrascrivi» o «Ricarica dal disco».
        /// Il valore dice se dopo la sovrascrittura si chiude (il salvataggio veniva da
        /// «Salva e chiudi» o «Salva ed esci»).
        conflitto: Option<bool>,
    },
    Immagine { percorso: PathBuf, nome: String },
    /// Il terminale libero (`Finestra::libero`).
    Libero,
    /// La guida di Jarvis CCode (`docs/guida.md`, dentro l'app).
    Guida,
    /// Le novità (`CHANGELOG.md`), dalla versione nella barra.
    Novita,
    /// Una pagina web aperta da un link.
    Pagina(crate::pagina::Pagina),
}

/// La guida, la stessa del repository.
pub(crate) const GUIDA: &str = include_str!("../../../docs/guida.md");

impl Finestra {
    /// Apre un file nell'editor sopra il mosaico, alla riga data (da 1).
    /// `false` se non si è potuto aprire (l'avviso lo spiega).
    pub(crate) fn apri_file(&mut self, id: u64, percorso: std::path::PathBuf, nome: String, riga: Option<u32>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match editor::leggi(&percorso) {
            Ok(testo) => {
                let lingua = editor::linguaggio(&percorso);
                let stato = cx.new(|cx| EditorState::new(window, cx).language(lingua).line_number(true).searchable(true).default_value(testo.clone()));
                stato.update(cx, |s, cx| {
                    let linea = riga.map_or(0, |r| r.saturating_sub(1));
                    s.set_cursor_position(Position { line: linea, character: 0 }, window, cx);
                });
                self.sopra = Some(Sopra::Editor { sessione: id, percorso, nome, originale: testo, stato, nota: None, chiudendo: false, conflitto: None });
                true
            }
            Err(m) => {
                self.avviso = Some((format!("{nome}: {m}"), Instant::now()));
                false
            }
        }
    }

    /// ⌘+clic sul punto `p` della tessera `id`.
    /// Un link apre la sua pagina; un comando si scrive in un terminale e parte solo con Invio.
    pub(crate) fn apri_link(&mut self, id: u64, l: crate::link::Link, window: &mut Window, cx: &mut Context<Self>) {
        if l.comando {
            self.scrivi_comando(id, l.indirizzo, window, cx);
        } else {
            self.apri_pagina(l.indirizzo, cx);
        }
    }

    fn scrivi_comando(&mut self, id: u64, comando: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.tessera(id).is_none_or(|t| t.info.sola_lettura) {
            self.avviso = Some(("La sessione è in sola lettura. Sbloccala, oppure copia il comando in un terminale di servizio.".into(), Instant::now()));
            return cx.notify();
        }
        self.chiedi_terminale(Richiesta::ApriLibero { da: id, comando }, window, cx);
    }

    pub(crate) fn apri_bersaglio(&mut self, id: u64, p: Punto, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.tessera(id) else { return };
        if let Some(l) = crate::link::sotto(&t.griglia.link, p).cloned() {
            return self.apri_link(id, l, window, cx);
        }
        let fine = Punto { riga: p.riga, car: t.griglia.cols.saturating_sub(1) };
        let riga = t.griglia.testo(Punto { riga: p.riga, car: 0 }, fine);
        let cartella = t.info.cartella.clone();
        let nome = |q: &std::path::Path| {
            let c = cartella.canonicalize().unwrap_or_else(|_| cartella.clone());
            q.strip_prefix(&c).map(|r| r.display().to_string()).unwrap_or_else(|_| q.display().to_string())
        };
        match bersaglio::bersaglio(&riga, p.car as usize, &cartella) {
            Some(Bersaglio::File { percorso, riga }) => {
                let n = nome(&percorso);
                let _ = self.apri_file(id, percorso, n, riga, window, cx);
            }
            Some(Bersaglio::Immagine(percorso)) => {
                let nome = nome(&percorso);
                self.sopra = Some(Sopra::Immagine { percorso, nome });
                self.fuoco.focus(window, cx);
            }
            Some(Bersaglio::Comando(comando)) => self.scrivi_comando(id, comando, window, cx),
            None => {}
        }
        cx.notify();
    }

    /// Apre la guida sopra il mosaico; con l'editor aperto non lo copre.
    pub(crate) fn apri_guida(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Editor { .. })) {
            return;
        }
        self.sopra = Some(Sopra::Guida);
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Apre le novità sopra il mosaico; con l'editor aperto non lo copre.
    pub(crate) fn apri_novita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Editor { .. })) {
            return;
        }
        self.sopra = Some(Sopra::Novita);
        // Aprendo le Novità si guarda subito se c'è una versione nuova.
        self.verifica_ora(cx);
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Modifiche dell'editor non salvate?
    pub(crate) fn da_salvare(&self, cx: &Context<Self>) -> bool {
        match &self.sopra {
            Some(Sopra::Editor { stato, originale, .. }) => stato.read(cx).value().as_ref() != originale.as_str(),
            _ => false,
        }
    }

    /// Chiude la finestra sopra. Con modifiche non salvate e senza `forza`, prima chiede.
    /// Il terminale libero si nasconde soltanto: resta vivo finché non lo si chiude con ⌘W.
    pub(crate) fn chiudi_sopra(&mut self, forza: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !forza && self.da_salvare(cx) {
            if let Some(Sopra::Editor { chiudendo, conflitto, .. }) = self.sopra.as_mut() {
                *chiudendo = true;
                *conflitto = None;
            }
            cx.notify();
            return;
        }
        self.sopra = None;
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// ⌘Q: con modifiche non salvate nell'editor chiede «Salva / Non salvare / Annulla», come ⌘W.
    pub(crate) fn esci(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialogo.is_some() {
            return;
        }
        if self.da_salvare(cx) {
            self.uscendo = true;
            self.chiudi_sopra(false, window, cx);
        } else {
            self.esci_dopo_editor(window, cx);
        }
    }

    fn chiudi_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.uscendo) {
            // Se poi si annulla l’uscita o il custode non riesce a salvare lo stato,
            // l’editor deve ritrovare anche le modifiche che si era deciso di scartare.
            if let Some(Sopra::Editor { chiudendo, .. }) = &mut self.sopra {
                *chiudendo = false;
            }
            self.esci_dopo_editor(window, cx);
        } else {
            self.chiudi_sopra(true, window, cx);
        }
    }

    /// ⌘S nell'editor. Se il file è cambiato sul disco chiede «Sovrascrivi» o «Ricarica dal disco».
    pub(crate) fn salva_editor(&mut self, cx: &mut Context<Self>) {
        self.salva_editor_con(false, cx);
    }

    /// «Sovrascrivi»: salva il testo dell'editor anche se il file è cambiato sul disco; se il
    /// salvataggio veniva da «Salva e chiudi» o «Salva ed esci», poi chiude o esce.
    pub(crate) fn sovrascrivi_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chiudi = matches!(&self.sopra, Some(Sopra::Editor { conflitto: Some(true), .. }));
        self.salva_editor_con(true, cx);
        if chiudi && !self.da_salvare(cx) {
            self.chiudi_editor(window, cx);
        }
    }

    /// «Ricarica dal disco»: le modifiche dell'editor si lasciano, si legge il file com'è ora.
    pub(crate) fn ricarica_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Sopra::Editor { percorso, originale, stato, nota, conflitto, .. }) = self.sopra.as_mut() else { return };
        *conflitto = None;
        self.uscendo = false;
        match editor::leggi(percorso) {
            Ok(testo) => {
                *originale = testo.clone();
                stato.update(cx, |s, cx| s.set_value(testo, window, cx));
                *nota = Some(("Ricaricato dal disco.".into(), false));
            }
            Err(m) => *nota = Some((format!("Non ricaricato: {m}"), true)),
        }
        cx.notify();
    }

    /// Il coordinatore può aver bloccato la sessione con un file ancora aperto.
    /// Anche ⌘S e «Sovrascrivi» ricontrollano il ruolo prima di scrivere.
    fn editor_in_sola_lettura(&self) -> bool {
        matches!(&self.sopra, Some(Sopra::Editor { sessione, .. })
            if !self.collegato || self.tessera(*sessione).is_none_or(|t| t.info.sola_lettura))
    }

    fn salva_editor_con(&mut self, forza: bool, cx: &mut Context<Self>) {
        if self.editor_in_sola_lettura() {
            return;
        }
        let Some(Sopra::Editor { sessione, percorso, originale, stato, nota, chiudendo, conflitto, .. }) = self.sopra.as_mut() else { return };
        let nuovo = stato.read(cx).value().to_string();
        let mut salvato = None;
        let esito = if forza { editor::sovrascrivi(percorso, &nuovo).map_err(editor::NonSalvato::Errore) } else { editor::salva(percorso, originale, &nuovo) };
        let chiudeva = std::mem::take(chiudendo);
        *conflitto = None;
        *nota = match esito {
            Ok(()) => {
                *originale = nuovo;
                salvato = Some((*sessione, percorso.clone()));
                Some(("Salvato. La sessione non lo sa ancora: diglielo tu se serve (il coordinatore è avvisato).".into(), false))
            }
            // Si chiede che cosa fare, al posto della domanda di chiusura.
            Err(editor::NonSalvato::Cambiato) => {
                *conflitto = Some(chiudeva);
                None
            }
            // L'errore si deve vedere: la domanda di chiusura lascia il posto al messaggio.
            Err(m) => Some((m.messaggio(), true)),
        };
        // Il coordinatore lo saprà con il prossimo avviso.
        if let Some((id, percorso)) = salvato {
            self.coll.manda(Richiesta::FileSalvato { id, percorso });
        }
        cx.notify();
    }

    /// ⌘W con una finestra sopra: chiude l'editor o l'immagine; il terminale libero muore.
    pub(crate) fn chiudi_w_sopra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Libero)) {
            match self.libero.take() {
                Some(v) => self.coll.manda(Richiesta::Chiudi { id: v.info.id }),
                // Ancora in arrivo: lo si chiude appena il custode lo annuncia.
                None => self.libero_annullato = self.libero_atteso,
            }
            if self.libero_annullato {
                self.chiudi_sopra(true, window, cx);
            } else {
                self.dopo_terminale();
                self.fuoco.focus(window, cx);
                cx.notify();
            }
        } else {
            self.chiudi_sopra(false, window, cx);
        }
    }

    /// Il terminale libero è arrivato dal custode (solo se l'ha chiesto questa finestra).
    pub(crate) fn libero_aperto(&mut self, info: protocollo::Info) {
        let id = info.id;
        if self.deploy.values().any(|(d, _)| d.terminale == Some(id)) {
            // Si trova fra i terminali aperti, senza coprire il mosaico né togliere la tastiera.
            self.altri_liberi.insert(0, Tessera::nuova(info));
            self.coll.manda(Richiesta::Schermo { id });
            return;
        }
        if !self.e_quello_chiesto() {
            return;
        }
        self.libero_atteso = false;
        if std::mem::take(&mut self.libero_annullato) {
            self.coll.manda(Richiesta::Chiudi { id });
            self.riprendi_terminale();
            return;
        }
        self.altri_liberi.extend(self.libero.replace(Tessera::nuova(info)));
        self.coll.manda(Richiesta::Schermo { id });
    }

    /// Il terminale libero è uscito.
    pub(crate) fn libero_uscito(&mut self, id: u64) -> bool {
        if self.libero.as_ref().is_some_and(|t| t.info.id == id) {
            self.libero = None;
            self.dopo_terminale();
            return true;
        }
        let prima = self.altri_liberi.len();
        self.altri_liberi.retain(|t| t.info.id != id);
        self.altri_liberi.len() < prima
    }

    /// Byte al terminale libero, se è quello in vista.
    pub(crate) fn al_libero(&mut self, bytes: Vec<u8>) -> bool {
        if !matches!(self.sopra, Some(Sopra::Libero)) {
            return false;
        }
        if let Some(t) = &self.libero {
            use base64::Engine as _;
            self.coll.manda(Richiesta::Tasti { id: t.info.id, b64: base64::engine::general_purpose::STANDARD.encode(&bytes), prompt: None });
        }
        true
    }

    /// Il riquadro sopra il mosaico, se ce n'è uno. I terminali nascosti si riaprono dalla barra.
    pub(crate) fn vista_sopra(&mut self, vw: f32, vh: f32, f: f32, rapporto: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sopra = self.sopra.as_ref()?;
        let (x0, y0) = ((vw * 0.06).max(12.), (vh * 0.07).max(12.));
        let (w, h) = (vw - 2. * x0, vh - 2. * y0);
        let bottone = |testo: String, colore: u32| {
            div().px_2().py(px(3.)).rounded_md().bg(rgb(colore)).text_color(rgb(0xe8f0ff)).cursor_pointer().child(testo)
        };
        let chiudi = div()
            .px_2()
            .cursor_pointer()
            .text_color(rgb(0x9fb0c8))
            .child("✕")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.chiudi_sopra(false, window, cx);
            }));
        let (titolo, nota, corpo): (String, String, AnyElement) = match sopra {
            Sopra::Editor { nome, stato, nota, chiudendo, conflitto, .. } => {
                let mut piede = div().flex().items_center().gap_2().text_size(px(12.));
                let sola_lettura = self.editor_in_sola_lettura();
                if conflitto.is_some() && !sola_lettura {
                    piede = piede
                        .child(div().flex_1().text_color(rgb(CALDO_TESTO)).child(format!(
                            "{} Sovrascriverlo con il testo dell'editor o ricaricarlo dal disco (le tue modifiche si perdono)?",
                            editor::NonSalvato::Cambiato.messaggio()
                        )))
                        .child(bottone("Sovrascrivi".into(), 0x1f5f57).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.sovrascrivi_editor(window, cx);
                            }),
                        ))
                        .child(bottone("Ricarica dal disco".into(), 0x5a2a33).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.ricarica_editor(window, cx);
                            }),
                        ))
                        .child(bottone("Annulla".into(), 0x2a3346).on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.uscendo = false;
                            if let Some(Sopra::Editor { conflitto, .. }) = this.sopra.as_mut() {
                                *conflitto = None;
                            }
                            cx.notify();
                        })));
                } else if *chiudendo {
                    let esce = self.uscendo;
                    piede = piede
                        .child(div().flex_1().text_color(rgb(CALDO_TESTO)).child(if sola_lettura {
                            "Sola lettura. Copia le modifiche prima di chiudere per non perderle."
                        } else if esce {
                            "Modifiche non salvate: salvarle prima di uscire da Jarvis CCode?"
                        } else {
                            "Modifiche non salvate."
                        }))
                        .when(!sola_lettura, |d| d.child(bottone(if esce { "Salva ed esci" } else { "Salva e chiudi" }.into(), 0x1f5f57).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.salva_editor(cx);
                                // Se il salvataggio non riesce l'errore resta in vista e non si esce.
                                if !this.da_salvare(cx) {
                                    this.chiudi_editor(window, cx);
                                }
                            }),
                        )))
                        .child(bottone(if esce { "Esci senza salvare" } else { "Chiudi senza salvare" }.into(), 0x5a2a33).debug_selector(|| "esci-senza-salvare".into()).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.chiudi_editor(window, cx);
                            }),
                        ))
                        .child(bottone("Annulla".into(), 0x2a3346).on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.uscendo = false;
                            if let Some(Sopra::Editor { chiudendo, .. }) = this.sopra.as_mut() {
                                *chiudendo = false;
                            }
                            cx.notify();
                        })));
                } else if sola_lettura {
                    let testo = if self.da_salvare(cx) {
                        "Sola lettura. Hai modifiche non salvate. Puoi copiarle."
                    } else {
                        "Sola lettura · ⌘F cerca · ⌘W o ✕ chiude"
                    };
                    piede = piede.child(div().flex_1().text_color(rgb(CALDO_TESTO)).child(crate::scorciatoie::etichetta(testo).into_owned()));
                } else {
                    let (testo, errore) = nota.clone().unwrap_or_else(|| (crate::scorciatoie::etichetta("⌘S salva · ⌘F cerca · ⌘W o ✕ chiude").into_owned(), false));
                    piede = piede.child(div().flex_1().text_color(rgb(if errore { 0xff8f8f } else { 0x9fb0c8 })).child(testo));
                }
                let corpo = div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .min_h_0()
                    .child(div().flex_1().min_h_0().child(Editor::new(stato).readonly(sola_lettura).h(gpui::relative(1.))))
                    .child(piede)
                    .into_any_element();
                (format!("Editor: {}", accorciato(nome, 90)), String::new(), corpo)
            }
            Sopra::Immagine { percorso, nome } => (
                format!("Immagine: {}", accorciato(nome, 90)),
                "Esc o ✕ chiude".into(),
                div().flex_1().min_h_0().flex().justify_center().items_center().child(img(percorso.clone()).max_w_full().max_h_full()).into_any_element(),
            ),
            Sopra::Guida => (
                "Guida di Jarvis CCode".into(),
                "Esc o ✕ chiude".into(),
                div()
                    .flex_1()
                    .min_h_0()
                    .px_4()
                    .child(gpui_component::text::TextView::markdown("guida", crate::scorciatoie::etichetta(GUIDA).into_owned()).selectable(true).scrollable(true).size_full())
                    .into_any_element(),
            ),
            Sopra::Pagina(p) => ("Pagina web".into(), crate::scorciatoie::etichetta("⌘W o ✕ chiude").into_owned(), Self::corpo_pagina(p, cx)),
            Sopra::Novita => (
                format!("Novità · questa è la {}", env!("CARGO_PKG_VERSION")),
                "Esc o ✕ chiude".into(),
                div()
                    .flex_1()
                    .min_h_0()
                    .px_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().flex_none().flex().child(self.riga_aggiornamento(cx)))
                    // Il testo prende l'altezza che resta: senza, in colonna, non ne avrebbe.
                    .child(
                        div().flex_1().min_h_0().child(
                            gpui_component::text::TextView::markdown("novita", crate::novita::da_mostrare(crate::novita::CHANGELOG))
                                .selectable(true)
                                .scrollable(true)
                                .size_full(),
                        ),
                    )
                    .into_any_element(),
            ),
            Sopra::Libero => {
                let (cw, ch) = (rapporto * f, (f * 1.3).round());
                // Fondo scuro fisso: testo e colori di «Notte», qualunque sia il tema.
                let tema = crate::temi::notte();
                let corpo = match self.libero.as_mut() {
                    None => div().text_color(rgb(0x9fb0c8)).child("Apro il terminale…").into_any_element(),
                    Some(t) => {
                        let cols = (((w - 40.) / cw) as u16).max(10);
                        let righe = (((h - 126.) / ch) as u16).max(3);
                        if t.inviate != (cols, righe) {
                            t.inviate = (cols, righe);
                            self.coll.manda(Richiesta::Dimensione { id: t.info.id, cols, righe });
                        }
                        let g = &t.griglia;
                        let linee: Vec<_> = g
                            .linee
                            .iter()
                            .enumerate()
                            .map(|(i, l)| {
                                let cur = g.cursore.filter(|c| g.scorrimento == 0 && c.0 == i as u16).map(|c| c.1 as usize);
                                let (testo, hl) = crate::riga_stilizzata(l, None, cur, &g.link_in_riga(i as u16), &tema);
                                div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo).with_highlights(hl))
                            })
                            .collect();
                        let id = t.info.id;
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .on_drop(cx.listener(move |this, file: &gpui::ExternalPaths, window, cx| this.ricevi_file(id, file, window, cx)))
                            .font_family(self.carattere.clone())
                            .text_size(px(f))
                            .line_height(px(ch))
                            .text_color(rgb(tema.testo))
                            .children(linee)
                            .into_any_element()
                    }
                };
                let corpo = div().flex_1().min_h_0().flex().flex_col().gap_2().child(self.schede_terminali(cx)).child(corpo).into_any_element();
                let nome = self.libero.as_ref().map(|t| t.info.nome.clone()).unwrap_or_default();
                (
                    format!("Terminale · {nome}"),
                    crate::scorciatoie::etichetta("Il comando parte solo con il tuo Invio · ✕ nasconde · ⌘W chiude").into_owned().into(),
                    corpo,
                )
            }
        };
        let riquadro = div()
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
            .bg(rgb(0x0d1a2e))
            .border_1()
            .border_color(rgb(TEAL))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(titolo))
                    .child(div().text_color(rgb(0x9fb0c8)).text_size(px(12.)).child(nota))
                    .child(chiudi),
            )
            .child(corpo);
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
                        if x < x0 || x > x0 + w || y < y0 || y > y0 + h {
                            this.chiudi_sopra(false, window, cx);
                        } else if matches!(this.sopra, Some(Sopra::Libero) | Some(Sopra::Immagine { .. }) | Some(Sopra::Guida) | Some(Sopra::Novita) | Some(Sopra::Pagina(_))) {
                            this.fuoco.focus(window, cx);
                        }
                    }),
                )
                .child(riquadro)
                .into_any_element(),
        )
    }
}

const CALDO_TESTO: u32 = 0xffc078;
