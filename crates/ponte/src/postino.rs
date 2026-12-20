//! Chi consegna le notifiche: APNs (iPhone) e FCM (Android), direttamente dal Mac con le
//! credenziali dell'utente. Nessun server nostro: Apple e Google ricevono il token del telefono
//! e un blob cifrato (`protocollo::notifica`), più un testo di ripiego generico.
//!
//! Mai nel diario: token, chiavi, credenziali, blob.

use base64::Engine as _;
use protocollo::CredenzialiApns;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, RSA_PKCS1_SHA256, RsaKeyPair};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Il bundle dell'app iOS: è l'`apns-topic`.
pub const BUNDLE_IOS: &str = "it.deduzzo.jarvisccode";
pub const APNS_PRODUZIONE: &str = "https://api.push.apple.com";
pub const APNS_SVILUPPO: &str = "https://api.sandbox.push.apple.com";
const FCM: &str = "https://fcm.googleapis.com";
/// L'unico indirizzo a cui si manda il JWT firmato con la chiave dell'account di servizio.
pub const TOKEN_GOOGLE: &str = "https://oauth2.googleapis.com/token";
const SCOPE_FCM: &str = "https://www.googleapis.com/auth/firebase.messaging";
/// Testo di ripiego, in chiaro: l'estensione delle notifiche lo sostituisce con quello vero.
pub const RIPIEGO_TITOLO: &str = "Jarvis CCode";
pub const RIPIEGO_TESTO: &str = "Una sessione ti aspetta";
/// Il JWT di APNs si rinnova dopo 50 minuti (Apple lo accetta fino a 60).
const VITA_JWT_APNS: u64 = 50 * 60;
const ATTESA_HTTP: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Piattaforma {
    Apns,
    Fcm,
}

impl Piattaforma {
    pub fn da_nome(s: &str) -> Option<Piattaforma> {
        match s {
            "apns" => Some(Piattaforma::Apns),
            "fcm" => Some(Piattaforma::Fcm),
            _ => None,
        }
    }
}

/// Dove va una notifica.
#[derive(Clone, PartialEq, Eq)]
pub struct Destinazione {
    pub piattaforma: Piattaforma,
    pub token: String,
}

impl std::fmt::Debug for Destinazione {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Destinazione({:?})", self.piattaforma)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorePush {
    /// Il token non vale più (app disinstallata o token rinnovato): va dimenticato.
    TokenScaduto,
    /// Mancano le credenziali per questa piattaforma.
    SenzaCredenziali,
    Altro(String),
}

impl std::fmt::Display for ErrorePush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorePush::TokenScaduto => write!(f, "il telefono non è più registrato per le notifiche"),
            ErrorePush::SenzaCredenziali => write!(f, "mancano le credenziali per le notifiche"),
            ErrorePush::Altro(e) => write!(f, "{e}"),
        }
    }
}

/// L'account di servizio di Firebase (il JSON scaricato dalla console), solo i campi che servono.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountServizio {
    pub project_id: String,
    pub client_email: String,
    pub private_key: String,
    /// Si accetta solo [`TOKEN_GOOGLE`]: un file manomesso non deve far arrivare il JWT firmato
    /// a un altro indirizzo. Si usa comunque sempre la costante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_uri: Option<String>,
}

impl std::fmt::Debug for AccountServizio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AccountServizio {{ project_id: {:?} }}", self.project_id)
    }
}

/// Le credenziali dell'utente, come stanno nel portachiavi del ponte.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credenziali {
    #[serde(default)]
    pub apns: Option<CredenzialiApns>,
    #[serde(default)]
    pub fcm: Option<AccountServizio>,
}

