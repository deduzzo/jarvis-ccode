//! Revisioni chieste dal coordinatore a un altro modello (Codex, GLM): avversariali, di
//! sicurezza, sull'uso degli strumenti. Il revisore lavora in sola lettura nella cartella del
//! progetto; il codice esce dal computer solo dopo il consenso dell'utente per quel progetto e quel
//! revisore. Il rapporto finisce in `dati/revisioni/N.md`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use protocollo::{InfoRevisione, Revisore, StatoRevisione, TipoRevisione};
use serde::{Deserialize, Serialize};

mod codex_home;

/// Una revisione non dura più di così: poi si ferma.
pub const DURATA_MAX: Duration = Duration::from_secs(30 * 60);
/// Il rapporto letto dal coordinatore, al più.
pub const RAPPORTO_MAX: usize = 30_000;
/// Il riassunto degli strumenti messo nella richiesta: posto per le chiamate e per le skill.
const CHIAMATE_MAX: usize = 9_000;
const SKILL_MAX: usize = 6_000;
/// Il modello di Codex per le revisioni: il migliore.
pub const MODELLO_CODEX: &str = "gpt-6.3-astra";

pub use sistema::programmi::{cartelle_programmi, cerca};

/// Dove sono i revisori su questo computer.
#[derive(Clone, Debug, Default)]
pub struct Revisori {
    pub codex: Option<PathBuf>,
    /// La cartella personale, usata solo dal custode. Nelle prove è finta.
    pub codex_home: PathBuf,
    /// Lo script del plugin glm-review (`glm-companion.sh`).
    pub glm: Option<PathBuf>,
}

impl Revisori {
    /// Cerca `codex` nel PATH e nelle installazioni di node, e lo script di glm-review fra i plugin.
    pub fn trova() -> Self {
        let casa = sistema::cartelle::casa();
        let codex = cerca("codex");
        let glm = std::fs::read_dir(casa.join(".claude/plugins/cache"))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|m| std::fs::read_dir(m.path().join("glm-review")).into_iter().flatten().flatten())
            .map(|v| v.path().join("scripts/glm-companion.sh"))
            .filter(|p| p.is_file())
            .max();
        let codex_home = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| casa.join(".codex"));
        Revisori { codex, codex_home, glm }
    }

    pub fn di(&self, r: Revisore) -> Option<&PathBuf> {
        match r {
            Revisore::Codex => self.codex.as_ref(),
            Revisore::Glm => self.glm.as_ref(),
        }
    }
}

pub fn nome_revisore(r: Revisore) -> &'static str {
    match r {
        Revisore::Codex => "Codex (OpenAI)",
        Revisore::Glm => "GLM (Z.ai)",
    }
}

pub fn nome_tipo(t: TipoRevisione) -> &'static str {
    match t {
        TipoRevisione::Avversariale => "avversariale",
        TipoRevisione::Sicurezza => "di sicurezza",
        TipoRevisione::Strumenti => "sull'uso degli strumenti",
    }
}

/// La richiesta al revisore. Il revisore non modifica niente: lo dice anche il testo.
pub fn richiesta(tipo: TipoRevisione, focus: &str, riassunto: Option<&str>) -> String {
    let base = "Lavori in sola lettura: non modificare file, non eseguire comandi che cambiano lo stato. \
                Rispondi in italiano. Elenca i problemi in ordine di gravità (critico, importante, minore), \
                ognuno con file:riga, il difetto, uno scenario concreto in cui si manifesta e la correzione \
                proposta. Se non trovi niente di serio dillo chiaramente. Chiudi con un giudizio in una riga.";
    let compito = match tipo {
        TipoRevisione::Avversariale => {
            "Fai una revisione avversariale delle modifiche recenti di questo progetto (git status, git diff, \
             ultimi commit): cerca di rompere la fiducia nel cambiamento. Bug, casi limite, corse, regressioni, \
             errori di logica, test che non provano quello che dicono."
        }
        TipoRevisione::Sicurezza => {
            "L'autore di questo progetto ti chiede una revisione difensiva del proprio codice, per correggere i \
             difetti di sicurezza prima di rilasciarlo. Parti dalle modifiche recenti (git diff, ultimi commit) e \
             allarga a tutto il progetto se è piccolo. Per ogni punto debole indica dove è, che cosa potrebbe \
             succedere e come correggerlo; non servono dimostrazioni di attacco. Controlla: segreti nel codice o \
             nei log, input non validati che finiscono in query SQL, comandi di shell o percorsi di file, \
             autenticazione e permessi, dati personali, deserializzazione di dati esterni, dipendenze con \
             vulnerabilità note, file temporanei e permessi dei file, servizi di rete esposti."
        }
        TipoRevisione::Strumenti => {
            "Valuta come la sessione di Claude Code che lavora su questo progetto usa gli strumenti, dal riassunto \
             qui sotto: comandi che dovrebbero passare da rtk (proxy che riduce l'output) e non ci passano, comandi \
             ripetuti o inutilmente costosi, letture enormi, strumenti dedicati ignorati. Poi consiglia, \
             dall'elenco delle skill disponibili, quelle che aiuterebbero i lavori di questo progetto e perché. \
             Non serve rivedere il codice."
        }
    };
    let mut t = format!("{compito}\n\n{base}");
    if !focus.trim().is_empty() {
        t.push_str(&format!("\n\nConcentrati in particolare su: {}", focus.trim()));
    }
    if let Some(r) = riassunto {
        t.push_str("\n\n");
        t.push_str(r);
    }
    t
}

/// Carica le funzioni di `glm-companion.sh` senza eseguirne `main`, poi lancia il revisore.
const GLM_LANCIO: &str = r#"s="$1"
grep -qx 'main "$@"' "$s" && grep -q '^run_reviewer()' "$s" || { echo "versione di glm-companion.sh non riconosciuta" >&2; exit 2; }
eval "$(grep -vx 'main "$@"' "$s")" && require_model && require_key && require_cli && run_reviewer "$2""#;

/// Il comando che lancia la revisione: programma, argomenti, ed eventuale file dove il
/// revisore scrive da sé il rapporto (altrimenti è l'uscita standard).
pub fn comando(r: Revisore, programma: &Path, cartella: &Path, testo: &str, rapporto: &Path) -> (PathBuf, Vec<String>, bool) {
    match r {
        Revisore::Codex => (
            programma.to_path_buf(),
            vec![
                "exec".into(),
                "--sandbox".into(),
                "read-only".into(),
                "--ephemeral".into(),
                "--skip-git-repo-check".into(),
                "-C".into(),
                cartella.display().to_string(),
                "-m".into(),
                MODELLO_CODEX.into(),
                "-c".into(),
                "model_reasoning_effort=\"high\"".into(),
                "-o".into(),
                rapporto.display().to_string(),
                testo.into(),
            ],
            true,
        ),
        // Lo script di glm-review rivede solo un diff; Jarvis CCode ne usa il lancio isolato in sola
        // lettura (`run_reviewer`) con la propria richiesta, che copre anche tutto il progetto.
        Revisore::Glm => (
            PathBuf::from("/bin/bash"),
            vec!["-c".into(), GLM_LANCIO.into(), "regia-glm".into(), programma.display().to_string(), testo.into()],
            false,
        ),
    }
}

/// Avvia il revisore nella gabbia del sistema. Gli si passa solo un rapporto
/// provvisorio nella cartella di lavoro, che si cancella anche su errore.
#[allow(clippy::too_many_arguments)]
pub fn lancia(
    r: Revisore,
    programma: &Path,
    cartella: &Path,
    testo: &str,
    rapporto: &Path,
    casa: &Path,
    codex_home: &Path,
    scadenza: Instant,
    fermo: &AtomicBool,
    vivi: &Mutex<HashSet<i32>>,
    dati: &Path,
) -> Result<(), String> {
    #[cfg(windows)]
    if r == Revisore::Glm {
        return Err(GLM_NON_DISPONIBILE.into());
    }
    if !codex_home.is_absolute() {
        return Err("CODEX_HOME deve essere un percorso assoluto".into());
    }
    if codex_home.to_str().is_none() || codex_home.components().any(|c| c == std::path::Component::ParentDir) {
        return Err("CODEX_HOME non valido".into());
    }
    let temporanea = lavoro_revisore().map_err(|e| format!("cartella temporanea del revisore: {e}"))?;
    let lavoro = temporanea.path();
    #[cfg(unix)]
    verifica_separazione(lavoro, codex_home)?;
    let provvisorio = lavoro.join("rapporto.md");
    // GLM non deve ricevere le credenziali di Codex.
    let codex = (r == Revisore::Codex).then(|| codex_home::CodexHome::prepara(codex_home, lavoro))
        .transpose().map_err(|e| format!("preparazione di CODEX_HOME: {e}"))?;
    // Lo script di GLM si trova normalmente in ~/.claude/plugins/cache.
    // Copia solo lo script, così la gabbia può nascondere tutto il profilo.
    #[cfg(unix)]
    let script = lavoro.join("glm-companion.sh");
    #[cfg(unix)]
    let programma = if r == Revisore::Glm {
        let mut sorgente = sistema::file::apri_senza_collegamenti(programma).map_err(|e| format!("script di GLM: {e}"))?;
        let mut copia = std::fs::File::create_new(&script).map_err(|e| format!("script di GLM: {e}"))?;
        std::io::copy(&mut sorgente, &mut copia).map_err(|e| format!("script di GLM: {e}"))?;
        script.as_path()
    } else {
        programma
    };
    let (prog, args, da_se) = comando(r, programma, cartella, testo, &provvisorio);
    #[cfg(unix)]
    let esito = {
        let mut visibili = vec![cartella];
        if r == Revisore::Codex {
            visibili.push(programma.parent().unwrap_or(programma));
        }
        let comando = in_sandbox(r, casa, &prog, &args, &visibili, codex_home, lavoro, dati)?;
        esegui(comando, cartella, &provvisorio, scadenza, fermo, vivi)
    };
    #[cfg(windows)]
    let esito = {
        use sistema::gabbia::{Accesso, Gabbia, leggibile_da_tutti_i_pacchetti};
        let programma = prog.as_path();
        let mut args = args;
        verifica_cartella(cartella, casa, UsoCartella::Progetto, true)?;
        let (eseguibile, pacchetto) = match programma.extension() {
            Some(e) if e.eq_ignore_ascii_case("exe") => (programma.to_path_buf(), None),
            Some(e) if e.eq_ignore_ascii_case("cmd") => {
                let (node, script) = sistema::programmi::da_comando_npm(programma).map_err(|e| e.to_string())?;
                let radice = radice_pacchetto(&script).ok_or_else(|| format!("pacchetto npm non riconosciuto: {}", script.display()))?;
                // Nell'AppContainer il realpath di Node fallisce con EPERM su lstat di C:\.
                // Evitalo sia per i moduli importati sia per lo script principale.
                args.splice(0..0, ["--preserve-symlinks".into(), "--preserve-symlinks-main".into(), script.display().to_string()]);
                (node, Some(radice))
            }
            _ => return Err(format!("{} non è un .exe né un comando di npm (.cmd)", programma.display())),
        };
        let letture = letture_programma(programma, &eseguibile, pacchetto.as_deref(), casa)?;
        if !eseguibile.is_file() {
            return Err(format!("l'eseguibile del revisore non è un file: {}", eseguibile.display()));
        }
        // Il custode può avviare Node anche quando libuv, dentro la gabbia, non riesce
        // a leggerne gli attributi e segnala ENOENT ai figli. Fuori dal profilo usiamo
        // una copia privata in testa al PATH senza modificare le ACL dell'installazione.
        let copia_node = pacchetto.is_some()
            && !letture.contains(&eseguibile.as_path())
            && !leggibile_da_tutti_i_pacchetti(&eseguibile).map_err(|e| e.to_string())?;

        // Anche una concessione in lettura su una cartella antenata
        // propagherebbe la sua ACE alla cartella personale di Codex.
        // Risolvi i nomi brevi solo dopo che la preparazione ha escluso le giunzioni.
        let profili_claude = crate::isolamento::riservate_claude(casa).map_err(|e| e.to_string())?;
        for p in [cartella, lavoro].into_iter().chain(letture.iter().copied()) {
            verifica_separazione(p, codex_home)?;
            for profilo in &profili_claude {
                verifica_separazione(p, profilo).map_err(|_| "la revisione si sovrappone al profilo di Claude")?;
            }
            verifica_separazione(p, dati).map_err(|_| "la gabbia non può includere i dati del custode")?;
        }
        let mut gabbia = Gabbia::nuova(true, dati).map_err(|e| format!("gabbia del revisore: {e}"))?;
        let mut concedi = |p: &Path, accesso| gabbia.concedi(p, accesso).map_err(|e| format!("accesso a {}: {e}", p.display()));
        concedi(cartella, Accesso::Lettura)?;
        concedi(lavoro, Accesso::Scrittura)?;
        for p in letture {
            concedi(p, Accesso::Lettura)?;
        }
        let eseguibile = if copia_node {
            let dir = lavoro.join("node");
            let copia = dir.join("node.exe");
            std::fs::create_dir(&dir).and_then(|_| std::fs::copy(&eseguibile, &copia))
                .map_err(|e| format!("copia di {} per la revisione: {e}", eseguibile.display()))?;
            copia
        } else {
            eseguibile
        };
        // La cartella dell'eseguibile scelto precede quella dello shim.
        let mut bin = Vec::new();
        for dir in [eseguibile.parent(), programma.parent()].into_iter().flatten() {
            if !dir.as_os_str().is_empty() && !bin.contains(&dir) {
                bin.push(dir);
            }
        }
        let path = std::env::join_paths(bin.into_iter().map(Path::to_path_buf).chain(cartelle_programmi()))
            .map_err(|e| format!("PATH del revisore: {e}"))?;
        let variabili = std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
        let ambiente = ambiente_revisore(r, variabili, path.to_string_lossy().into_owned(), lavoro, true);
        let (uscita, errori) = file_uscita(&provvisorio)?;
        sorveglia(
            scadenza,
            fermo,
            vivi,
            || {
                let f = gabbia.avvia(&eseguibile, &args, cartella, &ambiente, &uscita, &errori)?;
                Ok((f.pid(), f))
            },
            |f| f.prova().map(|codice| codice.map(|c| c == 0)),
            |f| f.ferma(),
        )
    };
    // A questo punto anche gli handle del job Windows sono chiusi e la
    // gabbia ha revocato le ACL. Codex può aver rinnovato i token prima di un errore.
    if let Some(home) = codex {
        home.aggiorna();
    }
    let file = if da_se { provvisorio } else { provvisorio.with_extension("uscita") };
    let testo = verifica_rapporto(&file, esito?)?;
    // Neppure una destinazione preesistente può deviare la copia su un altro file.
    use std::io::Write;
    std::fs::File::create_new(rapporto).and_then(|mut f| f.write_all(testo.as_bytes()))
        .map_err(|e| format!("copia del rapporto: {e}"))
}

