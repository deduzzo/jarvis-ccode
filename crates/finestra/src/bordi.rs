//! Proporzioni manuali del mosaico e geometria dei bordi trascinabili.

use std::collections::BTreeMap;

use mosaico::{Ferma, Minimi, Posto, Rett, Tessera};

/// Il custode conserva l'id numerico anche attraverso lo standby e i riavvii.
pub type Proporzioni = BTreeMap<u64, f32>;

/// Limita anche i valori di un file di impostazioni modificato a mano.
pub fn sistema(proporzioni: &mut Proporzioni) {
    proporzioni.retain(|_, fattore| {
        if !fattore.is_finite() || *fattore <= 0. || *fattore == 1. {
            return false;
        }
        *fattore = fattore.clamp(0.01, 100.);
        true
    });
}

pub fn azzera(proporzioni: &mut Proporzioni) {
    proporzioni.clear();
}

pub fn applica(pesi: &mut [Tessera], proporzioni: &Proporzioni, primo_piano: Option<u64>) {
    if primo_piano.is_none() {
        for t in pesi {
            if let Some(fattore) = proporzioni.get(&t.id) {
                t.peso *= fattore;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bordo {
    pub rett: Rett,
    pub verticale: bool,
    minima: f32,
}

const TOLLERANZA: f32 = 0.01;
pub const PRESA: f32 = 6.;
/// Come per il trascinamento GPUI, tollera il tremolio del clic, qui sul solo asse utile.
pub const SOGLIA_TRASCINAMENTO: f32 = 2.;

/// Per trattare tutti i tagli come verticali, scambia gli assi prima e dopo il calcolo.
fn orienta(r: Rett, verticale: bool) -> Rett {
    if verticale { r } else { Rett { x: r.y, y: r.x, w: r.h, h: r.w } }
}

/// Segue i due lati fino al primo incrocio comune. In una giunzione a T bisogna
/// muovere insieme tutti i tratti. Se un lato finisce prima, il bordo è bloccato.
fn fine_comune(intere: &[Rett], x: f32, y: f32, minima: f32) -> Option<f32> {
    let mut fine = [y; 2];
    let mut spazio = [f32::MAX; 2];
    loop {
        let i = usize::from(fine[1] < fine[0]);
        let r = intere.iter().find(|r| {
            let bordo = if i == 0 { r.x + r.w } else { r.x };
            (bordo - x).abs() < TOLLERANZA && (r.y - fine[i]).abs() < TOLLERANZA
        })?;
        fine[i] = r.y + r.h;
        spazio[i] = spazio[i].min(r.w - minima);
        if (fine[0] - fine[1]).abs() < TOLLERANZA {
            return (spazio[0].max(spazio[1]) > TOLLERANZA).then_some(fine[0]);
        }
    }
}

pub fn maniglie(posti: &[(u64, Posto)], ferma: Option<Ferma>, primo_piano: Option<u64>, minimi: Minimi) -> Vec<Bordo> {
    let mut bordi = Vec::new();
    for verticale in [true, false] {
        let intere: Vec<_> = posti
            .iter()
            .filter_map(|&(id, p)| match p {
                Posto::Intera(r) if Some(id) != primo_piano && ferma.is_none_or(|f| f.id != id) && r.w > TOLLERANZA && r.h > TOLLERANZA => {
                    Some(orienta(r, verticale))
                }
                _ => None,
            })
            .collect();
        let minima = if verticale { minimi.w } else { minimi.h };
        for r in &intere {
            let x = r.x + r.w;
            if let Some(fine) = fine_comune(&intere, x, r.y, minima) {
                let presa = Rett { x: x - PRESA / 2., y: r.y, w: PRESA, h: fine - r.y };
                bordi.push(Bordo { rett: orienta(presa, verticale), verticale, minima });
            }
        }
    }
    bordi
}

#[derive(Debug)]
pub struct Trascinamento {
    /// La disposizione iniziale rimane congelata, salvo i lati adiacenti al bordo.
    pub posti: Vec<(u64, Posto)>,
    verticale: bool,
    presa: f32,
    vicine: Vec<(usize, Rett, bool)>,
    min: f32,
    max: f32,
}

impl Bordo {
    pub fn inizia(self, posti: &[(u64, Posto)], puntatore: (f32, f32)) -> Trascinamento {
        let verticale = self.verticale;
        let presa = if verticale { puntatore.0 } else { puntatore.1 };
        let zona = orienta(self.rett, verticale);
        let x = zona.x + zona.w / 2.;
        let mut vicine = Vec::new();
        let (mut min, mut max) = (f32::MIN, f32::MAX);
        for (i, &(_, p)) in posti.iter().enumerate() {
            let Posto::Intera(r) = p else { continue };
            let r = orienta(r, verticale);
            if r.y < zona.y - TOLLERANZA || r.y + r.h > zona.y + zona.h + TOLLERANZA {
                continue;
            }
            if (r.x + r.w - x).abs() < TOLLERANZA {
                min = min.max((self.minima - r.w).min(0.));
                vicine.push((i, r, true));
            } else if (r.x - x).abs() < TOLLERANZA {
                max = max.min((r.w - self.minima).max(0.));
                vicine.push((i, r, false));
            }
        }
        Trascinamento { posti: posti.to_vec(), verticale, presa, vicine, min, max }
    }
}

impl Trascinamento {
    pub fn sposta(&mut self, puntatore: (f32, f32)) {
        let ora = if self.verticale { puntatore.0 } else { puntatore.1 };
        let delta = ora - self.presa;
        let d = if delta.abs() <= SOGLIA_TRASCINAMENTO { 0. } else { delta.clamp(self.min, self.max) };
        for &(i, r, prima) in &self.vicine {
            let nuovo = if prima { Rett { w: r.w + d, ..r } } else { Rett { x: r.x + d, w: r.w - d, ..r } };
            self.posti[i].1 = Posto::Intera(orienta(nuovo, self.verticale));
        }
    }

    /// Una sola dimensione è cambiata, quindi il rapporto delle lunghezze è
    /// anche quello delle aree. Si applica al fattore precedente della sessione.
    pub fn salva(&self, proporzioni: &mut Proporzioni) -> bool {
        let mut cambiati = false;
        for &(i, prima, _) in &self.vicine {
            let (id, Posto::Intera(ora)) = self.posti[i] else { continue };
            let rapporto = orienta(ora, self.verticale).w / prima.w;
            if rapporto != 1. {
                *proporzioni.entry(id).or_insert(1.) *= rapporto;
                cambiati = true;
            }
        }
        if cambiati {
            sistema(proporzioni);
        }
        cambiati
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intera(id: u64, x: f32, y: f32, w: f32, h: f32) -> (u64, Posto) {
        (id, Posto::Intera(Rett { x, y, w, h }))
    }

    #[test]
    fn i_fattori_seguono_gli_id_e_moltiplicano_i_pesi_automatici() {
        let mut proporzioni = Proporzioni::from([(8, 0.5), (1, 2.), (4, 1.5)]);
        let base = [Tessera { id: 8, peso: 12. }, Tessera { id: 2, peso: 4. }, Tessera { id: 1, peso: 2. }];
        let mut pesi = base;
        applica(&mut pesi, &proporzioni, None);
        assert_eq!(pesi.map(|t| t.peso), [6., 4., 4.]);
        let mut attiva = [Tessera { id: 1, peso: 12. }];
        applica(&mut attiva, &proporzioni, None);
        assert_eq!(attiva[0].peso, 24.);

        azzera(&mut proporzioni);
        assert!(proporzioni.is_empty());
        let mut automatici = base;
        applica(&mut automatici, &proporzioni, None);
        assert_eq!(automatici, base);
    }

    #[test]
    fn i_pesi_non_validi_non_compromettono_la_disposizione() {
        let mut p = Proporzioni::from([(1, f32::NAN), (2, 0.), (3, -2.), (4, f32::MAX), (5, 1.), (6, 1.5)]);
        sistema(&mut p);
        assert_eq!(p, Proporzioni::from([(4, 100.), (6, 1.5)]));
    }

    #[test]
    fn in_primo_piano_restano_fisse_la_grande_e_la_sua_quota() {
        let base = [Tessera { id: 1, peso: 18. }, Tessera { id: 2, peso: 1. }, Tessera { id: 3, peso: 1. }];
        let mut pesi = base;
        applica(&mut pesi, &Proporzioni::from([(2, 80.)]), Some(1));
        assert_eq!(pesi, base);
        let posti = mosaico::con_striscia(Rett { x: 0., y: 0., w: 800., h: 500. }, &pesi);
        let bordi = maniglie(&posti, None, Some(1), Minimi::default());
        assert_eq!(bordi.len(), 1);
        assert!(bordi[0].verticale);
    }

    #[test]
    fn il_clic_con_un_piccolo_movimento_non_salva_le_proporzioni() {
        let posti = [intera(2, 0., 0., 300., 200.), intera(5, 0., 200., 300., 200.)];
        let bordo = maniglie(&posti, None, None, Minimi::default())[0];
        let prima = Proporzioni::from([(2, 1.5), (5, 0.75)]);
        for fine in [(50., 200.), (50., 201.5), (280., 198.)] {
            let mut t = bordo.inizia(&posti, (50., 200.));
            let mut p = prima.clone();
            t.sposta(fine);
            assert!(!t.salva(&mut p), "{fine:?}");
            assert_eq!(p, prima);
            assert_eq!(t.posti, posti);
        }
    }

    #[test]
    fn il_trascinamento_rispetta_il_minimo_del_testo_su_entrambi_gli_assi() {
        for (posti, minimo) in [
            ([intera(1, 0., 0., 300., 200.), intera(2, 0., 200., 300., 200.)], 125.),
            ([intera(1, 0., 0., 300., 200.), intera(2, 300., 0., 300., 200.)], 230.),
        ] {
            let bordo = maniglie(&posti, None, None, Minimi { w: 230., h: 125. })[0];
            let mut t = bordo.inizia(&posti, (300., 200.));
            for (indice, fine) in [(0, -500.), (1, 1000.)] {
                t.sposta((fine, fine));
                let Posto::Intera(r) = t.posti[indice].1 else { panic!("tessera nascosta") };
                assert_eq!(orienta(r, bordo.verticale).w, minimo);
            }
        }
    }

    #[test]
    fn trascinare_sposta_il_bordo_dal_punto_di_presa_e_salva_solo_al_rilascio() {
        let posti = [intera(2, 8., 50., 400., 300.), intera(5, 408., 50., 400., 300.)];
        let mut proporzioni = Proporzioni::from([(2, 2.), (1, 3.)]);
        let bordi = maniglie(&posti, None, None, Minimi::default());
        assert_eq!(bordi.len(), 1);
        assert_eq!(bordi[0].rett, Rett { x: 405., y: 50., w: 6., h: 300. });
        let mut t = bordi[0].inizia(&posti, (407., 80.));
        assert!(!t.salva(&mut proporzioni), "il clic senza trascinamento non cambia nulla");
        t.sposta((1000., 80.));
        assert_eq!(t.posti, [intera(2, 8., 50., 640., 300.), intera(5, 648., 50., 160., 300.)]);
        t.sposta((307., 600.));
        assert_eq!(t.posti, [intera(2, 8., 50., 300., 300.), intera(5, 308., 50., 500., 300.)]);
        assert!(t.salva(&mut proporzioni));
        assert_eq!(proporzioni, Proporzioni::from([(2, 1.5), (5, 1.25), (1, 3.)]));
    }

    #[test]
    fn la_giunzione_a_t_si_muove_tutta_senza_sovrapporre_o_scoprire_spazio() {
        let posti = [intera(1, 200., 100., 200., 100.), intera(2, 0., 0., 400., 100.), intera(3, 0., 100., 200., 100.)];
        let bordi = maniglie(&posti, None, None, Minimi::default());
        assert_eq!(bordi.len(), 2);
        let orizzontale = bordi.iter().find(|b| !b.verticale).unwrap();
        assert_eq!(orizzontale.rett, Rett { x: 0., y: 97., w: 400., h: 6. });
        let mut t = orizzontale.inizia(&posti, (12., 100.));
        t.sposta((0., 0.));
        assert_eq!(t.posti, [intera(1, 200., 72., 200., 128.), intera(2, 0., 0., 400., 72.), intera(3, 0., 72., 200., 128.),]);
        let mut p = Proporzioni::new();
        t.salva(&mut p);
        assert_eq!(p, Proporzioni::from([(1, 1.28), (2, 0.72), (3, 1.28)]));
    }

    #[test]
    fn la_ferma_blocca_solo_i_bordi_che_la_sposterebbero() {
        let posti = [
            intera(1, 0., 0., 200., 100.),
            intera(2, 200., 0., 200., 100.),
            intera(3, 0., 100., 200., 100.),
            intera(4, 200., 100., 200., 100.),
        ];
        let ferma = Ferma { id: 1, rett: Rett { x: 0., y: 0., w: 200., h: 100. } };
        let bordi = maniglie(&posti, Some(ferma), None, Minimi::default());
        assert_eq!(bordi.len(), 2);
        let mut t = bordi.iter().find(|b| b.verticale).unwrap().inizia(&posti, (200., 150.));
        t.sposta((230., 150.));
        assert_eq!(t.posti, [posti[0], posti[1], intera(3, 0., 100., 230., 100.), intera(4, 230., 100., 170., 100.)]);
    }

    #[test]
    fn nessuna_presa_se_un_lato_confina_in_parte_con_un_titolo_o_con_il_coordinatore() {
        let mut posti = vec![intera(1, 0., 0., 400., 300.), intera(2, 400., 0., 200., 200.)];
        assert!(maniglie(&posti, None, None, Minimi::default()).is_empty());
        posti.push((3, Posto::SoloTitolo(Rett { x: 400., y: 200., w: 200., h: 18. })));
        assert!(maniglie(&posti, None, None, Minimi::default()).is_empty());
    }
}
