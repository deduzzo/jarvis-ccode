//! Richieste aperte delle sessioni (permessi e domande di Claude): una sola risposta, scadenza,
//! chiusura quando la sessione riparte o esce. Nessuna logica di decisione: risponde solo l'utente.

use protocollo::{DomandaClaude, Esito, TipoRichiesta};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub const SCADENZA: Duration = Duration::from_secs(60);
/// Richieste aperte insieme da una sessione: oltre, l'hook non aspetta e decide il terminale.
pub const PER_SESSIONE: usize = 4;
const TESTO_MAX: usize = 300;

struct Aperta {
    sessione: u64,
    tipo: TipoRichiesta,
    da: Instant,
}

#[derive(Default)]
pub struct Registro {
    aperte: BTreeMap<u64, Aperta>,
    prossima: u64,
}

impl Registro {
    pub fn apri(&mut self, sessione: u64, tipo: TipoRichiesta, ora: Instant) -> Option<u64> {
        if self.aperte.values().filter(|a| a.sessione == sessione).count() >= PER_SESSIONE {
            return None;
        }
        self.prossima += 1;
        self.aperte.insert(self.prossima, Aperta { sessione, tipo, da: ora });
        Some(self.prossima)
    }

    /// La risposta dell'utente: vale solo la prima, entro la scadenza. Restituisce la sessione.
    pub fn rispondi(&mut self, n: u64, esito: Esito, ora: Instant) -> Result<u64, String> {
        let a = self.aperte.get(&n).ok_or("richiesta già chiusa")?;
        if ora.duration_since(a.da) > SCADENZA {
            // Resta nel registro: la toglie chi la aspetta o la pulizia, e lo annuncia.
            return Err("richiesta scaduta".into());
        }
        // La risposta deve essere del tipo giusto: «Consenti» non risponde a una domanda.
        match (&a.tipo, &esito) {
            (TipoRichiesta::Permesso { .. }, Esito::Consenti | Esito::Nega) => {}
            (TipoRichiesta::Domanda { domande }, Esito::Risposte { risposte }) if risposte.len() == domande.len() => {}
            _ => return Err("risposta non adatta alla richiesta".into()),
        }
        Ok(self.aperte.remove(&n).expect("appena letta").sessione)
    }

    /// Le richieste scadute, tolte dal registro.
    pub fn scadute(&mut self, ora: Instant) -> Vec<u64> {
        let via: Vec<u64> = self.aperte.iter().filter(|(_, a)| ora.duration_since(a.da) > SCADENZA).map(|(n, _)| *n).collect();
        for n in &via {
            self.aperte.remove(n);
        }
        via
    }

    /// Chiude tutte le richieste della sessione (è ripartita o è uscita).
    pub fn chiudi_sessione(&mut self, sessione: u64) -> Vec<u64> {
        let via: Vec<u64> = self.aperte.iter().filter(|(_, a)| a.sessione == sessione).map(|(n, _)| *n).collect();
        for n in &via {
            self.aperte.remove(n);
        }
        via
    }

    /// La sessione è andata avanti: chiude le richieste a cui l'evento risponde. Un nuovo prompt,
    /// la fine del turno o della sessione le chiudono tutte; un esito di strumento chiude solo
    /// quelle dello stesso strumento con lo stesso dettaglio (altri strumenti possono girare insieme).
    pub fn chiudi_per_evento(&mut self, sessione: u64, e: &serde_json::Value) -> Vec<u64> {
        let nome = e["hook_event_name"].as_str().unwrap_or_default();
        let tutte = matches!(nome, "UserPromptSubmit" | "Stop" | "StopFailure" | "SessionEnd" | "SessionStart");
        let esito = matches!(nome, "PostToolUse" | "PostToolUseFailure");
        if !tutte && !esito {
            return Vec::new();
        }
        let come_richiesta = {
            let mut p = e.clone();
            p["hook_event_name"] = "PermissionRequest".into();
            da_evento(&p)
        };
        let domanda = e["tool_name"].as_str() == Some("AskUserQuestion");
        let via: Vec<u64> = self
            .aperte
            .iter()
            .filter(|(_, a)| a.sessione == sessione)
            .filter(|(_, a)| {
                tutte
                    || match &a.tipo {
                        TipoRichiesta::Domanda { .. } => domanda,
                        t => Some(t) == come_richiesta.as_ref(),
                    }
            })
            .map(|(n, _)| *n)
            .collect();
        for n in &via {
            self.aperte.remove(n);
        }
        via
    }

