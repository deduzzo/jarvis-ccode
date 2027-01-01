//! Dove stanno le tessere accanto alla scelta: le vicine grandi, le lontane piccole verso l'esterno.
//! Ogni zona è una griglia di celle uguali: una tessera ne occupa una, o due se avanza posto. Così
//! i bordi cadono sempre sulle stesse righe e non ci sono misure diverse per pochi punti.

use mosaico::{Minimi, Posto, Rett, TITOLO_H, Tessera};

/// Quanto pesa una vicina rispetto a una lontana, quando non entrano tutte leggibili.
pub const PESO_VICINA: f32 = 2.5;
pub const PESO_LONTANA: f32 = 1.;
/// Una vicina che lavora o aspetta l'utente: è anche un po' più alta delle altre vicine.
pub const PESO_AL_LAVORO: f32 = 4.;
const PIU_ALTA: f32 = 1.5;
/// Le altezze da provare, dalla preferita.
pub const ALTEZZE: [f32; 4] = [PIU_ALTA, 1.75, 1.25, 2.];

/// L'altezza relativa di una tessera nella sua colonna.
pub fn altezza(peso: f32) -> f32 {
    if peso >= PESO_AL_LAVORO { PIU_ALTA } else { 1. }
}
/// Le proporzioni ammesse fra una colonna (o riga) delle vicine e una delle lontane.
const RAPPORTI: [f32; 6] = [1., 1.25, 1.5, 1.75, 2., 3.];
/// Una vicina deve restare almeno tanto più grande di una lontana.
const DISTACCO: f32 = 1.5;
/// Larghezza su altezza che fa leggere meglio un terminale.
const FORMA: f32 = 1.5;
/// In quante parti si divide lo spazio quando il confine fra le zone si sposta a mano.
pub const PARTI: f32 = 12.;
pub const PRESA: f32 = 6.;
/// Come per il trascinamento GPUI, tollera il tremolio del clic.
pub const SOGLIA_TRASCINAMENTO: f32 = 2.;

/// `n` tessere in `c` colonne, dall'alto in basso; quelle in più vanno nelle colonne esterne.
/// Una colonna con una tessera in meno dà due celle alla prima. Con pesi diversi ogni colonna si
/// divide in proporzione.
fn griglia(r: Rett, ts: &[Tessera], c: usize) -> Vec<(u64, Rett)> {
    if ts.is_empty() {
        return Vec::new();
    }
    let (per, resto) = (ts.len() / c, ts.len() % c);
    let righe = ts.len().div_ceil(c);
    let (w, h) = (r.w / c as f32, r.h / righe as f32);
    let mut fuori = Vec::new();
    let tutte_uguali = uguali(ts);
    let mut ts = ts.iter();
    for i in 0..c {
        let n = per + usize::from(i >= c - resto);
        if !tutte_uguali {
            let colonna: Vec<_> = ts.by_ref().take(n).collect();
            let totale: f32 = colonna.iter().map(|t| t.peso).sum();
            let mut y = r.y;
            for t in colonna {
                let h = r.h * t.peso / totale;
                fuori.push((t.id, Rett { x: r.x + w * i as f32, y, w, h }));
                y += h;
            }
            continue;
        }
        let mut riga = 0;
        for (j, t) in ts.by_ref().take(n).enumerate() {
            let celle = if j == 0 { 1 + righe - n } else { 1 };
            fuori.push((t.id, Rett { x: r.x + w * i as f32, y: r.y + h * riga as f32, w, h: h * celle as f32 }));
            riga += celle;
        }
    }
    fuori
}

fn uguali(ts: &[Tessera]) -> bool {
    ts.iter().all(|t| t.peso == ts[0].peso)
}

/// Quante colonne per zona, se le lontane stanno a destra o sotto, e la parte delle vicine.
#[derive(Clone, Copy, Debug)]
struct Taglio {
    vicine: usize,
    lontane: usize,
    sotto: bool,
    quota: f32,
}

