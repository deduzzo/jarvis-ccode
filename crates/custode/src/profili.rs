//! I profili delle sessioni: con che cosa parte una sessione nuova.
//!
//! - **Claude**: Claude Code con l'account Anthropic dell'utente (come sempre).
//! - **Codex**: OpenAI Codex, con gli stessi hook e la stessa messaggistica di Claude Code.
//! - **Unsloth**: Claude Code con un modello locale di Unsloth Studio (vedi `locale`).
//! - **Endpoint**: Claude Code con un server compatibile con l'API di Anthropic, per esempio
//!   un'IA locale montata su un server aziendale. Le coordinate le dà l'utente al coordinatore,
//!   che salva il profilo.
//!
//! I profili salvati stanno in `profili.json` nella cartella dei dati, leggibile solo dall'utente
//! (contiene le chiavi). Per ogni profilo Endpoint c'è anche `profili/<nome>.json`, un file di
//! impostazioni di Claude Code usabile anche fuori da Jarvis CCode (`claude --settings <file>`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Tipo {
    Claude,
    Codex,
    /// Goose (Block): con il fornitore della sua configurazione, o quello indicato qui.
    Goose {
        /// `claude-code`, `anthropic`, `openai`, `ollama`…; vuoto: quello configurato in Goose,
        /// o `claude-code` (l'abbonamento Claude) se non ce n'è uno.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fornitore: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        modello: Option<String>,
        /// Server del fornitore (per esempio un'IA aziendale compatibile con Anthropic o OpenAI).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chiave: Option<String>,
    },
    Unsloth {
        modello: String,
    },
    Endpoint {
        /// Indirizzo base dell'API compatibile con Anthropic (Claude Code aggiunge `/v1/messages`).
        url: String,
        modello: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chiave: Option<String>,
        /// Contesto del modello, se noto: serve alla compattazione di Claude Code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contesto: Option<u64>,
        /// Un modello più debole di Claude: il coordinatore verifica ogni turno.
        #[serde(default)]
        verifica: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profilo {
    pub nome: String,
    #[serde(flatten)]
    pub tipo: Tipo,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub descrizione: String,
}

impl Profilo {
    /// Il coordinatore deve verificare ogni turno: modelli locali ed endpoint segnati.
    pub fn da_verificare(&self) -> bool {
        matches!(&self.tipo, Tipo::Unsloth { .. } | Tipo::Endpoint { verifica: true, .. } | Tipo::Goose { url: Some(_), .. })
    }

    /// L'impronta di quello che il profilo fa (programma, server, modello, chiave): una sessione
    /// aperta con un profilo riparte solo se il profilo è ancora quello approvato.
    pub fn impronta(&self) -> String {
        // FNV-1a a 64 bit: stabile fra versioni e piattaforme.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in serde_json::to_vec(&self.tipo).unwrap_or_default() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{h:016x}")
    }

    /// Il profilo per la finestra.
    pub fn info(&self) -> protocollo::ProfiloInfo {
        let tipo = match &self.tipo {
            Tipo::Claude => "claude",
            Tipo::Codex => "codex",
            Tipo::Goose { .. } => "goose",
            Tipo::Unsloth { .. } => "unsloth",
            Tipo::Endpoint { .. } => "endpoint",
        };
        // Nel pannello: la descrizione scritta, o quello che il profilo fa (server, modello).
        let descrizione = match &self.tipo {
            Tipo::Claude | Tipo::Codex => self.descrizione.clone(),
            Tipo::Goose { .. } if self.nome == GOOSE => self.descrizione.clone(),
            _ if !self.descrizione.is_empty() => format!("{} · {}", self.descrizione, crate::server::descrivi_profilo(self)),
            _ => crate::server::descrivi_profilo(self),
        };
        protocollo::ProfiloInfo { nome: self.nome.clone(), tipo: tipo.into(), descrizione }
    }

    /// Il profilo per il coordinatore e per la finestra: senza la chiave.
    pub fn pubblico(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        if let Some(o) = v.as_object_mut()
            && o.contains_key("chiave")
        {
            o.insert("chiave".into(), "(salvata)".into());
        }
        v
    }
}

/// Il file dei profili salvati.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profili {
    #[serde(default)]
    pub salvati: Vec<Profilo>,
    /// Il nome del profilo con cui partono le sessioni nuove; vuoto: Claude.
    #[serde(default)]
    pub predefinito: String,
}

pub const CLAUDE: &str = "Claude";
pub const CODEX: &str = "Codex";
pub const GOOSE: &str = "Goose";

