//! La pila accanto al coordinatore: le sessioni che aspettano l'utente, dalla più vecchia. Un clic
//! porta alla sessione; quando è risolta il tassello sparisce.

use std::collections::HashMap;
use std::time::Instant;

use gpui::{AnyElement, Context, FontWeight, MouseButton, Window, div, prelude::*, px, rgb};
use mosaico::Rett;

use crate::{Finestra, Suggerimento, lavoro, mosaico_vista::ATTESA, richieste::accorciato, temi::mescola};

const LARGA: f32 = 200.;
const TASSELLO: f32 = 34.;
const STACCO: f32 = 4.;
/// Sotto questa larghezza due tasselli affiancati non si leggono.
const MINIMO: f32 = 130.;
const ALTRE: f32 = 44.;
const FONDO: u32 = 0x38320f;
const TESTO: u32 = 0xfff4e0;

/// Che cosa aspetta una sessione: la cosa più vecchia, come nel riquadro al suo centro.
#[derive(Clone, Debug, PartialEq)]
pub struct Attesa {
    pub id: u64,
    /// Con `numero` distingue un'attesa dalla successiva della stessa sessione.
    pub tipo: &'static str,
    pub numero: u64,
    pub segno: &'static str,
    pub testo: String,
    /// Da quando, se il custode lo dice.
    pub da: Option<Instant>,
}

