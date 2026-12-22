//! Dove stanno le tessere accanto alla scelta: le vicine grandi, le lontane piccole verso l'esterno.
//! Funzione pura: il taglio dipende da quante sono, mai dall'ordine o dalle proporzioni manuali.

use mosaico::{Minimi, Posto, Rett, Tessera};

/// Quanto pesa una vicina rispetto a una lontana.
pub const PESO_VICINA: f32 = 2.5;
pub const PESO_LONTANA: f32 = 1.;
/// Una vicina deve restare almeno tanto più grande di una lontana.
const DISTACCO: f32 = 1.5;
/// Larghezza su altezza che fa leggere meglio un terminale.
const FORMA: f32 = 1.5;

/// Divide `lungo` in proporzione ai pesi, senza scendere sotto i minimi.
fn dividi(lungo: f32, parti: &[(f32, f32)]) -> Vec<f32> {
    let mut fisse = vec![false; parti.len()];
    loop {
        let (mut spazio, mut peso) = (lungo, 0.);
        for (f, (p, min)) in fisse.iter().zip(parti) {
            if *f { spazio -= min } else { peso += p }
        }
        let quota = |p: f32| if peso > 0. { spazio * p / peso } else { 0. };
        let mut stretta = false;
        for (f, (p, min)) in fisse.iter_mut().zip(parti) {
            if !*f && quota(*p) < min - 0.001 {
                (*f, stretta) = (true, true);
            }
        }
        if !stretta {
            return fisse.iter().zip(parti).map(|(f, (p, min))| if *f { *min } else { quota(*p) }).collect();
        }
    }
}

/// Le tessere in `c` colonne, dall'alto in basso; quelle in più vanno nelle colonne esterne.
fn colonne(ts: &[Tessera], c: usize) -> Vec<&[Tessera]> {
    let (per, resto) = (ts.len() / c, ts.len() % c);
    let mut da = 0;
    (0..c)
        .map(|i| {
            let n = per + usize::from(i >= c - resto);
            da += n;
            &ts[da - n..da]
        })
        .collect()
}

fn peso(ts: &[Tessera]) -> f32 {
    ts.iter().map(|t| t.peso).sum()
}

fn affianca(r: Rett, colonne: &[&[Tessera]], m: Minimi) -> Vec<(u64, Rett)> {
    let larghe = dividi(r.w, &colonne.iter().map(|c| (peso(c), m.w)).collect::<Vec<_>>());
    let mut fuori = Vec::new();
    let mut x = r.x;
    for (c, w) in colonne.iter().zip(larghe) {
        let mut y = r.y;
        for (t, h) in c.iter().zip(dividi(r.h, &c.iter().map(|t| (t.peso, m.h)).collect::<Vec<_>>())) {
            fuori.push((t.id, Rett { x, y, w, h }));
            y += h;
        }
        x += w;
    }
    fuori
}

/// Quante colonne per zona e se le lontane stanno a destra o sotto.
#[derive(Clone, Copy, Debug)]
struct Taglio {
    vicine: usize,
    lontane: usize,
    sotto: bool,
}

fn applica(r: Rett, v: &[Tessera], l: &[Tessera], t: Taglio, m: Minimi) -> Option<Vec<(u64, Rett)>> {
    let alte = |n: usize, c: usize| if n == 0 { 0. } else { n.div_ceil(c) as f32 * m.h };
    let (cv, cl) = (if v.is_empty() { 0 } else { t.vicine }, if l.is_empty() { 0 } else { t.lontane });
    let (hv, hl) = (alte(v.len(), t.vicine), alte(l.len(), t.lontane));
    let (w, h) = if t.sotto { (cv.max(cl), hv + hl) } else { (cv + cl, hv.max(hl)) };
    if w as f32 * m.w > r.w + 0.01 || h > r.h + 0.01 {
        return None;
    }
    let (mut colv, coll) = (if cv > 0 { colonne(v, cv) } else { vec![] }, if cl > 0 { colonne(l, cl) } else { vec![] });
    if !t.sotto {
        colv.extend(coll);
        return Some(affianca(r, &colv, m));
    }
    let h = dividi(r.h, &[(peso(v), hv), (peso(l), hl)]);
    let mut fuori = affianca(Rett { h: h[0], ..r }, &colv, m);
    fuori.extend(affianca(Rett { y: r.y + h[0], h: h[1], ..r }, &coll, m));
    Some(fuori)
}

