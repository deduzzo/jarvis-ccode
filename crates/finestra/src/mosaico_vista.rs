//! Logica del mosaico nella finestra, senza interfaccia: pesi dagli stati, tessera ferma,
//! colori degli stati e animazione degli spostamenti.

use mosaico::{Ferma, Minimi, Rett, Tessera};
use protocollo::{PESO_STANDBY, Sintesi, TipoRichiesta, peso};

/// Spazio tra i bordi della tessera e la griglia del terminale, titolo escluso.
const MARGINI_W: f32 = 14.;
const MARGINI_H: f32 = 10.;
const COLONNE: u16 = 30;
const RIGHE: u16 = 6;

pub fn cella(carattere: f32, rapporto: f32) -> (f32, f32) {
    (rapporto * carattere, (carattere * 1.3).round())
}

pub fn minimi(carattere: f32, rapporto: f32, titolo_h: f32, consiglio: bool, curvatura: f32) -> Minimi {
    let (cw, ch) = cella(carattere, rapporto);
    // I 2 punti di bordo per lato sono esterni allo schermo curvo.
    let w = MARGINI_W - 4. + f32::from(COLONNE) * cw;
    let riga = if consiglio { crate::consiglio::altezza(carattere, ch) } else { 0. };
    let h = MARGINI_H - 4. + f32::from(RIGHE) * ch + riga;
    let (w, h) = crate::retro::ingombro(curvatura, w, h);
    // Evita di chiedere un punto in più per il solo errore di calcolo (es. 30 × 7,2).
    let intero = |x: f32| (x - 0.001).ceil();
    Minimi { w: intero(w + 4.).max(mosaico::MIN_W), h: titolo_h + 4. + intero(h) }
}

pub fn griglia(r: Rett, (cw, ch): (f32, f32), titolo_h: f32, extra_h: f32, curvatura: f32) -> (u16, u16) {
    // Il custode riceve la misura finale, anche mentre il disegno si sposta.
    let rientro = crate::retro::rientro(curvatura, r.w - 4., r.h - 4. - titolo_h);
    // Stessa tolleranza dei tagli del mosaico per le divisioni frazionarie.
    let cols = ((r.w + 0.01 - MARGINI_W - 2. * rientro.0) / cw) as u16;
    let righe = ((r.h + 0.01 - titolo_h - MARGINI_H - extra_h - 2. * rientro.1) / ch) as u16;
    (cols.max(2), righe.max(1))
}

/// Scelta dell'utente, indipendente dalla tastiera e dall'evidenza del coordinatore.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrimoPiano(Option<u64>);

impl PrimoPiano {
    pub fn attivo(&self) -> bool {
        self.0.is_some()
    }

    pub fn contiene(&self, id: u64) -> bool {
        self.0 == Some(id)
    }

    pub fn alterna(&mut self, id: u64) {
        self.0 = (self.0 != Some(id)).then_some(id);
    }

    /// Uscita e rientro possono arrivare nello stesso lotto, prima del prossimo disegno.
    pub fn evento(&mut self, evento: &protocollo::Evento) {
        use protocollo::Evento;
        if let Evento::Uscita { id } | Evento::Pila { id, in_pila: true } | Evento::Standby { id, .. } = evento
            && self.contiene(*id)
        {
            self.0 = None;
        }
    }

    /// Una tessera uscita dal mosaico non riprende il primo piano se rientra.
    pub fn aggiorna(&mut self, visibili: &[u64]) -> Option<u64> {
        self.0 = self.0.filter(|id| visibili.contains(id));
        self.0
    }
}

/// Il primo piano sospende i pesi per stato. In automatico chi scrive pesa almeno 12, chi è
/// in una discussione confermata almeno 4, quella che il coordinatore vuole mostrare quanto una che aspetta.
pub fn pesi(
    sessioni: &[(u64, Sintesi)],
    attivo: Option<u64>,
    evidenziata: Option<u64>,
    discussioni: &[protocollo::InfoDiscussione],
    primo_piano: Option<u64>,
) -> Vec<Tessera> {
    if let Some(primo) = primo_piano {
        // Circa il 90% alla scelta dell'utente, indipendentemente dal numero di vicine.
        let grande = 9. * PESO_STANDBY * sessioni.len().saturating_sub(1).max(1) as f32;
        return sessioni
            .iter()
            .map(|&(id, _)| Tessera { id, peso: if id == primo { grande } else { PESO_STANDBY } })
            .collect();
    }
    let in_discussione = |id| protocollo::stato::in_discussione(id, discussioni);
    sessioni
        .iter()
        .map(|&(id, s)| Tessera {
            id,
            peso: if evidenziata == Some(id) { peso(Sintesi::AspettaTe, false, false) } else { peso(s, attivo == Some(id), in_discussione(id)) },
        })
        .collect()
}

