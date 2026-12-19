//! Stato del custode su disco: quali sessioni riprendere dopo un riavvio.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessioneSalvata {
    pub id: u64,
    pub cartella: PathBuf,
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
}

impl Default for StatoFile {
    fn default() -> Self {
        StatoFile { versione: 1, prossimo_id: 1, sessioni: Vec::new(), standby: Vec::new() }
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
                eprintln!("stato illeggibile, messo da parte: {}", p.display());
                StatoFile::default()
            }
        }
    }

    /// Scrittura atomica: file temporaneo e poi `rename`.
    pub fn salva(&self, p: &Path) -> io::Result<()> {
        let tmp = p.with_extension(format!("json.{}.nuovo", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, p)
    }
}