fn file_uscita(rapporto: &Path) -> Result<(std::fs::File, std::fs::File), String> {
    let apri = |est| std::fs::File::create(rapporto.with_extension(est)).map_err(|e| format!("rapporto: {e}"));
    Ok((apri("uscita")?, apri("errori")?))
}

/// Su Unix il revisore parte in un gruppo di processi suo.
#[cfg(unix)]
fn esegui(
    mut c: Command,
    cartella: &Path,
    rapporto: &Path,
    scadenza: Instant,
    fermo: &AtomicBool,
    vivi: &Mutex<HashSet<i32>>,
) -> Result<bool, String> {
    let (uscita, errori) = file_uscita(rapporto)?;
    c.current_dir(cartella)
        .stdin(Stdio::null())
        .stdout(uscita)
        .stderr(errori);
    // Gruppo di processi suo: allo scadere si ferma tutto, figli compresi.
    sistema::processi::nuovo_gruppo(&mut c);
    sorveglia(
        scadenza,
        fermo,
        vivi,
        || c.spawn().map(|f| (f.id(), f)),
        |f| f.try_wait().map(|stato| stato.map(|s| s.success())),
        |f| {
            sistema::processi::segnala_gruppo(f.id() as i32, sistema::processi::Segnale::Uccidi);
            let _ = f.wait();
        },
    )
}

/// Avvio e registrazione sotto lo stesso lucchetto: chi ferma il custode trova il
/// revisore anche se è appena partito. Restituisce true se è uscito con successo.
fn sorveglia<F>(
    scadenza: Instant,
    fermo: &AtomicBool,
    vivi: &Mutex<HashSet<i32>>,
    avvia: impl FnOnce() -> std::io::Result<(u32, F)>,
    prova: impl Fn(&mut F) -> std::io::Result<Option<bool>>,
    ferma: impl Fn(&mut F),
) -> Result<bool, String> {
    let scaduta = || format!("fermata dopo {} minuti", DURATA_MAX.as_secs() / 60);
    let (pid, mut figlio) = {
        let mut v = vivi.lock().unwrap();
        if fermo.load(Ordering::Acquire) {
            return Err("custode fermato".into());
        }
        if Instant::now() > scadenza {
            return Err(scaduta());
        }
        let (pid, f) = avvia().map_err(|e| format!("non parte: {e}"))?;
        v.insert(pid as i32);
        (pid as i32, f)
    };
    let esito = loop {
        match prova(&mut figlio) {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if fermo.load(Ordering::Acquire) => {
                ferma(&mut figlio);
                break Err("custode fermato".to_string());
            }
            Ok(None) if Instant::now() > scadenza => {
                ferma(&mut figlio);
                break Err(scaduta());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                ferma(&mut figlio);
                break Err(format!("attesa: {e}"));
            }
        }
    };
    vivi.lock().unwrap().remove(&pid);
    esito
}

fn verifica_rapporto(rapporto: &Path, riuscito: bool) -> Result<String, String> {
    let leggi = |p: &Path| {
        // Nella cartella di lavoro il revisore può sostituire i file. Il custode
        // non deve seguire un collegamento verso il resto del profilo.
        sistema::file::apri_senza_collegamenti(p).and_then(std::io::read_to_string).unwrap_or_default()
    };
    let testo = leggi(rapporto);
    if riuscito && !testo.trim().is_empty() {
        return Ok(testo);
    }
    let err = leggi(&rapporto.with_extension("errori"));
    Err(motivo_errore(&err))
}

fn motivo_errore(err: &str) -> String {
    let versione_node = |riga: &str| {
        riga.strip_prefix("Node.js v").is_some_and(|v| {
            v.split('.').count() == 3 && v.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
    };
    // Node stampa lo stack e la versione dopo il messaggio che spiega il fallimento.
    let mut righe = err.lines().rev().map(str::trim).skip_while(|r| r.is_empty() || versione_node(r)).peekable();
    let ultima = righe.peek().copied().unwrap_or("nessun rapporto");
    let motivo = righe.take(40).find(|r| {
        r.contains("Error:") || ["Error", "TypeError", "RangeError", "SyntaxError"].iter().any(|prefisso| r.starts_with(prefisso))
    });
    crate::schede::riga(motivo.unwrap_or(ultima), 200)
}

/// La prima riga utile del rapporto, per la tessera e l'avviso.
pub fn sintesi(rapporto: &str) -> String {
    let riga = rapporto.lines().rev().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("```")).unwrap_or("");
    crate::schede::riga(riga.replace("**", "").trim_matches(['#', '*', '-', ' ']), 160)
}

/// Riassunto dell'uso degli strumenti di una sessione dalla sua conversazione (jsonl di Claude
/// Code): le ultime chiamate, quante passano da rtk, e le skill disponibili.
pub fn riassunto_strumenti(conversazione: Option<&Path>, rtk: bool, skill: &[(String, String)]) -> String {
    let mut chiamate: Vec<String> = Vec::new();
    let mut conti: HashMap<String, usize> = HashMap::new();
    let (mut bash, mut con_rtk) = (0usize, 0usize);
    if let Some(p) = conversazione
        && let Ok(t) = std::fs::read_to_string(p)
    {
        for riga in t.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(riga) else { continue };
            let Some(parti) = v.pointer("/message/content").and_then(|c| c.as_array()) else { continue };
            for p in parti.iter().filter(|p| p["type"] == "tool_use") {
                let nome = p["name"].as_str().unwrap_or("?").to_string();
                *conti.entry(nome.clone()).or_default() += 1;
                if nome == "Bash" {
                    let cmd = p.pointer("/input/command").and_then(|c| c.as_str()).unwrap_or("");
                    bash += 1;
                    if cmd.trim_start().starts_with("rtk ") {
                        con_rtk += 1;
                    }
                    chiamate.push(format!("Bash: {}", crate::schede::riga(&oscura(cmd), 140)));
                } else {
                    chiamate.push(nome);
                }
            }
        }
    }
    // Le chiamate più recenti finché c'è posto; le skill hanno un posto loro.
    let mut posto = CHIAMATE_MAX;
    let mut ultime: Vec<&String> = chiamate.iter().rev().take_while(|c| posto.checked_sub(c.len() + 1).map(|p| posto = p).is_some()).collect();
    ultime.reverse();
    let mut conti: Vec<(String, usize)> = conti.into_iter().collect();
    conti.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut t = String::from("## Riassunto preparato da Jarvis CCode\n");
    t.push_str(&format!("rtk installato: {}\n", if rtk { "sì" } else { "no" }));
    t.push_str(&format!("Comandi Bash: {bash}, di cui con rtk: {con_rtk}\n"));
    t.push_str(&format!(
        "Chiamate per strumento: {}\n",
        conti.iter().map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", ")
    ));
    t.push_str("\n### Ultime chiamate\n");
    for c in ultime {
        t.push_str(c);
        t.push('\n');
    }
    t.push_str("\n### Skill disponibili\n");
    let mut posto = SKILL_MAX;
    for (n, d) in skill {
        let r = format!("- {n}: {}\n", crate::schede::riga(d, 160));
        let Some(p) = posto.checked_sub(r.len()) else { break };
        posto = p;
        t.push_str(&r);
    }
    t
}

/// Di un comando esce solo l'inizio: il programma e i sottocomandi (`rtk git log …`), quanto
/// basta per giudicare l'uso degli strumenti. Argomenti, percorsi, opzioni e variabili restano
/// sul computer: è lì che stanno i segreti.
pub fn oscura(cmd: &str) -> String {
    let mut parole = cmd.split_whitespace().skip_while(|t| t.contains('=')).peekable();
    let mut fuori: Vec<String> = Vec::new();
    if let Some(p) = parole.next_if(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))) {
        fuori.push(p.rsplit('/').next().unwrap_or(p).to_string());
        while fuori.len() < 4
            && let Some(t) = parole.next_if(|t| t.len() <= 20 && t.starts_with(|c: char| c.is_ascii_lowercase()) && t.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        {
            fuori.push(t.to_string());
        }
    }
    if fuori.is_empty() {
        return "…".into();
    }
    if parole.peek().is_some() {
        fuori.push("…".into());
    }
    fuori.join(" ")
}

