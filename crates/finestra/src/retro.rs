//! Effetto retrò sul modello di cool-retro-term: stessi profili e stesse grandezze, riscritto da zero
//! con ciò che GPUI offre (niente shader propri). La conversione dei colori segue la stessa formula,
//! colore per colore; rasterizzazione, rumore e luce ambiente sono immagini generate qui e posate sopra
//! il testo; la riga luminosa è una fascia che scorre; sfarfallio, sincronismo e tremolio cambiano a
//! ogni passo del tempo (20 al secondo, come l'originale); bagliore, sfasamento e persistenza sono
//! copie del testo spostate e trasparenti.

use std::sync::Arc;

use gpui::{AnyElement, Image, ImageFormat, ObjectFit, div, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    #[default]
    Spento,
    /// Solo la tessera attiva.
    Attiva,
    Tutte,
}

impl Modo {
    pub fn etichetta(self) -> &'static str {
        match self {
            Modo::Spento => "spento",
            Modo::Attiva => "solo la tessera attiva",
            Modo::Tutte => "tutte le tessere",
        }
    }
    pub fn tutti() -> [Modo; 3] {
        [Modo::Spento, Modo::Attiva, Modo::Tutte]
    }
}

/// Un profilo con i parametri di cool-retro-term (da 0 a 1). `colori` (testo, fondo): il terminale
/// passa per la conversione dei colori dell'originale; `None` tiene il tema e aggiunge solo gli strati.
#[derive(Clone, Debug, PartialEq)]
pub struct Profilo {
    pub nome: &'static str,
    pub colori: Option<(u32, u32)>,
    pub sfarfallio: f32,
    pub sincronismo: f32,
    pub rumore: f32,
    pub tinta: f32,
    pub saturazione: f32,
    /// Curvatura dello schermo: GPUI non deforma il testo, ma il bordo curvo dello schermo sì.
    pub curvatura: f32,
    pub riga: f32,
    pub persistenza: f32,
    pub bagliore: f32,
    pub tremolio: f32,
    pub sfasamento: f32,
    pub luminosita: f32,
    pub contrasto: f32,
    pub luce: f32,
    /// 0 nessuna, 1 scanline, 2 pixel, 3 sottopixel, 4 nessuna (moderna).
    pub raster: u8,
}

pub const PREDEFINITO: &str = "Neon Cyan";

fn crt(nome: &'static str, testo: u32, fondo: u32, v: [f32; 14], raster: u8) -> Profilo {
    let [sfarfallio, sincronismo, rumore, tinta, saturazione, curvatura, riga, persistenza, bagliore, tremolio, sfasamento, luminosita, contrasto, luce] = v;
    Profilo {
        nome,
        colori: Some((testo, fondo)),
        sfarfallio,
        sincronismo,
        rumore,
        tinta,
        saturazione,
        curvatura,
        riga,
        persistenza,
        bagliore,
        tremolio,
        sfasamento,
        luminosita,
        contrasto,
        luce,
        raster,
    }
}

