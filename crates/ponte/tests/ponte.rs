//! Prove del ponte: custode vero in una cartella temporanea, archivio in memoria, relay spento.

use custode::{Comando, Config, Custode};
use ponte::archivio::{Archivio, Dispositivo, Memoria};
use ponte::ponte::{Avviso, DaConfermare, Opzioni, Ponte, Relay};
use protocollo::telefono::InvitoQr;
use protocollo::{Evento, Richiesta};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use telefono::{Canale, Identita};
use tokio::sync::mpsc::Receiver;

const S: Duration = Duration::from_secs(10);

/// Un archivio in memoria che si può «guastare»: ogni operazione dà errore, come un portachiavi
/// bloccato.
#[derive(Default)]
struct Guastabile {
    dentro: Memoria,
    rotto: std::sync::atomic::AtomicBool,
}

impl Guastabile {
    fn rompi(&self) {
        self.rotto.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    fn ok(&self) -> Result<(), String> {
        if self.rotto.load(std::sync::atomic::Ordering::SeqCst) { Err("portachiavi bloccato".into()) } else { Ok(()) }
    }
}

impl Archivio for Guastabile {
    fn chiave_ponte(&self) -> Result<[u8; 32], String> {
        self.ok()?;
        self.dentro.chiave_ponte()
    }
    fn dispositivi(&self) -> Vec<Dispositivo> {
        if self.ok().is_err() { Vec::new() } else { self.dentro.dispositivi() }
    }
    fn cerca(&self, chiave: &str) -> Result<Option<Dispositivo>, String> {
        self.ok()?;
        self.dentro.cerca(chiave)
    }
    fn aggiungi(&self, d: Dispositivo) -> Result<(), String> {
        self.ok()?;
        self.dentro.aggiungi(d)
    }
    fn revoca(&self, chiave: &str) -> Result<bool, String> {
        self.ok()?;
        self.dentro.revoca(chiave)
    }
}

fn avvia_custode(dati: &Path) -> Custode {
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell("echo pronto; exec cat".into()),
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
    .expect("avvio del custode")
}

struct Banco {
    _dir: tempfile::TempDir,
    dati: std::path::PathBuf,
    custode: Guardia,
    ponte: Ponte,
    archivio: Arc<Guastabile>,
    conferme: Receiver<DaConfermare>,
    avvisi: tokio::sync::mpsc::UnboundedReceiver<Avviso>,
}

async fn banco_con(validita: Duration) -> Banco {
    banco_pieno(validita, ponte::coda::CODA_BYTE).await
}

async fn banco_pieno(validita: Duration, coda_byte: usize) -> Banco {
    let dir = tempfile::tempdir().unwrap();
    let dati = dir.path().to_path_buf();
    let custode = Guardia(Some(avvia_custode(&dati)));
    let archivio = Arc::new(Guastabile::default());
    let mut ponte = Ponte::avvia(
        Opzioni { dati: dati.clone(), relay: Relay::Nessuno, nome_mac: "Mac di prova".into(), intervallo: Duration::from_millis(100), validita_invito: validita, coda_byte, porta: None },
        archivio.clone(),
    )
    .await
    .expect("avvio del ponte");
    let conferme = ponte.conferme().expect("conferme");
    let avvisi = ponte.avvisi().expect("avvisi");
    Banco { _dir: dir, dati, custode, ponte, archivio, conferme, avvisi }
}

async fn banco() -> Banco {
    banco_con(Duration::from_secs(300)).await
}

impl Banco {
    /// Abbina un telefono nuovo, confermando (o no) sul «Mac».
    async fn abbina(&mut self, nome: &str, si: bool) -> (Identita, InvitoQr, Result<Canale, String>) {
        let qr = self.ponte.invito().await.unwrap();
        let id = Identita::nuova();
        let (codice_tel_tx, codice_tel_rx) = tokio::sync::oneshot::channel();
        let (id2, qr2, nome2) = (id.clone(), qr.clone(), nome.to_string());
        let compito = tokio::spawn(async move {
            telefono::abbina(&id2, &qr2, &nome2, move |c| {
                let _ = codice_tel_tx.send(c.to_string());
            })
            .await
        });
        let d = tokio::time::timeout(S, self.conferme.recv()).await.expect("conferma in tempo").expect("canale");
        assert_eq!(d.nome, nome);
        let codice_tel = codice_tel_rx.await.expect("codice sul telefono");
        assert_eq!(d.codice, codice_tel, "stesso codice ai due lati");
        d.rispondi.send(si).unwrap();
        let r = tokio::time::timeout(S, compito).await.expect("esito in tempo").unwrap();
        (id, qr, r)
    }
}

/// Il custode di una prova. Se la prova fallisce prima di fermare il ponte, il custode
/// aspetterebbe per sempre il suo cliente: lo si lascia andare, così il fallimento arriva subito.
struct Guardia(Option<Custode>);

impl Drop for Guardia {
    fn drop(&mut self) {
        if let Some(cu) = self.0.take() {
            std::mem::forget(cu);
        }
    }
}

impl Banco {
    async fn chiudi(mut self) {
        self.ponte.ferma().await;
        if let Some(cu) = self.custode.0.take() {
            tokio::task::spawn_blocking(move || cu.ferma()).await.unwrap();
        }
    }
}

/// Il primo evento che soddisfa `f`.
async fn aspetta(c: &mut Canale, f: impl Fn(&Evento) -> bool) -> Option<Evento> {
    tokio::time::timeout(S, async {
        while let Some(e) = c.ricevi().await {
            if f(&e) {
                return Some(e);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
}

#[tokio::test(flavor = "multi_thread")]
async fn abbina_e_elenca() {
    let mut b = banco().await;
    let (id, _qr, r) = b.abbina("iPhone di prova", true).await;
    let mut c = r.expect("abbinato");
    let elenco = b.archivio.dispositivi();
    assert_eq!(elenco.len(), 1);
    assert_eq!(elenco[0].chiave, id.chiave_pubblica());
    assert_eq!(elenco[0].livello, ponte::Livello::Completo);
    c.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn abbinamento_rifiutato() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("telefono estraneo", false).await;
    let e = r.err().expect("rifiutato");
    assert!(e.contains("non confermato"), "{e}");
    assert!(b.archivio.dispositivi().is_empty());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn invito_monouso_e_scaduto() {
    let mut b = banco_con(Duration::from_millis(200)).await;
    let (_, qr, r) = b.abbina("primo", true).await;
    r.expect("primo abbinato");
    // Lo stesso invito una seconda volta.
    let e = telefono::abbina(&Identita::nuova(), &qr, "secondo", |_| panic!("nessun codice")).await.err().expect("rifiutato");
    assert!(e.contains("invito"), "{e}");
    // Un invito nuovo usato quando è già scaduto.
    let qr = b.ponte.invito().await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let e = telefono::abbina(&Identita::nuova(), &qr, "tardi", |_| panic!("nessun codice")).await.err().expect("rifiutato");
    assert!(e.contains("scaduto"), "{e}");
    assert_eq!(b.archivio.dispositivi().len(), 1);
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn invito_conteso() {
    let mut b = banco().await;
    let qr = b.ponte.invito().await.unwrap();
    let codici = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut compiti = Vec::new();
    for n in 0..2 {
        let (qr, codici) = (qr.clone(), codici.clone());
        compiti.push(tokio::spawn(async move {
            telefono::abbina(&Identita::nuova(), &qr, &format!("conteso {n}"), move |_| {
                codici.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            })
            .await
        }));
    }
    let d = tokio::time::timeout(S, b.conferme.recv()).await.unwrap().unwrap();
    d.rispondi.send(true).unwrap();
    let mut riusciti = 0;
    for c in compiti {
        if tokio::time::timeout(S, c).await.unwrap().unwrap().is_ok() {
            riusciti += 1;
        }
    }
    assert_eq!(riusciti, 1);
    assert_eq!(codici.load(std::sync::atomic::Ordering::SeqCst), 1, "uno solo arriva al codice");
    assert!(b.conferme.try_recv().is_err(), "una sola conferma chiesta");
    assert_eq!(b.archivio.dispositivi().len(), 1);
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sconosciuto_rifiutato() {
    let b = banco().await;
    let qr = b.ponte.invito().await.unwrap();
    let e = telefono::collega(&Identita::nuova(), &qr).await.err().expect("rifiutato");
    assert!(e.contains("non abbinato"), "{e}");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn richiesta_vietata() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    c.manda(&Richiesta::Segnale { id: 1, segreto: "s".into(), evento: serde_json::json!({}) }).await.unwrap();
    let e = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await;
    let Some(Evento::Errore { messaggio }) = e else { panic!("nessun errore") };
    assert!(messaggio.contains("Dal telefono non si può"), "{messaggio}");
    // La sessione resta viva.
    c.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn schermo_e_permesso() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let cartella = b.dati.join("progetto");
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::Aperta { .. })).await else { panic!("nessuna sessione aperta") };
    c.manda(&Richiesta::Schermo { id: info.id }).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Righe { id, .. } if *id == info.id)).await.is_some());
    // Un permesso inesistente arriva al custode, che risponde lui (non il filtro).
    c.manda(&Richiesta::RispondiPermesso { richiesta: 999_999, consenti: false }).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessuna risposta") };
    assert!(!messaggio.contains("Dal telefono"), "{messaggio}");
    assert!(messaggio.contains("chiusa"), "{messaggio}");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn riga_troppo_lunga() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("primo", true).await;
    let mut primo = r.unwrap();
    let (_, _, r) = b.abbina("secondo", true).await;
    let mut secondo = r.unwrap();
    let mut grande = vec![b'x'; protocollo::RIGA_MAX + 1];
    grande.push(b'\n');
    let _ = primo.manda_grezzo(&grande).await;
    let Some(Evento::Errore { messaggio }) = aspetta(&mut primo, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("troppo lunga"), "{messaggio}");
    assert!(tokio::time::timeout(S, primo.ricevi()).await.unwrap().is_none(), "il primo è chiuso");
    secondo.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut secondo, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn riga_non_json_chiude() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("primo", true).await;
    let mut c = r.unwrap();
    c.manda_grezzo(b"non sono json\n").await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("non valida"), "{messaggio}");
    assert!(tokio::time::timeout(S, async { while c.ricevi().await.is_some() {} }).await.is_ok(), "chiuso");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn revoca_chiude() {
    let mut b = banco().await;
    let (id, qr, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    // Si svuota quello che arriva all'iscrizione, poi si revoca.
    c.manda(&Richiesta::Elenco).await.unwrap();
    aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.unwrap();
    assert!(b.ponte.revoca(&id.chiave_pubblica()).unwrap());
    let chiuso = tokio::time::timeout(Duration::from_secs(2), async { while c.ricevi().await.is_some() {} }).await;
    assert!(chiuso.is_ok(), "ricevi deve dare None entro 2 s");
    let e = telefono::collega(&id, &qr).await.err().expect("rifiutato");
    assert!(e.contains("non abbinato"), "{e}");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn custode_riavviato() {
    let mut b = banco().await;
    let (id, qr, r) = b.abbina("iPhone", true).await;
    drop(r.unwrap());
    // Ricollegato con la chiave, senza riabbinare.
    let mut c = telefono::collega(&id, &qr).await.expect("ricollegato");
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    let cu = b.custode.0.take().unwrap();
    tokio::task::spawn_blocking(move || cu.ferma()).await.unwrap();
    let dati = b.dati.clone();
    b.custode.0 = Some(tokio::task::spawn_blocking(move || avvia_custode(&dati)).await.unwrap());
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some(), "Sessioni dopo il riavvio");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn custode_riavviato_riprende_lo_schermo() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let cartella = b.dati.join("progetto");
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::Aperta { .. })).await else { panic!("nessuna sessione") };
    c.manda(&Richiesta::Schermo { id: info.id }).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Righe { id, .. } if *id == info.id)).await.is_some());
    let cu = b.custode.0.take().unwrap();
    tokio::task::spawn_blocking(move || cu.ferma()).await.unwrap();
    let dati = b.dati.clone();
    b.custode.0 = Some(tokio::task::spawn_blocking(move || avvia_custode(&dati)).await.unwrap());
    // Il custode riprende la sessione: il ponte torna a guardarla senza che il telefono chieda.
    let Some(Evento::Sessioni { sessioni }) = aspetta(&mut c, |e| matches!(e, Evento::Sessioni { sessioni } if !sessioni.is_empty())).await else { panic!("nessun elenco dopo il riavvio") };
    let id = sessioni[0].id;
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Righe { id: i, completo: true, .. } if *i == id)).await.is_some(), "schermo dopo il riavvio");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn revoca_chiude_anche_con_portachiavi_guasto() {
    let mut b = banco().await;
    let (id, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    c.manda(&Richiesta::Elenco).await.unwrap();
    aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.unwrap();
    b.archivio.rompi();
    assert!(b.ponte.revoca(&id.chiave_pubblica()).is_err(), "l'errore del portachiavi arriva a chi revoca");
    let chiuso = tokio::time::timeout(Duration::from_secs(2), async { while c.ricevi().await.is_some() {} }).await;
    assert!(chiuso.is_ok(), "la connessione si chiude comunque");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn portachiavi_guasto_non_vuol_dire_non_abbinato() {
    let mut b = banco().await;
    let (id, qr, r) = b.abbina("iPhone", true).await;
    r.unwrap().chiudi().await;
    b.archivio.rompi();
    let e = telefono::collega(&id, &qr).await.err().expect("rifiutato");
    assert!(!e.contains("non abbinato"), "{e}");
    assert!(e.contains("non può verificare"), "{e}");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sconosciuto_senza_invito_chiuso_subito() {
    let b = banco().await;
    let qr = b.ponte.invito().await.unwrap();
    b.ponte.annulla_invito();
    // Un estraneo che si collega e non dice nulla: senza invito attivo si chiude dopo l'handshake.
    let ep = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal).relay_mode(iroh::RelayMode::Disabled).bind().await.unwrap();
    let mut addr = iroh::EndpointAddr::new(qr.nodo.parse().unwrap());
    for i in &qr.ind {
        addr = addr.with_ip_addr(i.parse().unwrap());
    }
    let conn = ep.connect(addr, protocollo::telefono::ALPN).await.expect("handshake");
    assert!(tokio::time::timeout(Duration::from_secs(2), conn.closed()).await.is_ok(), "chiusa subito");
    // Con il protocollo vero il telefono legge il motivo.
    let e = telefono::collega(&Identita::nuova(), &qr).await.err().expect("rifiutato");
    assert!(e.contains("non abbinato"), "{e}");
    ep.close().await;
    b.chiudi().await;
}

/// Un telefono che si presenta con l'invito e se ne va appena vede il codice.
async fn abbina_e_scappa(qr: &InvitoQr) {
    let ep = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal).relay_mode(iroh::RelayMode::Disabled).bind().await.unwrap();
    let mut addr = iroh::EndpointAddr::new(qr.nodo.parse().unwrap());
    for i in &qr.ind {
        addr = addr.with_ip_addr(i.parse().unwrap());
    }
    let conn = ep.connect(addr, protocollo::telefono::ALPN).await.expect("handshake");
    let (mut send, recv) = conn.open_bi().await.unwrap();
    let saluto = serde_json::to_string(&protocollo::telefono::Saluto::Abbina { invito: qr.invito.clone(), nome: "fuggitivo".into() }).unwrap() + "\n";
    send.write_all(saluto.as_bytes()).await.unwrap();
    let mut l = protocollo::asincrono::LettoreRighe::nuovo(recv, 4096);
    let riga = l.riga().await.unwrap().unwrap();
    assert!(riga.contains("conferma"), "{riga}");
    conn.close(0u32.into(), b"via");
    ep.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn conferma_dopo_la_partenza() {
    let mut b = banco().await;
    let qr = b.ponte.invito().await.unwrap();
    let fuga = tokio::spawn({
        let qr = qr.clone();
        async move { abbina_e_scappa(&qr).await }
    });
    let d = tokio::time::timeout(S, b.conferme.recv()).await.unwrap().unwrap();
    fuga.await.unwrap();
    // Il ponte si accorge che il telefono non c'è più, prima che l'utente risponda.
    let esito = tokio::time::timeout(S, async {
        loop {
            if let Some(Avviso::Esito { abbinamento, esito }) = b.avvisi.recv().await {
                if abbinamento == d.abbinamento {
                    return esito;
                }
            }
        }
    })
    .await
    .expect("esito in tempo");
    assert!(esito.contains("non c'è più"), "{esito}");
    let _ = d.rispondi.send(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(b.archivio.dispositivi().is_empty(), "il sì dopo la partenza non abbina");
    b.chiudi().await;
}

async fn apri_sessione(c: &mut Canale, dati: &Path, nome: &str) -> u64 {
    let cartella = dati.join(nome);
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(c, |e| matches!(e, Evento::Aperta { info } if info.nome == nome)).await else { panic!("nessuna sessione {nome}") };
    info.id
}

/// Gli id delle sessioni di cui arrivano `Righe` in `per`.
async fn righe_viste(c: &mut Canale, per: Duration) -> std::collections::BTreeSet<u64> {
    let mut v = std::collections::BTreeSet::new();
    let _ = tokio::time::timeout(per, async {
        while let Some(e) = c.ricevi().await {
            if let Evento::Righe { id, .. } = e {
                v.insert(id);
            }
        }
    })
    .await;
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn righe_solo_della_sessione_aperta() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let a = apri_sessione(&mut c, &b.dati, "alfa").await;
    let bb = apri_sessione(&mut c, &b.dati, "beta").await;
    c.manda(&Richiesta::Schermo { id: a }).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Righe { id, .. } if *id == a)).await.is_some());
    c.manda(&Richiesta::Schermo { id: bb }).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Righe { id, .. } if *id == bb)).await.is_some());
    // Si scrive in `a`: il custode ne manderebbe le righe, il ponte no.
    let tasti = |id| Richiesta::Incolla { id, testo: "ciao\n".into() };
    c.manda(&tasti(a)).await.unwrap();
    let viste = righe_viste(&mut c, Duration::from_secs(1)).await;
    assert!(!viste.contains(&a), "righe di una sessione non più aperta: {viste:?}");
    c.manda(&Richiesta::Schermo { id: 0 }).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    c.manda(&tasti(bb)).await.unwrap();
    c.manda(&tasti(a)).await.unwrap();
    let viste = righe_viste(&mut c, Duration::from_secs(1)).await;
    assert!(viste.is_empty(), "nessuna sessione aperta, eppure: {viste:?}");
    b.chiudi().await;
}

