//! Dove stanno la chiave del ponte e l'elenco dei dispositivi: il portachiavi del Mac, mai un
//! file della cartella dati (una sessione dello stesso utente potrebbe aggiungervi una chiave).
//!
//! Difese, dalla più forte:
//! - con l'app firmata, il portachiavi a protezione dati con un gruppo di accesso del team:
//!   nessun altro programma lo legge o lo scrive;
//! - altrimenti il portachiavi di login: le voci si creano sempre da capo (cancella e aggiungi),
//!   così il loro ACL è quello predefinito, che si fida solo del programma che le ha create;
//! - in ogni caso l'elenco è sigillato con un HMAC-SHA256 derivato dalla chiave del ponte: un
//!   elenco scritto da altri (MAC assente o sbagliato) vale come vuoto, e nessun `Ciao` passa.
//! Limite onesto: un processo dello stesso utente che riesce a leggere la voce `chiave` può
//! falsificare il MAC. Vedi la sezione Sicurezza della spec.

use crate::Livello;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Un telefono abbinato.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispositivo {
    /// La chiave pubblica iroh del telefono.
    pub chiave: String,
    pub nome: String,
    pub livello: Livello,
    /// Secondi dall'epoca Unix.
    pub abbinato: u64,
}

pub trait Archivio: Send + Sync {
    /// La chiave segreta del ponte; creata alla prima lettura.
    fn chiave_ponte(&self) -> Result<[u8; 32], String>;
    /// L'elenco dei dispositivi; vuoto se manca, è illeggibile o non porta il sigillo giusto.
    fn dispositivi(&self) -> Vec<Dispositivo>;
    /// Aggiunge un dispositivo; uno con la stessa chiave viene sostituito.
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String>;
    /// Toglie il dispositivo; `false` se non c'era.
    fn revoca(&self, chiave: &str) -> Result<bool, String>;
}

/// Le voci grezze di un archivio: byte per nome.
pub trait Voci: Send + Sync {
    fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String>;
    /// Scrive la voce creandola da capo.
    fn scrivi(&self, voce: &str, dati: &[u8]) -> Result<(), String>;
    fn cancella(&self, voce: &str) -> Result<(), String>;
}

pub const VOCE_CHIAVE: &str = "chiave";
pub const VOCE_ELENCO: &str = "dispositivi";
/// Davanti alla chiave scritta dal ponte. Una voce `chiave` senza marcatore non l'ha creata il
/// ponte: si cancella e si ricrea.
pub const MARCATORE: &[u8] = b"jarvis-ccode-ponte/chiave/1\0";
/// Etichetta di dominio della chiave del sigillo.
const DOMINIO_SIGILLO: &[u8] = b"jarvis-ccode/dispositivi";

/// HMAC-SHA256 (RFC 2104).
pub fn hmac_sha256(chiave: &[u8], dati: &[u8]) -> [u8; 32] {
    const BLOCCO: usize = 64;
    let mut k = [0u8; BLOCCO];
    if chiave.len() > BLOCCO {
        k[..32].copy_from_slice(&Sha256::digest(chiave));
    } else {
        k[..chiave.len()].copy_from_slice(chiave);
    }
    let mut dentro = Sha256::new();
    dentro.update(k.map(|b| b ^ 0x36));
    dentro.update(dati);
    let mut fuori = Sha256::new();
    fuori.update(k.map(|b| b ^ 0x5c));
    fuori.update(dentro.finalize());
    fuori.finalize().into()
}

/// Confronto che non si ferma al primo byte diverso.
fn uguali(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn chiave_casuale() -> Result<[u8; 32], String> {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|e| format!("generatore casuale: {e}"))?;
    Ok(k)
}

/// Un archivio sopra delle voci, con la chiave marcata e l'elenco sigillato.
pub struct Sigillato<V: Voci> {
    voci: V,
    /// Leggi-cambia-scrivi, uno alla volta.
    blocco: Mutex<()>,
}

impl<V: Voci> Sigillato<V> {
    pub fn nuovo(voci: V) -> Self {
        Sigillato { voci, blocco: Mutex::new(()) }
    }

    pub fn voci(&self) -> &V {
        &self.voci
    }

