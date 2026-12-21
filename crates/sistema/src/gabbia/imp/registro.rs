//! Una voce per AppContainer, nella cartella privata del custode. Il nome del
//! file contiene il SID e il segreto di avvio. La prima riga è il nome del
//! profilo, le seguenti i percorsi su cui revocare tutte le ACE di quel SID,
//! anche le negazioni esplicite.

use super::{Regola, Sid, apri_per_acl, conta_voci_file, da_hresult, largo, modifica_acl, sid_in_testo};
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use uuid::Uuid;
use windows_sys::Win32::Foundation::{E_NOTIMPL, ERROR_ALREADY_EXISTS, ERROR_NOT_SUPPORTED};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};

// Il diario appartiene al custode. Il crate sistema non dipende da protocollo.
static DIARIO: OnceLock<fn(&str)> = OnceLock::new();

pub(super) fn segnala(errore: &str) {
    if let Some(scrivi) = DIARIO.get() {
        scrivi(errore);
    } else {
        eprintln!("{errore}");
    }
}

fn cartella(dati: &Path) -> io::Result<PathBuf> {
    let dir = dati.canonicalize()?.join("gabbie");
    fs::create_dir_all(&dir)?;
    if !dir.symlink_metadata()?.is_dir() || dir.canonicalize()? != dir {
        return Err(io::Error::other("registro delle gabbie non sicuro"));
    }
    Ok(dir)
}

fn uuid_valido(id: &str) -> bool {
    Uuid::try_parse(id).is_ok_and(|u| u.get_version_num() == 4 && u.to_string() == id)
}

// Solo un motore mancante autorizza il ripiego di Codex. Anche se è il disco
// a non supportare blocco o sincronizzazione, la sessione deve fermarsi.
pub(super) fn errore_di_scrittura(e: io::Error) -> io::Error {
    io::Error::other(format!("scrittura del registro delle gabbie: {e}"))
}

fn errore_appcontainer(hr: i32, cosa: &str) -> io::Error {
    let e = da_hresult(hr, cosa);
    if hr == E_NOTIMPL || hr as u32 == (0x8007_0000 | ERROR_NOT_SUPPORTED) {
        io::Error::new(io::ErrorKind::Unsupported, e)
    } else {
        e
    }
}

pub(super) fn sid_del_profilo(nome: &str) -> io::Result<Sid> {
    let valido = nome.strip_prefix("JarvisCCode.").and_then(|s| s.split_once('.')).is_some_and(|(pid, id)| {
        pid.parse::<u32>().is_ok_and(|n| n != 0 && n.to_string() == pid)
            && uuid_valido(id)
    });
    if !valido {
        return Err(io::Error::other("nome del profilo della gabbia non valido"));
    }
    let w = largo(nome.as_ref());
    let mut p = std::ptr::null_mut();
    // SAFETY: nome terminato da zero, il SID restituito si libera con FreeSid.
    let hr = unsafe { DeriveAppContainerSidFromAppContainerName(w.as_ptr(), &mut p) };
    if hr < 0 {
        return Err(errore_appcontainer(hr, "SID della gabbia non disponibile"));
    }
    Ok(Sid { p, locale: false })
}

pub(super) struct Registro {
    pub(super) nome: String,
    pub(super) segreto: String,
    voce: PathBuf,
    // Il blocco cade anche se il custode viene terminato senza eseguire Drop.
    riserva: File,
}

/// Solo il custode che ha aperto questa gabbia possiede la riserva. Il nome
/// del profilo può comparire in TEMP, il segreto è indipendente dal profilo.
pub(super) fn attivo(dati: &Path, sid: &str, segreto: &str) -> bool {
    if !uuid_valido(segreto) || !sid.starts_with("S-1-15-2-") || !sid[1..].bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return false;
    }
    let voce = dati.join("gabbie").join(format!("{sid}.{segreto}"));
    crate::file::apri_senza_collegamenti(&voce).is_ok_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)))
}

impl Registro {
    fn prenota(dati: &Path, nome: String, sid: &Sid) -> io::Result<Self> {
        let testo = sid_in_testo(sid.p);
        if testo.is_empty() {
            return Err(io::Error::other("SID della gabbia non leggibile"));
        }
        let segreto = Uuid::new_v4().to_string();
        let voce = cartella(dati)?.join(format!("{testo}.{segreto}"));
        let mut riserva = File::create_new(&voce)?;
        riserva.try_lock()?;
        riserva.write_all(format!("{nome}\n").as_bytes())?;
        riserva.sync_all()?;

        Ok(Self { nome, segreto, voce, riserva })
    }

