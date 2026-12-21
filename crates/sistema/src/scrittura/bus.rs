//! D-Bus di sessione su Linux. Un solo proxy per custode, fuori dalle PTY.
//! La gabbia rimonta la sua presa al posto del bus dell'utente, così anche
//! i client che ignorano DBUS_SESSION_BUS_ADDRESS vedono lo stesso filtro.

use crate::sola_lettura::testo;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const FILTRO: &str = "portachiavi.sock";

pub struct Portachiavi {
    processo: Child,
    controllo: UnixStream,
    presa: PathBuf,
}

impl Drop for Portachiavi {
    fn drop(&mut self) {
        let _ = self.processo.kill();
        let _ = self.processo.wait();
        let _ = std::fs::remove_file(&self.presa);
    }
}

fn runtime() -> Vec<PathBuf> {
    // SAFETY: geteuid non ha precondizioni.
    let uid = unsafe { libc::geteuid() };
    let mut cartelle = vec![PathBuf::from(format!("/run/user/{uid}"))];
    if let Some(p) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
        && p.is_absolute() && p != cartelle[0]
    {
        cartelle.insert(0, p);
    }
    cartelle
}

fn prese(cartelle: &[PathBuf], indirizzo: Option<&str>) -> io::Result<Vec<PathBuf>> {
    let mut prese = vec![];
    if let Some(s) = indirizzo.filter(|s| !s.is_empty()) {
        // Un indirizzo astratto non si può coprire con un montaggio. Non
        // avviare la sessione se non sappiamo isolare il bus configurato.
        let p = s.strip_prefix("unix:path=").and_then(|v| v.split(',').next())
            .filter(|v| v.starts_with('/') && !v.contains('%') && !s.contains(';'))
            .ok_or_else(|| io::Error::other("la gabbia richiede un bus D-Bus di sessione su una presa Unix del filesystem"))?;
        prese.push(PathBuf::from(p));
    }
    prese.extend(cartelle.iter().map(|p| p.join("bus")));
    let mut fisiche = vec![];
    for p in prese {
        if p.try_exists()? && p.metadata()?.file_type().is_socket() {
            let p = p.canonicalize()?;
            if !fisiche.contains(&p) {
                fisiche.push(p);
            }
        }
    }
    Ok(fisiche)
}

impl Portachiavi {
    pub fn avvia(dati: &Path) -> io::Result<Option<Self>> {
        let presa = dati.join(FILTRO);
        if let Err(e) = std::fs::remove_file(&presa)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        let bus = prese(&runtime(), std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().as_deref())?;
        bus.first().map(|p| Self::filtra(p, presa)).transpose()
    }

    fn filtra(bus: &Path, presa: PathBuf) -> io::Result<Self> {
        let percorso = testo(bus)?;
        if percorso.contains([',', ';', '%']) {
            return Err(io::Error::other("percorso non valido per il proxy D-Bus"));
        }
        // Il proxy scrive un byte quando ascolta ed esce alla chiusura
        // del canale, anche se il custode si interrompe all'improvviso.
        let (controllo, figlio) = UnixStream::pair()?;
        controllo.set_read_timeout(Some(Duration::from_secs(3)))?;
        let processo = Command::new("/usr/bin/xdg-dbus-proxy")
            .arg("--fd=1").arg(format!("unix:path={percorso}")).arg(&presa)
            .args(["--filter", "--talk=org.freedesktop.secrets"])
            .stdin(Stdio::null()).stdout(Stdio::from(OwnedFd::from(figlio))).spawn()?;
        let mut filtro = Self { processo, controllo, presa };
        filtro.controllo.read_exact(&mut [0])?;
        Ok(filtro)
    }
}

