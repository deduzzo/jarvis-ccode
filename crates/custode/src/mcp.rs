//! Il server MCP di Jarvis CCode (`regia mcp`): messaggi JSON-RPC su stdio, uno per riga. Offre lo
//! strumento `mostra_mockup`; la chiamata la inoltra al custode chi usa questo modulo.

use protocollo::{EsitoMockup, Variante};
use serde_json::{Value, json};

pub const PROTOCOLLO: &str = "2025-06-18";
/// Le versioni che questo server sa parlare: una sconosciuta riceve la nostra.
const VERSIONI: [&str; 3] = [PROTOCOLLO, "2025-03-26", "2024-11-05"];
/// Ogni quanto si dice a Claude che si sta ancora aspettando.
pub const AVANZAMENTO_S: u64 = 20;

/// Che cosa fare per un messaggio arrivato.
#[derive(Debug, PartialEq)]
pub enum Azione {
    Rispondi(Value),
    /// Chiamata a `mostra_mockup`: aspettare l'utente e poi rispondere con `esito`.
    Chiama { id: Value, varianti: Vec<Variante>, domanda: String, avanzamento: Option<Value> },
    /// Uno strumento eseguito dal custode (`Richiesta::Strumento`).
    Strumento { id: Value, nome: String, argomenti: Value, avanzamento: Option<Value> },
    /// Claude non aspetta più la chiamata `id`.
    Annulla(Value),
    Niente,
}

pub fn strumento() -> Value {
    json!({
        "name": "mostra_mockup",
        "description": "Mostra all'utente, dentro Jarvis CCode, una o più varianti di un'interfaccia servite in locale (http://localhost:PORTA/... o file:// dentro la cartella del progetto) e restituisce la sua decisione: approvato (con la variante scelta), modifica (con la variante e un commento da applicare) o rimandato. Se l'utente non risponde subito la chiamata passa in sottofondo: prosegui con ciò che non dipende dalla scelta e, se non c'è altro, finisci il turno. La decisione arriva da sola. Usalo quando serve il parere dell'utente su un mockup; dopo una modifica, aggiorna la pagina e richiamalo.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "varianti": {
                    "type": "array", "minItems": 1, "maxItems": 8,
                    "items": {
                        "type": "object",
                        "properties": { "nome": { "type": "string" }, "url": { "type": "string" } },
                        "required": ["nome", "url"]
                    }
                },
                "domanda": { "type": "string", "description": "Che cosa deve decidere l'utente" }
            },
            "required": ["varianti", "domanda"]
        }
    })
}

fn errore(id: Value, codice: i64, messaggio: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": codice, "message": messaggio } })
}

/// Per chi lavora il server: una sessione o il coordinatore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ruolo {
    Sessione,
    Coordinatore,
}

fn schema(proprieta: Value, richiesti: &[&str]) -> Value {
    json!({ "type": "object", "properties": proprieta, "required": richiesti })
}

