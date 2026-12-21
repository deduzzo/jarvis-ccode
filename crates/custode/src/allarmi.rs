//! Allarmi fissi, senza IA: contesto alto e sessione bloccata. Arrivano nella tessera del mosaico
//! (`Evento::Attenzione`) e al coordinatore come fatti importanti.
//!
//! Il contesto si legge dalla coda della trascrizione che gli hook indicano (`transcript_path`):
//! per Claude Code l'uso dei token dell'ultima risposta, per Codex l'ultimo `token_count` con la
//! dimensione del contesto del modello. Una sessione è bloccata se lavora e per
//! [`BLOCCATA_DOPO`] non arriva nessun evento degli hook né cambia stato: l'output del terminale
//! non conta, perché l'indicatore di attesa di Claude Code si muove anche quando nulla procede.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Percentuale del contesto oltre la quale si avvisa, se le impostazioni non dicono altro.
pub const CONTESTO_ALTO_PCT: u8 = 85;
/// Tempo senza progressi, mentre la sessione lavora, oltre il quale è «bloccata», se le
/// impostazioni non dicono altro.
pub const BLOCCATA_DOPO: Duration = Duration::from_secs(10 * 60);
/// Limiti delle soglie scelte nelle impostazioni: percentuale del contesto e minuti.
pub const CONTESTO_LIMITI: (u8, u8) = (50, 99);
pub const MINUTI_LIMITI: (u32, u32) = (1, 240);

/// Le soglie degli avvisi: contesto alto e sessione bloccata.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soglie {
    pub contesto_pct: u8,
    pub bloccata: Duration,
}

impl Default for Soglie {
    fn default() -> Self {
        Soglie { contesto_pct: CONTESTO_ALTO_PCT, bloccata: BLOCCATA_DOPO }
    }
}

/// Le soglie che arrivano dalla finestra, riportate nei loro limiti.
pub fn soglie(contesto_pct: u8, minuti_bloccata: u32) -> (u8, Duration) {
    (
        contesto_pct.clamp(CONTESTO_LIMITI.0, CONTESTO_LIMITI.1),
        Duration::from_secs(u64::from(minuti_bloccata.clamp(MINUTI_LIMITI.0, MINUTI_LIMITI.1)) * 60),
    )
}
/// Contesto di Claude se la trascrizione non dice altro.
pub const CONTESTO_CLAUDE: u64 = 200_000;
/// Contesto esteso di Claude (modelli `[1m]`, o uso già oltre i 200 000 token).
pub const CONTESTO_CLAUDE_ESTESO: u64 = 1_000_000;
/// Quanto della fine della trascrizione si legge: l'ultimo uso dei token sta lì.
const CODA_BYTE: u64 = 512 * 1024;
/// Distanza minima fra due letture della trascrizione di una sessione.
const LETTURA_OGNI: Duration = Duration::from_secs(15);

/// Token in uso e, se la trascrizione la dice, la dimensione del contesto: dalla riga più recente
/// che li porta. Dopo una compattazione più recente dell'ultimo uso, il contesto è vuoto.
pub fn uso_contesto(coda: &str) -> Option<(u64, Option<u64>)> {
    for riga in coda.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(riga) else { continue };
        let n = |x: &serde_json::Value| x.as_u64().unwrap_or(0);
        // Claude Code: la compattazione azzera il contesto.
        if v["type"] == "system" && v["subtype"] == "compact_boundary" {
            return Some((0, None));
        }
        // Claude Code: l'ultima risposta della conversazione principale (non dei sottoagenti).
        if v["type"] == "assistant" && v["isSidechain"] != true {
            let u = &v["message"]["usage"];
            if u.is_object() {
                let usati = n(&u["input_tokens"]) + n(&u["cache_creation_input_tokens"]) + n(&u["cache_read_input_tokens"]);
                let esteso = v["message"]["model"].as_str().is_some_and(|m| m.contains("[1m]"));
                return Some((usati, esteso.then_some(CONTESTO_CLAUDE_ESTESO)));
            }
        }
        // Codex: `token_count` con l'ultimo uso e il contesto del modello.
        if v["type"] == "event_msg" && v["payload"]["type"] == "token_count" {
            let info = &v["payload"]["info"];
            if info.is_object() {
                let u = &info["last_token_usage"];
                let usati = u["total_tokens"].as_u64().unwrap_or_else(|| n(&u["input_tokens"]) + n(&u["output_tokens"]));
                return Some((usati, info["model_context_window"].as_u64().filter(|f| *f > 0)));
            }
        }
    }
    None
}

