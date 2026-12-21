//! Disposizione del mosaico: funzione pura, senza dipendenze.
//!
//! Ogni tessera riceve uno spazio proporzionale al suo peso. La tessera
//! «ferma» (quella in cui l'utente scrive) conserva il suo rettangolo e le
//! altre si dispongono attorno. Se lo spazio non basta, le tessere di peso
//! minore si riducono alla sola barra del titolo.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rett {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tessera {
    pub id: u64,
    pub peso: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ferma {
    pub id: u64,
    pub rett: Rett,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Posto {
    Intera(Rett),
    SoloTitolo(Rett),
}

pub const MIN_W: f32 = 160.0;
pub const MIN_H: f32 = 72.0;
pub const TITOLO_H: f32 = 18.0;

/// Ingombro minimo di una tessera intera, compresi titolo e margini.
/// Le barre dei soli titoli conservano invece la loro altezza ridotta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Minimi {
    pub w: f32,
    pub h: f32,
}

impl Default for Minimi {
    fn default() -> Self {
        Self { w: MIN_W, h: MIN_H }
    }
}

pub fn con_striscia(area: Rett, tessere: &[Tessera]) -> Vec<(u64, Posto)> {
    Minimi::default().con_striscia(area, tessere)
}

pub fn disponi(area: Rett, tessere: &[Tessera], ferma: Option<Ferma>) -> Vec<(u64, Posto)> {
    Minimi::default().disponi(area, tessere, ferma)
}

impl Minimi {
    pub fn leggibile(self, r: Rett) -> bool {
        r.w >= self.w - 0.01 && r.h >= self.h - 0.01
    }

    /// La tessera di peso maggiore in alto, le altre tutte uguali in una striscia in basso.
    /// Se le piccole non stanno su una riga, si conservano i titoli anziché togliere spazio
    /// alla principale per far stare tutti i terminali.
    pub fn con_striscia(self, area: Rett, tessere: &[Tessera]) -> Vec<(u64, Posto)> {
        let Some(prima) = tessere.iter().max_by(|a, b| a.peso.total_cmp(&b.peso)) else { return Vec::new() };
        let mut altre: Vec<_> = tessere.iter().copied().filter(|t| t.id != prima.id).collect();
        altre.sort_by_key(|t| t.id);
        let righe = altre.len().div_ceil(self.colonne(area));
        let intere = righe == 1 && area.h >= 3. * self.h && area.w >= self.w;
        let h = if intere {
            let peso: f32 = altre.iter().map(|t| t.peso).sum();
            (area.h * peso / (prima.peso + peso)).max(self.h)
        } else {
            (righe as f32 * TITOLO_H).min(area.h / 3.)
        };
        let grande = Rett { h: area.h - h, ..area };
        let striscia = Rett { y: area.y + grande.h, h, ..area };
        // Anche qui la finestra deve sapere se il corpo è visibile prima di inviare tasti.
        let principale = if self.leggibile(grande) {
            Posto::Intera(grande)
        } else {
            Posto::SoloTitolo(Rett { h: grande.h.min(TITOLO_H), ..grande })
        };
        let mut posti = vec![(prima.id, principale)];
        for (id, r) in self.griglia(striscia, &altre) {
            posti.push((id, if intere { Posto::Intera(r) } else { Posto::SoloTitolo(r) }));
        }
        posti.sort_by_key(|(id, _)| *id);
        posti
    }

