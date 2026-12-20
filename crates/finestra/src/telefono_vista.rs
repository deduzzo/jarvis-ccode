//! Il telefono nella finestra: lo stato che arriva dal custode, il QR per abbinare, le date
//! leggibili dei dispositivi.

use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Context, Entity, FontWeight, MouseButton,
    Focusable as _, SharedString, Subscription, Window, canvas, div, ease_out_quint, point, prelude::*, px, rgb, size,
};
use gpui_component::input::{Input, InputEvent, InputState};
use protocollo::{Evento, InfoDispositivo, Richiesta};

use crate::{Finestra, mosaico_vista};

/// Un telefono che vuole abbinarsi e aspetta la decisione dell'utente.
#[derive(Clone, Debug, PartialEq)]
pub struct Attesa {
    pub abbinamento: u64,
    pub nome: String,
    pub codice: String,
}

/// Il QR in mostra: l'indirizzo, i moduli già calcolati e quando scade.
#[derive(Clone, Debug)]
pub struct Qr {
    pub url: String,
    pub moduli: Option<(usize, Vec<bool>)>,
    pub scade: Instant,
}

/// Fine di un abbinamento, da mostrare per qualche secondo.
#[derive(Clone, Debug)]
pub struct Esito {
    pub nome: Option<String>,
    pub esito: String,
    pub quando: Instant,
}

#[derive(Default)]
pub struct StatoTelefono {
    pub attivo: bool,
    pub relay: String,
    pub acceso: bool,
    pub errore: Option<String>,
    /// Da quando la finestra aspetta il QR dell'ultimo tentativo.
    chiesto: Option<Instant>,
    /// Il ponte risponde in ordine, anche alle richieste superate da «Riprova».
    qr_in_volo: usize,
    /// Risposte ancora attese dal ponte per richieste annullate.
    qr_annullati: usize,
    pub qr: Option<Qr>,
    pub attese: Vec<Attesa>,
    pub esito: Option<Esito>,
    pub dispositivi: Vec<InfoDispositivo>,
    /// Le notifiche push: credenziali presenti nel portachiavi del ponte e l'ultimo errore.
    pub push: Push,
}

/// Lo stato delle notifiche push come lo racconta il ponte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Push {
    pub apns: bool,
    pub fcm: bool,
    pub errore: Option<String>,
}

impl StatoTelefono {
    pub(crate) fn chiedi_qr(&mut self, ora: Instant) {
        self.qr = None;
        self.chiesto = Some(ora);
        self.qr_in_volo += 1;
    }

    fn attesa_qr_scaduta(&self, ora: Instant) -> bool {
        self.chiesto.is_some_and(|da| ora.saturating_duration_since(da) >= ATTESA_QR)
    }

    /// Il ponte risponde in ordine. Il rifiuto del custode, invece, può precedere
    /// la risposta del ponte a una richiesta già annullata.
    fn risposta_qr(&mut self, rifiuto: bool) -> bool {
        if self.qr_annullati > 0 && (!rifiuto || self.qr_in_volo == 0) {
            self.qr_annullati -= 1;
            return false;
        }
        self.qr_in_volo = self.qr_in_volo.saturating_sub(1);
        self.qr_in_volo == 0 && self.chiesto.take().is_some()
    }

    /// A collegamento o ponte chiuso non arriveranno più risposte ai vecchi tentativi.
    pub(crate) fn togli_qr(&mut self) {
        self.annulla_qr();
        self.qr_annullati = 0;
    }

    /// Il ponte può ancora rispondere prima di leggere l'annullamento. Teniamo il conto
    /// di quelle risposte anche se nel frattempo l'utente chiede un nuovo QR.
    fn annulla_qr(&mut self) -> bool {
        self.qr_annullati += std::mem::take(&mut self.qr_in_volo);
        let chiesto = self.chiesto.take().is_some();
        self.qr.take().is_some() || chiesto
    }

    /// Aggiorna lo stato con un evento del custode. `true` se conviene chiedere di nuovo
    /// l'elenco dei dispositivi (si è chiuso un abbinamento).
    pub fn applica(&mut self, e: &Evento) -> bool {
        match e {
            Evento::StatoTelefono { attivo, relay, acceso, errore } => {
                (self.attivo, self.relay, self.acceso, self.errore) = (*attivo, relay.clone(), *acceso, errore.clone());
                // Spento il ponte, inviti e richieste in corso non valgono più.
                if !acceso {
                    self.togli_qr();
                    self.attese.clear();
                }
                false
            }
            Evento::Errore { messaggio } if messaggio.starts_with(protocollo::telefono::RICHIESTA_QR_RIFIUTATA) => {
                self.risposta_qr(true);
                false
            }
            Evento::QrAbbinamento { url, scade_s } if self.risposta_qr(false) => {
                self.qr = Some(Qr {
                    url: url.clone(),
                    moduli: moduli_qr(url),
                    scade: Instant::now() + Duration::from_secs(*scade_s as u64),
                });
                false
            }
            Evento::DaConfermare { abbinamento, nome, codice } => {
                self.attese.retain(|a| a.abbinamento != *abbinamento);
                self.attese.push(Attesa { abbinamento: *abbinamento, nome: nome.clone(), codice: codice.clone() });
                false
            }
            Evento::AbbinamentoChiuso { abbinamento, esito } => {
                let nome = self.attese.iter().find(|a| a.abbinamento == *abbinamento).map(|a| a.nome.clone());
                self.attese.retain(|a| a.abbinamento != *abbinamento);
                // L'invito vale una volta sola: chi lo ha usato lo ha bruciato, comunque sia andata.
                self.qr = None;
                self.esito = Some(Esito { nome, esito: esito.clone(), quando: Instant::now() });
                true
            }
            Evento::Dispositivi { dispositivi } => {
                self.dispositivi = dispositivi.clone();
                false
            }
            Evento::StatoPush { apns, fcm, errore } => {
                self.push = Push { apns: *apns, fcm: *fcm, errore: errore.clone() };
                false
            }
            _ => false,
        }
    }

    /// Secondi che restano al QR in mostra (0 se è scaduto).
    pub fn resta_qr(&self) -> Option<u64> {
        self.qr.as_ref().map(|q| q.scade.saturating_duration_since(Instant::now()).as_secs())
    }
}

/// I moduli del QR (`true` = scuro), riga per riga, e il lato in moduli. Senza zona di quiete:
/// la aggiunge chi disegna.
pub fn moduli_qr(testo: &str) -> Option<(usize, Vec<bool>)> {
    let codice = qrcode::QrCode::new(testo.as_bytes()).ok()?;
    let moduli = codice.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
    Some((codice.width(), moduli))
}