/// Più è basso, meglio è: prima il distacco fra le zone, poi la forma dei terminali.
fn costo(posti: &[(u64, Rett)], vicine: usize) -> f32 {
    let area = |r: &Rett| r.w * r.h;
    let (v, l) = posti.split_at(vicine);
    let storta = |p: &[(u64, Rett)]| p.iter().map(|(_, r)| (r.w / r.h / FORMA).ln().abs()).sum::<f32>() / p.len().max(1) as f32;
    let distacco = if v.is_empty() || l.is_empty() {
        0.
    } else {
        let piccola = v.iter().map(|(_, r)| area(r)).fold(f32::INFINITY, f32::min);
        let grande = l.iter().map(|(_, r)| area(r)).fold(0., f32::max);
        (DISTACCO - piccola / grande).max(0.)
    };
    10. * distacco + storta(v) + 0.3 * storta(l)
}

fn con(ts: &[Tessera], base: f32, manuali: bool) -> Vec<Tessera> {
    ts.iter().map(|t| Tessera { id: t.id, peso: if manuali { base * t.peso } else { base } }).collect()
}

/// I due bracci dell'area a L: prova le coppie (vicine, lontane) e tiene la migliore.
pub fn disponi_in_due(coppie: &[(Rett, Rett)], vicine: &[Tessera], lontane: &[Tessera], m: Minimi) -> Option<Vec<(u64, Posto)>> {
    let rett = |p: Vec<(u64, Posto)>| p.into_iter().map(|(id, Posto::Intera(r) | Posto::SoloTitolo(r))| (id, r));
    let (v, l) = (con(vicine, 1., false), con(lontane, 1., false));
    let mut migliore: Option<(f32, Rett, Rett)> = None;
    for &(a, b) in coppie {
        let (Some(pv), Some(pl)) = (disponi(a, &v, &[], m), disponi(b, &[], &l, m)) else { continue };
        let c = costo(&rett(pv).chain(rett(pl)).collect::<Vec<_>>(), v.len());
        if migliore.is_none_or(|(m, ..)| c < m) {
            migliore = Some((c, a, b));
        }
    }
    let (_, a, b) = migliore?;
    let mut posti = disponi(a, vicine, &[], m)?;
    posti.extend(disponi(b, &[], lontane, m)?);
    Some(posti)
}

