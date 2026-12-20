//! Permessi dei file. Su macOS e Linux sono i bit Unix; su Windows le cartelle di Jarvis CCode
//! (`%APPDATA%`, `%LOCALAPPDATA%`) sono già leggibili solo dall'utente, e queste funzioni non
//! cambiano niente.

use std::io;
use std::path::Path;

/// Il file si legge e si scrive solo dall'utente (`0600`).
pub fn solo_utente(p: &Path) -> io::Result<()> {
    modo(p, 0o600)
}

/// La cartella è solo dell'utente (`0700`).
pub fn cartella_solo_utente(p: &Path) -> io::Result<()> {
    modo(p, 0o700)
}

/// Il file si può eseguire (`0755`).
pub fn eseguibile(p: &Path) -> io::Result<()> {
    modo(p, 0o755)
}

/// Il file è un eseguibile? Su Windows basta che sia un file.
pub fn e_eseguibile(p: &Path) -> bool {
    let Ok(m) = std::fs::metadata(p) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    m.is_file()
}

/// I bit dei permessi, dove esistono (su Windows 0).
pub fn bit(p: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).map(|m| m.permissions().mode() & 0o777).unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        0
    }
}

#[cfg(unix)]
fn modo(p: &Path, m: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m))
}

#[cfg(not(unix))]
fn modo(_p: &Path, _m: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn permessi() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, "x").unwrap();
        super::solo_utente(&f).unwrap();
        assert_eq!(super::bit(&f), 0o600);
        assert!(!super::e_eseguibile(&f));
        super::eseguibile(&f).unwrap();
        assert!(super::e_eseguibile(&f));
    }
}
