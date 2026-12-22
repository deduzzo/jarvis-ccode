//! Vista web (WKWebView) dei mockup, con archivio temporaneo e navigazione solo locale, e delle
//! pagine aperte da un link, che vanno in rete e ricordano gli accessi dell'utente.
//! La finestra legge e imposta lo scorrimento senza script permanenti né canali verso l'app.
use std::{
    cell::{Cell, RefCell},
    ffi::{CStr, c_char},
    path::{Path, PathBuf},
    ptr::NonNull,
    rc::Rc,
};

use block2::{Block, RcBlock};
use gpui::{AnyElement, IntoElement, NativeView, Window};
use objc2::{
    AnyThread, DefinedClass, class, define_class,
    encode::{Encode, Encoding},
    msg_send,
    rc::{Allocated, Retained, Weak},
    runtime::{AnyObject, NSObject},
};

#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}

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

/// L'indirizzo di una richiesta o di una vista web.
fn indirizzo_di(oggetto: &AnyObject) -> String {
    // SAFETY: NSURLRequest e WKWebView espongono entrambe URL.
    unsafe {
        let url: *mut AnyObject = msg_send![oggetto, URL];
        if url.is_null() {
            return String::new();
        }
        testo(msg_send![url, absoluteString])
    }
}

/// Ogni delegato conserva i dati di una sola vista.
#[derive(Default)]
struct Navigazione {
    cartella: RefCell<PathBuf>,
    /// Una pagina aperta da un link: può andare su ogni sito.
    in_rete: bool,
    rifiutato: Cell<Option<String>>,
    pronta: Cell<bool>,
    in_attesa: Cell<Option<String>>,
}

define_class!(
    // SAFETY: NSObject non richiede inizializzazioni speciali.
    #[unsafe(super(NSObject))]
    #[name = "RegiaDelegatoNavigazione"]
    #[ivars = Navigazione]
    struct Delegato;

    impl Delegato {
        // SAFETY: WebKit passa un WKNavigationAction vivo e il blocco di risposta.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decidi(&self, _vista: &AnyObject, azione: &AnyObject, risposta: &Block<dyn Fn(isize)>) {
            const ANNULLA: isize = 0;
            const CONSENTI: isize = 1;
            let richiesta: Retained<AnyObject> = unsafe { msg_send![azione, request] };
            let ammessa = self.consenti(&indirizzo_di(&richiesta));
            risposta.call((if ammessa { CONSENTI } else { ANNULLA },));
        }

        // SAFETY: firma di WKNavigationDelegate; l'errore è un NSError vivo.
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn non_caricata(&self, _vista: &AnyObject, _navigazione: *mut AnyObject, errore: &AnyObject) {
            // NSURLErrorCancelled e «caricamento interrotto dalle regole»: non sono guasti.
            let codice: isize = unsafe { msg_send![errore, code] };
            if self.ivars().in_rete && !matches!(codice, -999 | 102) {
                let motivo = testo(unsafe { msg_send![errore, localizedDescription] });
                self.ivars().rifiutato.set(Some(format!("Pagina non caricata: {motivo}")));
            }
        }

        // SAFETY: firma di WKUIDelegate; `nil` vuol dire che non si apre un'altra vista.
        #[unsafe(method(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn finestra_nuova(&self, vista: &AnyObject, _conf: &AnyObject, azione: &AnyObject, _misure: &AnyObject) -> *mut AnyObject {
            // Una pagina che ne apre un'altra resta in questa vista, mai in una finestra fuori controllo.
            unsafe {
                let richiesta: Retained<AnyObject> = msg_send![azione, request];
                if sistema::link::apribile(&indirizzo_di(&richiesta)) {
                    let _: *mut AnyObject = msg_send![vista, loadRequest: &*richiesta];
                }
            }
            std::ptr::null_mut()
        }
    }
);

impl Delegato {
    fn nuovo(in_rete: bool) -> Retained<Self> {
        let d = Self::alloc().set_ivars(Navigazione { in_rete, ..Default::default() });
        // SAFETY: inizializzazione di NSObject.
        unsafe { msg_send![super(d), init] }
    }

