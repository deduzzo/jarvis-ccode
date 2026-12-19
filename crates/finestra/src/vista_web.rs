//! La vista web dei mockup (WKWebView): archivio dati temporaneo, nessuno script iniettato,
//! nessun canale verso Regia, navigazione solo verso le pagine locali del mockup (la cartella
//! della sessione per i file). Ciò che viene rifiutato si annota in [`rifiutato`].
use std::{
    ffi::{CStr, c_char},
    path::PathBuf,
    ptr::NonNull,
    sync::{Mutex, OnceLock},
};

use block2::Block;
use gpui::{NativeView, Window};
use objc2::{
    class,
    encode::{Encode, Encoding},
    msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject, ClassBuilder, Sel},
    sel,
};

#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}

/// Cartella della sessione del mockup in vista: i file fuori non si aprono.
static CARTELLA: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Ultimo indirizzo rifiutato.
static RIFIUTATO: Mutex<Option<String>> = Mutex::new(None);

/// L'ultimo indirizzo rifiutato dalla vista web, una volta sola.
pub fn rifiutato() -> Option<String> {
    RIFIUTATO.lock().unwrap().take()
}

pub struct VistaWeb {
    pub vista: NativeView,
    _oggetto: Retained<AnyObject>,
    _delegato: Retained<AnyObject>,
}

fn ns_string(testo: &CStr) -> Retained<AnyObject> {
    // SAFETY: `testo` è una stringa UTF-8 valida terminata da zero.
    unsafe { msg_send![class!(NSString), stringWithUTF8String: testo.as_ptr()] }
}

/// Un `CGRect` per `initWithFrame:configuration:`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Riquadro {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

// SAFETY: stessa disposizione in memoria di `CGRect` su macOS a 64 bit.
unsafe impl Encode for Riquadro {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]),
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]),
        ],
    );
}

fn testo(oggetto: *mut AnyObject) -> String {
    if oggetto.is_null() {
        return String::new();
    }
    // SAFETY: `oggetto` è un NSString vivo.
    unsafe {
        let c: *const c_char = msg_send![oggetto, UTF8String];
        if c.is_null() { String::new() } else { CStr::from_ptr(c).to_string_lossy().into_owned() }
    }
}

/// Delegato di navigazione: lascia passare solo gli indirizzi ammessi.
fn delegato() -> Retained<AnyObject> {
    extern "C" fn decidi(
        _this: &AnyObject,
        _: Sel,
        _vista: *mut AnyObject,
        azione: *mut AnyObject,
        risposta: &Block<dyn Fn(isize)>,
    ) {
        const ANNULLA: isize = 0;
        const CONSENTI: isize = 1;
        // SAFETY: WebKit passa un `WKNavigationAction` vivo.
        let indirizzo = unsafe {
            let richiesta: *mut AnyObject = msg_send![azione, request];
            let url: *mut AnyObject = msg_send![richiesta, URL];
            if url.is_null() {
                String::new()
            } else {
                let tutto: *mut AnyObject = msg_send![url, absoluteString];
                testo(tutto)
            }
        };
        let cartella = CARTELLA.lock().unwrap().clone().unwrap_or_default();
        if crate::mockup::navigazione_ammessa(&indirizzo, &cartella) {
            risposta.call((CONSENTI,));
        } else {
            *RIFIUTATO.lock().unwrap() = Some(indirizzo);
            risposta.call((ANNULLA,));
        }
    }

    static CLASSE: OnceLock<&'static AnyClass> = OnceLock::new();
    let classe = CLASSE.get_or_init(|| {
        let mut b = ClassBuilder::new(c"RegiaDelegatoNavigazione", class!(NSObject)).expect("registrata una volta sola");
        // SAFETY: la funzione ha la firma di
        // `-webView:decidePolicyForNavigationAction:decisionHandler:`.
        unsafe {
            b.add_method(
                sel!(webView:decidePolicyForNavigationAction:decisionHandler:),
                decidi as extern "C" fn(_, _, _, _, _),
            );
        }
        b.register()
    });
    // SAFETY: classe derivata da NSObject, creata qui sopra.
    unsafe {
        let d: Allocated<AnyObject> = msg_send![*classe, alloc];
        msg_send![d, init]
    }
}

impl VistaWeb {
    pub fn nuova<V: 'static>(window: &mut Window, cx: &mut gpui::Context<V>) -> Self {
        // SAFETY: classi di WebKit, chiamate sul thread principale.
        unsafe {
            let conf: Retained<AnyObject> = msg_send![class!(WKWebViewConfiguration), new];
            let archivio: *mut AnyObject = msg_send![class!(WKWebsiteDataStore), nonPersistentDataStore];
            let _: () = msg_send![&*conf, setWebsiteDataStore: archivio];
            let vista: Allocated<AnyObject> = msg_send![class!(WKWebView), alloc];
            let vista: Retained<AnyObject> = msg_send![
                vista,
                initWithFrame: Riquadro { x: 0., y: 0., w: 800., h: 600. },
                configuration: &*conf
            ];
            let delegato = delegato();
            // Il delegato è debole in WebKit: lo teniamo noi in `_delegato`.
            let _: () = msg_send![&*vista, setNavigationDelegate: &*delegato];
            let no: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: false];
            let _: () = msg_send![&*vista, setValue: &*no, forKey: &*ns_string(c"drawsBackground")];
            let nativa = NativeView::new(NonNull::from(&*vista).cast(), window, cx).expect("le finestre macOS ospitano viste native");
            VistaWeb { vista: nativa, _oggetto: vista, _delegato: delegato }
        }
    }
}

impl VistaWeb {
    /// Apre un indirizzo passando dal delegato, come un clic su un collegamento.
    pub fn naviga(&self, indirizzo: &str) {
        let Ok(c) = std::ffi::CString::new(indirizzo) else { return };
        // SAFETY: classi di Foundation e WebKit, sul thread principale.
        unsafe {
            let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*ns_string(&c)];
            if url.is_null() {
                *RIFIUTATO.lock().unwrap() = Some(indirizzo.to_string());
                return;
            }
            let richiesta: *mut AnyObject = msg_send![class!(NSURLRequest), requestWithURL: url];
            let _: *mut AnyObject = msg_send![&*self._oggetto, loadRequest: richiesta];
        }
    }
}

impl VistaWeb {
    /// Apre la variante di un mockup della sessione in `cartella`.
    pub fn mostra(&self, indirizzo: &str, cartella: PathBuf) {
        *CARTELLA.lock().unwrap() = Some(cartella);
        self.naviga(indirizzo);
    }
}
