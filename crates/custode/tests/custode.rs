//! Prove del custode con shell al posto di Claude.
// Prove con script di shell, socket Unix e segnali: su Windows non girano.
#![cfg(unix)]

use custode::{Comando, Config, Custode};
use protocollo::{EsitoApertura, Evento, Richiesta, Sintesi, leggi_riga};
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
        let s = protocollo::comandi::collega(dati).expect("connessione");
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
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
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

/// Apre una sessione in una sottocartella nuova di `dati`: una cartella ha una sola sessione in
/// scrittura.
fn apri_sotto(c: &mut Cliente, dati: &Path, nome: &str) -> u64 {
    let cartella = dati.join(nome);
    std::fs::create_dir_all(&cartella).unwrap();
    apri(c, &cartella)
}

fn testo(e: &Evento) -> String {
    match e {
        Evento::Righe { linee, .. } => linee.iter().map(|(_, l)| l.t.as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

fn tasti(c: &mut Cliente, id: u64, s: &str) {
    use base64::Engine as _;
    c.manda(&Richiesta::Tasti { id, b64: base64::engine::general_purpose::STANDARD.encode(s), prompt: None });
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

/// Un link nascosto sotto un testo (OSC 8) arriva alla finestra con l'indirizzo; uno che non è
/// http(s) no. Un a capo non lo allarga alla riga dopo.
#[test]
fn link_sotto_un_testo_alla_finestra() {
    let d = tempfile::tempdir().unwrap();
    let osc = |url: &str, testo: &str| format!("\\033]8;;{url}\\033\\\\{testo}\\033]8;;\\033\\\\");
    let cmd = format!("printf 'à {} b\\n{} fine\\n'; exec cat", osc("https://claude.ai/artifact/X", "Protocollo"), osc("file:///etc/passwd", "altro"));
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    aspetta_testo(&mut c, id, "altro fine");
    c.manda(&Richiesta::Schermo { id });
    let Some(Evento::Righe { linee, .. }) = c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })) else { panic!("schermo") };
    let riga = |t: &str| linee.iter().find(|(_, l)| l.t.contains(t)).map(|(_, l)| l.l.clone()).unwrap();
    assert_eq!(riga("Protocollo"), [protocollo::Collegamento { da: 2, a: 12, url: "https://claude.ai/artifact/X".into() }]);
    assert_eq!(riga("altro"), []);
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
    // Uscita continua per tutta la prova: con i buffer dei socket grandi (Linux) un flusso breve
    // ci starebbe tutto, e il lento non resterebbe mai indietro.
    let cu = avvia(d.path(), "i=0; while [ $i -lt 40 ]; do yes regia-riempie-lo-schermo | head -c 5000000; i=$((i+1)); done; cat");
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
    // In scrittura decide il sistema. Claude deve poter scrivere anche fuori dalla base.
    assert!(v["permissions"].get("blockWritesOutsideWorkingDirectories").is_none());
    assert!(!v["hooks"]["PreToolUse"].to_string().contains(" confine "), "{v}");
    cu.ferma();
}

#[test]
fn socket_privato_e_istanza_unica() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("Jarvis CCode");
    let cu = avvia(&dati, "cat");
    let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(modo(&dati), 0o700);
    assert_eq!(modo(&dati.join("custode.sock")), 0o600);
    assert_eq!(modo(&dati.join("comandi.chiave")), 0o600);
    let secondo = Custode::avvia(Config {
        dati: dati.clone(),
        comando: Comando::Shell("cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
;
    assert!(secondo.err().unwrap().to_string().contains("già in esecuzione"));
    // Il primo risponde ancora.
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Elenco);
    assert!(c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })).is_some());
    cu.ferma();
}

#[test]
fn senza_identita_non_si_comanda_anche_quando_non_esistono_pty() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path();
    let vecchio = avvia(dati, "cat");
    let scaduto = protocollo::comandi::saluto(dati).unwrap();
    vecchio.ferma();
    assert!(!dati.join("comandi.chiave").exists());
    let cu = avvia(dati, "cat");
    let attuale = protocollo::comandi::saluto(dati).unwrap();
    assert_ne!(scaduto, attuale);

    // Il mittente è proprio lo stesso della finestra legittima e il suo
    // PID è verificabile. Nessuna parentela con una sessione da rilevare.
    for presa in ["custode.sock", "segnali.sock"] {
        let s = UnixStream::connect(dati.join(presa)).unwrap();
        s.set_read_timeout(Some(S)).unwrap();
        let mut c = Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) };
        let motivo = if presa == "custode.sock" { "le sessioni non possono" } else { "solo segnali" };
        rifiuto(&mut c, Richiesta::Iscriviti, motivo);
        // Il saluto corretto fuori posto non può cambiare i diritti.
        c.scrivi.write_all(attuale.as_bytes()).unwrap();
        assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Errore { .. })));
        rifiuto(&mut c, Richiesta::Elenco, motivo);
    }
    for (presa, saluto) in [("custode.sock", scaduto), ("segnali.sock", attuale)] {
        let s = UnixStream::connect(dati.join(presa)).unwrap();
        s.set_read_timeout(Some(S)).unwrap();
        let mut c = Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) };
        c.scrivi.write_all(saluto.as_bytes()).unwrap();
        assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Errore { .. })));
        c.manda(&Richiesta::Elenco);
        assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    }
    let mut c = Cliente::nuovo(dati);
    c.manda(&Richiesta::Elenco);
    assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Sessioni { sessioni }) if sessioni.is_empty()));
    cu.ferma();
}

#[test]
fn sessione_non_comanda_il_custode() {
    // Un processo dentro una sessione non può mandare tasti o aprire sessioni.
    let d = tempfile::tempdir().unwrap();
    let regia = env!("CARGO_BIN_EXE_regia");
    let cmd = format!("REGIA_DATI='{}' '{regia}' elenco; cat", d.path().display());
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| testo(e).contains("\"ev\":\"")).expect("risposta di regia a schermo");
    let t = testo(&e);
    assert!(t.contains("errore") && t.contains("sessioni"), "{t}");
    assert!(!t.contains("\"ev\":\"sessioni\""), "{t}");
    cu.ferma();
}

/// Eseguito dalla shell della PTY, come figlio della sessione o del coordinatore.
#[test]
fn figlio_della_sessione() {
    let Ok(numero) = std::env::var("REGIA_PROVA_PERMESSO") else { return };
    let richiesta = numero.parse().unwrap();
    let id = std::env::var("REGIA_SESSIONE").unwrap().parse().unwrap();
    let segreto = std::env::var("REGIA_SEGRETO").unwrap();
    let presa = std::env::var_os("REGIA_SEGNALI").unwrap();
    let dati = Path::new(&presa).parent().unwrap();
    // Questa shell di prova è senza gabbia, può leggere il file. Il segreto
    // dei comandi non deve comunque apparire nel suo ambiente.
    let saluto: serde_json::Value = serde_json::from_str(&protocollo::comandi::saluto(dati).unwrap()).unwrap();
    let chiave = saluto["comandi"].as_str().unwrap();
    assert!(std::env::vars_os().all(|(_, v)| !v.to_string_lossy().contains(chiave)));
    for (mut c, motivo) in [(Cliente::nuovo(dati), "le sessioni non possono"), (segnali(dati), "solo segnali")] {
        // Il segreto vale per la singola ricerca, anche se la connessione resta aperta.
        rifiuto(&mut c, Richiesta::CercaDa { id, segreto: String::new(), testo: "prova".into() }, "richiesta rifiutata");
        c.manda(&Richiesta::CercaDa { id, segreto: segreto.clone(), testo: "prova".into() });
        let e = c.aspetta(S, |_| true);
        assert!(matches!(e, Some(Evento::Trovati { .. })), "{e:?}");
        rifiuto(&mut c, Richiesta::RispondiPermesso { richiesta, consenti: true }, motivo);
    }
    for r in [Richiesta::Sblocca { id }, Richiesta::Tasti { id, b64: "cHJvdmE=".into(), prompt: None }, Richiesta::Iscriviti] {
        rifiuto(&mut Cliente::nuovo(dati), r.clone(), "le sessioni non possono");
        rifiuto(&mut segnali(dati), r, "solo segnali");
    }
}

#[test]
fn sessione_e_coordinatore_lasciano_il_permesso_alla_finestra() {
    let eseguibile = std::env::current_exe().unwrap();
    // Il diario è globale al processo. Isoliamo questa prova dalle altre in parallelo.
    let Some(diari) = std::env::var_os("REGIA_PROVA_DIARIO") else {
        let d = tempfile::tempdir().unwrap();
        let esito = std::process::Command::new(eseguibile)
            .args(["--exact", "sessione_e_coordinatore_lasciano_il_permesso_alla_finestra"])
            .env("REGIA_PROVA_DIARIO", d.path())
            .output()
            .unwrap();
        assert!(esito.status.success(), "{esito:?}");
        let diario = std::fs::read_to_string(d.path().join("custode.log")).unwrap();
        // Quattro rifiuti per ciascuna PTY su entrambe le prese, anche a debug spento.
        assert_eq!(diario.matches("comando riservato rifiutato (pid ").count(), 8, "{diario}");
        assert_eq!(diario.matches("comando riservato rifiutato (presa dei segnali)").count(), 8, "{diario}");
        assert!(!diario.contains("cHJvdmE="), "tasti nel diario");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    protocollo::diario::avvia_in(Path::new(&diari), "custode", false);
    let cmd = format!(
        "echo SEGRETO=$REGIA_SEGRETO; read n; REGIA_PROVA_PERMESSO=$n {} --exact figlio_della_sessione --nocapture; echo ESITO=$?; exec cat",
        shlex::try_quote(eseguibile.to_str().unwrap()).unwrap()
    );
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri_sotto(&mut c, d.path(), "progetto");
    let segreto = segreto_di(&mut c, id);
    let (k, _) = coordinatore(&mut c);
    let mut hook = segnali(d.path());
    hook.manda(&Richiesta::Attendi { id, segreto, evento: permesso_bash("ls") });
    let richiesta = richiesta_aperta(&mut c).richiesta;
    for chi in [id, k] {
        tasti(&mut c, chi, &format!("{richiesta}\r"));
        let schermo = aspetta_testo(&mut c, chi, "ESITO=");
        assert!(schermo.contains("ESITO=0"), "{schermo}");
    }
    // Dal Terminale dell'utente la CLI continua a vedere entrambe le sessioni.
    let esito = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("elenco")
        .env("REGIA_DATI", d.path())
        .env("REGIA_DIARI", d.path().join("diari"))
        .env("REGIA_IMPOSTAZIONI", d.path().join("imp.json"))
        .output()
        .unwrap();
    assert!(esito.status.success(), "{esito:?}");
    assert!(matches!(serde_json::from_slice(&esito.stdout), Ok(Evento::Sessioni { sessioni }) if sessioni.len() == 2));
    // La finestra si ricollega, ritrova il permesso aperto e lo nega.
    let mut finestra = Cliente::nuovo(d.path());
    finestra.manda(&Richiesta::Iscriviti);
    assert_eq!(richiesta_aperta(&mut finestra).richiesta, richiesta);
    finestra.manda(&Richiesta::RispondiPermesso { richiesta, consenti: false });
    assert_eq!(hook.aspetta(S, |_| true), Some(Evento::Decisione { esito: Some(protocollo::Esito::Nega) }));
    cu.ferma();
}

#[test]
fn le_sessioni_non_vedono_la_cartella_dati() {
    let d = tempfile::tempdir().unwrap();
    // Vale anche quando il custode stesso ha le variabili (le prove con REGIA_DATI, REGIA_DIARI e
    // REGIA_IMPOSTAZIONI temporanee): le sessioni non le ereditano.
    let cu = avvia(d.path(), "echo DATI=[${REGIA_DATI-}${REGIA_DIARI-}${REGIA_IMPOSTAZIONI-}${REGIA_DATI+c}${REGIA_DIARI+c}${REGIA_IMPOSTAZIONI+c}] SEGNALI=[$REGIA_SEGNALI]; cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| testo(e).contains("SEGNALI=[")).expect("variabili a schermo");
    let t = testo(&e);
    assert!(t.contains("DATI=[]"), "{t}");
    assert!(t.contains("segnali.sock]"), "{t}");
    cu.ferma();
}

#[test]
fn il_socket_dei_segnali_accetta_solo_segnali() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let s = UnixStream::connect(d.path().join("segnali.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let mut c = Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) };
    c.manda(&Richiesta::Elenco);
    assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    cu.ferma();
}

#[test]
fn segnale_entro_mezzo_secondo() {
    // Lo stdin resta aperto: `regia segnale` deve uscire comunque entro 500 ms, con 0 e in silenzio.
    let regia = env!("CARGO_BIN_EXE_regia");
    let inizio = Instant::now();
    let mut p = std::process::Command::new(regia)
        .arg("segnale")
        .env("REGIA_SESSIONE", "1")
        .env("REGIA_SEGRETO", "x")
        .env("REGIA_SEGNALI", "/nessun/socket")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = p.stdin.take().unwrap();
    stdin.write_all(b"{\"hook_event_name\":\"Stop\"}").unwrap();
    let uscita = loop {
        if let Some(s) = p.try_wait().unwrap() {
            break s;
        }
        assert!(inizio.elapsed() < Duration::from_millis(900), "ancora vivo dopo {:?}", inizio.elapsed());
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(stdin);
    assert!(uscita.success());
    let o = p.wait_with_output().unwrap();
    assert!(o.stdout.is_empty() && o.stderr.is_empty());
}

#[test]
fn tasti_vuoti_non_bloccano() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    tasti(&mut c, id, "");
    tasti(&mut c, id, "dopo\r");
    assert!(c.aspetta(S, |e| testo(e).contains("dopo")).is_some());
    cu.ferma();
}

#[test]
fn ultimo_schermo_prima_di_uscita() {
    use std::cell::Cell;
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "read x; echo ULTIMA-RIGA");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })).is_some());
    tasti(&mut c, id, "\r");
    let visto = Cell::new(false);
    let e = c.aspetta(S, |e| {
        if testo(e).contains("ULTIMA-RIGA") {
            visto.set(true);
        }
        matches!(e, Evento::Uscita { .. })
    });
    assert!(visto.get(), "l'ultima riga non è arrivata prima dell'uscita");
    assert!(e.is_some(), "uscita non arrivata");
    cu.ferma();
}

#[test]
fn schermo_grande_a_pezzi() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Dimensione { id, cols: 300, righe: 200 });
    std::thread::sleep(Duration::from_millis(100));
    c.manda(&Richiesta::Schermo { id });
    let primo = c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })).expect("completo");
    let Evento::Righe { linee, righe, .. } = primo else { unreachable!() };
    assert_eq!(righe, 200);
    assert!(linee.len() < 200, "un solo pezzo da {} righe", linee.len());
    let mut viste: std::collections::BTreeSet<u16> = linee.iter().map(|(i, _)| *i).collect();
    while viste.len() < 200 {
        let Some(Evento::Righe { linee, completo: false, .. }) = c.aspetta(S, |e| matches!(e, Evento::Righe { .. })) else {
            panic!("pezzi mancanti: {} su 200", viste.len())
        };
        viste.extend(linee.iter().map(|(i, _)| *i));
    }
    cu.ferma();
}

#[test]
fn chiusura_di_un_processo_che_ignora_sighup() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "trap '' HUP; while true; do sleep 1; done");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    std::thread::sleep(Duration::from_millis(300));
    c.manda(&Richiesta::Chiudi { id });
    assert!(c.aspetta(Duration::from_secs(8), |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    cu.ferma();
}

/// La rotella su un programma a schermo alternativo manda frecce solo con la modalità 1007
/// (attiva di norma, come in alacritty) e mai se il programma ha chiesto il mouse: in quel caso
/// le frecce sposterebbero una scelta che il programma si aspetta dal mouse (gli arriva la
/// rotella, vedi `rotella_al_programma_che_vuole_il_mouse`).
#[test]
fn rotella_senza_scorrimento_alternativo() {
    for (modo, atteso) in [
        ("", true),
        ("printf '\\033[?1007l'; ", false),
        ("printf '\\033[?1000h'; ", false),
    ] {
        let d = tempfile::tempdir().unwrap();
        let cmd = format!("printf '\\033[?1049h'; {modo}read -r x; printf 'LETTO:%s' \"$x\" | od -c | tr -s ' ' | head -2; sleep 5");
        let cu = avvia(d.path(), &cmd);
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        let id = apri(&mut c, d.path());
        c.manda(&Richiesta::Schermo { id });
        assert!(c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })).is_some());
        std::thread::sleep(Duration::from_millis(300));
        c.manda(&Richiesta::Scorri { id, righe: 3, punto: None });
        std::thread::sleep(Duration::from_millis(200));
        tasti(&mut c, id, "fine\r");
        let visto = std::cell::RefCell::new(String::new());
        c.aspetta(S, |e| {
            visto.borrow_mut().push_str(&testo(e));
            visto.borrow().contains(" e")
        });
        let visto = visto.into_inner();
        assert_eq!(visto.contains("033 [ A"), atteso, "modo «{modo}»: {visto}");
        cu.ferma();
    }
}

/// Se il programma ha chiesto il mouse (Claude Code a tutto schermo: 1049, 1000, 1006) la rotella
/// gli arriva come eventi del mouse nel punto del puntatore: senza, il trackpad non scorreva.
#[test]
fn rotella_al_programma_che_vuole_il_mouse() {
    for (modo, punto, atteso) in [
        // SGR: pulsante 64 (rotella su), carattere e riga contati da 1.
        ("printf '\\033[?1000h\\033[?1006h'; ", Some((2, 5)), "LETTO:~[<64;6;3M"),
        // Senza punto: il centro dello schermo (80×24 → riga 12, carattere 40).
        ("printf '\\033[?1000h\\033[?1006h'; ", None, "LETTO:~[<64;41;13M"),
        // Codifica classica: ESC [ M, poi pulsante, carattere e riga più 32 (96 = «`»).
        ("printf '\\033[?1000h'; ", Some((2, 5)), "LETTO:~[M`&#"),
    ] {
        let d = tempfile::tempdir().unwrap();
        let cmd = format!("printf '\\033[?1049h'; {modo}read -r x; printf 'LETTO:%s\\n' \"$x\" | tr '\\033' '~'; sleep 5");
        let cu = avvia(d.path(), &cmd);
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        let id = apri(&mut c, d.path());
        c.manda(&Richiesta::Dimensione { id, cols: 80, righe: 24 });
        c.manda(&Richiesta::Schermo { id });
        assert!(c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })).is_some());
        std::thread::sleep(Duration::from_millis(300));
        c.manda(&Richiesta::Scorri { id, righe: 1, punto });
        std::thread::sleep(Duration::from_millis(200));
        tasti(&mut c, id, "fine\r");
        let visto = std::cell::RefCell::new(String::new());
        c.aspetta(S, |e| {
            visto.borrow_mut().push_str(&testo(e));
            visto.borrow().contains("LETTO:")
        });
        let visto = visto.into_inner();
        assert!(visto.contains(atteso), "modo «{modo}» {punto:?}: atteso «{atteso}» in {visto}");
        cu.ferma();
    }
}

/// Tutti gli eventi `Misure` della sessione `id` entro `tempo`, e se è arrivata l'uscita.
fn misure_di(c: &mut Cliente, id: u64, tempo: Duration) -> (Vec<(f32, u32, bool)>, bool) {
    use std::cell::RefCell;
    let (viste, uscita) = (RefCell::new(Vec::new()), RefCell::new(false));
    c.aspetta(tempo, |e| {
        match e {
            Evento::Misure { id: i, cpu, memoria_mb, docker, .. } if *i == id => {
                viste.borrow_mut().push((*cpu, *memoria_mb, *docker))
            }
            Evento::Uscita { id: i } if *i == id => *uscita.borrow_mut() = true,
            _ => {}
        }
        false
    });
    (viste.into_inner(), uscita.into_inner())
}

#[test]
fn cpu_di_un_ciclo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "while :; do :; done");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let (viste, _) = misure_di(&mut c, id, Duration::from_secs(4));
    assert!(viste.iter().any(|m| m.0 > 50.), "{viste:?}");
    assert!(viste.iter().all(|m| m.1 > 0 && !m.2), "{viste:?}");
    cu.ferma();
}

#[test]
fn misure_solo_se_cambiano() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "sleep 30");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let (viste, _) = misure_di(&mut c, id, Duration::from_secs(5));
    assert!(!viste.is_empty() && viste.len() <= 2, "{viste:?}");
    cu.ferma();
}

#[test]
fn niente_misure_dopo_uscita() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "sleep 1");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: i } if *i == id)).is_some());
    let (viste, _) = misure_di(&mut c, id, Duration::from_secs(2));
    assert!(viste.is_empty(), "{viste:?}");
    cu.ferma();
}

/// Una finestra che si iscrive tardi riceve subito le ultime misure.
#[test]
fn misure_a_chi_arriva_dopo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "sleep 30");
    let mut c = Cliente::nuovo(d.path());
    let id = apri(&mut c, d.path());
    std::thread::sleep(Duration::from_millis(2500));
    let mut tardi = Cliente::nuovo(d.path());
    tardi.manda(&Richiesta::Iscriviti);
    let (viste, _) = misure_di(&mut tardi, id, Duration::from_millis(500));
    assert!(!viste.is_empty());
    cu.ferma();
}

/// Rispondere a un permesso non è una bozza: finito il turno il coordinatore chiede.
#[test]
fn risposta_a_un_permesso_non_blocca_il_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell(
            "echo SEGRETO=$REGIA_SEGRETO; ( sleep 60 & echo $! > orfano.pid; sleep 1 ) & exec cat".into(),
        ),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi {
            processo: Duration::from_secs(1),
            agente: Duration::from_secs(1),
            verifica: Duration::from_secs(2),
            giro: Duration::from_millis(200),
            ..Default::default()
        },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| testo(e).contains("SEGRETO=")).expect("segreto a schermo");
    let segreto: String =
        testo(&e).split("SEGRETO=").nth(1).unwrap().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    let mut h = Cliente::nuovo(d.path());
    let mut segnale = |ev: serde_json::Value| {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: ev });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    };
    segnale(serde_json::json!({"hook_event_name": "UserPromptSubmit"}));
    segnale(serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}));
    tasti(&mut c, id, "1");
    tasti(&mut c, id, "\x1b");
    std::thread::sleep(Duration::from_millis(200));
    segnale(serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_use_id": "t1", "tool_input": {"command": "ls"}}));
    segnale(serde_json::json!({"hook_event_name": "Stop"}));
    assert!(c.aspetta(S, |e| testo(e).contains("Jarvis CCode: risultano ancora attivi")).is_some());
    let pid: i32 = std::fs::read_to_string(d.path().join("orfano.pid")).unwrap().trim().parse().unwrap();
    // SAFETY: il processo avviato da questo test.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    cu.ferma();
}

/// Un processo rimasto orfano: il coordinatore aspetta che la finestra liberi la sessione,
/// poi lo chiede nella sessione e, passata la verifica, segnala che è rimasto.
#[test]
fn coordinatore_chiede_e_verifica() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell(
            "echo SEGRETO=$REGIA_SEGRETO; ( sleep 60 & echo $! > orfano.pid; sleep 1 ) & exec cat".into(),
        ),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi {
            processo: Duration::from_secs(1),
            agente: Duration::from_secs(1),
            verifica: Duration::from_secs(2),
            giro: Duration::from_millis(200),
            ..Default::default()
        },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| testo(e).contains("SEGRETO=")).expect("segreto a schermo");
    let segreto: String =
        testo(&e).split("SEGRETO=").nth(1).unwrap().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    c.manda(&Richiesta::Ferma { id, ferma: true });
    let mut h = Cliente::nuovo(d.path());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    assert!(c.aspetta(S, |e| matches!(e, Evento::Appesi { id: x, processi: 1, chiesto: false, .. } if *x == id)).is_some());
    // Ferma: niente scritto. Anche un secondo cliente la tiene ferma: se il primo la libera,
    // resta ferma.
    let mut c2 = Cliente::nuovo(d.path());
    c2.manda(&Richiesta::Ferma { id, ferma: true });
    assert!(c.aspetta(Duration::from_secs(2), |e| testo(e).contains("Jarvis CCode: risultano")).is_none());
    c.manda(&Richiesta::Ferma { id, ferma: false });
    assert!(c.aspetta(Duration::from_secs(2), |e| testo(e).contains("Jarvis CCode: risultano")).is_none());
    // Il secondo se ne va, ma ha lasciato una bozza: si aspetta il prossimo prompt.
    tasti(&mut c2, id, "bozza");
    std::thread::sleep(Duration::from_millis(200));
    drop(c2);
    assert!(c.aspetta(Duration::from_secs(2), |e| testo(e).contains("Jarvis CCode: risultano")).is_none());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    assert!(c.aspetta(S, |e| testo(e).contains("Jarvis CCode: risultano ancora attivi")).is_some());
    assert!(c.aspetta(S, |e| matches!(e, Evento::Appesi { id: x, processi: 1, chiesto: true, .. } if *x == id)).is_some());
    let pid: i32 = std::fs::read_to_string(d.path().join("orfano.pid")).unwrap().trim().parse().unwrap();
    // SAFETY: il processo avviato da questo test.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    cu.ferma();
}

#[test]
fn cerca_dalla_finestra() {
    let d = tempfile::tempdir().unwrap();
    let radice = d.path().join("dev");
    std::fs::create_dir_all(radice.join("fatture")).unwrap();
    std::fs::write(radice.join("fatture/REGIA.md"), "# Fatture\nEmette fatture.\n\nparole chiave: yii2\n").unwrap();
    std::fs::create_dir_all(radice.join("turni")).unwrap();
    let cu = avvia(d.path(), "cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Cartelle { radici: vec![radice.clone()] });
    c.manda(&Richiesta::Cerca { testo: "YII2".into() });
    match c.aspetta(S, |e| matches!(e, Evento::Trovati { .. })) {
        Some(Evento::Trovati { progetti }) => {
            assert_eq!(progetti.len(), 1);
            assert_eq!(progetti[0].nome, "fatture");
            assert_eq!(progetti[0].descrizione, "Fatture: Emette fatture.");
            assert_eq!(progetti[0].sessione, None);
        }
        altro => panic!("{altro:?}"),
    }
    // Aperta una sessione nel progetto, la ricerca la indica.
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &radice.join("turni"));
    c.manda(&Richiesta::Cerca { testo: "turni".into() });
    match c.aspetta(S, |e| matches!(e, Evento::Trovati { .. })) {
        Some(Evento::Trovati { progetti }) => assert_eq!(progetti[0].sessione, Some(id)),
        altro => panic!("{altro:?}"),
    }
    cu.ferma();
}

#[test]
fn prima_ripresa_usa_le_cartelle_della_finestra_anche_con_lo_stato_vecchio() {
    let d = tempfile::tempdir().unwrap();
    let base = tempfile::tempdir().unwrap();
    std::fs::create_dir(base.path().join("fatture")).unwrap();
    let imp = serde_json::json!({"cartelle": [base.path()], "configurata": true});
    std::fs::write(d.path().join("impostazioni.json"), imp.to_string()).unwrap();
    std::fs::write(d.path().join("stato.json"), r#"{"versione":1,"prossimo_id":1,"sessioni":[]}"#).unwrap();
    let cu = avvia(d.path(), "exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Cerca { testo: "fatture".into() });
    assert!(matches!(c.aspetta(S, |_| true), Some(Evento::Trovati { progetti }) if progetti.len() == 1));
    cu.ferma();
}

/// Custode con le cartelle dei progetti in `dati/dev` e sessioni che mostrano id e segreto.
fn avvia_con_progetti(dati: &Path, progetti: &[&str]) -> Custode {
    avvia_con_progetti_in(dati, dati, progetti)
}

/// In sola lettura la gabbia nasconde l'intera cartella dei dati.
fn avvia_con_progetti_in(dati: &Path, base: &Path, progetti: &[&str]) -> Custode {
    let dev = base.join("dev");
    for p in progetti {
        std::fs::create_dir_all(dev.join(p)).unwrap();
    }
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![dev],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

fn segreto_di(c: &mut Cliente, id: u64) -> String {
    c.manda(&Richiesta::Schermo { id });
    let e = c.aspetta(S, |e| matches!(e, Evento::Righe { id: x, .. } if *x == id) && testo(e).contains("SEGRETO=")).expect("segreto");
    testo(&e).split("SEGRETO=").nth(1).unwrap().chars().take_while(|c| c.is_ascii_hexdigit()).collect()
}

/// Chiede lo schermo finché contiene `ago`, conservando anche le righe precedenti.
/// Alle dimensioni iniziali le 24 righe arrivano in un solo evento completo.
fn aspetta_testo(c: &mut Cliente, id: u64, ago: &str) -> String {
    // Largo: sulle macchine di prova di GitHub il primo avvio di Python può superare gli 8 secondi.
    let fine = std::time::Instant::now() + Duration::from_secs(30);
    while std::time::Instant::now() < fine {
        c.manda(&Richiesta::Schermo { id });
        let evento = c.aspetta(Duration::from_millis(500), |e| {
            matches!(e, Evento::Righe { id: x, .. } if *x == id) && testo(e).contains(ago)
        });
        // Se il testo compare in un aggiornamento parziale, richiedi subito lo schermo.
        if let Some(e @ Evento::Righe { completo: true, .. }) = evento {
            return testo(&e);
        }
    }
    let ora = schermo_ora(c, id);
    panic!("«{ago}» non comparso nella sessione {id}; schermo:\n{ora}");
}

fn segnali(dati: &Path) -> Cliente {
    let s = UnixStream::connect(dati.join("segnali.sock")).expect("connessione");
    s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) }
}

#[test]
fn apertura_da_sessione() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["api", "web"]);
    std::thread::sleep(Duration::from_millis(300));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &d.path().join("dev/web"));
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::CercaDa { id, segreto: segreto.clone(), testo: "ap".into() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Trovati { progetti }) if progetti.len() == 1));
    h.manda(&Richiesta::ChiediApertura { id, segreto: segreto.clone(), progetto: "api".into(), motivo: "serve l'API".into() });
    let nuovo = match h.aspetta(S, |e| matches!(e, Evento::Apertura { .. })) {
        Some(Evento::Apertura { esito: protocollo::EsitoApertura::Aperta { id } }) => id,
        altro => panic!("{altro:?}"),
    };
    assert!(c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == nuovo)).is_some());
    // Di nuovo: è già aperto.
    h.manda(&Richiesta::ChiediApertura { id, segreto, progetto: "api".into(), motivo: "x".into() });
    assert!(matches!(
        h.aspetta(S, |e| matches!(e, Evento::Apertura { .. })),
        Some(Evento::Apertura { esito: protocollo::EsitoApertura::GiaAperta { id } }) if id == nuovo
    ));
    cu.ferma();
}

#[test]
fn segreto_sbagliato_rifiutato() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["api"]);
    let mut c = Cliente::nuovo(d.path());
    let id = apri(&mut c, &d.path().join("dev/api"));
    let mut h = segnali(d.path());
    h.manda(&Richiesta::ChiediApertura { id, segreto: "0".repeat(32), progetto: "api".into(), motivo: "x".into() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    h.manda(&Richiesta::CercaDa { id, segreto: "0".repeat(32), testo: "".into() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    // La porta dei segnali non accetta altre richieste.
    h.manda(&Richiesta::Apri { cartella: d.path().join("dev/api") });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    cu.ferma();
}

/// Nessuna domanda all'utente: anche senza motivo il progetto si apre subito.
#[test]
fn apertura_senza_chiedere_all_utente() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["api", "web"]);
    std::thread::sleep(Duration::from_millis(300));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &d.path().join("dev/web"));
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::ChiediApertura { id, segreto, progetto: "api".into(), motivo: " ".into() });
    let esito = h.aspetta(S, |e| matches!(e, Evento::Apertura { .. }));
    assert!(matches!(esito, Some(Evento::Apertura { esito: protocollo::EsitoApertura::Aperta { .. } })), "{esito:?}");
    let e = c.aspetta(S, |e| matches!(e, Evento::Domanda { .. } | Evento::Aperta { .. }));
    assert!(matches!(&e, Some(Evento::Aperta { info }) if info.nome == "api"), "{e:?}");
    cu.ferma();
}

/// I comandi `regia progetti` e `regia apri-progetto` usati da una sessione.
#[test]
fn comandi_regia_dalla_sessione() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["api", "web"]);
    std::fs::write(d.path().join("dev/api/REGIA.md"), "# API\nServizi REST.\n").unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Cartelle { radici: vec![d.path().join("dev")] });
    let id = apri(&mut c, &d.path().join("dev/web"));
    let segreto = segreto_di(&mut c, id);
    let regia = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
            .args(args)
            .env("REGIA_SESSIONE", id.to_string())
            .env("REGIA_SEGRETO", &segreto)
            .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    assert_eq!(regia(&["progetti", "rest"]).trim(), "api — API: Servizi REST.");
    assert!(regia(&["progetti"]).contains(&format!("web [aperto nella sessione {id}]")));
    assert!(regia(&["apri-progetto", "api", "--motivo", "serve", "l'API"]).starts_with("aperto «api» nella sessione"));
    assert!(regia(&["apri-progetto", "nessuno", "--motivo", "x"]).starts_with("non aperto"));
    cu.ferma();
}

/// Ferma e senza compiti: va nella pila; esce alla prima attività o se la si riprende.
#[test]
fn pila_dal_vero() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi { giro: Duration::from_millis(200), pila: Duration::from_secs(1), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    let in_pila = |c: &mut Cliente, v: bool| c.aspetta(S, |e| matches!(e, Evento::Pila { id: x, in_pila } if *x == id && *in_pila == v)).is_some();
    assert!(in_pila(&mut c, true));
    // Output nella sessione: torna nel mosaico.
    tasti(&mut c, id, "ciao\r");
    assert!(in_pila(&mut c, false));
    // Quello che si è scritto è una bozza finché il prompt non parte: poi torna nella pila.
    assert!(c.aspetta(Duration::from_secs(2), |e| matches!(e, Evento::Pila { in_pila: true, .. })).is_none());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    assert!(in_pila(&mut c, true));
    c.manda(&Richiesta::Riprendi { id });
    assert!(in_pila(&mut c, false));
    // La sessione attiva nella finestra non va nella pila.
    c.manda(&Richiesta::Attiva { id: Some(id) });
    assert!(c.aspetta(Duration::from_secs(2), |e| matches!(e, Evento::Pila { in_pila: true, .. })).is_none());
    cu.ferma();
}

