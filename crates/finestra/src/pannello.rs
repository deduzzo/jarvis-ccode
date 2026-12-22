//! Pannello delle impostazioni (Cmd+,): accessibilità e generali. Ripreso dalla prova.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, BoxShadow, Context, FontWeight, MouseButton, Pixels, div, ease_out_quint,
    point, prelude::*, px, rgb,
};

use crate::Finestra;
use crate::impostazioni::{self, Impostazioni};

/// Le voci del pannello delle impostazioni, nell'ordine in cui compaiono.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Voce {
    Automatica,
    Fattore,
    Minima,
    Fissa,
    Movimento,
    Carattere,
    Appesi,
    SpegniServerMockup,
    ConfermaDomande,
    Pila,
    Standby,
    Uscita,
    Sicurezza,
    ContestoAlto,
    Bloccata,
    Coordinatore,
    VoceAvvio,
    Tema,
    Retro,
    ProfiloRetro,
    Telefono,
}

pub fn voci(imp: &Impostazioni) -> &'static [Voce] {
    use Voce::*;
    if imp.automatica {
        &[Automatica, Fattore, Minima, Movimento, Tema, Retro, ProfiloRetro, Carattere, Appesi, SpegniServerMockup, ConfermaDomande, Pila, Standby, Uscita, Coordinatore, VoceAvvio, Sicurezza, ContestoAlto, Bloccata, Telefono]
    } else {
        &[Automatica, Fissa, Movimento, Tema, Retro, ProfiloRetro, Carattere, Appesi, SpegniServerMockup, ConfermaDomande, Pila, Standby, Uscita, Coordinatore, VoceAvvio, Sicurezza, ContestoAlto, Bloccata, Telefono]
    }
}

/// Pannello delle impostazioni aperto: la voce scelta con la tastiera.
pub struct Pannello {
    pub riga: usize,
}


impl Finestra {
    pub(crate) fn salva_impostazioni(&self) {
        if let Err(e) = self.imp.salva(&self.file_imp) {
            protocollo::guaio!("impostazioni non salvate: {e}");
        }
    }

    /// Animazioni spente se lo chiede l'utente qui o nelle impostazioni di accessibilità del Mac.
    pub fn movimento_ridotto(&self, cx: &App) -> bool {
        self.imp.riduci_movimento || cx.reduce_motion()
    }

    pub fn apri_impostazioni(&mut self, cx: &mut Context<Self>) {
        if self.pannello.is_none() {
            self.pannello = Some(Pannello { riga: 0 });
            self.ancora = None;
            self.aperture += 1;
            cx.notify();
        }
    }

    pub fn chiudi_impostazioni(&mut self, cx: &mut Context<Self>) {
        self.pannello = None;
        cx.notify();
    }

    pub fn tasto_pannello(&mut self, tasto: &str, cx: &mut Context<Self>) {
        let n = voci(&self.imp).len();
        let Some(p) = self.pannello.as_mut() else { return };
        let voce = voci(&self.imp)[p.riga.min(n - 1)];
        match tasto {
            "escape" => return self.chiudi_impostazioni(cx),
            // Invio sulla voce del telefono apre il suo pannello; lo spazio e le frecce la accendono.
            "enter" if voce == Voce::Telefono => return self.apri_telefono(cx),
            "up" => p.riga = (p.riga + n - 1) % n,
            "down" | "tab" => p.riga = (p.riga + 1) % n,
            "left" | "-" => return self.cambia(voce, -1, cx),
            "right" | "+" | "=" | "space" | "enter" => return self.cambia(voce, 1, cx),
            _ => return,
        }
        cx.notify();
    }

