//! Le scorciatoie di Jarvis CCode sui tre sistemi.
//!
//! Sul Mac sono quelle con ⌘. Su Linux e Windows ⌘ non c'è: al suo posto Ctrl+Maiusc, come nei
//! terminali di quei sistemi (GNOME Terminal, Konsole, Windows Terminal). Ctrl da solo no: Ctrl+C,
//! Ctrl+W, Ctrl+K, Ctrl+S, Ctrl+N sono tasti delle sessioni (interrompi, cancella la parola…) e
//! non devono sparire dentro la finestra. Fanno eccezione Ctrl+, (impostazioni) e Ctrl+più/meno
//! (grandezza), che nei terminali non servono, Ctrl+clic e Ctrl+F nell'editor. Le etichette
//! mostrate all'utente si scrivono con ⌘ e `etichetta` le traduce per il sistema.

use std::borrow::Cow;

use gpui::Modifiers;

const MAC: bool = cfg!(target_os = "macos");

/// Il tasto che fa da ⌘ per le scorciatoie con una lettera: ⌘ sul Mac, Ctrl+Maiusc altrove.
pub fn comando(m: &Modifiers) -> bool {
    comando_su(m, MAC)
}

fn comando_su(m: &Modifiers, mac: bool) -> bool {
    if mac { m.platform } else { m.control && m.shift && !m.platform }
}

/// Il tasto che fa da ⌘ nei campi di testo (ricerca, nome di un progetto, commento a un mockup):
/// lì non c'è una sessione a cui lasciare Ctrl, quindi altrove basta Ctrl (Ctrl+V incolla).
pub fn comando_campo(m: &Modifiers) -> bool {
    if MAC { m.platform } else { m.control && !m.platform }
}

/// Il tasto di ⌘+clic e di ⌘+più/meno: ⌘ sul Mac, Ctrl altrove.
pub fn clic(m: &Modifiers) -> bool {
    if MAC { m.platform } else { m.control && !m.platform }
}

/// La scorciatoia di GPUI per il sistema, da quella del Mac (`cmd-k`, `cmd-shift-n`, `cmd-,`).
/// Si chiama una volta all'avvio per ogni scorciatoia: GPUI le vuole `'static`.
pub fn tasto(mac: &'static str) -> &'static str {
    let t = tasto_su(mac, MAC);
    if t == mac { mac } else { Box::leak(t.into_boxed_str()) }
}

fn tasto_su(mac: &str, su_mac: bool) -> String {
    if su_mac {
        return mac.to_string();
    }
    match mac {
        "cmd-," => "ctrl-,".into(),
        "cmd-?" => "f1".into(),
        // ⇧⌘N: Ctrl+Maiusc+N è già «Nuova sessione».
        "cmd-shift-n" => "ctrl-alt-shift-n".into(),
        "cmd-shift-d" => "ctrl-shift-d".into(),
        _ => match mac.strip_prefix("cmd-") {
            Some(resto) => format!("ctrl-shift-{resto}"),
            None => mac.to_string(),
        },
    }
}

/// Un testo per l'utente con le scorciatoie del Mac (⌘K, ⇧⌘N, ⌘+clic, ⌃⌥D) scritte per il sistema.
pub fn etichetta(testo: &str) -> Cow<'_, str> {
    etichetta_su(testo, MAC)
}

