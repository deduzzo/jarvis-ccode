//! L'aggiornamento nella barra in alto: «Jarvis CCode X disponibile», poi «Scarico…», poi «Riavvia per
//! aggiornare». Il controllo gira in sottofondo all'avvio e ogni sei ore.

use std::time::Duration;

use gpui::{AnyElement, Context, MouseButton, Window, div, prelude::*, rgb};

use crate::Finestra;
use crate::aggiornamenti::{self, Stato};

/// Il controllo chiesto aprendo le Novità.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Verifica {
    InCorso,
    Ultima,
    Errore(String),
}

impl Finestra {
    /// Controlla adesso se c'è una versione nuova (aprendo le Novità). Se c'è, compare «Aggiorna».
    pub(crate) fn verifica_ora(&mut self, cx: &mut Context<Self>) {
        // Un aggiornamento già trovato, in corso o pronto: non serve guardare di nuovo.
        if self.aggiornamento.is_some() && !matches!(self.aggiornamento, Some(Stato::Errore(_))) || self.verifica == Some(Verifica::InCorso) {
            return;
        }
        self.verifica = Some(Verifica::InCorso);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let esito = cx
                .background_executor()
                .spawn(async move { aggiornamenti::controlla(&aggiornamenti::url(), env!("CARGO_PKG_VERSION")) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.verifica = match esito {
                    Ok(Some(r)) => {
                        protocollo::nota!("aggiornamento disponibile: {}", r.versione);
                        if !matches!(this.aggiornamento, Some(Stato::Scarico(_) | Stato::Pronta(..) | Stato::DaConfermare(..) | Stato::Installazione(_))) {
                            this.aggiornamento = Some(Stato::Disponibile(r));
                        }
                        None
                    }
                    Ok(None) => Some(Verifica::Ultima),
                    Err(e) => {
                        protocollo::guaio!("controllo aggiornamenti: {e}");
                        Some(Verifica::Errore(e))
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// In cima alle Novità: l'aggiornamento (con «Aggiorna»), o l'esito del controllo.
    pub(crate) fn riga_aggiornamento(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(el) = self.segno_aggiornamento(cx) {
            return el;
        }
        let base = div().flex_none().px_2().rounded_sm().id("verifica");
        match self.verifica.clone() {
            Some(Verifica::Errore(e)) => base
                .bg(rgb(0x3a2a3a))
                .text_color(rgb(0xff8f8f))
                .cursor_pointer()
                .child(format!("Non riesco a controllare gli aggiornamenti ({e}) · Riprova"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.verifica = None;
                        this.verifica_ora(cx);
                        cx.stop_propagation();
                    }),
                )
                .into_any_element(),
            Some(Verifica::Ultima) => base
                .text_color(rgb(0x7fd1a8))
                .child(format!("Hai l'ultima versione ({})", env!("CARGO_PKG_VERSION")))
                .into_any_element(),
            _ => base.text_color(rgb(0x9fb0c8)).child("Controllo se c'è una versione nuova…").into_any_element(),
        }
    }

    /// Il primo controllo poco dopo l'avvio, poi ogni `OGNI`.
    pub(crate) fn controlla_aggiornamenti(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            loop {
                let esito = cx
                    .background_executor()
                    .spawn(async move { aggiornamenti::controlla(&aggiornamenti::url(), env!("CARGO_PKG_VERSION")) })
                    .await;
                let riprova = esito.is_err();
                let vivo = this.update(cx, |this, cx| {
                    match esito {
                        Ok(Some(r)) => {
                            protocollo::nota!("aggiornamento disponibile: {}", r.versione);
                            // Uno già in corso o pronto non si tocca.
                            if !matches!(this.aggiornamento, Some(Stato::Scarico(_) | Stato::Pronta(..) | Stato::DaConfermare(..) | Stato::Installazione(_))) {
                                this.aggiornamento = Some(Stato::Disponibile(r));
                            }
                        }
                        Ok(None) => protocollo::traccia!("nessun aggiornamento (questa è la {})", env!("CARGO_PKG_VERSION")),
                        // Senza rete o con GitHub giù non si disturba: solo il diario.
                        Err(e) => protocollo::guaio!("controllo aggiornamenti: {e}"),
                    }
                    cx.notify();
                });
                if vivo.is_err() {
                    break;
                }
                // Senza rete o con GitHub che risponde male si riprova presto.
                let attesa = if riprova { Duration::from_secs(15 * 60) } else { aggiornamenti::OGNI };
                cx.background_executor().timer(attesa).await;
            }
        })
        .detach();
    }

    /// Una volta all'avvio: se Claude Code installato non è la versione con cui Jarvis CCode è
    /// provato (`sistema::programmi::CLAUDE_CODE_PROVATA`), un avviso nella fascia e nel diario.
    /// Il custode lo dice anche al coordinatore.
    pub(crate) fn controlla_versione_claude(cx: &mut Context<Self>) {
        // Le foto delle prove devono restare uguali da un Mac all'altro.
        if std::env::var_os("REGIA_FOTO").is_some() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let Some(installata) = cx.background_executor().spawn(async { sistema::programmi::versione_claude() }).await else {
                return;
            };
            let Some(m) = sistema::programmi::avviso_versione_claude(&installata, sistema::programmi::CLAUDE_CODE_PROVATA) else {
                return;
            };
            protocollo::guaio!("{m}");
            let _ = this.update(cx, |this, cx| {
                // L'avviso della fascia resta 6 s da `quando`: questo, che compare una volta sola,
                // resta 20 s.
                this.avviso = Some((m, std::time::Instant::now() + Duration::from_secs(14)));
                cx.notify();
            });
        })
        .detach();
    }

