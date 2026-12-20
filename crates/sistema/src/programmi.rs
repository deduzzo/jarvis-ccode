//! Dove sono i programmi (claude, codex, rtk…) su questo computer, senza fidarsi del solo PATH:
//! un'app avviata dal Finder ha un PATH ridotto.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Le cartelle dove cercare i programmi: il PATH, più quelle che un'app avviata dal Finder non
/// ha (Homebrew, `~/.local/bin` di claude, le versioni di node di nvm per codex).
pub fn cartelle_programmi() -> Vec<PathBuf> {
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut c: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    c.extend([casa.join(".local/bin"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    if let Ok(v) = std::fs::read_dir(casa.join(".nvm/versions/node")) {
        let mut nodi: Vec<PathBuf> = v.flatten().map(|e| e.path().join("bin")).collect();
        nodi.sort();
        c.extend(nodi.into_iter().rev());
    }
    let mut viste = HashSet::new();
    c.retain(|d| viste.insert(d.clone()));
    c
}

/// Un programma nelle cartelle dei programmi, senza passare da una shell.
pub fn cerca(nome: &str) -> Option<PathBuf> {
    cartelle_programmi().into_iter().map(|d| d.join(nome)).find(|p| p.is_file())
}

/// Il programma c'è: nelle cartelle dei programmi o, se lì manca, nel PATH della shell di login
/// dell'utente (come la usa il custode per avviare claude e codex). Può durare fino a qualche
/// secondo: da chiamare fuori dal filo dell'interfaccia.
pub fn presente(nome: &str) -> bool {
    cerca(nome).is_some() || nella_shell(nome)
}

#[cfg(unix)]
fn nella_shell(nome: &str) -> bool {
    // Solo nomi semplici: il nome finisce in una riga di comando della shell.
    if nome.is_empty() || !nome.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        return false;
    }
    let Ok(mut figlio) = Command::new("/bin/zsh")
        .args(["-ilc", &format!("command -v {nome}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let fine = Instant::now() + Duration::from_secs(6);
    loop {
        match figlio.try_wait() {
            Ok(Some(esito)) => return esito.success(),
            Ok(None) if Instant::now() < fine => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = figlio.kill();
                let _ = figlio.wait();
                return false;
            }
        }
    }
}

#[cfg(not(unix))]
fn nella_shell(_: &str) -> bool {
    false
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn nomi_strani_non_vanno_alla_shell() {
        assert!(!nella_shell("claude; rm -rf ~"));
        assert!(!nella_shell(""));
        assert!(!presente("programma-che-non-esiste-davvero-1234"));
    }

    #[test]
    fn cartelle_senza_doppioni() {
        let c = cartelle_programmi();
        let uniche: HashSet<_> = c.iter().collect();
        assert_eq!(uniche.len(), c.len());
    }
}
