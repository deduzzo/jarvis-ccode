//! Impostazioni di Claude Code per una sessione: hook che osservano e i confini della sessione.

use std::io;
use std::path::{Component, Path, PathBuf};

/// Eventi che Jarvis CCode ascolta. Gli hook osservano; solo `regia attendi` (permessi e domande) può
/// stampare una decisione che consente, e soltanto quella data dall'utente in Jarvis CCode.
/// `regia confine` può solo negare.
pub const EVENTI: [&str; 11] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
];

/// Racchiude un percorso tra apici singoli per la shell.
fn tra_apici(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "'\\''"))
}

/// Scrive `dir/impostazioni.json` con gli hook che chiamano `regia segnale`; ne restituisce il percorso.
/// Oltre la scadenza delle richieste (60 s), perché l'hook finisca da solo e mai ucciso a metà.
pub const ATTESA_HOOK_S: u64 = 70;

pub fn scrivi_impostazioni(dir: &Path, regia: &Path) -> io::Result<PathBuf> {
    scrivi_impostazioni_con(dir, regia, &["mcp__regia__mostra_mockup", "mcp__regia__chiedi_a_sessione", "mcp__regia__rispondi_a_sessione", "mcp__regia__esegui_deploy"], Confini::default())
}

/// Gli strumenti di Claude Code che modificano file (`MultiEdit` è quello vecchio).
pub const STRUMENTI_DI_MODIFICA: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// Dove una sessione può scrivere.
#[derive(Clone, Copy, Default)]
pub struct Confini<'a> {
    /// La cartella del progetto: fuori da qui niente modifiche. `None` per il coordinatore.
    pub cartella: Option<&'a Path>,
    /// Nessuna modifica, nemmeno dentro la cartella.
    pub sola_lettura: bool,
    /// Le cartelle della memoria automatica consentite (`memorie_di_claude`), calcolate una
    /// volta alla creazione della sessione e riusate alla ripresa.
    pub memorie: &'a [String],
    /// Il profilo originale, prima che CLAUDE_CONFIG_DIR indichi la copia privata.
    pub profilo_claude: Option<&'a Path>,
}

/// Le regole di permesso che negano, nel formato di Claude Code.
///
/// Sola lettura: i nomi nudi `Edit`, `Write`, `NotebookEdit` tolgono gli strumenti dal contesto
/// di Claude; `Edit(//**)` (percorso assoluto da `/`, su Windows ogni unità) copre anche gli
/// strumenti di modifica senza nome proprio, come il vecchio `MultiEdit` (scritto per nome
/// darebbe l'avviso «matches no tool» nelle versioni che non l'hanno più). Così uscire dal modo
/// plan non basta per modificare.
///
/// Il confine tra progetti non si scrive come regola deny: in Claude Code deny vince sempre su
/// allow e una negazione `!` non ritaglia regole ancorate con `//`, quindi «tutto tranne la
/// cartella» non si esprime. Lo fanno `blockWritesOutsideWorkingDirectories` e l'hook
/// `regia confine` (vedi `scrivi_impostazioni_con`).
pub fn regole_negate(c: Confini) -> Vec<String> {
    if !c.sola_lettura {
        return Vec::new();
    }
    ["Edit", "Write", "NotebookEdit", "Edit(//**)"].iter().map(|s| s.to_string()).collect()
}

