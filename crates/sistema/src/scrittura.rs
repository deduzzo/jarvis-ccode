//! Sessioni in scrittura. Il processo conserva i diritti dell'utente, salvo
//! le scritture negli altri progetti e l'accesso ai comandi del custode.
//! Il lucchetto usa sempre il profilo separato di sola_lettura.

use std::io;
use std::path::{Path, PathBuf};

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

/// Una base è l'intero albero scelto dalla finestra, comprese le cartelle
/// nascoste, quelle appena create e quelle che l'indice non ha ancora visto.
/// Un progetto esterno non richiede eccezioni. Il coordinatore passa None.
#[cfg(unix)]
pub fn comando(
    radici: &[PathBuf], progetto: Option<&Path>, segnali: &Path, programma: &Path, args: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    use std::os::unix::fs::FileTypeExt;
    let err = |msg| io::Error::new(io::ErrorKind::InvalidInput, msg);
    let cartella = |p: &Path| {
        let fisica = p.canonicalize()?;
        if !p.is_absolute() || !fisica.is_dir() {
            return Err(err("cartella non valida per la gabbia"));
        }
        Ok(fisica)
    };
    let dati = cartella(segnali.parent().ok_or_else(|| err("presa senza cartella"))?)?;
    let comandi = dati.join("custode.sock");
    if !segnali.ends_with("segnali.sock") || !segnali.symlink_metadata()?.file_type().is_socket()
        || !comandi.symlink_metadata()?.file_type().is_socket()
    {
        return Err(err("prese del custode non valide"));
    }
    let progetto = progetto.map(cartella).transpose()?;
    let mut basi = Vec::<PathBuf>::new();
    for radice in radici {
        // La finestra propone ~/dev anche quando ancora non esiste.
        // Un volume assente non deve bloccare il lavoro sugli altri.
        let base = match cartella(radice) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            altro => altro?,
        };
        if progetto.as_ref().is_some_and(|p| base.starts_with(p)) {
            return Err(err("scegli un singolo progetto, la cartella indicata contiene una base dei progetti"));
        }
        if !basi.iter().any(|b| base.starts_with(b)) {
            basi.retain(|b| !b.starts_with(&base));
            basi.push(base);
        }
    }
    if progetto.as_ref().is_some_and(|p| p.starts_with(&dati)) {
        return Err(err("il progetto è nei dati del custode"));
    }
    let progetto = progetto.as_deref().filter(|p| basi.iter().any(|b| p.starts_with(b)));
    #[cfg(target_os = "macos")]
    return macos(&basi, progetto, &dati, programma, args);
    #[cfg(not(target_os = "macos"))]
    linux::comando(&basi, progetto, &dati, programma, args)
}

// AppContainer concede percorsi espliciti e limita anche agenti e rete
// locale. Il chiamante ricostruisce il comando senza bypass e avvisa.
#[cfg(windows)]
pub fn comando(
    _: &[PathBuf], _: Option<&Path>, _: &Path, _: &Path, _: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "AppContainer non supporta la gabbia di scrittura"))
}

