//! Abbinamento del telefono: indirizzo del QR, invito, codice di conferma e saluto iniziale.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// Il protocollo applicativo sul canale iroh; un ALPN diverso si rifiuta.
pub const ALPN: &[u8] = b"jarvis-ccode/1";

/// Quanto vale un invito del QR.
pub const INVITO_VALIDITA: Duration = Duration::from_secs(5 * 60);

/// Prefisso di `Evento::Errore` quando `Abbina` non entra in coda. La finestra
/// deve poter distinguere questa risposta dagli errori di altri comandi.
pub const RICHIESTA_QR_RIFIUTATA: &str = "Impossibile richiedere il QR";

/// Versione dell'indirizzo del QR.
const VERSIONE: u32 = 1;
const INIZIO: &str = "jarvisccode://abbina?";

/// Il contenuto del QR: `jarvisccode://abbina?v=1&nodo=…&relay=…&ind=…&invito=…&nome=…`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvitoQr {
    pub v: u32,
    /// La chiave pubblica del ponte (identità iroh).
    pub nodo: String,
    /// Il relay da usare; `None`: nessun relay.
    pub relay: Option<String>,
    /// Gli indirizzi diretti del Mac in quel momento.
    pub ind: Vec<String>,
    /// Il segreto monouso dell'abbinamento.
    pub invito: String,
    /// Il nome del Mac, da mostrare.
    pub nome: String,
    /// Il relay è quello pubblico di n0: solo allora si usa la scoperta di n0 (`n0=1`).
    #[serde(default)]
    pub n0: bool,
}

impl InvitoQr {
    pub fn in_url(&self) -> String {
        let mut u = format!("{INIZIO}v={}&nodo={}", self.v, codifica(&self.nodo));
        if let Some(r) = &self.relay {
            u.push_str(&format!("&relay={}", codifica(r)));
        }
        for i in &self.ind {
            u.push_str(&format!("&ind={}", codifica(i)));
        }
        u.push_str(&format!("&invito={}&nome={}", codifica(&self.invito), codifica(&self.nome)));
        if self.n0 {
            u.push_str("&n0=1");
        }
        u
    }

    pub fn da_url(s: &str) -> Result<InvitoQr, String> {
        let resto = s.trim().strip_prefix(INIZIO).ok_or("non è un invito di Jarvis CCode")?;
        let (mut v, mut nodo, mut relay, mut ind, mut invito, mut nome) = (None, None, None, Vec::new(), None, None);
        let mut n0 = false;
        for parte in resto.split('&').filter(|p| !p.is_empty()) {
            let (k, val) = parte.split_once('=').ok_or("invito malformato")?;
            let val = decodifica(val).ok_or("invito malformato")?;
            match k {
                "v" => v = Some(val.parse::<u32>().map_err(|_| "versione non valida")?),
                "nodo" => nodo = Some(val),
                "relay" => relay = Some(val),
                "ind" => ind.push(val),
                "invito" => invito = Some(val),
                "nome" => nome = Some(val),
                "n0" => n0 = val == "1",
                // Campi nuovi di versioni future: si ignorano.
                _ => {}
            }
        }
        match v {
            Some(VERSIONE) => {}
            Some(_) => return Err("invito di un'altra versione: aggiorna l'app".into()),
            None => return Err("invito senza versione".into()),
        }
        let nodo = nodo.filter(|n| !n.is_empty()).ok_or("invito senza chiave del Mac")?;
        let invito = invito.filter(|i| !i.is_empty()).ok_or("invito senza segreto")?;
        Ok(InvitoQr { v: VERSIONE, nodo, relay, ind, invito, nome: nome.unwrap_or_default(), n0 })
    }
}

/// Lascia in chiaro solo lettere, cifre e `-._~`; il resto in `%XX`.
fn codifica(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// `%XX` in byte (e `+` in spazio); `None` se malformato o non UTF-8.
fn decodifica(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                v.push(u8::from_str_radix(h, 16).ok()?);
                i += 3;
            }
            b'+' => {
                v.push(b' ');
                i += 1;
            }
            c => {
                v.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(v).ok()
}

/// Un invito nuovo: 128 bit casuali in 32 cifre esadecimali.
pub fn nuovo_invito() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("generatore casuale del sistema");
    hex::encode(b)
}

/// Il codice a 6 cifre che Mac e telefono mostrano: SHA-256 di `nodo_mac|nodo_telefono|invito`,
/// primi 4 byte big-endian modulo 1 000 000.
pub fn codice_conferma(nodo_mac: &str, nodo_telefono: &str, invito: &str) -> String {
    let h = Sha256::digest(format!("{nodo_mac}|{nodo_telefono}|{invito}").as_bytes());
    let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) % 1_000_000;
    format!("{n:06}")
}

