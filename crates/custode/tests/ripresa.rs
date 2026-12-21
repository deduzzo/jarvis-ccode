//! Stato su disco e ripresa delle sessioni dopo un riavvio del custode.
// Prove con script di shell, socket Unix e segnali: su Windows non girano.
#![cfg(unix)]

use custode::{Comando, Config, Custode};
use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn chiedi(dati: &Path, r: &Richiesta, f: impl Fn(&Evento) -> bool) -> Option<Evento> {
    let s = protocollo::comandi::collega(dati).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let mut w = s.try_clone().unwrap();
    let mut j = serde_json::to_string(r).unwrap();
    j.push('\n');
    w.write_all(j.as_bytes()).unwrap();
    let mut l = BufReader::new(s);
    let fine = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fine {
        if let Ok(Some(riga)) = leggi_riga(&mut l) {
            let e: Evento = serde_json::from_str(&riga).unwrap();
            if f(&e) {
                return Some(e);
            }
        }
    }
    None
}

/// Aspetta (fino a 5 s) che `ok` sia vero: le attese fisse non bastano con la macchina carica.
fn aspetta(ok: impl Fn() -> bool) {
    let fine = Instant::now() + Duration::from_secs(5);
    while !ok() && Instant::now() < fine {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Le righe che il finto Claude ha scritto nella cartella della sessione (una per avvio).
fn avvii(cartella: &Path) -> Vec<String> {
    std::fs::read_to_string(cartella.join("argomenti.txt")).unwrap_or_default().lines().map(str::to_string).collect()
}

/// Programma finto al posto di `claude`: scrive i suoi argomenti in `argomenti.txt` della cartella e resta vivo.
fn finto(dir: &Path) -> PathBuf {
    let p = dir.join("claude-finto.sh");
    std::fs::write(&p, "#!/bin/sh\necho \"$@\" >> argomenti.txt\nexec cat\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn avvia(dati: &Path, prog: &Path) -> Custode {
    Custode::avvia(Config {
        dati: dati.into(),
        comando: Comando::Programma(prog.into()),
        regia: "/usr/bin/true".into(),
        conversazioni: conversazioni(dati),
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
    .unwrap()
}

/// Dove il finto Claude «salva» le conversazioni: accanto alla cartella dati.
fn conversazioni(dati: &Path) -> PathBuf {
    dati.with_file_name("conversazioni")
}

/// Simula una conversazione salvata da Claude Code per `uuid`.
fn salvata(dati: &Path, uuid: &str) {
    let d = conversazioni(dati).join("-progetto");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(format!("{uuid}.jsonl")), "{}\n").unwrap();
}

fn sessioni(dati: &Path) -> Vec<protocollo::Info> {
    match chiedi(dati, &Richiesta::Elenco, |e| matches!(e, Evento::Sessioni { .. })) {
        Some(Evento::Sessioni { sessioni }) => sessioni,
        _ => panic!("nessun elenco"),
    }
}

fn apri(dati: &Path, cartella: &Path) -> u64 {
    match chiedi(dati, &Richiesta::Apri { cartella: cartella.into() }, |e| matches!(e, Evento::Aperta { .. } | Evento::Errore { .. })) {
        Some(Evento::Aperta { info }) => info.id,
        e => panic!("{e:?}"),
    }
}

#[test]
fn ibernazione_recupera_la_bozza_senza_inviarla_e_permette_di_scartarla() {
    use custode::stato_file::{SessioneSalvata, StatoFile};
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    std::fs::create_dir(&dati).unwrap();
    let file = dati.join("stato.json");
    StatoFile {
        sessioni: vec![SessioneSalvata { id: 8, uuid: uuid::Uuid::new_v4().to_string(), cartella: d.path().into(), ..Default::default() }],
        bozze: [(8, "bozza privata".into())].into(),
        ..Default::default()
    }.salva(&file).unwrap();
    let cu = avvia(&dati, &finto(d.path()));
    let e = chiedi(&dati, &Richiesta::Iscriviti, |e| matches!(e, Evento::Bozza { .. } | Evento::StatoCoordinatore { .. }));
    assert_eq!(e, Some(Evento::Bozza { id: 8, testo: "bozza privata".into() }));
    let e = chiedi(&dati, &Richiesta::Schermo { id: 8 }, |e| matches!(e, Evento::Righe { .. })).unwrap();
    assert!(!format!("{e:?}").contains("bozza privata"));
    assert_eq!(chiedi(&dati, &Richiesta::ScartaBozza { id: 8 }, |_| true), Some(Evento::Fatto));
    cu.ferma();
    assert!(StatoFile::carica(&file).bozze.is_empty());
}

#[test]
fn ripresa_dopo_riavvio() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let prog = finto(d.path());
    let cu = avvia(&dati, &prog);
    apri(&dati, &a);
    apri(&dati, &b);
    aspetta(|| avvii(&a).len() == 1 && avvii(&b).len() == 1);
    let prima = sessioni(&dati);
    assert_eq!(prima.len(), 2);
    for i in &prima {
        salvata(&dati, &i.uuid);
    }
    cu.ferma();
    let cu = avvia(&dati, &prog);
    aspetta(|| avvii(&a).len() == 2 && avvii(&b).len() == 2 && sessioni(&dati).len() == 2);
    let dopo = sessioni(&dati);
    let chiave = |v: &[protocollo::Info]| {
        let mut k: Vec<_> = v.iter().map(|i| (i.id, i.cartella.clone(), i.uuid.clone())).collect();
        k.sort();
        k
    };
    assert_eq!(chiave(&prima), chiave(&dopo));
    for i in &dopo {
        let args = std::fs::read_to_string(i.cartella.join("argomenti.txt")).unwrap();
        let righe: Vec<&str> = args.lines().collect();
        assert!(righe[0].starts_with(&format!("--session-id {}", i.uuid)), "{args}");
        assert!(righe.last().unwrap().starts_with(&format!("--resume {}", i.uuid)), "{args}");
    }
    cu.ferma();
}

/// Claude non salva una conversazione senza messaggi: `--resume` fallirebbe e la sessione sparirebbe.
#[test]
fn sessione_mai_usata_riparte_con_lo_stesso_id() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let prog = finto(d.path());
    let cu = avvia(&dati, &prog);
    apri(&dati, &a);
    apri(&dati, &b);
    aspetta(|| avvii(&a).len() == 1 && avvii(&b).len() == 1);
    let prima = sessioni(&dati);
    let usata = prima.iter().find(|i| i.cartella.ends_with("a")).unwrap();
    salvata(&dati, &usata.uuid);
    cu.ferma();
    let cu = avvia(&dati, &prog);
    aspetta(|| avvii(&a).len() == 2 && avvii(&b).len() == 2 && sessioni(&dati).len() == 2);
    for i in &sessioni(&dati) {
        let args = std::fs::read_to_string(i.cartella.join("argomenti.txt")).unwrap();
        let ultima = args.lines().last().unwrap();
        let atteso = if i.cartella.ends_with("a") { "--resume" } else { "--session-id" };
        assert!(ultima.starts_with(&format!("{atteso} {}", i.uuid)), "{}: {args}", i.cartella.display());
    }
    cu.ferma();
}

#[test]
fn cartella_sparita() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let prog = finto(d.path());
    let cu = avvia(&dati, &prog);
    apri(&dati, &a);
    let id_b = apri(&dati, &b);
    cu.ferma();
    std::fs::remove_dir_all(&a).unwrap();
    let cu = avvia(&dati, &prog);
    aspetta(|| sessioni(&dati).len() == 1);
    let dopo = sessioni(&dati);
    assert_eq!(dopo.iter().map(|i| i.id).collect::<Vec<_>>(), vec![id_b]);
    let stato = std::fs::read_to_string(dati.join("stato.json")).unwrap();
    assert!(!stato.contains(&*a.to_string_lossy()), "{stato}");
    cu.ferma();
}

#[test]
fn stato_rotto() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    std::fs::create_dir_all(&dati).unwrap();
    std::fs::write(dati.join("stato.json"), "{ non è json").unwrap();
    let cu = avvia(&dati, &finto(d.path()));
    assert!(sessioni(&dati).is_empty());
    assert!(dati.join("stato.json.rotto").exists());
    cu.ferma();
}

#[test]
fn id_non_riusati() {
    let d = tempfile::tempdir().unwrap();
    let dati = d.path().join("dati");
    let a = d.path().join("a");
    std::fs::create_dir_all(&a).unwrap();
    let prog = finto(d.path());
    let cu = avvia(&dati, &prog);
    let primo = apri(&dati, &a);
    chiedi(&dati, &Richiesta::Chiudi { id: primo }, |e| matches!(e, Evento::Fatto));
    std::thread::sleep(Duration::from_millis(500));
    cu.ferma();
    let cu = avvia(&dati, &prog);
    let secondo = apri(&dati, &a);
    assert!(secondo > primo, "{secondo} non è dopo {primo}");
    cu.ferma();
}
