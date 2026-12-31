//! I terminali di servizio: shell dell'utente fuori dal mosaico, quante ne servono. Ognuna ha la sua
//! finestra libera sopra le sessioni, che si sposta dal titolo e non blocca niente, e si riduce a un
//! pulsante nella striscia in basso.

use gpui::{AnyElement, Context, CursorStyle, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Window, div, prelude::*, px, rgb};
use mosaico::Rett;
use protocollo::{Info, Richiesta};
use std::time::{Duration, Instant};

use crate::disposizione::Gesto;
use crate::sovrapposta::Sopra;
use crate::{Finestra, Suggerimento, Tessera, richieste::accorciato};

const TEAL: u32 = 0x5ee0d0;

/// Quanti posti ha il ventaglio: oltre, le finestre ripartono dal primo.
const POSTI: usize = 8;

/// La striscia dei pulsanti, sotto le sessioni finché c'è un terminale: così non coprono niente e
/// ridurre una finestra non sposta il mosaico.
pub(crate) const STRISCIA: f32 = 30.;

/// Sotto la barra dell'app.
const CIMA: f32 = 44.;
const TITOLO: f32 = 32.;
/// Fra una finestra e la seguente nel ventaglio: resta scoperto il titolo.
const PASSO: f32 = 34.;
const MINIMA: (f32, f32) = (340., 180.);

/// Un terminale di servizio e la sua finestra.
pub(crate) struct Libero {
    pub(crate) t: Tessera,
    /// Il posto nel ventaglio, stabile finché vive.
    posto: usize,
    /// Dove l'ha messa l'utente; senza, sta nel ventaglio.
    rett: Option<Rett>,
    pub(crate) ridotto: bool,
    /// Il custode sa che ha la tastiera: finché è così non lo chiude come inutilizzato.
    in_uso: bool,
}

/// Chi riceve i tasti quando niente copre le sessioni.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Fuoco {
    #[default]
    Mosaico,
    /// Un terminale chiesto e non ancora arrivato: i tasti non vanno a nessun altro.
    Atteso,
    Su(u64),
}

/// Lo spazio in cui le finestre possono stare: tutte intere, fra la barra e la striscia.
fn spazio(vw: f32, vh: f32) -> Rett {
    Rett { x: 8., y: CIMA, w: (vw - 16.).max(1.), h: (vh - CIMA - STRISCIA - 4.).max(1.) }
}

/// Riporta `r` nello spazio, senza scendere sotto la misura leggibile finché ci sta.
fn dentro(r: Rett, vw: f32, vh: f32) -> Rett {
    let a = spazio(vw, vh);
    let (w, h) = (r.w.max(MINIMA.0).min(a.w), r.h.max(MINIMA.1).min(a.h));
    Rett { x: r.x.min(a.x + a.w - w).max(a.x), y: r.y.min(a.y + a.h - h).max(a.y), w, h }
}

/// Il posto numero `i` del ventaglio.
fn ventaglio(i: usize, vw: f32, vh: f32) -> Rett {
    let a = spazio(vw, vh);
    let (w, h) = ((a.w * 0.55).clamp(MINIMA.0, 960.).min(a.w), (a.h * 0.55).clamp(MINIMA.1, 560.).min(a.h));
    let i = i % POSTI;
    // Il passo si stringe se otto finestre non ci stanno: l'ultima resta comunque intera.
    let passo = |libero: f32| PASSO.min(libero / (POSTI - 1) as f32);
    let (dx, dy) = (passo(a.w - w), passo(a.h - h));
    let (x0, y0) = ((a.w - w - dx * 7.) / 2., (a.h - h - dy * 7.) / 2.);
    Rett { x: a.x + x0 + dx * i as f32, y: a.y + y0 + dy * i as f32, w, h }
}

