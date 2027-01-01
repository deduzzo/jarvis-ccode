//! Prove con il banco GPUI, custode in memoria e impostazioni in una cartella temporanea.
use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext};

fn banco(cx: &mut TestAppContext, file: PathBuf) -> (Entity<Finestra>, &mut VisualTestContext, std::sync::mpsc::Receiver<Richiesta>) {
    let (coll, rx) = Collegamento::di_prova();
    let (vista, cx) = cx.add_window_view(|window, cx| {
        let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Impostazioni::carica(&file) };
        let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
        f.file_imp = file;
        f.collegato = true;
        for id in 1..=3 {
            let info = Info {
                id,
                cartella: std::env::temp_dir(),
                nome: format!("sessione {id}"),
                uuid: format!("prova-{id}"),
                sintesi: protocollo::Sintesi::AspettaPrompt,
                libera: false,
                coordinatore: id == 3,
                sola_lettura: false,
                locale: None,
                codex: false,
                goose: false,
            };
            f.evento(Evento::Aperta { info });
        }
        f.coord = (protocollo::ModoCoordinatore::Claude, false, Some(3));
        f
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(840.), px(750.)));
    cx.run_until_parked();
    (vista, cx, rx)
}

fn clic(cx: &mut VisualTestContext, selettore: &'static str) {
    let p = cx.debug_bounds(selettore).unwrap_or_else(|| panic!("manca {selettore}")).center();
    cx.simulate_mouse_move(p, None, Default::default());
    let finestra = cx.update(|w, _| w.window_handle());
    cx.simulate_mouse_down(p, MouseButton::Left, Default::default());
    // Il menu può chiudere la finestra già alla pressione.
    if cx.windows().contains(&finestra) {
        cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
    }
    cx.run_until_parked();
}

#[gpui::test]
fn caratteri_del_coordinatore_e_scorciatoie_del_mosaico(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    let meno = if cfg!(target_os = "macos") { "cmd--" } else { "ctrl--" };
    let piu = if cfg!(target_os = "macos") { "cmd-=" } else { "ctrl-=" };
    cx.simulate_click(point(px(120.), px(680.)), Default::default());
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.attivo, Some(3)));
    cx.simulate_keystrokes(meno);
    let imp = Impostazioni::carica(&file);
    assert_eq!(imp.fattore, 1.);
    let piccolo = imp.coordinatore.carattere.unwrap();
    clic(cx, "coord-piu");
    assert_eq!(Impostazioni::carica(&file).coordinatore.carattere, Some(piccolo + 1.));
    clic(cx, "coord-meno");
    cx.simulate_keystrokes(piu);
    assert_eq!(Impostazioni::carica(&file).coordinatore.carattere, Some(piccolo + 1.));
    clic(cx, "coord-auto");
    assert_eq!(Impostazioni::carica(&file).coordinatore.carattere, None);
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.simulate_keystrokes(piu);
    let imp = Impostazioni::carica(&file);
    assert!(imp.fattore > 1.);
    assert_eq!(imp.coordinatore.carattere, None);
}

fn trascina(cx: &mut VisualTestContext, selettore: &'static str, dx: f32, dy: f32) {
    let p = cx.debug_bounds(selettore).unwrap_or_else(|| panic!("manca {selettore}")).center();
    let fine = p + point(px(dx), px(dy));
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_mouse_down(p, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(fine, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(fine, MouseButton::Left, Default::default());
    cx.run_until_parked();
}

#[gpui::test]
fn il_clic_sul_bordo_del_coordinatore_non_fissa_la_fascia_automatica(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    trascina(cx, "presa-coord", 1., 1.);
    vista.update(cx, |f, _| assert_eq!(f.imp.coordinatore.fascia, None));
    assert_eq!(Impostazioni::carica(&file).coordinatore.fascia, None);
}

#[gpui::test]
fn preset_e_trascinamento_del_coordinatore(cx: &mut TestAppContext) {
    use impostazioni::Preset;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    trascina(cx, "presa-coord", 0., -40.);
    // Un ventesimo di 698 è 34,9.
    let fascia = Impostazioni::carica(&file).coordinatore.fascia.unwrap();
    assert!((fascia - 6. * 34.9).abs() < 0.01, "{fascia}");
    for (nome, preset) in [
        ("coord-destra", Preset::Destra),
        ("coord-sinistra", Preset::Sinistra),
        ("coord-riquadro", Preset::Riquadro),
        ("coord-fascia", Preset::Fascia),
    ] {
        clic(cx, "coord-menu");
        clic(cx, nome);
        assert_eq!(Impostazioni::carica(&file).coordinatore.preset, preset);
        if preset != Preset::Fascia {
            trascina(cx, "presa-coord", 20., -20.);
        }
        let r = cx.debug_bounds("terminale-coord").unwrap();
        vista.update(cx, |f, _| {
            for t in f.rett.values() {
                let b = Bounds::new(point(px(t.x), px(t.y)), size(px(t.w), px(t.h)));
                assert!(!b.intersects(&r), "{b:?} e {r:?}");
            }
        });
    }
    let c = Impostazioni::carica(&file).coordinatore;
    assert_eq!(c.fascia, Some(fascia));
    // Larghezze in ventesimi degli 824 punti utili, altezza del riquadro in parti semplici di 698.
    let circa = |v: Option<f32>, atteso: f32| assert!((v.unwrap() - atteso).abs() < 0.1, "{v:?} e {atteso}");
    circa(c.destra, 9. * 41.2);
    circa(c.sinistra, 9. * 41.2);
    circa(c.riquadro.map(|r| r.0), 7. * 41.2);
    circa(c.riquadro.map(|r| r.1), 698. * 2. / 3.);
}

/// Accanto al coordinatore c'è chi aspetta l'utente, dalla più vecchia; un clic porta lì.
#[gpui::test]
fn la_pila_mostra_chi_aspetta_e_porta_alla_sessione(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    cx.run_until_parked();
    let prima = cx.debug_bounds("terminale-coord").unwrap();
    assert!(cx.debug_bounds("pila-attese").is_some() && cx.debug_bounds("attesa-2").is_none());
    vista.update(cx, |f, cx| {
        f.evento(Evento::Aperta { info: info_nuova(4, d.path()) });
        f.attiva(1);
        f.tessere.iter_mut().find(|t| t.info.id == 4).unwrap().info.sintesi = protocollo::Sintesi::AspettaTe;
        chiede(f, 5, 2, permesso("cargo test", true));
        cx.notify();
    });
    cx.run_until_parked();
    let (a, b) = (cx.debug_bounds("attesa-2").unwrap(), cx.debug_bounds("attesa-4").unwrap());
    assert!(a.bottom() <= b.origin.y, "la più vecchia in testa");
    assert!(cx.debug_bounds("attesa-1").is_none());
    let coord = cx.debug_bounds("terminale-coord").unwrap();
    assert_eq!(coord, prima, "il terminale non cambia misura");
    assert!(!a.intersects(&coord) && a.origin.x >= coord.right());
    // Dietro a un'altra ingrandita si vede lo stesso.
    vista.update(cx, |f, cx| {
        f.primo_piano.alterna(1);
        // Un filtro che la esclude non la rende irraggiungibile.
        f.schede.insert(1, protocollo::Scheda { tag: vec!["api".into()], ..Default::default() });
        f.filtro_tag = Some("api".into());
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "attesa-2");
    vista.update(cx, |f, _| {
        assert!(f.filtro_tag.is_none() && f.rett.contains_key(&2));
        assert_eq!(f.attivo, Some(2));
        assert!(!f.primo_piano.contiene(1), "deve vedersi per intero");
    });
    assert!(cx.debug_bounds("attesa-2").is_none(), "è davanti all'utente: niente da segnalare");
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("attesa-2").is_some(), "lasciata senza risposta, torna");
    vista.update(cx, |f, cx| {
        f.richieste.risposta(5, Instant::now());
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("attesa-2").is_none() && cx.debug_bounds("attesa-4").is_some());
}

/// Nel terminale non c'è traccia del mockup: anche nella sessione attiva si deve vedere.
#[gpui::test]
fn il_mockup_della_sessione_attiva_si_vede_al_centro_e_si_apre(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        let varianti = vec![protocollo::Variante { nome: "A".into(), url: "http://localhost:5173/".into() }];
        f.evento(Evento::MockupAperto { info: protocollo::InfoMockup { mockup: 7, id: 1, domanda: "Quale?".into(), varianti } });
        // Le altre richieste della sessione attiva si leggono già nel suo terminale.
        chiede(f, 5, 2, permesso("cargo test", true));
        cx.notify();
    });
    cx.run_until_parked();
    let r = vista.update(cx, |f, _| f.rett[&1]);
    let riquadro = cx.debug_bounds("scelta-1").expect("manca il riquadro");
    assert!((f32::from(riquadro.center().x) - (r.x + r.w / 2.)).abs() < 6.);
    assert!(cx.debug_bounds("attesa-1").is_none() && cx.debug_bounds("attesa-2").is_some());
    vista.update(cx, |f, cx| {
        f.attiva(2);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-2").is_none(), "il permesso resta nella barra e nel terminale");
    assert!(cx.debug_bounds("attesa-1").is_some() && cx.debug_bounds("attesa-2").is_none());
}

/// Il riquadro si chiude con la × o con un clic fuori, senza rispondere, e torna per un'altra
/// richiesta.
#[gpui::test]
fn il_riquadro_del_mockup_si_chiude(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let mockup = |cx: &mut VisualTestContext, n| {
        vista.update(cx, |f, cx| {
            f.attiva(1);
            let varianti = vec![protocollo::Variante { nome: "A".into(), url: "http://localhost:5173/".into() }];
            f.evento(Evento::MockupChiuso { mockup: n - 1, risposto: false });
            f.evento(Evento::MockupAperto { info: protocollo::InfoMockup { mockup: n, id: 1, domanda: "Quale?".into(), varianti } });
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("scelta-1").is_some(), "mockup {n}");
    };
    mockup(cx, 7);
    clic(cx, "scelta-chiudi-1");
    assert!(cx.debug_bounds("scelta-1").is_none());
    // Lasciata e ripresa la sessione resta chiuso, e il mockup si può ancora aprire.
    for id in [2, 1] {
        vista.update(cx, |f, cx| {
            f.attiva(id);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("scelta-1").is_none());
    }
    vista.update(cx, |f, _| assert!(f.mockup.della(1).is_some()));
    mockup(cx, 8);
    let r = cx.debug_bounds("scelta-1").unwrap();
    cx.simulate_click(point(r.left() - px(20.), r.center().y), Default::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_none(), "clic fuori");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::RispondiMockup { .. })), "chiudere non risponde");
}

/// Il consiglio si legge anche con il mosaico minuscolo, si apre, si mette nel prompt o si toglie.
#[gpui::test]
fn il_consiglio_si_legge_e_si_usa(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1000.), px(600.)));
    let consiglia = |cx: &mut VisualTestContext| {
        vista.update(cx, |f, cx| {
            let scheda = protocollo::Scheda { consiglio: "Verifica che la CI sia verde ".repeat(9), ..Default::default() };
            f.evento(Evento::Scheda { id: 2, scheda });
            cx.notify();
        });
        cx.run_until_parked();
    };
    consiglia(cx);
    let riga = cx.debug_bounds("consiglio-2").expect("manca la riga");
    assert!(riga.size.height >= px(18.), "{riga:?}");
    vista.update(cx, |f, _| {
        let (_, y) = f.origine_testo(2).unwrap();
        let (righe, ch) = (f.tessera(2).unwrap().inviate.1, f.celle[&2].1);
        assert!(y + f32::from(righe) * ch <= f32::from(riga.top()) + 1., "la riga non copre il terminale");
    });
    clic(cx, "consiglio-2");
    let scheda = cx.debug_bounds("consiglio-scheda-2").expect("manca la scheda");
    assert!(scheda.bottom() <= riga.top() + px(1.) && scheda.size.height > riga.size.height * 2.);
    rx.try_iter().for_each(drop);
    clic(cx, "consiglio-usa-2");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::UsaConsiglio { .. })), "un doppio clic apre soltanto");
    cx.dispatch_action(Chiudi);
    cx.run_until_parked();
    assert!(cx.debug_bounds("consiglio-scheda-2").is_none() && cx.debug_bounds("consiglio-2").is_some());
    clic(cx, "consiglio-2");
    vista.update(cx, |f, cx| {
        f.consiglio_aperto.as_mut().unwrap().1 -= crate::richieste::RITARDO_CLIC;
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "consiglio-usa-2");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::UsaConsiglio { id: 2 })));
    clic(cx, "consiglio-tolto-2");
    assert!(cx.debug_bounds("consiglio-2").is_none() && rx.try_iter().any(|r| matches!(r, Richiesta::TogliConsiglio { id: 2 })));
    consiglia(cx);
    clic(cx, "consiglio-via-2");
    assert!(cx.debug_bounds("consiglio-2").is_none() && cx.debug_bounds("consiglio-scheda-2").is_none());
}

