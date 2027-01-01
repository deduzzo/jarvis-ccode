//! Il riquadro al centro di una sessione che aspetta una scelta e non è quella attiva: si vede a
//! colpo d'occhio e si risponde da lì. Sulla sessione attiva la richiesta torna nella barra, tranne
//! un mockup o una domanda che il terminale non mostra (vedi `in_chat`): la barra da sola non si nota.

use std::time::Instant;

use gpui::{AnyElement, BoxShadow, Context, FontWeight, MouseButton, div, hsla, point, prelude::*, px, rgb};
use mosaico::Rett;
use protocollo::{Richiesta, TipoRichiesta};

use crate::{Finestra, attese::{Attesa, DECISIONE, STATO}, mosaico_vista::ATTESA, richieste};

const BORDO: f32 = 10.;
const TITOLO: f32 = 20.;
const RIGA: f32 = 18.;
const PULSANTE: f32 = 24.;
const SPAZIO: f32 = 6.;
const CARATTERE: f32 = 13.;
const LARGA: f32 = 440.;
const OPZIONE: usize = 40;

/// Che cosa entra nel riquadro.
#[derive(Debug, PartialEq)]
pub struct Piano {
    pub testo: String,
    /// Il testo si legge tutto. Senza, non si può consentire da qui.
    pub intero: bool,
    /// Le risposte entrano. Altrimenti resta un solo pulsante che porta alla sessione.
    pub risposte: bool,
}

