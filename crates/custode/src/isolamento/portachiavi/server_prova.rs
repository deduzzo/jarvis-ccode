//! HTTP su loopback con risposte in ordine. Le richieste restano solo in memoria.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(super) struct Richiesta {
    pub(super) metodo: String,
    pub(super) percorso: String,
    pub(super) autorizzazione: Option<String>,
    pub(super) corpo: String,
}

fn leggi(connessione: &TcpStream) -> io::Result<Richiesta> {
    let mut dati = BufReader::new(connessione).take(64 * 1024);
    let mut righe = dati.by_ref().lines();
    let prima = righe.next().ok_or(io::ErrorKind::UnexpectedEof)??;
    let mut parti = prima.split_whitespace();
    let metodo = parti.next().ok_or(io::ErrorKind::InvalidData)?.to_owned();
    let percorso = parti.next().ok_or(io::ErrorKind::InvalidData)?.to_owned();
    let mut autorizzazione = None;
    let mut lunghezza = 0;
    for riga in righe {
        let riga = riga?;
        if riga.is_empty() {
            break;
        }
        let (nome, valore) = riga.split_once(':').ok_or(io::ErrorKind::InvalidData)?;
        if nome.eq_ignore_ascii_case("authorization") {
            autorizzazione = Some(valore.trim().to_owned());
        } else if nome.eq_ignore_ascii_case("content-length") {
            lunghezza = valore.trim().parse().map_err(|_| io::ErrorKind::InvalidData)?;
        }
    }
    let mut corpo = String::new();
    if dati.take(lunghezza).read_to_string(&mut corpo)? as u64 != lunghezza {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Richiesta { metodo, percorso, autorizzazione, corpo })
}

pub(super) struct Server {
    indirizzo: SocketAddr,
    aperto: mpsc::Sender<()>,
    filo: JoinHandle<Vec<Richiesta>>,
}

impl Server {
    pub(super) fn avvia(risposte: Vec<(u16, String)>) -> Self {
        let ascolto = TcpListener::bind("127.0.0.1:0").unwrap();
        let indirizzo = ascolto.local_addr().unwrap();
        ascolto.set_nonblocking(true).unwrap();
        let (aperto, fine) = mpsc::channel();
        let filo = thread::spawn(move || {
            let mut viste = Vec::new();
            let mut risposte = risposte.into_iter();
            loop {
                let mut c = match ascolto.accept() {
                    Ok((c, _)) => c,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        if fine.recv_timeout(Duration::from_millis(2)) == Err(RecvTimeoutError::Timeout) {
                            continue;
                        }
                        break;
                    }
                    Err(_) => panic!("Errore di ascolto sul server di prova"),
                };
                c.set_nonblocking(false).unwrap();
                c.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                c.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
                viste.push(leggi(&c).unwrap());
                let (stato, corpo) = risposte.next().unwrap_or((500, String::new()));
                let posizione = if (300..400).contains(&stato) { "Location: /deviazione\r\n" } else { "" };
                let _ = write!(
                    c,
                    "HTTP/1.1 {stato} Prova\r\n{posizione}Content-Type: application/json\r\n\
                    Content-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
                    corpo.len()
                );
            }
            viste
        });
        Self { indirizzo, aperto, filo }
    }

    pub(super) fn url(&self, percorso: &str) -> String {
        format!("http://{}{percorso}", self.indirizzo)
    }

    pub(super) fn richieste(self) -> Vec<Richiesta> {
        drop(self.aperto);
        self.filo.join().unwrap()
    }
}
