//! regia-custode [--dati CARTELLA] [--comando-prova COMANDO]
//!
//! Tiene vive le sessioni di Regia. Senza `--comando-prova` le sessioni sono `claude`.

use custode::{Comando, Config, Custode, dati_predefiniti};
use std::path::PathBuf;

fn main() {
    // Avviato da dentro Claude Code, non deve passare alle sessioni i segni della sessione madre.
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        // SAFETY: all'avvio, prima di creare thread.
        unsafe { std::env::remove_var(k) };
    }
    let mut dati = dati_predefiniti();
    let mut comando = Comando::Claude;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--dati", Some(v)) => dati = PathBuf::from(v),
            ("--comando-prova", Some(v)) => comando = Comando::Shell(v),
            _ => {
                eprintln!("uso: regia-custode [--dati CARTELLA] [--comando-prova COMANDO]");
                std::process::exit(2);
            }
        }
    }
    let regia = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("regia")))
        .unwrap_or_else(|| PathBuf::from("regia"));
    match Custode::avvia(Config { dati: dati.clone(), comando, regia }) {
        Ok(_c) => {
            eprintln!("custode in ascolto in {}", dati.display());
            loop {
                std::thread::park();
            }
        }
        Err(e) => {
            eprintln!("regia-custode: {e}");
            std::process::exit(1);
        }
    }
}
