//! Aspetto per terminale: ogni sessione può avere un suo tema e un suo effetto retrò, sopra le
//! scelte generali. Si ricorda per conversazione (uuid), o per cartella se l'uuid manca.

use serde::{Deserialize, Serialize};

use crate::impostazioni::Impostazioni;
use crate::retro::Modo;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aspetto {
    /// Il tema di questo terminale; `None`: quello generale.
    pub tema: Option<String>,
    pub retro: RetroSessione,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "modo", content = "profilo")]
pub enum RetroSessione {
    /// Come gli altri terminali.
    #[default]
    Come,
    /// Spento qui, anche se acceso altrove.
    Spento,
    /// Acceso qui con questo profilo, anche se spento altrove.
    Profilo(String),
}

impl Aspetto {
    pub fn vuoto(&self) -> bool {
        *self == Aspetto::default()
    }
}

/// La chiave con cui si ricorda l'aspetto di una sessione.
pub fn chiave(info: &protocollo::Info) -> String {
    if info.uuid.is_empty() { format!("cartella:{}", info.cartella.display()) } else { info.uuid.clone() }
}

/// Ciò che vale per un terminale: nome del tema, modo retrò e nome del profilo.
pub fn effettivo<'a>(imp: &'a Impostazioni, a: Option<&'a Aspetto>) -> (Option<&'a str>, Modo, Option<&'a str>) {
    let tema = a.and_then(|a| a.tema.as_deref()).or(imp.tema.as_deref());
    match a.map(|a| &a.retro) {
        Some(RetroSessione::Spento) => (tema, Modo::Spento, None),
        Some(RetroSessione::Profilo(p)) => (tema, Modo::Tutte, Some(p.as_str())),
        _ => (tema, imp.retro, imp.profilo_retro.as_deref()),
    }
}

/// Il tema successivo per un terminale: «come gli altri», poi ogni tema.
pub fn tema_dopo(ora: Option<&str>, temi: &[String], verso: i32) -> Option<String> {
    let voci: Vec<Option<&str>> = std::iter::once(None).chain(temi.iter().map(|t| Some(t.as_str()))).collect();
    let i = voci.iter().position(|v| *v == ora).unwrap_or(0) as i32;
    voci[(i + verso).rem_euclid(voci.len() as i32) as usize].map(str::to_string)
}

/// L'effetto retrò successivo per un terminale: come gli altri, spento, poi ogni profilo.
pub fn retro_dopo(ora: &RetroSessione, profili: &[&str], verso: i32) -> RetroSessione {
    let mut voci = vec![RetroSessione::Come, RetroSessione::Spento];
    voci.extend(profili.iter().map(|p| RetroSessione::Profilo(p.to_string())));
    let i = voci.iter().position(|v| v == ora).unwrap_or(0) as i32;
    voci[(i + verso).rem_euclid(voci.len() as i32) as usize].clone()
}

/// Come si mostra la scelta di un terminale.
pub fn nome_retro(r: &RetroSessione) -> String {
    match r {
        RetroSessione::Come => "come gli altri".into(),
        RetroSessione::Spento => "spento".into(),
        RetroSessione::Profilo(p) => p.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_terminale_vince_sulle_scelte_generali() {
        let imp = Impostazioni { tema: Some("Carta".into()), retro: Modo::Spento, profilo_retro: Some("Amber".into()), ..Default::default() };
        assert_eq!(effettivo(&imp, None), (Some("Carta"), Modo::Spento, Some("Amber")));
        let a = Aspetto { tema: Some("Fosforo".into()), retro: RetroSessione::Profilo("Apple ][".into()) };
        assert_eq!(effettivo(&imp, Some(&a)), (Some("Fosforo"), Modo::Tutte, Some("Apple ][")));
        let imp = Impostazioni { retro: Modo::Tutte, ..imp };
        let a = Aspetto { tema: None, retro: RetroSessione::Spento };
        assert_eq!(effettivo(&imp, Some(&a)), (Some("Carta"), Modo::Spento, None));
    }

    #[test]
    fn le_scelte_girano_e_tornano_come_gli_altri() {
        let temi = ["Notte".to_string(), "Carta".to_string()];
        assert_eq!(tema_dopo(None, &temi, 1), Some("Notte".into()));
        assert_eq!(tema_dopo(Some("Carta"), &temi, 1), None);
        assert_eq!(tema_dopo(None, &temi, -1), Some("Carta".into()));
        let p = ["Amber", "Apple ]["];
        assert_eq!(retro_dopo(&RetroSessione::Come, &p, 1), RetroSessione::Spento);
        assert_eq!(retro_dopo(&RetroSessione::Profilo("Apple ][".into()), &p, 1), RetroSessione::Come);
        assert_eq!(retro_dopo(&RetroSessione::Come, &p, -1), RetroSessione::Profilo("Apple ][".into()));
    }

    #[test]
    fn si_salva_e_si_rilegge() {
        let mut imp = Impostazioni::default();
        imp.aspetti.insert("u1".into(), Aspetto { tema: Some("Ambra".into()), retro: RetroSessione::Profilo("Amber".into()) });
        imp.aspetti.insert("u2".into(), Aspetto { tema: None, retro: RetroSessione::Spento });
        let testo = serde_json::to_string(&imp).unwrap();
        let letto: Impostazioni = serde_json::from_str(&testo).unwrap();
        assert_eq!(letto.aspetti, imp.aspetti);
        // Un file senza aspetti (versione precedente) si legge lo stesso.
        let vecchio: Impostazioni = serde_json::from_str("{\"tema\":\"Carta\"}").unwrap();
        assert!(vecchio.aspetti.is_empty());
    }
}

// ---- La scelta nella tessera ----

use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px, rgb};

