//! File e immagini trascinati su un terminale: ne arriva il percorso, come se lo si incollasse.
//! Così Claude Code allega le immagini e legge i file, e una shell riceve argomenti già pronti.

use std::path::PathBuf;
use std::time::Instant;

use gpui::{Context, ExternalPaths, Window};
use protocollo::Richiesta;

use crate::Finestra;

/// Il testo da incollare: i percorsi separati da uno spazio, protetti per la shell. `None` se non
/// ne resta nessuno.
pub fn da_incollare(percorsi: &[PathBuf]) -> Option<String> {
    // Un carattere di controllo non passa dall'incolla: il percorso ne uscirebbe diverso.
    let buoni = percorsi.iter().filter_map(|p| p.to_str()).filter(|p| !p.chars().any(char::is_control));
    let testo: String = buoni.filter_map(protetto).map(|p| p + " ").collect();
    (!testo.is_empty()).then_some(testo)
}

/// Come Terminale: una barra rovesciata davanti a ciò che la shell interpreterebbe.
#[cfg(not(windows))]
fn protetto(p: &str) -> Option<String> {
    let mut fuori = String::with_capacity(p.len() + 8);
    for c in p.chars() {
        if c.is_ascii() && !c.is_ascii_alphanumeric() && !matches!(c, '/' | '.' | '_' | '-' | '+' | ',' | ':' | '@' | '%') {
            fuori.push('\\');
        }
        fuori.push(c);
    }
    Some(fuori)
}

/// Su Windows la barra rovesciata separa le cartelle: si usano le virgolette, che un nome di file
/// non può contenere. Fra virgolette PowerShell interpreta ancora `$` e gli apici inversi, e le
/// virgolette tipografiche le chiudono: un nome così si rifiuta.
#[cfg(any(windows, test))]
fn per_windows(p: &str) -> Option<String> {
    if p.chars().any(|c| matches!(c, '$' | '`' | '"' | '\u{2018}'..='\u{201F}')) {
        return None;
    }
    let semplice = p.chars().all(|c| c.is_alphanumeric() || matches!(c, '\\' | '/' | '.' | '_' | '-' | ':'));
    Some(if semplice { p.to_string() } else { format!("\"{p}\"") })
}

#[cfg(windows)]
fn protetto(p: &str) -> Option<String> {
    per_windows(p)
}

