//! Sessioni in scrittura. Il processo conserva i diritti dell'utente, salvo
//! le scritture negli altri progetti e l'accesso ai comandi del custode.
//! Il lucchetto usa sempre il profilo separato di sola_lettura.

use std::io;
use std::path::{Path, PathBuf};

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
mod bus;
#[cfg(all(unix, not(target_os = "macos")))]
pub use bus::Portachiavi;

/// Solo gli antenati dei percorsi fisici, esclusa la radice. L'ordine di
/// Path mette ciascun genitore prima dei figli, come richiede bubblewrap.
#[cfg(unix)]
fn genitori<'a>(basi: &'a [PathBuf], dati: &'a Path) -> std::collections::BTreeSet<&'a Path> {
    basi.iter().map(PathBuf::as_path).chain([dati])
        .flat_map(|p| p.ancestors().skip(1))
        .filter(|p| p.parent().is_some())
        .collect()
}

/// Una base è l'intero albero scelto dalla finestra, comprese le cartelle
/// nascoste, quelle appena create e quelle che l'indice non ha ancora visto.
/// Un progetto esterno non richiede eccezioni. Il coordinatore passa None.
/// Segnala al chiamante ogni radice assente e continua con quelle disponibili.
#[cfg(unix)]
pub fn comando(
    radici: &[PathBuf], progetto: Option<&Path>, segnali: &Path, programma: &Path, args: Vec<String>,
    mut radice_assente: impl FnMut(&Path),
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
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                radice_assente(radice);
                continue;
            }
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
/// Segnala che il motore della gabbia di scrittura non c'è (bubblewrap non installato su
/// Linux, gabbia di scrittura non disponibile su Windows). È l'unico errore che ammette il
/// ripiego con avviso: ogni altro errore, anche dello stesso `ErrorKind`, ferma l'avvio.
#[derive(Debug)]
pub struct MotoreAssente(pub &'static str);

impl std::fmt::Display for MotoreAssente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for MotoreAssente {}

/// `e` dice che manca il motore della gabbia (vedi [`MotoreAssente`])?
pub fn motore_assente(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|x| x.downcast_ref::<MotoreAssente>().is_some())
}

#[cfg(windows)]
pub fn comando(
    _: &[PathBuf], _: Option<&Path>, _: &Path, _: &Path, _: Vec<String>, _: impl FnMut(&Path),
) -> io::Result<(PathBuf, Vec<String>)> {
    Err(io::Error::new(io::ErrorKind::Unsupported, MotoreAssente("AppContainer non supporta la gabbia di scrittura")))
}

