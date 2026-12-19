//! Collegamento con il custode: lettura e scrittura in thread propri, mai sul thread
//! dell'interfaccia. Se il custode non c'è lo avvia; se cade, si ricollega ogni secondo.

use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use protocollo::{Evento, Richiesta, leggi_riga};

/// Ciò che arriva all'interfaccia.
#[derive(Debug)]
pub enum Arrivo {
    Collegato,
    Scollegato,
    Evento(Evento),
}

pub struct Collegamento {
    tx: mpsc::Sender<Richiesta>,
}

impl Collegamento {
    /// Manda una richiesta senza aspettare: la scrive il thread del collegamento.
    pub fn manda(&self, r: Richiesta) {
        let _ = self.tx.send(r);
    }

    pub fn avvia(dati: PathBuf) -> (Collegamento, UnboundedReceiver<Arrivo>) {
        let (tx, rx) = mpsc::channel::<Richiesta>();
        let (arrivi, uscita) = unbounded();
        thread::spawn(move || ciclo(dati, rx, arrivi));
        (Collegamento { tx }, uscita)
    }
}

/// Avvia `regia-custode`, che sta accanto a questo eseguibile, in un gruppo di processi suo:
/// sopravvive alla finestra.
fn avvia_custode(dati: &std::path::Path) {
    use std::os::unix::process::CommandExt;
    let Some(cartella) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
    let log = std::fs::OpenOptions::new().create(true).append(true).open(dati.join("custode.log"));
    let mut c = std::process::Command::new(cartella.join("regia-custode"));
    c.arg("--dati").arg(dati).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).process_group(0);
    if let Ok(f) = log {
        c.stderr(f);
    }
    match c.spawn() {
        Ok(_) => eprintln!("custode avviato"),
        Err(e) => eprintln!("custode non avviato: {e}"),
    }
}

fn ciclo(dati: PathBuf, rx: mpsc::Receiver<Richiesta>, arrivi: UnboundedSender<Arrivo>) {
    let socket = dati.join("custode.sock");
    let mut tentativi = 0u32;
    loop {
        let flusso = match UnixStream::connect(&socket) {
            Ok(f) => f,
            Err(_) => {
                if tentativi == 0 {
                    let _ = std::fs::create_dir_all(&dati);
                    avvia_custode(&dati);
                }
                tentativi += 1;
                thread::sleep(Duration::from_millis(if tentativi < 10 { 200 } else { 1000 }));
                // Le richieste fatte mentre si è scollegati non hanno più senso: si scartano.
                while rx.try_recv().is_ok() {}
                continue;
            }
        };
        tentativi = 1;
        let Ok(lettura) = flusso.try_clone() else { continue };
        if arrivi.unbounded_send(Arrivo::Collegato).is_err() {
            return;
        }
        // Lettore: eventi verso l'interfaccia finché il socket vive.
        let a = arrivi.clone();
        let lettore = thread::spawn(move || {
            let mut r = BufReader::new(lettura);
            while let Ok(Some(riga)) = leggi_riga(&mut r) {
                match serde_json::from_str::<Evento>(&riga) {
                    Ok(e) => {
                        if a.unbounded_send(Arrivo::Evento(e)).is_err() {
                            return;
                        }
                    }
                    Err(e) => eprintln!("evento non valido: {e}"),
                }
            }
        });
        // Scrittore: richieste dall'interfaccia, finché il lettore è vivo.
        let mut w = flusso;
        let _ = w.set_write_timeout(Some(Duration::from_secs(2)));
        loop {
            if lettore.is_finished() {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(r) => {
                    let mut j = serde_json::to_string(&r).expect("richiesta serializzabile");
                    j.push('\n');
                    if w.write_all(j.as_bytes()).is_err() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
        let _ = w.shutdown(std::net::Shutdown::Both);
        let _ = lettore.join();
        if arrivi.unbounded_send(Arrivo::Scollegato).is_err() {
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
}