impl Finestra {
    /// File lasciati sul terminale `id`: prende la tastiera e riceve i percorsi, senza Invio.
    pub(crate) fn ricevi_file(&mut self, id: u64, file: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        cx.notify();
        if !self.collegato {
            self.avviso = Some(("Custode non raggiungibile: file non consegnati.".into(), Instant::now()));
            return;
        }
        let Some(testo) = da_incollare(file.paths()) else {
            self.avviso = Some(("Il nome del file contiene caratteri che un terminale non accetta.".into(), Instant::now()));
            return;
        };
        let libero = self.liberi.iter().any(|l| l.t.info.id == id);
        // Come un clic: la sessione che riceve il file prende la tastiera.
        if !libero && !self.nella_separata(window) {
            self.attiva(id);
        }
        self.fuoco.focus(window, cx);
        self.coll.manda(Richiesta::Incolla { id, testo, prompt: None });
        self.scrive_in.insert(id);
        // Un incolla non è un invio: la tessera resta ferma.
        if !libero && self.coord.2 != Some(id) {
            self.ferma(id, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Impostazioni, collegamento::Collegamento};
    use gpui::{FileDropEvent, point, px};
    use protocollo::{Evento, Info, Linea, ModoCoordinatore, Richiesta};

    fn testo(p: &[&str]) -> Option<String> {
        da_incollare(&p.iter().map(PathBuf::from).collect::<Vec<_>>())
    }

    #[cfg(unix)]
    #[test]
    fn percorsi_protetti_per_la_shell() {
        assert_eq!(testo(&["/tmp/foto.png"]).as_deref(), Some("/tmp/foto.png "));
        assert_eq!(
            testo(&["/Users/a/Desktop/Screenshot 2026-12-22 alle 08.45.33.png", "/tmp/è (1) $HOME'`;.txt"]).as_deref(),
            Some(r"/Users/a/Desktop/Screenshot\ 2026-12-22\ alle\ 08.45.33.png /tmp/è\ \(1\)\ \$HOME\'\`\;.txt ")
        );
    }

    #[test]
    fn su_windows_un_nome_non_diventa_un_comando() {
        assert_eq!(per_windows(r"C:\foto\a.png").as_deref(), Some(r"C:\foto\a.png"));
        assert_eq!(per_windows(r"C:\foto\a b (100%).png").as_deref(), Some("\"C:\\foto\\a b (100%).png\""));
        // Fra virgolette PowerShell eseguirebbe comunque $(…) e gli apici inversi.
        assert_eq!(per_windows(r"C:\foto\$(calc).png"), None);
        assert_eq!(per_windows(r"C:\foto\a`b.png"), None);
        // Per PowerShell le virgolette tipografiche valgono come quelle dritte.
        for c in '\u{2018}'..='\u{201F}' {
            assert_eq!(per_windows(&format!(r"C:\a{c}; calc.png")), None, "{c}");
        }
    }

    #[test]
    fn un_nome_con_caratteri_di_controllo_non_si_incolla() {
        // Un a capo nel nome diventerebbe un Invio.
        assert_eq!(testo(&["/tmp/a\nrm -rf x"]), None);
        assert_eq!(testo(&[]), None);
    }

    /// Il file va alla sessione su cui lo si lascia, anche se non è quella attiva, e al coordinatore.
    #[gpui::test]
    fn un_file_lasciato_su_una_tessera_arriva_a_quella(cx: &mut gpui::TestAppContext) {
        let (coll, richieste) = Collegamento::di_prova();
        let (vista, cx) = cx.add_window_view(|window, cx| {
            let imp = Impostazioni { configurata: true, riduci_movimento: true, ..Default::default() };
            let mut f = Finestra::crea(coll, imp, vec![], &[], window, cx);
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
                f.evento(Evento::Righe {
                    id, cols: 60, righe: 1, cursore: None, completo: true,
                    linee: vec![(0, Linea { t: "pronta".into(), ..Default::default() })], app_cursore: false, scorrimento: 0,
                });
            }
            f.evento(Evento::StatoCoordinatore { modo: ModoCoordinatore::Claude, voce: false, id: Some(3) });
            f
        });
        cx.run_until_parked();
        let lascia = |cx: &mut gpui::VisualTestContext, position| {
            let paths = ExternalPaths(vec![std::env::temp_dir().join("foto.png")].into());
            cx.simulate_event(FileDropEvent::Entered { position, paths });
            cx.simulate_event(FileDropEvent::Submit { position });
            cx.run_until_parked();
        };
        for id in [1, 2] {
            let p = vista.update(cx, |f, _| {
                let r = f.visto[&id];
                point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
            });
            lascia(cx, p);
            let arrivati: Vec<_> = richieste.try_iter().filter_map(|r| match r {
                Richiesta::Incolla { id, testo, prompt: None } => Some((id, testo)),
                _ => None,
            }).collect();
            assert!(matches!(&arrivati[..], [(a, t)] if *a == id && t.contains("foto.png")), "{arrivati:?}");
            vista.update(cx, |f, _| assert_eq!(f.attivo, Some(id)));
        }
        let p = cx.debug_bounds("terminale-coord").unwrap().center();
        lascia(cx, p);
        assert!(richieste.try_iter().any(|r| matches!(r, Richiesta::Incolla { id: 3, .. })));
        // Senza custode non si finge di aver consegnato.
        vista.update(cx, |f, _| f.collegato = false);
        lascia(cx, p);
        assert!(!richieste.try_iter().any(|r| matches!(r, Richiesta::Incolla { .. })));
    }
}
