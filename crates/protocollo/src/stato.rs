//! Stato di una sessione ricavato dagli hook di Claude Code.

use serde_json::Value;
use std::collections::BTreeMap;

use crate::Sintesi;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatoSessione {
    pub vivo: bool,
    pub lavora: bool,
    /// Richieste aperte (permessi e domande). Chiave: nome dello strumento più input per i
    /// permessi (`PermissionRequest` non porta `tool_use_id`), `tool_use_id` per le domande.
    pub richieste: BTreeMap<String, u32>,
    /// Almeno un evento è arrivato.
    pub noto: bool,
    /// Sottoagenti avviati e non ancora finiti, per `agent_id`.
    pub sottoagenti: std::collections::BTreeSet<String>,
}

impl StatoSessione {
    /// Quanti sottoagenti lavorano ora.
    pub fn agenti(&self) -> usize {
        self.sottoagenti.len()
    }

    pub fn applica(&mut self, evento: &Value) {
        let Some(nome) = evento.get("hook_event_name").and_then(Value::as_str) else { return };
        let strumento = evento.get("tool_name").and_then(Value::as_str).unwrap_or("?");
        let chiave_input = || format!("{strumento} {}", evento.get("tool_input").unwrap_or(&Value::Null));
        let chiave_id = || evento.get("tool_use_id").and_then(Value::as_str).map(|id| format!("id {id}"));
        match nome {
            "SessionStart" => {
                self.vivo = true;
                self.lavora = false;
                self.richieste.clear();
                self.sottoagenti.clear();
            }
            "SubagentStart" => {
                self.vivo = true;
                // Un id fuori misura non entra: il conto non deve crescere con testo arbitrario.
                if let Some(id) = evento.get("agent_id").and_then(Value::as_str).filter(|id| id.len() <= 64)
                    && self.sottoagenti.len() < 256
                {
                    self.sottoagenti.insert(id.to_string());
                }
            }
            "SubagentStop" => {
                self.vivo = true;
                if let Some(id) = evento.get("agent_id").and_then(Value::as_str) {
                    self.sottoagenti.remove(id);
                }
            }
            "UserPromptSubmit" => {
                // Un nuovo prompt vuol dire che le richieste di prima sono state risposte o lasciate.
                self.vivo = true;
                self.lavora = true;
                self.richieste.clear();
            }
            "PreToolUse" => {
                self.vivo = true;
                self.lavora = true;
                if strumento == "AskUserQuestion"
                    && let Some(k) = chiave_id()
                {
                    *self.richieste.entry(k).or_default() += 1;
                }
            }
            "PermissionRequest" => {
                self.vivo = true;
                // Una domanda è già contata da PreToolUse, per id: contarla anche qui la lascerebbe
                // aperta per sempre, perché dopo la risposta il suo input cambia.
                if strumento != "AskUserQuestion" {
                    *self.richieste.entry(chiave_input()).or_default() += 1;
                }
            }
            "PostToolUse" | "PostToolUseFailure" => {
                self.vivo = true;
                self.lavora = true;
                let esatta = chiave_input();
                if self.richieste.contains_key(&esatta) {
                    self.togli(esatta);
                } else {
                    // L'input è cambiato dopo la richiesta (hook con `updatedInput`, campi aggiunti):
                    // si chiude una richiesta aperta dello stesso strumento.
                    let prefisso = format!("{strumento} ");
                    if let Some(k) = self.richieste.keys().find(|k| k.starts_with(&prefisso)).cloned() {
                        self.togli(k);
                    }
                }
                if let Some(k) = chiave_id() {
                    self.togli(k);
                }
                // Le domande tornano con le risposte nell'input: si chiudono per id.
            }
            "Stop" | "StopFailure" => {
                self.vivo = true;
                self.lavora = false;
                // Un SubagentStop perso non deve gonfiare il conto per sempre: allo Stop restano
                // solo se Claude dice che un sottoagente lavora ancora in background.
                let in_background = evento
                    .get("background_tasks")
                    .and_then(Value::as_array)
                    .is_some_and(|v| v.iter().any(|t| t.get("type").and_then(Value::as_str) == Some("subagent")));
                if !in_background {
                    self.sottoagenti.clear();
                }
            }
            "SessionEnd" => {
                self.vivo = false;
                self.lavora = false;
                self.richieste.clear();
                self.sottoagenti.clear();
            }
            _ => return,
        }
        self.noto = true;
    }

    /// Chiude una richiesta: due richieste identiche aperte insieme si chiudono una alla volta.
    fn togli(&mut self, k: String) {
        if let Some(n) = self.richieste.get_mut(&k) {
            *n -= 1;
            if *n == 0 {
                self.richieste.remove(&k);
            }
        }
    }

    pub fn sintesi(&self) -> Sintesi {
        if !self.noto || !self.vivo {
            Sintesi::Sconosciuto
        } else if !self.richieste.is_empty() {
            Sintesi::AspettaTe
        } else if self.lavora {
            Sintesi::InProduzione
        } else {
            Sintesi::AspettaPrompt
        }
    }
}