/// Tre profili di Jarvis CCode sui colori del tema, poi i 14 di cool-retro-term con i loro valori.
pub fn profili() -> Vec<Profilo> {
    let tema = |nome, v, raster| Profilo { colori: None, ..crt(nome, 0, 0, v, raster) };
    vec![
        tema("Leggero", [0.0, 0.0, 0.05, 0.0, 0.0, 0.0, 0.1, 0.1, 0.2, 0.0, 0.0, 0.5, 0.8, 0.1], 1),
        tema("Monitor", [0.1, 0.0, 0.1, 0.0, 0.0, 0.0, 0.2, 0.2, 0.4, 0.1, 0.0, 0.5, 0.8, 0.3], 1),
        tema("Vecchio terminale", [0.2, 0.2, 0.2, 0.0, 0.0, 0.0, 0.3, 0.4, 0.5, 0.2, 0.1, 0.5, 0.8, 0.6], 2),
        crt("Default Amber", 0xff8100, 0x000000, [0.1, 0.1, 0.1, 0.2, 0.2, 0.2, 0.2, 0.3, 0.6, 0.2, 0.0, 0.5, 0.8, 0.3], 0),
        crt("Monochrome Green", 0x0ccc68, 0x000000, [0.1, 0.1, 0.1, 0.0, 0.0, 0.3, 0.2, 0.3, 0.5, 0.2, 0.0, 0.5, 0.8, 0.3], 0),
        crt("Deep Blue", 0x7fb4ff, 0x000000, [0.1, 0.1, 0.1, 1.0, 0.2, 0.4, 0.2, 0.3, 0.6, 0.2, 0.0, 0.5, 0.8, 0.0], 0),
        crt("Commodore 64", 0xa9a7ff, 0x3b3b8f, [0.1, 0.0, 0.1, 0.0, 0.0, 0.5, 0.1, 0.1, 0.4, 0.0, 0.0, 0.6, 0.7, 0.4], 1),
        crt("Commodore PET", 0xffffff, 0x000000, [0.2, 0.2, 0.2, 0.0, 0.0, 0.7, 0.3, 0.4, 0.4, 0.15, 0.0, 0.5, 0.8, 0.0], 1),
        crt("Apple ][", 0x4dff6b, 0x001100, [0.2, 0.2, 0.2, 0.0, 0.0, 0.5, 0.3, 0.3, 0.3, 0.2, 0.0, 0.5, 0.8, 1.0], 1),
        crt("Atari 400", 0x8ed6ff, 0x0f1f5a, [0.1, 0.0, 0.1, 0.0, 0.0, 0.4, 0.1, 0.2, 0.1, 0.0, 0.0, 0.6, 0.9, 0.1], 1),
        crt("IBM VGA 8x16", 0xc0c0c0, 0x000000, [0.1, 0.0, 0.0, 0.5, 0.0, 0.3, 0.1, 0.1, 0.2, 0.0, 0.1, 0.6, 1.0, 0.2], 1),
        crt("IBM 3278 Reborn", 0x3cff7a, 0x000000, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.2, 0.0, 0.0, 0.5, 0.8, 0.2], 4),
        crt("Neon Cyan", 0x52f7ff, 0x001018, [0.1, 0.0, 0.1, 1.0, 0.6, 0.0, 0.2, 0.1, 0.6, 0.1, 0.0, 0.6, 0.9, 0.1], 4),
        crt("Ghost Terminal", 0xa6b3c0, 0x0b1014, [0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.1, 0.2, 0.3, 0.0, 0.0, 0.6, 0.5, 0.3], 4),
        crt("Plasma", 0xff9bd6, 0x070014, [0.1, 0.0, 0.1, 1.0, 0.8, 0.0, 0.2, 0.1, 0.7, 0.1, 0.1, 0.6, 0.8, 0.1], 4),
        crt("Boring", 0xffffff, 0x000000, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.1, 0.05, 0.5, 0.0, 0.0, 0.5, 0.8, 0.1], 4),
        crt("E-Ink", 0x101010, 0xf2f2ec, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0, 1.0, 0.5, 0.6], 4),
    ]
}

/// Come si disegna l'effetto su una tessera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resa {
    /// Parti che si muovono (rumore, sfarfallio, riga, sincronismo, tremolio).
    pub animata: bool,
    /// Ogni quanti ms avanza il tempo dell'effetto.
    pub passo_ms: u32,
    /// Copie del testo per bagliore, sfasamento e persistenza.
    pub copie: bool,
}

/// L'originale aggiorna gli effetti un fotogramma su tre: 20 volte al secondo.
pub const PASSO_MS: u32 = 50;

/// L'effetto per una tessera, o niente. `pesante`: il costo misurato ha superato la soglia.
pub fn resa(modo: Modo, attiva: bool, intera: bool, piccola: bool, riduci_movimento: bool, pesante: bool) -> Option<Resa> {
    let accesa = match modo {
        Modo::Spento => false,
        Modo::Attiva => attiva,
        Modo::Tutte => true,
    };
    (accesa && intera).then(|| Resa {
        animata: !riduci_movimento,
        passo_ms: if piccola { PASSO_MS * 2 } else { PASSO_MS },
        copie: !piccola && (attiva || !pesante),
    })
}

