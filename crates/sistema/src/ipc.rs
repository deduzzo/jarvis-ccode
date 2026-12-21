//! Il canale tra la finestra, il custode e gli hook: un socket locale con un percorso nella
//! cartella dei dati.
//!
//! | | macOS e Linux | Windows |
//! | --- | --- | --- |
//! | tipo | socket Unix (`std`) | socket `AF_UNIX` (crate `uds_windows`) |
//! | solo per l'utente | permessi `0600` | la cartella `%APPDATA%` è già dell'utente |
//! | chi c'è dall'altra parte | `LOCAL_PEERPID` / `SO_PEERCRED` | `SIO_AF_UNIX_GETPEERPID` |
//!
//! **Perché `AF_UNIX` e non una named pipe su Windows.** Windows 10 (dalla 1803) e 11 hanno i
//! socket `AF_UNIX` con la stessa semantica di macOS e Linux: un percorso nella cartella dei dati,
//! flussi che si clonano (`try_clone`) e hanno scadenze di lettura e scrittura, `shutdown`.
//! Così il custode, la finestra e `regia` usano lo stesso codice su tutti e tre i sistemi, e le
//! prove che si collegano al socket valgono ovunque. Una named pipe chiederebbe un indirizzo
//! diverso, un ciclo di accettazione diverso e la gestione dell'I/O sovrapposto per leggere e
//! scrivere insieme: un secondo protocollo da tenere allineato per sempre.

use std::io;
use std::path::Path;

/// Il protocollo e le gabbie devono concordare su quale file tenere privato.
pub const CHIAVE_COMANDI: &str = "comandi.chiave";

#[cfg(unix)]
pub use std::os::unix::net::{UnixListener as Ascolto, UnixStream as Flusso};
#[cfg(windows)]
pub use uds_windows::{UnixListener as Ascolto, UnixStream as Flusso};

/// Apre il socket `percorso` per le connessioni: toglie quello rimasto (il chiamante sa che è di
/// un processo morto) e lo lascia leggibile solo dall'utente.
pub fn ascolta(percorso: &Path) -> io::Result<Ascolto> {
    let _ = std::fs::remove_file(percorso);
    let a = Ascolto::bind(percorso)?;
    crate::file::solo_utente(percorso)?;
    Ok(a)
}

/// Si collega al socket `percorso`.
pub fn collega(percorso: &Path) -> io::Result<Flusso> {
    Flusso::connect(percorso)
}

/// PID riferito dal kernel. Su Unix si accettano solo processi dello stesso utente.
pub fn pid_compagno(f: &Flusso) -> Option<i32> {
    imp::pid_compagno(f)
}

/// L'altro capo ha chiuso la connessione? Guarda senza leggere e senza aspettare.
pub fn chiuso_dall_altra_parte(f: &Flusso) -> bool {
    imp::chiuso_dall_altra_parte(f)
}

/// Il buffer d'invio di macOS per i socket locali (`net.local.stream.sendspace`).
pub const BUFFER_INVIO_MAC: usize = 8192;

/// Porta il buffer d'invio del flusso a quello di macOS. Così un cliente che non legge resta
/// indietro e viene chiuso dopo lo stesso tempo su tutti i sistemi: con i buffer grandi di Linux
/// (circa 200 KB) minuti di piccoli eventi ci starebbero senza che la scrittura si blocchi mai.
/// Su macOS non cambia niente.
pub fn buffer_invio_come_mac(f: &Flusso) {
    imp::buffer_invio(f, BUFFER_INVIO_MAC)
}

#[cfg(unix)]
mod imp {
    use super::Flusso;
    use std::os::fd::AsRawFd;

    #[cfg(target_vendor = "apple")]
    pub fn pid_compagno(f: &Flusso) -> Option<i32> {
        let mut pid: libc::pid_t = 0;
        let mut len = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
        // SAFETY: getsockopt su un socket valido, con buffer e lunghezza corretti.
        let r = unsafe {
            libc::getsockopt(f.as_raw_fd(), libc::SOL_LOCAL, libc::LOCAL_PEERPID, (&mut pid as *mut libc::pid_t).cast(), &mut len)
        };
        if r != 0 || len as usize != std::mem::size_of_val(&pid) || pid <= 0 {
            return None;
        }
        let (mut uid, mut gid) = (0, 0);
        // SAFETY: socket valido e due variabili per le credenziali effettive.
        let stesso_utente = unsafe { libc::getpeereid(f.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == libc::geteuid() };
        stesso_utente.then_some(pid)
    }

    #[cfg(not(target_vendor = "apple"))]
    pub fn pid_compagno(f: &Flusso) -> Option<i32> {
        // SAFETY: struttura semplice riempita dal kernel, lunghezza passata esplicitamente.
        let mut c: libc::ucred = unsafe { std::mem::zeroed() };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let r = unsafe {
            libc::getsockopt(f.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut c as *mut libc::ucred).cast(), &mut len)
        };
        // SAFETY: geteuid restituisce l'utente effettivo del chiamante.
        (r == 0 && len as usize == std::mem::size_of_val(&c) && c.pid > 0 && c.uid == unsafe { libc::geteuid() }).then_some(c.pid)
    }

