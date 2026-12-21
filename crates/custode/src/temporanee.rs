//! Le temporanee delle PTY isolate stanno fuori dai progetti. Il custode registra
//! nei propri dati il nome da pulire e, per Codex, dove salvare i turni.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use sistema::file::apri_senza_collegamenti;

#[derive(serde::Serialize, serde::Deserialize)]
struct Trascrizioni {
    destinazione: PathBuf,
    /// Unico file esistente al quale si possono aggiungere turni.
    ripresa: Option<PathBuf>,
}

pub(crate) struct Temporanea {
    dir: Option<tempfile::TempDir>,
    voce: PathBuf,
    // Resta preso anche se l'arresto smette di aspettare la PTY prima della pulizia.
    riserva: File,
}

fn registro(dati: &Path) -> io::Result<PathBuf> {
    let p = dati.join("temporanee");
    fs::create_dir_all(&p)?;
    if p.canonicalize()? != p || !p.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("registro delle temporanee non sicuro"));
    }
    Ok(p)
}

impl Temporanea {
    pub fn nuova(dati: &Path, base: &Path) -> io::Result<Self> {
        Self::con_id(dati, base, uuid::Uuid::new_v4())
    }

    /// Alla ripresa Claude cerca la conversazione sotto il nome della stessa
    /// cartella fisica. Ricreala vuota, sempre con creazione esclusiva.
    pub fn coordinatore(dati: &Path, uuid: &str, radici: &[PathBuf]) -> io::Result<Self> {
        let id = uuid::Uuid::try_parse(uuid).map_err(|_| io::Error::other("UUID del coordinatore non valido"))?;
        let base = std::env::temp_dir().canonicalize()?;
        if base.starts_with(dati) || radici.iter().any(|r| r.canonicalize().is_ok_and(|p| base.starts_with(p))) {
            return Err(io::Error::other("scegli una cartella temporanea fuori dai progetti e dai dati di Jarvis CCode"));
        }
        Self::con_id(dati, &base, id)
    }

    fn con_id(dati: &Path, base: &Path, id: uuid::Uuid) -> io::Result<Self> {
        // Prima la voce, poi la cartella: anche un arresto durante la preparazione
        // lascia al prossimo avvio il nome da cercare.
        // Anche sotto /private/var/folders/…/T deve starci cc-socks/<pid>.sock
        // nei 104 byte di sun_path. Dodici byte danno sedici caratteri senza '/'.
        let nome = format!("regia-{}", URL_SAFE_NO_PAD.encode(&id.as_bytes()[..12]));
        let voce = registro(dati)?.join(&nome);
        let riserva = File::create_new(&voce)?;
        riserva.try_lock()?;
        let mut cartella = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            cartella.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = match cartella.prefix(&nome).rand_bytes(0).tempdir_in(base) {
            Ok(dir) => dir,
            Err(e) => {
                fs::remove_file(&voce)?;
                return Err(e);
            }
        };
        Ok(Self { dir: Some(dir), voce, riserva })
    }

    pub fn path(&self) -> &Path {
        self.dir.as_ref().expect("temporanea ancora aperta").path()
    }

    /// La destinazione la sceglie il custode prima dell'avvio della PTY. Non
    /// leggere istruzioni di copia dalla temporanea, accessibile alla sessione.
    pub fn registra_codex(&self, destinazione: &Path, riprendi: Option<&str>) -> io::Result<()> {
        if self.riserva.metadata()?.len() != 0 || !destinazione.ends_with("sessions") || !cartella(destinazione)? {
            return Err(io::Error::other("destinazione delle trascrizioni Codex non valida"));
        }
        let mut registro = Trascrizioni { destinazione: destinazione.to_owned(), ripresa: None };
        if let Some(id) = riprendi {
            if !uuid::Uuid::try_parse(id).is_ok_and(|uuid| uuid.to_string() == id) {
                return Err(io::Error::other("UUID di Codex non valido"));
            }
            let file = crate::trascrizione::file_codex(destinazione, id)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "trascrizione di Codex assente"))?;
            let relativa = file.strip_prefix(destinazione).map_err(io::Error::other)?;
            let privata = self.path().join("codex").join("sessions");
            if !rollout(relativa) || !cartella(&privata)? {
                return Err(io::Error::other("percorso della trascrizione di Codex non valido"));
            }
            let mut originale = apri_senza_collegamenti(&file)?;
            copia_nuova(&mut originale, &privata, relativa)?;
            registro.ripresa = Some(relativa.to_owned());
        }
        (&self.riserva).write_all(&serde_json::to_vec(&registro)?)?;
        self.riserva.sync_data()
    }
}

