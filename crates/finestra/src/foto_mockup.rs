//! La scheda e la foto della variante scelta nel pannello del mockup.

use protocollo::{EsitoMockup, InfoMockup};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn nome_foto(mockup: u64, ora: Duration) -> String {
    format!("m{mockup}-{}.png", ora.as_millis())
}

/// Solo i dati della scelta. Il commento resta nella risposta alla sessione.
fn scheda(info: &InfoMockup, nome: &str, esito: &EsitoMockup, ora: Duration) -> Option<serde_json::Value> {
    let (esito, variante) = match esito {
        EsitoMockup::Approvato { variante } => ("approvato", variante),
        EsitoMockup::Modifica { variante, .. } => ("modifica", variante),
        EsitoMockup::Rimandato => return None,
    };
    Some(serde_json::json!({
        "domanda": info.domanda, "variante": variante, "esito": esito,
        "ora": ora.as_secs(), "id": info.id, "nome": nome
    }))
}

/// Salva subito la scheda, anche se la foto non arriverà.
pub fn prepara(dati: &Path, info: &InfoMockup, nome: &str, esito: &EsitoMockup, ora: Duration) -> io::Result<Option<PathBuf>> {
    let Some(scheda) = scheda(info, nome, esito, ora) else { return Ok(None) };
    let cartella = dati.join("foto-mockup");
    let mut crea = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        crea.mode(0o700);
    }
    crea.recursive(true).create(&cartella)?;
    verifica_cartella(&cartella)?;
    sistema::file::cartella_solo_utente(&cartella)?;
    let foto = cartella.join(nome_foto(info.mockup, ora));
    scrivi(&foto.with_extension("json"), &serde_json::to_vec(&scheda)?)?;
    Ok(Some(foto))
}

fn verifica_cartella(cartella: &Path) -> io::Result<()> {
    if !cartella.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("per la foto serve una cartella, senza collegamenti"));
    }
    Ok(())
}

/// File privato nella stessa cartella, rinominato solo a scrittura finita.
pub fn scrivi(percorso: &Path, dati: &[u8]) -> io::Result<()> {
    let cartella = percorso.parent().ok_or_else(|| io::Error::other("manca la cartella della foto"))?;
    // Tra la scheda e la risposta di WebKit la cartella può essere cambiata.
    verifica_cartella(cartella)?;
    let mut tmp = tempfile::NamedTempFile::new_in(cartella)?;
    sistema::file::solo_utente(tmp.path())?;
    tmp.write_all(dati)?;
    tmp.persist(percorso)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::Variante;

    fn info() -> InfoMockup {
        InfoMockup {
            mockup: 17,
            id: 8,
            domanda: "Quale preferisci?".into(),
            varianti: vec![Variante { nome: "Blu".into(), url: "http://localhost:3000".into() }],
        }
    }

    #[test]
    fn nome_con_millisecondi_dal_1970() {
        assert_eq!(nome_foto(17, Duration::from_millis(1_234_567)), "m17-1234567.png");
        assert_eq!(nome_foto(1, Duration::ZERO), "m1-0.png");
    }

    #[test]
    fn modifica_senza_commento_anche_se_la_foto_manca() {
        let d = tempfile::tempdir().unwrap();
        let esito = EsitoMockup::Modifica { variante: "Blu".into(), commento: "Più spazio, grazie".into() };
        let foto = prepara(d.path(), &info(), "Caffè", &esito, Duration::from_millis(1_234_567)).unwrap().unwrap();
        assert_eq!(foto, d.path().join("foto-mockup/m17-1234567.png"));
        assert!(!foto.exists());
        let dati = fs::read(foto.with_extension("json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&dati).unwrap(),
            serde_json::json!({
                "domanda": "Quale preferisci?", "variante": "Blu", "esito": "modifica",
                "ora": 1234, "id": 8, "nome": "Caffè"
            })
        );
    }

    #[test]
    fn approvazione_con_scheda_e_foto_private() {
        let d = tempfile::tempdir().unwrap();
        let esito = EsitoMockup::Approvato { variante: "Blu".into() };
        let foto = prepara(d.path(), &info(), "Prova", &esito, Duration::ZERO).unwrap().unwrap();
        let scheda = foto.with_extension("json");
        let dati: serde_json::Value = serde_json::from_slice(&fs::read(&scheda).unwrap()).unwrap();
        assert_eq!(dati["esito"], "approvato");
        scrivi(&foto, b"immagine").unwrap();
        assert_eq!(fs::read(&foto).unwrap(), b"immagine");
        let cartella = d.path().join("foto-mockup");
        assert_eq!(fs::read_dir(&cartella).unwrap().count(), 2);
        #[cfg(unix)]
        {
            assert_eq!(sistema::file::bit(&cartella), 0o700);
            assert_eq!(sistema::file::bit(&scheda), 0o600);
            assert_eq!(sistema::file::bit(&foto), 0o600);
        }
    }

    #[test]
    fn la_scrittura_sostituisce_il_file_in_un_colpo_solo() {
        let d = tempfile::tempdir().unwrap();
        let foto = d.path().join("m1-0.png");
        fs::write(&foto, b"prima").unwrap();
        let prima = fs::File::open(&foto).unwrap();
        scrivi(&foto, b"dopo").unwrap();
        assert_eq!(fs::read(&foto).unwrap(), b"dopo");
        assert_eq!(std::io::read_to_string(prima).unwrap(), "prima");
    }

    #[test]
    fn rimanda_non_crea_nulla() {
        let d = tempfile::tempdir().unwrap();
        assert!(prepara(d.path(), &info(), "Prova", &EsitoMockup::Rimandato, Duration::ZERO).unwrap().is_none());
        assert!(!d.path().join("foto-mockup").exists());
    }

    #[cfg(unix)]
    #[test]
    fn non_scrive_attraverso_un_collegamento() {
        let d = tempfile::tempdir().unwrap();
        let fuori = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(fuori.path(), d.path().join("foto-mockup")).unwrap();
        let esito = EsitoMockup::Approvato { variante: "Blu".into() };
        assert!(prepara(d.path(), &info(), "Prova", &esito, Duration::ZERO).is_err());
        assert_eq!(fs::read_dir(fuori.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn ricontrolla_la_cartella_quando_arriva_la_foto() {
        let d = tempfile::tempdir().unwrap();
        let fuori = tempfile::tempdir().unwrap();
        let esito = EsitoMockup::Approvato { variante: "Blu".into() };
        let foto = prepara(d.path(), &info(), "Prova", &esito, Duration::ZERO).unwrap().unwrap();
        let cartella = d.path().join("foto-mockup");
        fs::rename(&cartella, d.path().join("prima")).unwrap();
        std::os::unix::fs::symlink(fuori.path(), cartella).unwrap();
        assert!(scrivi(&foto, b"immagine").is_err());
        assert_eq!(fs::read_dir(fuori.path()).unwrap().count(), 0);
    }
}