    /// Cambia una voce di un passo (`verso` ±1), salva e ridisegna.
    pub fn cambia(&mut self, voce: Voce, verso: i32, cx: &mut Context<Self>) {
        let v = verso as f32;
        // Il ponte del telefono lo tiene il custode, che salva la scelta.
        if voce == Voce::Telefono {
            return self.interruttore_telefono(cx);
        }
        let (prima, carattere_prima) = (self.imp.clone(), self.carattere.clone());
        if matches!(voce, Voce::Retro | Voce::ProfiloRetro) {
            if voce == Voce::Retro {
                let giro = crate::retro::Modo::tutti();
                let i = giro.iter().position(|m| *m == self.imp.retro).unwrap_or(0) as i32;
                self.imp.retro = giro[(i + verso).rem_euclid(3) as usize];
            } else {
                let p = crate::retro::profili();
                let ora = p.iter().position(|x| x.nome == self.profilo_retro().nome).unwrap_or(0) as i32;
                self.imp.profilo_retro = Some(p[(ora + verso).rem_euclid(p.len() as i32) as usize].nome.to_string());
            }
            // Si rimisura da capo con la scelta nuova.
            (self.retro_pesante, self.retro_costo) = (false, 0.);
            self.salva_impostazioni();
            cx.notify();
            return;
        }
        if voce == Voce::Tema {
            let n = self.temi.len().max(1) as i32;
            let ora = self.temi.iter().position(|t| t.nome == self.tema.nome).unwrap_or(0) as i32;
            if let Some(t) = self.temi.get((ora + verso).rem_euclid(n) as usize).cloned() {
                self.imp.tema = Some(t.nome.clone());
                self.tema = t;
                // Le righe in cache hanno i colori del tema di prima.
                for t in self.tessere.iter_mut() {
                    t.cache.clear();
                }
                self.salva_impostazioni();
            }
            cx.notify();
            return;
        }
        // Il coordinatore lo tiene il custode, che lo salva e lo annuncia a tutte le finestre.
        if matches!(voce, Voce::Coordinatore | Voce::VoceAvvio) {
            use protocollo::ModoCoordinatore::*;
            let (modo, voce_avvio, _) = self.coord;
            let (modo, voce_avvio) = if voce == Voce::Coordinatore {
                let giro = [Nessuno, Claude, Codex];
                let i = giro.iter().position(|m| *m == modo).unwrap_or(0) as i32;
                (giro[(i + verso).rem_euclid(3) as usize], voce_avvio)
            } else {
                (modo, !voce_avvio)
            };
            self.coord.0 = modo;
            self.coord.1 = voce_avvio;
            self.coll.manda(protocollo::Richiesta::ScegliCoordinatore { modo, voce: voce_avvio });
            cx.notify();
            return;
        }
        match voce {
            Voce::Automatica => self.imp.automatica = !self.imp.automatica,
            Voce::Fattore => self.imp.fattore += 0.1 * v,
            Voce::Minima => self.imp.minima += v,
            Voce::Fissa => self.imp.fissa += v,
            Voce::Movimento => self.imp.riduci_movimento = !self.imp.riduci_movimento,
            Voce::Appesi => self.imp.chiedi_appesi = !self.imp.chiedi_appesi,
            Voce::SpegniServerMockup => self.imp.spegni_server_mockup = !self.imp.spegni_server_mockup,
            Voce::ConfermaDomande => self.imp.conferma_domande = !self.imp.conferma_domande,
            Voce::Pila => self.imp.minuti_pila = (self.imp.minuti_pila as i32 + 5 * verso).max(5) as u32,
            Voce::Uscita => {
                use impostazioni::Uscita::*;
                let giro = [Chiedi, Iberna, Background];
                let i = giro.iter().position(|u| *u == self.imp.uscita).unwrap() as i32;
                self.imp.uscita = giro[(i + verso).rem_euclid(giro.len() as i32) as usize];
            }
            Voce::Standby => self.imp.ore_standby = (self.imp.ore_standby as i32 + verso).max(1) as u32,
            Voce::ContestoAlto => self.imp.contesto_alto = (self.imp.contesto_alto as i32 + 5 * verso).clamp(0, 255) as u8,
            Voce::Bloccata => {
                // Passi fini fino a 10 minuti, poi di 5.
                let passo = if self.imp.minuti_bloccata < 10 || (self.imp.minuti_bloccata == 10 && verso < 0) { 1 } else { 5 };
                self.imp.minuti_bloccata = (self.imp.minuti_bloccata as i32 + passo * verso).max(1) as u32;
            }
            Voce::Sicurezza => {
                // Spente, poi passi che crescono: 4 h, 8 h, mezza giornata, un giorno, due, tre, una settimana.
                const PASSI: [u32; 8] = [0, 4, 8, 12, 24, 48, 72, 168];
                let ora = PASSI.iter().position(|p| *p >= self.imp.ore_sicurezza).unwrap_or(4) as i32;
                self.imp.ore_sicurezza = PASSI[(ora + verso).clamp(0, PASSI.len() as i32 - 1) as usize];
            }
            Voce::Coordinatore | Voce::VoceAvvio | Voce::Tema | Voce::Retro | Voce::ProfiloRetro | Voce::Telefono => {}
            Voce::Carattere => {
                if !self.caratteri.is_empty() {
                    let ora = self.caratteri.iter().position(|c| *c == self.carattere).unwrap_or(0) as i32;
                    let n = self.caratteri.len() as i32;
                    self.carattere = self.caratteri[(ora + verso).rem_euclid(n) as usize].clone();
                    self.imp.carattere = Some(self.carattere.to_string());
                }
            }
        }
        self.imp = std::mem::take(&mut self.imp).sistemata();
        if self.imp == prima && self.carattere == carattere_prima {
            return;
        }
        if let Some(p) = self.pannello.as_mut() {
            p.riga = voci(&self.imp).iter().position(|x| *x == voce).unwrap_or(p.riga.min(voci(&self.imp).len() - 1));
        }
        if self.imp.ore_standby != prima.ore_standby {
            self.coll.manda(protocollo::Richiesta::MinutiStandby { minuti: self.imp.ore_standby * 60 });
        }
        if self.imp.ore_sicurezza != prima.ore_sicurezza {
            self.coll.manda(protocollo::Richiesta::OreSicurezza { ore: self.imp.ore_sicurezza });
        }
        if (self.imp.contesto_alto, self.imp.minuti_bloccata) != (prima.contesto_alto, prima.minuti_bloccata) {
            self.coll.manda(self.imp.soglie_avvisi());
        }
        if self.imp.minuti_pila != prima.minuti_pila {
            self.coll.manda(protocollo::Richiesta::MinutiPila { minuti: self.imp.minuti_pila });
        }
        if self.imp.chiedi_appesi != prima.chiedi_appesi {
            self.coll.manda(protocollo::Richiesta::Coordinatore { attivo: self.imp.chiedi_appesi });
        }
        if self.imp.spegni_server_mockup != prima.spegni_server_mockup {
            self.coll.manda(protocollo::Richiesta::SpegniServerMockup { attivo: self.imp.spegni_server_mockup });
        }
        if self.imp.conferma_domande != prima.conferma_domande {
            self.coll.manda(protocollo::Richiesta::ConfermaDomande { attivo: self.imp.conferma_domande });
        }
        self.salva_impostazioni();
        cx.notify();
    }

}

