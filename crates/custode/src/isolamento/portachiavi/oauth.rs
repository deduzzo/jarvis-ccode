//! Solo il custode parla con i due servizi OAuth di Claude Code 2.1.353.
//! Nessun indirizzo, certificato o parametro proviene dalla sessione.
use super::{Esito, LIMITE, adesso};
use reqwest::blocking::{Client, RequestBuilder};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;
use std::time::Duration;
use uuid::Uuid;

const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const PROFILO: &str = "/api/oauth/profile";
const RINNOVO: &str = "/v1/oauth/token";
pub(super) const DURATA_MAX: u64 = 24 * 3600;

pub(super) struct Servizio {
    #[cfg(test)]
    pub(super) base: String,
}

#[derive(Clone, Deserialize, PartialEq)]
pub(super) struct Identita {
    account: Entita,
    organization: Entita,
}

#[derive(Clone, Deserialize, PartialEq)]
struct Entita {
    uuid: Uuid,
}

#[derive(Deserialize)]
struct Risposta {
    access_token: String,
    refresh_token: String,
    token_type: String,
    expires_in: u64,
}

// Non propagare mai errori di rete, corpi o errori del parser al diario.
fn leggi<T: serde::de::DeserializeOwned>(richiesta: RequestBuilder) -> Option<T> {
    let risposta = richiesta.send().ok()?;
    if risposta.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut dati = Vec::new();
    risposta.take(LIMITE + 1).read_to_end(&mut dati).ok()?;
    if dati.len() as u64 > LIMITE {
        return None;
    }
    serde_json::from_slice(&dati).ok()
}

fn profilo(client: &Client, url: &str, token: &str) -> Option<Identita> {
    let richiesta = client.get(url).bearer_auth(token).header("anthropic-beta", "oauth-2025-04-20");
    let id: Identita = leggi(richiesta)?;
    (!id.account.uuid.is_nil() && !id.organization.uuid.is_nil()).then_some(id)
}

// Un formato futuro può ancora servire in lettura. Per scrivere, richiedi
// lo stesso tipo e la stessa versione del token originale.
fn tipo(token: &str) -> Option<&str> {
    let (tipo, dati) = token.strip_prefix("sk-ant-")?.split_once('-')?;
    (!tipo.is_empty()
        && tipo.bytes().all(|b| b.is_ascii_alphanumeric())
        && dati.len() >= 32
        && dati.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    .then_some(tipo)
}

impl Servizio {
    /// Il client, l'indirizzo del profilo e quello della piattaforma.
    fn client(&self) -> Option<(Client, String, String)> {
        #[cfg(not(test))]
        let (api, piattaforma) = ("https://api.anthropic.com", "https://platform.claude.com");
        #[cfg(test)]
        let (api, piattaforma) = (&self.base, &self.base);
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = Client::builder()
            .https_only(!cfg!(test))
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(4))
            .build()
            .ok()?;
        Some((client, format!("{api}{PROFILO}"), piattaforma.to_string()))
    }

    /// Account e organizzazione dell'accesso nella voce, se vale ancora.
    pub(super) fn identita(&self, voce: &Value) -> Option<Identita> {
        let accesso = voce["claudeAiOauth"]["accessToken"].as_str().filter(|t| tipo(t).is_some())?;
        let (client, url, _) = self.client()?;
        profilo(&client, &url, accesso)
    }

    pub(super) fn rinnova(&self, prima: &Value, nota: Option<Identita>, controlla: impl FnOnce() -> Esito<()>) -> Esito<Value> {
        let oauth = &prima["claudeAiOauth"];
        let precedente = oauth["expiresAt"].as_u64().ok_or("scadenza originale assente")?;
        let accesso = oauth["accessToken"].as_str().unwrap_or_default();
        let refresh = oauth["refreshToken"].as_str().unwrap_or_default();
        let tipo_accesso = tipo(accesso).ok_or("formato del token di accesso sconosciuto")?;
        let tipo_refresh = tipo(refresh).ok_or("token di rinnovo assente o sconosciuto")?;
        if tipo_accesso == tipo_refresh {
            return Err("tipi di token non distinti");
        }

        let (client, url, piattaforma) = self.client().ok_or("client OAuth non disponibile")?;
        let originale = match nota {
            Some(i) => i,
            None => profilo(&client, &url, accesso).ok_or("profilo originale non verificabile")?,
        };

        // Il POST può invalidare il refresh originale. Non ripeterlo e
        // non eseguirlo se nel frattempo è cambiato il portachiavi.
        controlla()?;
        let inizio = adesso();
        let richiesta = client.post(format!("{piattaforma}{RINNOVO}")).json(&json!({
            "grant_type": "refresh_token", "client_id": CLIENT_ID, "refresh_token": refresh,
        }));
        let nuovo: Risposta = leggi(richiesta).ok_or("risposta di rinnovo assente o non valida")?;
        if !nuovo.token_type.eq_ignore_ascii_case("bearer")
            || nuovo.access_token == accesso
            || tipo(&nuovo.access_token) != Some(tipo_accesso)
            || tipo(&nuovo.refresh_token) != Some(tipo_refresh)
        {
            return Err("token restituiti non validi");
        }
        // Calcolo dalla durata del fornitore, mai dalla scadenza della copia.
        if !(600..=DURATA_MAX).contains(&nuovo.expires_in) {
            return Err("durata del rinnovo fuori dai limiti");
        }
        let scadenza = (inizio + nuovo.expires_in) * 1000;
        if scadenza <= precedente {
            return Err("scadenza non avanzata");
        }
        let conferma = profilo(&client, &url, &nuovo.access_token).ok_or("nuovo profilo non verificabile")?;
        if conferma != originale {
            return Err("account o organizzazione diversi");
        }
        let ora = adesso();
        if !(ora + 1..=ora + DURATA_MAX).contains(&(scadenza / 1000)) {
            return Err("scadenza non più valida");
        }
        let mut voce = prima.clone();
        let dati = &mut voce["claudeAiOauth"];
        dati["accessToken"] = nuovo.access_token.into();
        dati["refreshToken"] = nuovo.refresh_token.into();
        dati["expiresAt"] = scadenza.into();
        Ok(voce)
    }
}
