//! File dell'editor: solo testo piccolo, e il salvataggio non scavalca chi l'ha cambiato sul disco.

use std::path::Path;

/// Il più grande file che l'editor apre.
pub const MAX: u64 = 2 * 1024 * 1024;

/// Il testo del file, se è UTF-8, senza byte nulli e non più grande di `MAX`.
pub fn leggi(p: &Path) -> Result<String, String> {
    let m = std::fs::metadata(p).map_err(|e| format!("non si apre: {e}"))?;
    if !m.is_file() {
        return Err("non è un file".into());
    }
    if m.len() > MAX {
        return Err(format!("troppo grande per l'editor ({} KB, al più {} KB)", m.len() / 1024, MAX / 1024));
    }
    let b = std::fs::read(p).map_err(|e| format!("non si legge: {e}"))?;
    if b.len() as u64 > MAX || b.contains(&0) {
        return Err("non è un file di testo".into());
    }
    String::from_utf8(b).map_err(|_| "non è testo UTF-8".into())
}

/// Perché un salvataggio non è avvenuto.
#[derive(Debug, PartialEq)]
pub enum NonSalvato {
    /// Sul disco non c'è più il testo aperto: qualcuno l'ha cambiato. Si chiede all'utente se
    /// sovrascriverlo o ricaricarlo.
    Cambiato,
    /// Un altro errore, già spiegato.
    Errore(String),
}

impl NonSalvato {
    pub fn messaggio(&self) -> String {
        match self {
            NonSalvato::Cambiato => "Il file è cambiato sul disco da quando l'hai aperto.".into(),
            NonSalvato::Errore(m) => m.clone(),
        }
    }
}

/// Salva `nuovo` se sul disco c'è ancora `originale`; altrimenti non tocca nulla.
pub fn salva(p: &Path, originale: &str, nuovo: &str) -> Result<(), NonSalvato> {
    let ora = std::fs::read(p).map_err(|e| NonSalvato::Errore(format!("non salvato, il file non si legge più: {e}")))?;
    if ora != originale.as_bytes() {
        return Err(NonSalvato::Cambiato);
    }
    let permessi = std::fs::metadata(p).map_err(|e| NonSalvato::Errore(e.to_string()))?.permissions();
    scrivi(p, nuovo, Some(permessi)).map_err(NonSalvato::Errore)
}

/// «Sovrascrivi»: salva `nuovo` qualunque cosa ci sia sul disco, con i permessi del file se c'è
/// ancora (se è sparito lo ricrea).
pub fn sovrascrivi(p: &Path, nuovo: &str) -> Result<(), String> {
    let permessi = std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.permissions());
    if p.exists() && permessi.is_none() {
        return Err("non salvato: non è più un file".into());
    }
    scrivi(p, nuovo, permessi)
}

/// Scritto accanto e poi rinominato: un salvataggio a metà non lascia un file rovinato.
fn scrivi(p: &Path, nuovo: &str, permessi: Option<std::fs::Permissions>) -> Result<(), String> {
    let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{nome}.regia-{}", std::process::id()));
    let scrivi = || -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(nuovo.as_bytes())?;
        f.sync_all()?;
        if let Some(permessi) = permessi {
            std::fs::set_permissions(&tmp, permessi)?;
        }
        std::fs::rename(&tmp, p)
    };
    scrivi().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("non salvato: {e}")
    })
}

/// Il linguaggio per i colori, dall'estensione; "text" se non lo si conosce.
pub fn linguaggio(p: &Path) -> &'static str {
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match e.as_str() {
        "rs" => "rust",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "py" => "python",
        "html" | "htm" => "html",
        "css" => "css",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" | "markdown" => "markdown",
        "sh" | "bash" | "zsh" => "bash",
        "php" => "php",
        "sql" => "sql",
        "json" => "json",
        _ => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    // Controlla anche i permessi Unix del file.
    #[cfg(unix)]
    #[test]
    fn salva_se_non_cambiato() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.sh");
        std::fs::write(&f, "uno\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o751)).unwrap();
        let originale = leggi(&f).unwrap();
        salva(&f, &originale, "due\n").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "due\n");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o751, "permessi conservati");
        // Qualcuno lo cambia: il salvataggio con il vecchio originale non lo sovrascrive.
        std::fs::write(&f, "di un altro\n").unwrap();
        assert_eq!(salva(&f, "due\n", "tre\n"), Err(NonSalvato::Cambiato));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "di un altro\n");
        // Né se è sparito.
        std::fs::remove_file(&f).unwrap();
        assert!(salva(&f, "due\n", "tre\n").is_err());
        assert!(!f.exists());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0, "nessun file temporaneo rimasto");
    }

    /// File cambiato sul disco: «Sovrascrivi» scrive il testo dell'editor, con i permessi del
    /// file; «Ricarica dal disco» legge quello nuovo.
    #[cfg(unix)]
    #[test]
    fn cambiato_sul_disco_sovrascrivi_o_ricarica() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.sh");
        std::fs::write(&f, "mio\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o750)).unwrap();
        let originale = leggi(&f).unwrap();
        std::fs::write(&f, "di un altro\n").unwrap();
        let e = salva(&f, &originale, "modificato\n").unwrap_err();
        assert_eq!(e, NonSalvato::Cambiato);
        assert!(e.messaggio().contains("cambiato sul disco"));
        // Ricarica: il testo nuovo del disco, che diventa l'originale per il prossimo salvataggio.
        let ricaricato = leggi(&f).unwrap();
        assert_eq!(ricaricato, "di un altro\n");
        assert_eq!(salva(&f, &ricaricato, "dopo la ricarica\n"), Ok(()));
        // Sovrascrivi: vince l'editor, i permessi restano.
        std::fs::write(&f, "ancora un altro\n").unwrap();
        sovrascrivi(&f, "vince l'editor\n").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "vince l'editor\n");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o750);
        // Sparito: sovrascrivi lo ricrea; una cartella al suo posto no.
        std::fs::remove_file(&f).unwrap();
        sovrascrivi(&f, "di nuovo\n").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "di nuovo\n");
        let c = d.path().join("cartella");
        std::fs::create_dir(&c).unwrap();
        assert!(sovrascrivi(&c, "x").is_err());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2, "nessun file temporaneo rimasto");
    }

    #[test]
    fn solo_testo_piccolo() {
        let d = tempfile::tempdir().unwrap();
        let (t, b, g) = (d.path().join("t.rs"), d.path().join("b.bin"), d.path().join("g.txt"));
        std::fs::write(&t, "fn main() {}\n").unwrap();
        std::fs::write(&b, [0x66, 0x00, 0x67]).unwrap();
        std::fs::write(&g, vec![b'x'; MAX as usize + 1]).unwrap();
        assert_eq!(leggi(&t).unwrap(), "fn main() {}\n");
        assert!(leggi(&b).is_err(), "binario");
        assert!(leggi(&g).is_err(), "troppo grande");
        std::fs::write(&b, [0xff, 0xfe]).unwrap();
        assert!(leggi(&b).is_err(), "non UTF-8");
    }

    #[test]
    fn linguaggi() {
        assert_eq!(linguaggio(Path::new("a/b.rs")), "rust");
        assert_eq!(linguaggio(Path::new("x.TSX")), "tsx");
        assert_eq!(linguaggio(Path::new("Makefile")), "text");
    }
}