impl Credenziali {
    /// Le credenziali nuove sopra quelle di prima, controllate: una chiave che non si legge si
    /// rifiuta subito, con un messaggio per l'utente.
    pub fn con(&self, apns: Option<CredenzialiApns>, fcm: Option<String>) -> Result<Credenziali, String> {
        let mut c = self.clone();
        if let Some(a) = apns {
            if a.team.trim().is_empty() || a.chiave_id.trim().is_empty() {
                return Err("APNs: servono Team ID e Key ID".into());
            }
            chiave_ec(&a.p8)?;
            c.apns = Some(CredenzialiApns { team: a.team.trim().into(), chiave_id: a.chiave_id.trim().into(), ..a });
        }
        if let Some(j) = fcm {
            let a: AccountServizio = serde_json::from_str(&j).map_err(|_| "FCM: il file non è un account di servizio di Firebase (JSON)".to_string())?;
            if a.token_uri.as_deref().is_some_and(|u| u != TOKEN_GOOGLE) {
                return Err(format!("FCM: l'account di servizio indica un indirizzo per il token diverso da {TOKEN_GOOGLE}: rifiutato"));
            }
            if a.project_id.is_empty() || !a.project_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err("FCM: project_id dell'account di servizio non valido".into());
            }
            chiave_rsa(&a.private_key)?;
            c.fcm = Some(a);
        }
        Ok(c)
    }
}

/// I byte DER fra le righe `-----BEGIN …-----` e `-----END …-----`.
fn der_da_pem(pem: &str) -> Result<Vec<u8>, String> {
    let corpo: String = pem.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("-----")).collect();
    base64::engine::general_purpose::STANDARD.decode(corpo).map_err(|_| "chiave non in formato PEM".to_string())
}

fn chiave_ec(p8: &str) -> Result<EcdsaKeyPair, String> {
    let der = der_da_pem(p8).map_err(|e| format!("APNs: {e}"))?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &SystemRandom::new()).map_err(|_| "APNs: la chiave .p8 non è una chiave P-256 valida".to_string())
}

fn chiave_rsa(pem: &str) -> Result<RsaKeyPair, String> {
    let der = der_da_pem(pem).map_err(|e| format!("FCM: {e}"))?;
    RsaKeyPair::from_pkcs8(&der).map_err(|_| "FCM: la chiave dell'account di servizio non è valida".to_string())
}

fn b64u(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn adesso() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Il JWT per APNs (ES256): `kid` = Key ID, `iss` = Team ID, `iat`.
pub fn jwt_apns(c: &CredenzialiApns, ora: u64) -> Result<String, String> {
    let k = chiave_ec(&c.p8)?;
    let testa = b64u(serde_json::json!({ "alg": "ES256", "kid": c.chiave_id }).to_string().as_bytes());
    let corpo = b64u(serde_json::json!({ "iss": c.team, "iat": ora }).to_string().as_bytes());
    let firmato = format!("{testa}.{corpo}");
    let firma = k.sign(&SystemRandom::new(), firmato.as_bytes()).map_err(|_| "APNs: firma non riuscita".to_string())?;
    Ok(format!("{firmato}.{}", b64u(firma.as_ref())))
}

/// Il JWT per chiedere a Google il token d'accesso di FCM (RS256).
pub fn jwt_fcm(a: &AccountServizio, ora: u64) -> Result<String, String> {
    let k = chiave_rsa(&a.private_key)?;
    let testa = b64u(br#"{"alg":"RS256","typ":"JWT"}"#);
    let corpo = b64u(serde_json::json!({ "iss": a.client_email, "scope": SCOPE_FCM, "aud": TOKEN_GOOGLE, "iat": ora, "exp": ora + 3600 }).to_string().as_bytes());
    let firmato = format!("{testa}.{corpo}");
    let mut firma = vec![0u8; k.public().modulus_len()];
    k.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), firmato.as_bytes(), &mut firma).map_err(|_| "FCM: firma non riuscita".to_string())?;
    Ok(format!("{firmato}.{}", b64u(&firma)))
}

/// Il corpo per APNs: solo il ripiego in chiaro e il blob. La categoria vera (con le azioni) la
/// mette l'estensione dopo aver decifrato.
pub fn corpo_apns(blob: &str) -> serde_json::Value {
    serde_json::json!({
        "aps": {
            "alert": { "title": RIPIEGO_TITOLO, "body": RIPIEGO_TESTO },
            "mutable-content": 1,
            "sound": "default",
            "category": "JC",
            "thread-id": "jarvis-ccode",
        },
        "jc": blob,
    })
}