/// L'ordine di arrivo. Senza un'età dal custode conta quando la finestra ha visto l'attesa.
#[derive(Default)]
pub struct Pila(HashMap<(u64, &'static str, u64), Instant>);

impl Pila {
    pub fn aggiorna(&mut self, attese: Vec<Attesa>, ora: Instant) -> Vec<(Attesa, Instant)> {
        self.0.retain(|k, _| attese.iter().any(|a| (a.id, a.tipo, a.numero) == *k));
        let mut v: Vec<_> = attese
            .into_iter()
            .map(|a| {
                let da = *self.0.entry((a.id, a.tipo, a.numero)).or_insert(a.da.unwrap_or(ora));
                (a, da)
            })
            .collect();
        v.sort_by_key(|(a, da)| (*da, a.id));
        v
    }
}

/// Il posto del terminale e quello della pila dentro il pannello del coordinatore. È sempre
/// riservato: comparendo solo quando serve, a ogni attesa il terminale cambierebbe misura.
pub fn dividi(r: Rett) -> (Rett, Option<Rett>) {
    if r.w >= 700. {
        let w = r.w - LARGA - STACCO;
        return (Rett { w, ..r }, Some(Rett { x: r.x + w + STACCO, w: LARGA, ..r }));
    }
    if r.h < 200. {
        return (r, None);
    }
    let h = r.h - TASSELLO - STACCO;
    (Rett { h, ..r }, Some(Rett { y: r.y + h + STACCO, h: TASSELLO, ..r }))
}

/// Quanti tasselli si vedono; gli altri li conta l'ultimo posto. `in_fila`: affiancati.
fn visibili(n: usize, r: Rett, in_fila: bool) -> usize {
    let entrano = |spazio: f32, lato: f32| (((spazio + STACCO) / (lato + STACCO)) as usize).max(1);
    if in_fila {
        if n <= entrano(r.w, MINIMO) { n } else { entrano(r.w - ALTRE - STACCO, MINIMO) }
    } else {
        let tutti = entrano(r.h, TASSELLO);
        if n <= tutti { n } else { (tutti - 1).max(1) }
    }
}

fn eta(s: u64) -> String {
    match s {
        0..=59 => "ora".into(),
        60..=3599 => format!("{} min", s / 60),
        _ => format!("{} h", s / 3600),
    }
}

impl Finestra {
    /// Da chiamare a ogni disegno della finestra principale: la pila segue le attese vere.
    pub(crate) fn aggiorna_attese(&mut self) -> bool {
        let attese = self.tessere.iter().filter_map(|t| self.attesa_di(t.info.id)).collect();
        // L'età si conserva anche per quella che si ha davanti: se la si lascia, torna al suo posto.
        let tutte = self.pila_attese.aggiorna(attese, Instant::now());
        self.attese = tutte.into_iter().filter(|(a, _)| a.tipo == DECISIONE || !self.attesa_davanti(a.id)).collect();
        !self.attese.is_empty()
    }

    /// Porta alla sessione che aspetta, anche se era nella pila delle sospese o dietro a un'altra
    /// ingrandita. Il coordinatore non ha una tessera: ciò che non si vede nel suo
    /// terminale si decide in «Da fare».
    fn vai_all_attesa(&mut self, id: u64, tipo: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let del_coordinatore = self.coord.2 == Some(id);
        let nel_terminale = tipo == STATO || tipo == DECISIONE || self.va_nella_chat(id);
        if self.nella_separata(window) && !(del_coordinatore && nel_terminale) {
            self.mostra_principale(window, cx);
        }
        if !del_coordinatore {
            // Un filtro la nasconderebbe.
            self.filtro_tag = None;
            self.porta_avanti(id);
            // Con un'altra ingrandita resterebbe nella striscia: prende il suo posto.
            if self.primo_piano.attivo() && !self.primo_piano.contiene(id) {
                self.primo_piano.alterna(id);
            }
        }
        self.clic_tessera(id, window, cx);
        self.da_fare_aperto = del_coordinatore && !nel_terminale;
    }

    fn tassello(&self, a: &Attesa, da: Instant, w: f32, h: f32, forza: f32, cx: &Context<Self>) -> AnyElement {
        let (id, tipo) = (a.id, a.tipo);
        let nome = self.nome_di(id, "sessione");
        let spiega = format!("{nome}: {}", accorciato(&a.testo, 300));
        let testa = div()
            .flex()
            .gap_1()
            .whitespace_nowrap()
            .child(div().flex_none().text_color(rgb(ATTESA)).child(a.segno))
            .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().font_weight(FontWeight::SEMIBOLD).child(nome))
            .child(div().flex_none().text_color(rgb(0xe0d08a)).child(eta(da.elapsed().as_secs())))
            .children((tipo == DECISIONE).then(|| {
                div()
                    .id(("ignora-attesa", id))
                    .debug_selector(move || format!("ignora-attesa-{id}"))
                    .flex_none()
                    .px(px(3.))
                    .rounded_sm()
                    .text_color(rgb(0xe0d08a))
                    .hover(|d| d.bg(rgb(0x857420)).text_color(rgb(TESTO)))
                    .child("×")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Togli dall'elenco: non serve rispondere".into())).into())
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.ignora_attesa(id, cx)))
            }));
        div()
            .id(("attesa", id))
            .debug_selector(move || format!("attesa-{id}"))
            .flex_none()
            .w(px(w))
            .h(px(h))
            .px(px(6.))
            .overflow_hidden()
            .rounded_md()
            .border_1()
            .border_color(rgb(mescola(0x857420, ATTESA, forza)))
            .bg(rgb(mescola(FONDO, ATTESA, 0.35 * forza)))
            .text_color(rgb(TESTO))
            .font_family(".SystemUIFont")
            .text_size(px(12.))
            .line_height(px(16.))
            .cursor_pointer()
            .hover(|d| d.border_color(rgb(TESTO)))
            .child(testa)
            .when(h >= TASSELLO, |d| {
                let riga = a.testo.split_whitespace().collect::<Vec<_>>().join(" ");
                d.child(div().text_size(px(11.)).line_height(px(15.)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(accorciato(&riga, 80)))
            })
            .tooltip(move |_, cx| cx.new(|_| Suggerimento(spiega.clone())).into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.vai_all_attesa(id, tipo, window, cx);
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// L'utente non deve rispondere. Se la sessione chiede altro, ricompare.
    pub(crate) fn ignora_attesa(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(s) = self.schede.get_mut(&id) {
            s.aspetta.clear();
        }
        self.coll.manda(protocollo::Richiesta::IgnoraAttesa { id });
        cx.stop_propagation();
        cx.notify();
    }

    /// Le sessioni che hanno chiesto qualcosa nel testo, con la domanda.
    pub(crate) fn decisioni_nel_testo(&self) -> impl Iterator<Item = (u64, String)> + '_ {
        self.tessere.iter().filter_map(|t| self.attesa_di(t.info.id)).filter(|a| a.tipo == DECISIONE).map(|a| (a.id, a.testo))
    }

    /// Lo stato da mostrare: chi ha chiesto qualcosa nel testo aspetta l'utente, non un prompt.
    pub(crate) fn sintesi_vista(&self, id: u64, s: protocollo::Sintesi) -> protocollo::Sintesi {
        if s == protocollo::Sintesi::AspettaPrompt && self.schede.get(&id).is_some_and(|k| !k.aspetta.is_empty()) {
            protocollo::Sintesi::AspettaTe
        } else {
            s
        }
    }

    fn pulsazione(&self, cx: &Context<Self>) -> f32 {
        lavoro::fotogramma((!self.movimento_ridotto(cx)).then(|| self.retro_t0.elapsed().as_millis())).1
    }

    /// La pila disegnata in `r`, in colonna o in fila secondo la forma.
    pub(crate) fn pila_attese(&self, r: Rett, cx: &Context<Self>) -> AnyElement {
        let in_fila = r.h <= TASSELLO;
        let n = self.attese.len();
        let v = visibili(n, r, in_fila);
        let resto = n - v;
        let w = if in_fila {
            let libero = if resto > 0 { r.w - ALTRE - STACCO } else { r.w };
            ((libero + STACCO) / v.max(1) as f32 - STACCO).min(240.)
        } else {
            r.w
        };
        let forza = self.pulsazione(cx);
        let altre = (resto > 0).then(|| {
            div()
                .debug_selector(|| "attese-altre".into())
                .flex_none()
                .h(px(TASSELLO.min(r.h)))
                .when(in_fila, |d| d.w(px(ALTRE)))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(rgb(mescola(FONDO, ATTESA, 0.35 * forza)))
                .text_color(rgb(TESTO))
                .cursor_pointer()
                .child(if in_fila { format!("+{resto}") } else { format!("+{resto} altre") })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        if this.nella_separata(window) {
                            this.mostra_principale(window, cx);
                        }
                        this.da_fare_aperto = true;
                        cx.notify();
                    }),
                )
        });
        div()
            .debug_selector(|| "pila-attese".into())
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.w))
            .h(px(r.h))
            .overflow_hidden()
            .flex()
            .when(!in_fila, |d| d.flex_col())
            .gap(px(STACCO))
            .font_family(".SystemUIFont")
            .text_size(px(12.))
            .when(n == 0, |d| {
                d.items_center().justify_center().rounded_md().border_1().border_color(rgb(0x1d2a42)).text_color(rgb(0x6f7d96)).child("Niente ti aspetta")
            })
            .children(self.attese.iter().take(v).map(|(a, da)| self.tassello(a, *da, w, TASSELLO.min(r.h), forza, cx)))
            .children(altre)
            .into_any_element()
    }

    /// A coordinatore spento: i primi, su una riga, dentro la sua barra.
    pub(crate) fn attese_in_riga(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let forza = self.pulsazione(cx);
        self.attese.iter().take(3).map(|(a, da)| self.tassello(a, *da, 170., 20., forza, cx)).collect()
    }
}

