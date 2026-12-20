//! Dove stanno la chiave del ponte e l'elenco dei dispositivi: il portachiavi del Mac, mai un
//! file della cartella dati (una sessione dello stesso utente potrebbe aggiungervi una chiave).
//!
//! Si fallisce sempre in modo chiuso:
//! - **uso reale**: solo il portachiavi a protezione dati, con il gruppo di accesso del team
//!   (`J9B2J29CRS.it.deduzzo.jarvis-ccode`), che legge e scrive solo l'app firmata con quel
//!   diritto. Se non c'è, il ponte non parte. Le voci esistenti valgono: nessun altro le scrive.
//! - **sviluppo** (`--portachiavi-di-sviluppo`): il portachiavi di login, dove un processo dello
//!   stesso utente può preparare voci sue. Per questo all'avvio chiave ed elenco si cancellano e
//!   si ricreano: non ci si fida mai di una voce esistente, e ogni avvio vuole un nuovo abbinamento.
//! - ogni voce si crea solo con un'aggiunta (SecItemAdd), mai con un aggiornamento: se dopo la
//!   cancellazione la voce c'è di nuovo (`errSecDuplicateItem`), è manomissione e ci si ferma;
//! - l'elenco è sigillato con un HMAC-SHA256 derivato dalla chiave del ponte: un elenco con
//!   sigillo assente o sbagliato vale come vuoto, e nessun `Ciao` passa.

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
    /// Dove e come mandargli le notifiche, se le ha chieste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<RegistroPush>,
    /// L'ultimo collegamento (secondi dall'epoca Unix), ricordato fra un'accensione e l'altra.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ultimo: Option<u64>,
    /// L'ultimo collegamento era diretto (`true`) o attraverso il relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diretto: Option<bool>,
}

/// Le notifiche di un telefono: piattaforma, token del sistema e chiave per cifrarle.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroPush {
    pub piattaforma: crate::postino::Piattaforma,
    pub token: String,
    /// 32 byte in esadecimale, generati dal telefono.
    pub chiave: String,
}

/// Mai token e chiave nelle stampe.
impl std::fmt::Debug for RegistroPush {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RegistroPush({:?})", self.piattaforma)
    }
}

impl RegistroPush {
    /// La chiave delle notifiche in byte.
    pub fn chiave(&self) -> Option<[u8; 32]> {
        hex::decode(&self.chiave).ok()?.try_into().ok()
    }
}

pub trait Archivio: Send + Sync {
    /// La chiave segreta del ponte; creata alla prima lettura.
    fn chiave_ponte(&self) -> Result<[u8; 32], String>;
    /// L'elenco dei dispositivi; vuoto se manca, è illeggibile o non porta il sigillo giusto.
    fn dispositivi(&self) -> Vec<Dispositivo>;
    /// Il dispositivo con questa chiave. `Err` se l'archivio non si legge: non vuol dire «non
    /// abbinato» (un elenco manomesso, invece, vale come vuoto: `Ok(None)`).
    fn cerca(&self, chiave: &str) -> Result<Option<Dispositivo>, String>;
    /// Aggiunge un dispositivo; uno con la stessa chiave viene sostituito.
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String>;
    /// Toglie il dispositivo; `false` se non c'era.
    fn revoca(&self, chiave: &str) -> Result<bool, String>;
    /// Registra (o dimentica, con `None`) le notifiche del dispositivo; `false` se non c'è.
    fn registra_push(&self, chiave: &str, p: Option<RegistroPush>) -> Result<bool, String>;
    /// Dimentica le notifiche del dispositivo solo se il token è ancora `token` (scaduto): una
    /// registrazione nuova arrivata nel frattempo resta. `true` se dimenticate.
    fn dimentica_push(&self, chiave: &str, token: &str) -> Result<bool, String>;
    /// Ricorda l'ultimo collegamento del dispositivo; `false` se non c'è.
    fn visto(&self, chiave: &str, quando: u64, diretto: Option<bool>) -> Result<bool, String>;
    /// Le credenziali push (JSON), se salvate.
    fn credenziali_push(&self) -> Result<Option<Vec<u8>>, String>;
    fn salva_credenziali_push(&self, dati: &[u8]) -> Result<(), String>;
}

