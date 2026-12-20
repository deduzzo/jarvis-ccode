//! Il confronto a tutta finestra, dal mockup aperto o da una decisione passata.

use std::path::PathBuf;
use std::time::Instant;

use gpui::{AnyElement, Context, FontWeight, MouseButton, Window, div, prelude::*, px, rgb};
use protocollo::{TipoDecisione, Variante, VoceDecisione};

use crate::mockup::{RITARDO_CLIC, Scelta};
use crate::vista_web::VistaWeb;
use crate::{Chiudi, Finestra};

const ACCENTO: u32 = 0x5ee0d0;
const BORDO: u32 = 0x294366;

struct Colonne {
    visibili: Vec<usize>,
    da_cambiare: usize,
}

impl Colonne {
    fn nuove(quante: usize, attiva: usize) -> Self {
        let mut visibili: Vec<_> = (0..quante.min(3)).collect();
        if attiva >= 3 {
            visibili[2] = attiva;
        }
        Self { visibili, da_cambiare: 0 }
    }

    /// Un clic su una variante visibile indica il posto per la prossima.
    fn scegli(&mut self, variante: usize) -> Option<usize> {
        if let Some(i) = self.visibili.iter().position(|&v| v == variante) {
            self.da_cambiare = i;
            return None;
        }
        let i = self.da_cambiare;
        self.visibili[i] = variante;
        self.da_cambiare = (i + 1) % self.visibili.len();
        Some(i)
    }
}

/// Gli spostamenti piccoli si accumulano fino a superare la soglia.
#[cfg(any(target_os = "macos", test))]
fn sincronizza(precedenti: &[Option<f64>], attuali: &[Option<f64>]) -> Option<(usize, f64)> {
    let mut massimo = 0.002;
    let mut guida = None;
    for (i, (&prima, &ora)) in precedenti.iter().zip(attuali).enumerate() {
        if let (Some(prima), Some(p)) = (prima, ora) {
            let differenza = (p - prima).abs();
            if differenza > massimo {
                massimo = differenza;
                guida = Some((i, p));
            }
        }
    }
    guida
}

#[cfg(any(target_os = "macos", test))]
fn allinea(precedenti: &mut [Option<f64>], attuali: &[Option<f64>], mut scorri: impl FnMut(usize, f64)) {
    let guida = sincronizza(precedenti, attuali);
    let Some(p) = guida.map(|(_, p)| p).or_else(|| precedenti.iter().flatten().copied().next()) else { return };
    for (i, (prima, ora)) in precedenti.iter_mut().zip(attuali).enumerate() {
        if ora.is_some() {
            if prima.is_none() || guida.is_some_and(|(g, _)| g != i) {
                scorri(i, p);
            }
            // Il movimento impartito alle altre non deve tornare alla guida.
            *prima = Some(p);
        } else if guida.is_some() {
            // La pagina in ritardo si allineerà alla prima lettura utile.
            *prima = None;
        }
    }
}

#[derive(Clone, Copy)]
enum Origine {
    Mockup,
    Decisione { n: u64, precedente: usize },
}

pub(crate) struct Confronto {
    origine: Origine,
    domanda: String,
    varianti: Vec<Variante>,
    cartella: PathBuf,
    colonne: Colonne,
    viste: Vec<VistaWeb>,
    da: Instant,
    #[cfg(target_os = "macos")]
    timer: Option<gpui::Task<()>>,
    #[cfg(target_os = "macos")]
    non_locali: bool,
}

impl Confronto {
    pub(crate) fn vista(&self, variante: usize) -> Option<&VistaWeb> {
        let i = self.colonne.visibili.iter().position(|&v| v == variante)?;
        self.viste.get(i)
    }

    fn precedente(&self, variante: usize) -> bool {
        matches!(self.origine, Origine::Decisione { precedente, .. } if precedente == variante)
    }