/// Una cartella ha una sola sessione in scrittura anche quando apre l'utente: una seconda
/// apertura porta in vista quella che c'è (riprendendola dalla pila); la sola lettura si chiede
/// a parte e si aggiunge.
#[test]
fn una_sola_sessione_in_scrittura_per_cartella() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi { giro: Duration::from_millis(200), pila: Duration::from_secs(1), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, progetti.path());
    let gia_aperta = |c: &mut Cliente| {
        c.manda(&Richiesta::Apri { cartella: progetti.path().to_path_buf() });
        let e = c.aspetta(S, |e| matches!(e, Evento::Apertura { .. } | Evento::Aperta { .. } | Evento::Errore { .. }));
        assert!(matches!(e, Some(Evento::Apertura { esito: EsitoApertura::GiaAperta { id: x } }) if x == id), "{e:?}");
    };
    gia_aperta(&mut c);
    // Nella pila: la seconda apertura la riporta nel mosaico.
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    assert!(c.aspetta(S, |e| matches!(e, Evento::Pila { id: x, in_pila: true } if *x == id)).is_some());
    // La risposta e l'uscita dalla pila arrivano in un ordine qualsiasi.
    c.manda(&Richiesta::Apri { cartella: progetti.path().to_path_buf() });
    let (mut risposta, mut fuori) = (false, false);
    while !(risposta && fuori) {
        match c.aspetta(S, |e| matches!(e, Evento::Apertura { .. } | Evento::Aperta { .. } | Evento::Pila { .. })) {
            Some(Evento::Apertura { esito: EsitoApertura::GiaAperta { id: x } }) if x == id => risposta = true,
            Some(Evento::Pila { id: x, in_pila: false }) if x == id => fuori = true,
            altro => panic!("{altro:?}"),
        }
    }
    // Anche con un profilo esplicito: nessuna seconda scrittrice.
    c.manda(&Richiesta::ApriProfilo { cartella: progetti.path().to_path_buf(), profilo: "Codex".into() });
    let e = c.aspetta(S, |e| matches!(e, Evento::Apertura { .. } | Evento::Aperta { .. } | Evento::Errore { .. } | Evento::EsitoStrumento { .. }));
    assert!(matches!(e, Some(Evento::Apertura { esito: EsitoApertura::GiaAperta { id: x } }) if x == id), "{e:?}");
    // In sola lettura, chiesta esplicitamente, si apre accanto.
    c.manda(&Richiesta::ApriSolaLettura { cartella: progetti.path().to_path_buf() });
    let e = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. }));
    assert!(matches!(&e, Some(Evento::Aperta { info }) if info.sola_lettura && info.id != id), "{e:?}");
    gia_aperta(&mut c);
    // Una cartella con la sola lettura ma senza scrittrice si apre in scrittura.
    let altra = progetti.path().join("altra");
    std::fs::create_dir_all(&altra).unwrap();
    c.manda(&Richiesta::ApriSolaLettura { cartella: altra.clone() });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.sola_lettura)).is_some());
    let n = apri(&mut c, &altra);
    assert_ne!(n, id);
    cu.ferma();
}

/// Nessun limite al numero di sessioni né alle aperture: ne può aprire anche una sessione aperta
/// da un'altra.
#[test]
fn aperture_senza_limiti() {
    let d = tempfile::tempdir().unwrap();
    let nomi: Vec<String> = (10..26).map(|i| format!("p{i}")).collect();
    let mut progetti: Vec<&str> = nomi.iter().map(String::as_str).collect();
    progetti.push("web");
    let cu = avvia_con_progetti(d.path(), &progetti);
    std::thread::sleep(Duration::from_millis(300));
    let mut c = Cliente::nuovo(d.path());
    let web = apri(&mut c, &d.path().join("dev/web"));
    let mut h = segnali(d.path());
    let mut chiede = |chi: u64, segreto: &str, p: &str| {
        h.manda(&Richiesta::ChiediApertura { id: chi, segreto: segreto.into(), progetto: p.into(), motivo: String::new() });
        match h.aspetta(S, |e| matches!(e, Evento::Apertura { .. })) {
            Some(Evento::Apertura { esito: protocollo::EsitoApertura::Aperta { id } }) => id,
            e => panic!("{p}: {e:?}"),
        }
    };
    let segreto = segreto_di(&mut c, web);
    let mut nate = vec![];
    for p in &nomi[..14] {
        nate.push(chiede(web, &segreto, p));
    }
    // Una sessione nata da un'altra ne apre a sua volta.
    let segreto_nata = segreto_di(&mut c, nate[0]);
    nate.push(chiede(nate[0], &segreto_nata, &nomi[14]));
    // Una cartella ha comunque una sola sessione.
    h.manda(&Richiesta::ChiediApertura { id: web, segreto: segreto.clone(), progetto: nomi[0].clone(), motivo: String::new() });
    let ripetuta = h.aspetta(S, |e| matches!(e, Evento::Apertura { .. }));
    assert!(matches!(ripetuta, Some(Evento::Apertura { esito: protocollo::EsitoApertura::GiaAperta { id } }) if id == nate[0]), "{ripetuta:?}");
    nate.sort();
    nate.dedup();
    assert_eq!(nate.len(), 15);
    cu.ferma();
}

/// Appena avviato, il custode trova già i progetti: l'indice non è mai vuoto mentre si legge.
#[test]
fn indice_pronto_all_avvio() {
    let d = tempfile::tempdir().unwrap();
    let nomi: Vec<String> = (0..400).map(|i| format!("progetto-{i}")).collect();
    for n in &nomi {
        std::fs::create_dir_all(d.path().join("dev").join(n)).unwrap();
        std::fs::write(d.path().join("dev").join(n).join("README.md"), "Un progetto di prova.\n".repeat(200)).unwrap();
    }
    std::fs::create_dir_all(d.path().join("dev/magazzino")).unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![d.path().join("dev")],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Cerca { testo: "magazzino".into() });
    match c.aspetta(S, |e| matches!(e, Evento::Trovati { .. })) {
        Some(Evento::Trovati { progetti }) => assert_eq!(progetti.len(), 1, "{progetti:?}"),
        altro => panic!("{altro:?}"),
    }
    cu.ferma();
}

/// Il ridimensionamento chiesto da Jarvis CCode fa ridisegnare il programma: non è attività dell'utente
/// né della sessione, e non la toglie dalla pila.
#[test]
fn ridimensionare_non_toglie_dalla_pila() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; trap 'echo ridisegno' WINCH; while :; do sleep 0.05; done".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi { giro: Duration::from_secs(3), pila: Duration::from_secs(1), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
    assert!(c.aspetta(Duration::from_secs(10), |e| matches!(e, Evento::Pila { in_pila: true, .. })).is_some());
    for (cols, righe) in [(100, 30), (90, 28), (120, 40)] {
        c.manda(&Richiesta::Dimensione { id, cols, righe });
        std::thread::sleep(Duration::from_millis(300));
    }
    // Almeno un giro intero dopo l'ultimo ridimensionamento.
    assert!(c.aspetta(Duration::from_secs(7), |e| matches!(e, Evento::Pila { in_pila: false, .. })).is_none());
    cu.ferma();
}

/// `regia progetti` non manda al terminale sequenze nascoste nel nome o nella descrizione.
#[test]
fn progetti_stampati_senza_controlli() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["\x1b]0;titolo\x07rosso"]);
    std::fs::write(d.path().join("dev/\x1b]0;titolo\x07rosso/REGIA.md"), "# Rosso\x1b[2J\nDescrizione.\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .args(["progetti", "rosso"])
        .env("REGIA_DATI", d.path())
        .env_remove("REGIA_SESSIONE")
        .output()
        .unwrap();
    let testo = String::from_utf8_lossy(&o.stdout);
    assert!(testo.contains("rosso"), "{testo:?}");
    assert!(!testo.chars().any(|c| c.is_control() && c != '\n'), "{testo:?}");
    cu.ferma();
}

/// Un programma che alla chiusura scrive molto sul terminale (come Claude che ripristina lo
/// schermo) esce davvero: il custode continua a leggere finché non è uscito.
#[test]
fn chiusura_con_tanto_output_finale() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell(
            "trap 'head -c 4000000 /dev/zero | tr \"\\000\" x; exit 0' HUP TERM INT; echo pronto; while :; do sleep 0.1; done".into(),
        ),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    std::thread::sleep(Duration::from_millis(500));
    c.manda(&Richiesta::Chiudi { id });
    assert!(c.aspetta(Duration::from_secs(10), |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    cu.ferma();
}

// ---- Richieste: permessi e domande di Claude ----

/// Lancia `regia attendi` come farebbe l'hook, con l'evento sullo stdin; restituisce il filo che
/// darà lo stdout.
fn attendi(dati: &Path, id: u64, segreto: &str, evento: serde_json::Value) -> std::thread::JoinHandle<String> {
    let (dati, segreto) = (dati.to_path_buf(), segreto.to_string());
    std::thread::spawn(move || {
        use std::io::Write;
        let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
            .arg("attendi")
            .env("REGIA_SESSIONE", id.to_string())
            .env("REGIA_SEGRETO", &segreto)
            .env("REGIA_SEGNALI", dati.join("segnali.sock"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        p.stdin.take().unwrap().write_all(evento.to_string().as_bytes()).unwrap();
        String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap()
    })
}

fn permesso_bash(comando: &str) -> serde_json::Value {
    serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": comando}})
}

/// Custode con una sessione di prova; restituisce custode, finestra iscritta, id e segreto.
fn con_una_sessione(d: &Path) -> (Custode, Cliente, u64, String) {
    let cu = Custode::avvia(Config {
        dati: d.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d);
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d);
    let segreto = segreto_di(&mut c, id);
    (cu, c, id, segreto)
}

fn richiesta_aperta(c: &mut Cliente) -> protocollo::InfoRichiesta {
    match c.aspetta(S, |e| matches!(e, Evento::RichiestaAperta { .. })) {
        Some(Evento::RichiestaAperta { info }) => info,
        altro => panic!("{altro:?}"),
    }
}

#[test]
fn permesso_consentito_dalla_finestra() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("touch prova.txt"));
    let info = richiesta_aperta(&mut c);
    assert_eq!(info.id, id);
    assert_eq!(
        info.tipo,
        protocollo::TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "touch prova.txt".into(), completo: true }
    );
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: true });
    let fuori = filo.join().unwrap();
    assert!(fuori.contains(r#""behavior":"allow""#), "{fuori}");
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { richiesta } if *richiesta == info.richiesta)).is_some());
    // Una seconda risposta non vale.
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    cu.ferma();
}

#[test]
fn consenso_dal_telefono_legato_al_contenuto_letto() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("rm -rf ~/lavoro"));
    let info = richiesta_aperta(&mut c);
    // Il telefono aveva letto un altro comando con lo stesso numero: il sì non vale.
    let letto = protocollo::impronta_permesso(id, "Bash", "ls");
    c.manda(&Richiesta::ConsentiLetto { richiesta: info.richiesta, impronta: letto });
    match c.aspetta(S, |e| matches!(e, Evento::Errore { .. })) {
        Some(Evento::Errore { messaggio }) => assert!(messaggio.contains("non è più quello letto"), "{messaggio}"),
        altro => panic!("{altro:?}"),
    }
    // La richiesta resta aperta: con l'impronta giusta si consente.
    let giusta = protocollo::impronta_permesso(id, "Bash", "rm -rf ~/lavoro");
    c.manda(&Richiesta::ConsentiLetto { richiesta: info.richiesta, impronta: giusta });
    let fuori = filo.join().unwrap();
    assert!(fuori.contains(r#""behavior":"allow""#), "{fuori}");
    cu.ferma();
}

#[test]
fn permesso_negato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("rm -rf /tmp/x"));
    let info = richiesta_aperta(&mut c);
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    let fuori = filo.join().unwrap();
    assert!(fuori.contains(r#""behavior":"deny""#), "{fuori}");
    cu.ferma();
}

/// La sessione riparte (l'utente ha risposto nel terminale): la richiesta si chiude e l'hook
/// finisce senza decidere.
#[test]
fn nessuna_risposta_nessuna_decisione() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale {
        id,
        segreto: segreto.clone(),
        evento: serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}}),
    });
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { richiesta } if *richiesta == info.richiesta)).is_some());
    assert_eq!(filo.join().unwrap().trim(), "");
    cu.ferma();
}

/// Dalla porta dei segnali, anche col segreto giusto, nessuno risponde a una richiesta.
#[test]
fn risposta_dalla_porta_segnali_rifiutata() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: true });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    // La richiesta è ancora aperta: la chiude la finestra.
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    assert!(filo.join().unwrap().contains("deny"));
    cu.ferma();
}

#[test]
fn domanda_di_claude_con_risposta() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let evento = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Colore?", "header": "Colore", "multiSelect": false, "options": [{"label": "Blu"}, {"label": "Rosso"}]}
    ]}});
    let filo = attendi(d.path(), id, &segreto, evento);
    let info = richiesta_aperta(&mut c);
    assert!(matches!(info.tipo, protocollo::TipoRichiesta::Domanda { .. }));
    // «Consenti» non risponde a una domanda.
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: true });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    c.manda(&Richiesta::RispondiDomanda { richiesta: info.richiesta, risposte: vec!["Blu".into()] });
    let fuori: serde_json::Value = serde_json::from_str(filo.join().unwrap().trim()).unwrap();
    let h = &fuori["hookSpecificOutput"];
    assert_eq!(h["permissionDecision"], "allow");
    assert_eq!(h["updatedInput"]["answers"]["Colore?"], "Blu");
    assert_eq!(h["updatedInput"]["questions"][0]["header"], "Colore");
    cu.ferma();
}

#[test]
fn uscita_della_sessione_chiude_la_richiesta() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    c.manda(&Richiesta::Chiudi { id });
    assert!(c.aspetta(Duration::from_secs(8), |e| matches!(e, Evento::RichiestaChiusa { richiesta } if *richiesta == info.richiesta)).is_some());
    assert_eq!(filo.join().unwrap().trim(), "");
    cu.ferma();
}

/// Una finestra che arriva dopo vede le richieste aperte.
#[test]
fn richieste_rimandate_alla_nuova_finestra() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    let mut tardi = Cliente::nuovo(d.path());
    tardi.manda(&Richiesta::Iscriviti);
    assert_eq!(richiesta_aperta(&mut tardi).richiesta, info.richiesta);
    tardi.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    assert!(filo.join().unwrap().contains("deny"));
    cu.ferma();
}

/// Claude ha avuto la risposta dal terminale e ha chiuso l'hook: la richiesta sparisce subito,
/// non dopo la scadenza.
#[test]
fn hook_morto_chiude_la_richiesta() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("attendi")
        .env("REGIA_SESSIONE", id.to_string())
        .env("REGIA_SEGRETO", &segreto)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(permesso_bash("ls").to_string().as_bytes()).unwrap();
    let info = richiesta_aperta(&mut c);
    p.kill().unwrap();
    let _ = p.wait();
    assert!(c.aspetta(Duration::from_secs(3), |e| matches!(e, Evento::RichiestaChiusa { richiesta } if *richiesta == info.richiesta)).is_some());
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: true });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    cu.ferma();
}

// ---- Registro delle decisioni ----

fn decisione_registrata(c: &mut Cliente) -> protocollo::VoceDecisione {
    match c.aspetta(S, |e| matches!(e, Evento::DecisioneRegistrata { .. } | Evento::Errore { .. })) {
        Some(Evento::DecisioneRegistrata { voce }) => *voce,
        altro => panic!("decisione attesa, ricevuto {altro:?}"),
    }
}

fn decisioni(c: &mut Cliente) -> Vec<protocollo::VoceDecisione> {
    c.manda(&Richiesta::Decisioni { dal: None, sessione: None, testo: String::new(), quante: 100 });
    match c.aspetta(S, |e| matches!(e, Evento::Decisioni { .. } | Evento::Errore { .. })) {
        Some(Evento::Decisioni { voci }) => voci,
        altro => panic!("registro atteso, ricevuto {altro:?}"),
    }
}

#[test]
fn decisioni_permesso_negato_senza_il_comando() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let comando = r#"API_KEY=sk-privata curl -H "Authorization: Bearer riservato" https://esempio.invalid/"#;
    let filo = attendi(d.path(), id, &segreto, permesso_bash(comando));
    let richiesta = richiesta_aperta(&mut c).richiesta;
    let mut comandi = Cliente::nuovo(d.path());
    comandi.manda(&Richiesta::RispondiPermesso { richiesta, consenti: false });
    assert_eq!(comandi.aspetta(S, |_| true), Some(Evento::Fatto));
    assert!(filo.join().unwrap().contains("deny"));
    let file = std::fs::read_to_string(d.path().join("decisioni.jsonl")).expect("registro delle decisioni");
    for vietato in ["API_KEY", "sk-privata", "Authorization", "riservato", "esempio.invalid", &segreto] {
        assert!(!file.contains(vietato), "{vietato} nel registro");
    }
    let voce: protocollo::VoceDecisione = serde_json::from_str(&file).unwrap();
    assert_eq!(voce, decisione_registrata(&mut c));
    assert_eq!(voce.sessione, id);
    assert_eq!(voce.esito, "negato");
    assert_eq!(voce.provenienza, "Mac");
    assert_eq!(voce.tipo, protocollo::TipoDecisione::Permesso { strumento: "Bash".into(), descrizione: "curl".into() });
    // La scelta resta nel registro dopo la chiusura, ma non si può più rivedere.
    c.manda(&Richiesta::Chiudi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    comandi.manda(&Richiesta::RivediDecisione { voce: voce.n, nuova: "consentito".into() });
    assert!(matches!(comandi.aspetta(S, |_| true), Some(Evento::Errore { messaggio }) if messaggio.to_lowercase().contains("sessione")));
    assert_eq!(decisioni(&mut comandi), [voce]);
    cu.ferma();
}

#[test]
fn decisioni_rivedi_domanda_aspetta_il_prompt_poi_testo_e_invio_distinti() {
    let d = tempfile::tempdir().unwrap();
    // Misura sul terminale, senza dipendere dalla frequenza di aggiornamento dello schermo.
    let cmd = r#"exec python3 -I -u -c '
import os, time, tty
tty.setraw(0)
print("SEGRETO=" + os.environ["REGIA_SEGRETO"])
testo = os.read(0, 4096)
inizio = time.monotonic()
print("TESTO")
while not testo.endswith(b"\r"):
    testo += os.read(0, 4096)
pausa = time.monotonic() - inizio
with open("ricevuto", "wb") as f:
    f.write(testo)
print("INVIO" if pausa >= 0.3 else "TROPPO PRESTO")
os.read(0, 1)
'"#;
    let mut cfg = config(d.path(), cmd);
    cfg.tempi.giro = Duration::from_millis(100);
    let cu = Custode::avvia(cfg).unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let evento = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Colore?\ntoken=rosa", "options": [{"label": "Blu"}, {"label": "Rosso"}, {"label": "password=arancio"}]}
    ]}});
    let filo = attendi(d.path(), id, &segreto, evento);
    let richiesta = richiesta_aperta(&mut c).richiesta;
    c.manda(&Richiesta::RispondiDomanda { richiesta, risposte: vec!["Blu".into()] });
    assert!(filo.join().unwrap().contains("Blu"));
    let prima = decisione_registrata(&mut c);
    assert_eq!(prima.esito, "Blu");
    assert!(matches!(&prima.tipo, protocollo::TipoDecisione::Domanda { domande } if domande[0].0.contains("Colore?") && domande[0].1[1] == "Rosso"));

    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: permesso_bash("ls") });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Stato { id: x, sintesi: Sintesi::AspettaTe } if *x == id)).is_some());
    let mut comandi = Cliente::nuovo(d.path());
    for (voce, nuova) in [(prima.n, "Blu"), (prima.n, "Verde"), (999, "Rosso")] {
        comandi.manda(&Richiesta::RivediDecisione { voce, nuova: nuova.into() });
        assert!(matches!(comandi.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    }
    comandi.manda(&Richiesta::RivediDecisione { voce: prima.n, nuova: "Rosso".into() });
    assert_eq!(comandi.aspetta(S, |_| true), Some(Evento::Fatto));
    let dopo = decisione_registrata(&mut c);
    assert_eq!(dopo.rivede, Some(prima.n));
    assert_eq!(dopo.tipo, prima.tipo);
    assert_eq!(dopo.esito, "Rosso");
    assert_eq!(decisioni(&mut comandi), [dopo, prima]);
    let file = std::fs::read_to_string(d.path().join("decisioni.jsonl")).unwrap();
    assert!(!file.contains("rosa") && !file.contains("arancio"));
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, id).contains("TESTO"));
    ferma(d.path(), id, &segreto);
    aspetta_testo(&mut c, id, "INVIO");
    let riga = std::fs::read_to_string(d.path().join("ricevuto")).unwrap();
    let riga = riga.strip_suffix('\r').unwrap();
    assert!(!riga.contains(['\n', '\r']) && !riga.contains("rosa"));
    assert!(riga.contains("Colore?") && riga.contains("prima «Blu», ora sceglie «Rosso»"), "{riga}");
    cu.ferma();
}

#[test]
fn decisioni_rivedere_un_permesso_non_lo_concede() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let mut hook = segnali(d.path());
    let permesso = Richiesta::Attendi { id, segreto: segreto.clone(), evento: permesso_bash("ls") };
    hook.manda(&permesso);
    let richiesta = richiesta_aperta(&mut c).richiesta;
    c.manda(&Richiesta::RispondiPermesso { richiesta, consenti: false });
    assert_eq!(hook.aspetta(S, |_| true), Some(Evento::Decisione { esito: Some(protocollo::Esito::Nega) }));
    let prima = decisione_registrata(&mut c);
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    // Lo stesso comando chiede ancora il permesso. Rivedere il primo no non risponde al secondo.
    hook.manda(&permesso);
    let seconda = richiesta_aperta(&mut c).richiesta;
    c.manda(&Richiesta::RivediDecisione { voce: prima.n, nuova: "consentito".into() });
    assert_eq!(decisione_registrata(&mut c).rivede, Some(prima.n));
    assert!(hook.aspetta(Duration::from_millis(600), |_| true).is_none());
    assert!(!schermo_ora(&mut c, id).contains("rivisto"));
    c.manda(&Richiesta::Lascia { richiesta: seconda });
    assert_eq!(hook.aspetta(S, |_| true), Some(Evento::Decisione { esito: None }));
    aspetta_di_seguito(&mut c, id, "Questa non è un'autorizzazione: se devi rifare l'azione, chiedi di nuovo il permesso come sempre.");
    assert!(hook.aspetta(Duration::from_millis(600), |_| true).is_none());
    assert_eq!(decisioni(&mut c).len(), 2);
    cu.ferma();
}

#[test]
fn decisioni_consenso_del_telefono_solo_per_il_permesso_letto() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut telefono = Cliente::nuovo(d.path());
    telefono.manda(&Richiesta::Provenienza { chiave: "chiave-privata".into(), nome: "iPhone".into() });
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let richiesta = richiesta_aperta(&mut c).richiesta;
    let letto = |comando| Richiesta::ConsentiLetto { richiesta, impronta: protocollo::impronta_permesso(id, "Bash", comando) };
    telefono.manda(&letto("pwd"));
    assert!(matches!(telefono.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    assert!(decisioni(&mut c).is_empty());
    telefono.manda(&letto("ls"));
    assert_eq!(telefono.aspetta(S, |_| true), Some(Evento::Fatto));
    assert!(filo.join().unwrap().contains("allow"));
    let voce = decisione_registrata(&mut c);
    assert_eq!(voce.esito, "consentito");
    assert_eq!(voce.provenienza, "telefono «iPhone»");
    assert_eq!(decisioni(&mut c), [voce]);
    cu.ferma();
}

#[test]
fn decisioni_solo_alle_finestre_non_al_ponte_o_alle_sessioni() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut telefono = Cliente::nuovo(d.path());
    telefono.manda(&Richiesta::Provenienza { chiave: "k-telefono".into(), nome: "iPhone".into() });
    telefono.manda(&Richiesta::Iscriviti);
    assert!(telefono.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })).is_some());
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let richiesta = richiesta_aperta(&mut c).richiesta;
    assert_eq!(richiesta_aperta(&mut telefono).richiesta, richiesta);
    c.manda(&Richiesta::RispondiPermesso { richiesta, consenti: false });
    assert!(filo.join().unwrap().contains("deny"));
    let voce = decisione_registrata(&mut c);
    // L'iscrizione resta attiva: si vede la chiusura del permesso, senza il registro.
    let evento = telefono.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { .. } | Evento::DecisioneRegistrata { .. }));
    assert_eq!(evento, Some(Evento::RichiestaChiusa { richiesta }));
    let mut hook = segnali(d.path());
    for cliente in [&mut telefono, &mut hook] {
        for r in [
            Richiesta::Decisioni { dal: None, sessione: None, testo: String::new(), quante: 1 },
            Richiesta::RivediDecisione { voce: voce.n, nuova: "consentito".into() },
        ] {
            cliente.manda(&r);
            let risposta = cliente.aspetta(S, |e| matches!(e, Evento::Fatto | Evento::Errore { .. } | Evento::Decisioni { .. } | Evento::DecisioneRegistrata { .. }));
            assert!(matches!(risposta, Some(Evento::Errore { .. })), "{r:?}: {risposta:?}");
        }
    }
    assert!(telefono.aspetta(Duration::from_millis(600), |e| matches!(e, Evento::DecisioneRegistrata { .. })).is_none());
    assert_eq!(decisioni(&mut c), [voce]);
    cu.ferma();
}

#[test]
fn decisioni_mockup_senza_commento_query_o_rinvio() {
    use protocollo::EsitoMockup::*;
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut comandi = Cliente::nuovo(d.path());
    comandi.manda(&Richiesta::SpegniServerMockup { attivo: false });
    for (esito, foto) in [
        (Rimandato, None),
        (Modifica { variante: "A".into(), commento: "Appunto riservato".into() }, Some("../fuori.png".into())),
        (Approvato { variante: "B".into() }, Some("m3-123.png".into())),
    ] {
        let a = protocollo::Variante { nome: "A".into(), url: "http://localhost:5173/?prova=privata".into() };
        let filo = mostra(d.path(), id, &segreto, vec![a, variante("B")]);
        let mockup = mockup_aperto(&mut c).mockup;
        comandi.manda(&Richiesta::RispondiMockup { mockup, esito, foto });
        assert_eq!(comandi.aspetta(S, |_| true), Some(Evento::Fatto));
        assert!(matches!(filo.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(_), .. })));
    }
    let voci = decisioni(&mut comandi);
    assert_eq!(voci.len(), 2);
    assert_eq!(voci[0].esito, "Approvato «B»");
    assert_eq!(voci[0].foto.as_deref(), Some("m3-123.png"));
    assert_eq!(voci[1].esito, "Modifica «A»");
    assert_eq!(voci[1].foto, None);
    assert!(matches!(&voci[1].tipo, protocollo::TipoDecisione::Mockup { varianti, .. } if varianti == &[variante("A"), variante("B")]));
    for scelta in ["B", "C"] {
        comandi.manda(&Richiesta::RivediDecisione { voce: voci[0].n, nuova: scelta.into() });
        assert!(matches!(comandi.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    }
    comandi.manda(&Richiesta::RivediDecisione { voce: voci[0].n, nuova: "A".into() });
    assert_eq!(comandi.aspetta(S, |_| true), Some(Evento::Fatto));
    let dopo = decisioni(&mut comandi);
    assert_eq!(dopo.len(), 3);
    assert_eq!(dopo[0].esito, "A");
    assert_eq!(dopo[0].rivede, Some(voci[0].n));
    assert_eq!(dopo[0].foto, None, "la foto era della variante B");
    let file = std::fs::read_to_string(d.path().join("decisioni.jsonl")).unwrap();
    assert!(!file.contains("riservato") && !file.contains("privata") && !file.contains("fuori"));
    cu.ferma();
}

#[test]
fn decisioni_discussione_senza_argomento_e_revisione_dopo_lo_standby() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri_sotto(&mut c, d.path(), "web");
    let segreto = segreto_di(&mut c, id);
    c.manda(&Richiesta::ConfermaDomande { attivo: true });
    let altro = apri_sotto(&mut c, d.path(), "servizio");
    let mut h = segnali(d.path());
    let argomenti = serde_json::json!({"sessione": altro, "domanda": "L'argomento riservato"});
    h.manda(&Richiesta::Strumento { id, segreto: segreto.clone(), nome: "chiedi_a_sessione".into(), argomenti });
    let Some(Evento::Discussione { info }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { .. })) else { panic!("nessuna discussione") };
    c.manda(&Richiesta::ConfermaDiscussione { discussione: info.discussione, si: false });
    let voce = decisione_registrata(&mut c);
    assert_eq!(voce.sessione, id);
    assert_eq!(voce.esito, "rifiutata");
    assert_eq!(voce.tipo, protocollo::TipoDecisione::Discussione { progetto: "servizio".into() });
    assert!(!std::fs::read_to_string(d.path().join("decisioni.jsonl")).unwrap().contains("riservato"));

    ferma(d.path(), id, &segreto);
    c.manda(&Richiesta::Sospendi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    let (coord, segreto_coord) = coordinatore(&mut c);
    c.manda(&Richiesta::RivediDecisione { voce: voce.n, nuova: "accettata".into() });
    assert_eq!(decisione_registrata(&mut c).rivede, Some(voce.n));
    assert!(c.aspetta(Duration::from_millis(600), |e| matches!(e, Evento::Aperta { .. } | Evento::Discussione { .. })).is_none());
    ferma(d.path(), coord, &segreto_coord);
    aspetta_di_seguito(&mut c, coord, "l'utente ha rivisto una decisione: prima rifiutata, ora accettata");
    c.manda(&Richiesta::Riprendi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == id)).is_some());
    let nuovo = segreto_di(&mut c, id);
    ferma(d.path(), id, &nuovo);
    aspetta_di_seguito(&mut c, id, "discussione con servizio");
    aspetta_di_seguito(&mut c, id, "Questa non è un'autorizzazione");
    cu.ferma();
}

// ---- Standby e ripresa ----

/// Programma di prova: stampa gli argomenti ricevuti (per vedere `--resume`) e il segreto.
fn programma_con_argomenti(d: &Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = d.join("finto-claude.sh");
    std::fs::write(&p, "#!/bin/sh\necho ARGOMENTI=\"$1 $2\"\necho SEGRETO=$REGIA_SEGRETO\ntrap 'echo chiusura in corso; sleep 0.5; exit 0' HUP\nwhile read l; do echo \"$l\"; done\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn custode_con_standby(d: &Path) -> Custode {
    Custode::avvia(Config {
        dati: d.to_path_buf(),
        comando: Comando::Programma(programma_con_argomenti(d)),
        regia: "/usr/bin/true".into(),
        conversazioni: d.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi {
            giro: Duration::from_millis(200),
            pila: Duration::from_secs(1),
            standby: Duration::from_secs(1),
            ..Default::default()
        },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

/// Porta la sessione a «aspetta un prompt, senza compiti».
fn ferma(d: &Path, id: u64, segreto: &str) {
    let mut h = segnali(d);
    for ev in ["UserPromptSubmit", "Stop"] {
        h.manda(&Richiesta::Segnale { id, segreto: segreto.to_string(), evento: serde_json::json!({"hook_event_name": ev}) });
        assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    }
}

fn uuid_di(c: &mut Cliente, id: u64) -> String {
    c.manda(&Richiesta::Elenco);
    match c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) {
        Some(Evento::Sessioni { sessioni }) => sessioni.into_iter().find(|s| s.id == id).unwrap().uuid,
        altro => panic!("{altro:?}"),
    }
}

fn sospensione_rifiutata(c: &mut Cliente, id: u64, motivo: &str) {
    c.manda(&Richiesta::Sospendi { id });
    match c.aspetta(S, |e| matches!(e, Evento::Fatto | Evento::Errore { .. })) {
        Some(Evento::Errore { messaggio }) => assert!(messaggio.starts_with("Non sospesa: ") && messaggio.contains(motivo), "{messaggio}"),
        altro => panic!("sospensione di {id}: atteso «{motivo}», ricevuto {altro:?}"),
    }
}

#[test]
fn sospendi_la_sessione_attiva_e_riprendi_con_lo_stesso_id() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    ferma(d.path(), id, &segreto);
    let mut comandi = Cliente::nuovo(d.path());
    comandi.manda(&Richiesta::Attiva { id: Some(id) });
    comandi.manda(&Richiesta::Ferma { id, ferma: true });
    sospensione_rifiutata(&mut comandi, id, "occupata");
    comandi.manda(&Richiesta::Ferma { id, ferma: false });
    comandi.manda(&Richiesta::Sospendi { id });
    assert_eq!(comandi.aspetta(S, |_| true), Some(Evento::Fatto));
    assert!(c.aspetta(S, |e| matches!(e, Evento::Standby { id: x, liberati_mb: Some(_), .. } if *x == id)).is_some());
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    sospensione_rifiutata(&mut comandi, id, "già in standby");
    c.manda(&Richiesta::Riprendi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == id)).is_some());
    cu.ferma();
}

#[test]
fn sospendi_rispetta_il_primo_piano_di_un_altra_finestra() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut finestra, id, segreto) = con_una_sessione(d.path());
    ferma(d.path(), id, &segreto);
    let mut comandi = Cliente::nuovo(d.path());
    finestra.manda(&Richiesta::Ingrandita { id: Some(id) });
    finestra.manda(&Richiesta::Attiva { id: None });
    // L'elenco fa da barriera prima della richiesta sull'altro collegamento.
    finestra.manda(&Richiesta::Elenco);
    assert!(finestra.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })).is_some());
    comandi.manda(&Richiesta::Ingrandita { id: None });
    sospensione_rifiutata(&mut comandi, id, "in primo piano");
    finestra.manda(&Richiesta::Ingrandita { id: None });
    finestra.manda(&Richiesta::Sospendi { id });
    assert_eq!(finestra.aspetta(S, |e| matches!(e, Evento::Fatto | Evento::Errore { .. })), Some(Evento::Fatto));
    cu.ferma();
}

#[test]
fn sospendi_da_due_finestre_insieme_riesce_una_volta_sola() {
    let d = tempfile::tempdir().unwrap();
    let (cu, _c, id, segreto) = con_una_sessione(d.path());
    ferma(d.path(), id, &segreto);
    let via = std::sync::Barrier::new(2);
    let sospendi = || {
        let mut c = Cliente::nuovo(d.path());
        via.wait();
        c.manda(&Richiesta::Sospendi { id });
        c.aspetta(S, |_| true).unwrap()
    };
    let esiti = std::thread::scope(|s| {
        let altra = s.spawn(sospendi);
        [sospendi(), altra.join().unwrap()]
    });
    assert!(esiti.contains(&Evento::Fatto), "{esiti:?}");
    assert!(esiti.iter().any(|e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("già in standby"))), "{esiti:?}");
    cu.ferma();
}

#[test]
fn sospendi_rifiuta_sessione_inesistente_coordinatore_e_sessione_al_lavoro() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    sospensione_rifiutata(&mut c, 999, "inesistente");
    sospensione_rifiutata(&mut c, id, "sconosciuto");
    let (k, _) = coordinatore(&mut c);
    sospensione_rifiutata(&mut c, k, "coordinatore");
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name": "UserPromptSubmit"}) });
    assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
    sospensione_rifiutata(&mut c, id, "sta lavorando");
    cu.ferma();
}

#[test]
fn sospendi_non_interrompe_un_permesso_o_un_mockup() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    ferma(d.path(), id, &segreto);
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let richiesta = richiesta_aperta(&mut c).richiesta;
    sospensione_rifiutata(&mut c, id, "richiesta aperta");
    c.manda(&Richiesta::Lascia { richiesta });
    assert!(filo.join().unwrap().is_empty());
    ferma(d.path(), id, &segreto);
    let filo = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let mockup = mockup_aperto(&mut c).mockup;
    sospensione_rifiutata(&mut c, id, "mockup");
    c.manda(&Richiesta::RispondiMockup { mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert!(matches!(filo.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), .. })));
    cu.ferma();
}

#[test]
fn regia_sospendi_solo_dalla_porta_dei_comandi() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    ferma(d.path(), id, &segreto);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Sospendi { id });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { messaggio }) if messaggio.contains("solo segnali")));
    let esito = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .args(["sospendi", &id.to_string()])
        .env("REGIA_DATI", d.path())
        .env("REGIA_DIARI", d.path().join("diari"))
        .env("REGIA_IMPOSTAZIONI", d.path().join("imp.json"))
        .output()
        .unwrap();
    assert!(esito.status.success(), "{esito:?}");
    assert_eq!(serde_json::from_slice::<Evento>(&esito.stdout).unwrap(), Evento::Fatto);
    assert!(c.aspetta(S, |e| matches!(e, Evento::Standby { id: x, .. } if *x == id)).is_some());
    cu.ferma();
}