fn applica(r: Rett, v: &[Tessera], l: &[Tessera], t: Taglio) -> Vec<(u64, Rett)> {
    let (a, b) = if v.is_empty() || l.is_empty() {
        (r, r)
    } else if t.sotto {
        let h = r.h * t.quota;
        (Rett { h, ..r }, Rett { y: r.y + h, h: r.h - h, ..r })
    } else {
        let w = r.w * t.quota;
        (Rett { w, ..r }, Rett { x: r.x + w, w: r.w - w, ..r })
    };
    let mut fuori = griglia(a, v, t.vicine);
    fuori.extend(griglia(b, l, t.lontane));
    fuori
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

/// Due misure o due bordi che differiscono di poco sembrano un errore: o uguali, o ben diversi.
pub fn quasi(a: Rett, b: Rett) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().any(|(x, y)| (0.5..12.).contains(&(x - y).abs()))
}

/// Quanto pesa, in [`costo`], una disposizione con misure quasi uguali.
const QUASI: f32 = 4.;

/// Fra le tessere intere ce ne sono due diverse per pochi punti?
pub fn sfalsate(p: &[(u64, Posto)]) -> bool {
    let r: Vec<_> = p.iter().filter_map(|(id, q)| if let Posto::Intera(r) = q { Some((*id, *r)) } else { None }).collect();
    sfalsati(&r) > 0.
}

fn sfalsati(p: &[(u64, Rett)]) -> f32 {
    let c_e = p.iter().enumerate().any(|(i, (_, a))| p[..i].iter().any(|(_, b)| quasi(*a, *b)));
    if c_e { QUASI } else { 0. }
}

/// Una zona sola sui due bracci dell'area a L: la divisione con più tessere intere, e fra quelle
/// la più regolare. Le ultime sono le prime a ridursi al titolo.
pub fn in_due_bracci(coppie: &[(Rett, Rett)], ts: &[Tessera], m: Minimi) -> Option<Vec<(u64, Posto)>> {
    let mut migliore: Option<(f32, Vec<(u64, Posto)>)> = None;
    for &(a, b) in coppie {
        for i in 0..=ts.len() {
            let (Some(mut pa), Some(mut pb)) = (con_titoli(a, &ts[..i], m), con_titoli(b, &ts[i..], m)) else { continue };
            // Una riga di titoli in un braccio solo accorcia di poco le sue tessere: le altre si
            // adeguano, meglio un filo di spazio vuoto che righe sfalsate.
            let cella = |p: &[(u64, Posto)]| p.iter().filter_map(|(_, q)| if let Posto::Intera(r) = q { Some(r.h) } else { None }).fold(f32::INFINITY, f32::min);
            let (ha, hb) = (cella(&pa), cella(&pb));
            if (0.5..12.).contains(&(ha - hb).abs()) {
                let accorcia = |r: Rett, ts, f| con_titoli(Rett { h: r.h * f, ..r }, ts, m);
                if ha > hb {
                    pa = accorcia(a, &ts[..i], hb / ha).unwrap_or(pa);
                } else {
                    pb = accorcia(b, &ts[i..], ha / hb).unwrap_or(pb);
                }
            }
            // Un braccio vuoto lascia un buco: solo se lì non si leggerebbe niente.
            if (pa.is_empty() && m.leggibile(a)) || (pb.is_empty() && m.leggibile(b)) && ts.len() > 1 {
                continue;
            }
            let p: Vec<_> = pa.into_iter().chain(pb).collect();
            let r: Vec<_> = p.iter().filter_map(|(id, q)| if let Posto::Intera(r) = q { Some((*id, *r)) } else { None }).collect();
            let aree = || r.iter().map(|(_, r)| r.w * r.h);
            let c = 100. * (p.len() - r.len()) as f32
                + costo(&r, r.len())
                + (aree().fold(0., f32::max) / aree().fold(f32::INFINITY, f32::min)).ln()
                + sfalsati(&r);
            if migliore.as_ref().is_none_or(|(m, _)| c < m - 0.0001) {
                migliore = Some((c, p));
            }
        }
    }
    migliore.map(|(_, p)| p)
}

