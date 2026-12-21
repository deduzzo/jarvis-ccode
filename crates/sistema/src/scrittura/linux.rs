//! Linux conserva i montaggi dell'utente, inclusi /run, /tmp e i dispositivi della PTY.

use crate::sola_lettura::{BWRAP_FIDATI, bwrap_fidato, testo};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn comando(
    basi: &[PathBuf], progetto: Option<&Path>, dati: &Path, programma: &Path, args: Vec<String>,
) -> io::Result<(PathBuf, Vec<String>)> {
    let bwrap = bwrap_fidato(&BWRAP_FIDATI.map(Path::new)).ok_or_else(|| {
        // Solo questo caso (bubblewrap non installato) ammette il ripiego con avviso: ogni
        // altro errore della gabbia ferma l'avvio.
        io::Error::new(io::ErrorKind::NotFound, super::MotoreAssente("la gabbia richiede bubblewrap di sistema"))
    })?;
    let mut opzioni = ["--dev-bind", "/", "/", "--unshare-pid"].map(String::from).to_vec();
    // Il kernel rifiuta rename e rmdir sui punti di montaggio (EBUSY).
    // Rimonta ogni genitore su sé stesso con gli stessi diritti della radice,
    // prima dei figli, senza riaprire percorsi già coperti dalla sola lettura.
    let genitori = super::genitori(basi, dati);
    for p in &genitori {
        if !p.starts_with(dati) && !basi.iter().any(|b| p.starts_with(b)) {
            let p = testo(p)?;
            opzioni.extend(["--dev-bind", p, p].map(String::from));
        }
    }
    for base in basi {
        let p = testo(base)?;
        opzioni.extend(["--ro-bind", p, p].map(String::from));
    }
    // La sorgente del bind è sul sistema ospite. Il chiamante ha già
    // verificato che il progetto sia strettamente interno a una base.
    if let Some(progetto) = progetto {
        let p = testo(progetto)?;
        opzioni.extend(["--bind", p, p].map(String::from));
        // Anche i dati del custode possono trovarsi dentro il progetto.
        // Fissa i loro genitori solo dopo aver rimontato il progetto.
        for g in genitori {
            if g != progetto && g.starts_with(progetto) {
                let g = testo(g)?;
                opzioni.extend(["--bind", g, g].map(String::from));
            }
        }
    }
    // La sola lettura impedisce di modificare i dati ma permette connect().
    // Copri la presa dei comandi e la chiave, lasciando disponibile segnali.sock.
    let custode = dati.join("custode.sock");
    let chiave = dati.join(crate::ipc::CHIAVE_COMANDI);
    opzioni.extend(["--ro-bind", testo(dati)?, testo(dati)?, "--ro-bind", "/dev/null", testo(&custode)?].map(String::from));
    if chiave.try_exists()? {
        opzioni.extend(["--ro-bind", "/dev/null", testo(&chiave)?].map(String::from));
    }
    super::bus::isola(dati, &mut opzioni)?;
    // Monta per ultimo il /proc privato. Nessun bind dell'ospite deve
    // ripristinare i riferimenti ai processi e ai montaggi esterni.
    opzioni.extend(["--proc", "/proc", "--"].map(String::from));

    // Prova i montaggi effettivi prima di affidare a bwrap il comando della PTY.
    let prova = Command::new(&bwrap).args(&opzioni).arg("/usr/bin/true").output()
        .map_err(|e| io::Error::new(io::ErrorKind::Unsupported, format!("avvio di bubblewrap: {e}")))?;
    if !prova.status.success() {
        return Err(io::Error::new(io::ErrorKind::Unsupported, format!(
            "gabbia di sistema non disponibile (bubblewrap): {}", String::from_utf8_lossy(&prova.stderr).trim()
        )));
    }
    opzioni.push(testo(programma)?.into());
    opzioni.extend(args);
    Ok((bwrap, opzioni))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn protegge_i_dati_anche_dentro_il_montaggio_scrivibile() {
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let casa = d.path().canonicalize().unwrap();
        let base = casa.join("dev");
        let repo = base.join("api");
        let dati = repo.join("dati custode");
        fs::create_dir_all(&dati).unwrap();
        fs::write(dati.join("stato"), "prova").unwrap();
        let agente = casa.join("agente.sock");
        let _segnali = crate::ipc::ascolta(&dati.join("segnali.sock")).unwrap();
        let _custode = crate::ipc::ascolta(&dati.join("custode.sock")).unwrap();
        let _agente = crate::ipc::ascolta(&agente).unwrap();
        let script = r#"
            echo ok > /dev/null && echo ok > prova || exit 1
            test -S "$SSH_AUTH_SOCK" || exit 2
            cd "dati custode" || exit 3
            test -S segnali.sock && test ! -S custode.sock || exit 4
            test "$(cat stato)" = prova || exit 5
            (echo no > stato) && exit 6
            exit 0
        "#;
        let c = comando(&[base], Some(&repo), &dati, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
        let Some((p, args)) = crate::scrittura::per_prova(c) else { return };
        let o = Command::new(p).args(args).current_dir(&repo)
            .env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &casa)
            .env("SSH_AUTH_SOCK", &agente).output().unwrap();
        assert!(o.status.success(), "{o:?}");
        assert_eq!(fs::read_to_string(repo.join("prova")).unwrap(), "ok\n");
    }
}
