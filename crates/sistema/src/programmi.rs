//! Dove sono i programmi (claude, codex, rtk…) su questo computer, senza fidarsi del solo PATH:
//! un'app avviata dal Finder ha un PATH ridotto.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Le cartelle dove cercare i programmi: il PATH, più quelle che un'app avviata dal Finder non
/// ha (Homebrew, `~/.local/bin` di claude, le versioni di node di nvm per codex).
pub fn cartelle_programmi() -> Vec<PathBuf> {
    let casa = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut c: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    c.push(casa.join(".local/bin"));
    #[cfg(unix)]
    c.extend(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    // Su Windows npm mette i suoi comandi (claude.cmd, codex.cmd) in %APPDATA%\npm.
    #[cfg(windows)]
    c.extend(std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("npm")));
    if let Ok(v) = std::fs::read_dir(casa.join(".nvm/versions/node")) {
        let mut nodi: Vec<PathBuf> = v.flatten().map(|e| e.path().join("bin")).collect();
        nodi.sort();
        c.extend(nodi.into_iter().rev());
    }
    let mut viste = HashSet::new();
    c.retain(|d| viste.insert(d.clone()));
    c
}

/// Un programma nelle cartelle dei programmi, senza passare da una shell. Su Windows prova anche
/// `.exe`, `.cmd` e `.bat` (i comandi di npm sono `.cmd`).
pub fn cerca(nome: &str) -> Option<PathBuf> {
    let estensioni: &[&str] = if cfg!(windows) { &["", ".exe", ".cmd", ".bat"] } else { &[""] };
    cartelle_programmi()
        .into_iter()
        .flat_map(|d| estensioni.iter().map(move |e| d.join(format!("{nome}{e}"))))
        .find(|p| p.is_file())
}

/// Le shell che capiscono `-ilc 'exec prog "$@"' nome argomenti…`. fish e le altre no.
#[cfg(unix)]
const SHELL_POSIX: [&str; 6] = ["zsh", "bash", "ksh", "mksh", "dash", "sh"];

/// La shell di login dell'utente per avviare i programmi col suo PATH: `$SHELL` se è una shell
/// POSIX che esiste, altrimenti zsh, bash o sh, la prima presente (macOS ha zsh, Linux quasi
/// sempre bash, ovunque sh).
#[cfg(unix)]
pub fn shell_di_login() -> PathBuf {
    shell_tra(std::env::var_os("SHELL").map(PathBuf::from), |p| p.is_file())
}

#[cfg(unix)]
fn shell_tra(utente: Option<PathBuf>, esiste: impl Fn(&std::path::Path) -> bool) -> PathBuf {
    let posix = |p: &PathBuf| p.is_absolute() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| SHELL_POSIX.contains(&n)) && esiste(p);
    utente
        .filter(posix)
        .or_else(|| ["/bin/zsh", "/usr/bin/zsh", "/bin/bash", "/usr/bin/bash"].into_iter().map(PathBuf::from).find(|p| esiste(p)))
        .unwrap_or_else(|| "/bin/sh".into())
}

/// Programma e argomenti per avviare `programma argomenti…` dentro la shell di login
/// interattiva dell'utente, che trova il programma col PATH dei suoi file di avvio (un'app
/// avviata dal Finder o dal menu delle applicazioni non lo ha). `programma` è un nome semplice.
#[cfg(unix)]
pub fn nella_shell_di_login(programma: &str, argomenti: impl IntoIterator<Item = String>) -> (PathBuf, Vec<String>) {
    let shell = shell_di_login();
    let nome = shell.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "sh".into());
    let mut v = vec!["-ilc".to_string(), format!("exec {programma} \"$@\""), nome];
    v.extend(argomenti);
    (shell, v)
}

/// Su Windows non c'è una shell di login con un PATH diverso: il programma si cerca nelle
/// cartelle dei programmi. Un `.exe` parte da solo; un `.cmd` o `.bat` (i comandi di npm), o un
/// programma non trovato, passano da `cmd.exe`, che lo cerca nel PATH.
#[cfg(windows)]
pub fn nella_shell_di_login(programma: &str, argomenti: impl IntoIterator<Item = String>) -> (PathBuf, Vec<String>) {
    match cerca(programma) {
        Some(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) => (p, argomenti.into_iter().collect()),
        trovato => {
            let cmd = std::env::var_os("ComSpec").map(PathBuf::from).unwrap_or_else(|| "cmd.exe".into());
            let mut v = vec!["/d".to_string(), "/c".to_string(), trovato.map_or_else(|| programma.to_string(), |p| p.display().to_string())];
            v.extend(argomenti);
            (cmd, v)
        }
    }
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
    let shell = shell_di_login();
    let Ok(mut figlio) = Command::new(&shell)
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

    #[cfg(unix)]
    #[test]
    fn shell_dell_utente_o_di_ripiego() {
        let tutte = |_: &std::path::Path| true;
        assert_eq!(shell_tra(Some("/usr/local/bin/bash".into()), tutte), PathBuf::from("/usr/local/bin/bash"));
        // fish non capisce "$@": si ripiega su zsh.
        assert_eq!(shell_tra(Some("/usr/bin/fish".into()), tutte), PathBuf::from("/bin/zsh"));
        assert_eq!(shell_tra(Some("bash".into()), tutte), PathBuf::from("/bin/zsh"));
        // Linux senza zsh: bash.
        let senza_zsh = |p: &std::path::Path| !p.ends_with("zsh");
        assert_eq!(shell_tra(None, senza_zsh), PathBuf::from("/bin/bash"));
        // La shell dichiarata ma assente non si usa.
        assert_eq!(shell_tra(Some("/opt/x/zsh".into()), senza_zsh), PathBuf::from("/bin/bash"));
        assert_eq!(shell_tra(None, |_| false), PathBuf::from("/bin/sh"));
    }

    #[cfg(unix)]
    #[test]
    fn programma_dalla_shell_di_login() {
        let (shell, v) = nella_shell_di_login("claude", ["--x".to_string(), "a b".to_string()]);
        assert!(shell.is_absolute());
        assert_eq!(v[0], "-ilc");
        assert_eq!(v[1], "exec claude \"$@\"");
        assert_eq!(&v[3..], ["--x", "a b"]);
        // La shell scelta passa davvero gli argomenti, spazi compresi.
        let out = Command::new(&shell)
            .args(["-c", "exec printf '%s|' \"$@\"", "sh", "a b", "c"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "a b|c|");
    }

    #[test]
    fn cartelle_senza_doppioni() {
        let c = cartelle_programmi();
        let uniche: HashSet<_> = c.iter().collect();
        assert_eq!(uniche.len(), c.len());
    }
}