    pub(super) fn nuovo(dati: &Path) -> io::Result<(Self, Sid)> {
        let nome = format!("JarvisCCode.{}.{}", std::process::id(), Uuid::new_v4());
        let sid = sid_del_profilo(&nome)?;
        let registro = Self::prenota(dati, nome, &sid).map_err(errore_di_scrittura)?;
        let w = largo(registro.nome.as_ref());
        let mut p = std::ptr::null_mut();
        // SAFETY: stringhe terminate da zero, capacità assegnate all'avvio del processo.
        let hr = unsafe { CreateAppContainerProfile(w.as_ptr(), w.as_ptr(), w.as_ptr(), std::ptr::null(), 0, &mut p) };
        if hr < 0 {
            if hr == (0x8007_0000u32 | ERROR_ALREADY_EXISTS) as i32 {
                // In caso di collisione non usare né cancellare un profilo preesistente.
                fs::remove_file(registro.voce).map_err(errore_di_scrittura)?;
            } else {
                registro.chiudi(true);
            }
            return Err(errore_appcontainer(hr, "container della gabbia non creato"));
        }
        // SAFETY: il SID di CreateAppContainerProfile si libera con FreeSid.
        drop(Sid { p, locale: false });
        Ok((registro, sid))
    }

    /// Solo aggiunte sincronizzate prima di chiamare SetSecurityInfo. Non
    /// troncare mai l'elenco già scritto, neppure per le trascrizioni tardive.
    pub(super) fn annota(&mut self, file: &File) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;

        // Dallo stesso handle dell'ACL, nel formato esteso di canonicalize:
        // anche i nomi brevi 8.3 si rileggono nella loro forma completa.
        let mut nome = vec![0u16; 32768];
        // SAFETY: file aperto, buffer scrivibile, lunghezza in unità UTF-16.
        let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), nome.as_mut_ptr(), nome.len() as u32, 0) } as usize;
        if n == 0 {
            return Err(io::Error::last_os_error());
        }
        if n >= nome.len() {
            return Err(io::Error::other("percorso troppo lungo per il registro delle gabbie"));
        }
        let testo = String::from_utf16(&nome[..n]).map_err(io::Error::other)?;
        if testo.contains(['\n', '\r', '\0']) || !Path::new(&testo).is_absolute() {
            return Err(io::Error::other("percorso non valido per il registro delle gabbie"));
        }
        self.riserva.write_all(format!("{testo}\n").as_bytes())?;
        self.riserva.sync_all()
    }

    pub(super) fn chiudi(self, revocate: bool) {
        let w = largo(self.nome.as_ref());
        // SAFETY: nome terminato da zero. Windows dà successo anche se il profilo manca.
        let hr = unsafe { DeleteAppContainerProfile(w.as_ptr()) };
        if hr < 0 {
            segnala(&da_hresult(hr, "eliminazione del profilo della gabbia rimandata al riavvio").to_string());
        } else if revocate && let Err(e) = fs::remove_file(self.voce) {
            segnala(&format!("cancellazione della voce della gabbia: {e}"));
        }
    }
}

fn revoca(p: &Path, sid: &Sid) -> io::Result<()> {
    let padre = p.parent().filter(|_| p.is_absolute()).ok_or_else(|| io::Error::other("percorso non assoluto"))?;
    if padre.canonicalize()? != padre {
        return Err(io::Error::other("cartella della concessione sostituita"));
    }
    let file = apri_per_acl(p, true)?;
    // Un percorso può essere stato riusato. Non riscrivere l'ACL se il SID
    // non c'è. Il controllo e la revoca riguardano lo stesso handle.
    if conta_voci_file(p, &file, sid, |_, _| true)? > 0 {
        modifica_acl(p, &file, sid.p, Regola::Revoca)?;
    }
    Ok(())
}

