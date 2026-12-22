//! Le decisioni recenti e le alternative da comunicare alla sessione.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, Focusable as _, FontWeight, MouseButton, ObjectFit, ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, img,
    prelude::*, px, rgb, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};
use protocollo::{Richiesta, TipoDecisione, VoceDecisione};

use crate::Finestra;
use crate::telefono_vista::{adesso, data_civile, quando, scarto_locale};

const QUANTE: usize = 500;
const ACCENTO: u32 = 0x5ee0d0;
const SPIEGA: u32 = 0x9fb3d1;
const BORDO: u32 = 0x294366;

#[derive(Clone, Copy, PartialEq, Default)]
enum Periodo {
    Oggi,
    Ieri,
    Settimana,
    #[default]
    Tutto,
}

impl Periodo {
    fn comprende(self, giorni: i64) -> bool {
        match self {
            Self::Oggi => giorni == 0,
            Self::Ieri => giorni == 1,
            Self::Settimana => (0..7).contains(&giorni),
            Self::Tutto => true,
        }
    }
}

/// Ogni istante ha il proprio scarto, anche al cambio dell'ora.
fn giorno_con_scarto(secondi: u64, scarto: i64) -> i64 {
    (secondi as i64).saturating_add(scarto).div_euclid(86_400)
}

fn data_e_ora(secondi: u64, scarto: i64) -> String {
    let (a, m, g) = data_civile(giorno_con_scarto(secondi, scarto));
    let ora = (secondi as i64).saturating_add(scarto).rem_euclid(86_400);
    format!("{g:02}/{m:02}/{a} alle {:02}:{:02}", ora / 3600, ora % 3600 / 60)
}

#[derive(Default)]
struct Elenco {
    voci: Vec<VoceDecisione>,
    scelta: Option<u64>,
    sessione: Option<u64>,
    periodo: Periodo,
}

impl Elenco {
    /// Una notifica può precedere la risposta che contiene l'elenco iniziale.
    fn arrivate(&mut self, voci: Vec<VoceDecisione>) {
        for voce in std::mem::replace(&mut self.voci, voci) {
            self.registrata(voce);
        }
    }

    fn visibili(&self, testo: &str, ora: u64) -> Vec<usize> {
        let oggi = giorno_con_scarto(ora, scarto_locale(ora));
        self.voci
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let visibile = self.sessione.is_none_or(|id| id == v.sessione)
                    && (self.periodo == Periodo::Tutto || self.periodo.comprende(oggi - giorno_con_scarto(v.quando, scarto_locale(v.quando))))
                    && v.corrisponde(testo);
                visibile.then_some(i)
            })
            .collect()
    }

    fn registrata(&mut self, voce: VoceDecisione) {
        let i = self.voci.partition_point(|v| v.n > voce.n);
        if self.voci.get(i).is_none_or(|v| v.n != voce.n) {
            self.voci.insert(i, voce);
            self.voci.truncate(QUANTE);
        }
    }
}

fn alternative(v: &VoceDecisione, viva: bool, sospesa: bool) -> Result<Vec<String>, &'static str> {
    if !viva && !sospesa {
        return Err("La sessione non esiste più.");
    }
    let altre = v.alternative();
    if altre.is_empty() { Err("Non ci sono altre scelte disponibili.") } else { Ok(altre) }
}

/// La variante già scelta e la sua porta. Con nomi ambigui restano foto e pulsanti.
fn confronto(v: &VoceDecisione) -> Option<(usize, u16)> {
    let TipoDecisione::Mockup { varianti, .. } = &v.tipo else { return None };
    let altre = v.alternative();
    if altre.is_empty() || altre.len() + 1 != varianti.len() {
        return None;
    }
    let i = varianti.iter().position(|x| !altre.contains(&x.nome))?;
    Some((i, protocollo::porta_locale(&varianti[i].url)?))
}

fn porta_raggiungibile(porta: u16) -> bool {
    let indirizzo = (Ipv4Addr::LOCALHOST, porta).into();
    TcpStream::connect_timeout(&indirizzo, Duration::from_millis(300)).is_ok()
}

