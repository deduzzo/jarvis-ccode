//! Scritture di servizio delle sessioni in gabbia. Stessa lista sui tre sistemi.
//! Le cartelle dei programmi di prova non ricevono alcuna eccezione.

use crate::Comando;
use crate::sessione::{Avvio, Ruolo};
use sistema::gabbia::Scritture;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
mod portachiavi;

pub(crate) struct Isolamento {
    // Rust rilascia i campi nell'ordine di dichiarazione. Ferma il
    // rinnovo del custode prima di cancellare la temporanea della PTY.
    #[cfg(target_os = "macos")]
    _accesso: Option<portachiavi::Accesso>,
    _temporanea: crate::temporanee::Temporanea,
    pub tmp: PathBuf,
    pub progetto: PathBuf,
    pub scritture: Scritture,
    #[cfg(windows)]
    pub leggibili: Vec<PathBuf>,
}

fn negata(p: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("Percorso non sicuro per la gabbia: {}", p.display()))
}

fn dentro(p: &Path, cartella: &Path) -> bool {
    if cfg!(windows) || cfg!(target_os = "macos") {
        let normalizza = |p: &Path| PathBuf::from(p.to_string_lossy().to_uppercase());
        normalizza(p).starts_with(normalizza(cartella))
    } else {
        p.starts_with(cartella)
    }
}

// Anche un CODEX_HOME, CLAUDE_CONFIG_DIR o TMPDIR personalizzato può trovarsi in
// un repository che l'indice non conosce ancora. Nei worktree .git è un file.
fn dentro_repository(p: &Path) -> bool {
    p.ancestors().any(|d| d.join(".git").symlink_metadata().is_ok())
}

/// Controlla prima di creare: anche una mkdir del custode deve restare fuori dai progetti.
/// Il percorso è relativo a una radice di configurazione nota, mai a una scelta del modello.
fn servizio(radice: &Path, relativa: &Path, progetti: &[PathBuf]) -> io::Result<PathBuf> {
    if !radice.is_absolute() || relativa.as_os_str().is_empty() {
        return Err(negata(radice));
    }
    let mut p = radice.to_path_buf();
    for parte in relativa.components() {
        let std::path::Component::Normal(nome) = parte else { return Err(negata(relativa)) };
        p.push(nome);
    }
    // Risali fino al primo antenato esistente. Rifiuta symlink e junction nei percorsi
    // tecnici, inclusi quelli che portano a un altro repository.
    let mut da_creare = Vec::new();
    let mut esistente = p.as_path();
    while !esistente.try_exists()? {
        da_creare.push(esistente.file_name().ok_or_else(|| negata(&p))?);
        esistente = esistente.parent().ok_or_else(|| negata(&p))?;
    }
    let mut vera = esistente.canonicalize()?;
    if vera != esistente || !vera.is_dir() || dentro_repository(&vera) {
        return Err(negata(&p));
    }
    vera.extend(da_creare.iter().rev());
    if progetti.iter().any(|q| dentro(&vera, q) || dentro(q, &vera)) {
        return Err(negata(&vera));
    }
    std::fs::create_dir_all(&vera)?;
    if vera.canonicalize()? != vera {
        return Err(negata(&vera));
    }
    Ok(vera)
}

/// Su Unix le letture di norma passano. Proteggi sia il profilo standard sia
/// quello personalizzato, anche per Codex e i revisori. Usa i nomi fisici.
pub(crate) fn riservate_claude(casa: &Path) -> io::Result<Vec<PathBuf>> {
    profili(casa, &[".claude", ".claude.json"], "CLAUDE_CONFIG_DIR")
}

fn profili(casa: &Path, nomi: &[&str], variabile: &str) -> io::Result<Vec<PathBuf>> {
    let mut riservate = Vec::<PathBuf>::new();
    let configurata = std::env::var_os(variabile).map(PathBuf::from);
    for p in nomi.iter().map(|nome| casa.join(nome)).chain(configurata) {
        if !p.is_absolute() {
            return Err(negata(&p));
        }
        let p = if p.try_exists()? { p.canonicalize()? } else { p };
        if dentro(casa, &p) {
            return Err(negata(&p));
        }
        if !riservate.iter().any(|q| p.starts_with(q)) {
            riservate.retain(|q| !q.starts_with(&p));
            riservate.push(p);
        }
    }
    Ok(riservate)
}

fn separato(p: &Path, riservate: &[PathBuf]) -> io::Result<()> {
    let vero = if p.try_exists()? { p.canonicalize()? } else { p.to_owned() };
    if riservate.iter().any(|q| dentro(&vero, q) || dentro(q, &vero)) {
        return Err(negata(p));
    }
    Ok(())
}

/// Anche con profili personalizzati, proteggi quelli standard e i bersagli
/// fisici. Le eccezioni di un programma non devono riaprire un'altra radice.
fn riservate_sessione(casa: &Path) -> io::Result<Vec<PathBuf>> {
    let nomi = crate::revisioni::RISERVATE.into_iter();
    #[cfg(all(unix, not(target_os = "macos")))]
    let nomi = nomi.chain(crate::revisioni::RISERVATE_LINUX);
    let mut tutte = Vec::new();
    for nome in nomi {
        let p = casa.join(nome);
        // Su macOS alcuni profili sono protetti anche dalla privacy di sistema.
        // In tal caso mantieni comunque il divieto sul percorso noto.
        let p = match p.canonicalize() {
            Ok(vera) => vera,
            Err(e) if e.kind() == io::ErrorKind::NotFound
                || (cfg!(target_os = "macos") && e.kind() == io::ErrorKind::PermissionDenied) => p,
            Err(e) => return Err(e),
        };
        if dentro(casa, &p) {
            return Err(negata(&p));
        }
        tutte.push(p);
    }
    for gruppo in [riservate_claude(casa)?, profili(casa, &[".codex"], "CODEX_HOME")?] {
        for p in &gruppo {
            separato(p, &tutte)?;
        }
        tutte.extend(gruppo);
    }
    Ok(tutte)
}

fn login_personale(locale: bool, variabile: impl Fn(&str) -> bool) -> bool {
    !locale && !["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"].into_iter().any(variabile)
}

fn servizi_claude(
    claude: &Path, cartella: &Path, progetto: &Path, progetti: &[PathBuf], uuid: &str, memorie_scrivibili: Option<&[String]>,
) -> io::Result<Scritture> {
    // Anche alla ripresa dallo stato salvato il nome dev'essere un singolo UUID.
    // Una stringa vuota concederebbe l'intera cartella degli hook.
    if !uuid::Uuid::try_parse(uuid).is_ok_and(|id| id.to_string() == uuid) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "UUID di sessione non valido"));
    }
    let mut scritture = Scritture { progetto: memorie_scrivibili.is_some(), ..Default::default() };
    scritture.consentite.push(servizio(claude, &Path::new("session-env").join(uuid), progetti)?);
    // Mai la radice, il registro delle sessioni, le cache delle conversazioni
    // o il file personale .claude.json. Nessuna eccezione attraverso un alias.
    let standard = ["settings.json", "CLAUDE.md", "skills", "agents", "commands", "rules", "hooks"];
    // Script richiamati da settings.json e istruzioni importate da CLAUDE.md.
    // Mai rendere leggibile tutto il profilo per eseguire una barra di stato.
    let aggiuntivi = ["RTK.md", "statusline.sh", "statusline-command.sh", "statusline.js", "statusline.py", "statusline.ps1"];
    for nome in standard.into_iter().chain(aggiuntivi.into_iter().filter(|_| scritture.progetto)) {
        let p = claude.join(nome);
        if !p.try_exists()? || p.canonicalize()? != p {
            continue;
        }
        if nome.contains('.') {
            sistema::file::apri_senza_collegamenti(&p)?;
        } else if !p.is_dir() {
            return Err(negata(&p));
        }
        scritture.leggibili.push(p);
    }
    // Il terminale può restituire la cartella fisica anche se è stata aperta
    // tramite un collegamento. Non concedere tutta la radice delle conversazioni.
    for percorso in [cartella, progetto] {
        let dir = Path::new("projects").join(crate::hook::nome_progetto_claude(percorso));
        let privata = dir.join(uuid);
        if scritture.consentite.contains(&claude.join(&privata)) {
            continue;
        }
        let cartella = servizio(claude, &privata, progetti)?;
        // La memoria condivisa non deve essere un alias della cartella scrivibile.
        let memoria = claude.join(&dir).join("memory");
        match memoria.symlink_metadata() {
            Ok(m) if m.is_dir() && memoria.canonicalize()? == memoria => {
                if memorie_scrivibili.is_none() {
                    scritture.leggibili.push(memoria);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => return Err(negata(&memoria)),
        }
        let file = cartella.with_extension("jsonl");
        match file.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => { sistema::file::apri_senza_collegamenti(&file)?; }
        }
        scritture.consentite.push(cartella);
        scritture.file.push(file);
    }
    // Anche per worktree e sottocartelle usa i nomi fissati all'apertura.
    // Rileggere .git alla ripresa potrebbe estendere i permessi della PTY.
    for nome in memorie_scrivibili.unwrap_or_default() {
        if nome.is_empty() || !nome.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
            return Err(negata(Path::new(nome)));
        }
        let memoria = Path::new("projects").join(nome).join("memory");
        scritture.consentite.push(servizio(claude, &memoria, progetti)?);
    }
    #[cfg(unix)]
    scritture.nascoste.push(claude.to_path_buf());
    Ok(scritture)
}