/// Quanto resta in evidenza una tessera chiesta dal coordinatore.
pub const EVIDENZA: std::time::Duration = std::time::Duration::from_secs(8);

/// La tessera che il coordinatore vuole mostrare all'utente: si ingrandisce e si colora per
/// qualche secondo. Non diventa attiva e non prende la tastiera: quello lo fa solo un clic.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evidenza(Option<(u64, std::time::Instant)>);

impl Evidenza {
    pub fn chiedi(&mut self, id: u64, ora: std::time::Instant) {
        self.0 = Some((id, ora));
    }

    /// La tessera in evidenza adesso, se c'è.
    pub fn di(&self, ora: std::time::Instant) -> Option<u64> {
        self.0.filter(|(_, t)| ora.saturating_duration_since(*t) < EVIDENZA).map(|(id, _)| id)
    }

    /// Un clic dell'utente (o la tessera chiusa) la toglie.
    pub fn togli(&mut self) {
        self.0 = None;
    }
}

/// La tessera in cui si scrive resta dov'è finché non si invia.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fermo {
    pub ferma: Option<Ferma>,
    /// Il primo tasto è arrivato prima che la tessera fosse disposta: si ferma al prossimo disegno.
    pub in_attesa: Option<u64>,
}

impl Fermo {
    /// Un tasto (o un clic nel corpo) nella tessera `id`, che ora sta in `rett`.
    pub fn tasto(&mut self, id: u64, rett: Option<Rett>, invio: bool) {
        if invio {
            return self.libera();
        }
        if self.ferma.is_some_and(|f| f.id == id) {
            return;
        }
        self.ferma = rett.map(|rett| Ferma { id, rett });
        self.in_attesa = if rett.is_none() { Some(id) } else { None };
    }

    pub fn libera(&mut self) {
        *self = Fermo::default();
    }

    /// Il custode deve sapere che si sta scrivendo anche in primo piano. Il rettangolo
    /// invece si riprende solo al ritorno alla disposizione automatica.
    pub fn per_mosaico(&mut self, primo_piano: Option<u64>) -> Option<Ferma> {
        if primo_piano.is_some() && let Some(f) = self.ferma.take() {
            self.in_attesa = Some(f.id);
        }
        self.ferma
    }

    /// Dopo una disposizione: completa una ferma rimasta in attesa.
    pub fn disposta(&mut self, rett_di: impl Fn(u64) -> Option<Rett>) {
        if let Some(id) = self.in_attesa.take() {
            self.ferma = rett_di(id).map(|rett| Ferma { id, rett });
        }
    }
}

/// Colore dell'etichetta «in discussione», quello del segno della discussione.
pub const COLORE_DISCUSSIONE: u32 = 0xd9ccff;

/// Etichetta e colore dello stato nella tessera, con «in discussione» (vedi
/// `protocollo::stato::etichetta`).
pub fn stato(s: Sintesi, in_discussione: bool) -> (&'static str, u32) {
    let e = protocollo::stato::etichetta(s, in_discussione);
    (e, if e == "in discussione" { COLORE_DISCUSSIONE } else { colore(s) })
}

/// Colore dell'etichetta dello stato.
pub fn colore(s: Sintesi) -> u32 {
    match s {
        Sintesi::AspettaTe => ATTESA,
        Sintesi::AspettaPrompt => 0x5ee0d0,
        Sintesi::InProduzione => 0xc8d3e6,
        Sintesi::Sconosciuto => 0x9fb3d1,
    }
}

/// La richiesta e lo stato possono arrivare in due fotogrammi diversi.
pub fn avviso_striscia(s: Sintesi, richiesta: Option<&TipoRichiesta>, domanda: bool, mockup: bool) -> Option<&'static str> {
    match richiesta {
        Some(TipoRichiesta::Permesso { .. }) => Some("permesso"),
        Some(TipoRichiesta::Domanda { .. }) => Some("domanda"),
        None if domanda => Some("domanda"),
        None if mockup => Some("mockup"),
        None if s == Sintesi::AspettaTe => Some(s.etichetta()),
        None => None,
    }
}

