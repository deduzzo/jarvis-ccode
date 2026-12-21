//! Il custode fermato con un segnale chiude davvero le sue sessioni prima di uscire.
// Prove con script di shell, socket Unix e segnali: su Windows non girano.
#![cfg(unix)]

use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Write};
use std::process::Command;
use std::time::{Duration, Instant};

fn vivo(pid: i32) -> bool {
    // SAFETY: segnale 0, solo controllo di esistenza.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn sigterm_chiude_le_sessioni() {
    // Una sessione che ignora SIGHUP: senza una chiusura vera sopravvive al custode.
    controlla_arresto("trap '' HUP; echo $$ > pid; while :; do sleep 1; done", false);
}

#[test]
fn la_sessione_puo_salvare_prima_di_uscire() {
    controlla_arresto("trap 'echo ok > salvato; exit' HUP; echo $$ > pid; while :; do sleep 1; done", true);
}

fn controlla_arresto(prova: &str, deve_salvare: bool) {
    let d = tempfile::tempdir().unwrap();
    let (dati, cartella) = (d.path().join("dati"), d.path().join("progetto"));
    std::fs::create_dir_all(&cartella).unwrap();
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
    let mut s = protocollo::comandi::collega(&dati).unwrap();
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
    if deve_salvare {
        assert_eq!(std::fs::read_to_string(cartella.join("salvato")).unwrap(), "ok\n");
    }
    let _ = std::fs::remove_file(&file);
}
