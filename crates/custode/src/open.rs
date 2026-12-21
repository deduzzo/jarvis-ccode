//! Su macOS solo il custode può parlare con Launch Services. Il comando
//! `open` della sessione è un altro nome di `regia` e invia un solo URL.

use reqwest::Url;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const USO: &str = "sono ammessi solo un URL http:// o https:// oppure un URL file:/// del progetto, senza opzioni";

/// Controllo comune al comando e al custode. Anche un client che scrive
/// direttamente sulla presa dei segnali deve rispettare queste regole.
pub fn indirizzo(testo: &str) -> Result<Url, &'static str> {
    if testo.len() > 32768 || testo.contains('\\') || testo.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(USO);
    }
    let url = Url::parse(testo).map_err(|_| USO)?;
    match testo.split_once("://") {
        Some(("http" | "https", resto)) if url.has_host() && !resto.starts_with('/') && url.username().is_empty() && url.password().is_none() => Ok(url),
        Some(("file", resto)) if resto.starts_with('/') && !resto.starts_with("//") && !url.has_host() => Ok(url),
        _ => Err(USO),
    }
}

pub(crate) struct Open {
    progetto: PathBuf,
    comandi: tempfile::TempDir,
}

impl Open {
    pub fn prepara(cartella: &Path, segnali: &Path, regia: &Path) -> io::Result<Self> {
        // La gabbia protegge il PATH aggiunto e il collegamento da modifiche.
        let dati = segnali.parent().ok_or_else(|| io::Error::other("presa senza cartella"))?.canonicalize()?;
        let comandi = tempfile::Builder::new().prefix("open-").tempdir_in(dati)?;
        std::os::unix::fs::symlink(regia, comandi.path().join("open"))?;
        Ok(Self { progetto: cartella.canonicalize()?, comandi })
    }

    pub fn nella_shell(&self, nome: &str, argomenti: Vec<String>) -> io::Result<(PathBuf, Vec<String>)> {
        let path = self.comandi.path().to_str().filter(|s| !s.contains(':'))
            .ok_or_else(|| io::Error::other("cartella non valida per il PATH della sessione"))?;
        // Prima il profilo di login, poi il nostro PATH. Percorsi e argomenti
        // passano come parametri, mai interpolati nel codice della shell.
        let mut v = vec!["-ilc".into(), r#"export PATH="$1:$PATH"; shift; exec "$@""#.into(), "regia".into(), path.into(), nome.into()];
        v.extend(argomenti);
        Ok((sistema::programmi::shell_di_login(), v))
    }

    fn comando(&self, testo: &str) -> Result<Command, &'static str> {
        let mut url = indirizzo(testo)?;
        let mut comando = Command::new("/usr/bin/open");
        if url.scheme() == "file" {
            let errore = "serve un file esistente del progetto della sessione";
            let file = protocollo::file_locale(testo, &self.progetto).map_err(|_| errore)?;
            if !file.starts_with(&self.progetto) || file.starts_with(self.comandi.path().parent().unwrap()) || !file.is_file() {
                return Err(errore);
            }
            // Inoltra solo il percorso fisico verificato, mai il link né la
            // grafia ricevuta. Forza il browser per evitare che macOS esegua
            // il file o apra l'applicazione associata alla sua estensione.
            let mut fisico = Url::from_file_path(file).map_err(|_| errore)?;
            fisico.set_query(url.query());
            fisico.set_fragment(url.fragment());
            url = fisico;
            comando.args(["-a", "/Applications/Safari.app"]);
        }
        comando.args(["-u", url.as_str()]);
        Ok(comando)
    }

    pub fn apri(&self, id: u64, testo: &str) -> Result<(), &'static str> {
        let mut comando = self.comando(testo)?;
        // Un URL di login può contenere dati riservati.
        protocollo::nota!("sessione {id}: open {}", testo.split(':').next().unwrap_or_default());
        if comando.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            Ok(())
        } else {
            Err("macOS non è riuscito ad aprire l’URL nel browser")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn solo_url_senza_opzioni_e_senza_comandi() {
        let d = tempfile::tempdir().unwrap();
        let open = Open::prepara(d.path(), &d.path().join("segnali.sock"), Path::new("/usr/bin/true")).unwrap();
        for url in ["https://example.com/login?parametro=1&b=2", "http://localhost:3000/", "http://[::1]:8080/#pagina"] {
            let cmd = open.comando(url).unwrap();
            assert_eq!(cmd.get_program(), "/usr/bin/open");
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-u", url]);
        }
        for no in [
            "-a", "Terminal.app", "javascript:void(0)", "x-apple.systempreferences:", "ssh://esempio",
            "file://server/path", "file:relativo", "http:foo", "http:///host", "https://", "https://utente@host/",
            "https://a\n-b", "http://a\\x", "http://a hello", " https://esempio.it",
        ] {
            assert!(open.comando(no).is_err(), "{no:?}");
        }
    }

    #[test]
    fn file_fisico_del_progetto_esclusivamente_nel_browser() {
        let d = tempfile::tempdir().unwrap();
        let mio = d.path().canonicalize().unwrap().join("mio");
        let dati = mio.join("dati");
        fs::create_dir_all(&dati).unwrap();
        let file = mio.join("anteprima 1.html");
        fs::write(&file, "").unwrap();
        let fuori = mio.with_file_name("altro.html");
        fs::write(&fuori, "").unwrap();
        fs::write(dati.join("privato"), "").unwrap();
        symlink(&fuori, mio.join("fuori")).unwrap();
        symlink(&file, mio.join("dentro")).unwrap();
        let open = Open::prepara(&mio, &dati.join("segnali.sock"), Path::new("/usr/bin/true")).unwrap();
        let prefisso = format!("file://{}/", mio.display());
        let cmd = open.comando(&format!("{prefisso}dentro?q=1#test")).unwrap();
        let url = format!("{prefisso}anteprima%201.html?q=1#test");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-a", "/Applications/Safari.app", "-u", &url]);
        for no in ["", "manca", "../altro.html", "%2e%2e/altro.html", "fuori", "dati/privato"] {
            assert!(open.comando(&format!("{prefisso}{no}")).is_err(), "{no}");
        }
    }
}