    pub fn disponi(self, area: Rett, tessere: &[Tessera], ferma: Option<Ferma>) -> Vec<(u64, Posto)> {
        // Ordine fisso, indipendente dall'ingresso: peso decrescente, poi id.
        let mut ord = tessere.to_vec();
        ord.sort_by(|a, b| b.peso.total_cmp(&a.peso).then(a.id.cmp(&b.id)));
        let ferma = ferma
            .filter(|f| ord.iter().any(|t| t.id == f.id))
            .map(|f| Ferma { id: f.id, rett: ritaglia(f.rett, area) })
            .filter(|f| self.leggibile(f.rett));
        let mut libere: Vec<Tessera> =
            ord.iter().filter(|t| ferma.is_none_or(|f| f.id != t.id)).copied().collect();
        let mut titoli: Vec<Tessera> = Vec::new();
        loop {
            let (resto, barre) = self.spazio_titoli(area, &titoli, ferma);
            let posti = match ferma {
                Some(f) => self.attorno(resto, &libere, f.rett),
                None if self.capacita(resto) >= libere.len() => Some(self.taglia(resto, &libere)),
                None => None,
            };
            if let Some(posti) = posti {
                let mut out: Vec<(u64, Posto)> = Vec::with_capacity(tessere.len());
                out.extend(ferma.map(|f| (f.id, Posto::Intera(f.rett))));
                out.extend(posti.into_iter().map(|(id, r)| (id, Posto::Intera(r))));
                out.extend(barre.into_iter().map(|(id, r)| (id, Posto::SoloTitolo(r))));
                out.sort_by_key(|(id, _)| *id);
                return out;
            }
            // Solo se neanche una griglia uniforme basta, resta il titolo della più leggera.
            titoli.push(libere.pop().expect("libere non vuota"));
        }
    }

    fn spazio_titoli(self, area: Rett, titoli: &[Tessera], ferma: Option<Ferma>) -> (Rett, Vec<(u64, Rett)>) {
        let laterale = colonna_titoli(area, titoli, ferma);
        if titoli.is_empty() {
            return laterale;
        }
        // In una finestra stretta la colonna dei titoli può togliere spazio
        // anche all'ultimo terminale. Se conviene, metti i titoli sotto.
        let h = titoli.len().div_ceil(self.colonne(area)) as f32 * TITOLO_H;
        let sopra = Rett { h: area.h - h, ..area };
        let y = sopra.y + sopra.h;
        if self.capacita(sopra) > self.capacita(laterale.0) && ferma.is_none_or(|f| f.rett.y + f.rett.h <= y + 0.01) {
            let mut per_id = titoli.to_vec();
            per_id.sort_by_key(|t| t.id);
            return (sopra, self.griglia(Rett { y, h, ..area }, &per_id));
        }
        laterale
    }

    /// Quante tessere leggibili stanno in `r` in una griglia uniforme.
    pub fn capacita(self, r: Rett) -> usize {
        ((r.w + 0.01) / self.w).floor().max(0.) as usize * ((r.h + 0.01) / self.h).floor().max(0.) as usize
    }

    /// Colonne disponibili, almeno una anche se resta solo il titolo.
    fn colonne(self, r: Rett) -> usize {
        (((r.w + 0.01) / self.w).floor() as usize).max(1)
    }

    /// Griglia uniforme per `ts` in `r`: righe quante servono, colonne il più larghe possibile.
    fn griglia(self, r: Rett, ts: &[Tessera]) -> Vec<(u64, Rett)> {
        if ts.is_empty() {
            return Vec::new();
        }
        let righe = ts.len().div_ceil(self.colonne(r));
        let colonne = ts.len().div_ceil(righe);
        let (cw, ch) = (r.w / colonne as f32, r.h / righe as f32);
        ts.iter()
            .enumerate()
            .map(|(i, t)| {
                let (c, g) = (i % colonne, i / colonne);
                (t.id, Rett { x: r.x + c as f32 * cw, y: r.y + g as f32 * ch, w: cw, h: ch })
            })
            .collect()
    }

