//! Il custode usa il servizio del profilo standard. La sessione riceve solo
//! claudeAiOauth, mai le altre sezioni della voce (per esempio i server MCP).
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

const SERVIZIO: &str = "Claude Code-credentials";
const LIMITE: u64 = 64 * 1024;

pub(super) struct Accesso {
    security: PathBuf,
    utente: String,
    originale: Value,
    pub(super) file: PathBuf,
}

fn leggi(security: &Path, utente: &str) -> Option<Value> {
    let o = Command::new(security).env_clear()
        .args(["find-generic-password", "-a", utente, "-s", SERVIZIO, "-w"])
        .stderr(Stdio::null()).output().ok()?;
    if !o.status.success() || o.stdout.len() as u64 > LIMITE {
        return None;
    }
    serde_json::from_slice(&o.stdout).ok()
}

// Un formato futuro può ancora servire in lettura. Per riscrivere il
// portachiavi richiediamo lo stesso tipo e la stessa versione dell'originale.
fn compatibile(prima: &Value, dopo: &Value) -> bool {
    fn parti(v: &Value) -> Option<(&str, &str)> {
        v.as_str()?.strip_prefix("sk-ant-")?.split_once('-')
    }
    let Some((tipo, _)) = parti(prima) else { return false };
    let Some((nuovo, dati)) = parti(dopo) else { return false };
    !tipo.is_empty() && nuovo == tipo && dati.len() >= 32
        && dati.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl Accesso {
    pub(super) fn prepara(privata: &Path, security: &Path) -> io::Result<Option<Self>> {
        // L'account viene dal sistema, mai dal progetto o dall'ambiente della PTY.
        let id = Command::new("/usr/bin/id").env_clear().arg("-un").output()?;
        let utente = String::from_utf8_lossy(&id.stdout).trim().to_owned();
        if !id.status.success() || utente.is_empty() || !utente.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
            return Ok(None);
        }
        let Some(originale) = leggi(security, &utente) else { return Ok(None) };
        let oauth = &originale["claudeAiOauth"];
        if !oauth["accessToken"].as_str().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())) {
            return Ok(None);
        }
        let file = privata.join(".credentials.json");
        let mut copia = std::fs::File::options().write(true).create_new(true).mode(0o600).open(&file)?;
        copia.write_all(json!({"claudeAiOauth": oauth}).to_string().as_bytes())?;
        Ok(Some(Self { security: security.into(), utente, originale, file }))
    }

    fn rinnovo(&self) -> Option<Value> {
        let file = sistema::file::apri_senza_collegamenti(&self.file).ok()?;
        let mut dati = Vec::new();
        file.take(LIMITE + 1).read_to_end(&mut dati).ok()?;
        if dati.len() as u64 > LIMITE {
            return None;
        }
        let copia: Value = serde_json::from_slice(&dati).ok()?;
        let prima = &self.originale["claudeAiOauth"];
        let dopo = &copia["claudeAiOauth"];
        let scadenza = dopo["expiresAt"].as_i64()?;
        if !compatibile(&prima["accessToken"], &dopo["accessToken"])
            || !compatibile(&prima["refreshToken"], &dopo["refreshToken"])
            || prima["accessToken"] == dopo["accessToken"]
            || scadenza <= prima["expiresAt"].as_i64()? || scadenza <= crate::decisioni::adesso() as i64 * 1000
        {
            return None;
        }
        // L'input della PTY è non fidato. Controlli locali, senza inviare
        // token al fornitore. Nessun altro campo può cambiare.
        let mut nuova = self.originale.clone();
        for campo in ["accessToken", "refreshToken", "expiresAt"] {
            nuova["claudeAiOauth"][campo] = dopo[campo].clone();
        }
        (copia == json!({"claudeAiOauth": nuova["claudeAiOauth"]})).then_some(nuova)
    }

    fn salva(&self, nuova: &Value) -> io::Result<()> {
        // Niente segreti negli argomenti o nell'ambiente. -X accetta solo
        // esadecimale, così neanche virgolette o a capo diventano comandi.
        use std::fmt::Write as _;
        let mut riga = format!("add-generic-password -U -a \"{}\" -s \"{SERVIZIO}\" -X ", self.utente);
        for b in nuova.to_string().bytes() {
            write!(riga, "{b:02x}").unwrap();
        }
        riga.push('\n');
        // security -i spezza le righe lunghe. Non rischiare di troncare la voce.
        if riga.len() >= 4096 {
            return Err(io::Error::other("voce troppo lunga per security -i"));
        }
        let mut figlio = Command::new(&self.security).env_clear().arg("-i")
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        let scrittura = figlio.stdin.take().unwrap().write_all(riga.as_bytes());
        let esito = figlio.wait()?;
        scrittura?;
        if !esito.success() || leggi(&self.security, &self.utente).as_ref() != Some(nuova) {
            return Err(io::Error::other("rinnovo non salvato"));
        }
        Ok(())
    }
}

