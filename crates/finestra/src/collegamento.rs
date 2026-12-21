//! Collegamento con il custode: lettura e scrittura in thread propri, mai sul thread
//! dell'interfaccia. Se il custode non c'è lo avvia; se cade, si ricollega ogni secondo.

use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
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
    /// Nel banco GPUI le richieste restano in memoria, senza avviare il custode.
    #[cfg(test)]
    pub fn di_prova() -> (Self, mpsc::Receiver<Richiesta>) {
        let (tx, rx) = mpsc::channel();
        (Self { tx }, rx)
    }

    /// Manda una richiesta senza aspettare: la scrive il thread del collegamento.
    pub fn manda(&self, r: Richiesta) {
        let _ = self.tx.send(r);
    }

    pub fn avvia(dati: PathBuf) -> (Collegamento, UnboundedReceiver<Arrivo>) {
        let (tx, rx) = mpsc::channel::<Richiesta>();
        let (arrivi, uscita) = unbounded();
        // Il mockup della prova è inventato: nessuna richiesta a un custode vero.
        #[cfg(feature = "foto")]
        if std::env::var_os("REGIA_PROVA_AFFIANCA").is_some() {
            return (Collegamento { tx }, uscita);
        }
        thread::spawn(move || ciclo(dati, rx, arrivi));
        (Collegamento { tx }, uscita)
    }
}

/// Avvia `regia-custode`, che sta accanto a questo eseguibile, staccato dalla finestra:
/// sopravvive alla sua chiusura.
fn avvia_custode(dati: &std::path::Path) {
    let Some(cartella) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
    let log = std::fs::OpenOptions::new().create(true).append(true).open(dati.join("custode.log"));
    let mut c = std::process::Command::new(cartella.join(format!("regia-custode{}", std::env::consts::EXE_SUFFIX)));
    c.arg("--dati").arg(dati).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null());
    sistema::processi::staccato(&mut c);
    if let Ok(f) = log {
        c.stderr(f);
    }
    match c.spawn() {
        Ok(_) => protocollo::nota!("custode avviato"),
        Err(e) => protocollo::guaio!("custode non avviato: {e}"),
    }
}