/// Perché un'aggiunta non è riuscita.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErroreVoce {
    /// La voce c'è già (`errSecDuplicateItem`).
    Duplicata,
    Altro(String),
}

/// Le voci grezze di un archivio: byte per nome. Non esiste «aggiorna»: si cancella e si aggiunge.
pub trait Voci: Send + Sync {
    fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String>;
    /// Crea la voce; se c'è già, `Duplicata` e nessun cambiamento.
    fn aggiungi(&self, voce: &str, dati: &[u8]) -> Result<(), ErroreVoce>;
    /// Toglie la voce; nessun errore se non c'era.
    fn cancella(&self, voce: &str) -> Result<(), String>;
}

pub const VOCE_CHIAVE: &str = "chiave";
pub const VOCE_ELENCO: &str = "dispositivi";
/// Le credenziali APNs e FCM dell'utente.
pub const VOCE_PUSH: &str = "push";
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

/// Un archivio sopra delle voci, con l'elenco sigillato.
pub struct Sigillato<V: Voci> {
    voci: V,
    /// Leggi-cambia-scrivi, uno alla volta.
    blocco: Mutex<()>,
}

impl<V: Voci> Sigillato<V> {
    /// Si fida delle voci esistenti: solo per un portachiavi che nessun altro può scrivere.
    pub fn nuovo(voci: V) -> Self {
        Sigillato { voci, blocco: Mutex::new(()) }
    }

    /// Cancella e ricrea chiave ed elenco (vuoto): nessuna voce esistente vale.
    pub fn da_capo(voci: V) -> Result<Self, String> {
        let s = Self::nuovo(voci);
        let k = chiave_casuale()?;
        s.da_capo_voce(VOCE_CHIAVE, &k)?;
        s.salva_con(&k, &[])?;
        Ok(s)
    }

    pub fn voci(&self) -> &V {
        &self.voci
    }

    /// Cancella e aggiunge; una voce che ricompare in mezzo è manomissione.
    fn da_capo_voce(&self, voce: &str, dati: &[u8]) -> Result<(), String> {
        self.voci.cancella(voce)?;
        match self.voci.aggiungi(voce, dati) {
            Ok(()) => Ok(()),
            Err(ErroreVoce::Duplicata) => {
                protocollo::guaio!("portachiavi: la voce «{voce}» è ricomparsa dopo la cancellazione: manomissione, mi fermo");
                Err(format!("manomissione del portachiavi: la voce «{voce}» è ricomparsa"))
            }
            Err(ErroreVoce::Altro(e)) => Err(e),
        }
    }

    fn chiave(&self) -> Result<[u8; 32], String> {
        match self.voci.leggi(VOCE_CHIAVE)? {
            Some(b) => <[u8; 32]>::try_from(b.as_slice()).map_err(|_| {
                protocollo::guaio!("chiave del ponte di misura sbagliata: rifiutata");
                "chiave del ponte illeggibile".to_string()
            }),
            None => {
                let k = chiave_casuale()?;
                match self.voci.aggiungi(VOCE_CHIAVE, &k) {
                    Ok(()) => Ok(k),
                    Err(ErroreVoce::Duplicata) => Err("manomissione del portachiavi: la voce «chiave» è comparsa durante la creazione".into()),
                    Err(ErroreVoce::Altro(e)) => Err(e),
                }
            }
        }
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
        self.salva_con(&k, elenco)
    }