fn lint(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn canali(c: u32) -> [f32; 3] {
    [((c >> 16) & 0xff) as f32 / 255., ((c >> 8) & 0xff) as f32 / 255., (c & 0xff) as f32 / 255.]
}

fn da_canali(v: [f32; 3]) -> u32 {
    let b = |x: f32| (x.clamp(0., 1.) * 255.).round() as u32;
    (b(v[0]) << 16) | (b(v[1]) << 8) | b(v[2])
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lint(a[0], b[0], t), lint(a[1], b[1], t), lint(a[2], b[2], t)]
}

/// La conversione dei colori di un profilo monocromo, con le grandezze dell'originale.
#[derive(Clone, Debug, PartialEq)]
pub struct Crt {
    testo: [f32; 3],
    fondo: [f32; 3],
    tinta: f32,
    /// 1 + bagliore × 2,5: il testo si schiarisce prima della conversione e si riscala dopo.
    bagliore: f32,
    /// Luminosità dello schermo, da 0,5 a 1,5.
    luminosita: f32,
}

impl Crt {
    pub fn di(p: &Profilo) -> Option<Crt> {
        let (testo, fondo) = p.colori?;
        let (testo, fondo) = (canali(testo), canali(fondo));
        // Saturazione verso il bianco, poi contrasto tra testo e fondo.
        let saturo = mix3(testo, [1.; 3], p.saturazione * 0.5);
        let k = 0.7 + p.contrasto * 0.3;
        Some(Crt {
            testo: mix3(fondo, saturo, k),
            fondo: mix3(saturo, fondo, k),
            tinta: p.tinta,
            bagliore: 1. + p.bagliore * 2.5,
            luminosita: lint(0.5, 1.5, p.luminosita),
        })
    }

    /// Un colore del terminale come lo mostra lo schermo del profilo.
    pub fn converti(&self, c: u32) -> u32 {
        let t = canali(c).map(|x| x * self.bagliore);
        let grigio = t[0] * 0.21 + t[1] * 0.72 + t[2] * 0.04;
        let d = grigio.max(0.0001);
        let tinto = [t[0] * self.testo[0] / d, t[1] * self.testo[1] / d, t[2] * self.testo[2] / d];
        let primo = mix3(self.testo, tinto, self.tinta);
        let fuori = mix3(self.fondo, primo, grigio).map(|x| x / self.bagliore * self.luminosita);
        da_canali(fuori)
    }

    /// Il colore del testo pieno, per gli strati che si sommano al testo.
    pub fn luce(&self) -> u32 {
        da_canali(self.testo)
    }
}

