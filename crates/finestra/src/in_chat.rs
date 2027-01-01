//! Una domanda di Claude Code non si vede nel suo terminale finché Jarvis CCode la tiene nel
//! riquadro: l'agente aspetta lì. Quando l'utente ha davanti la sessione gliela si lascia, e
//! compare subito nella chat. Se non è al computer resta qui, dove risponde anche il telefono.

use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, Context, Window};
use protocollo::{Richiesta, TipoRichiesta};

use crate::Finestra;

/// Dopo l'ultimo gesto nella finestra, per quanto si considera l'utente ancora lì.
const PRESENTE: Duration = Duration::from_secs(120);
/// Chi sta scrivendo non deve rispondere per sbaglio a un dialogo comparso sotto le dita.
const PAUSA_TASTI: Duration = Duration::from_millis(1500);
/// Il clic che riporta davanti la finestra può essere su una risposta del riquadro: vale quella.
const PAUSA_FINESTRA: Duration = Duration::from_millis(400);

/// Che cosa fare della domanda della sessione che si ha davanti.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Passo {
    Ora,
    Fra(Duration),
    /// L'utente non c'è: resta nel riquadro finché non torna sulla sessione.
    Resta,
}

#[derive(Default)]
pub struct InChat {
    /// L'ultima volta che ha scelto una sessione, ci ha scritto o è tornato alla finestra.
    scelta: Option<Instant>,
    mouse: Option<Instant>,
    tasti: Option<(u64, Instant)>,
    finestra: Option<(AnyWindowHandle, Instant)>,
    /// La sessione la cui domanda sta per passare: niente riquadro per un attimo.
    in_arrivo: Option<u64>,
    sveglia: bool,
}

impl InChat {
    pub fn scelta(&mut self) {
        self.scelta = Some(Instant::now());
    }

    pub fn mouse(&mut self) {
        self.mouse = Some(Instant::now());
    }

    pub fn tasti(&mut self, id: u64) {
        let ora = Instant::now();
        (self.scelta, self.tasti) = (Some(ora), Some((id, ora)));
    }

    /// Come se l'utente fosse via da un pezzo.
    #[cfg(test)]
    pub fn allontanato(&mut self) {
        (self.scelta, self.mouse) = (None, None);
    }

    /// `comparsa` è quando la domanda è arrivata, `nel_riquadro` se l'utente la vede già lì.
    fn passo(&self, id: u64, comparsa: Instant, nel_riquadro: bool, ora: Instant) -> Passo {
        let recente = |t: Option<Instant>| t.is_some_and(|t| ora.saturating_duration_since(t) < PRESENTE);
        let scelta_dopo = self.scelta.is_some_and(|t| t >= comparsa);
        // Una domanda già nel riquadro non scappa perché il mouse si muove verso la risposta.
        if !scelta_dopo && (nel_riquadro || !(recente(self.scelta) || recente(self.mouse))) {
            return Passo::Resta;
        }
        let tasti = self.tasti.filter(|(a, _)| *a == id).map(|(_, t)| t + PAUSA_TASTI);
        // Chi ha già scelto la sessione dopo essere tornato non deve aspettare.
        let finestra = self.finestra.filter(|(_, t)| self.scelta.is_none_or(|s| s <= *t)).map(|(_, t)| t + PAUSA_FINESTRA);
        match tasti.max(finestra).map(|t| t.saturating_duration_since(ora)) {
            Some(d) if !d.is_zero() => Passo::Fra(d),
            _ => Passo::Ora,
        }
    }
}

impl Finestra {
    /// La domanda aperta della sessione che il terminale può mostrare, e da quando è qui.
    fn domanda_per_la_chat(&self, id: u64) -> Option<(u64, Instant)> {
        let r = self.richieste.della(id).filter(|r| r.nel_terminale && matches!(r.tipo, TipoRichiesta::Domanda { .. }))?;
        Some((r.richiesta, self.richieste.comparsa(r.richiesta)?))
    }

    /// Scegliendo la sessione la sua domanda va nella chat?
    pub(crate) fn va_nella_chat(&self, id: u64) -> bool {
        self.domanda_per_la_chat(id).is_some()
    }

    pub(crate) fn domanda_in_arrivo(&self, id: u64) -> bool {
        self.in_chat.in_arrivo == Some(id)
    }

    /// Lascia al terminale la domanda di `id`, la sessione che l'utente ha davanti in `window`.
    pub(crate) fn porta_in_chat(&mut self, id: Option<u64>, window: &Window, cx: &mut Context<Self>) {
        let ora = Instant::now();
        let questa = window.window_handle();
        let era = self.in_chat.finestra.map(|f| f.0);
        if !window.is_window_active() {
            if era == Some(questa) {
                self.in_chat.finestra = None;
            }
            if id.is_some() && self.in_chat.in_arrivo == id {
                self.in_chat.in_arrivo = None;
            }
            return;
        }
        if era != Some(questa) {
            self.in_chat.finestra = Some((questa, ora));
            self.in_chat.scelta = Some(ora);
        }
        self.in_chat.in_arrivo = None;
        let Some(id) = id.filter(|_| self.collegato) else { return };
        let Some((n, comparsa)) = self.domanda_per_la_chat(id) else { return };
        let nel_riquadro = self.scelta_in_vista(id, n);
        match self.in_chat.passo(id, comparsa, nel_riquadro, ora) {
            Passo::Ora => {
                self.coll.manda(Richiesta::Lascia { richiesta: n });
                self.richieste.risposta(n, ora);
            }
            Passo::Fra(d) => {
                self.in_chat.in_arrivo = Some(id).filter(|_| !nel_riquadro);
                if !std::mem::replace(&mut self.in_chat.sveglia, true) {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(d + Duration::from_millis(20)).await;
                        let _ = this.update(cx, |this: &mut Finestra, cx| {
                            this.in_chat.sveglia = false;
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
            Passo::Resta => {}
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn quando_la_domanda_passa_nella_chat() {
        let t = Instant::now();
        let s = Duration::from_secs;
        let c = InChat::default();
        assert_eq!(c.passo(1, t, false, t), Passo::Resta, "nessuno davanti");
        let c = InChat { mouse: Some(t), ..Default::default() };
        assert_eq!(c.passo(1, t + s(10), false, t + s(10)), Passo::Ora);
        assert_eq!(c.passo(1, t + s(10), true, t + s(10)), Passo::Resta, "il mouse va verso la risposta");
        assert_eq!(c.passo(1, t + s(300), false, t + s(300)), Passo::Resta, "è via da un po'");
        // Ha scelto la sessione dopo la domanda: subito, anche se era nel riquadro.
        let c = InChat { scelta: Some(t + s(5)), ..Default::default() };
        assert_eq!(c.passo(1, t, true, t + s(5)), Passo::Ora);
        // Scrive in questa sessione: si aspetta una pausa. In un'altra non conta.
        let c = InChat { scelta: Some(t), tasti: Some((1, t)), ..Default::default() };
        assert_eq!(c.passo(1, t, false, t + s(1)), Passo::Fra(Duration::from_millis(500)));
        assert_eq!(c.passo(1, t, false, t + s(2)), Passo::Ora);
        assert_eq!(c.passo(2, t, false, t + s(1)), Passo::Ora);
    }
}