    fn salva_con(&self, k: &[u8; 32], elenco: &[Dispositivo]) -> Result<(), String> {
        let json = serde_json::to_vec(elenco).map_err(|e| e.to_string())?;
        let mut b = hex::encode(Self::sigillo(k, &json)).into_bytes();
        b.push(b'\n');
        b.extend(json);
        self.da_capo_voce(VOCE_ELENCO, &b)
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
    fn cerca(&self, chiave: &str) -> Result<Option<Dispositivo>, String> {
        let _g = self.tieni();
        Ok(self.elenco()?.into_iter().find(|d| d.chiave == chiave))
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
    fn registra_push(&self, chiave: &str, p: Option<RegistroPush>) -> Result<bool, String> {
        let _g = self.tieni();
        let mut v = self.elenco()?;
        let Some(d) = v.iter_mut().find(|d| d.chiave == chiave) else { return Ok(false) };
        if d.push == p {
            return Ok(true);
        }
        d.push = p;
        self.salva(&v)?;
        Ok(true)
    }
    fn dimentica_push(&self, chiave: &str, token: &str) -> Result<bool, String> {
        let _g = self.tieni();
        let mut v = self.elenco()?;
        let Some(d) = v.iter_mut().find(|d| d.chiave == chiave && d.push.as_ref().is_some_and(|p| p.token == token)) else { return Ok(false) };
        d.push = None;
        self.salva(&v)?;
        Ok(true)
    }
    fn visto(&self, chiave: &str, quando: u64, diretto: Option<bool>) -> Result<bool, String> {
        let _g = self.tieni();
        let mut v = self.elenco()?;
        let Some(d) = v.iter_mut().find(|d| d.chiave == chiave) else { return Ok(false) };
        if d.ultimo == Some(quando) && d.diretto == diretto {
            return Ok(true);
        }
        d.ultimo = Some(quando);
        d.diretto = diretto.or(d.diretto);
        self.salva(&v)?;
        Ok(true)
    }
    fn credenziali_push(&self) -> Result<Option<Vec<u8>>, String> {
        let _g = self.tieni();
        self.voci.leggi(VOCE_PUSH)
    }
    fn salva_credenziali_push(&self, dati: &[u8]) -> Result<(), String> {
        let _g = self.tieni();
        self.da_capo_voce(VOCE_PUSH, dati)
    }
}

/// Voci in memoria, per le prove: non toccano il portachiavi. I cloni condividono le voci.
#[derive(Clone, Default)]
pub struct VociMemoria(Arc<Mutex<HashMap<String, Vec<u8>>>>);

impl VociMemoria {
    fn mappa(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<u8>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Per le prove: scrive come farebbe un altro processo, senza regole.
    pub fn sovrascrivi(&self, voce: &str, dati: &[u8]) -> Result<(), String> {
        self.mappa().insert(voce.into(), dati.to_vec());
        Ok(())
    }
}

impl Voci for VociMemoria {
    fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.mappa().get(voce).cloned())
    }
    fn aggiungi(&self, voce: &str, dati: &[u8]) -> Result<(), ErroreVoce> {
        let mut m = self.mappa();
        if m.contains_key(voce) {
            return Err(ErroreVoce::Duplicata);
        }
        m.insert(voce.into(), dati.to_vec());
        Ok(())
    }
    fn cancella(&self, voce: &str) -> Result<(), String> {
        self.mappa().remove(voce);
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
pub use mac::{GRUPPO, Portachiavi, VociPortachiavi};

#[cfg(target_os = "macos")]
mod mac {
    use super::{ErroreVoce, Sigillato, Voci};
    use core_foundation::base::TCFType;
    use core_foundation::data::CFData;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::string::CFString;
    use security_framework::passwords::{PasswordOptions, delete_generic_password_options, generic_password};
    use core_foundation::string::CFStringRef;
    use security_framework_sys::access_control::kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly;
    use security_framework_sys::item::kSecValueData;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        /// Non esposta da `security-framework-sys`.
        static kSecAttrAccessible: CFStringRef;
    }
    use security_framework_sys::keychain_item::SecItemAdd;

    const NON_TROVATA: i32 = -25300; // errSecItemNotFound
    const DUPLICATA: i32 = -25299; // errSecDuplicateItem
    const SENZA_DIRITTI: i32 = -34018; // errSecMissingEntitlement
    /// Il gruppo di accesso del team che firma l'app.
    pub const GRUPPO: &str = "J9B2J29CRS.it.deduzzo.jarvis-ccode";

    /// Voci nel portachiavi di macOS: a protezione dati (uso reale) o di login (sviluppo).
    pub struct VociPortachiavi {
        servizio: String,
        protezione_dati: bool,
    }

    impl VociPortachiavi {
        fn opzioni(&self, voce: &str) -> PasswordOptions {
            let mut o = PasswordOptions::new_generic_password(&self.servizio, voce);
            if self.protezione_dati {
                o.use_protected_keychain();
                o.set_access_group(GRUPPO);
                o.set_access_synchronized(Some(false));
            }
            o
        }
    }

    impl Voci for VociPortachiavi {
        fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
            match generic_password(self.opzioni(voce)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.code() == NON_TROVATA => Ok(None),
                Err(e) => Err(format!("portachiavi, lettura di «{voce}»: {e}")),
            }
        }
        /// Solo SecItemAdd: `set_generic_password_options` ricadrebbe su SecItemUpdate, che
        /// lascerebbe in piedi l'ACL di chi ha creato la voce.
        fn aggiungi(&self, voce: &str, dati: &[u8]) -> Result<(), ErroreVoce> {
            #[allow(deprecated)]
            let mut coppie = self.opzioni(voce).query;
            if self.protezione_dati {
                // Leggibile anche a Mac bloccato (il ponte serve proprio quando l'utente non c'è),
                // mai nei backup né su un altro Mac.
                // SAFETY: costanti statiche del framework Security.
                let (k, v) = unsafe { (CFString::wrap_under_get_rule(kSecAttrAccessible), CFString::wrap_under_get_rule(kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly)) };
                coppie.push((k, v.into_CFType()));
            }
            // SAFETY: costante statica del framework Security, viva per tutto il programma.
            let chiave = unsafe { CFString::wrap_under_get_rule(kSecValueData) };
            coppie.push((chiave, CFData::from_buffer(dati).into_CFType()));
            let d = CFDictionary::from_CFType_pairs(&coppie);
            let mut ret = std::ptr::null();
            // SAFETY: dizionario valido per la durata della chiamata; il risultato non si chiede.
            match unsafe { SecItemAdd(d.as_concrete_TypeRef(), &mut ret) } {
                0 => Ok(()),
                DUPLICATA => Err(ErroreVoce::Duplicata),
                c => Err(ErroreVoce::Altro(format!("portachiavi, aggiunta di «{voce}»: errore {c}"))),
            }
        }
        fn cancella(&self, voce: &str) -> Result<(), String> {
            match delete_generic_password_options(self.opzioni(voce)) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == NON_TROVATA => Ok(()),
                Err(e) => Err(format!("portachiavi, cancellazione di «{voce}»: {e}")),
            }
        }
    }

