//! La gabbia delle sessioni Unix. Si applica alla shell di avvio e a tutti i suoi figli,
//! inclusi gli hook e i comandi che l'utente consente dal terminale.

use crate::gabbia::Scritture;
use std::io;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) fn testo(p: &Path) -> io::Result<&str> {
    p.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso non UTF-8 nella gabbia di sistema"))
}

/// Prepara l'avvio nella PTY. Il chiamante imposta TMPDIR sulla temporanea privata e passa
/// in `scritture` solo i percorsi di servizio indispensabili al programma. Devono restare
/// separati dal progetto, anche quando `scritture.progetto` ne consente la modifica.
/// Nella cartella dei dati del custode è raggiungibile solo la presa `segnali`.
/// `Unsupported` segnala che manca il motore della gabbia o che la prova non è riuscita.
pub fn comando(
    progetto: &Path,
    temporanea: &Path,
    scritture: &Scritture,
    segnali: &Path,
    programma: &Path,
    argomenti: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    let progetto = progetto.canonicalize()?;
    if !progetto.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "il progetto deve essere una cartella"));
    }
    let mut permesse = Vec::new();
    for p in std::iter::once(temporanea).chain(scritture.consentite.iter().map(PathBuf::as_path)) {
        let vero = p.canonicalize()?;
        if !vero.is_dir() || vero.starts_with(&progetto) || progetto.starts_with(&vero) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("gabbia di sistema: {} deve restare separato dal progetto", p.display()),
            ));
        }
        permesse.push(vero);
    }
    for p in &scritture.file {
        let padre = p.parent().ok_or_else(|| io::Error::other("trascrizione senza cartella"))?;
        if padre.canonicalize()? != padre || p.starts_with(&progetto) || progetto.starts_with(p) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "percorso della trascrizione non valido"));
        }
        match p.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => { crate::file::apri_senza_collegamenti(p)?; }
        }
    }
    let escluse = scritture.esclusioni(&permesse)?;
    // Anche il progetto, se scrivibile, deve superare il controllo sui dati del
    // custode. Su Linux riceve lo stesso montaggio delle altre cartelle private.
    if scritture.progetto {
        permesse.push(progetto.clone());
    }
    // SBPL confronta i percorsi fisici (per esempio /private/tmp, non /tmp). Non
    // seguire un collegamento al posto del socket quando lo si rimonta con bwrap.
    let dati = segnali.parent().ok_or_else(|| io::Error::other("presa dei segnali senza cartella"))?.canonicalize()?;
    if !segnali.ends_with("segnali.sock") || !segnali.symlink_metadata()?.file_type().is_socket() {
        return Err(io::Error::other("presa dei segnali non valida"));
    }
    if progetto.starts_with(&dati) || permesse.iter().chain(&scritture.file).any(|p| p.starts_with(&dati) || dati.starts_with(p)) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "gabbia di sistema: la cartella dei dati del custode deve restare separata"));
    }
    #[cfg(target_os = "macos")]
    let (eseguibile, mut args) = gabbia(&progetto, &permesse, scritture, &escluse, &dati)?;
    #[cfg(not(target_os = "macos"))]
    let (eseguibile, mut args) = gabbia(&progetto, &permesse, scritture, &escluse, &dati, programma)?;
    // Prova proprio questo profilo prima di annunciare la sessione: per esempio su Linux
    // bubblewrap può essere installato ma gli spazi dei nomi utente vietati dal sistema.
    let esito = Command::new(&eseguibile)
        .args(&args)
        .arg("/usr/bin/true")
        .current_dir(&progetto)
        .output()
        .map_err(|e| io::Error::new(io::ErrorKind::Unsupported, format!("gabbia di sistema, {}: {e}", eseguibile.display())))?;
    if !esito.status.success() {
        return Err(io::Error::new(io::ErrorKind::Unsupported, format!(
            "gabbia di sistema non disponibile ({}): {}",
            eseguibile.display(),
            String::from_utf8_lossy(&esito.stderr).trim()
        )));
    }
    args.push(testo(programma)?.into());
    args.extend(argomenti);
    Ok((eseguibile, args))
}