/// Una riga sul bordo del prompt, solo a turno finito; con un clic la scheda intera.
#[gpui::test]
fn il_suggerimento_del_coordinatore_non_disturba(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let schermo = |ultima: &str| -> Vec<(u16, protocollo::Linea)> {
        let b = "─".repeat(50);
        ["⏺ Fatto.", "", b.as_str(), ultima, b.as_str(), "  auto mode on"].into_iter().zip(0..).map(|(t, i)| (i, protocollo::Linea { t: t.into(), s: vec![], l: vec![] })).collect()
    };
    let righe = |id, linee| Evento::Righe { id, cols: 60, righe: 6, cursore: None, completo: true, linee, app_cursore: false, scorrimento: 0 };
    let proposta = |n| Evento::Proposta { info: protocollo::InfoProposta { proposta: n, id: 1, testo: "Aggiungi la prova".into(), motivo: "manca".into() } };
    let fai = |cx: &mut VisualTestContext, f: &dyn Fn(&mut Finestra)| {
        vista.update(cx, |v, cx| {
            f(v);
            cx.notify();
        });
        cx.run_until_parked();
    };
    fai(cx, &|f| {
        f.attiva(1);
        f.evento(righe(1, schermo("❯ ")));
    });
    let misura = vista.update(cx, |f, _| f.tessera(1).unwrap().inviate);
    // Mentre lavora non si vede.
    fai(cx, &|f| {
        f.evento(proposta(1));
        f.tessera_mut(1).unwrap().info.sintesi = protocollo::Sintesi::InProduzione;
    });
    assert!(cx.debug_bounds("suggerimento-1").is_none());
    fai(cx, &|f| f.tessera_mut(1).unwrap().info.sintesi = protocollo::Sintesi::AspettaPrompt);
    let riga = cx.debug_bounds("suggerimento-1").expect("a turno finito si vede");
    let (y, ch) = vista.update(cx, |f, _| (f.origine_testo(1).unwrap().1, f.celle[&1].1));
    let (su, giu) = (f32::from(riga.origin.y) - y, f32::from(riga.bottom()) - y);
    assert!(su >= ch - 1. && giu <= 3. * ch + 7., "fra l'ultima riga di testo e il prompt: {su} {giu} con righe da {ch}");
    vista.update(cx, |f, _| assert_eq!(f.tessera(1).unwrap().inviate, misura, "il terminale non cambia misura"));
    // Un dialogo al posto del prompt, o una bozza, lo nascondono.
    fai(cx, &|f| f.evento(righe(1, schermo("❯ 1. Yes"))));
    assert!(cx.debug_bounds("suggerimento-1").is_none());
    fai(cx, &|f| f.evento(righe(1, schermo("❯ "))));
    cx.simulate_input("a");
    cx.run_until_parked();
    assert!(cx.debug_bounds("suggerimento-1").is_none(), "l'utente sta scrivendo");
    fai(cx, &|f| f.scrive_in.clear());
    // Il clic apre la scheda, Esc la richiude, senza rispondere.
    rx.try_iter().for_each(drop);
    clic(cx, "suggerimento-1");
    assert!(cx.debug_bounds("suggerimento-scheda-1").is_some() && cx.debug_bounds("suggerimento-1").is_none());
    cx.dispatch_action(Chiudi);
    cx.run_until_parked();
    assert!(cx.debug_bounds("suggerimento-1").is_some() && cx.debug_bounds("suggerimento-scheda-1").is_none());
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::InviaProposta { .. } | Richiesta::ScartaProposta { .. } | Richiesta::Tasti { .. })));
    // Aperta ma nascosta perché la sessione è ripartita: Esc serve a interromperla.
    clic(cx, "suggerimento-1");
    fai(cx, &|f| f.tessera_mut(1).unwrap().info.sintesi = protocollo::Sintesi::InProduzione);
    vista.update(cx, |f, _| assert!(!f.chiudi_suggerimento(), "Esc passa al terminale"));
    fai(cx, &|f| f.tessera_mut(1).unwrap().info.sintesi = protocollo::Sintesi::AspettaPrompt);
    clic(cx, "suggerimento-1");
    // Un doppio clic apre soltanto: il secondo non invia e non scrive.
    clic(cx, "suggerimento-invia-1");
    clic(cx, "suggerimento-modifica-1");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::InviaProposta { .. } | Richiesta::ModificaProposta { .. })));
    fai(cx, &|f| f.suggerimento_aperto.as_mut().unwrap().1 -= crate::richieste::RITARDO_CLIC);
    clic(cx, "suggerimento-invia-1");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::InviaProposta { proposta: 1 })));
    // «Modifica» lo chiede al custode, che chiude la proposta solo se il testo è entrato.
    clic(cx, "suggerimento-modifica-1");
    let v: Vec<_> = rx.try_iter().collect();
    assert!(v.iter().any(|r| matches!(r, Richiesta::ModificaProposta { proposta: 1 })), "{v:?}");
    assert!(!v.iter().any(|r| matches!(r, Richiesta::Incolla { .. } | Richiesta::Tasti { .. } | Richiesta::ScartaProposta { .. })), "{v:?}");
    assert!(cx.debug_bounds("suggerimento-scheda-1").is_some(), "resta finché il custode non conferma");
    fai(cx, &|f| f.evento(Evento::PropostaChiusa { proposta: 1, inviata: false }));
    assert!(cx.debug_bounds("suggerimento-scheda-1").is_none());
    // La × lo scarta senza aprirlo.
    fai(cx, &|f| {
        f.scrive_in.clear();
        f.evento(proposta(2));
    });
    clic(cx, "suggerimento-via-1");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::ScartaProposta { proposta: 2 })));
    assert!(cx.debug_bounds("suggerimento-1").is_none() && cx.debug_bounds("suggerimento-scheda-1").is_none());
}

#[gpui::test]
fn la_pila_sta_in_ogni_posizione_del_coordinatore_e_anche_da_spento(cx: &mut TestAppContext) {
    use impostazioni::Preset::*;
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        chiede(f, 5, 2, permesso("cargo test", true));
        cx.notify();
    });
    for p in [Fascia, Sinistra, Destra, Riquadro, RiquadroSinistra] {
        vista.update(cx, |f, cx| {
            f.imp.coordinatore.preset = p;
            cx.notify();
        });
        cx.run_until_parked();
        let (t, c) = (cx.debug_bounds("attesa-2").unwrap_or_else(|| panic!("{p:?}")), cx.debug_bounds("terminale-coord").unwrap());
        assert!(!t.intersects(&c) && t.size.width >= px(130.), "{p:?}");
        vista.update(cx, |f, _| {
            for r in f.rett.values() {
                assert!(!Bounds::new(point(px(r.x), px(r.y)), size(px(r.w), px(r.h))).intersects(&t), "{p:?}");
            }
        });
    }
    vista.update(cx, |f, cx| {
        f.evento(Evento::Uscita { id: 3 });
        f.coord = (protocollo::ModoCoordinatore::Nessuno, false, None);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("attesa-2").is_some(), "col coordinatore spento");
}

