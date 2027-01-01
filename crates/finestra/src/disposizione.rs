//! Disposizione del mosaico e gestione dei gesti sui bordi nella finestra principale.

use gpui::{
    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, div, prelude::*, px, rgb,
};
use mosaico::{Ferma, Minimi, Posto, Rett, Tessera};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::{
    Finestra,
    aree::{self, Aree},
    aspetto, coordinatore_vista,
    impostazioni::{LARGHEZZA_ATTIVA, Preset},
    retro,
    vicinanza::{MOUSE_FERMO, Zona},
    zone,
};

pub struct Disposizione {
    aree: Aree,
    minimi: Minimi,
    /// Il peso dice la zona: serve a riconoscere i cambi di stato anche durante un gesto.
    pesi: Vec<Tessera>,
    ferma: Option<Ferma>,
    primo_piano: Option<u64>,
    /// La tessera a sinistra, a tutta altezza, con la quota di larghezza che aveva.
    a_sinistra: Option<(u64, f32)>,
    confine: Option<zone::Confine>,
    posti: Vec<(u64, Posto)>,
}

pub enum Gesto {
    Coordinatore { iniziale: Rett, presa: Point<Pixels>, mosso: bool },
    /// `lunga` è la misura dell'attiva all'inizio, larghezza o altezza secondo il bordo.
    Attiva { verticale: bool, lunga: f32, presa: Point<Pixels>, mosso: bool },
    /// Il confine fra vicine e lontane.
    Zone { bordo: zone::Bordo, presa: Point<Pixels>, mosso: bool },
    /// La finestra di un terminale: si sposta, o con `misura` si ridimensiona.
    Terminale { id: u64, misura: bool, iniziale: Rett, presa: Point<Pixels>, mosso: bool },
}

impl Finestra {
    /// Una sola misura per tutti i tagli e le maniglie. Riserva lo spazio per
    /// le righe del coordinatore e per il profilo più curvo usato nel mosaico.
    pub fn ingombri_mosaico(&self, visibili: &[u64]) -> (bool, f32) {
        let consiglio = visibili.iter().any(|id| self.suggerimento_riserva(*id))
            || visibili.iter().any(|id| self.schede.get(id).is_some_and(|s| !s.consiglio.is_empty()));
        let curvatura = |a| {
            let (_, modo, nome) = aspetto::effettivo(&self.imp, a);
            if modo == retro::Modo::Spento { 0. } else { Self::profilo_di(nome).curvatura }
        };
        if self.imp.aspetti.is_empty() {
            return (consiglio, curvatura(None));
        }
        let massima = visibili.iter().filter_map(|&id| {
            let chiave = aspetto::chiave(&self.tessera(id)?.info);
            Some(curvatura(self.imp.aspetti.get(&chiave)))
        }).fold(0., f32::max);
        (consiglio, massima)
    }

    /// La tessera sotto il mouse, se non è quella a sinistra: quella non si muove mai.
    fn sotto_il_mouse(&self) -> Option<u64> {
        let (p, quando) = self.puntatore?;
        let (x, y) = (f32::from(p.x), f32::from(p.y));
        let d = self.disposizione.as_ref().filter(|_| quando.elapsed() < MOUSE_FERMO)?;
        d.posti.iter().find_map(|&(id, Posto::Intera(r) | Posto::SoloTitolo(r))| {
            (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h && d.a_sinistra.is_none_or(|(s, _)| s != id)).then_some(id)
        })
    }

    /// Quando il mouse lascia la tessera che proteggeva, si applicano i cambi rimasti in sospeso.
    pub fn puntatore_a(&mut self, p: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let prima = self.sotto_il_mouse();
        self.puntatore = p.map(|p| (p, Instant::now()));
        if prima.is_some() && self.vicinanza.in_attesa() && self.sotto_il_mouse() != prima {
            cx.notify();
        }
    }

    /// `b` toccava `a` nell'ultima disposizione del mosaico, di fianco o sotto?
    fn accanto(&self, a: u64, b: u64) -> bool {
        let posto = |id| {
            let d = self.disposizione.as_ref().filter(|d| d.primo_piano.is_none())?;
            d.posti.iter().find_map(|&(i, Posto::Intera(r) | Posto::SoloTitolo(r))| (i == id).then_some(r))
        };
        let tocca = |x: f32, y: f32| (x - y).abs() < 1.;
        posto(a).zip(posto(b)).is_some_and(|(a, b)| tocca(a.x + a.w, b.x) || tocca(b.x + b.w, a.x) || tocca(a.y + a.h, b.y))
    }