/// Come `scrivi_impostazioni`, con gli strumenti consentiti senza chiedere e i confini.
pub fn scrivi_impostazioni_con(dir: &Path, regia: &Path, consentiti: &[&str], confini: Confini) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let comando = format!("{} segnale", tra_apici(regia));
    let attendi = format!("{} attendi", tra_apici(regia));
    let mut hooks = serde_json::Map::new();
    for ev in EVENTI {
        let mut voci = vec![serde_json::json!({ "hooks": [{ "type": "command", "command": comando, "timeout": 5 }] })];
        // Permessi e domande aspettano anche la risposta da Jarvis CCode (al più 60 s: poi il permesso si nega da solo e la domanda passa al terminale).
        let aspetta = serde_json::json!({ "type": "command", "command": attendi, "timeout": ATTESA_HOOK_S });
        match ev {
            "PermissionRequest" => voci.push(serde_json::json!({ "hooks": [aspetta] })),
            "PreToolUse" => voci.push(serde_json::json!({ "matcher": "AskUserQuestion", "hooks": [aspetta] })),
            _ => {}
        }
        // Il confine anche con un Claude Code che non conosce `blockWritesOutsideWorkingDirectories`
        // (prima della 2.1.314 la chiave è ignorata in silenzio). L'hook nega e basta.
        if ev == "PreToolUse"
            && let Some(cartella) = confini.cartella
        {
            let mut confine = format!("{} confine {}", tra_apici(regia), tra_apici(cartella));
            if confini.sola_lettura {
                confine.push_str(" --sola-lettura");
            } else if let Some(p) = confini.profilo_claude.filter(|p| p.is_absolute())
                && let Ok(fisico) = p.canonicalize()
            {
                confine.push_str(&format!(" --profilo-claude {}", tra_apici(&fisico)));
            }
            // Solo lettere, cifre e `-`: niente da proteggere per la shell.
            for m in confini.memorie.iter().filter(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
                confine.push_str(&format!(" --memoria {m}"));
            }
            voci.push(serde_json::json!({ "matcher": STRUMENTI_DI_MODIFICA.join("|"), "hooks": [{ "type": "command", "command": confine, "timeout": 5 }] }));
        }
        hooks.insert(ev.to_string(), serde_json::Value::Array(voci));
    }
    // Un accesso riuscito con `/login`: le sessioni bloccate devono rileggere le credenziali.
    hooks.insert("Notification".into(), serde_json::json!([{ "matcher": "auth_success", "hooks": [{ "type": "command", "command": comando, "timeout": 5 }] }]));
    let mut permessi = serde_json::json!({ "allow": consentiti });
    let negate = regole_negate(confini);
    if !negate.is_empty() {
        permessi["deny"] = negate.into();
    }
    if confini.cartella.is_some() {
        // Edit, Write e NotebookEdit rifiutano i percorsi fuori dalle cartelle di lavoro in ogni
        // modo di permesso. Non vale per Bash: lì resta la richiesta di permesso all'utente.
        permessi["blockWritesOutsideWorkingDirectories"] = true.into();
    }
    // Una domanda senza risposta non ferma il turno: dopo un minuto Claude prosegue da solo.
    let v = serde_json::json!({ "hooks": hooks, "permissions": permessi, "askUserQuestionTimeout": "60s" });
    let f = dir.join("impostazioni.json");
    let tmp = dir.join(format!("impostazioni.json.{}.nuovo", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(&v)?)?;
    std::fs::rename(&tmp, &f)?;
    Ok(f)
}

/// Il percorso come lo vede il filesystem: si canonicalizza il prefisso più lungo che esiste del
/// percorso grezzo (così `..` dopo un collegamento simbolico va dove va davvero), poi si
/// aggiungono i componenti che non esistono ancora. Un `..` fra questi non si può risolvere
/// senza indovinare: `None`, e chi chiama nega. Un file nuovo in una cartella che è un
/// collegamento verso fuori resta fuori.
fn risolvi(p: &Path) -> Option<PathBuf> {
    let parti: Vec<Component> = p.components().collect();
    for k in (0..=parti.len()).rev() {
        let prefisso: PathBuf = parti[..k].iter().collect();
        if prefisso.as_os_str().is_empty() {
            continue;
        }
        let Ok(vero) = std::fs::canonicalize(&prefisso) else { continue };
        let mut fuori = vero;
        for c in &parti[k..] {
            match c {
                Component::CurDir => {}
                Component::Normal(n) => fuori.push(n),
                _ => return None,
            }
        }
        return Some(fuori);
    }
    None
}

