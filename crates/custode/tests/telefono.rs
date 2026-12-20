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
echo '{{"ev":"stato_push","apns":false,"fcm":false,"errore":null}}'
while read -r riga; do
  op=$(printf '%s' "$riga" | sed 's/.*"op":"\([a-z_]*\)".*/\1/')
  if [ "$op" = invito ]; then
    echo '{{"ev":"invito","url":"jarvisccode://abbina?prova","scade_s":300}}'
    continue
  fi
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
    avvia_con_docker(dati, finto, None)
}

fn avvia_con_docker(dati: &Path, finto: &Path, docker: Option<PathBuf>) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("cat".into()),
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
        ponte: AvvioPonte { programma: finto.to_path_buf(), argomenti: vec!["--archivio-di-prova".into()], ambiente: vec![] },
    })
    .expect("avvio")
}

#[test]
fn il_regista_consegna_il_qr_dopo_la_riaccensione_con_docker_attivo() {
    let d = tempfile::tempdir().unwrap();
    let docker = d.path().join("docker");
    // Docker risponde solo dopo la prima iscrizione, anche su macchine lente.
    let via = d.path().join("via");
    std::fs::write(&docker, format!("#!/bin/sh\nwhile [ ! -f '{}' ]; do sleep 0.05; done\necho regia-999\n", via.display())).unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cu = avvia_con_docker(d.path(), &ponte_finto(d.path()), Some(docker));
    // Anche l'arresto aspetta il regista. Se si blocca, la prova deve poter fallire.
    let (ferma, fine) = std::sync::mpsc::channel::<()>();
    let arresto = std::thread::spawn(move || {
        let _ = fine.recv();
        cu.ferma();
    });
    let mut finestra = Cliente::nuovo(d.path());
    finestra.manda(&Richiesta::Iscriviti);
    finestra.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { .. })).expect("prima iscrizione");
    std::fs::write(via, "").unwrap();
    // Le risorse si misurano ogni cinque secondi. Anche se la misura si blocca,
    // il telefono risponde ancora fino a quando il ponte si iscrive di nuovo.
    let misurate = finestra.aspetta(S * 2, |e| matches!(e, Evento::Risorse { residui_docker: 1, .. }));
    for attivo in [true, false, true] {
        finestra.manda(&Richiesta::Telefono { attivo, relay: String::new() });
        finestra.aspetta(S, |e| stato(e) == Some((attivo, attivo, None))).expect("cambio di stato");
    }
    finestra.aspetta(S, |e| matches!(e, Evento::StatoPush { .. })).expect("stato push dopo la riaccensione");
    // La seconda connessione fa come il ponte. L'ultimo stato push precede lo standby nell'iscrizione.
    let mut ponte = Cliente::nuovo(d.path());
    ponte.manda(&Richiesta::Iscriviti);
    ponte.aspetta(S, |e| matches!(e, Evento::StatoPush { .. })).expect("inizio della seconda iscrizione");
    finestra.manda(&Richiesta::Abbina);
    finestra.aspetta(S, |e| matches!(e, Evento::QrAbbinamento { url, .. } if url == "jarvisccode://abbina?prova"))
        .expect("il regista non ha consegnato il QR alla finestra dopo la seconda iscrizione");
    ponte.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { .. })).expect("seconda iscrizione completa");
    assert!(misurate.is_some(), "manca la misura con il progetto Docker");
    drop(ferma);
    arresto.join().unwrap();
}