    /// Il portachiavi del Mac.
    pub type Portachiavi = Sigillato<VociPortachiavi>;

    impl Sigillato<VociPortachiavi> {
        pub const SERVIZIO: &str = "it.deduzzo.jarvis-ccode.ponte";

        /// Uso reale: portachiavi a protezione dati dell'app firmata. Senza il diritto del
        /// gruppo di accesso non parte.
        pub fn protezione_dati() -> Result<Self, String> {
            let v = VociPortachiavi { servizio: Self::SERVIZIO.into(), protezione_dati: true };
            match generic_password(v.opzioni(super::VOCE_CHIAVE)) {
                Err(e) if e.code() == SENZA_DIRITTI => Err(format!(
                    "il portachiavi a protezione dati non è disponibile: il ponte deve girare dentro l'app firmata con il gruppo {GRUPPO} (per lo sviluppo: --portachiavi-di-sviluppo)"
                )),
                _ => Ok(Sigillato::nuovo(v)),
            }
        }

        /// Sviluppo: portachiavi di login, chiave ed elenco ricreati da capo a ogni avvio.
        pub fn di_sviluppo(servizio: &str) -> Result<Self, String> {
            protocollo::guaio!("**************************************************************");
            protocollo::guaio!("PORTACHIAVI DI SVILUPPO: chiave ed elenco nel portachiavi di login,");
            protocollo::guaio!("ricreati a ogni avvio. Non usarlo per l'uso di tutti i giorni.");
            protocollo::guaio!("**************************************************************");
            Sigillato::da_capo(VociPortachiavi { servizio: servizio.into(), protezione_dati: false })
        }