#[gpui::test]
fn sul_coordinatore_la_rotella_scorre_anche_senza_tastiera(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    let p = cx.debug_bounds("terminale-coord").unwrap().center();
    let gira = |cx: &mut VisualTestContext, dy: f32| {
        let delta = ScrollDelta::Pixels(point(px(0.), px(dy)));
        cx.simulate_event(ScrollEvent { position: p, delta, ..Default::default() });
        cx.run_until_parked();
        rx.try_iter().filter_map(|r| if let Richiesta::Scorri { id, righe, .. } = r { Some((id, righe)) } else { None }).collect::<Vec<_>>()
    };
    for attiva in [1, 3] {
        let ch = vista.update(cx, |f, cx| {
            f.attiva(attiva);
            cx.notify();
            f.celle[&3].1
        });
        cx.run_until_parked();
        assert_eq!(gira(cx, 3. * ch + 0.5), [(3, 3)], "attiva {attiva}");
        assert_eq!(gira(cx, -2. * ch - 0.5), [(3, -2)]);
        // Il trackpad manda pochi punti alla volta.
        assert_eq!(gira(cx, 0.6 * ch), []);
        assert_eq!(gira(cx, 0.6 * ch), [(3, 1)]);
        gira(cx, -0.2 * ch);
    }
}

#[gpui::test]
fn il_coordinatore_va_anche_in_basso_a_sinistra(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "coord-menu");
    clic(cx, "coord-riquadro-sinistra");
    assert_eq!(Impostazioni::carica(&file).coordinatore.preset, impostazioni::Preset::RiquadroSinistra);
    let c = cx.debug_bounds("terminale-coord").unwrap();
    let pila = cx.debug_bounds("pila-attese").unwrap();
    assert!(f32::from(c.origin.x) < 20. && pila.origin.y >= c.bottom() && f32::from(pila.bottom()) > 880., "{c:?} {pila:?}");
    let scelta = vista.update(cx, |f, _| f.rett[&1]);
    assert!((scelta.x + scelta.w - 1392.).abs() < 0.1 && scelta.h > 800., "a tutta altezza dall'altra parte: {scelta:?}");
    // I bordi seguono il mouse anche da questo lato.
    trascina(cx, "presa-attiva", -50., 0.);
    let dopo = vista.update(cx, |f, _| f.rett[&1]);
    assert!((dopo.w - scelta.w - 1384. / 20.).abs() < 0.1, "uno scatto: {scelta:?} {dopo:?}");
    let prima = cx.debug_bounds("terminale-coord").unwrap().size;
    trascina(cx, "presa-coord", 40., -160.);
    let ora = cx.debug_bounds("terminale-coord").unwrap().size;
    assert!(ora.width > prima.width + px(20.) && ora.height > prima.height + px(20.), "{prima:?} {ora:?}");
}

fn premi(cx: &mut VisualTestContext, r: Rett, dy: f32, numero: usize) {
    let p = point(px(r.x + 60.), px(r.y + dy));
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: numero, ..Default::default() });
    cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
    cx.run_until_parked();
}

#[gpui::test]
fn la_tessera_scelta_va_a_sinistra_a_tutta_altezza_e_ci_resta(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1016.), px(852.)));
    cx.run_until_parked();
    let area = aree::calcola(1016., 852., Some(&Default::default())).mosaico;
    let attesa = Rett { w: 600., ..area };
    for id in [2, 1] {
        let r = vista.update(cx, |f, _| f.rett[&id]);
        premi(cx, r, 40., 1);
        vista.update(cx, |f, _| {
            assert_eq!((f.attivo, f.rett[&id]), (Some(id), attesa));
            assert_eq!(f.rett[&(3 - id)], Rett { x: area.x + 600., w: 400., ..area });
        });
    }
    // Stati, bozze e coordinatore non la spostano e non la riducono.
    let griglia = vista.update(cx, |f, _| f.tessera(1).unwrap().inviate);
    cx.simulate_input("bozza");
    vista.update(cx, |f, cx| {
        f.tessera_mut(2).unwrap().info.sintesi = protocollo::Sintesi::AspettaTe;
        cx.notify();
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.rett[&1], attesa));
    cx.simulate_click(point(px(120.), px(780.)), Default::default());
    cx.run_until_parked();
    vista.update(cx, |f, _| {
        assert_eq!((f.attivo, f.rett[&1]), (Some(3), attesa));
        assert_eq!(f.tessera(1).unwrap().inviate, griglia, "il testo non deve ridursi se si scrive al coordinatore");
    });
}

#[gpui::test]
fn il_bordo_dell_attiva_si_trascina_si_ricorda_e_si_azzera(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    cx.simulate_resize(size(px(1016.), px(852.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    trascina(cx, "presa-attiva", 1., 0.);
    assert_eq!(Impostazioni::carica(&file).larghezza_attiva, 0.6, "un clic non cambia la misura");
    trascina(cx, "presa-attiva", 100., 0.);
    let imp = Impostazioni::carica(&file);
    assert!((imp.larghezza_attiva - 0.7).abs() < 0.001 && imp.confine.is_none(), "{}", imp.larghezza_attiva);
    // Vale per la prossima tessera scelta, non solo per questa.
    vista.update(cx, |f, cx| {
        assert!((f.rett[&1].w - 700.).abs() < 0.1);
        f.attiva(2);
        cx.notify();
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert!((f.rett[&2].w - 700.).abs() < 0.1));
    // Mentre si scrive il bordo è fisso, come quelli delle altre tessere ferme.
    cx.simulate_input("bozza");
    assert!(cx.debug_bounds("presa-attiva").is_none());
    cx.simulate_keystrokes("enter");
    let p = cx.debug_bounds("presa-attiva").unwrap().center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: 2, ..Default::default() });
    cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
    cx.run_until_parked();
    assert_eq!(Impostazioni::carica(&file).larghezza_attiva, 0.6);
    vista.update(cx, |f, _| assert!((f.rett[&2].w - 600.).abs() < 0.1));
}

/// Dopo il primo clic sotto il puntatore c'è un'altra tessera: il secondo non deve sceglierla.
#[gpui::test]
fn il_secondo_clic_non_sceglie_la_tessera_che_ha_preso_il_posto(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1016.), px(852.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    let r = vista.update(cx, |f, _| f.rett[&2]);
    for numero in 1..=3 {
        premi(cx, r, 200., numero);
        vista.update(cx, |f, _| assert_eq!(f.attivo, Some(2), "clic {numero}"));
    }
    // Un clic nuovo nello stesso punto sceglie davvero la 1.
    premi(cx, r, 200., 1);
    vista.update(cx, |f, _| assert_eq!(f.attivo, Some(1)));
}

fn info_nuova(id: u64, cartella: &std::path::Path) -> Info {
    Info {
        id,
        cartella: cartella.into(),
        nome: format!("sessione {id}"),
        uuid: format!("prova-{id}"),
        sintesi: protocollo::Sintesi::AspettaPrompt,
        libera: false,
        coordinatore: false,
        sola_lettura: false,
        locale: None,
        codex: false,
        goose: false,
    }
}

#[gpui::test]
fn la_sessione_aperta_da_qui_diventa_attiva_e_riceve_i_tasti(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let progetto = d.path().join("progetto");
    std::fs::create_dir(&progetto).unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    // Con un'altra in primo piano la nuova resterebbe nella striscia, senza poterci scrivere.
    vista.update(cx, |f, cx| {
        f.attiva(1);
        f.primo_piano.alterna(1);
        cx.notify();
    });
    cx.run_until_parked();
    vista.update(cx, |f, cx| {
        f.chiedi_apertura(Richiesta::Apri { cartella: progetto.clone() });
        assert_eq!(f.attivo, Some(1), "finché non è aperta si scrive dove si era");
        // Il custode può rispondere con il percorso senza collegamenti.
        f.evento(Evento::Aperta { info: info_nuova(9, &progetto.canonicalize().unwrap()) });
        cx.notify();
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!((f.attivo, f.primo_piano.contiene(1), f.attivo_visibile), (Some(9), false, true)));
    cx.simulate_input("ciao");
    let inviati: Vec<_> = rx.try_iter().filter_map(|r| if let Richiesta::Tasti { id, .. } = r { Some(id) } else { None }).collect();
    assert!(!inviati.is_empty() && inviati.iter().all(|id| *id == 9), "{inviati:?}");
}

#[gpui::test]
fn la_sessione_ripresa_dallo_standby_diventa_attiva(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, _| {
        f.attiva(1);
        f.chiedi_apertura(Richiesta::Riprendi { id: 7 });
        f.evento(Evento::Aperta { info: info_nuova(8, d.path()) });
        assert_eq!(f.attivo, Some(1), "la 8 non l'ha chiesta nessuno da qui");
        f.evento(Evento::Aperta { info: info_nuova(7, d.path()) });
        assert_eq!(f.attivo, Some(7));
    });
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::Riprendi { id: 7 })));
}

/// Chi sta scrivendo non deve ritrovarsi altrove per una scelta che non ha fatto.
#[gpui::test]
fn le_sessioni_aperte_da_altri_o_superate_da_un_clic_non_prendono_la_tastiera(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, _| {
        f.attiva(1);
        f.evento(Evento::Aperta { info: info_nuova(9, d.path()) });
        assert_eq!(f.attivo, Some(1), "aperta dal coordinatore");
        f.chiedi_apertura(Richiesta::Apri { cartella: d.path().join("altro") });
        f.evento(Evento::Aperta { info: info_nuova(10, d.path()) });
        assert_eq!(f.attivo, Some(1), "un'altra cartella");
        f.chiedi_apertura(Richiesta::Apri { cartella: d.path().into() });
    });
    cx.run_until_parked();
    let r = vista.update(cx, |f, _| f.rett[&2]);
    cx.simulate_click(point(px(r.x + 60.), px(r.y + 40.)), Default::default());
    cx.run_until_parked();
    vista.update(cx, |f, _| {
        assert_eq!(f.attivo, Some(2));
        f.evento(Evento::Aperta { info: info_nuova(11, d.path()) });
        assert_eq!(f.attivo, Some(2), "dopo la richiesta l'utente ha scelto un'altra sessione");
    });
}

