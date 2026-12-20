//! Dove sono i programmi (claude, codex, rtk…) su questo computer, senza fidarsi del solo PATH:
//! un'app avviata dal Finder ha un PATH ridotto.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Le cartelle dove cercare i programmi: il PATH, più quelle che un'app avviata dal Finder non
/// ha (Homebrew, `~/.local/bin` di claude, le versioni di node di nvm per codex).
pub fn cartelle_programmi() -> Vec<PathBuf> {
    let casa = crate::cartelle::casa();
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
/// `.exe`, `.cmd` e `.bat` (i comandi di npm sono `.cmd`; il file senza estensione accanto è uno
/// script `sh` e non si usa).
pub fn cerca(nome: &str) -> Option<PathBuf> {
    let estensioni: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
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
pub fn nella_shell_di_login(programma: &str, argomenti: impl IntoIterator<Item = String>) -> std::io::Result<(PathBuf, Vec<String>)> {
    let shell = shell_di_login();
    let nome = shell.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "sh".into());
    let mut v = vec!["-ilc".to_string(), format!("exec {programma} \"$@\""), nome];
    v.extend(argomenti);
    Ok((shell, v))
}

/// Su Windows non c'è una shell di login con un PATH diverso: il programma si cerca nelle
/// cartelle dei programmi. Mai attraverso `cmd.exe`: i metacaratteri (`&`, `|`, `%`, `^`, `"`) nei
/// prompt, nei nomi dei progetti e nei percorsi diventerebbero comandi. Un `.exe` parte da solo;
/// un comando di npm (`claude.cmd`, `codex.cmd`) parte come `node.exe` col suo script JS; un altro
/// `.cmd` o `.bat` si rifiuta con un errore chiaro. Un programma non trovato si passa per nome a
/// Windows, che cerca solo `.exe`.
#[cfg(windows)]
pub fn nella_shell_di_login(programma: &str, argomenti: impl IntoIterator<Item = String>) -> std::io::Result<(PathBuf, Vec<String>)> {
    match cerca(programma) {
        None => Ok((PathBuf::from(format!("{programma}.exe")), argomenti.into_iter().collect())),
        Some(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) => Ok((p, argomenti.into_iter().collect())),
        Some(p) => {
            let (node, script) = da_comando_npm(&p)?;
            let mut v = vec![script.display().to_string()];
            v.extend(argomenti);
            Ok((node, v))
        }
    }
}

/// Il `node.exe` e lo script JS dietro un comando di npm (`cmd-shim`), che dentro ha una riga
/// come `"%_prog%" "%dp0%\node_modules\@anthropic-ai\claude-code\cli.js" %*`.
#[cfg(any(windows, test))]
pub fn da_comando_npm(cmd: &std::path::Path) -> std::io::Result<(PathBuf, PathBuf)> {
    let rifiuto = || {
        std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            format!(
                "{} è uno script di cmd.exe e non si avvia in modo sicuro: gli argomenti (prompt, nomi di progetti) diventerebbero comandi. Installa il programma con il suo installatore (.exe) o con npm.",
                cmd.display()
            ),
        )
    };
    let testo = std::fs::read_to_string(cmd).map_err(|_| rifiuto())?;
    let cartella = cmd.parent().ok_or_else(rifiuto)?;
    let script = script_npm(cartella, &testo).filter(|p| p.is_file()).ok_or_else(rifiuto)?;
    // Come lo shim: il node.exe accanto, se c'è, altrimenti quello del sistema.
    let accanto = cartella.join("node.exe");
    let node = if accanto.is_file() { accanto } else { cerca("node").filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).unwrap_or_else(|| "node.exe".into()) };
    Ok((node, script))
}

#[cfg(any(windows, test))]
fn script_npm(cartella: &std::path::Path, testo: &str) -> Option<PathBuf> {
    use std::path::Component;

    let r = testo
        .split('"')
        .filter_map(|pezzo| pezzo.strip_prefix("%dp0%\\").or_else(|| pezzo.strip_prefix("%~dp0\\")))
        .find(|r| [".js", ".mjs", ".cjs"].iter().any(|e| r.to_ascii_lowercase().ends_with(e)) && !r.contains('%'))?;
    // Anche su Unix riconosciamo i separatori e i prefissi di unità Windows prima di join.
    let relativo = PathBuf::from(r.replace('\\', std::path::MAIN_SEPARATOR_STR));
    if r.contains(':') || relativo.components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir | Component::ParentDir)) {
        return None;
    }
    Some(cartella.join(relativo))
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

    #[test]
    fn comando_npm_accetta_solo_script_relativi_alla_cartella_dello_shim() {
        let cartella = PathBuf::from("profilo").join("npm");
        let script = |r: &str| script_npm(&cartella, &format!("\"%_prog%\" \"%dp0%\\{r}\" %*"));
        assert_eq!(script(r"node_modules\pkg\cli.js"), Some(cartella.join("node_modules").join("pkg").join("cli.js")));
        for r in [r"..\x.js", "pkg/../x.js", r"C:\x.js", "C:x.js", r"\\server\share\x.js", r"\x.js", "/x.js"] {
            assert_eq!(script(r), None, "{r}");
        }
        assert_eq!(script_npm(&cartella, r#""%_prog%" "%~dp0\..\x.js" %*"#), None);
    }

    #[test]
    fn comando_npm_risolto_o_rifiutato() {
        let d = std::env::temp_dir().join(format!("regia-shim-{}", std::process::id()));
        std::fs::create_dir_all(d.join("node_modules/pkg")).unwrap();
        std::fs::write(d.join("node_modules/pkg/cli.js"), "").unwrap();
        let shim = d.join("prova.cmd");
        std::fs::write(&shim, "@SETLOCAL\r\n\"%_prog%\"  \"%dp0%\\node_modules\\pkg\\cli.js\" %*\r\n").unwrap();
        let (_, script) = da_comando_npm(&shim).unwrap();
        assert_eq!(script, d.join("node_modules").join("pkg").join("cli.js"));
        // Un .bat qualunque non passa da cmd.exe: si rifiuta.
        let bat = d.join("altro.bat");
        std::fs::write(&bat, "@echo %*\r\n").unwrap();
        assert!(da_comando_npm(&bat).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `& calc` e `%PATH%` arrivano al programma come testo, non come comandi o variabili.
    #[cfg(windows)]
    #[test]
    fn metacaratteri_non_interpretati() {
        let d = std::env::temp_dir().join(format!("regia-meta-{}", std::process::id()));
        std::fs::create_dir_all(d.join("node_modules/pkg")).unwrap();
        std::fs::write(d.join("node_modules/pkg/cli.js"), "process.stdout.write(process.argv.slice(2).join('|'))").unwrap();
        let shim = d.join("prova.cmd");
        std::fs::write(&shim, "@SETLOCAL\r\n\"%_prog%\"  \"%dp0%\\node_modules\\pkg\\cli.js\" %*\r\n").unwrap();
        let (node, script) = da_comando_npm(&shim).unwrap();
        if cerca("node").is_none() && !node.is_absolute() {
            eprintln!("node non c'è: prova saltata");
            return;
        }
        let argomenti = ["a & calc", "%PATH%", "x\" | y ^ z"];
        let out = Command::new(&node).arg(&script).args(argomenti).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), argomenti.join("|"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn programma_dalla_shell_di_login() {
        let (shell, v) = nella_shell_di_login("claude", ["--x".to_string(), "a b".to_string()]).unwrap();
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
