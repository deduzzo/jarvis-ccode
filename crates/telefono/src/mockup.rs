//! I mockup sul telefono: un piccolo server HTTP su `127.0.0.1` per la vista web dell'app. Ogni
//! pagina chiesta diventa uno stream iroh verso il ponte, che la prende solo dalla variante
//! approvata sul Mac. Le altre app del telefono possono raggiungere `127.0.0.1`: senza il
//! biscotto casuale dato alla prima visita (`/__jc/<gettone>`) il server risponde 403.

use iroh::endpoint::Connection;
use protocollo::asincrono::LettoreRighe;
use protocollo::telefono::{ChiestaMockup, MOCKUP_CORPO_MAX, MOCKUP_RIGA_MAX, TestaMockup};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// La connessione attuale con il Mac (vuota se scollegati): la tiene aggiornata il cliente.
pub type Slot = Arc<Mutex<Option<Connection>>>;

/// L'intestazione HTTP più lunga accettata dalla vista web.
const TESTA_MAX: usize = 16 * 1024;
const ATTESA: Duration = Duration::from_secs(30);
const BISCOTTO: &str = "jc";

fn blocca<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Chiede una pagina al ponte su uno stream nuovo.
pub async fn chiedi(conn: &Connection, c: &ChiestaMockup) -> Result<(TestaMockup, Vec<u8>), String> {
    let (mut send, recv) = conn.open_bi().await.map_err(|_| "collegamento con il Mac perso".to_string())?;
    let mut j = serde_json::to_string(c).map_err(|e| e.to_string())?;
    j.push('\n');
    send.write_all(j.as_bytes()).await.map_err(|_| "collegamento con il Mac perso".to_string())?;
    let _ = send.finish();
    let mut l = LettoreRighe::nuovo(recv, MOCKUP_RIGA_MAX);
    let riga = l.riga().await.map_err(|e| e.to_string())?.ok_or("il Mac non ha risposto")?;
    let t: TestaMockup = serde_json::from_str(&riga).map_err(|_| "risposta del Mac incomprensibile".to_string())?;
    if t.lunghezza > MOCKUP_CORPO_MAX {
        return Err("pagina troppo grande".into());
    }
    let mut corpo = vec![0u8; t.lunghezza as usize];
    l.flusso().read_exact(&mut corpo).await.map_err(|_| "pagina interrotta".to_string())?;
    Ok((t, corpo))
}

/// Il server di una variante aperta nella vista web; si ferma quando si chiude.
pub struct ServerMockup {
    pub porta: u16,
    pub gettone: String,
    compito: tokio::task::JoinHandle<()>,
}

impl Drop for ServerMockup {
    fn drop(&mut self) {
        self.compito.abort();
    }
}

