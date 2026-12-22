//! I deploy delle sessioni nella barra del titolo: da autorizzare, dal coordinatore o in corso.

use gpui::{AnyElement, Context, MouseButton, Window, div, prelude::*, rgb};
use protocollo::{InfoDeploy, Richiesta};
use std::time::Instant;

use crate::sovrapposta::Sopra;
use crate::{Finestra, Suggerimento, fascia::bottone, mosaico_vista::CALDO, richieste};

/// Tutto quello che serve per decidere.
pub fn testo(d: &InfoDeploy) -> String {
    let resta = if d.primo { "\nCon il tuo sì, per questo script basterà poi il coordinatore, finché non cambia." } else { "" };
    format!("{}\nin {}\nPerché: {}{resta}", d.comando, d.cartella.display(), d.motivo)
}

impl Finestra {
    /// Il deploy della sessione `id` che aspetta l'utente.
    pub(crate) fn deploy_da_decidere(&self, id: u64) -> Option<&InfoDeploy> {
        self.deploy.values().map(|(d, _)| d).find(|d| d.id == id && !d.dal_coordinatore && d.terminale.is_none())
    }

    pub(crate) fn segno_deploy(&self, id: u64, cx: &Context<Self>) -> Option<AnyElement> {
        let (d, _) = self.deploy.values().find(|(d, _)| d.id == id)?;
        let n = d.deploy;
        let sugg = testo(d);
        let breve = richieste::accorciato(&d.comando, 48);
        let base = div().flex_none().flex().gap_1().text_color(rgb(CALDO)).id(("deploy", n)).debug_selector(|| format!("barra-deploy-{id}"));
        let base = base.tooltip(move |_, cx| cx.new(|_| Suggerimento(sugg.clone())).into());
        if let Some(t) = d.terminale {
            return Some(
                base.cursor_pointer()
                    .child(format!("▶ {breve}"))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.mostra_deploy(t, window, cx);
                        }),
                    )
                    .into_any_element(),
            );
        }
        if d.dal_coordinatore {
            return Some(base.child(format!("Deploy {breve}: decide il coordinatore")).into_any_element());
        }
        let pulsante = |testo: &'static str, colore, si| {
            bottone(testo, colore).debug_selector(move || format!("deploy-{si}-{id}")).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    // Un clic partito prima che comparisse non risponde.
                    if this.deploy.get(&n).is_some_and(|(_, da)| da.elapsed() >= richieste::RITARDO_CLIC) {
                        this.coll.manda(Richiesta::RispondiDeploy { deploy: n, si });
                    }
                }),
            )
        };
        Some(base.child(format!("Deploy: {breve}?")).child(pulsante("Esegui", 0x1f5f57, true)).child(pulsante("Nega", 0x5a2a33, false)).into_any_element())
    }

    /// Un'altra notizia sullo stesso deploy. Se passa all'utente, i pulsanti compaiono adesso.
    pub(crate) fn deploy_arrivato(&mut self, info: InfoDeploy) {
        let da = self.deploy.get(&info.deploy).filter(|(d, _)| d.dal_coordinatore == info.dal_coordinatore).map_or_else(Instant::now, |(_, da)| *da);
        self.deploy.insert(info.deploy, (info, da));
    }

    /// Il terminale in cui gira un deploy, sopra il mosaico.
    fn mostra_deploy(&mut self, terminale: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.scegli_terminale(terminale);
        if self.libero.as_ref().is_some_and(|t| t.info.id == terminale) {
            self.sopra = Some(Sopra::Libero);
            self.fuoco.focus(window, cx);
        }
        cx.notify();
    }
}