    /// Il timer appartiene alle sole viste visibili. Sostituirlo annulla anche le letture in corso.
    #[cfg(target_os = "macos")]
    fn avvia_timer(&mut self, cx: &mut Context<Finestra>) {
        use futures::future::FusedFuture as _;

        self.timer = None;
        self.non_locali = self.colonne.visibili.iter().any(|&v| !crate::mockup::sincronizzabile(&self.varianti[v].url, &self.cartella));
        if self.non_locali {
            return;
        }
        let viste = self.viste.clone();
        self.timer = Some(cx.spawn(async move |this, cx| {
            let mut precedenti = vec![Some(0.); viste.len()];
            let mut letture: Vec<_> = viste.iter().map(VistaWeb::posizione).collect();
            let mut avviso = false;
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                let non_locali = viste.iter().any(|v| v.caricata() && !v.sincronizzabile());
                if avviso != non_locali {
                    avviso = non_locali;
                    let _ = this.update(cx, |this, cx| {
                        if let Some(c) = &mut this.confronto {
                            c.non_locali = avviso;
                            cx.notify();
                        }
                    });
                }
                if non_locali {
                    continue;
                }
                // Una sola lettura in corso per vista, senza aspettare le pagine lente.
                let mut attuali = [None; 3];
                for (i, lettura) in letture.iter_mut().enumerate() {
                    if let Ok(Some(posizione)) = lettura.try_recv() {
                        attuali[i] = posizione;
                    }
                }
                allinea(&mut precedenti, &attuali, |i, p| viste[i].scorri(p));
                for (lettura, vista) in letture.iter_mut().zip(&viste) {
                    if lettura.is_terminated() {
                        *lettura = vista.posizione();
                    }
                }
            }
        }));
    }
}

