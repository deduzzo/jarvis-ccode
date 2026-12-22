//! Il terminale del coordinatore, e ciò che il coordinatore aggiunge alle tessere:
//! consiglio, prompt proposto, discussioni.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, MouseButton, StyledText, div, prelude::*, px,
    rgb,
};
use mosaico::Rett;
use protocollo::{ModoCoordinatore, Richiesta};

use crate::{Finestra, MARGINE, Suggerimento, impostazioni::Preset, mosaico_vista, richieste};

const VIOLA: u32 = 0xb59cff;
const FONDO_FASCIA: u32 = 0x0b1222;

pub(crate) fn bottone(testo: &str, colore: u32) -> gpui::Div {
    div().flex_none().px_1().rounded_sm().bg(rgb(colore)).text_color(rgb(0xe8f0ff)).cursor_pointer().child(testo.to_string())
}

/// L'altezza della barra quando il coordinatore non è acceso.
pub const SPENTA_H: f32 = 30.;

impl Finestra {
    pub(crate) fn zoom_coord(&mut self, verso: i32, cx: &mut Context<Self>) {
        let attuale = self.imp.coordinatore.carattere.unwrap_or(self.carattere_coord).max(self.imp.minima);
        self.imp.coordinatore.carattere = (verso != 0)
            .then(|| (attuale + verso as f32).clamp(self.imp.minima, crate::impostazioni::FISSA.1));
        self.salva_impostazioni();
        cx.notify();
    }

