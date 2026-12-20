//! Che cosa c'è sotto un ⌘+clic nel terminale: un file della sessione (editor), un'immagine
//! (anteprima) o, altrimenti, il comando della riga (terminale libero).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Bersaglio {
    File { percorso: PathBuf, riga: Option<u32> },
    Immagine(PathBuf),
    Comando(String),
}

const IMMAGINI: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];
const COMANDO_MAX: usize = 500;

/// Il bersaglio nella riga `riga` alla colonna `col` (in caratteri), per la sessione in `cartella`.
pub fn bersaglio(riga: &str, col: usize, cartella: &Path) -> Option<Bersaglio> {
    file_sotto(riga, col, cartella).or_else(|| comando(riga).map(Bersaglio::Comando))
}

fn separa(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '<' | '>' | ',' | '│' | '{' | '}')
}

/// La parola sotto la colonna, se è un file dentro la cartella.
fn file_sotto(riga: &str, col: usize, cartella: &Path) -> Option<Bersaglio> {
    let c: Vec<char> = riga.chars().collect();
    if col >= c.len() || separa(c[col]) {
        return None;
    }
    let inizio = c[..col].iter().rposition(|x| separa(*x)).map_or(0, |i| i + 1);
    let fine = c[col..].iter().position(|x| separa(*x)).map_or(c.len(), |i| col + i);
    let parola: String = c[inizio..fine].iter().collect();
    let parola = parola.trim_end_matches(['.', ',', ';', ':']);
    // `percorso:riga[:colonna]`
    let mut parti: Vec<&str> = parola.split(':').collect();
    let mut numeri = Vec::new();
    while parti.len() > 1 && numeri.len() < 2 && parti.last().is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        numeri.push(parti.pop()?.parse::<u32>().ok()?);
    }
    let numero = numeri.last().copied();
    let percorso = parti.join(":");
    if percorso.is_empty() {
        return None;
    }
    let p = Path::new(&percorso);
    let pieno = if p.is_absolute() { p.to_path_buf() } else { cartella.join(p) };
    let (vero, radice) = (pieno.canonicalize().ok()?, cartella.canonicalize().ok()?);
    if !vero.starts_with(&radice) || !vero.is_file() {
        return None;
    }
    let estensione = vero.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    Some(if IMMAGINI.contains(&estensione.as_str()) {
        Bersaglio::Immagine(vero)
    } else {
        Bersaglio::File { percorso: vero, riga: numero }
    })
}

/// Il comando di una riga: senza segni del prompt né caratteri di controllo; `None` se vuoto.
pub fn comando(riga: &str) -> Option<String> {
    let pulito: String = riga
        .chars()
        .map(|c| if c == '\u{a0}' { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'))
        .collect();
    let mut t = pulito.trim();
    loop {
        let prima = t;
        for segno in ["⏺", "●", "$", "❯", "%", ">", "⎿"] {
            if let Some(r) = t.strip_prefix(segno) {
                t = r.trim_start();
            }
        }
        if t == prima {
            break;
        }
    }
    if let Some(dentro) = t.strip_prefix("Bash(").and_then(|r| r.strip_suffix(')')) {
        t = dentro.trim();
    }
    t.chars().any(char::is_alphanumeric).then(|| t.chars().take(COMANDO_MAX).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cartella() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().canonicalize().unwrap();
        std::fs::create_dir_all(c.join("src")).unwrap();
        std::fs::write(c.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(c.join("logo.PNG"), "x").unwrap();
        (d, c)
    }

    #[test]
    fn percorso_relativo_e_assoluto() {
        let (_d, c) = cartella();
        let file = Some(Bersaglio::File { percorso: c.join("src/main.rs"), riga: None });
        assert_eq!(bersaglio("  Update(src/main.rs)", 12, &c), file);
        assert_eq!(bersaglio("vedi src/main.rs.", 6, &c), file, "punto finale");
        let assoluto = format!("file: {}/src/main.rs", c.display());
        assert_eq!(bersaglio(&assoluto, 8, &c), file);
    }

    #[test]
    fn riga_in_coda() {
        let (_d, c) = cartella();
        assert_eq!(bersaglio("errore in src/main.rs:12:5", 14, &c), Some(Bersaglio::File { percorso: c.join("src/main.rs"), riga: Some(12) }));
        assert_eq!(bersaglio("src/main.rs:7", 0, &c), Some(Bersaglio::File { percorso: c.join("src/main.rs"), riga: Some(7) }));
    }

    #[test]
    fn immagini() {
        let (_d, c) = cartella();
        assert_eq!(bersaglio("salvato logo.PNG", 10, &c), Some(Bersaglio::Immagine(c.join("logo.PNG"))));
    }

    // Usa un collegamento simbolico a /etc/hosts.
    #[cfg(unix)]
    #[test]
    fn fuori_dalla_cartella() {
        let (_d, c) = cartella();
        std::os::unix::fs::symlink("/etc/hosts", c.join("hosts")).unwrap();
        for r in ["../../../etc/hosts", "/etc/hosts", "hosts"] {
            assert!(!matches!(bersaglio(r, 1, &c), Some(Bersaglio::File { .. } | Bersaglio::Immagine(_))), "{r}");
        }
    }

    #[test]
    fn comando_dalla_riga() {
        let (_d, c) = cartella();
        assert_eq!(bersaglio("$ cargo test -p mosaico", 3, &c), Some(Bersaglio::Comando("cargo test -p mosaico".into())));
        assert_eq!(comando("⏺ Bash(npm run build)"), Some("npm run build".into()));
        assert_eq!(comando("❯ ls -la"), Some("ls -la".into()));
        assert_eq!(comando("% make"), Some("make".into()));
        assert_eq!(comando("   "), None);
        assert_eq!(comando("──────"), None, "solo riquadri");
    }

    #[test]
    fn comando_ripulito() {
        assert_eq!(comando("echo a\x1b[2J\x07b\u{202E}c"), Some("echo a[2Jbc".into()));
        assert_eq!(comando(&"x".repeat(900)).map(|s| s.chars().count()), Some(500));
    }
}
