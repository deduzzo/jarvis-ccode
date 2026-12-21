//! Prove con il banco GPUI, custode in memoria e impostazioni in una cartella temporanea.
use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext};

fn banco(cx: &mut TestAppContext, file: PathBuf) -> (Entity<Finestra>, &mut VisualTestContext, std::sync::mpsc::Receiver<Richiesta>) {
    let (coll, rx) = Collegamento::di_prova();
    let (vista, cx) = cx.add_window_view(|window, cx| {
        let imp = Impostazioni { riduci_movimento: true, ..Default::default() };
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
    cx.simulate_resize(size(px(840.), px(750.)));
    cx.run_until_parked();
    (vista, cx, rx)
}

fn clic(cx: &mut VisualTestContext, selettore: &'static str) {
    let p = cx.debug_bounds(selettore).unwrap_or_else(|| panic!("manca {selettore}")).center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_click(p, Default::default());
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
fn preset_e_trascinamento_del_coordinatore(cx: &mut TestAppContext) {
    use impostazioni::Preset;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    trascina(cx, "presa-coord", 0., -40.);
    assert_eq!(Impostazioni::carica(&file).coordinatore.fascia, Some(205.));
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
    assert_eq!(c.fascia, Some(205.));
    assert_eq!(c.destra, Some(360.));
    assert_eq!(c.sinistra, Some(400.));
    assert_eq!(c.riquadro, Some((280., 440.)));
}

#[gpui::test]
fn ridimensiona_tessere_e_azzera_col_doppio_clic_o_dal_menu(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("impostazioni.json");
    let (vista, cx, _) = banco(cx, file.clone());
    let prima = vista.update(cx, |f, _| f.rett[&1]);
    for menu in [false, true] {
        trascina(cx, "presa-tessera", -55., -55.);
        assert_eq!(Impostazioni::carica(&file).proporzioni.len(), 2);
        vista.update(cx, |f, _| {
            assert_eq!(f.attivo, None);
            assert!(f.rett[&1].w * f.rett[&1].h < prima.w * prima.h);
            assert!(f.selezione.is_none());
        });
        if menu {
            clic(cx, "coord-menu");
            clic(cx, "coord-azzera");
        } else {
            let p = cx.debug_bounds("presa-tessera").unwrap().center();
            cx.simulate_mouse_move(p, None, Default::default());
            cx.simulate_event(MouseDownEvent { position: p, button: MouseButton::Left, click_count: 2, ..Default::default() });
            cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
            cx.run_until_parked();
        }
        assert!(Impostazioni::carica(&file).proporzioni.is_empty());
        vista.update(cx, |f, _| assert_eq!(f.rett[&1], prima));
    }
}

#[gpui::test]
fn durante_il_gesto_un_cambio_di_stato_non_sposta_il_bordo(cx: &mut TestAppContext) {
    let d = tempfile::tempdir().unwrap();
    let (vista, cx, _) = banco(cx, d.path().join("impostazioni.json"));
    let p = cx.debug_bounds("presa-tessera").unwrap().center();
    cx.simulate_mouse_move(p, None, Default::default());
    cx.simulate_mouse_down(p, MouseButton::Left, Default::default());
    let fine = p + point(px(40.), px(40.));
    cx.simulate_mouse_move(fine, MouseButton::Left, Default::default());
    cx.run_until_parked();
    let durante = vista.update(cx, |f, cx| {
        f.tessera_mut(2).unwrap().info.sintesi = protocollo::Sintesi::AspettaTe;
        cx.notify();
        f.rett[&1]
    });
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_eq!(f.rett[&1], durante));
    cx.simulate_mouse_up(fine, MouseButton::Left, Default::default());
    cx.run_until_parked();
    vista.update(cx, |f, _| assert_ne!(f.rett[&1], durante));
}