    pub fn chiudi(&mut self, n: u64) -> bool {
        self.aperte.remove(&n).is_some()
    }

    pub fn ha_aperte(&self, sessione: u64) -> bool {
        self.aperte.values().any(|a| a.sessione == sessione)
    }

    /// Le aperte come le vede la finestra.
    pub fn info(&self, ora: Instant) -> Vec<protocollo::InfoRichiesta> {
        self.aperte
            .iter()
            .map(|(n, a)| protocollo::InfoRichiesta {
                richiesta: *n,
                id: a.sessione,
                aperta_da_s: ora.duration_since(a.da).as_secs() as u32,
                tipo: a.tipo.clone(),
            })
            .collect()
    }
}

/// Testo venuto dalla sessione: senza caratteri di controllo, accorciato.
pub fn pulito(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            c if c.is_whitespace() && c.is_control() => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .take(TESTO_MAX)
        .collect()
}

/// Dall'evento di un hook al tipo di richiesta; `None` se non è un permesso né una domanda.
pub fn da_evento(e: &serde_json::Value) -> Option<TipoRichiesta> {
    let strumento = e["tool_name"].as_str()?;
    let input = &e["tool_input"];
    match (e["hook_event_name"].as_str()?, strumento) {
        // La domanda passa dal PreToolUse; il suo eventuale permesso non è una richiesta a parte.
        ("PermissionRequest", "AskUserQuestion") => None,
        ("PermissionRequest", _) => {
            let dettaglio = ["command", "file_path", "notebook_path", "url", "pattern", "path"]
                .iter()
                .find_map(|k| input[*k].as_str().map(str::to_string))
                .unwrap_or_else(|| input.to_string());
            Some(TipoRichiesta::Permesso { strumento: pulito(strumento), dettaglio: pulito(&dettaglio) })
        }
        ("PreToolUse", "AskUserQuestion") => {
            let domande = input["questions"]
                .as_array()?
                .iter()
                .take(8)
                .map(|q| DomandaClaude {
                    testo: pulito(q["question"].as_str().unwrap_or_default()),
                    intestazione: pulito(q["header"].as_str().unwrap_or_default()),
                    opzioni: q["options"]
                        .as_array()
                        .map(|o| o.iter().take(12).filter_map(|x| x["label"].as_str()).map(pulito).collect())
                        .unwrap_or_default(),
                    multipla: q["multiSelect"].as_bool().unwrap_or(false),
                })
                .collect::<Vec<_>>();
            // Le risposte tornano a Claude indicizzate dal testo: due domande uguali non si distinguono.
            let uniche = domande.iter().map(|d| &d.testo).collect::<std::collections::HashSet<_>>().len() == domande.len();
            (!domande.is_empty() && uniche).then_some(TipoRichiesta::Domanda { domande })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn permesso() -> TipoRichiesta {
        TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "ls".into() }
    }

    #[test]
    fn una_sola_risposta() {
        let t = Instant::now();
        let mut r = Registro::default();
        let n = r.apri(7, permesso(), t).unwrap();
        assert_eq!(r.rispondi(n, Esito::Consenti, t), Ok(7));
        assert!(r.rispondi(n, Esito::Nega, t).is_err());
        assert!(r.rispondi(999, Esito::Nega, t).is_err());
        assert!(!r.ha_aperte(7));
    }

    #[test]
    fn scade_dopo_sessanta_secondi() {
        let t = Instant::now();
        let mut r = Registro::default();
        let a = r.apri(1, permesso(), t).unwrap();
        let b = r.apri(1, permesso(), t + Duration::from_secs(30)).unwrap();
        assert!(r.scadute(t + Duration::from_secs(59)).is_empty());
        assert_eq!(r.scadute(t + Duration::from_secs(61)), vec![a]);
        assert!(r.rispondi(a, Esito::Consenti, t + Duration::from_secs(61)).is_err());
        // Anche senza passare da `scadute`, una risposta tardiva non vale, e la richiesta resta
        // da chiudere (con l'annuncio) a chi la aspetta.
        assert!(r.rispondi(b, Esito::Consenti, t + Duration::from_secs(91)).is_err());
        assert!(r.chiudi(b));
    }

    #[test]
    fn chiude_alla_ripartenza() {
        let t = Instant::now();
        let mut r = Registro::default();
        let a = r.apri(1, permesso(), t).unwrap();
        let b = r.apri(2, permesso(), t).unwrap();
        assert_eq!(r.chiudi_sessione(1), vec![a]);
        assert!(r.ha_aperte(2) && !r.ha_aperte(1));
        assert_eq!(r.info(t).iter().map(|i| i.richiesta).collect::<Vec<_>>(), vec![b]);
    }

    #[test]
    fn chiusa_dall_esito_dello_stesso_strumento() {
        let t = Instant::now();
        let mut r = Registro::default();
        let a = r.apri(1, permesso(), t).unwrap();
        let altro = json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "pwd"}});
        assert!(r.chiudi_per_evento(1, &altro).is_empty());
        let stesso = json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}});
        assert!(r.chiudi_per_evento(2, &stesso).is_empty());
        assert_eq!(r.chiudi_per_evento(1, &stesso), vec![a]);
        let b = r.apri(1, permesso(), t).unwrap();
        assert_eq!(r.chiudi_per_evento(1, &json!({"hook_event_name": "Stop"})), vec![b]);
    }

    #[test]
    fn tetto_per_sessione() {
        let t = Instant::now();
        let mut r = Registro::default();
        for _ in 0..PER_SESSIONE {
            assert!(r.apri(1, permesso(), t).is_some());
        }
        assert!(r.apri(1, permesso(), t).is_none());
        assert!(r.apri(2, permesso(), t).is_some());
    }

    #[test]
    fn testo_ripulito() {
        assert_eq!(pulito("rm\x1b[2J -rf\n/tmp"), "rm[2J -rf /tmp");
        assert_eq!(pulito(&"x".repeat(400)).chars().count(), 300);
    }

    #[test]
    fn dagli_eventi_degli_hook() {
        let p = da_evento(&json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "touch\tx"}}));
        assert_eq!(p, Some(TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "touch x".into() }));
        let f = da_evento(&json!({"hook_event_name": "PermissionRequest", "tool_name": "Write", "tool_input": {"file_path": "/a/b.rs", "content": "..."}}));
        assert_eq!(f, Some(TipoRichiesta::Permesso { strumento: "Write".into(), dettaglio: "/a/b.rs".into() }));
        let d = da_evento(&json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
            {"question": "Colore?", "header": "Colore", "multiSelect": false, "options": [{"label": "Blu", "description": "freddo"}, {"label": "Rosso"}]}
        ]}}));
        assert_eq!(
            d,
            Some(TipoRichiesta::Domanda {
                domande: vec![DomandaClaude { testo: "Colore?".into(), intestazione: "Colore".into(), opzioni: vec!["Blu".into(), "Rosso".into()], multipla: false }]
            })
        );
        assert_eq!(da_evento(&json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})), None);
        let doppia = json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
            {"question": "Quale?", "header": "A", "options": [{"label": "x"}]},
            {"question": "Quale?", "header": "B", "options": [{"label": "y"}]}
        ]}});
        assert_eq!(da_evento(&doppia), None);
    }
}
