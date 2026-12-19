// Pannelli sopra il terminale: una vista web (WKWebView) e un editor di codice.
//
// La vista web non salva nulla su disco (archivio dati non persistente) e naviga solo verso
// 127.0.0.1 e localhost: ogni altro indirizzo viene rifiutato con una riga su stderr. Serve
// per le anteprime dei progetti in sviluppo, non per navigare.
use std::{
    ffi::{CStr, c_char},
    ptr::NonNull,
    sync::OnceLock,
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

/// Pagina di prova: un campo, un collegamento esterno e uno locale.
const PAGINA: &CStr = cr#"<!doctype html>
<html>
  <body style="font: 15px -apple-system; margin: 28px; color: #dbe6f8; background: #0e1a2c">
    <h2 style="font-weight: 600">Anteprima</h2>
    <p>Qui comparirà la pagina del progetto in sviluppo.</p>
    <p><input placeholder="Scrivi qui, poi premi Esc" size="36" autofocus
      style="font: inherit; padding: 6px 8px; border-radius: 6px; border: 1px solid #58769c; background: #13223a; color: inherit" /></p>
    <p><a style="color: #5ee0d0" href="https://example.com">Collegamento esterno: deve restare chiuso</a></p>
    <p><a style="color: #5ee0d0" href="http://127.0.0.1:8765/">Collegamento locale: ammesso</a></p>
  </body>
</html>"#;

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

/// Decide se un indirizzo si può aprire: solo pagine locali e pagine vuote.
pub fn ammesso(schema: &str, host: &str) -> bool {
    match schema {
        "about" => true,
        "http" | "https" => matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1"),
        _ => false,
    }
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
        let (schema, host, indirizzo) = unsafe {
            let richiesta: *mut AnyObject = msg_send![azione, request];
            let url: *mut AnyObject = msg_send![richiesta, URL];
            if url.is_null() {
                (String::new(), String::new(), String::new())
            } else {
                let schema: *mut AnyObject = msg_send![url, scheme];
                let host: *mut AnyObject = msg_send![url, host];
                let tutto: *mut AnyObject = msg_send![url, absoluteString];
                (testo(schema).to_lowercase(), testo(host).to_lowercase(), testo(tutto))
            }
        };
        if ammesso(&schema, &host) {
            risposta.call((CONSENTI,));
        } else {
            eprintln!("vista web: navigazione rifiutata verso {indirizzo}");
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
            let _: *mut AnyObject = msg_send![
                &*vista,
                loadHTMLString: &*ns_string(PAGINA),
                baseURL: std::ptr::null::<AnyObject>()
            ];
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
                eprintln!("vista web: indirizzo non valido {indirizzo}");
                return;
            }
            let richiesta: *mut AnyObject = msg_send![class!(NSURLRequest), requestWithURL: url];
            let _: *mut AnyObject = msg_send![&*self._oggetto, loadRequest: richiesta];
        }
    }
}

/// File mostrato nell'editor: `REGIA_FILE`, altrimenti questo stesso modulo.
pub fn file_editor() -> (String, String) {
    let percorso = std::env::var("REGIA_FILE").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/src/sovrapposto.rs").to_string());
    let testo = std::fs::read_to_string(&percorso).unwrap_or_else(|e| format!("// impossibile leggere {percorso}: {e}\n"));
    (percorso, testo)
}

#[cfg(test)]
mod prove {
    use super::ammesso;

    #[test]
    fn solo_indirizzi_locali() {
        assert!(ammesso("http", "127.0.0.1"));
        assert!(ammesso("http", "localhost"));
        assert!(ammesso("https", "localhost"));
        assert!(ammesso("about", ""));
        assert!(!ammesso("https", "example.com"));
        assert!(!ammesso("http", "localhost.example.com"));
        assert!(!ammesso("http", "127.0.0.1.nip.io"));
        assert!(!ammesso("file", ""));
        assert!(!ammesso("javascript", ""));
        assert!(!ammesso("data", ""));
    }
}
