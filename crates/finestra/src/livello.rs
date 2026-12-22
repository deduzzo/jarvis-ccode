//! Cambia il livello della finestra del coordinatore senza spostarla né ricrearla.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(target_os = "linux")]
pub fn wayland(window: &gpui::Window) -> bool {
    HasWindowHandle::window_handle(window).is_ok_and(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_)))
}

/// EWMH codifica azione, due stati, origine (1 per un'applicazione) e un campo riservato.
#[cfg(target_os = "linux")]
fn dati_x11(sopra: bool, atomo: u32) -> [u32; 5] {
    [u32::from(sopra), atomo, 0, 1, 0]
}

#[cfg(target_os = "linux")]
fn imposta_x11(id: u32, sopra: bool) -> xcb::Result<()> {
    use xcb::{Xid, XidNew, x};

    xcb::atoms_struct! {
        struct Atomi {
            stato => b"_NET_WM_STATE" only_if_exists = false,
            sopra => b"_NET_WM_STATE_ABOVE" only_if_exists = false,
        }
    }

    // Connessione breve e indipendente da quella di GPUI. Chiediamo la radice
    // della finestra stessa, che può trovarsi su un altro schermo X11.
    let (conn, _) = xcb::Connection::connect(None)?;
    let finestra = x::Window::new(id);
    let geometria = conn.send_request(&x::GetGeometry { drawable: x::Drawable::Window(finestra) });
    let atomi = Atomi::intern_all(&conn)?;
    let radice = conn.wait_for_reply(geometria)?.root();
    let dati = x::ClientMessageData::Data32(dati_x11(sopra, atomi.sopra.resource_id()));
    conn.send_and_check_request(&x::SendEvent {
        propagate: false,
        destination: x::SendEventDest::Window(radice),
        event_mask: x::EventMask::SUBSTRUCTURE_REDIRECT | x::EventMask::SUBSTRUCTURE_NOTIFY,
        event: &x::ClientMessageEvent::new(finestra, atomi.stato, dati),
    })?;
    Ok(())
}

/// La finestra principale, per legarle quella di una pagina staccata.
pub struct Genitore {
    #[cfg(target_os = "macos")]
    finestra: objc2::rc::Retained<objc2::runtime::AnyObject>,
}

#[cfg(target_os = "macos")]
fn nswindow(window: &gpui::Window) -> Option<objc2::rc::Retained<objc2::runtime::AnyObject>> {
    use objc2::{msg_send, runtime::AnyObject};
    let RawWindowHandle::AppKit(h) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
    // SAFETY: GPUI chiama sul thread principale e la NSView è viva per tutto il prestito.
    unsafe { msg_send![h.ns_view.as_ptr().cast::<AnyObject>(), window] }
}

impl Genitore {
    #[cfg(target_os = "macos")]
    pub fn di(window: &gpui::Window) -> Option<Self> {
        nswindow(window).map(|finestra| Genitore { finestra })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn di(_window: &gpui::Window) -> Option<Self> {
        None
    }

    /// `figlia` segue la principale e le resta davanti.
    pub fn adotta(&self, figlia: &gpui::Window) {
        #[cfg(target_os = "macos")]
        if let Some(f) = nswindow(figlia) {
            const SOPRA: isize = 1;
            // SAFETY: due NSWindow vive, sul thread principale.
            unsafe {
                let _: () = objc2::msg_send![&*self.finestra, addChildWindow: &*f, ordered: SOPRA];
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = figlia;
    }
}

pub fn imposta(window: &gpui::Window, sopra: bool) {
    // Il banco di prova GPUI non ha una finestra di sistema.
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };

    #[cfg(target_os = "linux")]
    if let RawWindowHandle::Xcb(h) = handle.as_raw()
        && let Err(e) = imposta_x11(h.window.get(), sopra)
    {
        protocollo::guaio!("livello del coordinatore non cambiato su X11: {e}");
    }

    #[cfg(target_os = "macos")]
    if let RawWindowHandle::AppKit(h) = handle.as_raw() {
        use objc2::{msg_send, runtime::AnyObject};

        // NSFloatingWindowLevel e NSNormalWindowLevel, come in GPUI.
        let livello: isize = if sopra { 3 } else { 0 };
        // Sicurezza: GPUI chiama sul thread principale e mantiene viva la NSView
        // per tutta la durata del prestito. La vista può essere già scollegata.
        unsafe {
            let vista = h.ns_view.as_ptr().cast::<AnyObject>();
            let finestra: *mut AnyObject = msg_send![vista, window];
            if !finestra.is_null() {
                let _: () = msg_send![finestra, setLevel: livello];
            }
        }
    }

    #[cfg(windows)]
    if let RawWindowHandle::Win32(h) = handle.as_raw() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        };

        let livello = if sopra { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let opzioni = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // Sicurezza: l'HWND appartiene alla finestra GPUI ancora in uso su questo thread.
        if unsafe { SetWindowPos(h.hwnd.get() as _, livello, 0, 0, 0, 0, opzioni) } == 0 {
            protocollo::guaio!("livello del coordinatore non cambiato: {}", std::io::Error::last_os_error());
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn x11_richiede_il_livello_scelto_anche_alla_riapertura() {
    // Ripetere la richiesta deve lasciare la finestra nello stesso stato.
    // In EWMH 1 aggiunge, 0 rimuove, 2 invertirebbe il livello.
    assert_eq!(dati_x11(true, 427), [1, 427, 0, 1, 0]);
    assert_eq!(dati_x11(false, 427), [0, 427, 0, 1, 0]);
}