/// Quanta strada è fatta al tempo `t`: parte piano, corre, si posa piano. Con la partenza lenta
/// l'occhio aggancia la tessera prima che si allontani. È la curva di Bézier (.45, 0, .15, 1).
pub fn viaggio(t: f32) -> f32 {
    if t <= 0. || t >= 1. {
        return t.clamp(0., 1.);
    }
    let bezier = |a: f32, b: f32, u: f32| 3. * a * u * (1. - u).powi(2) + 3. * b * u * u * (1. - u) + u.powi(3);
    let (mut basso, mut alto) = (0., 1.);
    for _ in 0..20 {
        let m = (basso + alto) / 2.;
        if bezier(0.45, 0.15, m) < t { basso = m } else { alto = m }
    }
    bezier(0., 1., (basso + alto) / 2.)
}

/// Come si vede il volo della tessera scelta al tempo `t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volo {
    /// Contorno acceso attorno alla scelta.
    pub alone: f32,
    /// Opacità del suo testo.
    pub testo: f32,
    /// Opacità delle tessere che le passano sotto.
    pub altre: f32,
}

pub fn volo(t: f32) -> Volo {
    if t >= 1. {
        return Volo { alone: 0., testo: 1., altre: 1. };
    }
    let t = t.max(0.);
    let liscio = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    Volo { alone: 1. - liscio((t - 0.7) / 0.3), testo: 0.3 + 0.7 * liscio((t - 0.45) / 0.55), altre: 1. - 0.6 * (std::f32::consts::PI * t).sin() }
}

/// Rettangolo a metà strada fra `da` e `a`, con `t` da 0 a 1.
pub fn tra(da: Rett, a: Rett, t: f32, minimi: Minimi) -> Rett {
    // Quando torna visibile il corpo, si parte dal posto del titolo ma già a misura leggibile,
    // senza uscire dallo spazio che contiene partenza e arrivo.
    let da = if !minimi.leggibile(da) && minimi.leggibile(a) {
        let (x, y) = (da.x.min(a.x), da.y.min(a.y));
        let (fx, fy) = ((da.x + da.w).max(a.x + a.w), (da.y + da.h).max(a.y + a.h));
        let (w, h) = (da.w.max(minimi.w), da.h.max(minimi.h));
        Rett { x: da.x.min(fx - w).max(x), y: da.y.min(fy - h).max(y), w, h }
    } else {
        da
    };
    let e = viaggio(t);
    let m = |x: f32, y: f32| if t >= 1. { y } else { x + (y - x) * e };
    Rett { x: m(da.x, a.x), y: m(da.y, a.y), w: m(da.w, a.w), h: m(da.h, a.h) }
}

/// Titolo della tessera: il nome e, se ce ne sono, i sottoagenti attivi.
pub fn titolo(nome: &str, agenti: u32) -> String {
    if agenti == 0 { nome.to_string() } else { format!("{nome} (+{agenti})") }
}

/// Quanto occupano, in punti, le parti della barra del titolo.
#[derive(Clone, Copy, Default)]
pub struct Ingombri {
    /// Il solo nome, e il nome con ciò che lo segue (sottoagenti, sola lettura, scorrimento).
    pub nome: f32,
    pub completo: f32,
    /// I collegamenti con altre sessioni: scritti per intero, o solo quanti sono.
    pub estesi: f32,
    pub contati: f32,
    /// Contesto alto, blocco, processi appesi.
    pub avvisi: f32,
    /// Locale, Codex o Goose.
    pub marchio: f32,
    /// La scritta dello stato, e il minimo per capirla se si accorcia.
    pub stato: f32,
    pub stato_minimo: f32,
    /// Il pulsante dell'aspetto.
    pub pulsante: f32,
    pub misure: f32,
}

/// Che cosa entra nella barra del titolo.
#[derive(Debug, PartialEq)]
pub struct Barra {
    /// La larghezza che il nome non cede a nessuno.
    pub nome: f32,
    pub completo: bool,
    pub estesi: bool,
    pub stato: bool,
    pub pulsante: bool,
    pub misure: bool,
}

