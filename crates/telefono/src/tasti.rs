//! I tasti speciali della fila sotto il terminale, come byte per il PTY.

/// Un tasto che la tastiera del telefono non ha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tasto {
    Invio,
    Esc,
    Tab,
    /// ⇧Tab: in Claude Code cambia modo.
    ShiftTab,
    Su,
    Giu,
    Sinistra,
    Destra,
    CtrlC,
}

/// I byte del tasto. Con `app_cursore` (il terminale lo chiede) le frecce sono `ESC O x`.
pub fn byte(t: Tasto, app_cursore: bool) -> &'static [u8] {
    match (t, app_cursore) {
        (Tasto::Invio, _) => b"\r",
        (Tasto::Esc, _) => b"\x1b",
        (Tasto::Tab, _) => b"\t",
        (Tasto::ShiftTab, _) => b"\x1b[Z",
        (Tasto::CtrlC, _) => b"\x03",
        (Tasto::Su, false) => b"\x1b[A",
        (Tasto::Giu, false) => b"\x1b[B",
        (Tasto::Destra, false) => b"\x1b[C",
        (Tasto::Sinistra, false) => b"\x1b[D",
        (Tasto::Su, true) => b"\x1bOA",
        (Tasto::Giu, true) => b"\x1bOB",
        (Tasto::Destra, true) => b"\x1bOC",
        (Tasto::Sinistra, true) => b"\x1bOD",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_dei_tasti() {
        assert_eq!(byte(Tasto::Su, false), b"\x1b[A");
        assert_eq!(byte(Tasto::Su, true), b"\x1bOA");
        assert_eq!(byte(Tasto::Sinistra, true), b"\x1bOD");
        assert_eq!(byte(Tasto::CtrlC, true), b"\x03");
        assert_eq!(byte(Tasto::ShiftTab, false), b"\x1b[Z");
        assert_eq!(byte(Tasto::Invio, false), b"\r");
        assert_eq!(byte(Tasto::Esc, false), b"\x1b");
        assert_eq!(byte(Tasto::Tab, false), b"\t");
    }
}