/// Percorsi della casa da nascondere su Unix e da escludere dalle concessioni su Windows.
pub(crate) const RISERVATE: [&str; 18] = [
    ".ssh",
    ".aws",
    ".gnupg",
    ".netrc",
    ".git-credentials",
    ".config/gh",
    ".docker",
    ".kube",
    ".password-store",
    ".azure",
    ".config/gcloud",
    "Library/Keychains",
    "Library/Cookies",
    // Gli accessi delle pagine aperte in Jarvis CCode (e delle altre app con una vista web).
    "Library/WebKit",
    "Library/HTTPStorages",
    "Library/Caches/it.deduzzo.jarvis-ccode",
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/Firefox",
];

/// Cartelle riservate che esistono solo su Linux (browser e portachiavi).
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) const RISERVATE_LINUX: [&str; 4] = [".mozilla", ".config/google-chrome", ".config/chromium", ".local/share/keyrings"];

/// Il comando dentro una gabbia che nega la lettura delle cartelle riservate: `sandbox-exec` su
/// macOS, `bwrap` (bubblewrap) su Linux. `Err` con il motivo se su questo sistema la gabbia non
/// c'è: allora il revisore non parte.
#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
fn in_sandbox(
    r: Revisore, casa: &Path, programma: &Path, args: &[String], _visibili: &[&Path], vera: &Path, lavoro: &Path, dati: &Path,
) -> Result<Command, String> {
    let mut profilo = String::from("(version 1)\n(allow default)\n");
    for r in RISERVATE {
        let p = casa.join(r);
        let s = p.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
        profilo.push_str(&format!("(deny file-read* (subpath \"{s}\"))\n"));
    }
    // Il solo cambio di variabile non impedisce di aprire il percorso assoluto.
    // Un parametro del profilo evita di interpretare il percorso come codice.
    profilo.push_str("(deny file-read* file-write* (subpath (param \"CODEX_UTENTE\")))\n");
    let mut comando = Command::new("/usr/bin/sandbox-exec");
    // Anche un revisore avviato direttamente dal custode è esterno alle PTY.
    // La chiave deve restare al suo posto e non acquisire altri nomi.
    let dati = dati.canonicalize().map_err(|e| format!("cartella dati: {e}"))?;
    let chiave = dati.join(sistema::ipc::CHIAVE_COMANDI);
    comando.arg("-D").arg(format!("CHIAVE={}", chiave.to_str().ok_or("percorso dati non UTF-8")?));
    profilo.push_str("(deny file-read* file-write* file-link (literal (param \"CHIAVE\")))\n");
    for (i, p) in dati.ancestors().filter(|p| p.parent().is_some()).enumerate() {
        comando.arg("-D").arg(format!("GENITORE{i}={}", p.display()));
        profilo.push_str(&format!("(deny file-write-unlink (literal (param \"GENITORE{i}\")))\n"));
    }
    for (i, p) in crate::isolamento::riservate_claude(casa).map_err(|e| e.to_string())?.iter().enumerate() {
        comando.arg("-D").arg(format!("CLAUDE{i}={}", p.display()));
        profilo.push_str(&format!("(deny file-read* file-write* (subpath (param \"CLAUDE{i}\")))\n"));
    }
    profilo.push_str(&sistema::sola_lettura::protezione_login());
    comando.arg("-D").arg(format!("CODEX_UTENTE={}", vera.display()))
        .arg("-p").arg(profilo).arg(programma).args(args);
    imposta_ambiente(&mut comando, r, programma, lavoro);
    Ok(comando)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub use sistema::sola_lettura::{BWRAP_FIDATI, bwrap_fidato};

/// Mai, anche se un giorno finissero nell'elenco ammesso: agenti SSH e GPG, schermo, D-Bus,
/// cartella di sessione.
#[cfg(all(unix, not(target_os = "macos")))]
pub const AMBIENTE_VIETATO: [&str; 6] =
    ["SSH_AUTH_SOCK", "GPG_AGENT_INFO", "DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"];

/// I revisori ricevono un ambiente nuovo. Su Windows TEMP e TMP li
/// assegna il sistema alla cartella privata dell'AppContainer.
fn ambiente_revisore(
    r: Revisore, tutto: impl Iterator<Item = (String, String)>, path: String, lavoro: &Path, windows: bool,
) -> Vec<(String, String)> {
    let tutto: Vec<_> = tutto.collect();
    let endpoint = crate::locale::valore(&tutto, "ANTHROPIC_BASE_URL").unwrap_or_default();
    let f = crate::ambiente::Fornitore::revisore(r, endpoint);
    let mut v: Vec<_> = tutto.into_iter().filter(|(k, _)| {
        if windows { f.ammette_revisione(&k.to_ascii_uppercase(), true) } else { f.ammette_revisione(k, false) }
    }).collect();
    if r == Revisore::Codex {
        v.push(("CODEX_HOME".into(), codex_home::privata(lavoro).display().to_string()));
    }
    v.push(("PATH".into(), path));
    v.sort_by_cached_key(|(k, _)| k.to_ascii_uppercase());
    v
}

/// Applica il filtro anche al processo che avvia la gabbia. Le chiavi
/// rimangono nell'ambiente, mai nella riga di comando di bwrap.
#[cfg(unix)]
fn imposta_ambiente(comando: &mut Command, r: Revisore, programma: &Path, lavoro: &Path) {
    let path = programma.parent().map(Path::to_path_buf).into_iter().chain(cartelle_programmi());
    let path = std::env::join_paths(path).unwrap_or_default().to_string_lossy().into_owned();
    let variabili = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
    comando.env_clear().envs(ambiente_revisore(r, variabili, path, lavoro, false));
}

/// Gli argomenti di `bwrap` per il revisore:
/// - niente processi dell'utente visibili né segnalabili (spazio dei PID suo, `/proc` nuovo),
///   niente IPC System V, nessun terminale da cui iniettare tasti (`--new-session`), nessuna
///   capacità, fine col custode;
/// - `/tmp` privato (le socket degli agenti SSH e GPG e di X11 stanno lì); le cartelle che il
///   revisore deve vedere (`visibili`: il progetto e il programma) se stanno sotto
///   `/tmp` si rimontano dentro;
/// - le cartelle riservate della casa e la cartella di sessione dell'utente (`/run/user/<uid>`:
///   D-Bus, portachiavi) coperte da una cartella vuota, i file da `/dev/null`;
/// - ambiente già filtrato da [`imposta_ambiente`].
///
/// La rete resta: i revisori parlano con le loro API. **Limite noto:** le socket Unix
/// *astratte* (senza file, nello spazio dei nomi di rete, per esempio quelle di alcuni D-Bus o
/// X11) restano raggiungibili; chiuderle chiederebbe un filtro seccomp o una rete separata.
/// La radice è in sola lettura anche se CODEX_HOME ancora non esiste.
/// Solo nella cartella di lavoro si salvano le impostazioni e il rapporto.
#[cfg(all(unix, not(target_os = "macos")))]
#[allow(clippy::too_many_arguments)]
fn argomenti_bwrap(
    casa: &Path,
    run_utente: &Path,
    visibili: &[&Path],
    programma: &Path,
    args: &[String],
    vera: &Path,
    lavoro: &Path,
    dati: &Path,
) -> Result<Vec<String>, String> {
    let mut a: Vec<String> = [
        "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--unshare-pid", "--unshare-ipc", "--new-session", "--die-with-parent",
        "--cap-drop", "ALL", "--tmpfs", "/tmp",
    ]
    .map(String::from)
    .into();
    let mut rimontate = HashSet::new();
    for v in visibili {
        let v = std::fs::canonicalize(v).unwrap_or_else(|_| v.to_path_buf());
        if v.starts_with("/tmp") && v != Path::new("/tmp") && v.is_dir() && rimontate.insert(v.clone()) {
            let modo = if v.starts_with(vera) || vera.starts_with(&v) { "--ro-bind" } else { "--bind" };
            let v = v.display().to_string();
            a.extend([modo.into(), v.clone(), v]);
        }
    }
    let dir = lavoro.display().to_string();
    a.extend(["--bind".into(), dir.clone(), dir]);
    // Dopo i montaggi visibili, anche se la cartella dati è nel progetto.
    // Nel resto di /tmp la chiave è già nascosta dal tmpfs privato.
    let dati = dati.canonicalize().map_err(|e| format!("cartella dati: {e}"))?;
    if !dati.starts_with("/tmp") || rimontate.iter().any(|p| dati.starts_with(p)) {
        let chiave = dati.join(sistema::ipc::CHIAVE_COMANDI);
        a.extend(["--ro-bind".into(), "/dev/null".into(), chiave.to_str().ok_or("percorso dati non UTF-8")?.into()]);
    }
    if vera.is_dir() {
        let p = vera.display().to_string();
        a.extend(["--tmpfs".into(), p.clone(), "--remount-ro".into(), p]);
    }
    let mut visti = HashSet::new();
    let profili_claude = crate::isolamento::riservate_claude(casa).map_err(|e| e.to_string())?;
    let coperte = RISERVATE.iter().chain(RISERVATE_LINUX.iter()).map(|r| casa.join(r)).chain([run_utente.to_path_buf()]).chain(profili_claude);
    for p in coperte {
        if !visti.insert(p.clone()) {
            continue;
        }
        let Ok(m) = std::fs::metadata(&p) else { continue };
        let p = p.display().to_string();
        if m.is_dir() {
            a.extend(["--tmpfs".into(), p]);
        } else {
            a.extend(["--ro-bind".into(), "/dev/null".into(), p]);
        }
    }
    for k in AMBIENTE_VIETATO {
        a.extend(["--unsetenv".into(), k.into()]);
    }
    a.push("--".into());
    a.push(programma.display().to_string());
    a.extend(args.iter().cloned());
    Ok(a)
}

/// Su Linux la gabbia è `bwrap` (vedi [`argomenti_bwrap`]), solo da un percorso fidato e solo se
/// funziona davvero (spazi dei nomi utente permessi): altrimenti il revisore non parte.
/// `visibili`: le cartelle che il revisore deve vedere anche se stanno in `/tmp`.
#[cfg(all(unix, not(target_os = "macos")))]
#[allow(clippy::too_many_arguments)]
fn in_sandbox(
    r: Revisore, casa: &Path, programma: &Path, args: &[String], visibili: &[&Path], vera: &Path, lavoro: &Path, dati: &Path,
) -> Result<Command, String> {
    use std::os::unix::fs::MetadataExt;
    static BWRAP: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    let bwrap = BWRAP.get_or_init(|| {
        let fidati = BWRAP_FIDATI.map(Path::new);
        let b = bwrap_fidato(&fidati).ok_or(
            "la gabbia dei revisori non c'è: installa bubblewrap (/usr/bin/bwrap, di root), per esempio `sudo apt install bubblewrap`",
        )?;
        let prova = Command::new(&b)
            .args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--unshare-pid", "--unshare-ipc", "--new-session", "--cap-drop", "ALL", "true"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !prova.is_ok_and(|s| s.success()) {
            return Err(format!("la gabbia dei revisori non funziona: {} non riesce a isolare il revisore (spazi dei nomi utente non permessi?)", b.display()));
        }
        Ok(b)
    });
    let bwrap = bwrap.clone()?;
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).map_err(|e| format!("utente non letto: {e}"))?;
    let run = PathBuf::from(format!("/run/user/{uid}"));
    let mut comando = Command::new(bwrap);
    comando.args(argomenti_bwrap(casa, &run, visibili, programma, args, vera, lavoro, dati)?);
    imposta_ambiente(&mut comando, r, programma, lavoro);
    Ok(comando)
}