/// Prima il nome, poi quanti collegamenti e gli avvisi; il resto solo se avanza posto, senza
/// lasciare mozziconi. Con `pulsanti` da premere il nome si ferma a metà barra.
pub fn barra(w: f32, i: Ingombri, pulsanti: bool) -> Barra {
    let fissi = i.avvisi + i.marchio;
    let resto = i.stato + i.pulsante;
    let estesi = i.nome + fissi + resto + i.estesi <= w;
    let usato = fissi + if estesi { i.estesi } else { i.contati };
    let completo = i.completo + usato + resto <= w;
    let titolo = if completo { i.completo } else { i.nome };
    let limite = if pulsanti { w / 2. } else { (w - i.contati - i.avvisi).max(w / 2.) };
    let stato = titolo + usato + i.stato.min(i.stato_minimo) <= w;
    let pulsante = titolo + usato + if stato { i.stato.min(i.stato_minimo) } else { 0. } + i.pulsante <= w;
    Barra { nome: titolo.min(limite).max(0.), completo, estesi, stato, pulsante, misure: titolo + usato + resto + i.misure <= w }
}

/// Colori dei motori diversi da Claude, gli stessi del pannello «Nuova sessione».
pub const COLORE_CODEX: u32 = 0x7fd8a8;
pub const COLORE_GOOSE: u32 = 0x8fc7ff;
// Tre colori diversi fra loro.
const _: () = assert!(crate::locali_vista::COLORE_LOCALE != COLORE_CODEX && COLORE_CODEX != COLORE_GOOSE);

/// Il marchio della tessera per le sessioni che non usano Claude: «locale · <modello>» con il
/// colore delle sessioni locali, «Codex» e «Goose» con i loro. `None` per Claude.
pub fn marchio(info: &protocollo::Info) -> Option<(String, u32)> {
    match &info.locale {
        Some(m) => Some((format!("locale · {}", m.rsplit('/').next().unwrap_or(m).trim_end_matches("-GGUF")), crate::locali_vista::COLORE_LOCALE)),
        None if info.codex => Some(("Codex".into(), COLORE_CODEX)),
        None if info.goose => Some(("Goose".into(), COLORE_GOOSE)),
        None => None,
    }
}

/// Memoria leggibile: MB sotto il gigabyte, GB con un decimale (virgola) sopra.
pub fn formato_memoria(mb: u32) -> String {
    if mb < 1024 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", mb as f32 / 1024.).replace('.', ",")
    }
}

/// Colore caldo oltre le soglie, altrimenti quello tenue della barra.
pub const CALDO: u32 = 0xffb454;
/// Chi aspetta una risposta dell'utente, ovunque: tessera, pila in basso, «Da fare».
pub const ATTESA: u32 = 0xffdd3c;
pub const TENUE: u32 = 0x8b97ab;
pub const CPU_ALTA: f32 = 80.;
pub const MEMORIA_ALTA_MB: u32 = 2048;

pub fn colore_cpu(cpu: f32) -> u32 {
    if cpu > CPU_ALTA { CALDO } else { TENUE }
}

