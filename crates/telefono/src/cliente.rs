//! Il collegamento dell'app al Mac: si collega, tiene lo stato, e se il collegamento cade riprova
//! da solo con attese crescenti. Revocato: smette e lo dice.

use crate::stato::{Attesa, CoordinatoreApp, ProfiliApp, ProgettoApp, SchermoApp, SessioneApp, StatoApp};
use crate::tasti::{Tasto, byte};
use crate::{Canale, Identita, collega};
use base64::Engine as _;
use protocollo::Richiesta;
use protocollo::telefono::InvitoQr;
use std::time::Duration;
use tokio::sync::mpsc;

/// Attese fra un tentativo e il successivo; poi resta l'ultima.
const ATTESE: [u64; 5] = [1, 2, 4, 8, 15];
/// Ogni quanto si guarda se il percorso è passato da relay a diretto (o il contrario).
const CONTROLLO_PERCORSO: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatoCollegamento {
    /// Primo tentativo.
    Collegamento,
    Collegato,
    /// Il collegamento è caduto: si riprova.
    Riconnessione,
    /// Il Mac non riconosce più il telefono: niente più tentativi.
    Revocato,
}

/// Quello che il collegamento racconta all'interfaccia.
#[derive(Clone, Debug, PartialEq)]
pub enum Notizia {
    Collegamento { stato: StatoCollegamento, diretto: Option<bool>, messaggio: String },
    Sessioni(Vec<SessioneApp>),
    Attese(Vec<Attesa>),
    Schermo(Option<SchermoApp>),
    Avviso(String),
    Progetti(Vec<ProgettoApp>),
    Profili(ProfiliApp),
    Coordinatore(CoordinatoreApp),
}

enum Comando {
    Manda(Richiesta),
    Guarda(u64),
    Smetti,
    Tasto(u64, Tasto),
    /// Tiene ferma (o libera) una sessione; si rimanda dopo ogni ricollegamento.
    TieniFerma(u64, bool),
    /// La registrazione delle notifiche; si rimanda a ogni collegamento.
    Notifiche(Richiesta),
    Ferma,
}

pub struct Cliente {
    tx: mpsc::UnboundedSender<Comando>,
    compito: tokio::task::JoinHandle<()>,
}

/// Il rifiuto del Mac vuol dire «non sei più abbinato»?
fn revocato(motivo: &str) -> bool {
    motivo.contains("non abbinato") || motivo.contains("revocato")
}

impl Cliente {
    /// Parte subito, sul runtime `rt`. `uscita` riceve le notizie, da un filo del runtime.
    pub fn avvia(rt: &tokio::runtime::Handle, id: Identita, mac: InvitoQr, uscita: impl Fn(Notizia) + Send + Sync + 'static) -> Cliente {
        let (tx, rx) = mpsc::unbounded_channel();
        let compito = rt.spawn(ciclo(id, mac, rx, uscita));
        Cliente { tx, compito }
    }

    pub fn manda(&self, r: Richiesta) {
        let _ = self.tx.send(Comando::Manda(r));
    }

    /// Apre lo schermo della sessione `id` (e lo riapre dopo ogni ricollegamento).
    pub fn guarda(&self, id: u64) {
        let _ = self.tx.send(Comando::Guarda(id));
    }

    pub fn smetti(&self) {
        let _ = self.tx.send(Comando::Smetti);
    }

    pub fn tasto(&self, id: u64, t: Tasto) {
        let _ = self.tx.send(Comando::Tasto(id, t));
    }

    pub fn tieni_ferma(&self, id: u64, ferma: bool) {
        let _ = self.tx.send(Comando::TieniFerma(id, ferma));
    }

    /// Registra le notifiche (`RegistraNotifiche`): parte subito se collegato e a ogni collegamento.
    pub fn notifiche(&self, r: Richiesta) {
        let _ = self.tx.send(Comando::Notifiche(r));
    }

    /// Chiude il collegamento e aspetta che il compito finisca.
    pub async fn ferma(self) {
        let _ = self.tx.send(Comando::Ferma);
        let _ = tokio::time::timeout(Duration::from_secs(3), self.compito).await;
    }
}