impl Drop for Temporanea {
    fn drop(&mut self) {
        // Anche per gli errori d'avvio prima che esista il filo della PTY.
        let Some(dir) = self.dir.take() else { return };
        let esito = match salva_codex(dir.path(), &self.riserva) {
            Ok(()) => dir.close().and_then(|_| fs::remove_file(&self.voce)),
            Err(e) => {
                let _ = dir.keep();
                Err(e)
            }
        };
        if let Err(e) = esito {
            // Un altro thread può aver fatto fork prima della chiusura. Finché
            // il figlio non esegue exec, il solo drop non libera il blocco.
            if let Err(errore) = self.riserva.unlock() {
                protocollo::guaio!("rilascio della temporanea {}: {errore}", self.voce.display());
            }
            protocollo::guaio!("pulizia della temporanea {} rimandata al riavvio: {e}", self.voce.display());
        }
    }
}

fn cartella(p: &Path) -> io::Result<bool> {
    match p.symlink_metadata() {
        Ok(m) => Ok(m.is_dir() && p.canonicalize()? == p),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(crate) fn rollout(relativa: &Path) -> bool {
    static NOME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^rollout-([0-9]{4})-([0-9]{2})-([0-9]{2})T(?:[01][0-9]|2[0-3])-[0-5][0-9]-[0-5][0-9]-([a-f0-9-]{36})\.jsonl$").unwrap()
    });
    let Some(nome) = relativa.file_name().and_then(|n| n.to_str()) else { return false };
    let Some(c) = NOME.captures(nome) else { return false };
    let anno = c[1].parse::<u32>().unwrap();
    let bisestile = anno.is_multiple_of(4) && (!anno.is_multiple_of(100) || anno.is_multiple_of(400));
    let giorni = match &c[2] {
        "02" => if bisestile { 29 } else { 28 },
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => return false,
    };
    anno > 0 && (1..=giorni).contains(&c[3].parse::<u32>().unwrap())
        && relativa == Path::new(&c[1]).join(&c[2]).join(&c[3]).join(nome)
        && uuid::Uuid::try_parse(&c[4]).is_ok_and(|id| id.to_string() == c[4])
}

/// Solo per i percorsi relativi già verificati da rollout.
fn copia_nuova(file: &mut File, radice: &Path, relativa: &Path) -> io::Result<()> {
    let mut dir = radice.to_owned();
    for parte in relativa.parent().unwrap() {
        dir.push(parte);
        if let Err(e) = fs::create_dir(&dir) && e.kind() != io::ErrorKind::AlreadyExists {
            return Err(e);
        }
        if !cartella(&dir)? {
            return Err(io::Error::other("cartella delle trascrizioni Codex sostituita"));
        }
    }
    let mut copia = tempfile::NamedTempFile::new_in(&dir)?;
    io::copy(file, &mut copia)?;
    copia.as_file().sync_all()?;
    copia.persist_noclobber(radice.join(relativa)).map_err(|e| e.error)?;
    Ok(())
}

fn aggiorna(privata: &Path, destinazione: &Path, mut originale: File) -> io::Result<()> {
    originale.try_lock()?;
    let esito = pubblica_ripresa(privata, destinazione, &mut originale);
    // Anche dopo un conflitto, libera subito il blocco: un figlio fra fork ed
    // exec può tenere aperto l'originale e impedire il prossimo recupero.
    esito.and(originale.unlock())
}

