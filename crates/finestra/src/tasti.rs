//! Traduzione dei tasti speciali in byte per il terminale. Il testo (lettere, accenti,
//! tasti morti, Alt) arriva già composto dal sistema e non passa di qui.

/// Byte per un tasto, o `None` se è testo che consegnerà il sistema.
pub fn tasti_per(tasto: &str, control: bool, shift: bool, app_cursore: bool) -> Option<Vec<u8>> {
    let freccia = |c: u8| if app_cursore { vec![0x1b, b'O', c] } else { vec![0x1b, b'[', c] };
    Some(match tasto {
        "enter" => b"\r".to_vec(),
        "backspace" => vec![0x7f],
        "tab" if shift => b"\x1b[Z".to_vec(),
        "tab" => b"\t".to_vec(),
        "escape" => vec![0x1b],
        "up" => freccia(b'A'),
        "down" => freccia(b'B'),
        "right" => freccia(b'C'),
        "left" => freccia(b'D'),
        "home" => freccia(b'H'),
        "end" => freccia(b'F'),
        "delete" => b"\x1b[3~".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "space" if control => vec![0],
        k if control && k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic() => vec![k.as_bytes()[0].to_ascii_lowercase() & 0x1f],
        k if control && matches!(k, "[" | "\\" | "]") => vec![k.as_bytes()[0] & 0x1f],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasti_italiani() {
        assert_eq!(tasti_per("enter", false, false, false), Some(b"\r".to_vec()));
        assert_eq!(tasti_per("backspace", false, false, false), Some(vec![0x7f]));
        assert_eq!(tasti_per("c", true, false, false), Some(vec![0x03]));
        assert_eq!(tasti_per("C", true, true, false), Some(vec![0x03]));
        assert_eq!(tasti_per("up", false, false, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(tasti_per("up", false, false, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(tasti_per("tab", false, true, false), Some(b"\x1b[Z".to_vec()));
        assert_eq!(tasti_per("[", true, false, false), Some(vec![0x1b]));
        // Le lettere accentate e i caratteri composti sono testo: li consegna il sistema.
        for t in ["è", "ò", "a", "€", "@", "1"] {
            assert_eq!(tasti_per(t, false, false, false), None, "{t}");
        }
        // Ctrl con una lettera accentata non produce byte di controllo inventati.
        assert_eq!(tasti_per("è", true, false, false), None);
    }
}
