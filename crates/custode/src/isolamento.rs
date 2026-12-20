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

fn servizi_claude(claude: &Path, cartella: &Path, progetto: &Path, progetti: &[PathBuf]) -> io::Result<Scritture> {
    let mut scritture = Scritture::default();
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
                scritture = servizi_claude(&claude, a.cartella, &progetto, &progetti)?;
                env.insert("DISABLE_AUTOUPDATER".into(), "1".into());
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

    #[test]
    fn memoria_esclusa_anche_per_un_progetto_nuovo_e_il_suo_alias() {
        let d = tempfile::tempdir().unwrap();
        let claude = d.path().canonicalize().unwrap().join(".claude");
        let cartelle = || servizi_claude(&claude, Path::new("/alias"), Path::new("/progetto"), &[]);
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