/// Il codice di conferma a gruppi di tre cifre: «482913» → «482 913».
pub fn codice_a_gruppi(codice: &str) -> String {
    let cifre: Vec<char> = codice.chars().filter(|c| !c.is_whitespace()).collect();
    cifre.chunks(3).map(|g| g.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

/// Secondi dall'epoca Unix adesso.
pub fn adesso() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// L'interruttore del ponte nella barra in alto: testo, colore e suggerimento.
pub fn etichetta_ponte(t: &StatoTelefono) -> (String, u32, &'static str) {
    let collegati = t.dispositivi.iter().filter(|d| d.collegato).count();
    match (t.attivo, t.acceso, &t.errore) {
        (false, _, _) => ("📱 spento".into(), 0x7f8ea8, "Ponte del telefono spento: clic per accenderlo"),
        (true, true, _) if collegati > 0 => (format!("📱 {collegati}"), VERDE, "Telefoni collegati adesso. Clic per spegnere il ponte: si scollegano subito"),
        (true, true, _) => ("📱 acceso".into(), VERDE, "Ponte del telefono acceso. Clic per spegnerlo: i telefoni si scollegano subito"),
        (true, false, Some(_)) => ("📱 errore".into(), mosaico_vista::CALDO, "Il ponte del telefono non è partito (dettagli in Impostazioni → Telefono). Clic per spegnerlo"),
        (true, false, None) => ("📱 avvio…".into(), 0x9fb0c8, "Il ponte del telefono si sta accendendo. Clic per spegnerlo"),
    }
}

/// Quante azioni di un telefono si mostrano nelle impostazioni.
pub const AZIONI_MOSTRATE: usize = 5;

/// Le ultime azioni di un telefono, una riga ciascuna: «ha consentito Bash in jarvis-code, oggi alle 14:02».
pub fn righe_azioni(d: &InfoDispositivo, ora: u64) -> Vec<String> {
    d.azioni.iter().take(AZIONI_MOSTRATE).map(|a| format!("{}, {}", a.testo, quando(a.quando, ora))).collect()
}

/// Un istante (secondi dall'epoca Unix) detto alla buona rispetto a `ora`, nell'ora locale:
/// «oggi alle 14:02», «ieri alle 9:05», «il 18/12» (con l'anno se non è quello di `ora`).
pub fn quando(secondi: u64, ora: u64) -> String {
    quando_con(secondi, ora, scarto_locale(ora))
}

/// Lo scarto del fuso del sistema da UTC, in secondi, all'istante `ora`.
#[cfg(unix)]
pub(crate) fn scarto_locale(ora: u64) -> i64 {
    let t = ora as libc::time_t;
    // SAFETY: `tm` è una struttura di soli numeri; `localtime_r` la riempie e non tiene puntatori.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if ok { tm.tm_gmtoff as i64 } else { 0 }
}

#[cfg(not(unix))]
pub(crate) fn scarto_locale(_ora: u64) -> i64 {
    0
}

fn quando_con(secondi: u64, ora: u64, scarto: i64) -> String {
    let (t, o) = (secondi as i64 + scarto, ora as i64 + scarto);
    let (giorno, giorno_ora) = (t.div_euclid(86_400), o.div_euclid(86_400));
    let nel_giorno = t.rem_euclid(86_400);
    let orario = format!("{}:{:02}", nel_giorno / 3600, nel_giorno % 3600 / 60);
    if giorno == giorno_ora {
        return format!("oggi alle {orario}");
    }
    if giorno + 1 == giorno_ora {
        return format!("ieri alle {orario}");
    }
    let (a, m, g) = data_civile(giorno);
    let articolo = if matches!(g, 8 | 11) { "l'" } else { "il " };
    if a == data_civile(giorno_ora).0 { format!("{articolo}{g}/{m}") } else { format!("{articolo}{g}/{m}/{a}") }
}

/// Anno, mese e giorno di un giorno contato dall'epoca Unix (algoritmo di Howard Hinnant).
pub(crate) fn data_civile(giorni: i64) -> (i64, u32, u32) {
    let z = giorni + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let g = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let a = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (a, m, g)
}


// ——— Il pannello del telefono nella finestra ———

/// Per quanto resta in vista l'esito di un abbinamento.
const DURATA_ESITO: Duration = Duration::from_secs(6);
/// Quanto aspettare che il ponte prepari un nuovo invito.
const ATTESA_QR: Duration = Duration::from_secs(20);

// Colori: quelli del pannello delle impostazioni.
const FONDO: u32 = 0x0e1a2c;
const BORDO: u32 = 0x58769c;
const ACCENTO: u32 = 0x5ee0d0;
const TESTO: u32 = 0xe8f0ff;
const SPIEGA: u32 = 0x9fb3d1;
const ROSSO: u32 = 0xff8f8f;
const VERDE: u32 = 0x7fd8a8;

/// Team ID dello sviluppatore dell'app ufficiale: il predefinito del campo.
pub const TEAM_PREDEFINITO: &str = "J9B2J29CRS";

/// Espande `~/` con la cartella di casa.
fn espandi(percorso: &str) -> std::path::PathBuf {
    match (percorso.strip_prefix("~/"), std::env::home_dir()) {
        (Some(resto), Some(casa)) => casa.join(resto),
        _ => std::path::PathBuf::from(percorso),
    }
}

/// Legge le credenziali dai file indicati: un campo vuoto lascia quelle già salvate. Errori
/// leggibili, senza mai il contenuto dei file.
pub fn leggi_credenziali(
    team: &str,
    chiave_id: &str,
    p8: &str,
    sviluppo: bool,
    fcm: &str,
) -> Result<(Option<protocollo::CredenzialiApns>, Option<String>), String> {
    let (team, chiave_id, p8, fcm) = (team.trim(), chiave_id.trim(), p8.trim(), fcm.trim());
    let apns = if p8.is_empty() {
        None
    } else {
        if team.is_empty() || chiave_id.is_empty() {
            return Err("APNs: servono Team ID e Key ID".into());
        }
        let testo = std::fs::read_to_string(espandi(p8)).map_err(|e| format!("APNs: non riesco a leggere la chiave .p8 ({e})"))?;
        if !testo.contains("-----BEGIN PRIVATE KEY-----") {
            return Err("APNs: il file non è una chiave .p8 (PEM) scaricata da Apple".into());
        }
        Some(protocollo::CredenzialiApns { team: team.into(), chiave_id: chiave_id.into(), p8: testo, sviluppo })
    };
    let fcm = if fcm.is_empty() {
        None
    } else {
        let testo = std::fs::read_to_string(espandi(fcm)).map_err(|e| format!("FCM: non riesco a leggere l'account di servizio ({e})"))?;
        let v: serde_json::Value = serde_json::from_str(&testo).map_err(|_| "FCM: il file non è JSON".to_string())?;
        if v.get("type").and_then(|t| t.as_str()) != Some("service_account") {
            return Err("FCM: il JSON non è un account di servizio di Firebase".into());
        }
        Some(testo)
    };
    if apns.is_none() && fcm.is_none() {
        return Err("Indica la chiave .p8 di APNs o l'account di servizio di FCM".into());
    }
    Ok((apns, fcm))
}

/// I campi delle credenziali push, creati al primo disegno.
pub struct CampiPush {
    pub team: Entity<InputState>,
    pub chiave_id: Entity<InputState>,
    pub p8: Entity<InputState>,
    pub fcm: Entity<InputState>,
}

/// Il pannello del telefono aperto.
#[derive(Default)]
pub struct PannelloTelefono {
    /// I campi delle notifiche push.
    pub push: Option<CampiPush>,
    /// «Sandbox»: l'app installata da Xcode usa i server di sviluppo di Apple.
    pub sviluppo: bool,
    /// Il campo del relay, creato al primo disegno (serve la finestra), con la sua iscrizione.
    pub relay: Option<(Entity<InputState>, Subscription)>,
    /// Il dispositivo di cui si chiede la conferma della revoca (chiave).
    pub revoca: Option<String>,
    /// Cresce a ogni apertura: fa ripartire l'animazione d'entrata.
    pub aperture: usize,
}

impl PannelloTelefono {
    /// Il campo del relay ha il fuoco: i tasti sono suoi.
    pub fn scrive(&self, window: &Window, cx: &App) -> bool {
        let fuoco = |s: &Entity<InputState>| s.read(cx).focus_handle(cx).is_focused(window);
        self.relay.as_ref().is_some_and(|(s, _)| fuoco(s))
            || self.push.as_ref().is_some_and(|c| [&c.team, &c.chiave_id, &c.p8, &c.fcm].into_iter().any(fuoco))
    }
}

fn bottone(id: &'static str, testo: impl Into<SharedString>, colore: u32) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .flex_none()
        .px_3()
        .py(px(4.))
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDO))
        .bg(rgb(colore))
        .text_color(rgb(TESTO))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(ACCENTO)))
        .child(testo.into())
}