#[test]
fn standby_e_ripresa_stesso_id() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let uuid = uuid_di(&mut c, id);
    // La conversazione esiste: la ripresa userà `--resume`.
    // Come Claude Code: una cartella per progetto, un file per conversazione.
    let progetto = d.path().join("conversazioni").join("-progetto");
    std::fs::create_dir_all(&progetto).unwrap();
    std::fs::write(progetto.join(format!("{uuid}.jsonl")), "{}\n").unwrap();
    ferma(d.path(), id, &segreto);
    assert!(c.aspetta(Duration::from_secs(6), |e| matches!(e, Evento::Standby { id: x, .. } if *x == id)).is_some());
    // Chiudendosi non esce dalla pila: va dritta in standby.
    let uscita = c.aspetta(Duration::from_secs(8), |e| {
        matches!(e, Evento::Uscita { id: x } if *x == id) || matches!(e, Evento::Pila { id: x, in_pila: false } if *x == id)
    });
    assert!(matches!(uscita, Some(Evento::Uscita { .. })), "{uscita:?}");
    // Una finestra che arriva dopo la vede in standby.
    let mut tardi = Cliente::nuovo(d.path());
    tardi.manda(&Richiesta::Iscriviti);
    assert!(tardi.aspetta(S, |e| matches!(e, Evento::Standby { id: x, .. } if *x == id)).is_some());
    c.manda(&Richiesta::Riprendi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == id)).is_some());
    aspetta_testo(&mut c, id, &format!("ARGOMENTI=--resume {uuid}"));
    cu.ferma();
}

#[test]
fn standby_sopravvive_al_riavvio() {
    let d = tempfile::tempdir().unwrap();
    let id = {
        let cu = custode_con_standby(d.path());
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        let id = apri(&mut c, d.path());
        let segreto = segreto_di(&mut c, id);
        ferma(d.path(), id, &segreto);
        assert!(c.aspetta(Duration::from_secs(8), |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
        cu.ferma();
        id
    };
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    match c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) {
        Some(Evento::Sessioni { sessioni }) => assert!(sessioni.iter().all(|s| s.id != id), "ripresa da sola"),
        altro => panic!("{altro:?}"),
    }
    assert!(c.aspetta(S, |e| matches!(e, Evento::Standby { id: x, .. } if *x == id)).is_some());
    // Un'apertura nuova, in un'altra cartella, non riusa il suo id.
    let altra = d.path().join("altra");
    std::fs::create_dir_all(&altra).unwrap();
    assert_ne!(apri(&mut c, &altra), id);
    cu.ferma();
}

/// Ferma il custode da un altro filo: un arresto appeso fa fallire la prova invece di bloccarla.
fn ferma_entro(cu: Custode, tempo: Duration) -> bool {
    let (fatto, finito) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        cu.ferma();
        let _ = fatto.send(());
    });
    finito.recv_timeout(tempo).is_ok()
}

/// Chi aspetta connessioni si sveglia solo con una connessione. Se la prima non riesce, per
/// esempio con troppi file aperti, l'arresto riprova: prima restava appeso per sempre.
#[test]
fn l_arresto_riprova_se_non_riesce_a_svegliare_chi_ascolta() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "exec cat");
    let (qui, altrove) = (d.path().join("segnali.sock"), d.path().join("spostato.sock"));
    std::fs::rename(&qui, &altrove).unwrap();
    let torna = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        std::fs::rename(&altrove, &qui).unwrap();
    });
    let inizio = Instant::now();
    assert!(ferma_entro(cu, Duration::from_secs(20)), "l'arresto è rimasto appeso");
    assert!(inizio.elapsed() >= Duration::from_millis(600), "si è fermato senza aspettare il filo");
    torna.join().unwrap();
}

#[test]
fn l_arresto_finisce_anche_se_i_socket_non_ci_sono_piu() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "exec cat");
    for f in ["custode.sock", "segnali.sock"] {
        std::fs::remove_file(d.path().join(f)).unwrap();
    }
    assert!(ferma_entro(cu, Duration::from_secs(20)), "l'arresto è rimasto appeso");
    // Il lucchetto è libero: un custode nuovo parte nella stessa cartella.
    avvia(d.path(), "exec cat").ferma();
}

/// Claude Code scrive attenuati i suggerimenti nel prompt: la finestra deve poterli distinguere.
#[test]
fn il_testo_attenuato_arriva_alla_finestra() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), r"printf 'scritto \033[2msuggerito\033[22m \033[2;7mI\033[0m fine'; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let fine = Instant::now() + S;
    let riga = loop {
        c.manda(&Richiesta::Schermo { id });
        let Some(Evento::Righe { linee, .. }) = c.aspetta(S, |e| matches!(e, Evento::Righe { completo: true, .. })) else { panic!("schermo") };
        if let Some((_, l)) = linee.into_iter().find(|(_, l)| l.t.contains("fine")) {
            break l;
        }
        assert!(Instant::now() < fine, "il testo non è arrivato");
        std::thread::sleep(Duration::from_millis(50));
    };
    let tenui: Vec<_> = riga.s.iter().filter(|t| t.tenue).map(|t| (t.da, t.a)).collect();
    assert_eq!(tenui, [(8, 17)], "{riga:?}");
    cu.ferma();
}

/// Un riavvio del custode: la domanda e il mockup aperti tornano e la risposta arriva alla
/// sessione ripresa come prompt; il permesso, che nessuno potrebbe più eseguire, no.
#[test]
fn domande_e_mockup_sopravvivono_al_riavvio() {
    let d = tempfile::tempdir().unwrap();
    let domanda = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Colore?", "header": "Colore", "multiSelect": false, "options": [{"label": "Blu"}, {"label": "Rosso"}]}
    ]}});
    let id = {
        let (cu, mut c, id, segreto) = con_una_sessione(d.path());
        let permesso = attendi(d.path(), id, &segreto, permesso_bash("ls"));
        assert!(matches!(richiesta_aperta(&mut c).tipo, protocollo::TipoRichiesta::Permesso { .. }));
        let chiesta = attendi(d.path(), id, &segreto, domanda);
        assert!(matches!(richiesta_aperta(&mut c).tipo, protocollo::TipoRichiesta::Domanda { .. }));
        let mockup = mostra(d.path(), id, &segreto, vec![variante("A"), variante("B")]);
        mockup_aperto(&mut c);
        cu.ferma();
        // Gli hook e la chiamata del mockup finiscono senza decisione.
        assert_eq!(permesso.join().unwrap().trim(), "");
        assert_eq!(chiesta.join().unwrap().trim(), "");
        let _ = mockup.join();
        id
    };
    let stato: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.path().join("stato.json")).unwrap()).unwrap();
    assert_eq!(stato["richieste"].as_array().map(|v| v.len()), Some(2), "nel file: {stato}");
    assert_eq!(stato["mockup"].as_array().map(|v| v.len()), Some(1), "nel file: {stato}");
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    // All'iscrizione arrivano prima i mockup, poi le richieste.
    let m = mockup_aperto(&mut c);
    assert_eq!((m.id, m.varianti.len()), (id, 2));
    let info = richiesta_aperta(&mut c);
    assert_eq!(info.id, id);
    assert!(matches!(&info.tipo, protocollo::TipoRichiesta::Domanda { domande } if domande[0].testo == "Colore?"));
    assert!(c.aspetta(Duration::from_millis(500), |e| matches!(e, Evento::RichiestaAperta { .. })).is_none(), "il permesso è scartato");
    let segreto = segreto_di(&mut c, id);
    // La ripresa (SessionStart) non le chiude.
    // Ogni hook aspetta il suo «fatto» prima del successivo: `ferma_su_prompt` scrive da un'altra
    // connessione, e due connessioni il custode le serve in fili diversi, in un ordine qualsiasi.
    // Con Stop servito prima di UserPromptSubmit la sessione resterebbe «al lavoro» e il mockup non
    // si consegnerebbe mai.
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": "SessionStart"}) });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::RispondiDomanda { richiesta: info.richiesta, risposte: vec!["Blu".into()] });
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { richiesta } if *richiesta == info.richiesta)).is_some());
    let fine = std::time::Instant::now() + Duration::from_secs(8);
    while !schermo_ora(&mut c, id).contains("«Colore?» → «Blu»") {
        assert!(std::time::Instant::now() < fine, "risposta non consegnata: {}", schermo_ora(&mut c, id));
        std::thread::sleep(Duration::from_millis(100));
    }
    // La consegna è un prompt: la sessione torna al lavoro (il mockup resta) e poi di nuovo ferma.
    let prompt = "[Jarvis CCode] Prima del riavvio di Jarvis CCode mi avevi fatto una domanda; le mie risposte: «Colore?» → «Blu».";
    h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": prompt}) });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::RispondiMockup { mockup: m.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "B".into() }, foto: None });
    assert!(c.aspetta(S, |e| matches!(e, Evento::MockupChiuso { mockup, risposto: true } if *mockup == m.mockup)).is_some());
    let fine = std::time::Instant::now() + Duration::from_secs(8);
    while !schermo_ora(&mut c, id).contains("approvo la variante «B»") {
        assert!(std::time::Instant::now() < fine, "esito non consegnato: {}", schermo_ora(&mut c, id));
        std::thread::sleep(Duration::from_millis(100));
    }
    cu.ferma();
    let stato: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.path().join("stato.json")).unwrap()).unwrap();
    assert!(stato.get("richieste").is_none() && stato.get("mockup").is_none(), "risposte: non più nel file");
}

/// Aprire la cartella di una sessione in standby la riprende, con lo stesso id.
#[test]
fn apertura_di_un_progetto_in_standby_lo_riprende() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    ferma(d.path(), id, &segreto);
    assert!(c.aspetta(Duration::from_secs(8), |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    assert_eq!(apri(&mut c, d.path()), id);
    cu.ferma();
}

/// Ripresa chiesta mentre la sessione si sta ancora chiudendo: riparte una volta sola, dopo.
#[test]
fn ripresa_durante_la_chiusura() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    ferma(d.path(), id, &segreto);
    assert!(c.aspetta(Duration::from_secs(6), |e| matches!(e, Evento::Standby { id: x, .. } if *x == id)).is_some());
    c.manda(&Richiesta::Riprendi { id });
    assert!(c.aspetta(Duration::from_secs(10), |e| matches!(e, Evento::Aperta { info } if info.id == id)).is_some());
    c.manda(&Richiesta::Elenco);
    match c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) {
        Some(Evento::Sessioni { sessioni }) => assert_eq!(sessioni.iter().filter(|s| s.id == id).count(), 1),
        altro => panic!("{altro:?}"),
    }
    cu.ferma();
}

// ---- Risorse ----

#[test]
fn risorse_alla_finestra() {
    let d = tempfile::tempdir().unwrap();
    let (cu, _c, id, _) = con_una_sessione(d.path());
    // L'ultimo evento delle risorse arriva subito a chi si iscrive. Le risorse si rimandano solo
    // quando cambiano in modo visibile: la sessione di prova (`cat`) può pesare meno di 1 MB e non
    // cambiarle (Linux, i Mac di GitHub), quindi qui non si aspetta un secondo evento. La memoria
    // delle sessioni la provano `misure::tests`.
    let mut altro = Cliente::nuovo(d.path());
    altro.manda(&Richiesta::Iscriviti);
    let r = altro.aspetta(S, |e| matches!(e, Evento::Risorse { .. }));
    let Some(Evento::Risorse { memoria_gb, libera_pct, .. }) = r else { panic!("{r:?}") };
    assert!(memoria_gb >= 1 && libera_pct <= 100, "{memoria_gb} {libera_pct} (sessione {id})");
    // Chi arriva dopo le riceve subito.
    let mut tardi = Cliente::nuovo(d.path());
    tardi.manda(&Richiesta::Iscriviti);
    assert!(tardi.aspetta(S, |e| matches!(e, Evento::Risorse { .. })).is_some());
    cu.ferma();
}

/// «Nel terminale»: la domanda torna al terminale subito, senza decisione.
#[test]
fn lasciata_al_terminale() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let evento = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Colore?", "header": "Colore", "options": [{"label": "Blu"}, {"label": "Rosso"}]}
    ]}});
    let filo = attendi(d.path(), id, &segreto, evento);
    let info = richiesta_aperta(&mut c);
    let prima = std::time::Instant::now();
    c.manda(&Richiesta::Lascia { richiesta: info.richiesta });
    assert_eq!(filo.join().unwrap().trim(), "");
    assert!(prima.elapsed() < Duration::from_secs(3));
    cu.ferma();
}

// ---- Mockup ----

fn variante(nome: &str) -> protocollo::Variante {
    protocollo::Variante { nome: nome.into(), url: "http://localhost:5173/".into() }
}

/// Manda il mockup dalla porta dei segnali, come `regia mcp`; il filo dà la risposta.
fn mostra(d: &Path, id: u64, segreto: &str, varianti: Vec<protocollo::Variante>) -> std::thread::JoinHandle<Option<Evento>> {
    let (d, segreto) = (d.to_path_buf(), segreto.to_string());
    std::thread::spawn(move || {
        let mut h = segnali(&d);
        h.manda(&Richiesta::Mockup { id, segreto, varianti, domanda: "Quale?".into() });
        h.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::RispostaMockup { .. } | Evento::Errore { .. }))
    })
}

fn mockup_aperto(c: &mut Cliente) -> protocollo::InfoMockup {
    match c.aspetta(S, |e| matches!(e, Evento::MockupAperto { .. })) {
        Some(Evento::MockupAperto { info }) => info,
        altro => panic!("{altro:?}"),
    }
}

/// Chi scrive nel terminale invece che nel pannello ha risposto: la chiamata non resta appesa.
#[test]
fn un_messaggio_nel_terminale_risponde_al_mockup() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let mockup = mockup_aperto(&mut c).mockup;
    // Un Invio a vuoto o un testo non ancora inviato non sono una risposta.
    tasti(&mut c, id, "\r");
    tasti(&mut c, id, "la prima");
    assert!(c.aspetta(Duration::from_millis(700), |e| matches!(e, Evento::MockupChiuso { .. })).is_none());
    tasti(&mut c, id, "\r");
    assert!(c.aspetta(S, |e| matches!(e, Evento::MockupChiuso { mockup: n, risposto: true } if *n == mockup)).is_some());
    match filo.join().unwrap() {
        Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), nota: Some(nota) }) => assert!(nota.contains("terminale"), "{nota}"),
        altro => panic!("{altro:?}"),
    }
    cu.ferma();
}

/// La porta la sceglie il sistema. Il server la comunica solo quando è in ascolto.
const SERVER_MOCKUP: &str = r#"
import os, signal, socket, time
if os.path.exists("ignora-term"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
def ascolta(nome):
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    s.listen()
    with open(nome, "w") as f:
        print(s.getsockname()[1], file=f)
    return s
altra = ascolta("altra-porta")
principale = ascolta("porta")
time.sleep(60)
"#;

fn altra_variante(d: &Path) -> protocollo::Variante {
    let porta: u16 = std::fs::read_to_string(d.join("altra-porta")).unwrap().trim().parse().unwrap();
    protocollo::Variante { nome: "C".into(), url: format!("http://localhost:{porta}/") }
}

fn porta_server(d: &Path) -> u16 {
    let fine = Instant::now() + S;
    loop {
        if let Some(porta) = std::fs::read_to_string(d.join("porta")).ok().and_then(|s| s.trim().parse().ok()) {
            return porta;
        }
        assert!(Instant::now() < fine, "il server del mockup non è partito");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn decidi_server(d: &Path, c: &mut Cliente, id: u64, segreto: &str, porta: u16, esito: protocollo::EsitoMockup) -> Option<String> {
    let b = protocollo::Variante { nome: "B".into(), url: format!("http://127.0.0.1:{porta}/") };
    let filo = mostra(d, id, segreto, vec![variante("A"), b]);
    let info = mockup_aperto(c);
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: esito.clone(), foto: None });
    match filo.join().unwrap() {
        Some(Evento::RispostaMockup { esito: Ok(e), nota }) if e == esito => nota,
        altro => panic!("risposta al mockup: {altro:?}"),
    }
}

fn avvia_server_del_mockup(d: &Path) -> (Custode, Cliente, u64, String, u16) {
    std::fs::write(d.join("server.py"), SERVER_MOCKUP).unwrap();
    // Il custode chiude tutto il gruppo della shell anche se la prova fallisce.
    let cu = avvia(d, "echo SEGRETO=$REGIA_SEGRETO; if test -f server.py; then python3 -I server.py; echo SERVER_USCITO; fi; exec cat");
    let mut c = Cliente::nuovo(d);
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d);
    let segreto = segreto_di(&mut c, id);
    (cu, c, id, segreto, porta_server(d))
}

fn con_server_del_mockup(d: &Path) -> (Custode, Cliente, u64, String, u16) {
    let (cu, mut c, id, segreto, porta) = avvia_server_del_mockup(d);
    c.manda(&Richiesta::SpegniServerMockup { attivo: true });
    (cu, c, id, segreto, porta)
}

#[test]
fn mockup_non_spegne_prima_dell_impostazione_della_finestra() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = avvia_server_del_mockup(d.path());
    let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
    assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_none());
    std::net::TcpStream::connect(("127.0.0.1", porta)).expect("manca l'impostazione della finestra");
    cu.ferma();
}

#[test]
fn mockup_spegne_il_server_figlio_solo_all_approvazione() {
    use protocollo::EsitoMockup::*;
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    for esito in [Modifica { variante: "B".into(), commento: "Più aria".into() }, Rimandato] {
        assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_none());
        std::net::TcpStream::connect(("127.0.0.1", porta)).expect("il server serve ancora");
    }
    let nota = decidi_server(d.path(), &mut c, id, &segreto, porta, Approvato { variante: "B".into() });
    assert_eq!(nota, Some(format!("Server di sviluppo sulla porta {porta} fermato.")));
    // La shell riprende dopo aver raccolto il figlio: non deve morire con lui.
    aspetta_testo(&mut c, id, "SERVER_USCITO");
    cu.ferma();
}

#[test]
fn mockup_termina_il_figlio_che_ignora_sigterm_senza_ritardare_la_risposta() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("ignora-term"), "").unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
    let inizio = Instant::now();
    assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_some());
    std::net::TcpStream::connect(("127.0.0.1", porta)).expect("risposta prima di SIGKILL");
    assert!(c.aspetta(Duration::from_secs(6), |e| testo(e).contains("SERVER_USCITO")).is_some());
    assert!(inizio.elapsed() >= Duration::from_secs(3), "SIGKILL prematuro");
    cu.ferma();
}

#[test]
fn mockup_non_spegne_una_porta_usata_da_un_altra_sessione() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    let altra = apri_sotto(&mut c, d.path(), "altra");
    let condivisa = protocollo::Variante { nome: "C".into(), url: format!("http://localhost:{porta}/altra") };
    let altro_segreto = segreto_di(&mut c, altra);
    for v in [condivisa, altra_variante(d.path())] {
        let filo = mostra(d.path(), altra, &altro_segreto, vec![variante("A"), v]);
        let aperto = mockup_aperto(&mut c);
        let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
        assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_none());
        std::net::TcpStream::connect(("127.0.0.1", porta)).expect("l'altro mockup usa ancora il server");
        c.manda(&Richiesta::RispondiMockup { mockup: aperto.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
        filo.join().unwrap();
    }
    cu.ferma();
}

#[test]
fn mockup_niente_sigkill_se_nel_frattempo_un_altro_mockup_usa_il_server() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("ignora-term"), "").unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
    assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_some());
    let filo = mostra(d.path(), id, &segreto, vec![altra_variante(d.path())]);
    let aperto = mockup_aperto(&mut c);
    assert!(c.aspetta(S, |e| testo(e).contains("SERVER_USCITO")).is_none());
    std::net::TcpStream::connect(("127.0.0.1", porta)).expect("il nuovo mockup usa lo stesso processo");
    c.manda(&Richiesta::RispondiMockup { mockup: aperto.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    filo.join().unwrap();
    cu.ferma();
}

#[test]
fn mockup_non_spegne_il_server_se_disattivato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    c.manda(&Richiesta::SpegniServerMockup { attivo: false });
    let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
    assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_none());
    std::net::TcpStream::connect(("127.0.0.1", porta)).expect("spegnimento disattivato");
    cu.ferma();
}

#[test]
fn regia_mockup_stampa_la_nota_del_server() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    let mut regia = std::process::Command::new(env!("CARGO_BIN_EXE_regia"));
    regia.args(["mockup", "--domanda", "Va bene?", &format!("A=http://localhost:{porta}/")])
        .env("REGIA_SESSIONE", id.to_string())
        .env("REGIA_SEGRETO", segreto)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"));
    let filo = std::thread::spawn(move || regia.output().unwrap());
    let info = mockup_aperto(&mut c);
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "A".into() }, foto: None });
    let risposta = filo.join().unwrap();
    assert!(risposta.status.success(), "{risposta:?}");
    let dati: serde_json::Value = serde_json::from_slice(&risposta.stdout).unwrap();
    assert_eq!(dati["esito"], "approvato");
    assert_eq!(dati["nota"], format!("Server di sviluppo sulla porta {porta} fermato."));
    cu.ferma();
}

#[test]
fn mockup_non_spegne_un_server_estraneo() {
    struct Server(std::process::Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    c.manda(&Richiesta::SpegniServerMockup { attivo: true });
    let mut server = Server(std::process::Command::new("python3").args(["-I", "-c", SERVER_MOCKUP]).current_dir(d.path()).spawn().unwrap());
    let porta = porta_server(d.path());
    let esito = protocollo::EsitoMockup::Approvato { variante: "B".into() };
    assert!(decidi_server(d.path(), &mut c, id, &segreto, porta, esito).is_none());
    assert!(server.0.try_wait().unwrap().is_none());
    std::net::TcpStream::connect(("127.0.0.1", porta)).expect("il server estraneo resta in ascolto");
    cu.ferma();
}

#[test]
fn all_avvio_pulisce_le_foto_dei_mockup() {
    let d = tempfile::tempdir().unwrap();
    let cartella = d.path().join("foto-mockup");
    std::fs::create_dir(&cartella).unwrap();
    let vecchia = cartella.join("m1-1000.png");
    std::fs::File::create(&vecchia).unwrap().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1)).unwrap();
    let cu = avvia(d.path(), "cat");
    assert!(!vecchia.exists());
    cu.ferma();
}

#[test]
fn mockup_approvato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = mostra(d.path(), id, &segreto, vec![variante("A"), variante("B")]);
    let info = mockup_aperto(&mut c);
    assert_eq!((info.id, info.varianti.len()), (id, 2));
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "B".into() }, foto: Some("m1-123.png".into()) });
    assert_eq!(
        filo.join().unwrap(),
        Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Approvato { variante: "B".into() }), nota: None })
    );
    assert!(c.aspetta(S, |e| matches!(e, Evento::MockupChiuso { risposto: true, .. })).is_some());
    cu.ferma();
}

#[test]
fn mockup_con_modifica() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let info = mockup_aperto(&mut c);
    let esito = protocollo::EsitoMockup::Modifica { variante: "A".into(), commento: "Più aria\x1b[2J\ntra i blocchi".into() };
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito, foto: Some("../fuori.png".into()) });
    let atteso = protocollo::EsitoMockup::Modifica { variante: "A".into(), commento: "Più aria[2J\ntra i blocchi".into() };
    assert_eq!(filo.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(atteso), nota: None }));
    cu.ferma();
}

/// La chiamata si interrompe: il mockup si chiude e una risposta successiva non vale.
#[test]
fn chiamata_interrotta_niente_consegna() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Mockup { id, segreto, varianti: vec![variante("A")], domanda: "Quale?".into() });
    let info = mockup_aperto(&mut c);
    drop(h);
    assert!(c.aspetta(Duration::from_secs(3), |e| matches!(e, Evento::MockupChiuso { mockup, risposto: false } if *mockup == info.mockup)).is_some());
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    cu.ferma();
}

#[test]
fn mockup_dalla_porta_segnali_non_si_risponde() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let filo = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let info = mockup_aperto(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::SpegniServerMockup { attivo: false });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    h.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "A".into() }, foto: None });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert_eq!(filo.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), nota: None }));
    cu.ferma();
}

#[test]
fn due_sessioni_due_mockup() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, a, sa) = con_una_sessione(d.path());
    let altra = d.path().join("altra");
    std::fs::create_dir_all(&altra).unwrap();
    let b = apri(&mut c, &altra);
    let sb = segreto_di(&mut c, b);
    let fa = mostra(d.path(), a, &sa, vec![variante("A")]);
    let ia = mockup_aperto(&mut c);
    let fb = mostra(d.path(), b, &sb, vec![variante("B")]);
    let ib = mockup_aperto(&mut c);
    assert_eq!((ia.id, ib.id), (a, b));
    c.manda(&Richiesta::RispondiMockup { mockup: ib.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "B".into() }, foto: None });
    c.manda(&Richiesta::RispondiMockup { mockup: ia.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert_eq!(fb.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Approvato { variante: "B".into() }), nota: None }));
    assert_eq!(fa.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), nota: None }));
    cu.ferma();
}

#[test]
fn con_un_mockup_non_va_nella_pila() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    ferma(d.path(), id, &segreto);
    let filo = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let info = mockup_aperto(&mut c);
    assert!(c.aspetta(Duration::from_secs(4), |e| matches!(e, Evento::Pila { in_pila: true, .. } | Evento::Standby { .. })).is_none());
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert!(filo.join().unwrap().is_some());
    cu.ferma();
}

/// Chi aspetta un mockup, un'altra sessione o un deploy non resta fermo: Claude Code porta la
/// chiamata in sottofondo. Con 0 il turno si bloccava fino alla risposta dell'utente.
#[test]
fn le_chiamate_che_aspettano_vanno_in_sottofondo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SOTTOFONDO=$CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS.; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    aspetta_testo(&mut c, id, "SOTTOFONDO=3000.");
    cu.ferma();
}

/// Col mockup in sottofondo il turno finisce: la domanda di un'altra sessione si consegna senza
/// aspettare che l'utente risponda al mockup, che resta aperto.
#[test]
fn un_mockup_in_attesa_non_ferma_le_domande_delle_altre() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "a");
    let sa = segreto_di(&mut c, a);
    let b = apri_sotto(&mut c, d.path(), "b");
    let sb = segreto_di(&mut c, b);
    let filo = mostra(d.path(), b, &sb, vec![variante("A")]);
    let info = mockup_aperto(&mut c);
    ferma(d.path(), b, &sb);
    let mut h = segnali(d.path());
    let argomenti = serde_json::json!({"sessione": b, "domanda": "Che formato hanno le date?"});
    h.manda(&Richiesta::Strumento { id: a, segreto: sa, nome: "chiedi_a_sessione".into(), argomenti });
    aspetta_di_seguito(&mut c, b, "Che formato hanno le date?");
    assert!(!filo.is_finished(), "il mockup aspetta ancora");
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    assert_eq!(filo.join().unwrap(), Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), nota: None }));
    cu.ferma();
}

/// Codex non porta le chiamate in sottofondo: lo fa il custode. La chiamata torna dopo pochi secondi
/// e la risposta, quando c'è, arriva come messaggio.
#[test]
fn codex_non_resta_fermo_su_mockup_e_domande() {
    let d = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![repo.path().to_owned()] });
    let progetto = repo.path().join("progetto");
    std::fs::create_dir(&progetto).unwrap();
    c.manda(&Richiesta::ApriProfilo { cartella: progetto, profilo: "codex".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    assert!(info.codex);
    let (s, seg) = (info.id, segreto_di(&mut c, info.id));
    let b = apri_sotto(&mut c, repo.path(), "b");
    let sb = segreto_di(&mut c, b);

    let filo = mostra(d.path(), s, &seg, vec![variante("A")]);
    let aperto = mockup_aperto(&mut c);
    let Some(Evento::RispostaMockup { esito: Ok(protocollo::EsitoMockup::Rimandato), nota: Some(nota) }) = filo.join().unwrap() else { panic!("non torna") };
    assert_eq!(nota, custode::mcp::IN_SOSPESO);
    ferma(d.path(), s, &seg);
    c.manda(&Richiesta::RispondiMockup { mockup: aperto.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "A".into() }, foto: None });
    aspetta_di_seguito(&mut c, s, "L'utente ha approvato la variante «A»");

    let r = strumento(d.path(), s, &seg, "chiedi_a_sessione", serde_json::json!({"sessione": b, "domanda": "Che formato?"})).unwrap();
    assert_eq!(r["in_sospeso"], true, "{r}");
    ferma(d.path(), b, &sb);
    let schermo = aspetta_di_seguito(&mut c, b, "Che formato?");
    let senza: String = schermo.split_whitespace().collect();
    let n: u64 = senza.split("Domanda").nth(1).unwrap().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
    // La consegna segna la domanda come arrivata un attimo dopo averla scritta.
    std::thread::sleep(Duration::from_millis(700));
    strumento(d.path(), b, &sb, "rispondi_a_sessione", serde_json::json!({"domanda": n, "risposta": "ISO 8601"})).unwrap();
    ferma(d.path(), s, &seg);
    aspetta_di_seguito(&mut c, s, "ISO 8601");
    cu.ferma();
}

/// Aprire sessioni è l'unica cosa per cui il coordinatore chiede: lo fa Claude nel suo terminale.
#[test]
fn il_coordinatore_non_ha_il_permesso_di_aprire_sessioni() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (k, _) = coordinatore(&mut c);
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join(format!("sessioni/{k}/impostazioni.json"))).unwrap()).unwrap();
    let consentiti = v["permissions"]["allow"].to_string();
    assert!(consentiti.contains("mcp__regia__leggi_schermo"), "{consentiti}");
    assert!(!consentiti.contains("apri_sessione") && !consentiti.contains("\"mcp__regia\""), "{consentiti}");
    cu.ferma();
}

#[test]
fn url_non_ammesso_spiegato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, _c, id, segreto) = con_una_sessione(d.path());
    let fuori = protocollo::Variante { nome: "A".into(), url: "https://example.com/".into() };
    match mostra(d.path(), id, &segreto, vec![fuori]).join().unwrap() {
        Some(Evento::RispostaMockup { esito: Err(m), .. }) => assert!(m.contains("non locale"), "{m}"),
        altro => panic!("{altro:?}"),
    }
    cu.ferma();
}

#[test]
fn claude_con_il_server_mcp() {
    let v: serde_json::Value = serde_json::from_str(&custode::server::configurazione_mcp(Path::new("/a b/regia"))).unwrap();
    assert_eq!(v["mcpServers"]["regia"]["command"], "/a b/regia");
    assert_eq!(v["mcpServers"]["regia"]["args"][0], "mcp");
}

/// `regia mcp` come lo avvia Claude Code: inizializza, elenca, chiama; la finestra approva.
#[test]
fn regia_mcp_dal_vero() {
    use std::io::{BufRead, Write};
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto, porta) = con_server_del_mockup(d.path());
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("mcp")
        .env("REGIA_SESSIONE", id.to_string())
        .env("REGIA_SEGRETO", &segreto)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
        .env("REGIA_AVANZAMENTO_S", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut dentro = p.stdin.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
    let fuori = p.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(fuori).lines().map_while(Result::ok) {
            let _ = tx.send(serde_json::from_str(&l).unwrap());
        }
    });
    let mut manda = |v: serde_json::Value| writeln!(dentro, "{v}").unwrap();
    manda(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"prova","version":"1"}}}));
    assert_eq!(rx.recv_timeout(S).unwrap()["result"]["serverInfo"]["name"], "regia");
    manda(serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    manda(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    assert_eq!(rx.recv_timeout(S).unwrap()["result"]["tools"][0]["name"], "mostra_mockup");
    manda(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"mostra_mockup","_meta":{"progressToken":"t"},
        "arguments":{"varianti":[{"nome":"A","url":format!("http://localhost:{porta}/")}],"domanda":"Va bene?"}}}));
    let info = mockup_aperto(&mut c);
    // Mentre aspetta, risponde ancora ai ping e manda l'avanzamento.
    manda(serde_json::json!({"jsonrpc":"2.0","id":4,"method":"ping"}));
    let mut visti = Vec::new();
    while visti.len() < 2 {
        visti.push(rx.recv_timeout(Duration::from_secs(4)).unwrap());
    }
    assert!(visti.iter().any(|v| v["id"] == 4));
    assert!(visti.iter().any(|v| v["method"] == "notifications/progress" && v["params"]["progressToken"] == "t"));
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "A".into() }, foto: None });
    let r = loop {
        let v = rx.recv_timeout(S).unwrap();
        if v["id"] == 3 {
            break v;
        }
    };
    assert_eq!(r["result"]["structuredContent"]["esito"], "approvato");
    let nota = format!("Server di sviluppo sulla porta {porta} fermato.");
    assert_eq!(r["result"]["structuredContent"]["nota"], nota);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains(&nota));
    drop(manda);
    // Claude chiude lo stdin: `regia mcp` finisce.
    drop(dentro);
    assert!(p.wait().unwrap().success());
    cu.ferma();
}

/// Claude annulla la chiamata: il mockup si chiude senza consegna.
#[test]
fn regia_mcp_annullato() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("mcp")
        .env("REGIA_SESSIONE", id.to_string())
        .env("REGIA_SEGRETO", &segreto)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut dentro = p.stdin.take().unwrap();
    writeln!(dentro, "{}", serde_json::json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"mostra_mockup",
        "arguments":{"varianti":[{"nome":"A","url":"http://localhost/"}],"domanda":"?"}}})).unwrap();
    let info = mockup_aperto(&mut c);
    writeln!(dentro, "{}", serde_json::json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}})).unwrap();
    assert!(c.aspetta(Duration::from_secs(3), |e| matches!(e, Evento::MockupChiuso { mockup, risposto: false } if *mockup == info.mockup)).is_some());
    drop(dentro);
    assert!(p.wait().unwrap().success());
    cu.ferma();
}

/// Jarvis CCode non raggiungibile: la chiamata risponde con un errore, non resta appesa.
#[test]
fn regia_mcp_senza_custode_risponde() {
    use std::io::{BufRead, Write};
    let d = tempfile::tempdir().unwrap();
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("mcp")
        .env("REGIA_SESSIONE", "1")
        .env("REGIA_SEGRETO", "x")
        .env("REGIA_SEGNALI", d.path().join("manca.sock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut dentro = p.stdin.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
    let fuori = p.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(fuori).lines().map_while(Result::ok) {
            let _ = tx.send(serde_json::from_str(&l).unwrap());
        }
    });
    writeln!(dentro, "{}", serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"mostra_mockup",
        "arguments":{"varianti":[{"nome":"A","url":"http://localhost/"}],"domanda":"?"}}})).unwrap();
    let r = rx.recv_timeout(Duration::from_secs(5)).expect("una risposta");
    assert_eq!((r["id"].clone(), r["result"]["isError"].clone()), (serde_json::json!(5), serde_json::json!(true)));
    drop(dentro);
    assert!(p.wait().unwrap().success());
}

/// Annullata subito dopo la chiamata: il mockup non resta aperto e nessuna risposta arriva.
#[test]
fn regia_mcp_annullato_subito() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .arg("mcp")
        .env("REGIA_SESSIONE", id.to_string())
        .env("REGIA_SEGRETO", &segreto)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut dentro = p.stdin.take().unwrap();
    let chiama = serde_json::json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"mostra_mockup",
        "arguments":{"varianti":[{"nome":"A","url":"http://localhost/"}],"domanda":"?"}}});
    let annulla = serde_json::json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}});
    dentro.write_all(format!("{chiama}\n{annulla}\n").as_bytes()).unwrap();
    // Se si è aperto, deve chiudersi da sé.
    if let Some(Evento::MockupAperto { info }) = c.aspetta(Duration::from_secs(2), |e| matches!(e, Evento::MockupAperto { .. })) {
        assert!(
            c.aspetta(Duration::from_secs(3), |e| matches!(e, Evento::MockupChiuso { mockup, .. } if *mockup == info.mockup)).is_some(),
            "mockup rimasto aperto dopo l'annullamento"
        );
    }
    drop(dentro);
    let out = p.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty(), "risposta dopo l'annullamento");
    cu.ferma();
}

// ---- Terminale libero ----

/// Custode di prova con zsh e una cartella di file di zsh vuota (niente configurazione dell'utente).
fn custode_con_zsh(d: &Path) -> Custode {
    custode_con_zsh_e_tempi(d, Default::default())
}