#[test]
fn il_ponte_che_non_legge_non_blocca_iscrizioni_e_spegnimento() {
    let d = tempfile::tempdir().unwrap();
    let finto = d.path().join("ponte-lento");
    let letto = d.path().join("letto");
    // Legge un byte, poi lascia il tubo pieno. L'attesa ha un limite anche in caso di regressione.
    std::fs::write(&finto, format!(
        "#!/bin/sh\necho '{{\"ev\":\"pronto\"}}'\ndd bs=1 count=1 >/dev/null 2>/dev/null\ntouch '{}'\nexec sleep 10\n",
        letto.display(),
    )).unwrap();
    std::fs::set_permissions(&finto, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cu = avvia(d.path(), &finto);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    c.aspetta(S, |e| stato(e) == Some((true, true, None))).expect("acceso");
    c.manda(&Richiesta::RevocaDispositivo { chiave: "x".repeat(2 * 1024 * 1024) });
    let fine = Instant::now() + S;
    while !letto.exists() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(letto.exists(), "scrittura non iniziata");
    let mut nuovo = Cliente::nuovo(d.path());
    nuovo.manda(&Richiesta::Iscriviti);
    nuovo.aspetta(S, |e| matches!(e, Evento::StatoCoordinatore { .. })).expect("iscrizione bloccata dal tubo");
    // Anche la finestra che ha mandato il comando deve poter spegnere il ponte.
    c.manda(&Richiesta::Telefono { attivo: false, relay: String::new() });
    nuovo.aspetta(S, |e| stato(e) == Some((false, false, None))).expect("spegnimento bloccato dal tubo");
    cu.ferma();
}

#[test]
fn allo_spegnimento_il_ponte_riceve_la_revoca_gia_in_coda() {
    let d = tempfile::tempdir().unwrap();
    let finto = d.path().join("ponte-lento");
    // Dopo il primo byte il tubo si riempie. Il ponte riprende a leggere solo a telefono spento.
    std::fs::write(&finto, format!(
        r#"#!/bin/sh
cd '{}' || exit 1
echo '{{"ev":"pronto"}}'
dd bs=1 count=1 > comandi 2>/dev/null
echo '{{"ev":"stato_push","apns":false,"fcm":false,"errore":null}}'
while [ ! -f via ]; do sleep 0.02; done
cat >> comandi && mv comandi ricevuti
"#, d.path().display(),
    )).unwrap();
    std::fs::set_permissions(&finto, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cu = avvia(d.path(), &finto);
    let mut c = Cliente::nuovo(d.path());
    c.manda(&Richiesta::Iscriviti);
    c.manda(&Richiesta::Telefono { attivo: true, relay: String::new() });
    c.aspetta(S, |e| stato(e) == Some((true, true, None))).expect("acceso");
    c.manda(&Richiesta::RevocaDispositivo { chiave: "x".repeat(2 * 1024 * 1024) });
    c.aspetta(S, |e| matches!(e, Evento::StatoPush { .. })).expect("scrittura iniziata");
    c.manda(&Richiesta::RevocaDispositivo { chiave: "seconda".into() });
    c.manda(&Richiesta::Telefono { attivo: false, relay: String::new() });
    c.aspetta(S, |e| stato(e) == Some((false, false, None))).expect("spento");
    std::fs::write(d.path().join("via"), "").unwrap();
    let ricevuti = d.path().join("ricevuti");
    let fine = Instant::now() + S;
    while !ricevuti.exists() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(20));
    }
    let comandi = std::fs::read_to_string(ricevuti).expect("il ponte non ha visto la fine del tubo");
    let seconda = comandi.lines().nth(1).expect("revoca in coda persa allo spegnimento");
    let revoca: protocollo::telefono::ComandoPonte = serde_json::from_str(seconda).unwrap();
    assert_eq!(revoca, protocollo::telefono::ComandoPonte::Revoca { chiave: "seconda".into() });
    cu.ferma();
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
    assert!(messaggio.starts_with(protocollo::telefono::RICHIESTA_QR_RIFIUTATA) && messaggio.contains("telefono spento"), "{messaggio}");
    c.manda(&Richiesta::AnnullaAbbinamento);
    let Some(Evento::Errore { messaggio }) = c.aspetta(S, |e| matches!(e, Evento::Errore { .. })) else { panic!("annullamento senza errore") };
    assert!(messaggio.contains("annullare") && messaggio.contains("telefono spento"), "{messaggio}");
    assert!(!d.path().join("avvii").exists(), "il ponte non deve partire");
    cu.ferma();
}

#[test]
fn telefono_acceso_e_spento() {
    let d = tempfile::tempdir().unwrap();
    protocollo::diario::avvia_in(d.path(), "custode", true);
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
    // Il diario è comune alle prove di questo processo. Segui solo il sorvegliante di questo pid.
    let diario = || std::fs::read_to_string(d.path().join("custode.log")).unwrap();
    let avvio = format!("ponte del telefono avviato (pid {})", pid.trim());
    let righe = diario();
    let filo = righe.lines().find(|r| r.contains(&avvio)).unwrap().split_whitespace().nth(2).unwrap();
    c.manda(&Richiesta::Telefono { attivo: false, relay: String::new() });
    assert!(c.aspetta(S, |e| matches!(stato(e), Some((false, false, _)))).is_some(), "spento");
    let fino = Instant::now() + S;
    loop {
        let righe = diario();
        let mut sue = righe.lines().filter(|r| r.contains(filo));
        assert!(!sue.clone().any(|r| r.contains("ERRORE")), "falso errore allo spegnimento: {righe}");
        if sue.any(|r| r.contains("ponte del telefono spento")) {
            break;
        }
        assert!(Instant::now() < fino, "il sorvegliante non ha visto lo spegnimento: {righe}");
        std::thread::sleep(Duration::from_millis(20));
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
