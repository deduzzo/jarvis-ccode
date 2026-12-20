//! Prove del ponte: custode vero in una cartella temporanea, archivio in memoria, relay spento.

use custode::{Comando, Config, Custode};
use ponte::archivio::{Archivio, Dispositivo, Memoria};
use ponte::ponte::{DaConfermare, Opzioni, Ponte, Relay};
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
}

async fn banco_con(validita: Duration) -> Banco {
    let dir = tempfile::tempdir().unwrap();
    let dati = dir.path().to_path_buf();
    let custode = Guardia(Some(avvia_custode(&dati)));
    let archivio = Arc::new(Guastabile::default());
    let mut ponte = Ponte::avvia(
        Opzioni { dati: dati.clone(), relay: Relay::Nessuno, nome_mac: "Mac di prova".into(), intervallo: Duration::from_millis(100), validita_invito: validita },
        archivio.clone(),
    )
    .await
    .expect("avvio del ponte");
    let conferme = ponte.conferme().expect("conferme");
    Banco { _dir: dir, dati, custode, ponte, archivio, conferme }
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