fn chiede(f: &mut Finestra, richiesta: u64, id: u64, tipo: TipoRichiesta) {
    // Comparsa da un po': subito dopo i clic si ignorano.
    let prima = Instant::now() - Duration::from_secs(2);
    f.richieste.evento(&Evento::RichiestaAperta { info: protocollo::InfoRichiesta { richiesta, id, aperta_da_s: 0, nel_terminale: true, tipo } }, prima);
}

fn permesso(dettaglio: &str, completo: bool) -> TipoRichiesta {
    TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: dettaglio.into(), completo }
}

fn quesito(testo: &str) -> TipoRichiesta {
    let opzioni = vec!["Sì".into(), "No".into()];
    TipoRichiesta::Domanda { domande: vec![protocollo::DomandaClaude { testo: testo.into(), intestazione: String::new(), opzioni, multipla: false }] }
}

/// I permessi li chiede l'agente nel suo terminale: Jarvis CCode lo segnala, ma non ci mette sopra
/// un riquadro né pulsanti, in primo o in secondo piano.
#[gpui::test]
fn un_permesso_si_segnala_ma_si_da_solo_nel_terminale(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    for attiva in [1, 2] {
        vista.update(cx, |f, cx| {
            f.attiva(attiva);
            chiede(f, 5, 2, permesso("cargo test", true));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("scelta-2").is_none(), "attiva {attiva}");
        assert_eq!(cx.debug_bounds("attesa-2").is_some(), attiva == 1, "si segnala se non è davanti");
        clic(cx, "barra-richiesta-2");
        assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::RispondiPermesso { .. })), "attiva {attiva}");
    }
}

#[gpui::test]
fn la_scelta_di_una_sessione_in_secondo_piano_si_vede_al_centro_e_si_risponde(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        chiede(f, 5, 2, quesito("Uno?"));
        cx.notify();
    });
    cx.run_until_parked();
    let r = vista.update(cx, |f, _| f.rett[&2]);
    let riquadro = cx.debug_bounds("scelta-2").expect("manca il riquadro");
    let (centro, c) = (riquadro.center(), point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)));
    assert!((centro.x - c.x).abs() < px(3.) && (centro.y - c.y).abs() < px(14.), "{centro:?} e {c:?}");
    assert!(cx.debug_bounds("scelta-1").is_none() && cx.debug_bounds("barra-richiesta-2").is_none());
    aspetta_riquadro(&vista, cx);
    clic(cx, "scelta-2-0");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::RispondiDomanda { richiesta: 5, .. })));
    assert!(cx.debug_bounds("scelta-2").is_none());
    vista.update(cx, |f, _| assert_eq!(f.attivo, Some(1), "rispondere non sposta la tastiera"));

    // Un clic sul riquadro, fuori dai pulsanti, porta alla sessione: la domanda passa nella chat.
    vista.update(cx, |f, cx| {
        chiede(f, 6, 2, quesito("Due?"));
        cx.notify();
    });
    cx.run_until_parked();
    let p = cx.debug_bounds("scelta-2").unwrap().origin + point(px(6.), px(6.));
    cx.simulate_click(p, Default::default());
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.attivo, Some(2)));
    assert!(cx.debug_bounds("scelta-2").is_none() && cx.debug_bounds("barra-richiesta-2").is_none());
    let mandate: Vec<_> = rx.try_iter().collect();
    assert!(mandate.contains(&Richiesta::Lascia { richiesta: 6 }), "l'agente deve mostrarla nel suo terminale");
    assert!(!mandate.iter().any(|r| matches!(r, Richiesta::RispondiDomanda { .. })));
}

/// Sulla sessione che si ha davanti la domanda va subito nella chat. Resta nel riquadro, mai solo
/// nella barra, se l'utente non c'è (può rispondere dal telefono) o se il terminale non la mostra.
#[gpui::test]
fn la_domanda_della_sessione_attiva_si_vede_subito(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let lasciate = || rx.try_iter().filter_map(|r| if let Richiesta::Lascia { richiesta } = r { Some(richiesta) } else { None }).collect::<Vec<_>>();
    let arriva = |cx: &mut VisualTestContext, n: u64, via: bool, nel_terminale: bool| {
        vista.update(cx, |f, cx| {
            f.attiva(1);
            if via {
                f.in_chat.allontanato();
            }
            let info = protocollo::InfoRichiesta { richiesta: n, id: 1, aperta_da_s: 0, nel_terminale, tipo: quesito("Quale?") };
            f.richieste.evento(&Evento::RichiestaAperta { info }, Instant::now());
            cx.notify();
        });
        cx.run_until_parked();
    };
    arriva(cx, 5, false, true);
    assert_eq!(lasciate(), [5]);
    assert!(cx.debug_bounds("scelta-1").is_none() && cx.debug_bounds("barra-richiesta-1").is_none());

    arriva(cx, 6, true, true);
    assert!(lasciate().is_empty(), "non c'è nessuno davanti");
    let p = cx.debug_bounds("scelta-1").expect("si deve vedere anche sulla sessione attiva").origin + point(px(6.), px(6.));
    cx.simulate_mouse_move(p, None, Default::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_some() && lasciate().is_empty(), "il mouse va verso la risposta");
    cx.simulate_click(p, Default::default());
    cx.run_until_parked();
    assert_eq!(lasciate(), [6]);
    assert!(cx.debug_bounds("scelta-1").is_none());

    // Rimasta da un riavvio: lasciandola si perderebbe.
    arriva(cx, 7, false, false);
    let p = cx.debug_bounds("scelta-1").unwrap().origin + point(px(6.), px(6.));
    cx.simulate_click(p, Default::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_some() && lasciate().is_empty());
}

/// Con un altro programma davanti la domanda resta nel riquadro; tornando passa nella chat, dopo
/// il tempo di un clic già diretto a una risposta.
#[gpui::test]
fn la_domanda_va_nella_chat_quando_si_torna_alla_finestra(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let lasciata = || rx.try_iter().any(|r| r == Richiesta::Lascia { richiesta: 5 });
    vista.update(cx, |f, _| f.attiva(1));
    cx.deactivate_window();
    vista.update(cx, |f, cx| {
        chiede(f, 5, 1, quesito("Quale?"));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_some() && !lasciata());
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_some() && !lasciata());
    std::thread::sleep(Duration::from_millis(450));
    vista.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("scelta-1").is_none() && lasciata());
}

/// Con un pannello sopra la chat non si vede: la domanda ci va quando il pannello si chiude.
#[gpui::test]
fn la_domanda_non_va_nella_chat_coperta(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        f.nuovo = Some(Default::default());
        chiede(f, 5, 1, quesito("Quale?"));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Lascia { .. })));
    vista.update(cx, |f, cx| {
        f.nuovo = None;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(rx.try_iter().any(|r| r == Richiesta::Lascia { richiesta: 5 }));
}

/// Una domanda scritta nel testo («Procedo?») conta come le altre: in elenco, in giallo, finché
/// l'utente risponde o la toglie.
#[gpui::test]
fn chi_chiede_nel_testo_sta_fra_le_cose_in_sospeso(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        f.tessera_mut(2).unwrap().info.sintesi = protocollo::Sintesi::AspettaPrompt;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("attesa-2").is_none(), "ha finito e non chiede niente");
    let chiede_nel_testo = |cx: &mut gpui::VisualTestContext, id: u64, testo: &str| {
        let scheda = protocollo::Scheda { aspetta: testo.into(), ..Default::default() };
        vista.update(cx, |f, cx| {
            f.evento(Evento::Scheda { id, scheda });
            cx.notify();
        });
        cx.run_until_parked();
    };
    chiede_nel_testo(cx, 2, "Pubblico la versione?");
    assert!(cx.debug_bounds("attesa-2").is_some());
    vista.update(cx, |f, _| {
        let s = f.tessera(2).unwrap().info.sintesi;
        assert_eq!(crate::mosaico_vista::colore(f.sintesi_vista(2, s)), crate::mosaico_vista::ATTESA);
        assert_eq!(f.decisioni_nel_testo().collect::<Vec<_>>(), [(2, "Pubblico la versione?".to_string())]);
    });
    // Resta anche quando la sessione è quella davanti: finché non si risponde è in sospeso.
    clic(cx, "attesa-2");
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.attivo, Some(2)));
    assert!(cx.debug_bounds("attesa-2").is_some());
    chiede_nel_testo(cx, 2, "");
    assert!(cx.debug_bounds("attesa-2").is_none(), "risposto: sparisce");
    chiede_nel_testo(cx, 2, "Procedo?");
    clic(cx, "ignora-attesa-2");
    cx.run_until_parked();
    assert!(cx.debug_bounds("attesa-2").is_none());
    assert!(rx.try_iter().any(|r| r == Richiesta::IgnoraAttesa { id: 2 }));
}

/// La domanda del coordinatore si legge nel suo terminale: niente elenco «Da fare» sopra.
#[gpui::test]
fn la_domanda_del_coordinatore_si_apre_nel_suo_terminale(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        chiede(f, 5, 3, quesito("Quale?"));
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "attesa-3");
    vista.update(cx, |f, _| assert!(f.attivo == Some(3) && !f.da_fare_aperto));
    assert!(rx.try_iter().any(|r| r == Richiesta::Lascia { richiesta: 5 }));
}

/// Con più collegamenti il nome resta intero: nella tessera stretta di loro si vede il numero.
#[gpui::test]
fn il_nome_viene_prima_dei_collegamenti(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _rx) = banco(cx, d.path().join("impostazioni.json"));
    let nome = "gestionale-presenze";
    vista.update(cx, |f, _| {
        f.attiva(1);
        f.tessere.iter_mut().find(|t| t.info.id == 2).unwrap().info.nome = nome.into();
        for (n, altro) in [(4, 1), (5, 3)] {
            let info = protocollo::InfoDiscussione {
                discussione: n, da: 2, a: altro, progetto: "un-altro-progetto".into(), argomento: "come va?".into(), confermata: true, attesa: None,
            };
            f.evento(Evento::Discussione { info });
        }
    });
    for (w, estesi) in [(700., false), (840., false), (2600., true)] {
        cx.simulate_resize(size(px(w), px(750.)));
        cx.run_until_parked();
        let (tessera, lettera) = vista.update(cx, |f, _| {
            let mosaico = f.celle[&2].0;
            (f.rett[&2], mosaico)
        });
        let n = cx.debug_bounds("nome-tessera-2").unwrap();
        assert!(f32::from(n.size.width) >= nome.len() as f32 * lettera.min(6.6), "{w}: {n:?} in {tessera:?}");
        let c = cx.debug_bounds("collegamenti-2");
        assert_eq!(c.is_none(), estesi, "{w}: {tessera:?}");
        if let Some(c) = c {
            assert!(c.left() >= n.right() && f32::from(c.right()) <= tessera.x + tessera.w, "{w}: {c:?} in {tessera:?}");
        }
    }
}

