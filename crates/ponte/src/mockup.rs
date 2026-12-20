//! Le pagine dei mockup verso il telefono. Il ponte non è un proxy: serve solo le varianti di un
//! mockup **aperto adesso**, già approvate sul Mac (`protocollo::indirizzo_locale`), solo con
//! `GET`, verso `127.0.0.1`/`[::1]` sulla porta della variante o i file accanto a quello della
//! variante dentro la cartella della sessione. Nessun redirect si segue; nessun altro host o porta.

use protocollo::telefono::{ChiestaMockup, MOCKUP_CORPO_MAX, TestaMockup};
use protocollo::Variante;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Quanto si aspetta un server di sviluppo locale.
const ATTESA: Duration = Duration::from_secs(15);
/// Il percorso più lungo accettato.
const PERCORSO_MAX: usize = 2048;

/// Dove va davvero una pagina chiesta dal telefono.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bersaglio {
    /// `url` punta sempre a un indirizzo di loopback; `host` è l'intestazione `Host` originale.
    Http { url: String, host: String },
    File(PathBuf),
    /// L'inizio della variante: il telefono ci va con un 302.
    Inizio(String),
}

/// `%XX` in byte; `None` se malformato o non UTF-8.
fn decodifica(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            v.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            v.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(v).ok()
}

/// I segmenti del percorso, decodificati; errore per tutto ciò che potrebbe uscire dalla
/// variante (`..`, `.`, barre codificate, controllo, `\`).
fn segmenti(percorso: &str) -> Result<Vec<String>, String> {
    let no = || Err("percorso non ammesso".to_string());
    if percorso.len() > PERCORSO_MAX
        || !percorso.starts_with('/')
        || percorso.starts_with("//")
        || !percorso.bytes().all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'#')
    {
        return no();
    }
    let solo = percorso.split('?').next().unwrap_or_default();
    let mut v = Vec::new();
    for s in solo.split('/').skip(1) {
        let Some(d) = decodifica(s) else { return no() };
        if d == ".." || d == "." || d.contains(['/', '\\', '\0']) || d.chars().any(char::is_control) {
            return no();
        }
        if !d.is_empty() {
            v.push(d);
        }
    }
    Ok(v)
}

/// Ospite e porta di un indirizzo `http://` di loopback: (indirizzo IP da usare, `Host`).
fn loopback(url: &str) -> Result<(String, String, String), String> {
    let resto = url.strip_prefix("http://").ok_or("solo http")?;
    let fine = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let (autorita, dopo) = resto.split_at(fine);
    let (host, porta) = match autorita.strip_prefix("[::1]") {
        Some(p) => ("[::1]", p),
        None => match autorita.split_once(':') {
            Some((h, _)) => (h, &autorita[h.len()..]),
            None => (autorita, ""),
        },
    };
    let porta = match porta.strip_prefix(':') {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse::<u16>().map_err(|_| "porta non valida")?,
        Some(_) => return Err("porta non valida".into()),
        None => 80,
    };
    let ip = match host {
        "localhost" | "127.0.0.1" => "127.0.0.1",
        "[::1]" => "[::1]",
        _ => return Err("indirizzo non locale".into()),
    };
    let inizio = dopo.split('#').next().unwrap_or_default();
    let inizio = if inizio.is_empty() || inizio.starts_with('?') { format!("/{inizio}") } else { inizio.to_string() };
    Ok((format!("{ip}:{porta}"), format!("{host}:{porta}"), inizio))
}

/// Dove porta `percorso` dentro la variante `v` della sessione in `cartella`; errore per tutto
/// ciò che non è la variante stessa o un file accanto a lei.
pub fn bersaglio(v: &Variante, cartella: &Path, percorso: &str) -> Result<Bersaglio, String> {
    // Di nuovo lo stesso controllo del custode e della finestra.
    protocollo::indirizzo_locale(&v.url, cartella)?;
    if v.url.starts_with("https://") {
        return Err("le varianti https non si aprono dal telefono".into());
    }
    if v.url.starts_with("http://") {
        let (ip, host, inizio) = loopback(&v.url)?;
        if percorso.is_empty() {
            return Ok(Bersaglio::Inizio(inizio));
        }
        segmenti(percorso)?;
        return Ok(Bersaglio::Http { url: format!("http://{ip}{percorso}"), host });
    }
    // file://: la variante e i file accanto a lei (stessa cartella o sotto), dentro la sessione.
    let p = v.url.strip_prefix("file://").ok_or("indirizzo non ammesso")?;
    let p = p.split(['?', '#']).next().unwrap_or_default();
    let base = PathBuf::from(decodifica(p).ok_or("indirizzo non ammesso")?).canonicalize().map_err(|_| "file della variante non trovato")?;
    let nome = base.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("file della variante non valido")?;
    if percorso.is_empty() {
        return Ok(Bersaglio::Inizio(format!("/{}", codifica(&nome))));
    }
    let dir = base.parent().ok_or("file della variante non valido")?;
    let mut f = dir.to_path_buf();
    for s in segmenti(percorso)? {
        // Niente file nascosti (.env, .git…) da una variante file.
        if s.starts_with('.') {
            return Err("file nascosto".into());
        }
        f.push(s);
    }
    let vero = f.canonicalize().map_err(|_| "file non trovato")?;
    let radice = cartella.canonicalize().map_err(|_| "cartella della sessione non trovata")?;
    if !vero.starts_with(dir) || !vero.starts_with(&radice) || !vero.is_file() {
        return Err("file fuori dalla variante".into());
    }
    // Solo i tipi di una pagina web: niente file qualsiasi accanto alla variante.
    if tipo_file(&vero) == "application/octet-stream" {
        return Err("tipo di file non servito".into());
    }
    Ok(Bersaglio::File(vero))
}

