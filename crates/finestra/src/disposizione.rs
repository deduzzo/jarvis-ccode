//! Disposizione del mosaico e gestione dei gesti sui bordi nella finestra principale.

use gpui::{
    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, div, prelude::*, px, rgb,
};
use mosaico::{Ferma, Posto, Rett, Tessera};

use crate::{
    Finestra,
    aree::{self, Aree},
    bordi,
    impostazioni::Preset,
};

pub struct Disposizione {
    aree: Aree,
    /// Prima dei moltiplicatori manuali, per riconoscere cambi di stato anche durante un gesto.
    pesi: Vec<Tessera>,
    ferma: Option<Ferma>,
    primo_piano: Option<u64>,
    posti: Vec<(u64, Posto)>,
}

pub enum Gesto {
    Coordinatore { iniziale: Rett, presa: Point<Pixels> },
    Tessere(bordi::Trascinamento),
}

impl Finestra {
    pub fn disponi(&mut self, aree: Aree, pesi: Vec<Tessera>, primo_piano: Option<u64>) -> Vec<(u64, Posto)> {
        if self.disposizione.as_ref().is_some_and(|d| d.aree != aree) {
            // Le vecchie coordinate potrebbero coprire il coordinatore o uscire dallo schermo.
            self.corsa.clear();
            // Conserva la bozza per il custode. Riprenderemo il rettangolo dopo il taglio.
            if let Some(f) = self.fermo.ferma.take() {
                self.fermo.in_attesa = Some(f.id);
            }
            if matches!(self.gesto, Some(Gesto::Tessere(_))) {
                self.gesto = None;
            }
        }
        let ferma = self.fermo.per_mosaico(primo_piano);
        if let Some(Gesto::Tessere(t)) = &self.gesto {
            return t.posti.clone();
        }
        if let Some(d) = &self.disposizione
            && d.aree == aree
            && d.primo_piano == primo_piano
        {
            // Fra i due clic la barra resta sotto il puntatore, salvo arrivi o uscite.
            if (self.attesa_doppio_clic.is_some() && d.pesi.iter().map(|t| t.id).eq(pesi.iter().map(|t| t.id)))
                || (d.pesi == pesi && d.ferma == ferma)
            {
                return d.posti.clone();
            }
        }
        let mut effettivi = pesi.clone();
        bordi::applica(&mut effettivi, &self.imp.proporzioni, primo_piano);
        let posti = aree.disponi(&effettivi, ferma, primo_piano);
        self.disposizione = Some(Disposizione { aree, pesi, ferma, primo_piano, posti: posti.clone() });
        posti
    }

    pub fn azzera_proporzioni(&mut self) {
        bordi::azzera(&mut self.imp.proporzioni);
        self.disposizione = None;
        self.salva_impostazioni();
    }

    pub fn bordi_tessere(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(d) = &self.disposizione else { return Vec::new() };
        if self.gesto.is_some() {
            return Vec::new();
        }
        bordi::maniglie(&d.posti, self.fermo.ferma, d.primo_piano)
            .into_iter()
            .map(|b| {
                let r = b.rett;
                div()
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w))
                    .h(px(r.h))
                    .debug_selector(|| "presa-tessera".into())
                    .cursor(if b.verticale { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
                    .hover(|d| d.bg(rgb(0x8074bd)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            this.ancora = None;
                            if ev.click_count == 2 {
                                this.azzera_proporzioni();
                            } else if let Some(d) = &this.disposizione {
                                let p = (ev.position.x.into(), ev.position.y.into());
                                this.gesto = Some(Gesto::Tessere(b.inizia(&d.posti, p)));
                                this.corsa.clear();
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    pub fn bordo_coordinatore(&self, r: Rett, cx: &Context<Self>) -> AnyElement {
        let (x, y, w, h, cursore) = match self.imp.coordinatore.preset {
            Preset::Fascia => (r.x, r.y - 2., r.w, 7., CursorStyle::ResizeUpDown),
            Preset::Sinistra => (r.x + r.w - 5., r.y, 7., r.h, CursorStyle::ResizeLeftRight),
            Preset::Destra => (r.x - 2., r.y, 7., r.h, CursorStyle::ResizeLeftRight),
            Preset::Riquadro => (r.x - 3., r.y - 3., 15., 15., CursorStyle::ResizeUpLeftDownRight),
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
                    this.gesto = Some(Gesto::Coordinatore { iniziale: r, presa: ev.position });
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
        match &mut self.gesto {
            Some(Gesto::Coordinatore { iniziale, presa }) => {
                let v = window.viewport_size();
                let delta = ev.position - *presa;
                aree::trascina(&mut self.imp.coordinatore, *iniziale, delta.x.into(), delta.y.into(), v.width.into(), v.height.into());
            }
            Some(Gesto::Tessere(t)) => t.sposta((ev.position.x.into(), ev.position.y.into())),
            None => return,
        }
        cx.notify();
    }

    pub fn rilascia_bordo(&mut self, cx: &mut Context<Self>) {
        self.ancora = None;
        let Some(gesto) = self.gesto.take() else { return };
        match gesto {
            Gesto::Coordinatore { .. } => self.salva_impostazioni(),
            Gesto::Tessere(t) => {
                if t.salva(&mut self.imp.proporzioni) {
                    // Al rilascio mantieni il taglio esatto finché pesi e spazio restano uguali.
                    if let Some(d) = &mut self.disposizione {
                        d.posti = t.posti;
                    }
                    self.salva_impostazioni();
                }
            }
        }
        cx.notify();
    }
}
