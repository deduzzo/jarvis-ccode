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
    /// Codex sceglie l'id della conversazione. L'UUID sopra identifica la cartella di lavoro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_codex: Option<String>,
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
    /// Ripartenza senza togliere la tessera. In caso di arresto resta in standby col nuovo ruolo.
    #[serde(skip)]
    pub cambio_ruolo: bool,
    /// La cartella resta prenotata mentre si prepara la PTY, anche se il modello tarda a caricarsi.
    #[serde(skip)]
    pub in_avvio: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatoFile {
    pub versione: u32,
    /// Prima del collegamento della finestra anche le sessioni ripristinate
    /// devono conoscere le basi. None per i file anteriori a questo campo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radici: Option<Vec<PathBuf>>,
    /// L'utente vuole confermare la prima domanda fra due sessioni.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conferma_domande: bool,
    pub prossimo_id: u64,
    pub sessioni: Vec<SessioneSalvata>,
    /// Anche il coordinatore e le sessioni passate in standby mantengono lo stesso id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub interrotte: std::collections::BTreeSet<u64>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub bozze: std::collections::BTreeMap<u64, String>,
    #[serde(default)]
    pub standby: Vec<InStandby>,
    /// Schede delle sessioni salvate e in standby, per id.
    #[serde(default)]
    pub schede: std::collections::BTreeMap<u64, protocollo::Scheda>,
    #[serde(default)]
    pub coordinatore: Option<CoordSalvato>,
    /// Permessi e domande aperti; al riavvio tornano solo le domande (vedi `richieste::Registro::ripristina`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub richieste: Vec<crate::richieste::Salvata>,
    /// Mockup aperti, in attesa dell'utente.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mockup: Vec<protocollo::InfoMockup>,
    /// Messaggi fra sessioni non ancora arrivati.
    #[serde(default, skip_serializing_if = "crate::messaggi::Messaggi::vuoto")]
    pub messaggi: crate::messaggi::Messaggi,
}

impl Default for StatoFile {
    fn default() -> Self {
        StatoFile {
            versione: 1,
            radici: None,
            conferma_domande: false,
            prossimo_id: 1,
            sessioni: Vec::new(),
            interrotte: Default::default(),
            bozze: Default::default(),
            standby: Vec::new(),
            schede: Default::default(),
            coordinatore: None,
            richieste: Vec::new(),
            mockup: Vec::new(),
            messaggi: Default::default(),
        }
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

    #[test]
    fn ibernazione_vecchio_stato_e_ritorno_da_disco() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("stato.json");
        let prima = r#"{"versione":1,"prossimo_id":5,"sessioni":[{"id":4,"cartella":"/tmp/x","uuid":"u"}]}"#;
        std::fs::write(&p, prima).unwrap();
        let vecchio = StatoFile::carica(&p);
        assert_eq!(vecchio.sessioni[0].id, 4);
        let mut nuovo = serde_json::to_value(&vecchio).unwrap();
        assert!(nuovo.get("interrotte").is_none() && nuovo.get("bozze").is_none());
        nuovo["interrotte"] = serde_json::json!([4]);
        nuovo["bozze"] = serde_json::json!({"4": "Prova è\nancora qui"});
        std::fs::write(&p, nuovo.to_string()).unwrap();
        StatoFile::carica(&p).salva(&p).unwrap();
        assert_eq!(serde_json::to_value(StatoFile::carica(&p)).unwrap(), nuovo);
    }

    /// Richieste e mockup aperti passano dal file; un file vecchio, senza, si legge ancora.
    #[test]
    fn richieste_e_mockup_nel_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("stato.json");
        let domanda = protocollo::TipoRichiesta::Domanda {
            domande: vec![protocollo::DomandaClaude { testo: "Quale?".into(), intestazione: "Q".into(), opzioni: vec!["A".into()], multipla: false }],
        };
        let s = StatoFile {
            richieste: vec![crate::richieste::Salvata { richiesta: 4, sessione: 2, tipo: domanda }],
            mockup: vec![protocollo::InfoMockup { mockup: 3, id: 2, domanda: "Layout?".into(), varianti: vec![protocollo::Variante { nome: "A".into(), url: "http://localhost/".into() }] }],
            ..Default::default()
        };
        s.salva(&p).unwrap();
        assert_eq!(StatoFile::carica(&p), s);
        std::fs::write(&p, r#"{"versione":1,"prossimo_id":5,"sessioni":[]}"#).unwrap();
        let vecchio = StatoFile::carica(&p);
        assert!(vecchio.richieste.is_empty() && vecchio.mockup.is_empty() && vecchio.prossimo_id == 5);
    }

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