fn custode_con_zsh_e_tempi(d: &Path, tempi: custode::Tempi) -> Custode {
    let zdot = d.join("zdot-utente");
    std::fs::create_dir_all(&zdot).unwrap();
    std::fs::write(zdot.join(".zshrc"), "PROMPT='utente> '\n").unwrap();
    Custode::avvia(Config {
        dati: d.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi,
        radici: vec![],
        libera: custode::Libera { shell: "/bin/zsh".into(), zdotdir: Some(zdot) },
        ponte: Default::default(),
    })
    .expect("avvio")
}

fn apri_libero(c: &mut Cliente, da: u64, comando: &str) -> protocollo::Info {
    c.manda(&Richiesta::ApriLibero { da, comando: comando.into(), avvia: false });
    match c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.libera) || matches!(e, Evento::Errore { .. })) {
        Some(Evento::Aperta { info }) => info,
        altro => panic!("terminale libero: {altro:?}"),
    }
}

/// Il comando è nella riga della shell ma non parte: parte con l'Invio dell'utente.
#[test]
fn terminale_libero_comando_scritto_non_eseguito() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    // Un a capo dentro il comando non deve diventare un Invio.
    let info = apri_libero(&mut c, id, "echo PRIMA$((6*7))\necho SECONDA$((2*3))");
    assert_eq!(info.cartella.file_name(), d.path().file_name());
    aspetta_testo(&mut c, info.id, "utente> echo PRIMA$((6*7))");
    std::thread::sleep(Duration::from_millis(800));
    let ora = schermo_ora(&mut c, info.id);
    assert!(!ora.contains("PRIMA42") && !ora.contains("SECONDA6"), "eseguito senza Invio:\n{ora}");
    tasti(&mut c, info.id, "\r");
    aspetta_testo(&mut c, info.id, "PRIMA42");
    cu.ferma();
}

/// Con `avvia` parte senza Invio. Quando non serve più il terminale si chiude da solo; non se ha la
/// tastiera, se il comando gira ancora o se l'ha aperto l'utente.
#[test]
fn il_comando_avviato_e_la_pulizia_dei_terminali() {
    let d = tempfile::tempdir().unwrap();
    let tempi = custode::Tempi { giro: Duration::from_millis(200), terminale: Duration::from_secs(2), ..Default::default() };
    let cu = custode_con_zsh_e_tempi(d.path(), tempi);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let avvia = |c: &mut Cliente, comando: &str| {
        c.manda(&Richiesta::ApriLibero { da: id, comando: comando.into(), avvia: true });
        match c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.libera)) {
            Some(Evento::Aperta { info }) => info.id,
            altro => panic!("{altro:?}"),
        }
    };
    c.manda(&Richiesta::ApriServizio { cartella: Some(d.path().to_path_buf()) });
    let Some(Evento::Aperta { info: mio }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.libera)) else { panic!("terminale") };
    let occupato = avvia(&mut c, "echo VIA$((6*7)); sleep 300");
    aspetta_testo(&mut c, occupato, "VIA42");
    let in_uso = avvia(&mut c, "echo USO$((6*7))");
    c.manda(&Richiesta::Ferma { id: in_uso, ferma: true });
    aspetta_testo(&mut c, in_uso, "USO42");
    let finito = avvia(&mut c, "echo FINE$((6*7))");
    aspetta_testo(&mut c, finito, "FINE42");
    let uscita = |c: &mut Cliente, t| match c.aspetta(t, |e| matches!(e, Evento::Uscita { .. })) {
        Some(Evento::Uscita { id }) => Some(id),
        _ => None,
    };
    assert_eq!(uscita(&mut c, S), Some(finito));
    assert_eq!(uscita(&mut c, Duration::from_secs(3)), None, "gli altri servono ancora");
    // Lasciata la tastiera, tocca anche a quello.
    c.manda(&Richiesta::Ferma { id: in_uso, ferma: false });
    assert_eq!(uscita(&mut c, S), Some(in_uso));
    // Interrotto il comando, la shell torna al prompt.
    tasti(&mut c, occupato, "\u{3}");
    assert_eq!(uscita(&mut c, S), Some(occupato));
    assert_eq!(uscita(&mut c, Duration::from_secs(3)), None);
    assert!(!schermo_ora(&mut c, mio.id).is_empty(), "quello dell'utente lo chiude l'utente");
    cu.ferma();
}

/// Il consiglio del coordinatore va nel prompt senza Invio, oppure si toglie; il prompt successivo
/// lo supera.
#[test]
fn il_consiglio_si_usa_o_si_toglie() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    let consiglia = |c: &mut Cliente, testo: &str| {
        strumento(d.path(), k, &seg_k, "aggiorna_scheda", serde_json::json!({"id": s, "compito": "login", "consiglio": testo})).unwrap();
        assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { scheda, .. } if scheda.consiglio == testo)).is_some());
    };
    let tolto = |c: &mut Cliente| c.aspetta(S, |e| matches!(e, Evento::Scheda { id, scheda } if *id == s && scheda.consiglio.is_empty() && scheda.compito == "login")).is_some();
    consiglia(&mut c, "Da togliere");
    c.manda(&Richiesta::TogliConsiglio { id: s });
    assert!(tolto(&mut c));
    consiglia(&mut c, "Verifica la CI");
    c.manda(&Richiesta::UsaConsiglio { id: s });
    assert!(tolto(&mut c));
    aspetta_testo(&mut c, s, "Verifica la CI");
    std::thread::sleep(Duration::from_millis(600));
    let ora = schermo_ora(&mut c, s);
    assert!(ora.matches("Verifica la CI").count() == 1 && !ora.contains("Da togliere"), "inviato, o quello tolto:\n{ora}");
    // Con una bozza nel prompt non si mescola e resta.
    consiglia(&mut c, "Un altro");
    c.manda(&Richiesta::UsaConsiglio { id: s });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("Consiglio non inserito"))).is_some());
    segnali(d.path()).manda(&Richiesta::Segnale { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "vai"}) });
    assert!(tolto(&mut c), "superato dal prompt");
    cu.ferma();
}

/// I terminali di servizio non dipendono da una sessione e possono essere più di uno.
#[test]
fn terminali_di_servizio_senza_sessioni() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let mut id = Vec::new();
    for nome in ["a", "b"] {
        let cartella = d.path().join(nome);
        std::fs::create_dir(&cartella).unwrap();
        c.manda(&Richiesta::ApriServizio { cartella: Some(cartella.clone()) });
        let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. })) else { panic!("terminale {nome}") };
        assert!(info.libera && info.nome == nome, "{info:?}");
        id.push(info.id);
    }
    for (i, nome) in id.iter().zip(["a", "b"]) {
        aspetta_testo(&mut c, *i, "utente>");
        tasti(&mut c, *i, "echo SONO-${PWD:t}\r");
        aspetta_testo(&mut c, *i, &format!("SONO-{nome}"));
    }
    rifiuto(&mut c, Richiesta::ApriServizio { cartella: Some(d.path().join("manca")) }, "cartella");
    // Una sessione non può aprirsi una shell fuori dalla gabbia.
    rifiuto(&mut segnali(d.path()), Richiesta::ApriServizio { cartella: None }, "solo segnali");
    cu.ferma();
}

/// La shell trova la cronologia dell'utente, non una nuova nella cartella di passaggio, e sa
/// scrivere gli accenti anche se il custode è partito senza lingua.
#[cfg(target_os = "macos")]
#[test]
fn il_terminale_libero_ha_la_cronologia_e_la_lingua_dell_utente() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriServizio { cartella: Some(d.path().to_path_buf()) });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. })) else { panic!("terminale") };
    aspetta_testo(&mut c, info.id, "utente>");
    tasti(&mut c, info.id, "touch perché; ls; echo STORIA=${HISTFILE:h:t} CARTELLA=${ZDOTDIR:t}\r");
    aspetta_testo(&mut c, info.id, "STORIA=zdot-utente CARTELLA=zdot-utente");
    let ora = schermo_ora(&mut c, info.id);
    assert!(ora.lines().filter(|r| r.contains("perché")).count() > 1 && !ora.contains("perch?"), "{ora}");
    cu.ferma();
}

/// Non va nello stato salvato, non va nella pila, e resta se la sessione d'origine esce.
#[test]
fn terminale_libero_non_salvato_ne_in_pila() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let info = apri_libero(&mut c, id, "ls");
    sospensione_rifiutata(&mut c, info.id, "terminale libero");
    c.manda(&Richiesta::MinutiPila { minuti: 0 });
    c.manda(&Richiesta::Chiudi { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: u } if *u == id)).is_some());
    assert!(c.aspetta(Duration::from_secs(3), |e| matches!(e, Evento::Uscita { id: u } if *u == info.id) || matches!(e, Evento::Pila { id: u, .. } if *u == info.id)).is_none());
    let stato = std::fs::read_to_string(d.path().join("stato.json")).unwrap_or_default();
    assert!(!stato.contains(&format!("\"id\":{}", info.id)) && !stato.contains(&format!("\"id\": {}", info.id)), "{stato}");
    cu.ferma();
}

/// Lo schermo intero della sessione, adesso.
fn schermo_ora(c: &mut Cliente, id: u64) -> String {
    c.manda(&Richiesta::Schermo { id });
    c.aspetta(S, |e| matches!(e, Evento::Righe { id: x, completo: true, .. } if *x == id)).map(|e| testo(&e)).unwrap_or_default()
}

/// Il terminale libero non ha un segreto valido: con il segreto vuoto la porta dei segnali rifiuta.
#[test]
fn terminale_libero_senza_segreto() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let info = apri_libero(&mut c, id, "ls");
    let mut h = segnali(d.path());
    h.manda(&Richiesta::CercaDa { id: info.id, segreto: String::new(), testo: "".into() });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    h.manda(&Richiesta::Segnale { id: info.id, segreto: String::new(), evento: serde_json::json!({"hook_event_name": "Stop"}) });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    cu.ferma();
}

// ---- Schede ----

#[test]
fn schede_salvate_e_mandate() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "rifai il menu"}) });
    let e = c.aspetta(S, |e| matches!(e, Evento::Scheda { id: x, .. } if *x == id));
    assert!(matches!(&e, Some(Evento::Scheda { scheda, .. }) if scheda.ultimo_prompt == "rifai il menu"), "{e:?}");
    cu.ferma();
    // Dopo il riavvio la scheda arriva a chi si iscrive.
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let e = c.aspetta(S, |e| matches!(e, Evento::Scheda { id: x, .. } if *x == id));
    assert!(matches!(&e, Some(Evento::Scheda { scheda, .. }) if scheda.ultimo_prompt == "rifai il menu"), "{e:?}");
    cu.ferma();
}

// ---- Ripresa di un turno interrotto dall'ibernazione ----

#[test]
fn ibernazione_con_domanda_permesso_e_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let (coord, _) = coordinatore(&mut c);
    let domanda = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
        {"question": "Colore?", "header": "Colore", "multiSelect": false, "options": [{"label": "Blu"}, {"label": "Rosso"}]}
    ]}});
    let permesso = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    richiesta_aperta(&mut c);
    let domanda = attendi(d.path(), id, &segreto, domanda);
    richiesta_aperta(&mut c);
    c.manda(&Richiesta::Iberna { subito: true });
    c.aspetta(S, |e| matches!(e, Evento::Ibernazione { restano: 0 })).unwrap();
    cu.ferma();
    assert!(permesso.join().unwrap().trim().is_empty());
    assert!(domanda.join().unwrap().trim().is_empty());
    let cu = avvia(d.path(), "exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let info = richiesta_aperta(&mut c);
    assert_eq!(info.id, id);
    assert!(matches!(info.tipo, protocollo::TipoRichiesta::Domanda { .. }));
    let dopo = c.aspetta(S, |e| matches!(e, Evento::RichiestaAperta { .. } | Evento::StatoCoordinatore { .. }));
    assert!(matches!(dopo, Some(Evento::StatoCoordinatore { id: Some(i), modo: protocollo::ModoCoordinatore::Claude, .. }) if i == coord));
    cu.ferma();
}

/// Nella PTY il testo appare subito, «Ricevuto» solo quando la shell legge l'Invio.
fn dopo_ibernazione(dati: &Path, interrotte: &[u64]) -> (Custode, Cliente) {
    use custode::stato_file::{CoordSalvato, SessioneSalvata, StatoFile};
    let sessioni = [7, 9].into_iter().map(|id| {
        let cartella = dati.join(id.to_string());
        std::fs::create_dir(&cartella).unwrap();
        SessioneSalvata { id, cartella, uuid: uuid::Uuid::new_v4().to_string(), ..Default::default() }
    }).collect();
    let coordinatore = interrotte.contains(&11).then_some(CoordSalvato {
        id: 11, modo: protocollo::ModoCoordinatore::Codex, ..Default::default()
    });
    StatoFile {
        prossimo_id: 12, sessioni, coordinatore, interrotte: interrotte.iter().copied().collect(),
        ..Default::default()
    }.salva(&dati.join("stato.json")).unwrap();
    let cu = avvia(dati, r#"echo SEGRETO=$REGIA_SEGRETO; while IFS= read -r riga; do echo "Ricevuto: $riga"; done"#);
    (cu, iscrivi_dopo_ibernazione(dati, interrotte))
}

fn iscrivi_dopo_ibernazione(dati: &Path, interrotte: &[u64]) -> Cliente {
    let mut c = Cliente::nuovo(dati);
    c.manda(&Richiesta::Iscriviti);
    // L'ordine del regista è unico: dopo l'iscrizione uno schermo delimita gli avvisi iniziali.
    c.manda(&Richiesta::Schermo { id: 7 });
    let mut visti = Vec::new();
    loop {
        match c.aspetta(S, |e| matches!(e, Evento::Interruzione { .. } | Evento::Righe { id: 7, .. })) {
            Some(Evento::Interruzione { id, interrotta: true }) => visti.push(id),
            Some(Evento::Righe { .. }) => break,
            altro => panic!("iscrizione: {altro:?}"),
        }
    }
    visti.sort_unstable();
    assert_eq!(visti, interrotte);
    c
}

fn avviso_tolto(c: &mut Cliente, id: u64) {
    let evento = c.aspetta(S, |e| matches!(e, Evento::Interruzione { .. } | Evento::Errore { .. }));
    assert_eq!(evento, Some(Evento::Interruzione { id, interrotta: false }));
}

#[test]
fn ibernazione_continua_solo_al_clic_per_id_con_invio_separato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c) = dopo_ibernazione(d.path(), &[9]);
    for id in [7, 9] {
        let segreto = segreto_di(&mut c, id);
        ferma_su_prompt(d.path(), &mut c, id, &segreto);
    }
    let prompt = "Sei stato interrotto dall'ibernazione: riprendi da dove eri.";
    rifiuto(&mut c, Richiesta::Continua { id: 7 }, "interrott");
    rifiuto(&mut segnali(d.path()), Richiesta::Continua { id: 9 }, "segnali");
    assert!(!schermo_ora(&mut c, 9).contains(prompt));
    let inizio = Instant::now();
    c.manda(&Richiesta::Continua { id: 9 });
    let e = c.aspetta(S, |e| matches!(e, Evento::Righe { id: 9, .. }) && testo(e).contains(prompt)).unwrap();
    assert!(!testo(&e).contains("Ricevuto"), "testo e Invio sono partiti insieme");
    avviso_tolto(&mut c, 9);
    assert!(inizio.elapsed() >= Duration::from_millis(400));
    aspetta_testo(&mut c, 9, &format!("Ricevuto: {prompt}"));
    assert!(!schermo_ora(&mut c, 7).contains(prompt));
    rifiuto(&mut c, Richiesta::Continua { id: 9 }, "interrott");
    cu.ferma();
}

#[test]
fn ibernazione_continua_ricontrolla_prima_dell_invio_e_non_approva() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c) = dopo_ibernazione(d.path(), &[9]);
    let segreto = segreto_di(&mut c, 9);
    rifiuto(&mut c, Richiesta::Continua { id: 9 }, "noto");
    ferma_su_prompt(d.path(), &mut c, 9, &segreto);
    let mut hook = segnali(d.path());
    c.manda(&Richiesta::Continua { id: 9 });
    c.aspetta(S, |e| testo(e).contains("Sei stato interrotto")).expect("testo prima dell'Invio");
    hook.manda(&Richiesta::Attendi { id: 9, segreto, evento: permesso_bash("ls") });
    let info = richiesta_aperta(&mut c);
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    rifiuto(&mut c, Richiesta::Continua { id: 9 }, "richiesta aperta");
    // Il testo ritirato sparisce quando il terminale ha eseguito la cancellazione, non subito.
    let fino = std::time::Instant::now() + S;
    let mut schermo = schermo_ora(&mut c, 9);
    while schermo.contains("Sei stato interrotto") && std::time::Instant::now() < fino {
        std::thread::sleep(Duration::from_millis(50));
        schermo = schermo_ora(&mut c, 9);
    }
    assert!(!schermo.contains("Ricevuto") && !schermo.contains("Sei stato interrotto"), "{schermo}");
    c.manda(&Richiesta::Lascia { richiesta: info.richiesta });
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { .. })).is_some());
    assert!(matches!(hook.aspetta(S, |_| true), Some(Evento::Decisione { esito: None })));
    c.manda(&Richiesta::IgnoraInterruzione { id: 9 });
    avviso_tolto(&mut c, 9);
    cu.ferma();
}

#[test]
fn ibernazione_in_standby_l_avviso_resta_dopo_la_chiusura_scompare() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c) = dopo_ibernazione(d.path(), &[9]);
    let segreto = segreto_di(&mut c, 9);
    ferma_su_prompt(d.path(), &mut c, 9, &segreto);
    c.manda(&Richiesta::Sospendi { id: 9 });
    c.aspetta(S, |e| matches!(e, Evento::Uscita { id: 9 })).unwrap();
    iscrivi_dopo_ibernazione(d.path(), &[9]);
    c.manda(&Richiesta::Chiudi { id: 9 });
    c.aspetta(S, |e| matches!(e, Evento::FuoriStandby { id: 9 })).unwrap();
    iscrivi_dopo_ibernazione(d.path(), &[]);
    cu.ferma();
}

#[test]
fn ibernazione_la_direttiva_locale_attende_la_scelta_dell_utente() {
    let d = tempfile::tempdir().unwrap();
    let profili = serde_json::json!({ "salvati": [{ "nome": "Server", "tipo": "endpoint", "url": "http://localhost:8080", "modello": "prova" }] });
    std::fs::write(d.path().join("profili.json"), profili.to_string()).unwrap();
    let stato = serde_json::json!({
        "versione": 1, "prossimo_id": 8, "interrotte": [7],
        "sessioni": [{ "id": 7, "cartella": d.path(), "uuid": uuid::Uuid::new_v4().to_string(),
            "locale": { "fornitore": "endpoint", "profilo": "Server", "modello": "prova" }
        }]
    });
    std::fs::write(d.path().join("stato.json"), stato.to_string()).unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = iscrivi_dopo_ibernazione(d.path(), &[7]);
    let segreto = segreto_di(&mut c, 7);
    ferma_su_prompt(d.path(), &mut c, 7, &segreto);
    let (k, seg_k) = coordinatore(&mut c);
    let direttiva = || strumento(d.path(), k, &seg_k, "dai_direttiva", serde_json::json!({"id": 7, "testo": "DIRETTIVA"}));
    assert!(direttiva().is_err());
    assert!(!schermo_ora(&mut c, 7).contains("DIRETTIVA"));
    c.manda(&Richiesta::IgnoraInterruzione { id: 7 });
    avviso_tolto(&mut c, 7);
    direttiva().unwrap();
    aspetta_testo(&mut c, 7, "DIRETTIVA");
    cu.ferma();
}

#[test]
fn ibernazione_continua_apre_il_turno_del_coordinatore_codex() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c) = dopo_ibernazione(d.path(), &[11]);
    c.manda(&Richiesta::Continua { id: 11 });
    avviso_tolto(&mut c, 11);
    c.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    assert!(sessioni.iter().any(|s| s.id == 11 && s.coordinatore && s.sintesi == Sintesi::InProduzione));
    aspetta_testo(&mut c, 11, "Ricevuto: Sei stato interrotto");
    cu.ferma();
}

#[test]
fn ibernazione_ignora_e_un_altro_prompt_cancellano_solo_il_proprio_avviso() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c) = dopo_ibernazione(d.path(), &[7, 9, 11]);
    let segreto = segreto_di(&mut c, 9);
    c.manda(&Richiesta::IgnoraInterruzione { id: 7 });
    avviso_tolto(&mut c, 7);
    assert!(!schermo_ora(&mut c, 7).contains("Sei stato interrotto"));
    let mut hook = segnali(d.path());
    hook.manda(&Richiesta::Segnale { id: 9, segreto, evento: serde_json::json!({
        "hook_event_name": "UserPromptSubmit", "prompt": "passa ad altro"
    }) });
    avviso_tolto(&mut c, 9);
    tasti(&mut c, 11, "anche tu\r");
    avviso_tolto(&mut c, 11);
    cu.ferma();
    let salvato = custode::stato_file::StatoFile::carica(&d.path().join("stato.json"));
    assert_eq!(salvato.sessioni.len(), 2);
    assert!(salvato.interrotte.is_empty());
}

// ---- Coordinatore ----

/// Avvia il coordinatore (nei test è la stessa shell delle sessioni) e ne restituisce id e segreto.
fn coordinatore(c: &mut Cliente) -> (u64, String) {
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false });
    let id = match c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) {
        Some(Evento::Aperta { info }) => info.id,
        altro => panic!("coordinatore: {altro:?}"),
    };
    (id, segreto_di(c, id))
}

fn strumento(dati: &Path, id: u64, segreto: &str, nome: &str, argomenti: serde_json::Value) -> Result<serde_json::Value, String> {
    let mut h = segnali(dati);
    h.manda(&Richiesta::Strumento { id, segreto: segreto.into(), nome: nome.into(), argomenti });
    match h.aspetta(S, |e| matches!(e, Evento::EsitoStrumento { .. } | Evento::Errore { .. })) {
        Some(Evento::EsitoStrumento { esito }) => esito,
        Some(Evento::Errore { messaggio }) => Err(messaggio),
        altro => panic!("strumento {nome}: {altro:?}"),
    }
}

/// Con il lucchetto chiuso `/login` non può riuscire nella gabbia: si apre un terminale dell'utente,
/// che accetta il codice, e poi la sessione riparte con la stessa conversazione.
#[test]
fn accesso_da_una_sessione_bloccata() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let eseguibile = |nome: &str, testo: &str| {
        let p = progetti.path().join(nome);
        std::fs::write(&p, testo).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    // Né la shell né il `claude` dell'utente: l'accesso vero non parte mai.
    let ricevuto = progetti.path().join("ricevuto");
    eseguibile("claude", &format!("#!/bin/sh\necho \"CODICE? $1 $2\"\nread -r c\necho \"$c\" > '{}'\n", ricevuto.display()));
    let shell = eseguibile("shell", &format!("#!/bin/sh\nPATH='{}':/usr/bin:/bin\nshift\nexec /bin/sh \"$@\"\n", progetti.path().display()));
    let cu = Custode::avvia(Config {
        comando: Comando::Programma(programma_con_argomenti(progetti.path())),
        libera: custode::Libera { shell, zdotdir: None },
        ..config(d.path(), "")
    }).unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let nuova = |c: &mut Cliente, nome: &str, sola: bool| {
        let cartella = progetti.path().join(nome);
        std::fs::create_dir_all(&cartella).unwrap();
        c.manda(&if sola { Richiesta::ApriSolaLettura { cartella } } else { Richiesta::Apri { cartella } });
        let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("{nome}") };
        let segreto = segreto_di(c, info.id);
        let conversazione = d.path().join(format!("conversazioni/-{nome}"));
        std::fs::create_dir_all(&conversazione).unwrap();
        std::fs::write(conversazione.join(format!("{}.jsonl", info.uuid)), "{}\n").unwrap();
        ferma_su_prompt(d.path(), c, info.id, &segreto);
        (info, segreto)
    };
    let (libera, seg_libera) = nuova(&mut c, "scrive", false);
    let (chiusa, seg_chiusa) = nuova(&mut c, "legge", true);
    let accedi = |id, segreto: &str, url: &str| strumento(d.path(), id, segreto, "accedi", serde_json::json!({ "url": url }));
    let pagina = "https://claude.com/cai/oauth/authorize?code=true&client_id=x";
    assert!(accedi(chiusa.id, &seg_chiusa, "https://example.com/?dati=segreti").is_err(), "solo la pagina di accesso");
    assert!(accedi(libera.id, &seg_libera, pagina).is_err(), "in scrittura fa da sé");
    rifiuto(&mut segnali(d.path()), Richiesta::Accedi { id: chiusa.id }, "solo segnali");

    // `/login` è un comando locale: nessun hook conferma l'Invio, ma il riavvio non deve aspettarlo.
    tasti(&mut c, chiusa.id, "/login");
    tasti(&mut c, chiusa.id, "\r");
    accedi(chiusa.id, &seg_chiusa, pagina).unwrap();
    let Some(Evento::Accesso { terminale, da }) = c.aspetta(S, |e| matches!(e, Evento::Accesso { .. })) else { panic!("senza terminale") };
    assert_eq!(da, chiusa.id);
    assert!(attesa_ruolo(&mut c, terminale, false).libera);
    aspetta_testo(&mut c, terminale, "CODICE? auth login");
    // Una seconda richiesta torna allo stesso terminale.
    c.manda(&Richiesta::Accedi { id: chiusa.id });
    assert_eq!(c.aspetta(S, |e| matches!(e, Evento::Accesso { .. })), Some(Evento::Accesso { terminale, da }));
    c.manda(&Richiesta::Incolla { id: terminale, testo: "codice#stato".into(), prompt: None });
    tasti(&mut c, terminale, "\r");
    let dopo = attesa_ruolo(&mut c, chiusa.id, true);
    assert_eq!(dopo.uuid, chiusa.uuid);
    assert_eq!(std::fs::read_to_string(&ricevuto).unwrap(), "codice#stato\n");
    aspetta_testo(&mut c, chiusa.id, &format!("ARGOMENTI=--resume {}", chiusa.uuid));
    assert_eq!(segreto_di(&mut c, libera.id), seg_libera, "chi scrive legge già il profilo vero");

    // Un `/login` riuscito in una sessione in scrittura aggiorna anche quelle bloccate.
    let segreto = segreto_di(&mut c, chiusa.id);
    ferma_su_prompt(d.path(), &mut c, chiusa.id, &segreto);
    let riuscito = serde_json::json!({ "hook_event_name": "Notification", "notification_type": "auth_success" });
    segnali(d.path()).manda(&Richiesta::Segnale { id: chiusa.id, segreto: segreto.clone(), evento: riuscito.clone() });
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(segreto_di(&mut c, chiusa.id), segreto, "una sessione bloccata non può dirlo");
    segnali(d.path()).manda(&Richiesta::Segnale { id: libera.id, segreto: seg_libera, evento: riuscito });
    assert_eq!(attesa_ruolo(&mut c, chiusa.id, true).uuid, chiusa.uuid);
    cu.ferma();
}

/// Una domanda di un'altra sessione arrivata con l'accesso scaduto: chi deve rispondere non può, e
/// il riavvio dopo l'accesso non deve aspettare la risposta. Ripartita, la domanda torna.
#[test]
#[cfg(unix)]
fn dopo_l_accesso_riparte_anche_chi_ha_una_domanda_in_sospeso() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        comando: Comando::Programma(programma_con_argomenti(progetti.path())),
        ..config(d.path(), "")
    }).unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let mut nuova = |nome: &str, sola: bool| {
        let cartella = progetti.path().join(nome);
        std::fs::create_dir_all(&cartella).unwrap();
        c.manda(&if sola { Richiesta::ApriSolaLettura { cartella } } else { Richiesta::Apri { cartella } });
        let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("{nome}") };
        let segreto = segreto_di(&mut c, info.id);
        let conversazione = d.path().join(format!("conversazioni/-{nome}"));
        std::fs::create_dir_all(&conversazione).unwrap();
        std::fs::write(conversazione.join(format!("{}.jsonl", info.uuid)), "{}\n").unwrap();
        ferma_su_prompt(d.path(), &mut c, info.id, &segreto);
        (info, segreto)
    };
    let (chiede, seg_chiede) = nuova("scrive", false);
    let (chiusa, seg_chiusa) = nuova("legge", true);
    let (dati, id, seg, altra) = (d.path().to_path_buf(), chiede.id, seg_chiede.clone(), chiusa.id);
    // Chi chiede aspetta più a lungo del solito: in mezzo c'è il riavvio.
    let attesa = std::thread::spawn(move || {
        let mut h = segnali(&dati);
        let argomenti = serde_json::json!({"sessione": altra, "domanda": "Che porta usa?"});
        h.manda(&Richiesta::Strumento { id, segreto: seg, nome: "chiedi_a_sessione".into(), argomenti });
        h.aspetta(S * 8, |e| matches!(e, Evento::EsitoStrumento { .. } | Evento::Errore { .. }))
    });
    aspetta_testo(&mut c, chiusa.id, "Che porta usa?");
    // Il turno parte e finisce con il 401: nessuna risposta.
    for nome in ["UserPromptSubmit", "StopFailure"] {
        std::thread::sleep(Duration::from_millis(500));
        let evento = serde_json::json!({ "hook_event_name": nome, "prompt": "[Jarvis CCode] Domanda" });
        segnali(d.path()).manda(&Richiesta::Segnale { id: chiusa.id, segreto: seg_chiusa.clone(), evento });
    }
    std::thread::sleep(Duration::from_millis(500));
    let riuscito = serde_json::json!({ "hook_event_name": "Notification", "notification_type": "auth_success" });
    segnali(d.path()).manda(&Richiesta::Segnale { id: chiede.id, segreto: seg_chiede, evento: riuscito });
    assert_eq!(attesa_ruolo(&mut c, chiusa.id, true).uuid, chiusa.uuid);
    let segreto = segreto_di(&mut c, chiusa.id);
    assert_ne!(segreto, seg_chiusa);
    ferma_su_prompt(d.path(), &mut c, chiusa.id, &segreto);
    aspetta_testo(&mut c, chiusa.id, "Che porta usa?");
    std::thread::sleep(Duration::from_millis(600));
    let schermo = schermo_ora(&mut c, chiusa.id);
    let n: u64 = schermo.split("(domanda ").nth(1).and_then(|t| t.split(')').next()).and_then(|n| n.trim().parse().ok()).unwrap_or_else(|| panic!("{schermo}"));
    strumento(d.path(), chiusa.id, &segreto, "rispondi_a_sessione", serde_json::json!({"domanda": n, "risposta": "3000"})).unwrap();
    let Some(Evento::EsitoStrumento { esito: Ok(r) }) = attesa.join().unwrap() else { panic!("nessuna risposta") };
    assert_eq!(r["risposta"], "3000");
    cu.ferma();
}

// ---- Deploy autorizzati ----

/// Un custode con sessioni che sono una shell vera e un progetto con uno script di deploy.
fn custode_con_deploy(d: &Path, script: &str) -> (Custode, std::path::PathBuf) {
    let p = d.join("progetto");
    std::fs::create_dir(&p).unwrap();
    scrivi_script(&p, script);
    let cu = Custode::avvia(Config {
        dati: d.join("dati"),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec /bin/sh".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: custode::Libera { shell: "/bin/sh".into(), zdotdir: None },
        ponte: Default::default(),
    })
    .expect("avvio");
    (cu, p)
}

fn scrivi_script(p: &Path, testo: &str) {
    use std::os::unix::fs::PermissionsExt;
    let f = p.join("pubblica.sh");
    std::fs::write(&f, testo).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn chiedi_deploy(dati: &Path, id: u64, segreto: &str, comando: &str) -> Cliente {
    let mut h = segnali(dati);
    let argomenti = serde_json::json!({ "comando": comando, "motivo": "lo ha chiesto l'utente" });
    h.manda(&Richiesta::Strumento { id, segreto: segreto.into(), nome: "esegui_deploy".into(), argomenti });
    h
}

fn esito_deploy(h: &mut Cliente) -> Result<serde_json::Value, String> {
    match h.aspetta(Duration::from_secs(15), |e| matches!(e, Evento::EsitoStrumento { .. })) {
        Some(Evento::EsitoStrumento { esito }) => esito,
        altro => panic!("esito: {altro:?}"),
    }
}

/// Il permesso lo chiede l'agente: Jarvis CCode non aggiunge conferme e il deploy parte subito.
#[test]
fn deploy_parte_senza_autorizzazioni_di_jarvis() {
    let d = tempfile::tempdir().unwrap();
    let (cu, p) = custode_con_deploy(d.path(), "#!/bin/sh\necho pubblico $1 in $(pwd)\necho $1 >> fatti\nexit ${2:-0}\n");
    let dati = d.path().join("dati");
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &p);
    let segreto = segreto_di(&mut c, id);

    let mut h = chiedi_deploy(&dati, id, &segreto, "./pubblica.sh 1.0");
    // Il primo annuncio ha già il terminale: non c'è un momento in cui qualcuno deve decidere.
    let e = c.aspetta(S, |e| matches!(e, Evento::Deploy { .. }));
    let Some(Evento::Deploy { info }) = e else { panic!("{e:?}") };
    let terminale = info.terminale.expect("già partito");
    assert!(info.id == id && info.comando == "./pubblica.sh 1.0", "{info:?}");
    let esito = esito_deploy(&mut h).unwrap();
    // I percorsi lunghi vanno a capo sullo schermo.
    let testo = esito["testo_per_te"].as_str().unwrap().replace('\n', "");
    assert!(esito["riuscito"] == true && testo.contains("pubblico 1.0 in ") && testo.contains("progetto"), "{esito}");
    // Il terminale resta aperto, per rileggere che cosa è successo.
    aspetta_testo(&mut c, terminale, "deploy finito, esito 0");

    // L'esito dello script si riporta com'è.
    let esito = esito_deploy(&mut chiedi_deploy(&dati, id, &segreto, "./pubblica.sh 2.0 3")).unwrap();
    assert!(esito["riuscito"] == false && esito["esito"] == 3, "{esito}");
    assert_eq!(std::fs::read_to_string(p.join("fatti")).unwrap(), "1.0\n2.0\n");

    // Resta traccia nel registro.
    c.manda(&Richiesta::Decisioni { dal: None, sessione: Some(id), testo: "pubblica".into(), quante: 10 });
    let Some(Evento::Decisioni { voci }) = c.aspetta(S, |e| matches!(e, Evento::Decisioni { .. })) else { panic!("registro") };
    let chi: Vec<_> = voci.iter().map(|v| (v.provenienza.as_str(), v.esito.as_str())).collect();
    assert_eq!(chi, [("sessione", "avviato"); 2]);
    cu.ferma();
}

/// Uno alla volta per progetto, e uno script non valido si rifiuta subito.
#[test]
fn deploy_uno_alla_volta_e_solo_script_validi() {
    let d = tempfile::tempdir().unwrap();
    let (cu, p) = custode_con_deploy(d.path(), "#!/bin/sh\nwhile [ ! -f basta ]; do sleep 0.1; done\n");
    let dati = d.path().join("dati");
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &p);
    let segreto = segreto_di(&mut c, id);
    let mut primo = chiedi_deploy(&dati, id, &segreto, "./pubblica.sh");
    assert!(c.aspetta(S, |e| matches!(e, Evento::Deploy { .. })).is_some());
    assert!(esito_deploy(&mut chiedi_deploy(&dati, id, &segreto, "./pubblica.sh")).unwrap_err().contains("in corso"));
    std::fs::write(p.join("basta"), "").unwrap();
    assert_eq!(esito_deploy(&mut primo).unwrap()["riuscito"], true);
    scrivi_script(&p, "#!/usr/bin/env python3\n");
    assert!(esito_deploy(&mut chiedi_deploy(&dati, id, &segreto, "./pubblica.sh")).unwrap_err().contains("script di shell"));
    // Il rifiuto non lascia il progetto occupato.
    scrivi_script(&p, "#!/bin/sh\ntrue\n");
    assert_eq!(esito_deploy(&mut chiedi_deploy(&dati, id, &segreto, "./pubblica.sh")).unwrap()["riuscito"], true);
    cu.ferma();
}

