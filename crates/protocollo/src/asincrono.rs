//! Righe JSON su flussi asincroni (tokio), per il ponte e il telefono.

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

#[derive(Debug)]
pub enum ErroreRiga {
    /// Più lunga del massimo: chi la manda va chiuso.
    TroppoLunga,
    /// Errore del flusso, flusso finito a metà riga o testo non UTF-8.
    Flusso(String),
}

impl std::fmt::Display for ErroreRiga {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroreRiga::TroppoLunga => write!(f, "riga troppo lunga"),
            ErroreRiga::Flusso(e) => write!(f, "{e}"),
        }
    }
}

/// Legge righe con un massimo di lunghezza. Si può interrompere (per esempio in `select!`)
/// senza perdere byte: la parte già letta resta nel buffer per la chiamata successiva.
pub struct LettoreRighe<R> {
    r: BufReader<R>,
    buf: Vec<u8>,
    max: usize,
}

impl<R: AsyncRead + Unpin> LettoreRighe<R> {
    pub fn nuovo(r: R, max: usize) -> Self {
        LettoreRighe { r: BufReader::new(r), buf: Vec::new(), max }
    }

    /// Il flusso sotto, con i byte già letti e non ancora consumati (il corpo dopo una riga di
    /// intestazione). Una riga a metà si perde.
    pub fn flusso(self) -> BufReader<R> {
        self.r
    }

    /// Cambia la lunghezza massima delle righe successive.
    pub fn limite(&mut self, max: usize) {
        self.max = max;
    }

    /// La riga successiva senza il ritorno a capo; `None` a fine flusso.
    pub async fn riga(&mut self) -> Result<Option<String>, ErroreRiga> {
        loop {
            // L'unico punto di attesa: qui non si è ancora tolto nulla dal flusso.
            let disp = self.r.fill_buf().await.map_err(|e| ErroreRiga::Flusso(e.to_string()))?;
            if disp.is_empty() {
                return if self.buf.is_empty() { Ok(None) } else { Err(ErroreRiga::Flusso("flusso finito a metà riga".into())) };
            }
            match disp.iter().position(|&b| b == b'\n') {
                Some(i) => {
                    self.buf.extend_from_slice(&disp[..i]);
                    self.r.consume(i + 1);
                    let mut riga = std::mem::take(&mut self.buf);
                    if riga.last() == Some(&b'\r') {
                        riga.pop();
                    }
                    if riga.len() > self.max {
                        return Err(ErroreRiga::TroppoLunga);
                    }
                    return String::from_utf8(riga).map(Some).map_err(|e| ErroreRiga::Flusso(e.to_string()));
                }
                None => {
                    let n = disp.len();
                    self.buf.extend_from_slice(disp);
                    self.r.consume(n);
                    if self.buf.len() > self.max {
                        self.buf = Vec::new();
                        return Err(ErroreRiga::TroppoLunga);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn righe_e_fine() {
        let (mut a, b) = tokio::io::duplex(64);
        a.write_all(b"uno\ndue\r\ntre\n").await.unwrap();
        drop(a);
        let mut r = LettoreRighe::nuovo(b, 100);
        assert_eq!(r.riga().await.unwrap().as_deref(), Some("uno"));
        assert_eq!(r.riga().await.unwrap().as_deref(), Some("due"));
        assert_eq!(r.riga().await.unwrap().as_deref(), Some("tre"));
        assert_eq!(r.riga().await.unwrap(), None);
    }

    #[tokio::test]
    async fn riga_troppo_lunga() {
        let (mut a, b) = tokio::io::duplex(64);
        tokio::spawn(async move {
            let _ = a.write_all(&[b'x'; 50]).await;
            let _ = a.write_all(b"\n").await;
        });
        let mut r = LettoreRighe::nuovo(b, 10);
        assert!(matches!(r.riga().await, Err(ErroreRiga::TroppoLunga)));
    }

    #[tokio::test]
    async fn interrotta_non_perde_byte() {
        let (mut a, b) = tokio::io::duplex(64);
        let mut r = LettoreRighe::nuovo(b, 100);
        a.write_all(b"ab").await.unwrap();
        // Un altro ramo di `select!` vince: la lettura si interrompe a metà riga.
        assert!(tokio::time::timeout(std::time::Duration::from_millis(50), r.riga()).await.is_err());
        a.write_all(b"c\n").await.unwrap();
        assert_eq!(r.riga().await.unwrap().as_deref(), Some("abc"));
    }

    #[tokio::test]
    async fn fine_a_meta_riga() {
        let (mut a, b) = tokio::io::duplex(64);
        a.write_all(b"mezza").await.unwrap();
        drop(a);
        let mut r = LettoreRighe::nuovo(b, 100);
        assert!(r.riga().await.is_err());
    }
}
