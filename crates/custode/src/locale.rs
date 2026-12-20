//! Sessioni con un modello locale. Il fornitore predefinito è Unsloth Studio: i modelli si
//! caricano lì, Jarvis CCode li elenca, li carica con parametri ottimizzati e avvia Claude Code con
//! l'ambiente che Unsloth gli prepara, solo per quella sessione (nessuna configurazione globale).
//!
//! La chiave di Unsloth arriva da `unsloth start claude --no-launch`, resta in memoria e
//! nell'ambiente del processo della sessione: mai su disco, mai nel diario.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Indirizzo predefinito di Unsloth Studio: vale quando le impostazioni non ne danno un altro
/// (ed è quello che `unsloth start` dice di solito).
pub const INDIRIZZO: &str = "127.0.0.1:8888";

/// Variabili che le impostazioni non possono cambiare: indirizzo e chiave sono di Unsloth (l'indirizzo
/// ha la sua impostazione), le credenziali di Claude restano spente.
const VIETATE: [&str; 4] = ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"];

/// Le impostazioni delle sessioni locali che arrivano dalla finestra: l'indirizzo di Unsloth Studio
/// (vuoto: quello che dice Unsloth) e variabili d'ambiente in più per le sue sessioni.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Impostazioni {
    pub indirizzo: Option<String>,
    pub variabili: Vec<(String, String)>,
}

impl Impostazioni {
    /// Dalla richiesta della finestra, tenendo solo ciò che è valido.
    pub fn da(indirizzo: &str, variabili: &[(String, String)]) -> Self {
        Impostazioni {
            indirizzo: indirizzo_valido(indirizzo),
            variabili: variabili.iter().filter(|(k, v)| variabile_valida(k, v)).cloned().collect(),
        }
    }
}

/// `host:porta` da un indirizzo scritto dall'utente (`http://` e la barra finale si tolgono). Solo
/// indirizzi di questo Mac: la chiave di Unsloth non esce.
pub fn indirizzo_valido(s: &str) -> Option<String> {
    let s = s.trim();
    let s = s.strip_prefix("http://").unwrap_or(s).trim_end_matches('/');
    let (host, porta) = s.rsplit_once(':')?;
    let locale = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    (locale && porta.parse::<u16>().is_ok_and(|p| p > 0)).then(|| s.to_string())
}

/// Un nome di variabile d'ambiente (maiuscole, cifre, `_`) che si può impostare, con un valore
/// senza a capo né zeri.
pub fn variabile_valida(k: &str, v: &str) -> bool {
    !k.is_empty()
        && !k.starts_with(|c: char| c.is_ascii_digit())
        && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !VIETATE.contains(&k)
        && !k.starts_with("REGIA_")
        && !v.contains(['\n', '\r', '\0'])
}

/// L'ambiente di una sessione locale, completato: l'indirizzo delle impostazioni al posto di quello
/// di Unsloth, le variabili della spec (attribuzione spenta, che altrimenti invalida la cache del
/// modello a ogni turno; niente traffico non essenziale; niente cache dei prompt di Anthropic;
/// contesto uguale a quello caricato), poi quelle in più delle impostazioni.
pub fn completa_ambiente(mut amb: Vec<(String, String)>, imp: &Impostazioni, contesto: Option<u64>) -> Vec<(String, String)> {
    let metti = |amb: &mut Vec<(String, String)>, k: &str, v: String| {
        amb.retain(|(c, _)| c != k);
        amb.push((k.to_string(), v));
    };
    if let Some(i) = &imp.indirizzo {
        // Il percorso dopo l'indirizzo (se Unsloth ne dà uno) resta.
        let percorso = valore(&amb, "ANTHROPIC_BASE_URL")
            .and_then(|u| u.strip_prefix("http://"))
            .and_then(|r| r.find('/').map(|n| r[n..].to_string()))
            .unwrap_or_default();
        metti(&mut amb, "ANTHROPIC_BASE_URL", format!("http://{i}{percorso}"));
    }
    metti(&mut amb, "CLAUDE_CODE_ATTRIBUTION_HEADER", "0".into());
    metti(&mut amb, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into());
    metti(&mut amb, "DISABLE_PROMPT_CACHING", "1".into());
    if let Some(c) = contesto {
        metti(&mut amb, "CLAUDE_CODE_MAX_CONTEXT_TOKENS", c.to_string());
    }
    for (k, v) in &imp.variabili {
        if variabile_valida(k, v) {
            metti(&mut amb, k, v.clone());
        }
    }
    amb
}

