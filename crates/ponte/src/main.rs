//! jarvis-ponte --dati CARTELLA [--relay nessuno|pubblico|URL]
//!              [--portachiavi-di-sviluppo | --archivio-di-prova [--push-su-file CARTELLA]]
//!              [--ritardo-notifiche SECONDI]
//!              abbina | servi | custodito | dispositivi | revoca CHIAVE
//!
//! Il ponte fra il telefono e il custode. Nell'uso reale lo avvia il custode, dentro l'app
//! firmata, con `custodito`: comandi da stdin e notizie su stdout. Gli altri comandi servono
//! alle prove da terminale.
//!
//! Codici d'uscita: 2 per un errore di avvio, 3 se il portachiavi non si apre (manca il diritto
//! del gruppo di accesso: serve l'app firmata).

use ponte::archivio::{Archivio, Memoria};
use ponte::ponte::{Opzioni, Ponte, Relay};
use protocollo::telefono::INVITO_VALIDITA;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const USO: &str = "uso: jarvis-ponte --dati CARTELLA [--relay nessuno|pubblico|URL] [--portachiavi-di-sviluppo | --archivio-di-prova [--push-su-file CARTELLA]] [--ritardo-notifiche SECONDI] abbina | servi | custodito | dispositivi | revoca CHIAVE";

#[derive(PartialEq)]
enum Dove {
    ProtezioneDati,
    Sviluppo,
    Prova,
}

fn esci(m: &str) -> ! {
    esci_con(m, 2)
}

fn esci_con(m: &str, codice: i32) -> ! {
    protocollo::guaio!("{m}");
    eprintln!("{m}");
    std::process::exit(codice)
}

fn nome_del_mac() -> String {
    std::process::Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Mac".into())
}

fn archivio(dove: &Dove) -> Arc<dyn Archivio> {
    match dove {
        Dove::Prova => {
            eprintln!("Archivio di prova in memoria: l'abbinamento vale finché il ponte resta acceso.");
            Arc::new(Memoria::default())
        }
        #[cfg(target_os = "macos")]
        Dove::Sviluppo => {
            eprintln!("ATTENZIONE: portachiavi di sviluppo. Chiave ed elenco ricreati a ogni avvio.");
            match ponte::archivio::Portachiavi::di_sviluppo(ponte::archivio::Portachiavi::SERVIZIO) {
                Ok(p) => Arc::new(p),
                Err(e) => esci(&format!("jarvis-ponte: {e}")),
            }
        }
        #[cfg(target_os = "macos")]
        Dove::ProtezioneDati => match ponte::archivio::Portachiavi::protezione_dati() {
            Ok(p) => Arc::new(p),
            Err(e) => esci_con(&format!("jarvis-ponte non parte: {e}"), 3),
        },
        #[cfg(not(target_os = "macos"))]
        _ => esci("jarvis-ponte: su questo sistema c'è solo --archivio-di-prova"),
    }
}

/// Aspetta Ctrl-C (Windows, dove non ci sono segnali Unix).
#[cfg(not(unix))]
async fn fine() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Aspetta SIGTERM o SIGINT.
#[cfg(unix)]
async fn fine() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("segnale");
    let mut int = signal(SignalKind::interrupt()).expect("segnale");
    tokio::select! {
        _ = term.recv() => {},
        _ = int.recv() => {},
    }
}

fn qr_nel_terminale(testo: &str) -> String {
    match qrcode::QrCode::new(testo.as_bytes()) {
        Ok(q) => q.render::<qrcode::render::unicode::Dense1x2>().quiet_zone(true).build(),
        Err(e) => format!("(QR non disponibile: {e})"),
    }
}