fn recupera(voce: PathBuf) -> io::Result<()> {
    let Some((testo, segreto)) = voce.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once('.')) else { return Ok(()) };
    if !testo.starts_with("S-1-15-2-") || !uuid_valido(segreto) {
        return Ok(());
    }
    let mut riserva = crate::file::apri_senza_collegamenti(&voce)?;
    match riserva.try_lock() {
        Ok(()) => (),
        Err(TryLockError::WouldBlock) => return Ok(()),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    let mut dati = Vec::new();
    riserva.read_to_end(&mut dati)?;
    // Un arresto durante write_all può lasciare soltanto l'ultima riga a
    // metà (anche a metà carattere). La relativa concessione non è partita.
    let Some(fine) = dati.iter().rposition(|&b| b == b'\n') else { return fs::remove_file(voce) };
    let righe = std::str::from_utf8(&dati[..fine]).map_err(io::Error::other)?;
    let mut righe = righe.split('\n');
    let nome = righe.next().unwrap();
    let sid = sid_del_profilo(nome)?;
    if sid_in_testo(sid.p) != testo {
        return Err(io::Error::other("SID diverso da quello del profilo registrato"));
    }
    let mut revocate = true;
    for p in righe.rev() {
        if let Err(e) = revoca(Path::new(p), &sid) && e.kind() != io::ErrorKind::NotFound {
            segnala(&format!("revoca dei permessi su {p} al riavvio: {e}"));
            revocate = false;
        }
    }
    Registro { nome: nome.to_owned(), segreto: segreto.to_owned(), voce, riserva }.chiudi(revocate);
    Ok(())
}

