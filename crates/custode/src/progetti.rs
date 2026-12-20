//! Indice dei progetti: le sottocartelle dirette delle radici, descritte da `REGIA.md` o dal
//! README. Si cercano per parole e si indicano per nome, mai per percorso.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Byte letti al più per file.
const TESTO_MAX: usize = 64 * 1024;
pub const RISULTATI_MAX: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Progetto {
    pub nome: String,
    pub cartella: PathBuf,
    pub descrizione: String,
    pub parole: Vec<String>,
    /// Testo di `REGIA.md` e README, in minuscolo.
    testo: String,
    modificato: Option<SystemTime>,
}

#[derive(Clone, Default)]
pub struct Indice {
    progetti: Vec<Progetto>,
}

impl Indice {
    /// Rilegge le radici; un progetto già noto si rilegge solo se è cambiato.
    pub fn aggiorna(&mut self, radici: &[PathBuf]) {
        let mut vecchi: HashMap<PathBuf, Progetto> =
            std::mem::take(&mut self.progetti).into_iter().map(|p| (p.cartella.clone(), p)).collect();
        for radice in radici {
            let Ok(voci) = std::fs::read_dir(radice) else { continue };
            for voce in voci.flatten() {
                let nome = voce.file_name().to_string_lossy().into_owned();
                if nome.starts_with('.') || !voce.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let cartella = voce.path();
                let modificato = ultima_modifica(&cartella);
                let p = match vecchi.remove(&cartella) {
                    Some(p) if p.modificato == modificato && modificato.is_some() => p,
                    _ => leggi(nome, cartella, modificato),
                };
                self.progetti.push(p);
            }
        }
        self.progetti.sort_by(|a, b| a.nome.cmp(&b.nome).then(a.cartella.cmp(&b.cartella)));
    }

    /// Progetti che contengono tutte le parole, dal più pertinente; al più `RISULTATI_MAX`.
    pub fn cerca(&self, testo: &str) -> Vec<&Progetto> {
        let parole: Vec<String> = testo.split_whitespace().map(str::to_lowercase).collect();
        let mut trovati: Vec<(u8, &Progetto)> =
            self.progetti.iter().filter_map(|p| livello(p, &parole).map(|l| (l, p))).collect();
        trovati.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.nome.cmp(&b.1.nome)));
        trovati.into_iter().take(RISULTATI_MAX).map(|(_, p)| p).collect()
    }

    /// Progetti con esattamente questo nome (o, se nessuno, lo stesso nome a meno delle
    /// maiuscole). Un nome è il nome di una cartella: mai un percorso.
    pub fn per_nome(&self, nome: &str) -> Vec<&Progetto> {
        let esatti: Vec<&Progetto> = self.progetti.iter().filter(|p| p.nome == nome).collect();
        if !esatti.is_empty() {
            return esatti;
        }
        let n = nome.to_lowercase();
        self.progetti.iter().filter(|p| p.nome.to_lowercase() == n).collect()
    }

    pub fn tutti(&self) -> &[Progetto] {
        &self.progetti
    }
}

/// 0 = tutte le parole nel nome, 1 = nome e parole chiave, 2 = più la descrizione, 3 = nel testo.
fn livello(p: &Progetto, parole: &[String]) -> Option<u8> {
    let nome = p.nome.to_lowercase();
    let chiave = format!("{nome} {}", p.parole.join(" "));
    let descr = format!("{chiave} {}", p.descrizione.to_lowercase());
    let tutto = format!("{descr} {}", p.testo);
    [nome, chiave, descr, tutto]
        .iter()
        .position(|t| parole.iter().all(|w| t.contains(w.as_str())))
        .map(|l| l as u8)
}

fn ultima_modifica(cartella: &Path) -> Option<SystemTime> {
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    [cartella.to_path_buf(), cartella.join("REGIA.md"), cartella.join("README.md"), cartella.join("README")]
        .iter()
        .filter_map(|p| mtime(p))
        .max()
}