impl Finestra {
    pub(crate) fn affianca_mockup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((info, _)) = self.mockup.pagina() else { return };
        let cartella = self.cartella_mockup(info.id);
        self.affianca(Origine::Mockup, info.domanda.clone(), info.varianti.clone(), cartella, window, cx);
    }

    pub(crate) fn affianca_decisione(&mut self, voce: &VoceDecisione, precedente: usize, window: &mut Window, cx: &mut Context<Self>) {
        let TipoDecisione::Mockup { domanda, varianti } = &voce.tipo else { return };
        let origine = Origine::Decisione { n: voce.n, precedente };
        self.affianca(origine, domanda.clone(), varianti.clone(), voce.cartella.clone().into(), window, cx);
    }

    fn affianca(&mut self, origine: Origine, domanda: String, varianti: Vec<Variante>, cartella: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if varianti.len() < 2 {
            return;
        }
        let attiva = match origine {
            Origine::Mockup => self.mockup.in_vista.as_ref().unwrap().variante,
            Origine::Decisione { precedente, .. } => precedente,
        };
        let colonne = Colonne::nuove(varianti.len(), attiva);
        let viste = colonne.visibili.iter().map(|&v| self.pagina_affiancata(v, &varianti[v], &cartella, window, cx)).collect();
        self.confronto = Some(Confronto {
            origine, domanda, varianti, cartella, colonne, viste, da: Instant::now(),
            #[cfg(target_os = "macos")]
            timer: None,
            #[cfg(target_os = "macos")]
            non_locali: false,
        });
        #[cfg(target_os = "macos")]
        self.confronto.as_mut().unwrap().avvia_timer(cx);
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    /// Riusa la pagina del pannello, compresi i dati già inseriti dall'utente.
    fn pagina_affiancata(&self, i: usize, variante: &Variante, cartella: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) -> VistaWeb {
        if self.mockup.in_vista.as_ref().is_some_and(|v| v.variante == i)
            && let Some(web) = &self.web
        {
            return web.clone();
        }
        let web = VistaWeb::nuova(window, cx);
        web.riserva::<Chiudi>();
        web.mostra(&variante.url, cartella.to_owned());
        web
    }

    fn cambia_colonna(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut c) = self.confronto.take() else { return };
        if let Some(posto) = c.colonne.scegli(i) {
            c.viste[posto] = self.pagina_affiancata(i, &c.varianti[i], &c.cartella, window, cx);
            c.da = Instant::now();
            #[cfg(target_os = "macos")]
            c.avvia_timer(cx);
        }
        self.confronto = Some(c);
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn chiudi_confronto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confronto = None;
        self.annulla_revisione();
        self.fuoco.focus(window, cx);
        cx.notify();
    }

    fn scegli_colonna(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = &self.confronto else { return };
        if c.da.elapsed() < RITARDO_CLIC || c.vista(i).is_none() || c.precedente(i) {
            return;
        }
        match c.origine {
            Origine::Mockup => self.rispondi_mockup(Scelta::ApprovaColonna(i), window, cx),
            Origine::Decisione { n, .. } => {
                self.invia_revisione(n, c.varianti[i].nome.clone(), cx);
                self.chiudi_confronto(window, cx);
            }
        }
    }

    fn pillole_confronto(c: &Confronto, cx: &mut Context<Self>) -> gpui::Div {
        let posto = c.colonne.da_cambiare;
        let pillole = c.varianti.iter().enumerate().map(|(i, v)| {
            let visibile = c.colonne.visibili.contains(&i);
            let cambia = c.colonne.visibili[posto] == i;
            div()
                .id(("variante", i))
                .role(gpui::Role::Button)
                .aria_selected(visibile)
                .px_3()
                .py_1()
                .rounded_full()
                .border_1()
                .border_color(rgb(if cambia { ACCENTO } else { BORDO }))
                .bg(rgb(if visibile { 0x1d3a63 } else { 0x13223a }))
                .text_color(rgb(if visibile { 0xe8f0ff } else { 0x9fb3d1 }))
                .cursor_pointer()
                .hover(|d| d.border_color(rgb(ACCENTO)))
                .child(v.nome.clone())
                .on_click(cx.listener(move |this, _, window, cx| this.cambia_colonna(i, window, cx)))
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(div().text_color(rgb(ACCENTO)).child(format!("Sostituisci la colonna {} con", posto + 1)))
            .children(pillole)
            .child(div().text_color(rgb(0x9fb3d1)).child("Fai clic su una variante visibile per cambiare colonna."))
    }

    pub(crate) fn vista_confronto(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = self.confronto.as_ref()?;
        if let Origine::Decisione { n, .. } = c.origine
            && self.voce_da_rivedere(n).is_none()
        {
            self.chiudi_confronto(window, cx);
            return None;
        }
        let colonne: Vec<_> = c.colonne.visibili.iter().zip(&c.viste).map(|(&i, web)| {
            let nome = div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(c.varianti[i].nome.clone());
            let azione = if c.precedente(i) {
                div().flex_none().px_3().py_1().text_color(rgb(crate::mosaico_vista::CALDO)).child("scelta prima").into_any_element()
            } else {
                div()
                    .id(("scegli-variante", i))
                    .role(gpui::Role::Button)
                    .flex_none()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x1f5f57))
                    .text_color(rgb(0xd8fff6))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x28786d)))
                    .child("Scegli questa")
                    .on_click(cx.listener(move |this, _, window, cx| this.scegli_colonna(i, window, cx)))
                    .into_any_element()
            };
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .rounded_lg()
                .border_1()
                .border_color(rgb(BORDO))
                .bg(rgb(0x13223a))
                .overflow_hidden()
                .child(div().flex_none().flex().items_center().gap_2().px_3().py_2().child(nome).child(azione))
                .child(div().flex_1().min_h_0().bg(rgb(0x0a1426)).overflow_hidden().child(web.elemento()))
        }).collect();
        let titolo = match c.origine {
            Origine::Mockup => "Confronta le varianti",
            Origine::Decisione { .. } => "Rivedi decisione",
        };
        let intestazione = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .child(div().flex_none().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(titolo))
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(0xc8d3e6)).child(c.domanda.clone()))
            .child(
                div()
                    .id("esci-confronto")
                    .role(gpui::Role::Button)
                    .flex_none()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(rgb(0xc8d3e6))
                    .hover(|d| d.bg(rgb(BORDO)))
                    .child("Esc per tornare  ✕")
                    .on_click(cx.listener(|this, _, window, cx| this.chiudi_confronto(window, cx))),
            );
        let pannello = div()
            .id("confronto-mockup")
            .role(gpui::Role::Dialog)
            .aria_label(titolo)
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(0x0f1c33))
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .text_color(rgb(0xe8f0ff))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(intestazione)
            .when(c.varianti.len() > 3, |d| d.child(Self::pillole_confronto(c, cx)));
        #[cfg(target_os = "macos")]
        let pannello = pannello.when(c.non_locali, |d| {
            d.child(div().text_color(rgb(crate::mosaico_vista::CALDO)).child("Scorrimento non sincronizzato per pagine non locali"))
        });
        Some(pannello.child(div().flex_1().min_h_0().flex().gap_3().children(colonne)).into_any_element())
    }
}