#[cfg(target_os = "macos")]
fn macos(
    basi: &[PathBuf], progetto: Option<&Path>, dati: &Path, programma: &Path, args: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    use std::process::Command;
    fn testo(p: &Path) -> io::Result<&str> {
        p.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso non UTF-8 nella gabbia"))
    }
    // Parametri separati dal codice SBPL, anche con spazi e virgolette.
    let mut v = Vec::new();
    let mut profilo = String::from("(version 1)\n(allow default)\n");
    for (i, base) in basi.iter().enumerate() {
        v.extend(["-D".into(), format!("BASE{i}={}", testo(base)?)]);
        profilo.push_str(&format!("(deny file-write* (subpath (param \"BASE{i}\")))\n"));
    }
    if let Some(p) = progetto {
        v.extend(["-D".into(), format!("PROGETTO={}", testo(p)?)]);
        profilo.push_str("(allow file-write* (subpath (param \"PROGETTO\")))\n");
    }
    // Spostare un genitore cambierebbe il percorso fisico protetto.
    let mut genitori = std::collections::BTreeSet::new();
    for p in basi.iter().map(PathBuf::as_path).chain([dati]) {
        genitori.extend(p.ancestors().skip(1).filter(|a| a.parent().is_some()));
    }
    for (i, p) in genitori.into_iter().enumerate() {
        v.extend(["-D".into(), format!("GENITORE{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(deny file-write-unlink (literal (param \"GENITORE{i}\")))\n"));
    }
    v.extend([
        "-D".into(), format!("DATI={}", testo(dati)?),
        "-D".into(), format!("COMANDI={}", testo(&dati.join("custode.sock"))?),
    ]);
    profilo.push_str(r#"(deny file-write* (subpath (param "DATI")))
(deny network-outbound (remote unix-socket (path-literal (param "COMANDI"))))
"#);
    v.extend(["-p".into(), profilo]);
    let exe = PathBuf::from("/usr/bin/sandbox-exec");
    let esito = Command::new(&exe).args(&v).arg("/usr/bin/true").output()
        .map_err(|e| io::Error::new(io::ErrorKind::Unsupported, format!("sandbox-exec: {e}")))?;
    if !esito.status.success() {
        return Err(io::Error::new(io::ErrorKind::Unsupported, String::from_utf8_lossy(&esito.stderr).into_owned()));
    }
    v.push(testo(programma)?.into());
    v.extend(args);
    Ok((exe, v))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;
    use std::{fs, process::Command};

    #[test]
    fn protegge_tutte_le_basi_e_i_dati_anche_per_il_coordinatore() {
        let t = tempfile::tempdir().unwrap();
        let casa = t.path().canonicalize().unwrap();
        for p in ["a/mio", "a/.altro", "b", "dati", ".ssh"] {
            fs::create_dir_all(casa.join(p)).unwrap();
        }
        fs::write(casa.join(".ssh/prova"), "finto").unwrap();
        fs::write(casa.join("a/.altro/file"), "altro").unwrap();
        symlink(casa.join("a/.altro"), casa.join("a/mio/link")).unwrap();
        symlink(casa.join("a"), casa.join("alias")).unwrap();
        let segnali = casa.join("dati/segnali.sock");
        let _s = UnixListener::bind(&segnali).unwrap();
        let _c = UnixListener::bind(casa.join("dati/custode.sock")).unwrap();
        let basi = [casa.join("alias"), casa.join("b")];
        let prepara = |p: Option<&Path>| comando(&basi, p, &segnali, Path::new("/bin/sh"), vec![]);
        assert!(prepara(Some(&casa.join("a"))).is_err());
        assert!(prepara(Some(&casa)).is_err());
        for progetto in [Some(casa.join("alias/mio")), None, Some(casa.join(".ssh"))] {
            let c = prepara(progetto.as_deref());
            if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
                && c.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
                return;
            }
            let (exe, args) = c.unwrap();
            let script = r#"
                test "$(cat .ssh/prova)" = finto || exit 1
                test "$(cat a/.altro/file)" = altro || exit 2
                touch casa || exit 3
                for p in a/.altro/no a/mio/link/no b/no dati/no; do
                    touch "$p" && exit 4
                done
                mkdir a/nuovo && exit 5
                mv a/.altro fuori && exit 6
                if test "$1" = si; then
                    touch a/mio/ok || exit 7
                else
                    touch a/mio/no && exit 8
                fi
                exit 0
            "#;
            let o = Command::new(exe).args(args).args(["-c", script, "sh"])
                .arg(if progetto.is_some_and(|p| p.ends_with("mio")) { "si" } else { "no" })
                .current_dir(&casa).env_clear().env("PATH", "/bin:/usr/bin").output().unwrap();
            assert!(o.status.success(), "{o:?}");
        }
    }
}