/// Come se il riquadro fosse in vista da un po'.
fn aspetta_riquadro(vista: &Entity<Finestra>, cx: &mut VisualTestContext) {
    vista.update(cx, |f, _| f.scelte_comparse.values_mut().for_each(|(_, da)| *da -= Duration::from_secs(1)));
}

/// Un clic partito prima che il riquadro comparisse non deve aprire progetti né discussioni.
#[gpui::test]
fn i_pulsanti_del_riquadro_ignorano_i_clic_appena_compare(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let discussione = protocollo::InfoDiscussione {
        discussione: 4, da: 2, a: 0, progetto: "altro".into(), argomento: "come va?".into(), confermata: false, attesa: None,
    };
    for apertura in [true, false] {
        vista.update(cx, |f, cx| {
            f.attiva(1);
            if apertura {
                f.domande.push((3, 2, "altro".into(), String::new()));
            } else {
                f.evento(Evento::Discussione { info: discussione.clone() });
            }
            cx.notify();
        });
        cx.run_until_parked();
        let si = |r: Richiesta| matches!(r, Richiesta::Rispondi { domanda: 3, si: true } | Richiesta::ConfermaDiscussione { discussione: 4, si: true });
        clic(cx, "scelta-2-0");
        assert!(!rx.try_iter().any(si), "apertura {apertura}: il clic è arrivato troppo presto");
        aspetta_riquadro(&vista, cx);
        clic(cx, "scelta-2-0");
        assert!(rx.try_iter().any(si), "apertura {apertura}");
    }
}

/// Se cambiano misure o pulsanti, sotto il puntatore può esserci un'altra risposta.
#[gpui::test]
fn la_pausa_sui_clic_riparte_se_il_riquadro_cambia(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        chiede(f, 5, 2, quesito("Uno?"));
        cx.notify();
    });
    cx.run_until_parked();
    let risponde = |r: Richiesta| matches!(r, Richiesta::RispondiDomanda { richiesta: 5, .. });
    // La tessera comincia nello stesso punto, ma è più grande: i pulsanti al centro si spostano.
    aspetta_riquadro(&vista, cx);
    let prima = vista.update(cx, |f, _| f.rett[&2]);
    // Si allarga se occupa tutta la larghezza, si allunga se sta di fianco all'attiva.
    let nuova = if prima.x < 100. { size(px(1480.), px(900.)) } else { size(px(1400.), px(980.)) };
    cx.simulate_resize(nuova);
    cx.run_until_parked();
    let dopo = vista.update(cx, |f, _| f.rett[&2]);
    assert!((prima.x, prima.y) == (dopo.x, dopo.y) && prima != dopo, "{prima:?} {dopo:?}");
    clic(cx, "scelta-2-0");
    assert!(!rx.try_iter().any(risponde));
    aspetta_riquadro(&vista, cx);
    clic(cx, "scelta-2-0");
    assert!(rx.try_iter().any(risponde));
}

fn deploy(n: u64, dal_coordinatore: bool, terminale: Option<u64>) -> Evento {
    let (comando, motivo) = ("./rilascia.sh 0.5.22".into(), "lo hai chiesto tu".into());
    Evento::Deploy { info: protocollo::InfoDeploy { deploy: n, id: 2, comando, cartella: "/p/jarvis".into(), motivo, dal_coordinatore, primo: true, terminale } }
}

#[gpui::test]
fn un_deploy_si_autorizza_dal_riquadro_o_dalla_barra(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let arriva = |cx: &mut VisualTestContext, attiva: u64, e: Evento| {
        vista.update(cx, |f, cx| {
            f.attiva(attiva);
            f.evento(e);
            cx.notify();
        });
        cx.run_until_parked();
    };
    let risposta = || rx.try_iter().find_map(|r| if let Richiesta::RispondiDeploy { deploy, si } = r { Some((deploy, si)) } else { None });
    // Finché decide il coordinatore non c'è niente da premere.
    arriva(cx, 1, deploy(1, true, None));
    assert!(cx.debug_bounds("scelta-2").is_none() && cx.debug_bounds("barra-deploy-2").is_some() && cx.debug_bounds("deploy-true-2").is_none());
    // Il coordinatore ha passato la scelta all'utente.
    arriva(cx, 1, deploy(1, false, None));
    assert!(cx.debug_bounds("barra-deploy-2").is_none(), "non si ripete nella barra");
    clic(cx, "scelta-2-0");
    assert_eq!(risposta(), None, "troppo presto");
    aspetta_riquadro(&vista, cx);
    clic(cx, "scelta-2-0");
    assert_eq!(risposta(), Some((1, true)));
    // Sulla sessione attiva sta nella barra, con la stessa pausa.
    arriva(cx, 2, deploy(1, false, None));
    assert!(cx.debug_bounds("scelta-2").is_none());
    vista.update(cx, |f, _| f.deploy.get_mut(&1).unwrap().1 = Instant::now());
    clic(cx, "deploy-true-2");
    assert_eq!(risposta(), None, "troppo presto");
    vista.update(cx, |f, _| f.deploy.get_mut(&1).unwrap().1 -= Duration::from_secs(1));
    clic(cx, "deploy-false-2");
    assert_eq!(risposta(), Some((1, false)));
}

#[gpui::test]
fn il_terminale_di_un_deploy_non_copre_il_mosaico_e_si_apre_dalla_barra(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        f.evento(deploy(1, false, Some(9)));
        let info = Info { libera: true, coordinatore: false, id: 9, ..f.tessera(1).unwrap().info.clone() };
        f.evento(Evento::Aperta { info });
        cx.notify();
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert!(f.sopra.is_none() && f.attivo == Some(1) && f.quanti_terminali() == 1));
    clic(cx, "barra-deploy-2");
    vista.update(cx, |f, _| assert!(f.sopra.is_none() && f.terminale_attivo().is_some_and(|t| t.info.id == 9)));
}

#[gpui::test]
fn dal_riquadro_si_sceglie_fra_le_opzioni_e_non_si_consente_cio_che_non_si_legge(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.simulate_resize(size(px(1400.), px(900.)));
    let opzioni: Vec<String> = vec!["PostgreSQL".into(), "SQLite".into()];
    let domanda = protocollo::DomandaClaude { testo: "Quale database?".into(), intestazione: "Database".into(), opzioni, multipla: false };
    vista.update(cx, |f, cx| {
        f.attiva(1);
        chiede(f, 7, 2, TipoRichiesta::Domanda { domande: vec![domanda] });
        cx.notify();
    });
    cx.run_until_parked();
    aspetta_riquadro(&vista, cx);
    clic(cx, "scelta-2-1");
    let risposte: Vec<_> = rx.try_iter().filter_map(|r| if let Richiesta::RispondiDomanda { richiesta: 7, risposte } = r { Some(risposte) } else { None }).collect();
    assert_eq!(risposte, [vec!["SQLite".to_string()]]);
}

/// Si vede a colpo d'occhio chi lavora, e l'animazione gira solo finché serve.
#[gpui::test]
fn chi_lavora_ha_la_stellina_e_l_animazione_si_ferma_con_lui(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    let stato = |cx: &mut VisualTestContext, s: protocollo::Sintesi, ridotto: bool| {
        vista.update(cx, |f, cx| {
            f.imp.riduci_movimento = ridotto;
            f.tessera_mut(2).unwrap().info.sintesi = s;
            cx.notify();
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
    };
    use protocollo::Sintesi::{AspettaPrompt, InProduzione};
    stato(cx, AspettaPrompt, false);
    assert!(cx.debug_bounds("lavora-1").is_none() && cx.debug_bounds("lavora-2").is_none());
    vista.update(cx, |f, _| assert!(!f.retro_sveglia, "nessuno lavora: niente risvegli"));
    stato(cx, InProduzione, false);
    // Il posto della stellina nella barra: la tessera intanto può essere in movimento.
    let posto = |cx: &mut VisualTestContext| {
        let b = cx.debug_bounds("lavora-2").expect("manca la stellina");
        let x = vista.update(cx, |f, _| f.visto[&2].x);
        ((f32::from(b.origin.x) - x).round(), b.size.width)
    };
    let fissa = posto(cx);
    assert!(cx.debug_bounds("lavora-1").is_none());
    vista.update(cx, |f, _| assert!(f.retro_sveglia));
    cx.executor().advance_clock(Duration::from_millis(lavoro::PASSO_MS as u64));
    cx.run_until_parked();
    assert_eq!(posto(cx), fissa, "il nome accanto non deve ballare");
    // Con il movimento ridotto resta il segno, senza risvegli.
    stato(cx, InProduzione, true);
    assert!(cx.debug_bounds("lavora-2").is_some());
    vista.update(cx, |f, _| assert!(!f.retro_sveglia));
    // Chi aspetta una risposta non sta lavorando.
    vista.update(cx, |f, cx| {
        chiede(f, 1, 2, permesso("ls", true));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("lavora-2").is_none());
}

#[gpui::test]
fn il_confine_fra_le_zone_si_sposta_a_scatti_e_si_azzera(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx) = banco_zone(cx, file.clone());
    let prima = posti(&vista, cx);
    let uguali = |p: &std::collections::BTreeMap<u64, Rett>| {
        for zona in [&[4, 5][..], &[2, 6, 7]] {
            let min = zona.iter().map(|id| p[id].h).fold(f32::INFINITY, f32::min);
            for id in zona {
                let celle = p[id].h / min;
                assert!((p[id].w - p[&zona[0]].w).abs() < 0.1 && (celle - celle.round()).abs() < 0.01, "{p:?}");
            }
        }
    };
    uguali(&prima);
    let affiancate = prima[&2].x > prima[&4].x + 1. && prima[&6].x > prima[&4].x + 1.;
    let di = |n: f32| if affiancate { (n, 0.) } else { (0., n) };
    for menu in [false, true] {
        trascina(cx, "presa-zone", 1., 1.);
        assert_eq!(Impostazioni::carica(&file).confine, None, "un clic non cambia niente");
        trascina(cx, "presa-zone", di(70.).0, di(70.).1);
        let (verso, quota) = Impostazioni::carica(&file).confine.expect("si ricorda");
        assert!(verso == affiancate && (quota * zone::PARTI - (quota * zone::PARTI).round()).abs() < 0.001, "{quota}");
        let dopo = posti(&vista, cx);
        uguali(&dopo);
        assert!(dopo[&1] == prima[&1] && dopo[&4].w * dopo[&4].h > prima[&4].w * prima[&4].h, "{dopo:?}");
        if menu {
            clic(cx, "coord-menu");
            clic(cx, "coord-azzera");
        } else {
            let p = cx.debug_bounds("presa-zone").unwrap().center();
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: 2, ..Default::default() });
            cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
            cx.run_until_parked();
        }
        assert!(Impostazioni::carica(&file).confine.is_none());
        assert_eq!(posti(&vista, cx), prima);
    }
}