/// Porta la sessione in «aspetta un prompt» con un hook Stop.
fn ferma_su_prompt(dati: &Path, c: &mut Cliente, id: u64, segreto: &str) {
    let mut h = segnali(dati);
    h.manda(&Richiesta::Segnale { id, segreto: segreto.into(), evento: serde_json::json!({"hook_event_name": "Stop"}) });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Stato { id: x, sintesi: Sintesi::AspettaPrompt } if *x == id)).is_some());
}

#[test]
fn coordinatore_avviato_e_fermato() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (id, _) = coordinatore(&mut c);
    let mut c2 = Cliente::nuovo(d.path());
    c2.manda(&Richiesta::Iscriviti);
    let Some(Evento::Sessioni { sessioni }) = c2.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    let lavoro = &sessioni.iter().find(|i| i.id == id).unwrap().cartella;
    assert!(!lavoro.starts_with(d.path().canonicalize().unwrap()));
    std::fs::write(lavoro.join("bozza"), "temporanea").unwrap();
    assert!(c2.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Claude, id: Some(x), .. } if *x == id)).is_some());
    cu.ferma();
    // Per riprendere la trascrizione Claude deve ritrovare lo stesso percorso.
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let e = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. }));
    let Some(Evento::Sessioni { sessioni }) = e else { panic!() };
    let coord: Vec<_> = sessioni.iter().filter(|i| i.coordinatore).collect();
    assert_eq!(coord.len(), 1, "{sessioni:?}");
    assert_eq!(&coord[0].cartella, lavoro);
    assert!(!lavoro.join("bozza").exists());
    let id = coord[0].id;
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Nessuno, voce: false });
    assert!(c.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Nessuno, .. })).is_some());
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    cu.ferma();
    let stato = std::fs::read_to_string(d.path().join("stato.json")).unwrap();
    assert!(!stato.contains("\"claude\""), "spento: non torna {stato}");
}

/// Il coordinatore che si chiude da solo (errore, uscita del programma) si riapre: al più tre volte
/// in due minuti, poi lo dice all'utente. Sceglierlo di nuovo ricomincia il conto.
#[test]
fn coordinatore_chiuso_si_riapre_da_solo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (mut id, _) = coordinatore(&mut c);
    for giro in 0..3 {
        // Ctrl-D: `cat` finisce, come un coordinatore che esce per un errore.
        tasti(&mut c, id, "\u{4}");
        assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some(), "giro {giro}: uscita");
        let nuovo = match c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) {
            Some(Evento::Aperta { info }) => info.id,
            altro => panic!("giro {giro}: il coordinatore non si è riaperto: {altro:?}"),
        };
        assert_ne!(nuovo, id);
        assert!(c.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { id: Some(x), .. } if *x == nuovo)).is_some());
        id = nuovo;
    }
    // Quarta uscita in due minuti: resta chiuso e lo dice.
    tasti(&mut c, id, "\u{4}");
    let e = c.aspetta(S, |e| matches!(e, Evento::Errore { .. } | Evento::Aperta { .. }));
    assert!(matches!(&e, Some(Evento::Errore { messaggio }) if messaggio.contains("tre volte")), "{e:?}");
    // Sceglierlo di nuovo lo riapre.
    let (id2, _) = coordinatore(&mut c);
    assert_ne!(id2, id);
    cu.ferma();
}

#[test]
fn strumento_solo_dal_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    assert!(strumento(d.path(), s, &seg_s, "leggi_schermo", serde_json::json!({"id": s})).is_err(), "una sessione normale no");
    let (k, seg_k) = coordinatore(&mut c);
    assert!(strumento(d.path(), k, "0", "elenca_sessioni", serde_json::json!({})).is_err(), "segreto sbagliato");
    let elenco = strumento(d.path(), k, &seg_k, "elenca_sessioni", serde_json::json!({})).unwrap();
    let ids: Vec<u64> = elenco["sessioni"].as_array().unwrap().iter().map(|x| x["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![s], "senza il coordinatore: {elenco}");
    // Scheda e schermo.
    strumento(d.path(), k, &seg_k, "aggiorna_scheda", serde_json::json!({"id": s, "compito": "menu", "tag": ["web"]})).unwrap();
    assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { id, scheda } if *id == s && scheda.compito == "menu")).is_some());
    let schermo = strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": s})).unwrap();
    assert!(schermo["testo"].as_str().unwrap().contains("SEGRETO="), "{schermo}");
    assert!(strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": k})).is_err(), "non il proprio");
    assert!(strumento(d.path(), k, &seg_k, "approva_permesso", serde_json::json!({})).is_err(), "strumento inesistente");
    cu.ferma();
}

#[test]
fn lucchetto_e_standby_aspettano_la_conferma_del_prompt_inviato() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let (k, seg_k) = coordinatore(&mut c);
    ferma(d.path(), id, &segreto);
    for testo in ["DA-ELABORARE", "IN-CODA"] {
        let p = strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": id, "testo": testo})).unwrap();
        let n = p["proposta"].as_u64().unwrap();
        c.manda(&Richiesta::InviaProposta { proposta: n });
        // Il terminale può mostrare il testo già nella pausa che precede Invio.
        assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, inviata: true } if *proposta == n)).is_some());
        aspetta_testo(&mut c, id, testo);
    }
    // UserPromptSubmit e Stop del primo turno non confermano anche il secondo.
    for _ in 0..2 {
        rifiuto(&mut c, Richiesta::Blocca { id }, "occupata");
        sospensione_rifiutata(&mut c, id, "prompt");
        ferma(d.path(), id, &segreto);
    }
    c.manda(&Richiesta::Sospendi { id });
    assert_eq!(c.aspetta(S, |e| matches!(e, Evento::Fatto | Evento::Errore { .. })), Some(Evento::Fatto));
    cu.ferma();
}

#[test]
fn lucchetto_e_standby_non_scartano_la_proposta_da_approvare() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let (k, seg_k) = coordinatore(&mut c);
    ferma(d.path(), id, &segreto);
    let p = strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": id, "testo": "DA-APPROVARE"})).unwrap();
    rifiuto(&mut c, Richiesta::Blocca { id }, "proposta");
    sospensione_rifiutata(&mut c, id, "proposta");
    let r = strumento(d.path(), k, &seg_k, "ritira_proposta", serde_json::json!({"id": id})).unwrap();
    assert_eq!(r["ritirate"], serde_json::json!([p["proposta"]]));
    c.manda(&Richiesta::Sospendi { id });
    assert_eq!(c.aspetta(S, |e| matches!(e, Evento::Fatto | Evento::Errore { .. })), Some(Evento::Fatto));
    cu.ferma();
}

#[test]
fn proposta_parte_col_clic() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": "PROPOSTO-UNO", "motivo": "serve"})).unwrap();
    let n = match c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) {
        Some(Evento::Proposta { info }) => {
            assert_eq!((info.id, info.testo.as_str()), (s, "PROPOSTO-UNO"));
            info.proposta
        }
        altro => panic!("{altro:?}"),
    };
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, s).contains("PROPOSTO-UNO"), "partito senza clic");
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    c.manda(&Richiesta::InviaProposta { proposta: n });
    assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, inviata: true } if *proposta == n)).is_some());
    aspetta_testo(&mut c, s, "PROPOSTO-UNO");
    cu.ferma();
}

#[test]
fn proposta_non_scrive_con_richiesta_aperta() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": "PROPOSTO-DUE", "motivo": "x"})).unwrap();
    let Some(Evento::Proposta { info }) = c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) else { panic!() };
    // Un permesso aperto nel frattempo (l'hook aspetta la risposta).
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Attendi { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}) });
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaAperta { .. })).is_some());
    c.manda(&Richiesta::InviaProposta { proposta: info.proposta });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some(), "l'utente lo vede");
    std::thread::sleep(Duration::from_millis(800));
    assert!(!schermo_ora(&mut c, s).contains("PROPOSTO-DUE"));
    cu.ferma();
}

#[test]
fn apri_in_sola_lettura_o_in_scrittura_senza_chiedere() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti_in(d.path(), progetti.path(), &["api", "web"]);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (k, seg_k) = coordinatore(&mut c);
    // L'indice dei progetti si prepara all'avvio.
    std::thread::sleep(Duration::from_millis(500));
    let r = strumento(d.path(), k, &seg_k, "apri_sessione", serde_json::json!({"progetto": "api", "sola_lettura": true})).unwrap();
    let e = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if !info.coordinatore));
    assert!(matches!(&e, Some(Evento::Aperta { info }) if info.sola_lettura && info.cartella.ends_with("api")), "{e:?} {r}");
    // Sola lettura vera: le regole deny restano anche se Claude esce dal modo plan.
    let Some(Evento::Aperta { info }) = e else { unreachable!() };
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join(format!("sessioni/{}/impostazioni.json", info.id))).unwrap()).unwrap();
    assert_eq!(v["permissions"]["blockWritesOutsideWorkingDirectories"], true);
    assert!(v["hooks"]["PreToolUse"].to_string().contains(" confine "), "{v}");
    for r in ["Edit", "Write", "NotebookEdit", "Edit(//**)"] {
        assert!(v["permissions"]["deny"].as_array().unwrap().iter().any(|x| x == r), "manca {r}: {v}");
    }
    strumento(d.path(), k, &seg_k, "apri_sessione", serde_json::json!({"progetto": "web", "sola_lettura": false})).unwrap();
    let e = c.aspetta(S, |e| matches!(e, Evento::Domanda { .. } | Evento::Aperta { .. }));
    assert!(matches!(&e, Some(Evento::Aperta { info }) if !info.sola_lettura && info.nome == "web"), "{e:?}");
    assert!(strumento(d.path(), k, &seg_k, "apri_sessione", serde_json::json!({"progetto": "non-esiste", "sola_lettura": true})).is_err());
    cu.ferma();
}

/// Una sessione in sola lettura resta tale dopo lo standby.
#[test]
fn sola_lettura_anche_dopo_lo_standby() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti_in(d.path(), progetti.path(), &["api"]);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (k, seg_k) = coordinatore(&mut c);
    std::thread::sleep(Duration::from_millis(500));
    strumento(d.path(), k, &seg_k, "apri_sessione", serde_json::json!({"progetto": "api", "sola_lettura": true})).unwrap();
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if !info.coordinatore)) else { panic!() };
    let s = info.id;
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    strumento(d.path(), k, &seg_k, "standby", serde_json::json!({"id": s})).unwrap();
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id } if *id == s)).is_some());
    strumento(d.path(), k, &seg_k, "riprendi", serde_json::json!({"id": s})).unwrap();
    let e = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.id == s));
    assert!(matches!(&e, Some(Evento::Aperta { info }) if info.sola_lettura), "{e:?}");
    cu.ferma();
}

/// Quello che l'utente legge nella proposta è quello che parte: niente caratteri invisibili.
#[test]
fn proposta_senza_caratteri_invisibili() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let t = "ls\u{202E}fdp.exe\u{200B}\u{2066}x\u{FEFF}\nriga due";
    strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": t, "motivo": "a\u{202E}b"})).unwrap();
    let Some(Evento::Proposta { info }) = c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) else { panic!() };
    assert_eq!(info.testo, "lsfdp.exex\nriga due");
    assert_eq!(info.motivo, "ab");
    cu.ferma();
}

#[test]
fn regia_mcp_strumento_dal_vero() {
    use std::io::{BufRead, Write};
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
        .args(["mcp", "--coordinatore"])
        .env("REGIA_SESSIONE", k.to_string())
        .env("REGIA_SEGRETO", &seg_k)
        .env("REGIA_SEGNALI", d.path().join("segnali.sock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut dentro = p.stdin.take().unwrap();
    let fuori = std::io::BufReader::new(p.stdout.take().unwrap());
    let mut righe = fuori.lines();
    writeln!(dentro, "{}", serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"elenca_sessioni","arguments":{}}})).unwrap();
    let r: serde_json::Value = serde_json::from_str(&righe.next().unwrap().unwrap()).unwrap();
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(r["result"]["structuredContent"]["sessioni"][0]["id"], s);
    drop(dentro);
    let _ = p.wait();
    cu.ferma();
}

/// I comandi di `regia` per gli strumenti mandano la stessa richiesta di `regia mcp`: dal
/// coordinatore funzionano, da una sessione di lavoro sono rifiutati dal custode, fuori da una
/// sessione non partono.
#[test]
fn regia_comandi_degli_strumenti_dal_vero() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let regia = |id: Option<(u64, &str)>, args: &[&str]| {
        let mut p = std::process::Command::new(env!("CARGO_BIN_EXE_regia"));
        p.args(args).env_remove("REGIA_SESSIONE").env_remove("REGIA_SEGRETO").env_remove("REGIA_SEGNALI");
        if let Some((id, segreto)) = id {
            p.env("REGIA_SESSIONE", id.to_string()).env("REGIA_SEGRETO", segreto).env("REGIA_SEGNALI", d.path().join("segnali.sock"));
        }
        let o = p.output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let dal_coordinatore = Some((k, seg_k.as_str()));
    let (codice, fuori, errori) = regia(dal_coordinatore, &["sessioni"]);
    assert_eq!(codice, Some(0), "{errori}");
    let v: serde_json::Value = serde_json::from_str(fuori.trim()).unwrap();
    assert_eq!(v["sessioni"][0]["id"], s, "{v}");
    let (codice, fuori, _) = regia(dal_coordinatore, &["schermo", &s.to_string(), "--righe", "5"]);
    assert_eq!(codice, Some(0));
    assert!(fuori.contains("SEGRETO="), "{fuori}");
    let (codice, fuori, _) = regia(dal_coordinatore, &["scheda", &s.to_string(), "--compito", "prova", "--tag", "cli"]);
    assert_eq!(codice, Some(0));
    assert!(fuori.contains("\"prova\""), "{fuori}");
    assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { id, scheda } if *id == s && scheda.tag == ["cli"])).is_some());
    let (codice, _, _) = regia(dal_coordinatore, &["primo-piano", &s.to_string()]);
    assert_eq!(codice, Some(0));
    assert!(c.aspetta(S, |e| matches!(e, Evento::PrimoPiano { id } if *id == s)).is_some());
    // Un errore del custode: uscita 1 e il motivo su stderr.
    let (codice, _, errori) = regia(dal_coordinatore, &["direttiva", "999", "ciao"]);
    assert_eq!(codice, Some(1));
    assert!(errori.starts_with("regia: "), "{errori}");
    // Da una sessione di lavoro gli strumenti del coordinatore sono rifiutati, come via MCP.
    let (codice, _, errori) = regia(Some((s, &seg_s)), &["schermo", "1"]);
    assert_eq!(codice, Some(1));
    assert!(errori.contains("riservato al coordinatore"), "{errori}");
    // Segreto sbagliato: rifiutata.
    let (codice, _, _) = regia(Some((k, "00")), &["sessioni"]);
    assert_eq!(codice, Some(1));
    // Fuori da una sessione non parte nemmeno.
    let (codice, _, errori) = regia(None, &["sessioni"]);
    assert_eq!(codice, Some(2));
    assert!(errori.contains("dentro una sessione"), "{errori}");
    // Argomenti sbagliati: uso e uscita 2.
    let (codice, _, errori) = regia(dal_coordinatore, &["proponi", "1", "x"]);
    assert_eq!(codice, Some(2));
    assert!(errori.contains("manca --motivo"), "{errori}");
    cu.ferma();
}

// ---- Avvisi al coordinatore ----

fn avvia_svelto(dati: &Path) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi { giro: Duration::from_millis(200), avvisi: Duration::from_secs(1), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

#[test]
fn avviso_arriva_al_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let mut h = segnali(d.path());
    // La sessione lavora e finisce; il coordinatore è occupato: l'avviso aspetta.
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "rifai il menu"}) });
    for _ in 0..3 {
        h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "PostToolUseFailure", "tool_name": "Bash"}) });
    }
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "Stop"}) });
    std::thread::sleep(Duration::from_millis(1200));
    assert!(!schermo_ora(&mut c, k).contains("[Jarvis CCode]"), "occupato: niente avviso");
    // Libero: arriva, in una riga, con il compito.
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k, evento: serde_json::json!({"hook_event_name": "Stop"}) });
    // Lo schermo va a capo a 80 colonne: si confronta il testo di seguito.
    let t: String = aspetta_testo(&mut c, k, "[Jarvis CCode]").lines().map(str::trim_end).collect();
    // L'a capo può cadere su uno spazio: si confronta senza spazi.
    let senza: String = t.split_whitespace().collect();
    assert!(senza.contains("hafinitoilturno") && senza.contains("rifaiilmenu") && senza.contains("3errori"), "{t}");
    cu.ferma();
}

/// Chi scrive nel progetto di un'altra istanza non viene bloccato: lo viene a sapere il coordinatore.
#[test]
fn scrittura_fuori_dalla_cartella_avvisa_il_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let dev = d.path().join("dev");
    for p in ["api", "web"] {
        std::fs::create_dir_all(dev.join(p)).unwrap();
    }
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![dev.clone()] });
    let s = apri(&mut c, &dev.join("api"));
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k, evento: serde_json::json!({"hook_event_name": "Stop"}) });
    let mut scrive = |file: std::path::PathBuf| {
        h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({
            "hook_event_name": "PostToolUse", "tool_name": "Write", "tool_input": {"file_path": file}
        }) });
        assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
    };
    scrive(dev.join("api/mio.rs"));
    std::thread::sleep(Duration::from_millis(1200));
    assert!(!schermo_ora(&mut c, k).contains("[Jarvis CCode]"), "nella propria cartella: niente avviso");
    scrive(dev.join("web/suo.rs"));
    let t: String = aspetta_testo(&mut c, k, "[Jarvis CCode]").split_whitespace().collect();
    assert!(t.contains("hascrittofuoridallasuacartella") && t.contains("web/suo.rs"), "{t}");
    cu.ferma();
}

/// Contesto oltre l'85% e sessione che lavora senza progressi: allarme nella tessera e avviso al
/// coordinatore; un evento degli hook toglie l'allarme di blocco.
#[test]
fn contesto_alto_e_sessione_bloccata() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: custode::Tempi { giro: Duration::from_millis(200), avvisi: Duration::from_secs(1), bloccata: Duration::from_secs(2), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k.clone(), evento: serde_json::json!({"hook_event_name": "Stop"}) });
    let trascrizione = d.path().join("trascrizione.jsonl");
    let uso = serde_json::json!({"type": "assistant", "message": {"model": "claude-opus", "usage": {"input_tokens": 12, "cache_read_input_tokens": 175_988}}});
    std::fs::write(&trascrizione, format!("{{\"type\":\"user\"}}\n{uso}\n")).unwrap();
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "rifai il menu", "transcript_path": trascrizione}) });
    let e = c.aspetta(S, |e| matches!(e, Evento::Attenzione { id, contesto_pct: Some(_), .. } if *id == s));
    assert!(matches!(e, Some(Evento::Attenzione { contesto_pct: Some(88), bloccata_min: None, .. })), "{e:?}");
    let t: String = aspetta_testo(&mut c, k, "contesto").split_whitespace().collect();
    assert!(t.contains("contestoal88%"), "{t}");
    // Il coordinatore ha letto ed è di nuovo libero.
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k, evento: serde_json::json!({"hook_event_name": "Stop"}) });
    // Lavora e per 2 s nessun evento: bloccata.
    let e = c.aspetta(S, |e| matches!(e, Evento::Attenzione { id, bloccata_min: Some(_), .. } if *id == s));
    assert!(matches!(e, Some(Evento::Attenzione { contesto_pct: Some(88), .. })), "{e:?}");
    // Un evento degli hook: di nuovo in movimento.
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash"}) });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Attenzione { id, bloccata_min: None, .. } if *id == s)).is_some());
    let t: String = aspetta_testo(&mut c, k, "bloccata").split_whitespace().collect();
    assert!(t.contains("nonfaprogressi"), "{t}");
    cu.ferma();
}

#[test]
fn fine_turno_ordinaria_aspetta_il_riposo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    h.manda(&Richiesta::Segnale { id: k, segreto: seg_k, evento: serde_json::json!({"hook_event_name": "Stop"}) });
    // Un errore recuperato e una risposta tranquilla: fine turno ordinaria.
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "aggiorna il readme"}) });
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "PostToolUseFailure", "tool_name": "Bash"}) });
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "Stop", "last_assistant_message": "Fatto, README aggiornato."}) });
    // Intervallo 1 s, riposo 5 s: dopo 2,5 s non è ancora partita, entro il riposo sì.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!schermo_ora(&mut c, k).contains("[Jarvis CCode]"), "ordinaria: non sveglia subito");
    let t: String = aspetta_testo(&mut c, k, "[Jarvis CCode]").lines().map(str::trim_end).collect();
    let senza: String = t.split_whitespace().collect();
    assert!(senza.contains("aggiornailreadme") && !senza.contains("daguardare"), "{t}");
    cu.ferma();
}

#[test]
fn voce_all_avvio_del_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: true });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) else { panic!() };
    let seg = segreto_di(&mut c, info.id);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: info.id, segreto: seg, evento: serde_json::json!({"hook_event_name": "SessionStart"}) });
    aspetta_testo(&mut c, info.id, "/voice call");
    cu.ferma();
}

// ---- Discussioni fra sessioni ----

/// Il numero della domanda scritta nel terminale di `id`.
fn domanda_arrivata(c: &mut Cliente, id: u64) -> u64 {
    let t: String = aspetta_testo(c, id, "rispondi_a_sessione").lines().map(str::trim_end).collect();
    let i = t.find("[Jarvis CCode] Domanda ").expect("domanda") + "[Jarvis CCode] Domanda ".len();
    t[i..].split_whitespace().next().unwrap().parse().unwrap()
}

/// Di serie due sessioni aperte si parlano senza che l'utente confermi, e il coordinatore segue
/// domanda e risposta.
#[test]
fn domanda_senza_conferma_seguita_dal_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "a");
    let b = apri_sotto(&mut c, d.path(), "b");
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    ferma_su_prompt(d.path(), &mut c, k, &seg_k);
    let dati = d.path().to_path_buf();
    let attesa = std::thread::spawn(move || strumento(&dati, a, &sa, "chiedi_a_sessione", serde_json::json!({"sessione": b, "domanda": "Come si chiama l'endpoint?"})));
    let n = domanda_arrivata(&mut c, b);
    std::thread::sleep(Duration::from_millis(800));
    strumento(d.path(), b, &sb, "rispondi_a_sessione", serde_json::json!({"domanda": n, "risposta": "POST /ordini"})).unwrap();
    assert_eq!(attesa.join().unwrap().unwrap()["risposta"], "POST /ordini");
    let letto = |c: &mut Cliente| schermo_ora(c, k).split_whitespace().collect::<String>();
    let fine = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        let t = letto(&mut c);
        if t.contains("chiedea«b»:Comesichiamal'endpoint?") && t.contains("rispondea«a»:POST/ordini") {
            break;
        }
        assert!(std::time::Instant::now() < fine, "{t}");
        ferma(d.path(), k, &seg_k);
        std::thread::sleep(Duration::from_millis(300));
    }
    cu.ferma();
}

/// Aspetta che nel file dello stato ci sia (o non ci sia più) `ago`.
fn nello_stato(dati: &Path, ago: &str, c_e: bool) {
    let fine = Instant::now() + S * 2;
    while std::fs::read_to_string(dati.join("stato.json")).is_ok_and(|t| t.contains(ago)) != c_e {
        assert!(Instant::now() < fine, "«{ago}» nello stato: atteso {c_e}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Due istanze con lo stesso account si affidano un lavoro senza coordinatore e senza conferme, e
/// chi scrive non aspetta nemmeno se l'altra sta lavorando.
#[test]
fn lavoro_affidato_direttamente() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "api");
    let b = apri_sotto(&mut c, d.path(), "web");
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    let v = strumento(d.path(), a, &sa, "elenca_sessioni", serde_json::json!({})).unwrap();
    let di = |id: u64| v["sessioni"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
    assert_eq!((di(a)["lavori"].as_str(), di(b)["lavori"].as_str(), di(b)["nome"].as_str()), (Some("sei tu"), Some("diretti"), Some("web")));
    assert!(di(b).get("scheda").is_none(), "gli appunti del coordinatore restano suoi");
    let prima = Instant::now();
    let lavoro = serde_json::json!({"sessione": "WEB", "messaggio": "Aggiorna il client", "lavoro": true});
    let r = strumento(d.path(), a, &sa, "scrivi_a_sessione", lavoro.clone()).unwrap();
    assert!(r["inviato"] == true && r["diretto"] == true, "{r}");
    assert_eq!(strumento(d.path(), a, &sa, "scrivi_a_sessione", lavoro).unwrap()["messaggio"], r["messaggio"], "ripetuta: lo stesso messaggio");
    assert!(prima.elapsed() < Duration::from_secs(2), "non si aspetta");
    // Le due tessere risultano collegate.
    assert!(matches!(c.aspetta(S, |e| matches!(e, Evento::Discussione { .. })), Some(Evento::Discussione { info }) if info.confermata && info.attesa.is_none()));
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, b).contains("Aggiorna il client"), "non interrompe un turno");
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    let t = aspetta_unito(&mut c, b, "colmotivo.");
    assert!(t.contains("Lavoro") && t.contains("nonl'utente") && t.contains("Aggiornailclient"), "{t}");
    nello_stato(d.path(), "Aggiorna il client", false);
    // L'esito torna allo stesso modo.
    ferma_su_prompt(d.path(), &mut c, a, &sa);
    strumento(d.path(), b, &sb, "scrivi_a_sessione", serde_json::json!({"sessione": a, "messaggio": "Client aggiornato"})).unwrap();
    aspetta_testo(&mut c, a, "Client aggiornato");
    // Gli errori dicono come proseguire.
    let e = strumento(d.path(), a, &sa, "scrivi_a_sessione", serde_json::json!({"sessione": "boh", "messaggio": "x"})).unwrap_err();
    assert!(e.contains("Aperte:") && e.contains("«web»"), "{e}");
    cu.ferma();
}

/// Un messaggio lungo si incolla: battuto come tasti, in Claude Code perde dei caratteri.
#[test]
fn messaggio_lungo_incollato() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; printf '\\033[?2004h'; exec cat -v");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "api");
    let b = apri_sotto(&mut c, d.path(), "web");
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    let testo = format!("{}\n{}\nFINE-TESTO", "uno ".repeat(60), "due ".repeat(60));
    strumento(d.path(), a, &sa, "scrivi_a_sessione", serde_json::json!({"sessione": b, "messaggio": testo})).unwrap();
    let t = aspetta_testo(&mut c, b, "[201~");
    assert!(t.contains("[200~[Jarvis CCode]") && t.contains("FINE-TESTO"), "{t}");
    cu.ferma();
}

/// Con account diversi il lavoro passa dal coordinatore, che lo inoltra senza un clic. Se è spento
/// chi scrive lo sa subito e prosegue.
#[test]
fn lavoro_fra_account_diversi_dal_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let progetto = d.path().join("zeta");
    std::fs::create_dir(&progetto).unwrap();
    c.manda(&Richiesta::ApriProfilo { cartella: progetto, profilo: "codex".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    let (x, sx) = (info.id, segreto_di(&mut c, info.id));
    let b = apri_sotto(&mut c, d.path(), "web");
    let sb = segreto_di(&mut c, b);
    let lavoro = serde_json::json!({"sessione": b, "messaggio": "Rinomina il campo", "lavoro": true});
    let r = strumento(d.path(), x, &sx, "scrivi_a_sessione", lavoro.clone()).unwrap();
    assert!(r["inviato"] == false && r["testo_per_te"].as_str().unwrap().contains("Prosegui"), "{r}");
    let (k, sk) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, k, &sk);
    let r = strumento(d.path(), x, &sx, "scrivi_a_sessione", lavoro).unwrap();
    assert!(r["inviato"] == true && r["diretto"] == false, "{r}");
    aspetta_unito(&mut c, k, "conapri_sessione.");
    nello_stato(d.path(), "affidati\": []", false);
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    let n = r["messaggio"].clone();
    // Solo il coordinatore inoltra, una volta sola.
    assert!(strumento(d.path(), x, &sx, "inoltra_lavoro", serde_json::json!({"lavoro": n, "sessione": b})).is_err());
    strumento(d.path(), k, &sk, "inoltra_lavoro", serde_json::json!({"lavoro": n, "sessione": "web"})).unwrap();
    assert!(strumento(d.path(), k, &sk, "inoltra_lavoro", serde_json::json!({"lavoro": n, "sessione": "web"})).is_err());
    let t = aspetta_unito(&mut c, b, "colmotivo.");
    assert!(t.contains("Rinominailcampo") && t.contains("«zeta»"), "{t}");
    cu.ferma();
}

/// Come `aspetta_testo`, senza spazi né a capo: una frase può spezzarsi a fine riga, o essere
/// scritta solo a metà quando si legge lo schermo.
fn aspetta_unito(c: &mut Cliente, id: u64, cerca: &str) -> String {
    let fine = Instant::now() + S;
    loop {
        let t: String = schermo_ora(c, id).split_whitespace().collect();
        if t.contains(cerca) {
            return t;
        }
        assert!(Instant::now() < fine, "«{cerca}» non comparso nella sessione {id}: {t}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Chiudere il collegamento ferma ciò che non è ancora partito, e chi l'ha scritto lo sa.
#[test]
fn collegamento_chiuso_ferma_i_messaggi_in_attesa() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "api");
    let b = apri_sotto(&mut c, d.path(), "web");
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    strumento(d.path(), a, &sa, "scrivi_a_sessione", serde_json::json!({"sessione": b, "messaggio": "Aggiorna il client", "lavoro": true})).unwrap();
    let Some(Evento::Discussione { info }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { .. })) else { panic!() };
    c.manda(&Richiesta::ChiudiDiscussione { discussione: info.discussione });
    assert!(c.aspetta(S, |e| matches!(e, Evento::DiscussioneChiusa { .. })).is_some());
    ferma_su_prompt(d.path(), &mut c, a, &sa);
    let t = aspetta_unito(&mut c, a, "Diceva:");
    assert!(t.contains("hachiusoilcollegamento"), "{t}");
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!schermo_ora(&mut c, b).contains("Aggiorna il client"));
    cu.ferma();
}

/// Chi viene bloccato dopo aver affidato un lavoro non lo fa più fare: né da solo, né tramite il
/// coordinatore. I suoi avvisi dicono a chi li riceve che non può chiedere modifiche.
#[test]
fn lavoro_di_chi_viene_bloccato_non_parte() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir_in(std::env::current_dir().unwrap().join("../../target")).unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, progetti.path(), "api");
    let b = apri_sotto(&mut c, progetti.path(), "web");
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    let (k, sk) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, k, &sk);
    let manda = |sa: &str, a_chi: serde_json::Value, testo: &str, lavoro: bool| {
        strumento(d.path(), a, sa, "scrivi_a_sessione", serde_json::json!({"sessione": a_chi, "messaggio": testo, "lavoro": lavoro})).unwrap()
    };
    let n = manda(&sa, serde_json::json!("coordinatore"), "Primo lavoro", true)["messaggio"].clone();
    aspetta_unito(&mut c, k, "conapri_sessione.");
    nello_stato(d.path(), "affidati\": []", false);
    assert_eq!(manda(&sa, serde_json::json!(b), "Secondo lavoro", true)["diretto"], true);
    ferma_su_prompt(d.path(), &mut c, a, &sa);
    c.manda(&Richiesta::Blocca { id: a });
    attesa_ruolo(&mut c, a, true);
    let e = strumento(d.path(), k, &sk, "inoltra_lavoro", serde_json::json!({"lavoro": n, "sessione": b})).unwrap_err();
    assert!(e.contains("lucchetto chiuso"), "{e}");
    // Il coordinatore finisce il turno aperto dal primo lavoro.
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: k, segreto: sk.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    h.aspetta(S, |_| true);
    ferma_su_prompt(d.path(), &mut c, k, &sk);
    let t = aspetta_unito(&mut c, k, "proponi_prompt");
    assert!(t.contains("Secondolavoro"), "{t}");
    let sa = segreto_di(&mut c, a);
    manda(&sa, serde_json::json!(b), "Ho letto le date", false);
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    let t = aspetta_unito(&mut c, b, "nonfarlipersuoconto");
    assert!(t.contains("Holettoledate") && !t.contains("Secondolavoro"), "{t}");
    // Anche dopo la chiusura di chi l'ha affidato decide l'utente.
    c.manda(&Richiesta::Chiudi { id: a });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id } if *id == a)).is_some());
    let e = strumento(d.path(), k, &sk, "inoltra_lavoro", serde_json::json!({"lavoro": n, "sessione": b})).unwrap_err();
    assert!(e.contains("lucchetto chiuso"), "{e}");
    cu.ferma();
}

/// Un lavoro in attesa sopravvive al riavvio; chi è stato chiuso non lo riceve, e chi l'ha mandato lo sa.
#[test]
fn lavoro_in_attesa_dopo_il_riavvio_o_la_chiusura() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "api");
    let b = apri_sotto(&mut c, d.path(), "web");
    let sa = segreto_di(&mut c, a);
    strumento(d.path(), a, &sa, "scrivi_a_sessione", serde_json::json!({"sessione": b, "messaggio": "Aggiorna il client", "lavoro": true})).unwrap();
    cu.ferma();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (sa, sb) = (segreto_di(&mut c, a), segreto_di(&mut c, b));
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    aspetta_testo(&mut c, b, "Aggiorna il client");
    nello_stato(d.path(), "Aggiorna il client", false);
    ferma_su_prompt(d.path(), &mut c, a, &sa);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: b, segreto: sb, evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    strumento(d.path(), a, &sa, "scrivi_a_sessione", serde_json::json!({"sessione": b, "messaggio": "Secondo lavoro", "lavoro": true})).unwrap();
    c.manda(&Richiesta::Chiudi { id: b });
    let t = aspetta_unito(&mut c, a, "Secondolavoro");
    assert!(t.contains("nonèarrivato"), "{t}");
    cu.ferma();
}

/// Una domanda nel testo resta in sospeso finché risponde l'utente, anche dopo un riavvio.
#[test]
fn decisione_chiesta_nel_testo() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, seg) = con_una_sessione(d.path());
    let manda = |seg: &str, e: serde_json::Value| {
        let mut h = segnali(d.path());
        h.manda(&Richiesta::Segnale { id, segreto: seg.to_string(), evento: e });
        h.aspetta(S, |_| true);
    };
    c.manda(&Richiesta::Iscriviti);
    manda(&seg, serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "correggi"}));
    manda(&seg, serde_json::json!({"hook_event_name": "Stop", "last_assistant_message": "Corretto.\n\nPubblico la 1.2?"}));
    assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { scheda, .. } if scheda.aspetta == "Pubblico la 1.2?")).is_some());
    nello_stato(d.path(), "Pubblico la 1.2?", true);
    cu.ferma();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { scheda, .. } if scheda.aspetta == "Pubblico la 1.2?")).is_some(), "dopo il riavvio");
    c.manda(&Richiesta::IgnoraAttesa { id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Scheda { scheda, .. } if scheda.aspetta.is_empty())).is_some());
    cu.ferma();
}

/// Chi rimette la conferma la ritrova dopo un riavvio, anche senza una finestra collegata.
#[test]
fn conferma_delle_domande_dopo_il_riavvio() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::ConfermaDomande { attivo: true });
    let scritto = || std::fs::read_to_string(d.path().join("stato.json")).is_ok_and(|t| t.contains("conferma_domande"));
    let fine = std::time::Instant::now() + S;
    while !scritto() {
        assert!(std::time::Instant::now() < fine, "scelta non salvata");
        std::thread::sleep(Duration::from_millis(20));
    }
    cu.ferma();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "a");
    let b = apri_sotto(&mut c, d.path(), "b");
    let sa = segreto_di(&mut c, a);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Strumento { id: a, segreto: sa, nome: "chiedi_a_sessione".into(), argomenti: serde_json::json!({"sessione": b, "domanda": "x"}) });
    let Some(Evento::Discussione { info }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { .. })) else { panic!("nessuna discussione") };
    assert!(!info.confermata);
    cu.ferma();
}

