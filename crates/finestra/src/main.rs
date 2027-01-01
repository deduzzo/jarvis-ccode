//! Jarvis CCode: la finestra. Disegna le sessioni del custode come mosaico di terminali veri e
//! manda al custode tasti e comandi. Non possiede terminali: si può chiudere e riaprire.

mod affianca;
mod aree;
mod attese;
mod aspetto;
mod benvenuto;
mod bersaglio;
mod collegamento;
mod comandi;
mod coordinatore_vista;
mod decisioni_vista;
mod deploy_vista;
mod disposizione;
mod fascia;
mod foto_mockup;
mod pulizia_vista;
mod lavoro;
mod locali_vista;
mod link;
mod lucchetto;
mod separata;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod livello;
mod editor;
mod griglia;
mod ibernazione;
mod impostazioni;
mod mockup;
mod mosaico_vista;
mod pagina;
mod pannello;
mod pannello_mockup;
mod powerline;
mod progetto_nuovo;
#[cfg(all(test, debug_assertions))]
mod prove_disposizione;
mod ricerca;
mod sovrapposta;
mod sox_vista;
mod striscia;
mod in_chat;
mod richieste;
mod tasti;
mod temi;
mod suggerimento;
mod consiglio;
mod terminali;
mod trascina;
mod aggiornamenti;
mod novita;
mod aggiornamento_vista;
mod retro;
mod scelta_vista;
mod scorciatoie;
mod revisioni_vista;
mod telefono_vista;
// La vista web dei mockup: WKWebView su macOS; altrove per ora un avviso nel pannello.
#[cfg(target_os = "macos")]
mod vista_web;
#[cfg(not(target_os = "macos"))]
#[path = "vista_web_altri.rs"]
mod vista_web;
mod vicinanza;
mod zone;

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine as _;
use futures::StreamExt as _;
use gpui::{
    Animation, AnimationExt as _, App, Bounds, BoxShadow, ClipboardItem, Context, ElementInputHandler,
    EntityInputHandler, ExternalPaths, FocusHandle, FontWeight, HighlightStyle, KeyBinding, KeyDownEvent, Menu, MenuItem,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, ScrollDelta, ScrollEvent, SharedString,
    UTF16Selection, Window, WindowBounds, WindowOptions, actions, canvas, div, font, point, prelude::*, px, rgb,
    size,
};
use gpui_platform::application;
use mosaico::{Posto, Rett};
use protocollo::{Evento, Info, Richiesta, TipoRichiesta};

use collegamento::{Arrivo, Collegamento};
use griglia::{Griglia, Punto};
use impostazioni::Impostazioni;
use mosaico_vista::Fermo;
use pannello::{Pannello, Voce};

actions!(regia, [ApriImpostazioni, Esci, Chiudi, Nuova, NuovaLocale, ChiudiSessione, Cerca, Salva, Dettatura, SospendiOra, RiavviaTutte, ChiudiTutte, Decisioni, Guida, Novita, ConfigurazioneIniziale]);

/// Spazio attorno al mosaico: lascia vedere il sollevamento anche sui bordi della finestra.
const MARGINE: f32 = 8.0;
/// Altezza della barra di ricerca in alto.
const BARRA_H: f32 = 30.0;
/// Spazio riservato a Ingrandisci e Riduci anche quando rimane solo il titolo.
const PULSANTE_PRIMO_PIANO_W: f32 = 26.;
/// Quanto la tessera in primo piano sborda oltre il suo spazio, a sollevamento completo.
const SOLLEVO: f32 = 6.0;
/// Durata dello spostamento delle tessere, in secondi.
const DURATA_CORSA: f32 = 0.18;

/// Il bordo di una tessera non attiva sotto il puntatore.
fn bordo_sotto(t: &temi::Tema) -> u32 {
    temi::mescola(t.bordo, t.bordo_attivo, 0.5)
}

/// `~/Library/Application Support/jarvis-ccode`, o `REGIA_DATI`.
fn dati() -> PathBuf {
    if let Some(d) = std::env::var_os("REGIA_DATI") {
        return PathBuf::from(d);
    }
    sistema::cartelle::dati(&sistema::cartelle::casa())
}

pub struct Tessera {
    info: Info,
    griglia: Griglia,
    /// Ultime dimensioni mandate al custode.
    inviate: (u16, u16),
    /// Scorrimento del trackpad non ancora arrivato a una riga intera.
    resto: f32,
    /// Righe già pronte per GPUI, ricostruite solo quando il custode le cambia.
    cache: Vec<Option<RigaPronta>>,
    /// Ultime misure: sottoagenti, CPU %, memoria MB, Docker.
    misure: Option<(u32, f32, u32, bool)>,
    /// Appesi: processi, sottoagenti, già chiesto alla sessione.
    appesi: (u32, u32, bool),
    /// Allarmi fissi: contesto alto (%) e minuti senza progressi.
    attenzione: (Option<u8>, Option<u32>),
    /// Il tema con cui sono fatte le righe in cache.
    cache_tema: String,
    /// Persistenza dell'effetto retrò: il testo di prima e quando è cambiato.
    scia: Option<(Vec<SharedString>, Instant)>,
}

type RigaPronta = (SharedString, Vec<(Range<usize>, HighlightStyle)>, Vec<powerline::Segno>);

impl Tessera {
    fn nuova(info: Info) -> Self {
        Tessera { info, griglia: Griglia::default(), inviate: (0, 0), resto: 0., cache: Vec::new(), misure: None, appesi: (0, 0, false), attenzione: (None, None), cache_tema: String::new(), scia: None }
    }
}

/// Che cosa si aspetta dopo aver chiesto un'apertura: l'id si sa già solo riprendendo.
enum Attesa {
    Cartella(PathBuf),
    Sessione(u64),
}

/// Un modello locale può metterci minuti a caricarsi.
const ATTESA_APERTURA: Duration = Duration::from_secs(300);

pub struct Finestra {
    tessere: Vec<Tessera>,
    coll: Collegamento,
    collegato: bool,
    attivo: Option<u64>,
    primo_piano: mosaico_vista::PrimoPiano,
    /// La scelta del primo piano già comunicata al custode su questo collegamento.
    ingrandita_inviata: Option<u64>,
    /// La tastiera passa subito alla tessera, la disposizione cambia quando si rilascia il tasto.
    clic_premuto: bool,
    /// Dov'è il mouse nella finestra principale e da quando non si muove.
    puntatore: Option<(gpui::Point<Pixels>, Instant)>,
    /// Chi sta accanto alla sessione scelta.
    vicinanza: vicinanza::Vicinanza,
    zone_sveglia: Option<Instant>,
    /// La tessera del primo clic su una barra: il secondo vale per lei anche se si è spostata.
    primo_clic_barra: Option<u64>,
    /// Il primo clic ha scelto questa tessera, che si è spostata a sinistra.
    scelta_col_clic: Option<u64>,
    /// La tessera a sinistra, a tutta altezza: l'ultima attiva nel mosaico.
    a_sinistra: Option<u64>,
    /// Le sessioni chieste da questa finestra e non ancora aperte.
    da_attivare: Vec<(Attesa, Instant)>,
    /// Per sessione: che cosa mostra il suo riquadro, dove, e da quando.
    scelte_comparse: HashMap<u64, (scelta_vista::Chiave, Instant)>,
    pila_attese: attese::Pila,
    /// Chi aspetta l'utente, dalla più vecchia, com'è in questo disegno.
    attese: Vec<(attese::Attesa, Instant)>,
    /// Tessera in cui si sta scrivendo: tiene il suo rettangolo finché non si invia.
    fermo: Fermo,
    /// La sessione tenuta ferma che il custode conosce: il coordinatore non vi scrive.
    ferma_inviata: Option<u64>,
    /// Ultimi progetti trovati dalla ricerca.
    trovati: Vec<protocollo::ProgettoInfo>,
    /// Domande del coordinatore in attesa: numero, sessione che chiede, progetto, motivo.
    domande: Vec<(u64, u64, String, String)>,
    /// Sessioni nella pila delle ferme, dall'ultima entrata.
    pila: ricerca::PilaVista,
    standby: ricerca::StandbyVista,
    /// Permessi e domande di Claude aperti.
    richieste: richieste::RichiesteVista,
    in_chat: in_chat::InChat,
    /// Ultime risorse del Mac e delle sessioni.
    risorse: Option<Risorse>,
    /// L'elenco «Da fare» è aperto.
    da_fare_aperto: bool,
    /// Mockup delle sessioni e quello in vista.
    mockup: mockup::MockupVista,
    /// La vista web del pannello del mockup, solo mentre è aperto.
    web: Option<vista_web::VistaWeb>,
    confronto: Option<affianca::Confronto>,
    #[cfg(feature = "foto")]
    prova_affianca: Option<tempfile::TempDir>,
    /// Ultimo indirizzo che la vista web ha rifiutato.
    rifiutato: Option<String>,
    /// La tastiera torna al mosaico al prossimo disegno (la vista web è stata tolta).
    rifocalizza: bool,
    /// Editor, immagine, guida o pagina sopra il mosaico.
    sopra: Option<sovrapposta::Sopra>,
    /// I terminali di servizio, l'ultimo davanti.
    liberi: Vec<terminali::Libero>,
    fuoco_terminale: terminali::Fuoco,
    /// Quando si è chiesto l'ultimo, finché non arriva.
    libero_chiesto: Option<Instant>,
    /// Questa finestra ha chiesto un terminale libero e lo aspetta.
    libero_atteso: bool,
    /// Il terminale con un deploy in corso di cui si è chiesta la chiusura una volta.
    terminale_da_chiudere: Option<u64>,
    /// Un terminale di accesso annunciato e non ancora arrivato, con la sessione che lo chiede.
    accesso_atteso: Option<(u64, u64)>,
    /// Chiuso con ⌘W prima che arrivasse: appena arriva si chiude.
    libero_annullato: bool,
    /// Compito, attività, consiglio e tag di ogni sessione.
    schede: HashMap<u64, protocollo::Scheda>,
    /// Prompt proposti dal coordinatore, per numero.
    proposte: HashMap<u64, protocollo::InfoProposta>,
    /// La proposta aperta in una scheda, e da quando.
    suggerimento_aperto: Option<(u64, std::time::Instant)>,
    /// I riquadri al centro chiusi senza rispondere: per sessione, tipo e numero della richiesta.
    scelte_chiuse: std::collections::HashMap<u64, (&'static str, u64)>,
    /// La sessione con il consiglio aperto in una scheda, e da quando.
    consiglio_aperto: Option<(u64, std::time::Instant)>,
    /// Le sessioni in cui l'utente ha scritto senza inviare.
    scrive_in: std::collections::HashSet<u64>,
    /// Il coordinatore: modo, voce e id della sua sessione se è viva.
    coord: (protocollo::ModoCoordinatore, bool, Option<u64>),
    /// «Spegni» premuto una volta nella barra del coordinatore: aspetta la conferma.
    spegni_coord: bool,
    /// Discussioni fra sessioni, per numero.
    discussioni: std::collections::BTreeMap<u64, protocollo::InfoDiscussione>,
    /// I deploy chiesti dalle sessioni, e da quando sono come si vedono.
    deploy: std::collections::BTreeMap<u64, (protocollo::InfoDeploy, Instant)>,
    /// Il tag che filtra il mosaico (un clic nella fascia del coordinatore).
    filtro_tag: Option<String>,
    /// I temi disponibili e quello in uso.
    pub(crate) temi: Vec<temi::Tema>,
    pub(crate) tema: temi::Tema,
    /// Effetto retrò: immagini del profilo, costo misurato, risveglio per l'animazione.
    /// Immagini dell'effetto per profilo e colore: ogni terminale può averne uno suo.
    retro_imm: Vec<retro::Immagini>,
    pub(crate) retro_pesante: bool,
    pub(crate) retro_costo: f32,
    retro_t0: Instant,
    retro_sveglia: bool,
    /// Il ritmo chiesto dall'animazione nell'ultimo fotogramma, in ms.
    retro_passo: Option<u32>,
    /// ⌘Q in attesa della scelta sull'editor modificato.
    pub(crate) uscendo: bool,
    dialogo: Option<ibernazione::Dialogo>,
    interrotte: std::collections::HashSet<u64>,
    bozze: HashMap<u64, String>,
    /// Il pannello «Pulizia Docker», se aperto.
    pulizia: Option<pulizia_vista::PuliziaVista>,
    decisioni: Option<decisioni_vista::DecisioniVista>,
    /// Il pannello «Nuova sessione locale», se aperto.
    locali: Option<locali_vista::LocaliVista>,
    /// La configurazione iniziale, se aperta (primo avvio o menu Aiuto).
    benvenuto: Option<benvenuto::Benvenuto>,
    /// Il nome del progetto nuovo («+» in alto), se lo si sta scrivendo.
    nuovo: Option<benvenuto::NuovoProgetto>,
    /// Il telefono: ponte, QR, abbinamenti da confermare, dispositivi.
    telefono: telefono_vista::StatoTelefono,
    /// Il pannello del telefono, se aperto.
    telefono_aperto: Option<telefono_vista::PannelloTelefono>,
    /// C'è già un ridisegno chiesto per il conto alla rovescia del QR o per l'esito.
    telefono_sveglia: bool,
    /// Proposta o installazione di SoX in corso, per la dettatura.
    sox: Option<sox_vista::Sox>,
    /// La tessera con il menu «Questo terminale» aperto.
    aspetto_aperto: Option<u64>,
    /// Revisioni chieste dal coordinatore, per tessera.
    revisioni: revisioni_vista::Revisioni,
    /// Una versione nuova di Jarvis CCode, da GitHub.
    aggiornamento: Option<aggiornamenti::Stato>,
    /// Il controllo fatto aprendo le Novità, quando non c'è un aggiornamento da mostrare.
    verifica: Option<aggiornamento_vista::Verifica>,
    /// L'effetto retrò era in uso al fotogramma prima (per far ripartire la misura).
    retro_era_in_uso: bool,
    /// La ricerca aperta da «Pila (N)»: mostra solo le sessioni nella pila.
    solo_pila: bool,
    /// Ricerca aperta: campo e risultato scelto.
    ricerca: Option<(ricerca::Campo, usize)>,
    /// La sessione attiva che il custode conosce.
    attiva_inviata: Option<Option<u64>>,
    /// Per ogni tessera: da dove parte, dove va e quando è partito lo spostamento.
    corsa: HashMap<u64, (Rett, Rett, Instant)>,
    /// Cmd+W premuto su questa sessione: si aspetta la conferma.
    da_chiudere: Option<u64>,
    /// Cresce a ogni cambio di tessera attiva: fa ripartire l'animazione del sollevamento.
    generazione: usize,
    rett: HashMap<u64, Rett>,
    /// Dove ogni tessera è disegnata ora (durante uno spostamento non coincide con `rett`).
    visto: HashMap<u64, Rett>,
    /// La disposizione tiene conto anche dei minimi legati al testo.
    disposizione: Option<disposizione::Disposizione>,
    gesto: Option<disposizione::Gesto>,
    menu_coord: Option<gpui::AnyWindowHandle>,
    distacco: separata::Distacco,
    /// Testo composto in corso (tasti morti, metodi di immissione) e la sessione in cui è iniziato.
    marcato: Option<(u64, String)>,
    /// Sessione in cui è stato premuto l'ultimo tasto non ripetuto.
    premuto: Option<u64>,
    /// Testo selezionato com'era sullo schermo quando lo si è selezionato.
    sel_testo: String,
    celle: HashMap<u64, (f32, f32)>,
    rett_generazione: usize,
    attivo_visibile: bool,
    titolo_h: f32,
    pub(crate) ancora: Option<(u64, Punto)>,
    selezione: Option<(u64, Punto, Punto)>,
    /// Il link su cui è cominciato il clic.
    link_premuto: Option<(u64, link::Link)>,
    /// Il coordinatore e dove comincia il suo testo nella finestra che lo mostra.
    testo_coord: Option<(u64, f32, f32)>,
    pub(crate) carattere: SharedString,
    pub(crate) caratteri: Vec<SharedString>,
    pub(crate) imp: Impostazioni,
    file_imp: PathBuf,
    /// Misura effettiva da cui partono A− e A+ anche in automatico.
    carattere_coord: f32,
    /// Riferimento per il coordinatore anche quando è nella finestra separata.
    carattere_mosaico: f32,
    pub(crate) pannello: Option<Pannello>,
    pub(crate) aperture: usize,
    fuoco: FocusHandle,
    avviso: Option<(String, Instant)>,
    /// La tessera che il coordinatore vuole mostrare (mai attiva da sola).
    evidenza: mosaico_vista::Evidenza,
    fotogrammi: u32,
    speso: Duration,
    da: Instant,
}

/// Stato «sollevato» della tessera attiva, con `e` da 0 a 1.
/// Il riquadro della tessera sollevata: di lato cresce di `SOLLEVO`, in verticale solo fino al
/// bordo del suo posto (lo spazio fra le tessere), così non copre la barra del titolo di quella
/// sopra o sotto.
fn riquadro_sollevato(r: Rett, e: f32) -> (Rett, f32, f32) {
    let d = SOLLEVO * e;
    let dv = SOLLEVO.min(2.) * e;
    (Rett { x: r.x + 2. - d, y: r.y + 2. - dv, w: r.w - 4. + 2. * d, h: r.h - 4. + 2. * dv }, d, dv)
}

/// `alone` è 1 mentre la tessera vola al suo posto: un contorno acceso la fa seguire con gli occhi.
fn solleva(el: gpui::Div, r: Rett, e: f32, alone: f32) -> gpui::Div {
    let (q, d, dv) = riquadro_sollevato(r, e);
    let nero = |a: f32| gpui::hsla(0., 0., 0., a * e);
    el.left(px(q.x))
        .top(px(q.y))
        .w(px(q.w))
        .h(px(q.h))
        .px(px(d))
        .py(px(dv))
        .shadow(vec![
            // Luce dall'alto a sinistra. Ombra di contatto, vicina e netta.
            BoxShadow { color: nero(0.55), offset: point(px(3. * e), px(4. * e)), blur_radius: px(8.), spread_radius: px(0.), inset: false },
            // Ombra lontana, ampia e morbida: dà l'altezza.
            BoxShadow { color: nero(0.48), offset: point(px(10. * e), px(14. * e)), blur_radius: px(28.), spread_radius: px(0.), inset: false },
            BoxShadow { color: gpui::hsla(0.47, 0.68, 0.62, 0.55 * alone), offset: point(px(0.), px(0.)), blur_radius: px(34.), spread_radius: px(0.), inset: false },
            BoxShadow { color: gpui::hsla(0.47, 0.68, 0.62, alone), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2. * alone), inset: false },
            // Appena un alone del colore del bordo.
            BoxShadow { color: gpui::hsla(0.47, 0.7, 0.6, 0.06 * e), offset: point(px(0.), px(0.)), blur_radius: px(16.), spread_radius: px(1.), inset: false },
            // Filo di luce sul bordo alto.
            BoxShadow { color: gpui::hsla(0., 0., 1., 0.10 * e), offset: point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true },
        ])
}

/// Riga pronta per GPUI: testo e stili per intervalli di byte, senza sovrapposizioni.
fn riga_stilizzata(
    l: &protocollo::Linea,
    sel: Option<Range<usize>>,
    cursore: Option<usize>,
    link: &[(Range<usize>, bool)],
    tema: &temi::Tema,
) -> RigaPronta {
    let n = l.t.chars().count();
    // Il testo predefinito lo dà il contenitore: qui solo ciò che ne differisce.
    let base = (tema.testo, None, false, false);
    let mut stile: Vec<(u32, Option<u32>, bool, bool)> = vec![base; n];
    for t in &l.s {
        let (fg, bg) = (tema.risolvi(t.fg), t.bg.map(|b| tema.risolvi(b)));
        let fg = if t.tenue { temi::mescola(fg, bg.unwrap_or(tema.tessera), 0.5) } else { fg };
        let k = (fg, bg, t.grassetto, false);
        for s in stile.iter_mut().take((t.a as usize).min(n)).skip(t.da as usize) {
            *s = k;
        }
    }
    // Un comando ha anche un fondo: si vede che si avvia, e non è un indirizzo.
    let fondo = temi::mescola(tema.tessera, tema.bordo_attivo, 0.28);
    for (r, comando) in link {
        for s in stile.iter_mut().take(r.end.min(n)).skip(r.start) {
            s.3 = true;
            if *comando {
                s.1 = Some(fondo);
            }
        }
    }
    if let Some(r) = sel {
        for s in stile.iter_mut().take(r.end.min(n)).skip(r.start) {
            *s = (tema.tessera, Some(tema.selezione), s.2, s.3);
        }
    }
    if let Some(c) = cursore.filter(|c| *c < n) {
        stile[c] = (tema.tessera, Some(tema.cursore), stile[c].2, stile[c].3);
    }
    let testo = powerline::senza_segni(&l.t);
    let byte: Vec<usize> = testo.char_indices().map(|(b, _)| b).chain(std::iter::once(testo.len())).collect();
    let segni = l
        .t
        .chars()
        .enumerate()
        .filter(|(_, c)| powerline::disegnato(*c))
        .map(|(i, segno)| powerline::Segno { byte: byte[i], segno, colore: stile[i].0 })
        .collect();
    let mut hl = Vec::new();
    let mut i = 0;
    while i < n {
        let k = stile[i];
        let mut j = i + 1;
        while j < n && stile[j] == k {
            j += 1;
        }
        if k != base {
            hl.push((
                byte[i]..byte[j],
                HighlightStyle {
                    color: Some(rgb(k.0).into()),
                    background_color: k.1.map(|b| rgb(b).into()),
                    font_weight: k.2.then_some(FontWeight::BOLD),
                    underline: k.3.then(|| gpui::UnderlineStyle { thickness: px(1.), ..Default::default() }),
                    ..Default::default()
                },
            ));
        }
        i = j;
    }
    (testo.into(), hl, segni)
}

