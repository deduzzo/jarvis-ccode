//! Ripartizione dello spazio fra coordinatore e sessioni, in punti.

use std::collections::BTreeSet;

use mosaico::{Ferma, Minimi, Posto, Rett, Tessera};

use crate::{
    BARRA_H, MARGINE, fascia,
    impostazioni::{Coordinatore, Preset},
    zone::{self, Confine},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aree {
    pub mosaico: Rett,
    /// Con il riquadro si può usare anche lo spazio sopra di lui, a destra o a sinistra.
    pub estensione: Option<Rett>,
    /// Comprende il bordo trascinabile.
    pub coordinatore: Option<Rett>,
}

fn spazio(vw: f32, vh: f32) -> Rett {
    let y = MARGINE + BARRA_H + 6.;
    Rett { x: MARGINE, y, w: (vw - 2. * MARGINE).max(0.), h: (vh - y - MARGINE).max(0.) }
}

/// Le larghezze di coordinatore e attiva vanno in ventesimi: così i bordi cadono in linea fra loro.
const PASSI: f32 = 20.;
/// Le altezze del riquadro: ciò che resta sopra è una parte semplice del totale, e si divide in
/// righe alte come quelle accanto.
const ALTEZZE_RIQUADRO: [f32; 5] = [1. / 4., 1. / 3., 1. / 2., 2. / 3., 3. / 4.];

/// Il numero intero di passi più vicino a `v` che resta fra `min` e `max`.
fn a_passi(v: f32, passo: f32, min: f32, max: f32) -> f32 {
    let (da, a) = ((min / passo - 0.001).ceil(), (max / passo + 0.001).floor());
    if passo <= 0. || da > a { v.max(min).min(max) } else { (v / passo).round().clamp(da, a) * passo }
}

fn altezza_riquadro(h: f32, totale: f32, min: f32) -> f32 {
    let vicina = |a: &f32, b: &f32| (a - h).abs().total_cmp(&(b - h).abs());
    ALTEZZE_RIQUADRO.map(|f| f * totale).into_iter().filter(|a| *a >= min - 0.01).min_by(vicina).unwrap_or(min)
}

/// I minimi cedono quando manca spazio. Il riquadro resta verticale.
fn limita(a: Rett, preset: Preset, w: f32, h: f32) -> (f32, f32) {
    match preset {
        Preset::Fascia => (a.w, h.max(120.).min(a.h * 0.6)),
        Preset::Sinistra | Preset::Destra => (a_passi(w, a.w / PASSI, 280_f32.min(a.w * 0.6), a.w * 0.6), a.h),
        Preset::Riquadro | Preset::RiquadroSinistra => {
            let max_h = a.h * 0.75;
            let max_w = (a.w * 0.45).min(max_h / 1.05);
            let w = a_passi(w, a.w / PASSI, 260_f32.min(max_w), max_w);
            (w, altezza_riquadro(h, a.h, 300_f32.max(w * 1.05).min(max_h)))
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
        Preset::Riquadro | Preset::RiquadroSinistra => c.riquadro.unwrap_or((300., 420.)),
        Preset::Separata => return aree,
    };
    let (w, h) = limita(a, c.preset, w, h);
    let a_sinistra = matches!(c.preset, Preset::Sinistra | Preset::RiquadroSinistra);
    let x = if a_sinistra { a.x } else { a.x + (a.w - w) };
    aree.coordinatore = Some(Rett { x, y: a.y + (a.h - h), w, h });
    if c.preset == Preset::Fascia {
        aree.mosaico.h -= h;
    } else {
        aree.mosaico.w -= w;
        if a_sinistra {
            aree.mosaico.x += w;
        }
        if matches!(c.preset, Preset::Riquadro | Preset::RiquadroSinistra) {
            aree.estensione = Some(Rett { x, y: a.y, w, h: a.h - h });
        }
    }
    aree
}

/// Spostamento dall'inizio del gesto, così non si accumulano errori sui limiti.
pub fn trascina(c: &mut Coordinatore, iniziale: Rett, dx: f32, dy: f32, vw: f32, vh: f32) {
    let dx = if matches!(c.preset, Preset::Sinistra | Preset::RiquadroSinistra) { dx } else { -dx };
    let a = spazio(vw, vh);
    let (w, h) = limita(a, c.preset, iniziale.w + dx, iniziale.h - dy);
    let h = if c.preset == Preset::Fascia { a_passi(h, a.h / PASSI, 120_f32.min(a.h * 0.6), a.h * 0.6) } else { h };
    match c.preset {
        Preset::Fascia => c.fascia = Some(h),
        Preset::Sinistra => c.sinistra = Some(w),
        Preset::Destra => c.destra = Some(w),
        Preset::Riquadro | Preset::RiquadroSinistra => c.riquadro = Some((w, h)),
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

/// Col coordinatore in basso a sinistra tutto è lo specchio di quando sta a destra: si calcola
/// sull'area ribaltata e si ribalta il risultato. La scelta sta quindi a destra, a tutta altezza.
impl Aree {
    pub fn specchiata(&self) -> bool {
        self.estensione.is_some_and(|e| e.x < self.mosaico.x - 0.01)
    }

    fn ribalta(&self, r: Rett) -> Rett {
        let e = self.estensione.unwrap_or(self.mosaico);
        let (da, a) = (e.x.min(self.mosaico.x), (e.x + e.w).max(self.mosaico.x + self.mosaico.w));
        Rett { x: da + a - r.x - r.w, ..r }
    }

    fn ribaltata(&self) -> Aree {
        Aree { mosaico: self.ribalta(self.mosaico), estensione: self.estensione.map(|r| self.ribalta(r)), coordinatore: self.coordinatore.map(|r| self.ribalta(r)) }
    }

    fn ribalta_posti(&self, mut posti: Vec<(u64, Posto)>) -> Vec<(u64, Posto)> {
        for (_, Posto::Intera(r) | Posto::SoloTitolo(r)) in &mut posti {
            *r = self.ribalta(*r);
        }
        posti
    }
}

impl Aree {
    pub fn disponi(&self, tessere: &[Tessera], ferma: Option<Ferma>, primo_piano: Option<u64>, minimi: Minimi) -> Vec<(u64, Posto)> {
        if self.specchiata() {
            let ferma = ferma.map(|f| Ferma { rett: self.ribalta(f.rett), ..f });
            return self.ribalta_posti(self.ribaltata().disponi(tessere, ferma, primo_piano, minimi));
        }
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

impl Aree {
    /// La larghezza su cui si misura la quota dell'attiva: tutto il mosaico, anche sopra il riquadro.
    fn larghezza(&self) -> f32 {
        self.mosaico.w + self.estensione.map_or(0., |r| r.w)
    }

    /// Le `vicine` grandi dalla parte della scelta, le altre piccole verso l'esterno. L'ordine è
    /// quello di `tessere`; un peso sopra 1 dice chi è al lavoro.
    pub fn zone(&self, tessere: &[Tessera], vicine: &BTreeSet<u64>, confine: Option<Confine>, minimi: Minimi) -> Vec<(u64, Posto)> {
        if self.specchiata() {
            return self.ribalta_posti(self.ribaltata().zone(tessere, vicine, confine, minimi));
        }
        // Chi lavora è un po' più alta: di quanto, lo decide la prima misura che non lascia righe
        // sfalsate di pochi punti. Alla peggio tutte uguali.
        let prova = |alta: f32| {
            let ts: Vec<_> = tessere.iter().map(|t| Tessera { peso: if t.peso > 1. { alta } else { 1. }, ..*t }).collect();
            self.zone_con(&ts, vicine, confine, minimi)
        };
        zone::ALTEZZE.into_iter().map(prova).find(|p| !zone::sfalsate(p)).unwrap_or_else(|| prova(1.))
    }

    fn zone_con(&self, tessere: &[Tessera], vicine: &BTreeSet<u64>, confine: Option<Confine>, minimi: Minimi) -> Vec<(u64, Posto)> {
        let (v, l): (Vec<_>, Vec<_>) = tessere.iter().copied().partition(|t| vicine.contains(&t.id));
        let a = self.mosaico;
        // Se non entrano tutte, le lontane sono le prime a ridursi al titolo.
        let ordinate: Vec<_> = v.iter().chain(&l).copied().collect();
        let posti = match self.estensione.filter(|r| minimi.leggibile(*r)) {
            None => zone::disponi(a, &v, &l, confine, minimi).or_else(|| zone::con_titoli(a, &ordinate, minimi)),
            Some(destra) => {
                let sopra = Rett { w: a.w + destra.w, h: destra.h, ..a };
                let sotto = Rett { y: a.y + destra.h, h: a.h - destra.h, ..a };
                let due = (!v.is_empty() && !l.is_empty())
                    .then(|| zone::disponi_in_due(&[(a, destra), (sopra, sotto), (sotto, sopra)], &v, &l, minimi));
                due.flatten().or_else(|| zone::in_due_bracci(&[(a, destra), (sopra, sotto)], &ordinate, minimi))
            }
        };
        let mut posti = posti.unwrap_or_else(|| self.disponi(&pesate(tessere, vicine), None, None, minimi));
        posti.sort_by_key(|(id, _)| *id);
        posti
    }

    /// L'attiva sta in alto a sinistra e prende tutta l'altezza, con una larghezza che dipende
    /// solo da `quota`. Le altre si dispongono nello spazio che resta a destra.
    pub fn con_attiva(&self, tessere: &[Tessera], vicine: &BTreeSet<u64>, id: u64, quota: f32, confine: Option<Confine>, minimi: Minimi) -> Vec<(u64, Posto)> {
        if self.specchiata() {
            return self.ribalta_posti(self.ribaltata().con_attiva(tessere, vicine, id, quota, confine, minimi));
        }
        let a = self.mosaico;
        let altre: Vec<_> = tessere.iter().copied().filter(|t| t.id != id).collect();
        let colonna = if altre.is_empty() || !minimi.leggibile(a) {
            minimi.leggibile(a).then_some((a, Vec::new()))
        } else if a.w >= 2. * minimi.w {
            let w = (self.larghezza() * quota).min(a.w - minimi.w).max(minimi.w);
            let resto = Aree { mosaico: Rett { x: a.x + w, w: a.w - w, ..a }, ..*self };
            Some((Rett { w, ..a }, resto.zone(&altre, vicine, confine, minimi)))
        } else {
            // Due colonne non entrano accanto al riquadro, ma le altre possono stare sopra di lui.
            self.estensione
                .filter(|&r| minimi.capacita(r) >= altre.len())
                .map(|r| (a, Aree { mosaico: r, estensione: None, ..*self }.zone(&altre, vicine, confine, minimi)))
        };
        let Some((r, mut posti)) = colonna else {
            // Finestra stretta: l'attiva resta la prima, con la stessa quota, e le altre vanno sotto.
            if self.estensione.is_none() && a.w >= minimi.w && a.h >= 2. * minimi.h {
                let h = (a.h * quota).min(a.h - minimi.h).max(minimi.h);
                let resto = Aree { mosaico: Rett { y: a.y + h, h: a.h - h, ..a }, ..*self };
                let mut posti = resto.zone(&altre, vicine, confine, minimi);
                posti.push((id, Posto::Intera(Rett { h, ..a })));
                posti.sort_by_key(|(id, _)| *id);
                return posti;
            }
            let mut altre = pesate(&altre, vicine);
            let peso: f32 = altre.iter().map(|t| t.peso).sum();
            altre.push(Tessera { id, peso: (peso * quota / (1. - quota)).max(1.) });
            return self.disponi(&altre, None, None, minimi);
        };
        posti.push((id, Posto::Intera(r)));
        posti.sort_by_key(|(id, _)| *id);
        posti
    }

    /// Il bordo che allarga o stringe l'attiva in `r`: la presa e se è verticale.
    /// Manca se l'attiva occupa già tutto.
    pub fn bordo_attiva(&self, r: Rett) -> Option<(Rett, bool)> {
        if self.specchiata() {
            return self.ribaltata().bordo_attiva(self.ribalta(r)).map(|(presa, verticale)| (self.ribalta(presa), verticale));
        }
        let a = self.mosaico;
        let presa = zone::PRESA;
        if r.x + r.w < a.x + a.w - 0.01 {
            Some((Rett { x: r.x + r.w - presa / 2., w: presa, ..r }, true))
        } else if self.estensione.is_none() && r.y + r.h < a.y + a.h - 0.01 {
            Some((Rett { y: r.y + r.h - presa / 2., h: presa, ..r }, false))
        } else {
            None
        }
    }

    /// La quota che porta l'attiva alla misura `lunga`, entro ciò che lascia leggibili le altre.
    pub fn quota_attiva(&self, verticale: bool, lunga: f32, minimi: Minimi) -> f32 {
        let a = self.mosaico;
        let (spazio, totale, minimo) = if verticale { (a.w, self.larghezza(), minimi.w) } else { (a.h, a.h, minimi.h) };
        a_passi(lunga, totale / PASSI, minimo, (spazio - minimo).max(minimo)) / totale
    }
}

/// Per quando non entrano tutte: le lontane sono le prime a ridursi al titolo.
fn pesate(tessere: &[Tessera], vicine: &BTreeSet<u64>) -> Vec<Tessera> {
    let base = |id| if vicine.contains(&id) { zone::PESO_VICINA } else { zone::PESO_LONTANA };
    tessere.iter().map(|t| Tessera { id: t.id, peso: base(t.id) * t.peso }).collect()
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
        let mut c = Coordinatore { sinistra: Some(310.), destra: Some(410.), ..con(Preset::Sinistra) };
        assert_eq!(aree(&c).coordinatore, Some(Rett { w: 300., ..TUTTO }), "al ventesimo più vicino");
        assert_eq!(aree(&c).mosaico, Rett { x: 308., w: 700., ..TUTTO });
        c.preset = Preset::Destra;
        assert_eq!(aree(&c).coordinatore, Some(Rett { x: 608., w: 400., ..TUTTO }));
        assert_eq!(aree(&c).mosaico, Rett { w: 600., ..TUTTO });
    }

    #[test]
    fn il_riquadro_lascia_libero_anche_lo_spazio_sopra() {
        let a = aree(&Coordinatore { riquadro: Some((290., 420.)), ..con(Preset::Riquadro) });
        assert_eq!(a.coordinatore, Some(Rett { x: 708., y: 444., w: 300., h: 400. }));
        assert_eq!(a.mosaico, Rett { w: 700., ..TUTTO });
        assert_eq!(a.estensione, Some(Rett { x: 708., w: 300., h: 400., ..TUTTO }));
    }

    #[test]
    fn trascinare_sposta_solo_il_bordo_interno_del_preset_scelto() {
        let mut c = Coordinatore { fascia: Some(200.), destra: Some(400.), sinistra: Some(350.), riquadro: Some((350., 400.)), ..Default::default() };
        for p in [Preset::Fascia, Preset::Sinistra, Preset::Destra, Preset::Riquadro] {
            c.preset = p;
            let r = aree(&c).coordinatore.unwrap();
            trascina(&mut c, r, 45., -80., 1016., 852.);
        }
        assert_eq!(c.fascia, Some(280.));
        assert_eq!(c.destra, Some(350.));
        assert_eq!(c.sinistra, Some(400.));
        assert_eq!(c.riquadro, Some((300., 800. * (2. / 3.))));
    }

    #[test]
    fn il_trascinamento_salva_solo_misure_raggiungibili() {
        for (preset, min, max) in [
            (Preset::Fascia, (1000., 120.), (1000., 480.)),
            (Preset::Sinistra, (300., 800.), (600., 800.)),
            (Preset::Destra, (300., 800.), (600., 800.)),
            (Preset::Riquadro, (300., 400.), (450., 600.)),
            (Preset::RiquadroSinistra, (300., 400.), (450., 600.)),
        ] {
            let mut c = con(preset);
            let r = aree(&c).coordinatore.unwrap();
            for (d, attesa) in [(5000., min), (-5000., max)] {
                let dx = if matches!(preset, Preset::Sinistra | Preset::RiquadroSinistra) { -d } else { d };
                trascina(&mut c, r, dx, d, 1016., 852.);
                let salvata = match preset {
                    Preset::Fascia => (r.w, c.fascia.unwrap()),
                    Preset::Sinistra => (c.sinistra.unwrap(), r.h),
                    Preset::Destra => (c.destra.unwrap(), r.h),
                    Preset::Riquadro | Preset::RiquadroSinistra => c.riquadro.unwrap(),
                    Preset::Separata => unreachable!(),
                };
                assert!((salvata.0 - attesa.0).abs() < 0.01 && (salvata.1 - attesa.1).abs() < 0.01, "{preset:?} {salvata:?}");
            }
        }
    }

    #[test]
    fn restringere_la_finestra_non_cancella_la_preferenza() {
        let c = Coordinatore { destra: Some(550.), ..con(Preset::Destra) };
        let piccola = calcola(516., 452., Some(&c));
        assert_eq!(piccola.coordinatore.unwrap().w, 300.);
        assert_eq!(piccola.mosaico.w, 200.);
        assert_eq!(aree(&c).coordinatore.unwrap().w, 550.);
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
    fn il_cambio_di_attiva_non_schiaccia_le_tessere() {
        use crate::mosaico_vista;
        use protocollo::Sintesi::AspettaPrompt;

        let stati = [(1, AspettaPrompt), (2, AspettaPrompt)];
        for (w, h) in [(300., 360.), (500., 180.), (460., 125.), (230., 250.)] {
            let a = Aree { mosaico: Rett { w, h, ..TUTTO }, estensione: None, coordinatore: None };
            for (attiva, evidenza) in [(Some(1), None), (Some(2), Some(1)), (None, Some(2))] {
                let pesi = mosaico_vista::pesi(&stati, attiva, evidenza, &[], None);
                let posti = a.disponi(&pesi, None, None, mosaico_vista::minimi(12., 0.6, 19., false, 0.));
                // A 12 pt: 30 colonne da 7,2 pt e 6 righe da 16, più titolo e margini.
                assert_eq!(posti.len(), 2);
                assert!(posti.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if r.w >= 230. && r.h >= 125.)), "{posti:?}");
                assert!(!interseca(rett(posti[0].1), rett(posti[1].1)));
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
        let a = aree(&Coordinatore { riquadro: Some((300., 400.)), ..con(Preset::Riquadro) });
        let mut ts = [Tessera { id: 1, peso: 1. }, Tessera { id: 2, peso: 1. }];
        let p = a.disponi(&ts, None, None, Minimi::default());
        assert_eq!(p[0], (1, Posto::Intera(Rett { h: 400., ..TUTTO })));
        assert_eq!(p[1], (2, Posto::Intera(Rett { y: 444., w: 700., h: 400., ..TUTTO })));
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
        let f = Ferma { id: 2, rett: Rett { x: 708., w: 300., h: 340., ..TUTTO } };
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

    const LEGGIBILE: Minimi = Minimi { w: 230., h: 125. };

    fn posto(p: &[(u64, Posto)], id: u64) -> Posto {
        p.iter().find(|(i, _)| *i == id).unwrap().1
    }

    /// Una tessera per id, con pesi diversi: chi aspetta, chi lavora, chi riposa.
    fn pari() -> BTreeSet<u64> {
        (0..40).filter(|n| n % 2 == 0).collect()
    }

    fn tante(n: u64) -> Vec<Tessera> {
        (1..=n).map(|id| Tessera { id, peso: [8., 2., 0.55][id as usize % 3] }).collect()
    }

    #[test]
    fn l_attiva_sta_in_alto_a_sinistra_a_tutta_altezza_e_non_si_riduce() {
        for preset in [Preset::Fascia, Preset::Sinistra, Preset::Destra, Preset::Separata] {
            let a = calcola(1600., 1000., Some(&con(preset)));
            let attesa = Rett { w: a.mosaico.w * 0.6, ..a.mosaico };
            for n in 2..30 {
                for id in [1, 2, n] {
                    let p = a.con_attiva(&tante(n), &pari(), id, 0.6, None, LEGGIBILE);
                    assert_eq!(posto(&p, id), Posto::Intera(attesa), "{preset:?}, {n} tessere, attiva {id}");
                    assert_eq!(p.iter().map(|(id, _)| *id).collect::<Vec<_>>(), (1..=n).collect::<Vec<_>>());
                    for (i, &(_, uno)) in p.iter().enumerate() {
                        assert!(contiene(a.mosaico, rett(uno)));
                        assert!(p[..i].iter().all(|&(_, due)| !interseca(rett(uno), rett(due))), "{p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn il_riquadro_a_sinistra_e_lo_specchio_di_quello_a_destra() {
        for (vw, vh) in [(1600., 1000.), (1016., 852.), (700., 852.), (416., 652.), (300., 180.)] {
            let (d, s) = (calcola(vw, vh, Some(&con(Preset::Riquadro))), calcola(vw, vh, Some(&con(Preset::RiquadroSinistra))));
            let gira = |r: Rett| Rett { x: vw - r.x - r.w, ..r };
            let uguali = |a: Rett, b: Rett| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01;
            assert!(uguali(s.coordinatore.unwrap(), gira(d.coordinatore.unwrap())) && uguali(s.mosaico, gira(d.mosaico)));
            for n in 1..9 {
                let coppie = [
                    (d.con_attiva(&tante(n), &pari(), 1, 0.6, None, LEGGIBILE), s.con_attiva(&tante(n), &pari(), 1, 0.6, None, LEGGIBILE)),
                    (d.zone(&tante(n), &pari(), None, LEGGIBILE), s.zone(&tante(n), &pari(), None, LEGGIBILE)),
                    (d.disponi(&tante(n), None, Some(1), LEGGIBILE), s.disponi(&tante(n), None, Some(1), LEGGIBILE)),
                ];
                for (a, b) in coppie {
                    assert_eq!(a.len(), b.len());
                    for ((i, a), (j, b)) in a.into_iter().zip(b) {
                        assert!(i == j && matches!(a, Posto::Intera(_)) == matches!(b, Posto::Intera(_)));
                        assert!(uguali(gira(rett(a)), rett(b)), "{vw}×{vh}, {n}: {a:?} {b:?}");
                        assert!(!interseca(rett(b), s.coordinatore.unwrap()));
                    }
                }
            }
        }
    }

    /// Due tessere piccole non sono mai diverse «per poco»: o la stessa misura, o una si vede a
    /// colpo d'occhio che è un'altra. Lo stesso vale per i bordi, coordinatore compreso.
    #[test]
    fn niente_sfalsamenti_di_pochi_punti() {
        let (mut provate, mut storte) = (0, Vec::new());
        let (mut piu_grandi, mut confronti) = (0, 0);
        for preset in [Preset::Fascia, Preset::Destra, Preset::Sinistra, Preset::Riquadro, Preset::RiquadroSinistra, Preset::Separata] {
            for (vw, vh) in [(1280., 800.), (1440., 900.), (1600., 1000.), (1728., 1117.), (1920., 1080.), (2560., 1440.)] {
                let a = calcola(vw, vh, Some(&con(preset)));
                for n in 2..13 {
                    for quante in 0..n {
                        let vicine: BTreeSet<u64> = (2..2 + quante).collect();
                        // Chi lavora è più alta: nessuna, una, metà o tutte le vicine.
                        for lavorano in BTreeSet::from([0, 1.min(quante), quante / 2, quante]) {
                            let peso = |id| zone::altezza(if id >= 2 && id < 2 + lavorano { zone::PESO_AL_LAVORO } else { 1. });
                            let ts: Vec<_> = (1..=n).map(|id| Tessera { id, peso: peso(id) }).collect();
                            let p = a.con_attiva(&ts, &vicine, 1, 0.6, None, LEGGIBILE);
                            let rs: Vec<_> = p.iter().filter(|(id, q)| *id != 1 && matches!(q, Posto::Intera(_))).map(|(_, q)| rett(*q)).collect();
                            provate += 1;
                            // Se entrano tutte intere, chi lavora è più grande delle altre della sua
                            // colonna, salvo quando per leggerle tutte devono restare uguali.
                            let intere = rs.len() as u64 == n - 1;
                            let vicina = |id| p.iter().find_map(|(i, q)| if let (true, Posto::Intera(r)) = (*i == id, q) { Some(*r) } else { None });
                            for a in (2..2 + lavorano).filter_map(vicina) {
                                for b in (2 + lavorano..2 + quante).filter_map(vicina).filter(|b| intere && b.x == a.x) {
                                    piu_grandi += usize::from(a.h > 1.2 * b.h);
                                    confronti += 1;
                                }
                            }
                            if let Some((r, q)) = rs.iter().enumerate().find_map(|(i, r)| rs[..i].iter().find(|q| zone::quasi(*r, **q)).map(|q| (r, q))) {
                                storte.push(format!("{preset:?} {vw}×{vh}, {n} con {quante} vicine e {lavorano} al lavoro: {r:?} e {q:?}"));
                            }
                        }
                    }
                }
            }
        }
        assert!(piu_grandi * 10 >= confronti * 8, "chi lavora si distingue: {piu_grandi} su {confronti}");
        assert!(storte.is_empty(), "{} su {provate}:\n{}", storte.len(), storte.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn da_sola_l_attiva_prende_tutto_lo_spazio() {
        let a = calcola(1600., 1000., Some(&con(Preset::Fascia)));
        assert_eq!(a.con_attiva(&tante(1), &pari(), 1, 0.6, None, LEGGIBILE), [(1, Posto::Intera(a.mosaico))]);
    }

    #[test]
    fn la_larghezza_dell_attiva_lascia_sempre_leggibili_le_altre() {
        let a = calcola(1016., 852., Some(&con(Preset::Fascia)));
        for (quota, w) in [(0.9, 770.), (0.1, 230.), (0.5, 500.)] {
            let p = a.con_attiva(&tante(3), &pari(), 1, quota, None, LEGGIBILE);
            assert!(matches!(posto(&p, 1), Posto::Intera(r) if (r.w - w).abs() < 0.01), "{quota}: {p:?}");
            assert!(p.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if LEGGIBILE.leggibile(*r))), "{quota}: {p:?}");
        }
    }

    #[test]
    fn col_riquadro_l_attiva_arriva_in_fondo_e_le_altre_usano_anche_lo_spazio_sopra() {
        let a = calcola(1600., 1000., Some(&con(Preset::Riquadro)));
        let p = a.con_attiva(&tante(5), &pari(), 2, 0.6, None, LEGGIBILE);
        assert_eq!(posto(&p, 2), Posto::Intera(Rett { w: 1584. * 0.6, ..a.mosaico }));
        let est = a.estensione.unwrap();
        assert!(p.iter().any(|&(_, p)| interseca(rett(p), est)), "{p:?}");
        for (i, &(_, uno)) in p.iter().enumerate() {
            assert!(!interseca(rett(uno), a.coordinatore.unwrap()));
            assert!(p[..i].iter().all(|&(_, due)| !interseca(rett(uno), rett(due))), "{p:?}");
        }
        // Se accanto al coordinatore non entra una seconda colonna, le altre stanno sopra di lui.
        let a = calcola(700., 852., Some(&Coordinatore { riquadro: Some((280., 420.)), ..con(Preset::Riquadro) }));
        let p = a.con_attiva(&tante(2), &pari(), 2, 0.6, None, LEGGIBILE);
        assert_eq!(p, [(1, Posto::Intera(a.estensione.unwrap())), (2, Posto::Intera(a.mosaico))]);
    }

    /// Dove due colonne non entrano, l'attiva resta in alto a sinistra e le altre vanno sotto.
    #[test]
    fn in_una_finestra_stretta_le_altre_vanno_sotto_e_restano_leggibili() {
        let a = Aree { mosaico: Rett { w: 300., h: 700., ..TUTTO }, estensione: None, coordinatore: None };
        let p = a.con_attiva(&tante(3), &pari(), 2, 0.6, None, LEGGIBILE);
        let r = rett(posto(&p, 2));
        assert_eq!((r.x, r.y, r.w), (a.mosaico.x, a.mosaico.y, 300.));
        assert!((r.h - 420.).abs() < 0.01, "{p:?}");
        assert!(p.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if LEGGIBILE.leggibile(*r))), "{p:?}");
    }

    #[test]
    fn il_bordo_dell_attiva_salva_solo_misure_raggiungibili() {
        for preset in [Preset::Fascia, Preset::Riquadro] {
            let a = calcola(1600., 1000., Some(&con(preset)));
            let r = |quota| rett(posto(&a.con_attiva(&tante(3), &pari(), 1, quota, None, LEGGIBILE), 1));
            let (presa, verticale) = a.bordo_attiva(r(0.6)).unwrap();
            assert!(verticale && presa.h == a.mosaico.h && (presa.x + presa.w / 2. - r(0.6).w - a.mosaico.x).abs() < 0.01);
            for (voluta, attesa) in [(700., 9.), (0., 3.), (9000., if preset == Preset::Fascia { 17. } else { 13. })] {
                let quota = a.quota_attiva(true, voluta, LEGGIBILE);
                assert!((r(quota).w - attesa * 1584. / 20.).abs() < 0.01, "{preset:?} {voluta}: {:?}", r(quota));
            }
        }
        let stretta = Aree { mosaico: Rett { w: 300., h: 700., ..TUTTO }, estensione: None, coordinatore: None };
        let r = rett(posto(&stretta.con_attiva(&tante(2), &pari(), 1, 0.6, None, LEGGIBILE), 1));
        assert!(!stretta.bordo_attiva(r).unwrap().1);
        assert_eq!(stretta.quota_attiva(false, 350., LEGGIBILE), 0.5);
        assert_eq!(stretta.bordo_attiva(stretta.mosaico).map(|b| b.1), None);
    }

    #[test]
    fn nessun_panico_con_l_attiva_in_finestre_minuscole() {
        for preset in [Preset::Fascia, Preset::Sinistra, Preset::Riquadro, Preset::RiquadroSinistra, Preset::Separata] {
            for (w, h) in [(12., 40.), (100., 60.), (250., 130.), (300., 180.), (480., 216.), (1300., 90.)] {
                let a = calcola(w, h, Some(&con(preset)));
                for n in 1..6 {
                    assert_eq!(a.con_attiva(&tante(n), &pari(), 1, 0.6, None, LEGGIBILE).len(), n as usize, "{preset:?} {w}×{h}");
                }
            }
        }
    }
}
