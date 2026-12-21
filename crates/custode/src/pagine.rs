//! Selezione della trascrizione sul Mac e aggiornamenti della pagina più recente.
use crate::conversazione::{self, Formato};
use crate::server::{Condiviso, blocca};
use protocollo::Evento;
use std::fs::File;
use std::path::{Path, PathBuf};

fn codex(radice: &Path, uuid: &str, hook: Option<PathBuf>) -> Option<PathBuf> {
    let radice = radice.canonicalize().ok()?;
    if !uuid::Uuid::try_parse(uuid).is_ok_and(|id| id.to_string() == uuid) {
        return None;
    }
    let fine = format!("-{uuid}.jsonl");
    let valido = |p: &PathBuf| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(&fine))
            && p.strip_prefix(&radice).is_ok_and(crate::temporanee::rollout)
            && p.is_file()
    };
    hook.filter(valido)
        .or_else(|| crate::trascrizione::file_codex(&radice, uuid).filter(valido))
}

fn goose(radice: &Path, uuid: &str, sessione: Option<&str>) -> Option<PathBuf> {
    let radice = radice.canonicalize().ok()?;
    // Solo un JSONL identificato dal nome di avvio o dall'id ricevuto
    // dall'hook. Non apriamo il database di tutte le sessioni.
    let nome = format!("regia-{uuid}");
    sessione
        .into_iter()
        .chain([nome.as_str()])
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')))
        .map(|s| radice.join(format!("{s}.jsonl")))
        .find(|p| p.is_file())
}

fn apri(st: &Condiviso, id: u64) -> Option<(File, Formato)> {
    let s = st.trova(id)?;
    if s.libera || (!s.codex && uuid::Uuid::try_parse(&s.uuid).is_err()) {
        return None;
    }
    let hook = blocca(&st.allarmi).trascrizione(id);
    let (percorso, formato) = if let Some(radice) = &s.turni_codex {
        let uuid = blocca(&s.uuid_codex).clone()?;
        (codex(radice, &uuid, hook)?, Formato::Codex)
    } else if s.goose {
        let radice = sistema::cartelle::casa().join(".local/share/goose/sessions");
        let sessione = blocca(&st.allarmi).id_sessione(id);
        (goose(&radice, &s.uuid, sessione.as_deref())?, Formato::Goose)
    } else {
        let radice = st.cfg.conversazioni.canonicalize().ok()?;
        let nome = format!("{}.jsonl", s.uuid);
        // Il profilo privato di Claude può rimandare alla cartella projects
        // condivisa. Risolvi la cartella, mai un collegamento sul file.
        let file = hook
            .and_then(|p| {
                let dir = p.parent()?.canonicalize().ok()?;
                (dir.starts_with(&radice) && p.file_name()? == nome.as_str()).then(|| dir.join(&nome))
            })
            .filter(|p| p.is_file())
            .or_else(|| crate::revisioni::conversazione(&radice, &s.uuid))?;
        (file, Formato::Claude)
    };
    Some((sistema::file::apri_senza_collegamenti(&percorso).ok()?, formato))
}

/// La versione si calcola prima di leggere. Un append durante la lettura
/// produrrà al più un aggiornamento in più al giro successivo.
fn versione(file: &File) -> Option<String> {
    let m = file.metadata().ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{}-{}", m.len(), t.as_nanos()))
}

pub(crate) fn errore(id: u64, prima: Option<String>, motivo: &str) -> Evento {
    Evento::Conversazione {
        id,
        prima: prima.filter(|s| s.len() <= 64),
        versione: String::new(),
        precedente: None,
        messaggi: Vec::new(),
        errore: Some(motivo.into()),
    }
}

