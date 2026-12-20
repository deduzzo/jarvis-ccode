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
        if !scritture.consentite.contains(&claude.join(&dir)) {
            scritture.consentite.push(servizio(claude, &dir, progetti)?);
            // Anche per un progetto nuovo occorre un punto di montaggio per bwrap
            // e una cartella a cui applicare l'ACL di Windows.
            scritture.escluse.push(servizio(claude, &dir.join("memory"), progetti)?);
        }
    }
    scritture.consentite.push(servizio(claude, Path::new("sessions"), progetti)?);
    Ok(scritture)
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
    fn memoria_esclusa_anche_per_un_progetto_nuovo_e_il_suo_alias() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let cartelle = || servizi_claude(&claude, Path::new("/alias"), Path::new("/progetto"), &[], UUID);
        let scritture = cartelle().unwrap();
        for nome in ["-alias", "-progetto"] {
            let dir = claude.join("projects").join(nome);
            assert!(scritture.consentite.contains(&dir));
            let memoria = dir.join("memory");
            assert!(memoria.is_dir() && scritture.escluse.contains(&memoria));
        }
        #[cfg(unix)]
        {
            let memoria = claude.join("projects/-alias/memory");
            std::fs::remove_dir(&memoria).unwrap();
            std::os::unix::fs::symlink(d.path(), &memoria).unwrap();
            assert!(cartelle().is_err());
        }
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