async fn ciclo(id: Identita, mac: InvitoQr, mut rx: mpsc::UnboundedReceiver<Comando>, uscita: impl Fn(Notizia)) {
    let mut stato = StatoApp::default();
    let mut tentativo = 0usize;
    let mut primo = true;
    let mut messaggio = String::new();
    let mut notifiche: Option<Richiesta> = None;
    loop {
        uscita(Notizia::Collegamento {
            stato: if primo { StatoCollegamento::Collegamento } else { StatoCollegamento::Riconnessione },
            diretto: None,
            messaggio: messaggio.clone(),
        });
        let esito = tokio::select! {
            r = collega(&id, &mac) => r,
            c = rx.recv() => match c {
                None | Some(Comando::Ferma) => return,
                Some(c) => {
                    // Fuori linea: si ricordano quale schermo aprire, le ferme e le notifiche.
                    fuori_linea(&mut stato, &mut notifiche, c, &uscita);
                    continue;
                }
            },
        };
        primo = false;
        let mut canale = match esito {
            Ok(c) => c,
            Err(e) if revocato(&e) => {
                uscita(Notizia::Collegamento { stato: StatoCollegamento::Revocato, diretto: None, messaggio: e });
                // Si aspetta solo la fine.
                while let Some(c) = rx.recv().await {
                    if matches!(c, Comando::Ferma) {
                        return;
                    }
                }
                return;
            }
            Err(e) => {
                messaggio = e;
                let attesa = Duration::from_secs(ATTESE[tentativo.min(ATTESE.len() - 1)]);
                tentativo += 1;
                let dormi = tokio::time::sleep(attesa);
                tokio::pin!(dormi);
                loop {
                    tokio::select! {
                        _ = &mut dormi => break,
                        c = rx.recv() => match c {
                            None | Some(Comando::Ferma) => return,
                            Some(c) => fuori_linea(&mut stato, &mut notifiche, c, &uscita),
                        },
                    }
                }
                continue;
            }
        };
        tentativo = 0;
        let mut diretto = canale.diretto();
        uscita(Notizia::Collegamento { stato: StatoCollegamento::Collegato, diretto, messaggio: String::new() });
        stato.azzera();
        // Le attese di prima possono essere chiuse o, con un custode riavviato, avere gli stessi
        // numeri di richieste nuove: l'app le dimentica e aspetta quelle che il custode rimanda.
        uscita(Notizia::Attese(stato.attese()));
        let mut ok = canale.manda(&Richiesta::Iscriviti).await.is_ok();
        if ok && let Some(g) = stato.guardata() {
            ok = canale.manda(&Richiesta::Schermo { id: g }).await.is_ok();
        }
        // Il custode dimentica le ferme di una connessione caduta: si rimandano.
        for id in stato.ferme() {
            if ok {
                ok = canale.manda(&Richiesta::Ferma { id, ferma: true }).await.is_ok();
            }
        }
        if ok && let Some(r) = &notifiche {
            ok = canale.manda(r).await.is_ok();
        }
        let mut controllo = tokio::time::interval(CONTROLLO_PERCORSO);
        while ok {
            tokio::select! {
                e = canale.ricevi() => match e {
                    None => break,
                    Some(e) => {
                        let c = stato.applica(e);
                        if c.sessioni {
                            uscita(Notizia::Sessioni(stato.sessioni()));
                        }
                        if c.attese {
                            uscita(Notizia::Attese(stato.attese()));
                        }
                        if c.schermo {
                            uscita(Notizia::Schermo(stato.schermo()));
                        }
                        if let Some(a) = c.avviso {
                            uscita(Notizia::Avviso(a));
                        }
                        if let Some(p) = c.progetti {
                            uscita(Notizia::Progetti(p));
                        }
                        if let Some(p) = c.profili {
                            uscita(Notizia::Profili(p));
                        }
                        if c.coordinatore {
                            uscita(Notizia::Coordinatore(stato.coordinatore()));
                        }
                    }
                },
                c = rx.recv() => match c {
                    None | Some(Comando::Ferma) => {
                        canale.chiudi().await;
                        return;
                    }
                    Some(c) => ok = in_linea(&mut stato, &mut notifiche, &mut canale, c, &uscita).await,
                },
                _ = controllo.tick() => {
                    let d = canale.diretto();
                    if d != diretto {
                        diretto = d;
                        uscita(Notizia::Collegamento { stato: StatoCollegamento::Collegato, diretto, messaggio: String::new() });
                    }
                }
            }
        }
        messaggio = canale.motivo_chiusura().unwrap_or_else(|| "collegamento con il Mac perso".into());
        if revocato(&messaggio) {
            uscita(Notizia::Collegamento { stato: StatoCollegamento::Revocato, diretto: None, messaggio });
            while let Some(c) = rx.recv().await {
                if matches!(c, Comando::Ferma) {
                    break;
                }
            }
            return;
        }
    }
}

/// Un comando mentre non si è collegati.
fn fuori_linea(stato: &mut StatoApp, notifiche: &mut Option<Richiesta>, c: Comando, uscita: &impl Fn(Notizia)) {
    match c {
        Comando::Guarda(id) => stato.guarda(id),
        Comando::Smetti => stato.smetti(),
        Comando::TieniFerma(id, f) => stato.ferma(id, f),
        Comando::Notifiche(r) => *notifiche = Some(r),
        Comando::Manda(_) | Comando::Tasto(..) => uscita(Notizia::Avviso("Non collegato al Mac: riprova fra poco".into())),
        Comando::Ferma => {}
    }
}

/// Un comando a collegamento aperto. `false` se il canale non scrive più.
async fn in_linea(stato: &mut StatoApp, notifiche: &mut Option<Richiesta>, canale: &mut Canale, c: Comando, uscita: &impl Fn(Notizia)) -> bool {
    let r = match c {
        Comando::Manda(r) => r,
        Comando::TieniFerma(id, ferma) => {
            stato.ferma(id, ferma);
            Richiesta::Ferma { id, ferma }
        }
        Comando::Notifiche(r) => {
            *notifiche = Some(r.clone());
            r
        }
        Comando::Guarda(id) => {
            stato.guarda(id);
            uscita(Notizia::Schermo(stato.schermo()));
            Richiesta::Schermo { id }
        }
        Comando::Smetti => {
            stato.smetti();
            // `Schermo { id: 0 }`: nessuna sessione aperta, il ponte smette di mandare schermi.
            Richiesta::Schermo { id: 0 }
        }
        Comando::Tasto(id, t) => {
            let app = stato.schermo().filter(|s| s.id == id).is_some_and(|s| s.app_cursore);
            Richiesta::Tasti { id, b64: base64::engine::general_purpose::STANDARD.encode(byte(t, app)) }
        }
        Comando::Ferma => return true,
    };
    canale.manda(&r).await.is_ok()
}
