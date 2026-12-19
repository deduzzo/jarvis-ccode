//! Le revisioni chieste dal coordinatore, nella tessera del progetto: conferma (il codice esce
//! dal Mac), in corso, pronta (un clic apre il rapporto), non riuscita.

use std::collections::HashSet;

use gpui::{AnyElement, Context, MouseButton, div, prelude::*, rgb};
use protocollo::{InfoRevisione, Revisore, Richiesta, StatoRevisione, TipoRevisione};

use crate::{Finestra, Suggerimento, mosaico_vista};

#[derive(Default)]
pub struct Revisioni {
    pub tutte: Vec<InfoRevisione>,
    /// Pronte o fallite già tolte dalla tessera.
    pub viste: HashSet<u64>,
}

impl Revisioni {
    pub fn arrivata(&mut self, info: InfoRevisione) {
        match self.tutte.iter_mut().find(|r| r.revisione == info.revisione) {
            Some(r) => *r = info,
            None => self.tutte.push(info),
        }
        // Come il custode: si dimenticano solo le concluse, mai quelle da confermare o in corso.
        while self.tutte.len() > 50 {
            match self.tutte.iter().position(|r| !matches!(r.stato, StatoRevisione::DaConfermare | StatoRevisione::InCorso)) {
                Some(i) => {
                    let via = self.tutte.remove(i);
                    self.viste.remove(&via.revisione);
                }
                None => break,
            }
        }
    }

    /// L'ultima revisione da mostrare nella tessera della sessione `id`.
    pub fn della(&self, id: u64) -> Option<&InfoRevisione> {
        self.tutte.iter().rev().find(|r| r.id == id && r.stato != StatoRevisione::Rifiutata && !self.viste.contains(&r.revisione))
    }
}

fn revisore(r: Revisore) -> &'static str {
    match r {
        Revisore::Codex => "Codex (OpenAI)",
        Revisore::Glm => "GLM (Z.ai)",
    }
}

fn tipo(t: TipoRevisione) -> &'static str {
    match t {
        TipoRevisione::Avversariale => "avversariale",
        TipoRevisione::Sicurezza => "di sicurezza",
        TipoRevisione::Strumenti => "sugli strumenti",
    }
}

/// Nella tessera basta l'inizio: il resto è nel rapporto.
fn breve(t: &str) -> String {
    if t.chars().count() <= 70 { t.to_string() } else { format!("{}…", t.chars().take(69).collect::<String>()) }
}

impl Finestra {
    pub(crate) fn segno_revisione(&self, id: u64, cx: &mut Context<Self>) -> Option<AnyElement> {
        let r = self.revisioni.della(id)?.clone();
        let n = r.revisione;
        let spiega = {
            let mut t = format!("Revisione {} chiesta dal coordinatore a {}.", tipo(r.tipo), revisore(r.revisore));
            if !r.motivo.is_empty() {
                t.push_str(&format!("\nPerché: {}", r.motivo));
            }
            if !r.focus.is_empty() {
                t.push_str(&format!("\nSu: {}", r.focus));
            }
            t
        };
        let bottone = |testo: &'static str, si: bool| {
            div()
                .px_1()
                .rounded_sm()
                .bg(rgb(if si { 0x1f5f57 } else { 0x3a2a3a }))
                .cursor_pointer()
                .child(testo)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.coll.manda(Richiesta::ConfermaRevisione { revisione: n, si });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        };
        let base = div().flex_none().flex().gap_1().id(("revisione", n)).tooltip(move |_, cx| cx.new(|_| Suggerimento(spiega.clone())).into());
        let el = match &r.stato {
            StatoRevisione::DaConfermare => base
                .text_color(rgb(mosaico_vista::CALDO))
                .child(if r.tipo == TipoRevisione::Strumenti {
                    format!("Mandare a {} i comandi recenti e l'elenco delle skill?", revisore(r.revisore))
                } else {
                    format!("Mandare il codice a {} per una revisione {}?", revisore(r.revisore), tipo(r.tipo))
                })
                .child(bottone("Sì", true))
                .child(bottone("No", false)),
            StatoRevisione::InCorso => base.text_color(rgb(0x9cc4ff)).child(format!("⟳ revisione {} · {}", tipo(r.tipo), revisore(r.revisore))),
            StatoRevisione::Pronta { rapporto, sintesi } => {
                let (rapporto, nome) = (rapporto.clone(), format!("Revisione {n} {} · {}", tipo(r.tipo), revisore(r.revisore)));
                base.text_color(rgb(0x8fe8d6))
                    .cursor_pointer()
                    .child(format!("✓ revisione: {}", if sintesi.is_empty() { "pronta".to_string() } else { breve(sintesi) }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            // Il rapporto si apre nell'editor; la tessera torna pulita.
                            if this.apri_file(id, rapporto.clone(), nome.clone(), None, window, cx) {
                                this.revisioni.viste.insert(n);
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
            }
            StatoRevisione::Fallita { errore: motivo } => base
                .text_color(rgb(0xff8f8f))
                .cursor_pointer()
                .child(format!("✗ revisione non riuscita: {motivo}"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.revisioni.viste.insert(n);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
            StatoRevisione::Rifiutata => return None,
        };
        Some(el.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(n: u64, stato: StatoRevisione) -> InfoRevisione {
        InfoRevisione { revisione: n, id: 1, cartella: "/p".into(), revisore: Revisore::Glm, tipo: TipoRevisione::Sicurezza, focus: String::new(), motivo: String::new(), stato }
    }

    #[test]
    fn le_aperte_non_si_dimenticano() {
        let mut r = Revisioni::default();
        r.arrivata(info(1, StatoRevisione::DaConfermare));
        for n in 2..80 {
            r.arrivata(info(n, StatoRevisione::Rifiutata));
        }
        assert!(r.tutte.iter().any(|x| x.revisione == 1));
        assert!(r.tutte.len() <= 50);
    }
}