/// Gli strumenti del coordinatore, eseguiti dal custode.
pub fn strumenti_coordinatore() -> Vec<Value> {
    let id = json!({ "type": "integer", "description": "Id della sessione (da elenca_sessioni)" });
    let (revisori, tipi, disponibilita) = if cfg!(windows) {
        (json!(["codex"]), json!(["avversariale", "strumenti"]), "Su Windows è disponibile solo Codex (OpenAI).")
    } else {
        (
            json!(["codex", "glm"]),
            json!(["avversariale", "sicurezza", "strumenti"]),
            "Revisori disponibili: codex (OpenAI) e glm (Z.ai). Solo glm accetta il tipo «sicurezza» (segreti, iniezioni, permessi, dati personali), da usare periodicamente e dopo modifiche sensibili.",
        )
    };
    vec![
        rispondi_a_sessione(),
        json!({ "name": "elenca_sessioni", "description": "Le sessioni aperte e in standby: id, nome, cartella, stato, attesa (da quanti secondi aspetta un prompt o l'utente; null se lavora), scheda (compito, attività, consiglio, tag), richieste aperte.", "inputSchema": schema(json!({}), &[]) }),
        json!({ "name": "inoltra_lavoro", "description": "Inoltra alla sessione giusta un lavoro che un'altra sessione ti ha passato («[Jarvis CCode] Lavoro N…»), con il testo di chi lo affida. Parte subito, appena la sessione è libera; l'esito va a chi lo ha affidato.", "inputSchema": schema(json!({ "lavoro": { "type": "integer", "description": "Il numero del lavoro" }, "sessione": { "type": ["string", "integer"], "description": "Id della sessione che lo farà, o nome del progetto" } }), &["lavoro", "sessione"]) }),
        json!({ "name": "leggi_schermo", "description": "Le ultime righe del terminale di una sessione, senza la riga del prompt (quello che l'utente sta scrivendo non si legge).", "inputSchema": schema(json!({ "id": id, "righe": { "type": "integer", "description": "Quante righe (al più 200, predefinito 60)" } }), &["id"]) }),
        json!({ "name": "aggiorna_scheda", "description": "Aggiorna compito, attività, consiglio e tag di una sessione: il consiglio (una frase breve su che cosa fare o controllare) compare sotto la sua tessera fino al prompt successivo e l'utente può metterlo nel prompt, i tag filtrano il mosaico. Solo i campi dati cambiano.", "inputSchema": schema(json!({ "id": id, "compito": { "type": "string" }, "attivita": { "type": "string" }, "consiglio": { "type": "string" }, "tag": { "type": "array", "items": { "type": "string" }, "maxItems": 8 } }), &["id"]) }),
        json!({ "name": "proponi_prompt", "description": "Propone un prompt per una sessione: compare nella tessera quando la sessione ha finito il turno e parte solo se l'utente preme «Invia». Decade se l'utente scrive altro. Usalo solo per un passo successivo utile, mai per comandi di servizio come /compact o /clear. Una proposta nuova sostituisce la precedente della stessa sessione.", "inputSchema": schema(json!({ "id": id, "testo": { "type": "string" }, "motivo": { "type": "string", "description": "Perché, in una riga" } }), &["id", "testo", "motivo"]) }),
        json!({ "name": "ritira_proposta", "description": "Ritira il prompt proposto a una sessione, quando non serve più.", "inputSchema": schema(json!({ "id": id }), &["id"]) }),
        json!({ "name": "blocca_sessione", "description": "Riavvia in sola lettura una sessione ferma su un prompt, con la stessa conversazione. Solo l'utente può sbloccarla.", "inputSchema": schema(json!({ "id": id }), &["id"]) }),
        json!({ "name": "standby", "description": "Mette in standby una sessione ferma su un prompt e senza richieste, per liberare memoria.", "inputSchema": schema(json!({ "id": id }), &["id"]) }),
        json!({ "name": "riprendi", "description": "Riprende una sessione in standby.", "inputSchema": schema(json!({ "id": id }), &["id"]) }),
        json!({ "name": "porta_in_primo_piano", "description": "Mostra una sessione all'utente: nel mosaico la sua tessera si ingrandisce e si colora per qualche secondo. Non diventa attiva e non prende la tastiera (la sceglie l'utente con un clic); una sessione nella pila o in standby resta ferma. Al più una richiesta ogni 2 secondi. Usala quando una sessione ha bisogno dell'utente.", "inputSchema": schema(json!({ "id": id }), &["id"]) }),
        json!({ "name": "apri_sessione", "description": "Apre una sessione su un progetto della cartella dei progetti. Apre subito. In sola lettura (predefinito) per informarsi; in scrittura solo se l'utente ha chiesto quel lavoro.", "inputSchema": schema(json!({ "progetto": { "type": "string" }, "sola_lettura": { "type": "boolean" }, "motivo": { "type": "string" } }), &["progetto"]) }),
        json!({
            "name": "chiedi_revisione",
            "description": format!("Chiede la revisione in sola lettura del progetto di una sessione a un modello di un altro fornitore. {disponibilita} \
                Usa «avversariale» per mettere alla prova le modifiche recenti nei passaggi delicati e «strumenti» per valutare l'uso di rtk e degli altri strumenti e suggerire skill. \
                Parte subito, senza chiedere all'utente («strumenti» manda al revisore anche i comandi recenti, con gli argomenti oscurati). Una alla volta per progetto. Quando è pronta ricevi un avviso."),
            "inputSchema": schema(json!({
                "id": id,
                "revisore": { "type": "string", "enum": revisori },
                "tipo": { "type": "string", "enum": tipi },
                "focus": { "type": "string", "description": "Su che cosa concentrarsi (file, funzione, rischio)" },
                "motivo": { "type": "string", "description": "Perché ora, in una riga" }
            }), &["id", "revisore", "tipo", "motivo"])
        }),
        json!({ "name": "modelli_locali", "description": "I modelli locali disponibili in Unsloth Studio (sul Mac), i caricati per primi: id, nome, quantizzazione, contesto. Servono per apri_sessione_locale.", "inputSchema": schema(json!({}), &[]) }),
        json!({ "name": "apri_sessione_locale", "description": "Apre una sessione di Claude Code che usa un modello locale (marcata «locale» nella tessera) su un progetto, e le dà il primo compito appena è pronta. Jarvis CCode carica il modello ottimizzato (cache KV quantizzata, uno slot per sessione): la prima volta può volerci un minuto, e il primo turno è lento (il modello legge il prompt di sistema). Le sessioni locali le guidi tu: verifica ogni turno e dai la direttiva successiva con dai_direttiva.", "inputSchema": schema(json!({ "progetto": { "type": "string" }, "modello": { "type": "string", "description": "Id da modelli_locali" }, "profilo": { "type": "string", "description": "In alternativa al modello: un profilo da profili (anche «Codex» per una sessione Codex)" }, "compito": { "type": "string", "description": "Il primo compito: piccolo e verificabile" } }), &["progetto", "compito"]) }),
        json!({ "name": "profili", "description": "I profili con cui si aprono le sessioni: Claude (account Anthropic dell'utente), Codex, e quelli salvati (Unsloth Studio o server compatibile con l'API di Anthropic, per esempio un'IA aziendale). Le chiavi non si vedono. Dice anche il predefinito delle sessioni nuove e i file di impostazioni dei profili server.", "inputSchema": schema(json!({}), &[]) }),
        json!({ "name": "salva_profilo", "description": "Salva (o sostituisce) un profilo di sessione dalle coordinate che ti dà l'utente: tipo «endpoint» (Claude Code verso un server compatibile con l'API di Anthropic: url, modello, chiave facoltativa, contesto in token facoltativo), «unsloth» (id del modello) o «goose» (Goose con fornitore claude-code/anthropic/openai/ollama, modello, url e chiave facoltativi: per esempio un'IA aziendale compatibile con OpenAI). Scrive anche un file di impostazioni di Claude Code usabile fuori da Jarvis CCode. Il predefinito delle sessioni nuove lo sceglie solo l'utente con la ★ nel pannello «Nuova sessione con…». Non inventare coordinate: usa solo quelle date dall'utente.", "inputSchema": schema(json!({ "nome": { "type": "string" }, "tipo": { "type": "string", "enum": ["endpoint", "unsloth", "goose"] }, "fornitore": { "type": "string", "description": "Solo goose" }, "url": { "type": "string" }, "modello": { "type": "string" }, "chiave": { "type": "string" }, "contesto": { "type": "integer" }, "verifica": { "type": "boolean", "description": "Il coordinatore verifica ogni turno (predefinito: sì)" }, "descrizione": { "type": "string" } }), &["nome"]) }),
        json!({ "name": "togli_profilo", "description": "Toglie un profilo salvato.", "inputSchema": schema(json!({ "nome": { "type": "string" } }), &["nome"]) }),
        json!({ "name": "dai_direttiva", "description": "Scrive il prompt successivo in una sessione LOCALE, senza aspettare l'utente: solo quando aspetta un prompt e non ha richieste aperte. Per le sessioni non locali usa proponi_prompt. Una direttiva alla volta, piccola e verificabile.", "inputSchema": schema(json!({ "id": id, "testo": { "type": "string" } }), &["id", "testo"]) }),
        json!({ "name": "leggi_revisione", "description": "Il rapporto di una revisione pronta. Leggilo, aggiorna la scheda della sessione e, se serve, proponi le correzioni con proponi_prompt.", "inputSchema": schema(json!({ "revisione": { "type": "integer" } }), &["revisione"]) }),
    ]
}

