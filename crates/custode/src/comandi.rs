//! Le operazioni del server MCP di Jarvis CCode come sottocomandi di `regia`, per chi non parla
//! MCP (un coordinatore che è un altro programma, uno script, una persona in una sessione).
//!
//! Qui si traducono solo gli argomenti: ogni comando diventa la stessa `Richiesta::Strumento` (o
//! `Richiesta::Mockup`) che manda `regia mcp`, con il segreto della sessione in cui gira. I
//! controlli restano nel custode: uno strumento del coordinatore chiamato da un'altra sessione è
//! rifiutato là, come via MCP. Nessun comando approva un permesso: non c'è uno strumento per farlo.
//! I deploy hanno regole proprie, in `deploy`.

use protocollo::Variante;
use serde_json::{Map, Value, json};
use std::time::Duration;

/// Quanto aspettare il custode per uno strumento che non aspetta l'utente (l'apertura di una
/// sessione locale carica il modello: fino a qualche minuto).
pub const ATTESA: Duration = Duration::from_secs(330);

/// Un comando di `regia` tradotto.
#[derive(Debug, PartialEq)]
pub enum Operazione {
    /// Uno strumento eseguito dal custode; `aspetta_utente`: la risposta arriva quando decide
    /// l'utente o un'altra sessione, senza limite di tempo (come via MCP).
    Strumento { nome: String, argomenti: Value, aspetta_utente: bool },
    /// `mostra_mockup`: aspetta la scelta dell'utente.
    Mockup { varianti: Vec<Variante>, domanda: String },
}

/// Come si usano i comandi degli strumenti.
pub const USO: &str = "\
strumenti (dentro una sessione di Jarvis CCode; quelli del coordinatore solo dal coordinatore):
  regia sessioni                                   elenca_sessioni
  regia schermo <id> [--righe N]                   leggi_schermo (senza la riga del prompt)
  regia scheda <id> [--compito t] [--attivita t] [--consiglio t] [--tag a,b]
  regia proponi <id> <testo…> --motivo \"…\"        proponi_prompt (parte col clic dell'utente)
  regia ritira <id>                                ritira_proposta
  regia blocca-sessione <id>                       blocca_sessione (sola lettura)
  regia standby <id> | riprendi <id>
  regia primo-piano <id>                           porta_in_primo_piano
  regia apri-sessione <progetto> [--scrittura] [--motivo \"…\"]
  regia revisione <id> <codex|glm> <avversariale|sicurezza|strumenti> --motivo \"…\" [--focus \"…\"]
  regia leggi-revisione <n>
  regia modelli                                    modelli_locali
  regia sessione-locale <progetto> (--modello m | --profilo p) <compito…>
  regia direttiva <id> <testo…>                    dai_direttiva (solo sessioni locali)
  regia chiedi <sessione> <domanda…>               chiedi_a_sessione (aspetta la risposta)
  regia scrivi <sessione> [--lavoro] <testo…>      scrivi_a_sessione (non aspetta risposta)
  regia inoltra <lavoro> <sessione>                inoltra_lavoro
  regia rispondi <n> <risposta…>                   rispondi_a_sessione
  regia deploy --motivo \"…\" <script> [argomenti]   esegui_deploy (aspetta la fine)
  regia mockup --domanda \"…\" <nome>=<url>…         mostra_mockup (aspetta l'utente)
  regia strumento <nome> [argomenti JSON]          qualsiasi altro strumento MCP";

/// I nomi degli strumenti MCP, di coordinatore e sessioni.
fn noti() -> Vec<String> {
    crate::mcp::strumenti_coordinatore()
        .into_iter()
        .chain(crate::mcp::strumenti_sessione())
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect()
}

/// Argomenti divisi in posizionali e opzioni `--nome valore` (o `--nome` da solo, per i sì/no).
struct Argomenti<'a> {
    posizionali: Vec<&'a str>,
    opzioni: Map<String, Value>,
}

/// Le opzioni senza valore.
const INTERRUTTORI: [&str; 2] = ["scrittura", "lavoro"];