impl Finestra {
    pub(crate) fn apri_telefono(&mut self, cx: &mut Context<Self>) {
        self.pannello = None;
        let aperture = self.telefono_aperto.as_ref().map_or(0, |p| p.aperture) + 1;
        self.telefono_aperto = Some(PannelloTelefono { aperture, ..Default::default() });
        self.coll.manda(Richiesta::Dispositivi);
        cx.notify();
    }

    /// Esc nel pannello: prima il QR (che così si annulla), poi la revoca a metà, poi il pannello.
    pub(crate) fn esc_telefono(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.telefono_aperto.as_mut() else { return };
        if self.telefono.qr.is_some() || self.telefono.chiesto.is_some() {
            self.chiudi_qr(cx);
        } else if p.revoca.take().is_none() {
            self.chiudi_telefono(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn chiudi_telefono(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chiudi_qr(cx);
        self.telefono_aperto = None;
        // Il campo del relay se ne va col pannello: la tastiera torna alle sessioni.
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    fn chiedi_qr(&mut self, cx: &mut Context<Self>) {
        self.telefono.chiedi_qr(Instant::now());
        self.coll.manda(Richiesta::Abbina);
        cx.notify();
        // Ridisegna alla scadenza anche se dal custode non arriva più alcun evento.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ATTESA_QR).await;
            let _ = this.update(cx, |this: &mut Finestra, cx| {
                if this.telefono.attesa_qr_scaduta(Instant::now()) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Chiude il QR e chiede al custode di annullare l'invito.
    fn chiudi_qr(&mut self, cx: &mut Context<Self>) {
        if self.telefono.annulla_qr() {
            self.coll.manda(Richiesta::AnnullaAbbinamento);
        }
        cx.notify();
    }

    /// Accende o spegne il ponte, con il relay salvato.
    pub(crate) fn interruttore_telefono(&mut self, cx: &mut Context<Self>) {
        self.telefono.attivo = !self.telefono.attivo;
        self.coll.manda(Richiesta::Telefono { attivo: self.telefono.attivo, relay: self.telefono.relay.clone() });
        cx.notify();
    }

    /// La risposta dell'utente a un abbinamento: la conferma sparisce subito, l'esito arriva poi.
    fn rispondi_abbinamento(&mut self, abbinamento: u64, si: bool, cx: &mut Context<Self>) {
        self.telefono.attese.retain(|a| a.abbinamento != abbinamento);
        self.coll.manda(Richiesta::ConfermaAbbinamento { abbinamento, si });
        cx.notify();
    }

    /// Esc con una conferma in mostra: è un «No». Restituisce `true` se c'era.
    pub(crate) fn rifiuta_abbinamento(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(n) = self.telefono.attese.first().map(|a| a.abbinamento) else { return false };
        self.rispondi_abbinamento(n, false, cx);
        true
    }

    /// Ridisegna ogni secondo finché c'è un conto alla rovescia o un esito da far sparire.
    fn sveglia_telefono(&mut self, cx: &mut Context<Self>) {
        let esito = self.telefono.esito.as_ref().is_some_and(|e| e.quando.elapsed() < DURATA_ESITO);
        let qr = self.telefono_aperto.is_some() && self.telefono.qr.is_some();
        if (esito || qr) && !self.telefono_sveglia {
            self.telefono_sveglia = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let _ = this.update(cx, |this: &mut Finestra, cx| {
                    this.telefono_sveglia = false;
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Crea il campo del relay alla prima apertura: Invio lo salva.
    fn campo_relay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.telefono_aperto.as_ref() else { return };
        if p.relay.is_some() {
            return;
        }
        let relay = self.telefono.relay.clone();
        let stato = cx.new(|cx| InputState::new(window, cx).placeholder("relay pubblico di n0").default_value(relay));
        let iscrizione = cx.subscribe_in(&stato, window, |this: &mut Finestra, stato, e: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = e {
                let relay = stato.read(cx).value().trim().to_string();
                this.telefono.relay = relay.clone();
                this.coll.manda(Richiesta::Telefono { attivo: this.telefono.attivo, relay: relay.clone() });
                let detto = if relay.is_empty() { "relay pubblico di n0".to_string() } else { relay };
                this.avviso = Some((format!("Relay salvato: {detto}"), Instant::now()));
                cx.notify();
            }
        });
        if let Some(p) = self.telefono_aperto.as_mut() {
            p.relay = Some((stato, iscrizione));
        }
    }

    /// Crea i campi delle credenziali push alla prima apertura.
    fn campi_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.telefono_aperto.as_ref() else { return };
        if p.push.is_some() {
            return;
        }
        let mut campo = |segnaposto: &'static str, valore: &str| {
            let v = valore.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(segnaposto).default_value(v))
        };
        let c = CampiPush {
            team: campo("Team ID", TEAM_PREDEFINITO),
            chiave_id: campo("Key ID della chiave APNs", ""),
            p8: campo("~/Downloads/AuthKey_XXXXXXXXXX.p8", ""),
            fcm: campo("~/…/account-di-servizio.json", ""),
        };
        if let Some(p) = self.telefono_aperto.as_mut() {
            p.push = Some(c);
        }
    }

    /// Legge i file indicati e manda le credenziali al ponte (attraverso il custode). I campi dei
    /// percorsi si svuotano: le credenziali stanno solo nel portachiavi del ponte.
    fn salva_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.telefono_aperto.as_ref() else { return };
        let Some(c) = p.push.as_ref() else { return };
        let leggi = |s: &Entity<InputState>| s.read(cx).value().to_string();
        let esito = leggi_credenziali(&leggi(&c.team), &leggi(&c.chiave_id), &leggi(&c.p8), p.sviluppo, &leggi(&c.fcm));
        match esito {
            Ok((apns, fcm)) => {
                let (p8, json) = (c.p8.clone(), c.fcm.clone());
                self.coll.manda(Richiesta::CredenzialiPush { apns, fcm: fcm.map(Into::into) });
                p8.update(cx, |s, cx| s.set_value("", window, cx));
                json.update(cx, |s, cx| s.set_value("", window, cx));
                self.avviso = Some(("Credenziali mandate al ponte: le salva nel portachiavi.".into(), Instant::now()));
            }
            Err(e) => self.telefono.push.errore = Some(e),
        }
        cx.notify();
    }

    fn vista_push(&self, p: &PannelloTelefono, cx: &mut Context<Self>) -> AnyElement {
        let t = &self.telefono;
        let titolo = div().text_size(px(11.)).text_color(rgb(ACCENTO)).child("Notifiche push");
        let spiega = div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(
            "Il Mac manda le notifiche direttamente ad Apple e a Google con le tue credenziali; il contenuto è cifrato con una chiave che conoscono solo il Mac e il telefono.",
        );
        let si_no = |b: bool| if b { "configurato" } else { "non configurato" };
        let stato = div()
            .text_size(px(12.))
            .text_color(rgb(if t.push.apns || t.push.fcm { VERDE } else { SPIEGA }))
            .child(format!("APNs (iPhone): {} · FCM (Android): {}", si_no(t.push.apns), si_no(t.push.fcm)));
        let errore = t.push.errore.clone().map(|e| div().text_size(px(12.)).text_color(rgb(ROSSO)).child(e));
        let etichetta = |s: &'static str| div().w(px(120.)).flex_none().text_size(px(12.)).text_color(rgb(SPIEGA)).child(s);
        let riga = |e: &'static str, campo: AnyElement| div().flex().items_center().gap_2().child(etichetta(e)).child(div().flex_1().min_w_0().child(campo));
        let campi = p.push.as_ref().map(|c| {
            let sviluppo = p.sviluppo;
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(riga("Team ID", Input::new(&c.team).into_any_element()))
                .child(riga("Key ID", Input::new(&c.chiave_id).into_any_element()))
                .child(riga("Chiave .p8", Input::new(&c.p8).into_any_element()))
                .child(
                    div().flex().items_center().gap_2().child(etichetta("")).child(
                        div()
                            .id("sandbox-push")
                            .role(gpui::Role::CheckBox)
                            .aria_label("Sandbox (app di sviluppo)")
                            .aria_toggled(if sviluppo { gpui::Toggled::True } else { gpui::Toggled::False })
                            .cursor_pointer()
                            .text_size(px(12.))
                            .child(format!("{} Sandbox (app installata da Xcode)", if sviluppo { "☑" } else { "☐" }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(p) = this.telefono_aperto.as_mut() {
                                    p.sviluppo = !p.sviluppo;
                                }
                                cx.notify();
                            })),
                    ),
                )
                .child(riga("Account FCM", Input::new(&c.fcm).into_any_element()))
        });
        let pulsanti = div()
            .flex()
            .gap_2()
            .child(bottone("salva-push", "Salva nel portachiavi", 0x1f5f59).on_click(cx.listener(|this, _, window, cx| this.salva_push(window, cx))))
            .child(bottone("prova-push", "Notifica di prova", 0x13223a).on_click(cx.listener(|this, _, _, cx| {
                this.coll.manda(Richiesta::ProvaNotifica);
                this.avviso = Some(("Notifica di prova chiesta al ponte.".into(), Instant::now()));
                cx.notify();
            })));
        div()
            .mx_5()
            .mt_2()
            .pt_3()
            .border_t_1()
            .border_color(rgb(0x294366))
            .flex()
            .flex_col()
            .gap_2()
            .child(titolo)
            .child(spiega)
            .children(campi)
            .child(pulsanti)
            .child(stato)
            .children(errore)
            .into_any_element()
    }

    /// Il pannello del telefono e, sopra tutto, la conferma di un abbinamento e il suo esito.
    pub(crate) fn viste_telefono(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.campo_relay(window, cx);
        self.campi_push(window, cx);
        self.sveglia_telefono(cx);
        let mut viste = Vec::new();
        viste.extend(self.vista_telefono(window, cx));
        viste.extend(self.vista_esito_telefono());
        viste.extend(self.vista_conferma_telefono(cx));
        viste
    }

    pub(crate) fn entra(&self, el: gpui::Stateful<gpui::Div>, chiave: (&'static str, usize), cx: &App) -> AnyElement {
        if self.movimento_ridotto(cx) {
            el.into_any_element()
        } else {
            el.with_animation(chiave, Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()), |el, e| {
                el.opacity(e).mt(px((1. - e) * 16.))
            })
            .into_any_element()
        }
    }

    fn vista_telefono(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.telefono_aperto.as_ref()?;
        let t = &self.telefono;
        let vh = f32::from(window.viewport_size().height);
        let attivo = t.attivo;
        // L'interruttore, come quelli delle impostazioni.
        let (da, a) = if attivo { (2., 18.) } else { (18., 2.) };
        let pallino = div().absolute().top(px(2.)).size(px(14.)).rounded_full().bg(rgb(TESTO));
        let pallino = if self.movimento_ridotto(cx) {
            pallino.left(px(a)).into_any_element()
        } else {
            pallino
                .with_animation(("pallino-telefono", attivo as usize), Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()), move |el, e| {
                    el.left(px(da + (a - da) * e))
                })
                .into_any_element()
        };
        let interruttore = div()
            .id("interruttore-telefono")
            .role(gpui::Role::Switch)
            .aria_label("Telefono")
            .aria_toggled(if attivo { gpui::Toggled::True } else { gpui::Toggled::False })
            .relative()
            .w(px(36.))
            .h(px(20.))
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(rgb(if attivo { ACCENTO } else { BORDO }))
            .bg(rgb(if attivo { 0x1f7f76 } else { 0x1a2b45 }))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| this.interruttore_telefono(cx)))
            .child(pallino);
        let stato = if t.acceso {
            div().text_color(rgb(VERDE)).child("Ponte acceso")
        } else if attivo {
            div().text_color(rgb(SPIEGA)).child("Ponte in avvio…")
        } else {
            div().text_color(rgb(SPIEGA)).child("Ponte spento")
        };
        let riga_ponte = div()
            .flex()
            .items_center()
            .gap_4()
            .px_5()
            .py_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().text_size(px(13.)).text_color(rgb(TESTO)).child("Telefono"))
                    .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(
                        "Il ponte lascia entrare solo i telefoni abbinati qui, con la conferma sul Mac. Spento, nessuno si collega.",
                    ))
                    .child(div().text_size(px(12.)).child(stato)),
            )
            .child(interruttore);
        let errore = t.errore.clone().map(|e| div().px_5().pb_2().text_size(px(12.)).text_color(rgb(ROSSO)).child(e));
        let campo = match &p.relay {
            Some((stato, _)) => Input::new(stato).into_any_element(),
            None => div().child(if t.relay.is_empty() { "relay pubblico di n0".to_string() } else { t.relay.clone() }).into_any_element(),
        };
        let riga_relay = div()
            .px_5()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_size(px(13.)).text_color(rgb(TESTO)).child("Relay"))
            .child(campo)
            .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(
                "Vuoto: il relay pubblico di n0. Altrimenti l'indirizzo di un tuo iroh-relay. Invio per salvare.",
            ));
        let abbina = self.vista_qr(cx);
        let dispositivi = self.vista_dispositivi(p, cx);
        let push = self.vista_push(p, cx);
        let pannello = div()
            .id("pannello-telefono")
            .role(gpui::Role::Dialog)
            .aria_label("Telefono")
            .w(px(560.))
            .max_h(px((vh - 40.).max(200.)))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pb_3()
            .rounded_xl()
            .border_1()
            .border_color(rgb(BORDO))
            .bg(rgb(FONDO))
            .shadow(vec![BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.6),
                offset: point(px(0.), px(24.)),
                blur_radius: px(60.),
                spread_radius: px(0.),
                inset: false,
            }])
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .line_height(px(17.))
            .text_color(rgb(TESTO))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .pt_4()
                    .pb_1()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("Telefono"))
                    .child(
                        div().id("chiudi-telefono").text_color(rgb(SPIEGA)).cursor_pointer().child("Esc per chiudere  ✕").on_click(
                            cx.listener(|this, _, window, cx| this.chiudi_telefono(window, cx)),
                        ),
                    ),
            )
            .child(riga_ponte)
            .children(errore)
            .child(riga_relay)
            .child(abbina)
            .child(dispositivi)
            .child(push);
        let pannello = self.entra(pannello, ("entra-telefono", p.aperture), cx);
        Some(
            div()
                .id("velo-telefono")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0.6, 0.5, 0.02, 0.55))
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.chiudi_telefono(window, cx)))
                .child(pannello)
                .into_any_element(),
        )
    }

    /// «Abbina un telefono», oppure il QR con il conto alla rovescia.
    fn vista_qr(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = &self.telefono;
        let titolo = div().text_size(px(11.)).text_color(rgb(ACCENTO)).child("Abbinamento");
        let corpo = match (&t.qr, t.resta_qr()) {
            (Some(qr), Some(resta)) if resta > 0 => {
                let quadro = match &qr.moduli {
                    Some((w, moduli)) => disegna_qr(*w, moduli.clone()),
                    None => div().text_color(rgb(ROSSO)).child("Indirizzo troppo lungo per un QR.").into_any_element(),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(quadro)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().child("Inquadralo con l'app Jarvis CCode. Vale 5 minuti."))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if resta <= 30 { mosaico_vista::CALDO } else { ACCENTO }))
                                    .child(format!("{}:{:02}", resta / 60, resta % 60)),
                            )
                            .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child("Vale una volta sola. Prima di abbinare il Mac ti chiede di confermare il codice."))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        bottone("chiudi-qr", "Chiudi il QR", 0x2a3346)
                                            .on_click(cx.listener(|this, _, _, cx| this.chiudi_qr(cx))),
                                    )
                                    // Per il simulatore, o per un telefono senza fotocamera: l'indirizzo
                                    // aperto da fuori compila la schermata, e l'abbinamento lo tocca l'utente.
                                    .child(bottone("copia-qr", "Copia l'indirizzo", 0x13223a).on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(qr) = &this.telefono.qr {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(qr.url.clone()));
                                            this.avviso = Some(("Indirizzo dell'abbinamento copiato.".into(), Instant::now()));
                                            cx.notify();
                                        }
                                    }))),
                            ),
                    )
                    .into_any_element()
            }
            (Some(_), _) => div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().text_color(rgb(SPIEGA)).child("Il QR è scaduto."))
                .child(bottone("nuovo-qr", "Nuovo QR", 0x1f5f59).on_click(cx.listener(|this, _, _, cx| this.chiedi_qr(cx))))
                .into_any_element(),
            (None, _) if t.attesa_qr_scaduta(Instant::now()) => div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().min_w_0().text_size(px(12.)).text_color(rgb(ROSSO)).child(
                    "Il QR non è arrivato dal ponte: riprova; se si ripete, chiudi e riapri Jarvis CCode",
                ))
                .child(bottone("riprova-qr", "Riprova", 0x1f5f59).on_click(cx.listener(|this, _, _, cx| this.chiedi_qr(cx))))
                .into_any_element(),
            (None, _) if t.chiesto.is_some() => div().text_color(rgb(SPIEGA)).child("Preparo il QR…").into_any_element(),
            (None, _) if !self.collegato => div().text_color(rgb(SPIEGA)).child("Attendo il collegamento al custode…").into_any_element(),
            (None, _) if !t.acceso => div()
                .text_size(px(12.))
                .text_color(rgb(SPIEGA))
                .child("Accendi il ponte per abbinare un telefono.")
                .into_any_element(),
            (None, _) => div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().text_size(px(12.)).text_color(rgb(SPIEGA)).child("Un QR da inquadrare con il telefono, valido 5 minuti."))
                .child(bottone("abbina", "Abbina un telefono", 0x1f5f59).on_click(cx.listener(|this, _, _, cx| this.chiedi_qr(cx))))
                .into_any_element(),
        };
        div().mx_5().mt_2().pt_3().border_t_1().border_color(rgb(0x294366)).flex().flex_col().gap_2().child(titolo).child(corpo).into_any_element()
    }

    fn vista_dispositivi(&self, p: &PannelloTelefono, cx: &mut Context<Self>) -> AnyElement {
        let ora = adesso();
        let righe: Vec<AnyElement> = self
            .telefono
            .dispositivi
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let ultimo = match (d.ultimo, d.diretto) {
                    (Some(u), Some(diretto)) => format!("ultimo collegamento {}, {}", quando(u, ora), if diretto { "diretto" } else { "relay" }),
                    (Some(u), None) => format!("ultimo collegamento {}", quando(u, ora)),
                    (None, _) => "ultimo collegamento: non ancora".to_string(),
                };
                let in_revoca = p.revoca.as_deref() == Some(d.chiave.as_str());
                let azioni = righe_azioni(d, ora);
                let chiave = d.chiave.clone();
                let mut riga = div()
                    .id(("dispositivo", i))
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(in_revoca, |d| d.bg(rgb(0x2a1a22)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(div().font_weight(FontWeight::SEMIBOLD).child(d.nome.clone()))
                                            .when(d.collegato, |r| r.child(div().text_size(px(12.)).text_color(rgb(VERDE)).child("● collegato ora"))),
                                    )
                                    .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(format!("abbinato {}", quando(d.abbinato, ora))))
                                    .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(ultimo))
                                    .when(!azioni.is_empty(), |c| {
                                        c.child(div().mt_1().text_size(px(11.)).text_color(rgb(ACCENTO)).child("Ultime azioni")).children(
                                            azioni.into_iter().map(|a| div().text_size(px(12.)).text_color(rgb(SPIEGA)).truncate().child(format!("· {a}"))),
                                        )
                                    }),
                            )
                            .when(!in_revoca, |r| {
                                r.child(bottone("revoca", "Revoca", 0x3a2030).id(("revoca", i)).on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(p) = this.telefono_aperto.as_mut() {
                                        p.revoca = Some(chiave.clone());
                                    }
                                    cx.notify();
                                })))
                            }),
                    );
                if in_revoca {
                    let chiave = d.chiave.clone();
                    riga = riga.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().text_color(rgb(mosaico_vista::CALDO)).child(format!("Revocare \"{}\"? Non potrà più collegarsi.", d.nome)))
                            .child(bottone("revoca-si", "Revoca", 0x5a2a33).on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(p) = this.telefono_aperto.as_mut() {
                                    p.revoca = None;
                                }
                                this.coll.manda(Richiesta::RevocaDispositivo { chiave: chiave.clone() });
                                this.coll.manda(Richiesta::Dispositivi);
                                cx.notify();
                            })))
                            .child(bottone("revoca-no", "Annulla", 0x2a3346).on_click(cx.listener(|this, _, _, cx| {
                                if let Some(p) = this.telefono_aperto.as_mut() {
                                    p.revoca = None;
                                }
                                cx.notify();
                            }))),
                    );
                }
                riga.into_any_element()
            })
            .collect();
        let vuoto = righe.is_empty();
        div()
            .mx_5()
            .mt_3()
            .pt_3()
            .border_t_1()
            .border_color(rgb(0x294366))
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_size(px(11.)).text_color(rgb(ACCENTO)).child("Telefoni abbinati"))
            .when(vuoto, |d| d.child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child("Nessun telefono abbinato.")))
            .children(righe)
            .into_any_element()
    }

    /// L'esito dell'ultimo abbinamento, in basso, per qualche secondo.
    fn vista_esito_telefono(&self) -> Option<AnyElement> {
        let e = self.telefono.esito.as_ref().filter(|e| e.quando.elapsed() < DURATA_ESITO)?;
        let bene = e.esito == "abbinato";
        let testo = match &e.nome {
            Some(n) => format!("Telefono \"{n}\": {}", e.esito),
            None => format!("Abbinamento: {}", e.esito),
        };
        Some(
            div()
                .absolute()
                .bottom(px(48.))
                .left(px(0.))
                .right(px(0.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(if bene { 0x12352c } else { 0x3a1c22 }))
                        .border_1()
                        .border_color(rgb(if bene { VERDE } else { ROSSO }))
                        .font_family(".SystemUIFont")
                        .text_size(px(13.))
                        .text_color(rgb(TESTO))
                        .child(testo),
                )
                .into_any_element(),
        )
    }

    /// «Abbinare "<nome>"? Codice 482 913»: sopra tutto, anche a pannello chiuso.
    fn vista_conferma_telefono(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let a = self.telefono.attese.first()?;
        let n = a.abbinamento;
        let altre = self.telefono.attese.len() - 1;
        let riquadro = div()
            .id("conferma-telefono")
            .role(gpui::Role::AlertDialog)
            .aria_label(format!("Abbinare {}?", a.nome))
            .w(px(420.))
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .border_1()
            .border_color(rgb(ACCENTO))
            .bg(rgb(FONDO))
            .shadow(vec![BoxShadow {
                color: gpui::hsla(0.47, 0.7, 0.6, 0.18),
                offset: point(px(0.), px(0.)),
                blur_radius: px(40.),
                spread_radius: px(2.),
                inset: false,
            }])
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .text_color(rgb(TESTO))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(format!("Abbinare \"{}\"?", a.nome)))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(div().text_color(rgb(SPIEGA)).child("Codice"))
                    .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENTO)).child(codice_a_gruppi(&a.codice))),
            )
            .child(div().text_size(px(12.)).text_color(rgb(SPIEGA)).child(
                "Sì solo se il telefono mostra lo stesso codice e l'hai abbinato tu adesso. Esc o No per rifiutare.",
            ))
            .when(altre > 0, |d| d.child(div().text_size(px(12.)).text_color(rgb(mosaico_vista::CALDO)).child(format!("Altri {altre} telefoni aspettano dopo questo."))))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(bottone("abbina-no", "No", 0x3a2030).on_click(cx.listener(move |this, _, _, cx| this.rispondi_abbinamento(n, false, cx))))
                    .child(bottone("abbina-si", "Sì", 0x1f5f59).on_click(cx.listener(move |this, _, _, cx| this.rispondi_abbinamento(n, true, cx)))),
            );
        let riquadro = self.entra(riquadro, ("entra-conferma", n as usize), cx);
        Some(
            div()
                .id("velo-conferma")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0.6, 0.5, 0.02, 0.6))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(riquadro)
                .into_any_element(),
        )
    }
}