/// Il corpo per FCM: messaggio di soli dati ad alta priorità; l'app decifra e mostra.
pub fn corpo_fcm(token: &str, blob: &str, collasso: &str) -> serde_json::Value {
    serde_json::json!({
        "message": {
            "token": token,
            "data": { "jc": blob, "collasso": collasso },
            "android": { "priority": "HIGH", "collapse_key": collasso, "ttl": "3600s" },
        }
    })
}

pub type Futuro<'a> = Pin<Box<dyn Future<Output = Result<(), ErrorePush>> + Send + 'a>>;

/// Chi consegna le notifiche: il postino vero, quello delle prove su file, o un finto.
pub trait Invio: Send + Sync {
    fn manda<'a>(&'a self, d: &'a Destinazione, blob: &'a str, collasso: &'a str) -> Futuro<'a>;
    /// Le credenziali nuove (già controllate).
    fn imposta(&self, c: Credenziali);
    /// Credenziali presenti per (APNs, FCM).
    fn stato(&self) -> (bool, bool);
}

/// Il postino vero, su HTTPS. `apns_base`/`fcm_base` si cambiano solo nelle prove.
pub struct Postino {
    apns: reqwest::Client,
    fcm: reqwest::Client,
    /// Solo nelle prove si cambiano: mai dalle credenziali.
    apns_base: Option<String>,
    fcm_base: String,
    token_url: String,
    credenziali: Mutex<Credenziali>,
    /// JWT, quando è nato e l'impronta delle credenziali con cui è nato.
    jwt_apns: Mutex<Option<(String, u64, [u8; 32])>>,
    /// Token d'accesso, quando scade e l'impronta dell'account di servizio che l'ha chiesto.
    token_fcm: Mutex<Option<(String, u64, [u8; 32])>>,
}

/// L'impronta di credenziali: una cache nata con altre credenziali non vale (anche se una
/// richiesta partita prima del cambio la riempie dopo).
fn impronta(parti: &[&str]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parti {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p.as_bytes());
    }
    h.finalize().into()
}

fn impronta_apns(c: &CredenzialiApns) -> [u8; 32] {
    impronta(&[&c.team, &c.chiave_id, &c.p8])
}

fn impronta_fcm(a: &AccountServizio) -> [u8; 32] {
    impronta(&[&a.project_id, &a.client_email, &a.private_key])
}