/// Una «finestra» sul socket del custode che allarga il terminale della sessione e ci scrive
/// senza sosta per `per`: lo schermo cambia tutto a ogni fotogramma.
fn rumore(dati: &Path, id: u64, per: Duration) {
    use std::io::Write;
    let mut s = std::os::unix::net::UnixStream::connect(dati.join("custode.sock")).unwrap();
    let riga = |r: &Richiesta| serde_json::to_string(r).unwrap() + "\n";
    s.write_all(riga(&Richiesta::Dimensione { id, cols: 400, righe: 150 }).as_bytes()).unwrap();
    let fino = std::time::Instant::now() + per;
    let mut n = 0u64;
    while std::time::Instant::now() < fino {
        n += 1;
        let testo = format!("{n} {}\n", "rumore ".repeat(50));
        if s.write_all(riga(&Richiesta::Incolla { id, testo }).as_bytes()).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn telefono_lento_chiuso() {
    let mut b = banco_pieno(Duration::from_secs(300), 64 * 1024).await;
    let (_, _, r) = b.abbina("lento", true).await;
    let mut lento = r.unwrap();
    let (_, _, r) = b.abbina("svelto", true).await;
    let mut svelto = r.unwrap();
    let a = apri_sessione(&mut lento, &b.dati, "rumorosa").await;
    // Il lento apre lo schermo e smette di leggere mentre la sessione cambia tutto lo schermo.
    lento.manda(&Richiesta::Schermo { id: a }).await.unwrap();
    let dati = b.dati.clone();
    let fonte = tokio::task::spawn_blocking(move || rumore(&dati, a, Duration::from_secs(15)));
    tokio::time::sleep(Duration::from_secs(12)).await;
    // Lo svelto intanto chiede l'elenco e legge: resta vivo.
    svelto.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut svelto, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    // Il lento, se riprende a leggere, trova la fine del collegamento.
    let chiuso = tokio::time::timeout(Duration::from_secs(10), async { while lento.ricevi().await.is_some() {} }).await;
    assert!(chiuso.is_ok(), "il telefono lento va chiuso");
    assert!(lento.motivo_chiusura().is_some_and(|m| m.contains("non tiene il passo")), "{:?}", lento.motivo_chiusura());
    fonte.await.unwrap();
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn custodito_abbina_e_revoca() {
    let dir = tempfile::tempdir().unwrap();
    let mut custode = Guardia(Some(avvia_custode(dir.path())));
    let p = Ponte::avvia(
        Opzioni { dati: dir.path().to_path_buf(), relay: Relay::Nessuno, nome_mac: "Mac".into(), intervallo: Duration::from_millis(100), validita_invito: Duration::from_secs(300), coda_byte: ponte::coda::CODA_BYTE, porta: None },
        Arc::new(Memoria::default()),
    )
    .await
    .unwrap();
    let (verso_ponte, ingresso) = tokio::io::duplex(1 << 16);
    let (uscita, dal_ponte) = tokio::io::duplex(1 << 16);
    let servizio = tokio::spawn(ponte::ponte::custodito(p, ingresso, uscita));
    let (mut verso_ponte, mut notizie) = (verso_ponte, protocollo::asincrono::LettoreRighe::nuovo(dal_ponte, 1 << 20));
    use protocollo::telefono::{ComandoPonte, NotiziaPonte};
    use tokio::io::AsyncWriteExt;
    let mut prossima = async |f: &dyn Fn(&NotiziaPonte) -> bool| -> NotiziaPonte {
        tokio::time::timeout(S, async {
            loop {
                let r = notizie.riga().await.unwrap().expect("tubo aperto");
                let n: NotiziaPonte = serde_json::from_str(&r).unwrap();
                if f(&n) {
                    return n;
                }
            }
        })
        .await
        .expect("notizia in tempo")
    };
    let comanda = |c: ComandoPonte| serde_json::to_string(&c).unwrap() + "\n";
    assert_eq!(prossima(&|n| matches!(n, NotiziaPonte::Pronto)).await, NotiziaPonte::Pronto);
    verso_ponte.write_all(comanda(ComandoPonte::Invito).as_bytes()).await.unwrap();
    let NotiziaPonte::Invito { url, scade_s } = prossima(&|n| matches!(n, NotiziaPonte::Invito { .. })).await else { unreachable!() };
    assert_eq!(scade_s, 300);
    let qr = InvitoQr::da_url(&url).unwrap();
    let id = Identita::nuova();
    let telefono = tokio::spawn({
        let (id, qr) = (id.clone(), qr.clone());
        async move { telefono::abbina(&id, &qr, "iPhone \u{202E}ilarom", |_| {}).await }
    });
    let NotiziaPonte::DaConfermare { abbinamento, nome, codice } = prossima(&|n| matches!(n, NotiziaPonte::DaConfermare { .. })).await else { unreachable!() };
    assert_eq!(nome, "iPhone ilarom");
    assert_eq!(codice.len(), 6);
    verso_ponte.write_all(comanda(ComandoPonte::Conferma { abbinamento, si: true }).as_bytes()).await.unwrap();
    let NotiziaPonte::AbbinamentoChiuso { esito, .. } = prossima(&|n| matches!(n, NotiziaPonte::AbbinamentoChiuso { .. })).await else { unreachable!() };
    assert_eq!(esito, "abbinato");
    let mut c = telefono.await.unwrap().expect("abbinato");
    c.manda(&Richiesta::Elenco).await.unwrap();
    aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.unwrap();
    verso_ponte.write_all(comanda(ComandoPonte::Dispositivi).as_bytes()).await.unwrap();
    let NotiziaPonte::Dispositivi { dispositivi } = prossima(&|n| matches!(n, NotiziaPonte::Dispositivi { dispositivi } if dispositivi.iter().any(|d| d.collegato))).await else { unreachable!() };
    assert_eq!(dispositivi.len(), 1);
    assert_eq!(dispositivi[0].chiave, id.chiave_pubblica());
    assert!(dispositivi[0].ultimo.is_some());
    verso_ponte.write_all(comanda(ComandoPonte::Revoca { chiave: id.chiave_pubblica() }).as_bytes()).await.unwrap();
    let chiuso = tokio::time::timeout(Duration::from_secs(2), async { while c.ricevi().await.is_some() {} }).await;
    assert!(chiuso.is_ok(), "la revoca chiude subito");
    // Il tubo si chiude: il ponte si ferma da solo.
    drop(verso_ponte);
    tokio::time::timeout(S, servizio).await.expect("il ponte si ferma a fine tubo").unwrap();
    if let Some(cu) = custode.0.take() {
        tokio::task::spawn_blocking(move || cu.ferma()).await.unwrap();
    }
}

/// La finestra: un cliente della porta dei comandi.
struct Finestra {
    scrivi: tokio::net::unix::OwnedWriteHalf,
    leggi: protocollo::asincrono::LettoreRighe<tokio::net::unix::OwnedReadHalf>,
}

impl Finestra {
    async fn nuova(dati: &Path) -> Finestra {
        let s = tokio::net::UnixStream::connect(dati.join("custode.sock")).await.unwrap();
        let (r, w) = s.into_split();
        Finestra { scrivi: w, leggi: protocollo::asincrono::LettoreRighe::nuovo(r, protocollo::RIGA_MAX) }
    }
    async fn manda(&mut self, r: &Richiesta) {
        use tokio::io::AsyncWriteExt;
        self.scrivi.write_all((serde_json::to_string(r).unwrap() + "\n").as_bytes()).await.unwrap();
    }
    async fn aspetta(&mut self, f: impl Fn(&Evento) -> bool) -> Evento {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let l = self.leggi.riga().await.unwrap().expect("custode aperto");
                let e: Evento = serde_json::from_str(&l).unwrap();
                if f(&e) {
                    return e;
                }
            }
        })
        .await
        .expect("evento in tempo")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn custode_accende_il_ponte_vero() {
    let dir = tempfile::tempdir().unwrap();
    let dati = dir.path().to_path_buf();
    // Il diario del ponte vero nella cartella della prova, mai in quella dell'utente.
    let diari = dati.join("diari");
    let avvio = custode::AvvioPonte {
        programma: env!("CARGO_BIN_EXE_jarvis-ponte").into(),
        argomenti: vec!["--archivio-di-prova".into(), "--relay".into(), "nessuno".into()],
        ambiente: vec![("REGIA_DIARI".into(), diari.display().to_string())],
    };
    let d2 = dati.clone();
    let mut cu = Guardia(Some(
        tokio::task::spawn_blocking(move || {
            Custode::avvia(Config {
                dati: d2.clone(),
                comando: Comando::Shell("echo pronto; exec cat".into()),
                regia: "/usr/bin/true".into(),
                conversazioni: d2.join("conversazioni"),
                docker: None,
                rec: None,
                brew: None,
                sox_necessario: false,
                revisori: Default::default(),
                tempi: Default::default(),
                radici: vec![],
                libera: Default::default(),
                ponte: avvio,
            })
            .unwrap()
        })
        .await
        .unwrap(),
    ));
    let mut f = Finestra::nuova(&dati).await;
    f.manda(&Richiesta::Iscriviti).await;
    f.manda(&Richiesta::Telefono { attivo: true, relay: String::new() }).await;
    f.aspetta(|e| matches!(e, Evento::StatoTelefono { acceso: true, .. })).await;
    assert!(diari.join("ponte.log").exists(), "il diario del ponte va in REGIA_DIARI");
    f.manda(&Richiesta::Abbina).await;
    let Evento::QrAbbinamento { url, scade_s } = f.aspetta(|e| matches!(e, Evento::QrAbbinamento { .. })).await else { unreachable!() };
    assert_eq!(scade_s, 300);
    let qr = InvitoQr::da_url(&url).unwrap();
    assert!(!qr.n0, "senza relay niente scoperta di n0");
    let id = Identita::nuova();
    let telefono = tokio::spawn({
        let (id, qr) = (id.clone(), qr.clone());
        async move { telefono::abbina(&id, &qr, "iPhone vero", |_| {}).await }
    });
    let Evento::DaConfermare { abbinamento, nome, .. } = f.aspetta(|e| matches!(e, Evento::DaConfermare { .. })).await else { unreachable!() };
    assert_eq!(nome, "iPhone vero");
    f.manda(&Richiesta::ConfermaAbbinamento { abbinamento, si: true }).await;
    let Evento::AbbinamentoChiuso { esito, .. } = f.aspetta(|e| matches!(e, Evento::AbbinamentoChiuso { .. })).await else { unreachable!() };
    assert_eq!(esito, "abbinato");
    let mut c = telefono.await.unwrap().expect("abbinato");
    c.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    // Un QR nuovo mentre il telefono è collegato: la finestra lo vede, il telefono no.
    f.manda(&Richiesta::Abbina).await;
    f.aspetta(|e| matches!(e, Evento::QrAbbinamento { .. })).await;
    f.manda(&Richiesta::AnnullaAbbinamento).await;
    c.manda(&Richiesta::Elenco).await.unwrap();
    let mut visti = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(1), async {
        while let Some(e) = c.ricevi().await {
            visti.push(e);
        }
    })
    .await;
    assert!(!visti.iter().any(|e| !ponte::evento_al_telefono(e)), "eventi del Mac arrivati al telefono: {visti:?}");
    // Il telefono non gestisce i dispositivi.
    c.manda(&Richiesta::Dispositivi).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!() };
    assert!(messaggio.contains("Dal telefono non si può"), "{messaggio}");
    f.manda(&Richiesta::Dispositivi).await;
    let Evento::Dispositivi { dispositivi } = f.aspetta(|e| matches!(e, Evento::Dispositivi { dispositivi } if !dispositivi.is_empty())).await else { unreachable!() };
    assert_eq!(dispositivi[0].chiave, id.chiave_pubblica());
    assert!(dispositivi[0].collegato);
    f.manda(&Richiesta::RevocaDispositivo { chiave: id.chiave_pubblica() }).await;
    let chiuso = tokio::time::timeout(Duration::from_secs(3), async { while c.ricevi().await.is_some() {} }).await;
    assert!(chiuso.is_ok(), "la revoca dalla finestra chiude subito il telefono");
    f.manda(&Richiesta::Telefono { attivo: false, relay: String::new() }).await;
    f.aspetta(|e| matches!(e, Evento::StatoTelefono { attivo: false, acceso: false, .. })).await;
    if let Some(x) = cu.0.take() {
        tokio::task::spawn_blocking(move || x.ferma()).await.unwrap();
    }
}

