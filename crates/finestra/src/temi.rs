//! Temi di colore: quattro di Jarvis CCode, altri da file TOML nella cartella `temi` dei dati. Un tema
//! colora l'interfaccia principale e il terminale (16 colori ANSI, testo, fondo, cursore,
//! selezione). Un file rotto non si carica e lo si dice; le voci mancanti vengono da «Notte».

use protocollo::INDICE;
use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Tema {
    pub nome: String,
    pub tavolo: u32,
    pub tessera: u32,
    pub tessera_attiva: u32,
    pub titolo: u32,
    pub titolo_testo: u32,
    pub bordo: u32,
    pub bordo_attivo: u32,
    pub testo: u32,
    pub cursore: u32,
    pub selezione: u32,
    pub ansi: [u32; 16],
    /// Effetto retrò monocromo: anche gli RGB espliciti passano per la conversione del profilo.
    pub crt: Option<crate::retro::Crt>,
}

impl Tema {
    /// Il colore da disegnare per un colore del protocollo: gli indicizzati dal tema, gli RGB come sono.
    pub fn risolvi(&self, c: u32) -> u32 {
        if c & INDICE == 0 {
            let c = c & 0xff_ffff;
            return self.crt.as_ref().map_or(c, |k| k.converti(c));
        }
        match c & 0xff {
            i @ 0..=15 => self.ansi[i as usize],
            17 => self.tessera,
            _ => self.testo,
        }
    }
}

pub fn notte() -> Tema {
    Tema {
        nome: "Notte".into(),
        tavolo: 0x050b16,
        tessera: 0x0a1526,
        tessera_attiva: 0x13243e,
        titolo: 0x14294a,
        titolo_testo: 0xe8f0ff,
        bordo: 0x294366,
        bordo_attivo: 0x5ee0d0,
        testo: 0xdbe6f8,
        cursore: 0xdbe6f8,
        selezione: 0x9cc4ff,
        ansi: [
            0x1b2b44, 0xff6b6b, 0xa6e22e, 0xffd089, 0x6fa8ff, 0xc792ea, 0x5ee0d0, 0xc8d3e6, 0x4a6187, 0xff8f8f, 0xc3f36a, 0xffe2a8,
            0x9cc4ff, 0xdcb6f5, 0x8fe8d6, 0xffffff,
        ],
        crt: None,
    }
}

/// Da `a` (t = 0) a `b` (t = 1).
pub fn mescola(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let c = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    c(16) | c(8) | c(0)
}

/// Il tema di un profilo retrò monocromo: i colori del tema «Notte» passati per la conversione del profilo.
pub fn crt(nome: &str, k: crate::retro::Crt) -> Tema {
    let n = notte();
    let fondo = k.converti(0x000000);
    let testo = k.converti(0xffffff);
    Tema {
        nome: format!("retrò {nome}"),
        tavolo: n.tavolo,
        tessera: fondo,
        tessera_attiva: fondo,
        titolo: mescola(fondo, testo, 0.18),
        titolo_testo: testo,
        bordo: mescola(fondo, testo, 0.35),
        bordo_attivo: testo,
        testo: k.converti(n.testo),
        cursore: testo,
        selezione: mescola(fondo, testo, 0.45),
        ansi: n.ansi.map(|c| k.converti(c)),
        crt: Some(k),
    }
}