/// Dopo custode.lock, prima delle riaperture. Ogni gabbia ha inoltre una
/// riserva propria, indipendente da PID riutilizzati e sessioni concomitanti.
pub fn recupera_gabbie(dati: &Path, guaio: fn(&str)) -> io::Result<()> {
    DIARIO.get_or_init(|| guaio);
    for voce in fs::read_dir(cartella(dati)?)? {
        if let Err(e) = voce.and_then(|v| recupera(v.path())) {
            segnala(&format!("recupero di una gabbia al riavvio: {e}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gabbia::{Accesso, Gabbia, voci_per};
    use std::sync::Mutex;

    static ERRORI: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn diario(e: &str) {
        ERRORI.lock().unwrap().push(e.to_owned());
    }

    #[test]
    fn registro_inaccessibile_non_autorizza_il_ripiego_di_codex() {
        use crate::gabbia::{Scritture, sessione};
        use std::io::ErrorKind::Unsupported;
        use windows_sys::Win32::Foundation::E_ACCESSDENIED;

        assert_eq!(errore_appcontainer(E_NOTIMPL, "prova").kind(), Unsupported);
        assert_ne!(errore_appcontainer(E_ACCESSDENIED, "prova").kind(), Unsupported);
        assert_ne!(errore_di_scrittura(Unsupported.into()).kind(), Unsupported);
        let dati = tempfile::tempdir().unwrap();
        let progetto = tempfile::tempdir().unwrap();
        let lavoro = tempfile::tempdir().unwrap();
        fs::write(dati.path().join("gabbie"), "ostacolo").unwrap();
        let scritture = Scritture { progetto: true, ..Default::default() };
        let esito = sessione(&std::env::current_exe().unwrap(), vec![], progetto.path(), lavoro.path(),
            &scritture, &[], &dati.path().join("segnali.sock"));
        assert!(matches!(esito, Err(e) if e.kind() != Unsupported && e.to_string().contains("registro delle gabbie")));
    }

    #[test]
    fn senza_registro_non_si_concede_nulla() {
        let dati = tempfile::tempdir().unwrap();
        let progetto = tempfile::tempdir().unwrap();
        let mut g = Gabbia::nuova(false, dati.path()).unwrap();
        let r = g.registro.as_mut().unwrap();
        // Simula un errore in scrittura prima dell'aggiornamento dell'ACL.
        r.riserva = File::open(&r.voce).unwrap();
        assert!(g.concedi(progetto.path(), Accesso::Scrittura).is_err());
        assert_eq!(voci_per(progetto.path(), &g.sid()).unwrap(), 0);
    }

    fn nome_breve(p: &Path) -> PathBuf {
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let w = largo(p.as_os_str());
        let mut nome = vec![0u16; 32768];
        // SAFETY: nome terminato da zero, buffer scrivibile. Se il volume
        // disabilita gli alias 8.3 Windows restituisce il nome lungo.
        let n = unsafe { GetShortPathNameW(w.as_ptr(), nome.as_mut_ptr(), nome.len() as u32) } as usize;
        assert!(n > 0 && n < nome.len());
        String::from_utf16(&nome[..n]).unwrap().into()
    }

    fn verifica_profilo_eliminato(nome: &str) {
        use std::time::{Duration, Instant};
        let profilo = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Packages").join(nome);
        let fine = Instant::now() + Duration::from_secs(5);
        while !matches!(profilo.try_exists(), Ok(false)) && Instant::now() < fine {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!profilo.try_exists().unwrap());
    }

    #[test]
    fn la_revoca_fallita_finisce_nel_diario_e_si_riprova_al_riavvio() {
        let dati = tempfile::tempdir().unwrap();
        let progetto = tempfile::Builder::new().prefix("cartella di prova lunga").tempdir().unwrap();
        let breve = nome_breve(progetto.path());
        recupera_gabbie(dati.path(), diario).unwrap();
        let mut g = Gabbia::nuova(false, dati.path()).unwrap();
        g.concedi(&breve, Accesso::Lettura).unwrap();
        let sid = g.sid();
        let voce = g.registro.as_ref().unwrap().voce.clone();
        // Un handle privo di WRITE_DAC forza la revoca a fallire nel Drop.
        g.concesse[0].1 = apri_per_acl(progetto.path(), false).unwrap();
        drop(g);
        assert!(ERRORI.lock().unwrap().iter().any(|e| e.contains("revoca") && e.contains(&breve.display().to_string())));
        let annotazioni = fs::read_to_string(&voce).unwrap();
        let mut righe = annotazioni.lines();
        verifica_profilo_eliminato(righe.next().unwrap());
        assert_eq!(Path::new(righe.next().unwrap()), progetto.path().canonicalize().unwrap());
        assert!(voci_per(progetto.path(), &sid).unwrap() > 0);
        recupera_gabbie(dati.path(), diario).unwrap();
        assert!(!voce.exists());
        assert_eq!(voci_per(progetto.path(), &sid).unwrap(), 0);
    }

    #[test]
    fn custode_interrotto() {
        let Some(base) = std::env::var_os("REGIA_PROVA_GABBIA_ORFANA").map(PathBuf::from) else { return };
        let mut g = Gabbia::nuova(false, &base.join("dati")).unwrap();
        let progetto = base.join("progetto");
        g.concedi(&progetto, Accesso::Scrittura).unwrap();
        g.imposta(&progetto.join("memorie"), Regola::NegaScrittura).unwrap();
        g.da_creare.push(base.join("turni.jsonl"));
        g.prepara_trascrizioni().unwrap();
        // Interruzione a metà dell'ultima riga, senza eseguire alcun Drop.
        g.registro.as_mut().unwrap().riserva.write_all(b"percorso interrotto \xc3").unwrap();
        std::process::exit(0);
    }

    #[test]
    fn dopo_arresto_brusco_si_revocano_solo_le_gabbie_orfane() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let dati = base.join("dati");
        let progetto = base.join("progetto");
        let memorie = progetto.join("memorie");
        fs::create_dir(&dati).unwrap();
        fs::create_dir_all(&memorie).unwrap();
        let codice = progetto.join("codice");
        fs::write(&codice, "ok").unwrap();
        let esito = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["gabbia::imp::registro::tests::custode_interrotto", "--exact", "--nocapture"])
            .env("REGIA_PROVA_GABBIA_ORFANA", &base).status().unwrap();
        assert!(esito.success());
        let voce = fs::read_dir(cartella(&dati).unwrap()).unwrap().next().unwrap().unwrap().path();
        let (sid, segreto) = voce.file_name().unwrap().to_str().unwrap().split_once('.').unwrap();
        assert!(!attivo(&dati, sid, segreto));
        let annotazioni = fs::read(&voce).unwrap();
        let nome = std::str::from_utf8(annotazioni.split(|&b| b == b'\n').next().unwrap()).unwrap();
        assert_eq!(sid_in_testo(sid_del_profilo(nome).unwrap().p), sid);
        let percorsi = [&progetto, &codice, &memorie, &base.join("turni.jsonl")];
        for p in percorsi {
            assert!(voci_per(p, sid).unwrap() > 0);
        }

        let mut attiva = Gabbia::nuova(false, &dati).unwrap();
        let segreto_attivo = &attiva.registro.as_ref().unwrap().segreto;
        assert!(attivo(&dati, &attiva.sid(), segreto_attivo));
        assert!(!attivo(&dati, sid, segreto_attivo));
        assert!(!attivo(&dati, &attiva.sid(), segreto));
        assert!(!attivo(&dati, &attiva.sid(), "../segreto"));
        attiva.concedi(&progetto, Accesso::Lettura).unwrap();
        recupera_gabbie(&dati, diario).unwrap();
        assert!(!voce.exists());
        verifica_profilo_eliminato(nome);
        for p in percorsi {
            assert_eq!(voci_per(p, sid).unwrap(), 0);
        }
        assert!(attiva.registro.as_ref().unwrap().voce.is_file());
        assert!(voci_per(&codice, &attiva.sid()).unwrap() > 0);
        drop(attiva);
        assert_eq!(fs::read_dir(cartella(&dati).unwrap()).unwrap().count(), 0);
    }
}