fn rispondi_a_sessione() -> Value {
    json!({ "name": "rispondi_a_sessione", "description": "Risponde a una domanda arrivata da un'altra sessione («[Jarvis CCode] Domanda N dalla sessione …»).", "inputSchema": schema(json!({ "domanda": { "type": "integer", "description": "Il numero della domanda" }, "risposta": { "type": "string" } }), &["domanda", "risposta"]) })
}

/// Gli strumenti di una sessione di lavoro.
pub fn strumenti_sessione() -> Vec<Value> {
    vec![
        strumento(),
        json!({ "name": "elenca_sessioni", "description": "Le altre istanze di Jarvis CCode, aperte e in standby: id, nome, cartella, stato, programma, e se i lavori le arrivano diretti o passano dal coordinatore.", "inputSchema": schema(json!({}), &[]) }),
        json!({ "name": "scrivi_a_sessione", "description": "Scrive direttamente a un'altra istanza, senza aspettare risposta: un avviso (predefinito) o, con lavoro = true, un lavoro da fare nel suo progetto. Torna subito. Il lavoro apre il progetto se è chiuso; se l'altra istanza usa un altro account passa da solo al coordinatore. L'esito arriva come messaggio.", "inputSchema": schema(json!({ "sessione": { "type": ["string", "integer"], "description": "Id della sessione o nome del progetto (@coordinatore solo se non sai a chi rivolgerti)" }, "messaggio": { "type": "string", "description": "Completo: l'altra istanza non vede la tua conversazione" }, "lavoro": { "type": "boolean", "description": "true se chiedi di fare o modificare qualcosa" } }), &["sessione", "messaggio"]) }),
        json!({ "name": "chiedi_a_sessione", "description": "Per dubbi o per informazioni fuori dal progetto, fa una domanda direttamente a un'altra sessione di Jarvis CCode. Per affidarle un lavoro usa scrivi_a_sessione. L'utente vede la domanda; se il progetto non ha una sessione aperta, si apre da sola in sola lettura. Se la risposta tarda la chiamata passa in sottofondo: intanto prosegui, la risposta arriva da sola.", "inputSchema": schema(json!({ "sessione": { "type": ["string", "integer"], "description": "Id della sessione, nome del progetto o @coordinatore" }, "domanda": { "type": "string" } }), &["sessione", "domanda"]) }),
        rispondi_a_sessione(),
        json!({ "name": "esegui_deploy", "description": "Esegue in un terminale visibile uno script di deploy o di rilascio del progetto, quando l'utente lo ha chiesto. Parte subito. Restituisce l'esito e le ultime righe; se dura, la chiamata passa in sottofondo e l'esito arriva da solo.", "inputSchema": schema(json!({ "comando": { "type": "string", "description": "Script eseguibile del progetto con argomenti semplici, per esempio ./rilascia.sh 1.2.0. Niente variabili, apici o altri comandi" }, "motivo": { "type": "string", "description": "Perché serve adesso: resta nel registro" } }), &["comando", "motivo"]) }),
    ]
}