    #[cfg(target_vendor = "apple")]
    pub fn buffer_invio(_f: &Flusso, _byte: usize) {}

    #[cfg(not(target_vendor = "apple"))]
    pub fn buffer_invio(f: &Flusso, byte: usize) {
        let v = byte as libc::c_int;
        // SAFETY: setsockopt su un socket valido con un intero.
        unsafe {
            libc::setsockopt(
                f.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_SNDBUF,
                (&v as *const libc::c_int).cast(),
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
    }

    pub fn chiuso_dall_altra_parte(f: &Flusso) -> bool {
        let mut b = [0u8; 1];
        // SAFETY: recv in sola osservazione su un socket valido, buffer di un byte.
        let n = unsafe { libc::recv(f.as_raw_fd(), b.as_mut_ptr().cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) };
        n == 0 || (n < 0 && !matches!(std::io::Error::last_os_error().kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted))
    }
}

#[cfg(windows)]
mod imp {
    use super::Flusso;
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock as ws;

    pub fn pid_compagno(f: &Flusso) -> Option<i32> {
        let mut pid: u32 = 0;
        let mut scritti: u32 = 0;
        // SAFETY: ioctl su un socket AF_UNIX valido, buffer d'uscita di 4 byte.
        let r = unsafe {
            ws::WSAIoctl(
                f.as_raw_socket() as ws::SOCKET,
                ws::SIO_AF_UNIX_GETPEERPID,
                std::ptr::null(),
                0,
                (&mut pid as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
                &mut scritti,
                std::ptr::null_mut(),
                None,
            )
        };
        // Alcune versioni di Winsock compilano il PID ma lasciano a zero
        // il conteggio dei byte. Il valore iniziale del buffer non è un PID valido.
        if r != 0 || pid == 0 {
            return None;
        }
        i32::try_from(pid).ok()
    }

    pub fn buffer_invio(f: &Flusso, byte: usize) {
        let v = byte as i32;
        // SAFETY: setsockopt su un socket valido con un intero.
        unsafe {
            ws::setsockopt(f.as_raw_socket() as ws::SOCKET, ws::SOL_SOCKET, ws::SO_SNDBUF, (&v as *const i32).cast(), std::mem::size_of::<i32>() as i32)
        };
    }

    pub fn chiuso_dall_altra_parte(f: &Flusso) -> bool {
        let s = f.as_raw_socket() as ws::SOCKET;
        let mut p = ws::WSAPOLLFD { fd: s, events: ws::POLLRDNORM, revents: 0 };
        // SAFETY: un solo descrittore valido, attesa zero.
        let n = unsafe { ws::WSAPoll(&mut p, 1, 0) };
        if n <= 0 {
            return n < 0;
        }
        if p.revents & (ws::POLLHUP | ws::POLLERR | ws::POLLNVAL) != 0 {
            return true;
        }
        let mut b = [0u8; 1];
        // SAFETY: il socket ha dati o è chiuso: recv in sola osservazione non si blocca.
        let r = unsafe { ws::recv(s, b.as_mut_ptr(), 1, ws::MSG_PEEK) };
        r <= 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn andata_ritorno_e_chiusura() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("prova.sock");
        let a = ascolta(&p).unwrap();
        let mut c = collega(&p).unwrap();
        let (mut s, _) = a.accept().unwrap();
        c.write_all(b"ciao").unwrap();
        let mut b = [0u8; 4];
        s.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"ciao");
        assert!(!chiuso_dall_altra_parte(&s));
        assert_eq!(pid_compagno(&s), Some(std::process::id() as i32));
        drop(c);
        // La chiusura arriva subito ma non istantaneamente su tutti i sistemi.
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !chiuso_dall_altra_parte(&s) && std::time::Instant::now() < fino {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(chiuso_dall_altra_parte(&s));
    }
}
