//! Prove con il banco GPUI, custode in memoria e impostazioni in una cartella temporanea.
use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext};

fn banco(cx: &mut TestAppContext, file: PathBuf) -> (
    Entity<Finestra>, &mut VisualTestContext, std::sync::mpsc::Receiver<Richiesta>,
) {
    let (coll, rx) = Collegamento::di_prova();
    let (vista, cx) = cx.add_window_view(|window, cx| {
        let imp = Impostazioni { riduci_movimento: true, ..Default::default() };
        let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
        f.file_imp = file;
        f.collegato = true;
        for id in 1..=3 {
            let info = Info {
                id, cartella: std::env::temp_dir(), nome: format!("sessione {id}"),
                uuid: format!("prova-{id}"), sintesi: protocollo::Sintesi::AspettaPrompt,
                libera: false, coordinatore: id == 3, sola_lettura: false,
                locale: None, codex: false, goose: false,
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
    vista.update(cx, |f, cx| { f.attiva(1); cx.notify(); });
    cx.simulate_keystrokes(piu);
    let imp = Impostazioni::carica(&file);
    assert!(imp.fattore > 1.);
    assert_eq!(imp.coordinatore.carattere, None);
}