/// Il tipo di chi aspetta nel terminale, senza una richiesta che la finestra conosca.
pub const STATO: &str = "Aspetta te";
/// Chi ha finito il turno chiedendo qualcosa nel testo («Procedo?»). Resta in elenco anche se è la
/// sessione davanti: si risponde scrivendo, e finché non lo si fa è in sospeso.
pub const DECISIONE: &str = "Aspetta una tua decisione";

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn attesa(id: u64, tipo: &'static str, numero: u64, da: Option<Instant>) -> Attesa {
        Attesa { id, tipo, numero, segno: "?", testo: String::new(), da }
    }

    #[test]
    fn la_piu_vecchia_sta_in_testa_e_chi_e_risolta_esce() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut p = Pila::default();
        let ids = |v: Vec<(Attesa, Instant)>| v.into_iter().map(|(a, _)| a.id).collect::<Vec<_>>();
        assert_eq!(ids(p.aggiorna(vec![attesa(4, "a", 1, None)], s(1))), [4]);
        assert_eq!(ids(p.aggiorna(vec![attesa(2, "a", 2, None), attesa(4, "a", 1, None)], s(2))), [4, 2]);
        // L'età vera, se c'è, vale più dell'arrivo.
        assert_eq!(ids(p.aggiorna(vec![attesa(9, "a", 3, Some(t)), attesa(2, "a", 2, None), attesa(4, "a", 1, None)], s(3))), [9, 4, 2]);
        // Risolta la prima, la nuova domanda della stessa sessione si rimette in coda.
        assert_eq!(ids(p.aggiorna(vec![attesa(4, "a", 7, None), attesa(2, "a", 2, None)], s(4))), [2, 4]);
        assert_eq!(ids(p.aggiorna(vec![], s(5))), Vec::<u64>::new());
        assert!(p.0.is_empty());
    }

    #[test]
    fn terminale_e_pila_non_si_toccano_e_riempiono_il_pannello() {
        for (w, h) in [(1392., 180.), (760., 120.), (380., 800.), (300., 420.), (264., 296.)] {
            let r = Rett { x: 8., y: 50., w, h };
            let (t, p) = dividi(r);
            let p = p.unwrap();
            assert!(t.x == r.x && t.y == r.y, "la testata col menu resta dov'è");
            assert!(p.x >= t.x + t.w || p.y >= t.y + t.h, "{t:?} {p:?}");
            assert!((p.x + p.w - r.x - r.w).abs() < 0.01 && (p.y + p.h - r.y - r.h).abs() < 0.01);
            assert!(t.w >= 260. && t.h >= 116.);
        }
        let stretto = Rett { x: 0., y: 0., w: 400., h: 120. };
        assert_eq!(dividi(stretto), (stretto, None), "il terminale viene prima");
    }

    #[test]
    fn quelle_che_non_entrano_si_contano() {
        let colonna = Rett { x: 0., y: 0., w: LARGA, h: 116. };
        assert_eq!([1, 3, 4, 9].map(|n| visibili(n, colonna, false)), [1, 3, 2, 2]);
        let fila = Rett { x: 0., y: 0., w: 376., h: TASSELLO };
        assert_eq!([1, 2, 3, 9].map(|n| visibili(n, fila, true)), [1, 2, 2, 2]);
        assert_eq!(visibili(5, Rett { w: 100., ..fila }, true), 1);
        assert_eq!([5, 60, 3599, 7300].map(eta), ["ora", "1 min", "59 min", "2 h"]);
    }
}
