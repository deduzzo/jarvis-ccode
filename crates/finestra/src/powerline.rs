//! I segni Powerline dei prompt (oh-my-zsh «agnoster», powerlevel10k…): pochi caratteri li hanno, e
//! senza il sistema mette il riquadro del carattere mancante, più largo della cella, che sposta il
//! resto della riga. Qui si disegnano, grandi quanto la cella, con qualunque carattere.

use gpui::{HighlightStyle, IntoElement, PathBuilder, Pixels, SharedString, StyledText, canvas, div, point, prelude::*, px, rgb};
use std::ops::Range;

/// Un segno da disegnare: il byte della riga dove sta la sua cella (uno spazio), e il colore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segno {
    pub byte: usize,
    pub segno: char,
    pub colore: u32,
}

/// Ramo, numero di riga e lucchetto; frecce piene e sottili nei due versi.
pub const fn disegnato(c: char) -> bool {
    matches!(c, '\u{e0a0}'..='\u{e0a2}' | '\u{e0b0}'..='\u{e0b3}')
}

/// Il testo con uno spazio al posto di ogni segno: lo stesso numero di celle.
pub fn senza_segni(t: &str) -> String {
    t.chars().map(|c| if disegnato(c) { ' ' } else { c }).collect()
}

/// Linee spezzate del segno in parti della cella (x, y da 0 a 1), e se si riempiono.
fn linee(c: char) -> (&'static [&'static [(f32, f32)]], bool) {
    match c {
        '\u{e0b0}' => (&[&[(0., 0.), (1., 0.5), (0., 1.)]], true),
        '\u{e0b1}' => (&[&[(0., 0.), (1., 0.5), (0., 1.)]], false),
        '\u{e0b2}' => (&[&[(1., 0.), (0., 0.5), (1., 1.)]], true),
        '\u{e0b3}' => (&[&[(1., 0.), (0., 0.5), (1., 1.)]], false),
        // Un tronco e il ramo che se ne stacca.
        '\u{e0a0}' => (&[&[(0.25, 0.18), (0.25, 0.82)], &[(0.75, 0.22), (0.75, 0.45), (0.25, 0.65)]], false),
        // Righe di testo.
        '\u{e0a1}' => (&[&[(0.15, 0.3), (0.85, 0.3)], &[(0.15, 0.5), (0.65, 0.5)], &[(0.15, 0.7), (0.85, 0.7)]], false),
        // Lucchetto: corpo e arco.
        '\u{e0a2}' => (&[&[(0.15, 0.48), (0.85, 0.48), (0.85, 0.8), (0.15, 0.8), (0.15, 0.48)], &[(0.3, 0.48), (0.3, 0.25), (0.7, 0.25), (0.7, 0.48)]], false),
        _ => (&[], false),
    }
}

/// Una riga di terminale alta `ch`, con i segni disegnati sopra le loro celle.
pub fn riga((testo, hl, segni): (SharedString, Vec<(Range<usize>, HighlightStyle)>, Vec<Segno>), ch: f32) -> gpui::Div {
    let testo = StyledText::new(testo).with_highlights(hl);
    let misure = testo.layout().clone();
    let base = div().h(px(ch)).whitespace_nowrap().child(testo);
    if segni.is_empty() {
        return base;
    }
    base.relative().child(
        canvas(
            |_, _, _| (),
            move |r, _, window, _| {
                for s in &segni {
                    let (Some(da), Some(a)) = (misure.position_for_index(s.byte), misure.position_for_index(s.byte + 1)) else { continue };
                    let (w, h): (Pixels, Pixels) = (a.x - da.x, r.size.height);
                    let (tratti, pieno) = linee(s.segno);
                    for t in tratti {
                        let mut p = if pieno { PathBuilder::fill() } else { PathBuilder::stroke(px((ch * 0.07).max(1.))) };
                        for (i, (x, y)) in t.iter().enumerate() {
                            let q = point(da.x + w * *x, r.origin.y + h * *y);
                            if i == 0 { p.move_to(q) } else { p.line_to(q) }
                        }
                        if pieno {
                            p.close();
                        }
                        if let Ok(p) = p.build() {
                            window.paint_path(p, rgb(s.colore));
                        }
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{Linea, Tratto};

    /// Il prompt di agnoster: al posto della freccia resta una cella vuota col suo fondo, e la
    /// freccia ha il colore del testo di quella cella.
    #[test]
    fn la_freccia_di_agnoster_diventa_un_segno() {
        let tratto = |da, a, fg, bg| Tratto { da, a, fg, bg, grassetto: false, tenue: false };
        let l = Linea { t: "è \u{e0b0} ~ \u{e0a0} main".into(), s: vec![tratto(2, 3, 0x112233, Some(0x445566))], l: vec![] };
        let tema = crate::temi::notte();
        let (t, hl, segni) = crate::riga_stilizzata(&l, None, None, &[], &tema);
        assert_eq!(t.as_ref(), "è   ~   main");
        assert_eq!(segni, [Segno { byte: 3, segno: '\u{e0b0}', colore: 0x112233 }, Segno { byte: 7, segno: '\u{e0a0}', colore: tema.testo }]);
        assert!(hl.iter().any(|(r, s)| *r == (3..4) && s.background_color == Some(rgb(0x445566).into())), "{hl:?}");
    }

    #[test]
    fn ogni_segno_ha_il_suo_disegno_dentro_la_cella() {
        for c in ('\u{e000}'..='\u{f8ff}').filter(|c| disegnato(*c)) {
            let (tratti, _) = linee(c);
            assert!(!tratti.is_empty() && tratti.iter().all(|t| t.len() > 1), "{c:?}");
            assert!(tratti.iter().flat_map(|t| t.iter()).all(|(x, y)| (0. ..=1.).contains(x) && (0. ..=1.).contains(y)), "{c:?}");
        }
    }
}