fn dividi<'a>(args: &[&'a str]) -> Result<Argomenti<'a>, String> {
    let mut a = Argomenti { posizionali: vec![], opzioni: Map::new() };
    let mut i = 0;
    while i < args.len() {
        match args[i].strip_prefix("--") {
            Some(k) if INTERRUTTORI.contains(&k) => {
                a.opzioni.insert(k.into(), Value::Bool(true));
            }
            Some(k) if !k.is_empty() => {
                let v = args.get(i + 1).ok_or_else(|| format!("manca il valore di --{k}"))?;
                a.opzioni.insert(k.into(), Value::String(v.to_string()));
                i += 1;
            }
            // `--` da solo: il resto è testo, anche se comincia con `--`.
            Some(_) => {
                a.posizionali.extend(&args[i + 1..]);
                break;
            }
            None => a.posizionali.push(args[i]),
        }
        i += 1;
    }
    Ok(a)
}

impl Argomenti<'_> {
    fn id(&self, n: usize, cosa: &str) -> Result<u64, String> {
        let v = self.posizionali.get(n).ok_or_else(|| format!("manca {cosa}"))?;
        v.parse().map_err(|_| format!("{cosa} non valido: {v}"))
    }

    fn testo_da(&self, n: usize, cosa: &str) -> Result<String, String> {
        let t = self.posizionali.get(n..).unwrap_or_default().join(" ");
        if t.trim().is_empty() { Err(format!("manca {cosa}")) } else { Ok(t) }
    }

    fn opzione(&self, k: &str) -> Option<&str> {
        self.opzioni.get(k).and_then(Value::as_str)
    }

    fn richiesta(&self, k: &str) -> Result<&str, String> {
        self.opzione(k).ok_or_else(|| format!("manca --{k}"))
    }

    /// Nessun posizionale oltre i primi `n` e nessuna opzione fuori da `ammesse`.
    fn solo(&self, n: usize, ammesse: &[&str]) -> Result<(), String> {
        if let Some(x) = self.posizionali.get(n) {
            return Err(format!("argomento in più: {x}"));
        }
        match self.opzioni.keys().find(|k| !ammesse.contains(&k.as_str())) {
            Some(k) => Err(format!("opzione sconosciuta: --{k}")),
            None => Ok(()),
        }
    }
}

fn strumento(nome: &str, argomenti: Value) -> Operazione {
    let aspetta_utente = matches!(nome, "chiedi_a_sessione" | "esegui_deploy");
    Operazione::Strumento { nome: nome.into(), argomenti, aspetta_utente }
}

