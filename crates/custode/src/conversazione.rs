//! Lettura paginata delle trascrizioni per il telefono. Si risale dal fondo:
//! in questo modo si incontrano i risultati prima delle rispettive chiamate.

use protocollo::{Messaggio, StrumentoChat};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(crate) enum Formato {
    Claude,
    Codex,
    Goose,
}

const FINESTRA: u64 = 1024 * 1024;
const VOCI: usize = 40;
// Un KiB di margine per i campi dell'evento.
const BYTE: usize = 63 * 1024;

/// Posizione assoluta della riga e del blocco, ordinabile e stabile anche se il
/// file cresce tra una pagina e la successiva. Il cursore è esclusivo.
fn chiave(byte: u64, indice: usize) -> String {
    format!("{byte:020}:{indice:010}")
}

pub(crate) fn leggi(mut file: File, formato: Formato, prima: Option<&str>) -> io::Result<(Vec<Messaggio>, Option<String>)> {
    let len = file.metadata()?.len();
    let limite = match prima {
        None => (len, 0),
        Some(c) => c
            .split_once(':')
            .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<usize>().ok()?)))
            .filter(|&(a, b)| a <= len && chiave(a, b) == c)
            .ok_or(io::ErrorKind::InvalidInput)?,
    };
    // Oltre il cursore cerchiamo solo eventuali risultati. Un byte prima
    // della finestra permette di riconoscere una prima riga intera.
    let da = limite.0.saturating_sub(FINESTRA);
    let base = da.saturating_sub(1);
    let fine = len.min(limite.0.saturating_add(FINESTRA));
    file.seek(SeekFrom::Start(base))?;
    let mut dati = vec![0; (fine - base) as usize];
    file.read_exact(&mut dati)?;
    let mut precedente = (da > 0).then(|| chiave(da, 0));
    let mut spazio = BYTE;
    let mut voci: Vec<Messaggio> = Vec::new();
    let mut esiti = HashMap::new();
    let mut posizione = fine;
    'righe: for riga in dati.rsplit(|&b| b == b'\n') {
        let inizio = posizione - riga.len() as u64;
        let intera = inizio >= da && (posizione < fine || fine == len);
        posizione = inizio.saturating_sub(1);
        if !intera || riga.is_empty() || riga.len() as u64 >= FINESTRA {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(riga) else { continue };
        let Some((ruolo, blocchi)) = messaggio(formato, &v) else { continue };
        for (i, p) in blocchi.iter().enumerate().rev() {
            if let Some((id, esito)) = risultato(p) {
                esiti.insert(id.to_owned(), esito);
                continue;
            }
            if (inizio, i) >= limite {
                continue;
            }
            let Some(mut voce) = converti(ruolo, p, &mut esiti) else { continue };
            voce.chiave = chiave(inizio, i);
            // Comprende escape, virgole e parentesi. Ogni singola voce entra
            // anche nel caso peggiore di sei byte JSON per carattere.
            let costo = serde_json::to_vec(&voce)?.len() + 1;
            if voci.len() == VOCI || costo >= spazio {
                precedente = voci.last().map(|m| m.chiave.clone());
                break 'righe;
            }
            spazio -= costo;
            voci.push(voce);
        }
    }
    if matches!(formato, Formato::Goose) && prima.is_none() && precedente.is_none() && voci.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    voci.reverse();
    Ok((voci, precedente))
}

fn messaggio(formato: Formato, v: &Value) -> Option<(&str, &[Value])> {
    let (ruolo, contenuto) = match formato {
        Formato::Claude => {
            if v["isMeta"] == true || v["isSidechain"] == true {
                return None;
            }
            (&v["type"], &v["message"]["content"])
        }
        Formato::Codex => {
            // Le righe event_msg ripetono i messaggi dei response_item.
            if v["type"] != "response_item" {
                return None;
            }
            let p = &v["payload"];
            match p["type"].as_str()? {
                "message" => (&p["role"], &p["content"]),
                "function_call" | "function_call_output" | "custom_tool_call" | "custom_tool_call_output" => {
                    return Some(("agente", std::slice::from_ref(p)));
                }
                _ => return None,
            }
        }
        Formato::Goose => {
            if v["metadata"]["userVisible"] == false {
                return None;
            }
            (&v["role"], &v["content"])
        }
    };
    let ruolo = match ruolo.as_str()? {
        "user" => "utente",
        "assistant" => "agente",
        _ => return None,
    };
    Some((
        ruolo,
        contenuto.as_array().map_or_else(|| std::slice::from_ref(contenuto), Vec::as_slice),
    ))
}

