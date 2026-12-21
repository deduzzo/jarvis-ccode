//! regia-custode [--dati CARTELLA] [--comando-prova COMANDO]
//!
//! Tiene vive le sessioni di Jarvis CCode. Senza `--comando-prova` le sessioni sono `claude`.

use custode::{Comando, Config, Custode, dati_predefiniti};
use std::path::PathBuf;

fn main() {
    // Dopo la shell di login su Unix o nel ripiego di ConPTY su Windows,
    // ricrea l'ambiente senza mettere chiavi negli argomenti.
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--programma-sessione")) {
        let mut args = std::env::args_os().skip(2);
        let nome = args.next().and_then(|n| n.into_string().ok()).unwrap_or_default();
        #[cfg(unix)]
        let programma = &nome;
        // Il custode ha già risolto l'eseguibile e l'eventuale script npm.
        #[cfg(windows)]
        let programma = args.next().unwrap_or_default();
        let errore = match custode::sessione::programma_sessione(&nome, programma) {
            Ok(mut comando) => {
                comando.args(args);
                #[cfg(unix)]
                {
                    use std::os::unix::process::CommandExt;
                    comando.exec()
                }
                #[cfg(windows)]
                match comando.status() {
                    Ok(esito) => std::process::exit(esito.code().unwrap_or(1)),
                    Err(e) => e,
                }
            }
            Err(e) => e,
        };
        eprintln!("Sessione non avviata: {errore}");
        std::process::exit(1);
    }
    // Figlio della PTY su Windows. Prima dei diari e di qualunque avvio del custode,
    // esegue soltanto il programma nell'AppContainer preparato dal custode principale.
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some(sistema::gabbia::AVVIO_SESSIONE) {
        let argomenti: Vec<_> = std::env::args().skip(2).collect();
        let nome = std::env::var("REGIA_PROGRAMMA_SESSIONE").unwrap_or_default();
        match custode::sessione::ambiente_sessione(&nome).and_then(|ambiente| sistema::gabbia::esegui_sessione(&argomenti, &ambiente)) {
            Ok(codice) => std::process::exit(codice as i32),
            Err(e) => {
                eprintln!("Sessione in gabbia non avviata: {e}");
                std::process::exit(1);
            }
        }
    }
    // Avviato da dentro Claude Code, non deve passare alle sessioni i segni della sessione madre.
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        // SAFETY: all'avvio, prima di creare thread.
        unsafe { std::env::remove_var(k) };
    }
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
    #[cfg(windows)]
    let regia = regia.with_extension("exe");
    // L'arresto (segnali o eventi della console) si prepara prima di creare i thread e si
    // aspetta qui: così passa sempre da `ferma`, che chiude le sessioni.
    // Solo per le prove: argomenti in più per il ponte (per esempio un archivio in memoria).
    let mut ponte = custode::AvvioPonte::default();
    if let Ok(a) = std::env::var("REGIA_PONTE_ARGOMENTI") {
        ponte.argomenti = a.split_whitespace().map(str::to_string).collect();
    }
    let mut arresto = sistema::processi::prepara_arresto();
    // Su Windows le sessioni e i loro figli si chiudono con il custode, anche se crolla.
    if !sistema::processi::lega_i_discendenti() {
        protocollo::guaio!("regia-custode: i processi figli non sono legati al custode");
    }
    match Custode::avvia(Config { dati: dati.clone(), comando, regia, conversazioni: custode::conversazioni_predefinite(), docker: custode::docker_predefinito(), rec: custode::rec_predefinito(), brew: custode::brew_predefinito(), sox_necessario: custode::SOX_NECESSARIO, revisori: custode::revisioni::Revisori::trova(), tempi: Default::default(), radici: custode::radici_predefinite(), libera: Default::default(), ponte }) {
        Ok(c) => {
            protocollo::nota!("custode in ascolto in {}", dati.display());
            let segnale = arresto.aspetta();
            protocollo::nota!("arresto (segnale {segnale}): chiudo le sessioni");
            c.ferma();
        }
        Err(e) => {
            protocollo::guaio!("regia-custode: {e}");
            std::process::exit(1);
        }
    }
}
