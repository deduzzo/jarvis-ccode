//! Impostazioni di Claude Code per una sessione: solo hook che osservano.

use std::io;
use std::path::{Path, PathBuf};

/// Eventi che Regia ascolta. Nessun hook stampa una decisione: gli hook osservano soltanto.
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
pub fn scrivi_impostazioni(dir: &Path, regia: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let comando = format!("{} segnale", tra_apici(regia));
    let mut hooks = serde_json::Map::new();
    for ev in EVENTI {
        hooks.insert(
            ev.to_string(),
            serde_json::json!([{ "hooks": [{ "type": "command", "command": comando, "timeout": 5 }] }]),
        );
    }
    let v = serde_json::json!({ "hooks": hooks });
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
    fn apici_nel_percorso() {
        assert_eq!(tra_apici(Path::new("/a b/it's/regia")), "'/a b/it'\\''s/regia'");
    }
}