/// La sessione `id` è in una discussione confermata (chiede o risponde): solo allora conta, nel
/// peso e nell'etichetta.
pub fn in_discussione<'a>(id: u64, discussioni: impl IntoIterator<Item = &'a crate::InfoDiscussione>) -> bool {
    discussioni.into_iter().any(|d| d.confermata && (d.da == id || d.a == id))
}

/// L'etichetta dello stato nella tessera: «in discussione» per chi è in una discussione
/// confermata, se non aspetta te. «Aspetta te» viene prima, come nei pesi (richiesta 8,
/// discussione 4); su «aspetta un prompt» e «in produzione» prevale la discussione.
pub fn etichetta(s: Sintesi, in_discussione: bool) -> &'static str {
    match s {
        Sintesi::AspettaTe => s.etichetta(),
        _ if in_discussione => "in discussione",
        _ => s.etichetta(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Sequenza vista con Claude Code 2.1.353 in modalità auto: la domanda arriva anche come
    /// richiesta di permesso, e dopo la risposta l'input contiene le risposte.
    #[test]
    fn domanda_con_richiesta_di_permesso() {
        let domanda = json!({"questions": [{"question": "Mare o montagna?"}]});
        let risposta = json!({"questions": [{"question": "Mare o montagna?"}], "answers": {"Mare o montagna?": "Mare"}});
        let s = con(&[
            json!({"hook_event_name": "UserPromptSubmit"}),
            json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_use_id": "toolu_1", "tool_input": domanda}),
            json!({"hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": domanda}),
        ]);
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
        let s = con(&[
            json!({"hook_event_name": "UserPromptSubmit"}),
            json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_use_id": "toolu_1", "tool_input": domanda}),
            json!({"hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": domanda}),
            json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion", "tool_use_id": "toolu_1", "tool_input": risposta}),
            json!({"hook_event_name": "Stop"}),
        ]);
        assert_eq!(s.sintesi(), Sintesi::AspettaPrompt);
    }

    /// L'input può cambiare fra la richiesta di permesso e PostToolUse (un hook dell'utente con
    /// `updatedInput`, un campo aggiunto): la richiesta dello stesso strumento si chiude lo stesso.
    #[test]
    fn permesso_con_input_cambiato() {
        let s = con(&[
            json!({"hook_event_name": "UserPromptSubmit"}),
            json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}),
            json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_use_id": "toolu_9", "tool_input": {"command": "ls", "timeout": 5}}),
            json!({"hook_event_name": "Stop"}),
        ]);
        assert_eq!(s.sintesi(), Sintesi::AspettaPrompt);
        // Un altro strumento non chiude la richiesta di Bash.
        let s = con(&[
            json!({"hook_event_name": "UserPromptSubmit"}),
            json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}),
            json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_use_id": "toolu_8", "tool_input": {"file_path": "a"}}),
        ]);
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
    }

    #[test]
    fn in_discussione_visibile_senza_cambiare_i_pesi() {
        let d = |da, a, confermata| crate::InfoDiscussione { discussione: 1, da, a, progetto: "p".into(), argomento: "x".into(), confermata, attesa: None };
        let tutte = [d(1, 2, true), d(3, 4, false)];
        assert!(in_discussione(1, &tutte) && in_discussione(2, &tutte));
        // Da confermare non conta; chi non c'entra nemmeno.
        assert!(!in_discussione(3, &tutte) && !in_discussione(4, &tutte) && !in_discussione(5, &tutte));
        assert_eq!(etichetta(Sintesi::AspettaPrompt, true), "in discussione");
        assert_eq!(etichetta(Sintesi::InProduzione, true), "in discussione");
        assert_eq!(etichetta(Sintesi::AspettaTe, true), "aspetta te");
        assert_eq!(etichetta(Sintesi::AspettaPrompt, false), "aspetta un prompt");
        // I pesi restano quelli: richiesta 8, prompt 7 (chi scrive), discussione 4.
        assert_eq!(crate::peso(Sintesi::AspettaTe, false, true), 8.);
        assert_eq!(crate::peso(Sintesi::InProduzione, true, true), 12.);
        assert_eq!(crate::peso(Sintesi::AspettaPrompt, false, true), 4.);
    }

    #[test]
    fn sottoagenti_contati() {
        let avvio = |id: &str| json!({"hook_event_name": "SubagentStart", "agent_id": id, "agent_type": "Explore"});
        let fine = |id: &str| json!({"hook_event_name": "SubagentStop", "agent_id": id, "agent_type": "Explore"});
        let s = con(&[json!({"hook_event_name": "UserPromptSubmit"}), avvio("a1"), avvio("a2"), avvio("a2"), fine("a1")]);
        assert_eq!(s.agenti(), 1);
        // Un sottoagente non è una richiesta: la sessione resta in produzione.
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
    }

    #[test]
    fn sottoagente_con_id_fuori_misura() {
        let s = con(&[json!({"hook_event_name": "SubagentStart", "agent_id": "x".repeat(65)})]);
        assert_eq!(s.agenti(), 0);
        let molti: Vec<Value> =
            (0..300).map(|i| json!({"hook_event_name": "SubagentStart", "agent_id": format!("a{i}")})).collect();
        assert_eq!(con(&molti).agenti(), 256);
    }

    #[test]
    fn sottoagenti_azzerati() {
        let avvio = |id: &str| json!({"hook_event_name": "SubagentStart", "agent_id": id});
        for chiude in [
            json!({"hook_event_name": "SessionStart"}),
            json!({"hook_event_name": "SessionEnd"}),
            json!({"hook_event_name": "Stop", "background_tasks": [{"type": "shell", "status": "running"}]}),
            json!({"hook_event_name": "Stop"}),
        ] {
            let s = con(&[avvio("a1"), avvio("a2"), chiude.clone()]);
            assert_eq!(s.agenti(), 0, "{chiude}");
        }
        // Uno Stop con un sottoagente ancora in background non azzera.
        let s = con(&[
            avvio("a1"),
            json!({"hook_event_name": "Stop", "background_tasks": [{"type": "subagent", "status": "running"}]}),
        ]);
        assert_eq!(s.agenti(), 1);
    }

    fn con(eventi: &[Value]) -> StatoSessione {
        let mut s = StatoSessione::default();
        for e in eventi {
            s.applica(e);
        }
        s
    }
    fn ev(nome: &str) -> Value {
        json!({ "hook_event_name": nome })
    }
    /// Come arrivano davvero: `PermissionRequest` senza `tool_use_id`, gli altri con.
    fn ev_id(nome: &str, comando: &str) -> Value {
        let mut v = json!({ "hook_event_name": nome, "tool_name": "Bash", "tool_input": { "command": comando } });
        if nome != "PermissionRequest" {
            v["tool_use_id"] = json!(format!("toolu_{comando}"));
        }
        v
    }

    #[test]
    fn permesso_aperto_e_chiuso() {
        let mut s = StatoSessione::default();
        s.applica(&ev("SessionStart"));
        assert_eq!(s.sintesi(), Sintesi::AspettaPrompt);
        s.applica(&ev("UserPromptSubmit"));
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
        s.applica(&ev_id("PermissionRequest", "a"));
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
        s.applica(&ev_id("PostToolUse", "a"));
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
        s.applica(&ev("Stop"));
        assert_eq!(s.sintesi(), Sintesi::AspettaPrompt);
    }

    #[test]
    fn domanda_con_ask_user_question() {
        let mut s = con(&[ev("SessionStart"), ev("UserPromptSubmit")]);
        s.applica(&json!({"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_use_id":"q","tool_input":{"questions":[]}}));
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
        s.applica(&json!({"hook_event_name":"PostToolUse","tool_name":"AskUserQuestion","tool_use_id":"q","tool_input":{"questions":[],"answers":{}}}));
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
    }

    #[test]
    fn stop_non_cancella_una_richiesta_aperta() {
        let s = con(&[ev("SessionStart"), ev("UserPromptSubmit"), ev_id("PermissionRequest", "a"), ev("Stop")]);
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
    }

    #[test]
    fn prompt_chiude_le_richieste() {
        let s = con(&[ev("SessionStart"), ev_id("PermissionRequest", "a"), ev("UserPromptSubmit")]);
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
        assert!(s.richieste.is_empty());
    }

    #[test]
    fn evento_sconosciuto_non_cambia() {
        assert_eq!(StatoSessione::default().sintesi(), Sintesi::Sconosciuto);
        let prima = con(&[ev("SessionStart"), ev("UserPromptSubmit")]);
        let mut dopo = prima.clone();
        dopo.applica(&ev("Boh"));
        dopo.applica(&json!({"niente": 1}));
        assert_eq!(prima, dopo);
    }

    #[test]
    fn fallimento_post_tool_use_chiude_la_richiesta() {
        let s = con(&[ev("SessionStart"), ev("UserPromptSubmit"), ev_id("PermissionRequest", "a"), ev_id("PostToolUseFailure", "a")]);
        assert_eq!(s.sintesi(), Sintesi::InProduzione);
    }

    #[test]
    fn richieste_identiche_contate() {
        let s = con(&[ev("SessionStart"), ev("UserPromptSubmit"), ev_id("PermissionRequest", "ls"), ev_id("PermissionRequest", "ls"), ev_id("PostToolUse", "ls")]);
        assert_eq!(s.sintesi(), Sintesi::AspettaTe);
    }

    #[test]
    fn stop_failure_e_session_end() {
        let s = con(&[ev("SessionStart"), ev("UserPromptSubmit"), ev("StopFailure")]);
        assert_eq!(s.sintesi(), Sintesi::AspettaPrompt);
        let s = con(&[ev("SessionStart"), ev("SessionEnd")]);
        assert!(!s.vivo);
        assert_eq!(s.sintesi(), Sintesi::Sconosciuto);
    }
}