/// I caratteri che si vedono e di cui si conosce l'ingombro. Un elenco chiuso: restano fuori
/// quelli di controllo, invisibili, che invertono l'ordine, che si sovrappongono o larghissimi.
fn si_vede(c: char) -> bool {
    matches!(c,
        ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{2ff}' | '\u{370}'..='\u{482}' | '\u{48a}'..='\u{52f}'
        | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{203a}' | '€' | '\u{2190}'..='\u{21ff}' | '\u{2500}'..='\u{257f}'
        | '\u{3001}'..='\u{3029}' | '\u{3041}'..='\u{3096}' | '\u{30a0}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

/// Larghezza mai inferiore a quella vera: se il conto sbaglia, sbaglia nascondendo «Consenti».
fn largo(s: &str) -> f32 {
    let em = |c: char| match c {
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 1.,
        ' '..='~' if c.is_ascii_uppercase() => 0.8,
        ' '..='~' => 0.65,
        c if si_vede(c) => 1.1,
        // Gli altri possono essere larghi quanto una parola intera.
        _ => 12.,
    };
    s.chars().map(em).sum::<f32>() * CARATTERE
}

/// Le righe che servono, andando a capo solo fra una parola e l'altra. Gli spazi ripetuti contano
/// per quanto occupano: potrebbero spingere fuori vista la fine di un comando.
fn righe(testo: &str, w: f32) -> usize {
    testo
        .split('\n')
        .map(|paragrafo| {
            let (mut n, mut usata) = (1, 0.);
            let mut resto = paragrafo;
            while let Some(primo) = resto.chars().next() {
                let vuoto = primo.is_whitespace();
                let fine = resto.find(|c: char| c.is_whitespace() != vuoto).unwrap_or(resto.len());
                let l = largo(&resto[..fine]);
                if !vuoto && usata > 0. && usata + l > w {
                    n += 1;
                    usata = 0.;
                }
                usata += l;
                while usata > w {
                    n += 1;
                    usata -= w;
                }
                resto = &resto[fine..];
            }
            n
        })
        .sum()
}

fn righe_pulsanti(etichette: &[&str], w: f32) -> usize {
    let (mut n, mut usata) = (1, 0.);
    for e in etichette {
        let l = largo(e) + 2. * BORDO + SPAZIO;
        if usata > 0. && usata + l > w {
            n += 1;
            usata = 0.;
        }
        usata += l;
    }
    n
}

/// `w` e `h` sono lo spazio nel corpo della tessera. `None` se il riquadro non ci sta.
pub fn piano(testo: &str, etichette: &[&str], w: f32, h: f32) -> Option<Piano> {
    let w = w.min(LARGA) - 2. * BORDO;
    if w < 120. {
        return None;
    }
    let per_testo = |file: usize| ((h - 2. * BORDO - TITOLO - file as f32 * (PULSANTE + SPAZIO)) / RIGA).floor().max(0.) as usize;
    let file = righe_pulsanti(etichette, w);
    let (risposte, posto) = if per_testo(file) > 0 { (true, per_testo(file)) } else { (false, per_testo(1)) };
    if posto == 0 {
        return None;
    }
    if righe(testo, w) <= posto {
        // Il custode li toglie già dai permessi: qui non ci si affida solo a lui.
        let intero = testo.chars().all(|c| c == '\n' || si_vede(c));
        return Some(Piano { testo: testo.into(), intero, risposte });
    }
    // Il più lungo inizio che entra di sicuro, con i puntini.
    let n = testo.chars().count();
    let (mut entra, mut no) = (0, n);
    while entra + 1 < no {
        let m = (entra + no) / 2;
        if righe(&richieste::accorciato(testo, m), w) <= posto { entra = m } else { no = m }
    }
    Some(Piano { testo: richieste::accorciato(testo, entra.max(1)), intero: false, risposte })
}

/// Tutto ciò che decide quale risposta c'è sotto il puntatore.
#[derive(PartialEq)]
pub struct Chiave {
    tipo: &'static str,
    numero: u64,
    tessera: Rett,
    corpo_h: f32,
    risposte: Vec<String>,
}

#[derive(Clone)]
enum Azione {
    /// La risposta a un permesso o a una domanda, col suo numero.
    Risponde(u64, Richiesta),
    Apertura { domanda: u64, si: bool },
    Manda(Richiesta),
    Mockup(u64),
    /// Porta alla sessione, dove c'è tutto.
    Vai,
}

struct Scelta {
    numero: u64,
    segno: &'static str,
    tipo: &'static str,
    testo: String,
    risposte: Vec<(String, u32, Azione)>,
}

const SI: u32 = 0x1f5f57;
const NO: u32 = 0x5a2a33;
const OPZIONI: u32 = 0x1d3a63;
const ALTRO: u32 = 0x2a3346;

impl Finestra {
    /// La cosa più vecchia che la sessione aspetta di sapere dall'utente.
    fn scelta_di(&self, id: u64) -> Option<Scelta> {
        if let Some(info) = self.richieste.della(id) {
            let n = info.richiesta;
            let testo = richieste::titolo(&info.tipo);
            return Some(match &info.tipo {
                // I permessi li chiede l'agente nel suo terminale: niente riquadro sopra.
                TipoRichiesta::Permesso { .. } => return None,
                TipoRichiesta::Domanda { domande } => {
                    let opzioni = domande.first().map(|d| d.opzioni.clone()).unwrap_or_default();
                    let mut risposte: Vec<_> = opzioni
                        .into_iter()
                        .map(|o| (richieste::accorciato(&o, OPZIONE), OPZIONI, Azione::Risponde(n, Richiesta::RispondiDomanda { richiesta: n, risposte: vec![o] })))
                        .collect();
                    risposte.push(("Terminale".into(), ALTRO, Azione::Risponde(n, Richiesta::Lascia { richiesta: n })));
                    Scelta { numero: n, segno: "?", tipo: "Ti fa una domanda", testo, risposte }
                }
            });
        }
        let si_no = |f: &dyn Fn(bool) -> Azione| vec![("Sì".to_string(), SI, f(true)), ("No".to_string(), NO, f(false))];
        if let Some((n, _, progetto, motivo)) = self.domande.iter().find(|q| q.1 == id) {
            let testo = if motivo.trim().is_empty() { format!("Aprire «{progetto}»?") } else { format!("Aprire «{progetto}»? {motivo}") };
            return Some(Scelta { numero: *n, segno: "↗", tipo: "Vuole aprire un progetto", testo, risposte: si_no(&|si| Azione::Apertura { domanda: *n, si }) });
        }
        if let Some(m) = self.mockup.della(id) {
            let risposte = vec![("Guarda".to_string(), SI, Azione::Mockup(m.mockup))];
            return Some(Scelta { numero: m.mockup, segno: "◆", tipo: "Ha un mockup da mostrarti", testo: m.domanda.clone(), risposte });
        }
        if let Some(d) = self.deploy_da_decidere(id) {
            let r = |si| Azione::Manda(Richiesta::RispondiDeploy { deploy: d.deploy, si });
            let risposte = vec![("Esegui".to_string(), SI, r(true)), ("Nega".to_string(), NO, r(false))];
            return Some(Scelta { numero: d.deploy, segno: "▶", tipo: "Chiede un deploy", testo: crate::deploy_vista::testo(d), risposte });
        }
        let d = self.discussioni.values().find(|d| d.da == id && !d.confermata)?;
        let risposte = si_no(&|si| Azione::Manda(Richiesta::ConfermaDiscussione { discussione: d.discussione, si }));
        Some(Scelta { numero: d.discussione, segno: "⇄", tipo: "Vuole chiedere a un'altra", testo: format!("«{}»: {}", d.progetto, d.argomento), risposte })
    }

    /// Il riquadro serve anche se la sessione è quella attiva?
    pub(crate) fn riquadro_anche_attiva(&self, id: u64) -> bool {
        self.scelta_di(id).is_some_and(|s| match s.risposte.first() {
            Some((_, _, Azione::Mockup(_))) => true,
            Some((_, _, Azione::Risponde(..))) => !self.domanda_in_arrivo(id),
            _ => false,
        })
    }

    /// Il riquadro con la richiesta `numero` è già sotto gli occhi dell'utente?
    pub(crate) fn scelta_in_vista(&self, id: u64, numero: u64) -> bool {
        self.scelte_comparse.get(&id).is_some_and(|(c, _)| c.numero == numero)
    }

    /// L'utente ha già davanti ciò che la sessione aspetta: è quella attiva, si vede, e la
    /// richiesta sta nel terminale o nel riquadro. Con il coordinatore in una finestra sua
    /// il mosaico può essere coperto. Le altre scelte stanno solo nella barra: lì il tassello serve.
    pub(crate) fn attesa_davanti(&self, id: u64) -> bool {
        self.attivo == Some(id)
            && self.attivo_visibile
            && self.coord.2 != Some(id)
            && self.imp.coordinatore.preset != crate::impostazioni::Preset::Separata
            && (self.richieste.della(id).is_some() || self.scelta_di(id).is_none() || self.riquadro_anche_attiva(id))
    }

    /// Ciò che la sessione aspetta dall'utente, per la pila accanto al coordinatore. Vale anche il
    /// solo stato: un dialogo del terminale può non arrivare come richiesta.
    pub(crate) fn attesa_di(&self, id: u64) -> Option<Attesa> {
        if let Some(r) = self.richieste.della(id).filter(|r| matches!(r.tipo, TipoRichiesta::Permesso { .. })) {
            let (da, testo) = (self.richieste.aperta_da(r.richiesta), richieste::titolo(&r.tipo));
            return Some(Attesa { id, tipo: "Chiede un permesso nel terminale", numero: r.richiesta, segno: "⚠\u{FE0E}", da, testo });
        }
        if let Some(s) = self.scelta_di(id) {
            return Some(Attesa { id, tipo: s.tipo, numero: s.numero, segno: s.segno, da: self.richieste.della(id).and_then(|r| self.richieste.aperta_da(r.richiesta)), testo: s.testo });
        }
        let t = self.tessera(id).filter(|t| !t.info.libera)?;
        if t.info.sintesi == protocollo::Sintesi::AspettaPrompt
            && let Some(testo) = self.schede.get(&id).map(|k| k.aspetta.clone()).filter(|t| !t.is_empty())
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            testo.hash(&mut h);
            return Some(Attesa { id, tipo: DECISIONE, numero: h.finish(), segno: "?", testo, da: None });
        }
        if t.info.sintesi != protocollo::Sintesi::AspettaTe {
            return None;
        }
        Some(Attesa { id: t.info.id, tipo: STATO, numero: 0, segno: "!", testo: "Aspetta una risposta nel terminale".into(), da: None })
    }

    /// Il riquadro per la sessione `id`, disegnata in `d`, col corpo alto `h`.
    pub(crate) fn riquadro_scelta(&mut self, id: u64, d: Rett, h: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let r = self.disegna_scelta(id, d.w - 4., h, cx);
        // Chiuso dall'utente: torna solo per una richiesta diversa.
        let quale = self.scelta_di(id).map(|s| (s.tipo, s.numero));
        if self.scelte_chiuse.get(&id).is_some_and(|c| Some(*c) != quale) {
            self.scelte_chiuse.remove(&id);
        }
        let r = r.filter(|_| !self.scelte_chiuse.contains_key(&id));
        // Da quando questa scelta è in questo punto: i clic partiti prima non rispondono.
        match &r {
            Some((tipo, numero, risposte, _)) => {
                let chiave = Chiave { tipo, numero: *numero, tessera: d, corpo_h: h, risposte: risposte.clone() };
                if self.scelte_comparse.get(&id).is_none_or(|(prima, _)| *prima != chiave) {
                    self.scelte_comparse.insert(id, (chiave, Instant::now()));
                }
            }
            None => {
                self.scelte_comparse.remove(&id);
            }
        }
        r.map(|r| r.3)
    }

    fn disegna_scelta(&self, id: u64, w: f32, h: f32, cx: &Context<Self>) -> Option<(&'static str, u64, Vec<String>, AnyElement)> {
        let mut s = self.scelta_di(id)?;
        let etichette: Vec<&str> = s.risposte.iter().map(|r| r.0.as_str()).collect();
        let p = piano(&s.testo, &etichette, w - 2. * BORDO, h - BORDO)?;
        if !p.intero {
            // Non si consente ciò che non si legge.
            s.risposte.retain(|r| {
                !matches!(&r.2, Azione::Manda(Richiesta::RispondiDeploy { si: true, .. }))
            });
        }
        if !p.risposte {
            s.risposte.clear();
        }
        let solo_no = matches!(
            s.risposte.first(),
            Some((_, _, Azione::Manda(Richiesta::RispondiDeploy { si: false, .. })))
        );
        if solo_no || s.risposte.is_empty() {
            s.risposte.push(("Apri".into(), OPZIONI, Azione::Vai));
        }
        let testi = s.risposte.iter().map(|r| r.0.clone()).collect();
        let pulsanti = s.risposte.into_iter().enumerate().map(|(i, (testo, colore, azione))| {
            div()
                .h(px(PULSANTE))
                .line_height(px(PULSANTE))
                .px(px(BORDO))
                .rounded_sm()
                .bg(rgb(colore))
                .hover(|d| d.opacity(0.85))
                .cursor_pointer()
                .whitespace_nowrap()
                .debug_selector(|| format!("scelta-{id}-{i}"))
                .child(testo)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if !this.scelte_comparse.get(&id).is_some_and(|(_, da)| da.elapsed() >= richieste::RITARDO_CLIC) {
                            return;
                        }
                        match azione.clone() {
                            Azione::Risponde(n, r) => {
                                if !this.richieste.cliccabile(n, Instant::now()) {
                                    return;
                                }
                                let nel_terminale = matches!(r, Richiesta::Lascia { .. });
                                this.coll.manda(r);
                                this.richieste.risposta(n, Instant::now());
                                if nel_terminale {
                                    this.clic_tessera(id, window, cx);
                                }
                            }
                            Azione::Apertura { domanda, si } => {
                                this.coll.manda(Richiesta::Rispondi { domanda, si });
                                this.domande.retain(|q| q.0 != domanda);
                            }
                            Azione::Manda(r) => this.coll.manda(r),
                            Azione::Mockup(n) => this.apri_mockup(n, window, cx),
                            Azione::Vai => this.clic_tessera(id, window, cx),
                        }
                        cx.notify();
                    }),
                )
        });
        let ombra = BoxShadow { color: hsla(0., 0., 0., 0.6), offset: point(px(0.), px(6.)), blur_radius: px(22.), spread_radius: px(2.), inset: false };
        let riquadro = div()
            .debug_selector(|| format!("scelta-{id}"))
            .occlude()
            .w(px((w - 2. * BORDO).min(LARGA)))
            .p(px(BORDO - 2.))
            .rounded_md()
            .border_2()
            .border_color(rgb(ATTESA))
            .bg(rgb(0x1a1e2b))
            .shadow(vec![ombra])
            .font_family(".SystemUIFont")
            .text_size(px(CARATTERE))
            .line_height(px(RIGA))
            .text_color(rgb(0xe8f0ff))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                // Non è un clic fuori dal riquadro.
                cx.stop_propagation();
                this.clic_tessera(id, window, cx);
            }))
            .child(
                div()
                    .h(px(TITOLO))
                    .flex()
                    .items_center()
                    .child(
                        div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().font_weight(FontWeight::BOLD).text_color(rgb(ATTESA)).child(format!("{} {}", s.segno, s.tipo)),
                    )
                    .child(
                        div()
                            .id(("scelta-chiudi", id))
                            .debug_selector(move || format!("scelta-chiudi-{id}"))
                            .role(gpui::Role::Button)
                            .flex_none()
                            .px(px(7.))
                            .rounded_sm()
                            .text_size(px(16.))
                            .hover(|d| d.bg(rgb(0xc44b4b)).text_color(rgb(0xffffff)))
                            .child("×")
                            .tooltip(|_, cx| cx.new(|_| crate::Suggerimento("Chiudi senza rispondere: la richiesta resta nella barra della sessione".into())).into())
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.chiudi_scelta(id, cx);
                            })),
                    ),
            )
            .child(div().overflow_hidden().child(p.testo))
            .child(div().pt(px(SPAZIO)).flex().flex_wrap().gap(px(SPAZIO)).children(pulsanti));
        Some((s.tipo, s.numero, testi, div()
            .absolute()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            // Un clic fuori lo chiude e arriva lo stesso alla sessione.
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| this.chiudi_scelta(id, cx)))
            .child(riquadro)
            .into_any_element()))
    }

    /// Toglie il riquadro senza rispondere.
    fn chiudi_scelta(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(s) = self.scelta_di(id) {
            self.scelte_chiuse.insert(id, (s.tipo, s.numero));
            cx.notify();
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn con_spazio_si_legge_tutto_e_si_risponde() {
        let p = piano("Bash: cargo test --workspace", &["Consenti", "Nega"], 400., 300.).unwrap();
        assert_eq!(p, Piano { testo: "Bash: cargo test --workspace".into(), intero: true, risposte: true });
    }

    /// Un comando lungo può nascondere in fondo la parte pericolosa: tagliato non vale come letto.
    #[test]
    fn un_testo_che_non_entra_si_accorcia_e_non_vale_come_letto() {
        let lungo = format!("Bash: {}; rm -rf importante", "echo ciao ".repeat(60));
        let p = piano(&lungo, &["Consenti", "Nega"], 260., 130.).unwrap();
        assert!(!p.intero && p.risposte && p.testo.ends_with('…') && p.testo.chars().count() < 200, "{p:?}");
        // Neanche se entrerebbe solo con caratteri stretti, o con un'unica parola larghissima.
        assert!(!piano(&"W".repeat(60), &["Nega"], 260., 110.).unwrap().intero);
        assert!(!piano(&"字".repeat(60), &["Nega"], 260., 110.).unwrap().intero);
        assert!(!piano("a\nb\nc\nd\ne\nf\ng", &["Nega"], 260., 130.).unwrap().intero);
    }

    /// Spazi, tabulazioni e segni larghissimi possono spingere fuori vista la fine del comando.
    #[test]
    fn gli_spazi_e_i_segni_larghi_non_nascondono_la_fine() {
        for riempitivo in [" ".repeat(900), "\t".repeat(300), "\u{2003}".repeat(400), "\u{fdfd}".repeat(40), "\u{a0}".repeat(900)] {
            let p = piano(&format!("Bash: echo ciao{riempitivo}; rm -rf importante"), &["Consenti", "Nega"], 300., 160.).unwrap();
            assert!(!p.intero, "{:?}", &riempitivo[..4]);
        }
        // Ciò che non si vede, va a capo di nascosto o inverte l'ordine: non vale come letto.
        for c in ['\r', '\u{ad}', '\u{61c}', '\u{180e}', '\u{200b}', '\u{200f}', '\u{2028}', '\u{2029}', '\u{202e}', '\u{2060}', '\u{2066}', '\u{2069}', '\u{3164}', '\u{feff}', '\u{fff9}', '\u{e0041}'] {
            assert!(!piano(&format!("Bash: ls{c}; rm x"), &["Consenti", "Nega"], 400., 300.).unwrap().intero, "{c:?}");
        }
        assert!(piano("Bash: echo «perché così» — 日本語 Привет", &["Consenti", "Nega"], 400., 300.).unwrap().intero);
    }

    #[test]
    fn con_troppe_opzioni_resta_il_pulsante_per_aprire_la_sessione() {
        let opzioni = ["Una scelta piuttosto lunga"; 8];
        assert!(piano("Quale?", &opzioni, 420., 400.).unwrap().risposte);
        assert!(!piano("Quale?", &opzioni, 210., 110.).unwrap().risposte);
    }

    #[test]
    fn nella_tessera_piu_piccola_entra_e_sotto_resta_la_barra() {
        // La minima del mosaico: 30 colonne per 6 righe, circa 230 × 125 con la barra.
        assert!(piano("Bash: ls", &["Consenti", "Nega"], 210., 96.).is_some_and(|p| p.intero && p.risposte));
        assert_eq!(piano("Bash: ls", &["Consenti", "Nega"], 210., 40.), None);
        assert_eq!(piano("Bash: ls", &["Consenti", "Nega"], 90., 300.), None);
    }
}