/// Da una riga ricevuta all'azione, per una sessione.
pub fn azione(riga: &str) -> Azione {
    azione_come(riga, Ruolo::Sessione)
}

/// Da una riga ricevuta all'azione.
pub fn azione_come(riga: &str, ruolo: Ruolo) -> Azione {
    if riga.trim().is_empty() {
        return Azione::Niente;
    }
    let Ok(m) = serde_json::from_str::<Value>(riga) else {
        return Azione::Rispondi(errore(Value::Null, -32700, "JSON non valido"));
    };
    let metodo = m["method"].as_str().unwrap_or_default();
    let Some(id) = m.get("id").cloned() else {
        // Notifiche: nessuna risposta.
        return match metodo {
            "notifications/cancelled" => m["params"].get("requestId").cloned().map_or(Azione::Niente, Azione::Annulla),
            _ => Azione::Niente,
        };
    };
    let ok = |r: Value| Azione::Rispondi(json!({ "jsonrpc": "2.0", "id": id.clone(), "result": r }));
    match metodo {
        "initialize" => {
            let chiesta = m["params"]["protocolVersion"].as_str().unwrap_or_default();
            let versione = VERSIONI.into_iter().find(|v| *v == chiesta).unwrap_or(PROTOCOLLO);
            ok(json!({
                "protocolVersion": versione,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "regia", "version": env!("CARGO_PKG_VERSION") }
            }))
        }
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({ "tools": match ruolo {
            Ruolo::Sessione => strumenti_sessione(),
            Ruolo::Coordinatore => strumenti_coordinatore(),
        } })),
        "tools/call" => {
            let p = &m["params"];
            let nome = p["name"].as_str().unwrap_or_default();
            let elenco = match ruolo {
                Ruolo::Sessione => strumenti_sessione(),
                Ruolo::Coordinatore => strumenti_coordinatore(),
            };
            if !elenco.iter().any(|t| t["name"] == nome) {
                return Azione::Rispondi(errore(id, -32602, "strumento sconosciuto"));
            }
            if nome != "mostra_mockup" {
                let argomenti = if p["arguments"].is_object() { p["arguments"].clone() } else { json!({}) };
                return Azione::Strumento { id, nome: nome.to_string(), argomenti, avanzamento: p["_meta"].get("progressToken").cloned() };
            }
            let a = &p["arguments"];
            let varianti = serde_json::from_value::<Vec<Variante>>(a["varianti"].clone());
            match (varianti, a["domanda"].as_str()) {
                (Ok(varianti), Some(domanda)) => Azione::Chiama {
                    id,
                    varianti,
                    domanda: domanda.to_string(),
                    avanzamento: p["_meta"].get("progressToken").cloned(),
                },
                _ => Azione::Rispondi(esito(id, Err("argomenti: servono «varianti» (nome e url) e «domanda»".into()))),
            }
        }
        _ => Azione::Rispondi(errore(id, -32601, "metodo sconosciuto")),
    }
}

