//! Una coda di righe limitata in byte, non in numero di messaggi: mille righe corte e una riga
//! da 4 MiB non pesano uguale. Chi manda non aspetta mai: se la coda è piena lo sa subito e
//! decide (il ponte chiude il telefono che non tiene il passo).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

/// Byte in coda al più, per verso e per telefono.
pub const CODA_BYTE: usize = 8 * 1024 * 1024;

/// La coda è piena (o chi riceve non c'è più).
#[derive(Debug, PartialEq, Eq)]
pub struct Piena;

struct Interno {
    righe: Mutex<(VecDeque<String>, usize)>,
    limite: usize,
    mittenti: AtomicUsize,
    ricevente_vivo: std::sync::atomic::AtomicBool,
    avviso: Notify,
}

pub struct Mittente(Arc<Interno>);
pub struct Ricevente(Arc<Interno>);

pub fn coda(limite: usize) -> (Mittente, Ricevente) {
    let i = Arc::new(Interno {
        righe: Mutex::new((VecDeque::new(), 0)),
        limite,
        mittenti: AtomicUsize::new(1),
        ricevente_vivo: std::sync::atomic::AtomicBool::new(true),
        avviso: Notify::new(),
    });
    (Mittente(i.clone()), Ricevente(i))
}

impl Mittente {
    /// Mette la riga in coda senza aspettare. Una riga sola più grande del limite passa se la
    /// coda è vuota: il limite ferma chi resta indietro, non le righe grandi.
    pub fn manda(&self, riga: String) -> Result<(), Piena> {
        if !self.0.ricevente_vivo.load(Ordering::Acquire) {
            return Err(Piena);
        }
        let mut g = self.0.righe.lock().unwrap_or_else(|e| e.into_inner());
        if !g.0.is_empty() && g.1 + riga.len() > self.0.limite {
            return Err(Piena);
        }
        g.1 += riga.len();
        g.0.push_back(riga);
        drop(g);
        self.0.avviso.notify_one();
        Ok(())
    }
}

impl Clone for Mittente {
    fn clone(&self) -> Self {
        self.0.mittenti.fetch_add(1, Ordering::AcqRel);
        Mittente(self.0.clone())
    }
}

impl Drop for Mittente {
    fn drop(&mut self) {
        if self.0.mittenti.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.0.avviso.notify_one();
        }
    }
}

impl Ricevente {
    /// La riga successiva; `None` quando la coda è vuota e non ci sono più mittenti. Si può
    /// interrompere in `select!` senza perdere righe.
    pub async fn ricevi(&mut self) -> Option<String> {
        loop {
            let atteso = self.0.avviso.notified();
            {
                let mut g = self.0.righe.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(r) = g.0.pop_front() {
                    g.1 -= r.len();
                    return Some(r);
                }
            }
            if self.0.mittenti.load(Ordering::Acquire) == 0 {
                return None;
            }
            atteso.await;
        }
    }
}

impl Drop for Ricevente {
    fn drop(&mut self) {
        self.0.ricevente_vivo.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: usize) -> String {
        "x".repeat(n)
    }

    #[tokio::test]
    async fn limite_in_byte() {
        let (tx, mut rx) = coda(25);
        assert_eq!(tx.manda(r(10)), Ok(()));
        assert_eq!(tx.manda(r(10)), Ok(()));
        assert_eq!(tx.manda(r(10)), Err(Piena));
        assert_eq!(rx.ricevi().await.as_deref(), Some(r(10).as_str()));
        assert_eq!(tx.manda(r(10)), Ok(()));
    }

    #[tokio::test]
    async fn riga_grande_passa_a_coda_vuota() {
        let (tx, mut rx) = coda(5);
        assert_eq!(tx.manda(r(50)), Ok(()));
        assert_eq!(tx.manda(r(1)), Err(Piena));
        assert_eq!(rx.ricevi().await.map(|s| s.len()), Some(50));
    }

    #[tokio::test]
    async fn fine_quando_i_mittenti_spariscono() {
        let (tx, mut rx) = coda(100);
        let tx2 = tx.clone();
        tx.manda(r(1)).unwrap();
        drop(tx);
        let attesa = tokio::spawn(async move {
            let mut v = Vec::new();
            while let Some(x) = rx.ricevi().await {
                v.push(x);
            }
            v
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        tx2.manda(r(2)).unwrap();
        drop(tx2);
        let v = tokio::time::timeout(std::time::Duration::from_secs(2), attesa).await.unwrap().unwrap();
        assert_eq!(v, vec![r(1), r(2)]);
    }

    #[tokio::test]
    async fn ricevente_andato() {
        let (tx, rx) = coda(100);
        drop(rx);
        assert_eq!(tx.manda(r(1)), Err(Piena));
    }
}