pub fn colore_memoria(mb: u32) -> u32 {
    if mb > MEMORIA_ALTA_MB { CALDO } else { TENUE }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mosaico::{Posto, disponi};

    #[test]
    fn evidenza_non_cambia_la_tessera_attiva() {
        let s = [(1, Sintesi::InProduzione), (2, Sintesi::InProduzione), (3, Sintesi::InProduzione)];
        let attivo = Some(1);
        let ora = std::time::Instant::now();
        let mut e = Evidenza::default();
        e.chiedi(3, ora);
        let p = pesi(&s, attivo, e.di(ora), &[], None);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        // La tessera chiesta si ingrandisce; quella attiva resta attiva (pesa come prima).
        assert_eq!(di(3), 8.);
        assert_eq!(di(1), pesi(&s, attivo, None, &[], None).iter().find(|t| t.id == 1).unwrap().peso);
        assert_eq!(e.di(ora + EVIDENZA), None, "dopo qualche secondo finisce");
    }

    #[test]
    fn nella_barra_il_nome_viene_prima_dei_collegamenti() {
        let i = Ingombri { nome: 90., completo: 180., estesi: 320., contati: 40., stato: 60., stato_minimo: 40., pulsante: 20., misure: 100., ..Default::default() };
        let b = |nome, si: [bool; 5]| Barra { nome, completo: si[0], estesi: si[1], stato: si[2], pulsante: si[3], misure: si[4] };
        assert_eq!(barra(700., i, false), b(180., [true; 5]));
        assert_eq!(barra(560., i, false), b(90., [false, true, true, true, false]));
        assert_eq!(barra(400., i, false), b(180., [true, false, true, true, true]));
        // La tessera più piccola: il nome c'è tutto, poi il numero, e niente mozziconi.
        assert_eq!(barra(180., i, false), b(90., [false, false, true, false, false]));
        assert_eq!(barra(155., i, false), b(90., [false, false, false, true, false]));
        assert_eq!(barra(135., i, false), b(90., [false; 5]));
        // Un nome più lungo della barra lascia il posto al solo numero, e agli avvisi.
        assert_eq!(barra(140., Ingombri { nome: 200., ..i }, false).nome, 100.);
        assert_eq!(barra(140., Ingombri { nome: 200., avvisi: 90., ..i }, false).nome, 70.);
        assert_eq!(barra(300., Ingombri { nome: 200., ..i }, true).nome, 150., "i pulsanti restano premibili");
    }

    #[test]
    fn titolo_con_agenti() {
        assert_eq!(titolo("s01", 3), "s01 (+3)");
        assert_eq!(titolo("s01", 0), "s01");
    }

    #[test]
    fn marchio_locale_col_suo_colore() {
        let info = |locale: Option<&str>, codex, goose| protocollo::Info {
            id: 1,
            cartella: "/x".into(),
            nome: "x".into(),
            uuid: String::new(),
            sintesi: Sintesi::AspettaPrompt,
            libera: false,
            coordinatore: false,
            sola_lettura: false,
            locale: locale.map(str::to_string),
            codex,
            goose,
        };
        assert_eq!(marchio(&info(Some("unsloth/Qwen3.5-9B-GGUF"), false, false)), Some(("locale · Qwen3.5-9B".into(), crate::locali_vista::COLORE_LOCALE)));
        assert_eq!(marchio(&info(None, true, false)), Some(("Codex".into(), COLORE_CODEX)));
        assert_eq!(marchio(&info(None, false, true)), Some(("Goose".into(), COLORE_GOOSE)));
        assert_eq!(marchio(&info(None, false, false)), None);
    }

    #[test]
    fn etichetta_in_discussione() {
        assert_eq!(stato(Sintesi::AspettaPrompt, true), ("in discussione", COLORE_DISCUSSIONE));
        assert_eq!(stato(Sintesi::AspettaTe, true), ("aspetta te", colore(Sintesi::AspettaTe)));
        assert_eq!(stato(Sintesi::InProduzione, false), ("in produzione", colore(Sintesi::InProduzione)));
    }

    #[test]
    fn formato_memoria() {
        assert_eq!(super::formato_memoria(850), "850 MB");
        assert_eq!(super::formato_memoria(1229), "1,2 GB");
        assert_eq!(super::formato_memoria(1024), "1,0 GB");
        assert_eq!(super::formato_memoria(0), "0 MB");
    }

    #[test]
    fn colori_soglia() {
        assert_eq!(colore_cpu(79.9), TENUE);
        assert_eq!(colore_cpu(80.1), CALDO);
        assert_eq!(colore_memoria(2048), TENUE);
        assert_eq!(colore_memoria(2049), CALDO);
    }

    const AREA: Rett = Rett { x: 0., y: 0., w: 1600., h: 1000. };

    #[test]
    fn i_minimi_lasciano_sei_righe_e_trenta_colonne_anche_con_i_rientri() {
        for (f, rapporto, titolo_h) in [(7., 0.6, 18.), (12., 0.6, 19.), (18., 0.7, 26.), (28., 0.5, 26.)] {
            let (cw, ch) = cella(f, rapporto);
            for (curvatura, consiglio) in [(0., false), (0., true), (0.7, false), (0.7, true)] {
                let m = minimi(f, rapporto, titolo_h, consiglio, curvatura);
                let r = Rett { w: m.w, h: m.h, ..AREA };
                let (cols, righe) = griglia(r, (cw, ch), titolo_h, if consiglio { crate::consiglio::altezza(f, ch) } else { 0. }, curvatura);
                assert!(cols >= 30 && righe >= 6, "{f} pt, curvatura {curvatura}, consiglio {consiglio}: {cols}×{righe}");
            }
        }
    }

    /// Con quattro tessere ferme quella attiva si ingrandisce; una che lavora è più grande di
    /// una ferma su un prompt.
    #[test]
    fn attiva_e_chi_lavora_piu_grandi() {
        let area = |p: &[(u64, Posto)], id| {
            let r = rett(p, id);
            r.w * r.h
        };
        let ferme = [(1, Sintesi::AspettaPrompt), (2, Sintesi::AspettaPrompt), (3, Sintesi::AspettaPrompt), (4, Sintesi::AspettaPrompt)];
        for attiva in 1..=4 {
            let p = disponi(AREA, &pesi(&ferme, Some(attiva), None, &[], None), None);
            for altra in (1..=4).filter(|&x| x != attiva) {
                assert!(area(&p, attiva) > 1.5 * area(&p, altra), "attiva {attiva} contro {altra}: {p:?}");
            }
        }
        let miste = [(1, Sintesi::InProduzione), (2, Sintesi::AspettaPrompt), (3, Sintesi::AspettaPrompt), (4, Sintesi::InProduzione)];
        let p = disponi(AREA, &pesi(&miste, None, None, &[], None), None);
        assert!(area(&p, 1) > area(&p, 2) && area(&p, 4) > area(&p, 3), "{p:?}");
        // Anche con la tastiera su una che lavora, l'attiva resta la più grande.
        let p = disponi(AREA, &pesi(&miste, Some(2), None, &[], None), None);
        assert!(area(&p, 2) > area(&p, 1) && area(&p, 2) > area(&p, 4), "{p:?}");
    }

    fn rett(p: &[(u64, Posto)], id: u64) -> Rett {
        p.iter()
            .find_map(|(i, p)| match p {
                Posto::Intera(r) if *i == id => Some(*r),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn la_striscia_segnala_le_richieste_anche_prima_del_cambio_di_stato() {
        let s = Sintesi::InProduzione;
        let permesso = TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "cargo test".into(), completo: true };
        let domanda = TipoRichiesta::Domanda { domande: vec![] };
        assert_eq!(avviso_striscia(s, None, false, false), None);
        assert_eq!(avviso_striscia(s, Some(&permesso), false, false), Some("permesso"));
        assert_eq!(avviso_striscia(s, Some(&domanda), false, false), Some("domanda"));
        assert_eq!(avviso_striscia(s, None, true, false), Some("domanda"));
        assert_eq!(avviso_striscia(s, None, false, true), Some("mockup"));
        assert_eq!(avviso_striscia(Sintesi::AspettaTe, None, false, false), Some("aspetta te"));
    }

    #[test]
    fn primo_piano_entra_e_torna_al_mosaico() {
        let mut primo = PrimoPiano::default();
        let visibili = [3, 5];
        assert_eq!(primo.aggiorna(&visibili), None);
        primo.alterna(5);
        assert_eq!(primo.aggiorna(&visibili), Some(5));
        primo.alterna(5);
        assert_eq!(primo.aggiorna(&visibili), None);
    }

    #[test]
    fn primo_piano_si_sposta_su_un_altra_tessera() {
        let mut primo = PrimoPiano::default();
        primo.alterna(3);
        primo.alterna(5);
        assert_eq!(primo.aggiorna(&[3, 5]), Some(5));
    }

    #[test]
    fn primo_piano_si_annulla_se_la_tessera_sparisce() {
        let mut primo = PrimoPiano::default();
        primo.alterna(5);
        assert_eq!(primo.aggiorna(&[5]), Some(5));
        assert_eq!(primo.aggiorna(&[3]), None);
        assert_eq!(primo.aggiorna(&[3, 5]), None);
    }

    #[test]
    fn primo_piano_non_torna_se_la_sessione_rientra_prima_del_ridisegno() {
        use protocollo::Evento;
        for evento in [
            Evento::Uscita { id: 5 },
            Evento::Pila { id: 5, in_pila: true },
            Evento::Standby { id: 5, cartella: "prova".into(), liberati_mb: None },
        ] {
            let mut primo = PrimoPiano::default();
            primo.alterna(5);
            primo.evento(&Evento::Uscita { id: 1 });
            assert_eq!(primo.aggiorna(&[5]), Some(5));
            primo.evento(&evento);
            assert_eq!(primo.aggiorna(&[5]), None);
        }
    }

    #[test]
    fn primo_piano_prevale_su_stati_tastiera_ed_evidenza() {
        let mut s = [(1, Sintesi::AspettaTe), (2, Sintesi::InProduzione), (3, Sintesi::Sconosciuto), (4, Sintesi::AspettaPrompt)];
        let p = pesi(&s, Some(4), Some(3), &[], Some(2));
        assert!(p[1].peso > 8.);
        for i in [0, 2, 3] {
            assert_eq!(p[i].peso, PESO_STANDBY);
        }
        s[2].1 = Sintesi::AspettaTe;
        assert_eq!(pesi(&s, Some(2), None, &[], Some(2)), p);
        let posti = mosaico::con_striscia(AREA, &p);
        let r = rett(&posti, 2);
        assert!(r.w * r.h >= 0.8 * AREA.w * AREA.h);
        let piccola = rett(&posti, 1);
        for id in [3, 4] {
            let altra = rett(&posti, id);
            assert!((piccola.w - altra.w).abs() < 0.01 && (piccola.h - altra.h).abs() < 0.01);
            assert!(piccola.x == altra.x || piccola.y == altra.y);
        }
    }

    #[test]
    fn primo_piano_con_molte_tessere_in_poco_spazio() {
        let s: Vec<_> = (1..=30).map(|id| (id, Sintesi::AspettaTe)).collect();
        let p = pesi(&s, None, None, &[], Some(30));
        let area = Rett { w: 800., h: 600., ..AREA };
        let posti = mosaico::con_striscia(area, &p);
        assert_eq!(posti.len(), 30);
        let r = rett(&posti, 30);
        assert!(r.w * r.h >= 0.75 * area.w * area.h, "{r:?}");
        for (id, posto) in posti {
            if id != 30 {
                assert!(matches!(posto, Posto::SoloTitolo(t) if t.y >= r.y + r.h && t.h >= mosaico::TITOLO_H));
            }
        }
    }

    #[test]
    fn pesi_da_stati() {
        let s = [(1, Sintesi::AspettaTe), (2, Sintesi::InProduzione), (3, Sintesi::Sconosciuto), (4, Sintesi::AspettaPrompt)];
        let p = pesi(&s, Some(2), None, &[], None);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        assert_eq!((di(1), di(2), di(3), di(4)), (8., 12., 5., 3.));
        // Anche una sessione che aspetta, quando ci si scrive, diventa la più grande.
        assert_eq!(pesi(&s, Some(1), None, &[], None).iter().find(|t| t.id == 1).unwrap().peso, 12.);
    }

    /// Chi è in una discussione confermata pesa almeno 4; una discussione da confermare non conta.
    #[test]
    fn pesi_in_discussione() {
        let d = |da, a, confermata| protocollo::InfoDiscussione {
            discussione: 1,
            da,
            a,
            progetto: String::new(),
            argomento: String::new(),
            confermata,
            attesa: None,
        };
        let s = [(1, Sintesi::AspettaPrompt), (2, Sintesi::AspettaPrompt), (3, Sintesi::AspettaPrompt), (4, Sintesi::AspettaTe)];
        let p = pesi(&s, None, None, &[d(1, 2, true), d(3, 4, false), d(4, 1, true)], None);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        assert_eq!((di(1), di(2), di(3), di(4)), (4., 4., 3., 8.));
        // Chi lavora resta sopra la discussione, sotto la richiesta; chi aspetta un prompt in fondo.
        let s = [(1, Sintesi::AspettaTe), (2, Sintesi::AspettaPrompt), (3, Sintesi::InProduzione)];
        let p = pesi(&s, None, None, &[d(3, 9, true)], None);
        let ordine: Vec<f32> = p.iter().map(|t| t.peso).collect();
        assert_eq!(ordine, [8., 3., 5.]);
    }

    #[test]
    fn ferma_resta_ferma() {
        let mut s = vec![(1, Sintesi::InProduzione), (2, Sintesi::InProduzione), (3, Sintesi::AspettaPrompt)];
        let prima = disponi(AREA, &pesi(&s, Some(2), None, &[], None), None);
        let mut f = Fermo::default();
        f.tasto(2, Some(rett(&prima, 2)), false);
        s[0].1 = Sintesi::AspettaTe;
        s[2].1 = Sintesi::InProduzione;
        let dopo = disponi(AREA, &pesi(&s, Some(2), None, &[], None), f.ferma);
        assert_eq!(rett(&dopo, 2), rett(&prima, 2));
    }

    #[test]
    fn primo_piano_sospende_il_rettangolo_fermo_senza_interrompere_la_scrittura() {
        let mut f = Fermo::default();
        f.tasto(5, Some(AREA), false);
        assert_eq!(f.per_mosaico(Some(5)), None);
        assert_eq!(f.in_attesa, Some(5));
        assert_eq!(f.per_mosaico(None), None);
        let nuovo = Rett { w: 600., ..AREA };
        f.disposta(|_| Some(nuovo));
        assert_eq!(f.per_mosaico(None), Some(Ferma { id: 5, rett: nuovo }));
    }

    #[test]
    fn invio_libera() {
        let mut f = Fermo::default();
        let r = Rett { x: 1., y: 2., w: 300., h: 200. };
        f.tasto(5, Some(r), false);
        assert_eq!(f.ferma, Some(Ferma { id: 5, rett: r }));
        // Altri tasti non spostano la ferma.
        f.tasto(5, Some(Rett { x: 9., ..r }), false);
        assert_eq!(f.ferma.unwrap().rett, r);
        f.tasto(5, Some(r), true);
        assert_eq!(f.ferma, None);
        // Senza rettangolo la ferma aspetta la disposizione.
        f.tasto(6, None, false);
        assert_eq!(f.ferma, None);
        f.disposta(|id| (id == 6).then_some(r));
        assert_eq!(f.ferma, Some(Ferma { id: 6, rett: r }));
    }

    #[test]
    fn quando_il_titolo_torna_terminale_il_primo_fotogramma_e_gia_leggibile() {
        let titolo = Rett { h: 18., w: 160., ..AREA };
        let r = tra(titolo, AREA, 0., Minimi { w: 230., h: 125. });
        assert!(r.h >= 125. && r.w >= 230., "{r:?}");
    }

    /// Dalla striscia dei titoli la tessera parte da dov'era, senza uscire dal percorso.
    #[test]
    fn dalla_striscia_si_parte_dal_proprio_posto() {
        let titolo = Rett { x: 1200., y: 976., w: 160., h: 24. };
        let a = Rett { h: 976., ..AREA };
        let r = tra(titolo, a, 0., Minimi { w: 230., h: 125. });
        assert_eq!(r, Rett { x: 1200., y: 875., w: 230., h: 125. });
        assert_eq!(tra(titolo, a, 1., Minimi { w: 230., h: 125. }), a);
    }

    /// A 60 fotogrammi al secondo l'occhio deve poter seguire la tessera: nessun salto enorme.
    #[test]
    fn il_volo_si_segue_con_gli_occhi() {
        let passi = (crate::DURATA_CORSA * 60.).ceil() as usize;
        let e: Vec<f32> = (0..=passi).map(|i| viaggio(i as f32 / passi as f32)).collect();
        assert_eq!((e[0], e[passi]), (0., 1.));
        let salti: Vec<f32> = e.windows(2).map(|x| x[1] - x[0]).collect();
        assert!(salti.iter().all(|s| (0. ..0.3).contains(s)), "{salti:?}");
        assert!(salti[0] < 0.05, "parte piano: {salti:?}");
    }

    #[test]
    fn il_volo_comincia_e_finisce_a_riposo() {
        assert_eq!(volo(1.), Volo { alone: 0., testo: 1., altre: 1. });
        assert_eq!(volo(3.), volo(1.));
        let (inizio, meta) = (volo(0.), volo(0.5));
        assert!(inizio.alone == 1. && inizio.testo < 0.4 && inizio.altre == 1.);
        assert!(meta.alone == 1. && meta.altre < 0.5, "{meta:?}");
    }

    #[test]
    fn animazione_agli_estremi() {
        let (a, b) = (Rett { x: 0., y: 0., w: 10., h: 10. }, Rett { x: 100., y: 50., w: 20., h: 30. });
        assert_eq!(tra(a, b, 0., Minimi::default()), a);
        assert_eq!(tra(a, b, 1., Minimi::default()), b);
        assert_eq!(tra(a, b, 7., Minimi::default()), b);
    }
}
