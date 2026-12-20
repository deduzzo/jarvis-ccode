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
        matches!(&self.tipo, Tipo::Unsloth { .. } | Tipo::Endpoint { verifica: true, .. })
    }

    /// Il profilo per la finestra.
    pub fn info(&self) -> protocollo::ProfiloInfo {
        let tipo = match &self.tipo {
            Tipo::Claude => "claude",
            Tipo::Codex => "codex",
            Tipo::Unsloth { .. } => "unsloth",
            Tipo::Endpoint { .. } => "endpoint",
        };
        protocollo::ProfiloInfo { nome: self.nome.clone(), tipo: tipo.into(), descrizione: crate::server::descrivi_profilo(self) }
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
    if n.eq_ignore_ascii_case(CLAUDE) || n.eq_ignore_ascii_case(CODEX) {
        return Err(format!("«{n}» è un profilo di Jarvis CCode: scegli un altro nome"));
    }
    match &p.tipo {
        Tipo::Claude | Tipo::Codex => Err("si salvano solo profili Unsloth o Endpoint".into()),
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
        assert_eq!(p.tutti().len(), 2);
    }
}