/// Argomenti di Claude Code per un modello locale (come `unsloth start --lean`): metà prompt di
/// sistema e quattro strumenti. Misure in `docs/prove/modelli-locali.md`.
pub const ARGOMENTI_CLAUDE: [&str; 2] = ["--exclude-dynamic-system-prompt-sections", "--tools=Bash,Read,Edit,Write"];

/// Il modello di una sessione locale, salvato con la sessione: la ripresa riparte con lo stesso.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Locale {
    /// `unsloth` (modello di Unsloth Studio) o `endpoint` (profilo salvato con un server).
    pub fornitore: String,
    pub modello: String,
    /// Il profilo salvato da cui viene (per `endpoint`: le coordinate stanno lì).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profilo: Option<String>,
    /// L'impronta del profilo approvato all'apertura: se poi cambia, la sessione non riparte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impronta: Option<String>,
}

impl Locale {
    /// Il nome da mostrare nella tessera: il profilo, o il modello senza percorso.
    pub fn etichetta(&self) -> String {
        match &self.profilo {
            Some(p) => p.clone(),
            None => self.modello.rsplit('/').next().unwrap_or(&self.modello).trim_end_matches("-GGUF").to_string(),
        }
    }
}

/// Un modello disponibile nel fornitore.
pub use protocollo::ModelloLocale as Modello;

/// Parametri di caricamento scelti da `ottimizza`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Parametri {
    pub contesto: u64,
    /// Tipo della cache KV: `q8_0` dimezza la memoria quasi senza perdite, `q4_0` se manca spazio.
    pub kv: &'static str,
    /// Uno slot per sessione: ognuna tiene in cache il suo prefisso (il prompt di sistema).
    pub slot: u32,
    pub batch: u32,
    pub ubatch: u32,
}

/// Sceglie i parametri dal peso del modello, dalla memoria libera e dalle sessioni che lo useranno.
/// Il contesto per sessione parte da 64k (il prompt di Claude Code ne usa circa 19k) e scende se la
/// memoria non basta; la cache KV passa a 4 bit solo quando serve.
pub fn ottimizza(peso_mb: u64, libera_mb: u64, sessioni: u32) -> Parametri {
    let slot = sessioni.clamp(1, 4);
    // Margine per il sistema e per le altre sessioni di Claude Code.
    let disponibile = libera_mb.saturating_sub(peso_mb).saturating_sub(3072);
    // Stima prudente della cache KV di un modello medio: ~40 KB per token a 8 bit.
    let per_token_kb = |kv: &str| if kv == "q4_0" { 20 } else { 40 };
    let mut scelta = None;
    'fuori: for kv in ["q8_0", "q4_0"] {
        for contesto in [65_536u64, 49_152, 32_768] {
            let mb = contesto * u64::from(slot) * per_token_kb(kv) / 1024;
            if mb <= disponibile {
                scelta = Some((kv, contesto));
                break 'fuori;
            }
        }
    }
    let (kv, contesto) = scelta.unwrap_or(("q4_0", 32_768));
    Parametri { contesto, kv, slot, batch: 2048, ubatch: 1024 }
}

/// Il corpo di `POST /v1/load` di Unsloth per i parametri dati.
pub fn richiesta_caricamento(id: &str, quant: Option<&str>, p: &Parametri) -> serde_json::Value {
    let mut v = serde_json::json!({
        "model_path": id,
        "max_seq_length": p.contesto * u64::from(p.slot),
        "cache_type_kv": p.kv,
        "n_parallel": p.slot,
        "n_batch": p.batch,
        "n_ubatch": p.ubatch,
        "disable_vision": true,
        "force_reload": true,
    });
    if let Some(q) = quant {
        v["gguf_variant"] = q.into();
    }
    v
}

/// L'ambiente che `unsloth start claude --no-launch` stampa: `unset X` diventa `X=""` (Claude Code
/// tratta il vuoto come assente), `export K=V` resta, con gli apici della shell tolti.
pub fn analizza_ambiente(testo: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut metti = |k: &str, val: String| {
        if !k.is_empty() && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            v.retain(|(c, _)| c != k);
            v.push((k.to_string(), val));
        }
    };
    for riga in testo.lines() {
        let riga = riga.trim();
        if let Some(k) = riga.strip_prefix("unset ") {
            metti(k.trim(), String::new());
        } else if let Some(resto) = riga.strip_prefix("export ") {
            if let Some((k, val)) = resto.split_once('=') {
                metti(k.trim(), togli_apici(val.trim()));
            }
        }
    }
    v
}