fn blocca<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Postino {
    pub fn nuovo() -> Result<Postino, String> {
        Self::costruisci(None, FCM.into(), TOKEN_GOOGLE.into())
    }

    /// Per le prove: APNs, FCM e il token di Google su un server locale.
    #[cfg(test)]
    pub(crate) fn con_indirizzi(apns_base: Option<String>, fcm_base: Option<String>) -> Result<Postino, String> {
        let fcm = fcm_base.unwrap_or_else(|| FCM.into());
        let token = format!("{fcm}/token");
        Self::costruisci(apns_base, fcm, token)
    }

    fn costruisci(apns_base: Option<String>, fcm_base: String, token_url: String) -> Result<Postino, String> {
        // ring è il fornitore che usa già iroh. Il contenuto viaggia comunque cifrato da capo a capo.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        // APNs parla solo HTTP/2.
        // Niente redirect: token e JWT vanno solo all'indirizzo scritto qui.
        let senza = reqwest::redirect::Policy::none;
        let apns = reqwest::Client::builder().http2_prior_knowledge().redirect(senza()).timeout(ATTESA_HTTP).build().map_err(|e| format!("client APNs: {e}"))?;
        let fcm = reqwest::Client::builder().redirect(senza()).timeout(ATTESA_HTTP).build().map_err(|e| format!("client FCM: {e}"))?;
        Ok(Postino {
            apns,
            fcm,
            apns_base,
            fcm_base,
            token_url,
            credenziali: Mutex::new(Credenziali::default()),
            jwt_apns: Mutex::new(None),
            token_fcm: Mutex::new(None),
        })
    }

    fn jwt(&self, c: &CredenzialiApns) -> Result<String, ErrorePush> {
        let ora = adesso();
        let im = impronta_apns(c);
        let mut g = blocca(&self.jwt_apns);
        if let Some((j, nato, di)) = g.as_ref()
            && *di == im
            && ora.saturating_sub(*nato) < VITA_JWT_APNS
        {
            return Ok(j.clone());
        }
        let j = jwt_apns(c, ora).map_err(ErrorePush::Altro)?;
        *g = Some((j.clone(), ora, im));
        Ok(j)
    }

    async fn manda_apns(&self, token: &str, blob: &str, collasso: &str) -> Result<(), ErrorePush> {
        let c = blocca(&self.credenziali).apns.clone().ok_or(ErrorePush::SenzaCredenziali)?;
        let base = self.apns_base.clone().unwrap_or_else(|| if c.sviluppo { APNS_SVILUPPO.into() } else { APNS_PRODUZIONE.into() });
        let jwt = self.jwt(&c)?;
        let collasso: String = collasso.chars().take(64).collect();
        let r = self
            .apns
            .post(format!("{base}/3/device/{token}"))
            .header("authorization", format!("bearer {jwt}"))
            .header("apns-topic", BUNDLE_IOS)
            .header("apns-push-type", "alert")
            .header("apns-priority", "10")
            .header("apns-expiration", (adesso() + 3600).to_string())
            .header("apns-collapse-id", collasso)
            .header("content-type", "application/json")
            .body(corpo_apns(blob).to_string())
            .send()
            .await
            .map_err(|e| ErrorePush::Altro(format!("APNs non raggiungibile: {}", senza_url(&e))))?;
        let stato = r.status().as_u16();
        if stato == 200 {
            return Ok(());
        }
        let motivo = r.json::<serde_json::Value>().await.ok().and_then(|v| v.get("reason").and_then(|x| x.as_str()).map(str::to_string)).unwrap_or_default();
        if stato == 403 && matches!(motivo.as_str(), "ExpiredProviderToken" | "InvalidProviderToken") {
            *blocca(&self.jwt_apns) = None;
        }
        // Solo «non più registrato» fa dimenticare il token. BadDeviceToken arriva anche con il
        // token di un altro ambiente (Sandbox o no): il telefono va tenuto e l'utente avvisato.
        if stato == 410 || motivo == "Unregistered" {
            return Err(ErrorePush::TokenScaduto);
        }
        if matches!(motivo.as_str(), "BadDeviceToken" | "DeviceTokenNotForTopic") {
            return Err(ErrorePush::Altro(format!(
                "APNs non riconosce il telefono ({motivo}): controlla «Sandbox» (spuntata per l'app installata da Xcode) e il bundle"
            )));
        }
        Err(ErrorePush::Altro(format!("APNs ha rifiutato la notifica ({stato} {motivo})")))
    }

    pub(crate) async fn token_accesso(&self, a: &AccountServizio) -> Result<String, ErrorePush> {
        let ora = adesso();
        let im = impronta_fcm(a);
        if let Some((t, scade, di)) = blocca(&self.token_fcm).as_ref()
            && *di == im
            && ora + 60 < *scade
        {
            return Ok(t.clone());
        }
        let jwt = jwt_fcm(a, ora).map_err(ErrorePush::Altro)?;
        let corpo = format!("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={jwt}");
        let r = self
            .fcm
            .post(&self.token_url)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(corpo)
            .send()
            .await
            .map_err(|e| ErrorePush::Altro(format!("Google non raggiungibile: {}", senza_url(&e))))?;
        if !r.status().is_success() {
            return Err(ErrorePush::Altro(format!("Google ha rifiutato l'account di servizio ({})", r.status().as_u16())));
        }
        let v: serde_json::Value = r.json().await.map_err(|_| ErrorePush::Altro("risposta di Google illeggibile".into()))?;
        let t = v.get("access_token").and_then(|x| x.as_str()).ok_or(ErrorePush::Altro("risposta di Google senza token".into()))?.to_string();
        let durata = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
        *blocca(&self.token_fcm) = Some((t.clone(), ora + durata, im));
        Ok(t)
    }

    async fn manda_fcm(&self, token: &str, blob: &str, collasso: &str) -> Result<(), ErrorePush> {
        let a = blocca(&self.credenziali).fcm.clone().ok_or(ErrorePush::SenzaCredenziali)?;
        let accesso = self.token_accesso(&a).await?;
        let r = self
            .fcm
            .post(format!("{}/v1/projects/{}/messages:send", self.fcm_base, a.project_id))
            .header("authorization", format!("Bearer {accesso}"))
            .header("content-type", "application/json")
            .body(corpo_fcm(token, blob, collasso).to_string())
            .send()
            .await
            .map_err(|e| ErrorePush::Altro(format!("FCM non raggiungibile: {}", senza_url(&e))))?;
        let stato = r.status().as_u16();
        if stato == 200 {
            return Ok(());
        }
        let testo = r.text().await.unwrap_or_default();
        if stato == 401 {
            *blocca(&self.token_fcm) = None;
        }
        if stato == 404 || testo.contains("UNREGISTERED") {
            return Err(ErrorePush::TokenScaduto);
        }
        Err(ErrorePush::Altro(format!("FCM ha rifiutato la notifica ({stato})")))
    }
}

