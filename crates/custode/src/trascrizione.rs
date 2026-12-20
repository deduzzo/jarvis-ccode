//! Le ultime voci della conversazione del coordinatore, per la chat del telefono: i testi
//! dell'utente e del coordinatore, senza strumenti, risultati né messaggi di sistema. Si legge
//! solo la coda del file (le conversazioni lunghe pesano molti megabyte).

use protocollo::VoceChat;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Quanti byte si leggono dalla fine del file.
const CODA: u64 = 512 * 1024;
/// Quante voci si mandano al telefono.
pub const VOCI_MAX: usize = 30;
/// Quanti caratteri al più per voce.
pub const TESTO_MAX: usize = 4000;

pub const UTENTE: &str = "utente";
pub const COORDINATORE: &str = "coordinatore";

/// Le righe intere dell'ultima parte del file (la prima, tagliata a metà, si salta).
fn coda(file: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(file)?;
    let lunghezza = f.metadata()?.len();
    let da = lunghezza.saturating_sub(CODA);
    f.seek(SeekFrom::Start(da))?;
    let mut b = Vec::new();
    f.take(CODA).read_to_end(&mut b)?;
    let t = String::from_utf8_lossy(&b).into_owned();
    Ok(if da > 0 { t.split_once('\n').map(|(_, r)| r.to_string()).unwrap_or_default() } else { t })
}

fn taglia(t: &str) -> String {
    let t = t.trim();
    if t.chars().count() <= TESTO_MAX {
        return t.to_string();
    }
    let mut s: String = t.chars().take(TESTO_MAX - 1).collect();
    s.push('…');
    s
}

/// Un testo dell'utente che in realtà è un comando, un'uscita di comando o un promemoria
/// del sistema (`<command-name>`, `<local-command-stdout>`, `<environment_context>`…).
fn di_sistema(t: &str) -> bool {
    t.trim_start().starts_with('<')
}

/// Aggiunge una voce; due voci di fila dello stesso ruolo diventano una (Claude Code scrive
/// un blocco di testo per riga).
fn aggiungi(voci: &mut Vec<VoceChat>, ruolo: &str, testo: &str) {
    let testo = testo.trim();
    if testo.is_empty() {
        return;
    }
    match voci.last_mut() {
        Some(v) if v.ruolo == ruolo => {
            v.testo.push_str("\n\n");
            v.testo.push_str(testo);
        }
        _ => voci.push(VoceChat { ruolo: ruolo.into(), testo: testo.into() }),
    }
}

fn finali(mut voci: Vec<VoceChat>) -> Vec<VoceChat> {
    let via = voci.len().saturating_sub(VOCI_MAX);
    voci.drain(..via);
    for v in &mut voci {
        v.testo = taglia(&v.testo);
    }
    voci
}