/// I due bracci dell'area a L: prova le coppie (vicine, lontane) e tiene la migliore.
pub fn disponi_in_due(coppie: &[(Rett, Rett)], vicine: &[Tessera], lontane: &[Tessera], m: Minimi) -> Option<Vec<(u64, Posto)>> {
    let mut migliore: Option<(f32, Vec<(u64, Rett)>)> = None;
    for &(a, b) in coppie {
        let (Some(mut p), Some(pl)) = (scegli(a, vicine, &[], None, m), scegli(b, &[], lontane, None, m)) else { continue };
        p.extend(pl);
        let c = costo(&p, vicine.len()) + sfalsati(&p);
        if migliore.as_ref().is_none_or(|(m, _)| c < *m) {
            migliore = Some((c, p));
        }
    }
    Some(intere(migliore?.1))
}

fn intere(p: Vec<(u64, Rett)>) -> Vec<(u64, Posto)> {
    p.into_iter().map(|(id, r)| (id, Posto::Intera(r))).collect()
}

/// Il confine scelto a mano: se le zone sono affiancate e la parte delle vicine.
pub type Confine = (bool, f32);

/// Lo scatto più vicino, lasciando almeno una parte a ciascuna zona.
pub fn scatto(quota: f32) -> f32 {
    (quota * PARTI).round().clamp(1., PARTI - 1.) / PARTI
}

/// `None` se non entrano tutte leggibili.
pub fn disponi(r: Rett, vicine: &[Tessera], lontane: &[Tessera], confine: Option<Confine>, m: Minimi) -> Option<Vec<(u64, Posto)>> {
    scegli(r, vicine, lontane, confine, m).or_else(|| scegli(r, vicine, lontane, None, m)).map(intere)
}

fn scegli(r: Rett, v: &[Tessera], l: &[Tessera], confine: Option<Confine>, m: Minimi) -> Option<Vec<(u64, Rett)>> {
    // Se con misure diverse qualcuna non si leggerebbe, meglio tutte uguali che una in meno.
    let pari = |ts: &[Tessera]| ts.iter().map(|t| Tessera { peso: 1., ..*t }).collect::<Vec<_>>();
    scegli_con_pesi(r, v, l, confine, m)
        .or_else(|| (!uguali(v) || !uguali(l)).then(|| scegli_con_pesi(r, &pari(v), &pari(l), confine, m)).flatten())
}

