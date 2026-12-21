//! Identità locale della finestra, del ponte e di regia esterno. Solo sulla
//! presa dei comandi, una riga prima delle richieste. Mai nell'ambiente,
//! negli argomenti o fra i messaggi che possono arrivare dal telefono.

use crate::Segreto;
use sistema::ipc::Flusso;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

pub const FILE: &str = sistema::ipc::CHIAVE_COMANDI;
const INIZIO: &str = "{\"comandi\":\"";
const FINE: &str = "\"}";
const LUNGHEZZA: usize = INIZIO.len() + 64 + FINE.len();

/// Il custode ha già preso il lock ed è l'unico a poter rinnovare il
/// segreto. Nessun nome provvisorio leggibile dalla gabbia. In caso di
/// arresto improvviso si rimuove il vecchio nome senza seguirlo.
pub fn rinnova(dati: &Path) -> io::Result<Segreto> {
    let mut segreto = [0; 32];
    getrandom::fill(&mut segreto).map_err(|e| io::Error::other(e.to_string()))?;
    let riga = format!("{INIZIO}{}{FINE}", hex::encode(segreto));
    let file = dati.join(FILE);
    if let Err(e) = fs::remove_file(&file)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(e);
    }
    let mut opzioni = fs::OpenOptions::new();
    opzioni.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opzioni.mode(0o600);
    }
    writeln!(opzioni.open(file)?, "{riga}")?;
    Ok(riga.into())
}

/// Rilegge la chiave a ogni collegamento: dopo un riavvio è cambiata.
pub fn saluto(dati: &Path) -> io::Result<Segreto> {
    let file = sistema::file::apri_senza_collegamenti(&dati.canonicalize()?.join(FILE))?;
    let mut riga = String::new();
    file.take(LUNGHEZZA as u64 + 2).read_to_string(&mut riga)?;
    if riga.len() != LUNGHEZZA + 1
        || !riga.strip_suffix('\n').and_then(|s| s.strip_prefix(INIZIO)).and_then(|s| s.strip_suffix(FINE))
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "chiave del custode non valida"));
    }
    Ok(riga.into())
}

pub fn collega(dati: &Path) -> io::Result<Flusso> {
    let mut s = sistema::ipc::collega(&dati.join("custode.sock"))?;
    s.write_all(saluto(dati)?.as_bytes())?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_una_riga_dal_file_privato() {
        let d = tempfile::tempdir().unwrap();
        let dati = d.path();
        let file = dati.join(FILE);
        assert!(saluto(dati).is_err());
        let primo = rinnova(dati).unwrap();
        let riga = saluto(dati).unwrap();
        assert!(riga.strip_suffix('\n') == Some(&*primo));
        assert!(!format!("{riga:?}").contains(&*primo));
        fs::write(&file, format!("{}{{\"op\":\"elenco\"}}\n", &*riga)).unwrap();
        assert!(saluto(dati).is_err());
        let altro = dati.join("altro");
        fs::hard_link(&file, &altro).unwrap();
        let nuova = rinnova(dati).unwrap();
        assert_ne!(nuova, primo);
        assert!(fs::read_to_string(&altro).unwrap().starts_with(&*primo));
        assert!(saluto(dati).unwrap().strip_suffix('\n') == Some(&*nuova));
    }
}