/// Caratteri che non si vedono o che cambiano la direzione del testo (categoria Cf di Unicode e
/// separatori di riga e paragrafo): in un nome mostrato all'utente servono solo a ingannare.
const INVISIBILI: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{0600}', '\u{0605}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{06DD}', '\u{06DD}'),
    ('\u{070F}', '\u{070F}'),
    ('\u{0890}', '\u{0891}'),
    ('\u{08E2}', '\u{08E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{2028}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// Il nome di un telefono come lo mostra il Mac (nella conferma dell'abbinamento e
/// nell'elenco): senza caratteri di controllo né invisibili, al più 64 caratteri; vuoto: «telefono».
pub fn nome_pulito(n: &str) -> String {
    let n: String = n
        .chars()
        .filter(|c| !c.is_control() && !INVISIBILI.iter().any(|(a, b)| (*a..=*b).contains(c)))
        .take(64)
        .collect();
    if n.trim().is_empty() { "telefono".into() } else { n }
}

/// Il corpo più grande di una pagina di mockup che passa dal ponte (byte).
pub const MOCKUP_CORPO_MAX: u64 = 16 * 1024 * 1024;
/// La riga di una richiesta o di una risposta di mockup.
pub const MOCKUP_RIGA_MAX: usize = 4096;

/// Dal telefono, su uno stream iroh suo (uno per pagina): una pagina di una variante di un mockup
/// aperto. `percorso` vuoto: l'inizio della variante (il ponte risponde 302 con `posizione`).
/// Il ponte la serve solo dagli indirizzi già approvati sul Mac per quel mockup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChiestaMockup {
    pub mockup: u64,
    pub variante: u32,
    pub percorso: String,
}

/// La risposta del ponte, una riga JSON seguita da `lunghezza` byte di corpo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestaMockup {
    pub stato: u16,
    pub tipo: String,
    pub lunghezza: u64,
    /// Per un 3xx: il percorso (sempre relativo alla variante) dove andare.
    #[serde(default)]
    pub posizione: Option<String>,
}

/// Dal custode al ponte, sul tubo di ingresso del ponte: una riga JSON per comando.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ComandoPonte {
    Invito,
    AnnullaInvito,
    Conferma { abbinamento: u64, si: bool },
    Dispositivi,
    Revoca { chiave: String },
    /// Le credenziali push da salvare nel portachiavi del ponte; `None` lascia quelle che ci sono.
    Credenziali { apns: Option<crate::CredenzialiApns>, fcm: Option<crate::Segreto> },
    /// Una notifica di prova a ogni telefono registrato.
    ProvaNotifica,
}

/// Dal ponte al custode, sul tubo di uscita del ponte: una riga JSON per notizia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum NotiziaPonte {
    /// Il ponte è in ascolto.
    Pronto,
    Invito { url: String, scade_s: u32 },
    DaConfermare { abbinamento: u64, nome: String, codice: String },
    AbbinamentoChiuso { abbinamento: u64, esito: String },
    Dispositivi { dispositivi: Vec<crate::InfoDispositivo> },
    Errore { messaggio: String },
    /// Credenziali push presenti e l'ultimo errore d'invio.
    StatoPush { apns: bool, fcm: bool, errore: Option<String> },
}

/// La prima riga del telefono sul canale.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Saluto {
    /// Telefono nuovo: presenta l'invito del QR e il proprio nome.
    Abbina { invito: String, nome: String },
    /// Telefono già abbinato: lo riconosce la sua chiave.
    Ciao,
}