    /// Dispone le tessere nelle fasce libere attorno al rettangolo fermo.
    fn attorno(self, area: Rett, ts: &[Tessera], f: Rett) -> Option<Vec<(u64, Rett)>> {
        let (ax1, ay1) = (area.x + area.w, area.y + area.h);
        let (fx0, fx1) = (f.x.clamp(area.x, ax1), (f.x + f.w).clamp(area.x, ax1));
        let (fy0, fy1) = (f.y.clamp(area.y, ay1), (f.y + f.h).clamp(area.y, ay1));
        let fasce: Vec<Rett> = [
            Rett { x: area.x, y: area.y, w: fx0 - area.x, h: area.h },
            Rett { x: fx1, y: area.y, w: ax1 - fx1, h: area.h },
            Rett { x: fx0, y: area.y, w: fx1 - fx0, h: fy0 - area.y },
            Rett { x: fx0, y: fy1, w: fx1 - fx0, h: ay1 - fy1 },
        ]
        .into_iter()
        .filter(|r| self.leggibile(*r))
        .collect();
        let capacita: Vec<_> = fasce.iter().map(|&r| self.capacita(r)).collect();
        if capacita.iter().sum::<usize>() < ts.len() {
            return None;
        }
        let superficie: f32 = fasce.iter().map(|r| r.w * r.h).sum();
        let peso: f32 = ts.iter().map(|t| t.peso).sum();
        let mut gruppi: Vec<Vec<Tessera>> = vec![Vec::new(); fasce.len()];
        let mut dato = vec![0f32; fasce.len()];
        for t in ts {
            // Alla fascia più lontana dalla sua quota di peso, tra quelle con spazio.
            let i = (0..fasce.len())
                .filter(|&i| gruppi[i].len() < capacita[i])
                .max_by(|a, b| {
                    let manca = |i: usize| fasce[i].w * fasce[i].h / superficie * peso - dato[i];
                    manca(*a).total_cmp(&manca(*b)).then(b.cmp(a))
                })
                .expect("almeno una fascia");
            dato[i] += t.peso;
            gruppi[i].push(*t);
        }
        Some(fasce.iter().zip(&gruppi).flat_map(|(r, g)| self.taglia(*r, g)).collect())
    }

    /// Lunghezza minima, lungo il taglio, per contenere `n` tessere leggibili.
    fn minimo(self, n: usize, lungo_larghezza: bool, altra: f32) -> f32 {
        let (passo, altro_passo) = if lungo_larghezza { (self.w, self.h) } else { (self.h, self.w) };
        let per_fila = (((altra + 0.01) / altro_passo) as usize).max(1);
        n.div_ceil(per_fila) as f32 * passo
    }

    /// Divisione binaria pesata: due gruppi di peso simile, taglio in proporzione.
    /// A ogni livello prova i due versi del taglio e tiene la disposizione migliore.
    fn taglia(self, r: Rett, ts: &[Tessera]) -> Vec<(u64, Rett)> {
        let (posti, piccole, _) = self.migliore(r, ts);
        // Se la divisione pesata non ci riesce, la griglia uniforme ci sta per costruzione.
        if piccole == 0 { posti } else { self.griglia(r, ts) }
    }

    /// Disposizione, numero di tessere sotto la dimensione minima, scarto dai pesi.
    fn migliore(self, r: Rett, ts: &[Tessera]) -> (Vec<(u64, Rett)>, usize, f32) {
        match ts.len() {
            0 => return (Vec::new(), 0, 0.),
            1 => {
                let piccola = !self.leggibile(r);
                return (vec![(ts[0].id, r)], piccola as usize, 0.);
            }
            _ => {}
        }
        let totale: f32 = ts.iter().map(|t| t.peso).sum();
        let (mut k, mut prima, mut corrente, mut scarto) = (1, ts[0].peso, 0f32, f32::MAX);
        for (i, t) in ts.iter().enumerate().take(ts.len() - 1) {
            corrente += t.peso;
            let d = (corrente - totale / 2.).abs();
            if d < scarto {
                (k, prima, scarto) = (i + 1, corrente, d);
            }
        }
        let quota = prima / totale;
        let prova = |larghezza: bool| -> Option<f32> {
            let (lungo, altra) = if larghezza { (r.w, r.h) } else { (r.h, r.w) };
            let (a, b) = (self.minimo(k, larghezza, altra), self.minimo(ts.len() - k, larghezza, altra));
            // Niente clamp: con la tolleranza può essere a > lungo - b di un soffio, e clamp andrebbe in panico.
            (a + b <= lungo + 0.01).then(|| (quota * lungo).min(lungo - b).max(a))
        };
        let preferita = r.w >= r.h * 1.3;
        let mut tagli: Vec<(bool, f32)> =
            [preferita, !preferita].into_iter().filter_map(|l| prova(l).map(|t| (l, t))).collect();
        if tagli.is_empty() {
            tagli.push((preferita, quota * if preferita { r.w } else { r.h }));
        }
        let area = r.w * r.h;
        tagli
            .into_iter()
            .map(|(larghezza, taglio)| {
                let (uno, due) = if larghezza {
                    (Rett { w: taglio, ..r }, Rett { x: r.x + taglio, w: r.w - taglio, ..r })
                } else {
                    (Rett { h: taglio, ..r }, Rett { y: r.y + taglio, h: r.h - taglio, ..r })
                };
                let (mut v, c1, s1) = self.migliore(uno, &ts[..k]);
                let (v2, c2, s2) = self.migliore(due, &ts[k..]);
                v.extend(v2);
                // Scarto dai pesi di questo taglio: quanto la prima parte si allontana dalla sua quota.
                let parte = if larghezza { taglio / r.w } else { taglio / r.h };
                let s = s1 + s2 + (parte - quota).powi(2) * area;
                (v, c1 + c2, s)
            })
            .min_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
            .expect("almeno un taglio")
    }
}