/// Confronta l'intero originale con gli stessi byte che saranno pubblicati.
/// Della copia privata si accettano solo aggiunte in coda.
fn pubblica_ripresa(privata: &Path, destinazione: &Path, originale: &mut File) -> io::Result<()> {
    let prima = originale.metadata()?;
    let mut copia = tempfile::NamedTempFile::new_in(destinazione.parent().unwrap())?;
    let lunghezza = io::copy(&mut apri_senza_collegamenti(privata)?, &mut copia)?;
    copia.rewind()?;
    let conflitto = || io::Error::other(format!("trascrizione Codex in conflitto con {}", destinazione.display()));
    if lunghezza < prima.len() {
        return Err(conflitto());
    }
    let (mut a, mut b) = ([0; 8192], [0; 8192]);
    loop {
        let n = originale.read(&mut a)?;
        if n == 0 {
            break;
        }
        copia.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Err(conflitto());
        }
    }
    let ora = destinazione.symlink_metadata()?;
    if prima.len() != ora.len() || prima.modified()? != ora.modified()? {
        return Err(conflitto());
    }
    if lunghezza == prima.len() {
        return Ok(());
    }
    copia.as_file().set_permissions(prima.permissions())?;
    copia.as_file().sync_all()?;
    #[cfg(unix)]
    copia.persist(destinazione).map_err(|e| e.error)?;
    #[cfg(windows)]
    sistema::file::sostituisci_con_permessi(destinazione, &copia.into_temp_path())?;
    Ok(())
}

/// Visita solo AAAA/MM/GG. Le altre cartelle e i file del profilo privato
/// (compresi auth.json e config.toml) non si trasferiscono mai.
fn pubblica(radice: &Path, data: &Path, registro: &Trascrizioni) -> io::Result<()> {
    let livello = data.components().count();
    for voce in fs::read_dir(radice.join(data))? {
        let voce = voce?;
        let nome = voce.file_name();
        let Some(nome) = nome.to_str() else { continue };
        if livello < 3 {
            let cifre = if livello == 0 { 4 } else { 2 };
            if nome.len() == cifre && nome.bytes().all(|n| n.is_ascii_digit()) && cartella(&voce.path())? {
                pubblica(radice, &data.join(nome), registro)?;
            }
            continue;
        }
        let relativa = data.join(nome);
        if registro.ripresa.as_deref() == Some(&relativa) || !rollout(&relativa) || !voce.file_type()?.is_file() {
            continue;
        }
        let mut file = match apri_senza_collegamenti(&voce.path()) {
            Ok(file) => file,
            // Un collegamento fisico non è una trascrizione della sessione.
            Err(e) if matches!(e.kind(), io::ErrorKind::Other | io::ErrorKind::InvalidData) && e.raw_os_error().is_none() => continue,
            Err(e) => return Err(e),
        };
        // Anche dopo un arresto fra la pubblicazione e la pulizia.
        if file.metadata()?.len() > 0 && let Err(e) = copia_nuova(&mut file, &registro.destinazione, &relativa)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
    }
    Ok(())
}

fn salva_codex(tmp: &Path, mut riserva: &File) -> io::Result<()> {
    if riserva.metadata()?.len() == 0 {
        return Ok(());
    }
    riserva.rewind()?;
    let registro: Trascrizioni = serde_json::from_reader(riserva)?;
    if !registro.destinazione.ends_with("sessions") || !cartella(&registro.destinazione)? {
        return Err(io::Error::other("destinazione delle trascrizioni Codex sostituita"));
    }
    let radice = tmp.join("codex").join("sessions");
    if let Some(relativa) = &registro.ripresa {
        if !rollout(relativa) {
            return Err(io::Error::other("ripresa di Codex non valida"));
        }
        let destinazione = registro.destinazione.join(relativa);
        let originale = apri_senza_collegamenti(&destinazione)?;
        aggiorna(&radice.join(relativa), &destinazione, originale)?;
    }
    if cartella(&radice)? {
        pubblica(&radice, Path::new(""), &registro)?;
    }
    Ok(())
}