fn ciclo(dati: PathBuf, rx: mpsc::Receiver<Richiesta>, arrivi: UnboundedSender<Arrivo>) {
    let mut tentativi = 0u32;
    loop {
        let flusso = match protocollo::comandi::collega(&dati) {
            Ok(f) => f,
            Err(_) => {
                // Si prova ad avviarlo subito e poi ogni 10 tentativi: se è caduto, riparte.
                if tentativi % 10 == 0 {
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
        // Ciò che l'interfaccia ha chiesto prima di sapere del nuovo collegamento era per il
        // vecchio: non si manda (potrebbe toccare sessioni che non sono più quelle).
        while rx.try_recv().is_ok() {}
        let Ok(lettura) = flusso.try_clone() else { continue };
        if arrivi.unbounded_send(Arrivo::Collegato).is_err() {
            return;
        }
        // Lettore: eventi verso l'interfaccia finché il socket vive.
        // Se il sistema termina il custode durante l’attesa può mancare l’ultimo evento.
        // In quel caso non riavviarlo proprio mentre la finestra si sta chiudendo.
        let iberna = Arc::new(AtomicBool::new(false));
        let in_attesa = iberna.clone();
        let a = arrivi.clone();
        let lettore = thread::spawn(move || {
            let mut r = BufReader::new(lettura);
            let mut confermata = false;
            while let Ok(Some(riga)) = leggi_riga(&mut r) {
                match serde_json::from_str::<Evento>(&riga) {
                    Ok(mut e) => {
                        match e {
                            Evento::Ibernazione { .. } => {
                                confermata = true;
                                in_attesa.store(true, Ordering::Release);
                            }
                            Evento::IbernazioneFallita { .. } => {
                                confermata = false;
                                in_attesa.store(false, Ordering::Release);
                            }
                            // Un custode di una versione precedente rifiuta il comando.
                            Evento::Errore { messaggio } if !confermata && in_attesa.swap(false, Ordering::AcqRel) => {
                                e = Evento::IbernazioneFallita { messaggio };
                            }
                            _ => {}
                        }
                        if a.unbounded_send(Arrivo::Evento(e)).is_err() {
                            return;
                        }
                    }
                    Err(e) => protocollo::guaio!("evento non valido: {e}"),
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
                    if matches!(r, Richiesta::Iberna { .. }) {
                        iberna.store(true, Ordering::Release);
                    }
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
        if arrivi.unbounded_send(Arrivo::Scollegato).is_err() || iberna.load(Ordering::Acquire) {
            return;
        }
        tentativi = 0;
        thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    fn prossimo(rx: &mut UnboundedReceiver<Arrivo>) -> Arrivo {
        let fine = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(a) = rx.try_recv() {
                return a;
            }
            assert!(std::time::Instant::now() < fine, "nessun arrivo");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn ibernazione_non_riavvia_il_custode_quando_cade_il_socket() {
        for restano in [0, 2] {
            let d = tempfile::tempdir().unwrap();
            let chiave = protocollo::comandi::rinnova(d.path()).unwrap();
            let l = sistema::ipc::ascolta(&d.path().join("custode.sock")).unwrap();
            let (_c, mut rx) = Collegamento::avvia(d.path().into());
            let (mut primo, _) = l.accept().unwrap();
            assert!(matches!(prossimo(&mut rx), Arrivo::Collegato));
            assert_eq!(leggi_riga(&mut BufReader::new(&primo)).unwrap().unwrap(), *chiave);
            writeln!(primo, r#"{{"ev":"ibernazione","restano":{restano}}}"#).unwrap();
            drop(primo);
            assert!(matches!(prossimo(&mut rx), Arrivo::Evento(_)));
            assert!(matches!(prossimo(&mut rx), Arrivo::Scollegato));
            assert!(futures::executor::block_on(futures::StreamExt::next(&mut rx)).is_none());
        }
    }

    #[test]
    fn ibernazione_rifiutata_da_un_custode_vecchio_non_blocca_la_riconnessione() {
        let d = tempfile::tempdir().unwrap();
        let chiave = protocollo::comandi::rinnova(d.path()).unwrap();
        let l = sistema::ipc::ascolta(&d.path().join("custode.sock")).unwrap();
        let (c, mut rx) = Collegamento::avvia(d.path().into());
        let (mut primo, _) = l.accept().unwrap();
        assert!(matches!(prossimo(&mut rx), Arrivo::Collegato));
        c.manda(Richiesta::Iberna { subito: false });
        let mut r = BufReader::new(&primo);
        assert_eq!(leggi_riga(&mut r).unwrap().unwrap(), *chiave);
        assert!(leggi_riga(&mut r).unwrap().unwrap().contains("iberna"));
        writeln!(primo, r#"{{"ev":"errore","messaggio":"richiesta non valida"}}"#).unwrap();
        assert!(matches!(prossimo(&mut rx), Arrivo::Evento(Evento::IbernazioneFallita { .. })));
        drop(primo);
        assert!(matches!(prossimo(&mut rx), Arrivo::Scollegato));
        assert!(matches!(prossimo(&mut rx), Arrivo::Collegato));
    }

    #[test]
    fn richieste_da_scollegati_non_ripartono() {
        let d = tempfile::tempdir().unwrap();
        let prima = protocollo::comandi::rinnova(d.path()).unwrap();
        let l = sistema::ipc::ascolta(&d.path().join("custode.sock")).unwrap();
        let (c, mut rx) = Collegamento::avvia(d.path().into());
        let (primo, _) = l.accept().unwrap();
        assert!(matches!(prossimo(&mut rx), Arrivo::Collegato));
        assert!(leggi_riga(&mut BufReader::new(&primo)).unwrap().unwrap() == *prima);
        let nuova = protocollo::comandi::rinnova(d.path()).unwrap();
        assert_ne!(prima, nuova);
        drop(primo);
        assert!(matches!(prossimo(&mut rx), Arrivo::Scollegato));
        // Scritto mentre si è scollegati: non deve arrivare al nuovo collegamento.
        c.manda(Richiesta::Chiudi { id: 1 });
        let (secondo, _) = l.accept().unwrap();
        assert!(matches!(prossimo(&mut rx), Arrivo::Collegato));
        c.manda(Richiesta::Elenco);
        let mut riga = String::new();
        let mut r = BufReader::new(secondo);
        assert!(leggi_riga(&mut r).unwrap().unwrap() == *nuova);
        r.read_line(&mut riga).unwrap();
        assert!(riga.contains("elenco"), "{riga}");
    }
}
