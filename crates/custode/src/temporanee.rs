//! Le temporanee delle PTY in sola lettura stanno fuori dai progetti. Il custode
//! registra solo i loro nomi nei propri dati, mai percorsi da cancellare alla cieca.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

pub(crate) struct Temporanea {
    dir: Option<tempfile::TempDir>,
    voce: PathBuf,
    // Resta preso anche se l'arresto smette di aspettare la PTY prima della pulizia.
    _riserva: File,
}

fn registro(dati: &Path) -> io::Result<PathBuf> {
    let p = dati.join("temporanee");
    fs::create_dir_all(&p)?;
    if p.canonicalize()? != p || !p.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("registro delle temporanee non sicuro"));
    }
    Ok(p)
}

impl Temporanea {
    pub fn nuova(dati: &Path, base: &Path) -> io::Result<Self> {
        // Prima la voce, poi la cartella: anche un arresto durante la preparazione
        // lascia al prossimo avvio il nome da cercare.
        let nome = format!("regia-{}", uuid::Uuid::new_v4());
        let voce = registro(dati)?.join(&nome);
        let riserva = File::create_new(&voce)?;
        riserva.try_lock()?;
        let mut cartella = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            cartella.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = match cartella.prefix(&nome).rand_bytes(0).tempdir_in(base) {
            Ok(dir) => dir,
            Err(e) => {
                fs::remove_file(&voce)?;
                return Err(e);
            }
        };
        Ok(Self { dir: Some(dir), voce, _riserva: riserva })
    }

    pub fn path(&self) -> &Path {
        self.dir.as_ref().expect("temporanea ancora aperta").path()
    }
}

impl Drop for Temporanea {
    fn drop(&mut self) {
        // Anche per gli errori d'avvio prima che esista il filo della PTY.
        if let Some(dir) = self.dir.take()
            && let Err(e) = dir.close().and_then(|_| fs::remove_file(&self.voce))
        {
            protocollo::guaio!("pulizia della temporanea {} rimandata al riavvio: {e}", self.voce.display());
        }
    }
}

fn recupera(base: &Path, voce: &Path) -> io::Result<()> {
    let Some(nome) = voce.file_name().and_then(|n| n.to_str()) else { return Ok(()) };
    if !nome.strip_prefix("regia-").is_some_and(|id| uuid::Uuid::try_parse(id).is_ok()) {
        return Ok(());
    }
    let riserva = sistema::file::apri_senza_collegamenti(voce)?;
    match riserva.try_lock() {
        Ok(()) => (),
        Err(TryLockError::WouldBlock) => return Ok(()),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    let tmp = base.join(nome);
    if tmp.try_exists()? {
        if !tmp.symlink_metadata()?.is_dir() || tmp.canonicalize()? != tmp {
            return Err(io::Error::other("temporanea sostituita"));
        }
        fs::remove_dir_all(tmp)?;
    }
    fs::remove_file(voce)
}

/// Solo dopo avere acquisito custode.lock e prima delle riaperture.
pub(crate) fn pulisci(dati: &Path) -> io::Result<()> {
    let base = std::env::temp_dir().canonicalize()?;
    for voce in fs::read_dir(registro(dati)?)? {
        if let Err(e) = voce.and_then(|v| recupera(&base, &v.path())) {
            protocollo::guaio!("recupero di una temporanea al riavvio: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn arresto_attende_la_pulizia_anche_per_la_pty_non_ancora_pubblicata() {
        let d = tempfile::tempdir().unwrap();
        let cu = crate::server::custode_di_prova(d.path());
        let s = cu.st.apri_con(1, d.path(), "uuid", false, crate::sessione::Ruolo::SolaLettura).unwrap();
        crate::server::blocca(&cu.st.nascenti).push(s.clone());
        let registro = d.path().join("temporanee");
        let voce = fs::read_dir(registro).unwrap().next().unwrap().unwrap();
        let tmp = std::env::temp_dir().join(voce.file_name());
        assert_eq!(sistema::file::bit(&tmp), 0o700);
        cu.ferma();
        if !s.uscita() {
            s.chiudi();
            panic!("la PTY nascente è rimasta aperta");
        }
        assert!(!tmp.exists() && !voce.path().exists());
    }

    #[cfg(unix)]
    #[test]
    fn se_la_cancellazione_fallisce_si_ritenta_al_riavvio() {
        let d = tempfile::tempdir().unwrap();
        let dati = d.path().canonicalize().unwrap();
        let temporanea = Temporanea::nuova(&dati, &std::env::temp_dir()).unwrap();
        let tmp = temporanea.path().to_path_buf();
        let spostata = tmp.with_extension("spostata");
        // Un file al posto della directory fa fallire la cancellazione anche come root.
        fs::rename(&tmp, &spostata).unwrap();
        fs::write(&tmp, "occupata").unwrap();
        drop(temporanea);
        fs::remove_file(&tmp).unwrap();
        fs::rename(&spostata, &tmp).unwrap();
        crate::server::custode_di_prova(&dati).ferma();
        let residua = tmp.exists();
        if residua {
            fs::remove_dir(&tmp).unwrap();
        }
        assert!(!residua);
    }

    #[test]
    fn al_riavvio_recupera_solo_le_temporanee_abbandonate_del_custode() {
        let dati = tempfile::tempdir().unwrap();
        let altri = tempfile::tempdir().unwrap();
        let prepara = |dati: &Path| {
            let registro = dati.join("temporanee");
            fs::create_dir_all(&registro).unwrap();
            let nome = format!("regia-{}", uuid::Uuid::new_v4());
            let voce = registro.join(&nome);
            File::create_new(&voce).unwrap();
            let tmp = tempfile::Builder::new().prefix(&nome).rand_bytes(0).tempdir().unwrap();
            fs::write(tmp.path().join("appunti"), "privati").unwrap();
            (tmp, voce)
        };
        let (residuo, voce) = prepara(dati.path());
        let (attiva, riservata) = prepara(dati.path());
        let (altra, estranea) = prepara(altri.path());
        let lock = File::open(&riservata).unwrap();
        lock.try_lock().unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(altra.path(), residuo.path().join("collegamento")).unwrap();
        let dati = dati.path().canonicalize().unwrap();
        pulisci(&dati).unwrap();
        assert!(!residuo.path().exists() && !voce.exists());
        assert!(attiva.path().join("appunti").is_file() && riservata.is_file());
        assert!(altra.path().join("appunti").is_file() && estranea.is_file());
        drop(lock);
        pulisci(&dati).unwrap();
        assert!(!attiva.path().exists() && !riservata.exists());
    }
}