impl Finestra {
    /// Un terminale nuovo, nella cartella della sessione attiva o nella casa dell'utente. Una
    /// sessione bloccata non presta la sua cartella.
    pub(crate) fn nuovo_terminale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cartella = self.attivo.and_then(|id| self.tessera(id)).filter(|t| !t.info.sola_lettura && !t.info.coordinatore).map(|t| t.info.cartella.clone());
        self.chiedi_terminale(Richiesta::ApriServizio { cartella }, window, cx);
    }

    /// Chiede un terminale al custode: la sua finestra compare quando arriva.
    pub(crate) fn chiedi_terminale(&mut self, r: Richiesta, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if !self.collegato {
            self.avviso = Some(("Custode non raggiungibile: il terminale non si può aprire.".into(), Instant::now()));
            return;
        }
        // Uno per volta: due risposte in arrivo non si distinguerebbero.
        if !self.libero_atteso {
            self.libero_atteso = true;
            self.libero_chiesto = Some(Instant::now());
            self.coll.manda(r);
        }
        self.libero_annullato = false;
        self.scopri(window, cx);
        self.fuoco_terminale = Fuoco::Atteso;
    }

    /// La tastiera torna alla finestra e ciò che la copriva si chiude; l'editor no.
    fn scopri(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.sopra, Some(Sopra::Editor { .. })) {
            self.sopra = None;
        }
        self.ricerca = None;
        self.pannello = None;
        self.mockup.riprendi_tasti();
        // Una sessione chiesta prima non riprende la tastiera quando arriva.
        self.da_attivare.clear();
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Il pulsante «Terminale» nella barra: apre a ventaglio quelli ridotti; se sono già tutti
    /// aperti li riduce; se non ce n'è ne chiede uno.
    pub(crate) fn mostra_terminali(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Editor { .. })) {
            return;
        }
        if self.liberi.is_empty() {
            return self.nuovo_terminale(window, cx);
        }
        // Coperti da altro non si vedono: si scoprono, non si riducono.
        let riduci = !self.mosaico_coperto() && self.liberi.iter().all(|l| !l.ridotto);
        self.scopri(window, cx);
        // L'ordine del ventaglio lascia scoperti tutti i titoli.
        self.liberi.sort_by_key(|l| l.posto);
        for l in &mut self.liberi {
            l.ridotto = riduci;
        }
        self.fuoco_al_primo();
    }

    /// La tastiera al terminale più in vista, o alle sessioni se sono tutti ridotti.
    fn fuoco_al_primo(&mut self) {
        self.fuoco_terminale = self.liberi.iter().rev().find(|l| !l.ridotto).map_or(Fuoco::Mosaico, |l| Fuoco::Su(l.t.info.id));
    }

    /// Porta davanti la finestra di `id`, aprendola se era ridotta, e le dà la tastiera.
    pub(crate) fn mostra_terminale(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.liberi.iter().position(|l| l.t.info.id == id) else { return };
        let mut l = self.liberi.remove(i);
        l.ridotto = false;
        self.liberi.push(l);
        self.scopri(window, cx);
        self.fuoco_terminale = Fuoco::Su(id);
    }

    fn riduci_terminale(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(l) = self.liberi.iter_mut().find(|l| l.t.info.id == id) {
            l.ridotto = true;
        }
        self.fuoco_al_primo();
        self.scopri(window, cx);
    }

    /// Il custode ha risposto con un errore mentre si aspettava un terminale: non si aspetta più.
    /// Se l'errore era di altro, il terminale si accoglie comunque quando arriva.
    pub(crate) fn terminale_rifiutato(&mut self) {
        if std::mem::take(&mut self.libero_atteso) && self.fuoco_terminale == Fuoco::Atteso {
            self.fuoco_al_primo();
        }
    }

    /// Un terminale di accesso chiesto dalla sessione `da`: davanti e con la tastiera se è quella
    /// attiva, altrimenti fra i ridotti, perché non riceva ciò che si scrive altrove.
    pub(crate) fn terminale_di_accesso(&mut self, terminale: u64, da: u64) {
        let Some(i) = self.liberi.iter().position(|l| l.t.info.id == terminale) else {
            self.accesso_atteso = Some((terminale, da));
            return;
        };
        let davanti = self.attivo == Some(da);
        let nome = self.tessera(da).map(|t| t.info.nome.clone()).unwrap_or_default();
        self.avviso = Some((if davanti {
            "Completa l'accesso nel terminale: la sessione riparte da sola.".into()
        } else {
            format!("«{nome}» chiede l'accesso: completa il terminale qui sotto.")
        }, Instant::now()));
        if davanti {
            let mut l = self.liberi.remove(i);
            l.ridotto = false;
            self.liberi.push(l);
            self.fuoco_terminale = Fuoco::Su(terminale);
        }
    }

    /// Il terminale è arrivato dal custode (solo se l'ha chiesto questa finestra).
    pub(crate) fn libero_aperto(&mut self, info: Info) {
        let id = info.id;
        if let Some((_, da)) = self.accesso_atteso.take_if(|(t, _)| *t == id) {
            let posto = (0..).find(|p| self.liberi.iter().all(|l| l.posto != *p)).unwrap_or_default();
            self.liberi.push(Libero { t: Tessera::nuova(info), posto, rett: None, ridotto: true, in_uso: false });
            self.terminale_di_accesso(id, da);
            self.coll.manda(Richiesta::Schermo { id });
            return;
        }
        let deploy = self.deploy.values().any(|(d, _)| d.terminale == Some(id));
        if !deploy {
            // Quello di un'altra finestra non è nostro.
            let Some(chiesto) = self.libero_chiesto.take() else { return };
            if chiesto.elapsed() >= Duration::from_secs(10) {
                return self.terminale_rifiutato();
            }
            self.libero_atteso = false;
            if std::mem::take(&mut self.libero_annullato) {
                self.coll.manda(Richiesta::Chiudi { id });
                return;
            }
        }
        let posto = (0..).find(|p| self.liberi.iter().all(|l| l.posto != *p)).unwrap_or_default();
        // Un deploy sta fra i pulsanti in basso: non copre le sessioni né prende la tastiera.
        self.liberi.push(Libero { t: Tessera::nuova(info), posto, rett: None, ridotto: deploy, in_uso: false });
        if !deploy {
            self.fuoco_terminale = Fuoco::Su(id);
        }
        self.coll.manda(Richiesta::Schermo { id });
    }

    /// Il terminale è uscito: la tastiera, se era sua, passa al prossimo aperto o alle sessioni.
    pub(crate) fn libero_uscito(&mut self, id: u64) -> bool {
        let prima = self.liberi.len();
        self.liberi.retain(|l| l.t.info.id != id);
        if self.fuoco_terminale == Fuoco::Su(id) {
            self.fuoco_al_primo();
        }
        self.liberi.len() < prima
    }

    /// Dopo una riconnessione restano i terminali che il custode ha ancora.
    pub(crate) fn terminali_vivi(&mut self, sessioni: &[Info]) {
        self.liberi.retain(|l| sessioni.iter().any(|i| i.id == l.t.info.id));
        self.accesso_atteso = None;
        // Una richiesta partita prima della caduta non avrà più risposta.
        self.libero_atteso = false;
        self.libero_annullato = false;
        match self.fuoco_terminale {
            Fuoco::Su(id) if self.liberi.iter().any(|l| l.t.info.id == id) => {}
            Fuoco::Mosaico => {}
            _ => self.fuoco_al_primo(),
        }
        for l in &mut self.liberi {
            l.in_uso = false;
            self.coll.manda(Richiesta::Schermo { id: l.t.info.id });
        }
    }

    pub(crate) fn quanti_terminali(&self) -> usize {
        self.liberi.len()
    }

    /// I tasti vanno a un terminale (o a quello in arrivo) e non alle sessioni?
    pub(crate) fn tastiera_ai_terminali(&self) -> bool {
        self.fuoco_terminale != Fuoco::Mosaico && !self.mosaico_coperto()
    }

    /// Il terminale che riceve i tasti.
    pub(crate) fn terminale_attivo(&self) -> Option<&Tessera> {
        let Fuoco::Su(id) = self.fuoco_terminale else { return None };
        self.liberi.iter().find(|l| l.t.info.id == id && self.tastiera_ai_terminali()).map(|l| &l.t)
    }

    pub(crate) fn al_terminale(&self, bytes: &[u8]) {
        if let Some(t) = self.terminale_attivo() {
            use base64::Engine as _;
            self.coll.manda(Richiesta::Tasti { id: t.info.id, b64: base64::engine::general_purpose::STANDARD.encode(bytes), prompt: None });
        }
    }

    /// ⌘W con la tastiera su un terminale: la shell muore.
    pub(crate) fn chiudi_terminale(&mut self, cx: &mut Context<Self>) {
        match self.fuoco_terminale {
            Fuoco::Su(id) => self.termina_terminale(id),
            // Ancora in arrivo: lo si chiude appena il custode lo annuncia.
            Fuoco::Atteso => {
                self.libero_annullato = self.libero_atteso;
                self.fuoco_al_primo();
            }
            Fuoco::Mosaico => {}
        }
        cx.notify();
    }

    /// Chiude il terminale `id`. Un deploy in corso si fermerebbe a metà: serve un secondo clic.
    fn termina_terminale(&mut self, id: u64) {
        let in_corso = self.deploy.values().any(|(d, _)| d.terminale == Some(id));
        if in_corso && self.terminale_da_chiudere.replace(id) != Some(id) {
            self.avviso = Some(("Qui c'è un deploy in corso: chiudi di nuovo per interromperlo.".into(), Instant::now()));
            return;
        }
        self.terminale_da_chiudere = None;
        self.coll.manda(Richiesta::Chiudi { id });
        self.libero_uscito(id);
    }

    fn pulsante_chiudi_terminale(&self, id: u64, nome: &'static str, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        div()
            .id((nome, id))
            .debug_selector(move || format!("{nome}-{id}"))
            .role(gpui::Role::Button)
            .flex_none()
            .px_2()
            .rounded_sm()
            .cursor_pointer()
            .text_color(rgb(if self.terminale_da_chiudere == Some(id) { 0xff8f8f } else { 0xc8d3e6 }))
            .hover(|d| d.bg(rgb(0xc44b4b)).text_color(rgb(0xffffff)))
            .child("×")
            .tooltip(|_, cx| cx.new(|_| Suggerimento("Chiudi il terminale e ciò che sta eseguendo".into())).into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.termina_terminale(id);
                    cx.notify();
                }),
            )
    }

    /// L'altezza che resta alle sessioni, sopra la striscia dei terminali.
    pub(crate) fn altezza_mosaico(&self, vh: f32) -> f32 {
        if self.liberi.is_empty() { vh } else { vh - STRISCIA }
    }

    fn rett_terminale(&self, l: &Libero, vw: f32, vh: f32) -> Rett {
        l.rett.map_or_else(|| ventaglio(l.posto, vw, vh), |r| dentro(r, vw, vh))
    }

    /// Il punto cade su un terminale aperto o sulla striscia, e non sulle sessioni sotto?
    pub(crate) fn sui_terminali(&self, p: Point<Pixels>, window: &Window) -> bool {
        let v = window.viewport_size();
        let (vw, vh, x, y) = (f32::from(v.width), f32::from(v.height), f32::from(p.x), f32::from(p.y));
        !self.liberi.is_empty() && y >= vh - STRISCIA
            || self.liberi.iter().filter(|l| !l.ridotto).any(|l| {
                let r = self.rett_terminale(l, vw, vh);
                (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y)
            })
    }

    /// Sposta o ridimensiona una finestra durante il trascinamento.
    pub(crate) fn trascina_terminale(&mut self, id: u64, misura: bool, iniziale: Rett, delta: Point<Pixels>, window: &Window) {
        let v = window.viewport_size();
        let (vw, vh, dx, dy) = (f32::from(v.width), f32::from(v.height), f32::from(delta.x), f32::from(delta.y));
        let r = if misura {
            // L'angolo si ferma al bordo dello spazio: la finestra non scivola indietro.
            let a = spazio(vw, vh);
            Rett { w: (iniziale.w + dx).min(a.x + a.w - iniziale.x), h: (iniziale.h + dy).min(a.y + a.h - iniziale.y), ..iniziale }
        } else {
            Rett { x: iniziale.x + dx, y: iniziale.y + dy, ..iniziale }
        };
        if let Some(l) = self.liberi.iter_mut().find(|l| l.t.info.id == id) {
            l.rett = Some(dentro(r, vw, vh));
        }
    }

    /// Le finestre aperte, l'ultima davanti, e la striscia dei pulsanti.
    pub(crate) fn viste_terminali(&mut self, (vw, vh): (f32, f32), f: f32, rapporto: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.liberi.is_empty() {
            return Vec::new();
        }
        let ridimensiona = matches!(self.gesto, Some(Gesto::Terminale { misura: true, .. }));
        let attivo = self.terminale_attivo().map(|t| t.info.id);
        let f = f.clamp(11., 14.);
        let (cw, ch) = (rapporto * f, (f * 1.3).round());
        for l in &mut self.liberi {
            let r = l.rett.map_or_else(|| ventaglio(l.posto, vw, vh), |r| dentro(r, vw, vh));
            let in_uso = attivo == Some(l.t.info.id);
            if std::mem::replace(&mut l.in_uso, in_uso) != in_uso {
                self.coll.manda(Richiesta::Ferma { id: l.t.info.id, ferma: in_uso });
            }
            let misure = ((((r.w - 22.) / cw) as u16).max(10), (((r.h - TITOLO - 12.) / ch) as u16).max(3));
            // Durante il trascinamento la shell riscriverebbe il prompt a ogni passo.
            if !l.ridotto && !ridimensiona && l.t.inviate != misure {
                l.t.inviate = misure;
                self.coll.manda(Richiesta::Dimensione { id: l.t.info.id, cols: misure.0, righe: misure.1 });
            }
        }
        let mut viste: Vec<AnyElement> =
            self.liberi.iter().filter(|l| !l.ridotto).map(|l| self.vista_terminale(l, self.rett_terminale(l, vw, vh), attivo == Some(l.t.info.id), (f, ch), cx)).collect();
        viste.push(self.striscia_terminali(cx));
        viste
    }

    fn vista_terminale(&self, l: &Libero, r: Rett, attivo: bool, (f, ch): (f32, f32), cx: &Context<Self>) -> AnyElement {
        // Fondo scuro fisso: testo e colori di «Notte», qualunque sia il tema.
        let tema = crate::temi::notte();
        let (id, g) = (l.t.info.id, &l.t.griglia);
        let linee: Vec<_> = g
            .linee
            .iter()
            .enumerate()
            .map(|(i, riga)| {
                let cur = g.cursore.filter(|c| attivo && g.scorrimento == 0 && c.0 == i as u16).map(|c| c.1 as usize);
                crate::powerline::riga(crate::riga_stilizzata(riga, None, cur, &g.link_in_riga(i as u16), &tema), ch)
            })
            .collect();
        let prendi = move |misura: bool| {
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.mostra_terminale(id, window, cx);
                this.ancora = None;
                this.gesto = Some(Gesto::Terminale { id, misura, iniziale: r, presa: ev.position, mosso: false });
            })
        };
        let titolo = div()
            .debug_selector(move || format!("terminale-titolo-{id}"))
            .flex_none()
            .h(px(TITOLO))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .bg(rgb(if attivo { 0x1d3a63 } else { 0x13223a }))
            .cursor(CursorStyle::OpenHand)
            .font_family(".SystemUIFont")
            .text_size(px(12.))
            .text_color(rgb(if attivo { 0xe8f0ff } else { 0x9fb0c8 }))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(format!("▣ {}", l.t.info.nome)))
            .children((r.w > 520.).then(|| div().flex_none().text_color(rgb(0x9fb0c8)).child(crate::scorciatoie::etichetta("— riduce · ⌘W o × chiude").into_owned())))
            .on_mouse_down(MouseButton::Left, prendi(false))
            .child(
                div()
                    .id(("terminale-riduci", id))
                    .debug_selector(move || format!("terminale-riduci-{id}"))
                    .role(gpui::Role::Button)
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x2a4a78)))
                    .child("—")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Riduci a un pulsante in basso: il terminale resta vivo".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.riduci_terminale(id, window, cx);
                        }),
                    ),
            )
            .child(self.pulsante_chiudi_terminale(id, "terminale-chiudi", cx));
        div()
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.w))
            .h(px(r.h))
            .debug_selector(move || format!("finestra-terminale-{id}"))
            .occlude()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if attivo { TEAL } else { 0x3a5680 }))
            .bg(rgb(0x0d1a2e))
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.mostra_terminale(id, window, cx);
                }),
            )
            .on_scroll(cx.listener(move |this, ev: &gpui::ScrollEvent, _, cx| {
                cx.stop_propagation();
                this.scorri(id, ev);
            }))
            .on_drop(cx.listener(move |this, file: &gpui::ExternalPaths, window, cx| {
                this.mostra_terminale(id, window, cx);
                this.ricevi_file(id, file, window, cx);
            }))
            .child(titolo)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .px(px(10.))
                    .pt(px(6.))
                    .font_family(self.carattere.clone())
                    .text_size(px(f))
                    .line_height(px(ch))
                    .text_color(rgb(tema.testo))
                    .children(linee),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .size(px(16.))
                    .debug_selector(move || format!("terminale-angolo-{id}"))
                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                    .child(div().absolute().right(px(3.)).bottom(px(3.)).size(px(7.)).border_r_2().border_b_2().border_color(rgb(0x58769c)))
                    .on_mouse_down(MouseButton::Left, prendi(true)),
            )
            .into_any_element()
    }

    /// I terminali ridotti, a destra in basso, e «+ Nuovo».
    fn striscia_terminali(&self, cx: &Context<Self>) -> AnyElement {
        let mut ridotti: Vec<&Libero> = self.liberi.iter().filter(|l| l.ridotto).collect();
        ridotti.sort_by_key(|l| l.posto);
        let pulsante = |nome: String, testo: String, vivo: bool| {
            div()
                .id(gpui::SharedString::from(nome.clone()))
                .debug_selector(move || nome)
                .role(gpui::Role::Button)
                .min_w_0()
                .px_2()
                .py(px(2.))
                .rounded_md()
                .border_1()
                .border_color(rgb(if vivo { TEAL } else { 0x294366 }))
                .bg(rgb(0x13223a))
                .text_color(rgb(if vivo { 0xe8f0ff } else { 0x9fb0c8 }))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(0x1d3a63)))
                .flex()
                .items_center()
                .child(div().min_w_0().truncate().child(testo))
        };
        div()
            .absolute()
            .left(px(8.))
            .right(px(8.))
            .bottom(px(3.))
            .h(px(STRISCIA - 5.))
            .flex()
            .justify_end()
            .items_center()
            .gap_2()
            .font_family(".SystemUIFont")
            .text_size(px(12.))
            .children(ridotti.into_iter().map(|l| {
                let id = l.t.info.id;
                pulsante(format!("terminale-{id}"), format!("▣ {}", accorciato(&l.t.info.nome, 18)), true).pr(px(2.)).child(self.pulsante_chiudi_terminale(id, "terminale-via", cx)).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.mostra_terminale(id, window, cx);
                    }),
                )
            }))
            .child(pulsante("terminale-nuovo".into(), "+ Nuovo".into(), false).flex_none().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.nuovo_terminale(window, cx);
                }),
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChiudiSessione, Impostazioni, collegamento::Collegamento};
    use protocollo::Evento;
    use std::path::PathBuf;

    fn info(id: u64, libera: bool, sola_lettura: bool) -> Info {
        Info {
            id,
            cartella: format!("/progetti/p{id}").into(),
            nome: format!("p{id}"),
            uuid: format!("prova-{id}"),
            sintesi: protocollo::Sintesi::AspettaPrompt,
            libera,
            coordinatore: false,
            sola_lettura,
            locale: None,
            codex: false,
            goose: false,
        }
    }

    /// Un clic su un comando evidenziato lo scrive in un terminale; da una sessione bloccata no.
    #[gpui::test]
    fn clic_su_un_comando_lo_scrive_in_un_terminale(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for (id, bloccata) in [(1, false), (2, true)] {
                f.evento(Evento::Aperta { info: info(id, false, bloccata) });
                let linea = protocollo::Linea { t: "Lancia `gh auth login` ora".into(), ..Default::default() };
                f.evento(Evento::Righe {
                    id, cols: 60, righe: 1, cursore: None, completo: true,
                    linee: vec![(0, linea)], app_cursore: false, scorrimento: 0,
                });
            }
            f
        });
        cx.run_until_parked();
        for (id, atteso) in [(1, vec!["gh auth login".to_string()]), (2, vec![])] {
            let p = vista.update(cx, |f, _| {
                let ((x, y), (cw, ch)) = (f.origine_testo(id).unwrap(), f.celle[&id]);
                gpui::point(px(x + cw * 10.5), px(y + ch * 0.5))
            });
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
            let chiesti: Vec<_> = richieste.try_iter().filter_map(|r| match r {
                Richiesta::ApriLibero { da, comando, avvia: true } if da == id => Some(comando),
                _ => None,
            }).collect();
            assert_eq!(chiesti, atteso, "sessione {id}");
            vista.update(cx, |f, cx| {
                assert_eq!(f.fuoco_terminale, if id == 1 { Fuoco::Atteso } else { Fuoco::Mosaico });
                assert_eq!(f.avviso.is_some(), id == 2);
                f.fuoco_terminale = Fuoco::Mosaico;
                cx.notify();
            });
            cx.run_until_parked();
        }
    }

    /// Il link di accesso va nel browser vero; da una sessione bloccata apre invece il terminale,
    /// che prende la tastiera solo se la sessione è quella attiva.
    #[gpui::test]
    fn accesso_nel_browser_o_nel_terminale(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for (id, libera, bloccata) in [(1, false, false), (2, false, true)] {
                f.evento(Evento::Aperta { info: info(id, libera, bloccata) });
            }
            f.attiva(2);
            f
        });
        let link = |url: &str| crate::link::Link { indirizzo: url.into(), tratti: vec![], comando: false, proposto: false };
        let accessi = || richieste.try_iter().filter_map(|r| match r { Richiesta::Accedi { id } => Some(id), _ => None }).collect::<Vec<_>>();
        vista.update_in(cx, |f, window, cx| {
            f.apri_link(1, link("https://claude.ai/oauth/authorize?z-1"), window, cx);
            assert!(f.sopra.is_none() && f.avviso.take().is_some_and(|a| a.0.contains("browser")));
            assert_eq!(accessi(), Vec::<u64>::new());
            f.apri_link(2, link("https://claude.ai/oauth/authorize?z-1"), window, cx);
            assert!(f.sopra.is_none());
            assert_eq!(accessi(), vec![2]);

            f.evento(Evento::Accesso { terminale: 7, da: 2 });
            assert_eq!(f.fuoco_terminale, Fuoco::Mosaico, "prima deve arrivare");
            f.evento(Evento::Aperta { info: info(7, true, false) });
            assert_eq!((f.fuoco_terminale, f.liberi[0].ridotto), (Fuoco::Su(7), false));
            f.evento(Evento::Uscita { id: 7 });
            assert_eq!(f.fuoco_terminale, Fuoco::Mosaico);

            f.attiva(1);
            f.evento(Evento::Accesso { terminale: 8, da: 2 });
            f.evento(Evento::Aperta { info: info(8, true, false) });
            assert_eq!((f.fuoco_terminale, f.liberi[0].ridotto), (Fuoco::Mosaico, true));
            // Chiesto di nuovo dalla sessione attiva: lo stesso terminale viene davanti.
            f.attiva(2);
            f.evento(Evento::Accesso { terminale: 8, da: 2 });
            assert_eq!((f.fuoco_terminale, f.liberi[0].ridotto), (Fuoco::Su(8), false));
            f.evento(Evento::Uscita { id: 8 });
            f.apri_link(1, link("https://example.com/progetto"), window, cx);
            assert!(matches!(f.sopra, Some(crate::sovrapposta::Sopra::Pagina(_))));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("pagina-nel-browser").is_some(), "da una pagina si passa sempre al browser");
    }

    #[gpui::test]
    fn piu_terminali_dalla_barra(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f.evento(Evento::Aperta { info: info(1, false, false) });
            f.evento(Evento::Aperta { info: info(2, false, true) });
            f.attiva(1);
            f
        });
        cx.run_until_parked();
        let premi = |cx: &mut gpui::VisualTestContext, nome: &'static str| {
            let p = cx.debug_bounds(nome).unwrap_or_else(|| panic!("manca {nome}")).center();
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
        };
        let aperture = || richieste.try_iter().filter_map(|r| match r {
            Richiesta::ApriServizio { cartella } => Some(cartella),
            _ => None,
        }).collect::<Vec<_>>();
        let arriva = |cx: &mut gpui::VisualTestContext, id| {
            vista.update(cx, |f, cx| { f.evento(Evento::Aperta { info: info(id, true, false) }); cx.notify(); });
            cx.run_until_parked();
        };
        let in_vista = |cx: &mut gpui::VisualTestContext| vista.update(cx, |f, _| {
            f.terminale_attivo().map(|t| t.info.id)
        });
        let tasti_a = || richieste.try_iter().filter_map(|r| match r { Richiesta::Tasti { id, .. } => Some(id), _ => None }).collect::<Vec<_>>();

        // Il primo si apre nella cartella della sessione attiva.
        premi(cx, "terminali");
        assert_eq!(aperture(), [Some(PathBuf::from("/progetti/p1"))]);
        arriva(cx, 11);
        assert_eq!(in_vista(cx), Some(11));
        // Un secondo resta accanto al primo; mentre arriva, i tasti non vanno a quello di prima.
        premi(cx, "terminale-nuovo");
        cx.simulate_keystrokes("enter");
        assert!(tasti_a().is_empty());
        arriva(cx, 12);
        assert_eq!(in_vista(cx), Some(12));
        premi(cx, "terminale-titolo-11");
        cx.simulate_keystrokes("enter");
        assert_eq!(tasti_a(), [11]);
        // «—» lo riduce a un pulsante, senza fermarlo, e la tastiera passa all'altro.
        premi(cx, "terminale-riduci-11");
        assert_eq!(in_vista(cx), Some(12));
        assert!(cx.debug_bounds("finestra-terminale-11").is_none());
        premi(cx, "terminale-11");
        assert_eq!(in_vista(cx), Some(11));
        // Tutti aperti: il pulsante nella barra li riduce, e un altro clic li riapre a ventaglio.
        premi(cx, "terminali");
        assert_eq!(in_vista(cx), None);
        assert!(cx.debug_bounds("terminale-11").is_some() && cx.debug_bounds("terminale-12").is_some());
        premi(cx, "terminali");
        assert_eq!((in_vista(cx), aperture().len()), (Some(12), 0));
        let (a, b) = (cx.debug_bounds("finestra-terminale-11").unwrap(), cx.debug_bounds("finestra-terminale-12").unwrap());
        assert!(b.top() - a.top() >= px(TITOLO) && a.size == b.size, "il titolo di sotto resta scoperto: {a:?} {b:?}");
        // ⌘W chiude solo quello con la tastiera e passa all'altro.
        premi(cx, "terminale-titolo-11");
        assert!(!richieste.try_iter().any(|r| matches!(r, Richiesta::Chiudi { .. })));
        cx.dispatch_action(ChiudiSessione);
        cx.run_until_parked();
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Chiudi { id: 11 })));
        assert_eq!(in_vista(cx), Some(12));
        // Uscito l'ultimo si torna al mosaico.
        vista.update(cx, |f, cx| { f.evento(Evento::Uscita { id: 12 }); cx.notify(); });
        cx.run_until_parked();
        vista.update(cx, |f, _| assert!(f.fuoco_terminale == Fuoco::Mosaico && f.liberi.is_empty()));
        // Un rifiuto del custode non lascia la finestra ad aspettare: si può riprovare subito.
        for _ in 0..2 {
            premi(cx, "terminali");
            assert_eq!(aperture().len(), 1);
            vista.update(cx, |f, cx| { f.evento(Evento::Errore { messaggio: "terminale libero: rifiutato".into() }); cx.notify(); });
            cx.run_until_parked();
            vista.update(cx, |f, _| assert_eq!(f.fuoco_terminale, Fuoco::Mosaico));
        }
        // Da una sessione bloccata non si parte dalla sua cartella.
        vista.update(cx, |f, cx| { f.attiva(2); cx.notify(); });
        cx.run_until_parked();
        premi(cx, "terminali");
        assert_eq!(aperture(), [None]);
    }

    /// La × c'è sulla finestra e sul pulsante in basso; un deploy in corso chiede un secondo clic.
    #[gpui::test]
    fn i_terminali_si_chiudono_con_la_x(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f.evento(Evento::Aperta { info: info(1, false, false) });
            f.attiva(1);
            for id in 11..=20 {
                f.libero_chiesto = Some(Instant::now());
                f.evento(Evento::Aperta { info: info(id, true, false) });
            }
            for l in f.liberi.iter_mut().filter(|l| l.t.info.id != 20) {
                l.ridotto = true;
            }
            f
        });
        cx.run_until_parked();
        let premi = |cx: &mut gpui::VisualTestContext, nome: &'static str| {
            let p = cx.debug_bounds(nome).unwrap_or_else(|| panic!("manca {nome}")).center();
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
        };
        let chiusi = || richieste.try_iter().filter_map(|r| match r { Richiesta::Chiudi { id } => Some(id), _ => None }).collect::<Vec<_>>();
        let fermi = richieste.try_iter().filter(|r| matches!(r, Richiesta::Ferma { id: 20, ferma: true })).count();
        assert_eq!(fermi, 1, "il custode sa quale è in uso");
        premi(cx, "terminale-chiudi-20");
        assert!(cx.debug_bounds("finestra-terminale-20").is_none());
        premi(cx, "terminale-via-11");
        assert_eq!(chiusi(), [20, 11]);
        assert!(cx.debug_bounds("terminale-11").is_none() && cx.debug_bounds("finestra-terminale-11").is_none(), "non si riapre");
        vista.update(cx, |f, _| {
            let d = protocollo::InfoDeploy { deploy: 1, id: 1, comando: "./rilascia.sh".into(), cartella: "/p".into(), motivo: "x".into(), primo: false, dal_coordinatore: false, terminale: Some(12) };
            f.evento(Evento::Deploy { info: d });
        });
        premi(cx, "terminale-via-12");
        assert_eq!(chiusi(), Vec::<u64>::new());
        vista.update(cx, |f, _| assert!(f.avviso.as_ref().is_some_and(|a| a.0.contains("deploy in corso"))));
        premi(cx, "terminale-via-12");
        assert_eq!(chiusi(), [12]);
    }

    /// Con un terminale aperto le sessioni restano usabili: un clic le riprende la tastiera, e la
    /// finestra si sposta e si ridimensiona col mouse senza uscire dallo spazio.
    #[gpui::test]
    fn la_finestra_non_blocca_le_sessioni_e_si_trascina(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f.evento(Evento::Aperta { info: info(1, false, false) });
            f.attiva(1);
            f
        });
        cx.run_until_parked();
        let clic = |cx: &mut gpui::VisualTestContext, p| { cx.simulate_click(p, Default::default()); cx.run_until_parked(); };
        let mosaico = |cx: &mut gpui::VisualTestContext| vista.update(cx, |f, _| f.rett[&1]);
        let prima = mosaico(cx);
        let p = cx.debug_bounds("terminali").unwrap().center();
        clic(cx, p);
        vista.update(cx, |f, cx| { f.evento(Evento::Aperta { info: info(11, true, false) }); cx.notify(); });
        cx.run_until_parked();
        let con = mosaico(cx);
        assert!((prima.h - con.h - STRISCIA).abs() < 0.1, "i pulsanti hanno il loro posto: {prima:?} {con:?}");
        let tasti = || richieste.try_iter().filter_map(|r| match r { Richiesta::Tasti { id, .. } => Some(id), _ => None }).collect::<Vec<_>>();
        cx.simulate_keystrokes("enter");
        assert_eq!(tasti(), [11]);
        // Un clic sulla sessione, fuori dalla finestra: scrive lì e il terminale resta aperto.
        clic(cx, gpui::point(px(con.x + 30.), px(con.y + con.h - 20.)));
        cx.simulate_keystrokes("enter");
        assert_eq!(tasti(), [1]);
        let finestra = |cx: &mut gpui::VisualTestContext| cx.debug_bounds("finestra-terminale-11").expect("resta aperta");
        // Un clic dentro non arriva alla sessione sotto.
        let dentro = finestra(cx).center();
        clic(cx, dentro);
        cx.simulate_keystrokes("enter");
        assert_eq!(tasti(), [11]);
        let tira = |cx: &mut gpui::VisualTestContext, nome: &'static str, dx: f32, dy: f32| {
            let p = cx.debug_bounds(nome).unwrap().origin + gpui::point(px(12.), px(10.));
            let q = p + gpui::point(px(dx), px(dy));
            cx.simulate_mouse_down(p, MouseButton::Left, Default::default());
            // A piccoli passi, come una mano: il puntatore resta sopra la finestra.
            for i in 1..=20 {
                cx.simulate_mouse_move(p + gpui::point(px(dx * i as f32 / 20.), px(dy * i as f32 / 20.)), MouseButton::Left, Default::default());
            }
            cx.simulate_mouse_up(q, MouseButton::Left, Default::default());
            vista.update(cx, |f, _| assert!(f.gesto.is_none(), "{nome}: il rilascio chiude il gesto"));
            cx.run_until_parked();
        };
        let r = finestra(cx);
        tira(cx, "terminale-titolo-11", -40., 25.);
        assert_eq!(finestra(cx).origin, r.origin + gpui::point(px(-40.), px(25.)));
        richieste.try_iter().for_each(drop);
        tira(cx, "terminale-angolo-11", 60., 40.);
        assert_eq!(finestra(cx).size, r.size + gpui::size(px(60.), px(40.)));
        let misure = richieste.try_iter().filter(|r| matches!(r, Richiesta::Dimensione { id: 11, .. })).count();
        assert_eq!(misure, 1, "la shell lo sa una volta, al rilascio");
        tira(cx, "terminale-titolo-11", 5000., 5000.);
        let (f, v) = (finestra(cx), vista.update_in(cx, |_, w, _| w.viewport_size()));
        assert!(f.right() <= v.width && f.bottom() <= v.height - px(STRISCIA), "{f:?} {v:?}");
        assert_eq!(mosaico(cx), con, "il mosaico sotto non si è mosso");
        // Ridotta e riaperta resta dov'era.
        for nome in ["terminale-riduci-11", "terminale-11"] {
            let p = cx.debug_bounds(nome).unwrap().center();
            clic(cx, p);
        }
        assert_eq!(finestra(cx), f);
    }

    /// Scegliere una sessione senza mouse, e aprire ciò che copre, spostano davvero la tastiera.
    #[gpui::test]
    fn la_tastiera_segue_l_ultima_scelta(cx: &mut gpui::TestAppContext) {
        let (coll, _richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f.evento(Evento::Aperta { info: info(1, false, false) });
            f.attiva(1);
            f
        });
        cx.run_until_parked();
        let premi = |cx: &mut gpui::VisualTestContext, nome: &'static str| {
            let p = cx.debug_bounds(nome).unwrap_or_else(|| panic!("manca {nome}")).center();
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
        };
        // Coordinatore spento: la sua barra e la striscia non si coprono.
        premi(cx, "terminali");
        vista.update(cx, |f, cx| { f.evento(Evento::Aperta { info: info(11, true, false) }); cx.notify(); });
        cx.run_until_parked();
        let (spenta, nuovo) = (cx.debug_bounds("fascia-spenta").unwrap(), cx.debug_bounds("terminale-nuovo").unwrap());
        assert!(spenta.bottom() <= nuovo.top(), "{spenta:?} {nuovo:?}");
        let attivo = |f: &Finestra| f.terminale_attivo().map(|t| t.info.id);
        vista.update(cx, |f, _| assert_eq!(attivo(f), Some(11)));
        // Come da ⌘K: anche se la sessione era già quella attiva.
        vista.update(cx, |f, cx| { f.attiva(1); cx.notify(); });
        vista.update(cx, |f, _| assert_eq!(attivo(f), None));
        // Con la ricerca o le impostazioni aperte, il pulsante scopre i terminali invece di ridurli.
        for impostazioni in [false, true] {
            vista.update(cx, |f, cx| if impostazioni { f.apri_impostazioni(cx) } else { f.apri_ricerca(cx) });
            cx.run_until_parked();
            vista.update_in(cx, |f, window, cx| f.mostra_terminali(window, cx));
            vista.update(cx, |f, _| assert_eq!(attivo(f), Some(11), "impostazioni: {impostazioni}"));
        }
        // Una risposta arrivata troppo tardi non lascia la tastiera ad aspettare.
        premi(cx, "terminale-nuovo");
        vista.update(cx, |f, _| {
            f.libero_chiesto = Instant::now().checked_sub(Duration::from_secs(11));
            f.evento(Evento::Aperta { info: info(12, true, false) });
            assert!(!f.libero_atteso && attivo(f) == Some(11));
        });
    }

    #[test]
    fn il_ventaglio_sta_sempre_nello_spazio() {
        for (vw, vh) in [(1016., 700.), (1440., 900.), (2560., 1440.), (420., 320.)] {
            let a = spazio(vw, vh);
            for i in 0..POSTI + 3 {
                let r = ventaglio(i, vw, vh);
                assert!(r.x >= a.x - 0.1 && r.y >= a.y - 0.1 && r.x + r.w <= a.x + a.w + 0.1 && r.y + r.h <= a.y + a.h + 0.1, "{vw}×{vh} {i}: {r:?}");
            }
        }
    }
}
