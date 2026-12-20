//! La gabbia delle sessioni Unix. Si applica alla shell di avvio e a tutti i suoi figli,
//! inclusi gli hook e i comandi che l'utente consente dal terminale.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

fn testo(p: &Path) -> io::Result<&str> {
    p.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso non UTF-8 nella gabbia di sola lettura"))
}

/// Prepara l'avvio nella PTY. Il chiamante imposta TMPDIR sulla temporanea privata e passa
/// in `scrivibili` solo le cartelle di servizio indispensabili al programma. Sia queste sia la
/// temporanea devono già esistere e restare separate dal progetto, anche dopo i collegamenti.
pub fn comando(
    progetto: &Path,
    temporanea: &Path,
    scrivibili: &[PathBuf],
    programma: &Path,
    argomenti: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    let progetto = progetto.canonicalize()?;
    let mut permesse = Vec::new();
    for p in std::iter::once(temporanea).chain(scrivibili.iter().map(PathBuf::as_path)) {
        let p = p.canonicalize()?;
        if !p.is_dir() || p.starts_with(&progetto) || progetto.starts_with(&p) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("sola lettura: {} deve essere una cartella separata dal progetto", p.display()),
            ));
        }
        permesse.push(p);
    }
    let (eseguibile, mut args) = gabbia(&progetto, &permesse)?;
    // Prova proprio questo profilo prima di annunciare la sessione: per esempio su Linux
    // bubblewrap può essere installato ma gli spazi dei nomi utente vietati dal sistema.
    let esito = Command::new(&eseguibile)
        .args(&args)
        .arg("/usr/bin/true")
        .current_dir(&progetto)
        .output()
        .map_err(|e| io::Error::new(e.kind(), format!("gabbia di sola lettura, {}: {e}", eseguibile.display())))?;
    if !esito.status.success() {
        return Err(io::Error::other(format!(
            "gabbia di sola lettura non disponibile ({}): {}",
            eseguibile.display(),
            String::from_utf8_lossy(&esito.stderr).trim()
        )));
    }
    args.push(testo(programma)?.into());
    args.extend(argomenti);
    Ok((eseguibile, args))
}

/// I percorsi sono parametri, mai codice del profilo. Le scritture sui dispositivi servono
/// alle redirezioni della shell e alla PTY. Il socket dei segnali resta raggiungibile.
#[cfg(target_os = "macos")]
fn gabbia(progetto: &Path, permesse: &[PathBuf]) -> io::Result<(PathBuf, Vec<String>)> {
    let mut profilo = String::from(
        r#"(version 1)
(allow default)
(deny file-write*)
(allow file-write-data (literal "/dev/null") (literal "/dev/tty"))
"#,
    );
    let mut args = vec!["-D".into(), format!("PROGETTO={}", testo(progetto)?)];
    for (i, p) in permesse.iter().enumerate() {
        args.extend(["-D".into(), format!("CARTELLA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(allow file-write* (subpath (param \"CARTELLA{i}\")))\n"));
    }
    profilo.push_str(r#"(deny file-write* (subpath (param "PROGETTO")))"#);
    args.extend(["-p".into(), profilo]);
    Ok(("/usr/bin/sandbox-exec".into(), args))
}

/// I soli percorsi di `bwrap` di cui ci si fida: mai il PATH, dove una sessione potrebbe mettere
/// davanti un finto `bwrap` (per esempio in `~/.local/bin`).
#[cfg(not(target_os = "macos"))]
pub const BWRAP_FIDATI: [&str; 2] = ["/usr/bin/bwrap", "/bin/bwrap"];

/// Il primo `bwrap` fidato tra i `candidati`: un file di root, in una cartella di root, che
/// gruppo e altri non possono modificare (né il file né la cartella).
#[cfg(not(target_os = "macos"))]
pub fn bwrap_fidato(candidati: &[&Path]) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let di_root = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0);
    candidati
        .iter()
        .filter(|p| p.is_absolute() && p.is_file())
        .find(|p| di_root(p) && p.parent().is_some_and(di_root))
        .map(|p| p.to_path_buf())
}

/// Tutta la radice in sola lettura, poi i soli montaggi scrivibili. PID e /proc propri.
/// La sessione conserva la sua PTY e la rete per le API. /tmp resta leggibile anche quando
/// contiene il progetto o il socket dei segnali.
#[cfg(not(target_os = "macos"))]
fn gabbia(progetto: &Path, permesse: &[PathBuf]) -> io::Result<(PathBuf, Vec<String>)> {
    let bwrap = bwrap_fidato(&BWRAP_FIDATI.map(Path::new)).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "la sola lettura richiede bubblewrap di sistema (per esempio `sudo apt install bubblewrap`)",
        )
    })?;
    let mut args = [
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--remount-ro",
        "/dev",
        "--proc",
        "/proc",
        "--unshare-pid",
        "--unshare-ipc",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--chdir",
        testo(progetto)?,
    ]
    .map(String::from)
    .to_vec();
    for p in permesse {
        args.extend(["--bind".into(), testo(p)?.into(), testo(p)?.into()]);
    }
    args.push("--".into());
    Ok((bwrap, args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn rifiuta_cartelle_sovrapposte_anche_con_collegamenti() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let alias = d.path().join("alias");
        fs::create_dir_all(progetto.join("sotto")).unwrap();
        symlink(&progetto, &alias).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        for p in [d.path().to_path_buf(), alias.clone(), alias.join("sotto")] {
            let errore = comando(&progetto, tmp.path(), &[p], Path::new("/bin/sh"), vec![]).unwrap_err();
            assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn la_shell_legge_il_progetto_e_scrive_solo_dove_permesso() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("il progetto");
        let tmp = d.path().join("temporanea con \"virgolette\"");
        let servizio = d.path().join("servizio");
        let altro = d.path().join("altro");
        for p in [&progetto, &tmp, &servizio, &altro] {
            fs::create_dir(p).unwrap();
        }
        fs::write(progetto.join("file"), "originale").unwrap();
        symlink(&progetto, tmp.join("ponte")).unwrap();
        let script = r#"
            test "$(cat file)" = originale || exit 1
            (echo cambiato >> file) && exit 2
            (echo creato > nuovo) && exit 3
            /bin/sh -c 'echo figlio > "$TMPDIR/ponte/figlio"' && exit 4
            (echo altro > ../altro/nuovo) && exit 5
            rm file && exit 6
            echo ok > /dev/null || exit 7
            echo servizio > ../servizio/log || exit 8
            echo privato > "$TMPDIR/privato"
        "#;
        let c = comando(&progetto, &tmp, std::slice::from_ref(&servizio), Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
        let (p, args) = match c {
            Ok(c) => c,
            Err(e) if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() => {
                eprintln!("prova senza bubblewrap utilizzabile: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        let o = Command::new(p).args(args).current_dir(&progetto).env("TMPDIR", &tmp).output().unwrap();
        assert!(o.status.success(), "{}: {}", o.status, String::from_utf8_lossy(&o.stderr));
        assert_eq!(fs::read_to_string(progetto.join("file")).unwrap(), "originale");
        assert!(!progetto.join("nuovo").exists());
        assert!(!progetto.join("figlio").exists());
        assert!(!altro.join("nuovo").exists());
        assert_eq!(fs::read_to_string(tmp.join("privato")).unwrap(), "privato\n");
        assert_eq!(fs::read_to_string(servizio.join("log")).unwrap(), "servizio\n");
    }
}
