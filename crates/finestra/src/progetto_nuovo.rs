//! Il progetto nuovo: controlla il nome e crea la cartella vuota dentro la cartella dei progetti.
//! Niente interfaccia qui, così si prova tutto su cartelle temporanee.

use std::path::{Path, PathBuf};

/// Lunghezza massima di un nome di cartella su macOS (in byte UTF-8).
const NOME_MAX: usize = 255;

/// Il nome ripulito degli spazi ai lati, se va bene come nome di una cartella di progetto;
/// altrimenti il motivo, da mostrare così com'è.
pub fn valida(nome: &str) -> Result<&str, String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return Err("Scrivi il nome del progetto.".into());
    }
    if nome.chars().any(char::is_control) {
        return Err("Il nome non può contenere caratteri di controllo.".into());
    }
    if nome.contains('/') || nome.contains('\\') || nome.contains(':') {
        return Err("Il nome non può contenere / \\ o : (è il nome di una cartella, non un percorso).".into());
    }
    if nome.starts_with('.') {
        return Err("Il nome non può cominciare con un punto: la cartella sarebbe nascosta.".into());
    }
    if nome.contains("..") {
        return Err("Il nome non può contenere «..».".into());
    }
    if nome.len() > NOME_MAX {
        return Err(format!("Il nome è troppo lungo: al più {NOME_MAX} caratteri semplici."));
    }
    Ok(nome)
}

/// Crea la cartella vuota `radice/nome` e ne restituisce il percorso. La radice deve esistere;
/// la cartella del progetto no: se c'è già (anche come file) non si tocca niente.
pub fn crea(radice: &Path, nome: &str) -> Result<PathBuf, String> {
    let nome = valida(nome)?;
    if !radice.is_dir() {
        return Err(format!("La cartella dei progetti {} non esiste: sceglila di nuovo con 📁.", radice.display()));
    }
    let cartella = radice.join(nome);
    // `create_dir` e non `create_dir_all`: fallisce se c'è già, senza la gara fra controllo e creazione.
    match std::fs::create_dir(&cartella) {
        Ok(()) => Ok(cartella),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(crate::scorciatoie::etichetta(&format!("C'è già «{nome}» in {}: scegli un altro nome o aprilo con ⌘K.", radice.display())).into_owned())
        }
        Err(e) => Err(format!("Non riesco a creare {}: {e}", cartella.display())),
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn nomi_buoni() {
        assert_eq!(valida("  mio-progetto "), Ok("mio-progetto"));
        assert_eq!(valida("Città dei libri"), Ok("Città dei libri"));
        assert_eq!(valida("v1.2"), Ok("v1.2"));
        assert_eq!(valida("a.b"), Ok("a.b"));
    }

    #[test]
    fn nomi_cattivi() {
        for nome in ["", "   ", "a/b", "/assoluto", "..", "../fuori", "a..b", ".nascosto", ".", "a\\b", "a:b", "a\nb", "a\0b", "a\tb", "\u{7f}x"] {
            assert!(valida(nome).is_err(), "{nome:?} doveva essere rifiutato");
        }
        assert!(valida(&"x".repeat(256)).is_err());
        assert!(valida(&"x".repeat(255)).is_ok());
        // 128 «à» sono 256 byte: troppi per macOS.
        assert!(valida(&"à".repeat(128)).is_err());
    }

    #[test]
    fn crea_la_cartella_vuota() {
        let d = tempfile::tempdir().unwrap();
        let c = crea(d.path(), " nuovo ").unwrap();
        assert_eq!(c, d.path().join("nuovo"));
        assert!(c.is_dir());
        assert_eq!(std::fs::read_dir(&c).unwrap().count(), 0, "solo la cartella vuota");
    }

    #[test]
    fn non_tocca_quello_che_esiste() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("c'è")).unwrap();
        std::fs::write(d.path().join("c'è/dentro.txt"), "resta").unwrap();
        let e = crea(d.path(), "c'è").unwrap_err();
        assert!(e.contains("C'è già"), "{e}");
        assert_eq!(std::fs::read_to_string(d.path().join("c'è/dentro.txt")).unwrap(), "resta");
        std::fs::write(d.path().join("file"), "x").unwrap();
        assert!(crea(d.path(), "file").unwrap_err().contains("C'è già"));
    }

    #[test]
    fn radice_mancante_o_nome_cattivo() {
        let d = tempfile::tempdir().unwrap();
        let manca = d.path().join("manca");
        assert!(crea(&manca, "x").unwrap_err().contains("non esiste"));
        assert!(!manca.exists(), "la radice non si crea");
        assert!(crea(d.path(), "../fuori").is_err());
        assert!(!d.path().parent().unwrap().join("fuori").exists());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn non_segue_un_collegamento_esistente() {
        let d = tempfile::tempdir().unwrap();
        let altrove = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(altrove.path(), d.path().join("link")).unwrap();
        assert!(crea(d.path(), "link").unwrap_err().contains("C'è già"));
    }
}
