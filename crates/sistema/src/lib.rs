//! Ciò che dipende dal sistema operativo, con la stessa interfaccia su macOS, Linux e Windows.
//! Il resto di Jarvis CCode passa da qui: una funzione nuova vale subito per tutti e tre.

pub mod cartelle;
pub mod file;
pub mod gabbia;
pub mod ipc;
pub mod link;
pub mod processi;
pub mod programmi;
#[cfg(unix)]
pub mod sola_lettura;
pub mod scrittura;
