//! Diario di Jarvis CCode: righe con ora e filo in `~/Library/Logs/jarvis-ccode/<nome>.log`, per capire che
//! cosa è successo quando qualcosa va storto. Il dettaglio («debug») è acceso finché Jarvis CCode è in
//! prova; `REGIA_DEBUG=0` lo spegne. Nel diario non vanno mai tasti, testo delle sessioni o
//! segreti: solo che cosa è successo, a quale sessione, quanto.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Oltre questa misura il diario passa a `.1` e ne comincia uno nuovo.
const MISURA_MAX: u64 = 10 * 1024 * 1024;

static DEBUG: AtomicBool = AtomicBool::new(true);
static FILE: Mutex<Option<Diario>> = Mutex::new(None);

struct Diario {
    percorso: PathBuf,
    f: File,
    scritti: u64,
}

/// La cartella dei diari: `REGIA_DIARI`, altrimenti `~/Library/Logs/jarvis-ccode`.
pub fn cartella() -> PathBuf {
    if let Some(d) = std::env::var_os("REGIA_DIARI") {
        return PathBuf::from(d);
    }
    let casa = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    casa.join("Library/Logs/jarvis-ccode")
}

/// Apre il diario `nome` (finestra, custode, regia). Senza cartella scrivibile il diario tace.
pub fn avvia(nome: &str) {
    avvia_in(&cartella(), nome, std::env::var("REGIA_DEBUG").map(|v| v != "0").unwrap_or(true));
}

pub fn avvia_in(cartella: &Path, nome: &str, debug: bool) {
    DEBUG.store(debug, Ordering::Release);
    let _ = std::fs::create_dir_all(cartella);
    let percorso = cartella.join(format!("{nome}.log"));
    if let Some(d) = apri(&percorso) {
        *FILE.lock().unwrap_or_else(|e| e.into_inner()) = Some(d);
    }
    scrivi(
        "INFO",
        &format!("--- {nome} {} avviato (pid {}, debug {}) ---", env!("CARGO_PKG_VERSION"), std::process::id(), if debug { "acceso" } else { "spento" }),
    );
    // Un panico finisce nel diario prima di chiudere il programma.
    let prima = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        // Un panico mentre il diario è preso non deve bloccarsi su di lui.
        if let Ok(mut g) = FILE.try_lock()
            && let Some(d) = g.as_mut()
        {
            let dove = p.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
            let _ = writeln!(d.f, "{} PANICO [{dove}] {}", ora(), p.payload_as_str().unwrap_or("?"));
        }
        prima(p);
    }));
}

fn apri(percorso: &Path) -> Option<Diario> {
    let f = OpenOptions::new().create(true).append(true).open(percorso).ok()?;
    let scritti = f.metadata().map(|m| m.len()).unwrap_or(0);
    // Il diario può parlare di cartelle e progetti: solo per chi usa il Mac.
    let _ = std::fs::set_permissions(percorso, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    Some(Diario { percorso: percorso.to_path_buf(), f, scritti })
}

pub fn debug_acceso() -> bool {
    DEBUG.load(Ordering::Acquire)
}

/// Scrive una riga; con il diario chiuso va sull'errore standard.
pub fn scrivi(livello: &str, testo: &str) {
    let filo = std::thread::current();
    let nome = filo.name().map(str::to_string).unwrap_or_else(|| format!("{:?}", filo.id()).replace("ThreadId", "filo"));
    let riga = format!("{} {livello:<6} [{nome}] {testo}\n", ora());
    let mut g = FILE.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_mut() {
        Some(d) => {
            if d.scritti + riga.len() as u64 > MISURA_MAX {
                let vecchio = d.percorso.with_extension("log.1");
                match std::fs::rename(&d.percorso, &vecchio).ok().and_then(|_| apri(&d.percorso)) {
                    Some(nuovo) => *d = nuovo,
                    // Rotazione non riuscita: il diario tace invece di crescere senza fine.
                    None => {
                        *g = None;
                        return;
                    }
                }
            }
            if d.f.write_all(riga.as_bytes()).is_ok() {
                d.scritti += riga.len() as u64;
            }
        }
        None => {
            drop(g);
            eprint!("{riga}");
        }
    }
}

/// Ora UTC con i millesimi: `2026-12-19T14:25:03.123Z`.
pub fn ora() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let s = d.as_secs();
    let (giorni, resto) = (s / 86_400, s % 86_400);
    let (a, m, g) = data_da_giorni(giorni as i64);
    format!("{a:04}-{m:02}-{g:02}T{:02}:{:02}:{:02}.{:03}Z", resto / 3600, resto % 3600 / 60, resto % 60, d.subsec_millis())
}

/// Giorni dal 1970 → anno, mese, giorno (algoritmo di Howard Hinnant).
fn data_da_giorni(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let g = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, g)
}

/// Un fatto importante: sempre nel diario.
#[macro_export]
macro_rules! nota {
    ($($t:tt)*) => { $crate::diario::scrivi("INFO", &format!($($t)*)) };
}