fn taglia(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..s.floor_char_boundary(max - '…'.len_utf8())])
    }
}

/// Non serializzare mai l'oggetto input/output completo. Anche nel testo
/// libero scartiamo assegnazioni di ambiente e oscuriamo le credenziali
/// prima del taglio, così il taglio non le rende irriconoscibili.
fn estratto(s: &str) -> String {
    static AMBIENTE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\b[a-z_]\w*\s*=|["'](?:env|environment|environ|[A-Z_]+_KEY|(?-i:[A-Z_][A-Z_0-9]+))["']\s*:|\b(?:authorization|cookie)\s*:"#).unwrap()
    });
    // Non tagliare una sola riga se il valore può proseguire nelle successive.
    static RISERVATO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(?im)private key|://[^\s/]+@|(?:^|\s)(?:-u|--[\w-]*(?:password|token|key|secret|auth|user))\s+"#,
            r#"|\b[a-z_]\w*\s*=\s*['"]|\b(?:env|environment|environ)\b["']?\s*:\s*[\[{]?\s*$"#
        ))
        .unwrap()
    });
    if RISERVATO.is_match(s) {
        return "…".into();
    }
    let righe = s
        .lines()
        .map(|r| if AMBIENTE.is_match(r) { "…" } else { r })
        .collect::<Vec<_>>()
        .join("\n");
    taglia(&crate::decisioni::oscura(&righe), 1024)
}

fn argomenti(v: &Value) -> String {
    if let Some(t) = v.as_str() {
        // Le patch possono contenere interi file.
        return t
            .lines()
            .filter_map(|l| {
                ["*** Add File: ", "*** Update File: ", "*** Delete File: "]
                    .iter()
                    .find_map(|p| l.strip_prefix(p))
            })
            .collect::<Vec<_>>()
            .join(", ");
    }
    for k in ["command", "cmd", "pattern", "query", "description"] {
        if let Some(t) = v[k].as_str() {
            return t.to_string();
        }
        if let Some(a) = v[k].as_array() {
            return a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
        }
    }
    String::new()
}

type Esito = (Option<bool>, String);

