//! Una seconda vista della stessa sessione. Il collegamento e la griglia restano
//! di proprietà della finestra principale anche quando si sposta il coordinatore.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AnyWindowHandle, Bounds, Context, ElementInputHandler, Entity, MouseButton, MouseUpEvent, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
    canvas, div, prelude::*, px, rgb, size,
};
use mosaico::Rett;

use crate::{Chiudi, ChiudiSessione, Finestra, coordinatore_vista, impostazioni::Preset};

#[derive(Default)]
pub struct Distacco {
    aperta: Option<AnyWindowHandle>,
    in_apertura: bool,
    /// La finestra principale.
    principale: Option<AnyWindowHandle>,
    pub marcato: Option<(u64, String)>,
    salvataggio: Option<Task<()>>,
}

struct Separata(Entity<Finestra>);

impl Render for Separata {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0.update(cx, |f, cx| f.vista_separata(window, cx))
    }
}

impl Finestra {
    pub fn osserva_chiusura(window: &Window, cx: &Context<Self>) {
        // Il pulsante di chiusura della principale equivale a Esci.
        let vista = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            vista.update(cx, |f, cx| f.esci(window, cx)).is_err()
        });
        let principale = window.window_handle().window_id();
        let vista = cx.weak_entity();
        cx.on_window_closed(move |cx, id| {
            if id == principale {
                cx.quit();
                return;
            }
            let _ = vista.update(cx, |f, cx| {
                // Il ritorno dal menu ha già scelto un preset e staccato il riferimento.
                if f.distacco.aperta.is_some_and(|h| h.window_id() == id) {
                    f.distacco.aperta = None;
                    f.rientra(cx);
                }
            });
        })
        .detach();
        cx.on_app_quit(|f, _| {
            if f.distacco.salvataggio.take().is_some() {
                f.salva_impostazioni();
            }
            std::future::ready(())
        })
        .detach();
    }

    fn rientra(&mut self, cx: &mut Context<Self>) {
        self.distacco.salvataggio = None;
        self.menu_coord = None;
        self.imp.coordinatore.preset = self.imp.coordinatore.precedente;
        self.salva_impostazioni();
        cx.notify();
    }

    pub fn nella_separata(&self, window: &Window) -> bool {
        self.distacco.aperta == Some(window.window_handle())
    }

    pub(crate) fn mostra_principale(&self, _window: &Window, cx: &mut Context<Self>) {
        if let Some(h) = self.distacco.principale {
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, window, _| window.activate_window());
            });
        }
    }

    fn chiudi_separata(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = self.distacco.aperta.take() {
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    pub fn sincronizza_separata(&mut self, presente: bool, window: &Window, cx: &mut Context<Self>) {
        let c = self.imp.coordinatore;
        if !presente || c.preset != Preset::Separata {
            self.chiudi_separata(cx);
            return;
        }
        if self.distacco.aperta.is_some() || self.distacco.in_apertura {
            return;
        }
        self.distacco.in_apertura = true;
        self.distacco.principale = Some(window.window_handle());
        self.distacco.marcato = None;
        if self.attivo == self.coord.2 {
            self.attivo = None;
            self.marcato = None;
        }
        let (w, h) = c.separata.unwrap_or((580., 420.));
        let display_id = window.display(cx).map(|d| d.id());
        let bounds = Bounds::centered(display_id, size(px(w.max(280.)), px(h.max(160.))), cx);
        let principale = cx.entity();
        // Su Wayland il compositore decide il livello a partire dal tipo di finestra.
        #[cfg(target_os = "linux")]
        let flottante = c.in_primo_piano && crate::livello::wayland(window);
        #[cfg(not(target_os = "linux"))]
        let flottante = false;
        let apertura = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                display_id,
                window_min_size: Some(size(px(280.), px(160.))),
                titlebar: Some(TitlebarOptions { title: Some("Coordinatore · Jarvis CCode".into()), ..Default::default() }),
                kind: if flottante { gpui::WindowKind::Floating } else { gpui::WindowKind::Normal },
                ..Default::default()
            },
            move |window, cx| {
                principale.update(cx, |f, cx| {
                    f.distacco.in_apertura = false;
                    f.distacco.aperta = Some(window.window_handle());
                    f.fuoco.focus(window, cx);
                    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
                    if c.in_primo_piano {
                        crate::livello::imposta(window, true);
                    }
                    cx.observe_window_bounds(window, Self::misura_separata).detach();
                    cx.notify();
                });
                cx.new(|_| Separata(principale))
            },
        );
        cx.spawn(async move |this, cx| {
            if let Err(e) = apertura.await {
                let _ = this.update(cx, |f, cx| {
                    f.distacco.in_apertura = false;
                    f.avviso = Some((format!("Impossibile aprire la finestra del coordinatore ({e})"), Instant::now()));
                    f.rientra(cx);
                });
            }
        })
        .detach();
    }

    pub fn alterna_livello(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = &mut self.imp.coordinatore;
        c.in_primo_piano = !c.in_primo_piano;
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if self.distacco.aperta == Some(window.window_handle()) {
            crate::livello::imposta(window, c.in_primo_piano);
        }
        #[cfg(target_os = "linux")]
        if crate::livello::wayland(window) {
            // GPUI comunica al gestore delle finestre il tipo solo all'apertura.
            self.chiudi_separata(cx);
        }
        self.salva_impostazioni();
        cx.notify();
    }

    fn misura_separata(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.nella_separata(window) || window.is_fullscreen() || window.is_maximized() {
            return;
        }
        let v = window.viewport_size();
        let misura = (f32::from(v.width), f32::from(v.height));
        if misura.0 < 280. || misura.1 < 160. || self.imp.coordinatore.separata == Some(misura) {
            return;
        }
        self.imp.coordinatore.separata = Some(misura);
        // Un solo salvataggio alla fine di una serie di eventi di ridimensionamento.
        self.distacco.salvataggio = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let _ = this.update(cx, |f, _| {
                f.salva_impostazioni();
                f.distacco.salvataggio = None;
            });
        }));
    }

    fn vista_separata(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.nella_separata(window) || self.imp.coordinatore.preset != Preset::Separata {
            return div().into_any_element();
        }
        if self.dialogo.is_some() {
            return div().size_full().flex().items_center().justify_center()
                .bg(rgb(0x0b1222)).text_color(rgb(0xe8f0ff)).text_size(px(13.))
                .child("Uscita in corso nella finestra principale").into_any_element();
        }
        self.porta_in_chat(self.coord.2, window, cx);
        let v = window.viewport_size();
        let r = Rett { x: 0., y: 0., w: v.width.into(), h: v.height.into() };
        // La principale ridotta a icona non disegna: qui la pila si aggiorna e pulsa da sola.
        if self.aggiorna_attese() && !self.movimento_ridotto(cx) {
            self.sveglia_animazioni(crate::lavoro::PASSO_MS, cx);
        }
        let rapporto = self.rapporto_carattere(window);
        let tag = coordinatore_vista::tag_di(&self.nel_mosaico(), &self.schede);
        let terminale = self.coord.2.and_then(|id| self.fascia(id, r, rapporto, tag, cx));
        let (fuoco, entita) = (self.fuoco.clone(), cx.entity());
        div()
            .size_full()
            .relative()
            .bg(rgb(0x0b1222))
            .font_family(self.carattere.clone())
            .track_focus(&self.fuoco)
            .on_action(cx.listener(|_, _: &ChiudiSessione, window, _| window.remove_window()))
            .on_action(cx.listener(|this, _: &Chiudi, _, cx| {
                if this.menu_coord.take().is_some() {
                    cx.notify();
                } else {
                    cx.propagate();
                }
            }))
            .on_key_down(cx.listener(Self::tasto))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, ev: &MouseUpEvent, window, cx| {
                if this.rilascia_link(ev.position, window, cx) {
                    // La pagina sta nella finestra principale: la si porta davanti.
                    this.mostra_principale(window, cx);
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        window.handle_input(&fuoco, ElementInputHandler::new(bounds, entita), cx);
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(terminale)
            .children(self.menu_coord.is_some().then(|| self.menu_disposizione(r, r.w, r.h, cx)))
            .into_any_element()
    }
}