/// L'errore di reqwest senza l'indirizzo, che contiene il token del telefono.
fn senza_url(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "tempo scaduto".into()
    } else if e.is_connect() {
        "collegamento non riuscito".into()
    } else {
        "errore di rete".into()
    }
}

impl Invio for Postino {
    fn manda<'a>(&'a self, d: &'a Destinazione, blob: &'a str, collasso: &'a str) -> Futuro<'a> {
        Box::pin(async move {
            match d.piattaforma {
                Piattaforma::Apns => self.manda_apns(&d.token, blob, collasso).await,
                Piattaforma::Fcm => self.manda_fcm(&d.token, blob, collasso).await,
            }
        })
    }

    fn imposta(&self, c: Credenziali) {
        *blocca(&self.credenziali) = c;
        *blocca(&self.jwt_apns) = None;
        *blocca(&self.token_fcm) = None;
    }

    fn stato(&self) -> (bool, bool) {
        let c = blocca(&self.credenziali);
        (c.apns.is_some(), c.fcm.is_some())
    }
}

/// Per la prova completa: invece di mandare, scrive in `cartella` il corpo che andrebbe ad APNs
/// (con `Simulator Target Bundle`, pronto per `xcrun simctl push`) o a FCM.
pub struct PostinoSuFile {
    cartella: PathBuf,
    contatore: AtomicU64,
}

impl PostinoSuFile {
    pub fn nuovo(cartella: PathBuf) -> PostinoSuFile {
        PostinoSuFile { cartella, contatore: AtomicU64::new(0) }
    }
}

impl Invio for PostinoSuFile {
    fn manda<'a>(&'a self, d: &'a Destinazione, blob: &'a str, collasso: &'a str) -> Futuro<'a> {
        Box::pin(async move {
            let n = self.contatore.fetch_add(1, Ordering::AcqRel) + 1;
            let (nome, corpo) = match d.piattaforma {
                Piattaforma::Apns => {
                    let mut v = corpo_apns(blob);
                    v["Simulator Target Bundle"] = BUNDLE_IOS.into();
                    (format!("{n:03}-apns.json"), v)
                }
                Piattaforma::Fcm => (format!("{n:03}-fcm.json"), corpo_fcm(&d.token, blob, collasso)),
            };
            // Prima in un file nascosto, poi il nome vero: chi guarda la cartella lo legge intero.
            let tmp = self.cartella.join(format!(".{nome}"));
            std::fs::write(&tmp, corpo.to_string()).map_err(|e| ErrorePush::Altro(e.to_string()))?;
            std::fs::rename(&tmp, self.cartella.join(nome)).map_err(|e| ErrorePush::Altro(e.to_string()))
        })
    }

    fn imposta(&self, _c: Credenziali) {}

    fn stato(&self) -> (bool, bool) {
        (true, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_FIXED, KeyPair, UnparsedPublicKey};

    pub fn p8_di_prova() -> (String, Vec<u8>) {
        let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
        let k = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, doc.as_ref(), &SystemRandom::new()).unwrap();
        let pem = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", base64::engine::general_purpose::STANDARD.encode(doc.as_ref()));
        (pem, k.public_key().as_ref().to_vec())
    }