pub(super) fn isola(dati: &Path, opzioni: &mut Vec<String>) -> io::Result<()> {
    let cartelle = runtime();
    let bus = prese(&cartelle, std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().as_deref())?;
    let filtro = dati.join(FILTRO);
    // Se manca il proxy, il bus resta nascosto. SSH, GPG e Docker hanno
    // le loro prese e non richiedono il bus.
    let sorgente = if filtro.symlink_metadata().is_ok_and(|m| m.file_type().is_socket()) {
        filtro.as_path()
    } else {
        Path::new("/dev/null")
    };
    for p in bus {
        opzioni.extend(["--ro-bind", testo(sorgente)?, testo(&p)?].map(String::from));
    }
    for dir in cartelle {
        let privata = dir.join("systemd/private");
        if privata.try_exists()? {
            opzioni.extend(["--ro-bind", "/dev/null", testo(&privata.canonicalize()?)?].map(String::from));
        }
    }
    for nome in ["DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE"] {
        opzioni.extend(["--unsetenv".into(), nome.into()]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::net::UnixListener;

    #[test]
    fn non_accetta_un_bus_che_non_puo_isolare() {
        for s in ["unix:abstract=/test", "unix:path=/tmp/bus;unix:path=/tmp/secondo", "tcp:host=localhost"] {
            assert!(prese(&[], Some(s)).is_err());
        }
    }

    /// Solo un bus di prova, con due servizi che rispondono al ping.
    /// Il portachiavi deve rimanere visibile, systemd deve sparire.
    #[test]
    fn filtra_il_bus_e_copre_la_presa_privata_di_systemd() {
        const FIGLIO: &str = "REGIA_PROVA_BUS";
        if let Some(t) = std::env::var_os(FIGLIO) {
            let dati = Path::new(&t).join("dati");
            let _prese = ["custode.sock", "segnali.sock"].map(|p| UnixListener::bind(dati.join(p)).unwrap());
            // Senza proxy deve sparire anche la presa del bus ordinario.
            let mut opzioni = vec![];
            isola(&dati, &mut opzioni).unwrap();
            let bus = Path::new(&t).join("bus");
            assert!(opzioni.windows(3).any(|v| v == ["--ro-bind", "/dev/null", bus.to_str().unwrap()]));
            let _filtro = Portachiavi::avvia(&dati).unwrap().unwrap();
            let script = r#"
                test ! -S "$XDG_RUNTIME_DIR/systemd/private" || exit 1
                test -S "$XDG_RUNTIME_DIR/agente" || exit 2
                ping_bus() {
                    dbus-send --session --print-reply --reply-timeout=2000 --dest="$1" / org.freedesktop.DBus.Peer.Ping
                }
                ping_bus org.freedesktop.secrets || exit 3
                if ping_bus org.freedesktop.systemd1; then exit 4; fi
            "#;
            let c = super::super::linux::comando(&[], None, &dati, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
            let Some((exe, args)) = crate::scrittura::per_prova(c) else { return };
            let o = Command::new(exe).args(args).output().unwrap();
            assert!(o.status.success(), "{o:?}");
            return;
        }
        if std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
            && ["/usr/bin/dbus-test-tool", "/usr/bin/dbus-daemon", "/usr/bin/xdg-dbus-proxy"].iter().any(|p| !Path::new(p).exists())
        {
            eprintln!("servono dbus-tests, dbus-daemon e xdg-dbus-proxy");
            return;
        }
        struct Servizio(Child);
        impl Drop for Servizio {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let tmp = tempfile::tempdir_in("/tmp").unwrap();
        let t = tmp.path();
        fs::create_dir(t.join("dati")).unwrap();
        fs::create_dir(t.join("systemd")).unwrap();
        let _prese = ["systemd/private", "agente"].map(|p| UnixListener::bind(t.join(p)).unwrap());
        let indirizzo = format!("unix:path={}/bus", t.display());
        let programma = |nome: &str| {
            let mut c = Command::new(nome);
            c.env_clear().env("PATH", "/usr/bin:/bin").env("HOME", t).env("XDG_RUNTIME_DIR", t)
                .env("DBUS_SESSION_BUS_ADDRESS", &indirizzo);
            c
        };
        let _bus = Servizio(programma("dbus-daemon").args(["--session", "--nofork"]).arg(format!("--address={indirizzo}")).spawn().unwrap());
        let aspetta = |pronto: &dyn Fn() -> bool| {
            for _ in 0..100 {
                if pronto() { return; }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("servizio D-Bus di prova non pronto");
        };
        aspetta(&|| t.join("bus").exists());
        let _servizi = ["org.freedesktop.secrets", "org.freedesktop.systemd1"].map(|nome| {
            let s = Servizio(programma("dbus-test-tool").arg("echo").arg(format!("--name={nome}")).spawn().unwrap());
            aspetta(&|| programma("dbus-send").args(["--session", "--print-reply", "--dest=org.freedesktop.DBus",
                "/org/freedesktop/DBus", "org.freedesktop.DBus.GetNameOwner", &format!("string:{nome}")]).output().unwrap().status.success());
            s
        });
        let mut c = programma(std::env::current_exe().unwrap().to_str().unwrap());
        if let Some(v) = std::env::var_os("REGIA_BWRAP_OBBLIGATORIO") {
            c.env("REGIA_BWRAP_OBBLIGATORIO", v);
        }
        let o = c.arg("--exact").arg(std::thread::current().name().unwrap()).env(FIGLIO, t).output().unwrap();
        assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
        assert!(!t.join("dati").join(FILTRO).exists());
    }
}
