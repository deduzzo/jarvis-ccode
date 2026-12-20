//! Le soglie degli avvisi arrivano dalla finestra come le altre impostazioni.
// Socket Unix: su Windows non gira.
#![cfg(unix)]

use custode::{Comando, Config, Custode};
use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

struct Cliente {
    scrivi: UnixStream,
    leggi: BufReader<UnixStream>,
}

impl Cliente {
    fn su(sock: &Path) -> Cliente {
        let s = UnixStream::connect(sock).expect("connessione");
        s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        Cliente { scrivi: s.try_clone().unwrap(), leggi: BufReader::new(s) }
    }
    fn manda(&mut self, r: &Richiesta) {
        let mut j = serde_json::to_string(r).unwrap();
        j.push('\n');
        self.scrivi.write_all(j.as_bytes()).unwrap();
    }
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

fn testo(e: &Evento) -> String {
    match e {
        Evento::Righe { linee, .. } => linee.iter().map(|(_, l)| l.t.as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Con la soglia di serie (85%) un contesto al 75% non avvisa; abbassata dalla finestra al 70%,
/// la tessera lo segnala.
#[test]
fn soglia_del_contesto_dalla_finestra() {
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
        tempi: custode::Tempi { giro: Duration::from_millis(200), ..Default::default() },
        radici: vec![],
        libera: Default::default(),
        ponte: Default::default(),
    })
    .expect("avvio");
    let mut c = Cliente::su(&d.path().join("custode.sock"));
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Apri { cartella: d.path().to_path_buf() });
    let s = match c.aspetta(Duration::from_secs(5), |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. })) {
        Some(Evento::Aperta { info }) => info.id,
        altro => panic!("apertura: {altro:?}"),
    };
    let fine = Instant::now() + Duration::from_secs(8);
    let segreto: String = loop {
        assert!(Instant::now() < fine, "segreto non comparso");
        c.manda(&Richiesta::Schermo { id: s });
        if let Some(e) = c.aspetta(Duration::from_millis(500), |e| matches!(e, Evento::Righe { id, .. } if *id == s) && testo(e).contains("SEGRETO=")) {
            break testo(&e).split("SEGRETO=").nth(1).unwrap().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        }
    };
    let trascrizione = d.path().join("trascrizione.jsonl");
    let uso = serde_json::json!({"type": "assistant", "message": {"model": "claude-opus", "usage": {"input_tokens": 150_000}}});
    std::fs::write(&trascrizione, format!("{uso}\n")).unwrap();
    let mut h = Cliente::su(&d.path().join("segnali.sock"));
    h.manda(&Richiesta::Segnale { id: s, segreto, evento: serde_json::json!({"hook_event_name": "Stop", "transcript_path": trascrizione}) });
    // 75% sotto l'85% di serie: nessun avviso.
    assert!(c.aspetta(Duration::from_secs(2), |e| matches!(e, Evento::Attenzione { id, contesto_pct: Some(_), .. } if *id == s)).is_none());
    // La finestra abbassa la soglia: alla prossima lettura (al più 15 s) la tessera lo segnala.
    c.manda(&Richiesta::SoglieAvvisi { contesto_pct: 70, minuti_bloccata: 10 });
    let e = c.aspetta(Duration::from_secs(20), |e| matches!(e, Evento::Attenzione { id, contesto_pct: Some(_), .. } if *id == s));
    assert!(matches!(e, Some(Evento::Attenzione { contesto_pct: Some(75), bloccata_min: None, .. })), "{e:?}");
    cu.ferma();
}