fn togli_apici(s: &str) -> String {
    if s.len() >= 2 && ((s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"'))) {
        return s[1..s.len() - 1].to_string();
    }
    s.to_string()
}

/// Il valore di una variabile nell'ambiente analizzato.
pub fn valore<'a>(amb: &'a [(String, String)], k: &str) -> Option<&'a str> {
    amb.iter().find(|(c, _)| c == k).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
}

/// I modelli dalla risposta di `GET /v1/models`, i caricati per primi.
pub fn analizza_modelli(corpo: &str) -> Result<Vec<Modello>, String> {
    let v: serde_json::Value = serde_json::from_str(corpo).map_err(|e| format!("risposta di Unsloth non valida: {e}"))?;
    let dati = v["data"].as_array().ok_or("risposta di Unsloth senza «data»")?;
    let mut m: Vec<Modello> = dati
        .iter()
        .filter_map(|d| {
            let id = d["id"].as_str()?.to_string();
            let nome = d["display_name"].as_str().map(str::to_string).unwrap_or_else(|| id.rsplit('/').next().unwrap_or(&id).to_string());
            Some(Modello {
                nome,
                quant: d["quant"].as_str().map(str::to_string),
                caricato: d["loaded"].as_bool().unwrap_or(false),
                contesto: d["context_length"].as_u64(),
                id,
            })
        })
        .collect();
    m.sort_by_key(|x| !x.caricato);
    Ok(m)
}

/// Una richiesta HTTP/1.1 al fornitore locale. Solo indirizzi locali: la chiave non esce dal Mac.
pub fn http(indirizzo: &str, metodo: &str, percorso: &str, chiave: &str, corpo: Option<&str>, attesa: Duration) -> Result<(u16, String), String> {
    let host = indirizzo.split(':').next().unwrap_or_default();
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(format!("fornitore non locale: {indirizzo}"));
    }
    let mut s = TcpStream::connect(indirizzo).map_err(|_| format!("Unsloth Studio non risponde su {indirizzo}: è aperto?"))?;
    let _ = s.set_read_timeout(Some(attesa));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let corpo = corpo.unwrap_or("");
    let testa = format!(
        "{metodo} {percorso} HTTP/1.1\r\nHost: {indirizzo}\r\nAuthorization: Bearer {chiave}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        corpo.len()
    );
    s.write_all(testa.as_bytes()).and_then(|_| s.write_all(corpo.as_bytes())).map_err(|e| format!("scrittura: {e}"))?;
    let mut r = Vec::new();
    s.read_to_end(&mut r).map_err(|e| format!("lettura: {e}"))?;
    let r = String::from_utf8_lossy(&r).into_owned();
    let (testa, corpo) = r.split_once("\r\n\r\n").ok_or("risposta HTTP incompleta")?;
    let codice = testa.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or("risposta HTTP senza codice")?;
    let corpo = if testa.to_ascii_lowercase().contains("transfer-encoding: chunked") { a_pezzi(corpo) } else { corpo.to_string() };
    Ok((codice, corpo))
}

/// Ricompone un corpo `Transfer-Encoding: chunked`.
fn a_pezzi(mut s: &str) -> String {
    let mut fuori = String::new();
    while let Some((n, resto)) = s.split_once("\r\n") {
        let Ok(n) = usize::from_str_radix(n.trim(), 16) else { break };
        if n == 0 || resto.len() < n {
            break;
        }
        fuori.push_str(&resto[..n]);
        s = resto[n..].strip_prefix("\r\n").unwrap_or(&resto[n..]);
    }
    fuori
}