fn converti(ruolo: &str, p: &Value, esiti: &mut HashMap<String, Esito>) -> Option<Messaggio> {
    let tipo = p["type"].as_str().unwrap_or_default();
    if ruolo == "agente" && matches!(tipo, "tool_use" | "function_call" | "custom_tool_call" | "toolRequest") {
        let id = p["call_id"].as_str().or_else(|| p["id"].as_str());
        let chiamata = if tipo == "toolRequest" {
            p["toolCall"].get("value").unwrap_or(&p["toolCall"])
        } else {
            p
        };
        let nome = chiamata["name"].as_str()?;
        let decodificati;
        let input = match tipo {
            "function_call" if let Some(s) = chiamata["arguments"].as_str() => {
                decodificati = serde_json::from_str(s).unwrap_or_default();
                &decodificati
            }
            "function_call" | "toolRequest" => &chiamata["arguments"],
            _ => &chiamata["input"],
        };
        let percorso = input["file_path"].as_str().or_else(|| input["path"].as_str());
        let arg = percorso.map(str::to_owned).unwrap_or_else(|| argomenti(input));
        let esito = id.and_then(|id| esiti.remove(id));
        // Con printenv NOME il risultato può consistere del solo valore.
        static LEGGE_AMBIENTE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)\b(?:printenv|env|environ|getenv|export|declare|set)\b|\$[\w{]").unwrap());
        let risultato = if LEGGE_AMBIENTE.is_match(&arg) {
            String::new()
        } else {
            esito.as_ref().map(|e| estratto(&e.1)).unwrap_or_default()
        };
        let strumento = StrumentoChat {
            nome: taglia(nome, 100),
            argomenti: match percorso {
                Some(p) => taglia(&crate::decisioni::percorso_breve(p, 1024), 1024),
                None => estratto(&arg),
            },
            riuscito: esito.and_then(|e| e.0),
            estratto: risultato,
        };
        return Some(Messaggio {
            chiave: String::new(),
            ruolo: "strumento".into(),
            testo: String::new(),
            strumento: Some(strumento),
        });
    }
    let t = match tipo {
        "text" | "input_text" | "output_text" => p["text"].as_str()?,
        _ => p.as_str()?,
    }
    .trim();
    if t.is_empty() || (ruolo == "utente" && t.starts_with('<')) {
        return None;
    }
    // Nelle bolle conserviamo i percorsi, i link e gli identificatori lunghi.
    // Oscuriamo i valori espliciti e i token con prefisso riconoscibile.
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:sk-|ghp_|github_pat_)[a-z0-9_+/-]+=*").unwrap());
    let pulito = crate::decisioni::oscura_valori(t);
    Some(Messaggio {
        chiave: String::new(),
        ruolo: ruolo.into(),
        testo: taglia(&TOKEN.replace_all(&pulito, "…"), 8192),
        strumento: None,
    })
}

