//! regia-custode [--dati CARTELLA] [--comando-prova COMANDO]
//!
//! Tiene vive le sessioni di Jarvis CCode. Senza `--comando-prova` le sessioni sono `claude`.

use custode::{Comando, Config, Custode, dati_predefiniti};
use std::path::PathBuf;

fn main() {
    // Avviato da dentro Claude Code, non deve passare alle sessioni i segni della sessione madre.
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        // SAFETY: all'avvio, prima di creare thread.
        unsafe { std::env::remove_var(k) };
    }
    protocollo::nome::migra_se_serve();
    protocollo::diario::avvia("custode");
    let mut dati = dati_predefiniti();
    let mut comando = Comando::Claude;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--dati", Some(v)) => dati = PathBuf::from(v),
            ("--comando-prova", Some(v)) => comando = Comando::Shell(v),
            // Un programma che riceve gli argomenti di `claude` (impostazioni, MCP, istruzioni).
            ("--programma-prova", Some(v)) => comando = Comando::Programma(PathBuf::from(v)),
            _ => {
                eprintln!("uso: regia-custode [--dati CARTELLA] [--comando-prova COMANDO | --programma-prova PROGRAMMA]");
                std::process::exit(2);
            }
        }
    }
    let regia = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("regia")))
        .unwrap_or_else(|| PathBuf::from("regia"));
    // I segnali di arresto si bloccano prima di creare i thread (che ereditano la maschera) e si
    // aspettano qui: così l'arresto passa sempre da `ferma`, che chiude le sessioni.
    // SAFETY: maschera dei segnali del processo, impostata prima di qualunque altro thread.
    let insieme = unsafe {
        let mut i: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut i);
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut i, s);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &i, std::ptr::null_mut());
        i
    };
    match Custode::avvia(Config { dati: dati.clone(), comando, regia, conversazioni: custode::conversazioni_predefinite(), docker: custode::docker_predefinito(), rec: custode::rec_predefinito(), brew: custode::brew_predefinito(), sox_necessario: custode::SOX_NECESSARIO, revisori: custode::revisioni::Revisori::trova(), tempi: Default::default(), radici: custode::radici_predefinite(), libera: Default::default() }) {
        Ok(c) => {
            protocollo::nota!("custode in ascolto in {}", dati.display());
            let mut segnale = 0;
            // SAFETY: attesa di uno dei segnali bloccati sopra.
            unsafe { libc::sigwait(&insieme, &mut segnale) };
            protocollo::nota!("arresto (segnale {segnale}): chiudo le sessioni");
            c.ferma();
        }
        Err(e) => {
            protocollo::guaio!("regia-custode: {e}");
            std::process::exit(1);
        }
    }
}