/// L'ambiente per Claude Code da Unsloth (`unsloth start claude --no-launch`), dalla shell di
/// login dell'utente per trovare `unsloth` nel suo PATH. Con `modello` Unsloth lo carica se serve.
pub fn ambiente_unsloth(modello: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let mut argomenti = vec!["start".to_string(), "claude".to_string(), "--no-launch".to_string()];
    if let Some(m) = modello {
        argomenti.extend(["--model".to_string(), m.to_string()]);
    }
    let (shell, argomenti) = sistema::programmi::nella_shell_di_login("unsloth", argomenti).map_err(|e| format!("unsloth: {e}"))?;
    let mut c = std::process::Command::new(shell);
    c.args(argomenti);
    let out = c.stdin(std::process::Stdio::null()).output().map_err(|e| format!("unsloth: {e}"))?;
    let amb = analizza_ambiente(&String::from_utf8_lossy(&out.stdout));
    if valore(&amb, "ANTHROPIC_BASE_URL").is_none() || valore(&amb, "ANTHROPIC_AUTH_TOKEN").is_none() {
        return Err("Unsloth Studio non ha dato l'ambiente per Claude Code: è aperto, con un modello caricato?".into());
    }
    Ok(amb)
}

/// Il peso del modello scaricato, in MB, da `GET /api/models/cached-gguf`.
pub fn peso_mb(indirizzo: &str, chiave: &str, id: &str) -> Option<u64> {
    let (codice, corpo) = http(indirizzo, "GET", "/api/models/cached-gguf", chiave, None, Duration::from_secs(10)).ok()?;
    if codice != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&corpo).ok()?;
    v["cached"].as_array()?.iter().find(|m| m["repo_id"] == id)?["size_bytes"].as_u64().map(|b| b / (1024 * 1024))
}

/// I modelli del fornitore, con l'ambiente di Unsloth per la chiave e l'indirizzo delle impostazioni.
pub fn modelli(imp: &Impostazioni) -> Result<Vec<Modello>, String> {
    let amb = completa_ambiente(ambiente_unsloth(None)?, imp, None);
    let indirizzo = valore(&amb, "ANTHROPIC_BASE_URL").and_then(indirizzo_da_url).ok_or("indirizzo di Unsloth mancante")?;
    let chiave = valore(&amb, "ANTHROPIC_AUTH_TOKEN").ok_or("chiave di Unsloth mancante")?;
    let (codice, corpo) = http(&indirizzo, "GET", "/v1/models", chiave, None, Duration::from_secs(10))?;
    if codice != 200 {
        return Err(format!("Unsloth: HTTP {codice} su /v1/models"));
    }
    analizza_modelli(&corpo)
}