fn leggi_testo(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(p).ok()?.take(TESTO_MAX as u64).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

fn readme(cartella: &Path) -> Option<String> {
    ["README.md", "README", "readme.md", "Readme.md", "README.txt"].iter().find_map(|n| leggi_testo(&cartella.join(n)))
}

/// Testo piano da una riga di Markdown: via tag HTML, immagini, enfasi e codice; dei link resta il testo.
fn piana(riga: &str) -> String {
    let riga = riga.trim_start_matches(['>', ' ']);
    let mut out = String::new();
    let c: Vec<char> = riga.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '<' => {
                // Tag HTML: si salta fino a «>».
                match c[i..].iter().position(|&x| x == '>') {
                    Some(f) => i += f + 1,
                    None => i = c.len(),
                }
            }
            '!' if c.get(i + 1) == Some(&'[') => {
                // Immagine o badge: si salta tutto, anche il link intorno.
                let fine = c[i..].iter().position(|&x| x == ')').map_or(c.len(), |f| i + f + 1);
                i = fine;
            }
            '[' if c.get(i + 1) == Some(&'!') => {
                // Badge con link: «[![alt](img)](link)», si salta tutto.
                let mut fine = c[i..].iter().position(|&x| x == ')').map_or(c.len(), |f| i + f + 1);
                if c.get(fine) == Some(&']') {
                    fine = c[fine..].iter().position(|&x| x == ')').map_or(c.len(), |f| fine + f + 1);
                }
                i = fine;
            }
            '[' => {
                let chiusa = c[i..].iter().position(|&x| x == ']').map(|f| i + f);
                match chiusa {
                    Some(k) => {
                        out.extend(&c[i + 1..k]);
                        i = k + 1;
                        if c.get(i) == Some(&'(') {
                            i = c[i..].iter().position(|&x| x == ')').map_or(c.len(), |f| i + f + 1);
                        }
                    }
                    None => i += 1,
                }
            }
            '*' | '_' | '`' => i += 1,
            x => {
                out.push(x);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn corta(s: String) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    if s.chars().count() > 200 { s.chars().take(199).chain(['…']).collect() } else { s }
}

fn leggi(nome: String, cartella: PathBuf, modificato: Option<SystemTime>) -> Progetto {
    let regia = leggi_testo(&cartella.join("REGIA.md"));
    let leggimi = readme(&cartella);
    let (mut descrizione, mut parole) = (String::new(), Vec::new());
    if let Some(r) = &regia {
        let mut righe = r.lines().map(str::trim);
        let mut titolo = String::new();
        let mut corpo: Vec<&str> = Vec::new();
        for riga in righe.by_ref() {
            if let Some(t) = riga.strip_prefix("# ") {
                titolo = t.trim().to_string();
                break;
            }
            if !riga.is_empty() {
                corpo.push(riga);
                break;
            }
        }
        for riga in righe.by_ref() {
            if riga.is_empty() {
                if corpo.is_empty() {
                    continue;
                }
                break;
            }
            corpo.push(riga);
        }
        let corpo = corpo.join(" ");
        descrizione = match (titolo.is_empty(), corpo.is_empty()) {
            (false, false) => format!("{titolo}: {corpo}"),
            (false, true) => titolo,
            _ => corpo,
        };
        for riga in r.lines() {
            let l = riga.trim().to_lowercase();
            if let Some(resto) = l.strip_prefix("parole chiave:").or_else(|| l.strip_prefix("keywords:")) {
                parole.extend(resto.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()));
            }
        }
    } else if let Some(r) = &leggimi {
        let mut corpo: Vec<String> = Vec::new();
        for riga in r.lines().map(str::trim) {
            if riga.is_empty() || riga.starts_with('#') {
                if corpo.is_empty() {
                    continue;
                }
                break;
            }
            let p = piana(riga);
            if !p.is_empty() {
                corpo.push(p);
            }
        }
        descrizione = corpo.join(" ");
    }
    let testo = format!("{} {}", regia.unwrap_or_default(), leggimi.unwrap_or_default()).to_lowercase();
    Progetto { nome, cartella, descrizione: corta(descrizione), parole, testo, modificato }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descrizione_senza_markdown() {
        assert_eq!(piana("> **Fork di** [abc/def](https://x.y/z) per `prove`"), "Fork di abc/def per prove");
        assert_eq!(piana("<p align=\"center\"><img src=\"x.png\"></p>"), "");
        assert_eq!(piana("[![badge](https://img/b.svg)](https://ci) Gestionale"), "Gestionale");
        assert_eq!(piana("Automazione **CIE Livello 2** al portale __NAR2__"), "Automazione CIE Livello 2 al portale NAR2");
        let d = tempfile::tempdir().unwrap();
        progetto(d.path(), "p", &[("README.md", "<p align=\"center\"><img src=\"l.png\"></p>\n\n# P\n\nUn **gestionale** per [turni](https://t).\n")]);
        let p = leggi("p".into(), d.path().join("p"), None);
        assert_eq!(p.descrizione, "Un gestionale per turni.");
    }

    fn progetto(radice: &Path, nome: &str, file: &[(&str, &str)]) {
        let d = radice.join(nome);
        std::fs::create_dir_all(&d).unwrap();
        for (f, t) in file {
            std::fs::write(d.join(f), t).unwrap();
        }
    }

    fn indice(radice: &Path) -> Indice {
        let mut i = Indice::default();
        i.aggiorna(&[radice.to_path_buf()]);
        i
    }

    #[test]
    fn legge_regia_md() {
        let d = tempfile::tempdir().unwrap();
        progetto(
            d.path(),
            "fatture",
            &[("REGIA.md", "# Gestione fatture\nEmette e archivia le fatture.\nSeconda riga.\n\nparole chiave: Yii2, Deploy\n\nAltro testo.")],
        );
        let i = indice(d.path());
        let p = &i.per_nome("fatture")[0];
        assert_eq!(p.descrizione, "Gestione fatture: Emette e archivia le fatture. Seconda riga.");
        assert_eq!(p.parole, vec!["yii2", "deploy"]);
    }

    #[test]
    fn ripiega_sul_readme() {
        let d = tempfile::tempdir().unwrap();
        progetto(d.path(), "app", &[("README.md", "# App\n\nUn'app per i turni.\nDue righe.\n\n## Uso\nlancia")]);
        let i = indice(d.path());
        assert_eq!(i.per_nome("app")[0].descrizione, "Un'app per i turni. Due righe.");
        assert_eq!(i.cerca("lancia").len(), 1);
    }

    #[test]
    fn ordine_dei_risultati() {
        let d = tempfile::tempdir().unwrap();
        progetto(d.path(), "zeta", &[("README.md", "parla di turni nel testo")]);
        progetto(d.path(), "beta", &[("REGIA.md", "# B\nGestione dei turni.\n")]);
        progetto(d.path(), "alfa", &[("REGIA.md", "# A\nAltro.\n\nparole chiave: turni\n")]);
        progetto(d.path(), "turni-web", &[]);
        let i = indice(d.path());
        let nomi: Vec<&str> = i.cerca("TURNI").iter().map(|p| p.nome.as_str()).collect();
        assert_eq!(nomi, vec!["turni-web", "alfa", "beta", "zeta"]);
    }

    #[test]
    fn tutte_le_parole() {
        let d = tempfile::tempdir().unwrap();
        progetto(d.path(), "a", &[("REGIA.md", "# A\nturni e ferie\n")]);
        progetto(d.path(), "b", &[("REGIA.md", "# B\nsolo turni\n")]);
        let i = indice(d.path());
        assert_eq!(i.cerca("ferie turni").iter().map(|p| p.nome.as_str()).collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(i.cerca("").len(), 2);
    }

    #[test]
    fn nomi_non_escono_dalle_radici() {
        let d = tempfile::tempdir().unwrap();
        let radice = d.path().join("dev");
        progetto(&radice, "a", &[]);
        progetto(d.path(), "fuori", &[]);
        let i = indice(&radice);
        for nome in ["../fuori", "a/..", "a/b", "/etc", "", ".", ".."] {
            assert!(i.per_nome(nome).is_empty(), "{nome}");
        }
        assert_eq!(i.per_nome("a").len(), 1);
    }

    #[test]
    fn nascoste_ignorate() {
        let d = tempfile::tempdir().unwrap();
        progetto(d.path(), ".nascosto", &[]);
        progetto(d.path(), "visibile", &[]);
        std::fs::write(d.path().join("file.txt"), "x").unwrap();
        let i = indice(d.path());
        assert_eq!(i.cerca("").iter().map(|p| p.nome.as_str()).collect::<Vec<_>>(), vec!["visibile"]);
    }
}
