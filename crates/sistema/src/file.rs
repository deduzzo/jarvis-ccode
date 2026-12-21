//! Permessi dei file. Su macOS e Linux sono i bit Unix; su Windows le cartelle di Jarvis CCode
//! (`%APPDATA%`, `%LOCALAPPDATA%`) sono già leggibili solo dall'utente e `modo` non cambia niente.

use std::io;
use std::path::Path;

/// Il file si legge e si scrive solo dall'utente (`0600`).
pub fn solo_utente(p: &Path) -> io::Result<()> {
    modo(p, 0o600)
}

/// La cartella è solo dell'utente (`0700`).
pub fn cartella_solo_utente(p: &Path) -> io::Result<()> {
    modo(p, 0o700)
}

/// Il file si può eseguire (`0755`).
pub fn eseguibile(p: &Path) -> io::Result<()> {
    modo(p, 0o755)
}

/// Il file è un eseguibile? Su Windows basta che sia un file.
pub fn e_eseguibile(p: &Path) -> bool {
    let Ok(m) = std::fs::metadata(p) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    m.is_file()
}

/// I bit dei permessi, dove esistono (su Windows 0).
pub fn bit(p: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).map(|m| m.permissions().mode() & 0o777).unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        0
    }
}

#[cfg(unix)]
fn modo(p: &Path, m: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m))
}

#[cfg(not(unix))]
fn modo(_p: &Path, _m: u32) -> io::Result<()> {
    Ok(())
}

/// Apre un file ordinario con un solo nome. Ogni apertura è relativa alla
/// cartella già aperta, anche se qualcuno ne cambia il nome nel frattempo.
#[cfg(unix)]
pub fn apri_senza_collegamenti(p: &Path) -> io::Result<std::fs::File> {
    use rustix::fs::{Mode, OFlags, openat};
    use std::os::unix::fs::MetadataExt;
    use std::path::Component;

    let mut componenti = p.components().peekable();
    if componenti.next() != Some(Component::RootDir) {
        return Err(io::Error::other("serve un percorso assoluto"));
    }
    let mut file = std::fs::File::open("/")?;
    while let Some(c) = componenti.next() {
        let Component::Normal(nome) = c else {
            return Err(io::Error::other("percorso non valido"));
        };
        let mut opzioni = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        if componenti.peek().is_some() {
            opzioni |= OFlags::DIRECTORY;
        }
        file = openat(&file, nome, opzioni, Mode::empty())?.into();
    }
    let m = file.metadata()?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(io::Error::other("serve un file ordinario senza collegamenti"));
    }
    Ok(file)
}

/// Esclude anche le giunzioni nelle cartelle del percorso. Controlla
/// l'ultimo componente sullo stesso handle usato per la lettura.
#[cfg(windows)]
pub fn apri_senza_collegamenti(p: &Path) -> io::Result<std::fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Component;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT};

    if !p.is_absolute() {
        return Err(io::Error::other("serve un percorso assoluto"));
    }
    let mut dir = std::path::PathBuf::new();
    for componente in p.parent().ok_or_else(|| io::Error::other("manca il nome del file"))?.components() {
        dir.push(componente);
        match componente {
            Component::Prefix(_) | Component::RootDir => continue,
            Component::Normal(_) => (),
            _ => return Err(io::Error::other("percorso non valido")),
        }
        if std::fs::symlink_metadata(&dir)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("collegamento o giunzione nel percorso"));
        }
    }
    let file = std::fs::File::options().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(p)?;
    verifica_file_ordinario(&file)?;
    Ok(file)
}

/// Verifica l'oggetto aperto senza seguire l'ultimo collegamento, anche quando
/// l'handle serve a cambiare l'ACL anziché a leggere il file.
#[cfg(windows)]
pub(crate) fn verifica_file_ordinario(file: &std::fs::File) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_TYPE_DISK,
        GetFileInformationByHandle, GetFileType,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: il file resta aperto durante le chiamate e info è scrivibile.
    unsafe {
        if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        if GetFileType(file.as_raw_handle()) != FILE_TYPE_DISK
            || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
            || info.nNumberOfLinks != 1
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "serve un file ordinario senza collegamenti"));
        }
    }
    Ok(())
}

/// Sostituisce un file esistente con un temporaneo chiuso nella stessa cartella.
/// ReplaceFileW conserva la DACL dell'originale. Il flag zero rende vincolante la copia dei permessi.
#[cfg(windows)]
pub fn sostituisci_con_permessi(originale: &Path, temporaneo: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

    apri_senza_collegamenti(originale)?;
    apri_senza_collegamenti(temporaneo)?;
    let largo = |p: &Path| p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let (a, b) = (largo(originale), largo(temporaneo));
    // SAFETY: percorsi terminati da zero e validi per tutta la chiamata.
    if unsafe { ReplaceFileW(a.as_ptr(), b.as_ptr(), null(), 0, null(), null()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn permessi() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        std::fs::write(&f, "x").unwrap();
        super::solo_utente(&f).unwrap();
        assert_eq!(super::bit(&f), 0o600);
        assert!(!super::e_eseguibile(&f));
        super::eseguibile(&f).unwrap();
        assert!(super::e_eseguibile(&f));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn accetta_solo_file_ordinari_senza_collegamenti() {
        use windows_sys::Win32::Foundation::ERROR_PRIVILEGE_NOT_HELD;

        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("file");
        fs::write(&p, "prova").unwrap();
        assert_eq!(io::read_to_string(apri_senza_collegamenti(&p).unwrap()).unwrap(), "prova");
        assert!(apri_senza_collegamenti(d.path()).is_err());
        let link = d.path().join("simbolico");
        match std::os::windows::fs::symlink_file(&p, &link) {
            Ok(()) => assert!(apri_senza_collegamenti(&link).is_err()),
            // Senza il privilegio richiesto da Windows si prova comunque il collegamento fisico.
            Err(e) if e.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD as i32) => {}
            Err(e) => panic!("{e}"),
        }
        fs::hard_link(&p, d.path().join("fisico")).unwrap();
        assert!(apri_senza_collegamenti(&p).is_err());
    }

    #[test]
    fn la_sostituzione_conserva_i_permessi_espliciti() {
        use crate::gabbia::{Accesso, Gabbia, voci_per};

        let d = tempfile::tempdir().unwrap();
        let originale = d.path().join("originale");
        let temporaneo = d.path().join("temporaneo");
        fs::write(&temporaneo, "nuovo").unwrap();
        assert!(sostituisci_con_permessi(&originale, &temporaneo).is_err());
        assert!(!originale.exists());
        fs::write(&originale, "vecchio").unwrap();
        let mut gabbia = Gabbia::nuova(false, d.path()).unwrap();
        gabbia.concedi(&originale, Accesso::Lettura).unwrap();
        let sid = gabbia.sid();
        assert_eq!(voci_per(&temporaneo, &sid).unwrap(), 0);
        sostituisci_con_permessi(&originale, &temporaneo).unwrap();
        assert_eq!(fs::read_to_string(&originale).unwrap(), "nuovo");
        assert!(!temporaneo.exists());
        assert_eq!(voci_per(&originale, &sid).unwrap(), 1);
    }
}