    fn chiave(&self) -> Result<[u8; 32], String> {
        if let Some(b) = self.voci.leggi(VOCE_CHIAVE)? {
            if let Some(k) = b.strip_prefix(MARCATORE).and_then(|k| <[u8; 32]>::try_from(k).ok()) {
                return Ok(k);
            }
            protocollo::guaio!("chiave del ponte non creata dal ponte: la ricreo (i telefoni vanno riabbinati)");
            self.voci.cancella(VOCE_CHIAVE)?;
        }
        let k = chiave_casuale()?;
        self.voci.scrivi(VOCE_CHIAVE, &[MARCATORE, &k].concat())?;
        Ok(k)
    }

    fn sigillo(chiave: &[u8; 32], dati: &[u8]) -> [u8; 32] {
        hmac_sha256(&hmac_sha256(chiave, DOMINIO_SIGILLO), dati)
    }

    /// L'elenco, se il sigillo torna; altrimenti vuoto (e una riga nel diario).
    fn elenco(&self) -> Result<Vec<Dispositivo>, String> {
        let k = self.chiave()?;
        let Some(b) = self.voci.leggi(VOCE_ELENCO)? else { return Ok(Vec::new()) };
        let valido = b.split_at_checked(64).and_then(|(mac, resto)| {
            let json = resto.strip_prefix(b"\n")?;
            let mac = hex::decode(mac).ok()?;
            uguali(&mac, &Self::sigillo(&k, json)).then_some(json)
        });
        match valido.map(serde_json::from_slice::<Vec<Dispositivo>>) {
            Some(Ok(v)) => Ok(v),
            _ => {
                protocollo::guaio!("elenco dei dispositivi manomesso: ignorato");
                Ok(Vec::new())
            }
        }
    }

    fn salva(&self, elenco: &[Dispositivo]) -> Result<(), String> {
        let k = self.chiave()?;
        let json = serde_json::to_vec(elenco).map_err(|e| e.to_string())?;
        let mut b = hex::encode(Self::sigillo(&k, &json)).into_bytes();
        b.push(b'\n');
        b.extend(json);
        self.voci.scrivi(VOCE_ELENCO, &b)
    }

    fn tieni(&self) -> std::sync::MutexGuard<'_, ()> {
        self.blocco.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl<V: Voci> Archivio for Sigillato<V> {
    fn chiave_ponte(&self) -> Result<[u8; 32], String> {
        let _g = self.tieni();
        self.chiave()
    }
    fn dispositivi(&self) -> Vec<Dispositivo> {
        let _g = self.tieni();
        self.elenco().unwrap_or_else(|e| {
            protocollo::guaio!("{e}");
            Vec::new()
        })
    }
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String> {
        let _g = self.tieni();
        let mut v = self.elenco()?;
        v.retain(|x| x.chiave != d.chiave);
        v.push(d);
        self.salva(&v)
    }
    fn revoca(&self, chiave: &str) -> Result<bool, String> {
        let _g = self.tieni();
        let mut v = self.elenco()?;
        let prima = v.len();
        v.retain(|d| d.chiave != chiave);
        if v.len() == prima {
            return Ok(false);
        }
        self.salva(&v)?;
        Ok(true)
    }
}

/// Voci in memoria, per le prove: non toccano il portachiavi. I cloni condividono le voci.
#[derive(Clone, Default)]
pub struct VociMemoria(Arc<Mutex<HashMap<String, Vec<u8>>>>);

impl Voci for VociMemoria {
    fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.lock().unwrap_or_else(|e| e.into_inner()).get(voce).cloned())
    }
    fn scrivi(&self, voce: &str, dati: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(voce.into(), dati.to_vec());
        Ok(())
    }
    fn cancella(&self, voce: &str) -> Result<(), String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(voce);
        Ok(())
    }
}

/// Archivio in memoria, per le prove.
pub type Memoria = Sigillato<VociMemoria>;

impl Default for Memoria {
    fn default() -> Self {
        Sigillato::nuovo(VociMemoria::default())
    }
}

#[cfg(target_os = "macos")]
pub use mac::{Portachiavi, VociPortachiavi};

#[cfg(target_os = "macos")]
mod mac {
    use super::{Sigillato, Voci};
    use security_framework::passwords::{PasswordOptions, delete_generic_password_options, generic_password, set_generic_password_options};
    use std::sync::atomic::{AtomicU8, Ordering};

