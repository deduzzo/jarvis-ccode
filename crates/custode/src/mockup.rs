//! Mockup delle sessioni: indirizzi ammessi, una sola risposta, chiusura quando la chiamata
//! finisce o la sessione esce. Risponde solo l'utente, dalla finestra.

use protocollo::{EsitoMockup, InfoMockup, Variante};
use std::collections::BTreeMap;
use std::path::Path;

pub const VARIANTI_MAX: usize = 8;
const NOME_MAX: usize = 60;
const DOMANDA_MAX: usize = 300;
const COMMENTO_MAX: usize = 4000;

/// L'indirizzo è locale? `http(s)://localhost|127.0.0.1|[::1]` con qualsiasi porta, o un file
/// dentro `cartella` (collegamenti e `..` risolti).
pub fn ammesso(url: &str, cartella: &Path) -> Result<(), String> {
    let no = || Err(format!("indirizzo non locale: {}", pulito(url, 200, false)));
    if let Some(resto) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) {
        let autorita = resto.split(['/', '?', '#']).next().unwrap_or_default();
        let host = match autorita.strip_prefix("[::1]") {
            Some(porta) => ("[::1]", porta),
            None => match autorita.rsplit_once(':') {
                Some((h, p)) => (h, &autorita[h.len()..][..p.len() + 1]),
                None => (autorita, ""),
            },
        };
        let porta_ok = host.1.is_empty() || (host.1.len() > 1 && host.1[1..].bytes().all(|b| b.is_ascii_digit()));
        return if matches!(host.0, "localhost" | "127.0.0.1" | "[::1]") && porta_ok { Ok(()) } else { no() };
    }
    let Some(percorso) = url.strip_prefix("file://") else { return no() };
    let percorso = percorso.split(['?', '#']).next().unwrap_or_default();
    let Some(decodificato) = decodifica(percorso) else { return no() };
    let (Ok(vero), Ok(radice)) = (Path::new(&decodificato).canonicalize(), cartella.canonicalize()) else {
        return Err(format!("file del mockup non trovato: {}", pulito(&decodificato, 200, false)));
    };
    if vero.starts_with(&radice) { Ok(()) } else { Err(format!("file fuori dalla cartella della sessione: {}", pulito(&decodificato, 200, false))) }
}

/// `%XX` in byte; `None` se malformato o non UTF-8.
fn decodifica(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            v.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            v.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(v).ok()
}

/// Testo dalla sessione o dall'utente: senza caratteri di controllo (a capo ammessi se `righe`).
pub fn pulito(s: &str, max: usize, righe: bool) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\n' if righe => Some('\n'),
            c if c.is_whitespace() && c.is_control() => Some(' '),
            c if c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}') => None,
            c => Some(c),
        })
        .take(max)
        .collect()
}

/// Varianti controllate e ripulite, o il motivo per cui il mockup non si apre.
pub fn controlla(varianti: &[Variante], cartella: &Path) -> Result<Vec<Variante>, String> {
    if varianti.is_empty() || varianti.len() > VARIANTI_MAX {
        return Err(format!("servono da 1 a {VARIANTI_MAX} varianti"));
    }
    let mut v = Vec::new();
    for x in varianti {
        ammesso(&x.url, cartella)?;
        let nome = pulito(&x.nome, NOME_MAX, false);
        if nome.trim().is_empty() || v.iter().any(|y: &Variante| y.nome == nome) {
            return Err("ogni variante vuole un nome, diverso dagli altri".into());
        }
        v.push(Variante { nome, url: x.url.clone() });
    }
    Ok(v)
}

/// Il commento dell'utente, ripulito.
pub fn commento(esito: EsitoMockup) -> EsitoMockup {
    match esito {
        EsitoMockup::Modifica { variante, commento } => {
            EsitoMockup::Modifica { variante: pulito(&variante, NOME_MAX, false), commento: pulito(&commento, COMMENTO_MAX, true) }
        }
        EsitoMockup::Approvato { variante } => EsitoMockup::Approvato { variante: pulito(&variante, NOME_MAX, false) },
        EsitoMockup::Rimandato => EsitoMockup::Rimandato,
    }
}

#[derive(Default)]
pub struct Registro {
    aperti: BTreeMap<u64, InfoMockup>,
    prossimo: u64,
}

