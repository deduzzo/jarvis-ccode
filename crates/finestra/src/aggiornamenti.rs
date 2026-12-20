//! Aggiornamento automatico da GitHub: Jarvis CCode guarda l'ultima release del suo repository, e se è
//! più nuova la propone. Su conferma la scarica, ne verifica lo sha256, controlla che sia davvero
//! Jarvis CCode, e la mette al posto di quella in uso con un piccolo script che aspetta l'uscita della
//! finestra, ferma il custode (le sessioni riprendono da sole), sostituisce l'app e la riapre.
//!
//! Su Linux e Windows, per ora, la release si propone solo se contiene il pacchetto di quel sistema
//! (`pacchetto`), e il clic apre la sua pagina su GitHub: la sostituzione automatica (AppImage,
//! cartella in `%LOCALAPPDATA%`) non c'è ancora, e senza firma su Windows non sarebbe verificabile.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// L'ultima release, dall'API di GitHub. `REGIA_AGGIORNAMENTI` la sostituisce (prove).
pub const URL_PREDEFINITO: &str = "https://api.github.com/repos/deduzzo/jarvis-ccode/releases/latest";
pub const IDENTIFICATIVO: &str = "it.deduzzo.jarvis-ccode";
/// Ogni quanto si guarda se c'è una versione nuova.
pub const OGNI: std::time::Duration = std::time::Duration::from_secs(6 * 3600);

