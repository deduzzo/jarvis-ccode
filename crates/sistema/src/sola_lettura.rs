//! La gabbia delle sessioni Unix. Si applica alla shell di avvio e a tutti i suoi figli,
//! inclusi gli hook e i comandi che l'utente consente dal terminale.

use crate::gabbia::Scritture;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn testo(p: &Path) -> io::Result<&str> {
    p.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso non UTF-8 nella gabbia di sola lettura"))
}

/// Prepara l'avvio nella PTY. Il chiamante imposta TMPDIR sulla temporanea privata e passa
/// in `scritture` solo le cartelle di servizio indispensabili al programma. Sia queste sia la
/// temporanea devono già esistere e restare separate dal progetto, anche dopo i collegamenti.
/// Nella cartella dei dati del custode è raggiungibile solo la presa `segnali`.
pub fn comando(
    progetto: &Path,
    temporanea: &Path,
    scritture: &Scritture,
    segnali: &Path,
    programma: &Path,
    argomenti: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    let progetto = progetto.canonicalize()?;
    let mut permesse = Vec::new();
    for p in std::iter::once(temporanea).chain(scritture.consentite.iter().map(PathBuf::as_path)) {
        let p = p.canonicalize()?;
        if !p.is_dir() || p.starts_with(&progetto) || progetto.starts_with(&p) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("sola lettura: {} deve essere una cartella separata dal progetto", p.display()),
            ));
        }
        permesse.push(p);
    }
    let escluse = scritture.esclusioni(&permesse)?;
    // SBPL confronta i percorsi fisici (per esempio /private/tmp, non /tmp). Non
    // seguire un collegamento al posto del socket quando lo si rimonta con bwrap.
    let dati = segnali.parent().ok_or_else(|| io::Error::other("presa dei segnali senza cartella"))?.canonicalize()?;
    if !segnali.ends_with("segnali.sock") || !segnali.symlink_metadata()?.file_type().is_socket() {
        return Err(io::Error::other("presa dei segnali non valida"));
    }
    if progetto.starts_with(&dati) || permesse.iter().any(|p| p.starts_with(&dati) || dati.starts_with(p)) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "sola lettura: la cartella dei dati del custode deve restare separata"));
    }
    let (eseguibile, mut args) = gabbia(&progetto, &permesse, &escluse, &dati)?;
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
fn gabbia(progetto: &Path, permesse: &[PathBuf], escluse: &[PathBuf], dati: &Path) -> io::Result<(PathBuf, Vec<String>)> {
    let mut profilo = String::from(
        r#"(version 1)
(allow default)
(deny file-write*)
(allow file-write-data (literal "/dev/null") (literal "/dev/tty"))
(deny network-outbound (remote unix-socket (path-literal (param "COMANDI"))))
(deny file-read* (subpath (param "DATI")))
(allow file-read* (literal (param "SEGNALI")))
"#,
    );
    let mut args = vec![
        "-D".into(), format!("PROGETTO={}", testo(progetto)?),
        "-D".into(), format!("DATI={}", testo(dati)?),
        "-D".into(), format!("COMANDI={}", testo(&dati.join("custode.sock"))?),
        "-D".into(), format!("SEGNALI={}", testo(&dati.join("segnali.sock"))?),
    ];
    for (i, p) in permesse.iter().enumerate() {
        args.extend(["-D".into(), format!("CARTELLA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(allow file-write* (subpath (param \"CARTELLA{i}\")))\n"));
    }
    for (i, p) in escluse.iter().enumerate() {
        args.extend(["-D".into(), format!("ESCLUSA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(deny file-write* (subpath (param \"ESCLUSA{i}\")))\n"));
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
fn gabbia(progetto: &Path, permesse: &[PathBuf], escluse: &[PathBuf], dati: &Path) -> io::Result<(PathBuf, Vec<String>)> {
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
    for p in escluse {
        args.extend(["--ro-bind".into(), testo(p)?.into(), testo(p)?.into()]);
    }
    // Le sorgenti di --ro-bind appartengono alla radice dell'host. Nella radice
    // della sessione il tmpfs copre tutti i dati e contiene solo il socket degli hook.
    let segnali = dati.join("segnali.sock");
    args.extend([
        "--tmpfs", testo(dati)?,
        "--ro-bind", testo(&segnali)?, testo(&segnali)?,
        "--remount-ro", testo(dati)?,
        "--",
    ].map(String::from));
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
            let scritture = Scritture { consentite: vec![p], ..Default::default() };
            let errore = comando(&progetto, tmp.path(), &scritture, &d.path().join("segnali.sock"), Path::new("/bin/sh"), vec![]).unwrap_err();
            assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn i_dati_del_custode_non_sono_un_progetto_ne_una_cartella_di_servizio() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("repo");
        let tmp = d.path().join("tmp");
        let base = d.path().join("base");
        let dati = base.join("dati");
        let sessioni = dati.join("sessioni");
        for p in [&progetto, &tmp, &sessioni] {
            fs::create_dir_all(p).unwrap();
        }
        let alias = d.path().join("alias");
        symlink(&dati, &alias).unwrap();
        let segnali = alias.join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let verifica = |repo: &Path, servizio: &Path| {
            let scritture = Scritture { consentite: vec![servizio.to_owned()], ..Default::default() };
            let errore = comando(repo, &tmp, &scritture, &segnali, Path::new("/bin/sh"), vec![]).unwrap_err();
            assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
        };
        verifica(&sessioni, &progetto);
        for servizio in [&base, &dati, &sessioni] {
            verifica(&progetto, servizio);
        }
    }

    #[test]
    fn rifiuta_memorie_che_non_sono_sottocartelle_di_servizio() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let trascrizioni = d.path().join("trascrizioni");
        let tmp = d.path().join("tmp");
        for p in [&progetto, &trascrizioni, &tmp] {
            fs::create_dir(p).unwrap();
        }
        let memoria = trascrizioni.join("memory");
        symlink(&progetto, &memoria).unwrap();
        let scritture = Scritture { consentite: vec![trascrizioni], escluse: vec![memoria] };
        let errore = comando(&progetto, &tmp, &scritture, &d.path().join("segnali.sock"), Path::new("/bin/sh"), vec![]).unwrap_err();
        assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
    }

    /// Fuori dalla CI su Linux la macchina può non avere bubblewrap.
    fn prova_shell(progetto: &Path, tmp: &Path, scritture: &Scritture, script: &str) -> bool {
        let dati = tempfile::tempdir().unwrap();
        let segnali = dati.path().join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let c = comando(progetto, tmp, scritture, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
        let (p, args) = match c {
            Ok(c) => c,
            Err(e) if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() => {
                eprintln!("prova senza bubblewrap utilizzabile: {e}");
                return false;
            }
            Err(e) => panic!("{e}"),
        };
        let o = Command::new(p).args(args).current_dir(progetto).env_remove("BASH_ENV").env("TMPDIR", tmp).output().unwrap();
        assert!(o.status.success(), "{}: {}", o.status, String::from_utf8_lossy(&o.stderr));
        true
    }

    #[test]
    fn hook_con_here_document_scrive_solo_nella_propria_sessione() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let tmp = d.path().join("temporanea privata");
        let ambienti = d.path().join(".claude/session-env");
        let uuid = "00000000-0000-4000-8000-000000000001";
        let altro = "00000000-0000-4000-8000-000000000002";
        let sessione = ambienti.join(uuid);
        let altra = ambienti.join(altro);
        for p in [&progetto, &tmp, &sessione, &altra] {
            fs::create_dir_all(p).unwrap();
        }
        // Il testo lungo obbliga anche Bash moderno a usare un file. Con il solo
        // Bash 3.2 di Apple proviamo la shell usata per gli hook di Claude.
        let testo = "x".repeat(80 * 1024);
        let script = format!(r#"
            shell=bash
            if [ "$(uname -s)" = Darwin ] && bash -c '(( BASH_VERSINFO[0] == 3 ))'; then
                shell=/bin/ksh
            fi
            "$shell" -c 'cat <<X
{testo}
X' > ../.claude/session-env/{uuid}/sessionstart-hook-2.sh || exit 1
            (echo vietato > ../.claude/session-env/{altro}/hook.sh) && exit 2
            (echo vietato > ../.claude/session-env/hook.sh) && exit 3
            (echo vietato > hook.sh) && exit 4
            (echo vietato > "$TMPDIR/../fuori") && exit 5
            exit 0
        "#);
        let scritture = Scritture { consentite: vec![sessione.clone()], ..Default::default() };
        if !prova_shell(&progetto, &tmp, &scritture, &script) {
            return;
        }
        assert_eq!(fs::read_to_string(sessione.join("sessionstart-hook-2.sh")).unwrap(), testo + "\n");
        assert!(!altra.join("hook.sh").exists());
        assert!(!ambienti.join("hook.sh").exists());
        assert!(!progetto.join("hook.sh").exists());
        assert!(!d.path().join("fuori").exists());
    }

    #[test]
    fn claude_scrive_la_trascrizione_ma_puo_solo_leggere_le_memorie() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let tmp = d.path().join("tmp");
        let trascrizioni = d.path().join(".claude/projects/esempio");
        let memoria = trascrizioni.join("memory");
        for p in [&progetto, &tmp, &memoria] {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(memoria.join("MEMORY.md"), "originale").unwrap();
        let script = r#"
            cd ../.claude/projects/esempio || exit 1
            echo turno > sessione.jsonl || exit 2
            test "$(cat memory/MEMORY.md)" = originale || exit 3
            (echo cambiato > memory/MEMORY.md) && exit 4
            (echo nuovo > memory/nuovo) && exit 5
            rm memory/MEMORY.md && exit 6
            mv memory altro && exit 7
            exit 0
        "#;
        let scritture = Scritture { consentite: vec![trascrizioni.clone()], escluse: vec![memoria.clone()] };
        if !prova_shell(&progetto, &tmp, &scritture, script) {
            return;
        }
        assert_eq!(fs::read_to_string(trascrizioni.join("sessione.jsonl")).unwrap(), "turno\n");
        assert_eq!(fs::read_to_string(memoria.join("MEMORY.md")).unwrap(), "originale");
        assert!(!memoria.join("nuovo").exists());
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
        let scritture = Scritture { consentite: vec![servizio.clone()], ..Default::default() };
        if !prova_shell(&progetto, &tmp, &scritture, script) {
            return;
        }
        assert_eq!(fs::read_to_string(progetto.join("file")).unwrap(), "originale");
        assert!(!progetto.join("nuovo").exists());
        assert!(!progetto.join("figlio").exists());
        assert!(!altro.join("nuovo").exists());
        assert_eq!(fs::read_to_string(tmp.join("privato")).unwrap(), "privato\n");
        assert_eq!(fs::read_to_string(servizio.join("log")).unwrap(), "servizio\n");
    }
}