#[gpui::test]
fn lo_zoom_conserva_sei_righe(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let imp = Impostazioni { automatica: false, fissa: 12., ..Default::default() };
    imp.salva(&file).unwrap();
    let (vista, cx, _) = banco(cx, file.clone());
    cx.simulate_resize(size(px(416.), px(537.)));
    cx.run_until_parked();
    cx.simulate_click(point(px(120.), px(110.)), Default::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(550));
    cx.run_until_parked();
    for fissa in [12., 16.] {
        vista.update(cx, |f, cx| {
            assert_eq!(f.attivo, Some(1));
            f.imp.fissa = fissa;
            cx.notify();
        });
        cx.run_until_parked();
        vista.update(cx, |f, _| {
            for id in [1, 2] {
                let (cols, righe) = f.tessera(id).unwrap().inviate;
                assert!(cols >= 30 && righe >= 6, "tessera {id} a {fissa} pt: {cols}×{righe}");
            }
        });
    }
}

#[gpui::test]
fn la_tessera_attiva_al_minimo_mantiene_il_testo_anche_con_consiglio_e_retro(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file);
    cx.simulate_resize(size(px(300.), px(537.)));
    for (attiva, consiglio, retro) in [(true, false, false), (false, true, false), (false, false, true), (true, true, true)] {
        vista.update(cx, |f, cx| {
            f.attiva(if attiva { 2 } else { 1 });
            f.schede.entry(2).or_default().consiglio = if consiglio { "Un consiglio".into() } else { String::new() };
            f.imp.retro = if retro { retro::Modo::Tutte } else { retro::Modo::Spento };
            cx.notify();
        });
        cx.run_until_parked();
        vista.update(cx, |f, _| {
            let (cols, righe) = f.tessera(2).unwrap().inviate;
            assert!(cols >= 30 && righe >= 6, "attiva {attiva}, consiglio {consiglio}, retrò {retro}: {cols}×{righe}");
        });
    }
}

#[gpui::test]
fn durante_il_gesto_un_cambio_di_stato_non_sposta_il_bordo(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let p = cx.debug_bounds("presa-zone").unwrap().center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_mouse_down(p, MouseButton::Left, Default::default());
    let fine = p + point(px(70.), px(70.));
    cx.simulate_mouse_move(fine, MouseButton::Left, Default::default());
    cx.run_until_parked();
    let durante = posti(&vista, cx);
    stato(&vista, cx, 2, protocollo::Sintesi::AspettaTe);
    passa(&vista, cx, vicinanza::PRESTO);
    assert_eq!(posti(&vista, cx), durante);
    cx.simulate_mouse_up(fine, MouseButton::Left, Default::default());
    passa(&vista, cx, vicinanza::PRESTO);
    assert_eq!(posti(&vista, cx), durante, "il mouse è ancora sopra una tessera");
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Default::default());
    cx.run_until_parked();
    assert_ne!(posti(&vista, cx), durante);
}

/// Fa passare il tempo per le zone del mosaico e ridisegna.
fn passa(vista: &Entity<Finestra>, cx: &mut VisualTestContext, di: Duration) {
    vista.update(cx, |f, cx| {
        f.vicinanza.invecchia(di);
        cx.notify();
    });
    cx.run_until_parked();
}

/// Sei sessioni nel mosaico, scelta la 1: lavorano la 4 e la 5.
fn banco_zone(cx: &mut TestAppContext, file: PathBuf) -> (Entity<Finestra>, &mut VisualTestContext) {
    let (vista, cx, _) = banco(cx, file);
    cx.simulate_resize(size(px(1600.), px(1000.)));
    vista.update(cx, |f, cx| {
        for id in 4..=7 {
            let mut info = Info { coordinatore: false, id, ..f.tessera(1).unwrap().info.clone() };
            info.sintesi = if id < 6 { protocollo::Sintesi::InProduzione } else { protocollo::Sintesi::AspettaPrompt };
            f.evento(Evento::Aperta { info });
        }
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    (vista, cx)
}

/// Scegliendo una sessione la si vede partire dal suo posto e arrivare, dovunque stia il coordinatore.
#[gpui::test]
fn la_scelta_vola_al_suo_posto_con_ogni_posizione_del_coordinatore(cx: &mut TestAppContext) {
    use impostazioni::Preset::*;
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let fai = |cx: &mut VisualTestContext, f: &dyn Fn(&mut Finestra)| {
        vista.update(cx, |v, cx| {
            f(v);
            cx.notify();
        });
        cx.run_until_parked();
    };
    let passa = |cx: &mut VisualTestContext, ms: u64| fai(cx, &|f| f.corsa.values_mut().for_each(|c| c.2 -= Duration::from_millis(ms)));
    let dov_e = |cx: &mut VisualTestContext, id: u64| vista.update(cx, |f, _| (f.visto[&id], f.rett[&id]));
    let strada = |da: Rett, a: Rett, ora: Rett| ((ora.x - da.x) + (ora.y - da.y)) / ((a.x - da.x) + (a.y - da.y));
    for p in [Fascia, Sinistra, Destra, Riquadro, RiquadroSinistra, Separata] {
        fai(cx, &|f| {
            f.imp.riduci_movimento = false;
            f.imp.coordinatore.preset = p;
            f.attiva(1);
        });
        passa(cx, 1000);
        let (da, _) = dov_e(cx, 6);
        fai(cx, &|f| f.attiva(6));
        let (ora, a) = dov_e(cx, 6);
        assert!(da != a && ora != a && strada(da, a, ora) < 0.5, "{p:?}: salta subito a destinazione");
        passa(cx, 60);
        let (meta, _) = dov_e(cx, 6);
        assert!(meta != da && meta != a, "{p:?}: {da:?} {meta:?} {a:?}");
        // Se si cambia idea a metà, riparte da dov'è: nessun salto.
        fai(cx, &|f| f.attiva(4));
        let (ora, _) = dov_e(cx, 6);
        assert!((ora.x - meta.x).abs() + (ora.y - meta.y).abs() < 0.5 * ((a.x - da.x).abs() + (a.y - da.y).abs()), "{p:?}: {meta:?} {ora:?}");
        passa(cx, 1000);
        for id in [1, 4, 6] {
            let (ora, a) = dov_e(cx, id);
            assert_eq!(ora, a, "{p:?}: arriva");
        }
        // Anche dalla striscia, quando un'altra è ingrandita.
        fai(cx, &|f| f.primo_piano.alterna(4));
        passa(cx, 1000);
        fai(cx, &|f| {
            f.attiva(6);
            f.primo_piano.alterna(6);
        });
        let (ora, a) = dov_e(cx, 6);
        assert!(ora != a && ora.h > 60., "{p:?}: {ora:?}");
        passa(cx, 1000);
        fai(cx, &|f| f.primo_piano.alterna(6));
        passa(cx, 1000);
    }
    // Con «Riduci il movimento» è già al suo posto.
    fai(cx, &|f| {
        f.imp.riduci_movimento = true;
        f.attiva(1);
    });
    let (ora, a) = dov_e(cx, 1);
    assert_eq!(ora, a);
}

fn posti(vista: &Entity<Finestra>, cx: &mut VisualTestContext) -> std::collections::BTreeMap<u64, Rett> {
    vista.update(cx, |f, _| [1, 2, 4, 5, 6, 7].map(|id| (id, f.rett[&id])).into())
}

fn stato(vista: &Entity<Finestra>, cx: &mut VisualTestContext, id: u64, s: protocollo::Sintesi) {
    vista.update(cx, |f, cx| {
        f.tessera_mut(id).unwrap().info.sintesi = s;
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn chi_lavora_sta_accanto_alla_scelta_ed_e_piu_grande(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let p = posti(&vista, cx);
    let area = |r: Rett| r.w * r.h;
    let bordo = p[&1].x + p[&1].w;
    for attiva in [4, 5] {
        assert!((p[&attiva].x - bordo).abs() < 0.1, "{attiva} non tocca la scelta: {p:?}");
        for ferma in [2, 6, 7] {
            assert!(area(p[&attiva]) > 1.2 * area(p[&ferma]), "{p:?}");
        }
    }
    // Un botta e risposta non sposta niente.
    use protocollo::Sintesi::{AspettaPrompt, AspettaTe, InProduzione};
    for s in [AspettaPrompt, InProduzione, AspettaTe] {
        stato(&vista, cx, 4, s);
        passa(&vista, cx, Duration::from_secs(5));
        assert_eq!(posti(&vista, cx), p);
    }
    // Se resta ferma si riduce ma le resta accanto; la scelta non si muove mai.
    stato(&vista, cx, 4, AspettaPrompt);
    passa(&vista, cx, vicinanza::TARDI);
    let dopo = posti(&vista, cx);
    assert_eq!(dopo[&1], p[&1]);
    assert!(area(dopo[&4]) < area(p[&4]) && area(dopo[&5]) > 1.2 * area(dopo[&4]), "{dopo:?}");
    assert!((dopo[&4].x - bordo).abs() < 0.1, "dall'altro lato: {dopo:?}");
    // Solo quando non è più recente lascia il posto.
    passa(&vista, cx, vicinanza::RECENTE);
    let tardi = posti(&vista, cx);
    assert!(area(tardi[&4]) < area(dopo[&4]) && tardi[&1] == p[&1], "{tardi:?}");
}

/// Scegliendone una lontana, quella appena lasciata resta accanto invece di finire al suo posto.
#[gpui::test]
fn quella_appena_lasciata_non_finisce_dall_altro_lato(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let lontana = |p: &std::collections::BTreeMap<u64, Rett>| {
        let bordo = p.values().map(|r| r.x).fold(0., f32::max).max(p[&1].x + p[&1].w);
        [2, 6, 7].into_iter().find(|id| (p[id].x - bordo).abs() < 0.1 || p[id].y > p[&4].y.max(p[&5].y)).unwrap()
    };
    let p = posti(&vista, cx);
    let bordo = p[&1].x + p[&1].w;
    let nuova = lontana(&p);
    premi(cx, p[&nuova], 60., 1);
    let dopo = posti(&vista, cx);
    assert_eq!(dopo[&nuova], p[&1]);
    assert!((dopo[&1].x - bordo).abs() < 0.1, "la 1 è finita lontano: {dopo:?}");
    let lontane: Vec<_> = [2, 6, 7].into_iter().filter(|id| *id != nuova).collect();
    assert!(lontane.iter().all(|id| dopo[&1].w * dopo[&1].h > dopo[id].w * dopo[id].h), "{dopo:?}");
}

#[gpui::test]
fn col_mouse_sopra_una_tessera_il_mosaico_sta_fermo(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let p = posti(&vista, cx);
    let centro = |r: Rett| point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    let muovi = |cx: &mut VisualTestContext, dove: gpui::Point<Pixels>| {
        cx.simulate_mouse_move(dove, None, Default::default());
        cx.run_until_parked();
    };
    muovi(cx, centro(p[&6]));
    stato(&vista, cx, 7, protocollo::Sintesi::InProduzione);
    passa(&vista, cx, Duration::from_secs(30));
    assert_eq!(posti(&vista, cx), p, "niente si muove sotto il mouse");
    muovi(cx, centro(p[&2]));
    assert_eq!(posti(&vista, cx), p, "neanche passando a un'altra tessera");
    // Sulla scelta, che non si muove mai, il mosaico è libero di aggiornarsi.
    muovi(cx, centro(p[&1]));
    let dopo = posti(&vista, cx);
    assert!(dopo[&7].w * dopo[&7].h > dopo[&6].w * dopo[&6].h && dopo[&1] == p[&1], "{dopo:?}");
    // Un mouse dimenticato non blocca per sempre.
    muovi(cx, centro(dopo[&6]));
    stato(&vista, cx, 2, protocollo::Sintesi::InProduzione);
    passa(&vista, cx, Duration::from_secs(30));
    assert_eq!(posti(&vista, cx), dopo);
    vista.update(cx, |f, _| f.puntatore.as_mut().unwrap().1 -= vicinanza::MOUSE_FERMO);
    passa(&vista, cx, Duration::ZERO);
    assert_ne!(posti(&vista, cx), dopo);
}

#[gpui::test]
fn scegliendo_un_altra_si_scambiano_solo_due_posti(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx) = banco_zone(cx, d.path().join("impostazioni.json"));
    let p = posti(&vista, cx);
    premi(cx, p[&5], 60., 1);
    let dopo = posti(&vista, cx);
    assert_eq!((dopo[&5], dopo[&1]), (p[&1], p[&5]));
    for id in [2, 4, 6, 7] {
        assert_eq!(dopo[&id], p[&id], "la {id} non c'entra");
    }
}

#[gpui::test]
fn il_cambio_di_carattere_lascia_ferma_la_bozza_se_entra_ancora(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    let prima = vista.update(cx, |f, cx| {
        let r = f.rett[&1];
        f.fermo.tasto(1, Some(r), false);
        f.imp.automatica = false;
        f.imp.fissa = 12.;
        cx.notify();
        r
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.rett[&1], prima));
}

#[gpui::test]
fn ridisporre_non_sblocca_la_sessione_in_cui_si_scrive(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_input("bozza");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::Ferma { id: 1, ferma: true })));
    trascina(cx, "presa-coord", 0., -50.);
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Ferma { id: 1, ferma: false })));
    assert!(cx.debug_bounds("presa-attiva").is_none());
    cx.simulate_keystrokes("enter");
    assert!(rx.try_iter().any(|r| matches!(r, Richiesta::Ferma { id: 1, ferma: false })));
}