/// Percentuale del contesto in uso. Senza dimensione nota vale quella di Claude, estesa se l'uso
/// la supera già.
pub fn percentuale(usati: u64, contesto: Option<u64>) -> u8 {
    let f = contesto.unwrap_or(if usati > CONTESTO_CLAUDE { CONTESTO_CLAUDE_ESTESO } else { CONTESTO_CLAUDE });
    (usati.saturating_mul(100) / f.max(1)).min(100) as u8
}

/// La coda di un file di trascrizione (al più [`CODA_BYTE`]), senza la prima riga se tagliata.
fn coda(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let da = len.saturating_sub(CODA_BYTE);
    f.seek(SeekFrom::Start(da)).ok()?;
    let mut buf = Vec::new();
    f.take(CODA_BYTE).read_to_end(&mut buf).ok()?;
    let testo = String::from_utf8_lossy(&buf).into_owned();
    Some(if da > 0 { testo.split_once('\n').map(|x| x.1.to_string()).unwrap_or_default() } else { testo })
}

/// Lo stato mostrato nella tessera: percentuale del contesto se alta, minuti senza progressi se
/// bloccata.
pub type Mostrato = (Option<u8>, Option<u32>);

#[derive(Debug)]
struct Voce {
    trascrizione: Option<PathBuf>,
    sessione: Option<String>,
    /// L'ultimo progresso: evento degli hook, o la sessione non lavorava.
    progresso: Instant,
    /// Ultima lettura della trascrizione.
    letta: Option<Instant>,
    contesto: Option<u8>,
    mostrato: Mostrato,
}

#[derive(Default)]
pub struct Allarmi {
    voci: HashMap<u64, Voce>,
}

impl Allarmi {
    /// Una copia per non trattenere il blocco degli allarmi durante la lettura.
    pub(crate) fn trascrizione(&self, id: u64) -> Option<PathBuf> {
        self.voci.get(&id)?.trascrizione.clone()
    }

    /// Goose può nominare il file col proprio id anziché col nome dato all'avvio.
    pub(crate) fn id_sessione(&self, id: u64) -> Option<String> {
        self.voci.get(&id)?.sessione.clone()
    }

    fn voce(&mut self, id: u64, ora: Instant) -> &mut Voce {
        self.voci.entry(id).or_insert(Voce { trascrizione: None, sessione: None, progresso: ora, letta: None, contesto: None, mostrato: (None, None) })
    }

    /// Un evento degli hook: è un progresso, e può dire dov'è la trascrizione.
    pub fn hook(&mut self, id: u64, evento: &serde_json::Value, ora: Instant) {
        let v = self.voce(id, ora);
        v.progresso = ora;
        if let Some(s) = evento.get("session_id").and_then(|x| x.as_str()).filter(|s| s.len() <= 64) {
            v.sessione = Some(s.to_owned());
        }
        if let Some(p) = evento.get("transcript_path").and_then(|x| x.as_str()).map(PathBuf::from)
            && p.is_absolute()
            && p.extension().is_some_and(|e| e == "jsonl")
            && v.trascrizione.as_ref() != Some(&p)
        {
            v.trascrizione = Some(p);
            v.letta = None;
        }
    }

    /// Un giro per la sessione `id`: `lavora` se è in produzione, `contesto` se il contesto si
    /// misura (no per i modelli locali, di dimensione ignota), con le `soglie` delle impostazioni.
    /// Restituisce il nuovo stato da mostrare, se è cambiato, e i fatti nuovi per il coordinatore.
    pub fn passo(&mut self, id: u64, ora: Instant, lavora: bool, soglie: Soglie, contesto: bool) -> (Option<Mostrato>, Vec<String>) {
        let v = self.voce(id, ora);
        let mut fatti = Vec::new();
        if contesto
            && let Some(p) = v.trascrizione.clone()
            && v.letta.is_none_or(|quando| ora.duration_since(quando) >= LETTURA_OGNI)
        {
            v.contesto = coda(&p).and_then(|c| uso_contesto(&c)).map(|(u, f)| percentuale(u, f));
            v.letta = Some(ora);
        }
        if !lavora {
            v.progresso = ora;
        }
        let ferma = ora.duration_since(v.progresso);
        let bloccata = (lavora && ferma >= soglie.bloccata).then_some((ferma.as_secs() / 60) as u32);
        let alto = v.contesto.filter(|p| *p >= soglie.contesto_pct);
        if alto.is_some() && v.mostrato.0.is_none() {
            fatti.push(format!("contesto al {}%: conviene compattare (/compact) o chiudere il lavoro in una sessione nuova", alto.unwrap_or(0)));
        }
        if bloccata.is_some() && v.mostrato.1.is_none() {
            fatti.push(format!("lavora ma non fa progressi da {} minuti: forse è bloccata", bloccata.unwrap_or(0)));
        }
        // I minuti si aggiornano solo all'inizio: la tessera non cambia a ogni giro.
        let nuovo = (alto, if v.mostrato.1.is_some() && bloccata.is_some() { v.mostrato.1 } else { bloccata });
        if nuovo == v.mostrato {
            return (None, fatti);
        }
        v.mostrato = nuovo;
        (Some(nuovo), fatti)
    }

