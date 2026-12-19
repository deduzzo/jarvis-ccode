//! Impostazioni di Claude Code per una sessione: solo hook che osservano.

use std::io;
use std::path::{Path, PathBuf};

/// Eventi che Jarvis CCode ascolta. Gli hook osservano; solo `regia attendi` (permessi e domande) può
/// stampare una decisione, e soltanto quella data dall'utente in Jarvis CCode.
pub const EVENTI: [&str; 11] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
];

/// Racchiude un percorso tra apici singoli per la shell.
fn tra_apici(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "'\\''"))
}

/// Scrive `dir/impostazioni.json` con gli hook che chiamano `regia segnale`; ne restituisce il percorso.
/// Oltre la scadenza delle richieste (60 s), perché l'hook finisca da solo e mai ucciso a metà.
pub const ATTESA_HOOK_S: u64 = 70;

pub fn scrivi_impostazioni(dir: &Path, regia: &Path) -> io::Result<PathBuf> {
    scrivi_impostazioni_con(dir, regia, &["mcp__regia__mostra_mockup", "mcp__regia__chiedi_a_sessione", "mcp__regia__rispondi_a_sessione"])
}

/// Come `scrivi_impostazioni`, con gli strumenti consentiti senza chiedere.
pub fn scrivi_impostazioni_con(dir: &Path, regia: &Path, consentiti: &[&str]) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let comando = format!("{} segnale", tra_apici(regia));
    let attendi = format!("{} attendi", tra_apici(regia));
    let mut hooks = serde_json::Map::new();
    for ev in EVENTI {
        let mut voci = vec![serde_json::json!({ "hooks": [{ "type": "command", "command": comando, "timeout": 5 }] })];
        // Permessi e domande aspettano anche la risposta da Jarvis CCode (al più 60 s, poi decide il terminale).
        let aspetta = serde_json::json!({ "type": "command", "command": attendi, "timeout": ATTESA_HOOK_S });
        match ev {
            "PermissionRequest" => voci.push(serde_json::json!({ "hooks": [aspetta] })),
            "PreToolUse" => voci.push(serde_json::json!({ "matcher": "AskUserQuestion", "hooks": [aspetta] })),
            _ => {}
        }
        hooks.insert(ev.to_string(), serde_json::Value::Array(voci));
    }
    let v = serde_json::json!({ "hooks": hooks, "permissions": { "allow": consentiti } });
    let f = dir.join("impostazioni.json");
    let tmp = dir.join(format!("impostazioni.json.{}.nuovo", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(&v)?)?;
    std::fs::rename(&tmp, &f)?;
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eventi_dei_sottoagenti() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        for ev in ["SubagentStart", "SubagentStop"] {
            assert!(v["hooks"][ev].is_array(), "manca {ev}");
        }
    }

    #[test]
    fn permessi_e_domande_aspettano_regia() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let p = &v["hooks"]["PermissionRequest"];
        assert!(p.to_string().contains("regia' attendi") && p.to_string().contains("regia' segnale"));
        let q = v["hooks"]["PreToolUse"].as_array().unwrap();
        let a = q.iter().find(|x| x.to_string().contains("attendi")).unwrap();
        assert_eq!(a["matcher"], "AskUserQuestion");
        assert_eq!(a["hooks"][0]["timeout"], 70);
        assert!(!v["hooks"]["Stop"].to_string().contains("attendi"));
    }

    /// Lo strumento del mockup non chiede permesso: mostrare una pagina locale non fa nulla da
    /// sé, la decisione resta dell'utente nel pannello.
    #[test]
    fn mockup_senza_permesso() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!(v["permissions"]["allow"], serde_json::json!(["mcp__regia__mostra_mockup", "mcp__regia__chiedi_a_sessione", "mcp__regia__rispondi_a_sessione"]));
    }

    #[test]
    fn apici_nel_percorso() {
        assert_eq!(tra_apici(Path::new("/a b/it's/regia")), "'/a b/it'\\''s/regia'");
    }
}