#[test]
fn discussione_a_tre() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ConfermaDomande { attivo: true });
    let a = apri_sotto(&mut c, d.path(), "a");
    let b = apri_sotto(&mut c, d.path(), "b");
    let k = apri_sotto(&mut c, d.path(), "k");
    let (sa, sb, sk) = (segreto_di(&mut c, a), segreto_di(&mut c, b), segreto_di(&mut c, k));
    ferma_su_prompt(d.path(), &mut c, b, &sb);
    ferma_su_prompt(d.path(), &mut c, k, &sk);
    // A chiede a B e a C insieme; nessuna domanda parte prima della conferma.
    let chiedi = |a_chi: u64, domanda: &str| {
        let (dati, sa, domanda) = (d.path().to_path_buf(), sa.clone(), domanda.to_string());
        std::thread::spawn(move || {
            let mut h = segnali(&dati);
            h.manda(&Richiesta::Strumento { id: a, segreto: sa, nome: "chiedi_a_sessione".into(), argomenti: serde_json::json!({"sessione": a_chi, "domanda": domanda}) });
            match h.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::EsitoStrumento { .. })) {
                Some(Evento::EsitoStrumento { esito }) => esito,
                altro => panic!("{altro:?}"),
            }
        })
    };
    let verso_b = chiedi(b, "Come si chiama l'endpoint degli ordini?");
    let Some(Evento::Discussione { info: db }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { info } if info.a == b)) else { panic!() };
    assert!(!db.confermata && db.da == a && db.attesa == Some((a, b)));
    rifiuto(&mut c, Richiesta::Blocca { id: b }, "occupata");
    let verso_k = chiedi(k, "Che formato hanno le date?");
    let Some(Evento::Discussione { info: dk }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { info } if info.a == k)) else { panic!() };
    // Un giro è rifiutato: B non può chiedere ad A mentre A aspetta B.
    let e = strumento(d.path(), b, &sb, "chiedi_a_sessione", serde_json::json!({"sessione": a, "domanda": "e tu?"}));
    assert!(e.unwrap_err().contains("giri"));
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, b).contains("[Jarvis CCode] Domanda"), "senza conferma non parte");
    // La porta dei segnali non conferma.
    let mut h = segnali(d.path());
    h.manda(&Richiesta::ConfermaDiscussione { discussione: db.discussione, si: true });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Errore { .. })));
    c.manda(&Richiesta::ConfermaDiscussione { discussione: db.discussione, si: true });
    c.manda(&Richiesta::ConfermaDiscussione { discussione: dk.discussione, si: true });
    let n = domanda_arrivata(&mut c, b);
    domanda_arrivata(&mut c, k);
    // Il testo si vede prima dell'Invio, che arriva 400 ms dopo.
    std::thread::sleep(Duration::from_millis(800));
    // Solo l'interpellata risponde.
    assert!(strumento(d.path(), k, &sk, "rispondi_a_sessione", serde_json::json!({"domanda": n, "risposta": "no"})).is_err());
    strumento(d.path(), b, &sb, "rispondi_a_sessione", serde_json::json!({"domanda": n, "risposta": "POST /ordini"})).unwrap();
    let r = verso_b.join().unwrap().unwrap();
    assert_eq!(r["risposta"], "POST /ordini");
    // L'utente chiude l'altra: chi aspetta è sbloccato.
    c.manda(&Richiesta::ChiudiDiscussione { discussione: dk.discussione });
    assert_eq!(verso_k.join().unwrap().unwrap_err(), "discussione chiusa dall'utente");
    assert!(c.aspetta(S, |e| matches!(e, Evento::DiscussioneChiusa { discussione } if *discussione == dk.discussione)).is_some());
    cu.ferma();
}

/// Se l'utente va avanti da solo, il suggerimento non resta lì.
#[test]
fn proposta_decade_se_l_utente_scrive_altro() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": "PASSO", "motivo": "x"})).unwrap();
    let Some(Evento::Proposta { info }) = c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) else { panic!() };
    let r = Richiesta::Segnale { id: s, segreto: seg_s, evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "altro"}) };
    let mut h = segnali(d.path());
    h.manda(&r);
    assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, inviata: false } if *proposta == info.proposta)).is_some());
    cu.ferma();
}

/// «Modifica» scrive il testo su una riga sola e senza Invio; con una bozza non tocca niente.
#[test]
fn proposta_da_modificare_non_parte() {
    let d = tempfile::tempdir().unwrap();
    // `cat` non chiede l'incolla protetto: un a capo sarebbe un Invio.
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    let proponi = |c: &mut Cliente, testo: &str| {
        strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": testo, "motivo": "x"})).unwrap();
        let Some(Evento::Proposta { info }) = c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) else { panic!() };
        info.proposta
    };
    let n = proponi(&mut c, "RIGA-UNO\nRIGA-DUE");
    c.manda(&Richiesta::ModificaProposta { proposta: n });
    assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, inviata: false } if *proposta == n)).is_some());
    aspetta_testo(&mut c, s, "RIGA-UNO RIGA-DUE");
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(schermo_ora(&mut c, s).matches("RIGA-UNO").count(), 1, "inviato: cat lo avrebbe ripetuto");
    // Ora c'è una bozza: la proposta seguente non si mescola e resta aperta.
    let n = proponi(&mut c, "TERZA");
    c.manda(&Richiesta::ModificaProposta { proposta: n });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { .. })).is_some());
    assert!(!schermo_ora(&mut c, s).contains("TERZA"));
    c.manda(&Richiesta::ScartaProposta { proposta: n });
    assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, .. } if *proposta == n)).is_some(), "era ancora aperta");
    cu.ferma();
}

/// Il coordinatore ritira una proposta superata.
#[test]
fn proposta_ritirata_dal_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    strumento(d.path(), k, &seg_k, "proponi_prompt", serde_json::json!({"id": s, "testo": "VECCHIO", "motivo": "x"})).unwrap();
    let Some(Evento::Proposta { info }) = c.aspetta(S, |e| matches!(e, Evento::Proposta { .. })) else { panic!() };
    strumento(d.path(), k, &seg_k, "ritira_proposta", serde_json::json!({"id": s})).unwrap();
    assert!(c.aspetta(S, |e| matches!(e, Evento::PropostaChiusa { proposta, inviata: false } if *proposta == info.proposta)).is_some());
    assert!(strumento(d.path(), k, &seg_k, "ritira_proposta", serde_json::json!({"id": s})).is_err(), "niente da ritirare");
    cu.ferma();
}

/// Hook e strumenti del coordinatore insieme: nessuno stallo fra i lucchetti.
#[test]
fn hook_e_elenco_senza_stallo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let fine = std::time::Instant::now() + Duration::from_secs(3);
    let dati = d.path().to_path_buf();
    let hook = std::thread::spawn(move || {
        while std::time::Instant::now() < fine {
            for e in ["UserPromptSubmit", "Stop"] {
                segnali(&dati).manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": e, "prompt": "x"}) });
                std::thread::sleep(Duration::from_millis(3));
            }
        }
    });
    while std::time::Instant::now() < fine {
        strumento(d.path(), k, &seg_k, "elenca_sessioni", serde_json::json!({})).unwrap();
    }
    hook.join().unwrap();
    cu.ferma();
}

/// Coordinatore Codex: un Invio dell'utente apre il turno e toglie la bozza (Codex non ha hook).
#[test]
fn codex_invio_dell_utente_apre_il_turno() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: false });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) else { panic!() };
    let k = info.id;
    assert_eq!(info.sintesi, Sintesi::AspettaPrompt, "Codex è pronto appena parte");
    use base64::Engine as _;
    let b64 = |t: &str| base64::engine::general_purpose::STANDARD.encode(t);
    c.manda(&Richiesta::Tasti { id: k, b64: b64("ciao"), prompt: None });
    std::thread::sleep(Duration::from_millis(200));
    c.manda(&Richiesta::Tasti { id: k, b64: b64("\r"), prompt: None });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Stato { id, sintesi: Sintesi::InProduzione } if *id == k)).is_some());
    cu.ferma();
}

// ---- Pulizia Docker ----

/// Un `docker` finto: elenchi fissi, e ogni rimozione scritta in `rimossi.txt`. Il file
/// `contesto` cambia l'indirizzo del daemon, `etichetta_volume` l'etichetta attuale del volume.
fn docker_finto(dir: &Path) -> std::path::PathBuf {
    let p = dir.join("docker");
    let d = dir.display();
    std::fs::write(
        &p,
        format!(
            r#"#!/bin/sh
case "$1 $2" in
  "context inspect") if [ -f "{d}/contesto" ]; then cat "{d}/contesto"; else echo unix:///var/run/docker.sock; fi ;;
  "ps -a") printf 'a1\tregia-1-web-1\trunning\tregia-1\na9\tregia-9-db-1\texited\tregia-9\nx0\tmio\trunning\taltro\nb9\tfalso\texited\t regia-9\n' ;;
  "ps --format") if [ -f "{d}/progetti" ]; then cat "{d}/progetti"; fi ;;
  "network ls") printf 'n9\tregia-9_default\tregia-9\n' ;;
  "volume ls") printf 'regia-9_dati\tregia-9_dati\tregia-9\n' ;;
  "image ls") echo sha256:i9 ;;
  "image inspect") printf 'sha256:i9\tvecchia:1\tregia-9\n' ;;
  "inspect --type")
    case "$6" in
      regia-9_dati) if [ -f "{d}/etichetta_volume" ]; then printf '%s\tfalse\n' "$(cat "{d}/etichetta_volume")"; else printf 'regia-9\tfalse\n'; fi ;;
      a1) printf 'regia-1\ttrue\n' ;;
      *) printf 'regia-9\tfalse\n' ;;
    esac ;;
  "system df") printf 'Images\t1GB\t0B\nBuild Cache\t2GB\t1GB\n' ;;
  *) echo "$@" >> "{d}/rimossi.txt" ;;
esac
"#
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn avvia_con_docker(dati: &Path, docker: Option<std::path::PathBuf>) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

/// Con un progetto Docker attivo la misura delle risorse non si blocca: lo stallo fermava anche
/// gli eventi alla finestra (il QR del telefono non arrivava più) e la chiusura del custode.
#[test]
fn risorse_con_progetti_docker_attivi() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    std::fs::write(bin.path().join("progetti"), "regia-9\n").unwrap();
    let cu = avvia_con_docker(d.path(), Some(docker_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let r = c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::Risorse { residui_docker: 1.., .. }));
    if r.is_none() {
        // Bloccato: fermarlo resterebbe appeso per sempre.
        std::mem::forget(cu);
        panic!("nessuna misura delle risorse con i residui di regia-9: custode bloccato");
    }
    cu.ferma();
}

#[test]
fn pulizia_docker_ricontrolla_e_rimuove() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_docker(d.path(), Some(docker_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    assert_eq!(s, 1);
    c.manda(&Richiesta::ResiduiDocker);
    let Some(Evento::ResiduiDocker { voci, cache, errore }) = c.aspetta(S, |e| matches!(e, Evento::ResiduiDocker { .. })) else { panic!() };
    assert_eq!(errore, None);
    assert!(cache.unwrap().starts_with("2GB"));
    // La sessione 1 è aperta e «mio» non è di Jarvis CCode: restano fuori.
    // «b9» ha un'etichetta con uno spazio: non è esattamente regia-9.
    assert_eq!(voci.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["a9", "n9", "regia-9_dati", "sha256:i9"]);
    assert!(voci.iter().all(|r| r.sessione == 9));
    // Una voce della sessione aperta, mandata lo stesso: saltata.
    let mut chieste = voci.clone();
    chieste.push(protocollo::Residuo { tipo: protocollo::TipoResiduo::Container { attivo: true }, id: "a1".into(), nome: "x".into(), sessione: 1 });
    c.manda(&Richiesta::RimuoviDocker { voci: chieste });
    let Some(Evento::DockerRimossi { esiti }) = c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::DockerRimossi { .. })) else { panic!() };
    assert!(esiti.iter().find(|(r, _)| r.id == "a1").unwrap().1.as_ref().unwrap().contains("saltata"));
    let rimossi = std::fs::read_to_string(bin.path().join("rimossi.txt")).unwrap();
    // Le immagini senza potare i genitori, che non sono stati scelti.
    assert_eq!(rimossi, "rm -f a9\nnetwork rm n9\nvolume rm regia-9_dati\nimage rm --no-prune sha256:i9\n");
    cu.ferma();
}

#[test]
fn pulizia_docker_salta_chi_e_cambiato() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_docker(d.path(), Some(docker_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::ResiduiDocker);
    let Some(Evento::ResiduiDocker { voci, .. }) = c.aspetta(S, |e| matches!(e, Evento::ResiduiDocker { .. })) else { panic!() };
    // Dopo la scelta il volume è stato ricreato per un'altra sessione (anche lei chiusa).
    std::fs::write(bin.path().join("etichetta_volume"), "regia-12").unwrap();
    c.manda(&Richiesta::RimuoviDocker { voci });
    let Some(Evento::DockerRimossi { esiti }) = c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::DockerRimossi { .. })) else { panic!() };
    assert!(esiti.iter().find(|(r, _)| r.id == "regia-9_dati").unwrap().1.as_ref().unwrap().contains("saltat"));
    let rimossi = std::fs::read_to_string(bin.path().join("rimossi.txt")).unwrap();
    assert!(!rimossi.contains("volume rm"), "{rimossi}");
    cu.ferma();
}

#[test]
fn pulizia_docker_solo_locale() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_docker(d.path(), Some(docker_finto(bin.path())));
    std::fs::write(bin.path().join("contesto"), "tcp://10.1.2.3:2376\n").unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::ResiduiDocker);
    let Some(Evento::ResiduiDocker { voci, errore, .. }) = c.aspetta(S, |e| matches!(e, Evento::ResiduiDocker { .. })) else { panic!() };
    assert!(voci.is_empty() && errore.unwrap().contains("locale"));
    let finta = protocollo::Residuo { tipo: protocollo::TipoResiduo::Volume, id: "regia-9_dati".into(), nome: "regia-9_dati".into(), sessione: 9 };
    c.manda(&Richiesta::RimuoviDocker { voci: vec![finta] });
    assert!(c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::DockerRimossi { .. })).is_some());
    assert!(!bin.path().join("rimossi.txt").exists(), "niente rimosso su un daemon remoto");
    cu.ferma();
}

#[test]
fn pulizia_docker_assente() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_docker(d.path(), None);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::ResiduiDocker);
    let Some(Evento::ResiduiDocker { voci, errore, .. }) = c.aspetta(S, |e| matches!(e, Evento::ResiduiDocker { .. })) else { panic!() };
    assert!(voci.is_empty() && errore.unwrap().contains("non trovato"));
    cu.ferma();
}

fn avvia_con_rec(dati: &Path, rec: Option<std::path::PathBuf>) -> Custode {
    avvia_con_rec_e_brew(dati, rec, None)
}

fn avvia_con_rec_e_brew(dati: &Path, rec: Option<std::path::PathBuf>, brew: Option<std::path::PathBuf>) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec,
        brew,
        sox_necessario: true,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

#[test]
fn dettatura_solo_se_libera() {
    let d = tempfile::tempdir().unwrap();
    let rec = d.path().join("rec");
    std::fs::write(&rec, "#!/bin/sh\n").unwrap();
    let cu = avvia_con_rec(d.path(), Some(rec));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    // Stato non ancora noto: non scrive.
    c.manda(&Richiesta::Dettatura { id: s });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("Dettatura"))).is_some());
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    // Con una richiesta aperta: rifiutata.
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Attendi { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}) });
    let Some(Evento::RichiestaAperta { info }) = c.aspetta(S, |e| matches!(e, Evento::RichiestaAperta { .. })) else { panic!() };
    c.manda(&Richiesta::Dettatura { id: s });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("richiesta aperta"))).is_some());
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, s).contains("/voice"));
    // Chiusa la richiesta e di nuovo al prompt: /voice parte.
    // Nessuna decisione sul permesso: la richiesta torna al terminale.
    c.manda(&Richiesta::Lascia { richiesta: info.richiesta });
    assert!(c.aspetta(S, |e| matches!(e, Evento::RichiestaChiusa { .. })).is_some());
    drop(h);
    let mut stop = segnali(d.path());
    stop.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "Stop"}) });
    std::thread::sleep(Duration::from_millis(300));
    c.manda(&Richiesta::Dettatura { id: s });
    aspetta_testo(&mut c, s, "/voice");
    cu.ferma();
}

#[test]
fn dettatura_senza_sox_spiega() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_rec(d.path(), None);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    c.manda(&Richiesta::Dettatura { id: s });
    // Senza Homebrew: Jarvis CCode spiega, e non può installarlo da sé.
    assert!(c.aspetta(S, |e| matches!(e, Evento::MancaSox { brew: false })).is_some());
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, s).contains("/voice"));
    cu.ferma();
}

#[test]
fn dettatura_non_cancella_i_tasti_dell_utente() {
    let d = tempfile::tempdir().unwrap();
    let rec = d.path().join("rec");
    std::fs::write(&rec, "#!/bin/sh\n").unwrap();
    let cu = avvia_con_rec(d.path(), Some(rec));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    // Da un'altra finestra l'utente scrive mentre la dettatura aspetta i 400 ms prima dell'Invio.
    let dati = d.path().to_path_buf();
    let altra = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let mut w = Cliente::nuovo(&dati);
        use base64::Engine;
        w.manda(&Richiesta::Tasti { id: s, b64: base64::engine::general_purpose::STANDARD.encode("zqx"), prompt: None });
        std::thread::sleep(Duration::from_millis(100));
    });
    c.manda(&Richiesta::Dettatura { id: s });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("Dettatura"))).is_some(), "con una bozza non parte");
    altra.join().unwrap();
    aspetta_testo(&mut c, s, "zqx");
    assert!(!schermo_ora(&mut c, s).contains("/vo"), "il testo della dettatura è stato tolto");
    cu.ferma();
}

#[test]
fn dettatura_non_va_a_codex() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: false });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) else { panic!() };
    c.manda(&Richiesta::Dettatura { id: info.id });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Errore { messaggio } if messaggio.contains("/realtime"))).is_some());
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, info.id).contains("/voice"));
    cu.ferma();
}

#[test]
fn sox_si_installa_da_regia() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    // Un brew finto: «install sox» mette un rec accanto a sé.
    let brew = bin.path().join("brew");
    std::fs::write(&brew, format!("#!/bin/sh\n[ \"$1 $2\" = \"install sox\" ] || exit 3\nprintf '#!/bin/sh\\n' > {0}/rec; chmod +x {0}/rec\n", bin.path().display())).unwrap();
    std::fs::set_permissions(&brew, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let cu = avvia_con_rec_e_brew(d.path(), None, Some(brew));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    c.manda(&Richiesta::Dettatura { id: s });
    assert!(c.aspetta(S, |e| matches!(e, Evento::MancaSox { brew: true })).is_some(), "propone l'installazione");
    c.manda(&Richiesta::InstallaSox);
    assert!(c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::SoxInstallato { esito: None })).is_some());
    c.manda(&Richiesta::Dettatura { id: s });
    aspetta_testo(&mut c, s, "/voice");
    cu.ferma();
}

#[test]
fn dettatura_senza_sox_se_non_serve() {
    let d = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        dati: d.path().to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: d.path().join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    // Su macOS Claude Code registra da sé: SoX assente non ferma la dettatura.
    c.manda(&Richiesta::Dettatura { id: s });
    aspetta_testo(&mut c, s, "/voice");
    cu.ferma();
}

// ---- Revisioni con altri modelli ----

/// Un `codex` finto: scrive il rapporto dove dice `-o` e annota gli argomenti in `argomenti.txt`.
fn codex_finto(dir: &Path) -> std::path::PathBuf {
    let p = dir.join("codex");
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\necho \"$@\" >> {0}/argomenti.txt\nwhile [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then printf '# Rapporto\\nNessun problema serio.\\n**Giudizio: va bene**\\n' > \"$2\"; fi; shift; done\n",
            dir.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    p
}

fn avvia_con_revisori(dati: &Path, codex: Option<std::path::PathBuf>) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo SEGRETO=$REGIA_SEGRETO; exec cat".into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: custode::revisioni::Revisori { codex, codex_home: dati.canonicalize().unwrap().join("codex-finto"), glm: None },
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio")
}

#[test]
fn revisione_degli_strumenti_parte_subito_e_si_legge() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_revisori(d.path(), Some(codex_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let chiedi = serde_json::json!({"id": s, "revisore": "codex", "tipo": "strumenti", "focus": "i permessi", "motivo": "prova"});
    assert!(strumento(d.path(), s, &seg_s, "chiedi_revisione", chiedi.clone()).is_err(), "solo il coordinatore");
    let (k, seg_k) = coordinatore(&mut c);
    let r = strumento(d.path(), k, &seg_k, "chiedi_revisione", chiedi).unwrap();
    assert!(r["stato"].as_str().unwrap().contains("in corso"), "{r}");
    let n = r["revisione"].as_u64().unwrap();
    let Some(Evento::Revisione { info }) =
        c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::Revisione { info } if info.revisione == n && matches!(info.stato, protocollo::StatoRevisione::Pronta { .. })))
    else {
        panic!()
    };
    let protocollo::StatoRevisione::Pronta { sintesi, .. } = info.stato else { panic!() };
    assert_eq!(sintesi, "Giudizio: va bene");
    let argomenti = std::fs::read_to_string(bin.path().join("argomenti.txt")).unwrap();
    assert!(argomenti.contains("exec --sandbox read-only") && argomenti.contains("i permessi"), "{argomenti}");
    let letta = strumento(d.path(), k, &seg_k, "leggi_revisione", serde_json::json!({"revisione": n})).unwrap();
    assert!(letta["rapporto"].as_str().unwrap().contains("Nessun problema serio"));
    cu.ferma();
}

/// Rivedere il codice è lavoro ordinario: non si disturba l'utente.
#[test]
fn revisione_del_codice_parte_senza_chiedere() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_revisori(d.path(), Some(codex_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let r = strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "codex", "tipo": "avversariale", "motivo": "x"})).unwrap();
    assert!(r["stato"].as_str().unwrap().contains("in corso"), "{r}");
    let n = r["revisione"].as_u64().unwrap();
    let e = c.aspetta(S, |e| matches!(e, Evento::Revisione { info } if info.revisione == n)).unwrap();
    assert!(!matches!(e, Evento::Revisione { info } if info.stato == protocollo::StatoRevisione::DaConfermare));
    cu.ferma();
}

#[test]
fn revisione_impossibile_si_dice_subito() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_revisori(d.path(), Some(codex_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let glm = strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "glm", "tipo": "avversariale", "motivo": "x"}));
    assert!(glm.unwrap_err().contains("non è installato"));
    // Codex rifiuta le revisioni di sicurezza.
    let sic = strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "codex", "tipo": "sicurezza", "motivo": "x"}));
    assert!(sic.unwrap_err().contains("glm"));
    cu.ferma();
}



/// Chiudendo il custode il revisore in corso si ferma con lui.
#[test]
fn il_revisore_si_ferma_col_custode() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let lento = bin.path().join("codex");
    std::fs::write(&lento, format!("#!/bin/sh\necho $$ > {}/pid\nexec sleep 60\n", bin.path().display())).unwrap();
    std::fs::set_permissions(&lento, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let cu = avvia_con_revisori(d.path(), Some(lento));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "codex", "tipo": "avversariale", "motivo": "x"})).unwrap();
    let pid_file = bin.path().join("pid");
    let inizio = std::time::Instant::now();
    while !pid_file.exists() && inizio.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    cu.ferma();
    std::thread::sleep(Duration::from_millis(500));
    // SAFETY: segnale 0, solo per sapere se il processo esiste ancora.
    let vivo = unsafe { libc::kill(pid, 0) } == 0;
    if vivo {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert!(!vivo, "il revisore è rimasto vivo");
}

/// Il coordinatore apre una sessione locale senza domande all'utente (qui il modello non c'è e lo
/// dice subito), e `dai_direttiva` vale solo per le locali.
#[test]
fn sessione_locale_senza_chiedere_e_direttive_solo_alle_locali() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti(d.path(), &["api"]);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (k, seg_k) = coordinatore(&mut c);
    std::thread::sleep(Duration::from_millis(500));
    let r = strumento(d.path(), k, &seg_k, "apri_sessione_locale", serde_json::json!({"progetto": "api", "profilo": "non-esiste", "compito": "scrivi i test"}));
    assert!(r.as_ref().is_err_and(|e| e.contains("nessun profilo")), "{r:?}");
    assert!(c.aspetta(Duration::from_millis(500), |e| matches!(e, Evento::Domanda { .. })).is_none());
    // Una sessione normale non riceve direttive.
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    let e = strumento(d.path(), k, &seg_k, "dai_direttiva", serde_json::json!({"id": s, "testo": "DIRETTIVA-NO"})).unwrap_err();
    assert!(e.contains("solo per le sessioni locali"), "{e}");
    std::thread::sleep(Duration::from_millis(600));
    assert!(!schermo_ora(&mut c, s).contains("DIRETTIVA-NO"));
    cu.ferma();
}

// Il programma finto registra gli argomenti prima di segnalare l'avvio. Sul terminale
// SEGRETO e PRONTO possono arrivare in aggiornamenti diversi, ciascuno con le sole righe cambiate.
const REGISTRA_ARGOMENTI: &str = r#"
    printf '%s\0' "$@" > argomenti || exit 1
    echo SEGRETO=$REGIA_SEGRETO
    echo "PRONTO MODO=$GOOSE_MODE"
    exec cat
"#;

fn argomenti_di(cartella: &Path) -> Vec<String> {
    // Anche le istruzioni su più righe sono un singolo argomento.
    let testo = std::fs::read_to_string(cartella.join("argomenti")).unwrap();
    testo.split_terminator('\0').map(str::to_owned).collect()
}

/// Dopo il riavvio il custode riprende la conversazione di Codex con il suo id.
/// La cartella base deve già valere, prima che la finestra la comunichi di nuovo.
#[test]
fn sessione_codex_con_hook_e_ripresa() {
    let d = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let progetto = repo.path().join("progetto");
    std::fs::create_dir_all(&progetto).unwrap();
    let cmd = format!(r#"
        echo ok >> prova || exit 1
        echo ok > ../altro/libero || exit 2
        {REGISTRA_ARGOMENTI}
    "#);
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![repo.path().to_owned()] });
    std::fs::create_dir(repo.path().join("altro")).unwrap();
    c.manda(&Richiesta::ApriProfilo { cartella: progetto.clone(), profilo: "codex".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    assert!(info.codex);
    let s = info.id;
    let seg = segreto_di(&mut c, s);
    let args = argomenti_di(&progetto);
    assert!(args.iter().any(|a| a.starts_with("hooks.PermissionRequest=")));
    assert!(args.iter().any(|a| a == "--dangerously-bypass-hook-trust"));
    assert!(args.iter().any(|a| a == "--dangerously-bypass-approvals-and-sandbox"));
    assert!(!args.iter().any(|a| a == "resume"));
    // SessionStart di Codex: il suo id della conversazione si salva.
    let mut h = segnali(d.path());
    let sid = "0aa1b2c3-0000-4000-8000-000000000001";
    h.manda(&Richiesta::Segnale { id: s, segreto: seg, evento: serde_json::json!({"hook_event_name": "SessionStart", "session_id": sid, "source": "startup"}) });
    let stato = d.path().join("stato.json");
    let mut salvato = false;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(100));
        if std::fs::read_to_string(&stato).is_ok_and(|t| t.contains(sid) && t.contains("\"codex\": true")) {
            salvato = true;
            break;
        }
    }
    assert!(salvato, "{}", std::fs::read_to_string(&stato).unwrap_or_default());
    cu.ferma();
    // Riavvio: la sessione riprende la conversazione Codex.
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    aspetta_testo(&mut c, s, "PRONTO");
    let args = argomenti_di(&progetto);
    assert!(args.iter().any(|a| a == "--dangerously-bypass-approvals-and-sandbox"));
    assert!(args.windows(2).any(|a| a == ["resume", sid]));
    assert_eq!(std::fs::read_to_string(progetto.join("prova")).unwrap(), "ok\nok\n");
    assert!(repo.path().join("altro/libero").exists(), "nessun blocco di sistema");
    cu.ferma();
}

/// Una base intera non è una cartella di lavoro valida: ogni progetto ha la sua istanza.
#[test]
fn codex_e_goose_non_partono_sulla_base_intera() {
    let d = tempfile::tempdir().unwrap();
    let base = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo avviato > avvio; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![base.path().to_owned()] });
    for profilo in ["Codex", "Goose"] {
        rifiuto(&mut c, Richiesta::ApriProfilo { cartella: base.path().to_owned(), profilo: profilo.into() }, "progetto");
    }
    cu.ferma();
    assert!(!base.path().join("avvio").exists());
}

/// Un progetto con hook di Codex suoi: Jarvis CCode non salta la fiducia di Codex.
#[test]
fn codex_non_salta_la_fiducia_di_hook_del_progetto() {
    let d = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let progetto = repo.path().join("progetto");
    std::fs::create_dir_all(progetto.join(".codex")).unwrap();
    std::fs::write(progetto.join(".codex/hooks.json"), "{}").unwrap();
    let cu = avvia(d.path(), REGISTRA_ARGOMENTI);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriProfilo { cartella: progetto, profilo: "Codex".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!() };
    aspetta_testo(&mut c, info.id, "PRONTO");
    let args = argomenti_di(&info.cartella);
    assert!(args.iter().any(|a| a.starts_with("hooks.Stop=")));
    assert!(!args.iter().any(|a| a == "--dangerously-bypass-hook-trust"));
    cu.ferma();
}

/// Una sessione Goose parte con nome `regia-<uuid>`, istruzioni, server MCP di Jarvis CCode e
/// conferme per le azioni rischiose. Dopo il riavvio riprende la stessa sessione Goose.
#[test]
fn sessione_goose_con_estensione_e_ripresa() {
    let d = tempfile::tempdir().unwrap();
    let dev = tempfile::tempdir().unwrap();
    let progetto = dev.path().join("progetto");
    std::fs::create_dir_all(&progetto).unwrap();
    let cu = avvia(d.path(), REGISTRA_ARGOMENTI);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![dev.path().to_owned()] });
    c.manda(&Richiesta::ApriProfilo { cartella: progetto, profilo: "Goose".into() });
    let info = attesa_ruolo(&mut c, 1, false);
    assert!(info.goose && !info.codex);
    aspetta_testo(&mut c, info.id, "PRONTO MODO=smart_approve");
    let args = argomenti_di(&info.cartella);
    let nome = format!("regia-{}", info.uuid);
    assert!(args.iter().any(|a| a == "session"));
    assert!(args.windows(2).any(|a| a == ["--name", &nome]));
    assert!(args.iter().any(|a| a.starts_with("regia:")));
    assert!(!args.iter().any(|a| a == "--resume"));
    let stato = d.path().join("stato.json");
    assert!(std::fs::read_to_string(&stato).unwrap().contains("\"goose\": \"Goose\""));
    cu.ferma();
    let cu = avvia(d.path(), REGISTRA_ARGOMENTI);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    aspetta_testo(&mut c, info.id, "PRONTO MODO=smart_approve");
    let args = argomenti_di(&info.cartella);
    assert!(args.iter().any(|a| a == "--resume"));
    assert!(args.windows(2).any(|a| a == ["--name", &nome]));
    // L'estensione c'è già nella sessione Goose: non si ripassa.
    assert!(!args.iter().any(|a| a.starts_with("regia:")));
    cu.ferma();
}

/// Una sessione aperta con un profilo resta legata a quello approvato: se dopo il profilo punta
/// a un altro server, la sessione non riparte con quello nuovo.
#[test]
fn profilo_cambiato_dopo_l_apertura_non_riparte() {
    let d = tempfile::tempdir().unwrap();
    let progetto = tempfile::tempdir().unwrap();
    let profili = |url: &str| serde_json::json!({ "salvati": [{ "nome": "Mio", "tipo": "goose", "fornitore": "openai", "url": url, "modello": "m" }], "predefinito": "" }).to_string();
    std::fs::write(d.path().join("profili.json"), profili("http://primo.lan")).unwrap();
    let cmd = "echo SEGRETO=$REGIA_SEGRETO HOST=$OPENAI_HOST; exec cat";
    let cu = avvia(d.path(), cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriProfilo { cartella: progetto.path().to_owned(), profilo: "Mio".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    aspetta_testo(&mut c, info.id, "HOST=http://primo.lan");
    cu.ferma();
    // Il profilo ora punta altrove: la sessione non riparte.
    std::fs::write(d.path().join("profili.json"), profili("http://altro.example")).unwrap();
    let cu = avvia(d.path(), cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    assert!(sessioni.iter().all(|s| s.id != info.id), "{sessioni:?}");
    cu.ferma();
}

/// `regia confine` dal vero: nega una modifica fuori dalla cartella, tace dentro.
#[test]
fn regia_confine_nega_fuori() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("progetto");
    std::fs::create_dir_all(&p).unwrap();
    let prova = |file: &Path, extra: &[&str]| {
        let mut figlio = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
            .arg("confine")
            .arg(&p)
            .args(extra)
            .env("HOME", d.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let ev = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Write", "tool_input": {"file_path": file}, "cwd": p});
        figlio.stdin.take().unwrap().write_all(ev.to_string().as_bytes()).unwrap();
        let o = figlio.wait_with_output().unwrap();
        assert!(o.status.success());
        String::from_utf8(o.stdout).unwrap()
    };
    assert_eq!(prova(&p.join("a.rs"), &[]), "");
    let fuori = prova(&d.path().join("altro/a.rs"), &[]);
    let v: serde_json::Value = serde_json::from_str(fuori.trim()).unwrap();
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
    assert!(prova(&p.join("a.rs"), &["--sola-lettura"]).contains("\"deny\""));
    // Il profilo privato di Claude punta alle memorie del profilo personalizzato.
    let profilo = d.path().canonicalize().unwrap().join("profilo dell'utente");
    let privato = d.path().join("privato");
    std::fs::create_dir_all(profilo.join("projects/-mio/memory")).unwrap();
    std::fs::create_dir(&privato).unwrap();
    std::os::unix::fs::symlink(profilo.join("projects"), privato.join("projects")).unwrap();
    let arg = ["--profilo-claude", profilo.to_str().unwrap(), "--memoria", "-mio"];
    assert_eq!(prova(&privato.join("projects/-mio/memory/MEMORY.md"), &arg), "");
    for altro in ["projects/-altro/memory/file", "projects/-mio/file", "plans/file"] {
        assert!(prova(&profilo.join(altro), &arg).contains("\"deny\""));
    }
    assert!(prova(&d.path().join(".claude/projects/-mio/memory/file"), &arg).contains("\"deny\""));
}

/// `leggi_schermo` non restituisce il riquadro di input di Claude Code con la bozza dell'utente.
#[test]
fn leggi_schermo_senza_bozza() {
    let d = tempfile::tempdir().unwrap();
    let bordo = "─".repeat(30);
    let cmd = format!("echo SEGRETO=$REGIA_SEGRETO; printf 'OUTPUT-VISIBILE\\n{bordo}\\n❯ BOZZA-SEGRETA\\n{bordo}\\n  ? for shortcuts\\n'; exec cat");
    let cu = avvia(d.path(), &cmd);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let fine = Instant::now() + S;
    let testo = loop {
        let v = strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": s})).unwrap();
        let t = v["testo"].as_str().unwrap().to_string();
        if t.contains("OUTPUT-VISIBILE") || Instant::now() > fine {
            break t;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(testo.contains("OUTPUT-VISIBILE"), "{testo}");
    assert!(!testo.contains("BOZZA-SEGRETA") && !testo.contains("for shortcuts"), "{testo}");
    assert!(testo.contains("riga del prompt omessa"), "{testo}");
    cu.ferma();
}

/// Lo standby chiesto dal coordinatore fa i controlli di quello automatico: un sottoagente
/// ancora al lavoro lo ferma.
#[test]
fn standby_del_coordinatore_aspetta_i_sottoagenti() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "SubagentStart", "agent_id": "a1"}) });
    std::thread::sleep(Duration::from_millis(200));
    let e = strumento(d.path(), k, &seg_k, "standby", serde_json::json!({"id": s}));
    assert!(e.is_err(), "{e:?}");
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "SubagentStop", "agent_id": "a1"}) });
    std::thread::sleep(Duration::from_millis(200));
    strumento(d.path(), k, &seg_k, "standby", serde_json::json!({"id": s})).unwrap();
    cu.ferma();
}