impl Finestra {
    fn rapporto_carattere(&self, window: &Window) -> f32 {
        let fid = window.text_system().resolve_font(&font(self.carattere.clone()));
        // Larghezza di un carattere per punto di dimensione: dipende dal font scelto.
        window
            .text_system()
            .em_advance(fid, px(100.))
            .map(|a| f32::from(a) / 100.)
            .ok()
            .filter(|r| r.is_finite() && (0.3..=1.2).contains(r))
            .unwrap_or(0.6)
    }

    fn nel_mosaico(&self) -> Vec<u64> {
        self.tessere
            .iter()
            .filter(|t| !self.pila.contiene(t.info.id) && !self.standby.contiene(t.info.id) && !t.info.coordinatore)
            .map(|t| t.info.id)
            .collect()
    }

    fn tessera(&self, id: u64) -> Option<&Tessera> {
        self.tessere.iter().find(|t| t.info.id == id)
    }

    /// I comandi del menu «Sessione» devono avere un destinatario in vista.
    fn attiva_in_vista(&self) -> Option<u64> {
        self.attivo.filter(|_| self.attivo_visibile && !self.mosaico_coperto() && !self.tastiera_ai_terminali())
    }

    fn mosaico_coperto(&self) -> bool {
        self.sopra.is_some()
            || self.pannello.is_some()
            || self.ricerca.is_some()
            || self.pulizia.is_some()
            || self.decisioni.is_some()
            || self.locali.is_some()
            || self.benvenuto.is_some()
            || self.nuovo.is_some()
            || self.telefono_aperto.is_some()
            || !self.telefono.attese.is_empty()
            || self.mockup.in_vista.is_some()
            || self.mockup.sospeso.is_some()
    }

    /// Icone della barra del titolo: appesi rimasti, Docker, CPU e memoria. In una tessera
    /// stretta o ridotta al titolo solo ciò che chiede attenzione.
    fn strumenti(t: &Tessera, larga: bool) -> gpui::Div {
        let mut d = div().flex_none().flex().gap_2();
        // Contesto alto e sessione bloccata: sempre, anche nella tessera più stretta.
        if let Some(pct) = t.attenzione.0 {
            d = d.child(div().text_color(rgb(mosaico_vista::CALDO)).child(format!("◔ {pct}%")));
        }
        if let Some(min) = t.attenzione.1 {
            d = d.child(div().text_color(rgb(mosaico_vista::CALDO)).child(format!("⏸\u{FE0E} {min} min")));
        }
        let (processi, agenti_appesi, chiesto) = t.appesi;
        if chiesto {
            let n = processi + agenti_appesi;
            d = d.child(div().text_color(rgb(mosaico_vista::CALDO)).child(format!("⚠\u{FE0E} {n}")));
        }
        let Some((_, cpu, mb, docker)) = t.misure else { return d };
        if docker {
            d = d.child(div().child("🐳"));
        }
        let calda_cpu = cpu > mosaico_vista::CPU_ALTA;
        let calda_mem = mb > mosaico_vista::MEMORIA_ALTA_MB;
        if larga || calda_cpu {
            d = d.child(
                div().text_color(rgb(mosaico_vista::colore_cpu(cpu))).child(format!("⚙\u{FE0E} {:.0}%", cpu.max(0.))),
            );
        }
        if larga || calda_mem {
            d = d.child(
                div()
                    .text_color(rgb(mosaico_vista::colore_memoria(mb)))
                    .child(format!("▦ {}", mosaico_vista::formato_memoria(mb))),
            );
        }
        d
    }

    fn apri_ricerca(&mut self, cx: &mut Context<Self>) {
        if self.pannello.is_none() && self.mockup.in_vista.is_none() && self.benvenuto.is_none() && self.nuovo.is_none() {
            self.ricerca = Some((ricerca::Campo::default(), 0));
            self.solo_pila = false;
            self.fermo.libera();
            self.cerca(cx);
        }
    }

    fn cerca(&mut self, cx: &mut Context<Self>) {
        if let Some((campo, _)) = &self.ricerca {
            self.coll.manda(Richiesta::Cerca { testo: campo.testo.clone() });
        }
        cx.notify();
    }

    fn voci_ricerca(&self) -> Vec<ricerca::Voce> {
        let Some((campo, _)) = &self.ricerca else { return Vec::new() };
        let aperte: Vec<ricerca::Aperta> =
            self.tessere.iter().map(|t| (t.info.id, t.info.nome.as_str(), self.pila.contiene(t.info.id))).collect();
        let mut voci = ricerca::unisci(&campo.testo, &aperte, &self.standby, &self.trovati);
        if self.solo_pila {
            voci.retain(|v| matches!(v, ricerca::Voce::Pila { .. } | ricerca::Voce::Standby { .. }));
        }
        voci
    }

    /// Porta in primo piano una sessione (riprendendola dalla pila) o apre un progetto.
    fn scegli(&mut self, voce: ricerca::Voce, cx: &mut Context<Self>) {
        match voce {
            ricerca::Voce::Sessione { id, .. } => self.attiva(id),
            ricerca::Voce::Pila { id, .. } => {
                self.coll.manda(Richiesta::Riprendi { id });
                self.pila.evento(id, false);
                self.attiva(id);
            }
            // Riprende con lo stesso id: la tessera torna con `Aperta`.
            ricerca::Voce::Standby { id, .. } => self.chiedi_apertura(Richiesta::Riprendi { id }),
            ricerca::Voce::Progetto { cartella, .. } => self.chiedi_apertura(Richiesta::Apri { cartella }),
        }
        self.ricerca = None;
        cx.notify();
    }