/// Il registro v2 include anche versioni e installazioni di altri progetti.
/// Pubblica solo le voci abilitate e concedi la singola versione nella cache.
fn plugin_claude(claude: &Path, progetto: &Path, scritture: &mut Scritture) -> Option<serde_json::Value> {
    use serde_json::Value;
    fn leggi(p: &Path) -> Option<Value> {
        let file = sistema::file::apri_senza_collegamenti(p).ok()?;
        if file.metadata().ok()?.len() > 4 * 1024 * 1024 {
            return None;
        }
        serde_json::from_reader(std::io::BufReader::new(file)).ok()
    }
    let registro = leggi(&claude.join("plugins/installed_plugins.json"))?;
    if registro["version"] != 2 {
        return None;
    }
    let mut abilitati = HashMap::new();
    for p in [claude.join("settings.json"), progetto.join(".claude/settings.json"), progetto.join(".claude/settings.local.json")] {
        if let Some(impostazioni) = leggi(&p)
            && let Some(voci) = impostazioni["enabledPlugins"].as_object()
        {
            for (nome, stato) in voci {
                abilitati.insert(nome.clone(), stato == true);
            }
        }
    }
    let cache = claude.join("plugins/cache");
    let mut ammessi = serde_json::Map::new();
    for (nome, installazioni) in registro["plugins"].as_object()? {
        let Some(voci) = installazioni.as_array() else { continue };
        let mut attive = vec![];
        for voce in voci {
            let gestito = match voce["scope"].as_str() {
                Some("managed") => true,
                Some("user") => false,
                Some("local" | "project") if voce["projectPath"].as_str().map(Path::new)
                    .filter(|p| p.is_absolute()).and_then(|p| p.canonicalize().ok()).as_deref() == Some(progetto) => false,
                _ => continue,
            };
            if !abilitati.get(nome).copied().unwrap_or(gestito) {
                continue;
            }
            let Some(p) = voce["installPath"].as_str().map(Path::new).filter(|p| p.is_absolute()) else { continue };
            let Ok(p) = p.canonicalize() else { continue };
            // plugins/cache/<mercato>/<plugin>/<versione>, mai la cache intera.
            if !p.is_dir() || !p.strip_prefix(&cache).is_ok_and(|r| r.components().count() == 3) {
                continue;
            }
            if !scritture.leggibili.contains(&p) {
                scritture.leggibili.push(p);
            }
            attive.push(voce);
        }
        if !attive.is_empty() {
            ammessi.insert(nome.clone(), serde_json::json!(attive));
        }
    }
    (!ammessi.is_empty()).then(|| serde_json::json!({"version": 2, "plugins": ammessi}))
}

/// Claude Code 2.1.353 interattivo torna alla configurazione iniziale senza
/// queste preferenze. La fiducia vale solo per il percorso fisico corrente.
fn profilo_claude(
    claude: &Path, progetto: &Path, originale: &Path, privata: &Path, coordinatore: Option<&Path>, scritture: &mut Scritture,
) -> io::Result<bool> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Preferenze {
        #[serde(default)]
        has_completed_onboarding: bool,
        theme: Option<String>,
        #[serde(default)]
        projects: serde_json::Value,
        #[serde(default)]
        mcp_servers: serde_json::Value,
    }
    let plugin = plugin_claude(claude, progetto, scritture);
    let pref = if originale.try_exists()? {
        let file = sistema::file::apri_senza_collegamenti(originale)?;
        let pref: Preferenze = serde_json::from_reader(std::io::BufReader::new(file))?;
        (pref.has_completed_onboarding || scritture.progetto).then_some(pref)
    } else { None };
    // Sul Mac anche un profilo senza preferenze può servire per il login.
    if !cfg!(target_os = "macos") && !scritture.progetto && pref.is_none() && plugin.is_none() {
        return Ok(false);
    }
    std::fs::create_dir(privata)?;
    // Il profilo è fuori da TMPDIR. Su Windows non applicare mai un'ACL
    // ricorsiva alla cartella contenente le giunzioni, solo ai file e ai
    // bersagli autorizzati singolarmente da servizi_claude.
    for p in &mut scritture.leggibili {
        let relativo = p.strip_prefix(claude).map_err(|_| negata(p))?;
        if relativo.starts_with("projects") {
            continue; // memory, già raggiungibile attraverso projects.
        }
        let dest = privata.join(relativo);
        std::fs::create_dir_all(dest.parent().ok_or_else(|| negata(&dest))?)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&*p, &dest)?;
        #[cfg(windows)]
        if p.is_dir() {
            collega_cartella(p, &dest)?;
        } else {
            let mut origine = sistema::file::apri_senza_collegamenti(p)?;
            let mut copia = std::fs::File::create_new(&dest)?;
            sistema::file::solo_utente(&dest)?;
            io::copy(&mut origine, &mut copia)?;
            *p = dest;
        }
    }
    let mut pubblica = |nome: &str, contenuto: serde_json::Value| -> io::Result<()> {
        let file = privata.join(nome);
        std::fs::write(&file, contenuto.to_string())?;
        sistema::file::solo_utente(&file)?;
        scritture.leggibili.push(file);
        Ok(())
    };
    if let Some(pref) = pref {
        let tema = pref.theme.as_deref().filter(|s| matches!(*s,
            "light" | "dark" | "light-daltonized" | "dark-daltonized" | "light-ansi" | "dark-ansi"
        )).unwrap_or("dark");
        let mut ridotto = serde_json::json!({"hasCompletedOnboarding": pref.has_completed_onboarding, "theme": tema});
        if scritture.progetto && pref.mcp_servers.is_object() {
            ridotto["mcpServers"] = pref.mcp_servers;
        }
        // Non ereditare la fiducia da altre cartelle, neppure dal genitore.
        // La voce intera può contenere comandi MCP e permessi per gli strumenti.
        if let Some(percorso) = progetto.to_str()
            && let Some(voce) = pref.projects.get(percorso)
        {
            for campo in ["hasTrustDialogAccepted", "hasCompletedProjectOnboarding"] {
                if let Some(valore) = voce[campo].as_bool() {
                    ridotto["projects"][percorso][campo] = valore.into();
                }
            }
            if let Some(conteggio) = voce["projectOnboardingSeenCount"].as_u64() {
                ridotto["projects"][percorso]["projectOnboardingSeenCount"] = conteggio.into();
            }
            if scritture.progetto {
                if voce["mcpServers"].is_object() {
                    ridotto["projects"][percorso]["mcpServers"] = voce["mcpServers"].clone();
                }
                // Mantieni anche le esclusioni del progetto. Le approvazioni
                // per nuovi server di .mcp.json restano a Claude e all'utente.
                for campo in ["disabledMcpServers", "disabledMcpjsonServers"] {
                    if let Some(nomi) = voce[campo].as_array() {
                        ridotto["projects"][percorso][campo] = nomi.clone().into();
                    }
                }
            }
        }
        pubblica(".claude.json", ridotto)?;
    }
    if let Some(registro) = plugin {
        pubblica("plugins/installed_plugins.json", registro)?;
    }
    collega_cartella(&claude.join("session-env"), &privata.join("session-env"))?;
    let progetti = privata.join("projects");
    if let Some(stabile) = coordinatore {
        // Il coordinatore lavora in una cartella nuova a ogni avvio, ma
        // --resume cerca l'UUID sotto il nome della cartella corrente.
        std::fs::create_dir(&progetti)?;
        let originale = claude.join("projects").join(crate::hook::nome_progetto_claude(stabile));
        collega_cartella(&originale, &progetti.join(crate::hook::nome_progetto_claude(progetto)))?;
    } else {
        collega_cartella(&claude.join("projects"), &progetti)?;
    }
    // Il tmpfs di Linux copre anche il profilo ridotto. Rimontalo una sola
    // volta con i suoi collegamenti, anziché pubblicare i file separatamente.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        scritture.leggibili.retain(|p| !p.starts_with(privata));
        scritture.leggibili.push(privata.to_owned());
    }
    Ok(true)
}

#[cfg(unix)]
fn collega_cartella(originale: &Path, nome: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(originale, nome)
}