/// Lo stesso JSON per `regia mockup` e per i dati strutturati di MCP.
pub fn dati_mockup(esito: &EsitoMockup, nota: Option<String>) -> Value {
    let mut dati = json!(esito);
    if let Some(nota) = nota {
        dati["nota"] = nota.into();
    }
    dati
}

/// La chiamata finisce prima della risposta, per non tenere fermo l'agente.
pub const IN_SOSPESO: &str = "Non c'è ancora una risposta: ti arriverà da sola come messaggio. Prosegui con ciò che non ne dipende e non ripetere la chiamata; se non c'è altro da fare, finisci il turno.";

/// Il coordinatore usa i suoi strumenti senza chiedere, tranne quelli che aprono sessioni: il
/// permesso lo chiede Claude Code nel suo terminale.
pub fn consentiti_al_coordinatore() -> Vec<String> {
    strumenti_coordinatore()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .filter(|n| !matches!(*n, "apri_sessione" | "apri_sessione_locale"))
        .map(|n| format!("mcp__regia__{n}"))
        .collect()
}

/// L'esito di un mockup in parole, per l'agente.
pub fn testo_mockup(e: &Result<(EsitoMockup, Option<String>), String>) -> String {
    match e {
        Ok((_, Some(nota))) if nota == IN_SOSPESO => nota.clone(),
        Ok((esito, nota)) => {
            let mut testo = match esito {
                EsitoMockup::Approvato { variante } => format!("L'utente ha approvato la variante «{variante}»."),
                EsitoMockup::Modifica { variante, commento } => {
                    format!("L'utente chiede una modifica alla variante «{variante}»:\n{commento}\nApplica la modifica e mostra di nuovo il mockup.")
                }
                EsitoMockup::Rimandato => "L'utente ha rimandato la decisione: prosegui senza aspettarla.".to_string(),
            };
            if let Some(nota) = nota {
                testo.push(' ');
                testo.push_str(nota);
            }
            testo
        }
        Err(m) => format!("Mockup non mostrato: {m}"),
    }
}

/// La risposta a `tools/call` con l'esito, o con l'errore spiegato.
pub fn esito(id: Value, e: Result<(EsitoMockup, Option<String>), String>) -> Value {
    let testo = testo_mockup(&e);
    let (strutturato, errore) = match e {
        Ok((esito, nota)) => (dati_mockup(&esito, nota), false),
        Err(m) => (json!({ "errore": m }), true),
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": {
        "content": [{ "type": "text", "text": testo }],
        "structuredContent": strutturato,
        "isError": errore
    } })
}

/// La risposta a `tools/call` per uno strumento eseguito dal custode.
pub fn esito_strumento(id: Value, e: Result<Value, String>) -> Value {
    let (testo, strutturato, errore) = match e {
        // Una risposta testuale (per esempio quella di un'altra sessione) si dà com'è.
        Ok(v) => match v.get("testo_per_te").and_then(Value::as_str) {
            Some(t) => (t.to_string(), v.clone(), false),
            None => (serde_json::to_string_pretty(&v).unwrap_or_default(), v, false),
        },
        Err(m) => (m.clone(), json!({ "errore": m }), true),
    };
    let strutturato = if strutturato.is_object() { strutturato } else { json!({ "valore": strutturato }) };
    json!({ "jsonrpc": "2.0", "id": id, "result": {
        "content": [{ "type": "text", "text": testo }],
        "structuredContent": strutturato,
        "isError": errore
    } })
}