pub(crate) fn pagina(st: &Condiviso, id: u64, prima: Option<String>, nota: Option<String>) -> Option<Evento> {
    if prima.as_ref().is_some_and(|s| s.len() > 64) {
        return Some(errore(id, None, "Pagina non valida"));
    }
    let Some((file, formato)) = apri(st, id) else {
        return Some(errore(id, prima, "Conversazione non disponibile"));
    };
    let versione = versione(&file).unwrap_or_default();
    if prima.is_none() && !versione.is_empty() && nota.as_ref() == Some(&versione) {
        return None;
    }
    Some(match conversazione::leggi(file, formato, prima.as_deref()) {
        Ok((messaggi, precedente)) => Evento::Conversazione {
            id,
            prima,
            versione,
            precedente,
            messaggi,
            errore: None,
        },
        Err(_) => errore(id, prima, "Impossibile leggere la conversazione"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const UUID: &str = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

    #[test]
    fn rollout_della_sessione_anche_nel_profilo_privato() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let radice = base.join("codex/sessions");
        let file = radice.join(format!("2026/12/21/rollout-2026-12-21T11-00-00-{UUID}.jsonl"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "").unwrap();
        let estraneo = base.join(file.file_name().unwrap());
        fs::write(&estraneo, "").unwrap();
        assert_eq!(codex(&radice, UUID, Some(estraneo)), Some(file.clone()));
        assert_eq!(codex(&radice, UUID, None), Some(file.clone()));
        assert_eq!(codex(&radice, "f4a5b", Some(file)), None);
    }

    #[test]
    fn goose_solo_il_file_della_sessione() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let file = base.join(format!("regia-{UUID}.jsonl"));
        assert_eq!(goose(&base, UUID, None), None);
        let altra = base.join("regia-altra.jsonl");
        fs::write(&altra, "").unwrap();
        assert_eq!(goose(&base, UUID, altra.to_str()), None);
        let identita = base.join("20261220_4.jsonl");
        fs::write(&identita, "").unwrap();
        assert_eq!(goose(&base, UUID, Some("20261220_4")), Some(identita));
        fs::write(&file, "").unwrap();
        assert_eq!(goose(&base, UUID, None), Some(file));
    }

    #[cfg(unix)]
    #[test]
    fn conversazione_segue_hook_e_append_senza_ripetere_la_stessa_coda() {
        use crate::server::{blocca, custode_di_prova};
        use std::io::Write;
        use std::time::Instant;
        let d = tempfile::tempdir().unwrap();
        let cu = custode_di_prova(d.path());
        let st = &cu.st;
        let s = st.apri(7, d.path(), UUID, false).unwrap();
        blocca(&st.sessioni).push(s);
        let file = st.cfg.conversazioni.join("progetto").join(format!("{UUID}.jsonl"));
        let hook = |p: &Path| blocca(&st.allarmi).hook(7, &serde_json::json!({"transcript_path":p}), Instant::now());
        let fuori = d.path().join(format!("{UUID}.jsonl"));
        fs::write(&fuori, r#"{"type":"user","message":{"content":"estraneo"}}"#).unwrap();
        hook(&fuori);
        let indisponibile = |e| assert!(matches!(e, Some(Evento::Conversazione { errore: Some(_), messaggi, .. }) if messaggi.is_empty()));
        indisponibile(pagina(st, 7, None, None));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&fuori, &file).unwrap();
        hook(&file);
        indisponibile(pagina(st, 7, None, None));
        fs::remove_file(&file).unwrap();
        let mut f = fs::File::create(&file).unwrap();
        writeln!(f, "{}", serde_json::json!({"type":"user","message":{"content":"ciao"}})).unwrap();
        indisponibile(pagina(st, 8, None, None));
        let Some(Evento::Conversazione {
            id: 7,
            versione,
            messaggi,
            errore: None,
            ..
        }) = pagina(st, 7, None, None)
        else {
            panic!()
        };
        assert_eq!(messaggi[0].testo, "ciao");
        assert_eq!(pagina(st, 7, None, Some(versione.clone())), None);
        writeln!(
            f,
            "{}",
            serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text":"novità"}]}})
        )
        .unwrap();
        let Some(Evento::Conversazione {
            versione: nuova, messaggi, ..
        }) = pagina(st, 7, None, Some(versione.clone()))
        else {
            panic!()
        };
        assert_ne!(nuova, versione);
        assert_eq!(messaggi[1].testo, "novità");
        let errore = pagina(st, 7, Some("A".repeat(100_000)), None).unwrap();
        assert!(serde_json::to_vec(&errore).unwrap().len() < 1024);
    }
}