#[cfg(windows)]
fn collega_cartella(originale: &Path, nome: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    // Una giunzione non richiede la modalità sviluppatore. Riga fissa:
    // percorsi già verificati in ambiente, espansione ritardata spenta.
    let sistema = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot assente"))?;
    // mklink lavora con i nomi DOS locali. Non reinterpretare UNC o nomi
    // verbatim con suffissi che cmd potrebbe normalizzare.
    fn locale(p: &Path) -> io::Result<&str> {
        let s = p.to_str().ok_or_else(|| negata(p))?;
        let dos = s.strip_prefix(r"\\?\").unwrap_or(s);
        if !matches!(Path::new(dos).components().next(), Some(std::path::Component::Prefix(prefisso)) if matches!(prefisso.kind(), std::path::Prefix::Disk(_)))
            || dos.split('\\').any(|nome| nome.ends_with(['.', ' ']) || nome.contains('"'))
        {
            return Err(negata(p));
        }
        Ok(dos)
    }
    let esito = std::process::Command::new(Path::new(&sistema).join(r"System32\cmd.exe"))
        .raw_arg(r#"/d /v:off /c mklink /J "%REGIA_ALIAS%" "%REGIA_ORIGINALE%""#)
        .env("REGIA_ALIAS", locale(nome)?)
        .env("REGIA_ORIGINALE", locale(originale)?)
        .output()?;
    if !esito.status.success() || nome.canonicalize()? != originale {
        return Err(negata(nome));
    }
    Ok(())
}

/// Al primo avvio bwrap dirige il JSONL dentro la cartella dell'UUID. Una volta
/// usciti tutti i figli, pubblica solo quel file. Non seguire collegamenti, non
/// spostare oggetti della sessione e non sovrascrivere una trascrizione esistente.
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn salva_trascrizione(file: &Path) -> io::Result<()> {
    let prima = sistema::sola_lettura::prima_trascrizione(file);
    if file.try_exists()? || !prima.try_exists()? {
        return Ok(());
    }
    let mut aperta = sistema::file::apri_senza_collegamenti(&prima)?;
    let padre = file.parent().ok_or_else(|| negata(file))?;
    if padre.canonicalize()? != padre || dentro_repository(padre) {
        return Err(negata(file));
    }
    let mut copia = tempfile::NamedTempFile::new_in(padre)?;
    if io::copy(&mut aperta, &mut copia)? > 0 {
        copia.persist_noclobber(file)?;
    }
    std::fs::remove_file(prima)
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Drop for Isolamento {
    fn drop(&mut self) {
        for file in self.scritture.file.iter().filter(|p| p.extension().is_some_and(|e| e == "jsonl")) {
            if let Err(e) = salva_trascrizione(file) {
                protocollo::guaio!("salvataggio della trascrizione {} rimandato alla ripresa: {e}", file.display());
            }
        }
    }
}

/// /bin/sh usa Bash 3.2, che per gli here-document ignora TMPDIR e tenta /var/tmp
/// o /tmp. ksh interpreta anche gli hook senza shebang senza ricadere su /bin/sh.
/// Claude usa il prefisso anche per MCP, dove serve un eseguibile senza argomenti.
#[cfg(target_os = "macos")]
fn prefisso_claude(tmp: &Path, scritture: &mut Scritture) -> io::Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp.join("avvio");
    std::fs::create_dir(&dir)?;
    let p = dir.join("shell");
    std::fs::write(&p, r#"#!/bin/sh
if [ -n "$CLAUDE_ENV_FILE" ]; then
    exec /bin/ksh -c "$1"
fi
exec /bin/sh -c "$1"
"#)?;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o500))?;
    scritture.escluse.push(dir);
    Ok(p)
}

/// Non trasformare in spazio di lavoro il profilo, una sua cartella riservata o
/// una cartella che contiene altri progetti. Confronta anche i percorsi fisici.
fn verifica_progetto(progetto: &Path, casa: &Path, riservate: &[PathBuf], progetti: &[PathBuf]) -> io::Result<()> {
    let coincide = |p: &Path| dentro(progetto, p) && dentro(p, progetto);
    let sovrapposta = |p: &Path| dentro(progetto, p) || dentro(p, progetto);
    if dentro(casa, progetto)
        || riservate.iter().any(|p| sovrapposta(p) || p.canonicalize().is_ok_and(|p| sovrapposta(&p)))
        || progetti.iter().any(|p| !coincide(p) && dentro(p, progetto))
    {
        return Err(negata(progetto));
    }
    Ok(())
}

/// Codex 0.179 apre installation_id in scrittura anche se esiste già.
/// I blocchi dello scrittore e gli alias per apply_patch sono privati, come
/// le trascrizioni. La radice del profilo rimane in sola lettura.
fn profilo_codex(codex: &Path, privata: &Path, scritture: &mut Scritture) -> io::Result<()> {
    std::fs::create_dir(privata)?;
    for nome in ["sessions", "thread-writer-locks", "tmp"] {
        let p = privata.join(nome);
        std::fs::create_dir(&p)?;
        scritture.consentite.push(p);
    }
    let id = privata.join("installation_id");
    std::fs::write(&id, uuid::Uuid::new_v4().to_string())?;
    scritture.file.push(id);
    #[cfg(unix)]
    for nome in FILE_CODEX.into_iter().chain(["skills", "rules", "plugins", "memories"]) {
        let p = codex.join(nome);
        if !p.try_exists()? || p.canonicalize()? != p {
            continue;
        }
        if FILE_CODEX.contains(&nome) {
            sistema::file::apri_senza_collegamenti(&p)?;
        } else if !p.is_dir() {
            return Err(negata(&p));
        }
        std::os::unix::fs::symlink(&p, privata.join(nome))?;
        scritture.leggibili.push(p);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    scritture.leggibili.push(privata.to_owned());
    // I collegamenti simbolici su Windows possono richiedere privilegi aggiuntivi.
    #[cfg(windows)]
    copia_configurazione(codex, privata)?;
    Ok(())
}

const FILE_CODEX: [&str; 5] = ["auth.json", "config.toml", "AGENTS.md", "AGENTS.override.md", "hooks.json"];

fn copia_configurazione(codex: &Path, privata: &Path) -> io::Result<()> {
    for nome in FILE_CODEX {
        let p = codex.join(nome);
        let file = privata.join(nome);
        #[cfg(unix)]
        if file.is_symlink() {
            std::fs::remove_file(&file)?;
        }
        if p.try_exists()? {
            let mut origine = sistema::file::apri_senza_collegamenti(&p)?;
            let mut copia = std::fs::File::create_new(&file)?;
            sistema::file::solo_utente(&file)?;
            io::copy(&mut origine, &mut copia)?;
        }
    }
    Ok(())
}

impl Isolamento {
    // In assenza della gabbia i comandi hanno il sandbox interno, ma Codex
    // stesso potrebbe aggiornare i file collegati. Dagli solo copie private.
    #[cfg(unix)]
    pub fn prepara_ripiego(&self) -> io::Result<()> {
        let privata = self._temporanea.path().join("codex");
        if privata.is_dir() {
            let casa = sistema::cartelle::casa().canonicalize()?;
            copia_configurazione(&radice(&casa, "CODEX_HOME", ".codex")?, &privata)?;
        }
        Ok(())
    }

    pub fn prepara(a: &Avvio, env: &mut HashMap<String, String>) -> io::Result<Self> {
        let coordinatore = matches!(a.ruolo, Ruolo::Coordinatore(_));
        let codex = a.ruolo.usa_codex(a.codex);
        let scrittura = a.ruolo != Ruolo::SolaLettura;
        let mut progetti: Vec<_> = a.progetti.iter().filter_map(|p| p.canonicalize().ok()).collect();
        let base = std::env::temp_dir().canonicalize()?;
        let dati = a.segnali.parent().ok_or_else(|| negata(a.segnali))?;
        if dentro_repository(&base) || progetti.iter().any(|p| dentro(&base, p)) || dentro(&base, dati) {
            return Err(negata(&base));
        }
        let cartella = a.cartella.canonicalize()?;
        if !coordinatore && dentro(&base, &cartella) {
            return Err(negata(&base));
        }
        let temporanea = crate::temporanee::Temporanea::nuova(dati, &base)?;
        let crea = |nome: &str| {
            let p = temporanea.path().join(nome);
            std::fs::create_dir(&p)?;
            Ok::<_, io::Error>(p)
        };
        let progetto = if coordinatore { crea("coordinatore")? } else { cartella.clone() };
        let claude = matches!(a.comando, Comando::Claude) && !codex && a.goose.is_none();
        let tmp = if codex { crea("tmp")? } else if claude { crea("t")? } else { temporanea.path().to_path_buf() };
        let percorso = tmp.to_str().ok_or_else(|| negata(&tmp))?;
        env.insert("TMPDIR".into(), percorso.into());
        if !codex && a.goose.is_none() {
            env.insert("CLAUDE_CODE_TMPDIR".into(), percorso.into());
        }
        // Windows assegna TEMP e TMP al profilo dell'AppContainer.
        #[cfg(unix)]
        for nome in ["TMP", "TEMP"] {
            env.insert(nome.into(), percorso.into());
        }
        #[cfg(target_os = "macos")]
        env.insert("TMPPREFIX".into(), format!("{percorso}/zsh"));
        let casa = sistema::cartelle::casa().canonicalize()?;
        let riservate = riservate_sessione(&casa)?;
        if scrittura {
            verifica_progetto(&progetto, &casa, &riservate, &progetti)?;
            if dentro(dati, &progetto) || dentro(&progetto, dati) {
                return Err(negata(&progetto));
            }
            env.insert("npm_config_cache".into(), tmp.join("npm").display().to_string());
            if claude {
                env.insert("UV_CACHE_DIR".into(), tmp.join("uv").display().to_string());
            }
        }
        progetti.push(progetto.clone());
        progetti.push(dati.to_owned());
        let mut scritture = Scritture { progetto: scrittura, ..Default::default() };
        #[cfg(target_os = "macos")]
        let mut accesso_mac = None;
        #[cfg(windows)]
        let mut leggibili = Vec::new();
        for p in [&progetto, &tmp, dati] {
            separato(p, &riservate)?;
        }
        if matches!(a.comando, Comando::Claude) {
            if codex {
                let codex = radice(&casa, "CODEX_HOME", ".codex")?;
                let profilo = temporanea.path().join("codex");
                profilo_codex(&codex, &profilo, &mut scritture)?;
                if !coordinatore {
                    let destinazione = servizio(&codex, Path::new("sessions"), &progetti)?;
                    temporanea.registra_codex(&destinazione, a.riprendi.then_some(a.uuid))?;
                }
                env.insert("CODEX_HOME".into(), profilo.display().to_string());
                #[cfg(windows)]
                leggibili.push(profilo);
            } else if a.goose.is_some() {
                for (dir, sotto) in [(".local/share", "goose/sessions"), (".local/state", "goose/logs")] {
                    separato(&casa.join(dir).join(sotto), &riservate)?;
                    scritture.consentite.push(servizio(&casa.join(dir), Path::new(sotto), &progetti)?);
                }
                #[cfg(windows)]
                for p in [casa.join(".config/goose"), casa.join(".agents/plugins/jarvis-ccode")] {
                    separato(&p, &riservate)?;
                    leggibili.push(p);
                }
            } else {
                let claude = radice(&casa, "CLAUDE_CONFIG_DIR", ".claude")?;
                scritture = servizi_claude(&claude, a.cartella, &cartella, &progetti, a.uuid, scrittura.then_some(a.memorie))?;
                let originale = if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() { &claude } else { &casa }.join(".claude.json");
                let privata = temporanea.path().join("claude");
                // Senza chiavi in ambiente, preferisci la sola lettura del file.
                let accesso = claude.join(".credentials.json");
                let fornita = |nome: &str| env.get(nome).is_some_and(|s| !s.is_empty()) || std::env::var_os(nome).is_some_and(|s| !s.is_empty());
                let personale = login_personale(a.locale.is_some(), fornita);
                let su_file = personale && accesso.try_exists()?;
                if su_file {
                    sistema::file::apri_senza_collegamenti(&accesso)?;
                    scritture.leggibili.push(accesso);
                }
                if profilo_claude(&claude, &progetto, &originale, &privata, coordinatore.then_some(&cartella), &mut scritture)? {
                    #[cfg(target_os = "macos")]
                    if personale && !su_file {
                        #[cfg(not(test))]
                        let security = Path::new("/usr/bin/security");
                        #[cfg(test)]
                        let security = &casa.join("security");
                        accesso_mac = portachiavi::Accesso::prepara(&privata, security)?;
                        if let Some(login) = &accesso_mac {
                            scritture.leggibili.push(login.file.clone());
                        }
                    }
                    env.insert("CLAUDE_CONFIG_DIR".into(), privata.display().to_string());
                }
                env.insert("DISABLE_AUTOUPDATER".into(), "1".into());
                #[cfg(target_os = "macos")]
                if std::env::var_os("CLAUDE_CODE_SHELL_PREFIX").is_none() && !env.contains_key("CLAUDE_CODE_SHELL_PREFIX") {
                    let prefisso = prefisso_claude(&tmp, &mut scritture)?;
                    env.insert("CLAUDE_CODE_SHELL_PREFIX".into(), prefisso.display().to_string());
                }
            }
        }
        #[cfg(target_os = "macos")]
        { scritture.nascoste = riservate; }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            // bwrap richiede un bersaglio esistente sulla radice in sola lettura.
            // Valuta dopo aver creato le cartelle di servizio del primo avvio.
            for p in riservate {
                if p.try_exists()? && !scritture.nascoste.contains(&p) {
                    scritture.nascoste.push(p);
                }
            }
            if matches!(a.comando, Comando::Claude) {
                for p in [std::env::current_exe()?, a.regia.canonicalize()?] {
                    if p.starts_with("/tmp") && !p.starts_with(&progetto) {
                        separato(&p, &scritture.nascoste)?;
                        separato(&p, &[dati.to_owned()])?;
                        scritture.leggibili.push(p);
                    }
                }
            }
        }
        Ok(Self {
            #[cfg(target_os = "macos")]
            _accesso: accesso_mac,
            _temporanea: temporanea, tmp, progetto, scritture,
            #[cfg(windows)]
            leggibili,
        })
    }
}

/// Non creare una radice indicata dall'ambiente. Accettiamo solo una configurazione
/// esistente fuori dal progetto, con le stesse sottocartelle ammesse per quella standard.
fn radice(casa: &Path, variabile: &str, predefinita: &str) -> io::Result<PathBuf> {
    match std::env::var_os(variabile).map(PathBuf::from) {
        None => Ok(casa.join(predefinita)),
        Some(p) if p.is_absolute() => p.canonicalize(),
        Some(p) => Err(negata(&p)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "7ad001ab-f5cc-4efa-b315-027d7a80c1e3";

    #[test]
    fn login_claude_personale_solo_senza_chiave_e_senza_modello_locale() {
        assert!(login_personale(false, |_| false));
        assert!(!login_personale(true, |_| false));
        for chiave in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"] {
            assert!(!login_personale(false, |nome| nome == chiave));
        }
    }

    #[test]
    fn il_profilo_di_codex_non_puo_includere_quello_di_claude() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let profilo = casa.join("personalizzata/claude");
        std::fs::create_dir_all(&profilo).unwrap();
        let riservate = [profilo.clone()];
        for p in [&profilo, &casa.join("personalizzata"), &profilo.join("projects")] {
            assert!(separato(p, &riservate).is_err());
        }
        let codex = casa.join(".codex");
        assert!(separato(&codex, &riservate).is_ok());
        collega_cartella(&profilo, &codex).unwrap();
        assert!(separato(&codex, &riservate).is_err());
    }

    #[test]
    fn claude_in_scrittura_usa_le_memorie_salvate_e_la_barra_di_stato() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let claude = base.join("claude");
        let progetto = base.join("repo/sotto");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::create_dir_all(&progetto).unwrap();
        let barra = claude.join("statusline.sh");
        std::fs::write(&barra, "echo pronto").unwrap();
        let prepara = |nomi: &[String]| servizi_claude(&claude, &progetto, &progetto, &[], UUID, Some(nomi));
        let mut s = prepara(&["-repo".into(), "-repo-sotto".into()]).unwrap();
        for nome in ["-repo", "-repo-sotto"] {
            let memoria = claude.join("projects").join(nome).join("memory");
            assert!(s.consentite.contains(&memoria) && memoria.is_dir());
        }
        assert!(prepara(&["../altro".into()]).is_err());
        assert!(prepara(&[String::new()]).is_err());
        let alias = claude.join("projects/-alias/memory");
        std::fs::create_dir_all(alias.parent().unwrap()).unwrap();
        collega_cartella(&progetto, &alias).unwrap();
        assert!(prepara(&["-alias".into()]).is_err());
        let privata = base.join("privata");
        assert!(profilo_claude(&claude, &progetto, &base.join(".claude.json"), &privata, None, &mut s).unwrap());
        assert_eq!(std::fs::read_to_string(privata.join("statusline.sh")).unwrap(), "echo pronto");
        assert!(!s.consentite.contains(&barra));
    }

    #[test]
    fn coordinatore_claude_ritrova_la_trascrizione_cambiando_cartella() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let claude = base.join("claude");
        let stabile = base.join("dati/coordinatore");
        for n in 0..2 {
            let progetto = base.join(format!("lavoro-{n}"));
            let privata = base.join(format!("privata-{n}"));
            std::fs::create_dir(&progetto).unwrap();
            let mut s = servizi_claude(&claude, &stabile, &stabile, &[], UUID, Some(&[])).unwrap();
            assert!(profilo_claude(&claude, &progetto, &base.join(".claude.json"), &privata, Some(&stabile), &mut s).unwrap());
            let dir = privata.join("projects").join(crate::hook::nome_progetto_claude(&progetto));
            let file = dir.join(format!("{UUID}.jsonl"));
            if n == 0 {
                std::fs::write(&file, "turno").unwrap();
            }
            assert_eq!(file.canonicalize().unwrap(), s.file[0]);
            assert_eq!(std::fs::read_to_string(file).unwrap(), "turno");
        }
    }

    #[test]
    fn profilo_claude_conserva_solo_la_fiducia_e_la_prima_configurazione_del_progetto_corrente() {
        use serde_json::{Value, json};
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let claude = casa.join(".claude");
        let config = casa.join(".claude.json");
        let progetto = casa.join("progetto corrente");
        std::fs::create_dir_all(progetto.join(".git")).unwrap();
        let percorso = progetto.to_str().unwrap();
        let copia = |voce: Value| {
            let originale = json!({
                "hasCompletedOnboarding": true,
                "theme": "dark",
                "projects": {
                    (casa.to_str().unwrap()): {"hasTrustDialogAccepted": true},
                    (percorso): voce,
                    (casa.join("altro").to_str().unwrap()): {"hasTrustDialogAccepted": true}
                }
            });
            std::fs::write(&config, originale.to_string()).unwrap();
            let privata = casa.join(uuid::Uuid::new_v4().to_string());
            let mut s = servizi_claude(&claude, &progetto, &progetto, &[], UUID, None).unwrap();
            assert!(profilo_claude(&claude, &progetto, &config, &privata, None, &mut s).unwrap());
            serde_json::from_slice::<Value>(&std::fs::read(privata.join(".claude.json")).unwrap()).unwrap()
        };
        let vista = copia(json!({
            "hasTrustDialogAccepted": true, "hasCompletedProjectOnboarding": true, "projectOnboardingSeenCount": 3,
            "mcpServers": {"privato": {}}, "allowedTools": ["Bash"], "hasClaudeMdExternalIncludesApproved": true,
            "lastSessionId": "altra"
        }));
        assert_eq!(vista["projects"], json!({(percorso): {
            "hasTrustDialogAccepted": true, "hasCompletedProjectOnboarding": true, "projectOnboardingSeenCount": 3
        }}));
        let negata = copia(json!({"hasTrustDialogAccepted": false}));
        assert_eq!(negata["projects"], json!({(percorso): {"hasTrustDialogAccepted": false}}));
        assert!(copia(json!({"hasTrustDialogAccepted": "true", "projectOnboardingSeenCount": -1})).get("projects").is_none());
    }

    #[test]
    fn profilo_claude_ridotto_senza_account_e_senza_letture_ricorsive() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let claude = casa.join("profilo personalizzato");
        let progetto = casa.join("progetto");
        let privata = casa.join("privata");
        let config = casa.join(".claude.json");
        let impostazioni = claude.join("settings.json");
        let plugin = claude.join("plugins/cache/mercato/prova/1");
        let altro = claude.join("plugins/cache/mercato/prova/2");
        let spento = claude.join("plugins/cache/mercato/spento/1");
        for dir in [&plugin, &altro, &spento, &progetto.join(".claude")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let registro = claude.join("plugins/installed_plugins.json");
        let attivo = serde_json::json!({"scope":"project","projectPath":progetto,"installPath":plugin});
        let voci = serde_json::json!({"version":2,"plugins":{
            "prova@mercato":[attivo, {"scope":"local","projectPath":casa,"installPath":altro}],
            "spento@mercato":[{"scope":"user","installPath":spento}],
            "esterno@mercato":[{"scope":"user","installPath":casa}],
            "ampio@mercato":[{"scope":"user","installPath":claude.join("plugins/cache")}]
        }});
        std::fs::write(&registro, voci.to_string()).unwrap();
        let utente = r#"{"enabledPlugins":{"spento@mercato":true,"esterno@mercato":true,"ampio@mercato":true}}"#;
        std::fs::write(&impostazioni, utente).unwrap();
        std::fs::write(progetto.join(".claude/settings.local.json"), r#"{"enabledPlugins":{"prova@mercato":true,"spento@mercato":false}}"#).unwrap();
        std::fs::write(&config, r#"{"hasCompletedOnboarding":true,"theme":"light","oauthAccount":"riservato","projects":{"altro":{}}}"#).unwrap();
        let mut s = servizi_claude(&claude, &progetto, &progetto, &[], UUID, None).unwrap();
        assert!(s.leggibili.contains(&impostazioni));
        assert!(profilo_claude(&claude, &progetto, &config, &privata, None, &mut s).unwrap());
        let filtrato: serde_json::Value = serde_json::from_slice(&std::fs::read(privata.join("plugins/installed_plugins.json")).unwrap()).unwrap();
        assert_eq!(filtrato, serde_json::json!({"version":2,"plugins":{"prova@mercato":[attivo]}}));
        assert!(s.leggibili.contains(&plugin));
        let vista: serde_json::Value = serde_json::from_slice(&std::fs::read(privata.join(".claude.json")).unwrap()).unwrap();
        assert_eq!(vista, serde_json::json!({"hasCompletedOnboarding":true,"theme":"light"}));
        assert_eq!(std::fs::read_to_string(privata.join("settings.json")).unwrap(), utente);
        for nome in ["plugins/cache/mercato/prova/1", "session-env", "projects"] {
            assert_eq!(privata.join(nome).canonicalize().unwrap(), claude.join(nome));
        }
        for vietata in [&config, &claude, &claude.join("projects"), &claude.join("session-env"), &claude.join("sessions"), &altro, &spento, &registro] {
            assert!(!s.leggibili.iter().chain(&s.consentite).any(|p| vietata.starts_with(p)), "{}", vietata.display());
        }
        // Windows modifica le ACL ricorsivamente. Linux rimonta la cartella
        // ridotta in lettura su /tmp privato senza seguire i collegamenti.
        assert_eq!(s.leggibili.contains(&privata), cfg!(all(unix, not(target_os = "macos"))));
    }

    #[cfg(windows)]
    #[test]
    fn appcontainer_legge_solo_la_propria_conversazione_dal_profilo_ridotto() {
        use std::fs;
        // Apri i file per nome come fa l'agente. "type" di cmd può richiedere
        // anche di elencare la cartella padre, che deve rimanere inaccessibile.
        const FIGLIO: &str = "REGIA_PROVA_PROFILO_CLAUDE";
        if std::env::var_os(FIGLIO).is_some() {
            let profilo = PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR").unwrap());
            let turni = profilo.join(r"projects\esempio");
            let impostazioni = profilo.join("settings.json");
            assert_eq!(fs::read_to_string(&impostazioni).unwrap(), "{}");
            assert_eq!(fs::read_to_string(turni.join(format!("{UUID}.jsonl"))).unwrap(), "turno");
            assert_eq!(fs::read_to_string(profilo.join("session-env").join(UUID).join("hook")).unwrap(), "ok");
            let contenuto = fs::read_to_string(profilo.join(".claude.json")).unwrap();
            assert!(contenuto.contains("hasCompletedOnboarding") && !contenuto.contains("riservato"));
            let memoria = turni.join(r"memory\MEMORY.md");
            let scrittura = std::env::var(FIGLIO).unwrap() == "scrittura";
            assert_eq!(contenuto.contains("mcpServers"), scrittura);
            for file in [memoria, PathBuf::from("prova.txt")] {
                let esito = fs::write(file, "ok");
                if scrittura {
                    esito.unwrap();
                } else {
                    assert_eq!(esito.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                }
            }
            assert_eq!(fs::write(&impostazioni, "cambiato").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
            assert_eq!(fs::read_dir(&turni).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
            for file in [profilo.parent().unwrap().join(".claude.json"), turni.join("altrui.jsonl"), profilo.join(r"projects\altro\turni.jsonl")] {
                assert_eq!(fs::read_to_string(&file).unwrap_err().kind(), io::ErrorKind::PermissionDenied, "{}", file.display());
            }
            println!("profilo verificato");
            return;
        }
        for scrittura in [false, true] {
            prova_profilo_windows(FIGLIO, scrittura);
        }
    }

    #[cfg(windows)]
    fn prova_profilo_windows(figlio: &str, scrittura: bool) {
        use std::fs;
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let [claude, privata, progetto, tmp, dati] = [".claude", "privata", "repo", "tmp", "dati"].map(|p| casa.join(p));
        for dir in [&claude, &progetto, &tmp, &dati, &claude.join("projects/altro")] {
            fs::create_dir_all(dir).unwrap();
        }
        let config = casa.join(".claude.json");
        fs::write(&config, r#"{"hasCompletedOnboarding":true,"oauthAccount":"riservato","mcpServers":{"mio":{"command":"node"}}}"#).unwrap();
        fs::write(claude.join("settings.json"), "{}").unwrap();
        fs::write(claude.join("projects/altro/turni.jsonl"), "riservato").unwrap();
        let finto = Path::new("esempio");
        let memorie = ["esempio".into()];
        fs::create_dir_all(claude.join("projects/esempio/memory")).unwrap();
        let mut s = servizi_claude(&claude, finto, finto, &[], UUID, scrittura.then_some(&memorie)).unwrap();
        fs::write(&s.file[0], "turno").unwrap();
        fs::write(s.file[0].with_file_name("altrui.jsonl"), "riservato").unwrap();
        fs::write(claude.join("session-env").join(UUID).join("hook"), "ok").unwrap();
        assert!(profilo_claude(&claude, &progetto, &config, &privata, None, &mut s).unwrap());
        let segnali = d.path().join("dati/segnali.sock");
        let _ascolto = sistema::ipc::ascolta(&segnali).unwrap();
        let programmi = d.path().join("programmi");
        fs::create_dir(&programmi).unwrap();
        let exe = programmi.join("prova.exe");
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let sistema = std::env::var("SystemRoot").unwrap();
        let env = [("SystemRoot".into(), sistema.clone()), ("windir".into(), sistema),
            ("CLAUDE_CONFIG_DIR".into(), privata.display().to_string()), (figlio.into(), if scrittura { "scrittura" } else { "lettura" }.into())];
        let (_, _, g) = sistema::gabbia::sessione(&exe, vec![], &progetto, &tmp, &s, &[&programmi], &segnali).unwrap();
        let args = ["--exact", std::thread::current().name().unwrap(), "--nocapture"].map(String::from);
        let uscita = fs::File::create(tmp.join("uscita")).unwrap();
        let errori = fs::File::create(tmp.join("errori")).unwrap();
        let codice = g.avvia(&exe, &args, &d.path().join("repo"), &env, &uscita, &errori).unwrap().aspetta().unwrap();
        let testo = fs::read_to_string(tmp.join("uscita")).unwrap();
        let errori = fs::read_to_string(tmp.join("errori")).unwrap();
        assert!(codice == 0 && testo.contains("profilo verificato"), "{codice}: {testo} {errori}");
    }

    #[test]
    fn codex_rifiuta_progetti_che_includono_cartelle_protette() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let riservate = [casa.join(".ssh"), casa.join(".claude"), casa.join(".codex"), casa.join("app/dati")];
        let progetti = [casa.join("dev/repo"), casa.join("dev/altro")];
        for p in riservate.iter().chain(&progetti) {
            std::fs::create_dir_all(p).unwrap();
        }
        let ammessa = |p| verifica_progetto(p, &casa, &riservate, &progetti).is_ok();
        assert!(ammessa(&progetti[0]));
        for p in [&casa, &casa.join("dev"), &casa.join("app"), &riservate[0], &riservate[1], &riservate[2].join("sotto")] {
            assert!(!ammessa(p), "{}", p.display());
        }
    }

    #[test]
    fn codex_scrive_solo_i_servizi_del_profilo_privato() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let codex = base.join("utente");
        let privata = base.join("privata");
        std::fs::create_dir(&codex).unwrap();
        for nome in ["config.toml", "auth.json"] {
            std::fs::write(codex.join(nome), "originale").unwrap();
        }
        let mut s = Scritture { progetto: true, ..Default::default() };
        profilo_codex(&codex, &privata, &mut s).unwrap();
        assert_eq!(s.file, [privata.join("installation_id")]);
        assert_eq!(s.consentite, ["sessions", "thread-writer-locks", "tmp"].map(|p| privata.join(p)));
        for nome in ["config.toml", "auth.json"] {
            assert_eq!(std::fs::read_to_string(privata.join(nome)).unwrap(), "originale");
        }
        #[cfg(unix)]
        {
            let [repo, tmp, dati] = ["repo", "tmp", "dati"].map(|p| base.join(p));
            for p in [&repo, &tmp, &dati] {
                std::fs::create_dir(p).unwrap();
            }
            let segnali = dati.join("segnali.sock");
            let _presa = sistema::ipc::ascolta(&segnali).unwrap();
            let script = r#"
                cd ../privata || exit 1
                echo ok >> installation_id || exit 2
                chmod 600 installation_id || exit 8
                echo ok > thread-writer-locks/prova || exit 3
                echo ok > sessions/turno || exit 4
                (echo no > config.toml) && exit 5
                (echo no > auth.json) && exit 6
                (echo no > altro) && exit 7
                exit 0
            "#;
            let c = sistema::sola_lettura::comando(&repo, &tmp, &s, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
            if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
                && c.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
                return;
            }
            let (p, args) = c.unwrap();
            let o = std::process::Command::new(p).args(args).current_dir(&repo).env_remove("BASH_ENV").output().unwrap();
            assert!(o.status.success(), "{o:?}");
            copia_configurazione(&codex, &privata).unwrap();
            for nome in ["auth.json", "config.toml"] {
                std::fs::write(privata.join(nome), "privato").unwrap();
                assert_eq!(std::fs::read_to_string(codex.join(nome)).unwrap(), "originale");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn sessioni_nascondono_i_segreti_e_conservano_il_proprio_login() {
        use std::{fs, process::Command};
        const FIGLIO: &str = "REGIA_PROVA_PROFILI";
        let Some(base) = std::env::var_os(FIGLIO) else {
            let d = tempfile::tempdir_in("/tmp").unwrap();
            let base = d.path().canonicalize().unwrap();
            let nome = std::thread::current().name().unwrap().to_string();
            let o = Command::new(std::env::current_exe().unwrap()).args(["--exact", &nome])
                .env_clear().env("PATH", "/usr/bin:/bin").env(FIGLIO, &base).env("HOME", base.join("casa"))
                .env("REGIA_DATI", base.join("dati")).env("REGIA_DIARI", base.join("diari"))
                .env("CODEX_HOME", base.join("codex")).env("CLAUDE_CONFIG_DIR", base.join("claude"))
                .envs(std::env::var("REGIA_BWRAP_OBBLIGATORIO").map(|v| ("REGIA_BWRAP_OBBLIGATORIO", v)))
                .output().unwrap();
            assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("1 passed"), "{o:?}");
            return;
        };
        let base = Path::new(&base);
        let repo = base.join("repo");
        let segnali = base.join("dati/segnali.sock");
        let casa = base.join("casa");
        for dir in [&repo, &base.join("dati"), &base.join("codex/sessions"), &base.join("claude")] {
            fs::create_dir_all(dir).unwrap();
        }
        let _ascolto = sistema::ipc::ascolta(&segnali).unwrap();
        let vietati = [
            ".ssh/prova", ".aws/prova", ".gnupg/prova", ".netrc", ".git-credentials", ".docker/prova", ".kube/prova",
            ".config/gh/prova", "Library/Keychains/prova", ".codex/auth.json", ".claude/.credentials.json",
            "../codex/sessions/altra", "../codex/privato", "../claude/privato",
            #[cfg(target_os = "linux")]
            ".local/share/keyrings/prova",
        ];
        for nome in vietati {
            let p = casa.join(nome);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "privato").unwrap();
        }
        std::os::unix::fs::symlink(casa.join(".ssh"), repo.join("alias")).unwrap();
        fs::write(base.join("codex/auth.json"), "accesso-codex").unwrap();
        fs::write(base.join("codex/config.toml"), "config").unwrap();
        let config = serde_json::json!({
            "hasCompletedOnboarding": true,
            "mcpServers": {"globale": {"command": "node"}},
            "projects": {
                (repo.to_str().unwrap()): {"mcpServers": {"locale": {"command": "uv"}}, "disabledMcpServers": ["globale"]},
                "altro": {"mcpServers": {"escluso": {"command": "npx"}}}
            }
        });
        fs::write(base.join("claude/.claude.json"), config.to_string()).unwrap();
        fs::write(base.join("claude/settings.json"), "{}").unwrap();
        let memoria = base.join("claude/projects").join(crate::hook::nome_progetto_claude(&repo)).join("memory");
        fs::create_dir_all(&memoria).unwrap();
        let altra = base.join("claude/projects/altro/memory");
        fs::create_dir_all(&altra).unwrap();
        fs::write(altra.join("MEMORY.md"), "privato").unwrap();
        for (codex, ruolo) in [(true, Ruolo::Normale), (true, Ruolo::SolaLettura), (false, Ruolo::Normale), (false, Ruolo::SolaLettura)] {
            fs::write(base.join("claude/.credentials.json"), "accesso-claude").unwrap();
            let avvio = Avvio {
                id: 1, pty: &Default::default(), cartella: &repo, progetti: &[], memorie: &crate::hook::memorie_di_claude(&repo), uuid: UUID, segreto: "prova",
                riprendi: false, impostazioni: Path::new(""), segnali: &segnali, comando: &Comando::Claude,
                istruzioni: "", mcp: "", regia: Path::new("/usr/bin/true"), libero: None, ruolo, locale: None, codex, goose: None,
            };
            let mut env = HashMap::new();
            let g = Isolamento::prepara(&avvio, &mut env).unwrap();
            assert_eq!(g.scritture.progetto, ruolo == Ruolo::Normale, "{ruolo:?}, codex={codex}");
            if !codex {
                let file = Path::new(&env["CLAUDE_CONFIG_DIR"]).join(".claude.json");
                let vista: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
                assert!(vista["projects"]["altro"].is_null());
                if ruolo == Ruolo::Normale {
                    assert_eq!(vista["mcpServers"], config["mcpServers"]);
                    assert_eq!(vista["projects"][repo.to_str().unwrap()]["disabledMcpServers"], serde_json::json!(["globale"]));
                    assert_eq!(vista["projects"][repo.to_str().unwrap()]["mcpServers"], config["projects"][repo.to_str().unwrap()]["mcpServers"]);
                    for nome in ["npm_config_cache", "UV_CACHE_DIR"] {
                        assert!(Path::new(&env[nome]).starts_with(&g.tmp));
                    }
                } else {
                    assert!(vista["mcpServers"].is_null());
                }
            }
            let script = r#"
                for p in "$@" alias/prova; do
                    test -z "$(cat "$p" 2>/dev/null)" || { echo "$p"; exit 1; }
                done
                if [ -n "$CODEX_HOME" ]; then
                    test "$(cat "$CODEX_HOME/auth.json")" = accesso-codex || exit 2
                    test "$(cat "$CODEX_HOME/config.toml")" = config || exit 3
                    test -z "$(cat ../claude/.credentials.json)" || exit 4
                    test -z "$(cat "$CODEX_HOME/sessions/altra")" || exit 5
                else
                    test "$(cat "$CLAUDE_CONFIG_DIR/.credentials.json")" = accesso-claude || exit 6
                    test -z "$(cat ../codex/auth.json)" || exit 7
                    test "$(cat "$CLAUDE_CONFIG_DIR/settings.json")" = '{}' || exit 8
                    (echo no > "$CLAUDE_CONFIG_DIR/settings.json") && exit 9
                    test -z "$(cat "$CLAUDE_CONFIG_DIR/projects/altro/memory/MEMORY.md")" || exit 10
                    if [ "$SCRITTURA" = si ]; then
                        echo ok > progetto || exit 11
                        echo ok > "$MEMORIA/MEMORY.md" || exit 12
                        mkdir "$npm_config_cache" "$UV_CACHE_DIR" || exit 13
                    else
                        test "$(cat "$MEMORIA/MEMORY.md")" = ok || exit 14
                        (echo no > "$MEMORIA/MEMORY.md") && exit 15
                    fi
                    exit 0
                fi
            "#;
            let mut args = vec!["-c".into(), script.into(), "sh".into()];
            args.extend(vietati.map(|p| casa.join(p).display().to_string()));
            let c = sistema::sola_lettura::comando(&repo, &g.tmp, &g.scritture, &segnali, Path::new("/bin/sh"), args);
            if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
                && c.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
                return;
            }
            let (p, args) = c.unwrap();
            let o = Command::new(p).args(args).current_dir(&repo).env_clear().env("PATH", "/usr/bin:/bin").envs(env)
                .env("MEMORIA", &memoria).env("SCRITTURA", if ruolo == Ruolo::Normale { "si" } else { "no" }).output().unwrap();
            assert!(o.status.success(), "{ruolo:?}, codex={codex}: {o:?}");
            #[cfg(target_os = "macos")]
            {
                let prova_security = |g: &Isolamento| {
                    let (p, args) = sistema::sola_lettura::comando(&repo, &g.tmp, &g.scritture, &segnali, Path::new("/bin/sh"),
                        vec!["-c".into(), "/usr/bin/security -h".into()]).unwrap();
                    let o = Command::new(p).args(args).current_dir(&repo).env_clear().env("HOME", &casa).output().unwrap();
                    assert_eq!(o.status.code(), Some(126));
                };
                prova_security(&g);
                if !codex {
                    fs::remove_file(base.join("claude/.credentials.json")).unwrap();
                    fs::write(casa.join("security"), r#"#!/bin/sh
[ "$1" = find-generic-password ] || exit 1
echo '{"claudeAiOauth":{"accessToken":"fittizio"}}'
"#).unwrap();
                    sistema::file::eseguibile(&casa.join("security")).unwrap();
                    let mut ambiente = HashMap::new();
                    let login = Isolamento::prepara(&avvio, &mut ambiente).unwrap();
                    prova_security(&login);
                    let file = Path::new(&ambiente["CLAUDE_CONFIG_DIR"]).join(".credentials.json");
                    assert!(file.is_file() && login.scritture.leggibili.contains(&file));
                    assert!(!login.scritture.file.contains(&file));
                    drop(login);
                    assert!(!file.exists());
                    let mut chiave = HashMap::from([("ANTHROPIC_API_KEY".into(), "prova".into())]);
                    let senza_login = Isolamento::prepara(&avvio, &mut chiave).unwrap();
                    prova_security(&senza_login);
                    assert!(!Path::new(&chiave["CLAUDE_CONFIG_DIR"]).join(".credentials.json").exists());
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn codex_non_legge_il_profilo_claude_neppure_scrivendo_nel_progetto() {
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let base = d.path().canonicalize().unwrap();
        let [repo, tmp, dati, claude] = ["repo", "tmp", "dati", ".claude"].map(|p| base.join(p));
        for p in [&repo, &tmp, &dati, &claude.join("projects/altro")] {
            std::fs::create_dir_all(p).unwrap();
        }
        std::os::unix::fs::symlink(&claude, repo.join("alias")).unwrap();
        for p in [base.join(".claude.json"), claude.join(".credentials.json"), claude.join("projects/altro/turni.jsonl")] {
            std::fs::write(p, "riservato").unwrap();
        }
        let segnali = dati.join("segnali.sock");
        let _presa = sistema::ipc::ascolta(&segnali).unwrap();
        for progetto in [false, true] {
            let s = Scritture { progetto, nascoste: riservate_claude(&base).unwrap(), ..Default::default() };
            let script = r#"
                cat alias/projects/altro/turni.jsonl && exit 1
                cat ../.claude/.credentials.json && exit 2
                test -z "$(cat ../.claude.json)" || exit 3
                echo ok > "$TMPDIR/prova"
            "#;
            let c = sistema::sola_lettura::comando(&repo, &tmp, &s, &segnali, Path::new("/bin/sh"), vec!["-c".into(), script.into()]);
            if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
                && c.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
                return;
            }
            let (p, args) = c.unwrap();
            let o = std::process::Command::new(p).args(args).current_dir(&repo).env_remove("BASH_ENV").env("TMPDIR", &tmp).output().unwrap();
            assert!(o.status.success() && o.stdout.is_empty(), "{o:?}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn hook_senza_shebang_con_here_document_nella_gabbia() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let casa = d.path().canonicalize().unwrap();
        let progetto = casa.join("progetto");
        let tmp = d.path().join("tmp privata");
        std::fs::create_dir(&progetto).unwrap();
        std::fs::create_dir(&tmp).unwrap();
        // Come run-hook.cmd, eseguibile senza #! con un blocco per Windows.
        let hook = casa.join("run-hook.cmd");
        std::fs::write(&hook, ": <<'X' || exit 1\nblocco\nX\necho ok > \"$CLAUDE_ENV_FILE\"\n").unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o700)).unwrap();
        let claude = casa.join(".claude");
        let mut scritture = servizi_claude(&claude, &progetto, &progetto, &[], UUID, None).unwrap();
        let file = claude.join("session-env").join(UUID).join("sessionstart-hook-2.sh");
        let prefisso = prefisso_claude(&tmp.canonicalize().unwrap(), &mut scritture).unwrap();
        let dati = tempfile::tempdir().unwrap();
        let segnali = dati.path().join("segnali.sock");
        let _ascolto = sistema::ipc::ascolta(&segnali).unwrap();
        let esegui = |script: &str| {
            let (p, args) = sistema::sola_lettura::comando(&progetto, &tmp, &scritture, &segnali, &prefisso, vec![script.into()]).unwrap();
            let mut c = std::process::Command::new(p);
            c.args(args).current_dir(&progetto).env("TMPDIR", &tmp).env_remove("CLAUDE_ENV_FILE");
            c
        };
        let o = esegui("../run-hook.cmd session-start").env("CLAUDE_ENV_FILE", &file).output().unwrap();
        assert!(o.status.success() && o.stderr.is_empty(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read_to_string(file).unwrap(), "ok\n");
        let o = esegui(r#"printf '%s' 'server mcp'"#).output().unwrap();
        assert!(o.status.success() && o.stdout == b"server mcp");
        assert!(!esegui(r#"rm "$TMPDIR/avvio/shell""#).output().unwrap().status.success());
        assert!(prefisso.is_file());
    }

    #[test]
    fn ambiente_degli_hook_solo_per_la_sessione_corrente() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let ambienti = claude.join("session-env");
        let altro = ambienti.join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&altro).unwrap();
        let progetto = Path::new("/progetto");
        let prepara = |uuid| servizi_claude(&claude, progetto, progetto, &[], uuid, None);
        for invalido in ["", ".", "../altro", "sotto/cartella"] {
            assert!(prepara(invalido).is_err());
        }
        let cartella = ambienti.join(UUID);
        for _ in 0..2 {
            let scritture = prepara(UUID).unwrap();
            assert!(cartella.is_dir() && scritture.consentite.contains(&cartella));
            assert!(!scritture.consentite.iter().any(|p| altro.starts_with(p)));
        }
    }

    #[test]
    fn ambiente_degli_hook_rifiuta_collegamenti_anche_nel_genitore() {
        for relativa in [PathBuf::from("session-env"), Path::new("session-env").join(UUID)] {
            let d = tempfile::tempdir().unwrap();
            let link = d.path().join(".claude").join(relativa);
            let altra = d.path().join("altra");
            std::fs::create_dir_all(link.parent().unwrap()).unwrap();
            std::fs::create_dir(&altra).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&altra, &link).unwrap();
            #[cfg(windows)]
            assert!(std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/J"]).arg(&link).arg(&altra).status().unwrap().success());
            let claude = d.path().canonicalize().unwrap().join(".claude");
            let progetto = Path::new("/progetto");
            assert!(servizi_claude(&claude, progetto, progetto, &[], UUID, None).is_err());
            assert!(!altra.join(UUID).exists());
        }
    }

    #[test]
    fn solo_il_proprio_uuid_anche_per_un_progetto_nuovo_e_il_suo_alias() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let cartelle = || servizi_claude(&claude, Path::new("/alias"), Path::new("/progetto"), &[], UUID, None);
        let scritture = cartelle().unwrap();
        assert_eq!(scritture.consentite.len(), 3);
        assert_eq!(scritture.file.len(), 2);
        for nome in ["-alias", "-progetto"] {
            let dir = claude.join("projects").join(nome);
            let privata = dir.join(UUID);
            let file = privata.with_extension("jsonl");
            assert!(privata.is_dir() && scritture.consentite.contains(&privata));
            assert!(!file.exists() && scritture.file.contains(&file));
            std::fs::write(&file, "turno").unwrap();
            assert!(cartelle().unwrap().file.contains(&file));
            assert_eq!(std::fs::read_to_string(file).unwrap(), "turno");
        }
        #[cfg(unix)]
        {
            let dir = claude.join("projects/-alias");
            std::os::unix::fs::symlink(dir.join(UUID), dir.join("memory")).unwrap();
            assert!(cartelle().is_err());
        }
    }

    #[test]
    fn trascrizione_rifiuta_collegamenti_e_cartelle() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let progetto = Path::new("/progetto");
        let prepara = || servizi_claude(&claude, progetto, progetto, &[], UUID, None);
        let file = prepara().unwrap().file.remove(0);
        let altra = file.with_file_name("altra.jsonl");
        std::fs::write(&altra, "originale").unwrap();
        std::fs::hard_link(&altra, &file).unwrap();
        assert!(prepara().is_err());
        std::fs::remove_file(&file).unwrap();
        #[cfg(unix)]
        for destinazione in [&altra, &file.with_file_name("assente")] {
            std::os::unix::fs::symlink(destinazione, &file).unwrap();
            assert!(prepara().is_err());
            std::fs::remove_file(&file).unwrap();
        }
        std::fs::create_dir(&file).unwrap();
        assert!(prepara().is_err());
        assert_eq!(std::fs::read_to_string(altra).unwrap(), "originale");
    }

    #[cfg(unix)]
    #[test]
    fn claude_crea_e_riprende_solo_la_propria_trascrizione() {
        use std::fs;
        let d = tempfile::tempdir_in("/tmp").unwrap();
        let base = d.path().canonicalize().unwrap();
        let claude = base.join(".claude");
        let progetto = base.join("progetto");
        let tmp = base.join("tmp");
        let dati = base.join("dati");
        let segnali = dati.join("segnali.sock");
        let dir = claude.join("projects").join(crate::hook::nome_progetto_claude(&progetto));
        let file = dir.join(format!("{UUID}.jsonl"));
        let altro = "00000000-0000-4000-8000-000000000002";
        let sessioni = claude.join("sessions");
        for p in [&progetto, &tmp, &dati, &sessioni, &dir.join(altro), &dir.join("memory")] {
            fs::create_dir_all(p).unwrap();
        }
        let _ascolto = sistema::ipc::ascolta(&segnali).unwrap();
        let altrui = dir.join(format!("{altro}.jsonl"));
        let registro = sessioni.join("123.json");
        let memoria = dir.join("memory/MEMORY.md");
        let altro_progetto = claude.join("projects/altro");
        let altro_hook = claude.join("session-env").join(altro);
        for d in [&altro_progetto, &altro_hook] {
            fs::create_dir_all(d).unwrap();
        }
        let config = base.join(".claude.json");
        fs::write(&config, r#"{"hasCompletedOnboarding":true,"theme":"dark","oauthAccount":"riservato"}"#).unwrap();
        std::os::unix::fs::symlink(&altro_progetto, progetto.join("alias")).unwrap();
        for p in [&altrui, &registro, &memoria, &altro_progetto.join("segreto.jsonl"), &altro_hook.join("hook"), &claude.join("settings.json")] {
            fs::write(p, "originale").unwrap();
        }
        let script = r#"
            cat alias/segreto.jsonl && exit 12
            test -z "$(cat ../.claude.json)" || exit 13
            test "$(cat ../.claude/settings.json)" = originale || exit 14
            (echo cambiato > ../.claude/settings.json) && exit 15
            cat "../.claude/session-env/$3/hook" && exit 16
            cat ../.claude/sessions/123.json && exit 17
            cd "$1" || exit 1
            cat "$3.jsonl" && exit 18
            cat ../altro/segreto.jsonl && exit 19
            test "$(cat ../../settings.json)" = originale || exit 20
            echo turno >> "$2.jsonl" || exit 2
            cat "$2.jsonl" >/dev/null || exit 21
            echo ok > "$2/figlio" || exit 3
            (echo cambiato > "$3.jsonl") && exit 4
            (echo creato > nuova.jsonl) && exit 5
            (echo altro > "$3/figlio") && exit 6
            (echo altro > ../../sessions/123.json) && exit 7
            (echo nuovo > ../../sessions/456.json) && exit 8
            test "$(cat memory/MEMORY.md)" = originale || exit 9
            (echo cambiato > memory/MEMORY.md) && exit 10
            (echo nuovo > memory/nuovo) && exit 11
            rm -f "$3.jsonl" 2>/dev/null
            exit 0
        "#;
        for atteso in ["turno\n", "turno\nturno\n"] {
            let mut scritture = servizi_claude(&claude, &progetto, &progetto, &[], UUID, None).unwrap();
            scritture.nascoste.push(config.clone());
            let privata = base.join(uuid::Uuid::new_v4().to_string());
            assert!(profilo_claude(&claude, &progetto, &config, &privata, None, &mut scritture).unwrap());
            let alias = privata.join(dir.strip_prefix(&claude).unwrap());
            let args = vec!["-c".into(), script.into(), "sh".into(), alias.display().to_string(), UUID.into(), altro.into()];
            let c = sistema::sola_lettura::comando(&progetto, &tmp, &scritture, &segnali, Path::new("/bin/sh"), args);
            if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() && c.is_err() {
                eprintln!("prova senza bubblewrap utilizzabile");
                return;
            }
            let (p, args) = c.unwrap();
            let o = std::process::Command::new(p).args(args).current_dir(&progetto).env_remove("BASH_ENV").env("TMPDIR", &tmp).output().unwrap();
            assert!(o.status.success(), "{}: {}", o.status, String::from_utf8_lossy(&o.stderr));
            #[cfg(not(target_os = "macos"))]
            salva_trascrizione(&file).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), atteso);
            assert_eq!(fs::read_to_string(dir.join(UUID).join("figlio")).unwrap(), "ok\n");
            for p in [&altrui, &registro, &memoria] {
                assert_eq!(fs::read_to_string(p).unwrap(), "originale");
            }
            for p in [dir.join("nuova.jsonl"), dir.join(altro).join("figlio"), sessioni.join("456.json"), dir.join("memory/nuovo")] {
                assert!(!p.exists());
            }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn il_recupero_della_prima_trascrizione_non_segue_collegamenti_e_non_sostituisce_file() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().canonicalize().unwrap();
        std::fs::create_dir(dir.join(UUID)).unwrap();
        let file = dir.join(format!("{UUID}.jsonl"));
        let prima = sistema::sola_lettura::prima_trascrizione(&file);
        let altra = dir.join("altra.jsonl");
        std::fs::write(&altra, "altra").unwrap();
        std::os::unix::fs::symlink(&altra, &prima).unwrap();
        assert!(salva_trascrizione(&file).is_err());
        assert!(!file.exists());
        std::fs::remove_file(&prima).unwrap();
        std::fs::write(&prima, "nuova").unwrap();
        std::fs::write(&file, "esistente").unwrap();
        salva_trascrizione(&file).unwrap();
        assert_eq!(std::fs::read_to_string(file).unwrap(), "esistente");
        assert_eq!(std::fs::read_to_string(altra).unwrap(), "altra");
    }

    #[test]
    fn le_eccezioni_non_creano_cartelle_nei_progetti() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let progetto = casa.join("altro");
        std::fs::create_dir(&progetto).unwrap();
        let progetti = [progetto.clone()];
        assert!(servizio(&progetto, Path::new("sessions"), &progetti).is_err());
        std::fs::write(progetto.join(".git"), "gitdir: altrove").unwrap();
        assert!(servizio(&progetto, Path::new("sessions"), &[]).is_err());
        assert!(!progetto.join("sessions").exists());
        assert!(servizio(&casa, Path::new(".codex/sessions"), &progetti).is_ok());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&progetto, casa.join(".claude")).unwrap();
            assert!(servizio(&casa, Path::new(".claude/sessions"), &[]).is_err());
            assert!(!progetto.join("sessions").exists());
        }
    }
}