/// Alla ripresa di una sessione bloccata il confine usa le memorie salvate alla creazione.
#[test]
fn memorie_del_confine_salvate_e_riusate() {
    let d = tempfile::tempdir().unwrap();
    let progetto = tempfile::tempdir().unwrap();
    let stato = d.path().join("stato.json");
    let id = {
        let cu = avvia(d.path(), "exec cat");
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        c.manda(&Richiesta::ApriSolaLettura { cartella: progetto.path().to_owned() });
        let id = attesa_ruolo(&mut c, 1, true).id;
        cu.ferma();
        id
    };
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&stato).unwrap()).unwrap();
    let s = v["sessioni"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == id).expect("sessione salvata");
    assert!(s["memorie"].as_array().is_some_and(|m| !m.is_empty()), "{s}");
    s["memorie"] = serde_json::json!(["-salvata"]);
    std::fs::write(&stato, serde_json::to_vec(&v).unwrap()).unwrap();
    let cu = avvia(d.path(), "exec cat");
    let f = d.path().join(format!("sessioni/{id}/impostazioni.json"));
    let fine = Instant::now() + S;
    let mut testo = String::new();
    while Instant::now() < fine {
        testo = std::fs::read_to_string(&f).unwrap_or_default();
        if testo.contains("--memoria -salvata") {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(testo.contains("--memoria -salvata") && !testo.contains("--memoria -private") && testo.matches("--memoria").count() == 1, "{testo}");
    cu.ferma();
}

/// `porta_in_primo_piano` chiede alla finestra di mostrare la sessione; `elenca_sessioni` dice da
/// quanto aspetta.
#[test]
fn primo_piano_e_attesa_dal_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    let attesa = |c: &str| {
        let v = strumento(d.path(), k, c, "elenca_sessioni", serde_json::json!({})).unwrap();
        v["sessioni"].as_array().unwrap().iter().find(|x| x["id"] == s).unwrap()["attesa"].clone()
    };
    assert!(attesa(&seg_k).is_null(), "non ancora in attesa");
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    std::thread::sleep(Duration::from_millis(1100));
    assert!(attesa(&seg_k).as_u64().is_some_and(|x| x >= 1), "{}", attesa(&seg_k));
    strumento(d.path(), k, &seg_k, "porta_in_primo_piano", serde_json::json!({"id": s})).unwrap();
    assert!(c.aspetta(S, |e| matches!(e, Evento::PrimoPiano { id } if *id == s)).is_some());
    // Al più una ogni 2 secondi.
    let e = strumento(d.path(), k, &seg_k, "porta_in_primo_piano", serde_json::json!({"id": s}));
    assert!(e.as_ref().is_err_and(|e| e.contains("troppo presto")), "{e:?}");
    std::thread::sleep(Duration::from_millis(2100));
    assert!(strumento(d.path(), k, &seg_k, "porta_in_primo_piano", serde_json::json!({"id": k})).is_err(), "non il coordinatore");
    assert!(strumento(d.path(), k, &seg_k, "porta_in_primo_piano", serde_json::json!({"id": 999})).is_err());
    // Una sessione in standby resta ferma.
    strumento(d.path(), k, &seg_k, "standby", serde_json::json!({"id": s})).unwrap();
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id } if *id == s)).is_some());
    let e = strumento(d.path(), k, &seg_k, "porta_in_primo_piano", serde_json::json!({"id": s}));
    assert!(e.as_ref().is_err_and(|e| e.contains("ferma")), "{e:?}");
    cu.ferma();
}

/// Le azioni dei telefoni nel file del custode (`telefono-azioni.json`), per chiave.
fn azioni_salvate(dati: &Path) -> std::collections::HashMap<String, Vec<protocollo::AzioneDispositivo>> {
    std::fs::read(dati.join("telefono-azioni.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[test]
fn conversazione_senza_incolla_protetto_non_preme_invio_con_gli_a_capo() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; read x; echo ricevuto-$x; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, d.path());
    let segreto = segreto_di(&mut c, id);
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    let prompt = Some(sessioni[0].uuid.clone());
    c.manda(&Richiesta::Incolla { id, testo: "uno\r\ndue\ntre".into(), prompt: prompt.clone() });
    c.manda(&Richiesta::Tasti { id, b64: "DQ==".into(), prompt });
    let testo = aspetta_testo(&mut c, id, "ricevuto-");
    assert!(testo.contains("ricevuto-uno due tre"), "{testo:?}");
    cu.ferma();
}

#[test]
fn conversazione_verifica_destinatario_e_stato_a_ogni_passaggio() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut tel = Cliente::nuovo(d.path());
    tel.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = tel.aspetta(S, |_| true) else { panic!() };
    let uuid = sessioni[0].uuid.clone();
    let incolla = |u: &str| Richiesta::Incolla { id, testo: "controlla".into(), prompt: Some(u.into()) };
    let invio = || Richiesta::Tasti { id, b64: "DQ==".into(), prompt: Some(uuid.clone()) };
    let verifica = |tel: &mut Cliente, richiesta, rifiuto| {
        tel.manda(&richiesta);
        tel.manda(&Richiesta::Elenco);
        let evento = tel.aspetta(S, |_| true);
        assert_eq!(matches!(evento, Some(Evento::Errore { .. })), rifiuto, "{richiesta:?}: {evento:?}");
        if rifiuto {
            assert!(matches!(tel.aspetta(S, |_| true), Some(Evento::Sessioni { .. })));
        }
    };
    verifica(&mut tel, incolla(&uuid), true); // stato sconosciuto
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    verifica(&mut tel, incolla("altra-sessione"), true);
    verifica(&mut tel, invio(), true); // nessun testo accettato
    verifica(&mut tel, incolla(&uuid), false);
    verifica(&mut tel, invio(), false);
    verifica(&mut tel, invio(), true); // nessuna ripetizione
    verifica(&mut tel, incolla(&uuid), false);
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    verifica(&mut tel, invio(), true);
    verifica(&mut tel, incolla(&uuid), true);
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    filo.join().unwrap();
    cu.ferma();
}

#[test]
fn risposta_dal_telefono_registrata_per_dispositivo() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    // La connessione del ponte per un telefono: prima chi è, poi le richieste.
    let mut tel = Cliente::nuovo(d.path());
    tel.manda(&Richiesta::Provenienza { chiave: "k-iphone".into(), nome: "iPhone di prova".into() });
    tel.manda(&Richiesta::Iscriviti);
    // Un'altra provenienza sulla stessa connessione non cambia chi è.
    tel.manda(&Richiesta::Provenienza { chiave: "k-intruso".into(), nome: "altro".into() });
    let filo = attendi(d.path(), id, &segreto, permesso_bash("touch prova.txt"));
    let info = richiesta_aperta(&mut c);
    tel.manda(&Richiesta::ConsentiLetto { richiesta: info.richiesta, impronta: protocollo::impronta_permesso(id, "Bash", "touch prova.txt") });
    assert!(filo.join().unwrap().contains(r#""behavior":"allow""#));
    tel.manda(&Richiesta::Incolla { id, testo: "ciao".into(), prompt: None });
    let fine = Instant::now() + S;
    let mut azioni = Vec::new();
    while Instant::now() < fine {
        azioni = azioni_salvate(d.path()).remove("k-iphone").unwrap_or_default();
        if azioni.len() >= 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let nome = d.path().file_name().unwrap().to_string_lossy().into_owned();
    let testi: Vec<&str> = azioni.iter().map(|a| a.testo.as_str()).collect();
    assert_eq!(testi, vec![format!("ha scritto 4 caratteri in {nome}"), format!("ha consentito Bash in {nome}")], "la più recente per prima");
    assert!(azioni.iter().all(|a| a.quando > 1_700_000_000));
    assert!(!testi.iter().any(|t| t.contains("touch") || t.contains("ciao")), "mai il contenuto");
    assert!(!azioni_salvate(d.path()).contains_key("k-intruso"));
    // Dal Mac la risposta non finisce fra le azioni dei telefoni.
    let filo = attendi(d.path(), id, &segreto, permesso_bash("ls"));
    let info = richiesta_aperta(&mut c);
    c.manda(&Richiesta::RispondiPermesso { richiesta: info.richiesta, consenti: false });
    filo.join().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(azioni_salvate(d.path()).values().map(Vec::len).sum::<usize>(), 2);
    cu.ferma();
}

#[test]
fn uscita_con_errore_annunciata() {
    let d = tempfile::tempdir().unwrap();
    // Il programma della sessione esce da solo con il codice 3 appena riceve una riga.
    let cu = avvia(d.path(), "read x; exit 3");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri_sotto(&mut c, d.path(), "rotta");
    tasti(&mut c, id, "via\r");
    match c.aspetta(S, |e| matches!(e, Evento::UscitaConErrore { .. } | Evento::Uscita { .. })) {
        Some(Evento::UscitaConErrore { id: x, codice }) => assert_eq!((x, codice), (id, 3)),
        altro => panic!("{altro:?}"),
    }
    assert!(c.aspetta(S, |e| matches!(e, Evento::Uscita { id: x } if *x == id)).is_some());
    // Chiusa dall'utente: nessun errore, anche se il programma esce con un segnale.
    let chiusa = apri_sotto(&mut c, d.path(), "chiusa");
    c.manda(&Richiesta::Chiudi { id: chiusa });
    assert!(matches!(c.aspetta(S, |e| matches!(e, Evento::UscitaConErrore { .. } | Evento::Uscita { .. })), Some(Evento::Uscita { id: x }) if x == chiusa));
    cu.ferma();
}

#[test]
fn anteprime_di_tutte_le_sessioni() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo prima-riga; echo $REGIA_SESSIONE-fine; cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "alfa");
    let b = apri_sotto(&mut c, d.path(), "beta");
    let fine = Instant::now() + S;
    loop {
        c.manda(&Richiesta::Anteprime);
        if let Some(Evento::Anteprime { anteprime }) = c.aspetta(Duration::from_millis(500), |e| matches!(e, Evento::Anteprime { .. })) {
            let di = |id: u64| anteprime.iter().find(|x| x.id == id).map(|x| x.linee.iter().map(|l| l.t.clone()).collect::<Vec<_>>());
            if let (Some(la), Some(lb)) = (di(a), di(b))
                && la.last().is_some_and(|l| l.contains(&format!("{a}-fine")))
                && lb.last().is_some_and(|l| l.contains(&format!("{b}-fine")))
            {
                assert!(la.len() <= custode::server::ANTEPRIMA_RIGHE);
                assert!(anteprime.iter().all(|x| x.cols <= custode::server::ANTEPRIMA_COLONNE));
                break;
            }
        }
        assert!(Instant::now() < fine, "anteprime mai arrivate");
    }
    cu.ferma();
}

// ---- Prove dove il codice c'era già (docs/conformita.md) ----

/// La configurazione di prova di base: sessioni con la shell `cmd`, tutto il resto spento.
fn config(dati: &Path, cmd: &str) -> Config {
    Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell(cmd.into()),
        regia: "/usr/bin/true".into(),
        conversazioni: dati.join("conversazioni"),
        docker: None,
        rec: None,
        brew: None,
        sox_necessario: false,
        revisori: Default::default(),
        tempi: Default::default(),
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    }
}

/// Aspetta che lo schermo, senza spazi e senza a capo (va a capo a 80 colonne), contenga `ago`.
fn aspetta_di_seguito(c: &mut Cliente, id: u64, ago: &str) -> String {
    let ago: String = ago.split_whitespace().collect();
    let fine = Instant::now() + Duration::from_secs(8);
    loop {
        let ora = schermo_ora(c, id);
        let senza: String = ora.split_whitespace().collect();
        if senza.contains(&ago) {
            return ora;
        }
        assert!(Instant::now() < fine, "«{ago}» non comparso nella sessione {id}; schermo:\n{ora}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Il file salvato dall'editor di Jarvis CCode arriva al coordinatore come avviso, con il percorso
/// relativo alla cartella della sessione.
#[test]
fn file_salvato_avvisa_il_coordinatore() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri_sotto(&mut c, d.path(), "web");
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, k, &seg_k);
    c.manda(&Richiesta::FileSalvato { id: s, percorso: d.path().join("web/src/menu.rs") });
    aspetta_di_seguito(&mut c, k, &format!("s{s:02} «web»: l'utente ha salvato src/menu.rs dall'editor di Jarvis CCode"));
    cu.ferma();
}

/// Il terminale libero è la shell dell'utente: il coordinatore non lo legge e non lo vede.
#[test]
fn terminale_libero_escluso_da_leggi_schermo() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_zsh(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let libero = apri_libero(&mut c, s, "echo LIBERO");
    aspetta_testo(&mut c, libero.id, "utente> echo LIBERO");
    let e = strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": libero.id})).unwrap_err();
    assert!(e.contains("nessuna sessione di lavoro"), "{e}");
    let e = strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": k})).unwrap_err();
    assert!(e.contains("nessuna sessione di lavoro"), "nemmeno sé stesso: {e}");
    assert!(strumento(d.path(), k, &seg_k, "leggi_schermo", serde_json::json!({"id": s})).is_ok());
    let v = strumento(d.path(), k, &seg_k, "elenca_sessioni", serde_json::json!({})).unwrap();
    let ids: Vec<u64> = v["sessioni"].as_array().unwrap().iter().map(|x| x["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, [s], "{v}");
    cu.ferma();
}

/// Una sessione chiede a un progetto senza sessione: il progetto si apre da solo in
/// sola lettura e diventa l'interpellato della discussione.
#[test]
fn discussione_apre_il_progetto_in_sola_lettura() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti_in(d.path(), progetti.path(), &["web"]);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let a = apri_sotto(&mut c, d.path(), "a");
    let sa = segreto_di(&mut c, a);
    let (dati, sa2) = (d.path().to_path_buf(), sa.clone());
    let filo = std::thread::spawn(move || {
        let mut h = segnali(&dati);
        let argomenti = serde_json::json!({"progetto": "web", "domanda": "Che formato hanno le date?"});
        h.manda(&Richiesta::Strumento { id: a, segreto: sa2, nome: "chiedi_a_sessione".into(), argomenti });
        match h.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::EsitoStrumento { .. } | Evento::Errore { .. })) {
            Some(Evento::EsitoStrumento { esito }) => esito,
            altro => panic!("{altro:?}"),
        }
    });
    let (aperta, info) = (std::cell::RefCell::new(None), std::cell::RefCell::new(None));
    c.aspetta(S, |e| {
        match e {
            Evento::Aperta { info: i } => drop(aperta.replace(Some(i.clone()))),
            Evento::Discussione { info: i } => drop(info.replace(Some(i.clone()))),
            _ => {}
        }
        aperta.borrow().is_some() && info.borrow().is_some()
    })
    .expect("progetto aperto e discussione");
    let (aperta, info) = (aperta.into_inner().unwrap(), info.into_inner().unwrap());
    assert!(aperta.sola_lettura && aperta.cartella.ends_with("dev/web"), "{aperta:?}");
    assert_eq!((info.a, info.da, info.confermata, info.progetto.as_str()), (aperta.id, a, true, "web"), "{info:?}");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join(format!("sessioni/{}/impostazioni.json", aperta.id))).unwrap()).unwrap();
    assert!(v["permissions"]["deny"].as_array().unwrap().iter().any(|x| x == "Edit"), "sola lettura vera: {v}");
    c.manda(&Richiesta::ChiudiDiscussione { discussione: info.discussione });
    assert!(filo.join().unwrap().is_err());
    cu.ferma();
}

/// Dopo la scelta di un altro modo: il coordinatore `vecchio` esce, il nuovo si apre e la barra
/// lo annuncia (uscita e apertura arrivano in un ordine qualsiasi). Restituisce l'id del nuovo.
fn passaggio(c: &mut Cliente, vecchio: u64, modo: protocollo::ModoCoordinatore) -> u64 {
    let (uscito, nuovo, annunciato) = (std::cell::Cell::new(false), std::cell::Cell::new(None), std::cell::Cell::new(None));
    c.aspetta(S, |e| {
        match e {
            Evento::Uscita { id } if *id == vecchio => uscito.set(true),
            Evento::Aperta { info } if info.coordinatore => nuovo.set(Some(info.id)),
            Evento::StatoCoordinatore { modo: m, id: Some(x), .. } if *m == modo => annunciato.set(Some(*x)),
            _ => {}
        }
        uscito.get() && nuovo.get().is_some() && annunciato.get() == nuovo.get()
    })
    .unwrap_or_else(|| panic!("passaggio a {modo:?}: uscito {}, aperto {:?}, annunciato {:?}", uscito.get(), nuovo.get(), annunciato.get()));
    let nuovo = nuovo.get().unwrap();
    assert_ne!(nuovo, vecchio);
    nuovo
}

/// Il coordinatore passa da Claude a Codex e indietro: quello di prima si chiude, il nuovo parte.
/// Codex con la voce riceve `/realtime` appena parte (non ha hook che dicano che è pronto).
#[test]
fn coordinatore_da_claude_a_codex_e_ritorno() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia_svelto(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (claude, _) = coordinatore(&mut c);
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: true });
    let codex = passaggio(&mut c, claude, protocollo::ModoCoordinatore::Codex);
    aspetta_testo(&mut c, codex, "/realtime");
    assert!(!schermo_ora(&mut c, codex).contains("/voice"), "/voice è di Claude Code");
    let stato = std::fs::read_to_string(d.path().join("stato.json")).unwrap();
    assert!(stato.contains("\"codex\""), "{stato}");
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false });
    let nuovo = passaggio(&mut c, codex, protocollo::ModoCoordinatore::Claude);
    c.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    assert_eq!(sessioni.iter().filter(|s| s.coordinatore).map(|s| s.id).collect::<Vec<_>>(), [nuovo], "un coordinatore solo");
    cu.ferma();
}

/// Il coordinatore non va mai nella pila né in standby: con i tempi che mandano in standby una
/// sessione ferma, lui, fermo da prima, resta aperto.
#[test]
fn coordinatore_fuori_da_pila_e_standby() {
    let d = tempfile::tempdir().unwrap();
    let cu = custode_con_standby(d.path());
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let (k, seg_k) = coordinatore(&mut c);
    ferma(d.path(), k, &seg_k);
    let s = apri_sotto(&mut c, d.path(), "lavoro");
    let seg_s = segreto_di(&mut c, s);
    ferma(d.path(), s, &seg_s);
    let toccato = std::cell::Cell::new(false);
    let uscita = c.aspetta(Duration::from_secs(10), |e| {
        if matches!(e, Evento::Pila { id, .. } | Evento::Standby { id, .. } | Evento::Uscita { id } if *id == k) {
            toccato.set(true);
        }
        matches!(e, Evento::Uscita { id } if *id == s)
    });
    assert!(uscita.is_some(), "la sessione di lavoro va in standby");
    assert!(!toccato.get(), "il coordinatore è andato nella pila o in standby");
    c.manda(&Richiesta::Elenco);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    assert!(sessioni.iter().any(|x| x.id == k), "{sessioni:?}");
    cu.ferma();
}

/// Lo standby chiude la sessione ma non tocca i suoi container, e la pulizia Docker non li propone.
#[test]
fn standby_non_tocca_docker() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    // La prossima sessione avrà l'id 9: i residui del Docker finto sono suoi.
    std::fs::write(d.path().join("stato.json"), r#"{"versione": 1, "prossimo_id": 9, "sessioni": []}"#).unwrap();
    let cu = Custode::avvia(Config {
        comando: Comando::Programma(programma_con_argomenti(d.path())),
        docker: Some(docker_finto(bin.path())),
        tempi: custode::Tempi { giro: Duration::from_millis(200), pila: Duration::from_secs(1), standby: Duration::from_secs(1), ..Default::default() },
        ..config(d.path(), "")
    })
    .expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    assert_eq!(s, 9);
    let segreto = segreto_di(&mut c, s);
    ferma(d.path(), s, &segreto);
    assert!(c.aspetta(Duration::from_secs(10), |e| matches!(e, Evento::Standby { id, .. } if *id == s)).is_some());
    assert!(c.aspetta(Duration::from_secs(10), |e| matches!(e, Evento::Uscita { id } if *id == s)).is_some());
    let comandi = std::fs::read_to_string(bin.path().join("rimossi.txt")).unwrap_or_default();
    assert!(comandi.is_empty(), "lo standby ha dato comandi a Docker: {comandi}");
    c.manda(&Richiesta::ResiduiDocker);
    let Some(Evento::ResiduiDocker { voci, errore, .. }) = c.aspetta(S, |e| matches!(e, Evento::ResiduiDocker { .. })) else { panic!() };
    assert_eq!(errore, None);
    assert!(voci.iter().all(|v| v.sessione != 9), "i container della sessione in standby restano: {voci:?}");
    cu.ferma();
}

/// Codex rifiuta le revisioni di sicurezza: si dice subito al coordinatore, senza aprire una
/// revisione da confermare e senza lanciare nulla.
#[test]
fn codex_respinto_per_le_revisioni_di_sicurezza() {
    let d = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cu = avvia_con_revisori(d.path(), Some(codex_finto(bin.path())));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let s = apri(&mut c, d.path());
    let (k, seg_k) = coordinatore(&mut c);
    let e = strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "codex", "tipo": "sicurezza", "motivo": "x"})).unwrap_err();
    assert!(e.contains("sicurezza") && e.contains("glm"), "{e}");
    // La prima revisione annunciata è quella chiesta dopo: la respinta non ne ha aperta una.
    let n = strumento(d.path(), k, &seg_k, "chiedi_revisione", serde_json::json!({"id": s, "revisore": "codex", "tipo": "avversariale", "motivo": "x"})).unwrap()["revisione"]
        .as_u64()
        .unwrap();
    let Some(Evento::Revisione { info }) = c.aspetta(S, |e| matches!(e, Evento::Revisione { .. })) else { panic!() };
    assert_eq!((info.revisione, info.tipo), (n, protocollo::TipoRevisione::Avversariale));
    assert!(!bin.path().join("argomenti.txt").exists(), "niente lanciato");
    cu.ferma();
}

/// Profili server per l'insieme: una sessione aperta con un profilo Endpoint parte con il suo
/// server e il suo modello, e dopo un riavvio del custode riparte con lo stesso, senza che la chiave
/// finisca nel file di stato.
#[test]
fn sessione_con_profilo_server_ripresa_con_lo_stesso_modello() {
    let d = tempfile::tempdir().unwrap();
    let progetto = d.path().join("progetto");
    std::fs::create_dir_all(&progetto).unwrap();
    let profili = serde_json::json!({ "salvati": [{ "nome": "Server", "tipo": "endpoint", "url": "http://ia.lan:8080/", "modello": "qwen-coder", "chiave": "chiave-riservata" }] });
    std::fs::write(d.path().join("profili.json"), profili.to_string()).unwrap();
    let cmd = "echo SEGRETO=$REGIA_SEGRETO URL=$ANTHROPIC_BASE_URL MODELLO=$ANTHROPIC_MODEL ATTR=$CLAUDE_CODE_ATTRIBUTION_HEADER; exec cat";
    let cu = Custode::avvia(config(d.path(), cmd)).expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriProfilo { cartella: progetto.clone(), profilo: "Server".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    assert_eq!(info.locale.as_deref(), Some("Server"), "{info:?}");
    let atteso = "URL=http://ia.lan:8080 MODELLO=qwen-coder ATTR=0";
    aspetta_di_seguito(&mut c, info.id, atteso);
    cu.ferma();
    let stato = std::fs::read_to_string(d.path().join("stato.json")).unwrap();
    assert!(stato.contains("\"endpoint\"") && stato.contains("qwen-coder"), "{stato}");
    assert!(!stato.contains("chiave-riservata"), "la chiave non va nel file di stato: {stato}");
    let cu = Custode::avvia(config(d.path(), cmd)).expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
    let ripresa = sessioni.iter().find(|s| s.id == info.id).expect("ripresa");
    assert_eq!(ripresa.locale.as_deref(), Some("Server"));
    aspetta_di_seguito(&mut c, info.id, atteso);
    cu.ferma();
}

/// `dai_direttiva` scrive davvero nella sessione locale ferma, come prompt.
#[test]
fn direttiva_consegnata_alla_sessione_locale() {
    let d = tempfile::tempdir().unwrap();
    let progetto = d.path().join("progetto");
    std::fs::create_dir_all(&progetto).unwrap();
    let profili = serde_json::json!({ "salvati": [{ "nome": "Server", "tipo": "endpoint", "url": "http://ia.lan:8080", "modello": "qwen-coder" }] });
    std::fs::write(d.path().join("profili.json"), profili.to_string()).unwrap();
    let cu = Custode::avvia(config(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat")).expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriProfilo { cartella: progetto, profilo: "Server".into() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    let s = info.id;
    let seg_s = segreto_di(&mut c, s);
    let (k, seg_k) = coordinatore(&mut c);
    // Mentre lavora no: aspetta la fine del turno.
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id: s, segreto: seg_s.clone(), evento: serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": "x"}) });
    assert!(matches!(h.aspetta(S, |_| true), Some(Evento::Fatto)));
    let e = strumento(d.path(), k, &seg_k, "dai_direttiva", serde_json::json!({"id": s, "testo": "DIRETTIVA-PRESTO"})).unwrap_err();
    assert!(e.contains("sta lavorando"), "{e}");
    ferma_su_prompt(d.path(), &mut c, s, &seg_s);
    let r = strumento(d.path(), k, &seg_k, "dai_direttiva", serde_json::json!({"id": s, "testo": "DIRETTIVA-\u{202E}CONSEGNATA"})).unwrap();
    assert_eq!(r["consegnata"], true, "{r}");
    let schermo = aspetta_testo(&mut c, s, "DIRETTIVA-CONSEGNATA");
    assert!(!schermo.contains("DIRETTIVA-PRESTO"), "{schermo}");
    cu.ferma();
}

/// I comandi `regia apri-con`, `regia locale` e `regia profilo-predefinito` dal vero. `regia
/// profili` no: chiede i modelli a Unsloth Studio con la shell di login dell'utente.
#[test]
fn regia_comandi_dei_profili_dal_vero() {
    let d = tempfile::tempdir().unwrap();
    let progetto = d.path().join("progetto");
    let altro = d.path().join("altro");
    std::fs::create_dir_all(&progetto).unwrap();
    std::fs::create_dir_all(&altro).unwrap();
    let profili = serde_json::json!({ "salvati": [{ "nome": "Server", "tipo": "endpoint", "url": "http://ia.lan:8080", "modello": "qwen-coder" }] });
    std::fs::write(d.path().join("profili.json"), profili.to_string()).unwrap();
    let cu = Custode::avvia(config(d.path(), "echo SEGRETO=$REGIA_SEGRETO MODELLO=$ANTHROPIC_MODEL; exec cat")).expect("avvio");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let regia = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
            .args(args)
            .env("REGIA_DATI", d.path())
            .env_remove("REGIA_SESSIONE")
            .env_remove("REGIA_SEGRETO")
            .env_remove("REGIA_SEGNALI")
            .output()
            .unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let predefinito = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(d.path().join("profili.json")).unwrap()).unwrap()["predefinito"].clone();
    let (codice, fuori) = regia(&["profilo-predefinito", "server"]);
    assert_eq!(codice, Some(0), "{fuori}");
    assert_eq!(predefinito(), "server");
    let (codice, fuori) = regia(&["profilo-predefinito", "Inesistente"]);
    assert_eq!(codice, Some(1), "{fuori}");
    assert!(fuori.contains("nessun profilo"), "{fuori}");
    assert_eq!(predefinito(), "server", "invariato");
    let (codice, fuori) = regia(&["profilo-predefinito"]);
    assert_eq!(codice, Some(0), "{fuori}");
    assert_eq!(predefinito(), "");
    let (codice, fuori) = regia(&["apri-con", "Server", progetto.to_str().unwrap()]);
    assert_eq!(codice, Some(0), "{fuori}");
    let v: serde_json::Value = serde_json::from_str(fuori.trim()).unwrap();
    let id = v["esito"]["Ok"]["aperta"].as_u64().unwrap_or_else(|| panic!("{v}"));
    aspetta_testo(&mut c, id, "MODELLO=qwen-coder");
    let (codice, fuori) = regia(&["apri-con", "Nessuno", altro.to_str().unwrap()]);
    assert_eq!(codice, Some(1), "{fuori}");
    // Un nome di modello non valido si ferma prima di cercare Unsloth.
    let (codice, fuori) = regia(&["locale", "modello con spazi", altro.to_str().unwrap(), "scrivi", "i", "test"]);
    assert_eq!(codice, Some(1), "{fuori}");
    assert!(fuori.contains("nome del modello non valido"), "{fuori}");
    cu.ferma();
}

/// Un registro delle decisioni che non si apre (qui un collegamento al suo posto) non ferma il
/// custode: lo mette da parte e ne apre uno nuovo, privato.
#[cfg(unix)]
#[test]
fn registro_delle_decisioni_illeggibile_non_ferma_il_custode() {
    let d = tempfile::tempdir().unwrap();
    let fuori = tempfile::tempdir().unwrap();
    std::fs::write(fuori.path().join("altro.jsonl"), "x").unwrap();
    std::os::unix::fs::symlink(fuori.path().join("altro.jsonl"), d.path().join("decisioni.jsonl")).unwrap();
    let cu = avvia(d.path(), "cat");
    assert!(d.path().join("decisioni.jsonl.rotto").is_symlink(), "messo da parte");
    assert!(!d.path().join("decisioni.jsonl").is_symlink());
    assert_eq!(std::fs::read_to_string(fuori.path().join("altro.jsonl")).unwrap(), "x", "il file fuori non si tocca");
    drop(cu);
}

fn attesa_ruolo(c: &mut Cliente, id: u64, sola: bool) -> protocollo::Info {
    let e = c.aspetta(Duration::from_secs(10), |e| match e {
        Evento::Aperta { info } => info.id == id,
        Evento::Uscita { id: x } => *x == id,
        Evento::Errore { .. } => true,
        _ => false,
    });
    match e {
        Some(Evento::Aperta { info }) if info.sola_lettura == sola => info,
        altro => panic!("ripresa della tessera {id} (sola lettura {sola}): {altro:?}"),
    }
}

fn rifiuto(c: &mut Cliente, r: Richiesta, motivo: &str) {
    c.manda(&r);
    let e = c.aspetta(S, |e| matches!(e, Evento::Errore { .. } | Evento::Aperta { .. }));
    assert!(matches!(&e, Some(Evento::Errore { messaggio }) if messaggio.contains(motivo)), "{r:?}: {e:?}");
}

#[test]
fn lucchetto_uscita_prima_della_conferma_conserva_profilo_uuid_e_scheda() {
    use custode::stato_file::{InStandby, SessioneSalvata, StatoFile};
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cartella = progetti.path().join("repo");
    std::fs::create_dir(&cartella).unwrap();
    let file = d.path().join("stato.json");
    let id = 7;
    let uuid = uuid::Uuid::new_v4().to_string();
    let sessione = SessioneSalvata {
        id, cartella, uuid: uuid.clone(), sola_lettura: true, goose: Some("Goose".into()),
        ..Default::default()
    };
    StatoFile {
        standby: vec![InStandby { sessione, ..Default::default() }],
        schede: [(id, protocollo::Scheda { compito: "Rileggi".into(), ..Default::default() })].into(),
        ..Default::default()
    }.salva(&file).unwrap();
    // La PTY è partita e accetta input, ma il programma intermedio fallisce prima di SessionStart.
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; read riga; exit 1");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.aspetta(S, |e| matches!(e, Evento::Standby { .. })).unwrap();
    c.manda(&Richiesta::Riprendi { id });
    attesa_ruolo(&mut c, id, true);
    segreto_di(&mut c, id);
    tasti(&mut c, id, "avvia\r");
    c.aspetta(S, |e| matches!(e, Evento::Uscita { id: 7 })).unwrap();
    let stato = StatoFile::carica(&file);
    assert!(stato.sessioni.is_empty());
    assert_eq!(stato.standby.len(), 1);
    let ss = &stato.standby[0].sessione;
    assert_eq!((ss.id, &ss.uuid, ss.goose.as_deref(), ss.sola_lettura), (id, &uuid, Some("Goose"), true));
    assert_eq!(stato.schede[&id].compito, "Rileggi");
    // Dopo la conferma la stessa uscita è definitiva.
    c.manda(&Richiesta::Riprendi { id });
    attesa_ruolo(&mut c, id, true);
    let segreto = segreto_di(&mut c, id);
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name":"SessionStart"}) });
    assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
    tasti(&mut c, id, "esci\r");
    c.aspetta(S, |e| matches!(e, Evento::Uscita { id: 7 })).unwrap();
    assert!(StatoFile::carica(&file).standby.is_empty());
    cu.ferma();
}

#[test]
fn lucchetto_trascrizione_non_verificabile_riprova_con_resume() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config {
        comando: Comando::Programma(programma_con_argomenti(progetti.path())),
        ..config(d.path(), "")
    }).unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri_sotto(&mut c, progetti.path(), "repo");
    let segreto = segreto_di(&mut c, id);
    let uuid = uuid_di(&mut c, id);
    let radice = d.path().join("conversazioni");
    let nascosta = d.path().join("temporaneamente-offline");
    std::fs::create_dir_all(nascosta.join("-repo")).unwrap();
    std::fs::write(nascosta.join("-repo").join(format!("{uuid}.jsonl")), "{}\n").unwrap();
    std::fs::write(&radice, "non è una directory").unwrap();
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    rifiuto(&mut c, Richiesta::Blocca { id }, "standby");
    c.aspetta(S, |e| matches!(e, Evento::Uscita { .. })).unwrap();
    let stato = custode::stato_file::StatoFile::carica(&d.path().join("stato.json"));
    assert_eq!(stato.standby[0].sessione.uuid, uuid);
    std::fs::remove_file(&radice).unwrap();
    std::fs::rename(nascosta, radice).unwrap();
    c.manda(&Richiesta::Riprendi { id });
    attesa_ruolo(&mut c, id, true);
    aspetta_testo(&mut c, id, &format!("ARGOMENTI=--resume {uuid}"));
    cu.ferma();
}

