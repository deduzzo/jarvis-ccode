//! Il server MCP di Regia (`regia mcp`): messaggi JSON-RPC su stdio, uno per riga. Offre lo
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
    /// Claude non aspetta più la chiamata `id`.
    Annulla(Value),
    Niente,
}

pub fn strumento() -> Value {
    json!({
        "name": "mostra_mockup",
        "description": "Mostra all'utente, dentro Regia, una o più varianti di un'interfaccia servite in locale (http://localhost:PORTA/... o file:// dentro la cartella del progetto) e aspetta la sua decisione: approvato (con la variante scelta), modifica (con la variante e un commento da applicare) o rimandato. Usalo quando serve il parere dell'utente su un mockup; dopo una modifica, aggiorna la pagina e richiamalo.",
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

/// Da una riga ricevuta all'azione.
pub fn azione(riga: &str) -> Azione {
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
        "tools/list" => ok(json!({ "tools": [strumento()] })),
        "tools/call" => {
            let p = &m["params"];
            if p["name"] != "mostra_mockup" {
                return Azione::Rispondi(errore(id, -32602, "strumento sconosciuto"));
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

/// La risposta a `tools/call` con l'esito, o con l'errore spiegato.
pub fn esito(id: Value, e: Result<EsitoMockup, String>) -> Value {
    let (testo, strutturato, errore) = match e {
        Ok(EsitoMockup::Approvato { variante }) => {
            (format!("L'utente ha approvato la variante «{variante}»."), json!({ "esito": "approvato", "variante": variante }), false)
        }
        Ok(EsitoMockup::Modifica { variante, commento }) => (
            format!("L'utente chiede una modifica alla variante «{variante}»:\n{commento}\nApplica la modifica e mostra di nuovo il mockup."),
            json!({ "esito": "modifica", "variante": variante, "commento": commento }),
            false,
        ),
        Ok(EsitoMockup::Rimandato) => {
            ("L'utente ha rimandato la decisione: prosegui senza aspettarla.".to_string(), json!({ "esito": "rimandato" }), false)
        }
        Err(m) => (format!("Mockup non mostrato: {m}"), json!({ "errore": m }), true),
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": {
        "content": [{ "type": "text", "text": testo }],
        "structuredContent": strutturato,
        "isError": errore
    } })
}

/// La notifica di avanzamento numero `n`.
pub fn avanzamento(token: &Value, n: u64) -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/progress",
            "params": { "progressToken": token, "progress": n, "message": "In attesa della risposta dell'utente in Regia" } })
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
    fn esito_in_testo() {
        let v = esito(json!(7), Ok(EsitoMockup::Modifica { variante: "A".into(), commento: "più aria".into() }));
        assert_eq!(v["id"], 7);
        assert_eq!(v["result"]["isError"], false);
        let t = v["result"]["content"][0]["text"].as_str().unwrap();
        assert!(t.contains("modifica") && t.contains("più aria") && t.contains("A"), "{t}");
        assert_eq!(v["result"]["structuredContent"]["esito"], "modifica");
        let e = esito(json!(8), Err("chiamata interrotta".into()));
        assert_eq!(e["result"]["isError"], true);
    }
}
