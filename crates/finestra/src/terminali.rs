//! I terminali di servizio: shell dell'utente fuori dal mosaico, quante ne servono. Uno è in vista
//! (`Finestra::libero`), gli altri restano vivi in `Finestra::altri_liberi`.

use gpui::{AnyElement, Context, MouseButton, Window, div, prelude::*, px, rgb};
use protocollo::{Info, Richiesta};
use std::time::{Duration, Instant};

use crate::sovrapposta::Sopra;
use crate::{Finestra, Tessera, richieste::accorciato};

const TEAL: u32 = 0x5ee0d0;

/// Oltre, la riga delle schede non si leggerebbe più.
const MASSIMO: usize = 8;

impl Finestra {
    /// Un terminale nuovo, nella cartella della sessione attiva o nella casa dell'utente. Una
    /// sessione bloccata non presta la sua cartella.
    pub(crate) fn nuovo_terminale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cartella = self.attivo.and_then(|id| self.tessera(id)).filter(|t| !t.info.sola_lettura && !t.info.coordinatore).map(|t| t.info.cartella.clone());
        self.chiedi_terminale(Richiesta::ApriServizio { cartella }, window, cx);
    }

    /// Chiede un terminale al custode e gli fa posto: quello in vista resta vivo fra gli altri.
    pub(crate) fn chiedi_terminale(&mut self, r: Richiesta, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if !self.collegato {
            self.avviso = Some(("Custode non raggiungibile: il terminale non si può aprire.".into(), Instant::now()));
            return;
        }
        if self.altri_liberi.len() + usize::from(self.libero.is_some()) >= MASSIMO {
            self.avviso = Some((format!("Hai già {MASSIMO} terminali aperti: chiudine uno."), Instant::now()));
            return;
        }
        // Uno per volta: due risposte in arrivo non si distinguerebbero.
        if !self.libero_atteso {
            self.altri_liberi.extend(self.libero.take());
            self.libero_atteso = true;
            self.libero_chiesto = Some(Instant::now());
            self.coll.manda(r);
        }
        self.libero_annullato = false;
        self.sopra = Some(Sopra::Libero);
        self.fuoco.focus(window, cx);
    }

    /// Il pulsante «Terminale» nella barra: mostra quelli aperti, o ne apre uno.
    pub(crate) fn mostra_terminali(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sopra, Some(Sopra::Editor { .. })) {
            return;
        }
        self.riprendi_terminale();
        if self.libero.is_none() && !self.libero_atteso {
            return self.nuovo_terminale(window, cx);
        }
        self.sopra = Some(Sopra::Libero);
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Il custode ha risposto con un errore mentre si aspettava un terminale: non si aspetta più.
    /// Se l'errore era di altro, il terminale si accoglie comunque quando arriva.
    pub(crate) fn terminale_rifiutato(&mut self) {
        if std::mem::take(&mut self.libero_atteso) {
            self.dopo_terminale();
        }
    }

    /// Il terminale appena annunciato è quello chiesto da questa finestra?
    pub(crate) fn e_quello_chiesto(&mut self) -> bool {
        self.libero_chiesto.take().is_some_and(|q| q.elapsed() < Duration::from_secs(10))
    }

    /// Senza un terminale in vista, l'ultimo degli altri ne prende il posto.
    pub(crate) fn riprendi_terminale(&mut self) {
        if self.libero.is_none() && !self.libero_atteso {
            self.libero = self.altri_liberi.pop();
        }
    }

    /// Quello in vista non c'è più: si passa a un altro, o si torna al mosaico.
    pub(crate) fn dopo_terminale(&mut self) {
        self.riprendi_terminale();
        if self.libero.is_none() && !self.libero_atteso && matches!(self.sopra, Some(Sopra::Libero)) {
            self.sopra = None;
        }
    }

    /// Dopo una riconnessione restano i terminali che il custode ha ancora.
    pub(crate) fn terminali_vivi(&mut self, sessioni: &[Info]) {
        let vivo = |t: &Tessera| sessioni.iter().any(|i| i.id == t.info.id);
        self.libero = self.libero.take().filter(vivo);
        self.altri_liberi.retain(vivo);
        // Una richiesta partita prima della caduta non avrà più risposta.
        self.libero_atteso = false;
        self.libero_annullato = false;
        self.dopo_terminale();
        for t in self.libero.iter().chain(&self.altri_liberi) {
            self.coll.manda(Richiesta::Schermo { id: t.info.id });
        }
    }

    pub(crate) fn quanti_terminali(&self) -> usize {
        self.altri_liberi.len() + usize::from(self.libero.is_some())
    }

    pub(crate) fn scegli_terminale(&mut self, id: u64) {
        if let Some(i) = self.altri_liberi.iter().position(|t| t.info.id == id) {
            let scelto = self.altri_liberi.remove(i);
            self.altri_liberi.extend(self.libero.replace(scelto));
        }
    }

    /// Le schede dei terminali aperti e «+», sopra il terminale in vista.
    pub(crate) fn schede_terminali(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut tutti: Vec<(u64, String, bool)> = self.altri_liberi.iter().map(|t| (t.info.id, t.info.nome.clone(), false)).collect();
        tutti.extend(self.libero.iter().map(|t| (t.info.id, t.info.nome.clone(), true)));
        tutti.sort_by_key(|t| t.0);
        let scheda = |nome: String, testo: String, scelta: bool| {
            div()
                .id(gpui::SharedString::from(nome.clone()))
                .debug_selector(move || nome)
                .role(gpui::Role::Button)
                .flex_none()
                .px_2()
                .py(px(3.))
                .rounded_md()
                .border_1()
                .border_color(rgb(if scelta { TEAL } else { 0x294366 }))
                .bg(rgb(if scelta { 0x1d3a63 } else { 0x13223a }))
                .text_color(rgb(if scelta { 0xe8f0ff } else { 0x9fb0c8 }))
                .cursor_pointer()
                .child(testo)
        };
        div()
            .flex()
            .flex_none()
            .gap_2()
            .overflow_hidden()
            .children(tutti.into_iter().enumerate().map(|(n, (id, nome, scelta))| {
                scheda(format!("terminale-{id}"), format!("{} · {}", n + 1, accorciato(&nome, 24)), scelta).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.scegli_terminale(id);
                        this.fuoco.focus(window, cx);
                        cx.notify();
                    }),
                )
            }))
            .child(scheda("terminale-nuovo".into(), "+ Nuovo".into(), false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.nuovo_terminale(window, cx);
                }),
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChiudiSessione, Impostazioni, collegamento::Collegamento};
    use protocollo::Evento;
    use std::path::PathBuf;

    fn info(id: u64, libera: bool, sola_lettura: bool) -> Info {
        Info {
            id,
            cartella: format!("/progetti/p{id}").into(),
            nome: format!("p{id}"),
            uuid: format!("prova-{id}"),
            sintesi: protocollo::Sintesi::AspettaPrompt,
            libera,
            coordinatore: false,
            sola_lettura,
            locale: None,
            codex: false,
            goose: false,
        }
    }

    /// Un clic su un comando evidenziato lo scrive in un terminale; da una sessione bloccata no.
    #[gpui::test]
    fn clic_su_un_comando_lo_scrive_in_un_terminale(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            for (id, bloccata) in [(1, false), (2, true)] {
                f.evento(Evento::Aperta { info: info(id, false, bloccata) });
                let linea = protocollo::Linea { t: "Lancia `gh auth login` ora".into(), ..Default::default() };
                f.evento(Evento::Righe {
                    id, cols: 60, righe: 1, cursore: None, completo: true,
                    linee: vec![(0, linea)], app_cursore: false, scorrimento: 0,
                });
            }
            f
        });
        cx.run_until_parked();
        for (id, atteso) in [(1, vec!["gh auth login".to_string()]), (2, vec![])] {
            let p = vista.update(cx, |f, _| {
                let ((x, y), (cw, ch)) = (f.origine_testo(id).unwrap(), f.celle[&id]);
                gpui::point(px(x + cw * 10.5), px(y + ch * 0.5))
            });
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
            let chiesti: Vec<_> = richieste.try_iter().filter_map(|r| match r {
                Richiesta::ApriLibero { da, comando } if da == id => Some(comando),
                _ => None,
            }).collect();
            assert_eq!(chiesti, atteso, "sessione {id}");
            vista.update(cx, |f, cx| {
                assert_eq!(matches!(f.sopra, Some(Sopra::Libero)), id == 1);
                assert_eq!(f.avviso.is_some(), id == 2);
                f.sopra = None;
                cx.notify();
            });
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn piu_terminali_dalla_barra(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
            f.collegato = true;
            f.evento(Evento::Aperta { info: info(1, false, false) });
            f.evento(Evento::Aperta { info: info(2, false, true) });
            f.attiva(1);
            f
        });
        cx.run_until_parked();
        let premi = |cx: &mut gpui::VisualTestContext, nome: &'static str| {
            let p = cx.debug_bounds(nome).unwrap_or_else(|| panic!("manca {nome}")).center();
            cx.simulate_click(p, Default::default());
            cx.run_until_parked();
        };
        let aperture = || richieste.try_iter().filter_map(|r| match r {
            Richiesta::ApriServizio { cartella } => Some(cartella),
            _ => None,
        }).collect::<Vec<_>>();
        let arriva = |cx: &mut gpui::VisualTestContext, id| {
            vista.update(cx, |f, cx| { f.evento(Evento::Aperta { info: info(id, true, false) }); cx.notify(); });
            cx.run_until_parked();
        };
        let in_vista = |cx: &mut gpui::VisualTestContext| vista.update(cx, |f, _| {
            matches!(f.sopra, Some(Sopra::Libero)).then(|| f.libero.as_ref().map(|t| t.info.id)).flatten()
        });
        let tasti_a = || richieste.try_iter().filter_map(|r| match r { Richiesta::Tasti { id, .. } => Some(id), _ => None }).collect::<Vec<_>>();

        // Il primo si apre nella cartella della sessione attiva.
        premi(cx, "terminali");
        assert_eq!(aperture(), [Some(PathBuf::from("/progetti/p1"))]);
        arriva(cx, 11);
        assert_eq!(in_vista(cx), Some(11));
        // Un secondo resta accanto al primo; mentre arriva, i tasti non vanno a quello di prima.
        premi(cx, "terminale-nuovo");
        cx.simulate_keystrokes("enter");
        assert!(tasti_a().is_empty());
        arriva(cx, 12);
        assert_eq!(in_vista(cx), Some(12));
        premi(cx, "terminale-11");
        cx.simulate_keystrokes("enter");
        assert_eq!(tasti_a(), [11]);
        // ✕ li nasconde e il pulsante nella barra li ritrova, senza aprirne altri.
        vista.update_in(cx, |f, window, cx| f.chiudi_sopra(false, window, cx));
        cx.run_until_parked();
        assert_eq!(in_vista(cx), None);
        premi(cx, "terminali");
        assert_eq!((in_vista(cx), aperture().len()), (Some(11), 0));
        // ⌘W chiude solo quello in vista e passa all'altro.
        cx.dispatch_action(ChiudiSessione);
        cx.run_until_parked();
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Chiudi { id: 11 })));
        assert_eq!(in_vista(cx), Some(12));
        // Uno nascosto che esce non tocca quello in vista; uscito l'ultimo si torna al mosaico.
        vista.update(cx, |f, cx| { f.evento(Evento::Uscita { id: 12 }); cx.notify(); });
        cx.run_until_parked();
        vista.update(cx, |f, _| assert!(f.sopra.is_none() && f.libero.is_none() && f.altri_liberi.is_empty()));
        // Un rifiuto del custode non lascia la finestra ad aspettare: si può riprovare subito.
        for _ in 0..2 {
            premi(cx, "terminali");
            assert_eq!(aperture().len(), 1);
            vista.update(cx, |f, cx| { f.evento(Evento::Errore { messaggio: "terminale libero: rifiutato".into() }); cx.notify(); });
            cx.run_until_parked();
            vista.update(cx, |f, _| assert!(f.sopra.is_none()));
        }
        // Da una sessione bloccata non si parte dalla sua cartella.
        vista.update(cx, |f, cx| { f.attiva(2); cx.notify(); });
        cx.run_until_parked();
        premi(cx, "terminali");
        assert_eq!(aperture(), [None]);
    }
}
