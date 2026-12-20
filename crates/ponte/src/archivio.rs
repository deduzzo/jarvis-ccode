//! Dove stanno la chiave del ponte e l'elenco dei dispositivi: il portachiavi del Mac, mai un
//! file della cartella dati (una sessione dello stesso utente potrebbe aggiungervi una chiave).

use crate::Livello;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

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
    fn dispositivi(&self) -> Vec<Dispositivo>;
    /// Aggiunge un dispositivo; uno con la stessa chiave viene sostituito.
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String>;
    /// Toglie il dispositivo; `false` se non c'era.
    fn revoca(&self, chiave: &str) -> Result<bool, String>;
}

fn chiave_casuale() -> Result<[u8; 32], String> {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|e| format!("generatore casuale: {e}"))?;
    Ok(k)
}

fn metti(elenco: &mut Vec<Dispositivo>, d: Dispositivo) {
    elenco.retain(|x| x.chiave != d.chiave);
    elenco.push(d);
}

/// Archivio in memoria, per le prove: non tocca il portachiavi.
#[derive(Default)]
pub struct Memoria {
    stato: Mutex<(Option<[u8; 32]>, Vec<Dispositivo>)>,
}

impl Archivio for Memoria {
    fn chiave_ponte(&self) -> Result<[u8; 32], String> {
        let mut g = self.stato.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = g.0 {
            return Ok(k);
        }
        let k = chiave_casuale()?;
        g.0 = Some(k);
        Ok(k)
    }
    fn dispositivi(&self) -> Vec<Dispositivo> {
        self.stato.lock().unwrap_or_else(|e| e.into_inner()).1.clone()
    }
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String> {
        metti(&mut self.stato.lock().unwrap_or_else(|e| e.into_inner()).1, d);
        Ok(())
    }
    fn revoca(&self, chiave: &str) -> Result<bool, String> {
        let mut g = self.stato.lock().unwrap_or_else(|e| e.into_inner());
        let prima = g.1.len();
        g.1.retain(|d| d.chiave != chiave);
        Ok(g.1.len() != prima)
    }
}

/// Il portachiavi di macOS: servizio `it.deduzzo.jarvis-ccode.ponte`, voci `chiave` (32 byte) e
/// `dispositivi` (JSON).
#[cfg(target_os = "macos")]
pub struct Portachiavi {
    servizio: String,
    /// Leggi-cambia-scrivi dell'elenco, uno alla volta.
    blocco: Mutex<()>,
}

#[cfg(target_os = "macos")]
const NON_TROVATA: i32 = -25300; // errSecItemNotFound

#[cfg(target_os = "macos")]
impl Portachiavi {
    pub const SERVIZIO: &str = "it.deduzzo.jarvis-ccode.ponte";

    pub fn nuovo() -> Self {
        Self::con_servizio(Self::SERVIZIO)
    }

    pub fn con_servizio(servizio: &str) -> Self {
        Portachiavi { servizio: servizio.into(), blocco: Mutex::new(()) }
    }

    fn leggi(&self, voce: &str) -> Result<Option<Vec<u8>>, String> {
        match security_framework::passwords::get_generic_password(&self.servizio, voce) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.code() == NON_TROVATA => Ok(None),
            Err(e) => Err(format!("portachiavi, lettura di «{voce}»: {e}")),
        }
    }

    fn scrivi(&self, voce: &str, dati: &[u8]) -> Result<(), String> {
        security_framework::passwords::set_generic_password(&self.servizio, voce, dati)
            .map_err(|e| format!("portachiavi, scrittura di «{voce}»: {e}"))
    }

    fn elenco(&self) -> Result<Vec<Dispositivo>, String> {
        match self.leggi("dispositivi")? {
            None => Ok(Vec::new()),
            Some(b) => serde_json::from_slice(&b).map_err(|e| format!("elenco dei dispositivi illeggibile: {e}")),
        }
    }

    fn salva(&self, elenco: &[Dispositivo]) -> Result<(), String> {
        self.scrivi("dispositivi", &serde_json::to_vec(elenco).map_err(|e| e.to_string())?)
    }

    /// Solo per la prova manuale: toglie le voci del servizio.
    pub fn cancella_tutto(&self) {
        for voce in ["chiave", "dispositivi"] {
            let _ = security_framework::passwords::delete_generic_password(&self.servizio, voce);
        }
    }
}

#[cfg(target_os = "macos")]
impl Archivio for Portachiavi {
    fn chiave_ponte(&self) -> Result<[u8; 32], String> {
        let _g = self.blocco.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = self.leggi("chiave")? {
            return b.try_into().map_err(|_| "chiave del ponte di misura sbagliata".to_string());
        }
        let k = chiave_casuale()?;
        self.scrivi("chiave", &k)?;
        Ok(k)
    }
    fn dispositivi(&self) -> Vec<Dispositivo> {
        let _g = self.blocco.lock().unwrap_or_else(|e| e.into_inner());
        self.elenco().unwrap_or_else(|e| {
            protocollo::guaio!("{e}");
            Vec::new()
        })
    }
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String> {
        let _g = self.blocco.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = self.elenco()?;
        metti(&mut v, d);
        self.salva(&v)
    }
    fn revoca(&self, chiave: &str) -> Result<bool, String> {
        let _g = self.blocco.lock().unwrap_or_else(|e| e.into_inner());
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