    /// Un tasto mentre la ricerca ha il fuoco. `true` se l'ha usato; il testo arriva dal
    /// gestore dell'immissione (accenti e composizione compresi).
    fn tasto_ricerca(&mut self, tasto: &str, cmd: bool, cx: &mut Context<Self>) -> bool {
        let n = self.voci_ricerca().len();
        let Some((campo, scelta)) = self.ricerca.as_mut() else { return false };
        match (tasto, cmd) {
            ("v", true) => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    campo.inserisci(&t.replace(['\n', '\r'], " "));
                    *scelta = 0;
                    self.cerca(cx);
                }
            }
            // ⌘↩: una sessione in sola lettura nella cartella scelta, anche se ne ha già una in scrittura.
            ("enter", true) => {
                let i = *scelta;
                let cartella = match self.voci_ricerca().into_iter().nth(i) {
                    Some(ricerca::Voce::Progetto { cartella, .. }) => Some(cartella),
                    Some(ricerca::Voce::Sessione { id, .. } | ricerca::Voce::Pila { id, .. }) => self.tessera(id).map(|t| t.info.cartella.clone()),
                    _ => None,
                };
                if let Some(cartella) = cartella {
                    self.chiedi_apertura(Richiesta::ApriSolaLettura { cartella });
                    self.ricerca = None;
                }
            }
            (_, true) => return false,
            ("backspace", _) => {
                campo.cancella_indietro();
                *scelta = 0;
                self.cerca(cx);
            }
            ("left", _) => campo.sinistra(),
            ("right", _) => campo.destra(),
            ("up", _) => *scelta = scelta.saturating_sub(1),
            ("down", _) => *scelta = (*scelta + 1).min(n.saturating_sub(1)),
            ("enter", _) => {
                let i = *scelta;
                if let Some(v) = self.voci_ricerca().into_iter().nth(i) {
                    self.scegli(v, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Sceglie la cartella dei progetti (Finder), la salva e la manda al custode.
    fn scegli_cartella_progetti(&mut self, cx: &mut Context<Self>) {
        let scelta = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Usa come cartella dei progetti".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut scelte))) = scelta.await
                && let Some(cartella) = scelte.pop()
            {
                let _ = this.update(cx, |this, cx| {
                    let casa = sistema::cartelle::casa();
                    this.imposta_cartella_progetti(impostazioni::con_tilde(&cartella, &casa), cx);
                });
            }
        })
        .detach();
    }

    /// La barra in alto: ricerca e pila; con la ricerca aperta, i risultati sotto.
    fn barra(&self, vw: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let aperta = self.ricerca.is_some();
        let (testo, cursore, scelta) = match &self.ricerca {
            Some((c, s)) => (c.testo.clone(), c.cursore, *s),
            None => (String::new(), 0, 0),
        };
        let campo = if aperta {
            let (prima, dopo) = testo.split_at(cursore);
            div().flex().child(div().child(prima.to_string())).child(div().w(px(1.5)).h(px(16.)).bg(rgb(0x5ee0d0))).child(div().child(dopo.to_string()))
        } else {
            div().text_color(rgb(0x7f8ea8)).child(scorciatoie::etichetta("Cerca progetti e sessioni   ⌘K").into_owned())
        };
        let n_pila = self.pila.quante() + self.standby.quante();
        let n_da_fare = self.richieste.quante() + self.domande.len() + self.mockup.quanti() + self.discussioni.values().filter(|d| !d.confermata).count()
            + self.tessere.iter().filter(|t| self.deploy_da_decidere(t.info.id).is_some()).count()
            + self.decisioni_nel_testo().count();
        let (in_corso, in_standby) = self.lavori();
        let lavori = in_corso.len() + in_standby.len();
        let larga = (vw - 2. * MARGINE).max(0.);
        let barra = div()
            .absolute()
            .left(px(MARGINE))
            .top(px(MARGINE))
            .w(px(larga))
            .h(px(BARRA_H))
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .rounded_md()
            .bg(rgb(0x10213b))
            .border_1()
            .border_color(rgb(if aperta { 0x5ee0d0 } else { 0x294366 }))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            // La cartella dei progetti, sempre in vista: un clic la cambia.
            .child(
                div()
                    .flex_none()
                    .id("cartella-progetti")
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(0xc8d3e6))
                    .cursor_pointer()
                    .child(format!("📁 {}", self.imp.etichetta_cartelle()))
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Cartella dei progetti: qui Jarvis CCode cerca i progetti. Clic per cambiarla".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.scegli_cartella_progetti(cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            // Il progetto nuovo: una cartella vuota qui dentro, poi la scelta del terminale.
            .child(
                div()
                    .flex_none()
                    .id("progetto-nuovo")
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(0x5ee0d0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child("+")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Progetto nuovo".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.apri_nuovo_progetto(cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(div().flex_1().overflow_hidden().child(campo).cursor_text().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.apri_ricerca(cx);
                    cx.stop_propagation();
                }),
            ))
            .child({
                let n = self.quanti_terminali();
                div()
                    .id("terminali")
                    .debug_selector(|| "terminali".into())
                    .role(gpui::Role::Button)
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(if n > 0 { 0x5ee0d0 } else { 0xc8d3e6 }))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(if n > 0 { format!("▣ Terminale ({n})") } else { "▣ Terminale".into() })
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("I terminali di servizio: la tua shell, fuori dalle sessioni".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.mostra_terminali(window, cx);
                        }),
                    )
            })
            .children((n_pila > 0).then(|| {
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(0xc8d3e6))
                    .cursor_pointer()
                    .child(format!("Pila ({n_pila})"))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.apri_ricerca(cx);
                            this.solo_pila = true;
                            cx.stop_propagation();
                        }),
                    )
            }))
            .children((n_da_fare + lavori > 0).then(|| {
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(if self.da_fare_aperto { 0x5a4220 } else { 0x3a2c18 }))
                    .text_color(rgb(mosaico_vista::CALDO))
                    .cursor_pointer()
                    .child(if n_da_fare > 0 { format!("Da fare ({n_da_fare})") } else { "In corso".to_string() })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.da_fare_aperto = !this.da_fare_aperto;
                            this.ricerca = None;
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
            }))
            // Il ponte del telefono: acceso o spento con un clic, come nelle impostazioni.
            .child({
                let (testo, colore, aiuto) = telefono_vista::etichetta_ponte(&self.telefono);
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(colore))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(testo)
                    .id("ponte-telefono")
                    .tooltip(move |_, cx| cx.new(|_| Suggerimento(aiuto.into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.ricerca = None;
                            this.da_fare_aperto = false;
                            this.interruttore_telefono(cx);
                            cx.stop_propagation();
                        }),
                    )
            })
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(0xc8d3e6))
                    .cursor_pointer()
                    .child("Guida")
                    .id("guida")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento(scorciatoie::etichetta("La guida di Jarvis CCode (⌘?)").into_owned().into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.ricerca = None;
                            this.da_fare_aperto = false;
                            this.apri_guida(window, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .bg(rgb(0x1a2f52))
                    .text_color(rgb(0xc8d3e6))
                    .cursor_pointer()
                    .child("Docker")
                    .id("pulizia-docker")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Pulizia Docker: risorse lasciate dalle sessioni chiuse".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.ricerca = None;
                            this.da_fare_aperto = false;
                            this.apri_pulizia(cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .children(self.segno_aggiornamento(cx))
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .rounded_sm()
                    .text_color(rgb(0x9fb0c8))
                    .cursor_pointer()
                    .child(concat!("v", env!("CARGO_PKG_VERSION")))
                    .id("versione")
                    .tooltip(|_, cx| cx.new(|_| Suggerimento("Novità di questa versione e delle precedenti".into())).into())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.ricerca = None;
                            this.da_fare_aperto = false;
                            this.apri_novita(window, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .children(self.risorse.as_ref().map(|r| self.striscia(r, cx)));
        let voci = self.voci_ricerca();
        let elenco = aperta.then(|| {
            div()
                .absolute()
                .left(px(MARGINE))
                .top(px(MARGINE + BARRA_H + 4.))
                .w(px(larga.min(720.)))
                .rounded_md()
                .bg(rgb(0x0f1c33))
                .border_1()
                .border_color(rgb(0x294366))
                .font_family(".SystemUIFont")
                .text_size(px(13.))
                .py_1()
                .children(if voci.is_empty() {
                    vec![div().px_3().py_1().text_color(rgb(0x7f8ea8)).child("Nessun risultato").into_any_element()]
                } else {
                    voci.into_iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let (segno, nome, nota) = match &v {
                                ricerca::Voce::Sessione { nome, .. } => ("●", nome.clone(), "sessione aperta".to_string()),
                                ricerca::Voce::Pila { nome, .. } => ("◐", nome.clone(), "nella pila: Invio per riprenderla".to_string()),
                                ricerca::Voce::Standby { nome, .. } => ("◌", nome.clone(), "in standby: Invio per riaprirla".to_string()),
                                ricerca::Voce::Progetto { nome, descrizione, .. } => ("○", nome.clone(), descrizione.clone()),
                            };
                            div()
                                .px_3()
                                .py_1()
                                .flex()
                                .gap_2()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .bg(rgb(if i == scelta { 0x1d3a63 } else { 0x0f1c33 }))
                                .cursor_pointer()
                                .child(div().flex_none().w(px(14.)).flex().justify_center().text_color(rgb(0x5ee0d0)).child(segno))
                                .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(nome))
                                .child(div().overflow_hidden().text_color(rgb(0x8b97ab)).child(nota))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.scegli(v.clone(), cx);
                                        cx.stop_propagation();
                                    }),
                                )
                                .into_any_element()
                        })
                        .collect()
                })
        });
        let da_fare = (self.da_fare_aperto && n_da_fare + lavori > 0).then(|| self.elenco_da_fare(larga, cx));
        div().child(barra).children(elenco).children(da_fare)
    }

    /// Memoria del Mac e delle sessioni, in una riga.
    /// Il profilo retrò scelto, o il predefinito.
    pub(crate) fn profilo_retro(&self) -> retro::Profilo {
        Self::profilo_di(self.imp.profilo_retro.as_deref())
    }

    /// Indice delle immagini dell'effetto per questo profilo e colore, create la prima volta.
    fn immagini_retro(&mut self, p: &retro::Profilo, luce: u32) -> usize {
        if let Some(i) = self.retro_imm.iter().position(|x| x.profilo == p.nome && x.luce == luce) {
            return i;
        }
        // Pochi insiemi alla volta: ognuno ha i suoi fotogrammi di rumore.
        if self.retro_imm.len() >= 8 {
            self.retro_imm.remove(0);
        }
        self.retro_imm.push(retro::immagini(p, luce));
        self.retro_imm.len() - 1
    }

    /// Il retrò è acceso da qualche parte: in generale o su un terminale.
    pub(crate) fn retro_in_uso(&self) -> bool {
        self.imp.retro != retro::Modo::Spento || self.imp.aspetti.values().any(|a| matches!(a.retro, aspetto::RetroSessione::Profilo(_)))
    }

    pub(crate) fn profilo_di(nome: Option<&str>) -> retro::Profilo {
        let p = retro::profili();
        let nome = nome.unwrap_or(retro::PREDEFINITO);
        p.iter().find(|x| x.nome == nome).or_else(|| p.iter().find(|x| x.nome == retro::PREDEFINITO)).cloned().unwrap_or_else(|| p[0].clone())
    }

    /// Memoria, processore, sessioni (nel mosaico, nella pila, in standby) e residui Docker, in
    /// una riga; il dettaglio nel suggerimento.
    fn striscia(&self, r: &Risorse, cx: &mut Context<Self>) -> impl IntoElement {
        static CORE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let libera = match r.libera_pct {
            0..=19 => 0xff8f8f,
            20..=34 => mosaico_vista::CALDO,
            _ => 0x7fd8a8,
        };
        let conti = striscia::Conti {
            cpu: self.tessere.iter().filter_map(|t| t.misure.map(|m| m.1)).sum(),
            core: *CORE.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get())),
            mosaico: self.tessere.iter().filter(|t| !self.pila.contiene(t.info.id) && !t.info.coordinatore).count(),
            pila: self.pila.quante(),
            standby: self.standby.quante(),
        };
        let t = striscia::testo(r, &conti);
        let dettaglio = t.dettaglio;
        let residui = t.residui.map(|testo| {
            div()
                .id("residui-docker")
                .text_color(rgb(mosaico_vista::CALDO))
                .cursor_pointer()
                .child(testo)
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.apri_pulizia(cx);
                }))
        });
        div()
            .id("risorse")
            .flex_none()
            .flex()
            .gap_2()
            .text_size(px(12.))
            .text_color(rgb(0x8b97ab))
            .child(div().text_color(rgb(libera)).child(format!("Mac {} % libera", r.libera_pct)))
            .child(t.parti.join("  ·  "))
            .children(residui)
            .tooltip(move |_, cx| cx.new(|_| Suggerimento(dettaglio.clone())).into())
    }

    /// L'elenco «Da fare»: un clic porta la sessione in primo piano.
    fn elenco_da_fare(&self, larga: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let adesso = Instant::now();
        let aperture: Vec<(u64, u64, String)> = self.domande.iter().map(|(n, id, p, _)| (*n, *id, p.clone())).collect();
        let mut voci = self.richieste.da_fare(&aperture);
        voci.extend(self.mockup.elenco().into_iter().map(|m| richieste::DaFare::Mockup { mockup: m.mockup, id: m.id, domanda: m.domanda.clone() }));
        voci.extend(self.discussioni.values().filter(|d| !d.confermata).map(|d| richieste::DaFare::Discussione {
            discussione: d.discussione,
            id: d.da,
            progetto: d.progetto.clone(),
            argomento: d.argomento.clone(),
        }));
        voci.extend(self.tessere.iter().filter_map(|t| self.deploy_da_decidere(t.info.id)).map(|d| richieste::DaFare::Deploy { id: d.id, comando: d.comando.clone() }));
        voci.extend(self.decisioni_nel_testo().map(|(id, testo)| richieste::DaFare::Decisione { id, testo }));
        let (in_corso, in_standby) = self.lavori();
        let sezione = |titolo: &str| {
            div().px_3().pt_2().pb(px(2.)).text_size(px(11.)).text_color(rgb(0x7f8ea8)).font_weight(FontWeight::SEMIBOLD).child(titolo.to_string())
        };
        let riga_lavoro = |l: coordinatore_vista::Lavoro, segno: &'static str| {
            let id = l.id;
            let testo = match (l.compito.is_empty(), l.attivita.is_empty()) {
                (true, true) => "—".to_string(),
                (false, true) => l.compito.clone(),
                (true, false) => l.attivita.clone(),
                (false, false) => format!("{}: {}", l.compito, l.attivita),
            };
            div()
                .px_3()
                .py_1()
                .flex()
                .gap_2()
                .whitespace_nowrap()
                .overflow_hidden()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(0x1d3a63)))
                .child(div().flex_none().w(px(14.)).flex().justify_center().text_color(rgb(0x5ee0d0)).child(segno))
                .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(l.nome))
                .child(div().flex_1().overflow_hidden().text_color(rgb(0xc8d3e6)).child(richieste::accorciato(&testo, 90)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if this.standby.contiene(id) {
                            this.chiedi_apertura(Richiesta::Riprendi { id });
                        } else {
                            this.porta_avanti(id);
                        }
                        this.da_fare_aperto = false;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
        };
        let mut lavori: Vec<gpui::AnyElement> = Vec::new();
        if !in_corso.is_empty() {
            lavori.push(sezione("In corso").into_any_element());
            lavori.extend(in_corso.into_iter().map(|l| riga_lavoro(l, "●").into_any_element()));
        }
        if !in_standby.is_empty() {
            lavori.push(sezione("In standby").into_any_element());
            lavori.extend(in_standby.into_iter().map(|l| riga_lavoro(l, "◌").into_any_element()));
        }
        let ha_voci = !voci.is_empty();
        let w = larga.min(640.);
        div()
            .absolute()
            .left(px(MARGINE + larga - w))
            .top(px(MARGINE + BARRA_H + 4.))
            .w(px(w))
            .rounded_md()
            .bg(rgb(0x0f1c33))
            .border_1()
            .border_color(rgb(0x5a4220))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .py_1()
            .children(voci.into_iter().map(|v| {
                let id = v.sessione();
                let nome = self.tessera(id).map_or_else(|| format!("s{id:02}"), |t| t.info.nome.clone());
                let (segno, testo, eta) = match &v {
                    richieste::DaFare::Richiesta(i) => {
                        let segno = if matches!(i.tipo, TipoRichiesta::Permesso { .. }) { "⚠" } else { "?" };
                        let eta = self.richieste.eta(i.richiesta, adesso).map(|s| format!("{} s", s)).unwrap_or_default();
                        (segno, richieste::accorciato(&richieste::titolo(&i.tipo), 70), eta)
                    }
                    richieste::DaFare::Apertura { progetto, .. } => ("↗", format!("Aprire «{progetto}»?"), String::new()),
                    richieste::DaFare::Mockup { domanda, .. } => ("◆", richieste::accorciato(&format!("Mockup: {domanda}"), 70), String::new()),
                    richieste::DaFare::Decisione { testo, .. } => ("?", richieste::accorciato(testo, 70), String::new()),
                    richieste::DaFare::Deploy { comando, .. } => ("▶", richieste::accorciato(&format!("Deploy: {comando}"), 70), String::new()),
                    richieste::DaFare::Discussione { progetto, argomento, .. } => {
                        ("⇄", richieste::accorciato(&format!("Chiedere a «{progetto}»: {argomento}"), 70), String::new())
                    }
                };
                // Discussioni e aperture si decidono anche da qui: quelle chieste dal coordinatore
                // non hanno una tessera nel mosaico.
                let conferma = match &v {
                    richieste::DaFare::Discussione { discussione, .. } => Some(Richiesta::ConfermaDiscussione { discussione: *discussione, si: true }),
                    richieste::DaFare::Apertura { domanda, .. } => Some(Richiesta::Rispondi { domanda: *domanda, si: true }),
                    _ => None,
                };
                let mockup = match &v {
                    richieste::DaFare::Mockup { mockup, .. } => Some(*mockup),
                    _ => None,
                };
                div()
                    .px_3()
                    .py_1()
                    .flex()
                    .gap_2()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x1d3a63)))
                    .child(div().flex_none().w(px(14.)).flex().justify_center().text_color(rgb(mosaico_vista::ATTESA)).child(segno))
                    .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(nome))
                    .child(div().flex_1().overflow_hidden().text_color(rgb(0xc8d3e6)).child(testo))
                    .child(div().flex_none().text_color(rgb(0x7f8ea8)).child(eta))
                    .children(conferma.map(|r| {
                        let apertura = matches!(r, Richiesta::Rispondi { .. });
                        let b = |testo: &'static str, colore: u32, si: bool| {
                            let r = match &r {
                                Richiesta::ConfermaDiscussione { discussione, .. } => Richiesta::ConfermaDiscussione { discussione: *discussione, si },
                                Richiesta::Rispondi { domanda, .. } => Richiesta::Rispondi { domanda: *domanda, si },
                                altra => altra.clone(),
                            };
                            div().flex_none().px_1().rounded_sm().bg(rgb(colore)).text_color(rgb(0xe8f0ff)).child(testo).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Richiesta::Rispondi { domanda, .. } = &r {
                                        let n = *domanda;
                                        this.domande.retain(|q| q.0 != n);
                                    }
                                    this.coll.manda(r.clone());
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                        };
                        let (si, no) = if apertura { ("Sì", "No") } else { ("Consenti", "Nega") };
                        div().flex_none().flex().gap_1().child(b(si, 0x1f5f57, true)).child(b(no, 0x5a2a33, false))
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.porta_avanti(id);
                            this.da_fare_aperto = false;
                            if let Some(n) = mockup {
                                this.apri_mockup(n, window, cx);
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
            }))
            .when(ha_voci && !lavori.is_empty(), |d| d.child(div().mt_1().h(px(1.)).bg(rgb(0x294366))))
            .children(lavori)
    }

    /// «In corso» e «In standby», con compito e attività (dal coordinatore o dagli hook).
    fn lavori(&self) -> (Vec<coordinatore_vista::Lavoro>, Vec<coordinatore_vista::Lavoro>) {
        let sessioni: Vec<(u64, String, protocollo::Sintesi)> =
            self.tessere.iter().filter(|t| !t.info.coordinatore).map(|t| (t.info.id, t.info.nome.clone(), t.info.sintesi)).collect();
        coordinatore_vista::da_fare(&sessioni, &self.standby.tutte(), &self.schede)
    }

    /// Il coordinatore chiede di mostrare una sessione: la tessera si ingrandisce e si colora per
    /// qualche secondo. Non diventa attiva e non prende la tastiera (lo fa solo un clic
    /// dell'utente), e una sessione nella pila resta lì.
    fn primo_piano_dal_coordinatore(&mut self, id: u64) {
        if self.pila.contiene(id) || !self.tessere.iter().any(|t| t.info.id == id && !t.info.coordinatore) {
            return;
        }
        self.evidenza.chiedi(id, Instant::now());
    }

    /// Una sessione voluta da questa finestra: appena si apre prende la tastiera. Quelle aperte
    /// dal coordinatore, dal telefono o da un'altra sessione non la tolgono a chi scrive.
    fn chiedi_apertura(&mut self, r: Richiesta) {
        let attesa = match &r {
            Richiesta::Riprendi { id } => Some(Attesa::Sessione(*id)),
            Richiesta::Apri { cartella }
            | Richiesta::ApriSolaLettura { cartella }
            | Richiesta::ApriProfilo { cartella, .. }
            | Richiesta::ApriLocale { cartella, .. } => Some(Attesa::Cartella(cartella.clone())),
            _ => None,
        };
        self.da_attivare.extend(attesa.map(|a| (a, Instant::now())));
        self.coll.manda(r);
    }

    /// `true` una volta sola per ogni apertura chiesta da qui. Una richiesta fallita scade.
    fn attesa_da_qui(&mut self, info: &Info) -> bool {
        self.da_attivare.retain(|(_, quando)| quando.elapsed() < ATTESA_APERTURA);
        let vera = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
        let trovata = self.da_attivare.iter().position(|(a, _)| match a {
            Attesa::Sessione(id) => *id == info.id,
            Attesa::Cartella(c) => *c == info.cartella || vera(c) == vera(&info.cartella),
        });
        trovata.map(|i| self.da_attivare.remove(i)).is_some()
    }

    /// In primo piano, anche se era nella pila.
    fn porta_avanti(&mut self, id: u64) {
        if self.pila.contiene(id) {
            self.coll.manda(Richiesta::Riprendi { id });
            self.pila.evento(id, false);
        }
        self.attiva(id);
    }

    /// Dice al custode quale sessione è tenuta ferma, solo quando cambia.
    fn sincronizza_ferma(&mut self) {
        if !self.collegato {
            return;
        }
        let ora = self.fermo.ferma.map(|f| f.id).or(self.fermo.in_attesa);
        if ora == self.ferma_inviata {
            return;
        }
        if let Some(prima) = self.ferma_inviata {
            self.coll.manda(Richiesta::Ferma { id: prima, ferma: false });
        }
        if let Some(id) = ora {
            self.coll.manda(Richiesta::Ferma { id, ferma: true });
        }
        self.ferma_inviata = ora;
    }

    fn tessera_mut(&mut self, id: u64) -> Option<&mut Tessera> {
        let libero = self.liberi.iter_mut().map(|l| &mut l.t).find(|t| t.info.id == id);
        match self.tessere.iter_mut().find(|t| t.info.id == id) {
            Some(t) => Some(t),
            None => libero,
        }
    }

    fn arrivo(&mut self, a: Arrivo, cx: &mut Context<Self>) {
        match &a {
            // Gli errori li scrive `evento`, una volta sola.
            Arrivo::Evento(e) => {
                if let Some(b) = protocollo::diario::evento(e) {
                    protocollo::traccia!("← {b}");
                }
            }
            Arrivo::Collegato => protocollo::nota!("collegato al custode"),
            Arrivo::Scollegato => protocollo::nota!("scollegato dal custode"),
        }
        match a {
            Arrivo::Collegato => {
                self.collegato = true;
                #[cfg(feature = "foto")]
                if let Some(t) = std::env::var("REGIA_PROVA_RICERCA").ok().filter(|_| self.ricerca.is_none()) {
                    let mut campo = ricerca::Campo::default();
                    campo.inserisci(&t);
                    self.ricerca = Some((campo, 0));
                    self.coll.manda(Richiesta::Cerca { testo: t });
                }
                // Il custode non sa niente di questa finestra: impostazioni e fermo da capo.
                self.ferma_inviata = None;
                self.attiva_inviata = None;
                self.ingrandita_inviata = None;
                self.coll.manda(Richiesta::Coordinatore { attivo: self.imp.chiedi_appesi });
                self.coll.manda(Richiesta::SpegniServerMockup { attivo: self.imp.spegni_server_mockup });
                self.coll.manda(Richiesta::ConfermaDomande { attivo: self.imp.conferma_domande });
                self.coll.manda(Richiesta::Cartelle { radici: self.imp.radici() });
                self.coll.manda(Richiesta::MinutiPila { minuti: self.imp.minuti_pila });
                self.coll.manda(Richiesta::MinutiStandby { minuti: self.imp.ore_standby * 60 });
                self.coll.manda(Richiesta::OreSicurezza { ore: self.imp.ore_sicurezza });
                self.coll.manda(self.imp.soglie_avvisi());
                self.coll.manda(self.imp.impostazioni_locali());
                self.coll.manda(Richiesta::Iscriviti);
                self.chiedi_decisioni();
            }
            Arrivo::Scollegato => {
                // Ciò che era a metà (conferme, selezioni, testo composto) non vale più.
                self.collegato = false;
                self.interrotte.clear();
                self.bozze.clear();
                self.da_chiudere = None;
                self.selezione = None;
                self.marcato = None;
                self.fermo.libera();
                // Il custode le rimanda all'iscrizione.
                self.domande.clear();
                self.discussioni.clear();
                self.deploy.clear();
                self.proposte.clear();
                self.scrive_in.clear();
                self.revisioni = Default::default();
                self.pila.scollegato();
                self.standby.scollegato();
                self.richieste.scollegato();
                self.mockup.scollegato();
                self.togli_web();
                self.risorse = None;
                self.da_fare_aperto = false;
                // Inviti e richieste di abbinamento erano del collegamento di prima.
                self.telefono.attese.clear();
                self.telefono.togli_qr();
            }
            Arrivo::Evento(e) => self.evento(e),
        }
        // Anche il sistema o un'altra finestra possono aver chiesto l'ibernazione.
        // Se all'arresto manca l'ultimo evento, il socket chiuso termina l'attesa.
        if let Some(ibernazione::Dialogo::Attesa { restano, confermata }) = self.dialogo
            && (restano == Some(0) || !self.collegato)
        {
            if !confermata && self.da_salvare(cx) {
                self.dialogo = None;
                self.avviso = Some(("Sessioni chiuse. Copia le modifiche dell’editor prima di uscire.".into(), Instant::now()));
            } else {
                cx.quit();
            }
        }
    }

    fn evento(&mut self, e: Evento) {
        self.primo_piano.evento(&e);
        match e {
            Evento::Sessioni { sessioni } => {
                let prima = self.attivo.and_then(|a| self.tessera(a)).map(|t| (t.info.id, t.info.uuid.clone()));
                let resta = prima.is_some_and(|(id, uuid)| sessioni.iter().any(|i| i.id == id && i.uuid == uuid));
                if !resta {
                    self.attivo = None;
                }
                // Il terminale libero sopravvive a una riconnessione solo se il custode lo ha ancora.
                self.terminali_vivi(&sessioni);
                self.tessere = sessioni
                    .into_iter()
                    .filter(|i| !i.libera)
                    .map(Tessera::nuova)
                    .collect();
                self.tessere.sort_by_key(|t| t.info.id);
                // Solo per le foto: porta in primo piano la sessione indicata.
                #[cfg(feature = "foto")]
                if let Some(id) = std::env::var("REGIA_PROVA_PRIMO_PIANO").ok().and_then(|s| s.parse().ok())
                    && self.tessera(id).is_some_and(|t| !t.info.coordinatore)
                {
                    self.attiva(id);
                    self.primo_piano.alterna(id);
                }
                for t in &self.tessere {
                    self.coll.manda(Richiesta::Schermo { id: t.info.id });
                }
                if self.attivo.is_some_and(|a| self.tessera(a).is_none()) {
                    self.attivo = None;
                    self.fermo.libera();
                }
            }
            Evento::Aperta { info } if info.libera => self.libero_aperto(info),
            Evento::Aperta { info } => {
                let id = info.id;
                if let Some(t) = self.tessera_mut(id) {
                    // Cambio di ruolo: stessa conversazione e posizione, ma una nuova PTY.
                    *t = Tessera::nuova(info);
                    if self.ferma_inviata == Some(id) {
                        self.ferma_inviata = None;
                    }
                    if self.attivo == Some(id) {
                        self.selezione = None;
                        self.ancora = None;
                        self.marcato = None;
                        self.premuto = None;
                        self.da_chiudere = None;
                    }
                } else {
                    let voluta = !info.coordinatore && self.attesa_da_qui(&info);
                    self.tessere.push(Tessera::nuova(info));
                    self.tessere.sort_by_key(|t| t.info.id);
                    if voluta {
                        // Un filtro o un'altra in primo piano la nasconderebbero, tastiera compresa.
                        self.filtro_tag = None;
                        self.primo_piano = Default::default();
                        self.attiva(id);
                    }
                }
                self.coll.manda(Richiesta::Schermo { id });
            }
            Evento::Stato { id, sintesi } => {
                if let Some(t) = self.tessera_mut(id) {
                    t.info.sintesi = sintesi;
                }
            }
            Evento::Righe { id, cols, righe, completo, ref linee, .. } => {
                let persistenza = self.retro_in_uso();
                if let Some(t) = self.tessera_mut(id) {
                    if persistenza && !linee.is_empty() {
                        let prima = t.griglia.linee.iter().map(|l| SharedString::from(powerline::senza_segni(&l.t))).collect();
                        // Una scia già in corso resta finché non svanisce: si sostituisce solo dopo.
                        if t.scia.as_ref().is_none_or(|s| s.1.elapsed() > Duration::from_millis(150)) {
                            t.scia = Some((prima, Instant::now()));
                        }
                    }
                    let rifare = completo || (t.griglia.cols, t.griglia.righe) != (cols, righe);
                    let link = std::mem::take(&mut t.griglia.link);
                    t.griglia.applica(&e);
                    if linee.is_empty() && !rifare {
                        t.griglia.link = link;
                    } else if rifare || t.griglia.link != link {
                        // Un link può continuare su una riga che non è cambiata.
                        t.cache.clear();
                    }
                    t.cache.resize(t.griglia.linee.len(), None);
                    for (i, _) in linee {
                        if let Some(c) = t.cache.get_mut(*i as usize) {
                            *c = None;
                        }
                    }
                }
            }
            Evento::Scheda { id, scheda } => {
                self.schede.insert(id, scheda);
            }
            Evento::Proposta { info } => {
                self.proposte.insert(info.proposta, info);
            }
            Evento::PropostaChiusa { proposta, .. } => {
                self.proposte.remove(&proposta);
            }
            Evento::PrimoPiano { id } => self.primo_piano_dal_coordinatore(id),
            Evento::StatoCoordinatore { modo, voce, id } => {
                if self.coord.2.is_some() && id != self.coord.2 && self.attivo == self.coord.2 {
                    self.attivo = None;
                }
                self.coord = (modo, voce, id);
            }
            Evento::Discussione { info } => {
                self.discussioni.insert(info.discussione, info);
            }
            Evento::Deploy { info } => self.deploy_arrivato(info),
            Evento::DeployChiuso { deploy } => {
                self.deploy.remove(&deploy);
            }
            Evento::DiscussioneChiusa { discussione } => {
                self.discussioni.remove(&discussione);
            }
            Evento::ResiduiDocker { voci, cache, errore } => self.residui_arrivati(voci, cache, errore),
            Evento::ModelliLocali { modelli, errore, profili, predefinito } => self.modelli_arrivati(modelli, errore, profili, predefinito),
            Evento::DockerRimossi { esiti } => {
                if let Some(p) = self.pulizia.as_mut() {
                    p.esiti = esiti;
                }
            }
            Evento::EsitoStrumento { .. } => {}
            Evento::Uscita { id } if self.libero_uscito(id) => {}
            Evento::Uscita { id } => {
                self.tessere.retain(|t| t.info.id != id);
                self.pila.uscita(id);
                self.richieste.uscita(id);
                if self.mockup.uscita(id) {
                    self.togli_web();
                }
                if self.attivo == Some(id) {
                    self.attivo = None;
                    self.fermo.libera();
                }
                if self.selezione.is_some_and(|s| s.0 == id) {
                    self.selezione = None;
                }
                self.dopo_chiusura();
            }
            Evento::Revisione { info } => self.revisioni.arrivata(info),
            Evento::MancaSox { brew } => {
                // Un'installazione già in corso non si ripropone.
                if !matches!(self.sox, Some(sox_vista::Sox::Installo)) {
                    self.sox = Some(sox_vista::Sox::Manca { brew });
                }
            }
            Evento::SoxInstallato { esito } => match esito {
                None => {
                    self.sox = None;
                    self.avviso = Some(("SoX installato: la dettatura è pronta (⌃⌥D).".into(), Instant::now()));
                }
                Some(m) => self.sox = Some(sox_vista::Sox::Fallita(m)),
            },
            Evento::Errore { ref messaggio } => {
                self.telefono.applica(&e);
                protocollo::guaio!("custode: {messaggio}");
                if let Some(p) = self.decisioni.as_mut() {
                    p.errore(messaggio);
                }
                self.avviso = Some((messaggio.clone(), Instant::now()));
                self.terminale_rifiutato();
            }
            Evento::Misure { id, agenti, cpu, memoria_mb, docker } => {
                if let Some(t) = self.tessera_mut(id) {
                    t.misure = Some((agenti, cpu, memoria_mb, docker));
                }
            }
            Evento::Attenzione { id, contesto_pct, bloccata_min } => {
                if let Some(t) = self.tessera_mut(id) {
                    t.attenzione = (contesto_pct, bloccata_min);
                }
            }
            Evento::Appesi { id, processi, agenti, chiesto } => {
                if let Some(t) = self.tessera_mut(id) {
                    t.appesi = (processi, agenti, chiesto);
                }
            }
            Evento::Trovati { progetti } => self.trovati = progetti,
            Evento::Domanda { domanda, id, progetto, motivo, cartella } => {
                if !self.domande.iter().any(|d| d.0 == domanda) {
                    // Nel suggerimento: il motivo e quale cartella si aprirà davvero.
                    let motivo = if motivo.is_empty() { "Nessun motivo indicato".to_string() } else { motivo };
                    let testo = format!("{motivo}\nCartella: {}", cartella.display());
                    self.domande.push((domanda, id, progetto, testo));
                }
            }
            Evento::DomandaChiusa { domanda } => self.domande.retain(|d| d.0 != domanda),
            e @ (Evento::RichiestaAperta { .. } | Evento::RichiestaChiusa { .. }) => self.richieste.evento(&e, Instant::now()),
            e @ (Evento::Standby { .. } | Evento::FuoriStandby { .. }) => self.standby.evento(&e),
            Evento::Risorse { memoria_gb, libera_pct, sessioni_mb, mcp_mb, fuori, liberati_mb, residui_docker } => {
                // Solo per le foto: residui Docker finti, senza creare container.
                #[cfg(feature = "foto")]
                let residui_docker = std::env::var("REGIA_PROVA_RESIDUI").ok().and_then(|n| n.parse().ok()).unwrap_or(residui_docker);
                self.risorse = Some(Risorse { memoria_gb, libera_pct, sessioni_mb, mcp_mb, fuori, liberati_mb, residui_docker });
            }
            // Solo per `regia attendi` e `regia mcp`.
            Evento::Decisione { .. } | Evento::RispostaMockup { .. } => {}
            Evento::Decisioni { voci } => {
                if let Some(p) = self.decisioni.as_mut() {
                    p.arrivate(voci);
                }
            }
            Evento::DecisioneRegistrata { voce } => {
                if let Some(p) = self.decisioni.as_mut() {
                    p.registrata(*voce);
                }
            }
            e @ (Evento::MockupAperto { .. } | Evento::MockupChiuso { .. }) => {
                if self.mockup.evento(&e) {
                    self.togli_web();
                }
            }
            // ⌘N, benvenuto o ricerca su una cartella che ha già una sessione in scrittura: il
            // custode non ne apre una seconda, si porta in vista quella.
            Evento::Apertura { esito: protocollo::EsitoApertura::GiaAperta { id } } => {
                if let Some(t) = self.tessera(id) {
                    let info = t.info.clone();
                    let nome = &info.nome;
                    self.attesa_da_qui(&info);
                    self.pila.evento(id, false);
                    self.attiva(id);
                    self.avviso = Some((scorciatoie::etichetta(&format!("«{nome}» ha già una sessione in scrittura: eccola. Per un'altra, in sola lettura, ⌘↩ nella ricerca (⌘K).")).into_owned(), Instant::now()));
                }
            }
            Evento::Apertura { .. } => {}
            Evento::Pila { id, in_pila } => self.pila.evento(id, in_pila),
            Evento::Ibernazione { restano } => {
                let confermata = matches!(self.dialogo, Some(ibernazione::Dialogo::Attesa { confermata: true, .. }));
                self.dialogo = Some(ibernazione::Dialogo::Attesa { restano: Some(restano), confermata });
            }
            Evento::Riavvio { restano } => self.riavvio_avanza(restano),
            Evento::Accesso { terminale, da } => self.terminale_di_accesso(terminale, da),
            Evento::IbernazioneFallita { messaggio } => self.ibernazione_fallita(messaggio),
            Evento::Interruzione { id, interrotta } => {
                if interrotta {
                    self.interrotte.insert(id);
                } else {
                    self.interrotte.remove(&id);
                }
            }
            Evento::Bozza { id, testo } => {
                if testo.is_empty() {
                    self.bozze.remove(&id);
                } else {
                    self.bozze.insert(id, testo);
                }
            }
            Evento::Fatto => {}
            // Per il telefono: la finestra non le chiede, e mostra già da sé uscite e coordinatore.
            Evento::Risposte { .. } | Evento::Conversazione { .. } | Evento::Rapporto { .. } | Evento::UscitaConErrore { .. } | Evento::CoordinatoreFermo { .. } | Evento::Anteprime { .. } => {}
            // Il telefono: lo mostrano il pannello del telefono e la conferma degli abbinamenti.
            // Il ridisegno lo chiede chi consegna gli arrivi, dopo ogni lotto.
            e @ (Evento::StatoTelefono { .. }
            | Evento::QrAbbinamento { .. }
            | Evento::DaConfermare { .. }
            | Evento::AbbinamentoChiuso { .. }
            | Evento::Dispositivi { .. }
            | Evento::StatoPush { .. }) => {
                if self.telefono.applica(&e) {
                    self.coll.manda(Richiesta::Dispositivi);
                }
            }
        }
    }

    /// Toglie la vista web del mockup; la tastiera torna al mosaico.
    fn togli_web(&mut self) {
        if self.confronto.take().is_some() {
            self.annulla_revisione();
            self.rifocalizza = true;
        }
        if self.web.take().is_some() {
            self.rifocalizza = true;
        }
        // Chiuso senza la volontà dell'utente: lo si dice, con il commento che stava scrivendo.
        if let Some(c) = &self.mockup.sospeso {
            let mut m = "Mockup chiuso: la chiamata si è interrotta, nessuna risposta consegnata. Tasti fermi: clic su una tessera o Esc.".to_string();
            if !c.trim().is_empty() {
                m.push_str(&format!("\nIl tuo commento: {}", richieste::accorciato(c.trim(), 160)));
            }
            self.avviso = Some((m, Instant::now()));
        }
    }

    /// Vale anche per i controlli del primo piano, che fermano il clic prima della tessera.
    fn clic_tessera(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.ricerca = None;
        self.mockup.riprendi_tasti();
        self.da_fare_aperto = false;
        self.clic_premuto = false;
        self.ancora = None;
        self.selezione = None;
        // Chi ha scelto un'altra sessione dopo la richiesta vuole restare lì.
        self.da_attivare.clear();
        self.attiva(id);
        self.fuoco.focus(window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    fn alterna_primo_piano(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.clic_tessera(id, window, cx);
        self.primo_piano.alterna(id);
    }

    fn pulsante_primo_piano(id: u64, grande: bool, tema: &temi::Tema, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (icona, aiuto) = if grande {
            ("⤡", "Torna al mosaico")
        } else {
            ("⤢", "Ingrandisci in primo piano (o doppio clic sulla barra)")
        };
        div()
            .id(("primo-piano", id))
            .flex_none()
            .w(px(PULSANTE_PRIMO_PIANO_W))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .cursor_pointer()
            .text_size(px(16.))
            .text_color(rgb(if grande { tema.bordo_attivo } else { tema.titolo_testo }))
            .hover(|d| d.bg(rgb(tema.bordo_attivo)).text_color(rgb(tema.titolo)))
            .child(icona)
            .tooltip(move |_, cx| cx.new(|_| Suggerimento(aiuto.into())).into())
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                this.alterna_primo_piano(id, window, cx);
            }))
            .into_any_element()
    }

    /// «×» nella barra: come Cmd+W sulla tessera, il primo clic chiede conferma, il secondo chiude.
    fn pulsante_chiudi(id: u64, in_conferma: bool, tema: &temi::Tema, cx: &mut Context<Self>) -> gpui::AnyElement {
        let aiuto = if in_conferma { "Clic ancora per chiudere la sessione (Esc annulla)" } else { "Chiudi la sessione (chiede conferma)" };
        div()
            .id(("chiudi", id))
            .flex_none()
            .w(px(PULSANTE_PRIMO_PIANO_W))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .cursor_pointer()
            .text_size(px(16.))
            .text_color(rgb(if in_conferma { 0xff8f8f } else { tema.titolo_testo }))
            .hover(|d| d.bg(rgb(0xc44b4b)).text_color(rgb(0xffffff)))
            .child("×")
            .tooltip(move |_, cx| cx.new(|_| Suggerimento(aiuto.into())).into())
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.chiedi_chiusura(id, cx);
            }))
            .into_any_element()
    }

    /// Il primo clic su «×» attiva la tessera e chiede conferma; il secondo la chiude.
    fn chiedi_chiusura(&mut self, id: u64, cx: &mut Context<Self>) {
        self.attiva(id);
        self.chiudi_sessione(cx);
    }

    /// Dà la tastiera alla tessera, libera la ferma e fa ripartire il sollevamento.
    fn attiva(&mut self, id: u64) {
        self.in_chat.scelta();
        self.fuoco_terminale = Default::default();
        if self.evidenza.di(Instant::now()) == Some(id) {
            self.evidenza.togli();
        }
        if self.attivo != Some(id) {
            self.clic_premuto = false;
            self.attivo = Some(id);
            self.fermo.libera();
            self.da_chiudere = None;
            self.marcato = None;
            self.generazione += 1;
            self.ancora = None;
            self.selezione = None;
        }
    }

    /// La finestra separata ha un solo destinatario. Scriverci non può
    /// spostare la tastiera o sbloccare una bozza nel mosaico.
    fn destinatario(&self, window: &Window) -> Option<u64> {
        if self.nella_separata(window) {
            self.coord.2.filter(|id| self.tessera(*id).is_some())
        } else {
            self.attivo
        }
    }

    /// Scarta un tasto partito altrove o diretto a una tessera ridotta al titolo.
    fn invia_a(&mut self, a: u64, bytes: &[u8], window: &Window, cx: &mut Context<Self>) {
        if self.destinatario(window) != Some(a) || !self.collegato {
            return;
        }
        if !self.nella_separata(window) && !self.attivo_visibile && self.rett_generazione == self.generazione {
            return;
        }
        // Invio ed Esc chiudono ciò che si stava scrivendo: la tessera torna libera.
        let libera = bytes.contains(&b'\r') || bytes == b"\x1b";
        self.coll.manda(Richiesta::Tasti { id: a, b64: base64::engine::general_purpose::STANDARD.encode(bytes), prompt: None });
        self.segna_bozza(a, bytes);
        self.in_chat.tasti(a);
        // Il coordinatore è fuori dal mosaico e non ha una tessera da fermare.
        if self.coord.2 != Some(a) {
            self.ferma(a, libera);
        }
        if !self.nella_separata(window) {
            self.selezione = None;
        }
        cx.notify();
    }

    /// Ferma la tessera `a` dove sta ora, oppure appena il mosaico l'ha disposta.
    fn ferma(&mut self, a: u64, libera: bool) {
        // Se si scrive subito dopo il clic, si ferma la tessera nella nuova posizione.
        let provvisoria = std::mem::take(&mut self.clic_premuto);
        let r = self.rett.get(&a).copied().filter(|_| !provvisoria && self.rett_generazione == self.generazione);
        self.fermo.tasto(a, r, libera);
    }

    /// Cmd+N: scelta della cartella, poi `Apri` al custode.
    fn nuova(&mut self, cx: &mut Context<Self>) {
        let scelta = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Apri qui una sessione".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut cartelle))) = scelta.await
                && let Some(cartella) = cartelle.pop()
            {
                let _ = this.update(cx, |this, _| this.chiedi_apertura(Richiesta::Apri { cartella }));
            }
        })
        .detach();
    }

    /// Cmd+W: la prima volta chiede conferma nella tessera, la seconda chiude la sessione.
    fn chiudi_sessione(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.attivo else { return };
        // Sotto un pannello la conferma non si vede: niente chiusure.
        if self.pannello.is_some() || self.decisioni.is_some() || self.mockup.in_vista.is_some() || self.mockup.sospeso.is_some() {
            return;
        }
        if self.da_chiudere == Some(a) {
            self.coll.manda(Richiesta::Chiudi { id: a });
            self.da_chiudere = None;
        } else {
            self.da_chiudere = Some(a);
        }
        cx.notify();
    }

    fn incolla(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(testo) = cx.read_from_clipboard().and_then(|i| i.text()) else { return };
        let Some(a) = self.destinatario(window) else { return };
        if (!self.nella_separata(window) && !self.attivo_visibile) || !self.collegato {
            return;
        }
        // Un incolla non è un invio: la tessera resta ferma.
        self.coll.manda(Richiesta::Incolla { id: a, testo, prompt: None });
        self.scrive_in.insert(a);
        self.in_chat.tasti(a);
        if self.coord.2 != Some(a) {
            self.ferma(a, false);
        }
        cx.notify();
    }

    fn copia(&mut self, cx: &mut Context<Self>) {
        if self.selezione.is_some() && !self.sel_testo.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.sel_testo.clone()));
        }
    }

    /// Dove comincia il testo del terminale `id`, nella finestra che lo mostra.
    fn origine_testo(&self, id: u64) -> Option<(f32, f32)> {
        match self.testo_coord {
            Some((k, x, y)) if k == id => Some((x, y)),
            _ => self.visto.get(&id).map(|r| (r.x + 7., r.y + 3. + self.titolo_h)),
        }
    }

    /// Il link proprio sotto il puntatore (non quello più vicino).
    fn link_sotto(&self, id: u64, p: gpui::Point<Pixels>) -> Option<link::Link> {
        let ((x, y), (cw, ch), t) = (self.origine_testo(id)?, self.celle.get(&id)?, self.tessera(id)?);
        let (car, riga) = ((f32::from(p.x) - x) / cw, (f32::from(p.y) - y) / ch);
        if car < 0. || riga < 0. {
            return None;
        }
        link::sotto(&t.griglia.link, Punto { riga: riga as u16, car: car as u16 }).cloned()
    }

    /// Il clic comincia su un link? Si apre al rilascio, se non si è trascinato.
    fn premi_link(&mut self, id: u64, p: gpui::Point<Pixels>) {
        self.link_premuto = self.link_sotto(id, p).map(|l| (id, l));
    }

    fn rilascia_link(&mut self, p: gpui::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((id, l)) = self.link_premuto.take() else { return false };
        let trascinato = self.selezione.is_some_and(|(_, a, b)| a != b);
        if trascinato || self.sopra.is_some() || self.link_sotto(id, p).as_ref() != Some(&l) {
            return false;
        }
        (self.ancora, self.selezione) = (None, None);
        self.apri_link(id, l, window, cx);
        true
    }

    /// Le zone dei link sopra il testo: la mano e l'indirizzo vero, anche quando il testo ne
    /// mostra un altro. `dx` e `dy`: dove comincia il testo nel suo contenitore.
    fn zone_link(id: u64, link: &[link::Link], (cw, ch): (f32, f32), dx: f32, dy: f32) -> Vec<gpui::AnyElement> {
        let zone = link.iter().flat_map(|l| l.tratti.iter().map(move |t| (l, t)));
        zone.enumerate()
            .map(|(n, (l, (riga, car)))| {
                let testo = richieste::accorciato(&l.indirizzo, 200);
                let aiuto = if l.comando { format!("Scrivi in un terminale, parte con Invio: {testo}") } else { testo };
                div()
                    .id(SharedString::from(format!("link-{id}-{n}")))
                    .absolute()
                    .left(px(dx + car.start as f32 * cw))
                    .top(px(dy + *riga as f32 * ch))
                    .w(px(car.len() as f32 * cw))
                    .h(px(ch))
                    .cursor_pointer()
                    .tooltip(move |_, cx| cx.new(|_| Suggerimento(aiuto.clone())).into())
                    // I comandi si distinguono dai link: oltre alla riga sotto, un velo di colore.
                    .when(l.comando, |d| d.rounded_sm().bg(gpui::rgba(0x5ee0d024)))
                    .into_any_element()
            })
            .collect()
    }

    fn punto_sotto(&self, id: u64, p: gpui::Point<Pixels>) -> Option<Punto> {
        let ((x, y), (cw, ch), t) = (self.origine_testo(id)?, self.celle.get(&id)?, self.tessera(id)?);
        let car = ((f32::from(p.x) - x) / cw).floor().clamp(0., t.griglia.cols.max(1) as f32 - 1.);
        let riga = ((f32::from(p.y) - y) / ch).floor().clamp(0., t.griglia.righe.max(1) as f32 - 1.);
        Some(Punto { riga: riga as u16, car: car as u16 })
    }

    /// Un solo risveglio in sospeso per tutte le animazioni a passi.
    fn sveglia_animazioni(&mut self, passo: u32, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.retro_sveglia, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(passo as u64)).await;
            let _ = this.update(cx, |this: &mut Finestra, cx| {
                this.retro_sveglia = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn scorri(&mut self, id: u64, ev: &ScrollEvent) {
        let ch = self.celle.get(&id).map_or(13., |c| c.1);
        let righe = match ev.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => f32::from(p.y) / ch,
        };
        // Il punto sotto il puntatore: ai programmi che usano il mouse arriva lì la rotella.
        let punto = self.punto_sotto(id, ev.position).map(|p| (p.riga, p.car));
        let Some(t) = self.tessera_mut(id) else { return };
        // Il trackpad manda pochi punti alla volta: si accumula il resto.
        t.resto += righe;
        let intere = t.resto.trunc();
        if intere != 0. {
            t.resto -= intere;
            self.coll.manda(Richiesta::Scorri { id, righe: intere as i32, punto });
        }
    }

    fn tasto(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if self.menu_coord == Some(window.window_handle()) {
            if k.key == "escape" {
                self.menu_coord = None;
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        let zoom = (scorciatoie::clic(m) && matches!(k.key.as_str(), "+" | "=" | "-"))
            .then_some(if k.key == "-" { -1 } else { 1 });
        if self.nella_separata(window) {
            if let Some(verso) = zoom {
                self.zoom_coord(verso, cx);
                cx.stop_propagation();
            } else {
                self.tasto_terminale(ev, window, cx);
            }
            return;
        }
        // Il nome del progetto nuovo e la configurazione iniziale stanno sopra tutto: i tasti
        // non vanno alle sessioni sotto.
        if self.nuovo.is_some() {
            // Le lettere non si fermano qui: arrivano come testo (replace_text_in_range) e vanno
            // nel campo, mai alle sessioni sotto.
            if self.tasto_nuovo(&k.key.to_ascii_lowercase(), scorciatoie::comando_campo(m), cx) {
                cx.stop_propagation();
            }
            return;
        }
        if self.benvenuto.is_some() {
            cx.stop_propagation();
            return;
        }
        if self.sopra.is_some() || self.tastiera_ai_terminali() {
            // Un tasto tenuto premuto qui non continua in un terminale del mosaico dopo la chiusura.
            self.premuto = None;
        }
        match &self.sopra {
            // L'editor ha i suoi tasti: qui arrivano solo quelli che non ha usato.
            Some(sovrapposta::Sopra::Editor { .. }) => return,
            Some(sovrapposta::Sopra::Immagine { .. } | sovrapposta::Sopra::Guida | sovrapposta::Sopra::Novita | sovrapposta::Sopra::Pagina(_)) => {
                cx.stop_propagation();
                return;
            }
            None => {}
        }
        if self.tastiera_ai_terminali() && zoom.is_none() {
            if scorciatoie::comando(m) {
                if k.key.eq_ignore_ascii_case("v")
                    && let (Some(testo), Some(t)) = (cx.read_from_clipboard().and_then(|i| i.text()), self.terminale_attivo())
                {
                    self.coll.manda(Richiesta::Incolla { id: t.info.id, testo, prompt: None });
                }
            } else {
                let app = self.terminale_attivo().is_some_and(|t| t.griglia.app_cursore);
                // Le lettere arrivano come testo (replace_text_in_range): qui solo i tasti speciali.
                let Some(bytes) = tasti::tasti_per(&k.key, m.control, m.shift, app) else { return };
                self.al_terminale(&bytes);
            }
            cx.stop_propagation();
            return;
        }
        // Il campo del registro gestisce la tastiera. Nulla va alla sessione coperta.
        if self.decisioni.is_some() {
            return;
        }
        if let Some(verso) = zoom {
            if self.coord.2.is_some() && self.attiva_in_vista() == self.coord.2 {
                self.zoom_coord(verso, cx);
            } else {
                let grandezza = if self.imp.automatica { Voce::Fattore } else { Voce::Fissa };
                self.cambia(grandezza, verso, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.mockup.sospeso.is_some() {
            cx.stop_propagation();
            return;
        }
        if self.mockup.in_vista.is_some() {
            self.tasto_mockup(&k.key.to_ascii_lowercase(), scorciatoie::comando_campo(m), cx);
            cx.stop_propagation();
            return;
        }
        if !self.telefono.attese.is_empty() || self.telefono_aperto.is_some() {
            // Il campo del relay ha i suoi tasti; tutti gli altri non vanno alle sessioni sotto.
            if !self.telefono_aperto.as_ref().is_some_and(|p| p.scrive(window, cx)) {
                cx.stop_propagation();
            }
            return;
        }
        if self.locali.as_ref().is_some_and(|p| p.scrive(window, cx)) {
            // Il campo di Unsloth ha i suoi tasti.
            return;
        }
        if self.pulizia.is_some() || self.locali.is_some() {
            // I pannelli Docker e locale: i tasti non vanno alle sessioni sotto.
            cx.stop_propagation();
            return;
        }
        if self.pannello.is_some() {
            let tasto = if k.key == "tab" && m.shift { "up" } else { k.key.as_str() };
            if !scorciatoie::comando(m) {
                self.tasto_pannello(tasto, cx);
            }
            cx.stop_propagation();
            return;
        }
        if ricerca::destinazione(self.ricerca.is_some()) == ricerca::Destinazione::Ricerca {
            if self.tasto_ricerca(&k.key.to_ascii_lowercase(), scorciatoie::comando_campo(m), cx) {
                cx.stop_propagation();
            }
            return;
        }
        self.tasto_terminale(ev, window, cx);
    }

    fn tasto_terminale(&mut self, ev: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if scorciatoie::comando(m) {
            match k.key.to_ascii_lowercase().as_str() {
                "v" => self.incolla(window, cx),
                "c" if !self.nella_separata(window) => self.copia(cx),
                _ => {}
            }
            cx.stop_propagation();
            return;
        }
        // Un tasto tenuto premuto non passa a un'altra sessione: le ripetizioni restano dove è partito.
        let Some(id) = self.destinatario(window) else { return };
        if !ev.is_held {
            self.premuto = Some(id);
        } else if self.premuto != Some(id) {
            return;
        }
        let app = self.tessera(id).is_some_and(|t| t.griglia.app_cursore);
        let Some(bytes) = tasti::tasti_per(&k.key, m.control, m.shift, app) else { return };
        self.invia_a(id, &bytes, window, cx);
        cx.stop_propagation();
    }
}

/// Riceve dal sistema il testo composto: tasti morti, Alt e metodi di immissione.
impl EntityInputHandler for Finestra {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }
    fn marked_text_range(&self, window: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        // Dirlo al sistema serve: un clic altrove chiude la composizione invece di lasciarla aperta.
        let marcato = if self.nella_separata(window) { &self.distacco.marcato } else { &self.marcato };
        marcato.as_ref().map(|(_, t)| 0..t.encode_utf16().count())
    }
    fn unmark_text(&mut self, window: &mut Window, _: &mut Context<Self>) {
        if self.nella_separata(window) {
            self.distacco.marcato = None;
        } else {
            self.marcato = None;
        }
    }
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, testo: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_coord == Some(window.window_handle()) {
            return;
        }
        if self.nella_separata(window) {
            let dove = self.distacco.marcato.take().map(|(id, _)| id).or(self.coord.2);
            if let Some(id) = dove && !testo.is_empty() {
                self.invia_a(id, testo.as_bytes(), window, cx);
            }
            return;
        }
        if let Some(n) = self.nuovo.as_mut() {
            // Tab e simili non fanno parte di un nome di cartella.
            let pulito: String = testo.chars().filter(|c| !c.is_control()).collect();
            n.campo.inserisci(&pulito);
            n.errore = None;
            cx.notify();
            return;
        }
        if self.benvenuto.is_some() {
            return;
        }
        // Il pannello Docker non ha campi: neanche il testo composto va alle sessioni sotto.
        if self.pulizia.is_some() || self.decisioni.is_some() || self.locali.is_some() || self.telefono_aperto.is_some() || !self.telefono.attese.is_empty() {
            return;
        }
        if self.sopra.is_some() {
            return;
        }
        if self.tastiera_ai_terminali() {
            if !testo.is_empty() {
                self.al_terminale(testo.as_bytes());
            }
            return;
        }
        // Con il mockup aperto il testo va al commento, se lo si scrive, e mai a un terminale.
        if self.mockup.sospeso.is_some() {
            return;
        }
        if let Some(v) = self.mockup.in_vista.as_mut() {
            if v.scrivendo {
                v.commento.inserisci(testo);
                cx.notify();
            }
            return;
        }
        if let Some((campo, scelta)) = self.ricerca.as_mut() {
            campo.inserisci(testo);
            *scelta = 0;
            self.cerca(cx);
            return;
        }
        // Il testo composto va alla sessione in cui è cominciato; se non è più quella attiva si scarta.
        let dove = self.marcato.take().map(|(id, _)| id).or(self.attivo);
        if let Some(id) = dove
            && !testo.is_empty()
            && self.pannello.is_none()
        {
            self.invia_a(id, testo.as_bytes(), window, cx);
        }
    }
    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, testo: &str, _: Option<Range<usize>>, window: &mut Window, _: &mut Context<Self>) {
        if self.nella_separata(window) {
            self.distacco.marcato = self.coord.2.filter(|_| !testo.is_empty()).map(|id| (id, testo.to_string()));
            return;
        }
        // Con la ricerca o il mockup aperti la composizione non è di nessun terminale: il testo
        // finale arriva al campo.
        if self.ricerca.is_some() || self.nuovo.is_some() || self.benvenuto.is_some() || self.mockup.in_vista.is_some() || self.mockup.sospeso.is_some() || self.sopra.is_some() || self.tastiera_ai_terminali() {
            self.marcato = None;
            return;
        }
        // Composizione in corso (per esempio ` in attesa della vocale): si aspetta il testo finale.
        self.marcato = match (testo.is_empty(), self.marcato.take(), self.attivo) {
            (true, _, _) => None,
            (false, Some((id, _)), _) | (false, None, Some(id)) => Some((id, testo.to_string())),
            (false, None, None) => None,
        };
    }
    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        None
    }
    fn character_index_for_point(&mut self, _: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

/// Riquadro che compare passando sopra una domanda: il motivo dato dall'agente.
/// Caratteri al più del titolo di una richiesta nella tessera.
const TITOLO_RICHIESTA: usize = 48;

use striscia::Risorse;

struct Suggerimento(String);

impl Render for Suggerimento {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(420.))
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(0x14294a))
            .border_1()
            .border_color(rgb(0x58769c))
            .text_color(rgb(0xe8f0ff))
            .font_family(".SystemUIFont")
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

impl Render for Finestra {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "foto")]
        if self.prova_affianca.is_none() && std::env::var_os("REGIA_PROVA_AFFIANCA").is_some() {
            self.prova_confronto(window, cx);
        }
        if let Some(dialogo) = self.dialogo {
            return self.dialogo_uscita(dialogo, cx);
        }
        let coord_id = self.coord.2.filter(|k| self.tessera(*k).is_some());
        self.sincronizza_separata(coord_id.is_some(), window, cx);
        // Nel confronto non si disegna la stessa vista web due volte e non si
        // mandano tasti o azioni ai pannelli coperti.
        if let Some(confronto) = self.vista_confronto(window, cx) {
            return div()
                .size_full()
                .relative()
                .track_focus(&self.fuoco)
                .on_action(cx.listener(|this, _: &Chiudi, window, cx| this.chiudi_confronto(window, cx)))
                .on_action(cx.listener(|this, _: &Esci, window, cx| this.esci(window, cx)))
                .child(confronto);
        }
        let t0 = Instant::now();
        let tema = self.tema.clone();
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let rapporto = self.rapporto_carattere(window);
        let nel_mosaico = self.nel_mosaico();
        if self.filtro_tag.as_ref().is_some_and(|f| !coordinatore_vista::tag_di(&nel_mosaico, &self.schede).contains(f)) {
            self.filtro_tag = None;
        }
        let visibili = coordinatore_vista::filtra_per_tag(&nel_mosaico, &self.schede, self.filtro_tag.as_deref());
        let discussioni: Vec<protocollo::InfoDiscussione> = self.discussioni.values().cloned().collect();
        let stati: Vec<(u64, protocollo::Sintesi)> = coordinatore_vista::ordine_discussioni(&visibili, &discussioni)
            .into_iter()
            .filter_map(|id| self.tessera(id).map(|t| (id, self.sintesi_vista(id, t.info.sintesi))))
            .collect();
        let aree = aree::calcola(vw, self.altezza_mosaico(vh), coord_id.map(|_| &self.imp.coordinatore));
        if coord_id.is_none() {
            self.menu_coord = None;
        }
        let evidenziata = self.evidenza.di(Instant::now()).filter(|e| self.attivo != Some(*e));
        let primo_piano = self.primo_piano.aggiorna(&visibili);
        let pesi = mosaico_vista::pesi(&stati, self.attivo, evidenziata, &discussioni, primo_piano);
        let area = aree.mosaico;
        // Il carattere del mosaico è indipendente dai pesi e serve già per i tagli.
        let mosaico = self.imp.carattere_mosaico((area.w, area.h), stati.len(), rapporto);
        let titolo_font = mosaico.clamp(11., 16.);
        let titolo_h = (titolo_font * 1.6).round();
        let (consiglio, curvatura) = self.ingombri_mosaico(&visibili);
        let ingombro = |f| mosaico_vista::minimi(f, rapporto, titolo_h, consiglio, curvatura);
        let minimi = ingombro(mosaico);
        let attive: Vec<(u64, bool)> =
            stati.iter().map(|&(id, s)| (id, vicinanza::attiva(s, protocollo::stato::in_discussione(id, &discussioni)))).collect();
        let posti = self.disponi(aree, pesi, &attive, primo_piano, minimi, cx);
        let intera_di = |a: Option<u64>| {
            posti.iter().find_map(|(id, p)| match p {
                Posto::Intera(r) if Some(*id) == a => Some(*r),
                _ => None,
            })
        };
        // Quella a sinistra tiene il testo grande anche mentre si scrive al coordinatore.
        let grande = if primo_piano.is_some() { self.attivo } else { self.a_sinistra };
        let attiva = intera_di(grande);
        let attivo_nel_mosaico = intera_di(self.attivo).is_some();
        let mut dim = self.imp.dimensioni(mosaico, attiva.map(|r| r.w), rapporto);
        // Ingrandisci il testo dell'attiva solo finché rimangono sei righe e trenta colonne.
        if let Some(r) = attiva {
            while dim.primo > mosaico && !ingombro(dim.primo).leggibile(r) {
                dim.primo -= 0.5;
            }
        }
        self.carattere_mosaico = dim.mosaico;
        self.attivo_visibile = attivo_nel_mosaico || (self.attivo.is_some() && self.attivo == coord_id);
        self.rett_generazione = self.generazione;
        if primo_piano.is_none() {
            self.fermo.disposta(|a| {
                posti.iter().find_map(|(id, p)| match p {
                    Posto::Intera(r) if *id == a => Some(*r),
                    _ => None,
                })
            });
        }
        self.sincronizza_ferma();
        if self.collegato && self.ingrandita_inviata != primo_piano {
            self.coll.manda(Richiesta::Ingrandita { id: primo_piano });
            self.ingrandita_inviata = primo_piano;
        }
        if self.collegato && self.attiva_inviata != Some(self.attivo) {
            self.coll.manda(Richiesta::Attiva { id: self.attivo });
            self.attiva_inviata = Some(self.attivo);
        }
        let davanti = self.attivo.filter(|_| self.attivo_visibile && !self.mosaico_coperto());
        self.porta_in_chat(davanti, window, cx);
        let movimento_ridotto = self.movimento_ridotto(cx);
        let adesso = Instant::now();
        let mut in_corsa = false;
        // A che punto è il volo della tessera scelta. Le altre si attenuano solo mentre lei si sposta.
        let quota = |c: &(Rett, Rett, Instant)| (adesso - c.2).as_secs_f32() / DURATA_CORSA;
        let mut in_volo = mosaico_vista::volo(1.);
        if let Some(a) = self.attivo.filter(|_| !movimento_ridotto && self.gesto.is_none())
            && let Some((_, Posto::Intera(r) | Posto::SoloTitolo(r))) = posti.iter().find(|(id, _)| *id == a)
            && let Some(c) = self.corsa.get(&a)
        {
            if c.1 != *r {
                in_volo = mosaico_vista::volo(0.);
            } else if c.0 != c.1 {
                in_volo = mosaico_vista::volo(quota(c));
            }
        }
        self.corsa.retain(|id, _| stati.iter().any(|(i, _)| i == id));
        let resta: Vec<u64> = self.scelte_comparse.keys().copied().filter(|&id| stati.iter().any(|&(i, _)| i == id) && (self.attivo != Some(id) || self.riquadro_anche_attiva(id))).collect();
        self.scelte_comparse.retain(|id, _| resta.contains(id));
        self.titolo_h = titolo_h;
        let mut elementi: Vec<gpui::AnyElement> = Vec::with_capacity(self.tessere.len());
        let mut sopra = None;
        let mut dimensioni_nuove = Vec::new();
        let ms_retro = self.retro_t0.elapsed().as_millis();
        let aspettano = self.aggiorna_attese();
        let mut passo_retro: Option<u32> = None;
        let (stella, forza) = lavoro::fotogramma((!movimento_ridotto).then_some(ms_retro));
        let mut lavorano = false;
        for (id, posto) in posti {
            let (r, intera) = match posto {
                Posto::Intera(r) => (r, true),
                Posto::SoloTitolo(r) => (r, false),
            };
            self.rett.insert(id, r);
            // Dove disegnarla ora: a metà dello spostamento verso `r`, se ce n'è uno.
            // Fra i due bracci della L può passare sul coordinatore: lui si disegna dopo e resta sopra.
            let d = if movimento_ridotto || self.gesto.is_some() {
                r
            } else {
                let c = self.corsa.entry(id).or_insert((r, r, adesso));
                if c.1 != r {
                    // Da dov'è disegnata ora, anche a metà di un altro spostamento.
                    *c = (self.visto.get(&id).copied().unwrap_or(c.1), r, adesso);
                }
                // La scelta parte per prima, le altre un attimo dopo.
                let t = quota(c);
                let t = if self.attivo == Some(id) { t } else { (t - 0.12) / 0.88 };
                let d = mosaico_vista::tra(c.0, c.1, t, minimi);
                in_corsa |= d != r;
                d
            };
            self.visto.insert(id, d);
            let attivo = self.attivo == Some(id);
            let f = if grande == Some(id) { dim.primo } else { dim.mosaico };
            let (cw, ch) = mosaico_vista::cella(f, rapporto);
            self.celle.insert(id, (cw, ch));
            // Effetto retrò: spento nella pila, più lento sulle tessere piccole.
            // Tema ed effetto di questo terminale: i suoi, se li ha, altrimenti quelli generali.
            let chiave_aspetto = self.tessere.iter().find(|t| t.info.id == id).map(|t| aspetto::chiave(&t.info)).unwrap_or_default();
            let (nome_tema, modo_retro, nome_profilo) = {
                let a = self.imp.aspetti.get(&chiave_aspetto);
                let (t, m, p) = aspetto::effettivo(&self.imp, a);
                (t.map(str::to_string), m, p.map(str::to_string))
            };
            let base = nome_tema.and_then(|n| self.temi.iter().find(|t| t.nome == n).cloned()).unwrap_or_else(|| tema.clone());
            let profilo = Self::profilo_di(nome_profilo.as_deref());
            let crt = retro::Crt::di(&profilo);
            let luce_retro = crt.as_ref().map_or(base.testo, |k| k.luce());
            let resa = retro::resa(modo_retro, attivo, intera, d.w < 480. || d.h < 300., movimento_ridotto, self.retro_pesante);
            let imm_retro = resa.map(|_| self.immagini_retro(&profilo, luce_retro));
            if let Some(r) = resa.filter(|r| r.animata) {
                passo_retro = Some(passo_retro.map_or(r.passo_ms, |p| p.min(r.passo_ms)));
            }
            let tema_tessera = match (resa, &crt) {
                (Some(_), Some(k)) => temi::crt(profilo.nome, k.clone()),
                _ => base,
            };
            let tema = &tema_tessera;
            // Lo schermo è il corpo, sotto il titolo: lì vanno effetto e bordo curvo.
            let schermo_h = (d.h - 4. - titolo_h).max(1.);
            let strato = resa.zip(imm_retro.and_then(|i| self.retro_imm.get(i))).map(|(r, imm)| {
                div().absolute().left_0().top(px(titolo_h)).child(retro::strato(imm, &profilo, r, d.w - 4., schermo_h, ms_retro, luce_retro))
            });
            // Il testo non si curva: rientra quanto basta per stare tutto dentro lo schermo.
            let curvatura = if resa.is_some() { profilo.curvatura } else { 0. };
            let (rientro_x, rientro_y) = retro::rientro(curvatura, d.w - 4., schermo_h);
            let sincronismo = resa.and_then(|r| retro::sincronismo(&profilo, r, ms_retro));
            let (tremolio_x, tremolio_y) = resa.map_or((0., 0.), |r| retro::tremolio(&profilo, r, ms_retro, d.w, d.h));
            let mut copie: Vec<gpui::AnyElement> = Vec::new();
            let selezione = self.selezione.filter(|s| s.0 == id);
            // Dal coordinatore: proposta o consiglio sotto il terminale, discussione nel titolo.
            let riga_coord = if intera { self.riga_consiglio(id, f, ch, cx) } else { None };
            let scheda_consiglio = if intera { self.scheda_consiglio(id, f, cx) } else { None };
            let (avvisi_ibernazione, avvisi_h) = if intera { self.avvisi_ibernazione(id, cx) } else { (None, 0.) };
            let riga_h = if riga_coord.is_some() { consiglio::altezza(f, ch) } else { 0. };
            let extra_h = riga_h + avvisi_h + if self.suggerimento_riserva(id) { ch } else { 0. };
            let suggerimento = if intera && self.gesto.is_none() { self.suggerimento(id, d.w - 4. - 2. * rientro_x, ch, f, cx) } else { None };
            let pulsante_aspetto = intera.then(|| self.pulsante_aspetto(id, tema.titolo_testo, cx));
            let segno_revisione = self.segno_revisione(id, cx);
            let scelta_aspetto = (intera && self.aspetto_aperto == Some(id)).then(|| self.scelta_aspetto(id, chiave_aspetto, cx));
            // Non si vede bene nella barra: al centro della tessera, finché non è quella attiva.
            let riquadro = (intera && (!attivo || self.riquadro_anche_attiva(id)) && self.da_chiudere != Some(id))
                .then(|| self.riquadro_scelta(id, d, d.h - 4. - titolo_h, cx))
                .flatten();
            let segno_deploy = if riquadro.is_none() { self.segno_deploy(id, cx) } else { None };
            // Nella barra il nome viene prima di tutto: si decide qui che cosa ci sta insieme.
            let lettera = mosaico_vista::cella(titolo_font, rapporto).0;
            let largo = |s: &str| s.chars().count() as f32 * lettera;
            let spazio_barra = d.w - 2. * PULSANTE_PRIMO_PIANO_W;
            let gap = if spazio_barra < 400. { 4. } else { 8. };
            let testi_collegamenti = self.testi_collegamenti(id);
            let in_discussione = protocollo::stato::in_discussione(id, self.discussioni.values());
            let pulsanti = self.da_chiudere == Some(id)
                || riquadro.is_none()
                    && (segno_deploy.is_some()
                        || self.richieste.della(id).is_some()
                        || self.domande.iter().any(|q| q.1 == id)
                        || self.discussioni.values().any(|d| d.da == id && !d.confermata));
            let Some(t) = self.tessera(id) else { continue };
            let sintesi = self.sintesi_vista(id, t.info.sintesi);
            let decide = sintesi != t.info.sintesi;
            let deploy = self.deploy.values().any(|(d, _)| d.id == id && d.terminale.is_none());
            let in_attesa = deploy || self.richieste.della(id).is_some() || self.domande.iter().any(|q| q.1 == id);
            let lavora = lavoro::lavora(sintesi, in_attesa);
            lavorano |= lavora;
            let agenti = t.misure.map_or(0, |m| m.0);
            let nome = mosaico_vista::titolo(&t.info.nome, agenti);
            let nome = if t.info.sola_lettura { format!("{nome} (sola lettura)") } else { nome };
            let completo = if intera && t.griglia.scorrimento > 0 {
                format!("{nome}  ↑{}", t.griglia.scorrimento)
            } else {
                nome
            };
            let attenzione = [t.attenzione.0.map(|_| 5.), t.attenzione.1.map(|_| 8.), t.appesi.2.then_some(4.)];
            let ingombri = mosaico_vista::Ingombri {
                nome: largo(&t.info.nome) + 2.,
                completo: largo(&completo) + 2.,
                // Il pallino, la chiusura e i loro margini.
                estesi: testi_collegamenti.iter().map(|s| largo(s) + 2. * lettera + 16. + gap).sum(),
                contati: if testi_collegamenti.is_empty() { 0. } else { largo(&fascia::contati(testi_collegamenti.len())) + gap },
                avvisi: attenzione.into_iter().flatten().map(|n: f32| n * lettera + 8.).sum(),
                marchio: mosaico_vista::marchio(&t.info).map_or(0., |(m, _)| largo(&m) + 10. + gap),
                stato: largo(mosaico_vista::stato(sintesi, in_discussione).0) + gap,
                stato_minimo: 8. * lettera + gap,
                pulsante: if intera { 2. * lettera + 8. + gap } else { 0. },
                misure: 17. * lettera + gap,
            };
            // Bordi, lucchetto e la stellina di chi lavora.
            let posto = spazio_barra - 12. - 18. - gap - if lavora { titolo_font + gap } else { 0. };
            let in_barra = mosaico_vista::barra(posto, ingombri, pulsanti);
            let titolo = if in_barra.completo { completo } else { t.info.nome.clone() };
            let segno_discussione = self.segni_discussione(id, in_barra.estesi, movimento_ridotto, cx);
            let Some(t) = self.tessere.iter_mut().find(|t| t.info.id == id) else { continue };
            let mut corpo = Vec::new();
            let mut zone = Vec::new();
            if intera {
                let (cols, righe) = mosaico_vista::griglia(r, (cw, ch), titolo_h, extra_h, curvatura);
                if t.inviate != (cols, righe) {
                    t.inviate = (cols, righe);
                    dimensioni_nuove.push(Richiesta::Dimensione { id, cols, righe });
                }
                if t.cache_tema != tema.nome {
                    t.cache.clear();
                    t.cache_tema = tema.nome.clone();
                }
                let g = &t.griglia;
                t.cache.resize(g.linee.len(), None);
                // Persistenza, bagliore e sfasamento: copie del testo spostate e trasparenti, sotto il testo.
                if resa.is_some_and(|r| r.copie) {
                    let copia = |testi: &[SharedString], dx: f32, dy: f32, colore: u32, op: f32| {
                        div()
                            .absolute()
                            .top(px(dy))
                            .left(px(4. + dx))
                            .text_color(rgb(colore))
                            .opacity(op)
                            .children(testi.iter().map(|t| div().h(px(ch)).whitespace_nowrap().child(t.clone())))
                            .into_any_element()
                    };
                    let dura = retro::persistenza(&profilo);
                    if profilo.persistenza > 0.
                        && let Some((prima, quando)) = &t.scia
                    {
                        let passato = quando.elapsed().as_secs_f32();
                        if passato < dura {
                            copie.push(copia(prima, 0., 0., luce_retro, 0.65 * (1. - passato / dura)));
                        }
                    }
                    let testi: Vec<SharedString> = g.linee.iter().map(|l| SharedString::from(powerline::senza_segni(&l.t))).collect();
                    if profilo.bagliore > 0. {
                        // L'originale somma il testo sfocato (fino a 0,5) e riscala per 1 + bagliore.
                        let b = profilo.bagliore * 2.5;
                        let op = (b * 0.5).min(0.5) / (1. + b);
                        copie.push(copia(&testi, 1.2, 0.6, luce_retro, op));
                        copie.push(copia(&testi, -1.2, -0.6, luce_retro, op));
                    }
                    if profilo.sfasamento > 0. {
                        // Rosso spostato a destra, blu a sinistra: 4 pixel per l'intensità piena.
                        copie.push(copia(&testi, profilo.sfasamento * 4., 0., 0xff3232, 0.3));
                        copie.push(copia(&testi, -profilo.sfasamento * 4., 0., 0x3282ff, 0.3));
                    }
                }
                zone = Self::zone_link(id, &g.link, (cw, ch), 4., 0.);
                let (sa, sb) = selezione.map(|(_, a, b)| if a <= b { (a, b) } else { (b, a) }).unzip();
                let cache = &mut t.cache;
                corpo = g
                    .linee
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let i = i as u16;
                        let sel = sa.zip(sb).and_then(|(a, b)| {
                            (i >= a.riga && i <= b.riga).then(|| {
                                let da = if i == a.riga { a.car as usize } else { 0 };
                                let fino = if i == b.riga { b.car as usize + 1 } else { usize::MAX };
                                da..fino
                            })
                        });
                        let cur = g.cursore.filter(|c| attivo && g.scorrimento == 0 && c.0 == i).map(|c| c.1 as usize);
                        // Righe senza cursore né selezione: dalla cache, rifatte solo quando cambiano.
                        let pronta = if sel.is_none() && cur.is_none() {
                            cache[i as usize].get_or_insert_with(|| riga_stilizzata(l, None, None, &g.link_in_riga(i), &tema)).clone()
                        } else {
                            riga_stilizzata(l, sel, cur, &g.link_in_riga(i), &tema)
                        };
                        // Sincronismo orizzontale: le righe ondeggiano, ognuna del suo tratto.
                        let onda = sincronismo.map(|s| retro::spostamento_riga(s, i as f32 / g.linee.len().max(1) as f32, d.w));
                        powerline::riga(pronta, ch).when_some(onda, |d, o| d.ml(px(o)))
                    })
                    .collect();
            }
            let lucchetto = Self::lucchetto(&t.info, if t.info.sola_lettura { tema.bordo_attivo } else { tema.titolo_testo }, cx);
            // Locale, Codex o Goose: un marchio col colore suo accanto al nome.
            let marchio = mosaico_vista::marchio(&t.info)
                .map(|(testo, colore)| div().flex_none().px_1().rounded_sm().border_1().border_color(rgb(colore)).text_color(rgb(colore)).child(testo));
            let fondo_titolo = if lavora {
                lavoro::barra(tema, forza)
            } else if decide {
                temi::mescola(tema.titolo, mosaico_vista::ATTESA, 0.25)
            } else {
                tema.titolo
            };
            let (etichetta, colore_etichetta) = if self.da_chiudere == Some(id) {
                ("× o Cmd+W ancora per chiudere, Esc per annullare", 0xff8f8f)
            } else {
                mosaico_vista::stato(sintesi, in_discussione)
            };
            // Una sessione ha chiesto di aprire un progetto e il coordinatore ha un dubbio.
            let domanda = self.domande.iter().find(|q| q.1 == id && riquadro.is_none()).map(|(n, _, progetto, motivo)| {
                let n = *n;
                let bottone = |testo: &'static str, si: bool| {
                    div()
                        .px_1()
                        .rounded_sm()
                        .bg(rgb(if si { 0x1f5f57 } else { 0x3a2a3a }))
                        .cursor_pointer()
                        .child(testo)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.coll.manda(Richiesta::Rispondi { domanda: n, si });
                                this.domande.retain(|q| q.0 != n);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                };
                div()
                    .flex_none()
                    .flex()
                    .gap_1()
                    .text_color(rgb(mosaico_vista::CALDO))
                    .child(format!("Aprire «{progetto}»?"))
                    .id(("domanda", n))
                    .tooltip({
                        let motivo = motivo.clone();
                        move |_, cx| cx.new(|_| Suggerimento(motivo.clone())).into()
                    })
                    .child(bottone("Sì", true))
                    .child(bottone("No", false))
            });
            let segno_mockup = Self::segno_mockup(&self.mockup, id, cx).filter(|_| riquadro.is_none());
            let richiesta = self.richieste.della(id).filter(|_| riquadro.is_none());
            let avviso = if riquadro.is_some() {
                None
            } else if primo_piano.is_some_and(|p| p != id) {
                mosaico_vista::avviso_striscia(sintesi, richiesta.map(|i| &i.tipo), domanda.is_some(), segno_mockup.is_some())
            } else if decide && !attivo {
                Some(sintesi.etichetta())
            } else {
                None
            };
            // Una barra stretta mostra il tipo di richiesta senza troncare comandi e pulsanti.
            let breve = avviso.filter(|_| spazio_barra < 600. && self.da_chiudere != Some(id));
            // Permesso o domanda di Claude: al permesso si risponde solo nel terminale.
            let richiesta = richiesta.filter(|_| breve.is_none()).cloned().map(|info| {
                let n = info.richiesta;
                let bottone = |testo: String, colore: u32, r: Richiesta| {
                    div()
                        .px_1()
                        .rounded_sm()
                        .bg(rgb(colore))
                        .text_color(rgb(0xe8f0ff))
                        .cursor_pointer()
                        .child(testo)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if !this.richieste.cliccabile(n, Instant::now()) {
                                    return;
                                }
                                this.coll.manda(r.clone());
                                this.richieste.risposta(n, Instant::now());
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                };
                let titolo = richieste::titolo(&info.tipo);
                let (pulsanti, nota): (Vec<_>, &str) = match &info.tipo {
                    TipoRichiesta::Permesso { .. } => (vec![], "Rispondi nel terminale."),
                    TipoRichiesta::Domanda { domande } => {
                        let mut v: Vec<_> = domande
                            .first()
                            .map(|d| d.opzioni.clone())
                            .unwrap_or_default()
                            .into_iter()
                            .map(|o| bottone(richieste::accorciato(&o, 16), 0x1d3a63, Richiesta::RispondiDomanda { richiesta: n, risposte: vec![o] }))
                            .collect();
                        v.push(bottone("Terminale".into(), 0x2a3346, Richiesta::Lascia { richiesta: n }));
                        (v, "«Terminale» per rispondere lì (anche con un testo tuo).")
                    }
                };
                let suggerimento = format!("{titolo}\n{nota}");
                // Si accorcia prima il testo della richiesta, mai i pulsanti né il nome della sessione.
                div()
                    .flex_shrink(1.)
                    .min_w(px(0.))
                    .flex()
                    .gap_1()
                    .text_color(rgb(mosaico_vista::ATTESA))
                    .child(div().flex_shrink(1.).min_w(px(0.)).max_w(px(260.)).overflow_hidden().child(richieste::accorciato(&titolo, TITOLO_RICHIESTA)))
                    .id(("richiesta", n))
                    .debug_selector(|| format!("barra-richiesta-{id}"))
                    .tooltip(move |_, cx| cx.new(|_| Suggerimento(suggerimento.clone())).into())
                    .children(pulsanti.into_iter().map(|b| b.flex_none()))
            });
            let barra = div()
                .id(("titolo-tessera", id))
                .tooltip(|_, cx| cx.new(|_| Suggerimento("Doppio clic: in primo piano / torna al mosaico".into())).into())
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                    if ev.click_count == 1 {
                        this.primo_clic_barra = Some(id);
                    }
                }))
                .flex_1()
                .min_w(px(0.))
                .px_1()
                .flex()
                .justify_between()
                .gap(px(gap))
                .overflow_hidden()
                .text_color(rgb(tema.titolo_testo))
                .whitespace_nowrap()
                .children(lucchetto)
                .children(lavora.then(|| lavoro::stellina(id, stella, lavoro::segno(tema), titolo_font)))
                .child(
                    div().flex_1().min_w(px(in_barra.nome)).overflow_hidden().text_ellipsis().debug_selector(move || format!("nome-tessera-{id}")).font_weight(FontWeight::SEMIBOLD)
                        .when(avviso.is_some() || decide, |d| d.text_color(rgb(mosaico_vista::ATTESA))).child(titolo),
                )
                .when_some(breve, |barra, tipo| {
                    let lungo = in_barra.nome + largo(tipo) + 13. * lettera + gap;
                    let testo = if lungo <= posto && tipo != "aspetta te" { format!("{tipo} · aspetta te") } else { tipo.into() };
                    barra.child(div().flex_shrink(1.).min_w_0().overflow_hidden().text_ellipsis().text_color(rgb(mosaico_vista::ATTESA)).child(testo))
                })
                .when(breve.is_none(), |barra| {
                    // Subito dopo il nome: nella tessera stretta il resto esce dal bordo prima di loro.
                    barra.children(segno_discussione)
                        .children(marchio)
                        .children(segno_mockup)
                        .children(segno_deploy)
                        .children(richiesta)
                        .children(domanda)
                        .children(segno_revisione)
                        .child(Self::strumenti(t, intera && in_barra.misure))
                        .children((in_barra.stato || self.da_chiudere == Some(id)).then(|| {
                            div().flex_shrink(1.).min_w_0().overflow_hidden().text_ellipsis().text_color(rgb(colore_etichetta)).child(etichetta)
                        }))
                        .children(pulsante_aspetto.filter(|_| in_barra.pulsante))
                });
            let tessera = div()
                .absolute()
                .left(px(d.x + 2.))
                .top(px(d.y + if intera { 2. } else { 0. }))
                .w(px(d.w - 4.))
                .h(px(d.h - if intera { 4. } else { 1. }))
                .bg(rgb(if attivo { tema.tessera_attiva } else { tema.tessera }))
                .text_color(rgb(tema.testo))
                .text_size(px(f))
                .line_height(px(ch))
                .border_1()
                .border_color(rgb(if avviso.is_some() || riquadro.is_some() || decide {
                    mosaico_vista::ATTESA
                } else if attivo {
                    tema.bordo_attivo
                } else if evidenziata == Some(id) {
                    // Il coordinatore la vuole mostrare: il colore di «aspetta te».
                    mosaico_vista::colore(protocollo::Sintesi::AspettaTe)
                } else {
                    tema.bordo
                }))
                .group("tessera")
                .when(!attivo && avviso.is_none() && riquadro.is_none() && evidenziata != Some(id), |d| d.hover(|d| d.border_color(rgb(bordo_sotto(tema)))))
                .rounded_md()
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        // ⌘+clic sul testo: file, immagine o comando sotto il puntatore.
                        let nel_corpo = this.visto.get(&id).is_some_and(|r| f32::from(ev.position.y) > r.y + 3. + this.titolo_h);
                        if scorciatoie::clic(&ev.modifiers) && nel_corpo && this.mockup.in_vista.is_none() && this.mockup.sospeso.is_none() {
                            if let Some(p) = this.punto_sotto(id, ev.position) {
                                this.apri_bersaglio(id, p, window, cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        let cambio = this.attivo != Some(id);
                        this.clic_tessera(id, window, cx);
                        if ev.click_count == 1 && nel_corpo {
                            this.premi_link(id, ev.position);
                        }
                        if cambio {
                            this.scelta_col_clic = Some(id);
                            this.clic_premuto = primo_piano.is_none();
                            // Lo stesso clic che attiva la tessera può già cominciare a selezionare.
                            if nel_corpo {
                                this.ancora = this.punto_sotto(id, ev.position).map(|p| (id, p));
                            }
                        } else if nel_corpo {
                            this.ancora = this.punto_sotto(id, ev.position).map(|p| (id, p));
                            // Un clic nel corpo ferma la tessera, come un tasto: ci si sta lavorando.
                            this.ferma(id, false);
                            if ev.click_count == 2 && let Some((_, p)) = this.ancora.take()
                                && let Some(t) = this.tessera(id)
                                && let Some((da, a)) = t.griglia.parola(p)
                            {
                                this.sel_testo = t.griglia.testo(da, a);
                                this.selezione = Some((id, da, a));
                            }
                        }
                    }),
                )
                .drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(rgb(0x5ee0d0)))
                .on_drop(cx.listener(move |this, file: &ExternalPaths, window, cx| this.ricevi_file(id, file, window, cx)))
                .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                    cx.stop_propagation();
                    // Solo la tessera attiva: in uno schermo alternativo la rotella diventa frecce,
                    // e le frecce non devono arrivare a una sessione che non si sta guardando.
                    if this.attivo != Some(id) {
                        return;
                    }
                    this.scorri(id, ev);
                }))
                // Riserva il posto al pulsante anche nelle barre strette e nella striscia degli avvisi.
                .child(
                    div()
                        .flex()
                        .h(px(titolo_h))
                        .text_size(px(titolo_font))
                        .line_height(px(titolo_h))
                        .bg(rgb(fondo_titolo))
                        .when(!attivo, |d| d.group_hover("tessera", |d| d.bg(rgb(temi::mescola(fondo_titolo, tema.bordo_attivo, 0.18)))))
                        .child(barra)
                        .child(Self::pulsante_primo_piano(id, primo_piano == Some(id), tema, cx))
                        .child(Self::pulsante_chiudi(id, self.da_chiudere == Some(id), tema, cx)),
                )
                // Le tessere in secondo piano si attenuano nel corpo, non nel titolo: nome e stato restano leggibili.
                .child(
                    div()
                        .relative()
                        .px_1()
                        .left(px(tremolio_x + rientro_x))
                        .top(px(tremolio_y + rientro_y))
                        .when(!attivo && self.attivo.is_some(), |d| d.opacity(0.8))
                        // Il testo cambia misura di colpo: riappare mentre la tessera arriva.
                        .when(attivo && in_volo.testo < 1., |d| d.opacity(in_volo.testo))
                        .children(copie)
                        .children(corpo)
                        .children(zone)
                        .children(suggerimento),
                )
                .children(strato)
                .children(avvisi_ibernazione.map(|c| div().absolute().left_0().right_0().bottom(px(riga_h)).child(c)))
                .children(riga_coord.map(|c| div().absolute().left_0().right_0().bottom_0().child(c)))
                .children(scheda_consiglio.map(|c| {
                    div().absolute().left_0().right_0().top(px(titolo_h)).bottom(px(riga_h)).flex().flex_col().justify_end().items_start().child(c)
                }))
                .children(riquadro.map(|c| div().absolute().left_0().right_0().top(px(titolo_h)).bottom_0().child(c)))
                .children(scelta_aspetto);
            if attivo {
                // In primo piano: la tessera si solleva sopra le vicine. Il contenuto resta fermo.
                sopra = Some(if movimento_ridotto {
                    solleva(tessera, d, 1., 0.).into_any_element()
                } else {
                    tessera
                        .with_animation(
                            ("sopra", self.generazione),
                            Animation::new(Duration::from_secs_f32(DURATA_CORSA)).with_easing(|t: f32| t * t * (3. - 2. * t)),
                            move |el, e| solleva(el, d, e, in_volo.alone),
                        )
                        .into_any_element()
                });
            } else {
                elementi.push(tessera.when(d != r && in_volo.altre < 1., |t| t.opacity(in_volo.altre)).into_any_element());
            }
        }
        for d in dimensioni_nuove {
            self.coll.manda(d);
        }
        self.retro_passo = passo_retro;
        // La stellina di chi lavora e i tasselli di chi aspetta usano lo stesso risveglio dell'effetto, al ritmo più svelto dei due.
        let passo = passo_retro.into_iter().chain(((lavorano || aspettano) && !movimento_ridotto).then_some(lavoro::PASSO_MS)).min();
        if let Some(passo) = passo {
            self.sveglia_animazioni(passo, cx);
        }
        let fascia = match (coord_id, aree.coordinatore) {
            (Some(k), Some(r)) => {
                let tag = coordinatore_vista::tag_di(&nel_mosaico, &self.schede);
                self.fascia(k, r, rapporto, tag, cx)
            }
            (None, _) => Some(self.fascia_spenta(vw, self.altezza_mosaico(vh), cx)),
            _ => None,
        };
        if in_corsa {
            window.request_animation_frame();
        }
        elementi.extend(sopra);
        if !in_corsa {
            elementi.extend(self.bordi_tessere(cx));
        }
        if stati.is_empty() {
            elementi.push(
                div()
                    .absolute()
                    .left(px(area.x)).top(px(area.y)).w(px(area.w)).h(px(area.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(".SystemUIFont")
                    .text_size(px(15.))
                    .text_color(rgb(0x9fb3d1))
                    .child(scorciatoie::etichetta(if self.collegato && !self.tessere.is_empty() {
                        "Tutte le sessioni sono nella pila: ⌘K per riprenderle"
                    } else if self.collegato {
                        "Nessuna sessione. ⌘N per aprirne una in una cartella"
                    } else {
                        "Collegamento al custode…"
                    }).into_owned())
                    .into_any_element(),
            );
        }
        let avviso = self.avviso.as_ref().filter(|(_, quando)| quando.elapsed() < Duration::from_secs(6)).map(|(m, _)| m.clone());
        let scollegato = !self.collegato && !self.tessere.is_empty();
        // Quando l'effetto si accende o si spegne la misura riparte: i due secondi di prima, senza
        // animazione, darebbero un ritmo falso.
        let in_uso = self.retro_in_uso();
        if in_uso != self.retro_era_in_uso {
            self.retro_era_in_uso = in_uso;
            (self.fotogrammi, self.speso, self.da) = (0, Duration::ZERO, Instant::now());
        }
        self.fotogrammi += 1;
        self.speso += t0.elapsed();
        if self.da.elapsed() >= Duration::from_secs(2) {
            // Il costo dell'effetto retrò si misura e, oltre i 2 ms per fotogramma, si dice e si alleggerisce.
            // Contano sia il costo di costruzione sia i fotogrammi davvero ottenuti (il disegno sulla GPU
            // non si vede nel primo): sotto metà del ritmo chiesto, l'effetto è troppo pesante per questo Mac.
            if self.retro_in_uso() && self.fotogrammi > 3 {
                self.retro_costo = self.speso.as_secs_f32() * 1000. / self.fotogrammi as f32;
                let ottenuti = self.fotogrammi as f32 / self.da.elapsed().as_secs_f32();
                let chiesti = self.retro_passo.map_or(0., |p| 1000. / p as f32);
                // Coperta o in secondo piano la finestra non disegna: lì i fotogrammi mancanti non dicono niente.
                let lento = window.is_window_active() && chiesti > 0. && ottenuti < chiesti * 0.5;
                if (self.retro_costo > 2. || lento) && !self.retro_pesante {
                    self.retro_pesante = true;
                    let perche = if lento {
                        format!("gira a {ottenuti:.0} fotogrammi al secondo invece di {chiesti:.0}")
                    } else {
                        format!("costa {:.1} ms per fotogramma, oltre i 2", self.retro_costo).replace('.', ",")
                    };
                    self.avviso = Some((
                        format!("L'effetto retrò {perche}: bagliore e sfasamento restano solo sulla tessera attiva"),
                        Instant::now(),
                    ));
                }
            }
            if protocollo::diario::debug_acceso() {
                protocollo::traccia!(
                    "fotogrammi/s {:.1}  costruzione media {:.2} ms",
                    self.fotogrammi as f32 / self.da.elapsed().as_secs_f32(),
                    self.speso.as_secs_f32() * 1000. / self.fotogrammi.max(1) as f32
                );
            }
            (self.fotogrammi, self.speso, self.da) = (0, Duration::ZERO, Instant::now());
        }
        if std::mem::take(&mut self.rifocalizza) {
            self.fuoco.focus(window, cx);
        }
        // Solo per le foto: un ⌘+clic finto, «tessera,riga,carattere», appena la tessera ha testo.
        #[cfg(feature = "foto")]
        if let Ok(clic) = std::env::var("REGIA_PROVA_CLIC") {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            let n: Vec<u64> = clic.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let [id, riga, car] = n[..]
                && self.tessera(id).is_some_and(|t| t.griglia.linee.iter().any(|l| !l.t.trim().is_empty()))
                && !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                self.apri_bersaglio(id, griglia::Punto { riga: riga as u16, car: car as u16 }, window, cx);
            }
        }
        // Solo per le foto: «tema|profilo» sulla prima tessera, con la scelta aperta.
        #[cfg(feature = "foto")]
        if let Ok(v) = std::env::var("REGIA_PROVA_ASPETTO")
            && self.aspetto_aperto.is_none()
            && let Some(t) = self.tessere.first()
        {
            let (id, k) = (t.info.id, aspetto::chiave(&t.info));
            let (tema, profilo) = v.split_once('|').unwrap_or((v.as_str(), ""));
            let a = aspetto::Aspetto {
                tema: (!tema.is_empty()).then(|| tema.to_string()),
                retro: if profilo.is_empty() { aspetto::RetroSessione::Come } else { aspetto::RetroSessione::Profilo(profilo.to_string()) },
            };
            self.imp.aspetti.insert(k, a);
            self.aspetto_aperto = Some(id);
        }
        // Solo per le foto: apre le impostazioni sull'ultima voce (le revisioni di sicurezza).
        #[cfg(feature = "foto")]
        if std::env::var("REGIA_PROVA_PANNELLO").is_ok() {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.apri_impostazioni(cx);
                if let Some(p) = self.pannello.as_mut() {
                    p.riga = pannello::voci(&self.imp).iter().position(|v| *v == Voce::Sicurezza).unwrap_or(0);
                }
            }
        }
        // Solo per le foto: apre le Novità (con il controllo degli aggiornamenti).
        #[cfg(feature = "foto")]
        if std::env::var("REGIA_PROVA_NOVITA").is_ok() {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.apri_novita(window, cx);
            }
        }
        // Solo per le foto: apre il file nell'editor, lo cambia sul disco e salva, per vedere la
        // scelta «Sovrascrivi» / «Ricarica dal disco».
        #[cfg(feature = "foto")]
        if let Ok(f) = std::env::var("REGIA_PROVA_CONFLITTO")
            && let Some(id) = self.tessere.first().map(|t| t.info.id)
        {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                let p = std::path::PathBuf::from(&f);
                let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if self.apri_file(id, p.clone(), nome, Some(1), window, cx) {
                    let _ = std::fs::write(&p, "cambiato da un altro programma\n");
                    self.salva_editor(cx);
                }
            }
        }
        // Solo per le foto: mostra la proposta di SoX.
        #[cfg(feature = "foto")]
        if std::env::var("REGIA_PROVA_SOX").is_ok() && self.sox.is_none() {
            self.sox = Some(sox_vista::Sox::Manca { brew: true });
        }
        // Solo per le foto: legge il registro del custode di prova, dopo il collegamento.
        #[cfg(feature = "foto")]
        if self.collegato && std::env::var_os("REGIA_PROVA_DECISIONI").is_some() {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.apri_decisioni(window, cx);
            }
        }
        // Solo per le foto: apre la pulizia Docker e sceglie tutto («conferma» chiede anche la conferma).
        #[cfg(feature = "foto")]
        if let Ok(modo) = std::env::var("REGIA_PROVA_PULIZIA") {
            static FATTO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
            match FATTO.load(std::sync::atomic::Ordering::Relaxed) {
                0 if self.collegato => {
                    FATTO.store(1, std::sync::atomic::Ordering::Relaxed);
                    self.apri_pulizia(cx);
                }
                1 if self.pulizia.as_ref().is_some_and(|p| !p.caricando) => {
                    FATTO.store(2, std::sync::atomic::Ordering::Relaxed);
                    if let Some(p) = self.pulizia.as_mut() {
                        p.scelte = (0..p.voci.len()).collect();
                        p.conferma = modo.contains("conferma");
                    }
                }
                _ => {}
            }
        }
        // Solo per le foto: apre da sé il primo mockup, una volta.
        #[cfg(feature = "foto")]
        if let Ok(modo) = std::env::var("REGIA_PROVA_MOCKUP") {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if let Some(n) = self.mockup.elenco().first().map(|m| m.mockup)
                && !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                self.apri_mockup(n, window, cx);
                if let Some(v) = self.mockup.in_vista.as_mut() {
                    if modo.contains("telefono") {
                        v.misura = mockup::Misura::Telefono;
                    }
                    if modo.contains("commento") {
                        v.commento.inserisci("Più aria tra le card, e il prezzo in evidenza");
                        v.scrivendo = true;
                    }
                }
            }
            // Sul Mac, con REGIA_PROVA_MOCKUP e REGIA_PROVA_FOTO_MOCKUP="$TMPDIR/prova.png",
            // fotografa la pagina caricata e chiude il pannello senza rispondere alla sessione.
            #[cfg(target_os = "macos")]
            if let Some(percorso) = std::env::var_os("REGIA_PROVA_FOTO_MOCKUP")
                && let (Some(v), Some(web)) = (&self.mockup.in_vista, &self.web)
            {
                static SCATTATA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if !SCATTATA.load(std::sync::atomic::Ordering::Relaxed) {
                    if v.da.elapsed() >= mockup::RITARDO_CLIC && web.caricata() {
                        SCATTATA.store(true, std::sync::atomic::Ordering::Relaxed);
                        web.fotografa(percorso.into(), |ok| {
                            if !ok {
                                protocollo::guaio!("foto di prova del mockup non riuscita");
                            }
                        });
                        self.chiudi_mockup(window, cx);
                    } else if v.da.elapsed() < Duration::from_secs(10) {
                        window.request_animation_frame();
                    }
                }
            }
        }
        // Solo per le foto: la configurazione iniziale al passo «2» o «3» («3+» spunta i primi due progetti).
        #[cfg(feature = "foto")]
        if let Ok(passo) = std::env::var("REGIA_PROVA_BENVENUTO") {
            static FATTO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
            match FATTO.load(std::sync::atomic::Ordering::Relaxed) {
                0 if self.collegato && self.benvenuto.is_some() => {
                    FATTO.store(1, std::sync::atomic::Ordering::Relaxed);
                    if let Some(b) = self.benvenuto.as_mut() {
                        b.passo = if passo.starts_with('3') { benvenuto::Passo::Progetti } else { benvenuto::Passo::Coordinatore };
                    }
                    self.coll.manda(Richiesta::Cerca { testo: String::new() });
                }
                1 if passo.ends_with('+') && self.trovati.len() >= 2 => {
                    FATTO.store(2, std::sync::atomic::Ordering::Relaxed);
                    let primi: Vec<_> = self.trovati.iter().take(2).map(|p| p.cartella.clone()).collect();
                    if let Some(b) = self.benvenuto.as_mut() {
                        b.scelti.extend(primi);
                    }
                }
                _ => {}
            }
        }
        // Solo per le foto: il nome del progetto nuovo scritto; con «!» in fondo lo crea anche.
        #[cfg(feature = "foto")]
        if let Ok(nome) = std::env::var("REGIA_PROVA_NUOVO") {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if self.collegato && !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.apri_nuovo_progetto(cx);
                if let Some(n) = self.nuovo.as_mut() {
                    n.campo.inserisci(nome.trim_end_matches('!'));
                }
                if nome.ends_with('!') {
                    self.conferma_nuovo_progetto(cx);
                }
            }
        }
        let pannello_mockup = self.vista_mockup(f32::from(vp.width), f32::from(vp.height), cx);
        let pulizia = self.vista_pulizia(vw, vh, cx);
        let decisioni = self.vista_decisioni(vw, vh, cx);
        let benvenuto = self.vista_benvenuto(vh, cx);
        self.campi_locali(window, cx);
        let locali = self.vista_locali(vw, vh, cx);
        let nuovo = self.vista_nuovo_progetto(cx);
        // Solo per le foto: il pannello del telefono con un QR e due telefoni finti, senza ponte
        // («conferma» mostra anche la richiesta di un telefono).
        #[cfg(feature = "foto")]
        if let Ok(modo) = std::env::var("REGIA_PROVA_TELEFONO") {
            static FATTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !FATTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                let ora = telefono_vista::adesso();
                let dispositivo = |nome: &str, abbinato: u64, ultimo: Option<u64>, diretto: Option<bool>, collegato: bool| protocollo::InfoDispositivo {
                    chiave: format!("chiave-{nome}"),
                    nome: nome.into(),
                    abbinato,
                    ultimo,
                    diretto,
                    collegato,
                    azioni: if collegato {
                        vec![
                            protocollo::AzioneDispositivo { quando: ora - 60, testo: "ha scritto 42 caratteri in jarvis-code".into() },
                            protocollo::AzioneDispositivo { quando: ora - 300, testo: "ha consentito Bash in jarvis-code".into() },
                        ]
                    } else {
                        Vec::new()
                    },
                };
                let mut eventi = vec![
                    Evento::StatoTelefono { attivo: true, relay: String::new(), acceso: true, errore: None },
                    Evento::QrAbbinamento {
                        url: "jarvisccode://abbina?v=1&nodo=8f3c2a91d0e4b7c65a1f9e2d3c4b5a6978877665544332211ffeeddccbbaa99&n0=1&invito=4d2f9a7c1e8b3d6f0a5c2e9b7d4f1a8c&nome=MacBook%20Pro".into(),
                        scade_s: 287,
                    },
                    Evento::Dispositivi {
                        dispositivi: vec![
                            dispositivo("iPhone", ora - 3 * 86_400, Some(ora - 120), Some(true), true),
                            dispositivo("Pixel 8", ora - 86_400 - 3600, None, None, false),
                        ],
                    },
                ];
                if modo.contains("conferma") {
                    eventi.push(Evento::DaConfermare { abbinamento: 3, nome: "iPad".into(), codice: "482913".into() });
                }
                self.telefono.chiedi_qr(Instant::now());
                for e in &eventi {
                    self.telefono.applica(e);
                }
                self.telefono_aperto = Some(telefono_vista::PannelloTelefono { aperture: 1, ..Default::default() });
            }
        }
        let telefono = self.viste_telefono(window, cx);
        let offerta_sox = self.vista_sox(vw, cx);
        self.prepara_pagina(window, cx);
        let sopra = self.vista_sopra(vw, vh, cx);
        let terminali = self.viste_terminali((vw, vh), dim.primo, rapporto, cx);
        let (fuoco, entita) = (self.fuoco.clone(), cx.entity());
        let pannello_aperto = self.pannello.is_some() || self.decisioni.is_some();
        div()
            .size_full()
            .relative()
            .bg(rgb(tema.tavolo))
            .font_family(self.carattere.clone())
            .text_color(rgb(tema.testo))
            .on_action(cx.listener(|this, _: &ApriImpostazioni, _, cx| {
                if this.decisioni.is_none() {
                    this.da_chiudere = None;
                    this.apri_impostazioni(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &NuovaLocale, _, cx| {
                if this.sopra.is_none() && this.decisioni.is_none() {
                    this.apri_locali(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Nuova, _, cx| {
                if this.sopra.is_none() && this.decisioni.is_none() {
                    this.nuova(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ChiudiSessione, window, cx| {
                if this.sopra.is_some() {
                    this.chiudi_sopra(false, window, cx)
                } else if this.tastiera_ai_terminali() {
                    this.chiudi_terminale(cx)
                } else {
                    this.chiudi_sessione(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Salva, _, cx| this.salva_editor(cx)))
            .on_action(cx.listener(|this, _: &SospendiOra, _, cx| {
                this.sospendi_ora(this.attiva_in_vista());
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RiavviaTutte, _, cx| this.riavvia_tutte(cx)))
            .on_action(cx.listener(|this, _: &ChiudiTutte, _, cx| this.chiedi_chiudi_tutte(false, cx)))
            .on_action(cx.listener(|this, _: &Dettatura, _, cx| {
                // Il custode controlla tutto (prompt libero, richieste, bozza, SoX) e spiega se rifiuta.
                match this.attiva_in_vista() {
                    Some(id) => this.coll.manda(Richiesta::Dettatura { id }),
                    None => {
                        this.avviso = Some(("Dettatura: chiudi ciò che copre le sessioni e scegline una.".into(), Instant::now()))
                    }
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Esci, window, cx| this.esci(window, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    // Un clic fuori dalle tessere libera la ferma e chiude la ricerca.
                    this.fermo.libera();
                    this.ricerca = None;
                    this.da_fare_aperto = false;
                    this.da_chiudere = None;
                    cx.notify();
                }),
            )
            .on_action(cx.listener(|this, _: &Guida, window, cx| this.apri_guida(window, cx)))
            .on_action(cx.listener(|this, _: &Novita, window, cx| this.apri_novita(window, cx)))
            .on_action(cx.listener(|this, _: &ConfigurazioneIniziale, _, cx| {
                if this.sopra.is_none() && this.decisioni.is_none() {
                    this.apri_benvenuto(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Cerca, _, cx| {
                if this.sopra.is_none() && this.decisioni.is_none() {
                    this.apri_ricerca(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Decisioni, window, cx| this.apri_decisioni(window, cx)))
            .on_action(cx.listener(|this, _: &Chiudi, window, cx| {
                // La conferma di un abbinamento sta sopra tutto: Esc vale «No».
                if this.rifiuta_abbinamento(cx) {
                    return;
                }
                if this.nuovo.take().is_some() {
                    cx.notify();
                    return;
                }
                if this.telefono_aperto.is_some() {
                    this.esc_telefono(window, cx);
                    return;
                }
                if this.menu_coord.take_if(|h| *h == window.window_handle()).is_some() || this.aspetto_aperto.take().is_some() || this.chiudi_suggerimento() || this.chiudi_consiglio() {
                    cx.notify();
                    return;
                }
                if this.sopra.is_some() {
                    this.chiudi_sopra(false, window, cx);
                } else if this.decisioni.is_some() {
                    this.chiudi_decisioni(window, cx);
                } else if this.mockup.sospeso.is_some() {
                    // Esc dopo una chiusura non voluta: ripresa dei tasti, niente al terminale.
                    this.mockup.riprendi_tasti();
                    cx.notify();
                } else if this.mockup.in_vista.is_some() {
                    this.chiudi_mockup(window, cx);
                } else if this.pulizia.take().is_some() || this.locali.take().is_some() {
                    // Un campo di Unsloth poteva avere il fuoco: torna alle sessioni.
                    this.fuoco.focus(window, cx);
                    cx.notify();
                } else if this.benvenuto.is_some() {
                    // La configurazione iniziale non si salta con Esc: «Fatto» la chiude.
                } else if this.ricerca.take().is_some() {
                    cx.notify();
                } else if this.pannello.is_some() {
                    this.chiudi_impostazioni(cx);
                } else if this.da_chiudere.take().is_some() {
                    this.fermo.libera();
                    cx.notify();
                } else {
                    // Esc senza nulla da chiudere è del terminale (vim, Claude Code…).
                    cx.propagate();
                }
            }))
            .track_focus(&self.fuoco)
            .on_key_down(cx.listener(Self::tasto))
            // Prima delle tessere: al secondo clic sotto il puntatore può esserci altro, anche una ×.
            .capture_any_mouse_down(cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                // Un clic fuori dai terminali ridà la tastiera alle sessioni.
                if !this.sui_terminali(ev.position, window) {
                    this.fuoco_terminale = Default::default();
                }
                let primo = this.primo_clic_barra.take();
                if let Some(id) = primo.filter(|id| ev.button == MouseButton::Left && ev.click_count == 2 && this.tessera(*id).is_some()) {
                    this.alterna_primo_piano(id, window, cx);
                    cx.stop_propagation();
                } else if ev.click_count == 1 {
                    this.scelta_col_clic = None;
                } else if let Some(r) = this.scelta_col_clic.and_then(|id| this.visto.get(&id)) {
                    // Il doppio clic ha già scelto la sua tessera, che non è più qui sotto.
                    let (x, y) = (f32::from(ev.position.x), f32::from(ev.position.y));
                    if !(r.x..r.x + r.w).contains(&x) || !(r.y..r.y + r.h).contains(&y) {
                        cx.stop_propagation();
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, ev: &gpui::MouseUpEvent, window, cx| {
                this.rilascia_link(ev.position, window, cx);
                this.rilascia_bordo(cx);
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.rilascia_bordo(cx)))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                this.in_chat.mouse();
                this.puntatore_a(Some(ev.position).filter(|p| !this.sui_terminali(*p, window)), cx);
                if this.gesto.is_some() {
                    return;
                }
                // Trascinare dentro il terminale attivo seleziona il testo.
                if ev.pressed_button != Some(MouseButton::Left) {
                    // Il rilascio può essere avvenuto fuori dalla finestra.
                    if this.clic_premuto {
                        this.rilascia_bordo(cx);
                    }
                    return;
                }
                let Some((id, ancora)) = this.ancora else { return };
                let Some(qui) = this.punto_sotto(id, ev.position) else { return };
                let nuova = Some((id, ancora, qui));
                if this.selezione == nuova {
                    return;
                }
                this.selezione = nuova;
                this.sel_testo = this.tessera(id).map(|t| t.griglia.testo(ancora, qui)).unwrap_or_default();
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let vista = entita.downgrade();
                        window.on_mouse_event(move |_: &gpui::MouseExitEvent, _, _, cx| {
                            let _ = vista.update(cx, |this, cx| this.puntatore_a(None, cx));
                        });
                        // Un trascinamento segue il mouse anche sopra ciò che copre la finestra, per
                        // esempio il terminale che si sta spostando: gli elementi sotto non lo sanno.
                        let vista = entita.downgrade();
                        window.on_mouse_event(move |ev: &MouseMoveEvent, fase, window, cx| {
                            if fase == gpui::DispatchPhase::Capture {
                                let _ = vista.update(cx, |this, cx| if this.gesto.is_some() { this.trascina_bordo(ev, window, cx) });
                            }
                        });
                        let vista = entita.downgrade();
                        window.on_mouse_event(move |ev: &gpui::MouseUpEvent, fase, _, cx| {
                            if fase == gpui::DispatchPhase::Capture && ev.button == MouseButton::Left {
                                let _ = vista.update(cx, |this, cx| if this.gesto.is_some() { this.rilascia_bordo(cx) });
                            }
                        });
                        if !pannello_aperto {
                            window.handle_input(&fuoco, ElementInputHandler::new(bounds, entita), cx);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(elementi)
            .children(fascia)
            .children(aree.coordinatore.map(|r| self.bordo_coordinatore(r, cx)))
            // Sotto la barra, i menu e i pannelli, che si aprono sopra a tutto.
            .children(terminali)
            .children(scollegato.then(|| {
                div()
                    .absolute()
                    .top(px(12.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x3a1c22))
                            .border_1()
                            .border_color(rgb(0xff8f8f))
                            .font_family(".SystemUIFont")
                            .text_size(px(12.))
                            .child("Custode non raggiungibile: le sessioni restano vive, riprovo a collegarmi."),
                    )
            }))
            .child(self.barra(vw, cx))
            .children(aree.coordinatore.filter(|_| self.menu_coord.is_some()).map(|r| self.menu_disposizione(r, vw, vh, cx)))
            .children(self.pannello.as_ref().map(|p| self.vista_pannello(p.riga, dim, vp.height, cx)))
            .children(pannello_mockup)
            .children(pulizia)
            .children(benvenuto)
            .children(locali)
            .children(nuovo)
            .children(offerta_sox)
            .children(decisioni)
            .children(sopra)
            .children(telefono)
            // Anche con il pannello del telefono aperto deve vedersi se l'annullamento del QR fallisce.
            .children(avviso.map(|m| {
                div()
                    .absolute()
                    .bottom(px(14.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x14294a))
                            .border_1()
                            .border_color(rgb(0x58769c))
                            .font_family(".SystemUIFont")
                            .text_size(px(12.))
                            .child(m),
                    )
            }))
    }
}

fn main() {
    protocollo::nome::migra_se_serve();
    protocollo::diario::avvia("finestra");
    let dati = dati();
    application().run(move |cx: &mut App| {
        // ⌘Q senza fuoco dentro la finestra (dopo un clic su un bottone, per esempio) arriva qui:
        // passa comunque dalla finestra, che con modifiche non salvate chiede prima di uscire.
        cx.on_action(|_: &Esci, cx| {
            let finestra = cx.windows().into_iter().find_map(|w| w.downcast::<Finestra>());
            match finestra {
                Some(w) => {
                    // La finestra può non avere il fuoco: si ridisegna comunque, per mostrare la domanda.
                    if w
                        .update(cx, |f, window, cx| {
                            f.esci(window, cx);
                            window.refresh();
                        })
                        .is_err()
                    {
                        cx.quit();
                    }
                }
                None => cx.quit(),
            }
        });
        gpui_component::init(cx);
        gpui_component::Theme::change(gpui_component::ThemeMode::Dark, None, cx);
        cx.bind_keys([
            // ⌘ sul Mac, Ctrl+Maiusc su Linux e Windows (vedi scorciatoie.rs).
            KeyBinding::new(scorciatoie::tasto("cmd-,"), ApriImpostazioni, None),
            KeyBinding::new(scorciatoie::tasto("cmd-q"), Esci, None),
            KeyBinding::new(scorciatoie::tasto("escape"), Chiudi, None),
            KeyBinding::new(scorciatoie::tasto("cmd-n"), Nuova, None),
            KeyBinding::new(scorciatoie::tasto("cmd-shift-n"), NuovaLocale, None),
            KeyBinding::new(scorciatoie::tasto("cmd-w"), ChiudiSessione, None),
            KeyBinding::new(scorciatoie::tasto("cmd-k"), Cerca, None),
            KeyBinding::new(scorciatoie::tasto("cmd-s"), Salva, None),
            KeyBinding::new(scorciatoie::tasto("ctrl-alt-d"), Dettatura, None),
            KeyBinding::new(scorciatoie::tasto("cmd-shift-d"), Decisioni, None),
            KeyBinding::new(scorciatoie::tasto("cmd-?"), Guida, None),
        ]);
        cx.set_menus([
            Menu::new("Jarvis CCode").items([
                MenuItem::action("Impostazioni…", ApriImpostazioni),
                MenuItem::separator(),
                MenuItem::action("Cerca progetti e sessioni…", Cerca),
                MenuItem::action("Nuova sessione…", Nuova),
                MenuItem::action("Nuova sessione con…", NuovaLocale),
                MenuItem::action("Chiudi sessione", ChiudiSessione),
                MenuItem::separator(),
                MenuItem::action("Esci da Jarvis CCode", Esci),
            ]),
            Menu::new("Sessione").items([
                MenuItem::action("Dettatura (/voice)", Dettatura),
                MenuItem::action("Sospendi ora", SospendiOra),
                MenuItem::separator(),
                MenuItem::action("Riavvia tutte le sessioni", RiavviaTutte),
                MenuItem::action("Chiudi tutte le sessioni…", ChiudiTutte),
                MenuItem::separator(),
                MenuItem::action("Decisioni…", Decisioni),
            ]),
            Menu::new("Aiuto").items([
                MenuItem::action("Guida di Jarvis CCode", Guida),
                MenuItem::action("Novità", Novita),
                MenuItem::separator(),
                MenuItem::action("Rifai la configurazione iniziale…", ConfigurazioneIniziale),
            ]),
        ]);
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        // Per la foto automatica non sottrarre la tastiera a chi sta lavorando.
        let prova_affianca = cfg!(feature = "foto") && std::env::var_os("REGIA_PROVA_AFFIANCA").is_some();
        let solo_foto = cfg!(feature = "foto") && ["REGIA_PROVA_DECISIONI", "REGIA_PROVA_AFFIANCA"].iter().any(|k| std::env::var(k).as_deref() == Ok("foto"));
        let dati = dati.clone();
        cx.open_window(
            WindowOptions {
                focus: !solo_foto,
                show: !solo_foto,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions { title: Some(concat!("Jarvis CCode (Jarvis Coordinated Code) ", env!("CARGO_PKG_VERSION")).into()), ..Default::default() }),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let (coll, mut arrivi) = Collegamento::avvia(dati.clone());
                    if !prova_affianca {
                        Finestra::controlla_aggiornamenti(cx);
                    }
                    cx.spawn(async move |this, cx| {
                        while let Some(primo) = arrivi.next().await {
                            // Tutto ciò che è già arrivato in un solo aggiornamento, poi al più un
                            // fotogramma ogni 16 ms.
                            let mut lotto = vec![primo];
                            while let Ok(a) = arrivi.try_recv() {
                                lotto.push(a);
                            }
                            let vivo = this.update(cx, |this: &mut Finestra, cx| {
                                for a in lotto {
                                    this.arrivo(a, cx);
                                }
                                cx.notify();
                            });
                            if vivo.is_err() {
                                break;
                            }
                            cx.background_executor().timer(Duration::from_millis(16)).await;
                        }
                    })
                    .detach();
                    #[cfg(feature = "foto")]
                    if let Some(percorso) = std::env::var_os("REGIA_FOTO") {
                        cx.spawn_in(window, async move |_, cx| loop {
                            cx.background_executor().timer(Duration::from_secs(1)).await;
                            // Coperta, la finestra non disegna: per la foto il fotogramma si fa qui.
                            match cx.update(|window, cx| {
                                window.draw(cx).clear(cx);
                                window.render_to_image().and_then(|i| Ok(i.save(&percorso)?))
                            }) {
                                Ok(Ok(())) => {}
                                Ok(Err(e)) => eprintln!("foto: {e:#}"),
                                Err(_) => break,
                            }
                        })
                        .detach();
                    }
                    let imp = Impostazioni::carica(&impostazioni::percorso());
                    let (temi, errori_temi) = temi::carica(&dati.join("temi"));
                    // Solo per le foto: un tema senza toccare le impostazioni salvate.
                    #[cfg(feature = "foto")]
                    let imp = Impostazioni { tema: std::env::var("REGIA_PROVA_TEMA").ok().or(imp.tema.clone()), ..imp };
                    // Solo per le foto: «tutte:Neon Cyan» o «attiva:Monitor».
                    #[cfg(feature = "foto")]
                    let imp = match std::env::var("REGIA_PROVA_RETRO").ok().and_then(|v| v.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))) {
                        Some((modo, profilo)) => Impostazioni {
                            retro: if modo == "tutte" { retro::Modo::Tutte } else { retro::Modo::Attiva },
                            profilo_retro: Some(profilo),
                            ..imp
                        },
                        None => imp,
                    };
                    // Solo per le foto: la cartella dei progetti, senza toccare le impostazioni salvate.
                    #[cfg(feature = "foto")]
                    let imp = match std::env::var("REGIA_PROVA_CARTELLA") {
                        Ok(c) => Impostazioni { cartelle: vec![c], ..imp },
                        Err(_) => imp,
                    };
                    for e in &errori_temi {
                        eprintln!("{e}");
                    }
                    Finestra::crea(coll, imp, temi, &errori_temi, window, cx)
                })
            },
        )
        .detach_and_log_err(cx);
        if !solo_foto {
            cx.activate(true);
        }
    });
}

impl Finestra {
    fn crea(
        coll: Collegamento,
        imp: Impostazioni,
        temi: Vec<temi::Tema>,
        errori_temi: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let presenti = cx.text_system().all_font_names();
        let caratteri: Vec<SharedString> = [
            "JetBrainsMono Nerd Font", "MesloLGS NF", "Hack Nerd Font", "FiraCode Nerd Font", "SF Mono", "Menlo",
            "Monaco", "Courier New",
        ]
        .into_iter()
        .filter(|f| presenti.iter().any(|p| p == f))
        .map(SharedString::from)
        .collect();
        let carattere: SharedString = imp
            .carattere
            .clone()
            .filter(|c| caratteri.iter().any(|x| x == c))
            .map(SharedString::from)
            .or_else(|| caratteri.first().cloned())
            .unwrap_or_else(|| "Menlo".into());
        Self::osserva_chiusura(window, cx);
        let fuoco = cx.focus_handle();
        fuoco.focus(window, cx);
        // Primo avvio su questo Mac: la configurazione iniziale, prima di tutto.
        let benvenuto = (!imp.configurata).then(benvenuto::Benvenuto::nuovo);
        #[cfg(feature = "foto")]
        let benvenuto = benvenuto.filter(|_| std::env::var_os("REGIA_PROVA_AFFIANCA").is_none() && std::env::var_os("REGIA_PROVA_DECISIONI").is_none());
        if benvenuto.is_some() {
            Finestra::controlla_programmi(cx);
        }
        Finestra {
            tessere: Vec::new(),
            file_imp: impostazioni::percorso(),
            carattere_coord: imp.minima,
            carattere_mosaico: imp.minima,
            coll,
            collegato: false,
            attivo: None,
            primo_piano: Default::default(),
            ingrandita_inviata: None,
            clic_premuto: false,
            puntatore: None,
            vicinanza: Default::default(),
            zone_sveglia: None,
            primo_clic_barra: None,
            scelta_col_clic: None,
            a_sinistra: None,
            da_attivare: Vec::new(),
            scelte_comparse: HashMap::new(),
            pila_attese: Default::default(),
            attese: Vec::new(),
            fermo: Fermo::default(),
            ferma_inviata: None,
            trovati: Vec::new(),
            domande: Vec::new(),
            pila: Default::default(),
            standby: Default::default(),
            richieste: Default::default(),
            in_chat: Default::default(),
            risorse: None,
            da_fare_aperto: false,
            mockup: Default::default(),
            web: None,
            confronto: None,
            #[cfg(feature = "foto")]
            prova_affianca: None,
            rifiutato: None,
            rifocalizza: false,
            sopra: None,
            liberi: Vec::new(),
            fuoco_terminale: Default::default(),
            libero_chiesto: None,
            libero_atteso: false,
            terminale_da_chiudere: None,
            accesso_atteso: None,
            libero_annullato: false,
            schede: HashMap::new(),
            proposte: HashMap::new(),
            suggerimento_aperto: None,
            consiglio_aperto: None,
            scelte_chiuse: Default::default(),
            scrive_in: Default::default(),
            coord: Default::default(),
            spegni_coord: false,
            discussioni: Default::default(),
            deploy: Default::default(),
            filtro_tag: None,
            pulizia: None,
            decisioni: None,
            locali: None,
            benvenuto,
            nuovo: None,
            telefono: Default::default(),
            telefono_aperto: None,
            telefono_sveglia: false,
            sox: None,
            aspetto_aperto: None,
            revisioni: Default::default(),
            aggiornamento: None,
            verifica: None,
            retro_era_in_uso: false,
            uscendo: false,
            dialogo: None,
            interrotte: Default::default(),
            bozze: HashMap::new(),
            tema: temi.iter().find(|t| Some(&t.nome) == imp.tema.as_ref()).cloned().unwrap_or_else(temi::notte),
            temi,
            retro_imm: Vec::new(),
            retro_pesante: false,
            retro_costo: 0.,
            retro_t0: Instant::now(),
            retro_sveglia: false,
            retro_passo: None,
            solo_pila: false,
            ricerca: None,
            attiva_inviata: None,
            corsa: HashMap::new(),
            visto: HashMap::new(),
            disposizione: None,
            gesto: None,
            menu_coord: None,
            distacco: Default::default(),
            marcato: None,
            premuto: None,
            sel_testo: String::new(),
            da_chiudere: None,
            generazione: 0,
            rett: HashMap::new(),
            celle: HashMap::new(),
            rett_generazione: usize::MAX,
            attivo_visibile: false,
            titolo_h: 16.,
            ancora: None,
            selezione: None,
            link_premuto: None,
            testo_coord: None,
            carattere,
            caratteri,
            imp,
            pannello: None,
            aperture: 0,
            fuoco,
            avviso: (!errori_temi.is_empty()).then(|| (errori_temi.join("\n"), Instant::now())),
            evidenza: Default::default(),
            fotogrammi: 0,
            speso: Duration::ZERO,
            da: Instant::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La tessera sollevata non esce in verticale dal suo posto: la barra del titolo della
    /// tessera sopra o sotto resta intera.
    #[test]
    fn la_tessera_sollevata_non_copre_le_barre_vicine() {
        let r = Rett { x: 0., y: 100., w: 400., h: 300. };
        let (q, _, _) = riquadro_sollevato(r, 1.);
        assert!(q.y >= r.y && q.y + q.h <= r.y + r.h, "{q:?}");
        assert!(q.w > r.w - 4., "di lato si solleva ancora");
    }
    use protocollo::{Linea, Tratto};

    #[gpui::test]
    fn icona_primo_piano_ingrandisce_riduce_e_sposta_la_tastiera(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for id in 1..=5 {
                let info = Info {
                    id,
                    cartella: std::env::temp_dir(),
                    nome: format!("sessione {id}"),
                    uuid: format!("prova-{id}"),
                    sintesi: if id == 2 { protocollo::Sintesi::AspettaTe } else { protocollo::Sintesi::InProduzione },
                    libera: false,
                    coordinatore: false,
                    sola_lettura: false,
                    locale: None,
                    codex: false,
                    goose: false,
                };
                f.evento(Evento::Aperta { info });
            }
            f
        });
        let clic = |cx: &mut gpui::VisualTestContext, p, numero| {
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: numero, ..Default::default() });
            cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
            cx.run_until_parked();
        };
        let icona = |cx: &mut gpui::VisualTestContext, id, numero| {
            // Estremità destra della barra, anche quando resta solo il titolo.
            let p = vista.update(cx, |f, _| {
                let r = f.visto[&id];
                point(px(r.x + r.w - 16. - PULSANTE_PRIMO_PIANO_W), px(r.y + 10.))
            });
            clic(cx, p, numero);
            vista.update(cx, |f, _| {
                assert!(!f.clic_premuto);
                f.primo_piano.aggiorna(&[1, 2, 3, 4, 5])
            })
        };
        assert_eq!(icona(cx, 3, 1), Some(3));
        vista.update(cx, |f, _| assert!(f.rett[&3].h > 4. * f.rett[&2].h));
        cx.simulate_keystrokes("enter");
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Tasti { id: 3, .. })));
        assert_eq!(icona(cx, 3, 1), None);

        // Il lucchetto a sinistra ha un'azione propria e non cambia il primo piano.
        let r = vista.update(cx, |f, _| f.visto[&1]);
        clic(cx, point(px(r.x + 16.), px(r.y + 10.)), 1);
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Blocca { id: 1 })));
        vista.update(cx, |f, _| assert_eq!(f.primo_piano.aggiorna(&[1, 2, 3, 4, 5]), None));

        // Il doppio clic sul nome e il pulsante devono agire sullo stesso primo piano.
        let nome = point(px(r.x + 48.), px(r.y + 10.));
        clic(cx, nome, 1);
        clic(cx, nome, 2);
        vista.update(cx, |f, _| assert_eq!(f.primo_piano.aggiorna(&[1, 2, 3, 4, 5]), Some(1)));
        cx.simulate_resize(size(px(520.), px(480.)));
        cx.run_until_parked();
        vista.update(cx, |f, _| assert!(f.rett[&2].h <= mosaico::TITOLO_H));
        assert_eq!(icona(cx, 2, 1), Some(2));
        cx.simulate_keystrokes("enter");
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Tasti { id: 2, .. })));
        // Anche se il sistema lo conta come secondo clic, la barra non deve scattare a sua volta.
        assert_eq!(icona(cx, 2, 2), None);
    }

    /// Un clic dà subito spazio alla tessera, senza aspettare un eventuale doppio clic; il secondo
    /// clic sulla barra vale per quella tessera anche se sotto il puntatore ora c'è altro.
    #[gpui::test]
    fn il_clic_agisce_subito_e_il_doppio_clic_resta_suo(cx: &mut gpui::TestAppContext) {
        let (coll, _richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for id in 1..=5 {
                let info = Info {
                    id,
                    cartella: std::env::temp_dir(),
                    nome: format!("sessione {id}"),
                    uuid: format!("prova-{id}"),
                    sintesi: protocollo::Sintesi::InProduzione,
                    libera: false,
                    coordinatore: false,
                    sola_lettura: false,
                    locale: None,
                    codex: false,
                    goose: false,
                };
                f.evento(Evento::Aperta { info });
            }
            f
        });
        cx.run_until_parked();
        let premi = |cx: &mut gpui::VisualTestContext, p, numero| {
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: numero, ..Default::default() });
            cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
            cx.run_until_parked();
        };
        let area = |r: Rett| r.w * r.h;
        // Nel corpo e sulla barra: l'orologio di prova non avanza, quindi nessuna attesa.
        for dy in [40., 10.] {
            for id in 1..=5 {
                let r = vista.update(cx, |f, _| f.visto[&id]);
                if vista.update(cx, |f, _| f.attivo) == Some(id) {
                    continue;
                }
                premi(cx, point(px(r.x + 60.), px(r.y + dy)), 1);
                vista.update(cx, |f, _| {
                    assert_eq!(f.attivo, Some(id));
                    assert!(area(f.visto[&id]) > area(r), "la {id} non è cresciuta subito");
                });
            }
        }
        // Col tasto premuto il mosaico sta fermo, o si selezionerebbe altro testo. Il rilascio
        // fuori dalla finestra si scopre al primo movimento.
        let (id, r) = vista.update(cx, |f, _| (1..=5).find(|i| f.attivo != Some(*i)).map(|i| (i, f.visto[&i])).unwrap());
        let p = point(px(r.x + 60.), px(r.y + 40.));
        cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: 1, ..Default::default() });
        cx.run_until_parked();
        vista.update(cx, |f, _| assert_eq!((f.attivo, f.visto[&id]), (Some(id), r)));
        cx.simulate_mouse_move(p, None, Default::default());
        cx.run_until_parked();
        vista.update(cx, |f, _| assert!(area(f.visto[&id]) > area(r)));
        let mut spostate = 0;
        for id in 1..=5 {
            if vista.update(cx, |f, _| f.attivo) == Some(id) {
                continue;
            }
            let r = vista.update(cx, |f, _| f.visto[&id]);
            let p = point(px(r.x + 60.), px(r.y + 10.));
            premi(cx, p, 1);
            let ora = vista.update(cx, |f, _| f.visto[&id]);
            let sulla_barra = (ora.x..ora.x + ora.w).contains(&(r.x + 60.)) && (ora.y..ora.y + 20.).contains(&(r.y + 10.));
            spostate += u32::from(!sulla_barra);
            premi(cx, p, 2);
            vista.update(cx, |f, _| {
                assert_eq!((f.attivo, f.primo_piano.aggiorna(&[1, 2, 3, 4, 5])), (Some(id), Some(id)));
                f.primo_piano.alterna(id);
            });
            vista.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        assert!(spostate > 0, "nessuna barra si è spostata: la prova non dice nulla");
    }

    /// Sotto il puntatore il bordo cambia, ma non si confonde con quello della tessera attiva.
    #[test]
    fn bordo_sotto_il_puntatore_distinguibile_in_ogni_tema() {
        for t in temi::propri().iter().chain([&temi::notte()]) {
            let b = bordo_sotto(t);
            assert!(b != t.bordo && b != t.bordo_attivo, "{}", t.nome);
        }
    }

    /// Trascinare nel corpo di una tessera seleziona il testo: su quella attiva e anche partendo
    /// da una che non lo è (il primo clic la attiva e comincia la selezione).
    /// «×» nella barra: il primo clic chiede conferma sulla tessera, il secondo la chiude.
    #[gpui::test]
    fn la_x_chiude_la_sessione_dopo_la_conferma(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for id in 1..=2 {
                let info = Info {
                    id,
                    cartella: std::env::temp_dir(),
                    nome: format!("sessione {id}"),
                    uuid: format!("prova-{id}"),
                    sintesi: protocollo::Sintesi::AspettaPrompt,
                    libera: false,
                    coordinatore: false,
                    sola_lettura: false,
                    locale: None,
                    codex: false,
                    goose: false,
                };
                f.evento(Evento::Aperta { info });
            }
            f
        });
        cx.run_until_parked();
        vista.update(cx, |f, cx| f.chiedi_chiusura(2, cx));
        assert!(!richieste.try_iter().any(|r| matches!(r, Richiesta::Chiudi { .. })), "il primo clic chiede solo conferma");
        vista.update(cx, |f, _| assert_eq!((f.attivo, f.da_chiudere), (Some(2), Some(2))));
        vista.update(cx, |f, cx| f.chiedi_chiusura(2, cx));
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Chiudi { id: 2 })));
    }

    #[gpui::test]
    fn trascinare_seleziona_il_testo(cx: &mut gpui::TestAppContext) {
        let (coll, _richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for id in 1..=4 {
                let info = Info {
                    id,
                    cartella: std::env::temp_dir(),
                    nome: format!("sessione {id}"),
                    uuid: format!("prova-{id}"),
                    sintesi: protocollo::Sintesi::AspettaPrompt,
                    libera: false,
                    coordinatore: false,
                    sola_lettura: false,
                    locale: None,
                    codex: false,
                    goose: false,
                };
                f.evento(Evento::Aperta { info });
                let linee = (0..6u16).map(|i| (i, Linea { t: format!("riga {i} della sessione {id} con del testo"), s: vec![], l: vec![] })).collect();
                f.evento(Evento::Righe { id, cols: 60, righe: 6, cursore: None, completo: true, linee, app_cursore: false, scorrimento: 0 });
            }
            f
        });
        cx.run_until_parked();
        let trascina = |cx: &mut gpui::VisualTestContext, da: gpui::Point<Pixels>, a: gpui::Point<Pixels>| {
            cx.simulate_mouse_move(da, None, Default::default());
            cx.simulate_event(MouseDownEvent { position: da, button: MouseButton::Left, click_count: 1, ..Default::default() });
            cx.simulate_mouse_move(a, Some(MouseButton::Left), Default::default());
            cx.simulate_mouse_up(a, MouseButton::Left, Default::default());
            cx.run_until_parked();
        };
        let corpo = |cx: &mut gpui::VisualTestContext, id: u64| {
            vista.update(cx, |f, _| {
                let r = f.visto[&id];
                let y = r.y + 3. + f.titolo_h + 4.;
                (point(px(r.x + 12.), px(y)), point(px(r.x + 90.), px(y + 20.)))
            })
        };
        // Tessera non attiva: il trascinamento la attiva e seleziona.
        let (da, a) = corpo(cx, 2);
        trascina(cx, da, a);
        vista.update(cx, |f, _| {
            assert_eq!(f.attivo, Some(2));
            assert!(f.selezione.is_some_and(|s| s.0 == 2), "nessuna selezione partendo da una tessera non attiva");
            assert!(f.sel_testo.contains("sessione 2"), "{:?}", f.sel_testo);
        });
        // Tessera già attiva.
        let (da, a) = corpo(cx, 2);
        trascina(cx, da, a);
        vista.update(cx, |f, _| assert!(f.selezione.is_some_and(|s| s.0 == 2) && f.sel_testo.contains("sessione 2"), "{:?}", f.sel_testo));
    }

    /// Un clic su un link apre la pagina sopra il mosaico; trascinarci sopra seleziona e basta.
    #[gpui::test]
    fn clic_su_un_link_apre_la_pagina(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for (id, coordinatore) in [(1, false), (2, false), (3, true)] {
                let info = Info {
                    id,
                    cartella: std::env::temp_dir(),
                    nome: format!("sessione {id}"),
                    uuid: format!("prova-{id}"),
                    sintesi: protocollo::Sintesi::AspettaPrompt,
                    libera: false,
                    coordinatore,
                    sola_lettura: false,
                    locale: None,
                    codex: false,
                    goose: false,
                };
                f.evento(Evento::Aperta { info });
                let t = format!("https://esempio.it/{id} poi");
                f.evento(Evento::Righe {
                    id, cols: 60, righe: 1, cursore: None, completo: true,
                    linee: vec![(0, Linea { t, ..Default::default() })], app_cursore: false, scorrimento: 0,
                });
            }
            f.evento(Evento::StatoCoordinatore { modo: protocollo::ModoCoordinatore::Claude, voce: false, id: Some(3) });
            f
        });
        cx.run_until_parked();
        let clic = |cx: &mut gpui::VisualTestContext, da: gpui::Point<Pixels>, a: gpui::Point<Pixels>, modifiers: gpui::Modifiers| {
            cx.simulate_mouse_move(da, None, modifiers);
            cx.simulate_event(MouseDownEvent { position: da, button: MouseButton::Left, click_count: 1, modifiers, ..Default::default() });
            if a != da {
                cx.simulate_mouse_move(a, Some(MouseButton::Left), modifiers);
            }
            cx.simulate_mouse_up(a, MouseButton::Left, modifiers);
            cx.run_until_parked();
        };
        let punto = |cx: &mut gpui::VisualTestContext, id: u64, car: f32| {
            vista.update(cx, |f, _| {
                let (x, y) = f.origine_testo(id).unwrap();
                let (cw, ch) = f.celle[&id];
                point(px(x + cw * (car + 0.5)), px(y + ch * 0.5))
            })
        };
        let pagina = |cx: &mut gpui::VisualTestContext| {
            let p = vista.update(cx, |f, cx| {
                cx.notify();
                match f.sopra.take() {
                    Some(sovrapposta::Sopra::Pagina(p)) => Some(p.indirizzo().to_string()),
                    _ => None,
                }
            });
            cx.run_until_parked();
            p
        };
        // Anche sulla tessera non attiva e nel terminale del coordinatore.
        for id in [1, 2, 3] {
            let p = punto(cx, id, 4.);
            clic(cx, p, p, Default::default());
            assert_eq!(pagina(cx), Some(format!("https://esempio.it/{id}")), "sessione {id}");
        }
        // ⌘+clic fa lo stesso, e non scrive l'indirizzo in un terminale libero.
        let p = punto(cx, 1, 4.);
        let cmd = if cfg!(target_os = "macos") { gpui::Modifiers::command() } else { gpui::Modifiers::control() };
        clic(cx, p, p, cmd);
        assert_eq!(pagina(cx).as_deref(), Some("https://esempio.it/1"));
        assert!(!richieste.try_iter().any(|r| matches!(r, Richiesta::ApriLibero { .. })));
        // Fuori dal link e trascinando non si apre niente.
        let fuori = punto(cx, 1, 22.);
        clic(cx, fuori, fuori, Default::default());
        assert_eq!(pagina(cx), None);
        // Quel clic ha attivato la tessera, che ora è più grande.
        let (p, fuori) = (punto(cx, 1, 4.), punto(cx, 1, 22.));
        clic(cx, p, fuori, Default::default());
        assert_eq!(pagina(cx), None);
        vista.update(cx, |f, _| assert!(f.sel_testo.contains("esempio.it"), "{:?}", f.sel_testo));
    }

    /// Il suggerimento di Claude nel prompt non deve sembrare testo già scritto.
    #[test]
    fn il_testo_attenuato_si_distingue_da_quello_scritto_e_resta_leggibile() {
        let tratto = |da, a, fg, bg, tenue| Tratto { da, a, fg, bg, grassetto: false, tenue };
        let testo = protocollo::PREDEFINITO_TESTO;
        let distanza = |a: u32, b: u32| [16, 8, 0].iter().map(|s| (((a >> s) & 0xff) as i32 - ((b >> s) & 0xff) as i32).abs()).sum::<i32>();
        for t in temi::propri().iter().chain([&temi::notte()]) {
            let l = Linea { t: "ab cd".into(), s: vec![tratto(0, 2, testo, None, true), tratto(3, 5, testo, Some(0x336699), true)], l: vec![] };
            let (_, hl, _) = riga_stilizzata(&l, None, None, &[], t);
            for (i, fondo) in [(0, t.tessera), (1, 0x336699)] {
                let atteso = temi::mescola(t.testo, fondo, 0.5);
                assert_eq!(hl[i].1.color, Some(rgb(atteso).into()), "{}", t.nome);
            }
            let a_meta = temi::mescola(t.testo, t.tessera, 0.5);
            assert!(distanza(a_meta, t.testo) > 100 && distanza(a_meta, t.tessera) > 100, "{}", t.nome);
            // Il cursore e la selezione restano pieni.
            let (_, hl, _) = riga_stilizzata(&l, None, Some(0), &[], t);
            assert_eq!(hl[0].1.color, Some(rgb(t.tessera).into()));
        }
    }

    #[test]
    fn stili_senza_sovrapposizioni() {
        let l = Linea { t: "àbc def".into(), s: vec![Tratto { da: 1, a: 5, fg: 0xff0000, bg: None, grassetto: true, tenue: false }], l: vec![] };
        let (t, hl, _) = riga_stilizzata(&l, Some(3..6), Some(0), &[], &temi::notte());
        assert_eq!(t.as_ref(), "àbc def");
        // Gli intervalli sono in byte, ordinati e non sovrapposti.
        let mut fine = 0;
        for (r, _) in &hl {
            assert!(r.start >= fine && r.end > r.start && t.is_char_boundary(r.start) && t.is_char_boundary(r.end));
            fine = r.end;
        }
        // Cursore sul primo carattere (à, due byte).
        assert_eq!(hl[0].0, 0..2);
    }
}
