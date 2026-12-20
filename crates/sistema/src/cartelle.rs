//! Le cartelle di Jarvis CCode, secondo le regole di ogni sistema.
//!
//! | | macOS | Linux | Windows |
//! | --- | --- | --- | --- |
//! | dati | `~/Library/Application Support` | `~/.local/share` | `%APPDATA%` |
//! | diari | `~/Library/Logs` | `~/.local/state` | `%LOCALAPPDATA%` (sottocartella `diari`) |
//! | cache | `~/Library/Caches` | `~/.cache` | `%LOCALAPPDATA%` (sottocartella `cache`) |
//!
//! Le funzioni partono dalla casa che ricevono, così le prove usano una cartella temporanea.

use std::path::{Path, PathBuf};

/// Il nome delle cartelle di dati, diari e cache.
pub const NOME: &str = "jarvis-ccode";

/// La casa dell'utente: `HOME`, o su Windows `USERPROFILE`.
pub fn casa() -> PathBuf {
    let v = std::env::var_os("HOME").or_else(|| if cfg!(windows) { std::env::var_os("USERPROFILE") } else { None });
    v.map(PathBuf::from).unwrap_or_default()
}

/// La cartella dei dati: sessioni, stato, impostazioni.
pub fn dati(casa: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        casa.join("Library/Application Support").join(NOME)
    } else if cfg!(windows) {
        casa.join("AppData").join("Roaming").join(NOME)
    } else {
        casa.join(".local/share").join(NOME)
    }
}

/// La cartella dei diari (i log).
pub fn diari(casa: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        casa.join("Library/Logs").join(NOME)
    } else if cfg!(windows) {
        casa.join("AppData").join("Local").join(NOME).join("diari")
    } else {
        casa.join(".local/state").join(NOME)
    }
}

/// La cartella della cache (per esempio gli aggiornamenti scaricati).
pub fn cache(casa: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        casa.join("Library/Caches").join(NOME)
    } else if cfg!(windows) {
        casa.join("AppData").join("Local").join(NOME).join("cache")
    } else {
        casa.join(".cache").join(NOME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartelle_distinte_e_dentro_la_casa() {
        let c = Path::new("/casa");
        let (d, l, k) = (dati(c), diari(c), cache(c));
        assert!(d.starts_with(c) && l.starts_with(c) && k.starts_with(c));
        assert!(d != l && l != k && d != k);
        assert!(d.ends_with(NOME));
        #[cfg(target_os = "macos")]
        assert_eq!(d, Path::new("/casa/Library/Application Support/jarvis-ccode"));
    }
}