#[gpui::test]
fn il_primo_incremento_parte_dalla_minima_visibile(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.imp.coordinatore.carattere = Some(8.);
        f.imp.minima = 12.;
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "coord-piu");
    vista.update(cx, |f, _| assert_eq!(f.imp.coordinatore.carattere, Some(13.)));
}

fn separata(cx: &mut VisualTestContext) -> VisualTestContext {
    let principale = cx.update(|w, _| w.window_handle());
    let finestre = cx.windows();
    assert_eq!(finestre.len(), 2);
    VisualTestContext::from_window(finestre.into_iter().find(|h| *h != principale).unwrap(), cx)
}

#[gpui::test]
fn finestra_separata_condivide_il_terminale_e_rientra_alla_chiusura(cx: &mut TestAppContext) {
    use impostazioni::Preset;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, rx) = banco(cx, file.clone());
    clic(cx, "coord-menu");
    clic(cx, "coord-sinistra");
    clic(cx, "coord-menu");
    clic(cx, "coord-separata");
    let mut s = separata(cx);
    assert!(cx.debug_bounds("terminale-coord").is_none());
    assert!(s.debug_bounds("terminale-coord").is_some());
    let c = Impostazioni::carica(&file).coordinatore;
    assert_eq!((c.preset, c.precedente), (Preset::Separata, Preset::Sinistra));
    s.simulate_resize(size(px(536.), px(403.)));
    s.run_until_parked();
    assert_eq!(s.debug_bounds("terminale-coord").unwrap().size, size(px(536.), px(365.)));
    clic(&mut s, "coord-menu");
    clic(&mut s, "coord-sopra");
    let c = Impostazioni::carica(&file).coordinatore;
    assert!(c.in_primo_piano);
    assert_eq!(c.separata, Some((536., 403.)));
    let mut s = separata(cx);
    let meno = if cfg!(target_os = "macos") { "cmd--" } else { "ctrl--" };
    s.simulate_keystrokes(meno);
    assert!(Impostazioni::carica(&file).coordinatore.carattere.is_some());
    s.simulate_input("è");
    s.simulate_keystrokes("enter");
    let tasti: Vec<_> = rx
        .try_iter()
        .filter_map(|r| match r {
            Richiesta::Tasti { id, b64, .. } => Some((id, base64::engine::general_purpose::STANDARD.decode(b64).unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(tasti, [(3, "è".as_bytes().to_vec()), (3, vec![13])]);
    s.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(Impostazioni::carica(&file).coordinatore.preset, Preset::Sinistra);
    assert!(cx.debug_bounds("terminale-coord").is_some());
    vista.update(cx, |f, _| assert_eq!(f.coord.2, Some(3)));
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Chiudi { .. })));
}

#[gpui::test]
fn riapre_la_separata_e_il_rientro_dal_menu_conserva_il_preset_scelto(cx: &mut TestAppContext) {
    use impostazioni::Preset;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    vista.update(cx, |f, cx| {
        f.imp.coordinatore.preset = Preset::Separata;
        f.imp.coordinatore.precedente = Preset::Riquadro;
        f.imp.coordinatore.separata = Some((500., 380.));
        cx.notify();
    });
    cx.run_until_parked();
    let mut s = separata(cx);
    assert_eq!(s.debug_bounds("terminale-coord").unwrap().size, size(px(500.), px(342.)));
    clic(&mut s, "coord-menu");
    clic(&mut s, "coord-destra");
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(Impostazioni::carica(&file).coordinatore.preset, Preset::Destra);
    cx.simulate_resize(size(px(840.), px(300.)));
    cx.run_until_parked();
    clic(cx, "coord-menu");
    clic(cx, "coord-fascia");
    clic(cx, "coord-menu");
    clic(cx, "coord-destra");
    assert_eq!(Impostazioni::carica(&file).coordinatore.preset, Preset::Destra);
}

#[gpui::test]
fn la_tastiera_della_separata_restera_al_coordinatore_anche_con_ricerca_aperta(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    clic(cx, "coord-menu");
    clic(cx, "coord-separata");
    let mut s = separata(cx);
    vista.update(cx, |f, cx| {
        f.attiva(2);
        f.apri_ricerca(cx);
    });
    cx.run_until_parked();
    s.simulate_input("à");
    s.simulate_keystrokes("enter");
    let destinatari: Vec<_> = rx
        .try_iter()
        .filter_map(|r| match r {
            Richiesta::Tasti { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(destinatari, [3, 3]);
    s.dispatch_action(ChiudiSessione);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    vista.update(cx, |f, _| assert!(f.ricerca.is_some()));
}

#[gpui::test]
fn il_menu_non_scrive_nella_sessione_attiva(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "coord-menu");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("è");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Tasti { .. })));
}

#[gpui::test]
fn con_caratteri_grandi_chiede_solo_le_righe_interamente_visibili(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.imp.coordinatore.carattere = Some(28.);
        cx.notify();
    });
    cx.simulate_resize(size(px(700.), px(500.)));
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.tessera(3).unwrap().inviate.1, 1));
}