    pub fn dimentica(&mut self, vivi: &std::collections::HashSet<u64>) {
        self.voci.retain(|id, _| vivi.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: Soglie = Soglie { contesto_pct: CONTESTO_ALTO_PCT, bloccata: BLOCCATA_DOPO };

    fn righe(v: &[serde_json::Value]) -> String {
        v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn contesto_da_claude() {
        let assistente = |i: u64, c: u64, modello: &str| json!({"type": "assistant", "message": {"model": modello, "usage": {"input_tokens": i, "cache_read_input_tokens": c, "cache_creation_input_tokens": 0, "output_tokens": 50}}});
        let t = righe(&[assistente(10, 1000, "claude-opus"), json!({"type": "user"}), assistente(20, 171_000, "claude-opus"), json!({"type": "user"})]);
        assert_eq!(uso_contesto(&t), Some((171_020, None)));
        assert_eq!(percentuale(171_020, None), 85);
        // Un sottoagente non è il contesto della sessione.
        let t = righe(&[assistente(5, 100, "x"), json!({"type": "assistant", "isSidechain": true, "message": {"usage": {"input_tokens": 199_000}}})]);
        assert_eq!(uso_contesto(&t), Some((105, None)));
        // Dopo /compact il contesto torna vuoto.
        let t = righe(&[assistente(5, 180_000, "x"), json!({"type": "system", "subtype": "compact_boundary"})]);
        assert_eq!(uso_contesto(&t), Some((0, None)));
        // Modello a 1M: 300 000 token sono il 30%.
        let t = righe(&[assistente(0, 300_000, "claude-sonnet[1m]")]);
        assert_eq!(uso_contesto(&t), Some((300_000, Some(CONTESTO_CLAUDE_ESTESO))));
        assert_eq!(percentuale(300_000, None), 30);
        // Righe rotte e senza uso: si ignorano.
        assert_eq!(uso_contesto("non json\n{\"type\":\"user\"}"), None);
    }

    #[test]
    fn contesto_da_codex() {
        let t = righe(&[json!({"type": "event_msg", "payload": {"type": "token_count", "info": {"last_token_usage": {"input_tokens": 230_000, "output_tokens": 1000, "total_tokens": 231_000}, "model_context_window": 272_000}}})]);
        let (u, f) = uso_contesto(&t).unwrap();
        assert_eq!((u, f), (231_000, Some(272_000)));
        assert_eq!(percentuale(u, f), 84);
        assert_eq!(uso_contesto(&righe(&[json!({"type": "event_msg", "payload": {"type": "token_count", "info": null}})])), None);
    }

    #[test]
    fn contesto_alto_dalla_trascrizione() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        let scrivi = |usati: u64| std::fs::write(&p, format!("{}\n", json!({"type": "assistant", "message": {"usage": {"input_tokens": usati}}}))).unwrap();
        scrivi(100_000);
        let mut a = Allarmi::default();
        let t0 = Instant::now();
        a.hook(1, &json!({"hook_event_name": "Stop", "transcript_path": p}), t0);
        assert_eq!(a.passo(1, t0, false, S, true), (None, vec![]));
        scrivi(180_000);
        // Letta al più ogni 15 s.
        assert_eq!(a.passo(1, t0 + Duration::from_secs(5), false, S, true).0, None);
        let (m, fatti) = a.passo(1, t0 + LETTURA_OGNI, false, S, true);
        assert_eq!(m, Some((Some(90), None)));
        assert!(fatti[0].contains("contesto al 90%"), "{fatti:?}");
        // Avvisato una volta sola.
        assert_eq!(a.passo(1, t0 + 2 * LETTURA_OGNI, false, S, true), (None, vec![]));
        // Dopo la compattazione l'avviso sparisce.
        scrivi(20_000);
        assert_eq!(a.passo(1, t0 + 3 * LETTURA_OGNI, false, S, true).0, Some((None, None)));
        // Modelli locali: non si misura.
        let mut b = Allarmi::default();
        scrivi(190_000);
        b.hook(2, &json!({"transcript_path": p}), t0);
        assert_eq!(b.passo(2, t0, false, S, false), (None, vec![]));
        // Percorsi relativi o non .jsonl: ignorati.
        b.hook(3, &json!({"transcript_path": "rel/t.jsonl"}), t0);
        b.hook(4, &json!({"transcript_path": "/etc/passwd"}), t0);
        assert_eq!(b.passo(3, t0, false, S, true).0, None);
        assert_eq!(b.passo(4, t0, false, S, true).0, None);
    }

    #[test]
    fn bloccata_dopo_dieci_minuti_senza_progressi() {
        let mut a = Allarmi::default();
        let t0 = Instant::now();
        let min = |m: u64| t0 + Duration::from_secs(m * 60);
        assert_eq!(a.passo(1, t0, true, S, true), (None, vec![]));
        assert_eq!(a.passo(1, min(9), true, S, true).0, None);
        let (m, fatti) = a.passo(1, min(10), true, S, true);
        assert_eq!(m, Some((None, Some(10))));
        assert!(fatti[0].contains("10 minuti"), "{fatti:?}");
        // Resta bloccata senza nuovi eventi né avvisi.
        assert_eq!(a.passo(1, min(12), true, S, true), (None, vec![]));
        // Un evento degli hook è un progresso.
        a.hook(1, &json!({"hook_event_name": "PostToolUse"}), min(13));
        assert_eq!(a.passo(1, min(13), true, S, true).0, Some((None, None)));
        // Ferma ad aspettare l'utente non è bloccata, per quanto duri.
        assert_eq!(a.passo(1, min(60), false, S, true), (None, vec![]));
        assert_eq!(a.passo(1, min(65), true, S, true), (None, vec![]));
        assert_eq!(a.passo(1, min(75), true, S, true).0, Some((None, Some(15))));
    }

    #[test]
    fn soglie_dalle_impostazioni() {
        // I predefiniti sono quelli di sempre: 85% e 10 minuti.
        assert_eq!(Soglie::default(), S);
        // Valori fuori misura tornano nei limiti.
        assert_eq!(soglie(10, 0), (50, Duration::from_secs(60)));
        assert_eq!(soglie(255, 10_000), (99, Duration::from_secs(240 * 60)));
        assert_eq!(soglie(70, 3), (70, Duration::from_secs(3 * 60)));

        // Contesto: con la soglia al 70% il 75% avvisa, con quella di serie no.
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        std::fs::write(&p, format!("{}\n", json!({"type": "assistant", "message": {"usage": {"input_tokens": 150_000}}}))).unwrap();
        let t0 = Instant::now();
        let mut di_serie = Allarmi::default();
        di_serie.hook(1, &json!({"transcript_path": p}), t0);
        assert_eq!(di_serie.passo(1, t0, false, S, true), (None, vec![]));
        let mut bassa = Allarmi::default();
        bassa.hook(1, &json!({"transcript_path": p}), t0);
        let (m, fatti) = bassa.passo(1, t0, false, Soglie { contesto_pct: 70, ..S }, true);
        assert_eq!(m, Some((Some(75), None)));
        assert!(fatti[0].contains("contesto al 75%"), "{fatti:?}");

        // Bloccata: con 3 minuti scatta prima dei 10 di serie.
        let tre = Soglie { bloccata: Duration::from_secs(3 * 60), ..S };
        let mut a = Allarmi::default();
        assert_eq!(a.passo(1, t0, true, tre, true), (None, vec![]));
        assert_eq!(a.passo(1, t0 + Duration::from_secs(2 * 60), true, tre, true).0, None);
        let (m, fatti) = a.passo(1, t0 + Duration::from_secs(3 * 60), true, tre, true);
        assert_eq!(m, Some((None, Some(3))));
        assert!(fatti[0].contains("3 minuti"), "{fatti:?}");
    }
}