/// `None` se non entrano tutte leggibili. I pesi delle tessere sono i fattori manuali.
pub fn disponi(r: Rett, vicine: &[Tessera], lontane: &[Tessera], m: Minimi) -> Option<Vec<(u64, Posto)>> {
    let (v, l) = (con(vicine, PESO_VICINA, false), con(lontane, PESO_LONTANA, false));
    let massime = ((r.w / m.w) as usize).max(1);
    let mut migliore: Option<(f32, Taglio)> = None;
    for sotto in [false, true] {
        // Con una zona sola «sotto» è lo stesso taglio.
        if sotto && (v.is_empty() || l.is_empty()) {
            continue;
        }
        for cv in 1..=massime.min(v.len().max(1)) {
            for cl in 1..=massime.min(l.len().max(1)) {
                let t = Taglio { vicine: cv, lontane: cl, sotto };
                let Some(p) = applica(r, &v, &l, t, m) else { continue };
                // A parità si preferisce tenere le lontane sul bordo esterno.
                let c = costo(&p, v.len()) + if sotto { 0.4 } else { 0. };
                if migliore.is_none_or(|(m, _)| c < m) {
                    migliore = Some((c, t));
                }
            }
        }
    }
    let (_, t) = migliore?;
    let posti = applica(r, &con(vicine, PESO_VICINA, true), &con(lontane, PESO_LONTANA, true), t, m)?;
    Some(posti.into_iter().map(|(id, r)| (id, Posto::Intera(r))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Minimi = Minimi { w: 230., h: 125. };
    const R: Rett = Rett { x: 960., y: 44., w: 640., h: 800. };

    fn ts(ids: std::ops::Range<u64>) -> Vec<Tessera> {
        ids.map(|id| Tessera { id, peso: 1. }).collect()
    }

    fn rett(p: &[(u64, Posto)], id: u64) -> Rett {
        match p.iter().find(|(i, _)| *i == id).unwrap().1 {
            Posto::Intera(r) | Posto::SoloTitolo(r) => r,
        }
    }

    fn area(r: Rett) -> f32 {
        r.w * r.h
    }

    #[test]
    fn riempie_senza_sovrapporre_e_resta_leggibile() {
        for r in [R, Rett { w: 1600., ..R }, Rett { w: 250., ..R }, Rett { h: 300., ..R }] {
            for v in 0..8 {
                for l in 0..8 {
                    let Some(p) = disponi(r, &ts(0..v), &ts(v..v + l), M) else { continue };
                    assert_eq!(p.len() as u64, v + l);
                    let tutte: f32 = p.iter().map(|(id, _)| area(rett(&p, *id))).sum();
                    assert!(v + l == 0 || (tutte - area(r)).abs() < 5., "{v}+{l}: buchi o sovrapposizioni {p:?}");
                    for (id, _) in &p {
                        let q = rett(&p, *id);
                        assert!(M.leggibile(q) && q.x >= r.x - 0.1 && q.x + q.w <= r.x + r.w + 0.1 && q.y + q.h <= r.y + r.h + 0.1, "{p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn le_vicine_sono_piu_grandi_e_toccano_la_scelta() {
        for v in 1..=4 {
            for l in 1..=5 {
                let p = disponi(R, &ts(0..v), &ts(v..v + l), M).unwrap();
                let piccola = (0..v).map(|id| area(rett(&p, id))).fold(f32::INFINITY, f32::min);
                let grande = (v..v + l).map(|id| area(rett(&p, id))).fold(0., f32::max);
                assert!(piccola > 1.2 * grande, "{v}+{l}: {piccola} contro {grande}, {p:?}");
                assert!((0..v).any(|id| rett(&p, id).x == R.x));
                // Affiancate, le vicine stanno sempre dalla parte della scelta.
                if (v..v + l).all(|id| rett(&p, id).x > R.x) {
                    let bordo = (0..v).map(|id| rett(&p, id).x).fold(0., f32::max);
                    assert!((v..v + l).all(|id| rett(&p, id).x > bordo));
                }
            }
        }
    }

    /// Chi scambia il posto muove solo due tessere.
    #[test]
    fn lo_scambio_lascia_ferme_le_altre() {
        let a = disponi(R, &ts(0..3), &ts(3..6), M).unwrap();
        let (mut v, mut l) = (ts(0..3), ts(3..6));
        (v[1], l[2]) = (l[2], v[1]);
        let b = disponi(R, &v, &l, M).unwrap();
        for id in [0, 2, 3, 4] {
            assert_eq!(rett(&a, id), rett(&b, id));
        }
        assert_eq!((rett(&a, 1), rett(&a, 5)), (rett(&b, 5), rett(&b, 1)));
    }

    #[test]
    fn le_proporzioni_manuali_spostano_i_bordi_ma_non_il_taglio() {
        let a = disponi(R, &ts(0..2), &ts(2..5), M).unwrap();
        for fattore in [0.01, 0.8, 1.3, 100.] {
            let mut v = ts(0..2);
            v[0].peso = fattore;
            let b = disponi(R, &v, &ts(2..5), M).unwrap();
            assert!(b.iter().all(|(id, _)| M.leggibile(rett(&b, *id))), "{b:?}");
            assert!((area(rett(&b, 0)) > area(rett(&a, 0))) == (fattore > 1.), "{fattore}");
            for (id, vicino) in [(0, 1), (2, 3), (3, 4)] {
                assert_eq!(rett(&a, id).x == rett(&a, vicino).x, rett(&b, id).x == rett(&b, vicino).x);
            }
        }
    }

    #[test]
    fn se_non_entrano_non_si_forza() {
        assert!(disponi(R, &ts(0..20), &ts(20..30), M).is_none());
        assert!(disponi(Rett { w: 200., ..R }, &ts(0..1), &[], M).is_none());
        assert_eq!(disponi(R, &[], &[], M), Some(vec![]));
        for (v, l) in [(15, 15), (1, 29), (29, 1)] {
            let t = std::time::Instant::now();
            disponi(Rett { w: 3000., h: 1800., ..R }, &ts(0..v), &ts(v..v + l), M).unwrap();
            assert!(t.elapsed().as_millis() < 50, "{:?}", t.elapsed());
        }
    }
}