/// Le notizie del `Cliente`, raccolte in un canale per le prove.
fn raccogli() -> (impl Fn(telefono::cliente::Notizia) + Send + Sync + 'static, tokio::sync::mpsc::UnboundedReceiver<telefono::cliente::Notizia>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (move |n| drop(tx.send(n)), rx)
}

async fn notizia(rx: &mut tokio::sync::mpsc::UnboundedReceiver<telefono::cliente::Notizia>, per: Duration, f: impl Fn(&telefono::cliente::Notizia) -> bool) -> Option<telefono::cliente::Notizia> {
    tokio::time::timeout(per, async {
        while let Some(n) = rx.recv().await {
            if f(&n) {
                return Some(n);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
}

fn opzioni(dati: &Path, porta: Option<u16>) -> Opzioni {
    Opzioni { dati: dati.to_path_buf(), relay: Relay::Nessuno, nome_mac: "Mac".into(), intervallo: Duration::from_millis(100), validita_invito: Duration::from_secs(300), coda_byte: ponte::coda::CODA_BYTE, porta }
}

#[tokio::test(flavor = "multi_thread")]
async fn cliente_si_riconnette() {
    use telefono::cliente::{Cliente, Notizia, StatoCollegamento as SC};
    let dir = tempfile::tempdir().unwrap();
    let mut cu = Guardia(Some(avvia_custode(dir.path())));
    let archivio = Arc::new(Memoria::default());
    let porta = {
        let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        s.local_addr().unwrap().port()
    };
    let mut p = Ponte::avvia(opzioni(dir.path(), Some(porta)), archivio.clone()).await.unwrap();
    let mut conferme = p.conferme().unwrap();
    let qr = p.invito().await.unwrap();
    let id = Identita::nuova();
    let compito = tokio::spawn({
        let (id, qr) = (id.clone(), qr.clone());
        async move { telefono::abbina(&id, &qr, "iPhone", |_| {}).await }
    });
    conferme.recv().await.unwrap().rispondi.send(true).unwrap();
    compito.await.unwrap().unwrap().chiudi().await;

    let (uscita, mut rx) = raccogli();
    let c = Cliente::avvia(&tokio::runtime::Handle::current(), id.clone(), qr.clone(), uscita);
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Collegamento { stato: SC::Collegato, .. })).await.is_some());
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Sessioni(_))).await.is_some());
    // Una sessione aperta e guardata.
    let cartella = dir.path().join("progetto");
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(Richiesta::Apri { cartella });
    let Some(Notizia::Sessioni(v)) = notizia(&mut rx, S, |n| matches!(n, Notizia::Sessioni(v) if !v.is_empty())).await else { panic!("nessuna sessione") };
    let sid = v[0].id;
    c.guarda(sid);
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Schermo(Some(s)) if s.id == sid)).await.is_some());
    // Il ponte si spegne e si riaccende (stesso archivio, stessa porta).
    p.ferma().await;
    assert!(notizia(&mut rx, Duration::from_secs(40), |n| matches!(n, Notizia::Collegamento { stato: SC::Riconnessione, .. })).await.is_some(), "riconnessione");
    // La porta può restare occupata un attimo dopo `ferma`: si riprova per qualche secondo.
    let mut tentativi = 0;
    let p = loop {
        match Ponte::avvia(opzioni(dir.path(), Some(porta)), archivio.clone()).await {
            Ok(p) => break p,
            Err(e) if tentativi < 50 => {
                tentativi += 1;
                eprintln!("ponte non riparte ancora: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(e) => panic!("il ponte non riparte sulla stessa porta: {e}"),
        }
    };
    assert!(notizia(&mut rx, Duration::from_secs(30), |n| matches!(n, Notizia::Collegamento { stato: SC::Collegato, .. })).await.is_some(), "ricollegato");
    // Le attese di prima non valgono più: il telefono riceve un elenco nuovo, qui vuoto.
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Attese(v) if v.is_empty())).await.is_some(), "attese azzerate");
    // Lo schermo guardato torna da solo.
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Schermo(Some(s)) if s.id == sid)).await.is_some(), "schermo riaperto");
    // Un tasto arriva alla sessione: `cat` lo ripete sullo schermo.
    c.manda(Richiesta::Incolla { id: sid, testo: "eco-di-prova".into() });
    c.tasto(sid, telefono::tasti::Tasto::Invio);
    assert!(
        notizia(&mut rx, S, |n| matches!(n, Notizia::Schermo(Some(s)) if s.linee.iter().any(|l| l.testo.contains("eco-di-prova")))).await.is_some(),
        "scrittura nel terminale"
    );
    c.ferma().await;
    p.ferma().await;
    if let Some(x) = cu.0.take() {
        tokio::task::spawn_blocking(move || x.ferma()).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cliente_revocato() {
    use telefono::cliente::{Cliente, Notizia, StatoCollegamento as SC};
    let mut b = banco().await;
    let (id, qr, r) = b.abbina("iPhone", true).await;
    r.unwrap().chiudi().await;
    let (uscita, mut rx) = raccogli();
    let c = Cliente::avvia(&tokio::runtime::Handle::current(), id.clone(), qr, uscita);
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Collegamento { stato: SC::Collegato, .. })).await.is_some());
    b.ponte.revoca(&id.chiave_pubblica()).unwrap();
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Collegamento { stato: SC::Revocato, .. })).await.is_some(), "revocato");
    // Nessun altro tentativo.
    assert!(notizia(&mut rx, Duration::from_secs(5), |n| matches!(n, Notizia::Collegamento { .. })).await.is_none());
    c.ferma().await;
    b.chiudi().await;
}
