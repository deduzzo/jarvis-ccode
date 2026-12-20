//! Stato del custode su disco: quali sessioni riprendere dopo un riavvio.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessioneSalvata {
    pub id: u64,
    pub cartella: PathBuf,
    pub uuid: String,
    #[serde(default)]
    pub sola_lettura: bool,
    /// Sessione con un modello locale: riparte con lo stesso.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<crate::locale::Locale>,
    /// Sessione Codex: `uuid` è l'id della conversazione Codex (vuoto se non era ancora noto).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub codex: bool,
    /// Sessione Goose: il nome del suo profilo; la conversazione è la sessione Goose `regia-<uuid>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goose_impronta: Option<String>,
    /// Le cartelle della memoria di Claude Code che la sessione può scrivere, decise alla sua
    /// creazione (vedi `hook::memorie_di_claude`): alla ripresa non si ricalcolano.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memorie: Option<Vec<String>>,
}

/// Il coordinatore da riavviare con il custode.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CoordSalvato {
    pub modo: protocollo::ModoCoordinatore,
    pub voce: bool,
    pub id: u64,
    pub uuid: String,
}

/// Una sessione chiusa per liberare memoria: si riprende con lo stesso id e la stessa conversazione.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InStandby {
    #[serde(flatten)]
    pub sessione: SessioneSalvata,
    #[serde(default)]
    pub liberati_mb: Option<u32>,
    /// Ripresa chiesta mentre si stava ancora chiudendo: riparte appena è uscita.
    #[serde(skip)]
    pub riprendi: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatoFile {
    pub versione: u32,
    pub prossimo_id: u64,
    pub sessioni: Vec<SessioneSalvata>,
    #[serde(default)]
    pub standby: Vec<InStandby>,
    /// Schede delle sessioni salvate e in standby, per id.
    #[serde(default)]
    pub schede: std::collections::BTreeMap<u64, protocollo::Scheda>,
    #[serde(default)]
    pub coordinatore: Option<CoordSalvato>,
}

impl Default for StatoFile {
    fn default() -> Self {
        StatoFile { versione: 1, prossimo_id: 1, sessioni: Vec::new(), standby: Vec::new(), schede: Default::default(), coordinatore: None }
    }
}

impl StatoFile {
    /// File assente: vuoto. File rotto: vuoto, e il file viene rinominato `.rotto` per non perderlo.
    pub fn carica(p: &Path) -> StatoFile {
        let Ok(testo) = std::fs::read_to_string(p) else { return StatoFile::default() };
        match serde_json::from_str::<StatoFile>(&testo) {
            Ok(s) if s.versione == 1 => s,
            _ => {
                let _ = std::fs::rename(p, p.with_extension("json.rotto"));
                protocollo::guaio!("stato illeggibile, messo da parte: {}", p.display());
                StatoFile::default()
            }
        }
    }

    /// Scrittura atomica: file temporaneo e poi `rename`. Ogni chiamata ha il suo temporaneo.
    pub fn salva(&self, p: &Path) -> io::Result<()> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = p.with_extension(format!("json.{}.{n}.nuovo", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, p)
    }
}

#[cfg(test)]
mod tests_concorrenza {
    use super::*;

    /// Più fili salvano insieme: il file resta sempre leggibile.
    #[test]
    fn salvataggi_concorrenti() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("stato.json");
        let fili: Vec<_> = (0..8)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || {
                    let s = StatoFile {
                        prossimo_id: i,
                        sessioni: (0..200).map(|j| SessioneSalvata { id: j, cartella: format!("/c/{i}/{j}").into(), uuid: "u".repeat(36), sola_lettura: false, locale: None, codex: false, goose: None, goose_impronta: None, memorie: None }).collect(),
                        ..Default::default()
                    };
                    for _ in 0..30 {
                        s.salva(&p).unwrap();
                        let t = std::fs::read_to_string(&p).unwrap();
                        assert!(serde_json::from_str::<StatoFile>(&t).is_ok(), "file rovinato");
                    }
                })
            })
            .collect();
        for f in fili {
            f.join().unwrap();
        }
    }
}