/// Un numero tra 0 e 1 che sembra casuale, sempre lo stesso per (n, k).
pub fn caso(n: u64, k: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ k.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Il passo del tempo dell'effetto.
pub fn passo(ms: u128, r: Resa) -> u64 {
    (ms / r.passo_ms.max(1) as u128) as u64
}

/// Luminosità del fotogramma (sfarfallio): 1 ± metà dell'intensità.
pub fn sfarfallio(p: &Profilo, r: Resa, ms: u128) -> f32 {
    if !r.animata || p.sfarfallio <= 0. {
        return 1.;
    }
    1. + (caso(passo(ms, r), 1) - 0.5) * p.sfarfallio
}

/// Sincronismo orizzontale: ogni tanto le righe ondeggiano. Ritorna (ampiezza in frazione della
/// larghezza, frequenza, fase) quando il disturbo è attivo in questo passo.
pub fn sincronismo(p: &Profilo, r: Resa, ms: u128) -> Option<(f32, f32, f32)> {
    if !r.animata || p.sincronismo <= 0. {
        return None;
    }
    let n = passo(ms, r);
    let forza = lint(0.05, 0.35, p.sincronismo);
    let v = forza - caso(n, 2);
    (v > 0.).then(|| (v * forza * p.sincronismo, lint(4., 40., caso(n, 3)), (ms as f32 / 1000.) % 1000.))
}

/// Spostamento orizzontale di una riga (y da 0 a 1) col disturbo del sincronismo, in pixel.
pub fn spostamento_riga(s: (f32, f32, f32), y: f32, larga: f32) -> f32 {
    ((y + s.2) * s.1).sin() * s.0 * larga
}

/// Tremolio: piccolo spostamento di tutto il testo, in pixel.
pub fn tremolio(p: &Profilo, r: Resa, ms: u128, w: f32, h: f32) -> (f32, f32) {
    if !r.animata || p.tremolio <= 0. {
        return (0., 0.);
    }
    let n = passo(ms, r);
    let j = p.tremolio * p.tremolio;
    ((caso(n, 4) - 0.5) * 0.007 * j * w, (caso(n, 5) - 0.5) * 0.002 * j * h)
}

/// Quanto dura la persistenza (burn-in) dopo un cambio dello schermo, in secondi.
pub fn persistenza(p: &Profilo) -> f32 {
    lint(0.16, 1.6, p.persistenza)
}

/// Periodo della rasterizzazione in pixel: un pixel «virtuale» del vecchio schermo.
const PERIODO: u32 = 3;

/// La maschera della rasterizzazione: righe (1), pixel (2), sottopixel (3); 0 e 4 niente.
/// Scurisce del 30% ai bordi di ogni pixel virtuale, come l'originale.
pub fn raster_rgba(modo: u8, w: u32, h: u32) -> Option<Vec<u8>> {
    if !(1..=3).contains(&modo) {
        return None;
    }
    let profilo = |v: u32| {
        let f = ((v % PERIODO) as f32 + 0.5) / PERIODO as f32 * 2. - 1.;
        f
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fy = profilo(y);
            let (mask, colore) = match modo {
                1 => (1. - fy.abs(), [0u8, 0, 0]),
                2 => {
                    let fx = profilo(x);
                    ((1. - fx * fx - fy * fy).max(0.), [0, 0, 0])
                }
                _ => {
                    // Sottopixel: colonne rosse, verdi, blu.
                    let c = match x % 3 {
                        0 => [255, 0, 0],
                        1 => [0, 255, 0],
                        _ => [0, 0, 255],
                    };
                    (1. - fy.abs(), c)
                }
            };
            let a = if modo == 3 { 0.3 * (1. - mask) + 0.08 } else { 0.3 * (1. - mask) };
            out.extend_from_slice(&[colore[0], colore[1], colore[2], (a * 255.) as u8]);
        }
    }
    Some(out)
}

/// Rumore statico nel colore del testo, più debole verso i bordi (come `1 - distanza × 1,3`).
pub fn rumore_rgba(lato: u32, intensita: f32, colore: u32, seme: u32) -> Vec<u8> {
    let [r, g, b] = canali(colore).map(|x| (x * 255.) as u8);
    let c = (lato as f32 - 1.) / 2.;
    (0..lato * lato)
        .flat_map(|i| {
            let (x, y) = ((i % lato) as f32 - c, (i / lato) as f32 - c);
            let d = (x * x + y * y).sqrt() / lato as f32;
            let v = caso(i as u64, seme as u64 + 10);
            let a = (v * intensita * (1. - d * 1.3)).clamp(0., 1.);
            [r, g, b, (a * 255.) as u8]
        })
        .collect()
}

/// La luce ambiente sul vetro: chiara al centro, scura ai bordi, trasparenza 0,3 × luce.
pub fn vetro_rgba(lato: u32, luce: f32) -> Vec<u8> {
    let amb = luce * 0.2;
    let a = (0.3 * amb * 255.) as u8;
    (0..lato * lato)
        .flat_map(|i| {
            let (x, y) = (((i % lato) as f32 + 0.5) / lato as f32, ((i / lato) as f32 + 0.5) / lato as f32);
            let vetro = (amb * (x * (1. - y) * y * (1. - x) * 25.).sqrt()).clamp(0., 1.);
            let g = (vetro * 255.) as u8;
            [g, g, g, a]
        })
        .collect()
}

/// Il bordo dello schermo curvo: nero dove la distorsione dell'originale esce dallo schermo,
/// trasparente dentro, con mezzo pixel di sfumatura. `curvatura` è quella del profilo (× 0,6).
/// Il punto (u, v) dello schermo, distorto come nell'originale.
fn distorci(u: f32, v: f32, k: f32) -> (f32, f32) {
    let (cx, cy) = (u - 0.5, v - 0.5);
    let d = (cx * cx + cy * cy) * k;
    (u + cx * (1. + d) * d, v + cy * (1. + d) * d)
}

