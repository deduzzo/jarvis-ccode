//! Ripartizione dello spazio fra coordinatore e sessioni, in punti.

use mosaico::{Ferma, Minimi, Posto, Rett, Tessera};

use crate::{
    BARRA_H, MARGINE, fascia,
    impostazioni::{Coordinatore, Preset},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aree {
    pub mosaico: Rett,
    /// Con il riquadro si può usare anche lo spazio in alto a destra.
    pub estensione: Option<Rett>,
    /// Comprende il bordo trascinabile.
    pub coordinatore: Option<Rett>,
}

fn spazio(vw: f32, vh: f32) -> Rett {
    let y = MARGINE + BARRA_H + 6.;
    Rett { x: MARGINE, y, w: (vw - 2. * MARGINE).max(0.), h: (vh - y - MARGINE).max(0.) }
}

/// I minimi cedono quando manca spazio. Il riquadro resta verticale.
fn limita(a: Rett, preset: Preset, w: f32, h: f32) -> (f32, f32) {
    match preset {
        Preset::Fascia => (a.w, h.max(120.).min(a.h * 0.6)),
        Preset::Sinistra | Preset::Destra => (w.max(280.).min(a.w * 0.6), a.h),
        Preset::Riquadro => {
            let max_h = a.h * 0.75;
            let w = w.max(260.).min(a.w * 0.45).min(max_h / 1.05);
            (w, h.max(300.).max(w * 1.05).min(max_h))
        }
        Preset::Separata => (0., 0.),
    }
}

/// Si adatta alla finestra senza perdere la misura scelta con il mouse.
pub fn calcola(vw: f32, vh: f32, c: Option<&Coordinatore>) -> Aree {
    let a = spazio(vw, vh);
    let mut aree = Aree { mosaico: a, estensione: None, coordinatore: None };
    let Some(c) = c else {
        aree.mosaico.h = (a.h - fascia::SPENTA_H).max(0.);
        return aree;
    };
    let (w, h) = match c.preset {
        Preset::Fascia => (a.w, c.fascia.unwrap_or((vh * 0.22).clamp(120., 240.))),
        Preset::Sinistra => (c.sinistra.unwrap_or(380.), a.h),
        Preset::Destra => (c.destra.unwrap_or(380.), a.h),
        Preset::Riquadro => c.riquadro.unwrap_or((300., 420.)),
        Preset::Separata => return aree,
    };
    let (w, h) = limita(a, c.preset, w, h);
    let x = if c.preset == Preset::Sinistra { a.x } else { a.x + (a.w - w) };
    aree.coordinatore = Some(Rett { x, y: a.y + (a.h - h), w, h });
    if c.preset == Preset::Fascia {
        aree.mosaico.h -= h;
    } else {
        aree.mosaico.w -= w;
        if c.preset == Preset::Sinistra {
            aree.mosaico.x += w;
        } else if c.preset == Preset::Riquadro {
            aree.estensione = Some(Rett { x, y: a.y, w, h: a.h - h });
        }
    }
    aree
}

/// Spostamento dall'inizio del gesto, così non si accumulano errori sui limiti.
pub fn trascina(c: &mut Coordinatore, iniziale: Rett, dx: f32, dy: f32, vw: f32, vh: f32) {
    let dx = if c.preset == Preset::Sinistra { dx } else { -dx };
    let (w, h) = limita(spazio(vw, vh), c.preset, iniziale.w + dx, iniziale.h - dy);
    match c.preset {
        Preset::Fascia => c.fascia = Some(h),
        Preset::Sinistra => c.sinistra = Some(w),
        Preset::Destra => c.destra = Some(w),
        Preset::Riquadro => c.riquadro = Some((w, h)),
        Preset::Separata => {}
    }
}

fn superficie(r: Rett) -> f32 {
    r.w * r.h
}

fn contiene(a: Rett, r: Rett) -> bool {
    r.x >= a.x - 0.01 && r.y >= a.y - 0.01 && r.x + r.w <= a.x + a.w + 0.01 && r.y + r.h <= a.y + a.h + 0.01
}

fn interseca(a: Rett, b: Rett) -> bool {
    a.x + 0.01 < b.x + b.w && b.x + 0.01 < a.x + a.w && a.y + 0.01 < b.y + b.h && b.y + 0.01 < a.y + a.h
}

impl Aree {
    pub fn disponi(&self, tessere: &[Tessera], ferma: Option<Ferma>, primo_piano: Option<u64>, minimi: Minimi) -> Vec<(u64, Posto)> {
        let sinistra = self.mosaico;
        let Some(destra) = self.estensione.filter(|r| r.h >= mosaico::TITOLO_H) else {
            return if primo_piano.is_some() { minimi.con_striscia(sinistra, tessere) } else { minimi.disponi(sinistra, tessere, ferma) };
        };
        // La L può essere divisa in due rettangoli con un taglio verticale oppure
        // orizzontale. In primo piano scegliamo il rettangolo più grande possibile.
        let sopra = Rett { w: sinistra.w + destra.w, h: destra.h, ..sinistra };
        let sotto = Rett { y: sopra.y + sopra.h, h: sinistra.h - sopra.h, ..sinistra };
        let preferisci_sopra = if minimi.leggibile(sopra) != minimi.leggibile(sinistra) {
            minimi.leggibile(sopra)
        } else {
            superficie(sopra) > superficie(sinistra)
        };
        let (grande, resto) = if preferisci_sopra { (sopra, sotto) } else { (sinistra, destra) };
        if let Some(id) = primo_piano {
            let (prima, altre): (Vec<_>, Vec<_>) = tessere.iter().copied().partition(|t| t.id == id);
            let mut posti = minimi.con_striscia(grande, &prima);
            posti.extend(minimi.disponi(resto, &altre, None));
            posti.sort_by_key(|(id, _)| *id);
            return posti;
        }
        let ferma = ferma.filter(|f| minimi.leggibile(f.rett) && tessere.iter().any(|t| t.id == f.id));
        if tessere.len() <= 1 {
            return match ferma {
                Some(f) => vec![(f.id, Posto::Intera(f.rett))],
                None => minimi.disponi(grande, tessere, None),
            };
        }
        let mut libere: Vec<_> = tessere.iter().copied().filter(|t| ferma.is_none_or(|f| t.id != f.id)).collect();
        libere.sort_by(|a, b| b.peso.total_cmp(&a.peso).then(a.id.cmp(&b.id)));
        let tagli = [(sinistra, destra), (sopra, sotto)];
        let Some((a, b, i)) = scegli_taglio(tagli, &libere, ferma, minimi) else {
            return minimi.disponi(grande, tessere, None);
        };
        // Disponiamo prima il braccio con la ferma. Se una colonna di soli titoli
        // si sovrappone alla ferma, raccogliamo quei titoli nell'altro braccio.
        let mut altre = libere.split_off(i);
        let (a, b) = if ferma.is_some_and(|f| contiene(b, f.rett)) {
            std::mem::swap(&mut libere, &mut altre);
            (b, a)
        } else {
            (a, b)
        };
        libere.extend(ferma.map(|f| Tessera { id: f.id, peso: 0. }));
        let mut posti = minimi.disponi(a, &libere, ferma);
        if let Some(f) = ferma {
            posti.retain(|&(id, p)| {
                if let Posto::SoloTitolo(r) = p
                    && interseca(f.rett, r)
                {
                    altre.extend(libere.iter().find(|t| t.id == id).copied());
                    return false;
                }
                true
            });
        }
        posti.extend(minimi.disponi(b, &altre, None));
        posti.sort_by_key(|(id, _)| *id);
        posti
    }
}

/// Restituisce i due bracci della L e quante tessere libere mettere nel primo.
fn scegli_taglio(tagli: [(Rett, Rett); 2], libere: &[Tessera], ferma: Option<Ferma>, minimi: Minimi) -> Option<(Rett, Rett, usize)> {
    let totale: f32 = libere.iter().map(|t| t.peso).sum();
    let mut migliore = None;
    let mut scarto = f32::INFINITY;
    for (mut a, mut b) in tagli {
        if superficie(a) < superficie(b) {
            std::mem::swap(&mut a, &mut b);
        }
        let fa = ferma.filter(|f| contiene(a, f.rett));
        let fb = ferma.filter(|f| contiene(b, f.rett));
        if ferma.is_some() && fa.is_none() && fb.is_none() {
            continue;
        }
        // Togliamo lo spazio già occupato dalla ferma prima di confrontare i pesi.
        let libera = |r, f: Option<Ferma>| (superficie(r) - f.map_or(0., |f| superficie(f.rett))).max(0.);
        let (sa, sb) = (libera(a, fa), libera(b, fb));
        let ca = minimi.capacita(a).saturating_sub(usize::from(fa.is_some()));
        let cb = minimi.capacita(b).saturating_sub(usize::from(fb.is_some()));
        let mut peso = 0.;
        for i in 0..=libere.len() {
            if i > 0 {
                peso += libere[i - 1].peso;
            }
            // Lascia vuoto un braccio solo se è troppo piccolo per una tessera
            // e nell'altro entrano tutte, senza sacrificarne una al solo titolo.
            if (i == 0 && fa.is_none() && (ca > 0 || cb < libere.len()))
                || (i == libere.len() && fb.is_none() && (cb > 0 || ca < libere.len()))
            {
                continue;
            }
            // Prima minimizziamo le tessere ridotte al titolo, poi lo scarto dai pesi.
            let titoli = i.saturating_sub(ca) + (libere.len() - i).saturating_sub(cb);
            let d = titoli as f32 + (sa / (sa + sb) - peso / totale).abs();
            if d < scarto {
                scarto = d;
                migliore = Some((a, b, i));
            }
        }
    }
    migliore
}

#[cfg(test)]
mod tests {
    use super::*;

    // Finestra 1016 × 852, con 1000 × 800 punti utili.
    const TUTTO: Rett = Rett { x: 8., y: 44., w: 1000., h: 800. };
    fn aree(c: &Coordinatore) -> Aree {
        calcola(1016., 852., Some(c))
    }

    fn con(preset: Preset) -> Coordinatore {
        Coordinatore { preset, ..Default::default() }
    }

    #[test]
    fn fascia_iniziale_e_barra_spenta_conservano_lo_spazio_di_prima() {
        for (h, fascia) in [(500., 120.), (1000., 220.), (1500., 240.)] {
            let a = calcola(1016., h, Some(&Coordinatore::default()));
            assert_eq!(a.coordinatore, Some(Rett { y: h - 8. - fascia, h: fascia, ..TUTTO }));
            assert_eq!(a.mosaico, Rett { h: h - 52. - fascia, ..TUTTO });
        }
        let spenta = calcola(1016., 852., None);
        assert_eq!(spenta.mosaico, Rett { h: 770., ..TUTTO });
        assert_eq!(spenta.coordinatore, None);
    }

    #[test]
    fn la_separata_restituisce_tutta_la_finestra_al_mosaico() {
        assert_eq!(aree(&con(Preset::Separata)), Aree { mosaico: TUTTO, estensione: None, coordinatore: None });
    }

    #[test]
    fn le_colonne_prendono_tutta_l_altezza_e_ricordano_larghezze_distinte() {
        let mut c = Coordinatore { sinistra: Some(320.), destra: Some(380.), ..con(Preset::Sinistra) };
        assert_eq!(aree(&c).coordinatore, Some(Rett { w: 320., ..TUTTO }));
        assert_eq!(aree(&c).mosaico, Rett { x: 328., w: 680., ..TUTTO });
        c.preset = Preset::Destra;
        assert_eq!(aree(&c).coordinatore, Some(Rett { x: 628., w: 380., ..TUTTO }));
        assert_eq!(aree(&c).mosaico, Rett { w: 620., ..TUTTO });
    }

    #[test]
    fn il_riquadro_lascia_libero_anche_lo_spazio_sopra() {
        let a = aree(&Coordinatore { riquadro: Some((300., 450.)), ..con(Preset::Riquadro) });
        assert_eq!(a.coordinatore, Some(Rett { x: 708., y: 394., w: 300., h: 450. }));
        assert_eq!(a.mosaico, Rett { w: 700., ..TUTTO });
        assert_eq!(a.estensione, Some(Rett { x: 708., w: 300., h: 350., ..TUTTO }));
    }

    #[test]
    fn trascinare_sposta_solo_il_bordo_interno_del_preset_scelto() {
        let mut c = Coordinatore { fascia: Some(200.), destra: Some(400.), sinistra: Some(340.), riquadro: Some((300., 450.)), ..Default::default() };
        for p in [Preset::Fascia, Preset::Sinistra, Preset::Destra, Preset::Riquadro] {
            c.preset = p;
            let r = aree(&c).coordinatore.unwrap();
            trascina(&mut c, r, 20., -30., 1016., 852.);
        }
        assert_eq!(c.fascia, Some(230.));
        assert_eq!(c.destra, Some(380.));
        assert_eq!(c.sinistra, Some(360.));
        assert_eq!(c.riquadro, Some((280., 480.)));
    }

    #[test]
    fn il_trascinamento_salva_solo_misure_raggiungibili() {
        for (preset, min, max) in [
            (Preset::Fascia, (1000., 120.), (1000., 480.)),
            (Preset::Sinistra, (280., 800.), (600., 800.)),
            (Preset::Destra, (280., 800.), (600., 800.)),
            (Preset::Riquadro, (260., 300.), (450., 600.)),
        ] {
            let mut c = con(preset);
            let r = aree(&c).coordinatore.unwrap();
            for (d, attesa) in [(5000., min), (-5000., max)] {
                let dx = if preset == Preset::Sinistra { -d } else { d };
                trascina(&mut c, r, dx, d, 1016., 852.);
                let salvata = match preset {
                    Preset::Fascia => (r.w, c.fascia.unwrap()),
                    Preset::Sinistra => (c.sinistra.unwrap(), r.h),
                    Preset::Destra => (c.destra.unwrap(), r.h),
                    Preset::Riquadro => c.riquadro.unwrap(),
                    Preset::Separata => unreachable!(),
                };
                assert!((salvata.0 - attesa.0).abs() < 0.01 && (salvata.1 - attesa.1).abs() < 0.01, "{preset:?} {salvata:?}");
            }
        }
    }

    #[test]
    fn restringere_la_finestra_non_cancella_la_preferenza() {
        let c = Coordinatore { destra: Some(560.), ..con(Preset::Destra) };
        let piccola = calcola(516., 452., Some(&c));
        assert_eq!(piccola.coordinatore.unwrap().w, 300.);
        assert_eq!(piccola.mosaico.w, 200.);
        assert_eq!(aree(&c).coordinatore.unwrap().w, 560.);
    }

    #[test]
    fn riquadro_verticale_anche_con_poco_spazio_e_misure_assurde() {
        let c = Coordinatore { riquadro: Some((50_000., 1.)), ..con(Preset::Riquadro) };
        for (w, h) in [(1016., 852.), (300., 180.), (1300., 240.), (12., 40.)] {
            let a = calcola(w, h, Some(&c));
            let r = a.coordinatore.unwrap();
            assert!(r.h > r.w || r.h == 0.);
            assert!(r.w >= 0. && r.h >= 0. && a.mosaico.w >= 0. && a.estensione.unwrap().h >= 0.);
            assert!(r.w <= (w - 16.).max(0.) && r.h <= (h - 52.).max(0.));
        }
    }

    fn rett(p: Posto) -> Rett {
        match p {
            Posto::Intera(r) | Posto::SoloTitolo(r) => r,
        }
    }

    #[test]
    fn il_cambio_di_attiva_non_schiaccia_le_tessere_neanche_con_proporzioni_estreme() {
        use crate::{bordi, mosaico_vista};
        use protocollo::Sintesi::AspettaPrompt;

        let stati = [(1, AspettaPrompt), (2, AspettaPrompt)];
        for (w, h) in [(300., 360.), (500., 180.), (460., 125.), (230., 250.)] {
            let a = Aree { mosaico: Rett { w, h, ..TUTTO }, estensione: None, coordinatore: None };
            for fattori in [bordi::Proporzioni::new(), bordi::Proporzioni::from([(1, 100.), (2, 0.01)])] {
                for (attiva, evidenza) in [(Some(1), None), (Some(2), Some(1)), (None, Some(2))] {
                    let mut pesi = mosaico_vista::pesi(&stati, attiva, evidenza, &[], None);
                    bordi::applica(&mut pesi, &fattori, None);
                    let posti = a.disponi(&pesi, None, None, mosaico_vista::minimi(12., 0.6, 19., false, 0.));
                    // A 12 pt: 30 colonne da 7,2 pt e 6 righe da 16, più titolo e margini.
                    assert_eq!(posti.len(), 2);
                    assert!(posti.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if r.w >= 230. && r.h >= 125.)), "{posti:?}");
                    assert!(!interseca(rett(posti[0].1), rett(posti[1].1)));
                }
            }
        }
    }

    #[test]
    fn il_riquadro_preferisce_il_braccio_leggibile_anche_se_ha_meno_superficie() {
        let a = calcola(416., 652., Some(&con(Preset::Riquadro)));
        for primo in [None, Some(1)] {
            let p = a.disponi(&[Tessera { id: 1, peso: 12. }], None, primo, Minimi { w: 230., h: 125. });
            assert!(matches!(p[0].1, Posto::Intera(r) if r.w >= 230. && r.h >= 125.), "{p:?}");
        }
    }

    #[test]
    fn con_poco_spazio_sopra_il_riquadro_usa_la_sinistra_per_entrambe() {
        let a = calcola(700., 450., Some(&con(Preset::Riquadro)));
        let ts = [Tessera { id: 1, peso: 1200. }, Tessera { id: 2, peso: 0.03 }];
        let p = a.disponi(&ts, None, None, Minimi { w: 230., h: 125. });
        assert!(p.iter().all(|(_, posto)| matches!(posto, Posto::Intera(r) if r.h >= 125. && contiene(a.mosaico, *r))), "{p:?}");
    }

    #[test]
    fn il_taglio_della_l_segue_i_pesi_e_riempie_entrambi_i_bracci() {
        let a = aree(&Coordinatore { riquadro: Some((300., 450.)), ..con(Preset::Riquadro) });
        let mut ts = [Tessera { id: 1, peso: 1. }, Tessera { id: 2, peso: 1. }];
        let p = a.disponi(&ts, None, None, Minimi::default());
        assert_eq!(p[0], (1, Posto::Intera(Rett { h: 350., ..TUTTO })));
        assert_eq!(p[1], (2, Posto::Intera(Rett { y: 394., w: 700., h: 450., ..TUTTO })));
        ts[1].peso = 6.;
        let p = a.disponi(&ts, None, None, Minimi::default());
        assert_eq!(p[0], (1, Posto::Intera(a.estensione.unwrap())));
        assert_eq!(p[1], (2, Posto::Intera(a.mosaico)));
    }

    #[test]
    fn riquadro_e_primo_piano_lasciano_visibili_le_vicine() {
        let a = aree(&con(Preset::Riquadro));
        let ts = [Tessera { id: 1, peso: 1. }, Tessera { id: 2, peso: 18. }, Tessera { id: 3, peso: 1. }];
        let p = a.disponi(&ts, None, Some(2), Minimi::default());
        assert_eq!(p[1], (2, Posto::Intera(a.mosaico)));
        for i in [0, 2] {
            assert!(rett(p[i].1).x >= 708.);
            assert!(!interseca(rett(p[i].1), a.coordinatore.unwrap()));
        }
    }

    #[test]
    fn usa_entrambi_i_bracci_senza_ridurre_inutilmente_le_tessere_a_titoli() {
        let a = calcola(700., 450., Some(&con(Preset::Riquadro)));
        let ts: Vec<_> = (0..4).map(|id| Tessera { id, peso: if id == 0 { 12. } else { 1. } }).collect();
        let p = a.disponi(&ts, None, None, Minimi::default());
        assert!(p.iter().all(|(_, posto)| matches!(posto, Posto::Intera(_))), "{p:?}");
    }

    #[test]
    fn quando_manca_lo_spazio_anche_per_un_titolo_sopra_il_riquadro_si_usa_solo_la_sinistra() {
        let a = calcola(700., 110., Some(&con(Preset::Riquadro)));
        let ts = [Tessera { id: 1, peso: 12. }, Tessera { id: 2, peso: 1. }];
        for primo in [Some(1), None] {
            let p = a.disponi(&ts, None, primo, Minimi::default());
            assert!(p.iter().all(|&(_, posto)| !interseca(rett(posto), a.coordinatore.unwrap())), "{p:?}");
        }
    }

    #[test]
    fn il_riquadro_non_copre_neanche_una_tessera_ferma() {
        let c = con(Preset::Riquadro);
        let a = aree(&c);
        let f = Ferma { id: 2, rett: Rett { x: 708., w: 300., h: 380., ..TUTTO } };
        let p = a.disponi(&[Tessera { id: 1, peso: 1. }, Tessera { id: 2, peso: 12. }], Some(f), None, Minimi::default());
        assert_eq!(p[1], (2, Posto::Intera(f.rett)));
        for (a, n) in [(a, 2), (a, 3), (a, 5), (a, 10), (a, 24), (calcola(500., 340., Some(&c)), 9)] {
            let mut ts: Vec<_> = (0..n).map(|id| Tessera { id, peso: 1. }).collect();
            let prima = a.disponi(&ts, None, None, Minimi::default());
            ts[0].peso = 12.;
            for &(id, posto) in &prima {
                let Posto::Intera(r) = posto else { continue };
                let p = a.disponi(&ts, Some(Ferma { id, rett: r }), None, Minimi::default());
                assert_eq!(p.len(), n as usize);
                let (i, Posto::Intera(dopo)) = p[id as usize] else { panic!("ferma nascosta") };
                assert_eq!((i, dopo.x, dopo.y), (id, r.x, r.y));
                assert!((dopo.w - r.w).abs() < 0.01 && (dopo.h - r.h).abs() < 0.01);
                for (i, &(_, pos)) in p.iter().enumerate() {
                    let r = rett(pos);
                    assert!(!interseca(r, a.coordinatore.unwrap()));
                    assert!(p[..i].iter().all(|&(_, altro)| !interseca(r, rett(altro))), "{id} {p:?}");
                }
            }
        }
    }
}
