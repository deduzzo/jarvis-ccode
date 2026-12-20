//! Il custode accende, sorveglia e spegne il ponte del telefono. Al posto di `jarvis-ponte` uno
//! script finto: scrive argomenti, pid e avvii in file, dice «pronto» e ripete i comandi.
#![cfg(unix)]

use custode::{AvvioPonte, Comando, Config, Custode};
use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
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

/// Lo script finto, nella cartella `dir`. Con il file `dir/esci3` esce subito con 3.
fn ponte_finto(dir: &Path) -> PathBuf {
    let p = dir.join("ponte-finto.sh");
    let d = dir.display();
    std::fs::write(
        &p,
        format!(
            r#"#!/bin/sh
echo "$@" > "{d}/argomenti"
echo $$ > "{d}/pid"
echo x >> "{d}/avvii"
[ -f "{d}/esci3" ] && exit 3
echo '{{"ev":"pronto"}}'
while read -r riga; do
  op=$(printf '%s' "$riga" | sed 's/.*"op":"\([a-z_]*\)".*/\1/')
  echo "{{\"ev\":\"errore\",\"messaggio\":\"$op\"}}"
done
"#
        ),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn avvia(dati: &Path, finto: &Path) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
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
        ponte: AvvioPonte { programma: finto.to_path_buf(), argomenti: vec!["--archivio-di-prova".into()], ambiente: vec![] },
    })
    .expect("avvio")
}

fn stato(e: &Evento) -> Option<(bool, bool, Option<String>)> {
    match e {
        Evento::StatoTelefono { attivo, acceso, errore, .. } => Some((*attivo, *acceso, errore.clone())),
        _ => None,
    }
}

fn vivo(pid: &str) -> bool {
    std::process::Command::new("kill").args(["-0", pid.trim()]).status().map(|s| s.success()).unwrap_or(false)
}

#[test]
fn telefono_spento_di_serie() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), &ponte_finto(d.path()));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let e = c.aspetta(S, |e| stato(e).is_some()).expect("stato del telefono all'iscrizione");
    assert_eq!(stato(&e), Some((false, false, None)));
    c.manda(&Richiesta::Abbina);
    let Some(Evento::Errore { messaggio }) = c.aspetta(S, |e| matches!(e, Evento::Errore { .. })) else { panic!("nessun errore") };
    assert!(messaggio.contains("telefono spento"), "{messaggio}");
    assert!(!d.path().join("avvii").exists(), "il ponte non deve partire");
    cu.ferma();
}

#[test]
fn telefono_acceso_e_spento() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), &ponte_finto(d.path()));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((true, true, None)))).is_some(), "acceso");
    let argomenti = std::fs::read_to_string(d.path().join("argomenti")).unwrap();
    assert!(argomenti.contains("--relay pubblico"), "{argomenti}");
    assert!(argomenti.contains("--archivio-di-prova"), "{argomenti}");
    assert!(argomenti.trim_end().ends_with("custodito"), "{argomenti}");
    assert!(argomenti.contains(&format!("--dati {}", std::fs::canonicalize(d.path()).unwrap().display())), "{argomenti}");
    let pid = std::fs::read_to_string(d.path().join("pid")).unwrap();
    assert!(vivo(&pid));
    c.manda(&Richiesta::Telefono { attivo: false, relay: String::new() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((false, false, _)))).is_some(), "spento");
    let fino = Instant::now() + S;
    while vivo(&pid) && Instant::now() < fino {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!vivo(&pid), "il ponte finto deve essere fermo");
    cu.ferma();
}

#[test]
fn relay_proprio_passato_al_ponte() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), &ponte_finto(d.path()));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: "https://relay.example.org".into() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((true, true, None)))).is_some());
    let argomenti = std::fs::read_to_string(d.path().join("argomenti")).unwrap();
    assert!(argomenti.contains("--relay https://relay.example.org"), "{argomenti}");
    c.manda(&Richiesta::Telefono { attivo: true, relay: "ftp://no".into() });
    let Some(Evento::Errore { messaggio }) = c.aspetta(S, |e| matches!(e, Evento::Errore { .. })) else { panic!("nessun errore") };
    assert!(messaggio.contains("relay"), "{messaggio}");
    cu.ferma();
}

#[test]
fn telefono_ricordato() {
    let d = tempfile::tempdir().unwrap();
    let finto = ponte_finto(d.path());
    let cu = avvia(d.path(), &finto);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((true, true, None)))).is_some());
    cu.ferma();
    let cu = avvia(d.path(), &finto);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((true, true, None)))).is_some(), "riacceso da solo");
    cu.ferma();
}

#[test]
fn ponte_senza_diritto() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("esci3"), "").unwrap();
    let cu = avvia(d.path(), &ponte_finto(d.path()));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    let inizio = Instant::now();
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    let e = c.aspetta(S, |e| matches!(stato(e), Some((true, false, Some(_))))).expect("errore del ponte");
    let (_, _, errore) = stato(&e).unwrap();
    assert!(errore.unwrap().contains("diritto"));
    std::thread::sleep(Duration::from_secs(3).saturating_sub(inizio.elapsed()));
    let avvii = std::fs::read_to_string(d.path().join("avvii")).unwrap().lines().count();
    assert!((1..=3).contains(&avvii), "{avvii} avvii in 3 s");
    cu.ferma();
}

#[test]
fn comandi_passano_al_ponte() {
    let d = tempfile::tempdir().unwrap();
    let cu = avvia(d.path(), &ponte_finto(d.path()));
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((true, true, None)))).is_some());
    // Il finto risponde con un errore che ripete il comando: il tubo funziona nei due sensi.
    c.manda(&Richiesta::Dispositivi);
    let e = c.aspetta(S, |e| matches!(stato(e), Some((_, _, Some(m))) if m == "dispositivi")).expect("risposta del ponte");
    assert!(stato(&e).is_some());
    c.manda(&Richiesta::ConfermaAbbinamento { abbinamento: 4, si: true });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((_, _, Some(m))) if m == "conferma")).is_some());
    cu.ferma();
}