/// Tiene fermo l'angolo in alto a sinistra e taglia ciò che esce dall'area.
fn ritaglia(r: Rett, area: Rett) -> Rett {
    Rett {
        w: r.w.min(area.x + area.w - r.x).max(0.),
        h: r.h.min(area.y + area.h - r.y).max(0.),
        ..r
    }
}

/// Riserva una colonna di barre del titolo su un lato; restituisce l'area che resta.
fn colonna_titoli(area: Rett, titoli: &[Tessera], ferma: Option<Ferma>) -> (Rett, Vec<(u64, Rett)>) {
    if titoli.is_empty() {
        return (area, Vec::new());
    }
    let per_colonna = ((area.h / TITOLO_H) as usize).max(1);
    let colonne = titoli.len().div_ceil(per_colonna);
    let larga = (colonne as f32 * MIN_W).min(area.w);
    // A destra, salvo che la tessera ferma occupi proprio quel lato e lasci libero il sinistro.
    let a_sinistra = ferma.is_some_and(|f| {
        f.rett.x + f.rett.w > area.x + area.w - larga && f.rett.x >= area.x + larga
    });
    let x0 = if a_sinistra { area.x } else { area.x + area.w - larga };
    let resto = Rett { x: if a_sinistra { area.x + larga } else { area.x }, w: area.w - larga, ..area };
    let mut per_id = titoli.to_vec();
    per_id.sort_by_key(|t| t.id);
    let barre = per_id
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (c, r) = (i / per_colonna, i % per_colonna);
            (t.id, Rett { x: x0 + c as f32 * (larga / colonne as f32), y: area.y + r as f32 * TITOLO_H, w: larga / colonne as f32, h: TITOLO_H })
        })
        .collect();
    (resto, barre)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rett = Rett { x: 0., y: 0., w: 1600., h: 800. };

    fn intere_con(a: Rett, t: &[Tessera]) -> usize {
        disponi(a, t, None).iter().filter(|(_, p)| matches!(p, Posto::Intera(_))).count()
    }

    /// Caso trovato dalla revisione finale: 795×361 → 12 intere, 805×361 → 9.
    #[test]
    fn piu_larga_di_poco() {
        let t = misti(12);
        let a = intere_con(Rett { x: 0., y: 0., w: 795., h: 361. }, &t);
        let b = intere_con(Rett { x: 0., y: 0., w: 805., h: 361. }, &t);
        assert!(b >= a, "795×361: {a} intere, 805×361: {b}");
    }

    /// Proprietà: con gli stessi pesi, una finestra più grande in entrambe le dimensioni
    /// non ha mai meno tessere intere. Pesi reali della tappa 1, fino a 30 tessere.
    #[test]
    fn piu_grande_mai_meno_intere() {
        let pesi = [8., 8., 7., 2., 2., 0.55];
        let mut seme: u64 = 12345;
        let mut caso = move || {
            seme ^= seme << 13;
            seme ^= seme >> 7;
            seme ^= seme << 17;
            seme
        };
        let mut errori = Vec::new();
        for _ in 0..200 {
            let n = caso() % 29 + 2;
            let t: Vec<Tessera> = (0..n).map(|id| Tessera { id, peso: pesi[(caso() % 6) as usize] }).collect();
            for _ in 0..100 {
                let (w, h) = ((caso() % 2200 + 300) as f32, (caso() % 1200 + 200) as f32);
                let (dw, dh) = ((caso() % 200) as f32, (caso() % 200) as f32);
                let a = intere_con(Rett { x: 8., y: 8., w, h }, &t);
                let b = intere_con(Rett { x: 8., y: 8., w: w + dw, h: h + dh }, &t);
                if b < a {
                    errori.push(format!("n={n} {w}×{h}: {a} → {}×{}: {b}", w + dw, h + dh));
                }
            }
        }
        assert!(errori.is_empty(), "{} casi, per esempio {}", errori.len(), errori[0]);
    }

    fn rett(p: &Posto) -> Rett {
        match p {
            Posto::Intera(r) | Posto::SoloTitolo(r) => *r,
        }
    }
    fn si_toccano(a: Rett, b: Rett) -> bool {
        let e = 0.01;
        a.x + e < b.x + b.w && b.x + e < a.x + a.w && a.y + e < b.y + b.h && b.y + e < a.y + a.h
    }
    fn dentro(r: Rett, a: Rett) -> bool {
        let e = 0.01;
        r.x >= a.x - e && r.y >= a.y - e && r.x + r.w <= a.x + a.w + e && r.y + r.h <= a.y + a.h + e
    }
    fn nessuna_sovrapposizione(v: &[(u64, Posto)]) {
        for i in 0..v.len() {
            for j in i + 1..v.len() {
                assert!(!si_toccano(rett(&v[i].1), rett(&v[j].1)), "{} e {} si sovrappongono", v[i].0, v[j].0);
            }
        }
    }
    fn misti(n: u64) -> Vec<Tessera> {
        (0..n).map(|i| Tessera { id: i, peso: [8., 2., 0.55, 2., 0.55, 4.][i as usize % 6] }).collect()
    }
    fn trenta() -> Vec<Tessera> {
        (0..30).map(|i| Tessera { id: i, peso: if i < 3 { 8. } else if i < 12 { 2. } else { 0.55 } }).collect()
    }
    fn di(v: &[(u64, Posto)], id: u64) -> Posto {
        v.iter().find(|(i, _)| *i == id).unwrap().1
    }

    #[test]
    fn striscia_stabile_anche_con_poco_spazio() {
        let mut t = trenta();
        t[29].peso = 150.;
        for area in [AREA, Rett { x: 8., y: 30., w: 800., h: 600. }, Rett { x: 4., y: 8., w: 480., h: 200. }] {
            let v = con_striscia(area, &t);
            assert_eq!(v.len(), t.len());
            nessuna_sovrapposizione(&v);
            assert!(v.iter().all(|(_, p)| dentro(rett(p), area)));
            t.reverse();
            assert_eq!(v, con_striscia(area, &t));
        }
    }

    #[test]
    fn primo_piano_senza_spazio_per_il_corpo_resta_un_titolo() {
        let t = [Tessera { id: 2, peso: 9. }];
        assert_eq!(con_striscia(AREA, &t), [(2, Posto::Intera(AREA))]);
        let v = con_striscia(Rett { h: 30., ..AREA }, &t);
        assert!(matches!(di(&v, 2), Posto::SoloTitolo(_)));
    }

    #[test]
    fn copre_senza_sovrapporsi() {
        let v = disponi(AREA, &misti(12), None);
        assert_eq!(v.len(), 12);
        nessuna_sovrapposizione(&v);
        assert!(v.iter().all(|(_, p)| dentro(rett(p), AREA)));
        let somma: f32 = v.iter().map(|(_, p)| rett(p).w * rett(p).h).sum();
        assert!(somma >= 0.98 * AREA.w * AREA.h, "copertura {somma}");
    }

    #[test]
    fn il_peso_decide_lo_spazio() {
        let mut t = vec![Tessera { id: 0, peso: 8. }];
        t.extend((1..12).map(|id| Tessera { id, peso: 0.55 }));
        let v = disponi(AREA, &t, None);
        let a = |id| rett(&di(&v, id)).w * rett(&di(&v, id)).h;
        let media: f32 = (1..12).map(a).sum::<f32>() / 11.;
        assert!(a(0) >= 6. * media, "grande {} media {}", a(0), media);
    }

    #[test]
    fn i_pesi_non_tolgono_posti_attorno_alla_ferma() {
        let minimi = Minimi { w: 230., h: 125. };
        let area = Rett { w: 690., h: 250., ..AREA };
        let ferma = Ferma { id: 1, rett: Rett { w: 230., h: 125., ..AREA } };
        let mut t = misti(6);
        t[0].peso = 1200.;
        let posti = minimi.disponi(area, &t, Some(ferma));
        assert!(posti.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if r.w >= 230. && r.h >= 125.)), "{posti:?}");
        nessuna_sovrapposizione(&posti);
    }

    #[test]
    fn se_entra_una_sola_tessera_in_colonna_il_titolo_resta_sotto() {
        let minimi = Minimi { w: 230., h: 125. };
        let area = Rett { w: 300., h: 240., ..AREA };
        let posti = minimi.disponi(area, &misti(2), None);
        assert!(matches!(di(&posti, 0), Posto::Intera(r) if r.w >= 230. && r.h >= 125.), "{posti:?}");
        assert!(matches!(di(&posti, 1), Posto::SoloTitolo(_)));
        nessuna_sovrapposizione(&posti);
        let ferma = Ferma { id: 0, rett: rett(&di(&posti, 0)) };
        let fissi = minimi.disponi(area, &misti(2), Some(ferma));
        assert_eq!(di(&fissi, 0), di(&posti, 0));
        nessuna_sovrapposizione(&fissi);
    }

    #[test]
    fn un_titolo_fermo_non_diventa_un_terminale_di_una_riga() {
        let vecchia = Rett { h: TITOLO_H, ..AREA };
        let posti = disponi(AREA, &misti(2), Some(Ferma { id: 1, rett: vecchia }));
        assert!(posti.iter().all(|(_, p)| matches!(p, Posto::Intera(r) if r.h >= MIN_H)), "{posti:?}");
    }

    #[test]
    fn il_minimo_della_striscia_dipende_dai_caratteri() {
        let t = [Tessera { id: 1, peso: 9. }, Tessera { id: 2, peso: 1. }];
        let posti = Minimi { w: 230., h: 125. }.con_striscia(AREA, &t);
        assert!(matches!(di(&posti, 2), Posto::Intera(r) if r.h >= 125.), "{posti:?}");
    }

    #[test]
    fn la_ferma_non_si_muove() {
        let r = Rett { x: 300., y: 120., w: 620., h: 400. };
        for giro in 0..3 {
            let t: Vec<Tessera> =
                misti(12).into_iter().map(|t| Tessera { peso: t.peso + giro as f32 * (t.id % 3) as f32, ..t }).collect();
            let v = disponi(AREA, &t, Some(Ferma { id: 3, rett: r }));
            assert_eq!(v.len(), 12);
            assert_eq!(di(&v, 3), Posto::Intera(r));
            for (id, p) in &v {
                if *id != 3 {
                    assert!(!si_toccano(rett(p), r), "{id} tocca la ferma");
                }
            }
            nessuna_sovrapposizione(&v);
        }
    }

    #[test]
    fn trenta_tessere_restano_leggibili() {
        let v = disponi(AREA, &trenta(), None);
        assert_eq!(v.len(), 30);
        nessuna_sovrapposizione(&v);
        for (id, p) in &v {
            if let Posto::Intera(r) = p {
                assert!(r.w >= MIN_W - 0.01 && r.h >= MIN_H - 0.01, "{id}: {}x{}", r.w, r.h);
            }
        }
    }

    #[test]
    fn senza_spazio_restano_i_titoli() {
        // 700×500: 4 colonne × 6 righe da 160×72 = 24 posti, meno di trenta.
        let area = Rett { x: 0., y: 0., w: 700., h: 500. };
        let t = trenta();
        let v = disponi(area, &t, None);
        assert_eq!(v.len(), 30);
        nessuna_sovrapposizione(&v);
        let peso = |id: u64| t.iter().find(|t| t.id == id).unwrap().peso;
        let (mut max_titoli, mut min_intere, mut titoli) = (0f32, f32::MAX, 0);
        for (id, p) in &v {
            match p {
                Posto::Intera(r) => {
                    assert!(r.w >= MIN_W - 0.01 && r.h >= MIN_H - 0.01, "{id}: {}x{}", r.w, r.h);
                    min_intere = min_intere.min(peso(*id));
                }
                Posto::SoloTitolo(r) => {
                    assert_eq!(r.h, TITOLO_H);
                    max_titoli = max_titoli.max(peso(*id));
                    titoli += 1;
                }
            }
        }
        assert!(titoli > 0, "in 700x500 trenta tessere intere non ci stanno");
        assert!(max_titoli <= min_intere);
    }

    #[test]
    fn ferma_piu_grande_della_finestra() {
        let area = Rett { x: 0., y: 0., w: 800., h: 500. };
        let r = Rett { x: 200., y: 100., w: 900., h: 700. };
        let v = disponi(area, &misti(4), Some(Ferma { id: 1, rett: r }));
        let f = rett(&di(&v, 1));
        assert_eq!((f.x, f.y), (200., 100.));
        assert_eq!((f.w, f.h), (600., 400.));
        assert!(matches!(di(&v, 1), Posto::Intera(_)));
    }

    #[test]
    fn nessun_panico_ai_bordi() {
        // Caso trovato in revisione: 3 tessere in 480×216, poi una scansione di finestre piccole.
        let tre = [Tessera { id: 0, peso: 1. }, Tessera { id: 1, peso: 1. }, Tessera { id: 2, peso: 1. }];
        disponi(Rett { x: 8., y: 8., w: 480., h: 216. }, &tre, None);
        for n in 1..=6 {
            let ts: Vec<Tessera> = (0..n).map(|i| Tessera { id: i, peso: if i == 0 { 7. } else { 0.55 } }).collect();
            let mut w = 100.;
            while w < 700. {
                let mut h = 60.;
                while h < 400. {
                    disponi(Rett { x: 8., y: 8., w, h }, &ts, None);
                    h += 3.7;
                }
                w += 1.3;
            }
        }
    }

    #[test]
    fn stabile() {
        let t = misti(12);
        let a = disponi(AREA, &t, None);
        assert_eq!(a, disponi(AREA, &t, None));
        let mut rovescio = t.clone();
        rovescio.reverse();
        let b = disponi(AREA, &rovescio, None);
        for (id, p) in &a {
            assert_eq!(*p, di(&b, *id), "tessera {id}");
        }
    }

    fn intere(area: Rett) -> usize {
        disponi(area, &trenta(), None).iter().filter(|(_, p)| matches!(p, Posto::Intera(_))).count()
    }

    #[test]
    fn finestra_piu_grande_non_perde_tessere() {
        let (ws, hs) = ([800., 1024., 1280., 1600., 1920.], [500., 700., 800., 1000.]);
        let aree: Vec<Rett> =
            ws.iter().flat_map(|&w| hs.iter().map(move |&h| Rett { x: 0., y: 0., w, h })).collect();
        for a in &aree {
            for b in &aree {
                if a.w <= b.w && a.h <= b.h {
                    assert!(
                        intere(*b) >= intere(*a),
                        "{}x{}: {} intere, {}x{}: {}",
                        b.w, b.h, intere(*b), a.w, a.h, intere(*a)
                    );
                }
            }
        }
    }

    #[test]
    fn trenta_tessere_sotto_un_millisecondo() {
        let t = trenta();
        let inizio = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(disponi(AREA, &t, None));
        }
        let media = inizio.elapsed() / 100;
        if !cfg!(debug_assertions) {
            assert!(media < std::time::Duration::from_millis(1), "media {media:?}");
        }
    }
}
