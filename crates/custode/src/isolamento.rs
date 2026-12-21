//! Scritture di servizio di una sessione bloccata. Stessa lista sui tre sistemi.
//! Le cartelle dei programmi di prova non ricevono alcuna eccezione.

use crate::Comando;
use crate::sessione::Avvio;
use sistema::gabbia::Scritture;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) struct Isolamento {
    pub temporanea: crate::temporanee::Temporanea,
    pub scritture: Scritture,
    #[cfg(windows)]
    pub leggibili: Vec<PathBuf>,
}

fn negata(p: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("Cartella di servizio non sicura per la sola lettura: {}", p.display()))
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

fn servizi_claude(claude: &Path, cartella: &Path, progetto: &Path, progetti: &[PathBuf], uuid: &str) -> io::Result<Scritture> {
    // Anche alla ripresa dallo stato salvato il nome dev'essere un singolo UUID.
    // Una stringa vuota concederebbe l'intera cartella degli hook.
    if !uuid::Uuid::try_parse(uuid).is_ok_and(|id| id.to_string() == uuid) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "UUID di sessione non valido"));
    }
    let mut scritture = Scritture::default();
    scritture.consentite.push(servizio(claude, &Path::new("session-env").join(uuid), progetti)?);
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
            Ok(m) if m.is_dir() && memoria.canonicalize()? == memoria => (),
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
    // Claude Code 2.1.353 usa sessions/<pid>.json. Il PID non è noto prima
    // dell'avvio e il registro è facoltativo: resta interamente in sola lettura.
    Ok(scritture)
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
        for file in &self.scritture.file {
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

impl Isolamento {
    pub fn prepara(a: &Avvio, env: &mut HashMap<String, String>) -> io::Result<Self> {
        let progetto = a.cartella.canonicalize()?;
        let mut progetti: Vec<_> = a.progetti.iter().filter_map(|p| p.canonicalize().ok()).collect();
        progetti.push(progetto.clone());
        let base = std::env::temp_dir().canonicalize()?;
        if dentro_repository(&base) || progetti.iter().any(|p| dentro(&base, p)) {
            return Err(negata(&base));
        }
        let dati = a.segnali.parent().ok_or_else(|| negata(a.segnali))?;
        let temporanea = crate::temporanee::Temporanea::nuova(dati, &base)?;
        let tmp = temporanea.path().to_str().ok_or_else(|| negata(temporanea.path()))?;
        for nome in ["TMPDIR", "TMP", "TEMP", "CLAUDE_CODE_TMPDIR"] {
            env.insert(nome.into(), tmp.into());
        }
        #[cfg(target_os = "macos")]
        env.insert("TMPPREFIX".into(), format!("{tmp}/zsh"));
        let mut scritture = Scritture::default();
        #[cfg(windows)]
        let mut leggibili = Vec::new();
        if matches!(a.comando, Comando::Claude) {
            let casa = sistema::cartelle::casa().canonicalize()?;
            if a.codex {
                let codex = radice(&casa, "CODEX_HOME", ".codex")?;
                scritture.consentite.push(servizio(&codex, Path::new("sessions"), &progetti)?);
                #[cfg(windows)]
                leggibili.push(codex);
            } else if a.goose.is_some() {
                for (dir, sotto) in [(".local/share", "goose/sessions"), (".local/state", "goose/logs")] {
                    scritture.consentite.push(servizio(&casa.join(dir), Path::new(sotto), &progetti)?);
                }
                #[cfg(windows)]
                leggibili.extend([casa.join(".config/goose"), casa.join(".agents/plugins/jarvis-ccode")]);
            } else {
                let claude = radice(&casa, "CLAUDE_CONFIG_DIR", ".claude")?;
                scritture = servizi_claude(&claude, a.cartella, &progetto, &progetti, a.uuid)?;
                env.insert("DISABLE_AUTOUPDATER".into(), "1".into());
                #[cfg(target_os = "macos")]
                if std::env::var_os("CLAUDE_CODE_SHELL_PREFIX").is_none() && !env.contains_key("CLAUDE_CODE_SHELL_PREFIX") {
                    let prefisso = prefisso_claude(temporanea.path(), &mut scritture)?;
                    env.insert("CLAUDE_CODE_SHELL_PREFIX".into(), prefisso.display().to_string());
                }
                #[cfg(windows)]
                leggibili.extend([claude, casa.join(".claude.json")]);
            }
        }
        Ok(Self {
            temporanea, scritture,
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
        let mut scritture = servizi_claude(&claude, &progetto, &progetto, &[], UUID).unwrap();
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
        let prepara = |uuid| servizi_claude(&claude, progetto, progetto, &[], uuid);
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
            assert!(servizi_claude(&claude, progetto, progetto, &[], UUID).is_err());
            assert!(!altra.join(UUID).exists());
        }
    }

    #[test]
    fn solo_il_proprio_uuid_anche_per_un_progetto_nuovo_e_il_suo_alias() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let cartelle = || servizi_claude(&claude, Path::new("/alias"), Path::new("/progetto"), &[], UUID);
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
        let prepara = || servizi_claude(&claude, progetto, progetto, &[], UUID);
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
        for p in [&altrui, &registro, &memoria] {
            fs::write(p, "originale").unwrap();
        }
        let script = r#"
            cd "$1" || exit 1
            echo turno >> "$2.jsonl" || exit 2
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
            let scritture = servizi_claude(&claude, &progetto, &progetto, &[], UUID).unwrap();
            let args = vec!["-c".into(), script.into(), "sh".into(), dir.display().to_string(), UUID.into(), altro.into()];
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