    /// Le tessere nell'ordine delle zone, col peso della loro zona.
    fn per_zone(&mut self, attive: &[(u64, bool)], cx: &mut Context<Self>) -> Vec<Tessera> {
        let fermo = self.sotto_il_mouse().is_some();
        let ora = Instant::now();
        let mut dopo = self.vicinanza.aggiorna(attive, fermo || self.clic_premuto || self.gesto.is_some(), ora);
        if fermo && self.vicinanza.in_attesa() {
            dopo = self.puntatore.map(|(_, quando)| MOUSE_FERMO.saturating_sub(quando.elapsed()));
        }
        if let Some(dopo) = dopo {
            self.sveglia_zone(dopo, cx);
        }
        let c_e = |id: &u64| attive.iter().any(|(i, _)| i == id);
        let prima = self.a_sinistra;
        self.a_sinistra = self.attivo.filter(c_e).or(prima.filter(c_e));
        if let (Some(p), Some(n)) = (prima, self.a_sinistra)
            && p != n
            && c_e(&p)
        {
            let accanto = self.accanto(p, n);
            self.vicinanza.scelta(p, n, accanto, ora);
        }
        let (vicine, lontane): (Vec<_>, Vec<_>) =
            self.vicinanza.fila().iter().copied().filter(|(id, _)| Some(*id) != self.a_sinistra).partition(|(_, z)| *z != Zona::Lontana);
        let peso = |id: u64| {
            let lavora = vicine.iter().any(|v| *v == (id, Zona::AlLavoro));
            Tessera { id, peso: if lavora { zone::PESO_AL_LAVORO } else { zone::PESO_VICINA } }
        };
        let in_ordine: Vec<u64> = vicine.iter().map(|(id, _)| *id).collect();
        let discussioni: Vec<_> = self.discussioni.values().cloned().collect();
        coordinatore_vista::ordine_discussioni(&in_ordine, &discussioni)
            .into_iter()
            .chain(self.a_sinistra)
            .map(peso)
            .chain(lontane.into_iter().map(|(id, _)| Tessera { id, peso: zone::PESO_LONTANA }))
            .collect()
    }