    const NON_TROVATA: i32 = -25300; // errSecItemNotFound
    const SENZA_DIRITTI: i32 = -34018; // errSecMissingEntitlement
    /// Il gruppo di accesso del team che firma l'app.
    pub const GRUPPO: &str = "J9B2J29CRS.it.deduzzo.jarvis-ccode";

    const IGNOTO: u8 = 0;
    const PROTEZIONE_DATI: u8 = 1;
    const LOGIN: u8 = 2;

    /// Voci nel portachiavi di macOS. Con l'app firmata (diritto `keychain-access-groups`) usa il
    /// portachiavi a protezione dati; un binario senza quel diritto ripiega sul portachiavi di
    /// login, una volta per tutte, alla prima voce.
    pub struct VociPortachiavi {
        servizio: String,
        dove: AtomicU8,
    }

    impl VociPortachiavi {
        pub fn con_servizio(servizio: &str) -> Self {
            VociPortachiavi { servizio: servizio.into(), dove: AtomicU8::new(IGNOTO) }
        }

        fn opzioni(&self, voce: &str, dove: u8) -> PasswordOptions {
            let mut o = PasswordOptions::new_generic_password(&self.servizio, voce);
            if dove == PROTEZIONE_DATI {
                o.use_protected_keychain();
                o.set_access_group(GRUPPO);
                o.set_access_synchronized(Some(false));
            }
            o
        }

        /// Prova `f` nel portachiavi scelto; alla prima volta prova la protezione dati e, senza
        /// il diritto, passa a quello di login.
        fn con<T>(&self, f: impl Fn(u8) -> security_framework::base::Result<T>) -> security_framework::base::Result<T> {
            let dove = self.dove.load(Ordering::Acquire);
            if dove != IGNOTO {
                return f(dove);
            }
            match f(PROTEZIONE_DATI) {
                Err(e) if e.code() == SENZA_DIRITTI => {
                    protocollo::nota!("portachiavi a protezione dati non disponibile (app non firmata): uso quello di login");
                    self.dove.store(LOGIN, Ordering::Release);
                    f(LOGIN)
                }
                r => {
                    self.dove.store(PROTEZIONE_DATI, Ordering::Release);
                    r
                }
            }
        }
    }

