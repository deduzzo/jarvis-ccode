//! Il contenuto delle notifiche push, cifrato da capo a capo: lo cifra il ponte del Mac con la
//! chiave delle notifiche che il telefono gli ha dato sul canale iroh, lo decifra il telefono
//! (estensione delle notifiche su iOS, servizio su Android, nucleo nell'app). Apple e Google
//! vedono solo il blob.
//!
//! Formato del blob: base64 standard di `nonce (12 byte) ‖ cifrato ‖ etichetta (16 byte)`,
//! ChaCha20-Poly1305 (RFC 8439) con dati associati [`AAD`]. Lo stesso formato si legge con
//! `ChaChaPoly.SealedBox(combined:)` di CryptoKit e con `Cipher("ChaCha20-Poly1305")` di Android.

use base64::Engine as _;
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};

/// Dati associati: legano il blob a questo uso e a questa versione.
pub const AAD: &[u8] = b"jarvis-ccode/notifica/1";
/// Il dettaglio di un permesso viaggia per intero solo fin qui (byte): oltre, dalla notifica non
/// si consente (le push stanno in 4 KB).
pub const DETTAGLIO_MAX: usize = 1500;
/// Il testo mostrato nella notifica (caratteri).
pub const TESTO_MAX: usize = 240;
/// Il titolo mostrato nella notifica (caratteri).
const TITOLO_MAX: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoNotifica {
    Permesso,
    Domanda,
    Proposta,
    Apertura,
    Revisione,
    Discussione,
    /// La notifica di prova dalle impostazioni del Mac.
    Prova,
    /// Una sessione è uscita da sola con un errore.
    Uscita,
    /// Il coordinatore si è fermato e non si riapre da solo.
    Coordinatore,
}

/// Ciò che il telefono mostra e ciò che serve alle azioni della notifica.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContenutoNotifica {
    pub tipo: TipoNotifica,
    pub titolo: String,
    pub testo: String,
    /// La sessione (id del custode); 0 se non c'è.
    #[serde(default)]
    pub sessione: u64,
    /// Il nome della sessione, come nell'elenco.
    #[serde(default)]
    pub nome: String,
    /// Il numero della richiesta, proposta, domanda, revisione o discussione.
    #[serde(default)]
    pub numero: u64,
    #[serde(default)]
    pub strumento: String,
    /// Il dettaglio intero del permesso, se ci sta; altrimenti vuoto.
    #[serde(default)]
    pub dettaglio: String,
    /// Si può consentire dalla notifica: permesso completo con il dettaglio intero qui dentro.
    #[serde(default)]
    pub consentibile: bool,
}

/// Mai il contenuto nel diario o nelle stampe.
impl std::fmt::Debug for ContenutoNotifica {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ContenutoNotifica({:?} sessione={} numero={})", self.tipo, self.sessione, self.numero)
    }
}

/// Il JSON in chiaro più grande: con nonce, tag e base64 (×4/3) diventa ~3,2 KB, e con
/// l'involucro di APNs o FCM resta sotto i 4096 byte che accettano.
pub const CHIARO_MAX: usize = 2350;
/// Nomi di sessione e strumenti più lunghi si tagliano.
pub const NOME_MAX: usize = 80;

/// Al più `max` caratteri; se taglia, finisce con «…».
pub fn taglia(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.push('…');
    t
}

impl ContenutoNotifica {
    /// Una notifica senza strumento né dettaglio.
    pub fn semplice(tipo: TipoNotifica, titolo: &str, testo: &str, sessione: u64, nome: &str, numero: u64) -> Self {
        ContenutoNotifica {
            tipo,
            titolo: taglia(titolo, TITOLO_MAX),
            testo: taglia(testo, TESTO_MAX),
            sessione,
            nome: taglia(nome, NOME_MAX),
            numero,
            strumento: String::new(),
            dettaglio: String::new(),
            consentibile: false,
        }
    }

    /// La notifica di un permesso: il dettaglio viaggia intero solo se ci sta, e solo allora (e
    /// se il permesso è completo) si può consentire dalla notifica.
    pub fn permesso(numero: u64, sessione: u64, nome: &str, strumento: &str, dettaglio: &str, completo: bool) -> Self {
        let intero = dettaglio.len() <= DETTAGLIO_MAX;
        let mut c = ContenutoNotifica {
            strumento: taglia(strumento, NOME_MAX),
            dettaglio: if intero { dettaglio.to_string() } else { String::new() },
            consentibile: completo && intero,
            ..Self::semplice(TipoNotifica::Permesso, &format!("{nome}: permesso per {strumento}"), dettaglio, sessione, nome, numero)
        };
        // Virgolette e barre raddoppiano nel JSON: se il cifrato non starebbe nei 4 KB di Apple e
        // Google, il dettaglio resta sul Mac (si legge e si consente dall'app) e il testo si accorcia.
        if c.misura() > CHIARO_MAX {
            c.dettaglio.clear();
            c.consentibile = false;
        }
        if c.misura() > CHIARO_MAX {
            c.testo = taglia(dettaglio, 60);
        }
        c
    }