/// Tre pagine di altezze diverse, senza server di sviluppo.
#[cfg(feature = "foto")]
fn mockup_di_prova(cartella: &std::path::Path) -> std::io::Result<protocollo::InfoMockup> {
    let mut varianti = Vec::new();
    for (i, (nome, fondo, testo, accento, spazio)) in [
        ("Carta", "#fff8ed", "#352720", "#a83b1c", 30),
        ("Notte", "#0d1934", "#e7f2ff", "#76c0ff", 44),
        ("Salvia", "#e6f4ea", "#163735", "#236a53", 58),
    ].into_iter().enumerate() {
        let mut pagina = format!(r#"<!doctype html><meta charset="utf-8"><style>
            body {{ margin: 0 8%; background: {fondo}; color: {testo}; font: 16px system-ui }}
            header {{ padding: 48px 0 24px }} h1 {{ font: 44px Georgia }}
            b {{ color: {accento}; letter-spacing: 2px; font-size: 13px }}
            section {{ padding: {spazio}px 0; border-top: 1px solid {accento} }}
            h2 {{ margin: 10px 0 0; font: 28px Georgia }}
            </style><header><b>DIARIO DI VIAGGIO</b><h1>Giro di Sicilia</h1></header>"#);
        for (tappa, luogo) in ["Messina", "Taormina", "Catania", "Siracusa", "Noto", "Ragusa", "Agrigento", "Marsala", "Trapani", "Palermo", "Cefalù", "Milazzo"].iter().enumerate() {
            pagina.push_str(&format!("<section><b>TAPPA {:02}</b><h2>{luogo}</h2></section>", tappa + 1));
        }
        let percorso = cartella.join(format!("variante-{i}.html"));
        std::fs::write(&percorso, pagina)?;
        varianti.push(Variante { nome: nome.into(), url: crate::mockup::url_di_prova(&percorso.to_string_lossy()) });
    }
    Ok(protocollo::InfoMockup { mockup: 1, id: 1, domanda: "Quale tema preferisci per il diario di viaggio?".into(), varianti })
}

#[cfg(feature = "foto")]
impl Finestra {
    pub(crate) fn prova_confronto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cartella = tempfile::tempdir().expect("cartella per la prova del confronto");
        let info = mockup_di_prova(cartella.path()).expect("pagine di prova");
        self.prova_affianca = Some(cartella);
        self.mockup.evento(&protocollo::Evento::MockupAperto { info });
        self.apri_mockup(1, window, cx);
        self.affianca_mockup(window, cx);
        // La foto di GPUI non comprende le viste native. Le fotografiamo a parte.
        #[cfg(target_os = "macos")]
        if std::env::var("REGIA_PROVA_AFFIANCA").as_deref() == Ok("foto")
            && let Some(cartella) = std::env::var_os("REGIA_DATI").map(PathBuf::from)
        {
            let viste = self.confronto.as_ref().unwrap().viste.clone();
            cx.spawn(async move |_, cx| {
                for _ in 0..100 {
                    cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                    if viste.iter().all(VistaWeb::caricata) {
                        viste[0].scorri(0.5);
                        cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
                        for (i, web) in viste.iter().enumerate() {
                            let posizione = web.posizione().await.ok().flatten();
                            eprintln!("Colonna {} a {posizione:?}", i + 1);
                            web.fotografa(cartella.join(format!("colonna-{}.png", i + 1)), |ok| {
                                if !ok {
                                    eprintln!("Foto della colonna non riuscita");
                                }
                            });
                        }
                        return;
                    }
                }
                eprintln!("Le pagine di prova non si sono caricate in tempo");
            }).detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_o_tre_colonne_compresa_la_variante_in_vista() {
        assert_eq!(Colonne::nuove(2, 1).visibili, [0, 1]);
        assert_eq!(Colonne::nuove(3, 1).visibili, [0, 1, 2]);
        assert_eq!(Colonne::nuove(5, 0).visibili, [0, 1, 2]);
        assert_eq!(Colonne::nuove(5, 4).visibili, [0, 1, 4]);
    }

    #[test]
    fn una_pillola_visibile_indica_quale_colonna_cambiare() {
        let mut c = Colonne::nuove(6, 0);
        assert_eq!(c.scegli(1), None);
        assert_eq!(c.visibili, [0, 1, 2]);
        assert_eq!(c.scegli(5), Some(1));
        assert_eq!(c.visibili, [0, 5, 2]);
        assert_eq!(c.scegli(4), Some(2));
        assert_eq!(c.scegli(3), Some(0));
        assert_eq!(c.visibili, [3, 5, 4]);
    }

    #[test]
    fn guida_lo_spostamento_maggiore_sopra_la_soglia() {
        assert_eq!(sincronizza(&[Some(0.); 2], &[Some(0.002), None]), None);
        assert_eq!(sincronizza(&[Some(0.), Some(0.6)], &[Some(0.003), Some(0.601)]), Some((0, 0.003)));
        assert_eq!(sincronizza(&[Some(0.2); 3], &[Some(0.3), Some(0.8), None]), Some((1, 0.8)));
        assert_eq!(sincronizza(&[Some(0.8); 3], &[None, Some(0.8), Some(0.)]), Some((2, 0.)));
    }

    #[test]
    fn una_pagina_in_ritardo_raggiunge_le_altre_senza_riportarle_in_cima() {
        let mut prima = [Some(0.); 3];
        let mut spostate = Vec::new();
        allinea(&mut prima, &[Some(0.6), None, Some(0.)], |i, p| spostate.push((i, p)));
        assert_eq!(spostate, [(2, 0.6)]);
        spostate.clear();
        allinea(&mut prima, &[Some(0.6), Some(0.), Some(0.6)], |i, p| spostate.push((i, p)));
        assert_eq!(spostate, [(1, 0.6)]);
    }

    #[test]
    fn lo_scorrimento_impostato_non_torna_alla_guida() {
        let mut prima = [Some(0.); 3];
        let mut spostate = Vec::new();
        allinea(&mut prima, &[Some(0.), Some(0.57), Some(0.)], |i, p| spostate.push((i, p)));
        assert_eq!(spostate, [(0, 0.57), (2, 0.57)]);
        assert_eq!(sincronizza(&prima, &[Some(0.569), Some(0.57), Some(0.571)]), None);
    }

    #[cfg(feature = "foto")]
    #[test]
    fn prova_con_tre_pagine_nella_cartella_temporanea() {
        let d = tempfile::tempdir().unwrap();
        let m = mockup_di_prova(d.path()).unwrap();
        assert_eq!(m.varianti.len(), 3);
        for v in m.varianti {
            let file = protocollo::file_locale(&v.url, d.path()).unwrap();
            assert!(file.is_file());
        }
    }
}