    fn parti(jwt: &str) -> (serde_json::Value, serde_json::Value, Vec<u8>, String) {
        let p: Vec<&str> = jwt.split('.').collect();
        let d = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s).unwrap();
        (serde_json::from_slice(&d(p[0])).unwrap(), serde_json::from_slice(&d(p[1])).unwrap(), d(p[2]), format!("{}.{}", p[0], p[1]))
    }

    #[test]
    fn jwt_apns_verificabile() {
        let (p8, pubblica) = p8_di_prova();
        let c = CredenzialiApns { team: "J9B2J29CRS".into(), chiave_id: "ABC123".into(), p8, sviluppo: true };
        let (testa, corpo, firma, firmato) = parti(&jwt_apns(&c, 1_700_000_000).unwrap());
        assert_eq!((testa["alg"].as_str(), testa["kid"].as_str()), (Some("ES256"), Some("ABC123")));
        assert_eq!((corpo["iss"].as_str(), corpo["iat"].as_u64()), (Some("J9B2J29CRS"), Some(1_700_000_000)));
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &pubblica).verify(firmato.as_bytes(), &firma).unwrap();
    }

    #[test]
    fn jwt_fcm_verificabile() {
        let a = AccountServizio {
            project_id: "p".into(),
            client_email: "x@p.iam.gserviceaccount.com".into(),
            private_key: include_str!("../tests/chiave_rsa_di_prova.pem").into(),
            token_uri: None,
        };
        let (testa, corpo, firma, firmato) = parti(&jwt_fcm(&a, 100).unwrap());
        assert_eq!(testa["alg"].as_str(), Some("RS256"));
        assert_eq!((corpo["scope"].as_str(), corpo["aud"].as_str(), corpo["exp"].as_u64()), (Some(SCOPE_FCM), Some("https://oauth2.googleapis.com/token"), Some(3700)));
        let k = chiave_rsa(&a.private_key).unwrap();
        ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256, k.public().as_ref()).verify(firmato.as_bytes(), &firma).unwrap();
    }

    #[test]
    fn apns_senza_chiaro() {
        let v = corpo_apns("BLOB");
        assert_eq!(v["aps"]["mutable-content"], 1);
        assert_eq!(v["aps"]["category"], "JC");
        assert_eq!(v["jc"], "BLOB");
        assert_eq!(v["aps"]["alert"]["body"], RIPIEGO_TESTO);
        let f = corpo_fcm("tok", "BLOB", "r7");
        assert_eq!(f["message"]["data"]["jc"], "BLOB");
        assert!(f["message"].get("notification").is_none(), "FCM: solo dati, niente testo in chiaro");
    }

    #[test]
    fn credenziali_controllate() {
        let (p8, _) = p8_di_prova();
        let ok = CredenzialiApns { team: " T ".into(), chiave_id: "K".into(), p8, sviluppo: false };
        let c = Credenziali::default().con(Some(ok.clone()), None).unwrap();
        assert_eq!(c.apns.as_ref().unwrap().team, "T");
        assert!(Credenziali::default().con(Some(CredenzialiApns { p8: "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----".into(), ..ok.clone() }), None).is_err());
        assert!(Credenziali::default().con(Some(CredenzialiApns { team: "".into(), ..ok }), None).is_err());
        assert!(Credenziali::default().con(None, Some("{}".into())).is_err());
        let pem = include_str!("../tests/chiave_rsa_di_prova.pem");
        let altro = serde_json::json!({ "project_id": "p", "client_email": "e", "private_key": pem, "token_uri": "https://cattivo.example/token" }).to_string();
        let e = Credenziali::default().con(None, Some(altro)).unwrap_err();
        assert!(e.contains("rifiutato") && !e.contains("PRIVATE"), "{e}");
        let giusto = serde_json::json!({ "project_id": "p", "client_email": "e", "private_key": pem, "token_uri": TOKEN_GOOGLE }).to_string();
        assert!(Credenziali::default().con(None, Some(giusto)).is_ok());
        let e = Credenziali::default().con(None, Some("non json".into())).unwrap_err();
        assert!(e.contains("account di servizio"), "{e}");
        // Mai la chiave nelle stampe.
        assert!(!format!("{c:?}").contains("PRIVATE"));
    }
}

/// Il postino contro un finto APNs e un finto FCM su 127.0.0.1.
#[cfg(test)]
#[path = "postino_prove.rs"]
mod prove_http;