pub fn url() -> String {
    std::env::var("REGIA_AGGIORNAMENTI").unwrap_or_else(|_| URL_PREDEFINITO.into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub versione: String,
    pub zip: String,
    pub sha: String,
    /// La pagina della release su GitHub (vuota se GitHub non la dà o non è `https`).
    pub pagina: String,
}

/// L'aggiornamento si scarica e si installa da solo (macOS), o si apre la pagina della release.
pub const AUTOMATICO: bool = cfg!(target_os = "macos");

/// Il nome del pacchetto di questo sistema nella release `versione`.
pub fn pacchetto(versione: &str) -> String {
    pacchetto_per(versione, std::env::consts::OS, std::env::consts::ARCH)
}

fn pacchetto_per(versione: &str, os: &str, arch: &str) -> String {
    match os {
        "macos" => format!("jarvis-ccode-{versione}.zip"),
        "windows" => format!("jarvis-ccode-{versione}-windows-{arch}.zip"),
        _ => format!("jarvis-ccode-{versione}-{os}-{arch}.tar.gz"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stato {
    Disponibile(Release),
    Scarico(Release),
    /// Pronta in questa cartella: si installa all'uscita.
    Pronta(Release, PathBuf),
    /// Il riavvio interromperebbe lavori in corso: un secondo clic conferma.
    DaConfermare(Release, PathBuf, String),
    /// Lo script è partito: si aspetta l'uscita della finestra.
    Installazione(Release),
    Errore(String),
}

/// `a` è più nuova di `b`? Confronto numerico per parti (`0.10.0` > `0.9.3`); un `v` davanti va bene.
pub fn piu_nuova(a: &str, b: &str) -> bool {
    matches!((versione(a), versione(b)), (Some(x), Some(y)) if x > y)
}

/// Solo `X.Y.Z` (con al più un `v` davanti): il resto non è una versione di Jarvis CCode.
fn versione(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let p: Vec<&str> = v.split('.').collect();
    if p.len() != 3 || p.iter().any(|x| x.is_empty() || !x.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some((p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?))
}

/// La release dalla risposta di GitHub: il tag, il pacchetto di questo sistema (`pacchetto`) e il
/// suo `.sha256`. Senza il pacchetto di questo sistema non c'è niente da proporre.
pub fn leggi(json: &str) -> Option<Release> {
    leggi_per(json, pacchetto)
}

fn leggi_per(json: &str, pacchetto: impl Fn(&str) -> String) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = v["tag_name"].as_str()?;
    versione(tag)?;
    let versione = tag.strip_prefix('v').unwrap_or(tag).to_string();
    let file = |nome: &str| {
        v["assets"].as_array()?.iter().find(|a| a["name"] == nome).and_then(|a| a["browser_download_url"].as_str()).map(String::from)
    };
    let nome = pacchetto(&versione);
    let zip = file(&nome)?;
    let sha = file(&format!("{nome}.sha256"))?;
    let pagina = v["html_url"].as_str().filter(|u| u.starts_with("https://") && sistema::link::apribile(u)).unwrap_or_default().to_string();
    Some(Release { versione, zip, sha, pagina })
}

fn curl(url: &str, uscita: Option<&Path>) -> Result<String, String> {
    // curl c'è su macOS, su Linux quasi sempre e su Windows 10 e successivi (System32).
    let mut c = Command::new(if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" });
    c.args(["-fsSL", "--max-time", "300", "--proto", "=https,file", "-A", "Jarvis CCode", "-H", "Accept: application/vnd.github+json"]);
    if let Some(u) = uscita {
        c.arg("-o").arg(u);
    }
    let o = c.arg(url).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?;
    if !o.status.success() {
        return Err(format!("scaricamento non riuscito: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Guarda l'ultima release: `Some` solo se più nuova di questa e se ha il pacchetto di questo
/// sistema. Fuori dal Mac una release senza il suo pacchetto non è un errore: si aspetta la prossima.
pub fn controlla(url: &str, attuale: &str) -> Result<Option<Release>, String> {
    let testo = curl(url, None)?;
    let Some(r) = leggi(&testo) else {
        if AUTOMATICO {
            return Err("release senza i file di Jarvis CCode".into());
        }
        protocollo::traccia!("l'ultima release non ha il pacchetto {}", pacchetto("X"));
        return Ok(None);
    };
    Ok(piu_nuova(&r.versione, attuale).then_some(r))
}

fn sha256(p: &Path) -> Result<String, String> {
    let o = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(p).output().map_err(|e| format!("shasum: {e}"))?;
    if !o.status.success() {
        return Err("sha256 non calcolato".into());
    }
    String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(str::to_lowercase).ok_or_else(|| "sha256 non calcolato".into())
}

/// Scarica, verifica e scompatta in `cache`: restituisce la nuova `Jarvis CCode.app`, pronta.
pub fn prepara(r: &Release, cache: &Path) -> Result<PathBuf, String> {
    let _ = std::fs::remove_dir_all(cache);
    std::fs::create_dir_all(cache).map_err(|e| format!("cache: {e}"))?;
    let zip = cache.join("jarvis-ccode.zip");
    curl(&r.zip, Some(&zip))?;
    let atteso = curl(&r.sha, None)?.split_whitespace().next().unwrap_or("").to_lowercase();
    let vero = sha256(&zip)?;
    if atteso.len() != 64 || atteso != vero {
        return Err("lo sha256 non corrisponde: aggiornamento scartato".into());
    }
    let dentro = cache.join("nuova");
    let ok = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(&dentro).status().map_err(|e| format!("ditto: {e}"))?;
    if !ok.success() {
        return Err("archivio non leggibile".into());
    }
    let app = dentro.join("Jarvis CCode.app");
    let campo = |k: &str| -> Option<String> {
        let o = Command::new("/usr/bin/plutil").args(["-extract", k, "raw", "-o", "-"]).arg(app.join("Contents/Info.plist")).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    if campo("CFBundleIdentifier") != Some(identificativo_atteso()) {
        return Err("l'archivio non contiene Jarvis CCode".into());
    }
    if campo("CFBundleShortVersionString").as_deref() != Some(r.versione.as_str()) {
        return Err("la versione nell'archivio non è quella della release".into());
    }
    for b in ["regia-finestra", "regia-custode", "regia"] {
        let eseguibile = sistema::file::e_eseguibile(&app.join("Contents/MacOS").join(b));
        if !eseguibile {
            return Err(format!("nell'archivio manca {b}, o non è eseguibile"));
        }
    }
    Ok(app)
}

/// L'identificativo che la nuova deve avere: quello dell'app in uso (Jarvis CCode, o l'app di prova).
fn identificativo_atteso() -> String {
    app_in_uso()
        .and_then(|a| {
            let o = Command::new("/usr/bin/plutil").args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"]).arg(a.join("Contents/Info.plist")).output().ok()?;
            o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
        })
        .unwrap_or_else(|| IDENTIFICATIVO.into())
}

/// La `Jarvis CCode.app` di questo processo, se gira da un'app (non da `cargo run`).
pub fn app_in_uso() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe.parent()?.parent()?.parent()?.to_path_buf();
    (app.extension().is_some_and(|e| e == "app")).then_some(app)
}

/// Lo script che sostituisce l'app quando la finestra `pid` è uscita. La vecchia resta da parte
/// finché la nuova non si è aperta; se qualcosa va storto torna lei, e si riapre.
pub fn script(nuova: &Path, app: &Path, pid: u32) -> String {
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', r"'\''"));
    let (eseg_custode, eseg_finestra) = (q(&app.join("Contents/MacOS/regia-custode")), q(&app.join("Contents/MacOS/regia-finestra")));
    let (nuova, app) = (q(nuova), q(app));
    format!(
        r#"#!/bin/sh
# Aggiornamento di Jarvis CCode: scritto dalla finestra, gira dopo la sua uscita.
ATTESA_AVVIO=150
# Un aggiornamento alla volta per quest'app.
mkdir {app}.aggiornamento 2>/dev/null || exit 1
libera() {{ rmdir {app}.aggiornamento; }}
trap libera EXIT
# I processi il cui eseguibile è esattamente quello indicato (niente pezzi di riga di comando).
processi() {{ ps -axo pid=,comm= | awk -v p="$1" '{{ pid=$1; $1=""; sub(/^ +/, ""); if ($0 == p) print pid }}'; }}
avviata() {{ [ -n "$(processi {eseg_finestra})" ]; }}
while kill -0 {pid} 2>/dev/null; do sleep 0.2; done
# Il custode di quest'app si ferma: chiude le sessioni, che riprendono al riavvio.
for p in $(processi {eseg_custode}); do kill -TERM "$p"; done
i=0; while [ -n "$(processi {eseg_custode})" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done
# Un custode appeso non esce mai: senza KILL non arriverebbe neppure la versione che lo corregge.
for p in $(processi {eseg_custode}); do kill -KILL "$p"; done
i=0; while [ -n "$(processi {eseg_custode})" ] && [ $i -lt 20 ]; do sleep 0.1; i=$((i+1)); done
if [ -n "$(processi {eseg_custode})" ]; then /usr/bin/open {app}; exit 1; fi
rm -rf {app}.nuova {app}.vecchia
/usr/bin/ditto {nuova} {app}.nuova || {{ rm -rf {app}.nuova; /usr/bin/open {app}; exit 1; }}
mv {app} {app}.vecchia || {{ rm -rf {app}.nuova; /usr/bin/open {app}; exit 1; }}
mv {app}.nuova {app} || {{ mv {app}.vecchia {app}; /usr/bin/open {app}; exit 1; }}
/usr/bin/open {app}
i=0; while ! avviata && [ $i -lt $ATTESA_AVVIO ]; do sleep 0.1; i=$((i+1)); done
if ! avviata; then
  rm -rf {app}; mv {app}.vecchia {app}; /usr/bin/open {app}; exit 1
fi
rm -rf {app}.vecchia
"#
    )
}

/// Avvia lo script staccato dalla finestra (sopravvive alla sua uscita).
/// Lo script sta nella cartella della preparazione, accanto a `nuova/Jarvis CCode.app`.
pub fn percorso_script(nuova: &Path) -> PathBuf {
    nuova.parent().and_then(Path::parent).unwrap_or(Path::new("/tmp")).join("installa.sh")
}

pub fn lancia(nuova: &Path, app: &Path) -> Result<(), String> {
    let s = percorso_script(nuova);
    std::fs::write(&s, script(nuova, app, std::process::id())).map_err(|e| format!("script: {e}"))?;
    let mut c = Command::new("/bin/sh");
    c.arg(&s).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    sistema::processi::nuovo_gruppo(&mut c);
    c.spawn().map_err(|e| format!("script: {e}"))?;
    Ok(())
}

/// Una cartella tutta sua per ogni preparazione: due Jarvis CCode aperte non si pestano i piedi.
pub fn cache() -> PathBuf {
    let ora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    sistema::cartelle::cache(&sistema::cartelle::casa()).join(format!("aggiornamento/{}-{ora}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioni() {
        assert!(piu_nuova("0.1.1", "0.1.0"));
        assert!(piu_nuova("v0.10.0", "0.9.3"));
        assert!(piu_nuova("1.0.0", "0.99.99"));
        assert!(!piu_nuova("0.1.0", "0.1.0"));
        assert!(!piu_nuova("0.0.9", "0.1.0"));
        // Versioni fuori formato: mai più nuove.
        for v in ["1.2.3-1", "2.0.errore", "vv2.0.0", "2.0", "2.0.0.1", "2.0.0+b"] {
            assert!(!piu_nuova(v, "0.1.0"), "{v}");
        }
    }

    fn json(ver: &str, base: &str) -> String {
        let p = pacchetto(ver);
        serde_json::json!({
            "tag_name": format!("v{ver}"), "draft": false, "prerelease": false,
            "html_url": format!("https://github.com/deduzzo/jarvis-ccode/releases/tag/v{ver}"),
            "assets": [
                {"name": p, "browser_download_url": format!("{base}/{p}")},
                {"name": format!("{p}.sha256"), "browser_download_url": format!("{base}/{p}.sha256")},
            ]
        })
        .to_string()
    }

    #[test]
    fn un_pacchetto_per_sistema() {
        assert_eq!(pacchetto_per("1.2.3", "macos", "aarch64"), "jarvis-ccode-1.2.3.zip");
        assert_eq!(pacchetto_per("1.2.3", "linux", "x86_64"), "jarvis-ccode-1.2.3-linux-x86_64.tar.gz");
        assert_eq!(pacchetto_per("1.2.3", "windows", "x86_64"), "jarvis-ccode-1.2.3-windows-x86_64.zip");
        // Una release col solo pacchetto del Mac non si propone su Linux.
        let solo_mac = serde_json::json!({
            "tag_name": "v0.9.0",
            "assets": [
                {"name": "jarvis-ccode-0.9.0.zip", "browser_download_url": "https://x/a.zip"},
                {"name": "jarvis-ccode-0.9.0.zip.sha256", "browser_download_url": "https://x/a.zip.sha256"},
            ]
        })
        .to_string();
        assert!(leggi_per(&solo_mac, |v| pacchetto_per(v, "linux", "x86_64")).is_none());
        assert!(leggi_per(&solo_mac, |v| pacchetto_per(v, "macos", "aarch64")).is_some());
    }

    #[test]
    fn release_letta_e_senza_file_scartata() {
        let r = leggi(&json("0.2.0", "https://x")).unwrap();
        assert_eq!(r.versione, "0.2.0");
        assert_eq!(r.zip, format!("https://x/{}", pacchetto("0.2.0")));
        assert_eq!(r.pagina, "https://github.com/deduzzo/jarvis-ccode/releases/tag/v0.2.0");
        assert!(leggi(r#"{"tag_name":"v0.2.0","assets":[]}"#).is_none());
        assert!(leggi(r#"{"tag_name":"v0.2.0","prerelease":true,"assets":[]}"#).is_none());
    }

    /// Un'app finta, impacchettata come la release: preparata se lo sha256 torna, scartata se no.
    // Usa ditto e open: solo macOS, come lo script che prova.
    #[cfg(target_os = "macos")]
    #[test]
    fn prepara_verifica_lo_sha256_e_che_sia_regia() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path().join("src/Jarvis CCode.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        for b in ["regia-finestra", "regia-custode", "regia"] {
            std::fs::write(app.join("Contents/MacOS").join(b), "#!/bin/sh\n").unwrap();
        }
        for b in ["regia-finestra", "regia-custode", "regia"] {
            std::fs::set_permissions(app.join("Contents/MacOS").join(b), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        let plist = format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{IDENTIFICATIVO}</string><key>CFBundleShortVersionString</key><string>0.2.0</string></dict></plist>"#);
        std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        let zip = d.path().join("jarvis-ccode-0.2.0.zip");
        assert!(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&app).arg(&zip).status().unwrap().success());
        let giusto = sha256(&zip).unwrap();
        std::fs::write(d.path().join("jarvis-ccode-0.2.0.zip.sha256"), format!("{giusto}  jarvis-ccode-0.2.0.zip\n")).unwrap();
        let base = format!("file://{}", d.path().display());
        std::fs::write(d.path().join("latest.json"), json("0.2.0", &base)).unwrap();
        let r = controlla(&format!("{base}/latest.json"), "0.1.0").unwrap().unwrap();
        assert!(controlla(&format!("{base}/latest.json"), "0.2.0").unwrap().is_none());
        let pronta = prepara(&r, &d.path().join("cache")).unwrap();
        assert!(pronta.join("Contents/MacOS/regia-custode").is_file());
        // Sha256 sbagliato: niente.
        std::fs::write(d.path().join("jarvis-ccode-0.2.0.zip.sha256"), format!("{}  x\n", "0".repeat(64))).unwrap();
        assert!(prepara(&r, &d.path().join("cache")).unwrap_err().contains("sha256"));
    }

    /// Lo script va nella cartella dove l'app nuova è stata preparata, che esiste: `cache()` ne
    /// crea una diversa a ogni chiamata.
    #[test]
    fn lo_script_va_accanto_all_app_preparata() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(percorso_script(&d.path().join("nuova/Jarvis CCode.app")), d.path().join("installa.sh"));
        assert_ne!(cache(), cache());
    }

    /// Lo script sostituisce l'app quando il processo indicato è uscito, e la riapre.
    // Usa ditto e open: solo macOS, come lo script che prova.
    #[cfg(target_os = "macos")]
    #[test]
    fn lo_script_sostituisce_l_app() {
        let d = tempfile::tempdir().unwrap();
        let (vecchia, nuova) = (d.path().join("Jarvis CCode l'app.app"), d.path().join("nuova/Jarvis CCode.app"));
        std::fs::create_dir_all(vecchia.join("Contents")).unwrap();
        std::fs::write(vecchia.join("Contents/v"), "1").unwrap();
        std::fs::create_dir_all(nuova.join("Contents")).unwrap();
        std::fs::write(nuova.join("Contents/v"), "2").unwrap();
        // `open` non si lancia davvero: si sostituisce con `true` nel testo.
        // La finestra nuova «si apre» subito.
        let s = script(&nuova, &vecchia, 999_999).replace("/usr/bin/open", "true").replace(r#"avviata() { [ -n "$(processi"#, r#"avviata() { true; }; _x() { [ -n "$(processi"#);
        let f = d.path().join("s.sh");
        std::fs::write(&f, &s).unwrap();
        let o = Command::new("/bin/sh").arg("-x").arg(&f).output().unwrap();
        assert!(o.status.success(), "{}\n{}", s, String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read_to_string(vecchia.join("Contents/v")).unwrap(), "2");
        assert!(!d.path().join("Jarvis CCode l'app.app.vecchia").exists());
    }

    /// Se la nuova non parte, torna la vecchia: l'utente non resta mai senza Jarvis CCode.
    #[test]
    fn se_la_nuova_non_parte_torna_la_vecchia() {
        let d = tempfile::tempdir().unwrap();
        let (vecchia, nuova) = (d.path().join("Jarvis CCode.app"), d.path().join("nuova/Jarvis CCode.app"));
        std::fs::create_dir_all(vecchia.join("Contents")).unwrap();
        std::fs::write(vecchia.join("Contents/v"), "1").unwrap();
        std::fs::create_dir_all(nuova.join("Contents")).unwrap();
        std::fs::write(nuova.join("Contents/v"), "2").unwrap();
        // La finestra nuova non compare mai: dopo l'attesa si ripristina la vecchia.
        let s = script(&nuova, &vecchia, 999_999).replace("/usr/bin/open", "true").replace("ATTESA_AVVIO=150", "ATTESA_AVVIO=3");
        let f = d.path().join("s.sh");
        std::fs::write(&f, s).unwrap();
        Command::new("/bin/sh").arg(&f).status().unwrap();
        assert_eq!(std::fs::read_to_string(vecchia.join("Contents/v")).unwrap(), "1");
    }

    /// Un custode appeso, che al TERM non esce, non deve bloccare l'aggiornamento per sempre:
    /// altrimenti non arriverebbe mai neppure la versione che corregge il blocco.
    #[cfg(target_os = "macos")]
    #[test]
    fn un_custode_appeso_non_ferma_l_aggiornamento() {
        let d = tempfile::tempdir().unwrap();
        let (vecchia, nuova) = (d.path().join("Jarvis CCode.app"), d.path().join("nuova/Jarvis CCode.app"));
        std::fs::create_dir_all(vecchia.join("Contents/MacOS")).unwrap();
        std::fs::write(vecchia.join("Contents/v"), "1").unwrap();
        std::fs::create_dir_all(nuova.join("Contents")).unwrap();
        std::fs::write(nuova.join("Contents/v"), "2").unwrap();
        // Un eseguibile vero al posto del custode, con il TERM ignorato (si eredita con exec).
        let custode = vecchia.join("Contents/MacOS/regia-custode");
        std::fs::copy("/bin/sleep", &custode).unwrap();
        // La copia di un eseguibile di sistema perde la firma e macOS la uccide: firma ad-hoc.
        assert!(Command::new("/usr/bin/codesign").args(["--force", "-s", "-"]).arg(&custode).status().unwrap().success());
        let mut appeso = Command::new("/bin/sh").arg("-c").arg(r#"trap '' TERM; exec "$0" 60"#).arg(&custode).spawn().unwrap();
        let s = script(&nuova, &vecchia, 999_999).replace("/usr/bin/open", "true").replace(r#"avviata() { [ -n "$(processi"#, r#"avviata() { true; }; _x() { [ -n "$(processi"#);
        let f = d.path().join("s.sh");
        std::fs::write(&f, &s).unwrap();
        let o = Command::new("/bin/sh").arg(&f).output().unwrap();
        let fermo = appeso.try_wait().unwrap().is_some();
        if !fermo {
            let _ = appeso.kill();
        }
        let _ = appeso.wait();
        assert!(fermo, "il custode appeso è ancora vivo");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read_to_string(vecchia.join("Contents/v")).unwrap(), "2");
    }

    /// Il custode si trova dal percorso esatto dell'eseguibile, non da un pezzo di riga di comando.
    #[test]
    fn custode_cercato_col_percorso_esatto() {
        let s = script(Path::new("/n/Jarvis CCode.app"), Path::new("/Applications/Jarvis CCode.app"), 1);
        assert!(!s.contains("pgrep -f"), "{s}");
        assert!(s.contains("/Applications/Jarvis CCode.app/Contents/MacOS/regia-custode"));
    }

    /// Contro GitHub vero: `cargo test -p finestra -- --ignored release_vera`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn release_vera() {
        let r = controlla(URL_PREDEFINITO, "0.0.1").unwrap().expect("nessuna release");
        let d = tempfile::tempdir().unwrap();
        let app = prepara(&r, d.path()).unwrap();
        assert!(app.join("Contents/MacOS/regia-finestra").is_file());
        eprintln!("release {} pronta in {}", r.versione, app.display());
    }

    /// Percorso intero su un'app vera: `AGG_URL`, `AGG_APP` (l'app da sostituire), `AGG_PID` (la
    /// sua finestra), `AGG_ID` (identificativo). Prepara, poi lancia lo script come farebbe il clic.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn scambio_vero() {
        let v = |k: &str| std::env::var(k).unwrap();
        let r = controlla(&v("AGG_URL"), "0.1.1").unwrap().expect("nessuna release");
        let cache = tempfile::tempdir().unwrap().keep();
        // Fuori da un'app l'identificativo atteso è quello di Jarvis CCode: qui si controlla a mano.
        let app = {
            let _ = std::fs::remove_dir_all(&cache);
            std::fs::create_dir_all(&cache).unwrap();
            let zip = cache.join("jarvis-ccode.zip");
            curl(&r.zip, Some(&zip)).unwrap();
            assert_eq!(curl(&r.sha, None).unwrap().split_whitespace().next().unwrap(), sha256(&zip).unwrap());
            assert!(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(cache.join("nuova")).status().unwrap().success());
            cache.join("nuova/Jarvis CCode.app")
        };
        let _ = v("AGG_ID");
        let s = cache.join("installa.sh");
        std::fs::write(&s, script(&app, Path::new(&v("AGG_APP")), v("AGG_PID").parse().unwrap())).unwrap();
        let mut c = Command::new("/bin/sh");
        c.arg(&s).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        c.spawn().unwrap();
        eprintln!("script lanciato: {}", s.display());
    }
}
