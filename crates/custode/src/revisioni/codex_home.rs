//! Solo il custode legge e aggiorna l'auth.json dell'utente. Tutti i file
//! nella cartella della revisione sono da considerare non fidati al ritorno.

use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;
use sistema::file::apri_senza_collegamenti;

const LIMITE: u64 = 1024 * 1024;

pub(super) struct CodexHome {
    privata: PathBuf,
    vera: PathBuf,
    originale: Option<Vec<u8>>,
}

pub(super) fn privata(lavoro: &Path) -> PathBuf {
    lavoro.join("codex")
}

fn leggi(cartella: &Path) -> io::Result<(Vec<u8>, Permissions)> {
    let file = apri_senza_collegamenti(&cartella.join("auth.json"))?;
    let permessi = file.metadata()?.permissions();
    let mut dati = Vec::new();
    file.take(LIMITE + 1).read_to_end(&mut dati)?;
    if dati.len() as u64 > LIMITE {
        return Err(io::Error::other("auth.json supera 1 MiB"));
    }
    Ok((dati, permessi))
}

impl CodexHome {
    pub fn prepara(vera: &Path, lavoro: &Path) -> io::Result<Self> {
        let originale = match leggi(vera) {
            Ok((dati, _)) => Some(dati),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let privata = privata(lavoro);
        fs::create_dir(&privata)?;
        if let Some(dati) = &originale {
            let mut opzioni = File::options();
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opzioni.mode(0o600);
            }
            opzioni.write(true).create_new(true).open(privata.join("auth.json"))?.write_all(dati)?;
        }
        let config = format!("model = \"{}\"\nmodel_reasoning_effort = \"high\"\nsandbox_mode = \"read-only\"\n", super::MODELLO_CODEX);
        fs::write(privata.join("config.toml"), config)?;
        Ok(Self { privata, vera: vera.to_owned(), originale })
    }

    /// Una copia mancante, manomessa o non più attuale si scarta senza
    /// perdere il rapporto. Nei diari non finiscono mai dati di accesso.
    pub fn aggiorna(&self) {
        let Some(prima) = &self.originale else { return };
        let Ok((dopo, _)) = leggi(&self.privata) else { return };
        if prima == &dopo || !rinnovo_valido(prima, &dopo) {
            return;
        }
        // Due revisioni di progetti diversi possono finire insieme.
        static RINNOVO: Mutex<()> = Mutex::new(());
        let _guardia = RINNOVO.lock().unwrap_or_else(|e| e.into_inner());
        let Ok((attuale, permessi)) = leggi(&self.vera) else { return };
        if &attuale == prima && sostituisci(&self.vera, &dopo, permessi).is_err() {
            protocollo::diario::scrivi("WARN", "revisione: impossibile salvare il rinnovo di Codex");
        }
    }
}

/// Il formato di Codex varia con la versione e il tipo di accesso.
/// Ammettiamo solo chiavi già presenti, anche dentro `tokens`.
fn rinnovo_valido(prima: &[u8], dopo: &[u8]) -> bool {
    fn compatibile(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Object(a), Value::Object(b)) => !b.is_empty() && b.iter().all(|(k, v)| a.get(k).is_some_and(|vecchio| compatibile(vecchio, v))),
            (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| compatibile(x, y)),
            (_, Value::Array(_) | Value::Object(_)) => false,
            (Value::Array(_) | Value::Object(_), _) => false,
            _ => true,
        }
    }
    let (Ok(a), Ok(b)) = (serde_json::from_slice::<Value>(prima), serde_json::from_slice::<Value>(dopo)) else {
        return false;
    };
    b.is_object() && compatibile(&a, &b)
}

