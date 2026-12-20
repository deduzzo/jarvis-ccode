//! La vista web dei mockup (WKWebView): archivio dati temporaneo, nessuno script iniettato,
//! nessun canale verso Jarvis CCode, navigazione solo verso le pagine locali del mockup (la cartella
//! della sessione per i file). Ciò che viene rifiutato si annota in [`rifiutato`].
use std::{
    ffi::{CStr, c_char},
    path::{Path, PathBuf},
    ptr::NonNull,
    sync::{Mutex, OnceLock},
};

use block2::{Block, RcBlock};
use std::{cell::{Cell, RefCell}, rc::Rc};
use gpui::{AnyElement, IntoElement, NativeView, Window};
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

/// Regole di contenuto: si blocca ogni richiesta (anche immagini, script, fetch) tranne le
/// pagine locali. I filtri di WebKit non hanno l'alternativa: una regola per forma. Ogni host è
/// seguito da una porta solo numerica e poi da un delimitatore o dalla fine, così
/// `http://localhost:1@esterno/` non passa.
fn regole() -> String {
    let mut filtri = vec![".*".to_string()];
    for host in ["localhost", r"127\\.0\\.0\\.1", r"\\[::1\\]"] {
        for porta in ["", ":[0-9]+"] {
            for fine in ["[/?#]", "$"] {
                filtri.push(format!("^https?://{host}{porta}{fine}"));
            }
        }
    }
    filtri.extend(["^file:", "^about:", "^data:", "^blob:"].map(String::from));
    let voci: Vec<String> = filtri
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let azione = if i == 0 { "block" } else { "ignore-previous-rules" };
            format!(r#"{{"trigger":{{"url-filter":"{f}"}},"action":{{"type":"{azione}"}}}}"#)
        })
        .collect();
    format!("[{}]", voci.join(","))
}

#[derive(Clone)]
pub struct VistaWeb {
    vista: NativeView,
    oggetto: Retained<AnyObject>,
    _delegato: Retained<AnyObject>,
    app: gpui::AsyncApp,
    /// Le regole sono attive: si può caricare.
    pronta: Rc<Cell<bool>>,
    /// Indirizzo chiesto prima che le regole fossero pronte.
    in_attesa: Rc<RefCell<Option<String>>>,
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
            let (pronta, in_attesa) = (Rc::new(Cell::new(false)), Rc::new(RefCell::new(None::<String>)));
            // Le regole si compilano in sottofondo; fino ad allora non si carica nulla, e se la
            // compilazione fallisce non si caricherà mai.
            let fine = {
                let (vista, pronta, in_attesa) = (vista.clone(), pronta.clone(), in_attesa.clone());
                RcBlock::new(move |lista: *mut AnyObject, _errore: *mut AnyObject| {
                    if lista.is_null() {
                        *RIFIUTATO.lock().unwrap() = Some("regole della vista web non compilate: pagina non caricata".into());
                        return;
                    }
                    let conf: *mut AnyObject = msg_send![&*vista, configuration];
                    let utente: *mut AnyObject = msg_send![conf, userContentController];
                    let _: () = msg_send![utente, addContentRuleList: lista];
                    pronta.set(true);
                    if let Some(u) = in_attesa.borrow_mut().take() {
                        carica(&vista, &u);
                    }
                })
            };
            let negozio: *mut AnyObject = msg_send![class!(WKContentRuleListStore), defaultStore];
            let _: () = msg_send![
                negozio,
                compileContentRuleListForIdentifier: &*ns_string(c"regia-mockup-solo-locali"),
                encodedContentRuleList: &*ns_string(&std::ffi::CString::new(regole()).expect("senza zeri")),
                completionHandler: &*fine
            ];
            VistaWeb { vista: nativa, oggetto: vista, _delegato: delegato, app: cx.to_async(), pronta, in_attesa }
        }
    }

    /// L'azione resta di Jarvis CCode anche quando la tastiera è nella pagina.
    pub fn riserva<A: gpui::Action>(&self) {
        self.vista.reserve_action::<A>();
    }

    /// La pagina da mettere nel pannello.
    pub fn elemento(&self) -> AnyElement {
        self.vista.clone().into_any_element()
    }

    /// Nelle prove aspetta le regole e il caricamento della prima pagina.
    #[cfg(feature = "foto")]
    pub fn caricata(&self) -> bool {
        // SAFETY: WKWebView viva sul thread principale.
        unsafe {
            let url: *mut AnyObject = msg_send![&*self.oggetto, URL];
            let caricando: bool = msg_send![&*self.oggetto, isLoading];
            self.pronta.get() && !url.is_null() && !caricando
        }
    }

    /// Fotografa la pagina in vista, anche se il pannello si chiude subito.
    pub fn fotografa(&self, percorso: PathBuf, fatto: impl FnOnce(bool) + 'static) {
        // Ogni scatto tiene la sua copia della WKWebView e del delegato. Solo il primo
        // fra WebKit e il timer la rilascia e chiama `fatto`, sul thread principale.
        let attesa = Rc::new(Cell::new(Some((self.clone(), fatto))));
        let scadenza = attesa.clone();
        let limite = self.app.background_executor().timer(std::time::Duration::from_secs(3));
        self.app.spawn(async move |_| {
            limite.await;
            if let Some((_vista, fatto)) = scadenza.take() {
                fatto(false);
            }
        })
        .detach();
        let fine = RcBlock::new(move |immagine: *mut AnyObject, errore: *mut AnyObject| {
            let Some((_vista, fatto)) = attesa.take() else { return };
            // SAFETY: WebKit passa una NSImage viva per tutta la chiamata oppure nil.
            let immagine = unsafe { immagine.as_ref() };
            fatto(errore.is_null() && immagine.and_then(|i| salva_png(i, &percorso)).is_some());
        });
        // SAFETY: configurazione nil per fotografare la parte visibile, blocco copiato da WebKit.
        unsafe {
            let _: () = msg_send![
                &*self.oggetto,
                takeSnapshotWithConfiguration: std::ptr::null::<AnyObject>(),
                completionHandler: &*fine
            ];
        }
    }

    /// Apre la variante di un mockup della sessione in `cartella`.
    pub fn mostra(&self, indirizzo: &str, cartella: PathBuf) {
        *CARTELLA.lock().unwrap() = Some(cartella);
        if self.pronta.get() {
            carica(&self.oggetto, indirizzo);
        } else {
            *self.in_attesa.borrow_mut() = Some(indirizzo.to_string());
        }
    }
}