    impl Voci for VociPortachiavi {
        fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
            match self.con(|d| generic_password(self.opzioni(voce, d))) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.code() == NON_TROVATA => Ok(None),
                Err(e) => Err(format!("portachiavi, lettura di «{voce}»: {e}")),
            }
        }
        fn scrivi(&self, voce: &str, dati: &[u8]) -> Result<(), String> {
            // Da capo: una voce creata da altri (con un ACL largo) non sopravvive.
            self.cancella(voce)?;
            self.con(|d| set_generic_password_options(dati, self.opzioni(voce, d)))
                .map_err(|e| format!("portachiavi, scrittura di «{voce}»: {e}"))
        }
        fn cancella(&self, voce: &str) -> Result<(), String> {
            match self.con(|d| delete_generic_password_options(self.opzioni(voce, d))) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == NON_TROVATA => Ok(()),
                Err(e) => Err(format!("portachiavi, cancellazione di «{voce}»: {e}")),
            }
        }
    }

    /// Il portachiavi del Mac: servizio `it.deduzzo.jarvis-ccode.ponte`.
    pub type Portachiavi = Sigillato<VociPortachiavi>;

    impl Sigillato<VociPortachiavi> {
        pub const SERVIZIO: &str = "it.deduzzo.jarvis-ccode.ponte";

        pub fn portachiavi() -> Self {
            Self::con_servizio(Self::SERVIZIO)
        }

        pub fn con_servizio(servizio: &str) -> Self {
            Sigillato::nuovo(VociPortachiavi::con_servizio(servizio))
        }

        /// Solo per la prova manuale: toglie le voci del servizio.
        pub fn cancella_tutto(&self) {
            for voce in [super::VOCE_CHIAVE, super::VOCE_ELENCO] {
                let _ = self.voci().cancella(voce);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disp(chiave: &str, nome: &str) -> Dispositivo {
        Dispositivo { chiave: chiave.into(), nome: nome.into(), livello: Livello::Completo, abbinato: 1 }
    }

    #[test]
    fn chiave_stabile() {
        let m = Memoria::default();
        let a = m.chiave_ponte().unwrap();
        assert_eq!(a, m.chiave_ponte().unwrap());
        assert_ne!(a, [0u8; 32]);
    }

    #[test]
    fn aggiungi_e_revoca() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        assert_eq!(m.dispositivi(), vec![disp("k1", "iPhone")]);
        assert!(m.revoca("k1").unwrap());
        assert!(m.dispositivi().is_empty());
        assert!(!m.revoca("k1").unwrap());
    }

    #[test]
    fn stessa_chiave_sostituita() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "vecchio")).unwrap();
        m.aggiungi(disp("k2", "altro")).unwrap();
        m.aggiungi(disp("k1", "nuovo")).unwrap();
        let d = m.dispositivi();
        assert_eq!(d.len(), 2);
        assert!(d.contains(&disp("k1", "nuovo")) && d.contains(&disp("k2", "altro")));
    }

    #[test]
    fn hmac_rfc4231() {
        // RFC 4231, caso 2.
        let m = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(hex::encode(m), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // Caso 6: chiave più lunga di un blocco.
        let m = hmac_sha256(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First");
        assert_eq!(hex::encode(m), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
    }

    #[test]
    fn elenco_letto_con_il_mac_giusto() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        // Un altro archivio sulle stesse voci (un riavvio del ponte) lo rilegge.
        let dopo = Sigillato::nuovo(m.voci().clone());
        assert_eq!(dopo.dispositivi(), vec![disp("k1", "iPhone")]);
    }

    #[test]
    fn elenco_manomesso_ignorato() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        let vero = m.voci().leggi(VOCE_ELENCO).unwrap().unwrap();
        // Chi scrive nella voce senza la chiave del ponte: stesso MAC, elenco diverso.
        let (mac, _) = vero.split_at(64);
        let mut falso = mac.to_vec();
        falso.push(b'\n');
        falso.extend(serde_json::to_vec(&vec![disp("intruso", "sessione")]).unwrap());
        m.voci().scrivi(VOCE_ELENCO, &falso).unwrap();
        assert!(m.dispositivi().is_empty());
        // Senza MAC, o illeggibile: vuoto.
        m.voci().scrivi(VOCE_ELENCO, &serde_json::to_vec(&vec![disp("intruso", "x")]).unwrap()).unwrap();
        assert!(m.dispositivi().is_empty());
        m.voci().scrivi(VOCE_ELENCO, b"").unwrap();
        assert!(m.dispositivi().is_empty());
    }

    #[test]
    fn elenco_firmato_da_altra_chiave_ignorato() {
        let a = Memoria::default();
        a.aggiungi(disp("k1", "iPhone")).unwrap();
        let b = Memoria::default();
        b.chiave_ponte().unwrap();
        b.voci().scrivi(VOCE_ELENCO, &a.voci().leggi(VOCE_ELENCO).unwrap().unwrap()).unwrap();
        assert!(b.dispositivi().is_empty());
    }

    #[test]
    fn manomesso_poi_aggiunta_riparte_da_vuoto() {
        let m = Memoria::default();
        m.chiave_ponte().unwrap();
        m.voci().scrivi(VOCE_ELENCO, b"0000\n[]").unwrap();
        m.aggiungi(disp("k2", "Pixel")).unwrap();
        assert_eq!(m.dispositivi(), vec![disp("k2", "Pixel")]);
    }

    #[test]
    fn chiave_senza_marcatore_ricreata() {
        let m = Memoria::default();
        let estranea = [7u8; 32];
        m.voci().scrivi(VOCE_CHIAVE, &estranea).unwrap();
        let k = m.chiave_ponte().unwrap();
        assert_ne!(k, estranea);
        assert!(m.voci().leggi(VOCE_CHIAVE).unwrap().unwrap().starts_with(MARCATORE));
        assert_eq!(k, m.chiave_ponte().unwrap());
    }

    /// Prova manuale sul portachiavi vero, con un servizio di prova che si cancella alla fine:
    /// `cargo test -p ponte portachiavi_di_prova -- --ignored`. Non gira nei test normali.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn portachiavi_di_prova() {
        let p = Portachiavi::con_servizio("it.deduzzo.jarvis-ccode.ponte.prova");
        let a = p.chiave_ponte().unwrap();
        assert_eq!(a, p.chiave_ponte().unwrap());
        p.aggiungi(disp("k1", "iPhone")).unwrap();
        assert_eq!(p.dispositivi(), vec![disp("k1", "iPhone")]);
        assert!(p.revoca("k1").unwrap());
        p.cancella_tutto();
    }
}