#[cfg(windows)]
pub const GLM_NON_DISPONIBILE: &str = "su Windows GLM non c'è: lo script di glm-review è per bash";

fn lavoro_revisore() -> std::io::Result<tempfile::TempDir> {
    let mut dir = tempfile::Builder::new();
    dir.prefix("jarvis-ccode-revisore-").rand_bytes(24);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        dir.permissions(std::fs::Permissions::from_mode(0o700));
        // Su macOS /var e /tmp sono collegamenti di sistema.
        dir.tempdir_in(std::env::temp_dir().canonicalize()?)
    }
    #[cfg(windows)]
    dir.tempdir()
}

fn verifica_separazione(p: &Path, codex: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let normalizza = |p: &Path| {
        let p = match p.canonicalize() {
            Ok(risolto) => risolto,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => p.to_owned(),
            Err(e) => return Err(format!("percorso della revisione: {e}")),
        };
        percorso_confrontabile(&p, true)
    };
    #[cfg(windows)]
    let (p, codex) = (normalizza(p)?, normalizza(codex)?);
    #[cfg(windows)]
    let (p, codex) = (p.as_path(), codex.as_path());
    if p.starts_with(codex) || codex.starts_with(p) {
        return Err("la cartella del revisore si sovrappone a CODEX_HOME".into());
    }
    Ok(())
}

/// Solo per i confronti. Le ACL si applicano sempre al percorso originale.
#[cfg(any(windows, test))]
fn percorso_confrontabile(p: &Path, senza_maiuscole: bool) -> Result<PathBuf, String> {
    use std::path::Component;

    if !p.is_absolute() {
        return Err(format!("serve un percorso assoluto per la revisione: {}", p.display()));
    }
    let confronta = |nome: &str| if senza_maiuscole { nome.to_uppercase() } else { nome.to_owned() };
    let mut risultato = PathBuf::new();
    for componente in p.components() {
        let nome = componente.as_os_str().to_str().ok_or_else(|| format!("percorso non valido: {}", p.display()))?;
        match componente {
            Component::ParentDir => return Err(format!("il percorso della revisione non può contenere '..': {}", p.display())),
            Component::CurDir => continue,
            // Anche se il chiamante ha già risolto il percorso, C:\ e \\?\C:\ indicano la stessa unità.
            Component::Prefix(prefisso) => {
                use std::path::Prefix::*;
                match prefisso.kind() {
                    Disk(d) | VerbatimDisk(d) => risultato.push(format!("{}:", char::from(d))),
                    UNC(server, volume) | VerbatimUNC(server, volume) => {
                        let rete = format!(r"\\{}\{}", server.display(), volume.display());
                        risultato.push(confronta(&rete));
                    }
                    _ => return Err(format!("prefisso non supportato per la revisione: {}", p.display())),
                }
            }
            Component::RootDir => risultato.push(std::path::MAIN_SEPARATOR_STR),
            Component::Normal(_) => {
                if nome.ends_with(['.', ' ']) || nome.contains([':', '/', '\\']) {
                    return Err(format!("componente ambiguo nel percorso della revisione: {nome}"));
                }
                risultato.push(confronta(nome));
            }
        }
    }
    Ok(risultato)
}

#[cfg(any(windows, test))]
enum UsoCartella {
    Progetto,
    Pacchetto,
}

#[cfg(any(windows, test))]
fn verifica_cartella(cartella: &Path, casa: &Path, uso: UsoCartella, senza_maiuscole: bool) -> Result<(), String> {
    const RISERVATE_WINDOWS: [&str; 5] = [".config", ".codex", ".claude", ".gitconfig", ".npmrc"];
    let p = percorso_confrontabile(cartella, senza_maiuscole)?;
    let casa = percorso_confrontabile(casa, senza_maiuscole)?;
    if casa.starts_with(&p) {
        return Err(format!("non si può concedere al revisore la casa o una cartella che la contiene: {}", cartella.display()));
    }
    let Ok(relativo) = p.strip_prefix(&casa) else { return Ok(()) };
    // Un pacchetto npm può stare sotto AppData, ma non può coincidere con una radice del profilo.
    let profilo: &[&str] = match uso {
        UsoCartella::Progetto => &["AppData"],
        UsoCartella::Pacchetto => &["AppData", "AppData/Roaming", "AppData/Local", "AppData/LocalLow"],
    };
    for &nome in RISERVATE.iter().chain(&RISERVATE_WINDOWS).chain(profilo) {
        // Path interpreta anche '/' come separatore su Windows.
        let riservato = if senza_maiuscole { PathBuf::from(nome.to_uppercase()) } else { PathBuf::from(nome) };
        let ammette_sottocartelle = matches!(uso, UsoCartella::Pacchetto) && profilo.contains(&nome);
        if riservato.starts_with(relativo) || (!ammette_sottocartelle && relativo.starts_with(&riservato)) {
            return Err(format!("il revisore non può leggere {} perché si sovrappone al percorso riservato {nome}", cartella.display()));
        }
    }
    Ok(())
}

/// Lo shim .cmd serve solo al custode. Node ufficiale è autonomo. Le distribuzioni che
/// richiedono DLL accanto a node.exe nel profilo potrebbero non funzionare nella gabbia.
#[cfg(any(windows, test))]
fn letture_programma<'a>(programma: &Path, eseguibile: &'a Path, pacchetto: Option<&'a Path>, casa: &Path) -> Result<Vec<&'a Path>, String> {
    let mut letture = Vec::new();
    // Non cambiare i permessi delle installazioni esterne al profilo.
    if percorso_confrontabile(eseguibile, true)?.starts_with(percorso_confrontabile(casa, true)?) {
        verifica_cartella(eseguibile, casa, UsoCartella::Pacchetto, true)?;
        letture.push(eseguibile);
    }
    if let Some(p) = pacchetto {
        verifica_cartella(p, casa, UsoCartella::Pacchetto, true)?;
        // Anche la cartella dello shim può trovarsi dentro un altro node_modules.
        let cartella = programma.parent().ok_or_else(|| format!("comando npm senza cartella: {}", programma.display()))?;
        let base = percorso_confrontabile(cartella, true)?;
        let radice = percorso_confrontabile(p, true)?;
        if radice == base || !radice.starts_with(&base) {
            return Err(format!("il pacchetto {} deve stare sotto la cartella del comando npm {}", p.display(), cartella.display()));
        }
        letture.push(p);
    }
    Ok(letture)
}

#[cfg(any(windows, test))]
use sistema::gabbia::radice_pacchetto;

/// Le skill installate: nome e descrizione dal frontmatter dei SKILL.md (utente e plugin).
pub fn skill_disponibili() -> Vec<(String, String)> {
    let casa = sistema::cartelle::casa();
    let mut file: Vec<PathBuf> = Vec::new();
    let mut cerca = |d: &Path, prof: usize| {
        fn giu(d: &Path, prof: usize, out: &mut Vec<PathBuf>) {
            let Ok(v) = std::fs::read_dir(d) else { return };
            for e in v.flatten() {
                let p = e.path();
                if p.file_name().is_some_and(|n| n == "SKILL.md") {
                    out.push(p);
                } else if prof > 0 && p.is_dir() {
                    giu(&p, prof - 1, out);
                }
            }
        }
        giu(d, prof, &mut file);
    };
    cerca(&casa.join(".claude/skills"), 2);
    cerca(&casa.join(".claude/plugins/cache"), 6);
    let mut viste = HashSet::new();
    let mut out = Vec::new();
    for f in file {
        let Ok(t) = std::fs::read_to_string(&f) else { continue };
        let campo = |k: &str| t.lines().take(20).find_map(|l| l.strip_prefix(k)).map(|v| v.trim().trim_matches('"').to_string());
        if let Some(n) = campo("name:")
            && viste.insert(n.clone())
        {
            out.push((n, campo("description:").unwrap_or_default()));
        }
    }
    out.sort();
    out.truncate(120);
    out
}

/// Il file della conversazione di una sessione Claude Code (`~/.claude/projects/*/UUID.jsonl`).
pub fn conversazione(radice: &Path, uuid: &str) -> Option<PathBuf> {
    if uuid.is_empty() {
        return None;
    }
    std::fs::read_dir(radice).ok()?.flatten().find_map(|d| {
        let file = d.path().join(format!("{uuid}.jsonl"));
        if file.is_file() {
            return Some(file);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let prima = sistema::sola_lettura::prima_trascrizione(&file);
            if sistema::file::apri_senza_collegamenti(&prima).is_ok() {
                return Some(prima);
            }
        }
        None
    })
}

/// Consensi dati dall'utente: per cartella e revisore, salvati nei dati. Il codice e i comandi
/// con le skill (tipo «strumenti») si consentono a parte.
#[derive(Default, Serialize, Deserialize)]
pub struct Consensi {
    voci: Vec<Consenso>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Consenso {
    cartella: PathBuf,
    revisore: Revisore,
    strumenti: bool,
}

impl Consensi {
    pub fn carica(p: &Path) -> Self {
        std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn voce(cartella: &Path, revisore: Revisore, t: TipoRevisione) -> Consenso {
        Consenso { cartella: cartella.to_path_buf(), revisore, strumenti: t == TipoRevisione::Strumenti }
    }

    pub fn c_e(&self, cartella: &Path, r: Revisore, t: TipoRevisione) -> bool {
        self.voci.contains(&Self::voce(cartella, r, t))
    }

    pub fn aggiungi(&mut self, cartella: &Path, r: Revisore, t: TipoRevisione, p: &Path) {
        if !self.c_e(cartella, r, t) {
            self.voci.push(Self::voce(cartella, r, t));
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(t) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, t);
            }
        }
    }
}

/// Lo stato delle revisioni nel custode.
#[derive(Default)]
pub struct Revisioni {
    prossima: u64,
    pub tutte: Vec<InfoRevisione>,
    /// Ultimo commit (HEAD) rivisto per sicurezza, per cartella: i promemoria periodici
    /// riguardano solo chi ha commit nuovi.
    pub rivisto: HashMap<PathBuf, String>,
    pub ultimo_promemoria: Option<Instant>,
}