/// Le voci di una conversazione di Claude Code (`~/.claude/projects/*/UUID.jsonl`).
pub fn da_claude(file: &Path) -> std::io::Result<Vec<VoceChat>> {
    let mut voci = Vec::new();
    for riga in coda(file)?.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(riga) else { continue };
        if v["isMeta"].as_bool() == Some(true) || v["isSidechain"].as_bool() == Some(true) {
            continue;
        }
        let ruolo = match v["type"].as_str() {
            Some("user") => UTENTE,
            Some("assistant") => COORDINATORE,
            _ => continue,
        };
        match &v["message"]["content"] {
            serde_json::Value::String(t) if ruolo == UTENTE && !di_sistema(t) => aggiungi(&mut voci, ruolo, t),
            serde_json::Value::Array(parti) => {
                for p in parti.iter().filter(|p| p["type"] == "text") {
                    let t = p["text"].as_str().unwrap_or_default();
                    if !(ruolo == UTENTE && di_sistema(t)) {
                        aggiungi(&mut voci, ruolo, t);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(finali(voci))
}

/// Le voci di una conversazione di Codex (`~/.codex/sessions/AAAA/MM/GG/rollout-…-UUID.jsonl`).
pub fn da_codex(file: &Path) -> std::io::Result<Vec<VoceChat>> {
    let mut voci = Vec::new();
    for riga in coda(file)?.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(riga) else { continue };
        let p = &v["payload"];
        if v["type"] != "response_item" || p["type"] != "message" {
            continue;
        }
        let ruolo = match p["role"].as_str() {
            Some("user") => UTENTE,
            Some("assistant") => COORDINATORE,
            _ => continue,
        };
        for c in p["content"].as_array().into_iter().flatten() {
            let Some(t) = c["text"].as_str() else { continue };
            if matches!(c["type"].as_str(), Some("input_text" | "output_text")) && !(ruolo == UTENTE && di_sistema(t)) {
                aggiungi(&mut voci, ruolo, t);
            }
        }
    }
    Ok(finali(voci))
}

/// Dove Codex salva le conversazioni: `$CODEX_HOME/sessions`, altrimenti `~/.codex/sessions`.
pub fn radice_codex() -> PathBuf {
    match std::env::var_os("CODEX_HOME") {
        Some(d) => PathBuf::from(d).join("sessions"),
        None => sistema::cartelle::casa().join(".codex/sessions"),
    }
}

/// Il file della conversazione Codex `uuid`: il più recente che finisce con `-UUID.jsonl`, al
/// più quattro cartelle sotto la radice (anno, mese, giorno).
pub fn file_codex(radice: &Path, uuid: &str) -> Option<PathBuf> {
    if uuid.is_empty() || !uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return None;
    }
    let fine = format!("{uuid}.jsonl");
    let mut trovati = Vec::new();
    let mut da_vedere = vec![(radice.to_path_buf(), 0)];
    while let Some((d, livello)) = da_vedere.pop() {
        let Ok(voci) = std::fs::read_dir(&d) else { continue };
        for v in voci.flatten() {
            let p = v.path();
            let Ok(t) = v.file_type() else { continue };
            if t.is_dir() && livello < 4 {
                da_vedere.push((p, livello + 1));
            } else if t.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(&fine)) {
                trovati.push(p);
            }
        }
    }
    trovati.sort();
    trovati.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrivi(d: &Path, nome: &str, righe: &[serde_json::Value]) -> PathBuf {
        let p = d.join(nome);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, righe.iter().map(|r| r.to_string() + "\n").collect::<String>()).unwrap();
        p
    }

    #[test]
    fn claude_solo_testi() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi(
            d.path(),
            "c.jsonl",
            &[
                serde_json::json!({"type": "summary", "summary": "x"}),
                serde_json::json!({"type": "user", "message": {"role": "user", "content": "Come vanno le sessioni?"}}),
                serde_json::json!({"type": "user", "isMeta": true, "message": {"content": "meta"}}),
                serde_json::json!({"type": "user", "message": {"content": "<command-name>/clear</command-name>"}}),
                serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Controllo."}]}}),
                serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": "ls"}}]}}),
                serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "segreto"}]}}),
                serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Tre sessioni lavorano."}]}}),
            ],
        );
        let v = da_claude(&f).unwrap();
        assert_eq!(
            v,
            vec![
                VoceChat { ruolo: UTENTE.into(), testo: "Come vanno le sessioni?".into() },
                VoceChat { ruolo: COORDINATORE.into(), testo: "Controllo.\n\nTre sessioni lavorano.".into() },
            ]
        );
        assert!(!format!("{v:?}").contains("segreto"), "niente risultati degli strumenti");
    }

    #[test]
    fn al_piu_trenta_voci_tagliate() {
        let d = tempfile::tempdir().unwrap();
        let mut righe = Vec::new();
        for i in 0..50 {
            righe.push(serde_json::json!({"type": "user", "message": {"content": format!("domanda {i}")}}));
            righe.push(serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "x".repeat(5000)}]}}));
        }
        let v = da_claude(&scrivi(d.path(), "c.jsonl", &righe)).unwrap();
        assert_eq!(v.len(), VOCI_MAX);
        assert_eq!(v[1].ruolo, COORDINATORE);
        assert_eq!(v.last().unwrap().testo.chars().count(), TESTO_MAX);
        assert_eq!(v[28].testo, "domanda 49");
    }

    #[test]
    fn file_grande_letto_dalla_coda() {
        let d = tempfile::tempdir().unwrap();
        let mut righe = vec![serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "y".repeat(700_000)}]}})];
        righe.push(serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "ultima"}]}}));
        let v = da_claude(&scrivi(d.path(), "c.jsonl", &righe)).unwrap();
        assert_eq!(v, vec![VoceChat { ruolo: COORDINATORE.into(), testo: "ultima".into() }]);
    }

    #[test]
    fn codex_e_il_suo_file() {
        let d = tempfile::tempdir().unwrap();
        let uuid = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
        let righe = [
            serde_json::json!({"type": "session_meta", "payload": {"id": uuid}}),
            serde_json::json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "<environment_context>x</environment_context>"}]}}),
            serde_json::json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Stato?"}]}}),
            serde_json::json!({"type": "response_item", "payload": {"type": "function_call", "name": "shell"}}),
            serde_json::json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Tutto fermo."}]}}),
        ];
        scrivi(d.path(), &format!("2026/12/19/rollout-2026-12-19T10-00-00-{uuid}.jsonl"), &righe[..2]);
        let f = scrivi(d.path(), &format!("2026/12/20/rollout-2026-12-20T09-00-00-{uuid}.jsonl"), &righe);
        assert_eq!(file_codex(d.path(), uuid), Some(f.clone()), "il più recente");
        assert_eq!(file_codex(d.path(), "../x"), None);
        assert_eq!(file_codex(d.path(), ""), None);
        let v = da_codex(&f).unwrap();
        assert_eq!(
            v,
            vec![VoceChat { ruolo: UTENTE.into(), testo: "Stato?".into() }, VoceChat { ruolo: COORDINATORE.into(), testo: "Tutto fermo.".into() }]
        );
    }
}