fn scegli_con_pesi(r: Rett, v: &[Tessera], l: &[Tessera], confine: Option<Confine>, m: Minimi) -> Option<Vec<(u64, Rett)>> {
    let massime = ((r.w / m.w + 0.001) as usize).max(1);
    let due = !v.is_empty() && !l.is_empty();
    let entrano = |t| Some(applica(r, v, l, t)).filter(|p| p.iter().all(|(_, r)| m.leggibile(*r)));
    let mut migliore: Option<(f32, Taglio)> = None;
    for sotto in [false, true] {
        // Con una zona sola «sotto» è lo stesso taglio. Chi ha spostato il confine ha scelto il verso.
        if (sotto && !due) || (due && confine.is_some_and(|(affiancate, _)| affiancate == sotto)) {
            continue;
        }
        for cv in 1..=massime.min(v.len().max(1)) {
            for cl in 1..=massime.min(l.len().max(1)) {
                let (rv, rl) = (v.len().div_ceil(cv), l.len().div_ceil(cl));
                // Le celle in fila attraverso il confine, e quelle lungo il confine.
                let ((nv, nl), (a, b)) = if sotto { ((rv, rl), (cv, cl)) } else { ((cv, cl), (rv, rl)) };
                // Le righe delle due zone cadono insieme se un numero divide l'altro.
                let sfalsate = if due && b % a != 0 { 0.5 } else { 0. };
                for k in RAPPORTI {
                    let quota = nv as f32 * k / (nv as f32 * k + nl as f32);
                    let t = Taglio { vicine: cv, lontane: cl, sotto, quota };
                    let Some(p) = entrano(t) else { continue };
                    // A parità si preferisce tenere le lontane sul bordo esterno.
                    let c = costo(&p, v.len()) + if sotto { 0.4 } else { 0. } + sfalsate;
                    if migliore.is_none_or(|(m, _)| c < m - 0.0001 && c + sfalsati(&p) < m - 0.0001) {
                        let c = c + sfalsati(&p);
                        migliore = Some((c, t));
                    }
                }
            }
        }
    }
    let (_, t) = migliore?;
    if let Some((_, scelta)) = confine.filter(|_| due) {
        // Se allo scatto scelto una tessera non si leggerebbe, il più vicino che va bene.
        let (scelta, verso) = (scatto(scelta) * PARTI, if scatto(scelta) < t.quota { 1. } else { -1. });
        for i in 0..PARTI as usize {
            let quota = (scelta + verso * i as f32) / PARTI;
            if (quota - t.quota) * verso >= 0. {
                break;
            }
            if let Some(p) = entrano(Taglio { quota, ..t }) {
                return Some(p);
            }
        }
    }
    entrano(t)
}

/// Quando non entrano tutte: più tessere intere possibile, uguali fra loro, e in basso i titoli
/// delle ultime. `None` se non ne entra neanche una.
pub fn con_titoli(r: Rett, ts: &[Tessera], m: Minimi) -> Option<Vec<(u64, Posto)>> {
    if ts.is_empty() {
        return Some(Vec::new());
    }
    let colonne = ((r.w / m.w + 0.001) as usize).max(1);
    (1..=ts.len()).rev().find_map(|n| {
        let (si, no) = ts.split_at(n);
        let h = no.len().div_ceil(colonne) as f32 * TITOLO_H;
        let mut posti = intere(scegli(Rett { h: r.h - h, ..r }, si, &[], None, m)?);
        let w = r.w / colonne.min(no.len()).max(1) as f32;
        posti.extend(no.iter().enumerate().map(|(i, t)| {
            let (x, y) = ((i % colonne) as f32 * w, (i / colonne) as f32 * TITOLO_H);
            (t.id, Posto::SoloTitolo(Rett { x: r.x + x, y: r.y + r.h - h + y, w, h: TITOLO_H }))
        }));
        Some(posti)
    })
}

/// Il bordo trascinabile fra le due zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bordo {
    pub presa: Rett,
    pub affiancate: bool,
    /// La misura delle vicine attraverso il confine, e quella delle due zone insieme.
    pub vicine: f32,
    pub totale: f32,
    /// Le vicine vengono prima, da sinistra o dall'alto.
    pub prima: bool,
}