/// Anche per i revisori. I custodi possono avere TMPDIR diversi e creare
/// nuove temporanee dopo l'avvio della gabbia. Proteggi il percorso fisico
/// anche sui volumi insensibili alle maiuscole e impedisci di spostare i
/// genitori per cambiare il percorso del file.
#[cfg(target_os = "macos")]
pub fn protezione_login() -> String {
    let regia = "[rR][eE][gG][iI][aA]-";
    let claude = "[cC][lL][aA][uU][dD][eE]";
    let file = "[.][cC][rR][eE][dD][eE][nN][tT][iI][aA][lL][sS][.][jJ][sS][oO][nN]";
    // Anche la copia in preparazione e il profilo ridotto, che può
    // contenere parametri privati dei server MCP del progetto.
    let nuovo = "[.][nN][uU][oO][vV][oO]";
    // Per le cartelle limita il divieto al formato di Temporanea::nuova.
    // Le espressioni regolari di sandbox-exec non interpretano {16}.
    let id = "[^/]".repeat(16);
    format!(r##"
(deny process-exec file-read-data (literal "/usr/bin/security"))
(deny file-write-unlink (require-all (vnode-type DIRECTORY)
    (regex #"/{regia}{id}(/{claude})?$")))
(deny file-read* file-write* (regex #"/{regia}[^/]+/{claude}/{file}({nuovo})?$"))
(deny file-read* file-write* (regex #"/{regia}[^/]+/{claude}/[.]{claude}[.][jJ][sS][oO][nN]$"))
"##)
}

/// Entrambi i profili devono tenere i comandi figli nella PTY protetta.
/// Servizi ammessi per rete, portachiavi e risoluzione dei nomi.
#[cfg(target_os = "macos")]
pub(crate) const PROFILO_BASE: &str = r#"(version 1)
(allow default)
(deny job-creation appleevent-send)
(deny process-exec
    (literal "/usr/bin/open" "/usr/bin/osascript" "/usr/bin/automator"
             "/usr/bin/shortcuts" "/usr/bin/lsappinfo" "/bin/launchctl"
             "/System/Library/Frameworks/CoreServices.framework/Versions/A/Frameworks/LaunchServices.framework/Versions/A/Support/lsregister"))
; Anche i client che usano direttamente le API devono restare senza accesso
; a LaunchServices, AppleEvents, launchd e ai gestori di attività in background.
(deny mach-lookup)
(allow mach-lookup
    (global-name "com.apple.SecurityServer" "com.apple.securityd" "com.apple.securityd.xpc"
                 "com.apple.trustd" "com.apple.trustd.agent"
                 "com.apple.dnssd.service" "com.apple.mDNSResponder"
                 "com.apple.networkd" "com.apple.SystemConfiguration.configd"
                 "com.apple.SystemConfiguration.SCNetworkReachability"
                 "com.apple.system.opendirectoryd.libinfo" "com.apple.system.opendirectoryd.membership"
                 "com.apple.system.notification_center" "com.apple.bsd.dirhelper"
                 "com.apple.cfprefsd.agent" "com.apple.cfprefsd.daemon"))
"#;

/// I percorsi sono parametri, mai codice del profilo. Le scritture sui dispositivi servono
/// alle redirezioni della shell e alla PTY. Il socket dei segnali resta raggiungibile.
#[cfg(target_os = "macos")]
fn gabbia(progetto: &Path, permesse: &[PathBuf], scritture: &Scritture, escluse: &[PathBuf], dati: &Path) -> io::Result<(PathBuf, Vec<String>)> {
    let mut profilo = String::from(PROFILO_BASE);
    profilo.push_str(r#"(deny file-link)
(deny file-write*)
(allow file-write-data (literal "/dev/null") (literal "/dev/tty"))
; Anche Docker e gli agenti SSH/GPG con percorsi non standard. La sola
; lettura del filesystem non impedisce di collegarsi a un socket.
(deny network-outbound (remote unix-socket))
(allow network-outbound (remote unix-socket (path-literal "/private/var/run/mDNSResponder"))
                        (remote unix-socket (path-literal (param "SEGNALI")))
                        (remote unix-socket (path-prefix (param "PRESE_PRIVATE"))))
(deny file-read* (subpath (param "DATI")))
(allow file-read* (literal (param "SEGNALI")))
"#,
    );
    let mut args = vec![
        "-D".into(), format!("PROGETTO={}", testo(progetto)?),
        "-D".into(), format!("DATI={}", testo(dati)?),
        "-D".into(), format!("PRESE_PRIVATE={}/", testo(&permesse[0])?),
        "-D".into(), format!("SEGNALI={}", testo(&dati.join("segnali.sock"))?),
    ];
    let file = &scritture.file;
    for (i, p) in scritture.nascoste.iter().enumerate() {
        args.extend(["-D".into(), format!("NASCOSTA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(deny file-read* (subpath (param \"NASCOSTA{i}\")))\n"));
        profilo.push_str(&format!("(allow file-read-metadata (require-all (vnode-type DIRECTORY) (subpath (param \"NASCOSTA{i}\"))))\n"));
    }
    // La sessione può attraversare i genitori del suo UUID senza leggere
    // le altre conversazioni. Le eccezioni usano solo percorsi fisici.
    for (i, p) in scritture.leggibili.iter().chain(&scritture.consentite).chain(file).enumerate() {
        if scritture.nascoste.iter().any(|q| p.starts_with(q)) {
            args.extend(["-D".into(), format!("LETTURA{i}={}", testo(p)?)]);
            profilo.push_str(&format!("(allow file-read* (subpath (param \"LETTURA{i}\")))\n"));
        }
    }
    for (i, p) in permesse.iter().enumerate() {
        args.extend(["-D".into(), format!("CARTELLA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(allow file-write* file-link (subpath (param \"CARTELLA{i}\")))\n"));
    }
    for (i, p) in file.iter().enumerate() {
        args.extend(["-D".into(), format!("FILE{i}={}", testo(p)?)]);
        // Codex imposta i permessi sul proprio identificativo privato anche se esiste già.
        let modo = if p.ends_with("installation_id") { " file-write-mode" } else { "" };
        profilo.push_str(&format!(
            "(allow file-write-create file-write-data{modo} (require-all (literal (param \"FILE{i}\")) (vnode-type REGULAR-FILE)))\n"
        ));
    }
    for (i, p) in escluse.iter().enumerate() {
        args.extend(["-D".into(), format!("ESCLUSA{i}={}", testo(p)?)]);
        profilo.push_str(&format!("(deny file-write* file-link (subpath (param \"ESCLUSA{i}\")))\n"));
    }
    if !permesse.iter().any(|p| p == progetto) {
        profilo.push_str(r#"(deny file-write* (subpath (param "PROGETTO")))"#);
    }
    // Il divieto prevale anche su un progetto scrivibile. Solo il custode
    // può aggiornare il login, la sessione legge la copia già pubblicata.
    profilo.push_str(&protezione_login());
    if permesse[0].ends_with("t") {
        let login = permesse[0].with_file_name("claude").join(".credentials.json");
        let config = login.with_file_name(".claude.json");
        if scritture.leggibili.contains(&config) {
            args.extend(["-D".into(), format!("CONFIG_CLAUDE={}", testo(&config)?)]);
            profilo.push_str("(allow file-read* (require-all (literal (param \"CONFIG_CLAUDE\")) (vnode-type REGULAR-FILE)))\n");
        }
        if scritture.leggibili.contains(&login) {
            args.extend(["-D".into(), format!("LOGIN={}", testo(&login)?)]);
            profilo.push_str("(allow file-read* (require-all (literal (param \"LOGIN\")) (vnode-type REGULAR-FILE)))\n");
        } else if let Ok(originale) = login.read_link()
            && scritture.leggibili.contains(&originale)
        {
            // Il login già su file resta un collegamento in sola lettura
            // verso il file personale autorizzato sopra.
            args.extend(["-D".into(), format!("LINK_LOGIN={}", testo(&login)?)]);
            profilo.push_str("(allow file-read* (require-all (literal (param \"LINK_LOGIN\")) (vnode-type SYMLINK)))\n");
        }
    }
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

/// Destinazione del collegamento privato che bwrap espone solo al primo avvio.
#[cfg(any(test, not(target_os = "macos")))]
pub fn prima_trascrizione(file: &Path) -> PathBuf {
    file.with_extension("").join(".regia-turni.jsonl")
}

#[cfg(not(target_os = "macos"))]
fn gabbia(progetto: &Path, permesse: &[PathBuf], scritture: &Scritture, escluse: &[PathBuf], dati: &Path, programma: &Path) -> io::Result<(PathBuf, Vec<String>)> {
    let args = argomenti_bwrap(progetto, permesse, scritture, escluse, dati, programma)?;
    let bwrap = bwrap_fidato(&BWRAP_FIDATI.map(Path::new)).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "la gabbia richiede bubblewrap di sistema (per esempio `sudo apt install bubblewrap`)",
        )
    })?;
    Ok((bwrap, args))
}

/// Tutta la radice in sola lettura, poi i soli montaggi scrivibili. PID e /proc propri.
/// La sessione conserva la sua PTY e la rete per le API.
#[cfg(any(test, not(target_os = "macos")))]
fn argomenti_bwrap(
    progetto: &Path, permesse: &[PathBuf], scritture: &Scritture, escluse: &[PathBuf], dati: &Path, programma: &Path,
) -> io::Result<Vec<String>> {
    // Non riaprire i servizi di sistema con un bind, neanche in sola lettura.
    // Per TMPDIR sotto /run/user/<uid> ammetti solo le sottocartelle private.
    let protetta = |p: &Path| Path::new("/tmp").starts_with(p)
        || (p.starts_with("/run") && !p.strip_prefix("/run/user").is_ok_and(|r| r.components().count() > 1));
    if protetta(progetto) || progetto.starts_with("/run")
        || permesse.iter().chain(&scritture.leggibili).chain(&scritture.file).any(|p| protetta(p))
    {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "la gabbia deve tenere nascosti i socket di /run e /tmp"));
    }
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
        // Conserva i descrittori della PTY ma stacca il terminale di controllo.
        "--new-session",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--chdir",
        testo(progetto)?,
        // Il bind in sola lettura non impedisce connect. Copri anche Docker
        // e gli agenti SSH/GPG prima di ripristinare le sole eccezioni.
        "--tmpfs",
        "/run",
        "--tmpfs",
        "/tmp",
    ]
    .map(String::from)
    .to_vec();
    // /etc/resolv.conf può puntare a systemd-resolved o a NetworkManager.
    // Conserva il solo file, mai la cartella con le prese del demone.
    if let Ok(dns) = Path::new("/etc/resolv.conf").canonicalize()
        && (dns.starts_with("/run") || dns.starts_with("/tmp")) && dns.is_file()
    {
        args.extend(["--ro-bind".into(), testo(&dns)?.into(), testo(&dns)?.into()]);
    }
    if progetto.starts_with("/tmp") && !scritture.progetto {
        args.extend(["--ro-bind".into(), testo(progetto)?.into(), testo(progetto)?.into()]);
    }
    // Solo il file di avvio, senza rimontare la cartella che lo contiene.
    if programma.starts_with("/tmp") && !programma.starts_with(progetto) {
        if !programma.is_file() || programma.canonicalize()? != programma
            || programma.starts_with(dati) || scritture.nascoste.iter().any(|p| programma.starts_with(p))
        {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "programma della gabbia non valido"));
        }
        args.extend(["--ro-bind".into(), testo(programma)?.into(), testo(programma)?.into()]);
    }
    // Evita anche la ricerca automatica del bus tramite il desktop.
    for nome in [
        "DBUS_SESSION_BUS_ADDRESS", "DBUS_SYSTEM_BUS_ADDRESS", "DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE",
        "XDG_RUNTIME_DIR", "DISPLAY", "WAYLAND_DISPLAY", "SSH_AUTH_SOCK", "GPG_AGENT_INFO",
    ] {
        args.extend(["--unsetenv".into(), nome.into()]);
    }
    // Le sorgenti dei bind restano nell'host. Ricostruisci il profilo in un
    // tmpfs vuoto anche alla ripresa e per gli altri agenti (senza eccezioni).
    let mut coperte = Vec::new();
    for p in &scritture.nascoste {
        if p.is_dir() {
            args.extend(["--tmpfs".into(), testo(p)?.into()]);
            coperte.push(p.as_path());
        } else {
            args.extend(["--ro-bind".into(), "/dev/null".into(), testo(p)?.into()]);
        }
    }
    for p in &scritture.leggibili {
        args.extend(["--ro-bind".into(), testo(p)?.into(), testo(p)?.into()]);
    }
    // Un file esistente si monta singolarmente. Per una sessione nuova Claude
    // richiede che il file non esista ancora. Solo nella gabbia, un collegamento
    // su tmpfs in sola lettura dirige la creazione dentro la cartella dell'UUID.
    for p in &scritture.file {
        if p.try_exists()? {
            args.extend(["--bind".into(), testo(p)?.into(), testo(p)?.into()]);
            continue;
        }
        let dir = p.with_extension("");
        if !permesse.contains(&dir) || p.extension().is_none_or(|x| x != "jsonl") {
            return Err(io::Error::other("manca la cartella privata della trascrizione"));
        }
        let padre = p.parent().ok_or_else(|| io::Error::other("trascrizione senza cartella"))?;
        if !coperte.iter().any(|q| padre.starts_with(q)) {
            args.extend(["--tmpfs".into(), testo(padre)?.into()]);
            coperte.push(padre);
        }
        args.extend(["--symlink".into(), testo(&prima_trascrizione(p))?.into(), testo(p)?.into()]);
    }
    for p in permesse {
        args.extend(["--bind".into(), testo(p)?.into(), testo(p)?.into()]);
    }
    for padre in coperte {
        args.extend(["--remount-ro".into(), testo(padre)?.into()]);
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
    ].map(String::from));
    // Le sole scritture temporanee della sessione restano quelle di TMPDIR.
    args.extend(["--remount-ro", "/run", "--remount-ro", "/tmp", "--"].map(String::from));
    Ok(args)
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
        let scritture = Scritture { progetto: true, ..Default::default() };
        for repo in [&base, &alias, &sessioni] {
            let errore = comando(repo, &tmp, &scritture, &segnali, Path::new("/bin/sh"), vec![]).unwrap_err();
            assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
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
        let scritture = Scritture { consentite: vec![trascrizioni], escluse: vec![memoria], ..Default::default() };
        let errore = comando(&progetto, &tmp, &scritture, &d.path().join("segnali.sock"), Path::new("/bin/sh"), vec![]).unwrap_err();
        assert_eq!(errore.kind(), io::ErrorKind::PermissionDenied);
    }

    /// Fuori dalla CI su Linux la macchina può non avere bubblewrap.
    fn per_prova<T>(esito: io::Result<T>) -> Option<T> {
        match esito {
            Ok(c) => Some(c),
            Err(e) if e.kind() == io::ErrorKind::Unsupported && !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() => {
                eprintln!("prova senza bubblewrap utilizzabile: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    fn prova_shell(progetto: &Path, tmp: &Path, scritture: &Scritture, script: &str) -> bool {
        let dati = tempfile::tempdir().unwrap();
        let segnali = dati.path().join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let c = comando(progetto, tmp, scritture, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
        let Some((p, args)) = per_prova(c) else { return false };
        let o = Command::new(p).args(args).current_dir(progetto).env_remove("BASH_ENV").env("TMPDIR", tmp).output().unwrap();
        assert!(o.status.success(), "{}: {}", o.status, String::from_utf8_lossy(&o.stderr));
        true
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_nega_i_programmi_di_lancio_anche_ai_figli() {
        let d = tempfile::tempdir().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        // Solo richieste di aiuto o un calcolo locale, anche in caso di regressione.
        // 126 distingue il rifiuto di exec dagli errori restituiti dai programmi.
        let script = r#"
            for p in /usr/bin/open /bin/launchctl /usr/bin/automator /usr/bin/shortcuts /usr/bin/lsappinfo; do
                "$p" -h
                [ "$?" = 126 ] || exit 1
            done
            /usr/bin/osascript -e 'return 1 + 1'
            [ "$?" = 126 ] || exit 2
            /bin/sh -c 'echo ok' || exit 3
        "#;
        for progetto in [false, true] {
            assert!(prova_shell(d.path(), tmp.path(), &Scritture { progetto, ..Default::default() }, script));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_nega_security_anche_tramite_collegamento() {
        let repo = tempfile::tempdir().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        symlink("/usr/bin/security", repo.path().join("alias")).unwrap();
        // Il codice 126 indica il rifiuto di exec. Anche se il divieto viene
        // a mancare, il comando help non consulta il portachiavi.
        let script = r#"
            for p in /usr/bin/security ./alias; do
                HOME="$TMPDIR" "$p" help
                [ "$?" = 126 ] || exit 1
                /bin/cat "$p" >/dev/null && exit 2
            done
            exit 0
        "#;
        for progetto in [false, true] {
            let s = Scritture { progetto, ..Default::default() };
            assert!(prova_shell(repo.path(), tmp.path(), &s, script));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_nasconde_il_login_di_sessioni_avviate_piu_tardi() {
        use std::io::Read;
        use std::process::Stdio;

        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let [repo, tmp, dati] = ["repo", "tmp", "dati"].map(|p| base.join(p));
        for dir in [&repo, &tmp, &dati] {
            fs::create_dir(dir).unwrap();
        }
        let segnali = dati.join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let script = r#"
            printf x
            read fine
            test -f ordinario || exit 1
            file=altro/regia-abCD_123-45/claude/.credentials.json
            maiuscolo=altro/REGIA-ABCD_123-45/CLAUDE/.CREDENTIALS.JSON
            for p in "$file" alias "$maiuscolo" "$file.nuovo" "$maiuscolo.NUOVO" altro/regia-abCD_123-45/claude/.claude.json; do
                cat "$p" >/dev/null && exit 2
                (echo no > "$p") && exit 3
            done
            ln altro/regia-abCD_123-45/claude/.credentials.json copia && exit 4
            mkdir "$TMPDIR/regia-pubblica" && rmdir "$TMPDIR/regia-pubblica" || exit 5
            exit 0
        "#;
        let altra = repo.join("altro/regia-abCD_123-45/claude/.credentials.json");
        let nuovo = altra.with_extension("json.nuovo");
        for progetto in [false, true] {
            let s = Scritture { progetto, ..Default::default() };
            let (p, args) = comando(&repo, &tmp, &s, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]).unwrap();
            let mut figlio = Command::new(p).args(args).current_dir(&repo).env_clear().env("PATH", "/bin:/usr/bin").env("TMPDIR", &tmp)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            // Prepara l'altra sessione solo quando la shell è già nella gabbia.
            let mut pronto = [0];
            figlio.stdout.as_mut().unwrap().read_exact(&mut pronto).unwrap();
            fs::create_dir_all(altra.parent().unwrap()).unwrap();
            fs::write(&altra, "prova").unwrap();
            fs::write(altra.with_file_name(".claude.json"), "configurazione MCP privata").unwrap();
            fs::write(&nuovo, "rinnovo").unwrap();
            fs::write(repo.join("ordinario"), "").unwrap();
            symlink(&altra, repo.join("alias")).unwrap();
            let esito = figlio.wait_with_output().unwrap();
            assert!(esito.status.success(), "{}", esito.status);
            assert!(fs::read(&altra).unwrap() == b"prova");
            assert!(fs::read(&nuovo).unwrap() == b"rinnovo");
            fs::remove_file(repo.join("alias")).unwrap();
            fs::remove_file(&nuovo).unwrap();
            fs::remove_file(&altra).unwrap();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_la_sessione_legge_solo_il_proprio_login_gia_pubblicato() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let [repo, tmp, privata] = ["repo", "regia-123/t", "regia-123/claude"].map(|p| base.join(p));
        for p in [&repo, &tmp, &privata] {
            fs::create_dir_all(p).unwrap();
        }
        let file = privata.join(".credentials.json");
        let nuovo = privata.join(".credentials.json.nuovo");
        fs::write(&file, "prova").unwrap();
        fs::write(&nuovo, "rinnovo").unwrap();
        let config = privata.join(".claude.json");
        fs::write(&config, "profilo").unwrap();
        let mut s = Scritture::default();
        assert!(prova_shell(&repo, &tmp, &s, "! cat ../regia-123/claude/.claude.json >/dev/null"));
        s.leggibili.push(config);
        assert!(prova_shell(&repo, &tmp, &s, r#"test "$(cat ../regia-123/claude/.claude.json)" = profilo"#));
        assert!(prova_shell(&repo, &tmp, &s, "! cat ../regia-123/claude/.credentials.json >/dev/null"));
        s.leggibili.push(file.clone());
        let script = r#"
            file=../regia-123/claude/.credentials.json
            cat "$file" >/dev/null || exit 1
            (printf no > "$file") && exit 2
            chmod 400 "$file" && exit 3
            rm -f "$file" && exit 4
            echo no > "$TMPDIR/altro" || exit 5
            mv -f "$TMPDIR/altro" "$file" && exit 6
            cat "$file.nuovo" >/dev/null && exit 7
            (printf no > "$file.nuovo") && exit 8
            exit 0
        "#;
        assert!(prova_shell(&repo, &tmp, &s, script));
        assert!(fs::read(&file).unwrap() == b"prova");
        assert!(fs::read(&nuovo).unwrap() == b"rinnovo");
        // Il login già su disco richiede l'autorizzazione del bersaglio.
        let originale = base.join("originale");
        fs::rename(&file, &originale).unwrap();
        symlink(&originale, &file).unwrap();
        assert!(prova_shell(&repo, &tmp, &s, "! cat ../regia-123/claude/.credentials.json >/dev/null"));
        s.leggibili = vec![originale];
        assert!(prova_shell(&repo, &tmp, &s, script));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_ammette_solo_le_prese_private_e_dei_segnali() {
        const FIGLIO: &str = "REGIA_PROVA_PRESE";
        if let Some(base) = std::env::var_os(FIGLIO) {
            let base = Path::new(&base);
            for nome in ["docker.sock", "ssh-agent", "S.gpg-agent", "repo/alias"] {
                assert!(matches!(crate::ipc::collega(&base.join(nome)), Err(e) if e.kind() == io::ErrorKind::PermissionDenied), "{nome}");
            }
            for nome in ["dati/segnali.sock", "tmp/privata.sock"] {
                crate::ipc::collega(&base.join(nome)).unwrap();
            }
            return;
        }
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let base = d.path().canonicalize().unwrap();
        let [repo, tmp, dati] = ["repo", "tmp", "dati"].map(|nome| base.join(nome));
        for dir in [&repo, &tmp, &dati] {
            fs::create_dir(dir).unwrap();
        }
        let _prese = ["docker.sock", "ssh-agent", "S.gpg-agent", "dati/segnali.sock", "tmp/privata.sock"]
            .map(|nome| crate::ipc::ascolta(&base.join(nome)).unwrap());
        symlink(base.join("docker.sock"), repo.join("alias")).unwrap();
        let nome = std::thread::current().name().unwrap().to_string();
        for progetto in [false, true] {
            let s = Scritture { progetto, ..Default::default() };
            let (p, args) = comando(&repo, &tmp, &s, &dati.join("segnali.sock"), &std::env::current_exe().unwrap(),
                vec!["--exact".into(), nome.clone()]).unwrap();
            let o = Command::new(p).args(args).current_dir(&repo).env(FIGLIO, &base).env("TMPDIR", &tmp).output().unwrap();
            assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_separa_i_servizi_di_lancio_da_rete_e_portachiavi() {
        const FIGLIO: &str = "REGIA_PROVA_SERVIZI_MACH";
        if std::env::var_os(FIGLIO).is_some() {
            // Interroga il profilo effettivo del figlio, senza inviare eventi o job.
            unsafe extern "C" {
                fn sandbox_check(pid: libc::pid_t, operazione: *const libc::c_char, filtro: libc::c_int, ...) -> libc::c_int;
            }
            const NOME_GLOBALE: libc::c_int = 2; // SANDBOX_FILTER_GLOBAL_NAME
            let pid = std::process::id() as libc::pid_t;
            for op in [c"job-creation", c"appleevent-send"] {
                // SAFETY: nome terminato da zero, nessun argomento per il filtro nullo.
                assert_eq!(unsafe { sandbox_check(pid, op.as_ptr(), 0) }, 1, "{op:?}");
            }
            for (nome, atteso) in [
                (c"com.apple.coreservices.launchservicesd", 1),
                (c"com.apple.lsd.open", 1),
                (c"com.apple.lsd.mapdb", 1),
                (c"com.apple.coreservices.appleevents", 1),
                (c"com.apple.backgroundtaskmanagement.agent", 1),
                (c"com.apple.launchd", 1),
                (c"com.apple.SecurityServer", 0),
                (c"com.apple.securityd.xpc", 0),
                (c"com.apple.dnssd.service", 0),
                (c"com.apple.trustd", 0),
            ] {
                // SAFETY: il filtro richiede un solo nome di servizio terminato da zero.
                let esito = unsafe { sandbox_check(pid, c"mach-lookup".as_ptr(), NOME_GLOBALE, nome.as_ptr()) };
                assert_eq!(esito, atteso, "{nome:?}");
            }
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let progetto = tempfile::tempdir().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let segnali = d.path().join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let _comandi = crate::ipc::ascolta(&d.path().join("custode.sock")).unwrap();
        let nome = std::thread::current().name().unwrap().to_string();
        for scrivi in [Some(false), Some(true), None] {
            let exe = std::env::current_exe().unwrap();
            let args = vec!["--exact".into(), nome.clone()];
            let (p, args) = if let Some(progetto_scrivibile) = scrivi {
                let scritture = Scritture { progetto: progetto_scrivibile, ..Default::default() };
                comando(progetto.path(), tmp.path(), &scritture, &segnali, &exe, args)
            } else {
                crate::scrittura::comando(&[], None, &segnali, &exe, args, |_| {})
            }.unwrap();
            let o = Command::new(p).args(args).env(FIGLIO, "1").env("TMPDIR", tmp.path()).current_dir(progetto.path()).output().unwrap();
            assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
        }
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
        let scritture = Scritture { consentite: vec![trascrizioni.clone()], escluse: vec![memoria.clone()], ..Default::default() };
        if !prova_shell(&progetto, &tmp, &scritture, script) {
            return;
        }
        assert_eq!(fs::read_to_string(trascrizioni.join("sessione.jsonl")).unwrap(), "turno\n");
        assert_eq!(fs::read_to_string(memoria.join("MEMORY.md")).unwrap(), "originale");
        assert!(!memoria.join("nuovo").exists());
    }

    #[test]
    fn un_collegamento_nel_progetto_non_espone_i_dati_del_custode() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let progetto = base.join("progetto");
        let dati = base.join("dati");
        let tmp = base.join("tmp");
        for dir in [&progetto, &dati, &tmp] {
            fs::create_dir(dir).unwrap();
        }
        let segnali = dati.join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        fs::write(dati.join("privato"), "riservato").unwrap();
        symlink(&dati, progetto.join("ponte")).unwrap();
        assert_eq!(fs::read_to_string(progetto.join("ponte/privato")).unwrap(), "riservato");
        for scrivi in [false, true] {
            let scritture = Scritture { progetto: scrivi, ..Default::default() };
            let script = r#"
                cat ponte/privato && exit 1
                (echo vietato > ponte/nuovo) && exit 2
                echo ok > "$TMPDIR/prova"
            "#;
            let c = comando(&progetto, &tmp, &scritture, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
            let Some((p, args)) = per_prova(c) else { return };
            let o = Command::new(p).args(args).current_dir(&progetto).env_remove("BASH_ENV").env("TMPDIR", &tmp).output().unwrap();
            assert!(o.status.success() && o.stdout.is_empty(), "{o:?}");
            assert!(!dati.join("nuovo").exists());
        }
    }

    #[test]
    fn scrittura_nel_progetto_compreso_git_e_solo_presa_dei_segnali() {
        const FIGLIO: &str = "REGIA_PROVA_SCRITTURA_PROGETTO";
        if let Some(base) = std::env::var_os(FIGLIO) {
            let base = Path::new(&base);
            assert_eq!(std::env::current_dir().unwrap(), base.join("progetto"));
            fs::write("nuovo", "testo").unwrap();
            fs::write(".git/index.lock", "indice").unwrap();
            fs::rename(".git/index.lock", ".git/index").unwrap();
            fs::write(std::env::temp_dir().join("privato"), "temporaneo").unwrap();
            for p in [
                "casa/nuovo", "casa/.ssh/chiave", "casa/.claude/impostazioni", "casa/.codex/config.toml",
                "casa/.codex/auth.json", "altro/nuovo", "progetto/ponte/nuovo", "dati/nuovo",
            ] {
                assert!(fs::write(base.join(p), "vietato").is_err(), "{p}");
            }
            assert!(fs::read(base.join("dati/privato")).is_err());
            assert!(crate::ipc::collega(&base.join("dati/custode.sock")).is_err());
            crate::ipc::collega(&base.join("dati/segnali.sock")).unwrap();
            return;
        }
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let base = d.path().canonicalize().unwrap();
        for p in ["casa/.ssh", "casa/.claude", "casa/.codex", "altro", "progetto/.git", "dati", "tmp"] {
            fs::create_dir_all(base.join(p)).unwrap();
        }
        fs::write(base.join("dati/privato"), "riservato").unwrap();
        let config = base.join("casa/.codex/config.toml");
        fs::write(&config, "originale").unwrap();
        let progetto = base.join("progetto");
        symlink(base.join("altro"), progetto.join("ponte")).unwrap();
        let tmp = base.join("tmp");
        let segnali = base.join("dati/segnali.sock");
        let _segnali = crate::ipc::ascolta(&segnali).unwrap();
        let _comandi = crate::ipc::ascolta(&base.join("dati/custode.sock")).unwrap();
        let scritture = Scritture { progetto: true, ..Default::default() };
        let nome = std::thread::current().name().unwrap().to_string();
        let c = comando(&progetto, &tmp, &scritture, &segnali, &std::env::current_exe().unwrap(), vec!["--exact".into(), nome]);
        let Some((p, args)) = per_prova(c) else { return };
        let o = Command::new(p).args(args).current_dir(&progetto).env(FIGLIO, &base).env("TMPDIR", &tmp).output().unwrap();
        assert!(o.status.success(), "{o:?}");
        assert_eq!(fs::read_to_string(progetto.join("nuovo")).unwrap(), "testo");
        assert_eq!(fs::read_to_string(progetto.join(".git/index")).unwrap(), "indice");
        assert_eq!(fs::read_to_string(tmp.join("privato")).unwrap(), "temporaneo");
        assert_eq!(fs::read_to_string(config).unwrap(), "originale");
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

    #[test]
    fn bwrap_non_rimonta_le_cartelle_dei_demoni_come_progetto() {
        for p in ["/tmp", "/run", "/run/user", "/run/user/1000", "/run/dbus", "/run/systemd", "/run/docker"] {
            let e = argomenti_bwrap(Path::new(p), &[], &Scritture::default(), &[], Path::new("/dati"), Path::new("/bin/sh")).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
            let e = argomenti_bwrap(Path::new("/repo"), &[p.into()], &Scritture::default(), &[], Path::new("/dati"), Path::new("/bin/sh")).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn bwrap_copre_run_e_tmp_prima_di_rimontare_il_progetto_e_le_eccezioni() {
        let repo = Path::new("/tmp/repo");
        for scrivi in [false, true] {
            let mut permesse = vec![PathBuf::from("/tmp/privata")];
            if scrivi {
                permesse.push(repo.into());
            }
            let s = Scritture { progetto: scrivi, leggibili: vec!["/tmp/profilo".into()], ..Default::default() };
            let a = argomenti_bwrap(repo, &permesse, &s, &[], Path::new("/tmp/dati"), Path::new("/bin/sh")).unwrap();
            let posizione = |v: &[&str]| a.windows(v.len()).position(|f| f == v).unwrap_or_else(|| panic!("manca {v:?} in {a:?}"));
            posizione(&["--tmpfs", "/run"]);
            let tmp = posizione(&["--tmpfs", "/tmp"]);
            let modo = if scrivi { "--bind" } else { "--ro-bind" };
            for v in [
                [modo, "/tmp/repo", "/tmp/repo"],
                ["--ro-bind", "/tmp/profilo", "/tmp/profilo"],
                ["--bind", "/tmp/privata", "/tmp/privata"],
                ["--ro-bind", "/tmp/dati/segnali.sock", "/tmp/dati/segnali.sock"],
            ] {
                assert!(posizione(&v) > tmp);
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bwrap_separa_la_sessione_e_nasconde_le_prese_dei_demoni() {
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let progetto = d.path().join("progetto");
        let tmp = d.path().join("privata");
        let dati = d.path().join("dati");
        for dir in [&progetto, &tmp, &dati] {
            fs::create_dir(dir).unwrap();
        }
        let segnali = dati.join("segnali.sock");
        let _ascolto = crate::ipc::ascolta(&segnali).unwrap();
        let agente = d.path().join("agente.sock");
        let _agente = std::os::unix::net::UnixListener::bind(&agente).unwrap();
        fs::write(progetto.join("README"), "prova").unwrap();
        let script = r#"
            test -z "${DBUS_SESSION_BUS_ADDRESS+x}${XDG_RUNTIME_DIR+x}${DISPLAY+x}${WAYLAND_DISPLAY+x}" || exit 1
            ipc=$(readlink /proc/self/ns/ipc) && test "$ipc" != "$IPC_ESTERNO" || exit 2
            # L'ID di sessione (sesto campo) sarebbe zero se il caposessione
            # fosse fuori dallo spazio dei PID della gabbia.
            set -- $(cat /proc/$$/stat)
            test "$6" -gt 0 || exit 3
            test -z "${DBUS_SYSTEM_BUS_ADDRESS+x}${DBUS_STARTER_ADDRESS+x}${DBUS_STARTER_BUS_TYPE+x}" || exit 4
            for dir in /run /tmp; do
                grep -q " $dir ro.* - tmpfs " /proc/self/mountinfo || exit 5
            done
            test -z "${SSH_AUTH_SOCK+x}${GPG_AGENT_INFO+x}" || exit 6
            test ! -e ../agente.sock || exit 7
            test "$(cat README)" = prova || exit 8
            test -z "$(find /run -type s -print -quit)" || exit 9
            if [ -r /etc/resolv.conf ]; then cat /etc/resolv.conf; fi
        "#;
        for scrivi in [false, true] {
            let scritture = Scritture { progetto: scrivi, ..Default::default() };
            let c = comando(&progetto, &tmp, &scritture, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
            let Some((p, args)) = per_prova(c) else { return };
            let o = Command::new(p)
                .args(args)
                .env_remove("BASH_ENV")
                .env("IPC_ESTERNO", fs::read_link("/proc/self/ns/ipc").unwrap())
                .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/inesistente")
                .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/inesistente")
                .env("DBUS_STARTER_ADDRESS", "unix:path=/inesistente")
                .env("DBUS_STARTER_BUS_TYPE", "system")
                .env("SSH_AUTH_SOCK", &agente)
                .env("GPG_AGENT_INFO", &agente)
                .env("XDG_RUNTIME_DIR", d.path())
                .env("DISPLAY", ":123")
                .env("WAYLAND_DISPLAY", "wayland-finto")
                .output()
                .unwrap();
            assert!(o.status.success(), "{}: {}", o.status, String::from_utf8_lossy(&o.stderr));
            if let Ok(dns) = fs::read("/etc/resolv.conf") {
                assert!(o.stdout == dns, "configurazione DNS diversa dentro e fuori dalla gabbia");
            }
        }
    }
}