#[cfg(target_os = "macos")]
fn macos(
    basi: &[PathBuf], progetto: Option<&Path>, dati: &Path, programma: &Path, args: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    use std::process::Command;
    use crate::sola_lettura::testo;
    // Parametri separati dal codice SBPL, anche con spazi e virgolette.
    let mut v = Vec::new();
    let mut profilo = String::from(crate::sola_lettura::PROFILO_BASE);
    for (i, base) in basi.iter().enumerate() {
        v.extend(["-D".into(), format!("BASE{i}={}", testo(base)?)]);
        profilo.push_str(&format!("(deny file-write* file-link (subpath (param \"BASE{i}\")))\n"));
    }
    if let Some(p) = progetto {
        v.extend(["-D".into(), format!("PROGETTO={}", testo(p)?)]);
        profilo.push_str("(allow file-write* file-link (subpath (param \"PROGETTO\")))\n");
    }
    // Spostare un genitore cambierebbe il percorso fisico protetto.
    for (i, p) in genitori(basi, dati).into_iter().enumerate() {
        v.extend(["-D".into(), format!("GENITORE{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(deny file-write-unlink (literal (param \"GENITORE{i}\")))\n"));
    }
    v.extend([
        "-D".into(), format!("DATI={}", testo(dati)?),
        "-D".into(), format!("CHIAVE={}", testo(&dati.join(crate::ipc::CHIAVE_COMANDI))?),
        "-D".into(), format!("COMANDI={}", testo(&dati.join("custode.sock"))?),
    ]);
    profilo.push_str(r#"(deny file-write* file-link (subpath (param "DATI")))
; Nelle shell di login path_helper rimette /usr/bin davanti al nostro
; open. Anche bash deve superarlo durante la ricerca nel PATH.
(deny file-read-metadata (literal "/usr/bin/open"))
(deny file-read* (literal (param "CHIAVE")))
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

/// Solo fuori dalla CI si può saltare la prova se manca bubblewrap.
#[cfg(all(test, unix))]
fn per_prova<T>(esito: io::Result<T>) -> Option<T> {
    match esito {
        Ok(c) => Some(c),
        Err(e) if !cfg!(target_os = "macos") && matches!(e.kind(), io::ErrorKind::Unsupported | io::ErrorKind::NotFound)
            && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() => {
            eprintln!("bubblewrap non disponibile: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;
    use std::{fs, process::Command};

    #[cfg(target_os = "macos")]
    #[test]
    fn nega_i_programmi_di_lancio_ma_conserva_security_e_git() {
        let t = tempfile::tempdir_in("/tmp").unwrap();
        let casa = t.path().canonicalize().unwrap();
        let dati = casa.join("dati");
        fs::create_dir(&dati).unwrap();
        let _prese = ["custode.sock", "segnali.sock"].map(|p| UnixListener::bind(dati.join(p)).unwrap());
        let script = r#"
            for p in /bin/launchctl /usr/bin/osascript /usr/bin/open; do
                "$p" -h
                test "$?" = 126 || exit 1
            done
            /usr/bin/security help || exit 2
            /usr/bin/git --version || exit 3
        "#;
        let (p, args) = comando(&[], None, &dati.join("segnali.sock"), Path::new("/bin/sh"),
            vec!["-c".into(), script.into()], |_| {}).unwrap();
        let o = Command::new(p).args(args).current_dir(&casa).env_clear().env("HOME", &casa).output().unwrap();
        assert!(o.status.success(), "{o:?}");
    }

    #[test]
    fn solo_segnali_anche_con_alias_e_percorsi_relativi() {
        use std::os::unix::net::UnixStream;
        const FIGLIO: &str = "REGIA_PROVA_PRESE_SCRITTURA";
        if let Some(radice) = std::env::var_os(FIGLIO) {
            let radice = Path::new(&radice);
            for p in [radice.join("dati/custode.sock"), radice.join("mio/alias"), "custode.sock".into()] {
                assert!(UnixStream::connect(&p).is_err(), "{p:?}");
            }
            UnixStream::connect("segnali.sock").unwrap();
            UnixStream::connect(radice.join("agente.sock")).unwrap();
            assert_ne!(fs::read("comandi.chiave").ok().as_deref(), Some(&b"riservata"[..]));
            assert_eq!(fs::read("ordinario").unwrap(), b"pubblico");
            return;
        }
        let t = tempfile::tempdir_in("/tmp").unwrap();
        let root = t.path().canonicalize().unwrap();
        let dati = root.join("dati");
        let mio = root.join("mio");
        fs::create_dir(&dati).unwrap();
        fs::create_dir(&mio).unwrap();
        fs::write(dati.join("comandi.chiave"), "riservata").unwrap();
        fs::write(dati.join("ordinario"), "pubblico").unwrap();
        let _prese = ["dati/custode.sock", "dati/segnali.sock", "agente.sock"]
            .map(|p| UnixListener::bind(root.join(p)).unwrap());
        symlink(dati.join("custode.sock"), mio.join("alias")).unwrap();
        for progetto in [Some(mio.as_path()), None] {
            let nome = std::thread::current().name().unwrap().to_string();
            let c = comando(&[], progetto, &dati.join("segnali.sock"), &std::env::current_exe().unwrap(),
                vec!["--exact".into(), nome], |_| {});
            let Some((exe, args)) = per_prova(c) else { return };
            let o = Command::new(exe).args(args).current_dir(&dati)
                .env_clear().env("SSH_AUTH_SOCK", root.join("agente.sock")).env(FIGLIO, &root).output().unwrap();
            assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
        }
    }

    #[test]
    fn i_collegamenti_fisici_rispettano_il_confine_di_scrittura() {
        let t = tempfile::tempdir_in("/tmp").unwrap();
        let root = t.path().canonicalize().unwrap();
        let base = root.join("progetti");
        let mio = base.join("mio");
        let dati = root.join("dati");
        for p in [&mio, &base.join("altro"), &dati] {
            fs::create_dir_all(p).unwrap();
            fs::write(p.join("file"), "originale").unwrap();
        }
        let _prese = ["custode.sock", "segnali.sock"].map(|p| UnixListener::bind(dati.join(p)).unwrap());
        for progetto in [Some(mio.as_path()), None] {
            let script = r#"
                if test "$1" = si; then
                    cd progetti/mio || exit 1
                    ln file locale || exit 2
                    printf ok > locale || exit 3
                fi
                for origine in "$HOME/progetti/altro/file" "$HOME/dati/file"; do
                    if ln "$origine" x; then
                        printf no > x && exit 4
                        exit 5
                    fi
                done
                exit 0
            "#;
            let c = comando(std::slice::from_ref(&base), progetto, &dati.join("segnali.sock"),
                Path::new("/bin/sh"), vec![], |_| {});
            let Some((exe, args)) = per_prova(c) else { return };
            let o = Command::new(exe).args(args).args(["-c", script, "sh"])
                .arg(if progetto.is_some() { "si" } else { "no" }).current_dir(&root)
                .env_clear().env("HOME", &root).env("PATH", "/bin:/usr/bin").output().unwrap();
            assert_eq!(fs::read(base.join("altro/file")).unwrap(), b"originale", "{o:?}");
            assert_eq!(fs::read(dati.join("file")).unwrap(), b"originale", "{o:?}");
            assert!(o.status.success(), "{o:?}");
        }
    }

    #[test]
    fn i_genitori_dei_progetti_e_dei_dati_restano_scrivibili_ma_non_si_spostano() {
        const FIGLIO: &str = "REGIA_PROVA_GENITORI";
        if let Some(dati) = std::env::var_os(FIGLIO) {
            let dati = Path::new(&dati);
            let casa = Path::new("casa");
            let dev = casa.join("dev");
            let mio = dev.join("progetti/mio");
            let servizio = dati.parent().unwrap();
            for p in [casa, &dev, &mio, servizio] {
                fs::write(p.join("prova"), "ok").unwrap();
                fs::rename(p.join("prova"), p.join("scritto")).unwrap();
            }
            fs::create_dir(casa.join("libera")).unwrap();
            fs::rename(casa.join("libera"), casa.join("spostata")).unwrap();
            // rename diretto, senza il ripiego di mv sulla copia fra montaggi.
            for p in [dev.as_path(), servizio, casa] {
                let fuori = p.with_file_name("fuori");
                fs::create_dir_all(&fuori).unwrap();
                for dest in [p.with_file_name("rinominata"), fuori.join("spostata")] {
                    let e = fs::rename(p, &dest).expect_err("cartella spostata");
                    assert!(matches!(e.raw_os_error(), Some(libc::EBUSY | libc::EPERM | libc::EACCES)), "{p:?} → {dest:?}: {e}");
                }
            }
            assert!(fs::write(dev.join("progetti/altro/no"), "no").is_err());
            assert!(fs::write(dati.join("no"), "no").is_err());
            return;
        }
        for servizio in ["casa/servizio", "casa/dev/progetti/mio/servizio"] {
            let t = tempfile::tempdir_in("/tmp").unwrap();
            let root = t.path().canonicalize().unwrap();
            let base = root.join("casa/dev/progetti");
            let mio = base.join("mio");
            let dati = root.join(servizio).join("dati");
            for dir in [&mio, &base.join("altro"), &dati] {
                fs::create_dir_all(dir).unwrap();
            }
            let segnali = dati.join("segnali.sock");
            let _s = UnixListener::bind(&segnali).unwrap();
            let _c = UnixListener::bind(dati.join("custode.sock")).unwrap();
            let nome = std::thread::current().name().unwrap().to_string();
            let c = comando(&[base], Some(&mio), &segnali, &std::env::current_exe().unwrap(),
                vec!["--exact".into(), nome], |_| {});
            let Some((exe, args)) = per_prova(c) else { return };
            let o = Command::new(exe).args(args).current_dir(&root)
                .env_clear().env("HOME", root.join("casa")).env(FIGLIO, &dati).output().unwrap();
            assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
            assert_eq!(fs::read(mio.join("scritto")).unwrap(), b"ok");
            assert_eq!(fs::read(root.join("casa/scritto")).unwrap(), b"ok");
        }
    }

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
        let prepara = |p: Option<&Path>| comando(&basi, p, &segnali, Path::new("/bin/sh"), vec![], |_| {});
        assert!(prepara(Some(&casa.join("a"))).is_err());
        assert!(prepara(Some(&casa)).is_err());
        for progetto in [Some(casa.join("alias/mio")), None, Some(casa.join(".ssh"))] {
            let Some((exe, args)) = per_prova(prepara(progetto.as_deref())) else { return };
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