impl Drop for Accesso {
    fn drop(&mut self) {
        let Some(nuova) = self.rinnovo() else { return };
        // Due sessioni possono terminare insieme. Rispettare anche un login,
        // un logout o un rinnovo già effettuati fuori da Jarvis.
        static RINNOVO: Mutex<()> = Mutex::new(());
        let _guardia = RINNOVO.lock().unwrap_or_else(|e| e.into_inner());
        if leggi(&self.security, &self.utente).as_ref() == Some(&self.originale)
            && self.salva(&nuova).is_err()
        {
            protocollo::diario::scrivi("WARN", "Impossibile salvare il rinnovo di Claude nel portachiavi");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn voce() -> Value {
        json!({
            "claudeAiOauth": {
                "accessToken": format!("sk-ant-prova1-{}", "a".repeat(32)),
                "refreshToken": format!("sk-ant-prova2-{}", "b".repeat(32)),
                "expiresAt": 1,
                "scopes": ["user:inference"],
                "subscriptionType": "max"
            },
            "mcpOAuth": {"altro": "privato"}
        })
    }

    fn rinnovo() -> Value {
        let mut v = voce();
        v.as_object_mut().unwrap().remove("mcpOAuth");
        let oauth = &mut v["claudeAiOauth"];
        oauth["expiresAt"] = ((crate::decisioni::adesso() + 3600) * 1000).into();
        oauth["accessToken"] = format!("sk-ant-prova1-{}", "c".repeat(32)).into();
        oauth["refreshToken"] = format!("sk-ant-prova2-{}", "d".repeat(32)).into();
        v
    }

    // Il simulatore accetta solo il servizio previsto e la scrittura da stdin.
    fn simulatore(base: &Path) -> PathBuf {
        let security = base.join("security");
        fs::write(&security, r#"#!/bin/sh
cd "${0%/*}" || exit 1
if [ "$#" = 6 ] && [ "$1" = find-generic-password ] && [ "$2" = -a ] &&
   [ "$3" = "$(/usr/bin/id -un)" ] && [ "$4" = -s ] &&
   [ "$5" = "Claude Code-credentials" ] && [ "$6" = -w ]; then
    exec /bin/cat voce
fi
[ "$#" = 1 ] && [ "$1" = -i ] || exit 1
IFS= read -r riga || exit 1
prefisso="add-generic-password -U -a \"$(/usr/bin/id -un)\" -s \"Claude Code-credentials\" -X "
dati=${riga#"$prefisso"}
[ "$riga" != "$dati" ] && [ -n "$dati" ] || exit 1
printf '%s' "$dati" | /usr/bin/xxd -r -p > voce
"#).unwrap();
        sistema::file::eseguibile(&security).unwrap();
        fs::write(base.join("voce"), voce().to_string()).unwrap();
        security
    }

    #[test]
    fn solo_oauth_in_lettura_e_rinnovo_senza_perdere_le_altre_voci() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let security = simulatore(&base);
        let accesso = Accesso::prepara(&base, &security).unwrap().unwrap();
        let file = base.join(".credentials.json");
        assert_eq!(sistema::file::bit(&file), 0o600);
        let copia: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert!(copia == json!({"claudeAiOauth": voce()["claudeAiOauth"]}));
        let mut nuovo = rinnovo();
        fs::write(&file, nuovo.to_string()).unwrap();
        drop(accesso);
        nuovo["mcpOAuth"] = voce()["mcpOAuth"].clone();
        let salvata: Value = serde_json::from_slice(&fs::read(base.join("voce")).unwrap()).unwrap();
        assert!(salvata == nuovo);
    }

    #[test]
    fn niente_scritture_per_rinnovi_non_validi_o_in_conflitto() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let security = simulatore(&base);
        let originale = base.join("voce");
        let file = base.join(".credentials.json");
        for (campo, valore) in [
            ("accessToken", json!("")), ("refreshToken", Value::Null),
            ("accessToken", json!("valore-arbitrario")), ("refreshToken", json!("altro")),
            ("accessToken", json!("a\nb")), ("expiresAt", json!(u64::MAX)),
            ("accessToken", voce()["claudeAiOauth"]["accessToken"].clone()), ("expiresAt", json!(2)),
            ("refreshToken", rinnovo()["claudeAiOauth"]["accessToken"].clone()),
            ("scopes", json!(["altro"])), ("aggiunta", json!(true)),
        ] {
            let accesso = Accesso::prepara(&base, &security).unwrap().unwrap();
            let mut nuovo = rinnovo();
            nuovo["claudeAiOauth"][campo] = valore;
            fs::write(&file, nuovo.to_string()).unwrap();
            drop(accesso);
            assert!(serde_json::from_slice::<Value>(&fs::read(&originale).unwrap()).unwrap() == voce());
            fs::remove_file(&file).unwrap();
        }
        let accesso = Accesso::prepara(&base, &security).unwrap().unwrap();
        fs::write(&file, rinnovo().to_string()).unwrap();
        fs::write(&originale, "{}").unwrap();
        drop(accesso);
        assert!(fs::read_to_string(&originale).unwrap() == "{}");
    }

    #[test]
    fn una_voce_troppo_lunga_non_viene_troncata() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let security = simulatore(&base);
        let originale = base.join("voce");
        let mut grande = voce();
        grande["mcpOAuth"]["altro"] = "x".repeat(4096).into();
        fs::write(&originale, grande.to_string()).unwrap();
        let accesso = Accesso::prepara(&base, &security).unwrap().unwrap();
        fs::write(&accesso.file, rinnovo().to_string()).unwrap();
        drop(accesso);
        assert!(serde_json::from_slice::<Value>(&fs::read(&originale).unwrap()).unwrap() == grande);
    }

    #[test]
    fn voce_assente_o_malformata_e_file_sostituito() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let security = simulatore(&base);
        let originale = base.join("voce");
        let file = base.join(".credentials.json");
        let accesso = Accesso::prepara(&base, &security).unwrap().unwrap();
        fs::remove_file(&file).unwrap();
        fs::write(base.join("altro"), rinnovo().to_string()).unwrap();
        std::os::unix::fs::symlink(base.join("altro"), &file).unwrap();
        drop(accesso);
        assert!(serde_json::from_slice::<Value>(&fs::read(&originale).unwrap()).unwrap() == voce());
        fs::remove_file(&file).unwrap();
        for testo in ["{", "{}", r#"{"claudeAiOauth":{}}"#] {
            fs::write(&originale, testo).unwrap();
            assert!(Accesso::prepara(&base, &security).unwrap().is_none());
        }
        fs::remove_file(originale).unwrap();
        assert!(Accesso::prepara(&base, &security).unwrap().is_none());
        assert!(!file.exists());
    }
}