/// Manca se le zone non formano insieme un rettangolo (area a L) o se una è vuota.
pub fn bordo(vicine: &[Rett], lontane: &[Rett]) -> Option<Bordo> {
    let attorno = |rs: &[Rett]| {
        let p = *rs.first()?;
        Some(rs.iter().fold(p, |a, r| {
            let (x, y) = (a.x.min(r.x), a.y.min(r.y));
            Rett { x, y, w: (a.x + a.w).max(r.x + r.w) - x, h: (a.y + a.h).max(r.y + r.h) - y }
        }))
    };
    let (v, l) = (attorno(vicine)?, attorno(lontane)?);
    let uguali = |a: f32, b: f32| (a - b).abs() < 0.1;
    if uguali(v.y, l.y) && uguali(v.h, l.h) && (uguali(v.x + v.w, l.x) || uguali(l.x + l.w, v.x)) {
        let x = v.x.max(l.x);
        return Some(Bordo { presa: Rett { x: x - PRESA / 2., w: PRESA, ..v }, affiancate: true, vicine: v.w, totale: v.w + l.w, prima: v.x < l.x });
    }
    if uguali(v.x, l.x) && uguali(v.w, l.w) && (uguali(v.y + v.h, l.y) || uguali(l.y + l.h, v.y)) {
        let y = v.y.max(l.y);
        return Some(Bordo { presa: Rett { y: y - PRESA / 2., h: PRESA, ..v }, affiancate: false, vicine: v.h, totale: v.h + l.h, prima: v.y < l.y });
    }
    None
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
                    let Some(p) = disponi(r, &ts(0..v), &ts(v..v + l), None, M) else { continue };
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
                let p = disponi(R, &ts(0..v), &ts(v..v + l), None, M).unwrap();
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
        let a = disponi(R, &ts(0..3), &ts(3..6), None, M).unwrap();
        let (mut v, mut l) = (ts(0..3), ts(3..6));
        (v[1], l[2]) = (l[2], v[1]);
        let b = disponi(R, &v, &l, None, M).unwrap();
        for id in [0, 2, 3, 4] {
            assert_eq!(rett(&a, id), rett(&b, id));
        }
        assert_eq!((rett(&a, 1), rett(&a, 5)), (rett(&b, 5), rett(&b, 1)));
    }

    /// In ogni zona una cella sola: le misure sono quella o il suo doppio, mai qualcosa in mezzo.
    #[test]
    fn in_una_zona_le_misure_sono_una_o_due_celle() {
        for r in [R, Rett { w: 1000., ..R }, Rett { w: 317., ..R }, Rett { w: 1584., h: 700., ..R }] {
            for v in 0..7 {
                for l in 0..9 {
                    for quota in [None, Some((true, 0.61)), Some((false, 0.4))] {
                        let Some(p) = disponi(r, &ts(0..v), &ts(v..v + l), quota, M) else { continue };
                        for zona in [0..v, v..v + l] {
                            let rs: Vec<_> = zona.map(|id| rett(&p, id)).collect();
                            let cella = rs.iter().map(|r| r.h).fold(f32::INFINITY, f32::min);
                            for q in &rs {
                                let n = q.h / cella;
                                assert!((q.w - rs[0].w).abs() < 0.01, "larghezze diverse: {rs:?}");
                                assert!((n - 1.).abs() < 0.001 || (n - 2.).abs() < 0.001, "{v}+{l}: {n} celle, {rs:?}");
                                let riga = (q.y - rs.iter().map(|r| r.y).fold(f32::INFINITY, f32::min)) / cella;
                                assert!((riga - riga.round()).abs() < 0.001, "fuori riga: {rs:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// Fra le vicine chi lavora è un po' più alta; se così qualcuna non si legge, tutte uguali.
    #[test]
    fn chi_lavora_e_un_po_piu_grande() {
        for (v, l) in [(2, 0), (3, 0), (3, 3), (5, 2)] {
            let mut vicine = ts(0..v);
            vicine[0].peso = PIU_ALTA;
            let p = disponi(R, &vicine, &ts(v..v + l), None, M).unwrap();
            let x = rett(&p, 0).x;
            let stessa_colonna: Vec<_> = (1..v).map(|id| rett(&p, id)).filter(|r| (r.x - x).abs() < 0.1).collect();
            assert!(stessa_colonna.iter().all(|r| (rett(&p, 0).h / r.h - PIU_ALTA).abs() < 0.01), "{v}+{l}: {p:?}");
            assert_eq!(x, R.x, "la prima tocca la scelta");
            let tutte: f32 = (0..v + l).map(|id| area(rett(&p, id))).sum();
            assert!((tutte - area(R)).abs() < 5.);
        }
        let basso = Rett { w: 250., h: 260., ..R };
        let mut due = ts(0..2);
        due[0].peso = PIU_ALTA;
        let p = disponi(basso, &due, &[], None, M).unwrap();
        assert_eq!(rett(&p, 0).h, rett(&p, 1).h);
    }

    #[test]
    fn il_confine_fra_le_zone_va_a_scatti() {
        let r = Rett { w: 1200., ..R };
        let larga = |q| rett(&disponi(r, &ts(0..1), &ts(1..3), Some((true, q)), M).unwrap(), 0);
        assert_eq!(larga(0.6), larga(0.57), "stesso scatto");
        assert!((larga(0.6).w - 700.).abs() < 0.01, "{:?}", larga(0.6));
        assert!(larga(0.75).w > larga(0.6).w);
        // Uno scatto impossibile non nasconde nessuno: si ferma al più vicino che si legge.
        let p = disponi(r, &ts(0..1), &ts(1..3), Some((true, 0.99)), M).unwrap();
        assert!((0..3).all(|id| M.leggibile(rett(&p, id))) && rett(&p, 0).w > 800., "{p:?}");
        // Il verso scelto resta quello.
        let p = disponi(r, &ts(0..1), &ts(1..3), Some((false, 0.5)), M).unwrap();
        assert!((rett(&p, 0).w - 1200.).abs() < 0.01 && (rett(&p, 0).h - 400.).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn il_bordo_sta_fra_le_due_zone() {
        for (v, l, affiancate) in [(0..1, 1..3, true), (0..2, 2..5, false)] {
            let p = disponi(R, &ts(v.clone()), &ts(l.clone()), Some((affiancate, 0.6)), M).unwrap();
            let rs = |q: std::ops::Range<u64>| q.map(|id| rett(&p, id)).collect::<Vec<_>>();
            let b = bordo(&rs(v), &rs(l)).unwrap();
            assert!(b.affiancate == affiancate && b.prima && (b.totale - if affiancate { R.w } else { R.h }).abs() < 0.1, "{b:?}");
        }
        assert_eq!(bordo(&[R], &[]), None);
        assert_eq!(bordo(&[R], &[Rett { x: R.x + R.w, h: 300., ..R }]), None, "area a L");
    }

    #[test]
    fn quelle_che_non_entrano_lasciano_il_titolo_e_le_altre_restano_uguali() {
        let p = con_titoli(R, &ts(0..20), M).unwrap();
        let intere: Vec<_> = p.iter().filter_map(|(_, q)| if let Posto::Intera(r) = q { Some(*r) } else { None }).collect();
        assert!(intere.len() >= 10 && intere.len() < 20, "{}", intere.len());
        assert!(intere.iter().all(|r| M.leggibile(*r) && (r.w - intere[0].w).abs() < 0.01));
        assert!(p[..intere.len()].iter().all(|(_, q)| matches!(q, Posto::Intera(_))), "restano i titoli delle ultime");
        assert!(p.iter().all(|(_, Posto::Intera(r) | Posto::SoloTitolo(r))| r.y + r.h <= R.y + R.h + 0.1 && r.x + r.w <= R.x + R.w + 0.1));
        assert_eq!(con_titoli(Rett { h: 60., ..R }, &ts(0..2), M), None);
    }

    #[test]
    fn se_non_entrano_non_si_forza() {
        assert!(disponi(R, &ts(0..20), &ts(20..30), None, M).is_none());
        assert!(disponi(Rett { w: 200., ..R }, &ts(0..1), &[], None, M).is_none());
        assert_eq!(disponi(R, &[], &[], None, M), Some(vec![]));
        for (v, l) in [(15, 15), (1, 29), (29, 1)] {
            let t = std::time::Instant::now();
            disponi(Rett { w: 3000., h: 1800., ..R }, &ts(0..v), &ts(v..v + l), None, M).unwrap();
            assert!(t.elapsed().as_millis() < 50, "{:?}", t.elapsed());
        }
    }
}

