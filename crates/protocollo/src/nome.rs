//! Il nome dell'app e il passaggio dai nomi vecchi («Regia», «JCCode») a Jarvis CCode.

#[cfg(target_os = "macos")]
use std::path::Path;

/// Il nome delle cartelle di dati, diari e cache.
pub const NOME: &str = sistema::cartelle::NOME;
/// I nomi di prima, dal più recente: si sposta il primo che c'è. Solo sul Mac: le versioni con
/// i nomi vecchi esistevano solo lì.
#[cfg(target_os = "macos")]
const VECCHI: [&str; 2] = ["JCCode", "Regia"];

/// Sposta dati e diari dalle cartelle col nome vecchio a quelle nuove, una volta sola: solo se le
/// nuove non ci sono ancora. Va chiamata prima di aprire qualunque file dei dati.
#[cfg(target_os = "macos")]
pub fn migra(casa: &Path) {
    // Un custode vivo con un nome vecchio usa ancora quei dati: si aspetta che si fermi.
    let vivo = VECCHI.iter().any(|v| {
        sistema::ipc::collega(&casa.join("Library/Application Support").join(v).join("custode.sock")).is_ok()
    });
    if vivo {
        return;
    }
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

/// `migra` sulla casa dell'utente, se i dati non sono stati spostati altrove per le prove. Solo
/// la finestra la chiama: il custode riceve sempre la sua cartella con `--dati`.
pub fn migra_se_serve() {
    if std::env::var_os("REGIA_DATI").is_some() {
        return;
    }
    #[cfg(target_os = "macos")]
    migra(&sistema::cartelle::casa());
}

#[cfg(all(test, target_os = "macos"))]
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

    /// Con un custode vivo nella cartella vecchia non si sposta niente: gli si toglierebbero i
    /// dati sotto i piedi.
    #[test]
    fn con_un_custode_vivo_non_si_sposta_niente() {
        // Corto: un socket Unix non accetta percorsi lunghi.
        let d = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let vecchia = d.path().join("Library/Application Support/Regia");
        std::fs::create_dir_all(&vecchia).unwrap();
        let _vivo = std::os::unix::net::UnixListener::bind(vecchia.join("custode.sock")).unwrap();
        super::migra(d.path());
        assert!(vecchia.is_dir());
        assert!(!d.path().join("Library/Application Support/jarvis-ccode").exists());
    }
}