    fn pulsanti_zoom(&self, cx: &Context<Self>) -> impl IntoElement {
        let auto = self.imp.coordinatore.carattere.is_none();
        let pulsante = |testo, nome: &'static str, verso| {
            bottone(testo, if auto && verso == 0 { 0x523e92 } else { 0x30285b })
                .debug_selector(move || nome.into())
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.zoom_coord(verso, cx);
                    cx.stop_propagation();
                }))
        };
        div().flex_none().flex().gap_1()
            .child(pulsante("A−", "coord-meno", -1))
            .child(pulsante("Auto", "coord-auto", 0))
            .child(pulsante("A+", "coord-piu", 1))
    }

    /// Il coordinatore non c'è: una barra sottile lo dice e lo riaccende con un clic. Se era scelto
    /// ed è caduto (il custode lo riapre da solo, al più tre volte in due minuti) offre «Riapri».
    pub(crate) fn fascia_spenta(&mut self, vw: f32, vh: f32, cx: &mut Context<Self>) -> AnyElement {
        let (modo, voce, _) = self.coord;
        let accendi = |testo: &str, id: &'static str, m: ModoCoordinatore| {
            div()
                .flex_none()
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(0x5b4fa0))
                .bg(rgb(0x2a2160))
                .text_color(rgb(0xf1ecff))
                .cursor_pointer()
                .child(testo.to_string())
                .id(id)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.coord.0 = m;
                        this.coll.manda(Richiesta::ScegliCoordinatore { modo: m, voce });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        };
        let (testo, pulsanti): (String, Vec<AnyElement>) = match modo {
            ModoCoordinatore::Nessuno => (
                "◆ Coordinatore spento (sconsigliato): nessuno tiene il filo delle sessioni".into(),
                vec![
                    accendi("Accendi Claude", "accendi-claude", ModoCoordinatore::Claude).into_any_element(),
                    accendi("Accendi ChatGPT (Codex)", "accendi-codex", ModoCoordinatore::Codex).into_any_element(),
                ],
            ),
            m => (
                format!("◆ Il coordinatore ({}) si è chiuso", if m == ModoCoordinatore::Codex { "ChatGPT (Codex)" } else { "Claude" }),
                vec![accendi("Riapri", "riapri-coordinatore", m).into_any_element()],
            ),
        };
        div()
            .absolute()
            .left(px(MARGINE))
            .top(px(vh - MARGINE - SPENTA_H + 4.))
            .w(px(vw - 2. * MARGINE))
            .h(px(SPENTA_H - 4.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(0x3b3466))
            .bg(rgb(0x17133a))
            .text_size(px(12.))
            .child(div().flex_1().text_color(rgb(VIOLA)).child(testo))
            .children(self.attese_in_riga(cx))
            .children(pulsanti)
            .into_any_element()
    }

    pub(crate) fn nome_di(&self, id: u64, riserva: &str) -> String {
        self.tessera(id).map_or_else(|| riserva.to_string(), |t| t.info.nome.clone())
    }

    pub fn menu_disposizione(&self, r: Rett, vw: f32, vh: f32, cx: &Context<Self>) -> AnyElement {
        #[derive(Clone, Copy, PartialEq)]
        enum Scelta {
            Posizione(Preset),
            Livello,
            Azzera,
        }
        use Scelta::*;
        let c = self.imp.coordinatore;
        let mut voci = vec![
            ("coord-fascia", "Fascia in basso", Posizione(Preset::Fascia)),
            ("coord-sinistra", "Colonna a sinistra", Posizione(Preset::Sinistra)),
            ("coord-destra", "Colonna a destra", Posizione(Preset::Destra)),
            ("coord-riquadro", "Riquadro in basso a destra", Posizione(Preset::Riquadro)),
            ("coord-riquadro-sinistra", "Riquadro in basso a sinistra", Posizione(Preset::RiquadroSinistra)),
            ("coord-separata", "Finestra separata", Posizione(Preset::Separata)),
        ];
        if c.preset == Preset::Separata {
            voci.push(("coord-sopra", "Sempre in primo piano", Livello));
        }
        voci.push(("coord-azzera", "Disposizione automatica", Azzera));
        let larghezza = 226_f32.min(vw);
        let altezza = 10. + 27. * voci.len() as f32;
        let x = (r.x + 8.).min(vw - larghezza);
        let y = if r.y + 30. + altezza <= vh { r.y + 30. } else { (r.y - altezza).max(0.) };
        let menu = div().absolute().left(px(x)).top(px(y)).w(px(larghezza)).max_h(px(vh))
            .id("menu-disposizione").overflow_y_scroll()
            .bg(rgb(0x171831)).rounded_md().border_1().border_color(rgb(0x60528f)).shadow_lg()
            .p_1().font_family(".SystemUIFont").text_size(px(13.)).text_color(rgb(0xe8ecff))
            .children(voci.into_iter().map(|(nome, testo, scelta)| {
                let attuale = scelta == Posizione(c.preset) || (scelta == Livello && c.in_primo_piano);
                div().flex().items_center().h(px(27.)).px_2().rounded_sm().cursor_pointer()
                    .debug_selector(move || nome.into())
                    .when(scelta == Azzera, |d| d.border_t_1().border_color(rgb(0x453769)))
                    .hover(|d| d.bg(rgb(0x39315d)))
                    .child(div().w(px(18.)).text_color(rgb(VIOLA)).child(if attuale { "✓" } else { "" }))
                    .child(testo)
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                        this.menu_coord = None;
                        match scelta {
                            Posizione(p) => {
                                let c = &mut this.imp.coordinatore;
                                if p == Preset::Separata && c.preset != p {
                                    c.precedente = c.preset;
                                }
                                c.preset = p;
                                this.salva_impostazioni();
                            }
                            Livello => this.alterna_livello(window, cx),
                            Azzera => this.azzera_proporzioni(),
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
            }));
        div().absolute().inset_0().occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.menu_coord = None;
                cx.stop_propagation();
                cx.notify();
            }))
            .child(menu).into_any_element()
    }

    /// Lo stesso terminale e gli stessi comandi in tutte le posizioni.
    pub(crate) fn fascia(
        &mut self,
        id: u64,
        r: Rett,
        rapporto: f32,
        tag: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let attivo = self.attivo == Some(id) || self.imp.coordinatore.preset == Preset::Separata;
        // Lasciamo quattro punti sul lato che confina con le tessere sollevate.
        let (sx, dx, su) = match self.imp.coordinatore.preset {
            Preset::Fascia => (0., 0., 4.),
            Preset::Sinistra => (0., 4., 0.),
            Preset::Destra => (4., 0., 0.),
            Preset::Riquadro => (4., 0., 4.),
            Preset::RiquadroSinistra => (0., 4., 4.),
            Preset::Separata => (0., 0., 0.),
        };
        let dentro = Rett { x: r.x + sx, y: r.y + su, w: (r.w - sx - dx).max(0.), h: (r.h - su).max(0.) };
        let (r, pila) = crate::attese::dividi(dentro);
        let (w, h) = (r.w, r.h);
        let stretta = w < 760. || self.spegni_coord;
        let testa_h = if stretta { 48. } else { 24. };
        let f = self.imp.carattere_coordinatore(w - 16., rapporto, self.carattere_mosaico);
        self.carattere_coord = f;
        let (cw, ch) = mosaico_vista::cella(f, rapporto);
        let cols = (((w - 16.) / cw) as u16).max(2);
        let (avvisi, avvisi_h) = self.avvisi_ibernazione(id, cx);
        let righe = (((h - testa_h - avvisi_h - 8.) / ch) as u16).max(1);
        self.celle.insert(id, (cw, ch));
        // Fondo scuro fisso: testo e colori di «Notte», qualunque sia il tema.
        let tema = crate::temi::notte();
        let t = self.tessere.iter_mut().find(|t| t.info.id == id)?;
        if t.inviate != (cols, righe) {
            t.inviate = (cols, righe);
            self.coll.manda(Richiesta::Dimensione { id, cols, righe });
        }
        let g = &t.griglia;
        let linee: Vec<AnyElement> = g
            .linee
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let cur = g.cursore.filter(|c| attivo && g.scorrimento == 0 && c.0 == i as u16).map(|c| c.1 as usize);
                let (testo, hl) = crate::riga_stilizzata(l, None, cur, &g.link_in_riga(i as u16), &tema);
                div().h(px(ch)).whitespace_nowrap().child(StyledText::new(testo).with_highlights(hl)).into_any_element()
            })
            .collect();
        let zone = Self::zone_link(id, &g.link, (cw, ch), 8., 4.);
        // Bordo, margine e testata: da qui comincia il testo.
        self.testo_coord = Some((id, r.x + 9., r.y + 1. + testa_h + 4.));
        let sintesi = t.info.sintesi;
        let chi = match self.coord.0 {
            ModoCoordinatore::Codex => "ChatGPT (Codex)",
            _ => "Claude",
        };
        let filtro = self.filtro_tag.clone();
        let tags = tag.into_iter().map(|tg| {
            let scelto = filtro.as_deref() == Some(tg.as_str());
            let t2 = tg.clone();
            div()
                .flex_none()
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(if scelto { VIOLA } else { 0x3b3466 }))
                .bg(rgb(if scelto { 0x3b2f73 } else { 0x16142c }))
                .text_color(rgb(if scelto { 0xf1ecff } else { 0xc9bdf5 }))
                .cursor_pointer()
                .child(format!("#{tg}"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.filtro_tag = if this.filtro_tag.as_deref() == Some(t2.as_str()) { None } else { Some(t2.clone()) };
                        this.disposizione = None;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        });
        let titolo = bottone(if w < 360. { "◆ Menu ▾" } else { "◆ Coordinatore ▾" }, 0x30285b)
            .debug_selector(|| "coord-menu".into())
            .text_color(rgb(VIOLA)).font_weight(FontWeight::SEMIBOLD)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.menu_coord = Some(window.window_handle());
                cx.stop_propagation();
                cx.notify();
            }));
        let dettagli = div().id("coord-dettagli").flex_1().min_w_0().flex().items_center().gap_2().overflow_x_scroll()
            .child(div().flex_none().text_color(rgb(VIOLA)).child(chi))
            .children(self.coord.1.then(|| div().flex_none().text_color(rgb(0x9fb3d1)).child("voce")))
            .child(div().flex_none().text_color(rgb(mosaico_vista::colore(sintesi))).child(sintesi.etichetta()))
            .children(tags);
        let comandi = div().id("coord-comandi").flex().min_w_0().flex_1().gap_2().items_center().overflow_x_scroll()
            .when(!self.spegni_coord, |d| d.child(dettagli).child(self.scambia_coordinatore(cx)))
            .child(self.spegni_coordinatore(cx));
        let mut barra = div().flex().items_center().gap_2().h(px(24.)).child(titolo).child(self.pulsanti_zoom(cx));
        let seconda = if stretta {
            Some(div().flex().items_center().h(px(24.)).child(comandi))
        } else {
            barra = barra.child(comandi);
            None
        };
        let pila = pila.map(|p| self.pila_attese(p, cx));
        let terminale = div()
                .absolute()
                .debug_selector(|| "terminale-coord".into())
                .left(px(r.x))
                .top(px(r.y))
                .w(px(w))
                .h(px(h))
                .rounded_md()
                .border_1()
                .border_color(rgb(if attivo { VIOLA } else { 0x3b3466 }))
                .bg(rgb(if attivo { 0x0f1530 } else { FONDO_FASCIA }))
                .text_color(rgb(tema.testo))
                .overflow_hidden()
                .drag_over::<gpui::ExternalPaths>(|s, _, _, _| s.border_color(rgb(0x5ee0d0)))
                .on_drop(cx.listener(move |this, file: &gpui::ExternalPaths, window, cx| this.ricevi_file(id, file, window, cx)))
                // Anche senza tastiera: chi ci tiene il mouse sopra lo sta leggendo.
                .on_scroll(cx.listener(move |this, ev: &gpui::ScrollEvent, _, cx| {
                    cx.stop_propagation();
                    this.scorri(id, ev);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                        this.premi_link(id, ev.position);
                        // Un clic dà la tastiera al coordinatore.
                        if !this.nella_separata(window) {
                            this.ricerca = None;
                            this.da_fare_aperto = false;
                            this.attiva(id);
                        }
                        this.fuoco.focus(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .h(px(testa_h))
                        .px_2()
                        .font_family(".SystemUIFont")
                        .text_size(px(12.))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .bg(rgb(0x17133a))
                        .child(barra)
                        .children(seconda),
                )
                .child(
                    div()
                        .relative()
                        .px_2()
                        .pt_1()
                        .text_size(px(f))
                        .line_height(px(ch))
                        .when(!attivo, |d| d.opacity(0.85))
                        .children(linee)
                        .children(zone),
                )
                .children(avvisi.map(|el| div().absolute().bottom_0().left_0().right_0().child(el)));
        Some(div().absolute().inset_0().child(terminale).children(pila).into_any_element())
    }

    /// Il pulsante nella barra del coordinatore che passa da Claude a ChatGPT (Codex) e viceversa.
    /// Il custode chiude il coordinatore di prima e avvia l'altro con la stessa voce.
    fn scambia_coordinatore(&self, cx: &mut Context<Self>) -> AnyElement {
        let (modo, voce, _) = self.coord;
        let (altro, nome) = match modo {
            ModoCoordinatore::Codex => (ModoCoordinatore::Claude, "Claude"),
            _ => (ModoCoordinatore::Codex, "Codex"),
        };
        let spiega = format!("Passa il coordinatore a {}: riparte da capo, le sessioni restano come sono", if nome == "Codex" { "ChatGPT (Codex)" } else { "Claude" });
        div()
            .flex_none()
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(0x3b3466))
            .bg(rgb(0x16142c))
            .text_color(rgb(0xc9bdf5))
            .cursor_pointer()
            .child(format!("⇄ {nome}"))
            .id("scambia-coordinatore")
            .tooltip(move |_, cx| cx.new(|_| Suggerimento(spiega.clone())).into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.coord.0 = altro;
                    this.coll.manda(Richiesta::ScegliCoordinatore { modo: altro, voce });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// «Spegni» nella barra del coordinatore: sconsigliato, quindi chiede conferma. Spento, il
    /// coordinatore non si riapre più da solo finché non lo si sceglie di nuovo.
    fn spegni_coordinatore(&self, cx: &mut Context<Self>) -> AnyElement {
        let pulsante = |testo: &str, id: &'static str, sfondo: u32, bordo: u32, colore: u32| {
            div()
                .flex_none()
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(bordo))
                .bg(rgb(sfondo))
                .text_color(rgb(colore))
                .cursor_pointer()
                .child(testo.to_string())
                .id(id)
        };
        if !self.spegni_coord {
            return pulsante("⏻ Spegni", "spegni-coordinatore", 0x16142c, 0x3b3466, 0x9a90c0)
                .tooltip(|_, cx| {
                    cx.new(|_| Suggerimento("Spegne il coordinatore (sconsigliato): nessuno tiene più il filo delle sessioni e non si riapre da solo".into()))
                        .into()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.spegni_coord = true;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .into_any_element();
        }
        div()
            .flex_none()
            .flex()
            .gap_1()
            .child(
                pulsante("Spegni davvero (sconsigliato)", "spegni-conferma", 0x3a1420, 0x7a2a3c, 0xffc2cc).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.spegni_coord = false;
                        this.coord.0 = ModoCoordinatore::Nessuno;
                        this.coll.manda(Richiesta::ScegliCoordinatore { modo: ModoCoordinatore::Nessuno, voce: this.coord.1 });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
            )
            .child(pulsante("Annulla", "spegni-annulla", 0x16142c, 0x3b3466, 0xc9bdf5).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.spegni_coord = false;
                    cx.stop_propagation();
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    /// Sotto il terminale di una tessera: il prompt proposto (con Invia e Scarta) o il consiglio.
    pub(crate) fn riga_coordinatore(&self, id: u64, h: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(p) = self.proposte.values().find(|p| p.id == id) {
            let n = p.proposta;
            let sugg = format!("Prompt proposto dal coordinatore:\n{}\n\nPerché: {}", p.testo, p.motivo);
            return Some(
                div()
                    .h(px(h))
                    .px_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .bg(rgb(0x1b1640))
                    .text_color(rgb(0xd9ccff))
                    .child(div().flex_none().text_color(rgb(VIOLA)).child("✎ proposta:"))
                    .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(richieste::accorciato(&p.testo.replace('\n', " ⏎ "), 140)))
                    .id(("proposta", n))
                    .tooltip(move |_, cx| cx.new(|_| Suggerimento(sugg.clone())).into())
                    .child(bottone("Invia", 0x1f5f57).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.coll.manda(Richiesta::InviaProposta { proposta: n });
                            cx.stop_propagation();
                        }),
                    ))
                    .child(bottone("Scarta", 0x3a2a3a).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.coll.manda(Richiesta::ScartaProposta { proposta: n });
                            this.proposte.remove(&n);
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            );
        }
        let consiglio = self.schede.get(&id).map(|s| s.consiglio.clone()).filter(|c| !c.is_empty())?;
        Some(
            div()
                .h(px(h))
                .px_1()
                .whitespace_nowrap()
                .overflow_hidden()
                .bg(rgb(0x120f2a))
                .text_color(rgb(0xc9bdf5))
                .child(format!("◆ coordinatore: {consiglio}"))
                .into_any_element(),
        )
    }

    /// Nel titolo: la discussione da confermare (Consenti/Nega) o quella in corso, con il segno di
    /// chi aspetta e la chiusura.
    pub(crate) fn segni_discussione(&self, id: u64, movimento_ridotto: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // Prima quelle da confermare, poi quelle in corso: ognuna con i suoi comandi.
        let mut v: Vec<&protocollo::InfoDiscussione> = self.discussioni.values().filter(|d| d.da == id && !d.confermata).collect();
        v.extend(self.discussioni.values().filter(|d| d.confermata && (d.da == id || d.a == id)));
        v.into_iter().filter_map(|d| self.segno_discussione(d, id, movimento_ridotto, cx)).collect()
    }

    fn segno_discussione(&self, d: &protocollo::InfoDiscussione, id: u64, movimento_ridotto: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let n = d.discussione;
        if !d.confermata {
            let sugg = format!("La sessione vuole chiedere a «{}»:\n{}", d.progetto, d.argomento);
            return Some(
                div()
                    .flex_none()
                    .flex()
                    .gap_1()
                    .text_color(rgb(mosaico_vista::CALDO))
                    .child(format!("Chiedere a «{}»?", d.progetto))
                    .id(("discussione", n))
                    .tooltip(move |_, cx| cx.new(|_| Suggerimento(sugg.clone())).into())
                    .child(bottone("Consenti", 0x1f5f57).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.coll.manda(Richiesta::ConfermaDiscussione { discussione: n, si: true });
                            cx.stop_propagation();
                        }),
                    ))
                    .child(bottone("Nega", 0x5a2a33).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.coll.manda(Richiesta::ConfermaDiscussione { discussione: n, si: false });
                            cx.stop_propagation();
                        }),
                    ))
                    .into_any_element(),
            );
        }
        let altro = if d.da == id { self.nome_di(d.a, &d.progetto) } else { self.nome_di(d.da, "?") };
        let (testo, aspetta) = match d.attesa {
            Some((chi, _)) if chi == id => (format!("⇄ aspetta «{altro}»"), true),
            Some((_, a)) if a == id => (format!("⇄ risponde a «{altro}»"), true),
            _ => (format!("⇄ con «{altro}»"), false),
        };
        let segno = div().flex_none().text_color(rgb(VIOLA)).child("●");
        let segno = if aspetta && !movimento_ridotto {
            segno
                .with_animation(("attesa", n), Animation::new(Duration::from_millis(1100)).repeat().with_easing(gpui::pulsating_between(0.25, 1.)), |el, e| {
                    el.opacity(e)
                })
                .into_any_element()
        } else {
            segno.into_any_element()
        };
        Some(
            div()
                .flex_none()
                .flex()
                .gap_1()
                .text_color(rgb(0xd9ccff))
                .child(segno)
                .child(testo)
                .child(
                    div()
                        .flex_none()
                        .px_1()
                        .cursor_pointer()
                        .text_color(rgb(0x9fb0c8))
                        .child("✕")
                        .id(("chiudi-discussione", n))
                        .tooltip(|_, cx| cx.new(|_| Suggerimento("Chiudi discussione".into())).into())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.coll.manda(Richiesta::ChiudiDiscussione { discussione: n });
                                cx.stop_propagation();
                            }),
                        ),
                )
                .into_any_element(),
        )
    }
}
