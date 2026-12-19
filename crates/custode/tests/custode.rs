//! Prove del custode con shell al posto di Claude.

use custode::{Comando, Config, Custode};
use protocollo::{Evento, Richiesta, Sintesi, leggi_riga};
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

struct Cliente {
    scrivi: UnixStream,
    leggi: BufReader<UnixStream>,
}

impl Cliente {
    fn nuovo(dati: &Path) -> Cliente {
        let s = UnixStream::connect(dati.join("custode.sock")).expect("connessione");
        s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) }
    }
    fn manda(&mut self, r: &Richiesta) {
        let mut j = serde_json::to_string(r).unwrap();
        j.push('\n');
        self.scrivi.write_all(j.as_bytes()).unwrap();
    }
    /// Il primo evento che soddisfa `f` entro `tempo`.
    fn aspetta(&mut self, tempo: Duration, f: impl Fn(&Evento) -> bool) -> Option<Evento> {
        let fine = Instant::now() + tempo;
        while Instant::now() < fine {
            match leggi_riga(&mut self.leggi) {
                Ok(Some(riga)) => {
                    let e: Evento = serde_json::from_str(&riga).expect("evento valido");
                    if f(&e) {
                        return Some(e);
                    }
                }
                Ok(None) => return None,
                Err(_) => {}
            }
        }
        None
    }
}

const S: Duration = Duration::from_secs(5);

fn avvia(dati: &Path, cmd: &str) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell(cmd.into()),
        regia: "/usr/bin/true".into(),
    })
    .expect("avvio")
}

fn apri(c: &mut Cliente, cartella: &Path) -> u64 {
    c.manda(&Richiesta::Apri { cartella: cartella.to_path_buf() });
    match c.aspetta(S, |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. })) {
        Some(Evento::Aperta { info }) => info.id,
        altro => panic!("apertura: {altro:?}"),
    }
}