    /// Una sessione uscita con un errore: nome e codice, niente di quello che c'era sullo schermo.
    pub fn uscita(sessione: u64, nome: &str, codice: i32) -> Self {
        let come = if codice < 0 { format!("fermata dal segnale {}", -codice) } else { format!("codice d'uscita {codice}") };
        Self::semplice(TipoNotifica::Uscita, &format!("{nome} si è chiusa con un errore"), &format!("La sessione è uscita da sola ({come})."), sessione, nome, 0)
    }

    /// Il coordinatore fermo: il motivo è un testo di Jarvis CCode, mai le righe del suo schermo.
    pub fn coordinatore_fermo(motivo: &str) -> Self {
        Self::semplice(TipoNotifica::Coordinatore, "Il coordinatore si è fermato", motivo, 0, "", 0)
    }

    /// I byte del JSON in chiaro, cioè quanto pesa il blob prima di cifratura e base64.
    pub fn misura(&self) -> usize {
        serde_json::to_vec(self).map(|v| v.len()).unwrap_or(usize::MAX)
    }
}

fn chiave_aead(chiave: &[u8]) -> Result<LessSafeKey, String> {
    if chiave.len() != 32 {
        return Err("chiave delle notifiche di misura sbagliata".into());
    }
    let k = UnboundKey::new(&CHACHA20_POLY1305, chiave).map_err(|_| "chiave delle notifiche non valida".to_string())?;
    Ok(LessSafeKey::new(k))
}

/// Cifra il contenuto con un nonce nuovo.
pub fn cifra(chiave: &[u8; 32], c: &ContenutoNotifica) -> Result<String, String> {
    let k = chiave_aead(chiave)?;
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|e| format!("generatore casuale: {e}"))?;
    let mut dati = serde_json::to_vec(c).map_err(|e| e.to_string())?;
    k.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(AAD), &mut dati).map_err(|_| "cifratura non riuscita".to_string())?;
    let mut tutto = nonce.to_vec();
    tutto.extend(dati);
    Ok(base64::engine::general_purpose::STANDARD.encode(tutto))
}

/// Decifra un blob; errore se la chiave non è quella o il blob è stato toccato.
pub fn decifra(chiave: &[u8], blob: &str) -> Result<ContenutoNotifica, String> {
    let k = chiave_aead(chiave)?;
    let mut b = base64::engine::general_purpose::STANDARD.decode(blob.trim()).map_err(|_| "notifica illeggibile".to_string())?;
    if b.len() < 12 + 16 {
        return Err("notifica illeggibile".into());
    }
    let mut dati = b.split_off(12);
    let nonce = Nonce::try_assume_unique_for_key(&b).map_err(|_| "notifica illeggibile".to_string())?;
    let chiaro = k.open_in_place(nonce, Aad::from(AAD), &mut dati).map_err(|_| "notifica non decifrabile: chiave diversa o contenuto alterato".to_string())?;
    serde_json::from_slice(chiaro).map_err(|_| "notifica di una versione diversa: aggiorna l'app".to_string())
}

/// La chiave di raggruppamento che vedono Apple e Google (`apns-collapse-id`, `collapse_key`):
/// 32 cifre esadecimali di HMAC-SHA256 con la chiave delle notifiche del telefono, su `mac|interno`
/// (`interno` è il tipo e il numero dell'attesa, `mac` la chiave pubblica del ponte). Stessa attesa,
/// stesso valore; da fuori non si legge né il tipo né il numero, e due Mac non si confondono.
pub fn collasso(chiave: &[u8; 32], mac: &str, interno: &str) -> String {
    // Una sottochiave sua: la chiave delle notifiche non fa da chiave HMAC diretta.
    let base = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, chiave);
    let sotto = ring::hmac::sign(&base, b"jarvis-ccode/collasso/1");
    let k = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, sotto.as_ref());
    let firma = ring::hmac::sign(&k, format!("{mac}|{interno}").as_bytes());
    firma.as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// Una chiave nuova per le notifiche.