/// Nome della voce, per lo schermo e per VoiceOver.
fn etichetta(voce: Voce) -> &'static str {
    match voce {
        Voce::Automatica => "Dimensione automatica dei caratteri",
        Voce::Fattore => "Fattore di ingrandimento",
        Voce::Minima => "Dimensione minima",
        Voce::Fissa => "Dimensione dei caratteri",
        Voce::Movimento => "Riduci il movimento",
        Voce::Carattere => "Carattere dei terminali",
        Voce::Appesi => "Chiedi alle sessioni di chiudere gli appesi",
        Voce::SpegniServerMockup => "Spegni il server del mockup dopo la decisione",
        Voce::ConfermaDomande => "Conferma le domande fra sessioni",
        Voce::Pila => "Minuti prima della pila",
        Voce::Uscita => "All’uscita",
        Voce::Standby => "Ore nella pila prima dello standby",
        Voce::Sicurezza => "Revisioni di sicurezza",
        Voce::ContestoAlto => "Avviso di contesto alto",
        Voce::Bloccata => "Minuti prima di «bloccata»",
        Voce::Coordinatore => "Coordinatore",
        Voce::VoceAvvio => "Voce all'avvio",
        Voce::Tema => "Tema",
        Voce::Retro => "Effetto retrò",
        Voce::ProfiloRetro => "Profilo retrò",
        Voce::Telefono => "Telefono",
    }
}