    /// Un solo risveglio in sospeso, il più vicino.
    fn sveglia_zone(&mut self, dopo: Duration, cx: &mut Context<Self>) {
        let quando = Instant::now() + dopo;
        if self.zone_sveglia.is_some_and(|q| q <= quando) {
            return;
        }
        self.zone_sveglia = Some(quando);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(dopo + Duration::from_millis(20)).await;
            let _ = this.update(cx, |this: &mut Finestra, cx| {
                this.zone_sveglia = None;
                cx.notify();
            });
        })
        .detach();
    }

    /// `pesi` vale per il primo piano, `attive` dice chi sta accanto alla scelta.
    pub fn disponi(
        &mut self,
        aree: Aree,
        pesi: Vec<Tessera>,
        attive: &[(u64, bool)],
        primo_piano: Option<u64>,
        minimi: Minimi,
        cx: &mut Context<Self>,
    ) -> Vec<(u64, Posto)> {
        let area_cambiata = self.disposizione.as_ref().is_some_and(|d| d.aree != aree);
        if area_cambiata || self.disposizione.as_ref().is_some_and(|d| d.minimi != minimi) {
            self.corsa.clear();
            if matches!(self.gesto, Some(Gesto::Zone { .. } | Gesto::Attiva { .. })) {
                self.gesto = None;
            }
        }
        // Riprendi la ferma dopo il taglio solo se il vecchio rettangolo
        // potrebbe uscire dall'area o non contiene più il testo.
        if let Some(f) = self.fermo.ferma
            && (area_cambiata || !minimi.leggibile(f.rett))
        {
            self.fermo.ferma = None;
            self.fermo.in_attesa = Some(f.id);
        }
        let ferma = self.fermo.per_mosaico(primo_piano);
        // Con la tastiera al coordinatore resta a sinistra l'ultima scelta nel mosaico.
        let zone = self.per_zone(attive, cx);
        let pesi = if primo_piano.is_none() { zone } else { pesi };
        let a_sinistra = self.a_sinistra.filter(|_| primo_piano.is_none()).map(|id| (id, self.imp.larghezza_attiva));
        let confine = self.imp.confine;
        // Conta chi c'è, non in che ordine: scegliendo un'altra tessera due si scambiano il posto.
        let insieme = |p: &[Tessera]| p.iter().map(|t| t.id).collect::<BTreeSet<u64>>();
        let id = insieme(&pesi);
        let stesse = |d: &Disposizione| insieme(&d.pesi) == id;
        // Mentre si trascina un bordo, i cambi di stato aspettano il rilascio.
        let pesi = match &self.disposizione {
            Some(d) if matches!(self.gesto, Some(Gesto::Attiva { .. } | Gesto::Zone { .. })) && stesse(d) => d.pesi.clone(),
            _ => pesi,
        };
        if let Some(d) = &self.disposizione
            && d.aree == aree
            && d.minimi == minimi
            && d.primo_piano == primo_piano
        {
            // Col tasto premuto il testo resta sotto il puntatore, salvo arrivi o uscite.
            if (self.clic_premuto && stesse(d))
                || (d.pesi == pesi && d.ferma == ferma && d.a_sinistra == a_sinistra && d.confine == confine)
            {
                return d.posti.clone();
            }
        }
        let posti = if primo_piano.is_some() {
            aree.disponi(&pesi, ferma, primo_piano, minimi)
        } else {
            let vicine: BTreeSet<u64> = pesi.iter().filter(|t| t.peso >= zone::PESO_VICINA).map(|t| t.id).collect();
            let uguali: Vec<_> = pesi.iter().map(|t| Tessera { peso: zone::altezza(t.peso), ..*t }).collect();
            match a_sinistra {
                // Il suo posto non dipende dalle altre: chi ci scrive non la vede muoversi.
                Some((id, quota)) => aree.con_attiva(&uguali, &vicine, id, quota, confine, minimi),
                None => aree.zone(&uguali, &vicine, confine, minimi),
            }
        };
        self.disposizione = Some(Disposizione { aree, minimi, pesi, ferma, primo_piano, a_sinistra, confine, posti: posti.clone() });
        posti
    }

    pub fn azzera_proporzioni(&mut self) {
        self.imp.confine = None;
        self.imp.larghezza_attiva = LARGHEZZA_ATTIVA;
        self.disposizione = None;
        self.salva_impostazioni();
    }

    pub fn bordi_tessere(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(d) = &self.disposizione else { return Vec::new() };
        if self.gesto.is_some() {
            return Vec::new();
        }
        self.bordo_zone(d, cx).into_iter().chain(self.bordo_attiva(d, cx)).collect()
    }

    /// Il confine fra le vicine grandi e le lontane piccole. Dentro una zona le tessere sono uguali
    /// e non hanno bordi propri: è ciò che le tiene allineate.
    fn bordo_zone(&self, d: &Disposizione, cx: &Context<Self>) -> Option<AnyElement> {
        if d.primo_piano.is_some() {
            return None;
        }
        let zona = |vicine: bool| -> Option<Vec<Rett>> {
            let ids = d.pesi.iter().filter(|t| d.a_sinistra.is_none_or(|(id, _)| id != t.id) && (t.peso >= zone::PESO_VICINA) == vicine);
            // Con qualcuna ridotta al titolo la disposizione è un'altra.
            ids.map(|t| d.posti.iter().find_map(|&(id, p)| match p {
                Posto::Intera(r) if id == t.id => Some(r),
                _ => None,
            }))
            .collect()
        };
        let b = zone::bordo(&zona(true)?, &zona(false)?)?;
        let r = b.presa;
        Some(
            div()
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .debug_selector(|| "presa-zone".into())
                .cursor(if b.affiancate { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
                .hover(|d| d.bg(rgb(0x8074bd)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.ancora = None;
                        if ev.click_count == 2 {
                            this.azzera_proporzioni();
                        } else {
                            this.gesto = Some(Gesto::Zone { bordo: b, presa: ev.position, mosso: false });
                            this.corsa.clear();
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .into_any_element(),
        )
    }

    /// Un bordo solo per tutta l'attiva: cambia la sua larghezza e le altre si adattano.
    fn bordo_attiva(&self, d: &Disposizione, cx: &Context<Self>) -> Option<AnyElement> {
        let (id, _) = d.a_sinistra.filter(|(id, _)| self.fermo.ferma.is_none_or(|f| f.id != *id))?;
        let r = d.posti.iter().find_map(|&(i, p)| match p {
            Posto::Intera(r) if i == id => Some(r),
            _ => None,
        })?;
        let (presa, verticale) = d.aree.bordo_attiva(r)?;
        let lunga = if verticale { r.w } else { r.h };
        Some(
            div()
                .absolute()
                .left(px(presa.x))
                .top(px(presa.y))
                .w(px(presa.w))
                .h(px(presa.h))
                .debug_selector(|| "presa-attiva".into())
                .cursor(if verticale { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
                .hover(|d| d.bg(rgb(0x8074bd)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.ancora = None;
                        if ev.click_count == 2 {
                            this.azzera_proporzioni();
                        } else {
                            this.gesto = Some(Gesto::Attiva { verticale, lunga, presa: ev.position, mosso: false });
                            this.corsa.clear();
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .into_any_element(),
        )
    }

    pub fn bordo_coordinatore(&self, r: Rett, cx: &Context<Self>) -> AnyElement {
        let (x, y, w, h, cursore) = match self.imp.coordinatore.preset {
            Preset::Fascia => (r.x, r.y - 2., r.w, 7., CursorStyle::ResizeUpDown),
            Preset::Sinistra => (r.x + r.w - 5., r.y, 7., r.h, CursorStyle::ResizeLeftRight),
            Preset::Destra => (r.x - 2., r.y, 7., r.h, CursorStyle::ResizeLeftRight),
            Preset::Riquadro => (r.x - 3., r.y - 3., 15., 15., CursorStyle::ResizeUpLeftDownRight),
            Preset::RiquadroSinistra => (r.x + r.w - 12., r.y - 3., 15., 15., CursorStyle::ResizeUpRightDownLeft),
            Preset::Separata => unreachable!("la finestra ha già i suoi bordi"),
        };
        let (presa_w, presa_h) = if w > h {
            (52., 3.)
        } else if h > w {
            (3., 52.)
        } else {
            (9., 9.)
        };
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .debug_selector(|| "presa-coord".into())
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .cursor(cursore)
            .hover(|d| d.bg(rgb(0x554692)))
            .child(div().w(px(presa_w)).h(px(presa_h)).rounded_sm().bg(rgb(0x9588d0)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.ancora = None;
                    this.gesto = Some(Gesto::Coordinatore { iniziale: r, presa: ev.position, mosso: false });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    pub fn trascina_bordo(&mut self, ev: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        if ev.pressed_button != Some(MouseButton::Left) {
            return self.rilascia_bordo(cx);
        }
        let alta = self.altezza_mosaico(window.viewport_size().height.into());
        match &mut self.gesto {
            Some(Gesto::Coordinatore { iniziale, presa, mosso }) => {
                let v = window.viewport_size();
                let delta = ev.position - *presa;
                let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                let distanza = match self.imp.coordinatore.preset {
                    Preset::Fascia => dy.abs(),
                    Preset::Sinistra | Preset::Destra => dx.abs(),
                    Preset::Riquadro | Preset::RiquadroSinistra => dx.abs().max(dy.abs()),
                    Preset::Separata => return,
                };
                if !*mosso && distanza <= zone::SOGLIA_TRASCINAMENTO {
                    return;
                }
                *mosso = true;
                aree::trascina(&mut self.imp.coordinatore, *iniziale, dx, dy, v.width.into(), alta);
            }
            Some(Gesto::Attiva { verticale, lunga, presa, mosso }) => {
                let delta = ev.position - *presa;
                let delta = f32::from(if *verticale { delta.x } else { delta.y });
                if !*mosso && delta.abs() <= zone::SOGLIA_TRASCINAMENTO {
                    return;
                }
                *mosso = true;
                if let Some(d) = &self.disposizione {
                    // Dallo specchio l'attiva si allarga verso sinistra.
                    let delta = if *verticale && d.aree.specchiata() { -delta } else { delta };
                    self.imp.larghezza_attiva = d.aree.quota_attiva(*verticale, *lunga + delta, d.minimi);
                }
            }
            Some(Gesto::Zone { bordo, presa, mosso }) => {
                let delta = ev.position - *presa;
                let delta = f32::from(if bordo.affiancate { delta.x } else { delta.y });
                if !*mosso && delta.abs() <= zone::SOGLIA_TRASCINAMENTO {
                    return;
                }
                *mosso = true;
                let vicine = bordo.vicine + if bordo.prima { delta } else { -delta };
                self.imp.confine = Some((bordo.affiancate, zone::scatto(vicine / bordo.totale)));
            }
            Some(Gesto::Terminale { id, misura, iniziale, presa, mosso }) => {
                let delta = ev.position - *presa;
                if !*mosso && f32::from(delta.x).abs().max(f32::from(delta.y).abs()) <= zone::SOGLIA_TRASCINAMENTO {
                    return;
                }
                *mosso = true;
                let (id, misura, iniziale) = (*id, *misura, *iniziale);
                self.trascina_terminale(id, misura, iniziale, delta, window);
            }
            None => return,
        }
        cx.notify();
    }

    pub fn rilascia_bordo(&mut self, cx: &mut Context<Self>) {
        self.ancora = None;
        if std::mem::take(&mut self.clic_premuto) {
            cx.notify();
        }
        let Some(gesto) = self.gesto.take() else { return };
        match gesto {
            Gesto::Coordinatore { mosso: true, .. } | Gesto::Attiva { mosso: true, .. } | Gesto::Zone { mosso: true, .. } => self.salva_impostazioni(),
            Gesto::Coordinatore { mosso: false, .. } | Gesto::Attiva { mosso: false, .. } | Gesto::Zone { mosso: false, .. } | Gesto::Terminale { .. } => {}
        }
        cx.notify();
    }
}