impl Registro {
    pub fn apri(&mut self, id: u64, domanda: &str, varianti: Vec<Variante>) -> InfoMockup {
        self.prossimo += 1;
        let info = InfoMockup { mockup: self.prossimo, id, domanda: pulito(domanda, DOMANDA_MAX, false), varianti };
        self.aperti.insert(self.prossimo, info.clone());
        info
    }

    /// Vale solo la prima risposta; la variante deve essere una di quelle mostrate.
    pub fn rispondi(&mut self, n: u64, esito: &EsitoMockup) -> Result<u64, String> {
        let m = self.aperti.get(&n).ok_or("mockup già chiuso")?;
        let variante = match esito {
            EsitoMockup::Approvato { variante } | EsitoMockup::Modifica { variante, .. } => Some(variante),
            EsitoMockup::Rimandato => None,
        };
        if variante.is_some_and(|v| !m.varianti.iter().any(|x| &x.nome == v)) {
            return Err("variante sconosciuta".into());
        }
        Ok(self.aperti.remove(&n).expect("appena letto").id)
    }

    pub fn chiudi(&mut self, n: u64) -> bool {
        self.aperti.remove(&n).is_some()
    }

    pub fn chiudi_sessione(&mut self, id: u64) -> Vec<u64> {
        let via: Vec<u64> = self.aperti.values().filter(|m| m.id == id).map(|m| m.mockup).collect();
        for n in &via {
            self.aperti.remove(n);
        }
        via
    }

    pub fn di_sessione(&self, id: u64) -> bool {
        self.aperti.values().any(|m| m.id == id)
    }

    pub fn info(&self) -> Vec<InfoMockup> {
        self.aperti.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indirizzi_ammessi() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().canonicalize().unwrap();
        std::fs::create_dir_all(c.join("ui")).unwrap();
        std::fs::write(c.join("ui/a b.html"), "x").unwrap();
        std::fs::write(d.path().join("..").join(format!("fuori-{}.html", std::process::id())), "x").ok();
        for ok in ["http://localhost:5173/", "http://127.0.0.1:8080/x?y=1", "http://[::1]:3000", "https://localhost/a", "http://localhost"] {
            assert_eq!(ammesso(ok, &c), Ok(()), "{ok}");
        }
        assert_eq!(ammesso(&format!("file://{}/ui/a%20b.html", c.display()), &c), Ok(()));
        for no in [
            "https://example.com/",
            "http://localhost.example.com/",
            "http://user@localhost/",
            "http://127.0.0.2/",
            "javascript:alert(1)",
            "file:///etc/hosts",
            &format!("file://{}/ui/../../fuori.html", c.display()),
            &format!("file://{}/manca.html", c.display()),
            "ftp://localhost/",
        ] {
            assert!(ammesso(no, &c).is_err(), "{no}");
        }
    }

    #[test]
    fn una_sola_risposta_al_mockup() {
        let mut r = Registro::default();
        let v = vec![Variante { nome: "A".into(), url: "http://localhost/".into() }];
        let m = r.apri(3, "Quale?", v);
        assert!(r.rispondi(m.mockup, &EsitoMockup::Approvato { variante: "Z".into() }).is_err(), "variante sconosciuta");
        assert_eq!(r.rispondi(m.mockup, &EsitoMockup::Approvato { variante: "A".into() }), Ok(3));
        assert!(r.rispondi(m.mockup, &EsitoMockup::Rimandato).is_err());
        assert!(!r.di_sessione(3));
    }

    #[test]
    fn domanda_ripulita() {
        let mut r = Registro::default();
        let m = r.apri(1, "Quale\x1b[2J\nlayout?", vec![]);
        assert_eq!(m.domanda, "Quale[2J layout?");
        assert_eq!(pulito("riga1\nriga2\x07", 100, true), "riga1\nriga2");
        assert!(controlla(&[], Path::new("/")).is_err());
        let troppe: Vec<Variante> = (0..9).map(|i| Variante { nome: i.to_string(), url: "http://localhost/".into() }).collect();
        assert!(controlla(&troppe, Path::new("/")).is_err());
        let doppie = vec![Variante { nome: "A".into(), url: "http://localhost/".into() }; 2];
        assert!(controlla(&doppie, Path::new("/")).is_err(), "nomi uguali");
    }
}