/// Valore, minimo, massimo e passo delle voci numeriche, per VoiceOver.
fn limiti(imp: &Impostazioni, voce: Voce) -> Option<(f64, f64, f64, f64)> {
    let (v, (min, max), passo) = match voce {
        Voce::Fattore => (imp.fattore * 100., impostazioni::FATTORE, 10.),
        Voce::Minima => (imp.minima, impostazioni::MINIMA, 1.),
        Voce::Fissa => (imp.fissa, impostazioni::FISSA, 1.),
        Voce::ContestoAlto => (imp.contesto_alto as f32, (impostazioni::CONTESTO_ALTO.0 as f32, impostazioni::CONTESTO_ALTO.1 as f32), 5.),
        Voce::Bloccata => (imp.minuti_bloccata as f32, (impostazioni::MINUTI_BLOCCATA.0 as f32, impostazioni::MINUTI_BLOCCATA.1 as f32), 1.),
        _ => return None,
    };
    let scala = if voce == Voce::Fattore { 100. } else { 1. };
    Some((v as f64, (min * scala) as f64, (max * scala) as f64, passo))
}

// Colori del pannello delle impostazioni.
const P_FONDO: u32 = 0x0e1a2c;
const P_BORDO: u32 = 0x58769c;
const P_SCELTA: u32 = 0x15294a;
const P_ACCENTO: u32 = 0x5ee0d0;
const P_TESTO: u32 = 0xe8f0ff;
const P_SPIEGA: u32 = 0x9fb3d1;