fn testo(e: &Evento) -> String {
    match e {
        Evento::Righe { linee, .. } => linee.iter().map(|(_, l)| l.t.as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

fn tasti(c: &mut Cliente, id: u64, s: &str) {
    use base64::Engine as _;
    c.manda(&Richiesta::Tasti { id, b64: base64::engine::general_purpose::STANDARD.encode(s) });
}

#[test]
fn apri_scrivi_leggi() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    tasti(&mut c, id, "ciao\r");
    assert!(c.aspetta(S, |e| testo(e).contains("ciao")).is_some());
    cu.ferma();
}

#[test]
fn aperta_e_uscita_a_tutti() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut a = Cliente::nuovo(d.path());
    let mut b = Cliente::nuovo(d.path());
    a.manda(&Richiesta::Iscriviti);
    b.manda(&Richiesta::Iscriviti);
    assert!(b.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })).is_some());
    let id = apri(&mut a, d.path());
    assert!(b.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == id)).is_some());
    a.manda(&Richiesta::Chiudi { id });
    assert!(a.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    assert!(b.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    cu.ferma();
}

#[test]
fn cliente_lento_disconnesso() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "yes regia-riempie-lo-schermo | head -c 20000000; cat");
    let mut veloce = Cliente::nuovo(d.path());
    veloce.manda(&Richiesta::Iscriviti);
    let id = apri(&mut veloce, d.path());
    veloce.manda(&Richiesta::Schermo { id });
    let mut lento = Cliente::nuovo(d.path());
    lento.manda(&Richiesta::Iscriviti);
    lento.manda(&Richiesta::Schermo { id });
    // Il lento non legge per 4 s; il veloce continua a ricevere.
    let fine = Instant::now() + Duration::from_secs(4);
    let mut ricevuti = 0;
    while Instant::now() < fine {
        if veloce.aspetta(Duration::from_millis(100), |e| matches!(e, Evento::Righe { .. })).is_some() {
            ricevuti += 1;
        }
    }
    assert!(ricevuti > 10, "il veloce ha ricevuto {ricevuti} schermi");
    // Ora il lento legge: trova la fine del flusso (il custode l'ha chiuso), non dati infiniti.
    // Su macOS impostare il timeout su un socket già chiuso dall altra parte dà EINVAL.
    let _ = lento.leggi.get_ref().set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = vec![0u8; 1 << 16];
    let mut chiuso = false;
    let fine = Instant::now() + Duration::from_secs(10);
    while Instant::now() < fine {
        match lento.leggi.read(&mut buf) {
            Ok(0) => {
                chiuso = true;
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    assert!(chiuso, "il custode non ha chiuso il cliente lento");
    cu.ferma();
}

#[test]
fn segnale_con_segreto() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO ID=$REGIA_SESSIONE; cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| testo(e).contains("SEGRETO=") && testo(e).contains(&format!("ID={id}"))).expect("segreto a schermo");
    let t = testo(&e);
    let segreto: String = t.split("SEGRETO=").nth(1).unwrap().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    assert_eq!(segreto.len(), 32);

    let mut h = Cliente::nuovo(d.path());
    let ev = serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    h.manda(&Richiesta::Segnale { id, segreto: "0".repeat(32), evento: ev.clone() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    h.manda(&Richiesta::Segnale { id: id + 99, segreto: segreto.clone(), evento: ev.clone() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    assert!(c.aspetta(Duration::from_millis(500), |e| matches!(e, Evento::Stato { .. })).is_none());

    h.manda(&Richiesta::Segnale { id, segreto, evento: ev });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    assert!(c.aspetta(S, |e| matches!(e, Evento::Stato { id: x, sintesi: Sintesi::AspettaTe } if *x == id)).is_some());
    cu.ferma();
}

#[test]
fn righe_solo_cambiate() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Dimensione { id, cols: 40, righe: 20 });
    c.manda(&Richiesta::Schermo { id });
    let primo = c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, righe: 20, .. })).expect("schermo completo");
    if let Evento::Righe { linee, .. } = primo {
        assert_eq!(linee.len(), 20);
    }
    std::thread::sleep(Duration::from_millis(300));
    tasti(&mut c, id, "x");
    let e = c.aspetta(S, |e| testo(e).contains('x')).expect("cambiamento");
    match e {
        Evento::Righe { completo, linee, .. } => {
            assert!(!completo);
            assert!(linee.len() <= 2, "{} linee", linee.len());
        }
        _ => unreachable!(),
    }
    cu.ferma();
}

#[test]
fn impostazioni_per_sessione() {
    let globali = std::env::var_os("HOME").map(|h| Path::new(&h).join(".claude/settings.json"));
    let prima = globali.as_ref().and_then(|g| std::fs::metadata(g).ok()).and_then(|m| m.modified().ok());
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    let id = apri(&mut c, d.path());
    let f = d.path().join(format!("sessioni/{id}/impostazioni.json"));
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    for ev in [
        "SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure",
        "PermissionRequest", "Stop", "StopFailure", "SessionEnd",
    ] {
        let cmd = v["hooks"][ev][0]["hooks"][0]["command"].as_str().unwrap_or_default();
        assert!(cmd.ends_with(" segnale"), "{ev}: {cmd}");
    }
    assert!(!v.to_string().contains("decision"));
    cu.ferma();
    let dopo = globali.as_ref().and_then(|g| std::fs::metadata(g).ok()).and_then(|m| m.modified().ok());
    assert_eq!(prima, dopo);
}

#[test]
fn socket_privato_e_istanza_unica() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("Regia");
    let cu = avvia(&dati, "cat");
    let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(modo(&dati), 0o700);
    assert_eq!(modo(&dati.join("custode.sock")), 0o600);
    let secondo = Custode::avvia(Config { dati: dati.clone(), comando: Comando::Shell("cat".into()), regia: "/usr/bin/true".into() });
    assert!(secondo.err().unwrap().to_string().contains("già in esecuzione"));
    // Il primo risponde ancora.
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Elenco);
    assert!(c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })).is_some());
    cu.ferma();
}