fn gettone_nuovo() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("generatore casuale del sistema");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Confronto che non si ferma al primo byte diverso.
fn uguali(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Il valore del biscotto `jc` nelle intestazioni, se c'è.
fn biscotto(testa: &str) -> Option<&str> {
    testa.lines().filter_map(|l| l.split_once(':')).filter(|(k, _)| k.trim().eq_ignore_ascii_case("cookie")).flat_map(|(_, v)| v.split(';')).find_map(|c| {
        let (k, v) = c.trim().split_once('=')?;
        (k == BISCOTTO).then_some(v)
    })
}

impl ServerMockup {
    /// Ascolta su una porta qualsiasi di `127.0.0.1` per la variante `variante` del mockup `mockup`.
    pub async fn avvia(slot: Slot, mockup: u64, variante: u32) -> Result<ServerMockup, String> {
        let l = TcpListener::bind("127.0.0.1:0").await.map_err(|e| format!("server dei mockup: {e}"))?;
        let porta = l.local_addr().map_err(|e| e.to_string())?.port();
        let gettone = gettone_nuovo();
        let g = gettone.clone();
        let compito = tokio::spawn(async move {
            while let Ok((s, da)) = l.accept().await {
                // Solo dal telefono stesso (l'indirizzo d'ascolto lo garantisce già).
                if !da.ip().is_loopback() {
                    continue;
                }
                tokio::spawn(servi(s, slot.clone(), mockup, variante, g.clone()));
            }
        });
        Ok(ServerMockup { porta, gettone, compito })
    }

    /// L'indirizzo da aprire nella vista web: dà il biscotto e porta all'inizio della variante.
    pub fn indirizzo(&self) -> String {
        format!("http://127.0.0.1:{}/__jc/{}", self.porta, self.gettone)
    }
}

async fn rispondi(s: &mut TcpStream, stato: u16, intestazioni: &[(&str, String)], corpo: &[u8]) {
    let motivo = match stato {
        200 => "OK",
        302 => "Found",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Risposta",
    };
    let mut t = format!("HTTP/1.1 {stato} {motivo}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self' 'unsafe-inline' 'unsafe-eval' data: blob:; connect-src 'self'; form-action 'self'\r\n", corpo.len());
    for (k, v) in intestazioni {
        // Mai a capo dentro un'intestazione.
        if !v.contains(['\r', '\n']) {
            t.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    t.push_str("\r\n");
    let _ = s.write_all(t.as_bytes()).await;
    let _ = s.write_all(corpo).await;
    let _ = s.shutdown().await;
}

/// Una richiesta della vista web (una per connessione).
async fn servi(mut s: TcpStream, slot: Slot, mockup: u64, variante: u32, gettone: String) {
    let mut b = Vec::new();
    let letta = tokio::time::timeout(ATTESA, async {
        let mut pezzo = [0u8; 2048];
        while !b.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = s.read(&mut pezzo).await.ok()?;
            if n == 0 || b.len() + n > TESTA_MAX {
                return None;
            }
            b.extend_from_slice(&pezzo[..n]);
        }
        Some(())
    })
    .await;
    if !matches!(letta, Ok(Some(()))) {
        return;
    }
    let testa = String::from_utf8_lossy(&b).into_owned();
    let mut prima = testa.lines().next().unwrap_or_default().split(' ');
    let (metodo, bersaglio) = (prima.next().unwrap_or_default(), prima.next().unwrap_or_default());
    if metodo != "GET" {
        return rispondi(&mut s, 405, &[], b"solo GET").await;
    }
    let entrata = format!("/__jc/{gettone}");
    let percorso = if uguali(bersaglio, &entrata) {
        String::new()
    } else if biscotto(&testa).is_some_and(|v| uguali(v, &gettone)) {
        bersaglio.to_string()
    } else {
        return rispondi(&mut s, 403, &[], b"vietato").await;
    };
    let conn = blocca(&slot).clone();
    let Some(conn) = conn else { return rispondi(&mut s, 502, &[("Content-Type", "text/plain; charset=utf-8".into())], "Non collegato al Mac".as_bytes()).await };
    match tokio::time::timeout(ATTESA, chiedi(&conn, &ChiestaMockup { mockup, variante, percorso: percorso.clone() })).await {
        Ok(Ok((t, corpo))) => {
            let mut intestazioni = Vec::new();
            if !t.tipo.is_empty() {
                intestazioni.push(("Content-Type", t.tipo.clone()));
            }
            if let Some(p) = t.posizione.as_ref().filter(|p| p.starts_with('/') && !p.starts_with("//")) {
                intestazioni.push(("Location", p.clone()));
            }
            if percorso.is_empty() {
                intestazioni.push(("Set-Cookie", format!("{BISCOTTO}={gettone}; Path=/; HttpOnly; SameSite=Strict")));
            }
            rispondi(&mut s, t.stato, &intestazioni, &corpo).await;
        }
        Ok(Err(e)) => rispondi(&mut s, 502, &[("Content-Type", "text/plain; charset=utf-8".into())], e.as_bytes()).await,
        Err(_) => rispondi(&mut s, 504, &[], b"il Mac non risponde").await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biscotto_letto() {
        let t = "GET / HTTP/1.1\r\nHost: x\r\nCookie: a=1; jc=abc; b=2\r\n\r\n";
        assert_eq!(biscotto(t), Some("abc"));
        assert_eq!(biscotto("GET / HTTP/1.1\r\nCookie: xjc=abc\r\n\r\n"), None);
        assert_eq!(biscotto("GET / HTTP/1.1\r\n\r\n"), None);
    }

    async fn chiedi_http(porta: u16, richiesta: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", porta)).await.unwrap();
        s.write_all(richiesta.as_bytes()).await.unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).await.unwrap();
        r
    }

    #[tokio::test]
    async fn senza_biscotto_vietato() {
        let slot: Slot = Arc::default();
        let srv = ServerMockup::avvia(slot, 1, 0).await.unwrap();
        let r = chiedi_http(srv.porta, "GET /pagina HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").await;
        assert!(r.starts_with("HTTP/1.1 403"), "{r}");
        assert!(r.contains("connect-src 'self'"), "la pagina non parla con altri server: {r}");
        let r = chiedi_http(srv.porta, "GET /pagina HTTP/1.1\r\nCookie: jc=sbagliato\r\n\r\n").await;
        assert!(r.starts_with("HTTP/1.1 403"), "{r}");
        let r = chiedi_http(srv.porta, &format!("POST /pagina HTTP/1.1\r\nCookie: jc={}\r\n\r\n", srv.gettone)).await;
        assert!(r.starts_with("HTTP/1.1 405"), "{r}");
        // Con il biscotto giusto ma senza Mac: lo dice.
        let r = chiedi_http(srv.porta, &format!("GET /pagina HTTP/1.1\r\nCookie: jc={}\r\n\r\n", srv.gettone)).await;
        assert!(r.starts_with("HTTP/1.1 502") && r.contains("Non collegato"), "{r}");
        assert!(srv.indirizzo().contains(&srv.gettone));
    }
}