impl Finestra {
    /// Interruttore acceso/spento: il pallino scorre da una parte all'altra.
    fn interruttore(&self, voce: Voce, acceso: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let pallino = div().absolute().top(px(2.)).size(px(14.)).rounded_full().bg(rgb(P_TESTO));
        let (da, a) = if acceso { (2., 18.) } else { (18., 2.) };
        let pallino = if self.movimento_ridotto(cx) {
            pallino.left(px(a)).into_any_element()
        } else {
            pallino
                .with_animation(
                    ("pallino", voce as usize * 2 + acceso as usize),
                    Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                    move |el, e| el.left(px(da + (a - da) * e)),
                )
                .into_any_element()
        };
        let entita = cx.entity().downgrade();
        div()
            .id(("interruttore", voce as usize))
            .role(gpui::Role::Switch)
            .aria_label(etichetta(voce))
            .aria_toggled(if acceso { gpui::Toggled::True } else { gpui::Toggled::False })
            .on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
                entita.update(cx, |this, cx| this.cambia(voce, 1, cx)).ok();
            })
            .relative()
            .w(px(36.))
            .h(px(20.))
            .flex_none()
            .rounded_full()
            .border_1()
            .border_color(rgb(if acceso { P_ACCENTO } else { P_BORDO }))
            .bg(rgb(if acceso { 0x1f7f76 } else { 0x1a2b45 }))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                // Sulla voce del telefono il clic sulla riga apre il pannello: qui solo l'interruttore.
                if voce == Voce::Telefono {
                    cx.stop_propagation();
                }
                this.cambia(voce, 1, cx)
            }))
            .child(pallino)
            .into_any_element()
    }

    /// Valore con i due pulsanti per diminuirlo e aumentarlo.
    fn passi(&self, voce: Voce, valore: String, meno: &'static str, piu: &'static str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let bottone = |id: &'static str, segno: &'static str, verso: i32, cx: &mut Context<Self>| {
            div()
                .id((id, voce as usize))
                .role(gpui::Role::Button)
                .aria_label(format!("{} {}", if verso < 0 { "Diminuisci" } else { "Aumenta" }, etichetta(voce).to_lowercase()))
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .border_1()
                .border_color(rgb(P_BORDO))
                .bg(rgb(0x13223a))
                .text_color(rgb(P_TESTO))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x1d3354)).border_color(rgb(P_ACCENTO)))
                .on_click(cx.listener(move |this, _, _, cx| this.cambia(voce, verso, cx)))
                .child(segno)
        };
        let (su, giu) = (cx.entity().downgrade(), cx.entity().downgrade());
        let mut valore_el = div()
            .id(("valore", voce as usize))
            .role(if matches!(voce, Voce::Carattere | Voce::Uscita) { gpui::Role::ComboBox } else { gpui::Role::SpinButton })
            .aria_label(etichetta(voce))
            .aria_value(valore.clone())
            .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _, cx| {
                su.update(cx, |this, cx| this.cambia(voce, 1, cx)).ok();
            })
            .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _, cx| {
                giu.update(cx, |this, cx| this.cambia(voce, -1, cx)).ok();
            });
        if let Some((v, min, max, passo)) = limiti(&self.imp, voce) {
            valore_el = valore_el
                .aria_numeric_value(v)
                .aria_min_numeric_value(min)
                .aria_max_numeric_value(max)
                .aria_numeric_value_step(passo);
        }
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(bottone("meno", meno, -1, cx))
            .child(valore_el.min_w(px(64.)).flex().justify_center().text_color(rgb(P_TESTO)).child(valore))
            .child(bottone("piu", piu, 1, cx))
            .into_any_element()
    }

    pub fn vista_pannello(&self, scelta: usize, dim: impostazioni::Dimensioni, window_h: Pixels, cx: &mut Context<Self>) -> gpui::AnyElement {
        let imp = &self.imp;
        let punti = |v: f32| if v.fract() == 0. { format!("{v:.0} pt") } else { format!("{v:.1} pt") };
        let mut righe: Vec<gpui::AnyElement> = Vec::new();
        let sezione = |nome: &'static str| {
            div().pt_3().pb_1().px_4().text_size(px(11.)).text_color(rgb(P_ACCENTO)).child(nome).into_any_element()
        };
        righe.push(sezione("Accessibilità"));
        for (i, &voce) in voci(imp).iter().enumerate() {
            if voce == Voce::Carattere {
                righe.push(sezione("Generali"));
            }
            if voce == Voce::Coordinatore {
                righe.push(sezione("Coordinatore"));
            }
            if voce == Voce::Telefono {
                righe.push(sezione("Telefono"));
            }
            let (titolo, spiega, controllo): (&str, String, gpui::AnyElement) = match voce {
                Voce::Automatica => (
                    etichetta(voce),
                    "Si adatta al numero di terminali e alla grandezza della finestra".into(),
                    self.interruttore(voce, imp.automatica, cx),
                ),
                Voce::Fattore => (
                    etichetta(voce),
                    format!("Ora {} in primo piano e {} nel mosaico", punti(dim.primo), punti(dim.mosaico)),
                    self.passi(voce, format!("{:.0}%", imp.fattore * 100.), "−", "+", cx),
                ),
                Voce::Minima => (
                    etichetta(voce),
                    "I caratteri non scendono mai sotto questa misura".into(),
                    self.passi(voce, punti(imp.minima), "−", "+", cx),
                ),
                Voce::Fissa => (
                    etichetta(voce),
                    "Uguale per tutti i terminali".into(),
                    self.passi(voce, punti(imp.fissa), "−", "+", cx),
                ),
                Voce::Movimento => (
                    etichetta(voce),
                    "Il primo piano e il pannello compaiono senza animazione".into(),
                    self.interruttore(voce, imp.riduci_movimento, cx),
                ),
                Voce::Uscita => {
                    let valore = match imp.uscita {
                        impostazioni::Uscita::Chiedi => "Chiedi",
                        impostazioni::Uscita::Iberna => "Iberna",
                        impostazioni::Uscita::Background => "Lascia lavorare in background",
                    };
                    (etichetta(voce), "Con «Iberna» le sessioni hanno fino a 60 secondi per finire il turno".into(),
                        self.passi(voce, valore.into(), "‹", "›", cx))
                }
                Voce::Standby => (
                    etichetta(voce),
                    "Una sessione ferma nella pila da tanto si chiude e libera memoria; si riprende scegliendola".into(),
                    self.passi(voce, format!("{} h", imp.ore_standby), "−", "+", cx),
                ),
                Voce::Sicurezza => (
                    etichetta(voce),
                    "Il coordinatore le chiede a GLM per i progetti con commit nuovi; la prima per progetto la confermi tu".into(),
                    self.passi(voce, if imp.ore_sicurezza == 0 { "spente".into() } else { format!("ogni {} h", imp.ore_sicurezza) }, "−", "+", cx),
                ),
                Voce::ContestoAlto => (
                    etichetta(voce),
                    "Oltre questa parte del contesto la tessera lo segnala e il coordinatore propone di compattare".into(),
                    self.passi(voce, format!("{}%", imp.contesto_alto), "−", "+", cx),
                ),
                Voce::Bloccata => (
                    etichetta(voce),
                    "Una sessione che lavora senza progressi per questo tempo è segnalata come bloccata".into(),
                    self.passi(voce, format!("{} min", imp.minuti_bloccata), "−", "+", cx),
                ),
                Voce::Pila => (
                    etichetta(voce),
                    "Una sessione ferma e senza compiti esce dal mosaico dopo questo tempo; resta viva".into(),
                    self.passi(voce, format!("{} min", imp.minuti_pila), "−", "+", cx),
                ),
                Voce::Appesi => (
                    etichetta(voce),
                    "Processi e sottoagenti dimenticati: Jarvis CCode lo chiede alla sessione, che decide".into(),
                    self.interruttore(voce, imp.chiedi_appesi, cx),
                ),
                Voce::SpegniServerMockup => (
                    etichetta(voce),
                    "Su macOS e Linux, solo se approvi e nessun altro mockup usa il server della sessione".into(),
                    self.interruttore(voce, imp.spegni_server_mockup, cx),
                ),
                Voce::ConfermaDomande => (
                    etichetta(voce),
                    "Spenta: le sessioni aperte si parlano da sole e il coordinatore le segue. Aprire un progetto chiede sempre a te".into(),
                    self.interruttore(voce, imp.conferma_domande, cx),
                ),
                Voce::Carattere => (
                    etichetta(voce),
                    "Meglio uno con le icone (Nerd Font)".into(),
                    self.passi(voce, self.carattere.to_string(), "‹", "›", cx),
                ),
                Voce::Coordinatore => (
                    etichetta(voce),
                    "Segue le sessioni, consiglia e propone; non decide mai al posto tuo. Usa il tuo abbonamento, niente API".into(),
                    self.passi(
                        voce,
                        match self.coord.0 {
                            protocollo::ModoCoordinatore::Nessuno => "Nessuno",
                            protocollo::ModoCoordinatore::Claude => "Claude",
                            protocollo::ModoCoordinatore::Codex => "ChatGPT (Codex)",
                        }
                        .to_string(),
                        "‹",
                        "›",
                        cx,
                    ),
                ),
                Voce::Tema => (
                    etichetta(voce),
                    "Colori dell'interfaccia e dei terminali. Altri temi: file .toml nella cartella temi dei dati di Jarvis CCode".into(),
                    self.passi(voce, self.tema.nome.clone(), "‹", "›", cx),
                ),
                Voce::Retro => (
                    etichetta(voce),
                    if self.imp.retro == crate::retro::Modo::Spento || self.retro_costo == 0. {
                        "Scanline, bagliore, rumore, sfarfallio sul modello di cool-retro-term. Pesa sulle prestazioni: Jarvis CCode misura il costo e lo segnala".into()
                    } else if self.retro_pesante {
                        format!("Costo misurato: {:.1} ms per fotogramma, oltre i 2: bagliore e sfasamento solo sulla tessera attiva", self.retro_costo).replace('.', ",")
                    } else {
                        format!("Costo misurato: {:.1} ms per fotogramma (soglia 2 ms)", self.retro_costo).replace('.', ",")
                    },
                    self.passi(voce, self.imp.retro.etichetta().to_string(), "‹", "›", cx),
                ),
                Voce::ProfiloRetro => (
                    etichetta(voce),
                    "I primi tre seguono il tema; gli altri sono i 14 di cool-retro-term, monocromi".into(),
                    self.passi(voce, self.profilo_retro().nome.to_string(), "‹", "›", cx),
                ),
                Voce::Telefono => (
                    etichetta(voce),
                    match (&self.telefono.errore, self.telefono.acceso) {
                        (Some(e), _) => format!("Ponte: {e}. Invio o clic per aprire"),
                        (None, true) => "Ponte acceso: abbina un telefono e vedi quelli abbinati. Invio o clic per aprire".into(),
                        (None, false) => "Usa Jarvis CCode dal telefono, abbinato con un QR. Invio o clic per aprire".into(),
                    },
                    self.interruttore(voce, self.telefono.attivo, cx),
                ),
                Voce::VoceAvvio => (
                    etichetta(voce),
                    "Quando il coordinatore parte attiva la sua voce: /voice call con Claude, /realtime con Codex".into(),
                    self.interruttore(voce, self.coord.1, cx),
                ),
            };
            let scelto = i == scelta;
            righe.push(
                div()
                    .id(("voce", i))
                    .role(gpui::Role::Group)
                    .aria_label(titolo)
                    .aria_description(spiega.clone())
                    .aria_selected(scelto)
                    .when(scelto, |d| d.aria_active_descendant())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .mx_2()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(if scelto { gpui::hsla(0.47, 0.67, 0.62, 0.55) } else { gpui::hsla(0., 0., 0., 0.) })
                    .when(scelto, |d| d.bg(rgb(P_SCELTA)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if voce == Voce::Telefono {
                            return this.apri_telefono(cx);
                        }
                        if let Some(p) = this.pannello.as_mut() {
                            p.riga = i;
                        }
                        cx.notify();
                    }))
                    // Il testo va a capo e lascia il posto al comando, che resta sempre intero.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().text_size(px(13.)).text_color(rgb(P_TESTO)).child(titolo))
                            .child(div().text_size(px(12.)).text_color(rgb(P_SPIEGA)).child(spiega)),
                    )
                    .child(div().flex_none().child(controllo))
                    .into_any_element(),
            );
        }
        let pannello = div()
            .id("pannello")
            .role(gpui::Role::Dialog)
            .aria_label("Impostazioni")
            .aria_description("Frecce su e giù per scegliere, destra e sinistra per cambiare, Esc per chiudere")
            .w(px(560.))
            .max_h(px((f32::from(window_h) - 40.).max(200.)))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pb_3()
            .rounded_xl()
            .border_1()
            .border_color(rgb(P_BORDO))
            .bg(rgb(P_FONDO))
            .shadow(vec![
                BoxShadow { color: gpui::hsla(0., 0., 0., 0.6), offset: point(px(0.), px(24.)), blur_radius: px(60.), spread_radius: px(0.), inset: false },
                BoxShadow { color: gpui::hsla(0., 0., 1., 0.06), offset: point(px(0.), px(1.)), blur_radius: px(0.), spread_radius: px(0.), inset: true },
            ])
            .font_family(".SystemUIFont")
            .line_height(px(17.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .pt_4()
                    .pb_1()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(P_TESTO)).child("Impostazioni"))
                    .child(div().text_size(px(11.)).text_color(rgb(P_SPIEGA)).child("Esc per chiudere")),
            )
            .children(righe)
            .child(
                div()
                    .px_5()
                    .pt_3()
                    .text_size(px(11.))
                    .text_color(rgb(P_SPIEGA))
                    .child("Frecce su e giù per scegliere, destra e sinistra per cambiare. Cmd + e Cmd − regolano la dimensione anche a pannello chiuso."),
            );
        let pannello = if self.movimento_ridotto(cx) {
            pannello.into_any_element()
        } else {
            pannello
                .with_animation(
                    ("entra", self.aperture),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    |el, e| el.opacity(e).mt(px((1. - e) * 16.)),
                )
                .into_any_element()
        };
        div()
            .id("velo")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::hsla(0.6, 0.5, 0.02, 0.55))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.chiudi_impostazioni(cx)))
            .child(pannello)
            .into_any_element()
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn spegni_server_mockup_tra_le_generali_con_entrambe_le_dimensioni() {
        for automatica in [true, false] {
            let imp = Impostazioni { automatica, ..Default::default() };
            let generali = voci(&imp).iter().copied()
                .skip_while(|v| *v != Voce::Carattere)
                .take_while(|v| *v != Voce::Coordinatore);
            assert!(generali.map(etichetta).any(|s| s == "Spegni il server del mockup dopo la decisione"));
        }
    }
}