fn testo(v: &Value) -> String {
    if let Some(t) = v.as_str() {
        return t.to_string();
    }
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "text")
        .filter_map(|c| c["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn risultato(p: &Value) -> Option<(&str, Esito)> {
    match p["type"].as_str()? {
        "tool_result" => Some((p["tool_use_id"].as_str()?, (Some(p["is_error"] != true), testo(&p["content"])))),
        "toolResponse" => {
            let r = &p["toolResult"];
            Some((p["id"].as_str()?, (Some(r["status"] != "error"), testo(&r["value"]))))
        }
        "function_call_output" | "custom_tool_call_output" => {
            let id = p["call_id"].as_str()?;
            let s = testo(&p["output"]);
            if let Ok(v) = serde_json::from_str::<Value>(&s)
                && let Some(codice) = v["metadata"]["exit_code"].as_i64()
            {
                return Some((id, (Some(codice == 0), testo(&v["output"]))));
            }
            if s.lines().any(|r| r.starts_with("Process running with session ID ")) {
                return Some((id, (None, s)));
            }
            let ok = s
                .lines()
                .find_map(|l| {
                    l.strip_prefix("Process exited with code ")
                        .or_else(|| l.strip_prefix("Exit code: "))
                })
                .is_none_or(|c| c.trim() == "0");
            Some((id, (Some(ok), s)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Write;

    fn scrivi(righe: &[Value]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        for r in righe {
            writeln!(f, "{r}").unwrap();
        }
        f
    }

    fn utente(t: &str) -> Value {
        json!({"type":"user","message":{"content":t}})
    }

    #[test]
    fn claude_solo_dialogo_e_strumenti_anche_con_risultati_in_ordine_inverso() {
        let mut f = scrivi(&[
            utente("<command-name>/clear</command-name>"),
            json!({"type":"user","isMeta":true,"message":{"content":"promemoria"}}),
            json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"laterale"}]}}),
            utente("Provi?"),
            json!({"type":"assistant","message":{"content":[
                {"type":"thinking","thinking":"interno"},
                {"type":"text","text":"Verifico **subito**."},
                {"type":"tool_use","id":"a","name":"Bash","input":{"command":"cargo test"}},
                {"type":"tool_use","id":"b","name":"Edit","input":{"file_path":"src/è.rs","new_string":"codice"}}
            ]}}),
        ]);
        let (prima, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(prima.len(), 4);
        assert_eq!((&*prima[0].ruolo, &*prima[0].testo), ("utente", "Provi?"));
        assert_eq!((&*prima[1].ruolo, &*prima[1].testo), ("agente", "Verifico **subito**."));
        assert_eq!(prima[2].ruolo, "strumento");
        assert_eq!(prima[2].strumento.as_ref().unwrap().riuscito, None);
        let esiti = json!({"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"b","is_error":true,"content":[{"type":"text","text":"File assente"}]},
            {"type":"tool_result","tool_use_id":"a","content":"prove superate"},
            {"type":"text","text":"Ancora!"}
        ]}});
        writeln!(f, "{esiti}").unwrap();
        let (dopo, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(dopo.len(), 5);
        assert_eq!(dopo[2].chiave, prima[2].chiave);
        assert!(dopo.windows(2).all(|c| c[0].chiave < c[1].chiave));
        let a = dopo[2].strumento.as_ref().unwrap();
        assert_eq!(
            (&*a.nome, &*a.argomenti, a.riuscito, &*a.estratto),
            ("Bash", "cargo test", Some(true), "prove superate")
        );
        let b = dopo[3].strumento.as_ref().unwrap();
        assert_eq!((&*b.argomenti, b.riuscito, &*b.estratto), ("src/è.rs", Some(false), "File assente"));
        assert_eq!((&*dopo[4].ruolo, &*dopo[4].testo), ("utente", "Ancora!"));
    }

    #[test]
    fn codex_legge_il_rollout_senza_duplicare_gli_eventi() {
        let f = scrivi(&[
            json!({"type":"event_msg","payload":{"type":"user_message","message":"Com'è andata?"}}),
            json!({"type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"istruzioni"}]}}),
            json!({"type":"response_item","payload":{"type":"message","role":"user","content":[
                {"type":"input_text","text":"<environment_context>riservato</environment_context>"},
                {"type":"input_text","text":"Com'è andata?"}]}}),
            json!({"type":"response_item","payload":{"type":"function_call","call_id":"c","name":"exec_command","arguments":r#"{"cmd":"cargo test"}"#}}),
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c","output":"Process exited with code 1\nOutput:\nErrore"}}),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Riprovo."}]}}),
            json!({"type":"response_item","payload":{"type":"custom_tool_call","call_id":"d","name":"apply_patch","input":"*** Begin Patch\n*** Update File: src/lib.rs\n@@\n"}}),
            json!({"type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"d","output":r#"{"output":"Fatto","metadata":{"exit_code":0}}"#}}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Codex, None).unwrap();
        assert_eq!(v.len(), 4);
        assert_eq!((&*v[0].ruolo, &*v[0].testo), ("utente", "Com'è andata?"));
        assert_eq!((&*v[2].ruolo, &*v[2].testo), ("agente", "Riprovo."));
        let c = v[1].strumento.as_ref().unwrap();
        assert_eq!((&*c.nome, &*c.argomenti, c.riuscito), ("exec_command", "cargo test", Some(false)));
        assert!(c.estratto.contains("Errore"));
        let d = v[3].strumento.as_ref().unwrap();
        assert!(d.argomenti.contains("src/lib.rs"));
        assert_eq!((&*d.estratto, d.riuscito), ("Fatto", Some(true)));
    }

    #[test]
    fn goose_jsonl_e_formato_non_leggibile() {
        let f = scrivi(&[
            json!({"description":"sessione"}),
            json!({"role":"user","content":[{"type":"text","text":"Ciao"}]}),
            json!({"role":"assistant","content":[{"type":"text","text":"Buondì"}]}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Goose, None).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!((&*v[0].ruolo, &*v[0].testo), ("utente", "Ciao"));
        assert_eq!((&*v[1].ruolo, &*v[1].testo), ("agente", "Buondì"));
        std::fs::write(f.path(), b"SQLite format 3\0").unwrap();
        assert!(leggi(f.reopen().unwrap(), Formato::Goose, None).is_err());
    }

    #[test]
    fn righe_rotte_e_avanzamento_della_scrittura() {
        let mut f = scrivi(&[utente("Uno")]);
        f.write_all(b"\xff\n{rotto}\n{\"type\":\"user\",\"message\":{\"content\":\"Du")
            .unwrap();
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].testo, "Uno");
        f.write_all(b"e\"}}").unwrap();
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].testo, "Due");
    }

    #[test]
    fn estratti_brevi_senza_ambiente_ne_dati_di_contorno() {
        let f = scrivi(&[
            json!({"type":"assistant","message":{"content":[
                {"type":"tool_use","id":"a","name":"Bash","input":{"command":"cargo test","env":{"NOME":"segreto"}}},
                {"type":"tool_use","id":"b","name":"Bash","input":{"command":"printenv TOKEN"}},
                {"type":"tool_use","id":"c","name":"Bash","input":{"command":"TOKEN=segreto cargo test"}}
            ]}}),
            json!({"type":"user","message":{"content":[
                {"type":"tool_result","tool_use_id":"a","content":format!("Prove\nPATH=/privato\nexport minuscola=segreto\nAuthorization: Bearer segreto\n{{\"env\":{{\"a\":\"segreto\"}}}}\n{}", "è ".repeat(2000))},
                {"type":"tool_result","tool_use_id":"b","content":"segreto"},
                {"type":"tool_result","tool_use_id":"c","content":"NOME=segreto"}
            ]}}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 3);
        let testo = serde_json::to_string(&v).unwrap();
        assert!(!testo.contains("segreto") && !testo.contains("PATH="), "{testo}");
        let e = &v[0].strumento.as_ref().unwrap().estratto;
        assert!(e.starts_with("Prove") && e.ends_with('…') && e.len() <= 1024);
    }

    #[test]
    fn non_espone_mappe_di_ambiente_ne_segreti_nel_testo() {
        let f = scrivi(&[
            utente("Usa token=privato"),
            json!({"type":"assistant","message":{"content":[
                {"type":"text","text":"Authorization: Bearer privato"},
                {"type":"tool_use","id":"a","name":"Bash","input":{"command":"programma"}}]}}),
            json!({"type":"user","message":{"content":[
                {"type":"tool_result","tool_use_id":"a","content":"Esito\n{\"PATH\": \"privato\", \"HOME\": \"privato\"}\nOK"}]}}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 3);
        assert!(v[2].strumento.as_ref().unwrap().estratto.contains("OK"));
        assert!(!serde_json::to_string(&v).unwrap().contains("privato"));
    }

    #[test]
    fn conserva_il_nome_del_file_anche_nei_percorsi_assoluti() {
        let percorso = "/Users/mario/cartella/progetto/src/auth_test.rs";
        let f = scrivi(&[json!({"type":"assistant","message":{"content":[
            {"type":"tool_use","id":"a","name":"Edit","input":{"file_path":percorso,"new_string":"interno"}}
        ]}})]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v[0].strumento.as_ref().unwrap().argomenti, percorso);
    }

    #[test]
    fn ambiente_su_piu_righe_e_credenziali_nei_comandi() {
        let f = scrivi(&[
            json!({"type":"assistant","message":{"content":[
                {"type":"tool_use","id":"a","name":"Read","input":{"file_path":"config.json"}},
                {"type":"tool_use","id":"b","name":"Bash","input":{"command":"programma --token riservato"}},
                {"type":"tool_use","id":"c","name":"Bash","input":{"command":"curl https://utente:riservato@host"}},
                {"type":"tool_use","id":"d","name":"Bash","input":{"command":"ls"}}
            ]}}),
            json!({"type":"user","message":{"content":[
                {"type":"tool_result","tool_use_id":"a","content":"{\n  \"env\": {\n    \"PATH\": \"riservato\"\n  }\n}"},
                {"type":"tool_result","tool_use_id":"d","content":"NOME='testo\nriservato'\n"}
            ]}}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 4);
        assert!(!serde_json::to_string(&v).unwrap().contains("riservato"), "{v:?}");
    }

    #[test]
    fn codex_usa_call_id_anche_se_presente_id_e_non_dichiara_finito_un_comando_in_corso() {
        let f = scrivi(&[
            json!({"type":"response_item","payload":{"type":"function_call","id":"oggetto","call_id":"c","name":"exec_command","arguments":r#"{"cmd":"cargo test"}"#}}),
            json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c","output":"Process running with session ID 23\nOutput:\nAvvio"}}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Codex, None).unwrap();
        let c = v[0].strumento.as_ref().unwrap();
        assert!(c.estratto.contains("Avvio"));
        assert_eq!(c.riuscito, None);
    }

    #[test]
    fn goose_chiamata_risposta_e_blocchi_invisibili() {
        let f = scrivi(&[
            json!({"role":"user","metadata":{"userVisible":false},"content":[{"type":"text","text":"interno"}]}),
            json!({"role":"assistant","content":[{"type":"toolRequest","id":"g","toolCall":{"status":"success","value":{"name":"shell","arguments":{"command":"ls"}}}}]}),
            json!({"role":"user","content":[{"type":"toolResponse","id":"g","toolResult":{"status":"success","value":[{"type":"text","text":"ciao"}]}}]}),
        ]);
        let (v, _) = leggi(f.reopen().unwrap(), Formato::Goose, None).unwrap();
        assert_eq!(v.len(), 1);
        let c = v[0].strumento.as_ref().unwrap();
        assert_eq!(
            (&*c.nome, &*c.argomenti, c.riuscito, &*c.estratto),
            ("shell", "ls", Some(true), "ciao")
        );
    }

    #[test]
    fn pagine_stabili_anche_dentro_la_stessa_riga_e_dopo_un_append() {
        let mut parti: Vec<_> = (0..83).map(|i| json!({"type":"text","text":format!("voce {i}")})).collect();
        parti.insert(1, json!({"type":"tool_use","id":"a","name":"Bash","input":{"command":"ls"}}));
        let mut f = scrivi(&[
            json!({"type":"assistant","message":{"content":parti}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","content":"ok"}]}}),
        ]);
        let (mut v, mut cursore) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 40);
        writeln!(f, "{}", utente("dopo")).unwrap();
        while let Some(c) = cursore {
            let (mut pagina, precedente) = leggi(f.reopen().unwrap(), Formato::Claude, Some(&c)).unwrap();
            assert!(!pagina.is_empty() && pagina.len() <= 40);
            assert!(precedente.as_ref().is_none_or(|p| p < &c));
            pagina.append(&mut v);
            v = pagina;
            cursore = precedente;
        }
        assert_eq!(v.len(), 84);
        assert!(v.windows(2).all(|c| c[0].chiave < c[1].chiave));
        assert_eq!(v[0].testo, "voce 0");
        assert_eq!(v[1].strumento.as_ref().unwrap().estratto, "ok");
        assert_eq!(v[83].testo, "voce 82");
    }

    #[test]
    fn limite_in_byte_anche_con_escape_json() {
        let f = scrivi(&vec![utente(&format!("È{}!", "\"".repeat(9000))); 30]);
        let (v, prima) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert!(prima.is_some() && !v.is_empty());
        assert!(
            v.iter()
                .all(|m| m.testo.starts_with('È') && m.testo.ends_with('…') && m.testo.len() <= 8192)
        );
        assert!(serde_json::to_vec(&v).unwrap().len() < 64 * 1024);
    }

    #[test]
    fn legge_solo_una_finestra_e_prosegue_oltre_una_riga_enorme() {
        let f = scrivi(&[utente("prima"), utente(&"é".repeat(2_000_000)), utente("ultima")]);
        let (v, mut cursore) = leggi(f.reopen().unwrap(), Formato::Claude, None).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].testo, "ultima");
        let mut precedenti = Vec::new();
        while let Some(c) = cursore {
            let (mut pagina, precedente) = leggi(f.reopen().unwrap(), Formato::Claude, Some(&c)).unwrap();
            assert!(precedente.as_ref().is_none_or(|p| p < &c));
            precedenti.append(&mut pagina);
            cursore = precedente;
        }
        assert_eq!(precedenti.len(), 1);
        assert_eq!(precedenti[0].testo, "prima");
    }
}
