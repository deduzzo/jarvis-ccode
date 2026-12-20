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

/// La versione di Claude Code con cui Jarvis CCode è provato: hook, stati, dialoghi dei permessi
/// e riquadro del prompt sono stati controllati con questa (`docs/prove`). È l'unico posto dove
/// si dichiara: dopo una prova con una versione nuova si cambia qui.
pub const CLAUDE_CODE_PROVATA: &str = "2.1.353";

/// Il numero di versione nell'uscita di `claude --version` («2.1.353 (Claude Code)»).
pub fn numero_versione(uscita: &str) -> Option<&str> {
    uscita.split_whitespace().find(|p| p.starts_with(|c: char| c.is_ascii_digit()) && p.contains('.'))
}

/// L'avviso per una versione di Claude Code `installata` diversa da `provata`; `None` se è la stessa.
pub fn avviso_versione_claude(installata: &str, provata: &str) -> Option<String> {
    let numeri = |v: &str| v.split('.').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    let confronto = match (numeri(installata), numeri(provata)) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ if installata == provata => std::cmp::Ordering::Equal,
        _ => std::cmp::Ordering::Greater,
    };
    let quale = match confronto {
        std::cmp::Ordering::Equal => return None,
        std::cmp::Ordering::Greater => "più nuova di",
        std::cmp::Ordering::Less => "più vecchia di",
    };
    Some(format!(
        "Claude Code installato è la versione {installata}, {quale} quella con cui Jarvis CCode è provato ({provata}): stati, permessi e lettura dello schermo potrebbero non funzionare come previsto."
    ))
}

/// La versione di Claude Code installata (`claude --version`), cercato nelle cartelle dei
/// programmi o nella shell di login. `None` se non c'è o non risponde entro 15 secondi. Da
/// chiamare fuori dal filo dell'interfaccia.
pub fn versione_claude() -> Option<String> {
    let mut c = match cerca("claude") {
        Some(p) => {
            let mut c = Command::new(p);
            c.arg("--version");
            c
        }
        #[cfg(unix)]
        None => {
            let mut c = Command::new("/bin/zsh");
            c.args(["-ilc", "claude --version"]);
            c
        }
        #[cfg(not(unix))]
        None => return None,
    };
    let mut figlio = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let fine = Instant::now() + Duration::from_secs(15);
    loop {
        match figlio.try_wait() {
            Ok(Some(esito)) if esito.success() => break,
            Ok(None) if Instant::now() < fine => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = figlio.kill();
                let _ = figlio.wait();
                return None;
            }
        }
    }
    use std::io::Read as _;
    let mut uscita = String::new();
    figlio.stdout.take()?.take(4096).read_to_string(&mut uscita).ok()?;
    numero_versione(&uscita).map(str::to_string)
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
    fn versione_di_claude_letta_e_confrontata() {
        assert_eq!(numero_versione("2.1.353 (Claude Code)\n"), Some("2.1.353"));
        assert_eq!(numero_versione("claude 2.2.0"), Some("2.2.0"));
        assert_eq!(numero_versione("Claude Code"), None);
        assert_eq!(avviso_versione_claude("2.1.353", "2.1.353"), None);
        let nuova = avviso_versione_claude("2.1.400", "2.1.353").unwrap();
        assert!(nuova.contains("2.1.400, più nuova di") && nuova.contains("(2.1.353)"), "{nuova}");
        // Per numeri, non per lettere: 2.1.99 viene prima di 2.1.353.
        assert!(avviso_versione_claude("2.1.99", "2.1.353").unwrap().contains("più vecchia di"));
        assert!(avviso_versione_claude("3.0", "2.1.353").unwrap().contains("più nuova di"));
        // Una versione che non è fatta di numeri è comunque diversa.
        assert!(avviso_versione_claude("2.2.0-beta", "2.1.353").is_some());
        assert_eq!(numero_versione(CLAUDE_CODE_PROVATA), Some(CLAUDE_CODE_PROVATA));
    }

    #[test]
    fn cartelle_senza_doppioni() {
        let c = cartelle_programmi();
        let uniche: HashSet<_> = c.iter().collect();
        assert_eq!(uniche.len(), c.len());
    }
}