/// Il comando `args` (senza `regia`) come operazione. `None`: non è un comando degli strumenti.
pub fn da_argomenti(args: &[&str]) -> Option<Result<Operazione, String>> {
    let (comando, resto) = args.split_first()?;
    let traduci = |f: fn(&Argomenti) -> Result<Operazione, String>| Some(dividi(resto).and_then(|a| f(&a)));
    match *comando {
        // Il «browser» delle sessioni bloccate (`BROWSER`): non è fra i comandi da elencare.
        "accedi" => traduci(|a| {
            a.solo(1, &[])?;
            Ok(strumento("accedi", json!({ "url": a.testo_da(0, "l'indirizzo")? })))
        }),
        "sessioni" => traduci(|a| {
            a.solo(0, &[])?;
            Ok(strumento("elenca_sessioni", json!({})))
        }),
        "schermo" => traduci(|a| {
            a.solo(1, &["righe"])?;
            let mut v = json!({ "id": a.id(0, "l'id della sessione")? });
            if let Some(r) = a.opzione("righe") {
                v["righe"] = r.parse::<u64>().map_err(|_| format!("--righe non valido: {r}"))?.into();
            }
            Ok(strumento("leggi_schermo", v))
        }),
        "scheda" => traduci(|a| {
            a.solo(1, &["compito", "attivita", "consiglio", "tag"])?;
            let mut v = json!({ "id": a.id(0, "l'id della sessione")? });
            for k in ["compito", "attivita", "consiglio"] {
                if let Some(t) = a.opzione(k) {
                    v[k] = t.into();
                }
            }
            if let Some(t) = a.opzione("tag") {
                v["tag"] = t.split(',').map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>().into();
            }
            Ok(strumento("aggiorna_scheda", v))
        }),
        "proponi" => traduci(|a| {
            a.solo(usize::MAX, &["motivo"])?;
            let v = json!({ "id": a.id(0, "l'id della sessione")?, "testo": a.testo_da(1, "il testo del prompt")?, "motivo": a.richiesta("motivo")? });
            Ok(strumento("proponi_prompt", v))
        }),
        c @ ("ritira" | "blocca-sessione" | "standby" | "riprendi" | "primo-piano") => {
            let nome = match c {
                "ritira" => "ritira_proposta",
                "blocca-sessione" => "blocca_sessione",
                "primo-piano" => "porta_in_primo_piano",
                altro => altro,
            };
            Some(dividi(resto).and_then(|a| {
                a.solo(1, &[])?;
                Ok(strumento(nome, json!({ "id": a.id(0, "l'id della sessione")? })))
            }))
        }
        "apri-sessione" => traduci(|a| {
            a.solo(1, &["scrittura", "motivo"])?;
            let progetto = a.posizionali.first().ok_or("manca il nome del progetto")?;
            let mut v = json!({ "progetto": progetto, "sola_lettura": !a.opzioni.contains_key("scrittura") });
            if let Some(m) = a.opzione("motivo") {
                v["motivo"] = m.into();
            }
            Ok(strumento("apri_sessione", v))
        }),
        "revisione" => traduci(|a| {
            a.solo(3, &["motivo", "focus"])?;
            let revisore = a.posizionali.get(1).ok_or("manca il revisore (codex o glm)")?;
            let tipo = a.posizionali.get(2).ok_or("manca il tipo (avversariale, sicurezza o strumenti)")?;
            let mut v = json!({ "id": a.id(0, "l'id della sessione")?, "revisore": revisore, "tipo": tipo, "motivo": a.richiesta("motivo")? });
            if let Some(f) = a.opzione("focus") {
                v["focus"] = f.into();
            }
            Ok(strumento("chiedi_revisione", v))
        }),
        "leggi-revisione" => traduci(|a| {
            a.solo(1, &[])?;
            Ok(strumento("leggi_revisione", json!({ "revisione": a.id(0, "il numero della revisione")? })))
        }),
        "modelli" => traduci(|a| {
            a.solo(0, &[])?;
            Ok(strumento("modelli_locali", json!({})))
        }),
        "sessione-locale" => traduci(|a| {
            a.solo(usize::MAX, &["modello", "profilo"])?;
            let progetto = a.posizionali.first().ok_or("manca il nome del progetto")?;
            let mut v = json!({ "progetto": progetto, "compito": a.testo_da(1, "il compito")? });
            match (a.opzione("modello"), a.opzione("profilo")) {
                (Some(m), None) => v["modello"] = m.into(),
                (None, Some(p)) => v["profilo"] = p.into(),
                _ => return Err("serve --modello oppure --profilo".into()),
            }
            Ok(strumento("apri_sessione_locale", v))
        }),
        "direttiva" => traduci(|a| {
            a.solo(usize::MAX, &[])?;
            Ok(strumento("dai_direttiva", json!({ "id": a.id(0, "l'id della sessione")?, "testo": a.testo_da(1, "il testo della direttiva")? })))
        }),
        "chiedi" => traduci(|a| {
            a.solo(usize::MAX, &[])?;
            let s = a.posizionali.first().ok_or("manca la sessione (nome del progetto o id)")?;
            let sessione = s.parse::<u64>().map_or_else(|_| Value::from(*s), Value::from);
            Ok(strumento("chiedi_a_sessione", json!({ "sessione": sessione, "domanda": a.testo_da(1, "la domanda")? })))
        }),
        "scrivi" => traduci(|a| {
            a.solo(usize::MAX, &["lavoro"])?;
            let s = a.posizionali.first().ok_or("manca la sessione (nome del progetto o id)")?;
            let sessione = s.parse::<u64>().map_or_else(|_| Value::from(*s), Value::from);
            Ok(strumento("scrivi_a_sessione", json!({ "sessione": sessione, "messaggio": a.testo_da(1, "il messaggio")?, "lavoro": a.opzioni.contains_key("lavoro") })))
        }),
        "inoltra" => traduci(|a| {
            a.solo(2, &[])?;
            let s = a.posizionali.get(1).ok_or("manca la sessione (nome del progetto o id)")?;
            let sessione = s.parse::<u64>().map_or_else(|_| Value::from(*s), Value::from);
            Ok(strumento("inoltra_lavoro", json!({ "lavoro": a.id(0, "il numero del lavoro")?, "sessione": sessione })))
        }),
        "rispondi" => traduci(|a| {
            a.solo(usize::MAX, &[])?;
            Ok(strumento("rispondi_a_sessione", json!({ "domanda": a.id(0, "il numero della domanda")?, "risposta": a.testo_da(1, "la risposta")? })))
        }),
        "deploy" => traduci(|a| {
            a.solo(usize::MAX, &["motivo"])?;
            Ok(strumento("esegui_deploy", json!({ "comando": a.testo_da(0, "lo script")?, "motivo": a.richiesta("motivo")? })))
        }),
        "mockup" => traduci(|a| {
            a.solo(usize::MAX, &["domanda"])?;
            let varianti = a
                .posizionali
                .iter()
                .map(|v| match v.split_once('=') {
                    Some((nome, url)) if !nome.is_empty() && !url.is_empty() => Ok(Variante { nome: nome.into(), url: url.into() }),
                    _ => Err(format!("variante non valida: {v} (serve nome=url)")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if varianti.is_empty() {
                return Err("serve almeno una variante nome=url".into());
            }
            Ok(Operazione::Mockup { varianti, domanda: a.richiesta("domanda")?.into() })
        }),
        "strumento" => Some((|| {
            let nome = resto.first().ok_or("manca il nome dello strumento")?;
            if *nome == "mostra_mockup" {
                return Err("per mostra_mockup usa «regia mockup»".into());
            }
            if !noti().iter().any(|n| n == nome) {
                return Err(format!("strumento sconosciuto: {nome}"));
            }
            let argomenti = match resto.get(1..).unwrap_or_default() {
                [] => json!({}),
                [j] => serde_json::from_str::<Value>(j).map_err(|e| format!("argomenti JSON: {e}"))?,
                _ => return Err("gli argomenti vanno in un solo JSON fra apici".into()),
            };
            if !argomenti.is_object() {
                return Err("gli argomenti devono essere un oggetto JSON".into());
            }
            Ok(strumento(nome, argomenti))
        })()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(args: &[&str]) -> Operazione {
        da_argomenti(args).expect("comando degli strumenti").expect("argomenti validi")
    }

    fn errore(args: &[&str]) -> String {
        da_argomenti(args).expect("comando degli strumenti").expect_err("argomenti non validi")
    }

    fn s(nome: &str, argomenti: Value) -> Operazione {
        strumento(nome, argomenti)
    }

    #[test]
    fn comandi_tradotti_negli_strumenti_mcp() {
        assert_eq!(op(&["sessioni"]), s("elenca_sessioni", json!({})));
        assert_eq!(op(&["schermo", "3"]), s("leggi_schermo", json!({ "id": 3 })));
        assert_eq!(op(&["schermo", "3", "--righe", "20"]), s("leggi_schermo", json!({ "id": 3, "righe": 20 })));
        assert_eq!(
            op(&["scheda", "2", "--compito", "login", "--tag", "web, urgente,"]),
            s("aggiorna_scheda", json!({ "id": 2, "compito": "login", "tag": ["web", "urgente"] }))
        );
        assert_eq!(
            op(&["proponi", "4", "esegui", "i", "test", "--motivo", "dopo la modifica"]),
            s("proponi_prompt", json!({ "id": 4, "testo": "esegui i test", "motivo": "dopo la modifica" }))
        );
        assert_eq!(op(&["ritira", "4"]), s("ritira_proposta", json!({ "id": 4 })));
        assert_eq!(op(&["blocca-sessione", "5"]), s("blocca_sessione", json!({ "id": 5 })));
        assert_eq!(op(&["standby", "5"]), s("standby", json!({ "id": 5 })));
        assert_eq!(op(&["riprendi", "5"]), s("riprendi", json!({ "id": 5 })));
        assert_eq!(op(&["primo-piano", "6"]), s("porta_in_primo_piano", json!({ "id": 6 })));
        assert_eq!(op(&["apri-sessione", "api"]), s("apri_sessione", json!({ "progetto": "api", "sola_lettura": true })));
        assert_eq!(
            op(&["apri-sessione", "api", "--scrittura", "--motivo", "correggere"]),
            s("apri_sessione", json!({ "progetto": "api", "sola_lettura": false, "motivo": "correggere" }))
        );
        assert_eq!(
            op(&["revisione", "2", "codex", "avversariale", "--motivo", "login", "--focus", "auth.rs"]),
            s("chiedi_revisione", json!({ "id": 2, "revisore": "codex", "tipo": "avversariale", "motivo": "login", "focus": "auth.rs" }))
        );
        assert_eq!(op(&["leggi-revisione", "7"]), s("leggi_revisione", json!({ "revisione": 7 })));
        assert_eq!(op(&["modelli"]), s("modelli_locali", json!({})));
        assert_eq!(
            op(&["sessione-locale", "api", "--modello", "qwen", "scrivi", "un", "test"]),
            s("apri_sessione_locale", json!({ "progetto": "api", "modello": "qwen", "compito": "scrivi un test" }))
        );
        // La risposta arriva a deploy finito: può volerci molto.
        assert_eq!(
            op(&["deploy", "--motivo", "lo hai chiesto", "./rilascia.sh", "1.2.0"]),
            Operazione::Strumento { nome: "esegui_deploy".into(), argomenti: json!({ "comando": "./rilascia.sh 1.2.0", "motivo": "lo hai chiesto" }), aspetta_utente: true }
        );
        assert_eq!(op(&["direttiva", "8", "esegui", "cargo", "test"]), s("dai_direttiva", json!({ "id": 8, "testo": "esegui cargo test" })));
        assert_eq!(
            op(&["chiedi", "api", "che", "formato?"]),
            Operazione::Strumento { nome: "chiedi_a_sessione".into(), argomenti: json!({ "sessione": "api", "domanda": "che formato?" }), aspetta_utente: true }
        );
        assert!(matches!(op(&["chiedi", "3", "ciao"]), Operazione::Strumento { argomenti, .. } if argomenti["sessione"] == 3));
        assert_eq!(op(&["rispondi", "2", "JSON"]), s("rispondi_a_sessione", json!({ "domanda": 2, "risposta": "JSON" })));
        assert_eq!(
            op(&["mockup", "--domanda", "Quale?", "A=http://localhost:5173/a", "B=http://localhost:5173/b?x=1"]),
            Operazione::Mockup {
                varianti: vec![
                    Variante { nome: "A".into(), url: "http://localhost:5173/a".into() },
                    Variante { nome: "B".into(), url: "http://localhost:5173/b?x=1".into() },
                ],
                domanda: "Quale?".into(),
            }
        );
        assert_eq!(op(&["strumento", "profili"]), s("profili", json!({})));
        assert_eq!(op(&["strumento", "togli_profilo", r#"{"nome":"x"}"#]), s("togli_profilo", json!({ "nome": "x" })));
        assert_eq!(op(&["scrivi", "3", "--lavoro", "aggiorna", "il", "client"]), s("scrivi_a_sessione", json!({ "sessione": 3, "messaggio": "aggiorna il client", "lavoro": true })));
        assert_eq!(op(&["scrivi", "web", "ho cambiato l'API"]), s("scrivi_a_sessione", json!({ "sessione": "web", "messaggio": "ho cambiato l'API", "lavoro": false })));
        // Dopo `--` il testo può cominciare con `--`.
        assert_eq!(op(&["direttiva", "1", "--", "--help"]), s("dai_direttiva", json!({ "id": 1, "testo": "--help" })));
    }

    #[test]
    fn argomenti_sbagliati_spiegati() {
        assert_eq!(errore(&["schermo"]), "manca l'id della sessione");
        assert_eq!(errore(&["schermo", "x"]), "l'id della sessione non valido: x");
        assert_eq!(errore(&["schermo", "1", "2"]), "argomento in più: 2");
        assert_eq!(errore(&["standby", "1", "--forza", "sì"]), "opzione sconosciuta: --forza");
        assert_eq!(errore(&["proponi", "1", "fai"]), "manca --motivo");
        assert_eq!(errore(&["proponi", "1", "--motivo", "x"]), "manca il testo del prompt");
        assert_eq!(errore(&["scheda", "1", "--compito"]), "manca il valore di --compito");
        assert_eq!(errore(&["sessione-locale", "api", "fai"]), "serve --modello oppure --profilo");
        assert_eq!(errore(&["mockup", "--domanda", "q", "senza-url"]), "variante non valida: senza-url (serve nome=url)");
        assert_eq!(errore(&["mockup", "--domanda", "q"]), "serve almeno una variante nome=url");
        assert_eq!(errore(&["strumento", "mostra_mockup"]), "per mostra_mockup usa «regia mockup»");
        assert_eq!(errore(&["strumento", "sblocca_sessione"]), "strumento sconosciuto: sblocca_sessione");
        assert_eq!(errore(&["blocca-sessione", "5", "--scrittura"]), "opzione sconosciuta: --scrittura");
        assert_eq!(errore(&["strumento", "consenti_permesso"]), "strumento sconosciuto: consenti_permesso");
        assert_eq!(errore(&["strumento", "profili", "[1]"]), "gli argomenti devono essere un oggetto JSON");
        // I comandi che non sono strumenti restano a `regia`.
        for c in ["elenco", "apri", "chiudi", "progetti", "mcp", "segnale"] {
            assert!(da_argomenti(&[c]).is_none(), "{c}");
        }
        assert!(da_argomenti(&[]).is_none());
    }

    /// Ogni comando arriva a uno strumento MCP esistente, e nessuno strumento approva permessi.
    #[test]
    fn solo_strumenti_mcp_e_mai_permessi() {
        let noti = noti();
        for n in &noti {
            assert!(!n.contains("permess") && !n.contains("consent") && !n.contains("approv"), "{n}");
        }
        let prove: [&[&str]; 21] = [
            &["scrivi", "p", "--lavoro", "x"],
            &["inoltra", "1", "p"],
            &["sessioni"],
            &["schermo", "1"],
            &["scheda", "1"],
            &["proponi", "1", "x", "--motivo", "y"],
            &["ritira", "1"],
            &["blocca-sessione", "1"],
            &["standby", "1"],
            &["riprendi", "1"],
            &["primo-piano", "1"],
            &["apri-sessione", "p"],
            &["revisione", "1", "glm", "sicurezza", "--motivo", "m"],
            &["leggi-revisione", "1"],
            &["modelli"],
            &["sessione-locale", "p", "--profilo", "Codex", "c"],
            &["direttiva", "1", "x"],
            &["chiedi", "p", "x"],
            &["rispondi", "1", "x"],
            &["strumento", "profili"],
            &["strumento", "salva_profilo", "{}"],
        ];
        for p in prove {
            match op(p) {
                Operazione::Strumento { nome, .. } => assert!(noti.contains(&nome), "{p:?} → {nome}"),
                Operazione::Mockup { .. } => panic!("{p:?}"),
            }
        }
    }
}
