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

struct Prova {
    custode: std::process::Child,
    _dir: tempfile::TempDir,
    dati: std::path::PathBuf,
    socket: BufReader<std::os::unix::net::UnixStream>,
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = self.custode.kill();
        let _ = self.custode.wait();
    }
}

impl Prova {
    fn nuova() -> Self {
        let d = tempfile::tempdir().unwrap();
        let dati = d.path().join("dati");
        let custode = Command::new(env!("CARGO_BIN_EXE_regia-custode"))
            .env("HOME", d.path())
            .env("REGIA_DIARI", d.path().join("diari"))
            .env("REGIA_DATI", &dati)
            .env("REGIA_IMPOSTAZIONI", d.path().join("impostazioni.json"))
            .arg("--dati").arg(&dati)
            .arg("--comando-prova").arg("echo $$ $REGIA_SEGRETO > avvio; exec cat")
            .spawn().unwrap();
        let fine = Instant::now() + Duration::from_secs(5);
        while !dati.join("custode.sock").exists() && Instant::now() < fine {
            std::thread::sleep(Duration::from_millis(20));
        }
        let s = protocollo::comandi::collega(&dati).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        let mut p = Self { custode, _dir: d, dati, socket: BufReader::new(s) };
        p.manda(Richiesta::Iscriviti);
        p.ricevi(|e| matches!(e, Evento::Sessioni { .. }));
        p
    }

    fn manda(&mut self, r: Richiesta) {
        writeln!(self.socket.get_mut(), "{}", serde_json::to_string(&r).unwrap()).unwrap();
    }

    fn ricevi(&mut self, ok: impl Fn(&Evento) -> bool) -> Evento {
        let fine = Instant::now() + Duration::from_secs(10);
        loop {
            let riga = leggi_riga(&mut self.socket).unwrap().expect("connessione chiusa prima dell'evento");
            let e: Evento = serde_json::from_str(&riga).unwrap();
            if ok(&e) {
                return e;
            }
            assert!(Instant::now() < fine && !matches!(e, Evento::Errore { .. }), "{e:?}");
        }
    }

    fn apri(&mut self, nome: &str, evento: &str) -> (u64, i32, String) {
        let cartella = self.dati.join(nome);
        std::fs::create_dir(&cartella).unwrap();
        self.manda(Richiesta::Apri { cartella: cartella.clone() });
        let Evento::Aperta { info } = self.ricevi(|e| matches!(e, Evento::Aperta { .. })) else { unreachable!() };
        let fine = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(t) = std::fs::read_to_string(cartella.join("avvio"))
                && let Some((pid, segreto)) = t.trim().split_once(' ')
            {
                self.hook(info.id, segreto, evento);
                return (info.id, pid.parse().unwrap(), segreto.into());
            }
            assert!(Instant::now() < fine);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn hook(&mut self, id: u64, segreto: &str, nome: &str) {
        // Come in una sessione reale, la risposta all'hook non deve consumare
        // gli aggiornamenti di avanzamento destinati alla finestra.
        let mut h = std::os::unix::net::UnixStream::connect(self.dati.join("segnali.sock")).unwrap();
        h.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let richiesta = Richiesta::Segnale {
            id, segreto: segreto.into(),
            evento: serde_json::json!({"hook_event_name": nome, "prompt": "finisci il lavoro"}),
        };
        writeln!(h, "{}", serde_json::to_string(&richiesta).unwrap()).unwrap();
        let risposta = leggi_riga(&mut BufReader::new(h)).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Evento>(&risposta).unwrap(), Evento::Fatto);
    }