fn sostituisci(vera: &Path, dati: &[u8], permessi: Permissions) -> io::Result<()> {
    let auth = vera.join("auth.json");
    let mut tmp = tempfile::NamedTempFile::new_in(vera)?;
    tmp.write_all(dati)?;
    tmp.as_file().set_permissions(permessi)?;
    tmp.as_file().sync_all()?;
    #[cfg(unix)]
    tmp.persist(auth).map_err(|e| e.error)?;
    #[cfg(windows)]
    sistema::file::sostituisci_con_permessi(&auth, &tmp.into_temp_path())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const PRIMA: &str = r#"{"tokens":{"access_token":"prima"},"last_refresh":"2026-01-01T00:00:00Z"}"#;
    const DOPO: &str = r#"{"tokens":{"access_token":"dopo"}}"#;

    fn cartelle() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        let base = d.path().canonicalize().unwrap();
        #[cfg(windows)]
        let base = d.path();
        let vera = base.join("utente");
        let lavoro = base.join("lavoro");
        fs::create_dir(&vera).unwrap();
        fs::create_dir(&lavoro).unwrap();
        (d, vera, lavoro)
    }

    #[test]
    fn solo_auth_e_configurazione_minima() {
        let (_d, vera, lavoro) = cartelle();
        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        fs::write(vera.join("config.toml"), "notify = ['prova']\n[mcp_servers.esempio]\ncommand = 'prova'\n[profiles.x]").unwrap();
        fs::write(vera.join("hooks.json"), "{}").unwrap();
        fs::create_dir(vera.join("sessions")).unwrap();

        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        assert_eq!(home.privata.parent(), Some(lavoro.as_path()));
        assert_eq!(fs::read_dir(&home.privata).unwrap().count(), 2);
        let auth = home.privata.join("auth.json");
        assert_eq!(fs::read_to_string(&auth).unwrap(), PRIMA);
        #[cfg(unix)]
        assert_eq!(sistema::file::bit(&auth), 0o600);
        let config = fs::read_to_string(home.privata.join("config.toml")).unwrap();
        assert!(config.contains(super::super::MODELLO_CODEX));
        assert!(config.contains("high") && config.contains("read-only"));
        for vietata in ["notify", "mcp", "command", "profiles", "hooks"] {
            assert!(!config.contains(vietata));
        }
    }

    #[test]
    fn rinnova_solo_auth_atomicamente_con_gli_stessi_permessi() {
        let (_d, vera, lavoro) = cartelle();
        let auth = vera.join("auth.json");
        fs::write(&auth, PRIMA).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&auth, fs::Permissions::from_mode(0o640)).unwrap();
        }
        let vecchio = fs::File::open(&auth).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        fs::write(home.privata.join("auth.json"), DOPO).unwrap();
        fs::write(home.privata.join("config.toml"), "modifica").unwrap();
        fs::write(home.privata.join("altro"), "modifica").unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(&auth).unwrap(), DOPO);
        assert_eq!(std::io::read_to_string(vecchio).unwrap(), PRIMA);
        #[cfg(unix)]
        assert_eq!(sistema::file::bit(&auth), 0o640);
        assert_eq!(fs::read_dir(&vera).unwrap().count(), 1);
    }

    #[test]
    fn senza_originale_non_crea_nulla() {
        let (_d, vera, lavoro) = cartelle();
        fs::remove_dir(&vera).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        assert!(!home.privata.join("auth.json").exists());
        fs::write(home.privata.join("auth.json"), DOPO).unwrap();
        home.aggiorna();
        assert!(!vera.exists());
    }

    #[test]
    fn scarta_auth_non_valido_o_con_chiavi_nuove() {
        for nuovo in ["{", "null", "[]", "{}", r#"{"tokens":{"access_token":"dopo"},"nuova":1}"#, r#"{"tokens":{"altra":1}}"#] {
            let (_d, vera, lavoro) = cartelle();
            fs::write(vera.join("auth.json"), PRIMA).unwrap();
            let home = CodexHome::prepara(&vera, &lavoro).unwrap();
            fs::write(home.privata.join("auth.json"), nuovo).unwrap();
            home.aggiorna();
            assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA, "{nuovo}");
        }
    }

    #[test]
    fn non_sovrascrive_un_altro_rinnovo() {
        let (_d, vera, lavoro) = cartelle();
        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        fs::write(home.privata.join("auth.json"), DOPO).unwrap();
        let altro = r#"{"tokens":{"access_token":"altro"}}"#;
        fs::write(vera.join("auth.json"), altro).unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), altro);
    }

    #[test]
    fn rifiuta_file_troppo_grandi_in_entrambi_i_sensi() {
        let (_d, vera, lavoro) = cartelle();
        let grande = format!("{DOPO}{}", " ".repeat(1 << 20));
        fs::write(vera.join("auth.json"), &grande).unwrap();
        assert!(CodexHome::prepara(&vera, &lavoro).is_err());
        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        fs::write(home.privata.join("auth.json"), grande).unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA);
    }

    #[test]
    fn rifiuta_collegamenti_fisici() {
        let (_d, vera, lavoro) = cartelle();
        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        fs::hard_link(vera.join("auth.json"), vera.join("copia")).unwrap();
        assert!(CodexHome::prepara(&vera, &lavoro).is_err());
        fs::remove_file(vera.join("copia")).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        let copia = home.privata.join("auth.json");
        fs::write(&copia, DOPO).unwrap();
        fs::hard_link(&copia, lavoro.join("altro")).unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA);
    }

    #[cfg(unix)]
    #[test]
    fn rifiuta_collegamenti_al_file_e_alla_cartella() {
        use std::os::unix::fs::symlink;
        let (_d, vera, lavoro) = cartelle();
        fs::write(vera.join("altro"), DOPO).unwrap();
        symlink(vera.join("altro"), vera.join("auth.json")).unwrap();
        assert!(CodexHome::prepara(&vera, &lavoro).is_err());
        fs::remove_file(vera.join("auth.json")).unwrap();
        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        symlink(&vera, lavoro.join("link")).unwrap();
        assert!(CodexHome::prepara(&lavoro.join("link"), &lavoro).is_err());

        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        let auth = home.privata.join("auth.json");
        fs::remove_file(&auth).unwrap();
        symlink(vera.join("altro"), &auth).unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA);
        fs::remove_dir_all(&home.privata).unwrap();
        fs::create_dir(lavoro.join("altra")).unwrap();
        fs::write(lavoro.join("altra/auth.json"), DOPO).unwrap();
        symlink(lavoro.join("altra"), &home.privata).unwrap();
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA);
    }

    #[cfg(windows)]
    #[test]
    fn rifiuta_giunzioni() {
        let (_d, vera, lavoro) = cartelle();
        let giunzione = |link: &Path, destinazione: &Path| {
            let esito = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/J"]).arg(link).arg(destinazione).status().unwrap();
            assert!(esito.success());
        };
        let link = lavoro.join("giunzione");
        giunzione(&link, &vera);
        assert!(CodexHome::prepara(&link, &lavoro).is_err());

        fs::write(vera.join("auth.json"), PRIMA).unwrap();
        let home = CodexHome::prepara(&vera, &lavoro).unwrap();
        let altra = lavoro.join("altra");
        fs::rename(&home.privata, &altra).unwrap();
        fs::write(altra.join("auth.json"), DOPO).unwrap();
        giunzione(&home.privata, &altra);
        home.aggiorna();
        assert_eq!(fs::read_to_string(vera.join("auth.json")).unwrap(), PRIMA);
    }
}