fn quota_rientro(curvatura: f32) -> f32 {
    let k = curvatura * 0.6;
    let dentro = |t: f32| {
        let (u, v) = distorci(t, t, k);
        u >= 0. && v >= 0.
    };
    let (mut a, mut b) = (0f32, 0.5f32);
    for _ in 0..24 {
        let m = (a + b) / 2.;
        if dentro(m) { b = m } else { a = m }
    }
    b
}

/// Quanto rientrare il testo (orizzontale, verticale, in pixel) perché stia tutto dentro lo
/// schermo curvo: il testo non si deforma, quindi si restringe nel rettangolo che ci entra.
pub fn rientro(curvatura: f32, w: f32, h: f32) -> (f32, f32) {
    if curvatura <= 0. {
        return (0., 0.);
    }
    let quota = quota_rientro(curvatura);
    (quota * w + 3., quota * h + 3.)
}

/// Inverso di `rientro`: schermo necessario per lasciare liberi w × h punti.
pub fn ingombro(curvatura: f32, w: f32, h: f32) -> (f32, f32) {
    if curvatura <= 0. {
        return (w, h);
    }
    let utile = 1. - 2. * quota_rientro(curvatura);
    ((w + 6.) / utile, (h + 6.) / utile)
}

pub fn curvatura_rgba(w: u32, h: u32, curvatura: f32) -> Vec<u8> {
    let k = curvatura * 0.6;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let (du, dv) = distorci(u, v, k);
            // Distanza dal bordo in pixel, dentro positiva.
            let dentro = du.min(1. - du) * w as f32;
            let dentro = dentro.min(dv.min(1. - dv) * h as f32);
            let a = (0.5 - dentro).clamp(0., 1.);
            out.extend_from_slice(&[0, 0, 0, (a * 255.) as u8]);
        }
    }
    out
}

