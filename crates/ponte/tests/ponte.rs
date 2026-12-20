//! Prove del ponte: custode vero in una cartella temporanea, archivio in memoria, relay spento.

use custode::{Comando, Config, Custode};
use ponte::archivio::{Archivio, Memoria};
use ponte::ponte::{DaConfermare, Opzioni, Ponte, Relay};
use protocollo::telefono::InvitoQr;
use protocollo::{Evento, Richiesta};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use telefono::{Canale, Identita};
use tokio::sync::mpsc::Receiver;

const S: Duration = Duration::from_secs(10);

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
    custode: Option<Custode>,
    ponte: Ponte,
    archivio: Arc<Memoria>,
    conferme: Receiver<DaConfermare>,
}

async fn banco_con(validita: Duration) -> Banco {
    let dir = tempfile::tempdir().unwrap();
    let dati = dir.path().to_path_buf();
    let custode = Some(avvia_custode(&dati));
    let archivio = Arc::new(Memoria::default());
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
    b.ponte.ferma().await;
    b.custode.take().unwrap().ferma();
    let _ = &b.dati;
}