    fn attendi_uscita(&mut self) -> custode::stato_file::StatoFile {
        let fine = Instant::now() + Duration::from_secs(10);
        while self.custode.try_wait().unwrap().is_none() {
            assert!(Instant::now() < fine, "il custode non si è spento");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(self.custode.wait().unwrap().success());
        assert!(!self.dati.join("custode.sock").exists());
        custode::stato_file::StatoFile::carica(&self.dati.join("stato.json"))
    }
}

#[test]
fn ibernazione_chiude_le_ferme_aspetta_le_altre_e_forza_solo_le_rimaste() {
    let mut p = Prova::nuova();
    let (a, pa, _) = p.apri("a", "SessionStart");
    let (b, pb, sb) = p.apri("b", "UserPromptSubmit");
    let (c, pc, _) = p.apri("c", "UserPromptSubmit");
    p.manda(Richiesta::Incolla { id: a, testo: "Un caffè\nper due".into(), prompt: None });
    p.manda(Richiesta::Iberna { subito: false });
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 2 }));
    let fine = Instant::now() + Duration::from_secs(2);
    while vivo(pa) && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!vivo(pa) && vivo(pb) && vivo(pc));
    p.hook(b, &sb, "Stop");
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 1 }));
    p.manda(Richiesta::Iberna { subito: true });
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 0 }));
    let stato = p.attendi_uscita();
    assert!(!vivo(pb) && !vivo(pc));
    assert_eq!(stato.sessioni.len(), 3);
    assert_eq!(stato.interrotte, [c].into());
    assert_eq!(stato.schede[&b].ultimo_prompt, "finisci il lavoro");
    assert_eq!(stato.bozze[&a], "Un caffè\nper due");
}

#[test]
fn ibernazione_invio_in_volo_e_session_end_non_sono_una_fine_turno() {
    use base64::Engine as _;
    let mut p = Prova::nuova();
    let (a, _, sa) = p.apri("uno", "SessionStart");
    let (b, _, sb) = p.apri("due", "UserPromptSubmit");
    p.manda(Richiesta::Tasti { id: a, b64: base64::engine::general_purpose::STANDARD.encode("Nuovo lavoro\r"), prompt: None });
    p.manda(Richiesta::Iberna { subito: false });
    let prima = p.ricevi(|e| matches!(e, Evento::Ibernazione { .. }));
    assert_eq!(prima, Evento::Ibernazione { restano: 2 });
    p.hook(a, &sa, "UserPromptSubmit");
    p.hook(b, &sb, "SessionEnd");
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 1 }));
    p.manda(Richiesta::Iberna { subito: true });
    let stato = p.attendi_uscita();
    assert_eq!(stato.interrotte, [a, b].into());
}

#[test]
fn ibernazione_errore_di_scrittura_lascia_viva_la_sessione() {
    let mut p = Prova::nuova();
    let (_, pid, _) = p.apri("uno", "SessionStart");
    let file = p.dati.join("stato.json");
    std::fs::rename(&file, p.dati.join("backup.json")).unwrap();
    std::fs::create_dir(&file).unwrap();
    p.manda(Richiesta::Iberna { subito: true });
    p.ricevi(|e| matches!(e, Evento::IbernazioneFallita { .. }));
    assert!(vivo(pid));
    std::fs::remove_dir(&file).unwrap();
    p.manda(Richiesta::Iberna { subito: true });
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 0 }));
    assert_eq!(p.attendi_uscita().sessioni.len(), 1);
}

#[test]
fn ibernazione_sigterm_salva_prima_di_attendere_e_riconosce_stop() {
    let mut p = Prova::nuova();
    let (a, _, sa) = p.apri("uno", "UserPromptSubmit");
    let (b, _, _) = p.apri("due", "UserPromptSubmit");
    // SAFETY: solo il custode figlio di questa prova.
    assert_eq!(unsafe { libc::kill(p.custode.id() as i32, libc::SIGTERM) }, 0);
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 2 }));
    let prima = custode::stato_file::StatoFile::carica(&p.dati.join("stato.json"));
    assert_eq!(prima.interrotte, [a, b].into());
    p.hook(a, &sa, "Stop");
    p.ricevi(|e| matches!(e, Evento::Ibernazione { restano: 1 }));
    let stato = p.attendi_uscita();
    assert_eq!(stato.interrotte, [b].into());
    assert_eq!(stato.sessioni.len(), 2);
}