/// I quattro temi di Jarvis CCode, «Notte» per primo.
pub fn propri() -> Vec<Tema> {
    let carta = Tema {
        nome: "Carta".into(),
        tavolo: 0xd9d4c7,
        tessera: 0xf6f3ea,
        tessera_attiva: 0xfffdf6,
        titolo: 0xe6dfcd,
        titolo_testo: 0x2b2a26,
        bordo: 0xbcb3a0,
        bordo_attivo: 0x2f7d74,
        testo: 0x26303b,
        cursore: 0x26303b,
        selezione: 0x9cc4ff,
        ansi: [
            0x26303b, 0xb3261e, 0x3d7a16, 0x8a5a00, 0x1f5fbf, 0x7b3fa0, 0x1a7f78, 0x6b6f75, 0x8a8f96, 0xd0453b, 0x4e9a1f, 0xa77300,
            0x3a78d6, 0x9554bb, 0x24968e, 0x3b4047,
        ],
        crt: None,
    };
    let fosforo = Tema {
        nome: "Fosforo".into(),
        tavolo: 0x010401,
        tessera: 0x031006,
        tessera_attiva: 0x06200c,
        titolo: 0x0a2a12,
        titolo_testo: 0x9dffb0,
        bordo: 0x14502a,
        bordo_attivo: 0x5dff8a,
        testo: 0x5dff8a,
        cursore: 0x9dffb0,
        selezione: 0x2f8a4a,
        ansi: [
            0x0d3317, 0x2fbf5a, 0x5dff8a, 0x8affa8, 0x3fd06a, 0x4fe07a, 0x6cff95, 0x8fffad, 0x1f6b35, 0x45d070, 0x7dffa0, 0xa8ffbf,
            0x5ae585, 0x6cf092, 0x90ffb0, 0xd0ffdc,
        ],
        crt: None,
    };
    let ambra = Tema {
        nome: "Ambra".into(),
        tavolo: 0x070401,
        tessera: 0x140b02,
        tessera_attiva: 0x231404,
        titolo: 0x2e1a05,
        titolo_testo: 0xffd089,
        bordo: 0x5a3a10,
        bordo_attivo: 0xffb000,
        testo: 0xffb000,
        cursore: 0xffd089,
        selezione: 0x8a5a10,
        ansi: [
            0x3a2406, 0xff7a1a, 0xffc03a, 0xffd36b, 0xe0951a, 0xf0a52a, 0xffbf4a, 0xffd89a, 0x7a4e12, 0xff9a40, 0xffd060, 0xffe09a,
            0xf0b040, 0xffc060, 0xffd070, 0xfff0d0,
        ],
        crt: None,
    };
    vec![notte(), carta, fosforo, ambra]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTema {
    nome: String,
    tavolo: Option<String>,
    tessera: Option<String>,
    tessera_attiva: Option<String>,
    titolo: Option<String>,
    titolo_testo: Option<String>,
    bordo: Option<String>,
    bordo_attivo: Option<String>,
    testo: Option<String>,
    cursore: Option<String>,
    selezione: Option<String>,
    ansi: Option<Vec<String>>,
}

fn esadecimale(s: &str) -> Result<u32, String> {
    let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if h.len() != 6 {
        return Err(format!("colore «{s}»: serve #rrggbb"));
    }
    u32::from_str_radix(h, 16).map_err(|_| format!("colore «{s}»: serve #rrggbb"))
}

/// Un tema da un file TOML; le voci che mancano vengono da «Notte».
pub fn da_toml(testo: &str) -> Result<Tema, String> {
    let f: FileTema = toml::from_str(testo).map_err(|e| e.message().to_string())?;
    let mut t = notte();
    t.nome = crate::richieste::accorciato(f.nome.trim(), 40);
    if t.nome.is_empty() {
        return Err("serve un «nome»".into());
    }
    for (campo, valore) in [
        (&mut t.tavolo, f.tavolo),
        (&mut t.tessera, f.tessera),
        (&mut t.tessera_attiva, f.tessera_attiva),
        (&mut t.titolo, f.titolo),
        (&mut t.titolo_testo, f.titolo_testo),
        (&mut t.bordo, f.bordo),
        (&mut t.bordo_attivo, f.bordo_attivo),
        (&mut t.testo, f.testo),
        (&mut t.cursore, f.cursore),
        (&mut t.selezione, f.selezione),
    ] {
        if let Some(v) = valore {
            *campo = esadecimale(&v)?;
        }
    }
    if let Some(a) = f.ansi {
        if a.len() != 16 {
            return Err(format!("«ansi» deve avere 16 colori, ne ha {}", a.len()));
        }
        for (i, c) in a.iter().enumerate() {
            t.ansi[i] = esadecimale(c)?;
        }
    }
    Ok(t)
}

/// I temi propri e quelli della cartella (in ordine di nome), con gli errori dei file rotti.
pub fn carica(cartella: &Path) -> (Vec<Tema>, Vec<String>) {
    let mut temi = propri();
    let mut errori = Vec::new();
    let mut file: Vec<_> = std::fs::read_dir(cartella)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect())
        .unwrap_or_default();
    file.sort();
    for p in file {
        let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| da_toml(&t)) {
            Ok(t) if temi.iter().any(|x| x.nome == t.nome) => errori.push(format!("tema {nome}: il nome «{}» c'è già", t.nome)),
            Ok(t) => temi.push(t),
            Err(e) => errori.push(format!("tema {nome}: {e}")),
        }
    }
    (temi, errori)
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{PREDEFINITO_FONDO, PREDEFINITO_TESTO};

    #[test]
    fn quattro_temi_propri() {
        let t = propri();
        assert_eq!(t.iter().map(|t| t.nome.as_str()).collect::<Vec<_>>(), ["Notte", "Carta", "Fosforo", "Ambra"]);
        assert_eq!(t[0], notte());
        // «Carta» è chiaro: il fondo è più luminoso del testo.
        let luce = |c: u32| ((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff);
        assert!(luce(t[1].tessera) > luce(t[1].testo));
    }

    #[test]
    fn ansi_indicizzati_col_tema() {
        let f = &propri()[2];
        assert_eq!(f.risolvi(INDICE | 1), f.ansi[1]);
        assert_eq!(f.risolvi(PREDEFINITO_TESTO), f.testo);
        assert_eq!(f.risolvi(PREDEFINITO_FONDO), f.tessera);
        assert_eq!(f.risolvi(0x123456), 0x123456, "RGB esplicito invariato");
        assert_eq!(f.risolvi(INDICE | 99), f.testo, "indice sconosciuto: testo");
        let p = crate::retro::profili().into_iter().find(|p| p.nome == "Monochrome Green").unwrap();
        let m = crt(p.nome, crate::retro::Crt::di(&p).unwrap());
        assert_eq!(m.risolvi(INDICE | 1), m.ansi[1]);
        let rosso = m.risolvi(0xff0000);
        assert!(rosso >> 8 & 0xff >= rosso >> 16 & 0xff, "monocromo: anche l'RGB esplicito diventa verde");
    }

    #[test]
    fn tema_toml_rotto_si_ignora() {
        let t = da_toml("nome = \"Mio\"\ntesto = \"#112233\"\n").unwrap();
        assert_eq!((t.nome.as_str(), t.testo, t.tavolo), ("Mio", 0x112233, notte().tavolo));
        assert!(da_toml("nome = \"X\"\ntesto = \"blu\"").is_err());
        assert!(da_toml("nome = \"X\"\nansi = [\"#000000\"]").is_err(), "servono 16 colori");
        assert!(da_toml("non è toml [").is_err());
        assert!(da_toml("nome = \"X\"\nsconosciuto = 1").is_err());
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.toml"), "nome = \"Mio\"").unwrap();
        std::fs::write(d.path().join("b.toml"), "rotto [").unwrap();
        std::fs::write(d.path().join("c.toml"), "nome = \"Notte\"").unwrap();
        let (temi, errori) = carica(d.path());
        assert_eq!(temi.len(), 5);
        assert_eq!(errori.len(), 2, "{errori:?}");
        let (temi, errori) = carica(&d.path().join("non-c-è"));
        assert_eq!((temi.len(), errori.len()), (4, 0));
    }
}