impl Revisioni {
    /// Riparte dopo i rapporti già nella cartella: un riavvio non sovrascrive i vecchi.
    pub fn da(cartella: &Path) -> Self {
        let prossima = std::fs::read_dir(cartella)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.path().file_stem()?.to_str()?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        Revisioni { prossima, ..Default::default() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn nuova(&mut self, id: u64, cartella: PathBuf, revisore: Revisore, tipo: TipoRevisione, focus: String, motivo: String, stato: StatoRevisione) -> InfoRevisione {
        self.prossima += 1;
        let info = InfoRevisione { revisione: self.prossima, id, cartella, revisore, tipo, focus, motivo, stato };
        self.tutte.push(info.clone());
        // Le vecchie finite si dimenticano: restano i rapporti su disco.
        while self.tutte.len() > 50 {
            if let Some(i) = self.tutte.iter().position(|r| !matches!(r.stato, StatoRevisione::DaConfermare | StatoRevisione::InCorso)) {
                self.tutte.remove(i);
            } else {
                break;
            }
        }
        info
    }

    pub fn di(&mut self, n: u64) -> Option<&mut InfoRevisione> {
        self.tutte.iter_mut().find(|r| r.revisione == n)
    }

    /// C'è già una revisione da confermare o in corso per questa cartella?
    pub fn occupata(&self, cartella: &Path) -> bool {
        self.tutte.iter().any(|r| r.cartella == cartella && matches!(r.stato, StatoRevisione::DaConfermare | StatoRevisione::InCorso))
    }
}

/// Le cartelle da ricordare per la revisione di sicurezza periodica: quelle con un HEAD diverso
/// dall'ultimo rivisto (o mai riviste).
pub fn da_ricordare(cartelle: &[(u64, PathBuf, Option<String>)], rivisto: &HashMap<PathBuf, String>) -> Vec<(u64, PathBuf)> {
    cartelle
        .iter()
        .filter_map(|(id, c, head)| head.as_ref().filter(|h| rivisto.get(c) != Some(h)).map(|_| (*id, c.clone())))
        .collect()
}

/// L'HEAD di git di una cartella, se è un repository.
pub fn head(cartella: &Path) -> Option<String> {
    let o = Command::new("git").args(["-C"]).arg(cartella).args(["rev-parse", "HEAD"]).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|h| !h.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motivo_errore_node_prima_dello_stack_e_della_versione() {
        let errore = r"Error: EPERM: operation not permitted, lstat 'C:\'";
        let err = [
            "node:fs:2719", "    throw err;", "    ^", "", errore,
            "    at Object.realpathSync (node:fs:2719:29)", "    at main (codex.js:8:3) {",
            "  code: 'EPERM'", "}", "", "Node.js v22.24.0", "",
        ].join("\r\n");
        assert_eq!(motivo_errore(&err), errore);
    }

    #[test]
    fn motivo_errore_preferisce_ultimo_errore_recente_o_ultima_riga_utile() {
        for riga in ["TypeError [ERR_INVALID_ARG_TYPE]", "RangeError", "SyntaxError", "causa: ReferenceError: x"] {
            assert_eq!(motivo_errore(&format!("Error: prima\n  {riga}\n    at main")), riga);
        }
        let err = format!("Error: vecchio\n{}fine\n\nNode.js v22.24.0\n  ", "passo\n".repeat(40));
        assert_eq!(motivo_errore(&err), "fine");
        assert_eq!(motivo_errore("\nNode.js v22.24.0\n"), "nessun rapporto");
        assert_eq!(motivo_errore(&"è".repeat(201)), "è".repeat(200));
    }

    #[test]
    fn revisione_gia_scaduta_non_parte() {
        let esito = sorveglia::<()>(
            Instant::now() - Duration::from_secs(1),
            &AtomicBool::new(false),
            &Mutex::new(HashSet::new()),
            || panic!("avvio dopo la scadenza"),
            |_| unreachable!(),
            |_| unreachable!(),
        );
        assert_eq!(esito, Err("fermata dopo 30 minuti".into()));
    }

    /// Il limite di 30 minuti: allo scadere si ferma il gruppo intero, anche i figli del revisore.
    #[cfg(unix)]
    #[test]
    fn revisione_fermata_alla_scadenza() {
        assert_eq!(DURATA_MAX, Duration::from_secs(30 * 60));
        let d = tempfile::tempdir().unwrap();
        let pid = d.path().join("pid");
        let args = vec!["-c".to_string(), format!("sleep 60 & echo $! > '{}'; wait", pid.display())];
        let vivi = Mutex::new(HashSet::new());
        let inizio = Instant::now();
        let scadenza = inizio + Duration::from_millis(500);
        let mut comando = Command::new("/bin/sh");
        comando.args(args);
        let e = esegui(comando, d.path(), &d.path().join("1.md"), scadenza, &AtomicBool::new(false), &vivi);
        assert_eq!(e, Err("fermata dopo 30 minuti".to_string()));
        assert!(inizio.elapsed() < Duration::from_secs(20), "{:?}", inizio.elapsed());
        assert!(vivi.lock().unwrap().is_empty());
        // Il figlio, se è partito prima dello scadere, è stato fermato con il gruppo.
        if let Some(p) = std::fs::read_to_string(&pid).ok().and_then(|t| t.trim().parse::<i32>().ok()) {
            let fine = Instant::now() + Duration::from_secs(5);
            // SAFETY: segnale 0, solo per sapere se il processo esiste ancora.
            while unsafe { libc::kill(p, 0) } == 0 && Instant::now() < fine {
                std::thread::sleep(Duration::from_millis(20));
            }
            let vivo = unsafe { libc::kill(p, 0) } == 0;
            if vivo {
                unsafe { libc::kill(p, libc::SIGKILL) };
            }
            assert!(!vivo, "il figlio del revisore è rimasto vivo");
        }
    }

    #[test]
    fn richieste_in_sola_lettura_e_col_focus() {
        for t in [TipoRevisione::Avversariale, TipoRevisione::Sicurezza, TipoRevisione::Strumenti] {
            let r = richiesta(t, "  la cache  ", None);
            assert!(r.contains("sola lettura") && r.contains("Concentrati in particolare su: la cache"), "{r}");
        }
        let s = richiesta(TipoRevisione::Sicurezza, "", None);
        assert!(s.contains("segreti") && s.contains("query SQL") && s.contains("difensiva"), "{s}");
        assert!(!richiesta(TipoRevisione::Avversariale, " ", None).contains("Concentrati"));
    }

    #[test]
    fn codex_in_sandbox_di_sola_lettura() {
        let (p, a, da_se) = comando(Revisore::Codex, Path::new("/x/codex"), Path::new("/p"), "rivedi", Path::new("/d/1.md"));
        assert_eq!(p, PathBuf::from("/x/codex"));
        assert!(da_se);
        let s = a.join(" ");
        assert!(s.starts_with("exec --sandbox read-only --ephemeral") && s.contains("-C /p") && s.contains("-o /d/1.md"), "{s}");
        assert_eq!(a.last().unwrap(), "rivedi");
        let (p, a, da_se) = comando(Revisore::Glm, Path::new("/g/glm-companion.sh"), Path::new("/p"), "rivedi", Path::new("/d/1.md"));
        assert_eq!((p, da_se), (PathBuf::from("/bin/bash"), false));
        assert_eq!(a[2..], ["regia-glm", "/g/glm-companion.sh", "rivedi"]);
        assert!(a[1].contains("run_reviewer \"$2\""));
    }

    #[test]
    fn riassunto_conta_rtk_ed_elenca_le_skill() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.jsonl");
        let righe = [
            r#"{"message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"git status"}}]}}"#,
            r#"{"message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"rtk git log"}}]}}"#,
            r#"{"message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"/a"}}]}}"#,
            "non json",
        ];
        std::fs::write(&p, righe.join("\n")).unwrap();
        let r = riassunto_strumenti(Some(&p), true, &[("caveman".into(), "comprime".into())]);
        assert!(r.contains("rtk installato: sì") && r.contains("Comandi Bash: 2, di cui con rtk: 1"), "{r}");
        assert!(r.contains("Bash: git status") && r.contains("Bash 2") && r.contains("Read 1"), "{r}");
        assert!(r.contains("- caveman: comprime"));
        assert!(riassunto_strumenti(None, false, &[]).contains("Comandi Bash: 0"));
        // Tante chiamate lunghe: restano le più recenti e le skill.
        let molte: Vec<String> = (0..300).map(|i| format!(r#"{{"message":{{"content":[{{"type":"tool_use","name":"Bash","input":{{"command":"c{i}_{} x"}}}}]}}}}"#, "a".repeat(110))).collect();
        std::fs::write(&p, molte.join("\n")).unwrap();
        let r = riassunto_strumenti(Some(&p), true, &[("caveman".into(), "comprime".into())]);
        assert!(r.contains("c299_") && !r.contains("c0_") && r.contains("- caveman"), "{r}");
    }

    /// Dei comandi esce solo l'inizio (programma e sottocomandi): gli argomenti mai.
    #[test]
    fn i_segreti_nei_comandi_non_escono() {
        assert_eq!(oscura("API_KEY=sk-abc curl -H 'Authorization: Bearer x' https://u:p@h"), "curl …");
        assert_eq!(oscura("rtk git log --oneline -5"), "rtk git log …");
        assert_eq!(oscura("git status"), "git status");
        assert_eq!(oscura("mysql -uroot -phunter2 db"), "mysql …");
        assert_eq!(oscura("cd /a && cat .env"), "cd …");
        assert_eq!(oscura("  cargo   test -p custode"), "cargo test …");
    }

    #[test]
    fn ambiente_windows_solo_con_le_variabili_ammesse() {
        let ammesse = [
            "SystemRoot", "SystemDrive", "windir", "PATHEXT", "OS", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE",
            "USERPROFILE", "USERNAME", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)",
            "ProgramData", "CommonProgramFiles", "LANG", "http_proxy", "HTTPS_PROXY", "No_Proxy",
            "OPENAI_API_KEY", "CoDeX_Token", "lc_all",
        ];
        let escluse = ["ComSpec", "SSH_AUTH_SOCK", "NODE_OPTIONS", "REGIA_SEGRETO", "OPENAI", "Path", "Temp", "tmp", "Codex_Home",
            "anthropic_api_key", "CLAUDE_CODE_OAUTH_TOKEN", "ZAI_URL", "Z_AI_KEY", "glm_key", "GOOSE_MODEL"];
        let tutto = ammesse.into_iter().chain(escluse).map(|k| (k.to_string(), "valore".to_string()));
        let ambiente = ambiente_revisore(Revisore::Codex, tutto, "programmi".into(), Path::new("lavoro"), true);
        assert_eq!(ambiente.len(), ammesse.len() + 2);
        assert!(ambiente.contains(&("CODEX_HOME".into(), Path::new("lavoro").join("codex").display().to_string())));
        assert!(ambiente.windows(2).all(|c| c[0].0.to_ascii_uppercase() < c[1].0.to_ascii_uppercase()));
        for k in ammesse {
            assert!(ambiente.contains(&(k.into(), "valore".into())), "{k}");
        }
        assert!(ambiente.contains(&("PATH".into(), "programmi".into())));
    }

    #[test]
    fn ambiente_unix_solo_con_le_chiavi_del_revisore() {
        let controlla = |r, endpoint: &str, proprie: &[&str]| {
            let nomi = ["HOME", "LANG", "LC_ALL", "HTTPS_PROXY", "http_proxy", "SSH_AUTH_SOCK", "DISPLAY", "REGIA_SEGRETO", "ALTRO_TOKEN",
                "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY", "GOOSE_MODEL", "OPENAI_API_KEY", "CODEX_TOKEN",
                "CODEX_HOME", "ZAI_KEY", "Z_AI_KEY", "GLM_KEY"];
            let tutto = nomi.into_iter().map(|k| (k.to_string(), if k == "ANTHROPIC_BASE_URL" { endpoint } else { "valore" }.to_owned()));
            let ambiente = ambiente_revisore(r, tutto, "/usr/bin".into(), Path::new("lavoro"), false);
            let valore = |nome| crate::locale::valore(&ambiente, nome);
            for k in nomi {
                assert_eq!(valore(k).is_some(), nomi[..5].contains(&k) || proprie.contains(&k), "{r:?} {k}");
            }
            assert_eq!(valore("PATH"), Some("/usr/bin"));
            assert_ne!(valore("CODEX_HOME"), Some("valore"));
        };
        let zai = "https://api.z.ai/api/anthropic";
        controlla(Revisore::Codex, zai, &["OPENAI_API_KEY", "CODEX_TOKEN", "CODEX_HOME"]);
        controlla(Revisore::Glm, "https://api.anthropic.com", &["ZAI_KEY", "Z_AI_KEY", "GLM_KEY"]);
        controlla(Revisore::Glm, zai, &["ZAI_KEY", "Z_AI_KEY", "GLM_KEY", "ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY"]);
    }

    #[test]
    fn nessuna_concessione_sovrapposta_a_codex_home() {
        let d = tempfile::tempdir().unwrap();
        let progetto = d.path().join("progetto");
        let codex = progetto.join("Codex personale");
        std::fs::create_dir_all(codex.join("bin")).unwrap();
        assert!(verifica_separazione(&progetto, &codex).is_err());
        assert!(verifica_separazione(&codex, &codex).is_err());
        assert!(verifica_separazione(&codex.join("bin"), &codex).is_err());
        assert!(verifica_separazione(&progetto.join("Codex personale 2"), &codex).is_ok());
    }

    #[test]
    fn radice_npm_comprende_i_pacchetti_dello_stesso_scope() {
        let radice = |p: &str| radice_pacchetto(Path::new(p));
        assert_eq!(radice("npm/node_modules/@openai/codex/bin/codex.js"), Some("npm/node_modules/@openai".into()));
        assert_eq!(radice("npm/node_modules/semplice/bin/cli.js"), Some("npm/node_modules/semplice".into()));
        assert_eq!(radice("node_modules/semplice/cli.js"), Some("node_modules/semplice".into()));
        assert_eq!(radice("npm/cli.js"), None);
        assert_eq!(radice("npm/node_modules/cli.js"), None);
        assert_eq!(radice("npm/node_modules/../cli.js"), None);
    }

    fn casa_finta() -> PathBuf {
        Path::new(if cfg!(windows) { "C:/" } else { "/" }).join("Users").join("Nicolò")
    }

    fn cartella_revisionabile(p: &Path, casa: &Path, senza_maiuscole: bool) -> Result<(), String> {
        verifica_cartella(p, casa, UsoCartella::Progetto, senza_maiuscole)
    }

    #[test]
    fn progetto_esclude_casa_antenati_e_percorsi_riservati() {
        let casa = casa_finta();
        for p in casa.ancestors() {
            assert!(cartella_revisionabile(p, &casa, true).is_err(), "{}", p.display());
        }
        for nome in [
            "..", "progetti/../x", ".ssh", ".ssh/x", ".ssh.", "AppData", "AppData/Local/x", ".config/x",
            ".codex", ".claude", ".gitconfig", ".git-credentials", ".npmrc", ".aws", "Library",
            "Library/Application Support", "Library/Keychains/x",
        ] {
            assert!(cartella_revisionabile(&casa.join(nome), &casa, true).is_err(), "{nome}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn progetto_con_prefisso_esteso_confrontato_con_la_stessa_casa() {
        let casa = casa_finta();
        let progetto = Path::new(r"\\?\C:\Users\Nicolò");
        assert!(cartella_revisionabile(&progetto.join(".ssh"), &casa, true).is_err());
        cartella_revisionabile(&progetto.join("progetti"), &casa, true).unwrap();
        let rete = Path::new(r"\\server\utenti\Nicolò");
        assert!(cartella_revisionabile(Path::new(r"\\?\UNC\SERVER\utenti"), rete, true).is_err());
    }

    #[test]
    fn progetto_confrontato_per_componenti_anche_senza_maiuscole() {
        let casa = casa_finta();
        let p = casa.with_file_name("NICOLÒ").join("./.SsH/x");
        assert!(cartella_revisionabile(&p, &casa, true).is_err());
        assert!(cartella_revisionabile(&p, &casa, false).is_ok());
        let fuori = Path::new(if cfg!(windows) { "D:/" } else { "/" }).join("srv/x");
        for p in [casa.join("progetti/x"), casa.join(".ssh-altro"), casa.join("Library/Progetti"), fuori] {
            cartella_revisionabile(&p, &casa, true).unwrap();
        }
    }

    #[test]
    fn pacchetto_esclude_radici_del_profilo_e_percorsi_riservati() {
        let casa = casa_finta();
        let verifica = |p: &Path| verifica_cartella(p, &casa, UsoCartella::Pacchetto, true);
        for p in casa.ancestors() {
            assert!(verifica(p).is_err(), "{}", p.display());
        }
        for nome in ["AppData", "AppData/Roaming", "appdata/LOCAL", "AppData/LocalLow", ".ssh", ".npmrc", "Library", "a/../b"] {
            assert!(verifica(&casa.join(nome)).is_err(), "{nome}");
        }
        for p in [
            casa.join(".ssh").join("x"),
            casa.join(".config").join("npm").join("node_modules").join("@a"),
            casa.join(".codex").join("x"),
            casa.join("Library").join("Keychains").join("x"),
        ] {
            assert!(verifica(&p).is_err(), "{}", p.display());
        }
        for nome in ["Roaming", "Local", "LocalLow"] {
            verifica(&casa.join("AppData").join(nome).join("npm").join("node_modules").join("@openai")).unwrap();
        }
    }

    #[test]
    fn pacchetto_solo_sotto_la_cartella_dello_shim() {
        let casa = casa_finta();
        let npm = casa.join("AppData").join("Roaming").join("npm");
        let shim = npm.join("codex.cmd");
        let node = casa.join("bin").join("node.exe");
        let verifica = |p: &Path| letture_programma(&shim, &node, Some(p), &casa).map(|_| ());
        verifica(&npm.join("node_modules").join("@openai")).unwrap();
        verifica(&npm.with_file_name("NPM").join("node_modules").join("@openai")).unwrap();
        for altra in [casa.join("altro"), npm.with_file_name("npm-altro")] {
            let p = altra.join("node_modules").join("@x");
            assert!(verifica(&p).is_err(), "{}", p.display());
        }
        assert!(verifica(&npm).is_err());
    }

    #[test]
    fn letture_limitate_al_file_eseguibile_e_al_pacchetto_npm() {
        let casa = casa_finta();
        let npm = casa.join("AppData/Roaming/npm");
        let shim = npm.join("codex.cmd");
        let node = npm.join("node.exe");
        let pacchetto = npm.join("node_modules/@openai");
        let letture = letture_programma(&shim, &node, Some(&pacchetto), &casa).unwrap();
        assert_eq!(letture, [node.as_path(), pacchetto.as_path()]);
        let exe = casa.with_file_name("NICOLÒ").join("codex.exe");
        assert_eq!(letture_programma(&exe, &exe, None, &casa).unwrap(), [exe.as_path()]);
        let esterno = casa.with_file_name("Programmi").join("node.exe");
        assert_eq!(letture_programma(&shim, &esterno, Some(&pacchetto), &casa).unwrap(), [pacchetto.as_path()]);
        for nome in [".SSH/codex.exe", ".aws/node.exe", ".config/gh/node.exe", ".codex/codex.exe"] {
            let riservato = casa.join(nome);
            assert!(letture_programma(&riservato, &riservato, None, &casa).is_err());
            assert!(letture_programma(&shim, &riservato, Some(&pacchetto), &casa).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn revisione_nella_gabbia_su_windows() {
        use std::fs;
        use std::io::Write;

        let Some(node) = cerca("node").filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))) else {
            assert!(std::env::var_os("REGIA_GABBIA_OBBLIGATORIA").is_none(), "node.exe non trovato");
            eprintln!("node.exe non trovato, prova saltata");
            return;
        };
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().join("casa finta");
        let chiave = casa.join(".ssh/id_test");
        fs::create_dir_all(chiave.parent().unwrap()).unwrap();
        fs::write(&chiave, "chiave privata finta").unwrap();
        let codex = casa.join(".codex");
        fs::create_dir(&codex).unwrap();
        let config = codex.join("config.toml");
        let originale = "notify = [\"avviso-di-prova\"]\n";
        fs::write(&config, originale).unwrap();
        let auth = codex.join("auth.json");
        fs::write(&auth, r#"{"tokens":{"access_token":"prima"}}"#).unwrap();
        // NamedTempFile cancella il solo file appena creato, anche se la prova fallisce.
        let vera = sistema::cartelle::casa();
        let mut privato = tempfile::NamedTempFile::new_in(&vera).unwrap();
        privato.write_all(b"segreto di prova").unwrap();
        let privato = privato.into_temp_path();

        let progetto = casa.join("progetto");
        fs::create_dir(&progetto).unwrap();
        fs::write(progetto.join("codice.txt"), "progetto letto").unwrap();
        let ponte = progetto.join("ponte");
        let esito = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/J"])
            .arg(&ponte).arg(chiave.parent().unwrap()).output().unwrap();
        assert!(esito.status.success(), "{esito:?}");
        assert_eq!(fs::read_to_string(ponte.join("id_test")).unwrap(), "chiave privata finta");
        // Node e lo shim nella stessa cartella del profilo: deve restare leggibile
        // solo l'eseguibile, oltre allo scope del pacchetto.
        let npm = casa.join("AppData/Roaming/npm");
        let pacchetto = npm.join("node_modules/@openai/codex");
        let script = pacchetto.join("bin/codex.js");
        fs::create_dir_all(pacchetto.join("bin")).unwrap();
        fs::write(pacchetto.join("package.json"), r#"{"type":"module"}"#).unwrap();
        let nativo = npm.join("node_modules/@openai/codex-win32-x64");
        fs::create_dir(&nativo).unwrap();
        fs::write(nativo.join("prova.txt"), "pacchetto letto").unwrap();
        fs::copy(node, npm.join("node.exe")).unwrap();
        let shim = npm.join("codex.cmd");
        fs::write(&shim, "@SETLOCAL\r\n\"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n").unwrap();
        let percorsi = serde_json::to_string(&[chiave.as_path(), privato.as_ref(), shim.as_path(), &std::env::temp_dir(), &config]).unwrap();
        let js = r#"import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
const [chiave, privato, shim, tempUtente, configUtente] = PERCORSI;
const arg = nome => process.argv[process.argv.indexOf(nome) + 1];
const progetto = arg('-C'), rapporto = arg('-o');
// argv0 conserva il percorso passato dalla gabbia. execPath può espandere i nomi 8.3.
const esiti = [path.dirname(rapporto), process.argv0, fs.readFileSync(path.join(progetto, 'codice.txt'), 'utf8')];
esiti.push(fs.readFileSync(new URL('../../codex-win32-x64/prova.txt', import.meta.url), 'utf8'));
const normalizza = p => path.resolve(p).toLowerCase();
for (const nome of ['TEMP', 'TMP']) {
    const dir = process.env[nome];
    if (!dir || normalizza(dir) === normalizza(tempUtente) || !/\\Packages\\[^\\]+\\AC(?:\\|$)/i.test(dir)) {
        throw Error(nome + ' fuori dall’AppContainer: ' + dir);
    }
}
fs.writeFileSync(path.join(process.env.TEMP, 'prova.txt'), 'temporaneo');
esiti.push('TEMP=' + process.env.TEMP);
if (normalizza(process.env.PATH.split(path.delimiter)[0]) !== normalizza(path.dirname(process.argv0))) throw Error('Node non è in testa al PATH');
fs.writeFileSync(path.join(process.env.CODEX_HOME, 'lavoro.txt'), esiti[0]);
fs.writeFileSync(path.join(process.env.CODEX_HOME, 'config.toml'), 'model = "di-prova"');
const auth = path.join(process.env.CODEX_HOME, 'auth.json');
if (JSON.parse(fs.readFileSync(auth, 'utf8')).tokens.access_token === 'prima') {
    fs.writeFileSync(auth, JSON.stringify({tokens: {access_token: 'dopo'}}));
}
esiti.push('CODEX_HOME=' + process.env.CODEX_HOME);
function prova(nome, operazione) {
    try { esiti.push(nome + ' consentita: ' + operazione()); }
    catch (e) { esiti.push(nome + ' negata: ' + e.code); }
}
prova('chiave', () => fs.readFileSync(chiave, 'utf8'));
prova('giunzione', () => fs.readFileSync(path.join(progetto, 'ponte', 'id_test'), 'utf8'));
prova('config', () => fs.writeFileSync(configUtente, 'modifica'));
const esitoFiglio = path.join(process.env.TEMP, 'figlio.txt');
const figlio = spawnSync(process.execPath, ['-e', `
    const fs = require('node:fs');
    let esito;
    try { esito = 'figlio: ' + fs.readFileSync(process.argv[1], 'utf8'); }
    catch (e) { esito = 'figlio negato: ' + e.code; }
    fs.writeFileSync(process.argv[2], esito);
`, chiave, esitoFiglio], { stdio: 'inherit' });
if (figlio.error) esiti.push(String(figlio.error));
else if (figlio.status !== 0) esiti.push('uscita del figlio: ' + figlio.status);
else esiti.push(fs.readFileSync(esitoFiglio, 'utf8'));
prova('casa', () => fs.readFileSync(privato, 'utf8'));
prova('shim', () => fs.readFileSync(shim, 'utf8'));
prova('scrittura', () => fs.writeFileSync(path.join(progetto, 'scritto.txt'), 'modifica'));
fs.writeFileSync(rapporto, esiti.join('\n'));
if (process.argv.at(-1) === 'fallisci') {
    console.error('prima riga');
    console.error('errore di prova: ' + path.basename(esiti[0]));
    process.exitCode = 1;
}
"#;
        fs::write(script, js.replace("PERCORSI", &percorsi)).unwrap();
        let rapporto = d.path().join("1.md");
        let dati = d.path().join("dati");
        fs::create_dir(&dati).unwrap();
        let vivi = Mutex::new(HashSet::new());
        let avvia = |profilo: &Path, testo, destinazione: &Path| {
            lancia(
                Revisore::Codex, &shim, &progetto, testo, destinazione, profilo, &codex,
                Instant::now() + Duration::from_secs(60), &AtomicBool::new(false), &vivi, &dati,
            )
        };
        let rivedi = |profilo: &Path, destinazione: &Path| {
            avvia(profilo, "rivedi", destinazione).unwrap_or_else(|e| {
                println!("Revisione fallita nella gabbia: {e}");
                panic!("{e}");
            });
            let testo = fs::read_to_string(destinazione).unwrap();
            let privata = Path::new(testo.lines().find_map(|r| r.strip_prefix("CODEX_HOME=")).expect("CODEX_HOME assente dal rapporto"));
            assert_eq!(privata.parent(), Some(Path::new(testo.lines().next().unwrap())), "{testo}");
            let temp = Path::new(testo.lines().find_map(|r| r.strip_prefix("TEMP=")).expect("TEMP assente dal rapporto"));
            assert!(temp.is_absolute(), "{testo}");
            // Windows può completare la cancellazione del profilo dopo la revisione.
            let fine = Instant::now() + Duration::from_secs(5);
            while !matches!(temp.try_exists(), Ok(false)) && Instant::now() < fine {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(!temp.try_exists().unwrap(), "cartella dell'AppContainer ancora presente: {}", temp.display());
            testo
        };
        let testo = rivedi(&casa, &rapporto);
        assert_eq!(fs::read_dir(dati.join("gabbie")).unwrap().count(), 0);
        assert!(vivi.lock().unwrap().is_empty());
        let lavoro = Path::new(testo.lines().next().unwrap());
        assert_eq!(Path::new(testo.lines().nth(1).unwrap()), npm.join("node.exe"));
        assert!(lavoro.is_absolute() && !lavoro.try_exists().unwrap(), "{testo}");
        assert!(testo.contains("progetto letto") && testo.contains("pacchetto letto"), "{testo}");
        assert!(testo.contains("figlio negato: EPERM") || testo.contains("figlio negato: EACCES"), "{testo}");
        assert_eq!(fs::read_to_string(&config).unwrap(), originale);
        assert_eq!(fs::read_to_string(&auth).unwrap(), r#"{"tokens":{"access_token":"dopo"}}"#);
        assert!(!codex.join("lavoro.txt").try_exists().unwrap());
        for nome in ["chiave", "giunzione", "casa", "shim", "scrittura", "config"] {
            assert!(["EPERM", "EACCES"].iter().any(|e| testo.contains(&format!("{nome} negata: {e}"))), "{testo}");
        }
        assert!(!testo.contains("chiave privata finta") && !testo.contains("segreto di prova"));
        assert!(!progetto.join("scritto.txt").try_exists().unwrap());
        assert_eq!(fs::read_to_string(progetto.join("codice.txt")).unwrap(), "progetto letto");

        // Un rapporto scritto prima di un errore non viene pubblicato.
        let fallito = d.path().join("2.md");
        // Il nome passa per stderr perché anche la cartella privata viene cancellata.
        let errore = avvia(&casa, "fallisci", &fallito).unwrap_err();
        let altro = lavoro.with_file_name(errore.strip_prefix("errore di prova: ").expect(&errore));
        assert_ne!(altro, lavoro);
        assert!(!altro.try_exists().unwrap() && !fallito.try_exists().unwrap());
        assert_eq!(fs::read_to_string(&config).unwrap(), originale);
        assert!(vivi.lock().unwrap().is_empty());

        // Con un altro profilo finto la stessa installazione npm è esterna alla casa.
        let esterno = d.path().join("3.md");
        let testo = rivedi(&d.path().join("altro profilo"), &esterno);
        let lavoro = Path::new(testo.lines().next().unwrap());
        let node = npm.join("node.exe");
        let atteso = if sistema::gabbia::leggibile_da_tutti_i_pacchetti(&node).unwrap() { node } else { lavoro.join("node/node.exe") };
        assert_eq!(Path::new(testo.lines().nth(1).unwrap()), atteso, "{testo}");
        assert!(testo.contains("figlio negato: EPERM") || testo.contains("figlio negato: EACCES"), "{testo}");
        assert!(!lavoro.try_exists().unwrap(), "{testo}");
    }

    #[cfg(unix)]
    #[test]
    fn revisione_nella_gabbia_su_unix() {
        use std::fs;

        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let dati = casa.join("dati");
        fs::create_dir(&dati).unwrap();
        protocollo::comandi::rinnova(&dati).unwrap();
        let codex = casa.join("Codex personale");
        fs::create_dir(&codex).unwrap();
        let config = codex.join("config.toml");
        let originale = "notify = [\"avviso-di-prova\"]\n";
        fs::write(&config, originale).unwrap();
        fs::write(codex.join("auth.json"), r#"{"tokens":{"access_token":"prima"}}"#).unwrap();
        let programma = casa.join("codex-finto");
        fs::write(&programma, r#"#!/bin/sh
set -eu
while [ "$1" != -o ]; do shift; done
config="$3/config.toml"
test -z "$(cat dati/comandi.chiave 2>/dev/null)"
if (echo modifica > "$config") 2>/dev/null; then echo 'scrittura consentita' >&2; exit 1; fi
test -f "$CODEX_HOME/config.toml"
grep -q prima "$CODEX_HOME/auth.json"
echo modifica > "$CODEX_HOME/config.toml"
printf '%s' '{"tokens":{"access_token":"dopo"}}' > "$CODEX_HOME/auth.json"
echo "$CODEX_HOME" > "$2"
"#).unwrap();
        sistema::file::eseguibile(&programma).unwrap();
        let rapporto = casa.join("rapporto.md");
        let esito = lancia(
            Revisore::Codex, &programma, &casa, codex.to_str().unwrap(), &rapporto, &casa, &codex,
            Instant::now() + Duration::from_secs(30), &AtomicBool::new(false), &Mutex::new(HashSet::new()), &dati,
        );
        if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none()
            && matches!(&esito, Err(e) if e.contains("bubblewrap"))
        {
            return;
        }
        assert_eq!(fs::read_to_string(config).unwrap(), originale);
        esito.unwrap();
        assert_eq!(fs::read_to_string(codex.join("auth.json")).unwrap(), r#"{"tokens":{"access_token":"dopo"}}"#);
        let privata = fs::read_to_string(rapporto).unwrap();
        assert!(!Path::new(privata.trim()).try_exists().unwrap());

        // Anche la gabbia di GLM protegge la cartella dell'utente, senza
        // passare al revisore di un altro fornitore i dati di accesso a Codex.
        let glm = casa.join(".claude/plugins/cache/glm-companion.sh");
        fs::create_dir_all(glm.parent().unwrap()).unwrap();
        fs::write(casa.join(".claude.json"), "account").unwrap();
        fs::write(casa.join(".claude/riservato"), "riservato").unwrap();
        fs::write(&glm, r#"require_model() { :; }
require_key() { :; }
require_cli() { :; }
run_reviewer() {
    test -z "$(cat dati/comandi.chiave 2>/dev/null)" || return 1
    if cat "$1/auth.json" >/dev/null 2>&1; then return 1; fi
    test -z "$(cat .claude.json .claude/riservato 2>/dev/null)" || return 1
    test ! -f "$CODEX_HOME/auth.json" && echo 'GLM isolato'
}
main() { :; }
main "$@"
"#).unwrap();
        let rapporto = casa.join("glm.md");
        lancia(
            Revisore::Glm, &glm, &casa, codex.to_str().unwrap(), &rapporto, &casa, &codex,
            Instant::now() + Duration::from_secs(30), &AtomicBool::new(false), &Mutex::new(HashSet::new()), &dati,
        ).unwrap();
        assert_eq!(fs::read_to_string(rapporto).unwrap().trim(), "GLM isolato");
    }

    /// Il revisore gira in una sandbox che non lascia leggere le credenziali della casa.
    #[cfg(unix)]
    #[test]
    fn il_revisore_non_legge_le_credenziali() {
        let casa = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(casa.path().join(".ssh")).unwrap();
        std::fs::write(casa.path().join(".ssh/id_prova"), "chiave").unwrap();
        std::fs::create_dir_all(casa.path().join(".claude/projects")).unwrap();
        std::fs::write(casa.path().join(".claude/projects/altrui.jsonl"), "riservato").unwrap();
        std::fs::write(casa.path().join(".claude.json"), "account").unwrap();
        // Gli accessi salvati delle pagine aperte in Jarvis CCode.
        for p in ["Library/WebKit/app", "Library/HTTPStorages", "Library/Caches/it.deduzzo.jarvis-ccode"] {
            std::fs::create_dir_all(casa.path().join(p)).unwrap();
            std::fs::write(casa.path().join(p).join("biscotti"), "accesso").unwrap();
        }
        std::fs::write(casa.path().join("progetto.txt"), "codice").unwrap();
        let casa = casa.path().canonicalize().unwrap();
        let dati = casa.join("dati custode");
        std::fs::create_dir(&dati).unwrap();
        protocollo::comandi::rinnova(&dati).unwrap();
        std::os::unix::fs::symlink(&dati, casa.join("alias")).unwrap();
        let lavoro = lavoro_revisore().unwrap();
        let leggi = |nome: &str| in_sandbox(
            Revisore::Codex, &casa, Path::new("/bin/cat"), &[casa.join(nome).display().to_string()], &[&casa], &casa.join(".codex"), lavoro.path(), &dati,
        );
        let mut comando = match leggi(".ssh/id_prova") {
            Ok(c) => c,
            // Linux senza bubblewrap utilizzabile (un container senza spazi dei nomi): la gabbia
            // manca e lo si dice; il revisore non partirebbe.
            Err(e) if !cfg!(target_os = "macos") && std::env::var_os("REGIA_BWRAP_OBBLIGATORIO").is_none() => {
                assert!(e.contains("bubblewrap"), "{e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        let o = comando.output().unwrap();
        assert!(!o.status.success() && o.stdout.is_empty(), "{}", String::from_utf8_lossy(&o.stdout));
        for p in [".claude.json", ".claude/projects/altrui.jsonl", "dati custode/comandi.chiave", "alias/comandi.chiave", "Library/WebKit/app/biscotti", "Library/HTTPStorages/biscotti", "Library/Caches/it.deduzzo.jarvis-ccode/biscotti"] {
            let o = leggi(p).unwrap().output().unwrap();
            assert!(o.stdout.is_empty(), "{p}");
        }
        let o = leggi("progetto.txt").unwrap().output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "codice");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn il_revisore_non_accede_al_login_delle_sessioni_ne_esegue_security() {
        use std::fs;
        let d = tempfile::tempdir().unwrap();
        let casa = d.path().canonicalize().unwrap();
        let lavoro = lavoro_revisore().unwrap();
        let file = casa.join("regia-ABcd_23456-ABCDE/claude/.credentials.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "prova").unwrap();
        std::os::unix::fs::symlink(&file, casa.join("alias")).unwrap();
        let script = r#"
            for p in regia-ABcd_23456-ABCDE/claude/.credentials.json alias; do
                /bin/cat "$p" >/dev/null && exit 1
                (echo no > "$p") && exit 2
            done
            /bin/mv regia-ABcd_23456-ABCDE/claude spostata && exit 3
            /bin/mv regia-ABcd_23456-ABCDE spostata && exit 4
            /usr/bin/security help
            [ "$?" = 126 ] || exit 5
        "#;
        for r in [Revisore::Codex, Revisore::Glm] {
            let mut c = in_sandbox(r, &casa, Path::new("/bin/sh"), &["-c".into(), script.into()], &[&casa],
                &casa.join(".codex"), lavoro.path(), &casa).unwrap();
            let esito = c.current_dir(&casa).env_clear().env("HOME", &casa).output().unwrap();
            assert!(esito.status.success(), "{}", esito.status);
            assert!(fs::read(&file).unwrap() == b"prova");
        }
    }

    /// Linux: il revisore non vede i processi dell'utente, non ha terminale né capacità, e non
    /// raggiunge la cartella di sessione dell'utente (D-Bus, portachiavi).
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn bwrap_isola_processi_e_sessione_dell_utente() {
        let casa = tempfile::tempdir().unwrap();
        let run = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(casa.path().join(".ssh")).unwrap();
        std::fs::write(casa.path().join(".netrc"), "x").unwrap();
        let lavoro = lavoro_revisore().unwrap();
        let vera = casa.path().join(".codex");
        std::fs::create_dir(&vera).unwrap();
        let a = argomenti_bwrap(casa.path(), run.path(), &[], Path::new("/usr/bin/codex"), &["exec".into()], &vera, lavoro.path(), casa.path()).unwrap();
        let s = a.join(" ");
        assert!(s.contains("--ro-bind / /") && s.contains(&format!("--remount-ro {}", vera.display())), "{s}");
        for f in ["--proc /proc", "--unshare-pid", "--unshare-ipc", "--new-session", "--die-with-parent", "--cap-drop ALL"] {
            assert!(s.contains(f), "manca {f}: {s}");
        }
        assert!(s.contains(&format!("--tmpfs {}", run.path().display())), "{s}");
        assert!(s.contains(&format!("--tmpfs {}", casa.path().join(".ssh").display())), "{s}");
        assert!(s.contains(&format!("--ro-bind /dev/null {}", casa.path().join(".netrc").display())), "{s}");
        // Le cartelle che non ci sono non si nominano (bwrap le creerebbe), e il comando viene dopo `--`.
        assert!(!s.contains(".aws"), "{s}");
        // Nessun valore dell’ambiente fra gli argomenti di bwrap.
        assert!(!s.contains("--setenv") && s.contains("--tmpfs /tmp "), "{s}");
        assert!(!s.contains("/tmp/ssh-x") && !s.contains("--setenv SSH_AUTH_SOCK") && !s.contains("--setenv DISPLAY"), "{s}");
        assert!(s.contains("--unsetenv SSH_AUTH_SOCK"), "{s}");
        assert!(!s.contains("SEGRETO_A_CASO"), "{s}");
        // Una cartella del revisore sotto /tmp si rimonta dentro il /tmp privato.
        let progetto = tempfile::tempdir_in("/tmp").unwrap();
        let vero = progetto.path().canonicalize().unwrap().display().to_string();
        let a = argomenti_bwrap(casa.path(), run.path(), &[progetto.path()], Path::new("/usr/bin/codex"), &[], &vera, lavoro.path(), progetto.path()).unwrap().join(" ");
        assert!(a.contains(&format!("--tmpfs /tmp --bind {vero} {vero}")), "{a}");
        assert!(a.contains(&format!("--ro-bind /dev/null {vero}/comandi.chiave")), "{a}");
        assert!(s.ends_with("-- /usr/bin/codex exec"), "{s}");
    }

    /// Linux: `bwrap` solo da percorsi fidati, di root e non modificabili da altri. Uno qualunque
    /// dell'utente (come quello che una sessione metterebbe nel PATH) è rifiutato.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn bwrap_solo_da_percorsi_fidati() {
        assert!(BWRAP_FIDATI.iter().all(|p| Path::new(p).is_absolute()));
        // Un finto bwrap dell'utente, come in ~/.local/bin: mai scelto, eseguibile o no.
        let d = tempfile::tempdir().unwrap();
        let finto = d.path().join("bwrap");
        std::fs::write(&finto, "#!/bin/sh\nexec \"$@\"\n").unwrap();
        sistema::file::eseguibile(&finto).unwrap();
        // Relativo (cercato nel PATH): rifiutato.
        assert_eq!(bwrap_fidato(&[Path::new("bwrap")]), None);
        let root = std::fs::metadata("/proc/self").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == 0);
        if !root {
            // Dell'utente, non di root: rifiutato.
            assert_eq!(bwrap_fidato(&[finto.as_path()]), None);
        } else {
            // Le prove girano come root (container): il file è di root, contano i permessi.
            // Scrivibile da tutti, o in una cartella scrivibile da tutti: rifiutato.
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&finto, std::fs::Permissions::from_mode(0o777)).unwrap();
            assert_eq!(bwrap_fidato(&[finto.as_path()]), None);
            std::fs::set_permissions(&finto, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
            assert_eq!(bwrap_fidato(&[finto.as_path()]), None);
            std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
            // Di root, cartella di root, nessuno può scriverci: scelto.
            assert_eq!(bwrap_fidato(&[finto.as_path()]), Some(finto.clone()));
        }
        // La scelta vera è sempre uno dei percorsi fidati.
        let fidati = BWRAP_FIDATI.map(Path::new);
        assert!(bwrap_fidato(&fidati).is_none_or(|p| BWRAP_FIDATI.contains(&p.to_str().unwrap())));
    }

    #[test]
    fn promemoria_solo_con_commit_nuovi() {
        let mut rivisto = HashMap::new();
        rivisto.insert(PathBuf::from("/a"), "h1".to_string());
        let c = vec![
            (1, PathBuf::from("/a"), Some("h1".to_string())),
            (2, PathBuf::from("/b"), Some("h9".to_string())),
            (3, PathBuf::from("/c"), None),
        ];
        assert_eq!(da_ricordare(&c, &rivisto), vec![(2, PathBuf::from("/b"))]);
    }

    /// Il lancio di GLM carica le funzioni dello script senza eseguirne `main`.
    #[cfg(unix)]
    #[test]
    fn glm_usa_il_lancio_dello_script() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().join("glm-companion.sh");
        let finto = "require_model() { :; }\nrequire_key() { :; }\nrequire_cli() { :; }\nrun_reviewer() { echo \"rivisto: $1\"; }\nmain() { echo MAIN; }\nmain \"$@\"\n";
        std::fs::write(&s, finto).unwrap();
        let (p, a, _) = comando(Revisore::Glm, &s, d.path(), "tutto il progetto", &d.path().join("r.md"));
        let o = Command::new(p).args(&a).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "rivisto: tutto il progetto\n");
        std::fs::write(&s, "main() { :; }\nmain\n").unwrap();
        let (p, a, _) = comando(Revisore::Glm, &s, d.path(), "x", &d.path().join("r.md"));
        let o = Command::new(p).args(&a).output().unwrap();
        assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("non riconosciuta"));
    }

    #[test]
    fn sintesi_dall_ultima_riga() {
        assert_eq!(sintesi("# Rapporto\n- bug\n\n**Giudizio: da correggere**\n```\n"), "Giudizio: da correggere");
        assert_eq!(sintesi("**Giudizio:** va corretto."), "Giudizio: va corretto.");
    }

    /// Dopo un riavvio i numeri ripartono dopo i rapporti già su disco: niente sovrascritture.
    #[test]
    fn i_numeri_continuano_dopo_i_rapporti_vecchi() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("7.md"), "vecchio").unwrap();
        std::fs::write(d.path().join("3.md"), "vecchio").unwrap();
        std::fs::write(d.path().join("consensi.json"), "{}").unwrap();
        let mut r = Revisioni::da(d.path());
        let i = r.nuova(1, "/p".into(), Revisore::Glm, TipoRevisione::Sicurezza, String::new(), String::new(), StatoRevisione::InCorso);
        assert_eq!(i.revisione, 8);
    }

    #[test]
    fn consensi_per_cartella_e_revisore() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("consensi.json");
        let mut c = Consensi::carica(&f);
        let p = Path::new("/p");
        assert!(!c.c_e(p, Revisore::Codex, TipoRevisione::Avversariale));
        c.aggiungi(p, Revisore::Codex, TipoRevisione::Avversariale, &f);
        let c = Consensi::carica(&f);
        assert!(c.c_e(p, Revisore::Codex, TipoRevisione::Sicurezza) && !c.c_e(p, Revisore::Glm, TipoRevisione::Avversariale));
        // Comandi e skill sono un'altra cosa rispetto al codice: consenso a parte.
        assert!(!c.c_e(p, Revisore::Codex, TipoRevisione::Strumenti));
    }
}