/// `host:porta` da `ANTHROPIC_BASE_URL`.
pub fn indirizzo_da_url(url: &str) -> Option<String> {
    let s = url.strip_prefix("http://")?;
    Some(s.split('/').next()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiente_di_unsloth() {
        let t = "Loading model: x\nunset ANTHROPIC_API_KEY\nexport ANTHROPIC_BASE_URL=http://127.0.0.1:8888\nexport ANTHROPIC_AUTH_TOKEN=sk-unsloth-prova\nexport CLAUDE_CODE_AUTO_COMPACT_WINDOW=''\nexport ANTHROPIC_MODEL=unsloth/Qwen3.5-9B-GGUF:Q4_K_M\nexport cattivo=1\nANTHROPIC_API_KEY= claude --model x";
        let a = analizza_ambiente(t);
        assert_eq!(valore(&a, "ANTHROPIC_BASE_URL"), Some("http://127.0.0.1:8888"));
        assert_eq!(valore(&a, "ANTHROPIC_MODEL"), Some("unsloth/Qwen3.5-9B-GGUF:Q4_K_M"));
        assert!(a.contains(&("ANTHROPIC_API_KEY".into(), String::new())));
        assert!(a.contains(&("CLAUDE_CODE_AUTO_COMPACT_WINDOW".into(), String::new())));
        assert!(!a.iter().any(|(k, _)| k == "cattivo"));
        assert_eq!(indirizzo_da_url("http://127.0.0.1:8888").as_deref(), Some("127.0.0.1:8888"));
    }

    #[test]
    fn indirizzo_e_variabili_dalle_impostazioni() {
        assert_eq!(indirizzo_valido(" http://127.0.0.1:9999/ ").as_deref(), Some("127.0.0.1:9999"));
        assert_eq!(indirizzo_valido("localhost:8080").as_deref(), Some("localhost:8080"));
        assert_eq!(indirizzo_valido("[::1]:8888").as_deref(), Some("[::1]:8888"));
        // Fuori dal Mac, senza porta o con una porta assurda: no.
        for x in ["10.0.0.2:8888", "esempio.it:80", "127.0.0.1", "127.0.0.1:0", "127.0.0.1:99999", ""] {
            assert_eq!(indirizzo_valido(x), None, "{x}");
        }
        let v = |k: &str, x: &str| (k.to_string(), x.to_string());
        let imp = Impostazioni::da(
            "127.0.0.1:9999",
            &[v("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "8000"), v("ANTHROPIC_AUTH_TOKEN", "rubata"), v("REGIA_SEGRETO", "x"), v("minuscolo", "1"), v("A_CAPO", "1\n2"), v("1X", "1")],
        );
        assert_eq!(imp.indirizzo.as_deref(), Some("127.0.0.1:9999"));
        assert_eq!(imp.variabili, vec![v("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "8000")]);

        // L'ambiente di Unsloth completato.
        let unsloth = vec![v("ANTHROPIC_BASE_URL", "http://127.0.0.1:8888"), v("ANTHROPIC_AUTH_TOKEN", "sk-unsloth"), v("CLAUDE_CODE_ATTRIBUTION_HEADER", "1")];
        let a = completa_ambiente(unsloth.clone(), &imp, Some(65_536));
        assert_eq!(valore(&a, "ANTHROPIC_BASE_URL"), Some("http://127.0.0.1:9999"));
        assert_eq!(valore(&a, "ANTHROPIC_AUTH_TOKEN"), Some("sk-unsloth"));
        assert_eq!(valore(&a, "CLAUDE_CODE_ATTRIBUTION_HEADER"), Some("0"));
        assert_eq!(valore(&a, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"), Some("1"));
        assert_eq!(valore(&a, "DISABLE_PROMPT_CACHING"), Some("1"));
        assert_eq!(valore(&a, "CLAUDE_CODE_MAX_CONTEXT_TOKENS"), Some("65536"));
        assert_eq!(valore(&a, "CLAUDE_CODE_MAX_OUTPUT_TOKENS"), Some("8000"));
        assert_eq!(a.iter().filter(|(k, _)| k == "CLAUDE_CODE_ATTRIBUTION_HEADER").count(), 1);
        // Senza impostazioni l'indirizzo resta quello di Unsloth, col suo percorso.
        let a = completa_ambiente(vec![v("ANTHROPIC_BASE_URL", "http://127.0.0.1:8888/anthropic")], &Impostazioni::default(), None);
        assert_eq!(valore(&a, "ANTHROPIC_BASE_URL"), Some("http://127.0.0.1:8888/anthropic"));
        assert_eq!(valore(&a, "CLAUDE_CODE_MAX_CONTEXT_TOKENS"), None);
        let a = completa_ambiente(vec![v("ANTHROPIC_BASE_URL", "http://127.0.0.1:8888/anthropic")], &imp, None);
        assert_eq!(valore(&a, "ANTHROPIC_BASE_URL"), Some("http://127.0.0.1:9999/anthropic"));
    }

    #[test]
    fn modelli_caricati_per_primi() {
        let c = r#"{"data":[{"id":"unsloth/B-GGUF","loaded":false,"display_name":"B"},{"id":"unsloth/A-GGUF","loaded":true,"quant":"Q4_K_M","context_length":65536}]}"#;
        let m = analizza_modelli(c).unwrap();
        assert_eq!(m[0].id, "unsloth/A-GGUF");
        assert!(m[0].caricato && m[0].nome == "A-GGUF" && m[0].contesto == Some(65536));
        assert_eq!(m[1].nome, "B");
    }

    #[test]
    fn ottimizza_scende_con_la_memoria() {
        let largo = ottimizza(6000, 24_000, 1);
        assert_eq!((largo.kv, largo.contesto, largo.slot), ("q8_0", 65_536, 1));
        let due = ottimizza(6000, 24_000, 2);
        assert_eq!(due.slot, 2);
        let stretto = ottimizza(6000, 11_000, 2);
        assert!(stretto.kv == "q4_0" || stretto.contesto < 65_536);
        let r = richiesta_caricamento("unsloth/A", Some("Q4_K_M"), &largo);
        assert_eq!(r["cache_type_kv"], "q8_0");
        assert_eq!(r["disable_vision"], true);
        assert_eq!(r["gguf_variant"], "Q4_K_M");
    }

    #[test]
    fn solo_fornitori_locali() {
        assert!(http("10.0.0.1:8888", "GET", "/v1/models", "k", None, Duration::from_secs(1)).unwrap_err().contains("non locale"));
    }

    #[test]
    fn corpo_a_pezzi() {
        assert_eq!(a_pezzi("4\r\nciao\r\n3\r\n ok\r\n0\r\n\r\n"), "ciao ok");
    }
}