/// Un BMP a 32 bit con alfa (intestazione V4), dall'alto in basso.
pub fn bmp(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let dati = (w * h * 4) as usize;
    let tot = 14 + 108 + dati;
    let mut b = Vec::with_capacity(tot);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&(tot as u32).to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&(14u32 + 108).to_le_bytes());
    b.extend_from_slice(&108u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&(-(h as i32)).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
    b.extend_from_slice(&(dati as u32).to_le_bytes());
    b.extend_from_slice(&[0; 8]); // risoluzione
    b.extend_from_slice(&[0; 8]); // tavolozza
    // Maschere R, G, B, A sui byte BGRA.
    for m in [0x00ff_0000u32, 0x0000_ff00, 0x0000_00ff, 0xff00_0000] {
        b.extend_from_slice(&m.to_le_bytes());
    }
    b.extend_from_slice(b"BGRs"); // spazio colore sRGB
    b.extend_from_slice(&[0; 48]); // estremi e gamma
    for px in rgba.chunks_exact(4).take((w * h) as usize) {
        b.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    b
}

/// Quanto pesano gli strati sommati al testo dopo il bagliore: diviso per 1 + bagliore, per la luminosità.
pub fn attenuazione(p: &Profilo) -> f32 {
    lint(0.5, 1.5, p.luminosita) / (1. + p.bagliore * 2.5)
}

/// Le immagini di un profilo, generate una volta.
pub struct Immagini {
    pub profilo: &'static str,
    pub luce: u32,
    raster: Option<(Arc<Image>, f32, f32)>,
    vetro: Option<Arc<Image>>,
    rumore: Vec<Arc<Image>>,
    /// Maschere del bordo curvo, per dimensione della tessera (si rifanno quando cambia).
    curve: std::cell::RefCell<Vec<((u32, u32), Arc<Image>)>>,
}

pub fn immagini(p: &Profilo, luce: u32) -> Immagini {
    let fai = |w, h, px: Vec<u8>| Arc::new(Image::from_bytes(ImageFormat::Bmp, bmp(w, h, &px)));
    // Le righe bastano larghe 3 (si allungano); pixel e sottopixel servono interi.
    let (rw, rh) = if p.raster == 1 { (3, 2400) } else { (1200, 1200) };
    Immagini {
        profilo: p.nome,
        luce,
        raster: raster_rgba(p.raster, rw, rh).map(|px| (fai(rw, rh, px), rw as f32, rh as f32)),
        vetro: (p.luce > 0.).then(|| fai(64, 64, vetro_rgba(64, p.luce))),
        // Rumore e riga si sommano dopo il bagliore e l'originale poi riscala: pesano 1/(1 + bagliore).
        curve: Default::default(),
        rumore: if p.rumore > 0. {
            (1..=4).map(|s| fai(256, 256, rumore_rgba(256, p.rumore * attenuazione(p), luce, s))).collect()
        } else {
            Vec::new()
        },
    }
}

/// Lo strato sopra il testo: rasterizzazione, rumore, riga luminosa, vetro, sfarfallio.
pub fn strato(imm: &Immagini, p: &Profilo, r: Resa, w: f32, h: f32, ms: u128, luce: u32) -> AnyElement {
    let mut d = div().absolute().top_0().left_0().w(px(w)).h(px(h)).overflow_hidden();
    if let Some((s, iw, ih)) = &imm.raster {
        let iw = if *iw <= 3. { w } else { iw.max(w) };
        d = d.child(img(s.clone()).absolute().top_0().left_0().w(px(iw)).h(px(ih.max(h))).object_fit(ObjectFit::Fill));
    }
    if r.animata && !imm.rumore.is_empty() {
        // L'originale fa scorrere la trama del rumore a ogni passo: qui cambia fotogramma e posizione.
        let n = passo(ms, r);
        let (dx, dy) = ((caso(n, 6) - 0.5) * 40., (caso(n, 7) - 0.5) * 40.);
        let fotogramma = &imm.rumore[n as usize % imm.rumore.len()];
        d = d.child(img(fotogramma.clone()).absolute().top(px(dy - 20.)).left(px(dx - 20.)).w(px(w + 40.)).h(px(h + 40.)).object_fit(ObjectFit::Fill));
    }
    if r.animata && p.riga > 0. {
        // La riga luminosa: una rampa alta 120 pixel che scende, un giro ogni 1/0,15 secondi.
        let alta = 120.;
        let t = (ms as f32 / 1000. * 0.15).fract();
        let y = (h + alta) * t - alta;
        let pieno = rgba((luce << 8) | 0xff);
        let vuoto = rgba(luce << 8);
        d = d.child(
            div()
                .absolute()
                .left_0()
                .top(px(y))
                .w(px(w))
                .h(px(alta))
                .opacity((p.riga * 0.2 * attenuazione(p)).min(1.))
                .bg(linear_gradient(180., linear_color_stop(vuoto, 0.), linear_color_stop(pieno, 1.))),
        );
    }
    if let Some(v) = &imm.vetro {
        d = d.child(img(v.clone()).absolute().top_0().left_0().w(px(w)).h(px(h)).object_fit(ObjectFit::Fill));
    }
    if p.curvatura > 0. && w >= 8. && h >= 8. {
        // Generata a metà risoluzione e allargata: il bordo resta morbido e costa un quarto.
        let chiave = ((w / 2.).round() as u32, (h / 2.).round() as u32);
        let mut curve = imm.curve.borrow_mut();
        let maschera = match curve.iter().find(|c| c.0 == chiave) {
            Some(c) => c.1.clone(),
            None => {
                let m = Arc::new(Image::from_bytes(ImageFormat::Bmp, bmp(chiave.0, chiave.1, &curvatura_rgba(chiave.0, chiave.1, p.curvatura))));
                // Poche dimensioni alla volta: le tessere cambiano misura quando il mosaico si muove.
                if curve.len() >= 24 {
                    curve.remove(0);
                }
                curve.push((chiave, m.clone()));
                m
            }
        };
        d = d.child(img(maschera).absolute().top_0().left_0().w(px(w)).h(px(h)).object_fit(ObjectFit::Fill));
    }
    let f = sfarfallio(p, r, ms);
    if f < 1. {
        d = d.child(div().absolute().top_0().left_0().size_full().bg(rgb(0)).opacity(1. - f));
    } else if f > 1. {
        d = d.child(div().absolute().top_0().left_0().size_full().bg(rgb(luce)).opacity((f - 1.) * 0.5));
    }
    d.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanline_generate() {
        let px = raster_rgba(1, 3, 9).unwrap();
        assert_eq!(px.len(), 3 * 9 * 4);
        let alfa = |riga: usize| px[riga * 12 + 3];
        // Ogni pixel virtuale (3 righe): scuro ai bordi, chiaro al centro, e si ripete.
        assert!(alfa(0) > alfa(1) && alfa(2) > alfa(1));
        assert_eq!((alfa(0), alfa(1)), (alfa(3), alfa(4)));
        assert!(alfa(0) <= (0.3f32 * 255.) as u8);
        assert!(raster_rgba(0, 3, 9).is_none() && raster_rgba(4, 3, 9).is_none(), "0 e 4: nessuna rasterizzazione");
        let pixel = raster_rgba(2, 6, 6).unwrap();
        assert!(pixel[3] > pixel[(1 * 6 + 1) * 4 + 3], "pixel: angolo più scuro del centro");
        let b = bmp(3, 9, &px);
        assert_eq!(&b[..2], b"BM");
        assert_eq!(u32::from_le_bytes(b[2..6].try_into().unwrap()) as usize, b.len());
        assert_eq!(b.len(), 14 + 108 + px.len());
        // Altezza negativa: righe dall'alto in basso.
        assert_eq!(i32::from_le_bytes(b[22..26].try_into().unwrap()), -9);
        let c = curvatura_rgba(40, 30, 0.5);
        let a = |x: u32, y: u32| c[((y * 40 + x) * 4 + 3) as usize];
        assert_eq!(a(20, 15), 0, "centro libero");
        assert_eq!(a(0, 0), 255, "angolo nero");
        assert!(a(0, 15) <= a(0, 0) && a(20, 0) <= a(0, 0), "i lati meno degli angoli");
        assert!(curvatura_rgba(40, 30, 0.).iter().skip(3).step_by(4).all(|&x| x == 0), "piatto: niente bordo");
        assert_eq!(rientro(0., 100., 100.), (0., 0.));
        let (mx, my) = rientro(0.7, 400., 300.);
        assert!(mx > 3. && mx < 100. && my > 3. && my < 75., "{mx} {my}");
        // L'angolo del testo rientrato cade dentro lo schermo curvo.
        let c = curvatura_rgba(400, 300, 0.7);
        let a = |x: u32, y: u32| c[((y * 400 + x) * 4 + 3) as usize];
        assert_eq!(a(mx as u32, my as u32), 0);
        assert_eq!(a(399 - mx as u32, 299 - my as u32), 0);
        let v = vetro_rgba(32, 1.0);
        assert!(v[0] < v[(16 * 32 + 16) * 4], "vetro più chiaro al centro");
        assert_ne!(rumore_rgba(16, 1.0, 0xffffff, 1), rumore_rgba(16, 1.0, 0xffffff, 2));
        assert_eq!(rumore_rgba(16, 1.0, 0xffffff, 1), rumore_rgba(16, 1.0, 0xffffff, 1));
    }

    #[test]
    fn profili_validi() {
        let p = profili();
        assert_eq!(p.len(), 17);
        assert_eq!(p.iter().take(3).map(|p| p.nome).collect::<Vec<_>>(), ["Leggero", "Monitor", "Vecchio terminale"]);
        assert!(p.iter().take(3).all(|p| p.colori.is_none()), "i profili di Jarvis CCode seguono il tema");
        assert!(p.iter().skip(3).all(|p| p.colori.is_some()));
        let mut nomi: Vec<_> = p.iter().map(|p| p.nome).collect();
        nomi.sort();
        nomi.dedup();
        assert_eq!(nomi.len(), 17);
        for x in &p {
            for v in [
                x.sfarfallio, x.sincronismo, x.rumore, x.tinta, x.saturazione, x.curvatura, x.riga, x.persistenza, x.bagliore, x.tremolio,
                x.sfasamento, x.luminosita, x.contrasto, x.luce,
            ] {
                assert!((0.0..=1.0).contains(&v), "{}", x.nome);
            }
            assert!(x.raster <= 4);
        }
        // I valori dell'originale, per esempio Neon Cyan.
        let n = p.iter().find(|x| x.nome == PREDEFINITO).unwrap();
        assert_eq!(n.colori, Some((0x52f7ff, 0x001018)));
        assert_eq!((n.bagliore, n.tinta, n.saturazione, n.raster, n.luminosita, n.contrasto), (0.6, 1.0, 0.6, 4, 0.6, 0.9));
        let a = p.iter().find(|x| x.nome == "Apple ][").unwrap();
        assert_eq!((a.luce, a.raster, a.sincronismo), (1.0, 1, 0.2));
    }

    #[test]
    fn colori_come_l_originale() {
        let p = profili();
        let ambra = Crt::di(p.iter().find(|x| x.nome == "Default Amber").unwrap()).unwrap();
        // Il nero diventa il fondo (scurito dal bagliore), il bianco il colore pieno del testo.
        let fondo = ambra.converti(0x000000);
        let pieno = ambra.converti(0xffffff);
        let luce = |c: u32| ((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff);
        assert!(luce(pieno) > luce(fondo) + 200);
        assert!(pieno >> 16 & 0xff > pieno & 0xff, "ambra: più rosso che blu");
        // Senza tinta (Monochrome Green) rosso e blu puri diventano lo stesso verde, con tinta no.
        let verde = Crt::di(p.iter().find(|x| x.nome == "Monochrome Green").unwrap()).unwrap();
        let (r, b) = (verde.converti(0xff0000), verde.converti(0x0000ff));
        assert!(r & 0xff00 >= r & 0xff && r >> 16 & 0xff <= r >> 8 & 0xff, "solo verde");
        assert_ne!(r, b, "diversa luminosità");
        let ciano = Crt::di(p.iter().find(|x| x.nome == PREDEFINITO).unwrap()).unwrap();
        assert_ne!(ciano.converti(0xff6b6b) & 0xff0000, ciano.converti(0x6fa8ff) & 0xff0000, "con tinta i colori restano distinti");
        assert!(Crt::di(&p[0]).is_none());
    }

    #[test]
    fn retro_spento_in_standby_e_lento_se_piccola() {
        assert_eq!(resa(Modo::Spento, true, true, false, false, false), None);
        // Tessera non disegnata per intero (nella pila, in standby): niente effetto.
        assert_eq!(resa(Modo::Tutte, true, false, false, false, false), None);
        assert_eq!(resa(Modo::Attiva, false, true, false, false, false), None);
        let grande = resa(Modo::Attiva, true, true, false, false, false).unwrap();
        let piccola = resa(Modo::Tutte, false, true, true, false, false).unwrap();
        assert!(grande.animata && piccola.animata);
        assert_eq!(grande.passo_ms, PASSO_MS, "20 al secondo, come l'originale");
        assert!(piccola.passo_ms > grande.passo_ms, "più lento sulle piccole");
        assert!(grande.copie && !piccola.copie);
        let ferma = resa(Modo::Tutte, true, true, false, true, false).unwrap();
        assert!(!ferma.animata, "riduci il movimento: solo parti ferme");
        let neon = profili().into_iter().find(|x| x.nome == PREDEFINITO).unwrap();
        assert_eq!(sfarfallio(&neon, ferma, 12345), 1.);
        assert_eq!(tremolio(&neon, ferma, 12345, 800., 600.), (0., 0.));
        // Costo alto: le copie restano solo sulla tessera attiva.
        assert!(!resa(Modo::Tutte, false, true, false, false, true).unwrap().copie);
        assert!(resa(Modo::Tutte, true, true, false, false, true).unwrap().copie);
        // Lo sfarfallio resta entro ± metà dell'intensità.
        for ms in (0..5000).step_by(50) {
            let f = sfarfallio(&neon, grande, ms);
            assert!((0.95..=1.05).contains(&f));
        }
    }
}
