//! Prove del ponte: custode vero in una cartella temporanea, archivio in memoria, relay spento.
// Il custode e il ponte parlano su socket Unix: queste prove girano su macOS e Linux.
#![cfg(unix)]

use custode::{Comando, Config, Custode};
use ponte::archivio::{Archivio, Dispositivo, Memoria, RegistroPush};
use ponte::postino::{Credenziali, Destinazione, ErrorePush, Futuro, Invio, Piattaforma};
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
    fn registra_push(&self, chiave: &str, p: Option<RegistroPush>) -> Result<bool, String> {
        self.ok()?;
        self.dentro.registra_push(chiave, p)
    }
    fn dimentica_push(&self, chiave: &str, token: &str) -> Result<bool, String> {
        self.ok()?;
        self.dentro.dimentica_push(chiave, token)
    }
    fn visto(&self, chiave: &str, quando: u64, diretto: Option<bool>) -> Result<bool, String> {
        self.ok()?;
        self.dentro.visto(chiave, quando, diretto)
    }
    fn credenziali_push(&self) -> Result<Option<Vec<u8>>, String> {
        self.ok()?;
        self.dentro.credenziali_push()
    }
    fn salva_credenziali_push(&self, dati: &[u8]) -> Result<(), String> {
        self.ok()?;
        self.dentro.salva_credenziali_push(dati)
    }
}

/// Un postino finto: raccoglie le notifiche; con `scaduto` risponde «token scaduto».
#[derive(Default)]
struct Finto {
    mandate: std::sync::Mutex<Vec<(Destinazione, String, String)>>,
    scaduto: std::sync::atomic::AtomicBool,
    credenziali: std::sync::Mutex<Credenziali>,
}

impl Invio for Finto {
    fn manda<'a>(&'a self, d: &'a Destinazione, blob: &'a str, collasso: &'a str) -> Futuro<'a> {
        Box::pin(async move {
            if self.scaduto.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(ErrorePush::TokenScaduto);
            }
            self.mandate.lock().unwrap().push((d.clone(), blob.to_string(), collasso.to_string()));
            Ok(())
        })
    }
    fn imposta(&self, c: Credenziali) {
        *self.credenziali.lock().unwrap() = c;
    }
    fn stato(&self) -> (bool, bool) {
        let c = self.credenziali.lock().unwrap();
        (c.apns.is_some(), c.fcm.is_some())
    }
}

