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

/// Gli eventi che anche Codex manda, con lo stesso JSON di Claude Code.
pub const EVENTI_CODEX: [&str; 9] =
    ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Stop", "SessionEnd", "SubagentStart", "SubagentStop"];

/// Gli hook di Jarvis CCode per Codex, come argomenti `-c hooks.<Evento>=[…]` (TOML in linea):
/// valgono solo per quella sessione, la configurazione di Codex non cambia.
pub fn argomenti_codex(regia: &Path) -> Vec<String> {
    let s = |x: &str| serde_json::Value::String(x.to_string()).to_string();
    let segnale = s(&format!("{} segnale", tra_apici(regia)));
    let attendi = s(&format!("{} attendi", tra_apici(regia)));
    let mut v = Vec::new();
    for ev in EVENTI_CODEX {
        // Codex concede a SessionEnd al più 3 s.
        let t = if ev == "SessionEnd" { 3 } else { 5 };
        let mut voci = vec![format!("{{hooks=[{{type=\"command\",command={segnale},timeout={t}}}]}}")];
        if ev == "PermissionRequest" {
            voci.push(format!("{{hooks=[{{type=\"command\",command={attendi},timeout={ATTESA_HOOK_S}}}]}}"));
        }
        v.push("-c".into());
        v.push(format!("hooks.{ev}=[{}]", voci.join(",")));
    }
    v
}

/// Il progetto potrebbe avere configurazione di Codex sua: con `--dangerously-bypass-hook-trust`
/// i suoi hook partirebbero senza la fiducia dell'utente. Si risale dalla cartella fino alla
/// radice (Codex legge `.codex` anche nelle cartelle sopra): una qualsiasi `.codex` che non sia
/// quella dell'utente, o una cartella illeggibile, e Jarvis CCode non salta la fiducia.
pub fn progetto_con_hook_codex(cartella: &Path) -> bool {
    let personale = std::fs::canonicalize(sistema::cartelle::casa().join(".codex")).ok();
    let Ok(cartella) = std::fs::canonicalize(cartella) else { return true };
    for d in cartella.ancestors() {
        let c = d.join(".codex");
        match std::fs::symlink_metadata(&c) {
            Ok(_) if personale.as_deref().is_some_and(|p| p == c) => {}
            Ok(_) => return true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return true,
        }
    }
    false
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

    #[test]
    fn hook_codex_in_toml_per_la_sessione() {
        let v = argomenti_codex(Path::new("/x y/regia"));
        assert_eq!(v.len(), 2 * EVENTI_CODEX.len());
        let perm = v.iter().find(|a| a.starts_with("hooks.PermissionRequest=")).unwrap();
        assert!(perm.contains("segnale") && perm.contains("attendi") && perm.contains("timeout=70"), "{perm}");
        // Il percorso con lo spazio resta tra apici dentro la stringa TOML.
        assert!(perm.contains(r#"command="'/x y/regia' segnale""#), "{perm}");
        let d = tempfile::tempdir().unwrap();
        assert!(!progetto_con_hook_codex(d.path()));
        // Anche solo una `.codex` in una cartella sopra il progetto basta.
        let sotto = d.path().join("a/b");
        std::fs::create_dir_all(&sotto).unwrap();
        std::fs::create_dir_all(d.path().join(".codex")).unwrap();
        assert!(progetto_con_hook_codex(&sotto));
        assert!(progetto_con_hook_codex(&d.path().join("non-esiste")));
    }
}