/// Il QR a quadrati: moduli scuri su fondo chiaro, con quattro moduli di zona di quiete.
/// Lato del modulo intero, perché tra i quadrati non restino fessure.
fn disegna_qr(w: usize, moduli: Vec<bool>) -> AnyElement {
    let n = w + 8;
    let m = (240. / n as f32).floor().max(3.);
    let lato = m * n as f32;
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            window.paint_quad(gpui::fill(b, rgb(0xffffff)));
            let (x0, y0) = (b.origin.x, b.origin.y);
            for r in 0..w {
                let mut c = 0;
                while c < w {
                    if !moduli[r * w + c] {
                        c += 1;
                        continue;
                    }
                    // Una striscia per ogni fila di moduli scuri vicini: meno quadrati da disegnare.
                    let inizio = c;
                    while c < w && moduli[r * w + c] {
                        c += 1;
                    }
                    let origine = point(x0 + px((inizio + 4) as f32 * m), y0 + px((r + 4) as f32 * m));
                    window.paint_quad(gpui::fill(Bounds::new(origine, size(px((c - inizio) as f32 * m), px(m))), rgb(0x0b1220)));
                }
            }
        },
    )
    .flex_none()
    .size(px(lato))
    .rounded_md()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disp(nome: &str) -> InfoDispositivo {
        InfoDispositivo { chiave: format!("k-{nome}"), nome: nome.into(), abbinato: 1, ultimo: None, diretto: None, collegato: false, azioni: vec![] }
    }

    #[test]
    fn stato_push_applicato() {
        let mut s = StatoTelefono::default();
        s.applica(&Evento::StatoPush { apns: true, fcm: false, errore: Some("APNs: 403".into()) });
        assert_eq!(s.push, Push { apns: true, fcm: false, errore: Some("APNs: 403".into()) });
    }

    #[test]
    fn credenziali_da_file() {
        let d = tempfile::tempdir().unwrap();
        let p8 = d.path().join("AuthKey.p8");
        std::fs::write(&p8, "-----BEGIN PRIVATE KEY-----\nMIG\n-----END PRIVATE KEY-----\n").unwrap();
        let json = d.path().join("fcm.json");
        std::fs::write(&json, r#"{"type":"service_account","project_id":"p"}"#).unwrap();
        let (p8s, js) = (p8.to_string_lossy().into_owned(), json.to_string_lossy().into_owned());
        let (a, f) = leggi_credenziali(" J9B2J29CRS ", "K1", &p8s, true, &js).unwrap();
        let a = a.unwrap();
        assert_eq!((a.team.as_str(), a.chiave_id.as_str(), a.sviluppo), ("J9B2J29CRS", "K1", true));
        assert!(a.p8.contains("BEGIN PRIVATE KEY"));
        assert!(f.unwrap().contains("service_account"));
        // Solo FCM: APNs resta com'era.
        assert_eq!(leggi_credenziali("", "", "", false, &js).unwrap().0, None);
        // Errori leggibili.
        let e = leggi_credenziali("T", "K", "/non/esiste.p8", false, "").unwrap_err();
        assert!(e.starts_with("APNs: non riesco"), "{e}");
        let e = leggi_credenziali("T", "K", &js, false, "").unwrap_err();
        assert!(e.contains("non è una chiave .p8"), "{e}");
        let e = leggi_credenziali("", "K", &p8s, false, "").unwrap_err();
        assert!(e.contains("Team ID"), "{e}");
        let e = leggi_credenziali("", "", "", false, &p8s).unwrap_err();
        assert!(e.contains("non è JSON"), "{e}");
        std::fs::write(&json, r#"{"type":"authorized_user"}"#).unwrap();
        let e = leggi_credenziali("", "", "", false, &js).unwrap_err();
        assert!(e.contains("account di servizio"), "{e}");
        assert!(leggi_credenziali("", "", "", false, "").is_err());
    }

    #[test]
    fn stato_dagli_eventi() {
        let mut s = StatoTelefono::default();
        assert!(!s.applica(&Evento::StatoTelefono { attivo: true, relay: "https://r.example".into(), acceso: true, errore: None }));
        assert!(s.attivo && s.acceso && s.relay == "https://r.example" && s.errore.is_none());

        s.chiedi_qr(Instant::now());
        s.applica(&Evento::QrAbbinamento { url: "jarvisccode://abbina?v=1&invito=abc".into(), scade_s: 300 });
        let qr = s.qr.as_ref().expect("il QR c'è");
        assert!(qr.moduli.is_some());
        assert!(qr.scade > Instant::now() + std::time::Duration::from_secs(290));

        s.applica(&Evento::DaConfermare { abbinamento: 7, nome: "Pixel".into(), codice: "482913".into() });
        s.applica(&Evento::DaConfermare { abbinamento: 8, nome: "iPhone".into(), codice: "111222".into() });
        assert_eq!(s.attese.len(), 2);

        // La chiusura toglie solo l'attesa con lo stesso numero e lascia l'esito; l'invito è usato.
        assert!(s.applica(&Evento::AbbinamentoChiuso { abbinamento: 7, esito: "abbinato".into() }));
        assert_eq!(s.attese.iter().map(|a| a.abbinamento).collect::<Vec<_>>(), vec![8]);
        let esito = s.esito.as_ref().expect("esito");
        assert_eq!((esito.nome.as_deref(), esito.esito.as_str()), (Some("Pixel"), "abbinato"));
        assert!(s.qr.is_none());

        assert!(!s.applica(&Evento::Dispositivi { dispositivi: vec![disp("Pixel"), disp("iPad")] }));
        assert_eq!(s.dispositivi.len(), 2);

        // Spento il ponte, niente QR né attese; l'errore resta da mostrare.
        s.chiedi_qr(Instant::now());
        s.applica(&Evento::QrAbbinamento { url: "x".into(), scade_s: 300 });
        s.applica(&Evento::StatoTelefono { attivo: false, relay: String::new(), acceso: false, errore: Some("manca il portachiavi".into()) });
        assert!(s.qr.is_none() && s.attese.is_empty());
        assert!(!s.attivo && !s.acceso);
        assert_eq!(s.errore.as_deref(), Some("manca il portachiavi"));

        // Gli altri eventi non sono del telefono.
        assert!(!s.applica(&Evento::Fatto));
    }

    #[test]
    fn attesa_qr_scade_dopo_venti_secondi_e_riparte_al_nuovo_tentativo() {
        let inizio = Instant::now();
        let dopo = inizio + Duration::from_secs(20);
        let mut s = StatoTelefono::default();
        assert!(!s.attesa_qr_scaduta(dopo));
        s.chiedi_qr(inizio);
        assert!(!s.attesa_qr_scaduta(inizio + Duration::from_millis(19_999)));
        assert!(s.attesa_qr_scaduta(dopo));
        s.chiedi_qr(dopo);
        assert!(!s.attesa_qr_scaduta(dopo));
        assert!(s.attesa_qr_scaduta(dopo + Duration::from_secs(21)));
    }

    #[test]
    fn dopo_riprova_il_primo_qr_non_annulla_la_scadenza_del_secondo() {
        let inizio = Instant::now();
        let riprova = inizio + ATTESA_QR;
        let mut s = StatoTelefono::default();
        s.chiedi_qr(inizio);
        s.chiedi_qr(riprova);
        s.applica(&Evento::QrAbbinamento { url: "primo".into(), scade_s: 300 });
        assert!(s.qr.is_none());
        assert_eq!(s.chiesto, Some(riprova));
        assert!(s.attesa_qr_scaduta(riprova + ATTESA_QR));

        s.applica(&Evento::QrAbbinamento { url: "secondo".into(), scade_s: 300 });
        assert_eq!(s.qr.unwrap().url, "secondo");
        assert!(s.chiesto.is_none());
        assert_eq!(s.qr_in_volo, 0);
    }

    #[test]
    fn una_richiesta_rifiutata_non_fa_scartare_il_qr_successivo() {
        let mut s = StatoTelefono::default();
        let ora = Instant::now();
        s.chiedi_qr(ora);
        s.applica(&Evento::Errore { messaggio: "altro errore".into() });
        assert_eq!(s.chiesto, Some(ora));
        s.applica(&Evento::Errore { messaggio: format!("{} (coda piena)", protocollo::telefono::RICHIESTA_QR_RIFIUTATA) });
        assert!(s.chiesto.is_none());
        s.chiedi_qr(ora);
        s.applica(&Evento::QrAbbinamento { url: "nuovo".into(), scade_s: 300 });
        assert_eq!(s.qr.unwrap().url, "nuovo");
    }

    #[test]
    fn il_rifiuto_di_un_nuovo_qr_non_riattiva_quello_annullato() {
        let mut s = StatoTelefono::default();
        let ora = Instant::now();
        s.chiedi_qr(ora);
        assert!(s.annulla_qr());
        s.chiedi_qr(ora);
        s.applica(&Evento::Errore { messaggio: format!("{} (coda piena)", protocollo::telefono::RICHIESTA_QR_RIFIUTATA) });
        s.applica(&Evento::QrAbbinamento { url: "annullato".into(), scade_s: 300 });
        assert!(s.qr.is_none() && s.chiesto.is_none());
    }

    #[test]
    fn qr_annullato_non_riappare_neppure_se_ne_ho_chiesto_un_altro() {
        let ora = Instant::now();
        let mut s = StatoTelefono::default();
        for riprova in [false, true] {
            s.chiedi_qr(ora);
            assert!(s.annulla_qr());
            if riprova {
                s.chiedi_qr(ora);
            }
            s.applica(&Evento::QrAbbinamento { url: "annullato".into(), scade_s: 300 });
            assert!(s.qr.is_none());
            assert_eq!(s.chiesto.is_some(), riprova);
        }
        s.applica(&Evento::QrAbbinamento { url: "nuovo".into(), scade_s: 300 });
        assert_eq!(s.qr.unwrap().url, "nuovo");
    }

    #[test]
    fn qr_arrivato_o_ponte_spento_annullano_la_scadenza() {
        let inizio = Instant::now();
        let dopo = inizio + Duration::from_secs(30);
        let mut s = StatoTelefono::default();
        s.chiedi_qr(inizio);
        s.applica(&Evento::QrAbbinamento { url: "jarvisccode://abbina?prova".into(), scade_s: 300 });
        assert!(!s.attesa_qr_scaduta(dopo));
        s.chiedi_qr(inizio);
        assert!(s.qr.is_none());
        s.applica(&Evento::StatoTelefono { attivo: false, relay: String::new(), acceso: false, errore: None });
        assert!(!s.attesa_qr_scaduta(dopo));
        assert_eq!(s.qr_in_volo, 0);
    }

    #[test]
    fn qr_quadrato() {
        let (w, m) = moduli_qr("jarvisccode://abbina?v=1&nodo=abcdef0123456789&invito=00112233445566778899aabbccddeeff").expect("QR");
        assert_eq!(m.len(), w * w);
        assert!(w >= 21);
        assert!(m.iter().any(|x| *x));
        assert!(m.iter().any(|x| !*x));
        // L'angolo in alto a sinistra è un riquadro di posizione: scuro.
        assert!(m[0]);
    }

    #[test]
    fn date_leggibili() {
        // 20/12/2026 14:02:00 UTC.
        let ora = 1_797_775_320;
        assert_eq!(quando_con(ora, ora, 0), "oggi alle 14:02");
        assert_eq!(quando_con(ora - 14 * 3600 - 2 * 60, ora, 0), "oggi alle 0:00");
        let mezzanotte = ora - 14 * 3600 - 2 * 60;
        assert_eq!(quando_con(mezzanotte - 86_400 + 9 * 3600 + 5 * 60, ora, 0), "ieri alle 9:05");
        assert_eq!(quando_con(ora - 2 * 86_400, ora, 0), "il 18/12");
        assert_eq!(quando_con(ora - 12 * 86_400, ora, 0), "l'8/12");
        assert_eq!(quando_con(ora - 400 * 86_400, ora, 0), "il 15/11/2025");
        // Con lo scarto del fuso: alle 23:30 UTC a Roma (+1) è già domani.
        let tardi = ora + 9 * 3600 + 28 * 60;
        assert_eq!(quando_con(tardi, tardi, 3600), "oggi alle 0:30");
        assert_eq!(quando_con(ora, tardi, 3600), "ieri alle 15:02");
        // Il fuso del sistema non rompe niente.
        assert!(quando(ora, ora).starts_with("oggi alle "));
    }

    #[test]
    fn interruttore_nella_barra() {
        let mut t = StatoTelefono::default();
        assert_eq!(etichetta_ponte(&t).0, "📱 spento");
        t.attivo = true;
        assert_eq!(etichetta_ponte(&t).0, "📱 avvio…");
        t.errore = Some("manca il diritto".into());
        assert_eq!(etichetta_ponte(&t).0, "📱 errore");
        (t.acceso, t.errore) = (true, None);
        assert_eq!(etichetta_ponte(&t).0, "📱 acceso");
        let mut d = disp("iPhone");
        d.collegato = true;
        t.dispositivi = vec![d, disp("Pixel")];
        assert_eq!(etichetta_ponte(&t), ("📱 1".to_string(), VERDE, "Telefoni collegati adesso. Clic per spegnere il ponte: si scollegano subito"));
    }

    #[test]
    fn ultime_azioni_del_telefono() {
        let ora = adesso();
        let mut d = disp("iPhone");
        assert!(righe_azioni(&d, ora).is_empty());
        d.azioni = (0..8).map(|i| protocollo::AzioneDispositivo { quando: ora, testo: format!("ha consentito Bash in p{i}") }).collect();
        let r = righe_azioni(&d, ora);
        assert_eq!(r.len(), AZIONI_MOSTRATE);
        assert!(r[0].starts_with("ha consentito Bash in p0, oggi alle "), "{}", r[0]);
    }
}