/// Il nome della cartella di Claude Code in `~/.claude/projects` per un percorso: ogni carattere
/// che non è una lettera o una cifra ASCII diventa `-` (`/Users/a/my.app` → `-Users-a-my-app`).
pub fn nome_progetto_claude(p: &Path) -> String {
    p.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// La radice del repository git della cartella: la memoria automatica di
/// Claude Code è per repository, sottocartelle e worktree compresi. Il file `.git` di un worktree
/// lo può scrivere la sessione stessa, quindi non ci si fida di quello che dice: la cartella a cui
/// punta deve essere `<radice>/.git/worktrees/<nome>` e il suo file `gitdir` deve puntare di nuovo
/// a questo `.git`. Altrimenti vale solo la cartella del `.git`.
fn radice_git(cartella: &Path) -> Option<PathBuf> {
    for d in cartella.ancestors() {
        let g = d.join(".git");
        let Ok(m) = std::fs::symlink_metadata(&g) else { continue };
        if m.is_dir() {
            return Some(d.to_path_buf());
        }
        if !m.is_file() {
            return None;
        }
        return Some(radice_worktree(cartella, d, &g).unwrap_or_else(|| d.to_path_buf()));
    }
    None
}

/// Una radice dentro la cartella stessa non vale: la sessione potrebbe aver costruito lì un
/// `<x>/.git/worktrees/<n>/gitdir` finto che punta indietro al suo `.git`.
fn radice_worktree(cartella: &Path, d: &Path, g: &Path) -> Option<PathBuf> {
    let t = std::fs::read_to_string(g).ok()?;
    let dir = PathBuf::from(t.trim().strip_prefix("gitdir:")?.trim());
    let dir = std::fs::canonicalize(if dir.is_absolute() { dir } else { d.join(dir) }).ok()?;
    let worktrees = dir.parent()?;
    let git = worktrees.parent()?;
    if worktrees.file_name()? != "worktrees" || git.file_name()? != ".git" || !std::fs::symlink_metadata(git).ok()?.is_dir() {
        return None;
    }
    if git.starts_with(std::fs::canonicalize(cartella).ok()?) {
        return None;
    }
    let indietro = PathBuf::from(std::fs::read_to_string(dir.join("gitdir")).ok()?.trim());
    // Con `git worktree add --relative-paths` il percorso è relativo alla cartella del worktree nel repository.
    let indietro = if indietro.is_absolute() { indietro } else { dir.join(indietro) };
    (std::fs::canonicalize(indietro).ok()? == std::fs::canonicalize(g).ok()?).then(|| git.parent().map(Path::to_path_buf))?
}

/// I nomi delle cartelle di Claude Code (in `~/.claude/projects`) dove la sessione può scrivere la
/// memoria automatica. Si calcolano una volta, alla creazione della sessione, e si salvano con
/// lei: quello che la sessione scrive dopo (un `.git` finto, per esempio) non allarga il confine.
pub fn memorie_di_claude(cartella: &Path) -> Vec<String> {
    let mut v = vec![nome_progetto_claude(cartella)];
    v.extend(radice_git(cartella).map(|r| nome_progetto_claude(&r)));
    if let Ok(vera) = std::fs::canonicalize(cartella) {
        v.push(nome_progetto_claude(&vera));
        v.extend(radice_git(&vera).map(|r| nome_progetto_claude(&r)));
    }
    v.sort();
    v.dedup();
    v
}

/// I file che Claude Code scrive per sé fuori dal progetto: i piani e la memoria automatica di
/// questo progetto (`memorie`, da `memorie_di_claude`), non quella degli altri.
fn proprio_di_claude(p: &Path, memorie: &[String], casa: &Path, profilo: Option<&Path>) -> bool {
    let claude = risolvi(&casa.join(".claude")).unwrap_or_else(|| casa.join(".claude"));
    if p.starts_with(claude.join("plans")) {
        return true;
    }
    // Solo le memorie seguono il profilo fissato dal custode. Non fidarsi
    // di CLAUDE_CONFIG_DIR nell'ambiente della sessione o di un suo alias.
    let Ok(r) = p.strip_prefix(profilo.unwrap_or(&claude).join("projects")) else { return false };
    let mut c = r.components();
    let (Some(nome), Some(memoria)) = (c.next(), c.next()) else { return false };
    memoria.as_os_str() == "memory" && memorie.iter().any(|m| nome.as_os_str() == m.as_str())
}

/// L'esito di `regia confine` per un evento `PreToolUse`: un JSON che nega, oppure niente.
/// Mai un consenso: dentro la cartella decide Claude Code come sempre.
pub fn esito_confine(evento: &serde_json::Value, cartella: &Path, sola_lettura: bool, memorie: &[String], casa: &Path) -> Option<serde_json::Value> {
    esito_confine_con(evento, cartella, sola_lettura, memorie, casa, None)
}

pub fn esito_confine_con(
    evento: &serde_json::Value, cartella: &Path, sola_lettura: bool, memorie: &[String], casa: &Path, profilo: Option<&Path>,
) -> Option<serde_json::Value> {
    if evento["hook_event_name"] != "PreToolUse" {
        return None;
    }
    let strumento = evento["tool_name"].as_str()?;
    if !STRUMENTI_DI_MODIFICA.contains(&strumento) {
        return None;
    }
    let nega = |motivo: String| {
        let motivo = format!("{motivo} Non riprovare né aggirare la gabbia. Per una domanda usa chiedi_a_sessione con la sessione del progetto; per una modifica affidala con scrivi_a_sessione (lavoro = true). Se non sai a chi, chiedi a @coordinatore.");
        Some(serde_json::json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": motivo } }))
    };
    if sola_lettura {
        return nega("Sessione in sola lettura di Jarvis CCode: niente modifiche ai file.".into());
    }
    let input = &evento["tool_input"];
    let Some(p) = input["file_path"].as_str().or(input["notebook_path"].as_str()).filter(|p| !p.is_empty()) else {
        return nega("Jarvis CCode non trova il percorso del file da modificare: modifica negata.".into());
    };
    let p = if p == "~" {
        casa.to_path_buf()
    } else if let Some(r) = p.strip_prefix("~/") {
        casa.join(r)
    } else {
        let base = evento["cwd"].as_str().filter(|c| !c.is_empty()).map(PathBuf::from).unwrap_or_else(|| cartella.to_path_buf());
        base.join(p)
    };
    let Some(vero) = risolvi(&p) else {
        return nega(format!("{}: «..» in una cartella che non esiste, Jarvis CCode non sa dove finirebbe: modifica negata.", p.display()));
    };
    let radice = risolvi(cartella).unwrap_or_else(|| cartella.to_path_buf());
    if vero.starts_with(&radice) || proprio_di_claude(&vero, memorie, casa, profilo) {
        return None;
    }
    nega(format!(
        "{} è fuori dalla cartella del progetto ({}). Jarvis CCode ha negato la modifica.",
        vero.display(),
        cartella.display()
    ))
}

/// I file che lo strumento appena usato ha scritto nel progetto di un'altra istanza, con la
/// cartella di quel progetto. Conta solo ciò che sta nelle cartelle dei progetti (`radici`) e
/// fuori da `cartella`. Non blocca niente: serve al coordinatore per verificare. I comandi della
/// shell non dicono quali file scrivono e qui non compaiono.
pub fn fuori_cartella(evento: &serde_json::Value, cartella: &Path, radici: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let input = &evento["tool_input"];
    let scritti: Vec<&str> = match evento["tool_name"].as_str() {
        Some(s) if STRUMENTI_DI_MODIFICA.contains(&s) => input["file_path"].as_str().or(input["notebook_path"].as_str()).into_iter().collect(),
        // La patch di Codex nomina i file nelle sue intestazioni.
        Some("apply_patch") => input["command"].as_str().or(input["input"].as_str()).unwrap_or_default().lines()
            .filter_map(|r| ["*** Add File: ", "*** Update File: ", "*** Delete File: ", "*** Move to: "].iter().find_map(|p| r.strip_prefix(p)))
            .map(str::trim).collect(),
        _ => return Vec::new(),
    };
    let base = evento["cwd"].as_str().filter(|c| !c.is_empty()).map_or(cartella, Path::new);
    let mia = risolvi(cartella).unwrap_or_else(|| cartella.to_path_buf());
    let radici: Vec<PathBuf> = radici.iter().filter_map(|r| r.canonicalize().ok()).collect();
    scritti.into_iter().filter(|p| !p.is_empty())
        .filter_map(|p| risolvi(&base.join(p)))
        .filter(|p| !p.starts_with(&mia))
        .filter_map(|p| {
            // Con basi annidate vale la più interna.
            let radice = radici.iter().filter(|r| p.starts_with(r)).max_by_key(|r| r.components().count())?;
            let progetto = radice.join(p.strip_prefix(radice).ok()?.components().next()?);
            Some((progetto, p))
        })
        .collect()
}

/// Gli eventi che anche Codex manda, con lo stesso JSON di Claude Code.
pub const EVENTI_CODEX: [&str; 9] =
    ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Stop", "SessionEnd", "SubagentStart", "SubagentStop"];

/// Gli hook di Jarvis CCode per Codex, come argomenti `-c hooks.<Evento>=[…]` (TOML in linea):
/// valgono solo per quella sessione, la configurazione di Codex non cambia.
pub fn argomenti_codex(regia: &Path) -> Vec<String> {
    hook_codex(regia, &EVENTI_CODEX)
}

/// Al coordinatore serve l'id anche se viene interrotto al primo turno.
pub(crate) fn avvio_codex(regia: &Path) -> Vec<String> {
    hook_codex(regia, &["SessionStart"])
}

fn hook_codex(regia: &Path, eventi: &[&str]) -> Vec<String> {
    let s = |x: &str| serde_json::Value::String(x.to_string()).to_string();
    let segnale = s(&format!("{} segnale", tra_apici(regia)));
    let attendi = s(&format!("{} attendi", tra_apici(regia)));
    let mut v = Vec::new();
    for &ev in eventi {
        // Codex concede a SessionEnd al più 3 s.
        let t = if ev == "SessionEnd" { 3 } else { 5 };
        let mut voci = vec![format!("{{hooks=[{{type=\"command\",command={segnale},timeout={t}}}]}}")];
        if ev == "PermissionRequest" {
            voci.push(format!("{{hooks=[{{type=\"command\",command={attendi},timeout={ATTESA_HOOK_S}}}]}}"));
        }
        v.push("-c".into());
        v.push(format!("hooks.{ev}=[{}]", voci.join(",")));
    }
    v
}

/// Il progetto potrebbe avere configurazione di Codex sua: con `--dangerously-bypass-hook-trust`
/// i suoi hook partirebbero senza la fiducia dell'utente. Si risale dalla cartella fino alla
/// radice (Codex legge `.codex` anche nelle cartelle sopra): una qualsiasi `.codex` che non sia
/// quella dell'utente, o una cartella illeggibile, e Jarvis CCode non salta la fiducia.
pub fn progetto_con_hook_codex(cartella: &Path) -> bool {
    let personale = std::fs::canonicalize(sistema::cartelle::casa().join(".codex")).ok();
    let Ok(cartella) = std::fs::canonicalize(cartella) else { return true };
    for d in cartella.ancestors() {
        let c = d.join(".codex");
        match std::fs::symlink_metadata(&c) {
            Ok(_) if personale.as_deref().is_some_and(|p| p == c) => {}
            Ok(_) => return true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return true,
        }
    }
    false
}

/// Gli eventi di Goose che Jarvis CCode ascolta (Goose non ne ha per i permessi: li chiede nel
/// suo terminale).
pub const EVENTI_GOOSE: [&str; 7] = ["SessionStart", "SessionEnd", "Stop", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure"];

/// Porta il JSON degli hook di Goose nella forma di Claude Code: `event` → `hook_event_name`,
/// `message` → `prompt`, `working_dir` → `cwd`. Quello di Claude Code e di Codex resta com'è.
pub fn normalizza(mut v: serde_json::Value) -> serde_json::Value {
    if let Some(o) = v.as_object_mut()
        && !o.contains_key("hook_event_name")
        && let Some(ev) = o.get("event").cloned()
    {
        o.insert("hook_event_name".into(), ev);
        for (da, a) in [("message", "prompt"), ("working_dir", "cwd")] {
            if !o.contains_key(a)
                && let Some(x) = o.get(da).cloned()
            {
                o.insert(a.into(), x);
            }
        }
    }
    v
}

/// Il plugin di Jarvis CCode per Goose, in `<casa>/.agents/plugins/jarvis-ccode`: Goose non prende
/// hook per una sola sessione. Fuori da Jarvis CCode non fa niente: `regia segnale` senza le
/// variabili della sessione esce subito. Si riscrive solo se cambia (per esempio il percorso).
pub fn installa_plugin_goose(casa: &Path, regia: &Path) -> io::Result<()> {
    let dir = casa.join(".agents").join("plugins").join("jarvis-ccode");
    let comando = format!("{} segnale", tra_apici(regia));
    let mut hooks = serde_json::Map::new();
    for ev in EVENTI_GOOSE {
        let t = if ev == "SessionEnd" { 3 } else { 5 };
        hooks.insert(ev.to_string(), serde_json::json!([{ "hooks": [{ "type": "command", "command": comando, "timeout": t }] }]));
    }
    let file = dir.join("hooks").join("hooks.json");
    let nuovo = serde_json::to_vec_pretty(&serde_json::json!({ "hooks": hooks }))?;
    if std::fs::read(&file).is_ok_and(|v| v == nuovo) {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("hooks"))?;
    let manifesto = serde_json::json!({ "name": "jarvis-ccode", "version": "1.0.0", "description": "Jarvis CCode: avvisa il mosaico di prompt, strumenti e fine turno delle sessioni Goose aperte da Jarvis CCode." });
    std::fs::write(dir.join("plugin.json"), serde_json::to_vec_pretty(&manifesto)?)?;
    std::fs::write(&file, nuovo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eventi_dei_sottoagenti() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        for ev in ["SubagentStart", "SubagentStop"] {
            assert!(v["hooks"][ev].is_array(), "manca {ev}");
        }
    }

    #[test]
    fn permessi_e_domande_aspettano_regia() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let p = &v["hooks"]["PermissionRequest"];
        assert!(p.to_string().contains("regia' attendi") && p.to_string().contains("regia' segnale"));
        let q = v["hooks"]["PreToolUse"].as_array().unwrap();
        let a = q.iter().find(|x| x.to_string().contains("attendi")).unwrap();
        assert_eq!(a["matcher"], "AskUserQuestion");
        assert_eq!(a["hooks"][0]["timeout"], 70);
        assert!(!v["hooks"]["Stop"].to_string().contains("attendi"));
    }

    /// Lo strumento del mockup non chiede permesso: mostrare una pagina locale non fa nulla da
    /// sé, la decisione resta dell'utente nel pannello.
    #[test]
    fn una_domanda_senza_risposta_non_ferma_il_turno() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!(v["askUserQuestionTimeout"], "60s");
    }

    #[test]
    fn mockup_senza_permesso() {
        let d = tempfile::tempdir().unwrap();
        let f = scrivi_impostazioni(d.path(), Path::new("/x/regia")).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!(v["permissions"]["allow"], serde_json::json!(["mcp__regia__mostra_mockup", "mcp__regia__chiedi_a_sessione", "mcp__regia__rispondi_a_sessione", "mcp__regia__esegui_deploy"]));
    }

    fn leggi(f: PathBuf) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap()
    }

    #[test]
    fn confine_della_cartella_nelle_impostazioni() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let m = vec!["-tmp-progetto".to_string(), "x; rm".to_string()];
        let profilo = d.path().join("profilo dell'utente");
        std::fs::create_dir(&profilo).unwrap();
        let c = Confini { cartella: Some(&progetto), memorie: &m, profilo_claude: Some(&profilo), ..Default::default() };
        let v = leggi(scrivi_impostazioni_con(d.path(), Path::new("/x/regia"), &["mcp__regia__mostra_mockup"], c).unwrap());
        assert_eq!(v["permissions"]["blockWritesOutsideWorkingDirectories"], true);
        assert!(v["permissions"].get("deny").is_none(), "{v}");
        let pre = v["hooks"]["PreToolUse"].as_array().unwrap();
        let h = pre.iter().find(|x| x.to_string().contains("confine")).expect("hook del confine");
        assert_eq!(h["matcher"], "Edit|Write|MultiEdit|NotebookEdit");
        let cmd = h["hooks"][0]["command"].as_str().unwrap();
        // Un nome che non è solo lettere, cifre e `-` non arriva alla shell.
        let radice = tra_apici(&profilo.canonicalize().unwrap());
        assert_eq!(cmd, format!("'/x/regia' confine '{}' --profilo-claude {radice} --memoria -tmp-progetto", progetto.display()));
        // Il coordinatore resta com'era.
        let v = leggi(scrivi_impostazioni_con(d.path(), Path::new("/x/regia"), &["mcp__regia"], Confini::default()).unwrap());
        assert!(v["permissions"].get("blockWritesOutsideWorkingDirectories").is_none());
        assert!(!v.to_string().contains("confine"));
    }

    #[test]
    fn sola_lettura_nega_gli_strumenti_di_modifica() {
        let d = tempfile::tempdir().unwrap();
        let c = Confini { cartella: Some(d.path()), sola_lettura: true, ..Default::default() };
        let v = leggi(scrivi_impostazioni_con(d.path(), Path::new("/x/regia"), &[], c).unwrap());
        let deny: Vec<&str> = v["permissions"]["deny"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
        for r in ["Edit", "Write", "NotebookEdit", "Edit(//**)"] {
            assert!(deny.contains(&r), "manca {r}: {deny:?}");
        }
        assert!(v.to_string().contains("--sola-lettura"));
    }

    fn evento(strumento: &str, input: serde_json::Value, cwd: &Path) -> serde_json::Value {
        serde_json::json!({ "hook_event_name": "PreToolUse", "tool_name": strumento, "tool_input": input, "cwd": cwd })
    }

    fn negato(e: &Option<serde_json::Value>) -> bool {
        e.as_ref().is_some_and(|v| v["hookSpecificOutput"]["permissionDecision"] == "deny")
    }

    #[test]
    fn scritture_nei_progetti_altrui_riconosciute_senza_bloccare() {
        let d = tempfile::tempdir().unwrap();
        let dev = d.path().canonicalize().unwrap().join("dev");
        let (api, web) = (dev.join("api"), dev.join("web"));
        for p in [&api, &web] {
            std::fs::create_dir_all(p).unwrap();
        }
        let radici = [dev.clone()];
        let e = |strumento: &str, input: serde_json::Value| {
            fuori_cartella(&serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": strumento, "tool_input": input, "cwd": api}), &api, &radici)
        };
        let nel_web = vec![(web.clone(), web.join("src/a.rs"))];
        assert_eq!(e("Write", serde_json::json!({"file_path": web.join("src/a.rs")})), nel_web);
        assert_eq!(e("Edit", serde_json::json!({"file_path": "../web/src/a.rs"})), nel_web);
        assert_eq!(e("NotebookEdit", serde_json::json!({"notebook_path": web.join("src/a.rs")})), nel_web);
        let patch = "*** Begin Patch\n*** Update File: mio.rs\n+x\n*** Add File: ../web/src/a.rs\n+y\n*** End Patch";
        assert_eq!(e("apply_patch", serde_json::json!({"command": patch})), nel_web);
        // Un file sciolto nella cartella dei progetti è comunque fuori posto.
        assert_eq!(e("Write", serde_json::json!({"file_path": dev.join("note.md")})), vec![(dev.join("note.md"), dev.join("note.md"))]);
        // La propria cartella, il resto della casa e gli altri strumenti non contano.
        for (s, i) in [
            ("Write", serde_json::json!({"file_path": api.join("nuovo/a.rs")})),
            ("Write", serde_json::json!({"file_path": d.path().join("altrove.txt")})),
            ("Read", serde_json::json!({"file_path": web.join("src/a.rs")})),
            ("Bash", serde_json::json!({"command": "ls ../web"})),
            ("Edit", serde_json::json!({})),
        ] {
            assert!(e(s, i.clone()).is_empty(), "{s} {i}");
        }
    }

    #[test]
    fn confine_nega_fuori_e_lascia_dentro() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().join("casa");
        let p = d.path().join("progetto");
        let altro = d.path().join("progetto-altro");
        std::fs::create_dir_all(p.join("src")).unwrap();
        std::fs::create_dir_all(&altro).unwrap();
        let m = memorie_di_claude(&p);
        let e = |s: &str, k: &str, f: &Path| esito_confine(&evento(s, serde_json::json!({ k: f }), &p), &p, false, &m, &casa);
        // Dentro: nessuna decisione, decide Claude Code.
        assert_eq!(e("Edit", "file_path", &p.join("src/a.rs")), None);
        assert_eq!(e("Write", "file_path", &p.join("nuova/cartella/b.rs")), None);
        assert_eq!(e("NotebookEdit", "notebook_path", &p.join("n.ipynb")), None);
        assert_eq!(esito_confine(&evento("Write", serde_json::json!({"file_path": "src/rel.rs"}), &p), &p, false, &m, &casa), None);
        // Fuori: negato, anche con un nome che comincia come la cartella o con `..`.
        let fuori = e("Edit", "file_path", &altro.join("a.rs"));
        assert!(negato(&fuori));
        let v = fuori.unwrap();
        let motivo = v["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap();
        assert!(motivo.contains("chiedi_a_sessione") && motivo.contains("@coordinatore"), "{motivo}");
        assert!(negato(&e("Write", "file_path", &p.join("../progetto-altro/b.rs"))));
        assert!(negato(&e("MultiEdit", "file_path", Path::new("/etc/hosts"))));
        assert!(negato(&e("NotebookEdit", "notebook_path", &altro.join("n.ipynb"))));
        assert!(negato(&esito_confine(&evento("Write", serde_json::json!({"file_path": "~/.zshrc"}), &p), &p, false, &m, &casa)));
        // Senza percorso: negato.
        assert!(negato(&esito_confine(&evento("Edit", serde_json::json!({}), &p), &p, false, &m, &casa)));
        // Gli altri strumenti e gli altri eventi non si toccano.
        assert_eq!(e("Read", "file_path", Path::new("/etc/hosts")), None);
        let mut post = evento("Edit", serde_json::json!({"file_path": "/etc/hosts"}), &p);
        post["hook_event_name"] = "PostToolUse".into();
        assert_eq!(esito_confine(&post, &p, false, &m, &casa), None);
        // Piano e memoria di Claude Code restano scrivibili.
        assert_eq!(e("Write", "file_path", &casa.join(".claude/plans/piano.md")), None);
        let mia = nome_progetto_claude(&p);
        assert_eq!(e("Write", "file_path", &casa.join(format!(".claude/projects/{mia}/memory/MEMORY.md"))), None);
        assert!(negato(&e("Write", "file_path", &casa.join(".claude/settings.json"))));
        assert!(negato(&e("Write", "file_path", &casa.join(format!(".claude/projects/{mia}/altro.json")))));
    }

    #[test]
    fn memoria_solo_del_progetto_corrente() {
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().join("casa");
        let p = d.path().join("progetto");
        std::fs::create_dir_all(&p).unwrap();
        let e = |f: PathBuf| esito_confine(&evento("Write", serde_json::json!({ "file_path": f }), &p), &p, false, &memorie_di_claude(&p), &casa);
        let altro = nome_progetto_claude(&d.path().join("progetto-altro"));
        assert!(negato(&e(casa.join(format!(".claude/projects/{altro}/memory/MEMORY.md")))));
        assert_eq!(e(casa.join(format!(".claude/projects/{}/memory/MEMORY.md", nome_progetto_claude(&p)))), None);
        // Dentro un repository git la memoria è quella della radice.
        let repo = d.path().join("repo");
        let sotto = repo.join("app");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(&sotto).unwrap();
        let f = casa.join(format!(".claude/projects/{}/memory/m.md", nome_progetto_claude(&repo)));
        assert_eq!(esito_confine(&evento("Write", serde_json::json!({ "file_path": f }), &sotto), &sotto, false, &memorie_di_claude(&sotto), &casa), None);
    }

    #[test]
    fn git_finto_non_allarga_la_memoria() {
        let d = tempfile::tempdir().unwrap();
        let d = std::fs::canonicalize(d.path()).unwrap();
        // Un altro repository vero, con un worktree registrato.
        let altro = d.join("altro");
        std::fs::create_dir_all(altro.join(".git/worktrees/wt")).unwrap();
        // La sessione scrive nella sua cartella un `.git` che punta all'altro repository.
        let p = d.join("progetto");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(".git"), format!("gitdir: {}\n", altro.join(".git/worktrees/wt").display())).unwrap();
        let m = memorie_di_claude(&p);
        assert!(!m.contains(&nome_progetto_claude(&altro)), "{m:?}");
        assert!(m.contains(&nome_progetto_claude(&p)));
        // Il worktree vero: il file `gitdir` del repository punta di nuovo al suo `.git`.
        let wt = d.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", altro.join(".git/worktrees/wt").display())).unwrap();
        std::fs::write(altro.join(".git/worktrees/wt/gitdir"), format!("{}\n", wt.join(".git").display())).unwrap();
        assert!(memorie_di_claude(&wt).contains(&nome_progetto_claude(&altro)));
        // Anche con i percorsi relativi di `git worktree add --relative-paths`.
        std::fs::write(altro.join(".git/worktrees/wt/gitdir"), "../../../../wt/.git\n").unwrap();
        assert!(memorie_di_claude(&wt).contains(&nome_progetto_claude(&altro)));
        // Un percorso che non è `<radice>/.git/worktrees/<nome>`: niente.
        std::fs::create_dir_all(d.join("x/worktrees/wt")).unwrap();
        std::fs::write(d.join("x/worktrees/wt/gitdir"), format!("{}\n", p.join(".git").display())).unwrap();
        std::fs::write(p.join(".git"), format!("gitdir: {}\n", d.join("x/worktrees/wt").display())).unwrap();
        assert!(!memorie_di_claude(&p).contains(&nome_progetto_claude(&d)));
        // Una struttura finta dentro la cartella, che punta indietro al suo `.git`: non vale.
        let q = d.join("q");
        let finto = q.join("x/.git/worktrees/n");
        std::fs::create_dir_all(&finto).unwrap();
        std::fs::write(q.join(".git"), format!("gitdir: {}\n", finto.display())).unwrap();
        std::fs::write(finto.join("gitdir"), format!("{}\n", q.join(".git").display())).unwrap();
        let m = memorie_di_claude(&q);
        assert_eq!(m, vec![nome_progetto_claude(&q)], "{m:?}");
    }

    #[test]
    fn nome_della_cartella_di_claude() {
        assert_eq!(nome_progetto_claude(Path::new("/Users/a/dev/jarvis-code/.claude/x_y")), "-Users-a-dev-jarvis-code--claude-x-y");
        assert_eq!(nome_progetto_claude(Path::new("/a/Università x")), "-a-Universit--x");
    }

    #[cfg(unix)]
    #[test]
    fn punti_dopo_un_collegamento() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("progetto");
        let fuori = d.path().join("fuori/sotto");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::create_dir_all(&fuori).unwrap();
        std::os::unix::fs::symlink(&fuori, p.join("ponte")).unwrap();
        let e = |f: PathBuf| esito_confine(&evento("Write", serde_json::json!({ "file_path": f }), &p), &p, false, &[], d.path());
        // Per il filesystem `progetto/ponte/..` è `fuori`, non `progetto`.
        assert!(negato(&e(p.join("ponte/../x.rs"))));
        // `..` dopo una cartella che non esiste: negato.
        assert!(negato(&e(p.join("nuova/../x.rs"))));
        assert!(negato(&e(p.join("nuova/../../progetto/x.rs"))));
        assert_eq!(e(p.join("nuova/./x.rs")), None);
    }

    #[cfg(unix)]
    #[test]
    fn confine_segue_i_collegamenti() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("progetto");
        let fuori = d.path().join("fuori");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::create_dir_all(&fuori).unwrap();
        std::os::unix::fs::symlink(&fuori, p.join("ponte")).unwrap();
        let e = esito_confine(&evento("Write", serde_json::json!({"file_path": p.join("ponte/nuovo.rs")}), &p), &p, false, &[], d.path());
        assert!(negato(&e), "{e:?}");
    }

    #[test]
    fn sola_lettura_nega_anche_dentro() {
        let d = tempfile::tempdir().unwrap();
        let e = esito_confine(&evento("Edit", serde_json::json!({"file_path": d.path().join("a.rs")}), d.path()), d.path(), true, &[], d.path());
        assert!(negato(&e));
    }

    #[test]
    fn apici_nel_percorso() {
        assert_eq!(tra_apici(Path::new("/a b/it's/regia")), "'/a b/it'\\''s/regia'");
    }

    #[test]
    fn hook_codex_in_toml_per_la_sessione() {
        let v = argomenti_codex(Path::new("/x y/regia"));
        assert_eq!(v.len(), 2 * EVENTI_CODEX.len());
        let perm = v.iter().find(|a| a.starts_with("hooks.PermissionRequest=")).unwrap();
        assert!(perm.contains("segnale") && perm.contains("attendi") && perm.contains("timeout=70"), "{perm}");
        // Il percorso con lo spazio resta tra apici dentro la stringa TOML.
        assert!(perm.contains(r#"command="'/x y/regia' segnale""#), "{perm}");
        let d = tempfile::tempdir().unwrap();
        assert!(!progetto_con_hook_codex(d.path()));
        // Anche solo una `.codex` in una cartella sopra il progetto basta.
        let sotto = d.path().join("a/b");
        std::fs::create_dir_all(&sotto).unwrap();
        std::fs::create_dir_all(d.path().join(".codex")).unwrap();
        assert!(progetto_con_hook_codex(&sotto));
        assert!(progetto_con_hook_codex(&d.path().join("non-esiste")));
    }

    #[test]
    fn json_di_goose_come_claude_code() {
        let v = normalizza(serde_json::json!({"event": "UserPromptSubmit", "session_id": "20261220_4", "message": "ciao", "working_dir": "/p"}));
        assert_eq!(v["hook_event_name"], "UserPromptSubmit");
        assert_eq!(v["prompt"], "ciao");
        assert_eq!(v["cwd"], "/p");
        let c = serde_json::json!({"hook_event_name": "Stop", "event": "x"});
        assert_eq!(normalizza(c.clone()), c);
    }

    #[test]
    fn plugin_goose_in_una_casa_finta() {
        let d = tempfile::tempdir().unwrap();
        installa_plugin_goose(d.path(), Path::new("/A B/regia")).unwrap();
        let f = d.path().join(".agents/plugins/jarvis-ccode/hooks/hooks.json");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "'/A B/regia' segnale");
        assert!(d.path().join(".agents/plugins/jarvis-ccode/plugin.json").exists());
    }
}