/// Apre un indirizzo nel browser predefinito (dopo il clic dell'utente, solo http(s)).
pub fn apri_nel_browser(indirizzo: &str) {
    if crate::mockup::apribile_nel_browser(indirizzo) {
        sistema::link::apri_nel_browser(indirizzo);
    }
}

/// Carica un indirizzo passando dal delegato. I file si aprono con accesso in lettura alla sola
/// cartella della sessione.
fn carica(vista: &AnyObject, indirizzo: &str) {
    let Ok(c) = std::ffi::CString::new(indirizzo) else { return };
    // SAFETY: classi di Foundation e WebKit, sul thread principale.
    unsafe {
        let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*ns_string(&c)];
        if url.is_null() {
            *RIFIUTATO.lock().unwrap() = Some(indirizzo.to_string());
            return;
        }
        if indirizzo.starts_with("file://") {
            let cartella = CARTELLA.lock().unwrap().clone().unwrap_or_default();
            let Ok(cc) = std::ffi::CString::new(cartella.to_string_lossy().into_owned()) else { return };
            let radice: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*ns_string(&cc), isDirectory: true];
            let _: *mut AnyObject = msg_send![vista, loadFileURL: url, allowingReadAccessToURL: radice];
        } else {
            let richiesta: *mut AnyObject = msg_send![class!(NSURLRequest), requestWithURL: url];
            let _: *mut AnyObject = msg_send![vista, loadRequest: richiesta];
        }
    }
}

/// Da NSImage a PNG. Ogni passaggio può restituire nil.
fn salva_png(immagine: &AnyObject, percorso: &Path) -> Option<()> {
    const PNG: usize = 4;
    // SAFETY: AppKit riceve una NSImage. Il NSData finale resta vivo finché si usano i byte.
    unsafe {
        let tiff: Option<Retained<AnyObject>> = msg_send![immagine, TIFFRepresentation];
        let bitmap: Option<Retained<AnyObject>> = msg_send![class!(NSBitmapImageRep), imageRepWithData: &*tiff?];
        let proprieta: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionary];
        let png: Option<Retained<AnyObject>> = msg_send![&*bitmap?, representationUsingType: PNG, properties: &*proprieta];
        let png = png?;
        let n: usize = msg_send![&*png, length];
        let dati: *const std::ffi::c_void = msg_send![&*png, bytes];
        if n == 0 || dati.is_null() {
            return None;
        }
        crate::foto_mockup::scrivi(percorso, std::slice::from_raw_parts(dati.cast(), n)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immagine_del_mockup_in_png() {
        use base64::Engine as _;
        let d = tempfile::tempdir().unwrap();
        let foto = d.path().join("prova.png");
        // Un pixel per provare la conversione di AppKit senza aprire una finestra.
        let pixel = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
            .unwrap();
        // SAFETY: NSData copia i byte, l'immagine resta viva per tutta la conversione.
        objc2::rc::autoreleasepool(|_| unsafe {
            let dati: Retained<AnyObject> = msg_send![
                class!(NSData), dataWithBytes: pixel.as_ptr().cast::<std::ffi::c_void>(), length: pixel.len()
            ];
            let immagine: Allocated<AnyObject> = msg_send![class!(NSImage), alloc];
            let immagine: Retained<AnyObject> = msg_send![immagine, initWithData: &*dati];
            assert!(salva_png(&immagine, &foto).is_some());
        });
        assert!(std::fs::read(&foto).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(sistema::file::bit(&foto), 0o600);
    }

    #[test]
    fn regole_ancorate() {
        let v: serde_json::Value = serde_json::from_str(&super::regole()).unwrap();
        let v = v.as_array().unwrap();
        assert_eq!(v[0]["action"]["type"], "block");
        for r in &v[1..] {
            let f = r["trigger"]["url-filter"].as_str().unwrap();
            assert_eq!(r["action"]["type"], "ignore-previous-rules");
            if f.starts_with("^http") {
                assert!(f.ends_with("[/?#]") || f.ends_with('$'), "{f}");
                assert!(!f.contains("|") && !f.contains('@'), "{f}");
            }
        }
        assert_eq!(v.len(), 1 + 12 + 4);
    }
}