fn richiesta_revisione(v: &VoceDecisione, nuova: String) -> Option<Richiesta> {
    v.alternative().contains(&nuova).then_some(Richiesta::RivediDecisione { voce: v.n, nuova })
}

fn foto(dati: &Path, nome: &str) -> Option<PathBuf> {
    if !protocollo::nome_foto_valido(nome) {
        return None;
    }
    let cartella = dati.join("foto-mockup");
    if !cartella.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let percorso = cartella.join(nome);
    percorso.symlink_metadata().ok()?.is_file().then_some(percorso)
}

pub(crate) struct DecisioniVista {
    elenco: Elenco,
    campo: Entity<InputState>,
    _iscrizione: Subscription,
    scorrimento: UniformListScrollHandle,
    caricando: bool,
    rivedi: Option<u64>,
    /// Si annulla cambiando voce o chiudendo il pannello.
    verifica: Option<gpui::Task<()>>,
    inviata: Option<u64>,
    nota: Option<(String, u32)>,
}

impl DecisioniVista {
    fn annulla_revisione(&mut self) {
        self.rivedi = None;
        self.verifica = None;
    }

    fn da_capo(&mut self) {
        self.elenco.scelta = None;
        self.annulla_revisione();
        self.nota = None;
        self.scorrimento.scroll_to_item(0, ScrollStrategy::Top);
    }

    pub(crate) fn arrivate(&mut self, voci: Vec<VoceDecisione>) {
        self.elenco.arrivate(voci);
        self.caricando = false;
    }

    pub(crate) fn registrata(&mut self, voce: VoceDecisione) {
        if self.inviata.is_some() && self.inviata == voce.rivede {
            self.inviata = None;
            self.da_capo();
            self.elenco.scelta = Some(voce.n);
            self.nota = Some(("Decisione rivista. Il messaggio arriverà quando la sessione sarà libera.".into(), ACCENTO));
        }
        self.elenco.registrata(voce);
    }

    pub(crate) fn errore(&mut self, messaggio: &str) {
        if self.caricando || self.inviata.is_some() {
            self.caricando = false;
            self.inviata = None;
            self.nota = Some((messaggio.into(), 0xff8f8f));
        }
    }
}

fn titolo(v: &VoceDecisione) -> String {
    match &v.tipo {
        TipoDecisione::Permesso { strumento, .. } => format!("Permesso per {strumento}"),
        TipoDecisione::Discussione { progetto } => format!("Discussione con {progetto}"),
        TipoDecisione::Deploy { comando } => format!("Deploy {comando}"),
        TipoDecisione::Mockup { domanda, .. } => domanda.clone(),
        TipoDecisione::Domanda { domande } => domande.iter().map(|(d, _)| d.as_str()).collect::<Vec<_>>().join(" · "),
    }
}

fn pillola(testo: String, attiva: bool) -> gpui::Div {
    div()
        .flex_none()
        .px_3()
        .py(px(4.))
        .rounded_full()
        .border_1()
        .border_color(rgb(if attiva { ACCENTO } else { BORDO }))
        .bg(rgb(if attiva { 0x123d45 } else { 0x13223a }))
        .text_color(rgb(if attiva { ACCENTO } else { SPIEGA }))
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|d| d.border_color(rgb(ACCENTO)))
        .child(testo)
}

fn pulsante(id: impl Into<gpui::ElementId>, testo: impl Into<gpui::SharedString>, attivo: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(if attivo { 0x33897e } else { BORDO }))
        .bg(rgb(if attivo { 0x1f5f59 } else { 0x192a44 }))
        .when(attivo, |d| d.cursor_pointer().hover(|d| d.border_color(rgb(ACCENTO))))
        .when(!attivo, |d| d.opacity(0.55))
        .child(testo.into())
}