fn recupera(base: &Path, voce: &Path) -> io::Result<()> {
    let Some(nome) = voce.file_name().and_then(|n| n.to_str()) else { return Ok(()) };
    let Some(id) = nome.strip_prefix("regia-") else { return Ok(()) };
    // Recupera anche le temporanee delle versioni che usavano l'UUID per esteso.
    if !(id.len() == 16 && URL_SAFE_NO_PAD.decode(id).is_ok()) && uuid::Uuid::try_parse(id).is_err() {
        return Ok(());
    }
    let riserva = apri_senza_collegamenti(voce)?;
    match riserva.try_lock() {
        Ok(()) => (),
        Err(TryLockError::WouldBlock) => return Ok(()),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    let tmp = base.join(nome);
    if tmp.try_exists()? {
        if !tmp.symlink_metadata()?.is_dir() || tmp.canonicalize()? != tmp {
            return Err(io::Error::other("temporanea sostituita"));
        }
        salva_codex(&tmp, &riserva)?;
        fs::remove_dir_all(tmp)?;
    }
    fs::remove_file(voce)
}

/// Solo dopo avere acquisito custode.lock e prima delle riaperture.
pub(crate) fn pulisci(dati: &Path) -> io::Result<()> {
    let base = std::env::temp_dir().canonicalize()?;
    for voce in fs::read_dir(registro(dati)?)? {
        if let Err(e) = voce.and_then(|v| recupera(&base, &v.path())) {
            protocollo::guaio!("recupero di una temporanea al riavvio: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    const TURNO: &str = "2024/02/29/rollout-2024-02-29T23-59-59-0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b.jsonl";

    fn predisponi(d: &Path) -> (Temporanea, PathBuf, PathBuf) {
        let dati = d.canonicalize().unwrap();
        let destinazione = dati.join("sessions");
        fs::create_dir(&destinazione).unwrap();
        let tmp = Temporanea::nuova(&dati, &std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let sorgente = tmp.path().join("codex/sessions").join(TURNO);
        fs::create_dir_all(sorgente.parent().unwrap()).unwrap();
        fs::write(&sorgente, "turno").unwrap();
        (tmp, sorgente, destinazione)
    }

    #[test]
    fn solo_il_profilo_registrato_pubblica_le_trascrizioni_codex() {
        for registra in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let (tmp, sorgente, destinazione) = predisponi(d.path());
            if registra {
                tmp.registra_codex(&destinazione, None).unwrap();
            }
            fs::write(tmp.path().join("codex/auth.json"), "privato").unwrap();
            fs::write(sorgente.with_file_name("config.toml"), "privato").unwrap();
            let altro = |ora| tmp.path().join("codex/sessions").join(TURNO.replace("23-59", ora));
            fs::hard_link(tmp.path().join("codex/auth.json"), altro("22-59")).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&sorgente, altro("21-59")).unwrap();
            drop(tmp);
            let file = destinazione.join(TURNO);
            if registra {
                assert_eq!(fs::read_to_string(&file).unwrap(), "turno");
                #[cfg(unix)]
                assert_eq!(sistema::file::bit(&file), 0o600);
                assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
            } else {
                assert!(!file.exists());
            }
        }
    }

    #[test]
    fn nome_e_data_della_trascrizione_devono_corrispondere() {
        assert!(rollout(Path::new(TURNO)));
        for errato in [
            TURNO.replace("2024", "2023"), TURNO.replace("/29/", "/28/"), TURNO.replace("23-59", "24-59"),
            TURNO.replace("0199", "abcd-"), TURNO.replace("rollout", "altro"), TURNO.replace(".jsonl", ".json"),
        ] {
            assert!(!rollout(Path::new(&errato)), "{errato}");
        }
    }

    #[test]
    fn al_riavvio_recupera_i_turni_codex_senza_sovrascrivere() {
        for esistente in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let (mut tmp, _, destinazione) = predisponi(d.path());
            tmp.registra_codex(&destinazione, None).unwrap();
            let file = destinazione.join(TURNO);
            if esistente {
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(&file, "prima").unwrap();
            }
            // Come dopo un arresto improvviso, restano la temporanea e la voce.
            let cartella = tmp.dir.take().unwrap().keep();
            // Un altro test può essere fra fork ed exec e tenere ancora una
            // copia del descrittore. Simula la fine di tutti i processi.
            tmp.riserva.unlock().unwrap();
            drop(tmp);
            pulisci(&d.path().canonicalize().unwrap()).unwrap();
            assert_eq!(fs::read_to_string(file).unwrap(), if esistente { "prima" } else { "turno" });
            assert!(!cartella.exists());
        }
    }

    fn riprendi(d: &Path) -> (Temporanea, PathBuf, PathBuf) {
        let (tmp, privata, destinazione) = predisponi(d);
        let file = destinazione.join(TURNO);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::rename(&privata, &file).unwrap();
        fs::write(&file, "turno\n".repeat(2048)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
        }
        assert!(tmp.registra_codex(&destinazione, Some("4a5b")).is_err());
        tmp.registra_codex(&destinazione, Some(ID)).unwrap();
        assert_eq!(fs::read(&privata).unwrap(), fs::read(&file).unwrap());
        (tmp, privata, file)
    }

    #[test]
    fn ripresa_codex_aggiunge_turni_solo_al_proprio_file() {
        let d = tempfile::tempdir().unwrap();
        let (tmp, privata, file) = riprendi(d.path());
        let nome = file.file_name().unwrap().to_str().unwrap().replace("4a5b", "4a5c");
        let altro = file.with_file_name(&nome);
        fs::write(&altro, "altrui").unwrap();
        fs::write(privata.with_file_name(&nome), "altrui\nnuovo").unwrap();
        let prima = File::open(&file).unwrap();
        let dopo = fs::read_to_string(&privata).unwrap() + "nuovo\n";
        fs::write(&privata, &dopo).unwrap();
        drop(tmp);
        assert_eq!(fs::read_to_string(&file).unwrap(), dopo);
        assert_eq!(io::read_to_string(prima).unwrap(), "turno\n".repeat(2048));
        #[cfg(unix)]
        assert_eq!(sistema::file::bit(&file), 0o640);
        assert_eq!(fs::read_to_string(altro).unwrap(), "altrui");
        assert!(!privata.exists());
    }

    #[test]
    fn ripresa_codex_conserva_entrambe_le_versioni_in_conflitto() {
        for modifica in ["troncata", "alterata", "esterna"] {
            let d = tempfile::tempdir().unwrap();
            let (tmp, privata, file) = riprendi(d.path());
            let prima = fs::read_to_string(&file).unwrap();
            match modifica {
                "troncata" => fs::write(&privata, "turno\n").unwrap(),
                "alterata" => fs::write(&privata, format!("{}modifica\n", &prima[..prima.len() - 1])).unwrap(),
                _ => fs::write(&file, format!("{prima}altri turni\n")).unwrap(),
            }
            let attesa = fs::read_to_string(&file).unwrap();
            drop(tmp);
            assert_eq!(fs::read_to_string(&file).unwrap(), attesa);
            assert!(privata.exists());
            // Risolto il conflitto si può completare il recupero al riavvio.
            let dopo = attesa + "ancora\n";
            fs::write(&privata, &dopo).unwrap();
            pulisci(&d.path().canonicalize().unwrap()).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), dopo);
            assert!(!privata.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn ripresa_codex_libera_la_trascrizione_anche_se_un_figlio_ne_eredita_il_descrittore() {
        let d = tempfile::tempdir().unwrap();
        let (tmp, privata, file) = riprendi(d.path());
        let originale = apri_senza_collegamenti(&file).unwrap();
        // Come un figlio fra fork ed exec, conserva il descrittore fino al secondo tentativo.
        let _copia = originale.try_clone().unwrap();
        fs::write(&privata, "troncata").unwrap();
        assert!(aggiorna(&privata, &file, originale).is_err());

        let dopo = fs::read_to_string(&file).unwrap() + "ancora\n";
        fs::write(&privata, &dopo).unwrap();
        drop(tmp);
        assert!(!privata.exists());
        assert_eq!(fs::read_to_string(&file).unwrap(), dopo);
    }

    #[cfg(unix)]
    #[test]
    fn un_collegamento_in_destinazione_rimanda_la_pubblicazione() {
        let d = tempfile::tempdir().unwrap();
        let (tmp, sorgente, destinazione) = predisponi(d.path());
        tmp.registra_codex(&destinazione, None).unwrap();
        let altra = tempfile::tempdir().unwrap();
        let link = destinazione.join("2024");
        std::os::unix::fs::symlink(altra.path(), &link).unwrap();
        drop(tmp);
        assert!(sorgente.exists() && !altra.path().join("02").exists());
        fs::remove_file(link).unwrap();
        pulisci(&d.path().canonicalize().unwrap()).unwrap();
        assert!(!sorgente.exists());
        assert_eq!(fs::read_to_string(destinazione.join(TURNO)).unwrap(), "turno");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn la_temporanea_lascia_spazio_al_socket_di_claude() {
        let d = tempfile::tempdir().unwrap();
        let dati = d.path().canonicalize().unwrap();
        // Lunghezza della cartella fisica /private/var/folders/xx/…/T su macOS.
        let base = Path::new("/private/var/folders/xx/012345678901234567890123456789/T");
        let tmp = Temporanea::nuova(&dati, &dati).unwrap();
        let socket = base.join(tmp.path().file_name().unwrap()).join("t/cc-socks/99999.sock");
        assert!(socket.as_os_str().len() < 104, "{}", socket.display());
    }

    #[cfg(unix)]
    #[test]
    fn arresto_attende_la_pulizia_anche_per_la_pty_non_ancora_pubblicata() {
        let d = tempfile::tempdir().unwrap();
        let cu = crate::server::custode_di_prova(d.path());
        let progetto = tempfile::tempdir().unwrap();
        let s = cu.st.apri_con(1, progetto.path(), "uuid", false, crate::sessione::Ruolo::SolaLettura).unwrap();
        crate::server::blocca(&cu.st.nascenti).push(s.clone());
        let registro = d.path().join("temporanee");
        let voce = fs::read_dir(registro).unwrap().next().unwrap().unwrap();
        let tmp = std::env::temp_dir().join(voce.file_name());
        assert_eq!(sistema::file::bit(&tmp), 0o700);
        cu.ferma();
        if !s.uscita() {
            s.chiudi();
            panic!("la PTY nascente è rimasta aperta");
        }
        assert!(!tmp.exists() && !voce.path().exists());
    }

    #[cfg(unix)]
    #[test]
    fn se_la_cancellazione_fallisce_si_ritenta_al_riavvio() {
        let d = tempfile::tempdir().unwrap();
        let dati = d.path().canonicalize().unwrap();
        let temporanea = Temporanea::nuova(&dati, &std::env::temp_dir()).unwrap();
        let tmp = temporanea.path().to_path_buf();
        // Come un figlio di un altro thread tra fork ed exec, conserva una
        // copia del descrittore anche dopo la chiusura della temporanea.
        let _copia = temporanea.riserva.try_clone().unwrap();
        let spostata = tmp.with_extension("spostata");
        // Un file al posto della directory fa fallire la cancellazione anche come root.
        fs::rename(&tmp, &spostata).unwrap();
        fs::write(&tmp, "occupata").unwrap();
        drop(temporanea);
        fs::remove_file(&tmp).unwrap();
        fs::rename(&spostata, &tmp).unwrap();
        crate::server::custode_di_prova(&dati).ferma();
        let residua = tmp.exists();
        if residua {
            fs::remove_dir(&tmp).unwrap();
        }
        assert!(!residua);
    }

    #[test]
    fn al_riavvio_recupera_solo_le_temporanee_abbandonate_del_custode() {
        let dati = tempfile::tempdir().unwrap();
        let altri = tempfile::tempdir().unwrap();
        let prepara = |dati: &Path| {
            let registro = dati.join("temporanee");
            fs::create_dir_all(&registro).unwrap();
            let nome = format!("regia-{}", uuid::Uuid::new_v4());
            let voce = registro.join(&nome);
            File::create_new(&voce).unwrap();
            let tmp = tempfile::Builder::new().prefix(&nome).rand_bytes(0).tempdir().unwrap();
            fs::write(tmp.path().join("appunti"), "privati").unwrap();
            (tmp, voce)
        };
        let (residuo, voce) = prepara(dati.path());
        let (attiva, riservata) = prepara(dati.path());
        let (altra, estranea) = prepara(altri.path());
        let lock = File::open(&riservata).unwrap();
        lock.try_lock().unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(altra.path(), residuo.path().join("collegamento")).unwrap();
        let dati = dati.path().canonicalize().unwrap();
        pulisci(&dati).unwrap();
        assert!(!residuo.path().exists() && !voce.exists());
        assert!(attiva.path().join("appunti").is_file() && riservata.is_file());
        assert!(altra.path().join("appunti").is_file() && estranea.is_file());
        drop(lock);
        pulisci(&dati).unwrap();
        assert!(!attiva.path().exists() && !riservata.exists());
    }
}