        /// Solo per la prova manuale: toglie le voci del servizio.
        pub fn cancella_tutto(&self) {
            for voce in [super::VOCE_CHIAVE, super::VOCE_ELENCO, super::VOCE_PUSH] {
                let _ = self.voci().cancella(voce);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disp(chiave: &str, nome: &str) -> Dispositivo {
        Dispositivo { chiave: chiave.into(), nome: nome.into(), livello: Livello::Completo, abbinato: 1, push: None, ultimo: None, diretto: None }
    }

    #[test]
    fn ultimo_collegamento_dopo_un_riavvio() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        assert!(m.visto("k1", 1700, Some(true)).unwrap());
        assert!(!m.visto("altro", 1700, None).unwrap());
        // Un riavvio del ponte rilegge le stesse voci.
        let dopo = Sigillato::nuovo(m.voci().clone());
        let d = &dopo.dispositivi()[0];
        assert_eq!((d.ultimo, d.diretto), (Some(1700), Some(true)));
        // Senza sapere come si è collegato, resta l'ultimo modo noto.
        dopo.visto("k1", 1800, None).unwrap();
        assert_eq!((dopo.dispositivi()[0].ultimo, dopo.dispositivi()[0].diretto), (Some(1800), Some(true)));
        // Un elenco salvato da una versione senza questi campi si legge ancora.
        let vecchio: Dispositivo = serde_json::from_str(r#"{"chiave":"k","nome":"n","livello":"completo","abbinato":1}"#).unwrap();
        assert_eq!((vecchio.ultimo, vecchio.diretto), (None, None));
    }

    #[test]
    fn notifiche_registrate_e_dimenticate() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        let p = RegistroPush { piattaforma: crate::postino::Piattaforma::Apns, token: "tok".into(), chiave: "ab".repeat(32) };
        assert!(m.registra_push("k1", Some(p.clone())).unwrap());
        assert!(!m.registra_push("altro", Some(p.clone())).unwrap());
        assert_eq!(m.dispositivi()[0].push, Some(p.clone()));
        assert_eq!(p.chiave(), Some([0xab; 32]));
        assert!(!format!("{:?}", m.dispositivi()).contains("tok"));
        assert!(m.registra_push("k1", None).unwrap());
        assert_eq!(m.dispositivi()[0].push, None);
        // La revoca toglie anche le notifiche: il dispositivo non c'è più.
        m.registra_push("k1", Some(p)).unwrap();
        m.revoca("k1").unwrap();
        assert!(m.dispositivi().is_empty());
    }

    #[test]
    fn token_scaduto_non_cancella_quello_nuovo() {
        let m = Memoria::default();
        m.aggiungi(disp("k1", "iPhone")).unwrap();
        let reg = |t: &str| RegistroPush { piattaforma: crate::postino::Piattaforma::Fcm, token: t.into(), chiave: "ab".repeat(32) };
        m.registra_push("k1", Some(reg("vecchio"))).unwrap();
        // Il telefono registra un token nuovo mentre l'invio con il vecchio fallisce.
        m.registra_push("k1", Some(reg("nuovo"))).unwrap();
        assert!(!m.dimentica_push("k1", "vecchio").unwrap());
        assert_eq!(m.dispositivi()[0].push.as_ref().map(|p| p.token.as_str()), Some("nuovo"));
        assert!(m.dimentica_push("k1", "nuovo").unwrap());
        assert_eq!(m.dispositivi()[0].push, None);
        assert!(!m.dimentica_push("altro", "nuovo").unwrap());
    }

    #[test]
    fn credenziali_nel_archivio() {
        let m = Memoria::default();
        assert_eq!(m.credenziali_push().unwrap(), None);
        m.salva_credenziali_push(b"{}").unwrap();
        m.salva_credenziali_push(b"{\"a\":1}").unwrap();
        assert_eq!(m.credenziali_push().unwrap().as_deref(), Some(&b"{\"a\":1}"[..]));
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
        m.voci().sovrascrivi(VOCE_ELENCO, &falso).unwrap();
        assert!(m.dispositivi().is_empty());
        // Senza MAC, o illeggibile: vuoto.
        m.voci().sovrascrivi(VOCE_ELENCO, &serde_json::to_vec(&vec![disp("intruso", "x")]).unwrap()).unwrap();
        assert!(m.dispositivi().is_empty());
        m.voci().sovrascrivi(VOCE_ELENCO, b"").unwrap();
        assert!(m.dispositivi().is_empty());
    }

    #[test]
    fn elenco_firmato_da_altra_chiave_ignorato() {
        let a = Memoria::default();
        a.aggiungi(disp("k1", "iPhone")).unwrap();
        let b = Memoria::default();
        b.chiave_ponte().unwrap();
        b.voci().sovrascrivi(VOCE_ELENCO, &a.voci().leggi(VOCE_ELENCO).unwrap().unwrap()).unwrap();
        assert!(b.dispositivi().is_empty());
    }

    #[test]
    fn manomesso_poi_aggiunta_riparte_da_vuoto() {
        let m = Memoria::default();
        m.chiave_ponte().unwrap();
        m.voci().sovrascrivi(VOCE_ELENCO, b"0000\n[]").unwrap();
        m.aggiungi(disp("k2", "Pixel")).unwrap();
        assert_eq!(m.dispositivi(), vec![disp("k2", "Pixel")]);
    }

    /// Voci che si comportano come SecItemAdd e, se `intruso` è acceso, simulano un processo
    /// che ricrea la voce subito dopo la cancellazione (corsa fra controllo e uso).
    #[derive(Default)]
    struct Finte {
        voci: VociMemoria,
        intruso: std::sync::atomic::AtomicBool,
    }
    impl Voci for Finte {
        fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
            self.voci.leggi(voce)
        }
        fn aggiungi(&self, voce: &str, dati: &[u8]) -> Result<(), ErroreVoce> {
            self.voci.aggiungi(voce, dati)
        }
        fn cancella(&self, voce: &str) -> Result<(), String> {
            self.voci.cancella(voce)?;
            if self.intruso.load(std::sync::atomic::Ordering::SeqCst) {
                self.voci.aggiungi(voce, b"intruso").map_err(|_| "doppia".to_string())?;
            }
            Ok(())
        }
    }

