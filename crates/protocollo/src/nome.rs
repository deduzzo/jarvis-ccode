//! Il nome dell'app e il passaggio dal nome vecchio («Regia») a JCCode.

use std::path::Path;

pub const NOME: &str = "JCCode";
const VECCHIO: &str = "Regia";

/// Sposta dati e diari dalle cartelle col nome vecchio a quelle nuove, una volta sola: solo se le
/// nuove non ci sono ancora. Va chiamata prima di aprire qualunque file dei dati.
pub fn migra(casa: &Path) {
    for base in ["Library/Application Support", "Library/Logs"] {
        let (vecchia, nuova) = (casa.join(base).join(VECCHIO), casa.join(base).join(NOME));
        if vecchia.is_dir() && !nuova.exists() {
            let _ = std::fs::rename(&vecchia, &nuova);
        }
    }
    // La cache degli aggiornamenti vecchi non serve più.
    let _ = std::fs::remove_dir_all(casa.join("Library/Caches").join(VECCHIO));
}

/// `migra` sulla casa dell'utente, se i dati non sono stati spostati altrove per le prove.
pub fn migra_se_serve() {
    if std::env::var_os("REGIA_DATI").is_some() {
        return;
    }
    if let Some(casa) = std::env::var_os("HOME") {
        migra(Path::new(&casa));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn i_dati_vecchi_passano_al_nome_nuovo_una_volta() {
        let d = tempfile::tempdir().unwrap();
        let vecchia = d.path().join("Library/Application Support/Regia");
        std::fs::create_dir_all(vecchia.join("sessioni")).unwrap();
        std::fs::write(vecchia.join("stato.json"), "{}").unwrap();
        super::migra(d.path());
        let nuova = d.path().join("Library/Application Support/JCCode");
        assert!(nuova.join("stato.json").is_file() && nuova.join("sessioni").is_dir());
        assert!(!vecchia.exists());
        // Se le nuove ci sono già, le vecchie non le toccano.
        std::fs::create_dir_all(&vecchia).unwrap();
        std::fs::write(vecchia.join("stato.json"), "vecchio").unwrap();
        super::migra(d.path());
        assert_eq!(std::fs::read_to_string(nuova.join("stato.json")).unwrap(), "{}");
    }
}