    fn scarica_aggiornamento(&mut self, r: aggiornamenti::Release, cx: &mut Context<Self>) {
        if !matches!(self.aggiornamento, Some(Stato::Disponibile(_))) {
            return;
        }
        self.aggiornamento = Some(Stato::Scarico(r.clone()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r2 = r.clone();
            let esito = cx.background_executor().spawn(async move { aggiornamenti::prepara(&r2, &aggiornamenti::cache()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.aggiornamento = Some(match esito {
                    Ok(app) => {
                        protocollo::nota!("aggiornamento {} pronto in {}", r.versione, app.display());
                        Stato::Pronta(r, app)
                    }
                    Err(e) => {
                        protocollo::guaio!("aggiornamento {}: {e}", r.versione);
                        Stato::Errore(e)
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Che cosa si interromperebbe riavviando: revisioni in corso, terminale libero.
    fn lavori_interrotti(&self) -> Option<String> {
        let revisioni = self.revisioni.tutte.iter().filter(|r| r.stato == protocollo::StatoRevisione::InCorso).count();
        let mut v = Vec::new();
        if revisioni > 0 {
            v.push(format!("{revisioni} revisioni in corso"));
        }
        match self.quanti_terminali() {
            0 => {}
            1 => v.push("un terminale di servizio".to_string()),
            n => v.push(format!("{n} terminali di servizio")),
        }
        (!v.is_empty()).then(|| v.join(" e "))
    }

    fn installa_aggiornamento(&mut self, app_nuova: std::path::PathBuf, confermato: bool, window: &mut Window, cx: &mut Context<Self>) {
        let r = match self.aggiornamento.clone() {
            Some(Stato::Pronta(r, _) | Stato::DaConfermare(r, _, _)) => r,
            _ => return,
        };
        if !confermato && let Some(cosa) = self.lavori_interrotti() {
            self.aggiornamento = Some(Stato::DaConfermare(r, app_nuova, cosa));
            cx.notify();
            return;
        }
        let Some(app) = aggiornamenti::app_in_uso() else {
            self.aggiornamento = Some(Stato::Errore("Jarvis CCode non gira da un'app: si aggiorna solo l'app installata".into()));
            cx.notify();
            return;
        };
        match aggiornamenti::lancia(&app_nuova, &app) {
            Ok(()) => {
                protocollo::nota!("aggiornamento: esco, lo script sostituisce {}", app.display());
                self.aggiornamento = Some(Stato::Installazione(r));
                cx.notify();
                // Con modifiche non salvate chiede prima; l'aggiornamento parte comunque all'uscita.
                self.esci(window, cx);
            }
            Err(e) => {
                protocollo::guaio!("aggiornamento: {e}");
                self.aggiornamento = Some(Stato::Errore(e));
                cx.notify();
            }
        }
    }

    pub(crate) fn segno_aggiornamento(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let stato = self.aggiornamento.clone()?;
        let base = div().flex_none().px_2().rounded_sm().id("aggiornamento");
        let el = match stato {
            Stato::Disponibile(r) => base
                .bg(rgb(0x1f5f57))
                .text_color(rgb(0xd8fff6))
                .cursor_pointer()
                .child(format!("Jarvis CCode {} disponibile · {}", r.versione, if aggiornamenti::AUTOMATICO { "Aggiorna" } else { "Scarica" }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if aggiornamenti::AUTOMATICO {
                            this.scarica_aggiornamento(r.clone(), cx);
                        } else if !sistema::link::apri_nel_browser(&r.pagina) {
                            // Linux e Windows: la pagina della release, da cui si scarica il pacchetto.
                            this.aggiornamento = Some(Stato::Errore(format!("non riesco ad aprire il browser: scarica la {} da {}", r.versione, r.pagina)));
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }),
                ),
            Stato::Scarico(r) => base.bg(rgb(0x1a2f52)).text_color(rgb(0x9cc4ff)).child(format!("Scarico Jarvis CCode {}…", r.versione)),
            Stato::Pronta(r, app) => base
                .bg(rgb(0x1f5f57))
                .text_color(rgb(0xd8fff6))
                .cursor_pointer()
                .child(format!("Riavvia per passare a Jarvis CCode {}", r.versione))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.installa_aggiornamento(app.clone(), false, window, cx);
                        cx.stop_propagation();
                    }),
                ),
            Stato::DaConfermare(_, app, cosa) => base
                .bg(rgb(0x5a4220))
                .text_color(rgb(0xffe2b0))
                .cursor_pointer()
                .child(format!("Il riavvio chiude {cosa} · Riavvia comunque"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.installa_aggiornamento(app.clone(), true, window, cx);
                        cx.stop_propagation();
                    }),
                ),
            Stato::Installazione(r) => base
                .bg(rgb(0x1a2f52))
                .text_color(rgb(0x9cc4ff))
                .child(format!("Jarvis CCode {} si installa all'uscita", r.versione)),
            Stato::Errore(e) => base
                .bg(rgb(0x3a2a3a))
                .text_color(rgb(0xff8f8f))
                .cursor_pointer()
                .child(format!("Aggiornamento non riuscito: {e}"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.aggiornamento = None;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        };
        Some(el.into_any_element())
    }
}