    fn consenti(&self, indirizzo: &str) -> bool {
        if self.ivars().in_rete {
            // Mai file del Mac né indirizzi che aprono altre app.
            let ammessa = sistema::link::apribile(indirizzo) || ["about:", "blob:"].iter().any(|s| indirizzo.starts_with(s));
            if !ammessa {
                self.ivars().rifiutato.set(Some(format!("Bloccato: {indirizzo}")));
            }
            return ammessa;
        }
        let ammessa = crate::mockup::navigazione_ammessa(indirizzo, &self.ivars().cartella.borrow());
        if !ammessa {
            self.ivars().rifiutato.set(Some(indirizzo.to_owned()));
        }
        ammessa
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
    delegato: Retained<Delegato>,
    app: gpui::AsyncApp,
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
            let delegato = Delegato::nuovo(false);
            // Il delegato è debole in WebKit: lo tiene la vista.
            let _: () = msg_send![&*vista, setNavigationDelegate: &*delegato];
            let no: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: false];
            let _: () = msg_send![&*vista, setValue: &*no, forKey: &*ns_string(c"drawsBackground")];
            let nativa = NativeView::new(NonNull::from(&*vista).cast(), window, cx).expect("le finestre macOS ospitano viste native");
            // Le regole si compilano in sottofondo; fino ad allora non si carica nulla, e se la
            // compilazione fallisce non si caricherà mai.
            let fine = {
                let (vista, delegato) = (vista.clone(), Weak::from_retained(&delegato));
                RcBlock::new(move |lista: *mut AnyObject, _errore: *mut AnyObject| {
                    let Some(delegato) = delegato.load() else { return };
                    let dati = delegato.ivars();
                    if lista.is_null() {
                        dati.rifiutato.set(Some("regole della vista web non compilate: pagina non caricata".into()));
                        return;
                    }
                    let conf: *mut AnyObject = msg_send![&*vista, configuration];
                    let utente: *mut AnyObject = msg_send![conf, userContentController];
                    let _: () = msg_send![utente, addContentRuleList: lista];
                    dati.pronta.set(true);
                    if let Some(u) = dati.in_attesa.take() {
                        carica(&vista, &u, dati);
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
            VistaWeb { vista: nativa, oggetto: vista, delegato, app: cx.to_async() }
        }
    }

    /// Una vista per le pagine aperte da un link. Gli accessi ai siti restano salvati per l'app,
    /// separati dai mockup. `None` se questa finestra non può ospitarla.
    pub fn pagina<V: 'static>(window: &mut Window, cx: &mut gpui::Context<V>) -> Option<Self> {
        // SAFETY: classi di WebKit, chiamate solo sul thread principale.
        unsafe {
            let principale: bool = msg_send![class!(NSThread), isMainThread];
            // Le prove girano su altri thread e non devono toccare gli accessi salvati.
            if !principale || cfg!(test) {
                return None;
            }
            let conf: Retained<AnyObject> = msg_send![class!(WKWebViewConfiguration), new];
            let archivio: *mut AnyObject = msg_send![class!(WKWebsiteDataStore), defaultDataStore];
            let _: () = msg_send![&*conf, setWebsiteDataStore: archivio];
            let vista: Allocated<AnyObject> = msg_send![class!(WKWebView), alloc];
            let vista: Retained<AnyObject> = msg_send![
                vista,
                initWithFrame: Riquadro { x: 0., y: 0., w: 800., h: 600. },
                configuration: &*conf
            ];
            let delegato = Delegato::nuovo(true);
            let _: () = msg_send![&*vista, setNavigationDelegate: &*delegato];
            let _: () = msg_send![&*vista, setUIDelegate: &*delegato];
            let _: () = msg_send![&*vista, setAllowsBackForwardNavigationGestures: true];
            // Niente regole da compilare: si può caricare subito.
            delegato.ivars().pronta.set(true);
            let nativa = NativeView::new(NonNull::from(&*vista).cast(), window, cx).ok()?;
            Some(VistaWeb { vista: nativa, oggetto: vista, delegato, app: cx.to_async() })
        }
    }

    pub fn indietro(&self) {
        // SAFETY: WKWebView viva sul thread principale; senza cronologia non fa niente.
        let _: *mut AnyObject = unsafe { msg_send![&*self.oggetto, goBack] };
    }

    pub fn avanti(&self) {
        // SAFETY: come sopra.
        let _: *mut AnyObject = unsafe { msg_send![&*self.oggetto, goForward] };
    }

    pub fn ricarica(&self) {
        // SAFETY: come sopra.
        let _: *mut AnyObject = unsafe { msg_send![&*self.oggetto, reload] };
    }

    /// ⌘C, ⌘V, ⌘X e ⌘A nella pagina. `false` se il tasto non è uno di questi.
    pub fn modifica(&self, tasto: &str) -> bool {
        let nessuno: *mut AnyObject = std::ptr::null_mut();
        // SAFETY: azioni standard di AppKit, che WKWebView realizza, con mittente nil.
        unsafe {
            match tasto {
                "c" => { let _: () = msg_send![&*self.oggetto, copy: nessuno]; }
                "v" => { let _: () = msg_send![&*self.oggetto, paste: nessuno]; }
                "x" => { let _: () = msg_send![&*self.oggetto, cut: nessuno]; }
                "a" => { let _: () = msg_send![&*self.oggetto, selectAll: nessuno]; }
                _ => return false,
            }
        }
        true
    }

    /// L'ultimo indirizzo rifiutato dalla vista web, una volta sola.
    pub fn rifiutato(&self) -> Option<String> {
        self.delegato.ivars().rifiutato.take()
    }

    /// L'azione resta di Jarvis CCode anche quando la tastiera è nella pagina.
    pub fn riserva<A: gpui::Action>(&self) {
        self.vista.reserve_action::<A>();
    }

    /// La pagina da mettere nel pannello.
    pub fn elemento(&self) -> AnyElement {
        self.vista.clone().into_any_element()
    }

    /// Le regole sono attive e la pagina ha finito di caricarsi.
    pub fn caricata(&self) -> bool {
        // SAFETY: WKWebView viva sul thread principale.
        unsafe {
            let url: *mut AnyObject = msg_send![&*self.oggetto, URL];
            let caricando: bool = msg_send![&*self.oggetto, isLoading];
            self.delegato.ivars().pronta.get() && !url.is_null() && !caricando
        }
    }

    /// L'indirizzo effettivo, anche dopo una navigazione interna.
    pub fn indirizzo(&self) -> String {
        indirizzo_di(&self.oggetto)
    }

    /// Controlla la pagina corrente, anche dopo una navigazione interna.
    pub fn sincronizzabile(&self) -> bool {
        self.caricata() && crate::mockup::sincronizzabile(&self.indirizzo(), &self.delegato.ivars().cartella.borrow())
    }

    /// La posizione proporzionale, solo se la pagina può scorrere.
    pub fn posizione(&self) -> futures::channel::oneshot::Receiver<Option<f64>> {
        let (manda, ricevi) = futures::channel::oneshot::channel();
        let manda = Cell::new(Some(manda));
        let fine = RcBlock::new(move |risultato: *mut AnyObject, errore: *mut AnyObject| {
            let Some(manda) = manda.take() else { return };
            // SAFETY: WebKit tiene vivo il risultato, se c'è, fino al ritorno.
            let valore = unsafe { risultato.as_ref() }.filter(|_| errore.is_null()).and_then(posizione_valida);
            let _ = manda.send(valore);
        });
        self.valuta(
            c"document.documentElement.scrollHeight <= innerHeight ? null : scrollY / Math.max(1, document.documentElement.scrollHeight - innerHeight)",
            Some(&fine),
        );
        ricevi
    }

    /// Nello script entra soltanto un numero formattato dalla finestra.
    pub fn scorri(&self, p: f64) {
        if !p.is_finite() {
            return;
        }
        let p = p.clamp(0., 1.);
        let script = format!("window.scrollTo(0, {p} * Math.max(0, document.documentElement.scrollHeight - innerHeight))");
        self.valuta(&std::ffi::CString::new(script).expect("senza zeri"), None);
    }

    fn valuta(&self, script: &CStr, fine: Option<&Block<dyn Fn(*mut AnyObject, *mut AnyObject)>>) {
        if self.sincronizzabile() {
            // SAFETY: WebKit copia il blocco facoltativo sul thread principale.
            unsafe {
                let _: () = msg_send![&*self.oggetto, evaluateJavaScript: &*ns_string(script), completionHandler: fine];
            }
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
        let dati = self.delegato.ivars();
        dati.cartella.replace(cartella);
        if dati.pronta.get() {
            carica(&self.oggetto, indirizzo, dati);
        } else {
            dati.in_attesa.set(Some(indirizzo.to_owned()));
        }
    }
}

/// Anche i booleani arrivano come NSNumber, ma non sono posizioni.
fn posizione_valida(valore: &AnyObject) -> Option<f64> {
    // SAFETY: si legge doubleValue solo da un NSNumber.
    unsafe {
        let numero: bool = msg_send![valore, isKindOfClass: class!(NSNumber)];
        let booleano: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: false];
        if !numero || valore.class() == booleano.class() {
            return None;
        }
        let p: f64 = msg_send![valore, doubleValue];
        p.is_finite().then(|| p.clamp(0., 1.))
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
fn carica(vista: &AnyObject, indirizzo: &str, dati: &Navigazione) {
    let Ok(c) = std::ffi::CString::new(indirizzo) else { return };
    // SAFETY: classi di Foundation e WebKit, sul thread principale.
    unsafe {
        let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*ns_string(&c)];
        if url.is_null() {
            dati.rifiutato.set(Some(indirizzo.to_owned()));
            return;
        }
        if indirizzo.starts_with("file://") {
            let cartella = dati.cartella.borrow();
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
    fn ogni_delegato_tiene_la_sua_cartella_e_i_suoi_rifiuti() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let file = a.path().join("pagina.html");
        std::fs::write(&file, "prova").unwrap();
        let url = format!("file://{}", file.display());
        let primo = Delegato::nuovo(false);
        let secondo = Delegato::nuovo(false);
        primo.ivars().cartella.replace(a.path().to_owned());
        secondo.ivars().cartella.replace(b.path().to_owned());
        assert!(primo.consenti(&url));
        assert!(!secondo.consenti(&url));
        assert_eq!(primo.ivars().rifiutato.take(), None);
        assert_eq!(secondo.ivars().rifiutato.take(), Some(url));
    }

    #[test]
    fn una_pagina_in_rete_non_apre_file_ne_altre_app() {
        let d = Delegato::nuovo(true);
        for url in ["https://claude.ai/artifact/X", "http://localhost:3000/", "about:blank", "blob:https://a.it/1"] {
            assert!(d.consenti(url), "{url}");
        }
        assert_eq!(d.ivars().rifiutato.take(), None);
        for url in ["file:///etc/passwd", "mailto:a@b.it", "itms-apps://x", "javascript:alert(1)", "data:text/html,x"] {
            assert!(!d.consenti(url), "{url}");
            assert_eq!(d.ivars().rifiutato.take(), Some(format!("Bloccato: {url}")));
        }
    }

    #[test]
    fn posizione_solo_numeri_finiti_fra_zero_e_uno() {
        // SAFETY: Foundation mantiene vivi i valori per la durata della prova.
        objc2::rc::autoreleasepool(|_| unsafe {
            for (p, atteso) in [
                (0.25, Some(0.25)), (-0.1, Some(0.)), (1.1, Some(1.)),
                (f64::NAN, None), (f64::INFINITY, None), (f64::NEG_INFINITY, None),
            ] {
                let n: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithDouble: p];
                assert_eq!(posizione_valida(&n), atteso);
            }
            let si: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: true];
            assert_eq!(posizione_valida(&si), None);
            assert_eq!(posizione_valida(&ns_string(c"0.25")), None);
        });
    }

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