use crate::Finestra;

impl Finestra {
    /// Cambia l'aspetto di un terminale, lo ricorda e ridisegna le sue righe.
    pub(crate) fn cambia_aspetto(&mut self, chiave: &str, f: impl FnOnce(&mut Aspetto)) {
        let mut a = self.imp.aspetti.get(chiave).cloned().unwrap_or_default();
        f(&mut a);
        self.imp.aspetti.insert(chiave.to_string(), a);
        self.imp = std::mem::take(&mut self.imp).sistemata();
        // Nuova scelta, nuova misura del costo.
        self.retro_pesante = false;
        for t in self.tessere.iter_mut() {
            t.cache.clear();
        }
        if let Err(e) = self.imp.salva(&crate::impostazioni::percorso()) {
            protocollo::guaio!("impostazioni non salvate: {e}");
        }
    }

    /// Il pulsante nel titolo che apre la scelta di tema ed effetto per questo terminale.
    pub(crate) fn pulsante_aspetto(&self, id: u64, colore: u32, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id(("aspetto", id))
            .flex_none()
            .px_1()
            .cursor_pointer()
            .text_color(rgb(colore))
            .child("◐")
            .tooltip(|_, cx| cx.new(|_| crate::Suggerimento("Tema ed effetto retrò di questo terminale".into())).into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.aspetto_aperto = if this.aspetto_aperto == Some(id) { None } else { Some(id) };
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// La scelta aperta su una tessera: tema e retrò, ognuno con ‹ ›, e «come gli altri».
    pub(crate) fn scelta_aspetto(&self, chiave: String, cx: &mut Context<Self>) -> AnyElement {
        let a = self.imp.aspetti.get(&chiave).cloned().unwrap_or_default();
        let nomi_temi: Vec<String> = self.temi.iter().map(|t| t.nome.clone()).collect();
        let freccia = |testo: &'static str, f: Box<dyn Fn(&mut Finestra)>| {
            div()
                .flex_none()
                .px_2()
                .rounded_sm()
                .bg(rgb(0x1d3a63))
                .cursor_pointer()
                .child(testo)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        f(this);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        };
        let riga = |etichetta: &'static str, valore: String, meno: Box<dyn Fn(&mut Finestra)>, piu: Box<dyn Fn(&mut Finestra)>| {
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(div().w(px(56.)).flex_none().text_color(rgb(0x8fa3c4)).child(etichetta))
                .child(freccia("‹", meno))
                .child(div().flex_1().min_w(px(120.)).overflow_hidden().whitespace_nowrap().child(valore))
                .child(freccia("›", piu))
        };
        let tema_di = |verso: i32| -> Box<dyn Fn(&mut Finestra)> {
            let (k, temi) = (chiave.clone(), nomi_temi.clone());
            Box::new(move |this: &mut Finestra| this.cambia_aspetto(&k, |a| a.tema = tema_dopo(a.tema.as_deref(), &temi, verso)))
        };
        let retro_di = |verso: i32| -> Box<dyn Fn(&mut Finestra)> {
            let k = chiave.clone();
            Box::new(move |this: &mut Finestra| {
                let profili: Vec<&str> = crate::retro::profili().iter().map(|p| p.nome).collect();
                this.cambia_aspetto(&k, |a| a.retro = retro_dopo(&a.retro, &profili, verso));
            })
        };
        let k = chiave.clone();
        div()
            .absolute()
            .top(px(self.titolo_h + 4.))
            .right(px(6.))
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(0x3b5a8a))
            .bg(rgb(0x0f1e36))
            .text_color(rgb(0xdbe6f8))
            .text_size(px(13.))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_1()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().font_weight(FontWeight::BOLD).child("Questo terminale"))
            .child(riga("Tema", a.tema.clone().unwrap_or_else(|| "come gli altri".into()), tema_di(-1), tema_di(1)))
            .child(riga("Retrò", nome_retro(&a.retro), retro_di(-1), retro_di(1)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        freccia("Come gli altri", Box::new(move |this: &mut Finestra| this.cambia_aspetto(&k, |a| *a = Aspetto::default())))
                            .bg(rgb(0x2a3a55)),
                    )
                    .child(freccia("Chiudi", Box::new(move |this: &mut Finestra| this.aspetto_aperto = None)).bg(rgb(0x2a3a55))),
            )
            .into_any_element()
    }
}
