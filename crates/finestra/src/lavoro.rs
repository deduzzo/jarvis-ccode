//! Il segno di chi sta lavorando: una stellina animata e la barra del titolo che respira.

use gpui::{AnyElement, div, prelude::*, px, rgb};
use protocollo::Sintesi;

use crate::temi::{Tema, mescola};

/// Durata di un fotogramma: pochi al secondo bastano, e ognuno ridisegna la finestra.
pub const PASSO_MS: u32 = 160;

const STELLE: [&str; 8] = ["·", "✢", "✶", "✻", "✽", "✻", "✶", "✢"];
/// L'ambra è di chi aspetta l'utente, il viola del coordinatore.
const VERDE: u32 = 0x3ddc84;
const VERDE_SCURO: u32 = 0x0b5c2e;

/// Chi ha una domanda in sospeso non lavora, anche se lo stato non è ancora arrivato.
pub fn lavora(s: Sintesi, in_attesa: bool) -> bool {
    s == Sintesi::InProduzione && !in_attesa
}

/// Il simbolo e quanto è piena la tinta della barra, fra 0 e 1. Con `None` sta ferma.
pub fn fotogramma(ms: Option<u128>) -> (&'static str, f32) {
    let Some(ms) = ms else { return ("✻", 0.5) };
    let i = (ms / PASSO_MS as u128 % STELLE.len() as u128) as usize;
    let mezzo = STELLE.len() / 2;
    (STELLE[i], 1. - i.abs_diff(mezzo) as f32 / mezzo as f32)
}

/// Su una barra chiara serve un verde scuro.
pub fn segno(t: &Tema) -> u32 {
    let [r, g, b] = [t.titolo >> 16 & 255, t.titolo >> 8 & 255, t.titolo & 255];
    if r * 299 + g * 587 + b * 114 > 128_000 { VERDE_SCURO } else { VERDE }
}

pub fn barra(t: &Tema, forza: f32) -> u32 {
    mescola(t.titolo, segno(t), 0.14 + 0.12 * forza)
}

/// Larghezza fissa: i simboli sono larghi in modo diverso e il nome accanto ballerebbe.
pub fn stellina(id: u64, simbolo: &'static str, colore: u32, font: f32) -> AnyElement {
    div()
        .flex_none()
        .w(px(font * 1.1))
        .flex()
        .justify_center()
        .text_color(rgb(colore))
        .debug_selector(|| format!("lavora-{id}"))
        .child(simbolo)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lavora_solo_chi_non_aspetta_nessuno() {
        assert!(lavora(Sintesi::InProduzione, false));
        assert!(!lavora(Sintesi::InProduzione, true), "la richiesta può arrivare prima dello stato");
        for s in [Sintesi::AspettaTe, Sintesi::AspettaPrompt, Sintesi::Sconosciuto] {
            assert!(!lavora(s, false));
        }
    }

    #[test]
    fn la_stellina_cambia_a_ogni_passo_e_ricomincia() {
        let passo = PASSO_MS as u128;
        let giro: Vec<_> = (0..STELLE.len() as u128).map(|i| fotogramma(Some(i * passo))).collect();
        assert!(giro.windows(2).all(|w| w[0].0 != w[1].0));
        assert_eq!(fotogramma(Some(STELLE.len() as u128 * passo)), giro[0]);
        assert!(giro.iter().all(|(_, f)| (0. ..=1.).contains(f)));
        assert!(giro.iter().any(|(_, f)| *f == 0.) && giro.iter().any(|(_, f)| *f == 1.));
        assert_eq!(fotogramma(None), ("✻", 0.5), "movimento ridotto: ferma ma visibile");
    }

    /// La barra cambia colore in ogni tema senza rendere illeggibile il titolo.
    #[test]
    fn la_barra_si_distingue_e_si_legge_in_ogni_tema() {
        let canali = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255];
        let luce = |c: u32| {
            let [r, g, b] = canali(c).map(|v| {
                let v = v as f32 / 255.;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let contrasto = |a, b| {
            let (a, b): (f32, f32) = (luce(a), luce(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for t in std::iter::once(crate::temi::notte()).chain(crate::temi::propri()) {
            for forza in [0., 0.5, 1.] {
                let b = barra(&t, forza);
                let scarto: u32 = canali(b).iter().zip(canali(t.titolo)).map(|(a, b)| a.abs_diff(b)).sum();
                assert!(scarto >= 30, "{}: {b:06x} contro {:06x}", t.nome, t.titolo);
                assert!(contrasto(b, t.titolo_testo) >= 4.5, "{} {forza}: titolo {}", t.nome, contrasto(b, t.titolo_testo));
                assert!(contrasto(b, segno(&t)) >= 3., "{} {forza}: stellina {}", t.nome, contrasto(b, segno(&t)));
            }
        }
    }
}