/// Un errore: sempre nel diario.
#[macro_export]
macro_rules! guaio {
    ($($t:tt)*) => { $crate::diario::scrivi("ERRORE", &format!($($t)*)) };
}

/// Il dettaglio: solo con il debug acceso (il testo non si compone nemmeno, altrimenti).
#[macro_export]
macro_rules! traccia {
    ($($t:tt)*) => { if $crate::diario::debug_acceso() { $crate::diario::scrivi("DEBUG", &format!($($t)*)) } };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_giuste() {
        assert_eq!(data_da_giorni(0), (1970, 1, 1));
        assert_eq!(data_da_giorni(19_723), (2024, 1, 1));
        assert_eq!(data_da_giorni(20_806), (2026, 12, 19));
        assert_eq!(data_da_giorni(11_016), (2000, 2, 29));
    }

    /// Un solo test per tutto il diario: il file è globale al processo.
    #[test]
    fn scrive_ruota_e_tace_il_dettaglio() {
        let d = tempfile::tempdir().unwrap();
        avvia_in(d.path(), "prova", false);
        crate::traccia!("minuzia {}", 1);
        crate::nota!("fatto {}", 2);
        crate::guaio!("rotto");
        let t = std::fs::read_to_string(d.path().join("prova.log")).unwrap();
        assert!(t.contains("prova") && t.contains("INFO") && t.contains("fatto 2") && t.contains("ERRORE") && !t.contains("minuzia"), "{t}");
        let modo = std::fs::metadata(d.path().join("prova.log")).unwrap();
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&modo.permissions()) & 0o777, 0o600);
        DEBUG.store(true, Ordering::Release);
        crate::traccia!("minuzia {}", 3);
        assert!(std::fs::read_to_string(d.path().join("prova.log")).unwrap().contains("minuzia 3"));
        // Rotazione: oltre la misura massima il vecchio passa a `.1`.
        FILE.lock().unwrap().as_mut().unwrap().scritti = MISURA_MAX;
        crate::nota!("dopo la rotazione");
        assert!(d.path().join("prova.log.1").is_file());
        let nuovo = std::fs::read_to_string(d.path().join("prova.log")).unwrap();
        assert!(nuovo.contains("dopo la rotazione") && !nuovo.contains("fatto 2"));
    }
}

/// Messaggi che passano a raffica (fotogrammi, misure, tasti): fuori dal diario, scartati prima
/// di qualunque lavoro.
pub fn frequente_evento(e: &crate::Evento) -> bool {
    use crate::Evento::*;
    matches!(e, Righe { .. } | Misure { .. } | Risorse { .. } | Stato { .. })
}

pub fn frequente_richiesta(r: &crate::Richiesta) -> bool {
    use crate::Richiesta::*;
    matches!(r, Tasti { .. } | Dimensione { .. } | Schermo { .. } | Scorri { .. } | Incolla { .. })
}

/// Il riassunto di un evento, solo col debug acceso e se non è frequente.
pub fn evento(e: &crate::Evento) -> Option<String> {
    (debug_acceso() && !frequente_evento(e)).then(|| in_breve(e)).flatten()
}

pub fn richiesta(r: &crate::Richiesta) -> Option<String> {
    (debug_acceso() && !frequente_richiesta(r)).then(|| in_breve(r)).flatten()
}

/// Il messaggio in una riga per il diario: il tipo e l'id della sessione, mai il contenuto.
/// `None` per quelli che passano a raffica.
pub fn in_breve<T: serde::Serialize>(m: &T) -> Option<String> {
    let v = serde_json::to_value(m).ok()?;
    let tipo = v.get("op").or_else(|| v.get("ev")).and_then(|t| t.as_str())?.to_string();
    let numero = |k: &str| v.get(k).or_else(|| v.get("info").and_then(|i| i.get(k))).and_then(|x| x.as_u64());
    let mut t = tipo;
    for k in ["id", "revisione", "proposta", "domanda", "richiesta", "mockup", "discussione"] {
        if let Some(n) = numero(k) {
            t.push_str(&format!(" {k}={n}"));
        }
    }
    Some(t)
}

#[cfg(test)]
mod breve {
    use crate::{Evento, Richiesta};

    #[test]
    fn solo_tipo_e_numeri() {
        assert_eq!(super::in_breve(&Richiesta::Chiudi { id: 4 }).as_deref(), Some("chiudi id=4"));
        assert_eq!(super::richiesta(&Richiesta::Tasti { id: 4, b64: "cGFzc3dvcmQ=".into() }), None);
        let e = Evento::Errore { messaggio: "la password è hunter2".into() };
        assert_eq!(super::in_breve(&e).as_deref(), Some("errore"));
        // I frequenti si scartano prima di ogni lavoro.
        assert!(!super::frequente_evento(&Evento::Fatto));
        assert!(super::frequente_richiesta(&Richiesta::Tasti { id: 1, b64: String::new() }));
        assert!(!super::frequente_richiesta(&Richiesta::Chiudi { id: 1 }));
    }
}