#[gpui::test]
fn ogni_finestra_mantiene_la_propria_destinazione_dei_tasti(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_input("bozza");
    clic(cx, "coord-menu");
    clic(cx, "coord-separata");
    let mut s = separata(cx);
    s.simulate_click(point(px(80.), px(100.)), Default::default());
    s.simulate_input("testo");
    s.simulate_keystrokes("enter");
    cx.simulate_input("altra parola");
    let messaggi: Vec<_> = rx.try_iter().collect();
    assert!(!messaggi.iter().any(|r| matches!(r, Richiesta::Ferma { id: 1, ferma: false })));
    assert!(matches!(messaggi.iter().rfind(|r| matches!(r, Richiesta::Tasti { .. })), Some(Richiesta::Tasti { id: 1, .. })));
    let piu = if cfg!(target_os = "macos") { "cmd-=" } else { "ctrl-=" };
    cx.simulate_keystrokes(piu);
    vista.update(cx, |f, _| assert!(f.imp.fattore > 1. && f.imp.coordinatore.carattere.is_none()));
}

#[gpui::test]
fn esc_nel_mosaico_non_chiude_il_menu_dell_altra_finestra(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    clic(cx, "coord-menu");
    clic(cx, "coord-separata");
    let mut s = separata(cx);
    vista.update(cx, |f, cx| f.apri_ricerca(cx));
    clic(&mut s, "coord-menu");
    cx.dispatch_action(Chiudi);
    cx.run_until_parked();
    vista.update(cx, |f, _| assert!(f.ricerca.is_none()));
    assert!(s.debug_bounds("coord-azzera").is_some());
}

#[gpui::test]
fn la_misura_della_separata_si_salva_anche_senza_chiuderla(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (_, cx, _) = banco(cx, file.clone());
    clic(cx, "coord-menu");
    clic(cx, "coord-separata");
    let s = separata(cx);
    s.simulate_resize(size(px(412.), px(316.)));
    s.run_until_parked();
    s.simulate_resize(size(px(472.), px(352.)));
    s.run_until_parked();
    s.executor().advance_clock(Duration::from_millis(300));
    s.run_until_parked();
    let c = Impostazioni::carica(&file).coordinatore;
    assert_eq!(c.preset, impostazioni::Preset::Separata);
    assert_eq!(c.separata, Some((472., 352.)));
}

#[gpui::test]
fn dopo_il_riavvio_il_confine_resta_dove_era(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, principale) = banco_zone(cx, file.clone());
    trascina(principale, "presa-zone", 70., 70.);
    let scelte = posti(&vista, principale);
    let (nuova, principale) = banco_zone(cx, file);
    assert_eq!(posti(&nuova, principale), scelte);
}

#[gpui::test]
fn ibernazione_esci_chiede_e_ricorda_solo_se_richiesto(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    std::fs::write(&file, r#"{"configurata":true,"minima":10}"#).unwrap();
    let (vista, cx, rx) = banco(cx, file.clone());
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna").is_some());
    assert!(cx.debug_bounds("background").is_some());
    clic(cx, "annulla-uscita");
    assert!(cx.debug_bounds("iberna").is_none());
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    clic(cx, "ricorda-uscita");
    clic(cx, "iberna");
    assert!(rx.try_iter().any(|r| r == Richiesta::Iberna { subito: false }));
    assert!(cx.debug_bounds("iberna").is_none());
    let imp: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(imp["uscita"], "iberna");
    assert_eq!(imp["minima"], 10.);
    vista.update(cx, |f, cx| {
        f.evento(Evento::Ibernazione { restano: 2 });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("restano-2").is_some());
    clic(cx, "iberna-subito");
    assert!(rx.try_iter().any(|r| r == Richiesta::Iberna { subito: true }));
    vista.update(cx, |f, cx| {
        f.evento(Evento::IbernazioneFallita { messaggio: "disco pieno".into() });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna-subito").is_none());
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna").is_none());
    assert!(rx.try_iter().any(|r| r == Richiesta::Iberna { subito: false }));
}

/// Si chiude tutto solo dopo una conferma; uscendo, il custode si ferma quando sono uscite tutte.
#[gpui::test]
fn chiudi_tutto_chiede_conferma_e_poi_esce(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    let mandate = || rx.try_iter().filter(|r| matches!(r, Richiesta::Chiudi { .. } | Richiesta::Iberna { .. } | Richiesta::RiavviaSessioni)).collect::<Vec<_>>();
    let tutte = [Richiesta::Chiudi { id: 1 }, Richiesta::Chiudi { id: 2 }];
    // Dal menu: il coordinatore resta e Jarvis CCode non esce.
    cx.dispatch_action(crate::ChiudiTutte);
    cx.run_until_parked();
    clic(cx, "annulla-uscita");
    assert!(mandate().is_empty());
    cx.dispatch_action(crate::ChiudiTutte);
    cx.run_until_parked();
    clic(cx, "conferma-chiudi-tutto");
    assert_eq!(mandate(), tutte);
    assert!(cx.debug_bounds("uscita").is_none());
    // Da «Esci»: iberna solo quando non resta niente da riaprire.
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    clic(cx, "chiudi-tutto");
    assert!(mandate().is_empty());
    clic(cx, "conferma-chiudi-tutto");
    assert_eq!(mandate(), tutte);
    for id in [1, 2] {
        assert!(mandate().is_empty());
        vista.update(cx, |f, cx| { f.evento(Evento::Uscita { id }); cx.notify(); });
        cx.run_until_parked();
    }
    assert_eq!(mandate(), [Richiesta::Iberna { subito: false }]);
}

#[gpui::test]
fn riavvia_tutte_dice_quante_ne_restano(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.dispatch_action(crate::RiavviaTutte);
    cx.run_until_parked();
    assert!(rx.try_iter().any(|r| r == Richiesta::RiavviaSessioni));
    for (restano, atteso) in [(2, "2 sessioni"), (1, "una sessione"), (0, "riavviate")] {
        vista.update(cx, |f, _| {
            f.evento(Evento::Riavvio { restano });
            assert!(f.avviso.as_ref().unwrap().0.contains(atteso), "{:?}", f.avviso);
        });
    }
}

#[gpui::test]
fn ibernazione_avviso_per_id_mai_prompt_automatico(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    assert!(cx.debug_bounds("continua-2").is_none());
    vista.update(cx, |f, cx| {
        f.evento(Evento::Interruzione { id: 2, interrotta: true });
        f.evento(Evento::Interruzione { id: 3, interrotta: true });
        f.attiva(1);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("continua-1").is_none());
    assert!(cx.debug_bounds("continua-3").is_some());
    let azioni = || rx.try_iter().filter(|r| matches!(r, Richiesta::Continua { .. } | Richiesta::IgnoraInterruzione { .. }
        | Richiesta::Tasti { .. } | Richiesta::Incolla { .. })).collect::<Vec<_>>();
    assert!(azioni().is_empty());
    clic(cx, "continua-2");
    assert_eq!(azioni(), [Richiesta::Continua { id: 2 }]);
    // Finché il custode non ha confermato, la proposta resta visibile.
    assert!(cx.debug_bounds("continua-2").is_some());
    clic(cx, "ignora-3");
    assert_eq!(azioni(), [Richiesta::IgnoraInterruzione { id: 3 }]);
    vista.update(cx, |f, cx| {
        f.evento(Evento::Interruzione { id: 2, interrotta: false });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("continua-2").is_none());
    assert!(cx.debug_bounds("continua-3").is_some());
}

#[gpui::test]
fn ibernazione_copia_bozza_non_scrive_nella_sessione(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.evento(Evento::Bozza { id: 1, testo: "è qui".into() });
        cx.notify();
    });
    cx.run_until_parked();
    clic(cx, "copia-bozza-1");
    vista.update(cx, |_, cx| assert_eq!(cx.read_from_clipboard().and_then(|i| i.text()).as_deref(), Some("è qui")));
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Tasti { .. } | Richiesta::Incolla { .. })));
    clic(cx, "scarta-bozza-1");
    assert!(rx.try_iter().any(|r| r == Richiesta::ScartaBozza { id: 1 }));
}

#[gpui::test]
fn ibernazione_background_e_cambio_nelle_impostazioni(cx: &mut TestAppContext) {
    use impostazioni::Uscita;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, rx) = banco(cx, file.clone());
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    clic(cx, "ricorda-uscita");
    clic(cx, "background");
    assert_eq!(Impostazioni::carica(&file).uscita, Uscita::Background);
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Iberna { .. })));
    vista.update(cx, |f, cx| {
        assert!(pannello::voci(&f.imp).contains(&Voce::Uscita));
        f.cambia(Voce::Uscita, 1, cx);
    });
    assert_eq!(Impostazioni::carica(&file).uscita, Uscita::Chiedi);
}

#[gpui::test]
fn ibernazione_esci_senza_sessioni_non_chiede(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.evento(Evento::Sessioni { sessioni: vec![] });
        cx.notify();
    });
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna").is_none());
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Iberna { .. })));
}

#[gpui::test]
fn ibernazione_scollegata_lascia_uscire_senza_perdere_la_preferenza(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    vista.update(cx, |f, cx| {
        f.imp.uscita = impostazioni::Uscita::Iberna;
        f.arrivo(Arrivo::Scollegato, cx);
        cx.notify();
    });
    cx.dispatch_action(Esci);
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna").is_none());
    clic(cx, "background");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Iberna { .. })));
    vista.update(cx, |f, _| assert_eq!(f.imp.uscita, impostazioni::Uscita::Iberna));
}

#[gpui::test]
fn ibernazione_annulla_uscita_conserva_le_modifiche_nell_editor(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("testo.txt");
    std::fs::write(&file, "prima").unwrap();
    let (vista, cx, rx) = banco(cx, d.path().join("impostazioni.json"));
    cx.update(|window, cx| vista.update(cx, |f, cx| {
        assert!(f.apri_file(1, file.clone(), "testo.txt".into(), None, window, cx));
        let Some(sovrapposta::Sopra::Editor { stato, .. }) = &f.sopra else { panic!() };
        stato.update(cx, |s, cx| s.set_value("dopo", window, cx));
        f.esci(window, cx);
    }));
    cx.run_until_parked();
    assert!(cx.debug_bounds("iberna").is_none());
    clic(cx, "esci-senza-salvare");
    clic(cx, "annulla-uscita");
    vista.update(cx, |f, cx| assert!(f.da_salvare(cx)));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "prima");
    assert!(!rx.try_iter().any(|r| matches!(r, Richiesta::Iberna { .. })));
}
