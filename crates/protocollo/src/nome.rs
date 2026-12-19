//! Il nome dell'app e il passaggio dai nomi vecchi («Regia», «JCCode») a Jarvis CCode.

use std::path::Path;

/// Il nome delle cartelle di dati, diari e cache.
pub const NOME: &str = "jarvis-ccode";
/// I nomi di prima, dal più recente: si sposta il primo che c'è.
const VECCHI: [&str; 2] = ["JCCode", "Regia"];

/// Sposta dati e diari dalle cartelle col nome vecchio a quelle nuove, una volta sola: solo se le
/// nuove non ci sono ancora. Va chiamata prima di aprire qualunque file dei dati.
pub fn migra(casa: &Path) {
    for base in ["Library/Application Support", "Library/Logs"] {
        let nuova = casa.join(base).join(NOME);
        if nuova.exists() {
            continue;
        }
        if let Some(vecchia) = VECCHI.iter().map(|v| casa.join(base).join(v)).find(|v| v.is_dir()) {
            let _ = std::fs::rename(&vecchia, &nuova);
        }
    }
    // La cache degli aggiornamenti vecchi non serve più.
    for v in VECCHI {
        let _ = std::fs::remove_dir_all(casa.join("Library/Caches").join(v));
    }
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
        let nuova = d.path().join("Library/Application Support/jarvis-ccode");
        assert!(nuova.join("stato.json").is_file() && nuova.join("sessioni").is_dir());
        assert!(!vecchia.exists());
        // Se le nuove ci sono già, le vecchie non le toccano.
        std::fs::create_dir_all(&vecchia).unwrap();
        std::fs::write(vecchia.join("stato.json"), "vecchio").unwrap();
        super::migra(d.path());
        assert_eq!(std::fs::read_to_string(nuova.join("stato.json")).unwrap(), "{}");
    }
}