pub fn nuova_chiave() -> [u8; 32] {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).expect("generatore casuale del sistema");
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn esempio() -> ContenutoNotifica {
        ContenutoNotifica::permesso(7, 3, "jarvis-code", "Bash", "touch prova.txt", true)
    }

    #[test]
    fn collasso_opaco() {
        let (k, altra) = ([7u8; 32], [8u8; 32]);
        let c = collasso(&k, "macA", "r7");
        assert_eq!(c.len(), 32);
        assert!(c.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(!c.contains("r7"));
        assert_eq!(c, collasso(&k, "macA", "r7"), "stessa attesa, stesso raggruppamento");
        assert_ne!(c, collasso(&k, "macA", "r8"));
        assert_ne!(c, collasso(&k, "macB", "r7"), "due Mac non si confondono");
        assert_ne!(c, collasso(&altra, "macA", "r7"));
    }

    #[test]
    fn andata_e_ritorno() {
        let k = nuova_chiave();
        let b = cifra(&k, &esempio()).unwrap();
        assert_eq!(decifra(&k, &b).unwrap(), esempio());
        assert!(!b.contains("touch"), "il blob non deve avere testo in chiaro");
    }

    #[test]
    fn chiave_sbagliata_rifiutata() {
        let b = cifra(&nuova_chiave(), &esempio()).unwrap();
        assert!(decifra(&nuova_chiave(), &b).is_err());
        assert!(decifra(&[1, 2, 3], &b).is_err());
    }

    #[test]
    fn blob_alterato_rifiutato() {
        let k = nuova_chiave();
        let b = cifra(&k, &esempio()).unwrap();
        let mut raw = base64::engine::general_purpose::STANDARD.decode(&b).unwrap();
        let n = raw.len() - 20;
        raw[n] ^= 1;
        assert!(decifra(&k, &base64::engine::general_purpose::STANDARD.encode(&raw)).is_err());
        assert!(decifra(&k, "non base64 !").is_err());
        assert!(decifra(&k, "AAAA").is_err());
    }

    #[test]
    fn nonce_sempre_diverso() {
        let k = nuova_chiave();
        assert_ne!(cifra(&k, &esempio()).unwrap(), cifra(&k, &esempio()).unwrap());
    }

    #[test]
    fn permesso_corto_consentibile() {
        let c = esempio();
        assert!(c.consentibile);
        assert_eq!((c.dettaglio.as_str(), c.strumento.as_str(), c.numero, c.sessione), ("touch prova.txt", "Bash", 7, 3));
        assert!(!ContenutoNotifica::permesso(1, 1, "x", "Bash", "ls", false).consentibile);
    }

    #[test]
    fn permesso_lungo_non_consentibile() {
        let lungo = "x".repeat(DETTAGLIO_MAX + 1);
        let c = ContenutoNotifica::permesso(1, 1, "x", "Bash", &lungo, true);
        assert!(!c.consentibile);
        assert!(c.dettaglio.is_empty());
        // Ci sta ancora in una push (4 KB) cifrato e in base64.
        let giusto = ContenutoNotifica::permesso(1, 1, &"n".repeat(64), "Bash", &"é".repeat(DETTAGLIO_MAX / 2), true);
        assert!(giusto.consentibile);
        assert!(cifra(&nuova_chiave(), &giusto).unwrap().len() < 3300);
    }

    #[test]
    fn testo_tagliato_a_240() {
        let c = ContenutoNotifica::permesso(1, 1, "x", "Bash", &"a".repeat(1000), true);
        assert_eq!(c.testo.chars().count(), TESTO_MAX);
        assert!(c.testo.ends_with('…'));
        assert_eq!(taglia("breve", 10), "breve");
    }

    #[test]
    fn uscita_e_coordinatore_fermo() {
        let k = nuova_chiave();
        let u = ContenutoNotifica::uscita(4, "beta", 1);
        assert_eq!((u.tipo, u.sessione, u.nome.as_str()), (TipoNotifica::Uscita, 4, "beta"));
        assert_eq!(u.titolo, "beta si è chiusa con un errore");
        assert!(u.testo.contains("codice d'uscita 1"), "{}", u.testo);
        assert!(ContenutoNotifica::uscita(4, "beta", -9).testo.contains("segnale 9"));
        assert_eq!(decifra(&k, &cifra(&k, &u).unwrap()).unwrap(), u);
        let c = ContenutoNotifica::coordinatore_fermo("si è chiuso tre volte");
        assert_eq!((c.tipo, c.sessione, c.consentibile), (TipoNotifica::Coordinatore, 0, false));
        assert_eq!(serde_json::to_value(c.tipo).unwrap(), "coordinatore");
        assert_eq!(serde_json::to_value(TipoNotifica::Uscita).unwrap(), "uscita");
    }

    #[test]
    fn debug_senza_contenuto() {
        assert!(!format!("{:?}", esempio()).contains("touch"));
    }

    #[test]
    fn sempre_entro_i_4_kb() {
        let k = [3u8; 32];
        // Virgolette e caratteri di controllo si allungano nel JSON.
        for d in ["\"".repeat(1400), "\u{1}".repeat(1400), "\\".repeat(1500), "é".repeat(700)] {
            let c = ContenutoNotifica::permesso(9, 1, &"n".repeat(500), &"S".repeat(500), &d, true);
            assert!(c.misura() <= CHIARO_MAX, "{}", c.misura());
            let blob = cifra(&k, &c).unwrap();
            assert!(blob.len() < 3300, "{}", blob.len());
            assert_eq!(decifra(&k, &blob).unwrap().consentibile, !c.dettaglio.is_empty());
        }
        // Un comando normale viaggia intero e si può consentire.
        let c = ContenutoNotifica::permesso(9, 1, "alfa", "Bash", "cargo test --workspace", true);
        assert!(c.consentibile && c.dettaglio == "cargo test --workspace");
    }

}