/// Un nome di file in un percorso: tutto ciò che non è innocuo in `%XX`.
fn codifica(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Il tipo di un file dall'estensione.
pub fn tipo_file(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("txt" | "md") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Il client per i server locali: niente redirect, niente proxy di sistema, tempo limitato.
pub fn client() -> Result<reqwest::Client, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).no_proxy().timeout(ATTESA).build().map_err(|e| format!("client dei mockup: {e}"))
}

fn errore(stato: u16, m: &str) -> (TestaMockup, Vec<u8>) {
    (TestaMockup { stato, tipo: "text/plain; charset=utf-8".into(), lunghezza: m.len() as u64, posizione: None }, m.as_bytes().to_vec())
}

/// La risposta a una pagina chiesta, già controllata: intestazione e corpo.
pub async fn rispondi(web: &reqwest::Client, v: &Variante, cartella: &Path, c: &ChiestaMockup) -> (TestaMockup, Vec<u8>) {
    match bersaglio(v, cartella, &c.percorso) {
        Err(e) => errore(403, &e),
        Ok(Bersaglio::Inizio(p)) => (TestaMockup { stato: 302, tipo: String::new(), lunghezza: 0, posizione: Some(p) }, Vec::new()),
        Ok(Bersaglio::File(f)) => match std::fs::metadata(&f) {
            Ok(m) if m.len() > MOCKUP_CORPO_MAX => errore(413, "file troppo grande"),
            Ok(_) => match std::fs::read(&f) {
                Ok(b) => (TestaMockup { stato: 200, tipo: tipo_file(&f).into(), lunghezza: b.len() as u64, posizione: None }, b),
                Err(_) => errore(404, "file illeggibile"),
            },
            Err(_) => errore(404, "file non trovato"),
        },
        Ok(Bersaglio::Http { url, host }) => {
            let r = match web.get(&url).header(reqwest::header::HOST, host.clone()).send().await {
                Ok(r) => r,
                Err(_) => return errore(502, "il server del mockup sul Mac non risponde"),
            };
            let stato = r.status().as_u16();
            let tipo = r.headers().get(reqwest::header::CONTENT_TYPE).and_then(|t| t.to_str().ok()).unwrap_or("application/octet-stream").to_string();
            if (300..400).contains(&stato) {
                // Solo verso la stessa variante: un percorso, o lo stesso indirizzo di prima.
                let dove = r.headers().get(reqwest::header::LOCATION).and_then(|l| l.to_str().ok()).unwrap_or_default();
                let stesso = [format!("http://{host}"), format!("http://{}", host.replace("localhost", "127.0.0.1"))];
                let percorso = stesso.iter().find_map(|o| dove.strip_prefix(o.as_str())).unwrap_or(dove);
                return match segmenti(percorso) {
                    Ok(_) => (TestaMockup { stato, tipo: String::new(), lunghezza: 0, posizione: Some(percorso.to_string()) }, Vec::new()),
                    Err(_) => errore(502, "il mockup rimanda fuori dalla variante"),
                };
            }
            let mut corpo = Vec::new();
            let mut r = r;
            loop {
                match r.chunk().await {
                    Ok(Some(b)) => {
                        if corpo.len() as u64 + b.len() as u64 > MOCKUP_CORPO_MAX {
                            return errore(413, "pagina troppo grande");
                        }
                        corpo.extend_from_slice(&b);
                    }
                    Ok(None) => break,
                    Err(_) => return errore(502, "il server del mockup si è interrotto"),
                }
            }
            (TestaMockup { stato, tipo, lunghezza: corpo.len() as u64, posizione: None }, corpo)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(url: &str) -> Variante {
        Variante { nome: "A".into(), url: url.into() }
    }

    #[test]
    fn http_solo_loopback_e_stessa_porta() {
        let d = tempfile::tempdir().unwrap();
        let v = http("http://localhost:5173/varianti/a.html?x=1");
        assert_eq!(bersaglio(&v, d.path(), ""), Ok(Bersaglio::Inizio("/varianti/a.html?x=1".into())));
        assert_eq!(
            bersaglio(&v, d.path(), "/assets/app.js?v=2"),
            Ok(Bersaglio::Http { url: "http://127.0.0.1:5173/assets/app.js?v=2".into(), host: "localhost:5173".into() })
        );
        assert_eq!(bersaglio(&http("http://[::1]:8080"), d.path(), ""), Ok(Bersaglio::Inizio("/".into())));
        assert_eq!(
            bersaglio(&http("http://127.0.0.1"), d.path(), "/"),
            Ok(Bersaglio::Http { url: "http://127.0.0.1:80/".into(), host: "127.0.0.1:80".into() })
        );
        // Varianti mai approvate dal Mac: rifiutate anche se arrivassero.
        for u in ["http://example.com/", "http://localhost.example.com/", "http://127.0.0.1@evil/", "http://[::1]x80/", "ftp://localhost/"] {
            assert!(bersaglio(&http(u), d.path(), "/").is_err(), "{u}");
        }
        assert!(bersaglio(&http("https://localhost:5173/"), d.path(), "/").is_err());
    }

    #[test]
    fn percorsi_che_escono_rifiutati() {
        let d = tempfile::tempdir().unwrap();
        let v = http("http://localhost:5173/");
        for p in [
            "x",
            "//evil.example/",
            "/../etc/passwd",
            "/a/%2e%2e/b",
            "/a/%2E%2E/b",
            "/a%2fb",
            "/a\\b",
            "/a/./b",
            "/a#b",
            "/a b",
            "/a\u{7}",
            "/%00",
            "/%zz",
            "/é",
        ] {
            assert!(bersaglio(&v, d.path(), p).is_err(), "{p:?}");
        }
        assert!(bersaglio(&v, d.path(), &format!("/{}", "a".repeat(PERCORSO_MAX))).is_err());
        // Un host o una porta nel percorso non cambiano dove si va.
        let Ok(Bersaglio::Http { url, .. }) = bersaglio(&v, d.path(), "/@evil.example:80/x") else { panic!() };
        assert!(url.starts_with("http://127.0.0.1:5173/"), "{url}");
    }

    #[test]
    fn file_solo_accanto_alla_variante() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().join("progetto");
        std::fs::create_dir_all(s.join("mock/css")).unwrap();
        std::fs::write(s.join("mock/a b.html"), "<h1>A</h1>").unwrap();
        std::fs::write(s.join("mock/css/x.css"), "h1{}").unwrap();
        std::fs::write(s.join("segreto.txt"), "no").unwrap();
        std::fs::write(d.path().join("fuori.txt"), "no").unwrap();
        let url = format!("file://{}", s.join("mock/a%20b.html").display());
        let v = Variante { nome: "A".into(), url };
        assert_eq!(bersaglio(&v, &s, ""), Ok(Bersaglio::Inizio("/a%20b.html".into())));
        assert_eq!(bersaglio(&v, &s, "/a%20b.html"), Ok(Bersaglio::File(s.join("mock/a b.html").canonicalize().unwrap())));
        assert_eq!(bersaglio(&v, &s, "/css/x.css?v=1"), Ok(Bersaglio::File(s.join("mock/css/x.css").canonicalize().unwrap())));
        assert!(bersaglio(&v, &s, "/../segreto.txt").is_err());
        assert!(bersaglio(&v, &s, "/%2e%2e/segreto.txt").is_err());
        assert!(bersaglio(&v, &s, "/css").is_err(), "una cartella non è una pagina");
        std::fs::write(s.join("mock/.env"), "SEGRETO=1").unwrap();
        std::fs::write(s.join("mock/chiave.pem"), "no").unwrap();
        assert!(bersaglio(&v, &s, "/.env").is_err(), "niente file nascosti");
        assert!(bersaglio(&v, &s, "/chiave.pem").is_err(), "solo tipi web");
        // Un collegamento che porta fuori dalla variante.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(d.path().join("fuori.txt"), s.join("mock/link.txt")).unwrap();
            assert!(bersaglio(&v, &s, "/link.txt").is_err());
        }
        // Una variante file fuori dalla sessione non vale.
        let fuori = Variante { nome: "B".into(), url: format!("file://{}", d.path().join("fuori.txt").display()) };
        assert!(bersaglio(&fuori, &s, "").is_err());
    }

    #[test]
    fn tipi() {
        assert_eq!(tipo_file(Path::new("a.HTML")), "text/html; charset=utf-8");
        assert_eq!(tipo_file(Path::new("a.woff2")), "font/woff2");
        assert_eq!(tipo_file(Path::new("a")), "application/octet-stream");
    }
}
