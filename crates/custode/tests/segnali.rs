//! Il custode fermato con un segnale chiude davvero le sue sessioni prima di uscire.
// Prove con script di shell, socket Unix e segnali: su Windows non girano.
#![cfg(unix)]

use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::time::{Duration, Instant};

fn vivo(pid: i32) -> bool {
    // SAFETY: segnale 0, solo controllo di esistenza.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn sigterm_chiude_le_sessioni() {
    let d = tempfile::tempdir().unwrap();
    let (dati, cartella) = (d.path().join("dati"), d.path().join("progetto"));
    std::fs::create_dir_all(&cartella).unwrap();
    // Una sessione che ignora SIGHUP: senza una chiusura vera sopravvive al custode.
    let prova = "trap '' HUP; echo $$ > pid; while :; do sleep 1; done";
    let mut cu = Command::new(env!("CARGO_BIN_EXE_regia-custode"))
        // Il diario del custode di prova resta nella cartella della prova.
        .env("REGIA_DIARI", d.path().join("diari"))
        .arg("--dati")
        .arg(&dati)
        .arg("--comando-prova")
        .arg(prova)
        .spawn()
        .unwrap();
    let sock = dati.join("custode.sock");
    let fine = Instant::now() + Duration::from_secs(5);
    while !sock.exists() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut s = UnixStream::connect(&sock).unwrap();
    let mut j = serde_json::to_string(&Richiesta::Apri { cartella: cartella.clone() }).unwrap();
    j.push('\n');
    s.write_all(j.as_bytes()).unwrap();
    let mut l = BufReader::new(s);
    let riga = leggi_riga(&mut l).unwrap().unwrap();
    assert!(matches!(serde_json::from_str::<Evento>(&riga).unwrap(), Evento::Aperta { .. }), "{riga}");
    let file = cartella.join("pid");
    while !file.exists() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(50));
    }
    let pid: i32 = std::fs::read_to_string(&file).unwrap().trim().parse().unwrap();
    assert!(vivo(pid));
    // SAFETY: SIGTERM al custode avviato da questo test.
    unsafe { libc::kill(cu.id() as i32, libc::SIGTERM) };
    let stato = cu.wait().unwrap();
    assert!(!vivo(pid), "la sessione {pid} è sopravvissuta al custode");
    assert!(stato.success(), "{stato:?}");
    assert!(!sock.exists(), "socket rimasto");
    let _ = std::fs::remove_file(&file);
}