impl Finestra {
    pub(crate) fn apri_decisioni(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mosaico_coperto() {
            return;
        }
        self.da_chiudere = None;
        self.da_fare_aperto = false;
        self.aspetto_aperto = None;
        self.ancora = None;
        self.marcato = None;
        self.aperture += 1;
        let campo = cx.new(|cx| InputState::new(window, cx).placeholder("Cerca per domanda, esito, sessione o strumento"));
        let iscrizione = cx.subscribe(&campo, |this, _, evento: &InputEvent, cx| {
            if matches!(evento, InputEvent::Change)
                && let Some(p) = this.decisioni.as_mut()
            {
                p.da_capo();
                cx.notify();
            }
        });
        campo.read(cx).focus_handle(cx).focus(window, cx);
        self.decisioni = Some(DecisioniVista {
            elenco: Elenco::default(),
            campo,
            _iscrizione: iscrizione,
            scorrimento: UniformListScrollHandle::new(),
            caricando: true,
            rivedi: None,
            verifica: None,
            inviata: None,
            nota: None,
        });
        self.chiedi_decisioni();
        cx.notify();
    }

    pub(crate) fn chiudi_decisioni(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.decisioni = None;
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Anche dopo un nuovo collegamento: durante l'assenza possono esserci state altre scelte.
    pub(crate) fn chiedi_decisioni(&mut self) {
        if let Some(p) = self.decisioni.as_mut() {
            p.caricando = true;
            p.elenco.voci.clear();
            p.inviata = None;
            p.annulla_revisione();
            self.coll.manda(Richiesta::Decisioni { dal: None, sessione: None, testo: String::new(), quante: QUANTE as u32 });
        }
    }

    fn filtri_decisioni(&self, p: &DecisioniVista, cx: &mut Context<Self>) -> gpui::Div {
        let giorni = [(Periodo::Oggi, "Oggi"), (Periodo::Ieri, "Ieri"), (Periodo::Settimana, "7 giorni"), (Periodo::Tutto, "Tutto")];
        let periodi = giorni.into_iter().map(|(periodo, nome)| {
            pillola(nome.into(), periodo == p.elenco.periodo).id(("giorni", periodo as usize)).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.decisioni.as_mut() {
                    p.elenco.periodo = periodo;
                    p.da_capo();
                    cx.notify();
                }
            }))
        });
        let mut sessioni = BTreeMap::new();
        for v in &p.elenco.voci {
            sessioni.entry(v.sessione).or_insert(&v.nome);
        }
        let sessioni = std::iter::once((None, "Tutte le sessioni".to_owned()))
            .chain(sessioni.into_iter().map(|(id, nome)| (Some(id), format!("{nome} · {id}"))))
            .enumerate()
            .map(|(i, (id, nome))| {
                pillola(nome, p.elenco.sessione == id).id(("sessione-decisioni", i)).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(p) = this.decisioni.as_mut() {
                        p.elenco.sessione = id;
                        p.da_capo();
                        cx.notify();
                    }
                }))
            });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .px_5()
            .pb_3()
            .child(div().flex().items_center().gap_2().child(div().flex_1().min_w_0().mr_2().child(Input::new(&p.campo))).children(periodi))
            .child(div().id("sessioni-decisioni").max_h(px(70.)).overflow_y_scroll().child(div().flex().flex_wrap().gap_2().children(sessioni)))
    }

    fn riga_decisione(v: &VoceDecisione, scelta: bool, ora: u64, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let n = v.n;
        let esito = if v.rivede.is_some() { format!("Rivista · {}", v.esito) } else { v.esito.clone() };
        div()
            .id(("decisione", n))
            .aria_selected(scelta)
            .w_full()
            .h(px(78.))
            .px_4()
            .py_2()
            .flex()
            .flex_col()
            .justify_between()
            .border_b_1()
            .border_color(rgb(BORDO))
            .cursor_pointer()
            .when(scelta, |d| d.bg(rgb(0x1d3a63)).border_l_2().border_color(rgb(ACCENTO)))
            .when(!scelta, |d| d.hover(|d| d.bg(rgb(0x152b49))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(12.))
                    .text_color(rgb(SPIEGA))
                    .child(div().flex_1().min_w_0().truncate().child(v.nome.clone()))
                    .child(div().flex_none().child(quando(v.quando, ora))),
            )
            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(titolo(v)))
            .child(div().truncate().text_color(rgb(ACCENTO)).child(esito))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(p) = this.decisioni.as_mut() {
                    p.elenco.scelta = Some(n);
                    p.annulla_revisione();
                    p.nota = None;
                    cx.notify();
                }
            }))
    }

    pub(crate) fn annulla_revisione(&mut self) {
        if let Some(p) = self.decisioni.as_mut() {
            p.annulla_revisione();
        }
    }

    /// Durante la verifica la sessione può uscire o l'utente può cambiare voce.
    pub(crate) fn voce_da_rivedere(&self, n: u64) -> Option<&VoceDecisione> {
        let p = self.decisioni.as_ref()?;
        if !self.collegato || p.rivedi != Some(n) || p.inviata.is_some() {
            return None;
        }
        let v = p.elenco.voci.iter().find(|v| v.n == n)?;
        (self.tessera(v.sessione).is_some() || self.standby.contiene(v.sessione)).then_some(v)
    }

    pub(crate) fn invia_revisione(&mut self, n: u64, nuova: String, cx: &mut Context<Self>) {
        if let Some(richiesta) = self.voce_da_rivedere(n).and_then(|v| richiesta_revisione(v, nuova))
            && let Some(p) = self.decisioni.as_mut()
        {
            p.annulla_revisione();
            p.inviata = Some(n);
            self.coll.manda(richiesta);
            cx.notify();
        }
    }

    fn apri_revisione(&mut self, n: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.decisioni.as_mut() else { return };
        p.elenco.scelta = Some(n);
        p.rivedi = Some(n);
        p.nota = None;
        let Some((precedente, porta)) = p.elenco.voci.iter().find(|v| v.n == n).and_then(confronto) else { return };
        p.verifica = Some(cx.spawn_in(window, async move |this, cx| {
            let risponde = cx.background_executor().spawn(async move { porta_raggiungibile(porta) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(p) = this.decisioni.as_mut() {
                    p.verifica = None;
                }
                if risponde && let Some(voce) = this.voce_da_rivedere(n).cloned() {
                    this.affianca_decisione(&voce, precedente, window, cx);
                }
                cx.notify();
            });
        }));
    }

    fn rivedi_decisione(&self, v: &VoceDecisione, p: &DecisioniVista, cx: &mut Context<Self>) -> gpui::Div {
        let (id, n) = (v.sessione, v.n);
        let sospesa = self.standby.contiene(id);
        let altre = alternative(v, self.tessera(id).is_some(), sospesa);
        let attivo = altre.is_ok() && p.inviata.is_none();
        let aperto = p.rivedi == Some(n) && attivo;
        let bottone = pulsante("rivedi-decisione", if aperto { "Annulla" } else { "Rivedi decisione" }, attivo).when(attivo, |d| {
            d.on_click(cx.listener(move |this, _, window, cx| {
                if aperto {
                    this.annulla_revisione();
                } else {
                    this.apri_revisione(n, window, cx);
                }
                cx.notify();
            }))
        });
        let mut r = div().flex().flex_col().items_start().gap_2().mt_2().pt_3().border_t_1().border_color(rgb(BORDO)).child(bottone);
        if sospesa {
            r = r
                .child(
                    div()
                        .text_color(rgb(crate::mosaico_vista::CALDO))
                        .child("La sessione è sospesa. Riprendila con «Riprendi» e il messaggio arriverà quando sarà libera."),
                )
                .child(pulsante("riprendi-decisione", "Riprendi", true).on_click(cx.listener(move |this, _, _, _| {
                    this.coll.manda(Richiesta::Riprendi { id });
                })));
        }
        let altre = match altre {
            Err(motivo) => return r.child(div().text_color(rgb(SPIEGA)).child(motivo)),
            Ok(_) if !aperto => return r,
            Ok(_) if p.verifica.is_some() => return r.child(div().text_color(rgb(SPIEGA)).child("Verifico se il server del mockup risponde…")),
            Ok(altre) => altre,
        };
        let pulsanti = altre.into_iter().enumerate().map(|(i, nuova)| {
            pulsante(("alternativa", i), nuova.clone(), true).on_click(cx.listener(move |this, _, _, cx| {
                this.invia_revisione(n, nuova.clone(), cx);
            }))
        });
        r.child(div().text_color(rgb(SPIEGA)).child("Scegli per avvisare la sessione. Il messaggio non concede permessi."))
            .child(div().flex().flex_wrap().gap_2().children(pulsanti))
    }

    fn dettaglio_decisione(&self, v: &VoceDecisione, p: &DecisioniVista, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let tipo = match v.tipo {
            TipoDecisione::Domanda { .. } => "Domanda",
            TipoDecisione::Mockup { .. } => "Mockup",
            TipoDecisione::Discussione { .. } => "Discussione",
            TipoDecisione::Deploy { .. } => "Deploy",
            TipoDecisione::Permesso { .. } => "Permesso",
        };
        let mut d = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_5()
            .child(div().text_size(px(12.)).text_color(rgb(ACCENTO)).child(format!("{tipo} · n. {}", v.n)))
            .children(v.rivede.map(|n| div().text_color(rgb(SPIEGA)).child(format!("Rivede la decisione n. {n}"))))
            .child(div().text_size(px(17.)).line_height(px(22.)).font_weight(FontWeight::SEMIBOLD).child(titolo(v)))
            .child(div().text_color(rgb(SPIEGA)).child(format!("{} · {} · {}", v.nome, data_e_ora(v.quando, scarto_locale(v.quando)), v.provenienza)))
            .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(v.cartella.clone()));
        if let TipoDecisione::Permesso { descrizione, .. } = &v.tipo
            && !descrizione.is_empty()
        {
            d = d.child(div().child(descrizione.clone()));
        }
        d = d.child(div().text_size(px(15.)).text_color(rgb(ACCENTO)).font_weight(FontWeight::SEMIBOLD).child(v.esito.clone()));
        if v.rivede.is_some() && matches!(v.tipo, TipoDecisione::Permesso { .. } | TipoDecisione::Discussione { .. }) {
            d = d.child(div().text_color(rgb(SPIEGA)).child("La revisione comunica la tua preferenza. Non autorizza l'azione."));
        }
        if matches!(v.tipo, TipoDecisione::Mockup { .. })
            && let Some(nome) = &v.foto
        {
            d = match foto(&crate::dati(), nome) {
                Some(percorso) => d.child(img(percorso).w_full().h(px(215.)).object_fit(ObjectFit::Contain).rounded_md().bg(rgb(0x091426))),
                None => d.child(div().text_color(rgb(SPIEGA)).child("Foto non disponibile.")),
            };
        }
        div().id(("dettaglio-decisione", v.n)).flex_1().min_w_0().h_full().overflow_y_scroll().child(d.child(self.rivedi_decisione(v, p, cx)))
    }

    pub(crate) fn vista_decisioni(&self, vw: f32, vh: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.decisioni.as_ref()?;
        let w = (vw * 0.9).min(1060.);
        let ora = adesso();
        let indici = p.elenco.visibili(&p.campo.read(cx).value(), ora);
        let conteggio = if p.elenco.voci.len() == QUANTE {
            format!("{} fra le ultime {QUANTE}", indici.len())
        } else {
            format!("{} di {}", indici.len(), p.elenco.voci.len())
        };
        let stato = if !self.collegato {
            Some("Attendo il collegamento al custode…")
        } else if p.caricando {
            Some("Leggo il registro…")
        } else if p.elenco.voci.is_empty() {
            Some("Nessuna decisione registrata.")
        } else if indici.is_empty() {
            Some("Nessuna decisione corrisponde ai filtri.")
        } else {
            None
        };
        let mut corpo = div().flex().flex_1().min_h_0().border_t_1().border_color(rgb(BORDO));
        if let Some(testo) = stato {
            corpo = corpo.justify_center().items_center().text_color(rgb(SPIEGA)).child(testo);
        } else {
            let scelta = indici.iter().map(|&i| &p.elenco.voci[i]).find(|v| Some(v.n) == p.elenco.scelta).unwrap_or(&p.elenco.voci[indici[0]]);
            let n = scelta.n;
            let elenco = uniform_list(
                "elenco-decisioni",
                indici.len(),
                cx.processor(move |this, righe: std::ops::Range<usize>, _, cx| {
                    let Some(p) = &this.decisioni else { return Vec::new() };
                    righe
                        .map(|i| {
                            let v = &p.elenco.voci[indici[i]];
                            Self::riga_decisione(v, v.n == n, ora, cx)
                        })
                        .collect()
                }),
            )
            .track_scroll(&p.scorrimento)
            .size_full();
            corpo = corpo
                .child(div().flex_none().w(px(w * 0.39)).h_full().border_r_1().border_color(rgb(BORDO)).child(elenco))
                .child(self.dettaglio_decisione(scelta, p, cx));
        }
        let pannello = div()
            .id("pannello-decisioni")
            .role(gpui::Role::Dialog)
            .aria_label("Decisioni")
            .w(px(w))
            .h(px((vh * 0.84).min(760.)))
            .flex()
            .flex_col()
            .rounded_xl()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0x58769c))
            .bg(rgb(0x0e1a2c))
            .shadow_lg()
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .line_height(px(17.))
            .text_color(rgb(0xe8f0ff))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_none()
                    .px_5()
                    .pt_4()
                    .pb_3()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Decisioni"))
                    .child(div().flex_1().text_size(px(12.)).text_color(rgb(SPIEGA)).child(conteggio))
                    .child(
                        div()
                            .id("chiudi-decisioni")
                            .cursor_pointer()
                            .text_color(rgb(SPIEGA))
                            .child("Esc per chiudere  ✕")
                            .on_click(cx.listener(|this, _, window, cx| this.chiudi_decisioni(window, cx))),
                    ),
            )
            .child(self.filtri_decisioni(p, cx))
            .children(p.nota.as_ref().map(|(s, colore)| div().px_5().pb_2().text_color(rgb(*colore)).child(s.clone())))
            .child(corpo);
        let pannello = self.entra(pannello, ("entra-decisioni", self.aperture), cx);
        Some(
            div()
                .id("velo-decisioni")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0.6, 0.5, 0.02, 0.55))
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.chiudi_decisioni(window, cx)))
                .child(pannello)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use protocollo::Variante;

    #[gpui::test]
    fn errore_del_custode_nel_registro_e_nell_avviso(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (coll, richieste) = crate::Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = crate::Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f
        });
        cx.dispatch_action(crate::Decisioni);
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Decisioni { .. })));
        vista.update(cx, |f, _| {
            let motivo = "Registro non disponibile";
            f.evento(protocollo::Evento::Errore { messaggio: motivo.into() });
            let pannello = f.decisioni.as_ref().unwrap();
            assert!(!pannello.caricando);
            assert_eq!(pannello.nota.as_ref().unwrap().0, motivo);
            assert_eq!(f.avviso.as_ref().unwrap().0, motivo);
        });
    }

    fn voce(n: u64, sessione: u64, quando: u64) -> VoceDecisione {
        VoceDecisione {
            n,
            quando,
            sessione,
            nome: format!("Caffè {sessione}"),
            cartella: "/tmp".into(),
            tipo: TipoDecisione::Domanda { domande: vec![("Quale città?".into(), vec!["Milano".into(), "Torino".into()])] },
            esito: "Milano".into(),
            provenienza: "Mac".into(),
            foto: None,
            rivede: None,
        }
    }

    #[test]
    fn i_giorni_partono_dalla_mezzanotte_locale() {
        assert_eq!(giorno_con_scarto(86_400 - 3601, 3600), 0);
        assert_eq!(giorno_con_scarto(86_400 - 3600, 3600), 1);
        assert_eq!(giorno_con_scarto(0, -18000), -1);
        assert!(Periodo::Oggi.comprende(0));
        assert!(!Periodo::Oggi.comprende(1));
        assert!(!Periodo::Ieri.comprende(0));
        assert!(Periodo::Ieri.comprende(1));
        assert!(!Periodo::Ieri.comprende(2));
        assert!(Periodo::Settimana.comprende(6));
        assert!(!Periodo::Settimana.comprende(7));
        assert!(Periodo::Tutto.comprende(87));
    }

    #[test]
    fn il_dettaglio_mostra_anche_l_ora_delle_decisioni_piu_vecchie() {
        assert_eq!(data_e_ora(86_400 - 600, 3600), "02/01/1970 alle 00:50");
        assert_eq!(data_e_ora(0, -18000), "31/12/1969 alle 19:00");
    }

    #[test]
    fn sessione_giorno_e_testo_si_combinano() {
        let ora = 1_798_000_000;
        let mut elenco = Elenco { voci: vec![voce(3, 5, ora), voce(2, 4, ora), voce(1, 4, ora - 30 * 86_400)], ..Default::default() };
        assert_eq!(elenco.visibili("", ora), [0, 1, 2]);
        elenco.sessione = Some(4);
        assert_eq!(elenco.visibili("CAFFÈ", ora), [1, 2]);
        elenco.periodo = Periodo::Oggi;
        assert_eq!(elenco.visibili("CITTÀ", ora), [1]);
        assert_eq!(elenco.visibili("mila", ora), [1]);
        assert!(elenco.visibili("Roma", ora).is_empty());
    }

    #[test]
    fn la_risposta_all_apertura_non_cancella_una_notifica_piu_recente() {
        let mut elenco = Elenco::default();
        elenco.registrata(voce(2, 1, 0));
        elenco.registrata(voce(3, 1, 0));
        elenco.arrivate(vec![voce(2, 1, 0), voce(1, 1, 0)]);
        assert_eq!(elenco.voci.iter().map(|v| v.n).collect::<Vec<_>>(), [3, 2, 1]);
    }

    #[test]
    fn aggiornamento_senza_doppioni_ne_cambio_della_scelta() {
        let mut elenco = Elenco { voci: vec![voce(5, 1, 0)], scelta: Some(5), ..Default::default() };
        elenco.registrata(voce(6, 2, 0));
        elenco.registrata(voce(6, 2, 0));
        assert_eq!(elenco.voci.iter().map(|v| v.n).collect::<Vec<_>>(), [6, 5]);
        assert_eq!(elenco.scelta, Some(5));
        elenco.voci = (1..=500).rev().map(|n| voce(n, 1, 0)).collect();
        elenco.registrata(voce(501, 2, 0));
        assert_eq!(elenco.voci.len(), 500);
        assert_eq!(elenco.voci.last().unwrap().n, 2);
    }

    #[test]
    fn alternative_solo_per_sessioni_aperte_o_sospese() {
        let mut v = voce(1, 2, 3);
        assert!(alternative(&v, false, false).is_err());
        assert_eq!(alternative(&v, true, false).unwrap(), ["Torino"]);
        v.tipo = TipoDecisione::Mockup {
            domanda: "Quale tema?".into(),
            varianti: ["Chiaro", "Scuro"].map(|nome| Variante { nome: nome.into(), url: String::new() }).into(),
        };
        v.esito = "Modifica «Scuro»".into();
        assert_eq!(alternative(&v, false, true).unwrap(), ["Chiaro"]);
        v.tipo = TipoDecisione::Permesso { strumento: "Bash".into(), descrizione: "curl".into() };
        v.esito = "negato".into();
        assert_eq!(alternative(&v, true, false).unwrap(), ["consentito"]);
        v.tipo = TipoDecisione::Discussione { progetto: "sito".into() };
        v.esito = "accettata".into();
        assert_eq!(alternative(&v, true, false).unwrap(), ["rifiutata"]);
        v.tipo = TipoDecisione::Domanda { domande: vec![("Come?".into(), vec![])] };
        assert!(alternative(&v, true, false).is_err());
    }

    #[test]
    fn confronto_dalla_porta_della_variante_scelta_anche_dopo_una_revisione() {
        let mut v = voce(7, 2, 3);
        assert_eq!(confronto(&v), None);
        v.tipo = TipoDecisione::Mockup {
            domanda: "Quale tema?".into(),
            varianti: vec![
                Variante { nome: "Chiaro".into(), url: "http://localhost:5173/chiaro".into() },
                Variante { nome: "Scuro".into(), url: "https://[::1]/scuro".into() },
            ],
        };
        v.esito = "Modifica «Scuro»".into();
        assert_eq!(confronto(&v), Some((1, 443)));
        v.esito = "Approvato «Chiaro»".into();
        assert_eq!(confronto(&v), Some((0, 5173)));
        v.rivede = Some(6);
        v.esito = "Scuro".into();
        assert_eq!(confronto(&v), Some((1, 443)));
        v.esito = "Sconosciuta".into();
        assert_eq!(confronto(&v), None);
    }

    #[test]
    fn restano_foto_e_nomi_senza_porta_locale_o_con_nomi_oscurati() {
        let mut v = voce(7, 2, 3);
        v.esito = "Approvato «A»".into();
        for (url, altra) in [("", "B"), ("http://esempio.it:5173/", "B"), ("file:///pagina.html", "B"), ("http://localhost/", "…")] {
            v.tipo = TipoDecisione::Mockup {
                domanda: "Quale tema?".into(),
                varianti: vec![Variante { nome: "A".into(), url: url.into() }, Variante { nome: altra.into(), url: "http://localhost/".into() }],
            };
            assert_eq!(confronto(&v), None);
        }
    }

    #[test]
    fn la_revisione_del_mockup_invia_solo_il_nome_di_un_altra_variante() {
        let mut v = voce(7, 2, 3);
        v.tipo = TipoDecisione::Mockup {
            domanda: "Quale tema?".into(),
            varianti: ["Chiaro", "Scuro", "…"].map(|nome| Variante { nome: nome.into(), url: "http://localhost/".into() }).into(),
        };
        v.esito = "Approvato «Scuro»".into();
        assert_eq!(richiesta_revisione(&v, "Chiaro".into()), Some(Richiesta::RivediDecisione { voce: 7, nuova: "Chiaro".into() }));
        for nome in ["Scuro", "…", "Inesistente"] {
            assert_eq!(richiesta_revisione(&v, nome.into()), None);
        }
    }

    #[test]
    fn porta_raggiungibile_solo_finche_il_server_ascolta() {
        let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let porta = server.local_addr().unwrap().port();
        assert!(porta_raggiungibile(porta));
        drop(server);
        assert!(!porta_raggiungibile(porta));
    }

    #[test]
    fn foto_solo_con_nome_valido_e_file_presente() {
        let d = tempfile::tempdir().unwrap();
        let cartella = d.path().join("foto-mockup");
        std::fs::create_dir(&cartella).unwrap();
        for nome in ["../altra.png", "due..png", "foto.json", "altro nome.png", "ż.png"] {
            std::fs::write(cartella.join(nome), b"foto").unwrap();
            assert!(foto(d.path(), nome).is_none());
        }
        let nome = "A_1-2.png";
        assert!(foto(d.path(), nome).is_none());
        std::fs::write(cartella.join(nome), b"foto").unwrap();
        assert_eq!(foto(d.path(), nome), Some(cartella.join(nome)));
    }

    #[cfg(unix)]
    #[test]
    fn foto_senza_collegamenti_neppure_sulla_cartella() {
        use std::os::unix::fs::symlink;
        let d = tempfile::tempdir().unwrap();
        let cartella = d.path().join("foto-mockup");
        let fuori = tempfile::tempdir().unwrap();
        std::fs::create_dir(&cartella).unwrap();
        std::fs::write(fuori.path().join("x.png"), b"foto").unwrap();
        symlink(fuori.path().join("x.png"), cartella.join("x.png")).unwrap();
        assert!(foto(d.path(), "x.png").is_none());
        std::fs::rename(&cartella, d.path().join("prima")).unwrap();
        symlink(fuori.path(), cartella).unwrap();
        assert!(foto(d.path(), "x.png").is_none());
    }
}
