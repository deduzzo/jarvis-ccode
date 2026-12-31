//! Le variabili ereditate in gabbia. Le credenziali dipendono dal programma
//! e, per Goose, dal fornitore scelto per quella sessione.

use protocollo::Revisore;

#[derive(Clone, Copy)]
pub(crate) enum Fornitore<'a> {
    Codex,
    Glm { endpoint_anthropic: bool },
    Claude,
    Goose(&'a str),
}

impl<'a> Fornitore<'a> {
    pub fn sessione(programma: &str, goose: &'a str) -> std::io::Result<Self> {
        match programma {
            "codex" => Ok(Self::Codex),
            "claude" => Ok(Self::Claude),
            "goose" => Ok(Self::Goose(goose)),
            _ => Err(std::io::Error::other("programma di sessione non riconosciuto")),
        }
    }

    pub fn revisore(r: Revisore, url: &str) -> Self {
        match r {
            Revisore::Codex => Self::Codex,
            Revisore::Glm => Self::Glm {
                endpoint_anthropic: matches!(url.trim_end_matches('/'), "https://api.z.ai/api/anthropic" | "https://open.bigmodel.cn/api/anthropic"),
            },
        }
    }

    /// Nomi in maiuscolo, anche per il confronto senza distinzione di caso di Windows.
    fn del_fornitore(self, nome: &str) -> bool {
        let prefisso = |p: &str| nome.starts_with(p);
        let glm = prefisso("ZAI_") || prefisso("Z_AI_") || prefisso("GLM_");
        match self {
            Self::Codex => prefisso("OPENAI_") || prefisso("CODEX_"),
            Self::Glm { endpoint_anthropic } => glm || (endpoint_anthropic && prefisso("ANTHROPIC_")),
            Self::Claude => prefisso("ANTHROPIC_") || prefisso("CLAUDE_"),
            Self::Goose(f) => prefisso("GOOSE_") || match f {
                "claude-code" => Self::Claude.del_fornitore(nome),
                "anthropic" => prefisso("ANTHROPIC_"),
                "openai" => prefisso("OPENAI_"),
                "codex" => Self::Codex.del_fornitore(nome),
                "ollama" => prefisso("OLLAMA_"),
                "zai" | "z.ai" | "glm" => glm,
                _ => false,
            },
        }
    }

    pub fn ammette_revisione(self, nome: &str, windows: bool) -> bool {
        // Il profilo di Codex lo prepara il custode, anche con CODEX_HOME personalizzato.
        nome != "CODEX_HOME" && (base(nome, windows) || self.del_fornitore(nome))
    }

    pub fn ammette_sessione(self, nome: &str, windows: bool) -> bool {
        let nome = nome.to_ascii_uppercase();
        let nome = nome.as_str();
        base(nome, windows) || self.del_fornitore(nome)
            || matches!(nome, "PATH" | "TERM" | "COLORTERM" | "TERMINFO" | "TERMINFO_DIRS" | "TZ" | "TMPDIR"
                | "REGIA_SESSIONE" | "REGIA_SEGRETO" | "REGIA_SEGNALI" | "REGIA_NAVIGATORE" | "COMPOSE_PROJECT_NAME"
                | "DISABLE_AUTOUPDATER" | "DISABLE_PROMPT_CACHING" | "NPM_CONFIG_CACHE" | "UV_CACHE_DIR"
                | "SSL_CERT_FILE" | "SSL_CERT_DIR" | "NODE_EXTRA_CA_CERTS")
            || (!windows && matches!(nome, "SHELL" | "ZDOTDIR" | "PWD" | "TMP" | "TEMP" | "TMPPREFIX"
                | "XDG_DATA_HOME" | "XDG_CONFIG_HOME" | "XDG_STATE_HOME" | "XDG_CACHE_HOME"))
            || (windows && nome == "COMSPEC")
    }
}

fn base(nome: &str, windows: bool) -> bool {
    nome.starts_with("LC_") || matches!(nome, "LANG" | "HTTP_PROXY" | "HTTPS_PROXY" | "NO_PROXY")
        || if windows {
            matches!(nome, "SYSTEMROOT" | "SYSTEMDRIVE" | "WINDIR" | "PATHEXT" | "OS" | "NUMBER_OF_PROCESSORS"
                | "PROCESSOR_ARCHITECTURE" | "USERPROFILE" | "USERNAME" | "HOMEDRIVE" | "HOMEPATH" | "APPDATA"
                | "LOCALAPPDATA" | "PROGRAMFILES" | "PROGRAMFILES(X86)" | "PROGRAMDATA" | "COMMONPROGRAMFILES")
        } else {
            matches!(nome, "HOME" | "TERM" | "USER" | "LOGNAME" | "http_proxy" | "https_proxy" | "no_proxy")
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chiavi_della_sola_sessione_anche_con_goose() {
        let nomi = ["OPENAI_API_KEY", "CODEX_TOKEN", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "GOOSE_MODEL",
            "OLLAMA_HOST", "GLM_KEY", "ZAI_KEY", "Z_AI_KEY", "ALTRO_TOKEN", "REGIA_DATI", "REGIA_AVVIO_GABBIA",
            "GH_TOKEN", "GITHUB_TOKEN", "SSH_AUTH_SOCK"];
        for (programma, goose, ammessi) in [
            ("codex", "", &[0, 1][..]), ("claude", "", &[2, 3]),
            ("goose", "openai", &[0, 4]), ("goose", "anthropic", &[2, 4]),
            ("goose", "claude-code", &[2, 3, 4]), ("goose", "ollama", &[4, 5]),
            ("goose", "glm", &[4, 6, 7, 8]), ("goose", "", &[4]),
        ] {
            let f = Fornitore::sessione(programma, goose).unwrap();
            for windows in [false, true] {
                for (i, nome) in nomi.iter().enumerate() {
                    assert_eq!(f.ammette_sessione(nome, windows), ammessi.contains(&i), "{programma} {goose} {nome}");
                    assert_eq!(f.ammette_sessione(&nome.to_lowercase(), windows), ammessi.contains(&i));
                }
                for nome in ["REGIA_SESSIONE", "REGIA_SEGRETO", "REGIA_SEGNALI", "PATH", "TMPDIR"] {
                    assert!(f.ammette_sessione(nome, windows));
                }
                for nome in ["TMP", "TEMP"] {
                    assert_eq!(f.ammette_sessione(nome, windows), !windows);
                }
            }
        }
    }
}
