//! Il postino contro un finto APNs e un finto FCM su 127.0.0.1 (HTTP/2 e HTTP/1 in chiaro):
//! niente rete, niente credenziali vere. Gli indirizzi finti passano da `con_indirizzi`, che
//! esiste solo nelle prove: le credenziali non scelgono mai dove si manda.

use base64::Engine as _;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::{Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use super::{Credenziali, Destinazione, ErrorePush, Invio, Piattaforma, Postino, PostinoSuFile};
use protocollo::CredenzialiApns;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct Vista {
    metodo: String,
    percorso: String,
    intestazioni: Vec<(String, String)>,
    corpo: String,
    http2: bool,
}

impl Vista {
    fn intestazione(&self, k: &str) -> Option<&str> {
        self.intestazioni.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
}

type Risponde = Arc<dyn Fn(&Vista) -> (u16, String) + Send + Sync>;

/// Un server finto: registra le richieste e risponde con `r`.
async fn finto(r: Risponde) -> (String, Arc<Mutex<Vec<Vista>>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let viste = Arc::new(Mutex::new(Vec::new()));
    let v2 = viste.clone();
    tokio::spawn(async move {
        loop {
            let (s, _) = l.accept().await.unwrap();
            let (r, viste) = (r.clone(), v2.clone());
            tokio::spawn(async move {
                let servizio = hyper::service::service_fn(move |q: Request<Incoming>| {
                    let (r, viste) = (r.clone(), viste.clone());
                    async move {
                        let http2 = q.version() == hyper::Version::HTTP_2;
                        let metodo = q.method().to_string();
                        let percorso = q.uri().path().to_string();
                        let intestazioni = q.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
                        let corpo = String::from_utf8(q.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
                        let v = Vista { metodo, percorso, intestazioni, corpo, http2 };
                        let (stato, testo) = r(&v);
                        viste.lock().unwrap().push(v);
                        Ok::<_, std::convert::Infallible>(Response::builder().status(stato).body(Full::new(Bytes::from(testo))).unwrap())
                    }
                });
                let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new()).serve_connection(TokioIo::new(s), servizio).await;
            });
        }
    });
    (base, viste)
}

fn apns() -> CredenzialiApns {
    let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
    let p8 = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", base64::engine::general_purpose::STANDARD.encode(doc.as_ref()));
    CredenzialiApns { team: "J9B2J29CRS".into(), chiave_id: "KEY1".into(), p8, sviluppo: true }
}

fn account() -> String {
    serde_json::json!({
        "type": "service_account",
        "project_id": "jarvis-prova",
        "client_email": "push@jarvis-prova.iam.gserviceaccount.com",
        "private_key": include_str!("../tests/chiave_rsa_di_prova.pem"),
    })
    .to_string()
}

fn ios() -> Destinazione {
    Destinazione { piattaforma: Piattaforma::Apns, token: "abcdef0123".into() }
}

fn android() -> Destinazione {
    Destinazione { piattaforma: Piattaforma::Fcm, token: "tok-android".into() }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apns_intestazioni() {
    let (base, viste) = finto(Arc::new(|_| (200, String::new()))).await;
    let p = Postino::con_indirizzi(Some(base), None).unwrap();
    p.imposta(Credenziali::default().con(Some(apns()), None).unwrap());
    assert_eq!(p.stato(), (true, false));
    p.manda(&ios(), "BLOB", "r7").await.unwrap();
    p.manda(&ios(), "BLOB2", "r8").await.unwrap();
    let v = viste.lock().unwrap().clone();
    assert_eq!(v.len(), 2);
    let a = &v[0];
    assert!(a.http2, "APNs vuole HTTP/2");
    assert_eq!((a.metodo.as_str(), a.percorso.as_str()), ("POST", "/3/device/abcdef0123"));
    assert!(a.intestazione("authorization").unwrap().starts_with("bearer ey"));
    assert_eq!(a.intestazione("apns-topic"), Some("it.deduzzo.jarvisccode"));
    assert_eq!(a.intestazione("apns-push-type"), Some("alert"));
    assert_eq!(a.intestazione("apns-priority"), Some("10"));
    assert_eq!(a.intestazione("apns-collapse-id"), Some("r7"), "il postino manda il raggruppamento che riceve (già opaco)");
    let corpo: serde_json::Value = serde_json::from_str(&a.corpo).unwrap();
    assert_eq!(corpo["jc"], "BLOB");
    assert_eq!(corpo["aps"]["mutable-content"], 1);
    // Lo stesso JWT per le notifiche vicine.
    assert_eq!(a.intestazione("authorization"), v[1].intestazione("authorization"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apns_410_token_scaduto() {
    let (base, _) = finto(Arc::new(|_| (410, r#"{"reason":"Unregistered"}"#.into()))).await;
    let p = Postino::con_indirizzi(Some(base), None).unwrap();
    p.imposta(Credenziali::default().con(Some(apns()), None).unwrap());
    assert_eq!(p.manda(&ios(), "B", "c").await, Err(ErrorePush::TokenScaduto));
    // Token di un altro ambiente: il telefono resta registrato, l'errore dice di Sandbox.
    let (base, _) = finto(Arc::new(|_| (400, r#"{"reason":"BadDeviceToken"}"#.into()))).await;
    let p = Postino::con_indirizzi(Some(base), None).unwrap();
    p.imposta(Credenziali::default().con(Some(apns()), None).unwrap());
    let e = p.manda(&ios(), "B", "c").await.unwrap_err();
    assert!(matches!(&e, ErrorePush::Altro(m) if m.contains("Sandbox")), "{e:?}");
    let (base, _) = finto(Arc::new(|_| (500, "{}".into()))).await;
    let p = Postino::con_indirizzi(Some(base), None).unwrap();
    p.imposta(Credenziali::default().con(Some(apns()), None).unwrap());
    let e = p.manda(&ios(), "B", "c").await.unwrap_err();
    assert!(matches!(&e, ErrorePush::Altro(m) if m.contains("500") && !m.contains("abcdef")), "{e:?}");
}

fn google(v: &Vista) -> (u16, String) {
    match v.percorso.as_str() {
        "/token" => (200, r#"{"access_token":"ya29.finto","expires_in":3600,"token_type":"Bearer"}"#.into()),
        "/v1/projects/jarvis-prova/messages:send" if v.corpo.contains("morto") => (404, r#"{"error":{"status":"NOT_FOUND","details":[{"errorCode":"UNREGISTERED"}]}}"#.into()),
        "/v1/projects/jarvis-prova/messages:send" => (200, r#"{"name":"projects/jarvis-prova/messages/1"}"#.into()),
        _ => (404, String::new()),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fcm_scambia_token_e_manda() {
    let (base, viste) = finto(Arc::new(google)).await;
    let p = Postino::con_indirizzi(None, Some(base.clone())).unwrap();
    p.imposta(Credenziali::default().con(None, Some(account())).unwrap());
    assert_eq!(p.stato(), (false, true));
    p.manda(&android(), "BLOB", "r7").await.unwrap();
    p.manda(&android(), "BLOB", "r8").await.unwrap();
    let v = viste.lock().unwrap().clone();
    // Un solo scambio del token per due notifiche.
    assert_eq!(v.iter().map(|x| x.percorso.as_str()).collect::<Vec<_>>(), ["/token", "/v1/projects/jarvis-prova/messages:send", "/v1/projects/jarvis-prova/messages:send"]);
    assert!(v[0].corpo.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=ey"));
    assert_eq!(v[1].intestazione("authorization"), Some("Bearer ya29.finto"));
    let m: serde_json::Value = serde_json::from_str(&v[1].corpo).unwrap();
    assert_eq!((m["message"]["token"].as_str(), m["message"]["data"]["jc"].as_str()), (Some("tok-android"), Some("BLOB")));
    assert_eq!(m["message"]["android"]["priority"], "HIGH");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fcm_unregistered_token_scaduto() {
    let (base, _) = finto(Arc::new(google)).await;
    let p = Postino::con_indirizzi(None, Some(base.clone())).unwrap();
    p.imposta(Credenziali::default().con(None, Some(account())).unwrap());
    let morto = Destinazione { piattaforma: Piattaforma::Fcm, token: "morto".into() };
    assert_eq!(p.manda(&morto, "B", "c").await, Err(ErrorePush::TokenScaduto));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn senza_credenziali() {
    let p = Postino::con_indirizzi(Some("http://127.0.0.1:9".into()), Some("http://127.0.0.1:9".into())).unwrap();
    assert_eq!(p.stato(), (false, false));
    assert_eq!(p.manda(&ios(), "B", "c").await, Err(ErrorePush::SenzaCredenziali));
    assert_eq!(p.manda(&android(), "B", "c").await, Err(ErrorePush::SenzaCredenziali));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn su_file_pronto_per_simctl() {
    let d = tempfile::tempdir().unwrap();
    let p = PostinoSuFile::nuovo(d.path().to_path_buf());
    p.manda(&ios(), "BLOB", "r1").await.unwrap();
    p.manda(&android(), "BLOB", "r1").await.unwrap();
    let a: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join("001-apns.json")).unwrap()).unwrap();
    assert_eq!(a["Simulator Target Bundle"], "it.deduzzo.jarvisccode");
    assert_eq!(a["jc"], "BLOB");
    let f: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join("002-fcm.json")).unwrap()).unwrap();
    assert_eq!(f["message"]["data"]["jc"], "BLOB");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cache_cambia_con_le_credenziali() {
    let (base, viste) = finto(Arc::new(google)).await;
    let p = Postino::con_indirizzi(None, Some(base.clone())).unwrap();
    let vecchio: super::AccountServizio = serde_json::from_str(&account()).unwrap();
    let mut nuovo_json: serde_json::Value = serde_json::from_str(&account()).unwrap();
    nuovo_json["client_email"] = "nuovo@jarvis-prova.iam.gserviceaccount.com".into();
    p.imposta(Credenziali::default().con(None, Some(nuovo_json.to_string())).unwrap());
    // Uno scambio partito con l'account vecchio finisce dopo il cambio e riempie la cache.
    p.token_accesso(&vecchio).await.unwrap();
    p.manda(&android(), "BLOB", "c").await.unwrap();
    let v = viste.lock().unwrap().clone();
    let token: Vec<&Vista> = v.iter().filter(|x| x.percorso == "/token").collect();
    assert_eq!(token.len(), 2, "il token dell'account vecchio non vale per il nuovo");
    let jwt = token[1].corpo.split("assertion=").nth(1).unwrap();
    let corpo = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1).unwrap()).unwrap();
    assert!(String::from_utf8(corpo).unwrap().contains("nuovo@"));
}