#[tokio::main]
async fn main() {
    protocollo::diario::avvia("ponte");
    let mut dati: Option<PathBuf> = None;
    let mut relay = Relay::Pubblico;
    let mut dove = Dove::ProtezioneDati;
    let mut resto = Vec::new();
    let mut su_file: Option<PathBuf> = None;
    let mut ritardo = ponte::ponte::RITARDO_NOTIFICHE;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--dati" => dati = args.next().map(PathBuf::from),
            "--relay" => {
                relay = match args.next().as_deref() {
                    Some("nessuno") => Relay::Nessuno,
                    Some("pubblico") => Relay::Pubblico,
                    Some(u) => Relay::Proprio(u.to_string()),
                    None => esci(USO),
                }
            }
            "--portachiavi-di-sviluppo" => dove = Dove::Sviluppo,
            "--archivio-di-prova" => dove = Dove::Prova,
            "--push-su-file" => su_file = Some(args.next().map(PathBuf::from).unwrap_or_else(|| esci(USO))),
            "--ritardo-notifiche" => {
                ritardo = Duration::from_secs(args.next().and_then(|s| s.parse().ok()).unwrap_or_else(|| esci(USO)));
            }
            _ => resto.push(a),
        }
    }
    let Some(dati) = dati else { esci(USO) };
    // Le notifiche su file sono solo per la prova completa, mai con il portachiavi vero.
    let invio: Arc<dyn ponte::postino::Invio> = match su_file {
        Some(d) if dove == Dove::Prova => Arc::new(ponte::postino::PostinoSuFile::nuovo(d)),
        Some(_) => esci("--push-su-file vale solo con --archivio-di-prova"),
        None => match ponte::postino::Postino::nuovo() {
            Ok(p) => Arc::new(p),
            Err(e) => esci(&format!("jarvis-ponte: {e}")),
        },
    };
    match resto.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["dispositivi"] => {
            for d in archivio(&dove).dispositivi() {
                println!("{}  {}  {:?}  abbinato {}", d.chiave, d.nome, d.livello, d.abbinato);
            }
        }
        ["revoca", chiave] => match archivio(&dove).revoca(chiave) {
            Ok(true) => println!("Revocato. Se un ponte è acceso in un altro processo, riavvialo per chiudere le connessioni già aperte."),
            Ok(false) => println!("Nessun dispositivo con questa chiave."),
            Err(e) => esci(&e),
        },
        ["custodito"] => {
            let o = Opzioni { dati, relay, nome_mac: nome_del_mac(), intervallo: Duration::from_millis(100), validita_invito: INVITO_VALIDITA, coda_byte: ponte::coda::CODA_BYTE, porta: None, ritardo_notifiche: ritardo, invio: invio.clone() };
            let p = match Ponte::avvia(o, archivio(&dove)).await {
                Ok(p) => p,
                Err(e) => esci(&format!("jarvis-ponte: {e}")),
            };
            // Fino alla fine del tubo, o a SIGTERM dal custode.
            tokio::select! {
                _ = ponte::ponte::custodito(p, tokio::io::stdin(), tokio::io::stdout()) => {}
                _ = fine() => {}
            }
        }
        [cmd @ ("abbina" | "servi")] => {
            let abbina = *cmd == "abbina";
            if !abbina && dove != Dove::ProtezioneDati {
                eprintln!("Nota: con questo archivio nessun dispositivo è abbinato all'avvio.");
            }
            let o = Opzioni { dati, relay, nome_mac: nome_del_mac(), intervallo: Duration::from_millis(100), validita_invito: INVITO_VALIDITA, coda_byte: ponte::coda::CODA_BYTE, porta: None, ritardo_notifiche: ritardo, invio: invio.clone() };
            let mut p = match Ponte::avvia(o, archivio(&dove)).await {
                Ok(p) => p,
                Err(e) => esci(&format!("jarvis-ponte: {e}")),
            };
            let mut conferme = p.conferme().expect("conferme");
            // Gli esiti degli abbinamenti si leggono e si mostrano (la coda non deve crescere).
            let mut avvisi = p.avvisi().expect("avvisi");
            tokio::spawn(async move {
                while let Some(a) = avvisi.recv().await {
                    if let ponte::ponte::Avviso::Esito { esito, .. } = a {
                        eprintln!("Abbinamento: {esito}.");
                    }
                }
            });
            if abbina {
                let qr = match p.invito().await {
                    Ok(q) => q,
                    Err(e) => esci(&format!("jarvis-ponte: {e}")),
                };
                let url = qr.in_url();
                println!("{}", qr_nel_terminale(&url));
                println!("Indirizzo di abbinamento (vale 5 minuti, una volta):\n{url}\n");
                let _ = std::io::stdout().flush();
            }
            tokio::spawn(async move {
                while let Some(d) = conferme.recv().await {
                    let domanda = format!("Abbinare «{}»? Codice {}. [s/N] ", d.nome, d.codice);
                    // La conferma è un'azione di chi sta al Mac, sul terminale.
                    let si = tokio::task::spawn_blocking(move || {
                        print!("{domanda}");
                        let _ = std::io::stdout().flush();
                        let mut r = String::new();
                        let _ = std::io::stdin().read_line(&mut r);
                        matches!(r.trim(), "s" | "S" | "si" | "sì")
                    })
                    .await
                    .unwrap_or(false);
                    println!("{}", if si { "Abbinato." } else { "Rifiutato." });
                    let _ = d.rispondi.send(si);
                }
            });
            println!("Ponte acceso. Ctrl-C per spegnerlo.");
            fine().await;
            p.ferma().await;
        }
        _ => esci(USO),
    }
}
