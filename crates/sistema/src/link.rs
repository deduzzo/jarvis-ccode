//! Aprire un indirizzo nel browser predefinito: `NSWorkspace` su macOS, `xdg-open` su Linux,
//! `ShellExecuteW` su Windows. Solo `http` e `https`: un `file:` o un programma non si aprono mai
//! da qui.

/// L'indirizzo è uno di quelli che si possono aprire nel browser.
pub fn apribile(indirizzo: &str) -> bool {
    let i = indirizzo.trim();
    (i.starts_with("https://") || i.starts_with("http://")) && !i.chars().any(|c| c.is_control() || c == ' ')
}

/// Apre l'indirizzo nel browser predefinito. Dice se il sistema l'ha preso.
pub fn apri_nel_browser(indirizzo: &str) -> bool {
    apribile(indirizzo) && imp::apri(indirizzo.trim())
}

/// Una pagina locale (`.html`, `.htm`, `.svg`) che esiste, da aprire nel browser: quella di un
/// mockup fuori dal Mac, dove la vista web dentro la finestra non c'è. Chi chiama ha già
/// controllato che stia nella cartella della sessione. Un programma o un altro file non si apre mai.
pub fn pagina_locale_apribile(file: &std::path::Path) -> bool {
    file.is_absolute()
        && file.is_file()
        && file.extension().and_then(|e| e.to_str()).is_some_and(|e| ["html", "htm", "svg"].contains(&e.to_ascii_lowercase().as_str()))
        && !file.to_string_lossy().chars().any(char::is_control)
}

/// Apre nel browser predefinito una pagina locale (vedi [`pagina_locale_apribile`]).
#[cfg(not(target_os = "macos"))]
pub fn apri_pagina_locale(file: &std::path::Path) -> bool {
    pagina_locale_apribile(file) && imp::apri(&file.display().to_string())
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::{class, msg_send, runtime::AnyObject};

    pub fn apri(indirizzo: &str) -> bool {
        let Ok(c) = std::ffi::CString::new(indirizzo) else { return false };
        // SAFETY: classi di Foundation e AppKit; `c` è UTF-8 terminata da zero.
        unsafe {
            let s: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()];
            let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: s];
            if url.is_null() {
                return false;
            }
            let spazio: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            msg_send![spazio, openURL: url]
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    pub fn apri(indirizzo: &str) -> bool {
        match std::process::Command::new("xdg-open")
            .arg(indirizzo)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(mut f) => {
                // Si raccoglie l'uscita, senza lasciare processi morti in giro.
                std::thread::spawn(move || f.wait());
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn largo(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn apri(indirizzo: &str) -> bool {
        let (verbo, url) = (largo("open"), largo(indirizzo));
        // SAFETY: stringhe UTF-16 terminate da zero, vive per tutta la chiamata.
        let r = unsafe {
            ShellExecuteW(std::ptr::null_mut(), verbo.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
        };
        // Sopra 32 è un successo.
        r as isize > 32
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn solo_http() {
        assert!(super::apribile("https://esempio.it/a?b=1"));
        assert!(super::apribile("http://localhost:3000/"));
        assert!(!super::apribile("file:///etc/passwd"));
        assert!(!super::apribile("javascript:alert(1)"));
        assert!(!super::apribile("C:\\Windows\\System32\\calc.exe"));
        assert!(!super::apribile("https://a.it/\n--x"));
        assert!(!super::apri_nel_browser("file:///etc/passwd"));
    }

    #[test]
    fn solo_pagine_locali() {
        let d = std::env::temp_dir().join(format!("regia-link-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (nome, ok) in [("a.html", true), ("b.HTM", true), ("c.svg", true), ("d.exe", false), ("e.sh", false), ("f", false)] {
            std::fs::write(d.join(nome), "x").unwrap();
            assert_eq!(super::pagina_locale_apribile(&d.join(nome)), ok, "{nome}");
        }
        assert!(!super::pagina_locale_apribile(&d.join("manca.html")));
        assert!(!super::pagina_locale_apribile(std::path::Path::new("a.html")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