fn avvia_custode(dati: &Path) -> Custode {
    // La sessione scrive id e segreto: servono per aprire un permesso come farebbe l'hook.
    let comando = format!("echo \"$REGIA_SESSIONE $REGIA_SEGRETO\" >> '{}'; echo pronto; exec cat", dati.join("segreti").display());
    Custode::avvia(Config {
        dati: dati.to_path_buf(),
        comando: Comando::Shell(comando),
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
    postino: Arc<Finto>,
}

async fn banco_con(validita: Duration) -> Banco {
    banco_pieno(validita, ponte::coda::CODA_BYTE).await
}

async fn banco_pieno(validita: Duration, coda_byte: usize) -> Banco {
    banco_tutto(validita, coda_byte, Duration::from_secs(20)).await
}

async fn banco_tutto(validita: Duration, coda_byte: usize, ritardo_notifiche: Duration) -> Banco {
    let dir = tempfile::tempdir().unwrap();
    let dati = dir.path().to_path_buf();
    let custode = Guardia(Some(avvia_custode(&dati)));
    let archivio = Arc::new(Guastabile::default());
    let postino = Arc::new(Finto::default());
    let mut ponte = Ponte::avvia(
        Opzioni {
            dati: dati.clone(),
            relay: Relay::Nessuno,
            nome_mac: "Mac di prova".into(),
            intervallo: Duration::from_millis(100),
            validita_invito: validita,
            coda_byte,
            porta: None,
            ritardo_notifiche,
            invio: postino.clone(),
        },
        archivio.clone(),
    )
    .await
    .expect("avvio del ponte");
    let conferme = ponte.conferme().expect("conferme");
    let avvisi = ponte.avvisi().expect("avvisi");
    Banco { _dir: dir, dati, custode, ponte, archivio, conferme, avvisi, postino }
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

/// Il custode sa da quale telefono arriva ogni azione: il ponte lo dice prima di ogni richiesta,
/// e un telefono non può dirlo per un altro.
#[tokio::test(flavor = "multi_thread")]
async fn azioni_del_telefono_nel_custode() {
    let mut b = banco().await;
    let (id, _, r) = b.abbina("iPhone di Ada", true).await;
    let mut c = r.unwrap();
    // Il telefono prova a spacciarsi per un altro: il filtro lo ferma.
    c.manda(&Richiesta::Provenienza { chiave: "altro".into(), nome: "altro".into() }).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun rifiuto") };
    assert!(messaggio.contains("Dal telefono non si può"), "{messaggio}");
    let cartella = b.dati.join("progetto");
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::Aperta { .. })).await else { panic!("nessuna sessione aperta") };
    c.manda(&Richiesta::Incolla { id: info.id, testo: "ciao".into(), prompt: None }).await.unwrap();
    let file = b.dati.join("telefono-azioni.json");
    let fine = std::time::Instant::now() + S;
    let azioni = loop {
        let lette: std::collections::HashMap<String, Vec<protocollo::AzioneDispositivo>> =
            std::fs::read(&file).ok().and_then(|x| serde_json::from_slice(&x).ok()).unwrap_or_default();
        if lette.get(&id.chiave_pubblica()).is_some_and(|v| v.len() >= 2) || std::time::Instant::now() > fine {
            break lette;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(azioni.keys().collect::<Vec<_>>(), vec![&id.chiave_pubblica()], "solo il telefono vero");
    let testi: Vec<&str> = azioni[&id.chiave_pubblica()].iter().map(|a| a.testo.as_str()).collect();
    assert_eq!(testi, vec!["ha scritto 4 caratteri in progetto", "ha aperto una sessione in progetto"]);
    b.chiudi().await;
}

/// L'ultimo collegamento resta nel portachiavi: un ponte riavviato lo mostra ancora.
#[tokio::test(flavor = "multi_thread")]
async fn ultimo_collegamento_ricordato() {
    let mut b = banco().await;
    let (id, _, r) = b.abbina("iPhone", true).await;
    let c = r.unwrap();
    let fine = std::time::Instant::now() + S;
    while b.archivio.dispositivi().first().and_then(|d| d.ultimo).is_none() {
        assert!(std::time::Instant::now() < fine, "ultimo collegamento mai salvato");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(c);
    let salvato = b.archivio.dispositivi()[0].ultimo.unwrap();
    // Un ponte nuovo sullo stesso portachiavi, senza nessun telefono collegato in questa accensione.
    b.ponte.ferma().await;
    let altro = Ponte::avvia(
        Opzioni {
            dati: b.dati.clone(),
            relay: Relay::Nessuno,
            nome_mac: "Mac di prova".into(),
            intervallo: Duration::from_millis(100),
            validita_invito: Duration::from_secs(300),
            coda_byte: ponte::coda::CODA_BYTE,
            porta: None,
            ritardo_notifiche: Duration::from_secs(20),
            invio: b.postino.clone(),
        },
        b.archivio.clone(),
    )
    .await
    .unwrap();
    let d = altro.dispositivi();
    assert_eq!((d[0].chiave.as_str(), d[0].ultimo, d[0].collegato), (id.chiave_pubblica().as_str(), Some(salvato), false));
    b.ponte = altro;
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
async fn troppe_richieste_rifiutate_senza_chiudere() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("inondatore", true).await;
    let mut c = r.unwrap();
    // Molte più richieste di quante ne passino in una raffica: `Schermo { id: 0 }` resta nel ponte.
    for _ in 0..(ponte::freno::CAPIENZA * 3) {
        c.manda(&Richiesta::Schermo { id: 0 }).await.unwrap();
    }
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("troppe richieste dal telefono"), "{messaggio}");
    // Il collegamento resta aperto: dopo una pausa le richieste passano di nuovo.
    tokio::time::sleep(Duration::from_secs(1)).await;
    c.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.is_some(), "ancora collegato");
    assert!(c.motivo_chiusura().is_none(), "{:?}", c.motivo_chiusura());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn freno_unico_per_telefono() {
    let mut b = banco().await;
    let (id, qr, r) = b.abbina("doppio", true).await;
    let mut primo = r.unwrap();
    // Lo stesso telefono con una seconda connessione: non ha un secchio nuovo.
    let mut secondo = telefono::collega(&id, &qr).await.expect("seconda connessione");
    let meta = ponte::freno::CAPIENZA / 2 + 10;
    for _ in 0..meta {
        primo.manda(&Richiesta::Schermo { id: 0 }).await.unwrap();
        secondo.manda(&Richiesta::Schermo { id: 0 }).await.unwrap();
    }
    let errore = |e: &Evento| matches!(e, Evento::Errore { messaggio } if messaggio.contains("troppe richieste dal telefono"));
    // L'avviso arriva a una sola delle due connessioni: al più uno al secondo per telefono.
    let avvisato = tokio::select! {
        a = aspetta(&mut primo, errore) => a.is_some(),
        a = aspetta(&mut secondo, errore) => a.is_some(),
    };
    assert!(avvisato, "insieme superano il limite del telefono");
    // Un altro telefono non ne risente.
    let (_, _, r) = b.abbina("altro", true).await;
    let mut altro = r.unwrap();
    altro.manda(&Richiesta::Elenco).await.unwrap();
    assert!(aspetta(&mut altro, |e| matches!(e, Evento::Sessioni { .. })).await.is_some());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nome_del_telefono_ripulito() {
    let mut b = banco().await;
    let qr = b.ponte.invito().await.unwrap();
    let id = Identita::nuova();
    let (id2, qr2) = (id.clone(), qr.clone());
    let compito = tokio::spawn(async move { telefono::abbina(&id2, &qr2, "iPhone\u{202E} di\u{200B} Anna\n", |_| {}).await });
    let d = tokio::time::timeout(S, b.conferme.recv()).await.unwrap().unwrap();
    // Sul Mac il nome arriva senza caratteri invisibili, né per la conferma né nell'elenco.
    assert_eq!(d.nome, "iPhone di Anna");
    d.rispondi.send(true).unwrap();
    tokio::time::timeout(S, compito).await.unwrap().unwrap().expect("abbinato");
    let elenco = b.archivio.dispositivi();
    assert_eq!((elenco.len(), elenco[0].nome.as_str()), (1, "iPhone di Anna"));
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
    let tasti = |id| Richiesta::Incolla { id, testo: "ciao\n".into(), prompt: None };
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
    let mut s = protocollo::comandi::collega(dati).unwrap();
    let riga = |r: &Richiesta| serde_json::to_string(r).unwrap() + "\n";
    s.write_all(riga(&Richiesta::Dimensione { id, cols: 400, righe: 150 }).as_bytes()).unwrap();
    let fino = std::time::Instant::now() + per;
    let mut n = 0u64;
    while std::time::Instant::now() < fino {
        n += 1;
        let testo = format!("{n} {}\n", "rumore ".repeat(50));
        if s.write_all(riga(&Richiesta::Incolla { id, testo, prompt: None }).as_bytes()).is_err() {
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
        Opzioni { dati: dir.path().to_path_buf(), relay: Relay::Nessuno, nome_mac: "Mac".into(), intervallo: Duration::from_millis(100), validita_invito: Duration::from_secs(300), coda_byte: ponte::coda::CODA_BYTE, porta: None, ritardo_notifiche: Duration::from_secs(20), invio: Arc::new(Finto::default()) },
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
        use tokio::io::AsyncWriteExt;
        let mut s = tokio::net::UnixStream::connect(dati.join("custode.sock")).await.unwrap();
        s.write_all(protocollo::comandi::saluto(dati).unwrap().as_bytes()).await.unwrap();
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
    Opzioni { dati: dati.to_path_buf(), relay: Relay::Nessuno, nome_mac: "Mac".into(), intervallo: Duration::from_millis(100), validita_invito: Duration::from_secs(300), coda_byte: ponte::coda::CODA_BYTE, porta, ritardo_notifiche: Duration::from_secs(20), invio: Arc::new(Finto::default()) }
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
    // Notifiche registrate e una sessione (inesistente: il custode lo dice) tenuta ferma.
    c.notifiche(Richiesta::RegistraNotifiche { piattaforma: "fcm".into(), token: "tok-1".into(), chiave: "11".repeat(32).into() });
    c.tieni_ferma(999_999, true);
    assert!(notizia(&mut rx, S, |n| matches!(n, Notizia::Avviso(a) if a.contains("999999"))).await.is_some(), "ferma mandata");
    let tel = id.chiave_pubblica();
    for _ in 0..100 {
        if archivio.dispositivi().iter().any(|d| d.push.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(archivio.registra_push(&tel, None).unwrap(), "notifiche registrate");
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
    // Lo schermo guardato torna da solo (la sessione è la stessa); la ferma di una sessione che
    // il Mac non ha più non si rimanda (con un custode riavviato potrebbe essere un'altra).
    let (mut schermo, mut ferma) = (false, false);
    let fine = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let Ok(Some(n)) = tokio::time::timeout_at(fine, rx.recv()).await else { break };
        match n {
            Notizia::Schermo(Some(s)) if s.id == sid => schermo = true,
            Notizia::Avviso(a) if a.contains("999999") => ferma = true,
            _ => {}
        }
    }
    assert!(schermo, "schermo riaperto");
    assert!(!ferma, "ferma di una sessione sconosciuta non rimandata");
    // Le notifiche si rimandano da sole a ogni collegamento.
    for _ in 0..200 {
        if archivio.dispositivi().iter().any(|d| d.push.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(archivio.dispositivi()[0].push.as_ref().map(|p| p.token.as_str()), Some("tok-1"), "notifiche rimandate");
    // Un tasto arriva alla sessione: `cat` lo ripete sullo schermo.
    c.manda(Richiesta::Incolla { id: sid, testo: "eco-di-prova".into(), prompt: None });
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

// ---- Notifiche push ----

/// Apre un permesso come l'hook di Claude: il canale resta aperto finché la decisione non arriva.
async fn apri_permesso(dati: &Path, id: u64, comando: &str) -> tokio::net::UnixStream {
    use tokio::io::AsyncWriteExt;
    let mut segreto = None;
    for _ in 0..100 {
        if let Ok(t) = std::fs::read_to_string(dati.join("segreti")) {
            segreto = t.lines().filter_map(|l| l.split_once(' ')).find(|(i, _)| *i == id.to_string()).map(|(_, s)| s.to_string());
        }
        if segreto.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let evento = serde_json::json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": { "command": comando } });
    let r = Richiesta::Attendi { id, segreto: segreto.expect("segreto della sessione"), evento };
    let mut s = tokio::net::UnixStream::connect(dati.join("segnali.sock")).await.unwrap();
    s.write_all(format!("{}\n", serde_json::to_string(&r).unwrap()).as_bytes()).await.unwrap();
    s
}

/// Abbina, apre una sessione e registra le notifiche. Restituisce canale, id della sessione e chiave.
async fn con_notifiche(b: &mut Banco) -> (Canale, u64, [u8; 32], Identita) {
    let (id, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let cartella = b.dati.join("progetto");
    std::fs::create_dir_all(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::Aperta { .. })).await else { panic!("nessuna sessione") };
    let chiave = protocollo::notifica::nuova_chiave();
    c.manda(&Richiesta::RegistraNotifiche { piattaforma: "apns".into(), token: "a1b2c3".into(), chiave: hex::encode(chiave).into() }).await.unwrap();
    for _ in 0..100 {
        if b.archivio.dispositivi().iter().any(|d| d.push.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let p = b.archivio.dispositivi()[0].push.clone().expect("notifiche registrate");
    assert_eq!((p.piattaforma, p.token.as_str()), (Piattaforma::Apns, "a1b2c3"));
    (c, info.id, chiave, id)
}

/// Aspetta che il ponte veda il telefono scollegato.
async fn scollegato(b: &Banco) {
    for _ in 0..300 {
        if b.ponte.dispositivi().iter().all(|d| !d.collegato) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("il telefono risulta ancora collegato");
}

async fn notifiche(b: &Banco, quante: usize) -> Vec<(Destinazione, String, String)> {
    for _ in 0..300 {
        if b.postino.mandate.lock().unwrap().len() >= quante {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    b.postino.mandate.lock().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn registra_e_notifica_solo_se_scollegato() {
    let mut b = banco_tutto(Duration::from_secs(300), ponte::coda::CODA_BYTE, Duration::from_millis(800)).await;
    let (c, id, chiave, _) = con_notifiche(&mut b).await;
    // App aperta e collegata: niente push (il banner lo mostra l'app).
    let _hook = apri_permesso(&b.dati, id, "ls -la").await;
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert!(b.postino.mandate.lock().unwrap().is_empty(), "nessuna push a un telefono collegato");
    c.chiudi().await;
    scollegato(&b).await;
    // Il permesso aperto mentre era collegato gli arriva adesso che non guarda più l'app.
    let v = notifiche(&b, 1).await;
    let primo = protocollo::notifica::decifra(&chiave, &v[0].1).unwrap();
    assert_eq!(primo.dettaglio, "ls -la");
    let _hook2 = apri_permesso(&b.dati, id, "touch prova.txt").await;
    let v = notifiche(&b, 2).await;
    assert_eq!(v.len(), 2, "{v:?}");
    let (dest, blob, collasso) = &v[1];
    assert_eq!((dest.piattaforma, dest.token.as_str()), (Piattaforma::Apns, "a1b2c3"));
    // Ad Apple e Google arriva un valore opaco: né tipo né numero dell'attesa.
    assert_eq!(collasso.len(), 32, "{collasso}");
    assert!(collasso.bytes().all(|b| b.is_ascii_hexdigit()), "{collasso}");
    assert_ne!(collasso, &v[0].2, "attese diverse, raggruppamenti diversi");
    assert!(!blob.contains("touch"));
    let cont = protocollo::notifica::decifra(&chiave, blob).unwrap();
    assert_eq!((cont.dettaglio.as_str(), cont.strumento.as_str(), cont.sessione, cont.consentibile), ("touch prova.txt", "Bash", id, true));
    // Una volta sola per telefono.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(b.postino.mandate.lock().unwrap().len(), 2);
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn registrazione_mai_al_custode() {
    let mut b = banco().await;
    let (mut c, _, _, _) = con_notifiche(&mut b).await;
    // Il custode risponderebbe «solo dal telefono»: non deve mai vederla.
    c.manda(&Richiesta::Elenco).await.unwrap();
    let e = aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. } | Evento::Errore { .. })).await;
    assert!(matches!(e, Some(Evento::Sessioni { .. })), "{e:?}");
    // Un token che finirebbe nell'indirizzo di APNs con una «/»: rifiutato dal ponte.
    c.manda(&Richiesta::RegistraNotifiche { piattaforma: "apns".into(), token: "../x".into(), chiave: "00".repeat(32).into() }).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("token"), "{messaggio}");
    c.manda(&Richiesta::RegistraNotifiche { piattaforma: "apns".into(), token: "ok".into(), chiave: "zz".into() }).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("chiave"), "{messaggio}");
    // Quella buona resta.
    assert_eq!(b.archivio.dispositivi()[0].push.as_ref().unwrap().token, "a1b2c3");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn token_scaduto_dimenticato() {
    let mut b = banco_tutto(Duration::from_secs(300), ponte::coda::CODA_BYTE, Duration::from_millis(300)).await;
    let (c, id, _, _) = con_notifiche(&mut b).await;
    c.chiudi().await;
    scollegato(&b).await;
    b.postino.scaduto.store(true, std::sync::atomic::Ordering::SeqCst);
    let _hook = apri_permesso(&b.dati, id, "ls").await;
    for _ in 0..200 {
        if b.archivio.dispositivi()[0].push.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(b.archivio.dispositivi()[0].push.is_none(), "token scaduto dimenticato");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn revoca_dimentica_le_notifiche() {
    let mut b = banco_tutto(Duration::from_secs(300), ponte::coda::CODA_BYTE, Duration::from_millis(300)).await;
    let (c, id, _, tel) = con_notifiche(&mut b).await;
    b.ponte.revoca(&tel.chiave_pubblica()).unwrap();
    drop(c);
    scollegato(&b).await;
    let _hook = apri_permesso(&b.dati, id, "ls").await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(b.postino.mandate.lock().unwrap().is_empty());
    assert!(b.archivio.dispositivi().is_empty());
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn credenziali_dal_custode_nel_portachiavi() {
    let b = banco().await;
    assert_eq!(b.ponte.stato_push(), (false, false, None));
    let e = b.ponte.credenziali(None, Some("non json".into())).unwrap_err();
    assert!(e.contains("FCM"), "{e}");
    assert!(b.archivio.credenziali_push().unwrap().is_none());
    use base64::Engine as _;
    let doc = ring::signature::EcdsaKeyPair::generate_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, &ring::rand::SystemRandom::new()).unwrap();
    let p8 = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", base64::engine::general_purpose::STANDARD.encode(doc.as_ref()));
    let apns = protocollo::CredenzialiApns { team: "J9B2J29CRS".into(), chiave_id: "K1".into(), p8, sviluppo: true };
    b.ponte.credenziali(Some(apns), None).unwrap();
    assert_eq!(b.ponte.stato_push(), (true, false, None));
    let salvate: Credenziali = serde_json::from_slice(&b.archivio.credenziali_push().unwrap().unwrap()).unwrap();
    assert_eq!(salvate.apns.unwrap().chiave_id, "K1");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn credenziali_illeggibili_non_si_cancellano_in_silenzio() {
    let b = banco().await;
    b.archivio.salva_credenziali_push(b"{rotto").unwrap();
    use base64::Engine as _;
    let doc = ring::signature::EcdsaKeyPair::generate_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, &ring::rand::SystemRandom::new()).unwrap();
    let p8 = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", base64::engine::general_purpose::STANDARD.encode(doc.as_ref()));
    let apns = protocollo::CredenzialiApns { team: "T".into(), chiave_id: "K1".into(), p8, sviluppo: true };
    // Solo APNs: l'FCM salvato (illeggibile) andrebbe perso senza che l'utente lo sappia.
    let e = b.ponte.credenziali(Some(apns.clone()), None).unwrap_err();
    assert!(e.contains("illeggibili"), "{e}");
    assert_eq!(b.archivio.credenziali_push().unwrap().as_deref(), Some(&b"{rotto"[..]), "niente cancellato");
    // Tutte e due insieme: si riparte da capo.
    let pem = include_str!("chiave_rsa_di_prova.pem");
    let fcm = serde_json::json!({ "project_id": "p", "client_email": "e", "private_key": pem }).to_string();
    b.ponte.credenziali(Some(apns), Some(fcm)).unwrap();
    assert_eq!(b.ponte.stato_push().0, true);
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn prova_notifica_a_tutti() {
    let mut b = banco().await;
    let (_c, _, chiave, _) = con_notifiche(&mut b).await;
    b.ponte.prova_notifica();
    let v = notifiche(&b, 1).await;
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].2.len(), 32, "raggruppamento opaco anche per la prova");
    assert_eq!(protocollo::notifica::decifra(&chiave, &v[0].1).unwrap().tipo, protocollo::notifica::TipoNotifica::Prova);
    b.chiudi().await;
}

/// Un server HTTP minimo su 127.0.0.1: risponde a ogni GET con `corpo` e il percorso chiesto.
async fn server_locale(corpo: &'static str) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let porta = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let mut b = vec![0u8; 4096];
                let n = s.read(&mut b).await.unwrap_or(0);
                let testa = String::from_utf8_lossy(&b[..n]).into_owned();
                let percorso = testa.split(' ').nth(1).unwrap_or("").to_string();
                let host = testa.lines().find_map(|l| l.strip_prefix("host: ").or_else(|| l.strip_prefix("Host: "))).unwrap_or("").to_string();
                let c = format!("{corpo} percorso={percorso} host={host}");
                let r = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{c}", c.len());
                let _ = s.write_all(r.as_bytes()).await;
            });
        }
    });
    porta
}

async fn segreto_di(dati: &Path, id: u64) -> String {
    for _ in 0..100 {
        if let Ok(t) = std::fs::read_to_string(dati.join("segreti"))
            && let Some(s) = t.lines().filter_map(|l| l.split_once(' ')).find(|(i, _)| *i == id.to_string()).map(|(_, s)| s.to_string())
        {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("segreto della sessione {id}");
}

#[tokio::test(flavor = "multi_thread")]
async fn mockup_dal_telefono_solo_varianti_approvate() {
    use protocollo::telefono::ChiestaMockup;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let id = apri_sessione(&mut c, &b.dati, "web").await;
    let porta = server_locale("Variante A").await;
    let altra = server_locale("SEGRETO").await;
    // La sessione mostra un mockup (come `regia mcp`): la chiamata resta aperta fino alla risposta.
    let segreto = segreto_di(&b.dati, id).await;
    let varianti = vec![protocollo::Variante { nome: "A".into(), url: format!("http://localhost:{porta}/") }];
    let r = Richiesta::Mockup { id, segreto, varianti, domanda: "Quale?".into() };
    let mut hook = tokio::net::UnixStream::connect(b.dati.join("segnali.sock")).await.unwrap();
    hook.write_all(format!("{}\n", serde_json::to_string(&r).unwrap()).as_bytes()).await.unwrap();
    let Some(Evento::MockupAperto { info }) = aspetta(&mut c, |e| matches!(e, Evento::MockupAperto { .. })).await else { panic!("mockup non arrivato") };
    let conn = c.connessione();
    let chiedi = |variante: u32, percorso: &str| ChiestaMockup { mockup: info.mockup, variante, percorso: percorso.into() };
    let (t, _) = telefono::mockup::chiedi(&conn, &chiedi(0, "")).await.unwrap();
    assert_eq!((t.stato, t.posizione.as_deref()), (302, Some("/")));
    let (t, corpo) = telefono::mockup::chiedi(&conn, &chiedi(0, "/pagina?x=1")).await.unwrap();
    let corpo = String::from_utf8(corpo).unwrap();
    assert_eq!(t.stato, 200, "{corpo}");
    assert!(corpo.contains("Variante A") && corpo.contains("percorso=/pagina?x=1"), "{corpo}");
    assert!(corpo.contains(&format!("host=localhost:{porta}")), "Host originale: {corpo}");
    // Fuori dalla variante: altri percorsi, altre varianti, altri mockup, altre porte.
    assert_eq!(telefono::mockup::chiedi(&conn, &chiedi(0, "/../x")).await.unwrap().0.stato, 403);
    assert_eq!(telefono::mockup::chiedi(&conn, &chiedi(0, &format!("//127.0.0.1:{altra}/"))).await.unwrap().0.stato, 403);
    assert_eq!(telefono::mockup::chiedi(&conn, &chiedi(1, "/")).await.unwrap().0.stato, 404);
    let estraneo = ChiestaMockup { mockup: info.mockup + 100, variante: 0, percorso: "/".into() };
    assert_eq!(telefono::mockup::chiedi(&conn, &estraneo).await.unwrap().0.stato, 404);
    // Attraverso il server del telefono, come la vista web: biscotto, poi la pagina.
    let slot: telefono::mockup::Slot = Arc::new(std::sync::Mutex::new(Some(conn.clone())));
    let srv = telefono::mockup::ServerMockup::avvia(slot, info.mockup, 0).await.unwrap();
    let http = |richiesta: String| async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", srv_porta(&richiesta))).await.unwrap();
        s.write_all(richiesta.split_once('|').unwrap().1.as_bytes()).await.unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).await.unwrap();
        r
    };
    fn srv_porta(r: &str) -> u16 {
        r.split_once('|').unwrap().0.parse().unwrap()
    }
    let r = http(format!("{}|GET /__jc/{} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", srv.porta, srv.gettone)).await;
    assert!(r.starts_with("HTTP/1.1 302") && r.contains("Location: /\r\n") && r.contains(&format!("Set-Cookie: jc={}", srv.gettone)), "{r}");
    let r = http(format!("{}|GET /a.css HTTP/1.1\r\nCookie: jc={}\r\n\r\n", srv.porta, srv.gettone)).await;
    assert!(r.starts_with("HTTP/1.1 200") && r.contains("percorso=/a.css"), "{r}");
    let r = http(format!("{}|GET /a.css HTTP/1.1\r\n\r\n", srv.porta)).await;
    assert!(r.starts_with("HTTP/1.1 403"), "senza biscotto: {r}");
    // La risposta dal telefono arriva alla sessione; poi il mockup è chiuso e non serve più pagine.
    c.manda(&Richiesta::RispondiMockup { mockup: info.mockup, esito: protocollo::EsitoMockup::Approvato { variante: "A".into() }, foto: None }).await.unwrap();
    let mut riga = String::new();
    let mut l = tokio::io::BufReader::new(&mut hook);
    tokio::time::timeout(S, tokio::io::AsyncBufReadExt::read_line(&mut l, &mut riga)).await.unwrap().unwrap();
    assert!(riga.contains("approvato"), "{riga}");
    assert!(aspetta(&mut c, |e| matches!(e, Evento::MockupChiuso { .. })).await.is_some());
    assert_eq!(telefono::mockup::chiedi(&conn, &chiedi(0, "/")).await.unwrap().0.stato, 404);
    drop(srv);
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn conversazione_del_telefono_paginata_e_aggiornata_senza_riempire_il_diario() {
    let mut b = banco().await;
    let mut c = b.abbina("iPhone", true).await.2.unwrap();
    let cartella = b.dati.join("orto");
    std::fs::create_dir(&cartella).unwrap();
    c.manda(&Richiesta::Apri { cartella }).await.unwrap();
    let Some(Evento::Aperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::Aperta { .. })).await else { panic!() };
    let id = info.id;
    let dir = b.dati.join("conversazioni/orto");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{}.jsonl", info.uuid));
    let righe = |n: u32| (1..=n).map(|i| serde_json::json!({"type":"user","message":{"content":i.to_string()}}).to_string() + "\n").collect::<String>();
    std::fs::write(&file, righe(43)).unwrap();
    let pagina = |e: &Evento| matches!(e, Evento::Conversazione { id: i, .. } if *i == id);
    c.manda(&Richiesta::Conversazione { id, prima: None, versione: None }).await.unwrap();
    let Some(Evento::Conversazione { precedente: Some(prima), versione, messaggi, .. }) = aspetta(&mut c, pagina).await else { panic!() };
    assert_eq!(messaggi.first().unwrap().testo, "4");
    assert_eq!(messaggi.last().unwrap().testo, "43");
    c.manda(&Richiesta::Conversazione { id, prima: Some(prima), versione: None }).await.unwrap();
    let Some(Evento::Conversazione { messaggi, precedente: None, .. }) = aspetta(&mut c, pagina).await else { panic!() };
    assert_eq!(messaggi.iter().map(|m| m.testo.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    std::fs::write(&file, righe(44)).unwrap();
    let aggiornamento = Richiesta::Conversazione { id, prima: None, versione: Some(versione) };
    c.manda(&aggiornamento).await.unwrap();
    let e = aspetta(&mut c, pagina).await.unwrap();
    assert!(matches!(&e, Evento::Conversazione { messaggi, .. } if messaggi.last().unwrap().testo == "44"));
    b.chiudi().await;
    assert!(protocollo::diario::frequente_richiesta(&aggiornamento));
    assert!(protocollo::diario::frequente_evento(&e));
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_e_rapporti_in_sola_lettura() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    let mut c = r.unwrap();
    let id = apri_sessione(&mut c, &b.dati, "alfa").await;
    // Passano il filtro e il custode risponde: UltimeRisposte solo per il coordinatore, i rapporti solo
    // per revisioni pronte.
    c.manda(&Richiesta::UltimeRisposte { id }).await.unwrap();
    let Some(Evento::Risposte { errore: Some(e), voci, .. }) = aspetta(&mut c, |e| matches!(e, Evento::Risposte { .. })).await else { panic!("nessuna risposta") };
    assert!(voci.is_empty() && e.contains("coordinatore"), "{e}");
    c.manda(&Richiesta::Rapporto { revisione: 42 }).await.unwrap();
    let Some(Evento::Errore { messaggio }) = aspetta(&mut c, |e| matches!(e, Evento::Errore { .. })).await else { panic!("nessun errore") };
    assert!(messaggio.contains("sconosciuta"), "{messaggio}");
    b.chiudi().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn benvenuto_con_il_relay() {
    let mut b = banco().await;
    let (_, _, r) = b.abbina("iPhone", true).await;
    // Senza relay (prove): il benvenuto dice «nessuno», e il telefono non cambia niente.
    assert_eq!(r.unwrap().indirizzo, Some((None, false)));
    b.chiudi().await;
}