impl Profili {
    pub fn carica(dati: &Path) -> Profili {
        std::fs::read(dati.join("profili.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Scrive `profili.json` e i file di impostazioni degli endpoint, solo per l'utente.
    pub fn salva(&self, dati: &Path) -> std::io::Result<()> {
        scrivi_privato(&dati.join("profili.json"), &serde_json::to_vec_pretty(self)?)?;
        let cartella = dati.join("profili");
        std::fs::create_dir_all(&cartella)?;
        for p in &self.salvati {
            if let Tipo::Endpoint { .. } = &p.tipo {
                let v = serde_json::json!({ "env": ambiente_endpoint(p).into_iter().map(|(k, v)| (k, serde_json::Value::String(v))).collect::<serde_json::Map<_, _>>() });
                scrivi_privato(&file_esterno(dati, &p.nome), &serde_json::to_vec_pretty(&v)?)?;
            }
        }
        Ok(())
    }

    /// Tutti i profili scelti per una sessione nuova: Claude e Codex sempre, poi i salvati.
    pub fn tutti(&self) -> Vec<Profilo> {
        let mut v = vec![
            Profilo { nome: CLAUDE.into(), tipo: Tipo::Claude, descrizione: "Claude Code con il tuo account Anthropic".into() },
            Profilo { nome: CODEX.into(), tipo: Tipo::Codex, descrizione: "OpenAI Codex con il tuo account ChatGPT".into() },
            Profilo { nome: GOOSE.into(), tipo: Tipo::Goose { fornitore: None, modello: None, url: None, chiave: None }, descrizione: "Goose, con il fornitore della sua configurazione o il tuo abbonamento Claude".into() },
        ];
        v.extend(self.salvati.iter().cloned());
        v
    }

    pub fn trova(&self, nome: &str) -> Option<Profilo> {
        self.tutti().into_iter().find(|p| p.nome.eq_ignore_ascii_case(nome))
    }

    /// Il profilo delle sessioni nuove (Claude se il predefinito non c'è più).
    pub fn predefinito(&self) -> Profilo {
        self.trova(&self.predefinito).unwrap_or_else(|| self.tutti().remove(0))
    }

    /// Aggiunge o sostituisce un profilo salvato. I nomi di Claude e Codex sono riservati.
    pub fn metti(&mut self, p: Profilo) -> Result<(), String> {
        valida(&p)?;
        // Un predefinito sostituito non resta predefinito: la ★ la rimette solo l'utente.
        if self.predefinito.eq_ignore_ascii_case(&p.nome) && self.salvati.iter().any(|x| x.nome.eq_ignore_ascii_case(&p.nome) && *x != p) {
            self.predefinito.clear();
        }
        self.salvati.retain(|x| !x.nome.eq_ignore_ascii_case(&p.nome));
        self.salvati.push(p);
        Ok(())
    }

    pub fn togli(&mut self, nome: &str) -> bool {
        let prima = self.salvati.len();
        self.salvati.retain(|x| !x.nome.eq_ignore_ascii_case(nome));
        if self.predefinito.eq_ignore_ascii_case(nome) {
            self.predefinito.clear();
        }
        self.salvati.len() != prima
    }
}

fn valida(p: &Profilo) -> Result<(), String> {
    let n = p.nome.trim();
    if n.is_empty() || n.chars().count() > 40 || n.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':')) {
        return Err("nome del profilo non valido (al più 40 caratteri, senza / \\ :)".into());
    }
    if n.eq_ignore_ascii_case(CLAUDE) || n.eq_ignore_ascii_case(CODEX) || n.eq_ignore_ascii_case(GOOSE) {
        return Err(format!("«{n}» è un profilo di Jarvis CCode: scegli un altro nome"));
    }
    match &p.tipo {
        Tipo::Claude | Tipo::Codex => Err("si salvano solo profili Unsloth, Endpoint o Goose".into()),
        Tipo::Goose { url: Some(url), .. } if !((url.starts_with("http://") || url.starts_with("https://")) && !url.chars().any(|c| c.is_whitespace() || c.is_control())) => {
            Err("l'indirizzo deve iniziare con http:// o https://".into())
        }
        Tipo::Unsloth { modello } if modello.trim().is_empty() => Err("manca il modello".into()),
        Tipo::Endpoint { url, modello, .. } => {
            let ok = (url.starts_with("http://") || url.starts_with("https://")) && !url.chars().any(|c| c.is_whitespace() || c.is_control());
            if !ok {
                return Err("l'indirizzo deve iniziare con http:// o https://".into());
            }
            if modello.trim().is_empty() {
                return Err("manca il modello".into());
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// L'ambiente di Claude Code per un profilo Endpoint: come quello che Unsloth prepara per i suoi
/// modelli, con le coordinate del server.
pub fn ambiente_endpoint(p: &Profilo) -> Vec<(String, String)> {
    let Tipo::Endpoint { url, modello, chiave, contesto, .. } = &p.tipo else { return vec![] };
    let mut v: Vec<(String, String)> = [
        ("ANTHROPIC_BASE_URL", url.trim_end_matches('/').to_string()),
        ("ANTHROPIC_AUTH_TOKEN", chiave.clone().unwrap_or_else(|| "nessuna".into())),
        ("ANTHROPIC_API_KEY", String::new()),
        ("CLAUDE_CODE_OAUTH_TOKEN", String::new()),
        ("ANTHROPIC_MODEL", modello.clone()),
        ("ANTHROPIC_DEFAULT_HAIKU_MODEL", modello.clone()),
        ("ANTHROPIC_DEFAULT_SONNET_MODEL", modello.clone()),
        ("ANTHROPIC_DEFAULT_OPUS_MODEL", modello.clone()),
        ("CLAUDE_CODE_SUBAGENT_MODEL", modello.clone()),
        ("CLAUDE_CODE_ATTRIBUTION_HEADER", "0".into()),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
        ("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS", "1".into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    if let Some(c) = contesto {
        v.push(("CLAUDE_CODE_MAX_CONTEXT_TOKENS".into(), c.to_string()));
    }
    v
}

/// L'ambiente di Goose per un profilo Goose: fornitore, modello, server e chiave solo per quella
/// sessione. `configurato`: Goose ha già un fornitore nella sua configurazione.
pub fn ambiente_goose(p: &Profilo, configurato: bool) -> Vec<(String, String)> {
    let Tipo::Goose { fornitore, modello, url, chiave } = &p.tipo else { return vec![] };
    let mut v: Vec<(String, String)> = Vec::new();
    let fornitore = fornitore.clone().or_else(|| (!configurato).then(|| "claude-code".to_string()));
    if let Some(f) = &fornitore {
        v.push(("GOOSE_PROVIDER".into(), f.clone()));
        let m = modello.clone().or_else(|| (f == "claude-code").then(|| "sonnet".to_string()));
        if let Some(m) = m {
            v.push(("GOOSE_MODEL".into(), m));
        }
        let (host, k) = match f.as_str() {
            "openai" | "codex" => ("OPENAI_HOST", "OPENAI_API_KEY"),
            "ollama" => ("OLLAMA_HOST", "OLLAMA_API_KEY"),
            _ => ("ANTHROPIC_HOST", "ANTHROPIC_API_KEY"),
        };
        if let Some(u) = url {
            v.push((host.into(), u.trim_end_matches('/').to_string()));
        }
        if let Some(c) = chiave {
            v.push((k.into(), c.clone()));
        }
    }
    // Chiede conferma per le azioni rischiose nel suo terminale: decide sempre l'utente.
    v.push(("GOOSE_MODE".into(), "smart_approve".into()));
    // Niente dati d'uso, e niente domanda che fermerebbe la sessione prima del primo prompt.
    v.push(("GOOSE_TELEMETRY_OFF".into(), "1".into()));
    v.push(("GOOSE_TELEMETRY_ENABLED".into(), "false".into()));
    v
}

/// Legge solo il nome semplice del fornitore. Un valore YAML più complesso
/// resta a Goose e non abilita alcuna famiglia di chiavi aggiuntiva.
pub(crate) fn fornitore_goose(casa: &Path) -> Option<String> {
    let config = std::fs::read_to_string(casa.join(".config/goose/config.yaml")).ok()?;
    let f = config.lines().find_map(|r| r.trim_start().strip_prefix("GOOSE_PROVIDER:"))?;
    let nome = f.split('#').next()?.trim().trim_matches(['\'', '"']);
    Some(if nome.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')) {
        nome.to_owned()
    } else {
        String::new()
    })
}

/// `profili/<nome>.json`: le impostazioni di Claude Code del profilo, usabili anche fuori.
pub fn file_esterno(dati: &Path, nome: &str) -> PathBuf {
    let pulito: String = nome.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    dati.join("profili").join(format!("{pulito}.json"))
}

fn scrivi_privato(f: &Path, b: &[u8]) -> std::io::Result<()> {
    let tmp = f.with_extension(format!("{}.nuovo", std::process::id()));
    {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        std::io::Write::write_all(&mut o.open(&tmp)?, b)?;
    }
    std::fs::rename(&tmp, f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Profilo {
        Profilo {
            nome: "Server aziendale".into(),
            tipo: Tipo::Endpoint { url: "http://ia.azienda.lan:8080/".into(), modello: "qwen-coder".into(), chiave: Some("segreta".into()), contesto: Some(65536), verifica: true },
            descrizione: String::new(),
        }
    }

    #[test]
    fn fornitore_goose_configurato_senza_esporre_altre_chiavi() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join(".config/goose");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(fornitore_goose(d.path()), None);
        std::fs::write(dir.join("config.yaml"), "GOOSE_PROVIDER: 'openai' # commento\nGOOSE_MODEL: modello\n").unwrap();
        assert_eq!(fornitore_goose(d.path()).as_deref(), Some("openai"));
        std::fs::write(dir.join("config.yaml"), "GOOSE_PROVIDER: [anthropic, openai]\n").unwrap();
        assert_eq!(fornitore_goose(d.path()).as_deref(), Some(""));
    }

    #[test]
    fn salvati_con_predefinito_e_file_esterno_privato() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Profili::default();
        assert_eq!(p.predefinito().nome, CLAUDE);
        p.metti(server()).unwrap();
        p.predefinito = "server aziendale".into();
        p.salva(d.path()).unwrap();
        let q = Profili::carica(d.path());
        assert_eq!(q.predefinito().nome, "Server aziendale");
        assert!(q.predefinito().da_verificare());
        let f = file_esterno(d.path(), "Server aziendale");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["env"]["ANTHROPIC_BASE_URL"], "http://ia.azienda.lan:8080");
        assert_eq!(v["env"]["ANTHROPIC_MODEL"], "qwen-coder");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for f in [d.path().join("profili.json"), f] {
                assert_eq!(std::fs::metadata(f).unwrap().permissions().mode() & 0o777, 0o600);
            }
        }
    }

    #[test]
    fn la_chiave_non_esce() {
        let v = server().pubblico();
        assert_eq!(v["chiave"], "(salvata)");
        assert!(!v.to_string().contains("segreta"));
    }

    #[test]
    fn nomi_riservati_e_indirizzi_validi() {
        let mut p = Profili::default();
        let mut s = server();
        s.nome = "claude".into();
        assert!(p.metti(s).is_err());
        let mut s = server();
        s.tipo = Tipo::Endpoint { url: "ftp://x".into(), modello: "m".into(), chiave: None, contesto: None, verifica: false };
        assert!(p.metti(s).is_err());
        assert!(p.metti(server()).is_ok());
        p.predefinito = "Server aziendale".into();
        // Lo stesso profilo rimesso uguale resta predefinito; cambiato, no.
        p.metti(server()).unwrap();
        assert_eq!(p.predefinito().nome, "Server aziendale");
        let mut altro = server();
        altro.tipo = Tipo::Endpoint { url: "https://altro.example".into(), modello: "m".into(), chiave: None, contesto: None, verifica: false };
        p.metti(altro).unwrap();
        assert_eq!(p.predefinito().nome, CLAUDE);
        assert!(p.togli("SERVER AZIENDALE"));
        assert_eq!(p.tutti().len(), 3);
    }

    #[test]
    fn goose_con_abbonamento_o_server() {
        let p = Profili::default().trova("goose").unwrap();
        let a = ambiente_goose(&p, false);
        assert!(a.contains(&("GOOSE_PROVIDER".into(), "claude-code".into())) && a.contains(&("GOOSE_MODEL".into(), "sonnet".into())), "{a:?}");
        assert!(ambiente_goose(&p, true).iter().all(|(k, _)| k != "GOOSE_PROVIDER"));
        let s = Profilo { nome: "IA aziendale".into(), tipo: Tipo::Goose { fornitore: Some("openai".into()), modello: Some("qwen".into()), url: Some("http://ia.lan:8000/".into()), chiave: Some("k".into()) }, descrizione: String::new() };
        let a = ambiente_goose(&s, true);
        assert!(a.contains(&("OPENAI_HOST".into(), "http://ia.lan:8000".into())) && a.contains(&("OPENAI_API_KEY".into(), "k".into())), "{a:?}");
        let mut locale = s.clone();
        if let Tipo::Goose { fornitore, .. } = &mut locale.tipo {
            *fornitore = Some("ollama".into());
        }
        let a = ambiente_goose(&locale, true);
        assert!(a.contains(&("OLLAMA_HOST".into(), "http://ia.lan:8000".into())) && a.contains(&("OLLAMA_API_KEY".into(), "k".into())));
        assert!(!a.iter().any(|(k, _)| k.starts_with("ANTHROPIC_")));
        assert!(s.da_verificare());
        let mut pr = Profili::default();
        assert!(pr.metti(s).is_ok());
        assert_eq!(pr.tutti().len(), 4);
    }

    #[test]
    fn impronta_cambia_con_il_server() {
        let a = server();
        let mut b = server();
        assert_eq!(a.impronta(), b.impronta());
        b.descrizione = "altra".into();
        assert_eq!(a.impronta(), b.impronta(), "la descrizione non conta");
        b.tipo = Tipo::Endpoint { url: "http://altro".into(), modello: "qwen-coder".into(), chiave: Some("segreta".into()), contesto: Some(65536), verifica: true };
        assert_ne!(a.impronta(), b.impronta());
    }
}