    #[test]
    fn aggiungi_su_voce_esistente_e_duplicata() {
        let v = VociMemoria::default();
        v.aggiungi("x", b"1").unwrap();
        assert_eq!(v.aggiungi("x", b"2"), Err(ErroreVoce::Duplicata));
        assert_eq!(v.leggi("x").unwrap().as_deref(), Some(&b"1"[..]));
    }

    #[test]
    fn da_capo_non_si_fida_delle_voci_esistenti() {
        // Un processo ha preparato chiave ed elenco prima del ponte.
        let prima = Memoria::default();
        let k_intruso = prima.chiave_ponte().unwrap();
        prima.aggiungi(disp("intruso", "sessione")).unwrap();
        let s = Sigillato::da_capo(prima.voci().clone()).unwrap();
        assert_ne!(s.chiave_ponte().unwrap(), k_intruso);
        assert!(s.dispositivi().is_empty());
        s.aggiungi(disp("k1", "iPhone")).unwrap();
        assert_eq!(s.dispositivi(), vec![disp("k1", "iPhone")]);
    }

    #[test]
    fn voce_ricomparsa_dopo_la_cancellazione_e_manomissione() {
        let f = Finte::default();
        f.intruso.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = Sigillato::da_capo(f).err().expect("da capo deve fallire");
        assert!(e.contains("manomissione"), "{e}");

        let s = Sigillato::nuovo(Finte::default());
        s.aggiungi(disp("k1", "iPhone")).unwrap();
        s.voci().intruso.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = s.aggiungi(disp("k2", "Pixel")).unwrap_err();
        assert!(e.contains("manomissione"), "{e}");
        // La voce scritta dall'intruso non porta il sigillo: l'elenco vale vuoto.
        assert!(s.dispositivi().is_empty());
    }

    #[test]
    fn chiave_di_misura_sbagliata_rifiutata() {
        let v = VociMemoria::default();
        v.aggiungi(VOCE_CHIAVE, b"corta").unwrap();
        let s = Sigillato::nuovo(v);
        assert!(s.chiave_ponte().is_err());
        assert!(s.dispositivi().is_empty());
        assert!(s.aggiungi(disp("k1", "x")).is_err());
    }

    /// Prova manuale sul portachiavi di login (modo di sviluppo), con un servizio di prova che si
    /// cancella alla fine:
    /// `cargo test -p ponte portachiavi_di_prova -- --ignored`. Non gira nei test normali.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn portachiavi_di_prova() {
        let p = Portachiavi::di_sviluppo("it.deduzzo.jarvis-ccode.ponte.prova").unwrap();
        let a = p.chiave_ponte().unwrap();
        assert_eq!(a, p.chiave_ponte().unwrap());
        p.aggiungi(disp("k1", "iPhone")).unwrap();
        assert_eq!(p.dispositivi(), vec![disp("k1", "iPhone")]);
        assert!(p.revoca("k1").unwrap());
        p.cancella_tutto();
    }
}