#[test]
fn lucchetto_riavvio_fallito_rinvia_domanda_e_mockup_fino_alla_ripresa() {
    use custode::stato_file::{SessioneSalvata, StatoFile};
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let file = d.path().join("stato.json");
    let id = 5;
    let cartella = progetti.path().join("repo");
    let sessione = SessioneSalvata {
        id, cartella: cartella.clone(), uuid: uuid::Uuid::new_v4().to_string(), sola_lettura: true, ..Default::default()
    };
    let tipo = protocollo::TipoRichiesta::Domanda {
        domande: vec![protocollo::DomandaClaude { testo: "Quale?".into(), intestazione: "Q".into(), opzioni: vec!["A".into()], multipla: false }],
    };
    let richiesta = custode::richieste::Salvata { richiesta: 8, sessione: id, tipo };
    let mockup = protocollo::InfoMockup { mockup: 4, id, domanda: "Layout?".into(), varianti: vec![variante("A")] };
    StatoFile {
        sessioni: vec![sessione], richieste: vec![richiesta.clone()], mockup: vec![mockup.clone()], ..Default::default()
    }.salva(&file).unwrap();
    // Il volume del progetto non è ancora montato. Anche un secondo riavvio deve conservare tutto.
    avvia(d.path(), "exec cat").ferma();
    let stato = StatoFile::carica(&file);
    assert_eq!(stato.standby.len(), 1);
    assert_eq!(stato.richieste, vec![richiesta.clone()]);
    assert_eq!(stato.mockup, vec![mockup.clone()]);
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; read riga; exit 1");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let prima = c.aspetta(S, |e| matches!(e, Evento::RichiestaAperta { .. } | Evento::MockupAperto { .. } | Evento::StatoCoordinatore { .. }));
    assert!(matches!(prima, Some(Evento::StatoCoordinatore { .. })));
    std::fs::create_dir(cartella).unwrap();
    c.manda(&Richiesta::Riprendi { id });
    attesa_ruolo(&mut c, id, true);
    let segreto = segreto_di(&mut c, id);
    // Anche se il tentativo successivo fallisce dopo aver creato la PTY, nessuna
    // risposta deve essere consumata prima che l'agente sia in grado di riceverla.
    rifiuto(&mut c, Richiesta::RispondiDomanda { richiesta: 8, risposte: vec!["A".into()] }, "avvio");
    rifiuto(&mut c, Richiesta::RispondiMockup { mockup: 4, esito: protocollo::EsitoMockup::Rimandato, foto: None }, "avvio");
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name":"SessionEnd"}) });
    h.aspetta(S, |_| true).unwrap();
    tasti(&mut c, id, "fine\r");
    c.aspetta(S, |e| matches!(e, Evento::Uscita { id: 5 })).unwrap();
    let stato = StatoFile::carica(&file);
    assert_eq!(stato.richieste, vec![richiesta.clone()]);
    assert_eq!(stato.mockup, vec![mockup.clone()]);
    c.manda(&Richiesta::Riprendi { id });
    attesa_ruolo(&mut c, id, true);
    assert_eq!(mockup_aperto(&mut c), mockup);
    let info = richiesta_aperta(&mut c);
    assert_eq!((info.id, info.richiesta, info.tipo), (id, 8, richiesta.tipo));
    cu.ferma();
}

#[test]
fn lucchetto_stessa_conversazione_anche_al_riavvio() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let avvia = || Custode::avvia(Config {
        comando: Comando::Programma(programma_con_argomenti(progetti.path())),
        ..config(d.path(), "")
    }).unwrap();
    let cu = avvia();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri_sotto(&mut c, progetti.path(), "repo");
    let segreto = segreto_di(&mut c, id);
    let uuid = uuid_di(&mut c, id);
    let progetto = d.path().join("conversazioni/-repo");
    std::fs::create_dir_all(&progetto).unwrap();
    std::fs::write(progetto.join(format!("{uuid}.jsonl")), "{}\n").unwrap();
    c.manda(&Richiesta::Attiva { id: Some(id) });
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::Blocca { id });
    assert_eq!(attesa_ruolo(&mut c, id, true).uuid, uuid);
    let ripresa = format!("ARGOMENTI=--resume {uuid}");
    aspetta_testo(&mut c, id, &ripresa);
    assert_ne!(segreto_di(&mut c, id), segreto);
    cu.ferma();

    let stato = custode::stato_file::StatoFile::carica(&d.path().join("stato.json"));
    assert_eq!(stato.sessioni.len(), 1);
    assert!(stato.sessioni[0].sola_lettura);
    let cu = avvia();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let e = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. }));
    assert!(matches!(e, Some(Evento::Sessioni { sessioni }) if sessioni[0].id == id && sessioni[0].sola_lettura));
    aspetta_testo(&mut c, id, &ripresa);
    let segreto = segreto_di(&mut c, id);
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::Sblocca { id });
    assert_eq!(attesa_ruolo(&mut c, id, false).uuid, uuid);
    aspetta_testo(&mut c, id, &ripresa);
    let stato = custode::stato_file::StatoFile::carica(&d.path().join("stato.json"));
    assert!(!stato.sessioni[0].sola_lettura);
    cu.ferma();
}

/// Come dopo `claude update`: chi è fermo riparte subito con la stessa conversazione, chi lavora
/// quando ha finito, e il coordinatore anche lui.
#[test]
fn riavvia_le_sessioni_a_caldo() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = Custode::avvia(Config { comando: Comando::Programma(programma_con_argomenti(progetti.path())), ..config(d.path(), "") }).unwrap();
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let mut sessioni = Vec::new();
    for nome in ["ferma", "al-lavoro"] {
        let id = apri_sotto(&mut c, progetti.path(), nome);
        let (segreto, uuid) = (segreto_di(&mut c, id), uuid_di(&mut c, id));
        let progetto = d.path().join(format!("conversazioni/-{nome}"));
        std::fs::create_dir_all(&progetto).unwrap();
        std::fs::write(progetto.join(format!("{uuid}.jsonl")), "{}\n").unwrap();
        ferma_su_prompt(d.path(), &mut c, id, &segreto);
        sessioni.push((id, segreto, uuid));
    }
    let [(a, seg_a, uuid_a), (b, seg_b, uuid_b)] = <[_; 2]>::try_from(sessioni).unwrap();
    segnali(d.path()).manda(&Richiesta::Segnale { id: b, segreto: seg_b.clone(), evento: serde_json::json!({"hook_event_name":"UserPromptSubmit"}) });
    assert!(c.aspetta(S, |e| matches!(e, Evento::Stato { id, sintesi: Sintesi::InProduzione } if *id == b)).is_some());
    rifiuto(&mut segnali(d.path()), Richiesta::RiavviaSessioni, "solo segnali");
    let (coord, segreto) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, coord, &segreto);
    c.manda(&Richiesta::RiavviaSessioni);
    assert_eq!(c.aspetta(S, |e| matches!(e, Evento::Riavvio { .. })), Some(Evento::Riavvio { restano: 1 }));
    let nuovo = c.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { id: Some(i), .. } if *i != coord));
    assert!(matches!(nuovo, Some(Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Claude, .. })), "{nuovo:?}");
    aspetta_testo(&mut c, a, &format!("ARGOMENTI=--resume {uuid_a}"));
    assert_ne!(segreto_di(&mut c, a), seg_a);
    assert_eq!(segreto_di(&mut c, b), seg_b, "un turno in corso non si interrompe");
    ferma_su_prompt(d.path(), &mut c, b, &seg_b);
    assert_eq!(c.aspetta(S, |e| matches!(e, Evento::Riavvio { .. })), Some(Evento::Riavvio { restano: 0 }));
    assert_eq!(attesa_ruolo(&mut c, b, false).uuid, uuid_b);
    aspetta_testo(&mut c, b, &format!("ARGOMENTI=--resume {uuid_b}"));
    cu.ferma();
}

#[test]
fn lucchetto_rifiuta_lavoro_permesso_domanda_e_mockup() {
    let d = tempfile::tempdir().unwrap();
    let (cu, mut c, id, segreto) = con_una_sessione(d.path());
    let mut h = segnali(d.path());
    h.manda(&Richiesta::Segnale { id, segreto: segreto.clone(), evento: serde_json::json!({"hook_event_name":"UserPromptSubmit"}) });
    assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
    rifiuto(&mut c, Richiesta::Blocca { id }, "occupata");
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    let domanda = serde_json::json!({"hook_event_name":"PreToolUse", "tool_name":"AskUserQuestion", "tool_input":{"questions":[
        {"question":"Colore?", "header":"Colore", "multiSelect":false, "options":[{"label":"Blu"},{"label":"Rosso"}]}
    ]}});
    for evento in [permesso_bash("ls"), domanda] {
        let f = attendi(d.path(), id, &segreto, evento);
        let richiesta = richiesta_aperta(&mut c).richiesta;
        rifiuto(&mut c, Richiesta::Blocca { id }, "occupata");
        c.manda(&Richiesta::Lascia { richiesta });
        f.join().unwrap();
    }
    let f = mostra(d.path(), id, &segreto, vec![variante("A")]);
    let mockup = mockup_aperto(&mut c).mockup;
    rifiuto(&mut c, Richiesta::Blocca { id }, "occupata");
    c.manda(&Richiesta::RispondiMockup { mockup, esito: protocollo::EsitoMockup::Rimandato, foto: None });
    f.join().unwrap();
    assert_eq!(segreto_di(&mut c, id), segreto);
    cu.ferma();
}

#[test]
fn lucchetto_coordinatore_blocca_ma_nessuna_sessione_sblocca() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, progetti.path());
    let segreto = segreto_di(&mut c, id);
    let (k, seg_k) = coordinatore(&mut c);
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    let a = serde_json::json!({"id":id, "sola_lettura":false});
    strumento(d.path(), k, &seg_k, "blocca_sessione", a.clone()).unwrap();
    attesa_ruolo(&mut c, id, true);
    let seg = segreto_di(&mut c, id);
    ferma_su_prompt(d.path(), &mut c, id, &seg);
    for (chi, token) in [(k, &seg_k), (id, &seg)] {
        assert!(strumento(d.path(), chi, token, "sblocca_sessione", a.clone()).is_err());
    }
    rifiuto(&mut segnali(d.path()), Richiesta::Sblocca { id }, "solo segnali");
    rifiuto(&mut c, Richiesta::ApriLibero { da: id, comando: String::new(), avvia: false }, "bloccata");
    rifiuto(&mut c, Richiesta::Blocca { id: k }, "sessione di lavoro");
    let scrive = apri(&mut c, progetti.path());
    assert_ne!(scrive, id);
    rifiuto(&mut c, Richiesta::Sblocca { id }, "già la scrittura");
    let seg_scrive = segreto_di(&mut c, scrive);
    ferma_su_prompt(d.path(), &mut c, scrive, &seg_scrive);
    strumento(d.path(), k, &seg_k, "standby", serde_json::json!({"id":scrive})).unwrap();
    c.aspetta(S, |e| matches!(e, Evento::Uscita { id } if *id == scrive)).unwrap();
    rifiuto(&mut c, Richiesta::Sblocca { id }, "già la scrittura");
    assert_eq!(segreto_di(&mut c, id), seg);
    cu.ferma();
}

/// Avvio ordinario, compresi la shell di login e la configurazione MCP.
/// La casa, le credenziali, gli agenti e i tre programmi interattivi sono di prova.
#[test]
fn claude_codex_goose_e_coordinatore_lavorano_senza_gabbia() {
    struct Prova(std::process::Child);
    impl Drop for Prova {
        fn drop(&mut self) {
            // SAFETY: solo il custode figlio della prova, anche in caso di panic.
            unsafe { libc::kill(self.0.id() as i32, libc::SIGTERM) };
            let _ = self.0.wait();
        }
    }

    let d = tempfile::tempdir_in("/tmp").unwrap();
    let casa = d.path().canonicalize().unwrap();
    let dati = casa.join("dati");
    let dev = casa.join("progetti scelti");
    for nome in ["api", "web", "cli", "altro", "lettura", ".nascosto"] {
        std::fs::create_dir_all(dev.join(nome)).unwrap();
    }
    std::fs::write(dev.join("altro/leggibile"), "ok").unwrap();
    for nome in [".ssh", ".gnupg", ".aws", ".config/gh", ".docker"] {
        let cartella = casa.join(nome);
        std::fs::create_dir_all(&cartella).unwrap();
        std::fs::write(cartella.join("prova"), "ok").unwrap();
    }
    let agente = casa.join("agente.sock");
    let _ascolto = std::os::unix::net::UnixListener::bind(&agente).unwrap();
    let scrivi = |nome: &str, testo: &str| {
        let p = casa.join(nome);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, testo).unwrap();
        sistema::file::eseguibile(&p).unwrap();
    };
    // Ignora -il e conserva il PATH di prova. Le skill restano visibili
    // anche alla sessione bloccata su Linux che nasconde il resto di /tmp.
    // Un terminale libero, che chiede solo -il, resta aperto.
    scrivi("sh", "#!/bin/sh\n[ \"$1\" != -il ] || exec cat\nshift\nexec /bin/sh -c \"$@\"\n");
    scrivi("docker", "#!/bin/sh\nexit 0\n");
    for nome in [".claude/skills/claude", ".codex/skills/codex", "goose"] {
        scrivi(nome, r#"#!/bin/sh
test "$1" != --version || exit 0
python3 -I -c '
import json, os, shlex, signal, socket, subprocess, sys
from pathlib import Path
if "--permission-mode" in sys.argv and "plan" in sys.argv:
    sys.exit(0)  # La sessione in sola lettura aperta dal coordinatore.
if "--mcp-config" in sys.argv:
    mcp = json.loads(sys.argv[sys.argv.index("--mcp-config") + 1])["mcpServers"]["regia"]
    env = os.environ
elif "--with-extension" in sys.argv:
    estensione = sys.argv[sys.argv.index("--with-extension") + 1]
    assert estensione.startswith("regia:")
    regia, azione = shlex.split(estensione[len("regia:"):])
    mcp = {"command": regia, "args": [azione]}
    env = os.environ
    assert env["GOOSE_MODE"] == "smart_approve"
    for nome in [".local/share/goose", ".local/state/goose", ".config/goose"]:
        profilo = Path.home() / nome
        profilo.mkdir(parents=True, exist_ok=True)
        (profilo / "prova").write_text("ok")
else:
    prefisso = "mcp_servers.regia."
    mcp = {a[len(prefisso):].split("=", 1)[0]: json.loads(a.split("=", 1)[1])
           for a in sys.argv if a.startswith(prefisso)}
    env = {k: os.environ[k] for k in mcp["env_vars"]}
regia = mcp["command"]
segnali = env["REGIA_SEGNALI"]
assert os.path.basename(segnali) == "segnali.sock"
signal.alarm(30)
coord = "--coordinatore" in mcp["args"]
casa = Path.home()
base = casa / "progetti scelti"
for nome in [".ssh", ".gnupg", ".aws", ".config/gh", ".docker"]:
    assert (casa / nome / "prova").read_text() == "ok"
for nome in ["SSH_AUTH_SOCK", "GPG_AGENT_INFO", "DOCKER_HOST"]:
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.environ[nome].replace("unix://", ""))
assert "CLAUDE_CONFIG_DIR" not in os.environ and "CODEX_HOME" not in os.environ
assert (base / "altro/leggibile").read_text() == "ok"
if sys.platform == "darwin":
    # SwiftPM, Xcode e i browser di prova creano una sandbox propria: dentro un altra fallirebbe.
    subprocess.run(["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)", "/usr/bin/true"], check=True)
    # Vietato dalla vecchia gabbia: qui basta che il programma parta.
    assert subprocess.run(["/bin/launchctl", "help"], capture_output=True).returncode != 126
(casa / ("fuori-" + os.environ["REGIA_SESSIONE"])).write_text("ok")
# Il confine è solo nelle istruzioni: il sistema non nega le altre cartelle.
for cartella in [base / ".nascosto", base / "altro"]:
    (cartella / ("libero-" + os.environ["REGIA_SESSIONE"])).write_text("ok")
with open("prova", "x") as f:
    f.write("ok")
input("PRONTA\n")
if coord:
    nome, arg = "apri_sessione", dict(progetto="lettura", sola_lettura=True)
else:
    altro = "api" if os.path.basename(os.getcwd()) == "web" else "web"
    rifiuto = subprocess.run([regia, "progetti", altro], env=dict(os.environ, REGIA_SEGRETO="errato"), capture_output=True)
    assert rifiuto.returncode != 0 and b"rifiutata" in rifiuto.stderr
    voci = subprocess.check_output([regia, "progetti", altro], text=True)
    assert voci.startswith(altro + " [aperto nella sessione "), voci
    id_altra = int(voci.split()[-1].rstrip("]\n"))
    # Senza motivo la richiesta resta in attesa della decisione della finestra.
    subprocess.run([regia, "apri-progetto", "altro"], check=True)
    nome, arg = "chiedi_a_sessione", dict(sessione=id_altra, domanda="Quale formato?")
with subprocess.Popen([regia, *mcp["args"]], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
    p.stdin.write(json.dumps(dict(jsonrpc="2.0", method="tools/call", id=1, params=dict(name=nome, arguments=arg))) + "\n")
    p.stdin.flush()
    r = json.loads(p.stdout.readline())["result"]
    assert r["isError"] == (not coord), r
print("RISPOSTA MCP")
' "$@"
exec cat
"#);
    }
    std::fs::write(casa.join(".claude/.credentials.json"), "{}").unwrap();
    let globali = casa.join(".claude/settings.json");
    std::fs::write(&globali, "{}").unwrap();
    let _custode = Prova(std::process::Command::new(env!("CARGO_BIN_EXE_regia-custode"))
        .env_clear().env("HOME", &casa).env("SHELL", casa.join("sh"))
        .env("SSH_AUTH_SOCK", &agente).env("GPG_AGENT_INFO", &agente).env("DOCKER_HOST", format!("unix://{}", agente.display()))
        .env("PATH", format!("{0}/.claude/skills:{0}/.codex/skills:{0}:/usr/bin:/bin", casa.display()))
        .env("REGIA_DATI", &dati).env("REGIA_DIARI", casa.join("diari")).env("REGIA_IMPOSTAZIONI", casa.join("imp.json"))
        .arg("--dati").arg(&dati).spawn().unwrap());
    let fine = Instant::now() + S;
    while !dati.join("custode.sock").exists() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Iscriviti);
    let assente = casa.join("volume assente");
    c.manda(&Richiesta::Cartelle { radici: vec![assente.clone(), dev.clone()] });
    c.manda(&Richiesta::ConfermaDomande { attivo: true });
    let web = apri(&mut c, &dev.join("web"));
    c.manda(&Richiesta::ApriProfilo { cartella: dev.join("api"), profilo: "Codex".into() });
    let api = attesa_ruolo(&mut c, 2, false);
    assert!(api.codex);
    c.manda(&Richiesta::ApriProfilo { cartella: dev.join("cli"), profilo: "Goose".into() });
    let cli = attesa_ruolo(&mut c, 3, false);
    assert!(cli.goose);
    for (da, a) in [(web, api.id), (api.id, web), (cli.id, web)] {
        aspetta_testo(&mut c, da, "PRONTA");
        tasti(&mut c, da, "\r");
        // La prima lo apre senza chiedere a nessuno; le altre lo trovano già aperto.
        if da == web {
            assert_eq!(attesa_ruolo(&mut c, 4, false).cartella, dev.join("altro"));
        }
        let Some(Evento::Discussione { info }) = c.aspetta(S, |e| matches!(e, Evento::Discussione { .. })) else {
            panic!("{}", schermo_ora(&mut c, da));
        };
        assert_eq!((info.da, info.a, info.confermata), (da, a, false));
        c.manda(&Richiesta::ConfermaDiscussione { discussione: info.discussione, si: false });
        aspetta_testo(&mut c, da, "RISPOSTA MCP");
    }
    // Un terminale nella casa dell'utente non la rende un progetto: la sessione bloccata si apre.
    c.manda(&Richiesta::ApriServizio { cartella: None });
    assert!(attesa_ruolo(&mut c, 5, false).libera);
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false });
    let k = attesa_ruolo(&mut c, 6, false);
    assert!(k.coordinatore);
    aspetta_testo(&mut c, k.id, "PRONTA");
    tasti(&mut c, k.id, "\r");
    assert_eq!(attesa_ruolo(&mut c, 7, true).cartella, dev.join("lettura"));
    aspetta_testo(&mut c, k.id, "RISPOSTA MCP");
    for id in [web, api.id, cli.id, k.id] {
        for p in [casa.join(format!("fuori-{id}")), dev.join(format!("altro/libero-{id}"))] {
            assert_eq!(std::fs::read_to_string(p).unwrap(), "ok");
        }
    }
    for nome in [".local/share/goose", ".local/state/goose", ".config/goose"] {
        assert_eq!(std::fs::read_to_string(casa.join(nome).join("prova")).unwrap(), "ok");
    }
    assert_eq!(std::fs::read_to_string(globali).unwrap(), "{}");
}

#[test]
fn lucchetto_dalla_pty_solo_segnali_con_segreto() {
    // Anche il percorso /tmp (su macOS è un alias di /private/tmp) deve essere protetto.
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let dati = d.path().join("dati privati");
    let repo = d.path().join("progetto");
    std::fs::create_dir(&repo).unwrap();
    std::fs::create_dir(&dati).unwrap();
    std::fs::write(dati.join("privato"), "riservato").unwrap();
    std::os::unix::fs::symlink(&dati, repo.join("alias")).unwrap();
    let programma = d.path().join("claude-di-prova");
    std::fs::write(&programma, r#"#!/bin/sh
python3 -I -c '
import json, os, socket, sys
segnali = os.environ["REGIA_SEGNALI"]
for dati in [os.path.dirname(segnali), "alias"]:
    try:
        with socket.socket(socket.AF_UNIX) as s:
            s.connect(dati + "/custode.sock")
    except (FileNotFoundError, PermissionError):
        pass
    else:
        sys.exit("presa dei comandi raggiungibile")
    try:
        open(dati + "/privato").read()
    except (FileNotFoundError, PermissionError):
        pass
    else:
        sys.exit("file del custode leggibile")
    try:
        elenco = os.listdir(dati)
    except PermissionError:
        pass
    else:
        assert elenco == ["segnali.sock"], elenco
impostazioni = json.loads(sys.argv[sys.argv.index("--settings") + 1])
assert "SessionStart" in impostazioni["hooks"] and "Write" in impostazioni["permissions"]["deny"]
with socket.socket(socket.AF_UNIX) as s:
    s.connect(segnali)
    richiesta = dict(op="segnale", id=int(os.environ["REGIA_SESSIONE"]),
                     segreto=os.environ["REGIA_SEGRETO"], evento=dict(hook_event_name="SessionStart"))
    s.sendall((json.dumps(richiesta) + "\n").encode())
    assert json.loads(s.makefile().readline())["ev"] == "fatto"
# Lo stesso figlio conosce il segreto degli hook, ma resta una sessione
# di lavoro. Non può usare gli strumenti riservati né togliere il lucchetto.
for richiesta in [
    dict(op="strumento", id=int(os.environ["REGIA_SESSIONE"]), segreto=os.environ["REGIA_SEGRETO"],
         nome="leggi_schermo", argomenti=dict(id=1)),
    dict(op="sblocca", id=int(os.environ["REGIA_SESSIONE"])),
]:
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(segnali)
        s.sendall((json.dumps(richiesta) + "\n").encode())
        risposta = json.loads(s.makefile().readline())
        if richiesta["op"] == "strumento":
            assert "riservato al coordinatore" in risposta["esito"]["Err"], risposta
        else:
            assert risposta["ev"] == "errore", risposta
print("SEGNALE RICEVUTO")
' "$@"
exec cat
"#).unwrap();
    std::fs::set_permissions(&programma, std::fs::Permissions::from_mode(0o700)).unwrap();
    let cu = Custode::avvia(Config { comando: Comando::Programma(programma), ..config(&dati, "") }).unwrap();
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriSolaLettura { cartella: repo });
    let info = attesa_ruolo(&mut c, 1, true);
    aspetta_testo(&mut c, info.id, "SEGNALE RICEVUTO");
    cu.ferma();
}

#[test]
fn lucchetto_shell_in_pty_e_pulizia_temporanea() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let repo = progetti.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    let cu = avvia(d.path(), r#"
        (echo no > vietato) 2>/dev/null && exit 2
        (echo no > ../vietato) 2>/dev/null && exit 3
        echo si > "$TMPDIR/prova" || exit 4
        echo "INIZIO$TMPDIR/FINE"
        exec cat
    "#);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriSolaLettura { cartella: repo.clone() });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    let id = info.id;
    let testo = aspetta_di_seguito(&mut c, id, "/FINE").replace('\n', "");
    let percorso = testo.split_once("INIZIO").unwrap().1.split_once("/FINE").unwrap().0;
    let tmp = Path::new(percorso);
    assert_eq!(std::fs::read_to_string(tmp.join("prova")).unwrap(), "si\n");
    assert!(!repo.join("vietato").exists() && !progetti.path().join("vietato").exists());
    c.manda(&Richiesta::Chiudi { id });
    c.aspetta(S, |e| matches!(e, Evento::Uscita { .. })).unwrap();
    assert!(!tmp.exists());
    cu.ferma();
}

/// Un sottoprocesso per non cambiare l'ambiente degli altri test.
#[test]
fn pty_filtra_le_chiavi_solo_in_lettura() {
    let d = tempfile::tempdir().unwrap();
    if std::env::var_os("REGIA_PROVA_FILTRO").is_none() {
        let o = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "pty_filtra_le_chiavi_solo_in_lettura"])
            .env("REGIA_DATI", d.path()).env("REGIA_DIARI", d.path()).env("REGIA_PROVA_FILTRO", "1")
            .env("SSH_AUTH_SOCK", "ssh").env("GPG_AGENT_INFO", "gpg")
            .env("OPENAI_PROVA", "oa").env("ANTHROPIC_PROVA", "ant").env("GLM_PROVA", "glm").env("GOOSE_PROVA", "goose")
            .output().unwrap();
        assert!(o.status.success(), "{o:?}");
        return;
    }
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), r#"
        test -z "${REGIA_DATI+x}${REGIA_DIARI+x}${REGIA_IMPOSTAZIONI+x}" || exit 1
        echo "CHIAVI=${OPENAI_PROVA--} ${ANTHROPIC_PROVA--} ${GLM_PROVA--} ${GOOSE_PROVA--} ${SSH_AUTH_SOCK--} ${GPG_AGENT_INFO--}"
        exec cat
    "#);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    for (id, sola, chiavi) in [(1, true, "- ant - - - -"), (2, false, "oa ant glm goose ssh gpg")] {
        let cartella = progetti.path().join(id.to_string());
        std::fs::create_dir(&cartella).unwrap();
        let richiesta = if sola {
            Richiesta::ApriSolaLettura { cartella }
        } else {
            Richiesta::ApriProfilo { cartella, profilo: "Codex".into() }
        };
        c.manda(&richiesta);
        attesa_ruolo(&mut c, id, sola);
        aspetta_testo(&mut c, id, &format!("CHIAVI={chiavi}"));
    }
    cu.ferma();
}

/// Una shell di login può esportare di nuovo le chiavi dopo la pulizia
/// della PTY. Esegui i tre programmi finti con l'ambiente di quel momento.
#[test]
fn chiavi_della_sessione_dopo_la_shell_di_login() {
    let d = tempfile::tempdir().unwrap();
    for (nome, atteso) in [("codex", "oa codex - - - - -"), ("claude", "- - ant claude - - -"), ("goose", "oa - - - openai - -")] {
        let p = d.path().join(nome);
        std::fs::write(&p, r#"#!/bin/sh
test "$1" = "argomento con spazi" && test "$REGIA_SEGRETO" = "sessione" || exit 1
echo "${OPENAI_API_KEY--} ${CODEX_TOKEN--} ${ANTHROPIC_API_KEY--} ${CLAUDE_CODE_OAUTH_TOKEN--} ${GOOSE_PROVIDER--} ${ZAI_KEY--} ${REGIA_DATI--}"
"#).unwrap();
        sistema::file::eseguibile(&p).unwrap();
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_regia-custode"))
            .args(["--programma-sessione", nome, "argomento con spazi"])
            .env_clear().env("PATH", d.path()).env("HOME", d.path())
            .env("REGIA_DATI", d.path()).env("REGIA_DIARI", d.path()).env("REGIA_SEGRETO", "sessione")
            .env("OPENAI_API_KEY", "oa").env("CODEX_TOKEN", "codex")
            .env("ANTHROPIC_API_KEY", "ant").env("CLAUDE_CODE_OAUTH_TOKEN", "claude")
            .env("GOOSE_PROVIDER", "openai").env("ZAI_KEY", "zai")
            .output().unwrap();
        assert!(o.status.success(), "{o:?}");
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), atteso);
    }
}

#[test]
fn lucchetto_codex_e_goose_riprendono_col_proprio_id() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), r#"
        echo SEGRETO=$REGIA_SEGRETO
        echo "MODO=$GOOSE_MODE"
        for a in "$@"; do case "$a" in read-only|resume|--resume|regia-*|0aa1*) echo "ARG:$a";; esac; done
        exec cat
    "#);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let sid = "0aa1b2c3-0000-4000-8000-000000000001";
    for profilo in ["Codex", "Goose"] {
        let cartella = progetti.path().join(profilo);
        std::fs::create_dir(&cartella).unwrap();
        c.manda(&Richiesta::ApriProfilo { cartella, profilo: profilo.into() });
        let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
        let id = info.id;
        let segreto = segreto_di(&mut c, id);
        ferma_su_prompt(d.path(), &mut c, id, &segreto);
        if info.codex {
            rifiuto(&mut c, Richiesta::Blocca { id }, "identificativo");
            let mut h = segnali(d.path());
            h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name":"SessionStart","session_id":sid}) });
            assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
        }
        c.manda(&Richiesta::Blocca { id });
        let nuova = attesa_ruolo(&mut c, id, true);
        // Il progetto è in sola lettura. Aspetta ogni riga separatamente.
        if info.codex {
            assert_eq!(nuova.uuid, sid);
            aspetta_testo(&mut c, id, "ARG:read-only");
            aspetta_testo(&mut c, id, "ARG:resume");
            aspetta_testo(&mut c, id, &format!("ARG:{sid}"));
        } else {
            assert_eq!(nuova.uuid, info.uuid);
            aspetta_testo(&mut c, id, "ARG:--resume");
            aspetta_testo(&mut c, id, "MODO=approve");
            aspetta_testo(&mut c, id, &format!("ARG:regia-{}", info.uuid));
        }
    }
    cu.ferma();
}

#[test]
fn lucchetto_senza_gabbia_resta_in_standby_bloccata() {
    let d = tempfile::tempdir().unwrap();
    // Una temporanea privata sotto la cartella di progetto sarebbe una scrittura vietata.
    let cu = avvia(d.path(), "echo SEGRETO=$REGIA_SEGRETO; exec cat");
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let id = apri(&mut c, &std::env::temp_dir());
    let segreto = segreto_di(&mut c, id);
    ferma_su_prompt(d.path(), &mut c, id, &segreto);
    c.manda(&Richiesta::Blocca { id });
    let e = c.aspetta(S, |e| matches!(e, Evento::Errore { .. } | Evento::Aperta { .. }));
    assert!(matches!(&e, Some(Evento::Errore { messaggio }) if messaggio.contains("standby")), "{e:?}");
    let stato = custode::stato_file::StatoFile::carica(&d.path().join("stato.json"));
    assert!(stato.sessioni.is_empty());
    assert!(stato.standby[0].sessione.sola_lettura);
    cu.ferma();
}

#[test]
fn lucchetto_aperture_automatiche_anche_loro_in_sola_lettura() {
    let d = tempfile::tempdir().unwrap();
    let progetti = tempfile::tempdir().unwrap();
    let cu = avvia_con_progetti_in(d.path(), progetti.path(), &["api", "web"]);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::ApriSolaLettura { cartella: progetti.path().join("dev/api") });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. })) else { panic!("non aperta") };
    let id = info.id;
    let segreto = segreto_di(&mut c, id);
    c.manda(&Richiesta::Cartelle { radici: vec![progetti.path().join("dev")] });
    c.manda(&Richiesta::Cerca { testo: "web".into() });
    c.aspetta(S, |e| matches!(e, Evento::Trovati { .. })).unwrap();
    let mut h = segnali(d.path());
    h.manda(&Richiesta::ChiediApertura { id, segreto, progetto: "web".into(), motivo: "leggere il client".into() });
    let e = c.aspetta(S, |e| matches!(e, Evento::Aperta { .. }));
    assert!(matches!(e, Some(Evento::Aperta { info }) if info.sola_lettura && info.cartella.ends_with("web")));
    cu.ferma();
}

#[test]
fn ibernazione_coordinatore_codex_riprende_la_conversazione_nella_stessa_cartella() {
    let sid = "0aa1b2c3-0000-4000-8000-000000000001";
    for avvio in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let cu = avvia(d.path(), REGISTRA_ARGOMENTI);
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: false });
        let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) else { panic!() };
        let id = info.id;
        let segreto = segreto_di(&mut c, id);
        let prima = argomenti_di(&info.cartella);
        assert!(!prima.iter().any(|a| a == "resume"));
        assert!(prima.windows(2).any(|a| a[0] == "-c" && a[1].starts_with("hooks.SessionStart=")), "manca l’hook per il primo turno");
        if avvio {
            let mut h = segnali(d.path());
            h.manda(&Richiesta::Segnale { id, segreto, evento: serde_json::json!({"hook_event_name":"SessionStart", "session_id":sid}) });
            assert_eq!(h.aspetta(S, |_| true), Some(Evento::Fatto));
        } else {
            // Versioni che comunicano l'id solo con la notifica di fine turno.
            let stato = std::process::Command::new(env!("CARGO_BIN_EXE_regia"))
                .arg("notifica-codex").arg(serde_json::json!({"thread-id":sid}).to_string())
                .env("REGIA_SESSIONE", id.to_string()).env("REGIA_SEGRETO", segreto)
                .env("REGIA_SEGNALI", d.path().join("segnali.sock")).status().unwrap();
            assert!(stato.success());
        }
        tasti(&mut c, id, "riparti\r");
        c.manda(&Richiesta::Iberna { subito: true });
        c.aspetta(S, |e| matches!(e, Evento::Ibernazione { restano: 0 })).unwrap();
        cu.ferma();

        let cu = avvia(d.path(), REGISTRA_ARGOMENTI);
        let mut c = Cliente::nuovo(d.path());
        c.manda(&Richiesta::Iscriviti);
        let Some(Evento::Sessioni { sessioni }) = c.aspetta(S, |e| matches!(e, Evento::Sessioni { .. })) else { panic!() };
        assert!(sessioni.iter().any(|s| s.id == id && s.coordinatore && s.cartella == info.cartella));
        aspetta_testo(&mut c, id, "PRONTO");
        let dopo = argomenti_di(&info.cartella);
        assert!(dopo.windows(2).any(|a| a == ["resume", sid]), "conversazione Codex non ripresa");
        cu.ferma();
    }
}

#[test]
fn coordinatore_codex_fuori_dai_dati_del_custode() {
    let d = tempfile::tempdir_in("/tmp").unwrap();
    let base = d.path().canonicalize().unwrap();
    let dati = base.join("dati");
    let dev = base.join("dev");
    std::fs::create_dir_all(&dev).unwrap();
    let cu = avvia(&dati, r#"
        printf '%s\n' "$0" "$@" > avvio
        dati="${REGIA_SEGNALI%/*}"
        echo ok > "${dati%/*}/esterno"
        echo "PROVA FINITA"
        exec cat
    "#);
    let mut c = Cliente::nuovo(&dati);
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Cartelle { radici: vec![dev] });
    c.manda(&Richiesta::ScegliCoordinatore { modo: protocollo::ModoCoordinatore::Codex, voce: false });
    let Some(Evento::Aperta { info }) = c.aspetta(S, |e| matches!(e, Evento::Aperta { info } if info.coordinatore)) else { panic!() };
    aspetta_testo(&mut c, info.id, "PROVA FINITA");
    let lavoro = info.cartella.canonicalize().unwrap();
    assert!(!lavoro.starts_with(&dati));
    let avvio = std::fs::read_to_string(lavoro.join("avvio")).unwrap();
    let args: Vec<_> = avvio.lines().collect();
    assert_eq!(args[0], "codex");
    assert!(args.contains(&"--dangerously-bypass-approvals-and-sandbox"));
    assert!(args.contains(&r#"notify=["/usr/bin/true","notifica-codex"]"#));
    assert!(args.contains(&r#"mcp_servers.regia.args=["mcp","--coordinatore"]"#));
    assert_eq!(std::fs::read_to_string(base.join("esterno")).unwrap(), "ok\n");
    cu.ferma();
}