/// La risposta del ponte al saluto.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "esito", rename_all = "snake_case")]
pub enum Accoglienza {
    /// L'abbinamento aspetta la conferma sul Mac: il telefono mostra lo stesso codice.
    Conferma { codice: String },
    /// `relay` e `n0`: come raggiungere il Mac adesso (il relay si può cambiare sul Mac senza
    /// abbinare di nuovo; il telefono aggiorna il Mac salvato).
    Benvenuto {
        nome_mac: String,
        #[serde(default)]
        relay: Option<String>,
        #[serde(default)]
        n0: bool,
    },
    Rifiutato { motivo: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esempio() -> InvitoQr {
        InvitoQr {
            v: 1,
            nodo: "abc123".into(),
            relay: Some("https://relay.example/".into()),
            ind: vec!["192.168.1.5:4433".into(), "[fe80::1]:4433".into()],
            invito: nuovo_invito(),
            nome: "Mac di Roberto è qui & lì".into(),
            n0: true,
        }
    }

    #[test]
    fn nome_ripulito() {
        assert_eq!(nome_pulito("a\u{202E}b\u{200B}c\u{2066}d\u{FEFF}e\u{2028}f\n"), "abcdef");
        assert_eq!(nome_pulito("\u{200F}  "), "telefono");
        assert_eq!(nome_pulito(&"x".repeat(100)).chars().count(), 64);
        assert_eq!(nome_pulito("iPhone di Anna"), "iPhone di Anna");
        assert_eq!(nome_pulito("x\u{00AD}\u{061C}\u{180E}\u{2061}\u{206F}\u{FFF9}y\u{2029}"), "xy");
    }

    #[test]
    fn n0_assente_vuol_dire_falso() {
        let senza = esempio().in_url().replace("&n0=1", "");
        assert!(!InvitoQr::da_url(&senza).unwrap().n0);
        assert!(InvitoQr::da_url(&esempio().in_url()).unwrap().n0);
    }

    #[test]
    fn tubi_in_json() {
        let c = ComandoPonte::Conferma { abbinamento: 3, si: true };
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"op":"conferma","abbinamento":3,"si":true}"#);
        assert_eq!(serde_json::to_string(&NotiziaPonte::Pronto).unwrap(), r#"{"ev":"pronto"}"#);
        let d = crate::InfoDispositivo { chiave: "k".into(), nome: "n".into(), abbinato: 1, ultimo: Some(2), diretto: Some(false), collegato: true, azioni: vec![] };
        for c in [ComandoPonte::Invito, ComandoPonte::AnnullaInvito, c, ComandoPonte::Dispositivi, ComandoPonte::Revoca { chiave: "k".into() }] {
            let j = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<ComandoPonte>(&j).unwrap(), c);
        }
        for n in [
            NotiziaPonte::Pronto,
            NotiziaPonte::Invito { url: "u".into(), scade_s: 300 },
            NotiziaPonte::DaConfermare { abbinamento: 1, nome: "n".into(), codice: "123456".into() },
            NotiziaPonte::AbbinamentoChiuso { abbinamento: 1, esito: "abbinato".into() },
            NotiziaPonte::Dispositivi { dispositivi: vec![d] },
            NotiziaPonte::Errore { messaggio: "m".into() },
        ] {
            let j = serde_json::to_string(&n).unwrap();
            assert_eq!(serde_json::from_str::<NotiziaPonte>(&j).unwrap(), n);
        }
    }

    #[test]
    fn url_andata_e_ritorno() {
        let q = esempio();
        let u = q.in_url();
        assert!(u.starts_with("jarvisccode://abbina?v=1&"), "{u}");
        assert_eq!(InvitoQr::da_url(&u), Ok(q.clone()));
        let senza = InvitoQr { relay: None, ind: vec![], ..q };
        assert_eq!(InvitoQr::da_url(&senza.in_url()), Ok(senza));
    }

    #[test]
    fn url_estraneo_rifiutato() {
        assert!(InvitoQr::da_url("https://x").is_err());
        let u = esempio().in_url();
        assert!(InvitoQr::da_url(&u.replace("v=1", "v=2")).is_err());
        let senza_invito: String = u.split('&').filter(|p| !p.starts_with("invito=")).collect::<Vec<_>>().join("&");
        assert!(InvitoQr::da_url(&senza_invito).is_err());
        assert!(InvitoQr::da_url(&u.replace("nome=", "nome=%G1")).is_err());
    }

    #[test]
    fn codice_stabile() {
        let c = codice_conferma("a", "b", "c");
        assert_eq!(c.len(), 6);
        assert!(c.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(c, codice_conferma("a", "b", "c"));
        assert_ne!(c, codice_conferma("x", "b", "c"));
        assert_ne!(c, codice_conferma("a", "x", "c"));
        assert_ne!(c, codice_conferma("a", "b", "x"));
    }

    #[test]
    fn inviti_diversi() {
        let (a, b) = (nuovo_invito(), nuovo_invito());
        assert_ne!(a, b);
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn saluti_in_json() {
        let s = Saluto::Abbina { invito: "i".into(), nome: "n".into() };
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(j, r#"{"op":"abbina","invito":"i","nome":"n"}"#);
        assert_eq!(serde_json::from_str::<Saluto>(r#"{"op":"ciao"}"#).unwrap(), Saluto::Ciao);
        // Un ponte vecchio non manda il relay: vale «nessuna notizia».
        assert_eq!(
            serde_json::from_str::<Accoglienza>(r#"{"esito":"benvenuto","nome_mac":"M"}"#).unwrap(),
            Accoglienza::Benvenuto { nome_mac: "M".into(), relay: None, n0: false }
        );
        let a = Accoglienza::Rifiutato { motivo: "no".into() };
        assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"esito":"rifiutato","motivo":"no"}"#);
    }
}