fn etichetta_su(testo: &str, mac: bool) -> Cow<'_, str> {
    if mac || !(testo.contains('⌘') || testo.contains('⌃')) {
        return Cow::Borrowed(testo);
    }
    let mut fuori = String::with_capacity(testo.len() + 16);
    let mut resto = testo;
    while let Some(c) = resto.chars().next() {
        let (sostituto, lungo): (Cow<str>, usize) = if resto.starts_with("⌃⌥D") {
            ("Ctrl+Alt+D".into(), "⌃⌥D".len())
        } else if resto.starts_with("⇧⌘N") {
            ("Ctrl+Maiusc+Alt+N".into(), "⇧⌘N".len())
        } else if resto.starts_with("⇧⌘D") {
            ("Ctrl+Maiusc+D".into(), "⇧⌘D".len())
        } else if resto.starts_with("⌘+clic") {
            ("Ctrl+clic".into(), "⌘+clic".len())
        } else if let Some(dopo) = resto.strip_prefix('⌘') {
            let cmd = '⌘'.len_utf8();
            match dopo.chars().next() {
                // Nell'editor cerca è Ctrl+F (gpui-component); ⌘, e ⌘? hanno tasti loro.
                Some('F') => ("Ctrl+F".into(), cmd + 1),
                Some('−' | '+') => ("Ctrl+".into(), cmd),
                Some(',') => ("Ctrl+,".into(), cmd + 1),
                Some('?') => ("F1".into(), cmd + 1),
                Some('↩') => ("Ctrl+Maiusc+Invio".into(), cmd + '↩'.len_utf8()),
                Some(l) if l.is_ascii_alphanumeric() => (format!("Ctrl+Maiusc+{}", l.to_ascii_uppercase()).into(), cmd + 1),
                _ => ("Ctrl+Maiusc".into(), cmd),
            }
        } else {
            (Cow::Owned(c.to_string()), c.len_utf8())
        };
        fuori.push_str(&sostituto);
        resto = &resto[lungo..];
    }
    Cow::Owned(fuori)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn sul_mac_non_cambia_niente() {
        assert_eq!(tasto_su("cmd-k", true), "cmd-k");
        assert_eq!(etichetta_su("⌘K, ⇧⌘N e ⌘+clic", true), "⌘K, ⇧⌘N e ⌘+clic");
        assert!(comando_su(&Modifiers { platform: true, ..Default::default() }, true));
        assert!(!comando_su(&Modifiers { control: true, shift: true, ..Default::default() }, true));
    }

    #[test]
    fn altrove_ctrl_maiusc() {
        assert_eq!(tasto_su("cmd-k", false), "ctrl-shift-k");
        assert_eq!(tasto_su("cmd-shift-n", false), "ctrl-alt-shift-n");
        assert_eq!(tasto_su("cmd-shift-d", false), "ctrl-shift-d");
        assert_eq!(tasto_su("cmd-,", false), "ctrl-,");
        assert_eq!(tasto_su("cmd-?", false), "f1");
        assert_eq!(tasto_su("escape", false), "escape");
        assert_eq!(tasto_su("ctrl-alt-d", false), "ctrl-alt-d");
        // Ctrl da solo resta alle sessioni (Ctrl+C interrompe, Ctrl+W cancella la parola).
        assert!(!comando_su(&Modifiers { control: true, ..Default::default() }, false));
        assert!(comando_su(&Modifiers { control: true, shift: true, ..Default::default() }, false));
        // Il tasto Super/Windows non fa da ⌘.
        assert!(!comando_su(&Modifiers { platform: true, ..Default::default() }, false));
    }

    #[test]
    fn etichette_per_linux_e_windows() {
        assert_eq!(etichetta_su("⌘− e ⌘+", false), "Ctrl+− e Ctrl++");
        assert_eq!(etichetta_su("Cerca progetti e sessioni   ⌘K", false), "Cerca progetti e sessioni   Ctrl+Maiusc+K");
        assert_eq!(etichetta_su("⌘S salva · ⌘F cerca · ⌘W o ✕ chiude", false), "Ctrl+Maiusc+S salva · Ctrl+F cerca · Ctrl+Maiusc+W o ✕ chiude");
        assert_eq!(etichetta_su("Con **⌘+clic** su", false), "Con **Ctrl+clic** su");
        assert_eq!(etichetta_su("(⇧⌘N) e (⌘,) e (⌘?)", false), "(Ctrl+Maiusc+Alt+N) e (Ctrl+,) e (F1)");
        assert_eq!(etichetta_su("⌘↩ nella ricerca", false), "Ctrl+Maiusc+Invio nella ricerca");
        assert_eq!(etichetta_su("Dettatura (⌃⌥D)", false), "Dettatura (Ctrl+Alt+D)");
        assert_eq!(etichetta_su("Decisioni (⇧⌘D)", false), "Decisioni (Ctrl+Maiusc+D)");
        assert_eq!(etichetta_su("| ⌘ |", false), "| Ctrl+Maiusc |");
        assert!(matches!(etichetta_su("niente tasti, però è", false), Cow::Borrowed(_)));
    }

    /// Ogni scorciatoia del Mac ha la sua fuori dal Mac, valida per GPUI, e nessuna si ripete.
    #[test]
    fn nessun_doppione() {
        let mac = ["cmd-,", "cmd-q", "escape", "cmd-n", "cmd-shift-n", "cmd-w", "cmd-k", "cmd-s", "ctrl-alt-d", "cmd-shift-d", "cmd-?"];
        let altrove: std::collections::HashSet<String> = mac.iter().map(|t| tasto_su(t, false)).collect();
        assert_eq!(altrove.len(), mac.len());
        for t in &altrove {
            assert!(gpui::Keystroke::parse(t.clone().leak()).is_ok(), "{t}");
        }
    }
}