/// La notifica di avanzamento numero `n`.
pub fn avanzamento(token: &Value, n: u64) -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/progress",
            "params": { "progressToken": token, "progress": n, "message": "In attesa della risposta in Jarvis CCode" } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(v: Value) -> Azione {
        azione(&v.to_string())
    }

    #[test]
    fn inizializza() {
        let Azione::Rispondi(v) = r(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"claude"}}})) else { panic!() };
        assert_eq!(v["id"], 1);
        assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
        assert!(v["result"]["capabilities"]["tools"].is_object());
        assert_eq!(v["result"]["serverInfo"]["name"], "regia");
        let Azione::Rispondi(v) = r(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"9999-12-31"}})) else { panic!() };
        assert_eq!(v["result"]["protocolVersion"], PROTOCOLLO, "versione sconosciuta: la nostra");
        let Azione::Rispondi(v) = r(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}})) else { panic!() };
        assert_eq!(v["result"]["protocolVersion"], "2025-03-26");
        let Azione::Rispondi(p) = r(json!({"jsonrpc":"2.0","id":"a","method":"ping"})) else { panic!() };
        assert_eq!(p["result"], json!({}));
    }

    #[test]
    fn elenca_mostra_mockup() {
        let Azione::Rispondi(v) = r(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})) else { panic!() };
        assert_eq!(v["result"]["tools"][0]["name"], "mostra_mockup");
    }

    #[test]
    fn chiamata_valida() {
        let a = r(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"mostra_mockup","arguments":{
            "varianti":[{"nome":"A","url":"http://localhost:5173/"}],"domanda":"Quale?"},"_meta":{"progressToken":"t1"}}}));
        assert_eq!(
            a,
            Azione::Chiama {
                id: json!(3),
                varianti: vec![Variante { nome: "A".into(), url: "http://localhost:5173/".into() }],
                domanda: "Quale?".into(),
                avanzamento: Some(json!("t1")),
            }
        );
        let Azione::Rispondi(e) = r(json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"altro","arguments":{}}})) else { panic!() };
        assert!(e["error"].is_object());
        // Argomenti sbagliati: esito d'errore spiegato, non un errore di protocollo.
        let Azione::Rispondi(e) = r(json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"mostra_mockup","arguments":{"domanda":1}}})) else { panic!() };
        assert_eq!(e["result"]["isError"], true);
    }

    #[test]
    fn metodo_sconosciuto_errore() {
        let Azione::Rispondi(e) = r(json!({"jsonrpc":"2.0","id":6,"method":"resources/list"})) else { panic!() };
        assert_eq!(e["error"]["code"], -32601);
        let Azione::Rispondi(e) = azione("{non json") else { panic!() };
        assert_eq!(e["error"]["code"], -32700);
        assert_eq!(e["id"], Value::Null);
    }

    #[test]
    fn notifiche_senza_risposta() {
        assert_eq!(r(json!({"jsonrpc":"2.0","method":"notifications/initialized"})), Azione::Niente);
        assert_eq!(r(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}})), Azione::Annulla(json!(3)));
        assert_eq!(azione("   "), Azione::Niente);
    }

    #[test]
    fn nota_del_server_nel_testo_e_nei_dati() {
        let approvato = EsitoMockup::Approvato { variante: "B".into() };
        let nota = "Server di sviluppo sulla porta 5173 fermato.";
        let v = esito(json!(7), Ok((approvato.clone(), Some(nota.into()))));
        let testo = v["result"]["content"][0]["text"].as_str().unwrap();
        assert!(testo.contains("«B»") && testo.contains(nota), "{testo}");
        assert_eq!(v["result"]["structuredContent"], json!({"esito":"approvato", "variante":"B", "nota":nota}));
        let v = esito(json!(8), Ok((approvato, None)));
        assert!(v["result"]["structuredContent"].get("nota").is_none());
    }

    #[test]
    fn esito_in_testo() {
        let v = esito(json!(7), Ok((EsitoMockup::Modifica { variante: "A".into(), commento: "più aria".into() }, None)));
        assert_eq!(v["id"], 7);
        assert_eq!(v["result"]["isError"], false);
        let t = v["result"]["content"][0]["text"].as_str().unwrap();
        assert!(t.contains("modifica") && t.contains("più aria") && t.contains("A"), "{t}");
        assert_eq!(v["result"]["structuredContent"]["esito"], "modifica");
        let e = esito(json!(8), Err("chiamata interrotta".into()));
        assert_eq!(e["result"]["isError"], true);
    }

    #[test]
    fn strumenti_del_coordinatore() {
        let v = json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string();
        let Azione::Rispondi(r) = azione_come(&v, Ruolo::Coordinatore) else { panic!() };
        let strumenti = r["result"]["tools"].as_array().unwrap();
        let nomi: Vec<&str> = strumenti.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for n in ["elenca_sessioni", "leggi_schermo", "aggiorna_scheda", "proponi_prompt", "ritira_proposta", "blocca_sessione", "standby", "riprendi", "porta_in_primo_piano", "apri_sessione", "chiedi_revisione", "leggi_revisione"] {
            assert!(nomi.contains(&n), "{n} in {nomi:?}");
        }
        assert!(!nomi.contains(&"mostra_mockup"));
        assert!(!nomi.contains(&"sblocca_sessione"));
        assert!(nomi.contains(&"rispondi_a_sessione"));
        assert!(!nomi.contains(&"chiedi_a_sessione"));
        let revisione = strumenti.iter().find(|t| t["name"] == "chiedi_revisione").unwrap();
        let proprieta = &revisione["inputSchema"]["properties"];
        let descrizione = revisione["description"].as_str().unwrap().to_lowercase();
        if cfg!(windows) {
            assert_eq!(proprieta["revisore"]["enum"], json!(["codex"]));
            assert_eq!(proprieta["tipo"]["enum"], json!(["avversariale", "strumenti"]));
            assert!(!descrizione.contains("glm") && !descrizione.contains("sicurezza"));
        } else {
            assert_eq!(proprieta["revisore"]["enum"], json!(["codex", "glm"]));
            assert_eq!(proprieta["tipo"]["enum"], json!(["avversariale", "sicurezza", "strumenti"]));
        }
        let c = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"leggi_schermo","arguments":{"id":4}}}).to_string();
        assert_eq!(
            azione_come(&c, Ruolo::Coordinatore),
            Azione::Strumento { id: json!(3), nome: "leggi_schermo".into(), argomenti: json!({"id":4}), avanzamento: None }
        );
        // Una sessione normale non li ha.
        let Azione::Rispondi(e) = azione_come(&c, Ruolo::Sessione) else { panic!() };
        assert!(e["error"].is_object(), "{e}");
    }

    #[test]
    fn esito_strumento_in_testo() {
        let v = esito_strumento(json!(5), Ok(json!({"sessioni": []})));
        assert_eq!(v["result"]["isError"], false);
        assert!(v["result"]["content"][0]["text"].as_str().unwrap().contains("sessioni"));
        assert_eq!(esito_strumento(json!(5), Err("no".into()))["result"]["isError"], true);
    }

    #[test]
    fn il_coordinatore_chiede_solo_per_aprire_sessioni() {
        let c = consentiti_al_coordinatore();
        assert_eq!(c.len(), strumenti_coordinatore().len() - 2);
        assert!(c.contains(&"mcp__regia__elenca_sessioni".to_string()) && c.contains(&"mcp__regia__standby".to_string()));
        // `mcp__regia` da solo li consentirebbe tutti.
        assert!(!c.iter().any(|n| n == "mcp__regia" || n.contains("apri_sessione")), "{c:?}");
    }

    #[test]
    fn strumenti_delle_sessioni() {
        let v = json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string();
        let Azione::Rispondi(r) = azione(&v) else { panic!() };
        let nomi: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(nomi, ["mostra_mockup", "elenca_sessioni", "scrivi_a_sessione", "chiedi_a_sessione", "rispondi_a_sessione", "esegui_deploy"]);
        let c = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"chiedi_a_sessione","arguments":{"sessione":"api","domanda":"?"}}}).to_string();
        assert!(matches!(azione(&c), Azione::Strumento { .. }));
        let c = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"leggi_schermo","arguments":{"id":1}}}).to_string();
        assert!(matches!(azione(&c), Azione::Rispondi(_)), "strumenti del coordinatore: no");
    }
}
