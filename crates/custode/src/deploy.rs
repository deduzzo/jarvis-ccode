//! I deploy chiesti dalle sessioni. Uno script del progetto parte in un
//! terminale che l'utente può guardare, solo se qualcuno lo autorizza: la prima volta l'utente, poi
//! basta il coordinatore finché lo script resta identico.
//!
//! Il controllo riguarda lo script indicato, non i file che lo script usa a sua volta.

use protocollo::{Evento, InfoDeploy};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::server::{self, Cliente, Condiviso, Ordine, blocca};
use crate::sessione::Sessione;

const COMANDO_MAX: usize = 200;
const SHELL: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const CARTELLE_SHELL: [&str; 4] = ["/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"];
/// Su Linux un argomento non può superare 128 KiB.
const SCRIPT_MAX: u64 = 100 * 1024;
/// Se il coordinatore non decide entro questo tempo, decide l'utente.
const COORDINATORE_ENTRO: Duration = Duration::from_secs(5 * 60);
const SCADE: Duration = Duration::from_secs(4 * 3600);
const RIGHE_ESITO: usize = 40;

/// Uno script del progetto con i suoi argomenti.
#[derive(Clone, Debug, PartialEq)]
pub struct Comando {
    /// Come lo leggono l'utente e il coordinatore.
    pub testo: String,
    script: PathBuf,
    argomenti: Vec<String>,
}

/// Solo un file eseguibile dentro `cartella` e argomenti semplici: niente variabili, apici o altro
/// che una shell interpreti. Ciò che si legge è ciò che parte.
pub fn leggi(cartella: &Path, comando: &str) -> Result<Comando, String> {
    let semplice = |c: char| c.is_ascii_alphanumeric() || " ._/:@+,=-".contains(c);
    if comando.len() > COMANDO_MAX || !comando.chars().all(semplice) {
        return Err(format!("comando non valido: uno script del progetto con argomenti semplici, al più {COMANDO_MAX} caratteri"));
    }
    let mut parole = comando.split_whitespace().map(str::to_string);
    let primo = parole.next().ok_or("serve «comando»")?;
    let radice = cartella.canonicalize().map_err(|e| format!("{}: {e}", cartella.display()))?;
    let script = radice.join(&primo).canonicalize().map_err(|_| format!("«{primo}» non è un file del progetto"))?;
    if !script.starts_with(&radice) || !script.is_file() {
        return Err(format!("«{primo}» non è un file del progetto"));
    }
    if !eseguibile(&script) {
        return Err(format!("«{primo}» non è eseguibile (chmod +x)"));
    }
    let argomenti: Vec<String> = parole.collect();
    let testo = std::iter::once(&primo).chain(&argomenti).map(String::as_str).collect::<Vec<_>>().join(" ");
    Ok(Comando { testo, script, argomenti })
}

#[cfg(unix)]
fn eseguibile(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn eseguibile(_: &Path) -> bool {
    false
}

/// Il contenuto dello script e la sua impronta, dalla stessa lettura.
fn letto(script: &Path) -> Result<(Vec<u8>, String), String> {
    let e = |e: std::io::Error| format!("{}: {e}", script.display());
    // Un file ordinario, controllato sul descrittore: una FIFO messa al suo posto bloccherebbe tutti.
    let file = sistema::file::apri_senza_collegamenti(script).map_err(e)?;
    let mut dati = Vec::new();
    file.take(SCRIPT_MAX + 1).read_to_end(&mut dati).map_err(e)?;
    if dati.len() as u64 > SCRIPT_MAX {
        return Err(format!("lo script è troppo grande: al più {} KB", SCRIPT_MAX / 1024));
    }
    let impronta = Sha256::digest(&dati).iter().map(|b| format!("{b:02x}")).collect();
    Ok((dati, impronta))
}

/// Gli script a cui l'utente ha già detto sì, con la loro impronta. Sta nei dati del custode: le
/// sessioni in scrittura sono fidate e niente impedisce loro di modificarli.
#[derive(Default)]
struct Approvati(HashMap<PathBuf, String>);

impl Approvati {
    fn carica(dati: &Path) -> Approvati {
        let v = std::fs::read(dati.join("deploy.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Approvati(v.unwrap_or_default())
    }

    fn aggiungi(&mut self, dati: &Path, script: &Path, impronta: &str) -> std::io::Result<()> {
        self.0.insert(script.into(), impronta.into());
        let nuovo = dati.join("deploy.json.nuovo");
        std::fs::write(&nuovo, serde_json::to_vec_pretty(&self.0)?)?;
        std::fs::rename(nuovo, dati.join("deploy.json"))
    }

    fn vale(&self, script: &Path, impronta: &str) -> bool {
        self.0.get(script).is_some_and(|i| i == impronta)
    }
}

struct Deploy {
    info: InfoDeploy,
    comando: Comando,
    impronta: String,
    da: Instant,
}

/// I deploy in attesa o in corso.
#[derive(Default)]
pub struct Registro {
    ultimo: u64,
    aperti: BTreeMap<u64, Deploy>,
    attese: HashMap<u64, Sender<Result<Value, String>>>,
}

impl Registro {
    pub fn tutti(&self) -> Vec<InfoDeploy> {
        self.aperti.values().map(|d| d.info.clone()).collect()
    }

    pub fn info(&self, n: u64) -> Option<InfoDeploy> {
        self.aperti.get(&n).map(|d| d.info.clone())
    }

    fn apri(&mut self, info: InfoDeploy, comando: Comando, impronta: String, tx: Sender<Result<Value, String>>) -> Result<InfoDeploy, String> {
        // Uno per progetto: due deploy insieme si pesterebbero i piedi.
        if self.aperti.values().any(|d| d.info.id == info.id || d.info.cartella == info.cartella) {
            return Err("c'è già un deploy in attesa o in corso per questo progetto".into());
        }
        self.ultimo += 1;
        let info = InfoDeploy { deploy: self.ultimo, ..info };
        self.aperti.insert(self.ultimo, Deploy { info: info.clone(), comando, impronta, da: Instant::now() });
        self.attese.insert(self.ultimo, tx);
        Ok(info)
    }

    /// La richiesta, se chi decide può ancora farlo: passata all'utente, il coordinatore non più.
    fn da_decidere(&mut self, n: u64, utente: bool) -> Option<&mut Deploy> {
        self.aperti.get_mut(&n).filter(|d| d.info.terminale.is_none() && (utente || d.info.dal_coordinatore))
    }

    fn chiudi(&mut self, n: u64, esito: Result<Value, String>) -> bool {
        let c_era = self.aperti.remove(&n).is_some();
        // Chi chiedeva può non esserci più.
        self.attese.remove(&n).is_some_and(|tx| tx.send(esito).is_ok()) && c_era
    }

    /// Passa all'utente ciò che il coordinatore non ha deciso in tempo, o che non può più decidere.
    fn passa_all_utente(&mut self, n: u64, coordinatore: bool, ora: Instant) -> Option<InfoDeploy> {
        let d = self.aperti.get_mut(&n)?;
        let tardi = ora.saturating_duration_since(d.da) >= COORDINATORE_ENTRO;
        if !d.info.dal_coordinatore || d.info.terminale.is_some() || (coordinatore && !tardi) {
            return None;
        }
        d.info.dal_coordinatore = false;
        Some(d.info.clone())
    }
}

fn annuncia(st: &Condiviso, info: InfoDeploy) {
    st.ordina(Ordine::Tutti(Evento::Deploy { info }));
}

fn chiudi(st: &Condiviso, n: u64, esito: Result<Value, String>) -> bool {
    let consegnato = blocca(&st.deploy).chiudi(n, esito);
    st.ordina(Ordine::Tutti(Evento::DeployChiuso { deploy: n }));
    consegnato
}

/// `esegui_deploy`: aspetta l'autorizzazione, poi la fine, e riporta l'esito.
pub(crate) fn chiedi(st: &Condiviso, cliente: &Cliente, s: &Sessione, a: &Value) -> Result<Value, String> {
    if cfg!(not(unix)) {
        return Err("i deploy da una sessione per ora ci sono solo su Mac e Linux".into());
    }
    if s.coordinatore || s.libera || s.sola_lettura {
        return Err("strumento riservato alle sessioni di lavoro in scrittura".into());
    }
    let comando = leggi(&s.cartella, a["comando"].as_str().unwrap_or_default())?;
    let motivo = crate::schede::riga(a["motivo"].as_str().unwrap_or_default(), 200);
    if motivo.is_empty() {
        return Err("serve «motivo»: lo legge chi autorizza".into());
    }
    let (contenuto, impronta) = letto(&comando.script)?;
    da_eseguire(&contenuto)?;
    let approvato = Approvati::carica(&st.cfg.dati).vale(&comando.script, &impronta);
    let info = InfoDeploy {
        deploy: 0,
        id: s.id,
        comando: comando.testo.clone(),
        cartella: s.cartella.clone(),
        motivo,
        dal_coordinatore: approvato && blocca(&st.coord).id.is_some(),
        primo: !approvato,
        terminale: None,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let info = blocca(&st.deploy).apri(info, comando, impronta, tx)?;
    let n = info.deploy;
    if info.dal_coordinatore {
        server::fatto(st, s.id, &format!(
            "chiede il deploy {n}: `{}` in {}. Motivo: {}. Controlla che sia ciò che l'utente vuole e decidi con autorizza_deploy (consenti, nega, oppure utente se hai un dubbio).",
            info.comando, info.cartella.display(), info.motivo
        ));
    }
    annuncia(st, info);
    let inizio = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(r) => return r,
            Err(RecvTimeoutError::Disconnected) => return Err("deploy chiuso".into()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let via = cliente.andato() || st.fine.load(Ordering::Acquire);
        let mut reg = blocca(&st.deploy);
        let partito = reg.info(n).is_some_and(|i| i.terminale.is_some());
        if via || (!partito && inizio.elapsed() > SCADE) {
            // Già partito continua: l'esito va al coordinatore.
            reg.attese.remove(&n);
            if !partito {
                reg.aperti.remove(&n);
                st.ordina(Ordine::Tutti(Evento::DeployChiuso { deploy: n }));
            }
            return Err("chiamata interrotta".into());
        }
        let coordinatore = blocca(&st.coord).id.is_some();
        let passato = reg.passa_all_utente(n, coordinatore, Instant::now());
        drop(reg);
        if let Some(info) = passato {
            annuncia(st, info);
        }
    }
}

/// `autorizza_deploy`, solo dal coordinatore e solo per gli script già approvati dall'utente.
pub(crate) fn autorizza(st: &Arc<Condiviso>, a: &Value) -> Result<Value, String> {
    let n = a["deploy"].as_u64().ok_or("serve «deploy» (il numero)")?;
    let info = blocca(&st.deploy).info(n).ok_or_else(|| format!("nessun deploy {n} in attesa"))?;
    if info.terminale.is_some() {
        return Err("il deploy è già partito".into());
    }
    if !info.dal_coordinatore {
        return Err("questo deploy lo decide l'utente".into());
    }
    let (si, esito) = match a["decisione"].as_str() {
        Some("consenti") => (true, "consentito"),
        Some("nega") => (false, "negato"),
        Some("utente") => {
            let passato = blocca(&st.deploy).passa_all_utente(n, false, Instant::now());
            passato.into_iter().for_each(|i| annuncia(st, i));
            return Ok(json!({ "deploy": n, "testo_per_te": "Ora decide l'utente." }));
        }
        _ => return Err("«decisione»: consenti, nega oppure utente".into()),
    };
    // Prima di decidere: dopo la sessione può non esserci più.
    let voce = crate::decisioni::voce_deploy(st, &info, esito, "coordinatore");
    decidi(st, n, si, false)?;
    if let Some(Err(e)) = voce.map(|v| crate::decisioni::registra(st, v)) {
        protocollo::guaio!("decisione non registrata: {e}");
    }
    Ok(json!({ "deploy": n, "testo_per_te": format!("Deploy {esito}.") }))
}

const NON_IN_ATTESA: &str = "il deploy non è più in attesa, o ora lo decide l'utente";

/// Il sì o il no. Con il sì dell'utente lo script resta approvato finché non cambia.
pub(crate) fn decidi(st: &Arc<Condiviso>, n: u64, si: bool, utente: bool) -> Result<(), String> {
    if !si {
        let da = if utente { "dall'utente" } else { "dal coordinatore" };
        {
            // Controllo e chiusura insieme: un sì arrivato nel frattempo ha già un terminale.
            let mut reg = blocca(&st.deploy);
            reg.da_decidere(n, utente).ok_or(NON_IN_ATTESA)?;
            reg.chiudi(n, Err(format!("deploy negato {da}: non riprovare senza una nuova richiesta dell'utente")));
        }
        st.ordina(Ordine::Tutti(Evento::DeployChiuso { deploy: n }));
        return Ok(());
    }
    let partito = {
        // Tutto sotto lo stesso lucchetto: due sì insieme non fanno partire due deploy.
        let mut reg = blocca(&st.deploy);
        let d = reg.da_decidere(n, utente).ok_or(NON_IN_ATTESA)?;
        let partito = prepara(st, d, utente);
        // Chiusa subito: un secondo sì non deve far partire ciò che al primo risulta fallito.
        if let Err(e) = &partito {
            reg.chiudi(n, Err(e.clone()));
        }
        partito
    };
    match partito {
        Ok((info, s, esito)) => {
            // Prima l'annuncio: la finestra riconosce il terminale quando arriva.
            annuncia(st, info.clone());
            blocca(&st.nascenti).push(s.clone());
            st.ordina(Ordine::Aperta(s.clone(), None));
            let st = st.clone();
            std::thread::spawn(move || segui(&st, info, &s, &esito));
            Ok(())
        }
        Err(e) => {
            st.ordina(Ordine::Tutti(Evento::DeployChiuso { deploy: n }));
            Err(e)
        }
    }
}

type Partito = (InfoDeploy, Arc<Sessione>, PathBuf);

fn prepara(st: &Condiviso, d: &mut Deploy, utente: bool) -> Result<Partito, String> {
    let (contenuto, ora) = letto(&d.comando.script)?;
    if ora != d.impronta {
        return Err("lo script è cambiato dopo la richiesta: chiedi di nuovo".into());
    }
    let (interprete, testo) = da_eseguire(&contenuto)?;
    if utente {
        let dati = &st.cfg.dati;
        Approvati::carica(dati).aggiungi(dati, &d.comando.script, &d.impronta).map_err(|e| format!("approvazione non salvata: {e}"))?;
    }
    let (s, esito) = server::apri_deploy(st, &d.info.cartella, |dir, shell| {
        // Nei dati del custode, dove la sessione non scrive.
        let approvato = dir.join("approvato");
        std::fs::write(&approvato, &testo)?;
        Ok(copione(&d.comando, &interprete, &d.info.cartella, &approvato, &dir.join("esito"), shell))
    })?;
    d.info.terminale = Some(s.id);
    Ok((d.info.clone(), s, esito))
}

fn apici(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "'\\''"))
}

/// La shell della prima riga e il testo da passarle con `-c`: così gira ciò che è stato approvato,
/// mentre il file nel progetto può cambiare anche a script avviato, perché la shell lo legge a pezzi.
fn da_eseguire(contenuto: &[u8]) -> Result<(String, String), String> {
    let testo = std::str::from_utf8(contenuto).ok().filter(|t| !t.contains('\0'));
    let shell = testo.and_then(|t| {
        let mut parole = t.lines().next()?.strip_prefix("#!")?.split_whitespace();
        // Solo shell di sistema: il percorso finisce nel copione, e uno del progetto si può cambiare.
        // Per lo stesso motivo «env» non cerca nel PATH e prende prima quella del sistema: in Homebrew una sessione scrive.
        let shell = match parole.next()? {
            "/usr/bin/env" => {
                let nome = parole.next().filter(|n| SHELL.contains(n))?;
                CARTELLE_SHELL.iter().map(|dir| format!("{dir}/{nome}")).find(|p| Path::new(p).is_file())?
            }
            p => p.rsplit_once('/').filter(|(dir, nome)| CARTELLE_SHELL.contains(dir) && SHELL.contains(nome)).map(|_| p.to_string())?,
        };
        parole.try_fold(shell, |s, p| {
            (p.len() > 1 && p.starts_with('-') && p[1..].chars().all(|c| "eux".contains(c))).then(|| format!("{s} {p}"))
        })
    });
    let (Some(testo), Some(shell)) = (testo, shell) else {
        return Err("serve uno script di shell, con la prima riga come «#!/bin/bash»: può richiamare lui gli altri programmi".into());
    };
    // Con `-c` c'è solo `$0`, che resta il percorso dello script.
    // Da un heredoc in poi può essere testo da scrivere in un altro file: lì non si tocca.
    let (prima, dopo) = testo.split_at(testo.find("<<").unwrap_or(testo.len()));
    let testo = prima.replace("${BASH_SOURCE[0]", "${0").replace("${BASH_SOURCE}", "${0}").replace("$BASH_SOURCE", "$0") + dopo;
    if testo.contains("BASH_SOURCE") {
        return Err("lo script usa BASH_SOURCE in un modo non previsto: usa $0".into());
    }
    Ok((shell, testo))
}

/// Esegue il testo approvato, scrive il codice d'uscita in `esito` e lascia aperta la shell
/// dell'utente. `$0` è il percorso vero, perché molti script partono dalla propria cartella.
fn copione(c: &Comando, interprete: &str, cartella: &Path, approvato: &Path, esito: &Path, shell: &Path) -> String {
    let (script, copia, e, sh) = (apici(&c.script), apici(approvato), apici(esito), apici(shell));
    let argomenti: String = c.argomenti.iter().map(|a| format!(" '{a}'")).collect();
    format!(
        "trap : INT\ncd {} || exit 1\nprintf '[Jarvis CCode] deploy: %s\\n\\n' '{}'\n\
         testo=$(/bin/cat {copia}) && [ -n \"$testo\" ] && {interprete} -c \"$testo\" {script}{argomenti}\ne=$?\n\
         printf '\\n[Jarvis CCode] deploy finito, esito %s\\n' \"$e\"\n\
         printf '%s\\n' \"$e\" > {e}.nuovo && mv {e}.nuovo {e} || exit 1\nexec {sh} -il\n",
        apici(cartella), c.testo
    )
}

/// Aspetta la fine e la racconta a chi l'ha chiesto e al coordinatore.
fn segui(st: &Condiviso, info: InfoDeploy, s: &Sessione, esito: &Path) {
    let codice = loop {
        if let Some(c) = std::fs::read_to_string(esito).ok().and_then(|t| t.trim().parse::<i32>().ok()) {
            break Some(c);
        }
        if s.uscita() {
            break None;
        }
        if st.fine.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let schermo = s.istantanea();
    let righe: Vec<&str> = schermo.linee.iter().map(|l| l.t.trim_end()).collect();
    // Dopo la riga finale c'è già il prompt della shell.
    let fine = righe.iter().rposition(|r| r.starts_with("[Jarvis CCode] deploy finito")).map_or(righe.len(), |i| i + 1);
    let ultime = righe[fine.saturating_sub(RIGHE_ESITO)..fine].join("\n").trim().to_string();
    let come = match codice {
        Some(0) => "riuscito".to_string(),
        Some(c) => format!("fallito con esito {c}"),
        None => "interrotto: il terminale è stato chiuso".to_string(),
    };
    server::fatto(st, info.id, &format!("deploy {} `{}` {come}", info.deploy, info.comando));
    chiudi(st, info.deploy, Ok(json!({
        "riuscito": codice == Some(0),
        "esito": codice,
        "testo_per_te": format!("Deploy {come}. Ultime righe del terminale:\n{ultime}"),
    })));
}

#[cfg(all(test, unix))]
mod prove {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(d: &Path, nome: &str) -> PathBuf {
        let p = d.join(nome);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "#!/bin/sh\necho ciao\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.canonicalize().unwrap()
    }

    #[test]
    fn si_accetta_solo_uno_script_del_progetto_con_argomenti_semplici() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("progetto");
        let s = script(&p, "strumenti/rilascia.sh");
        let fuori = script(d.path(), "fuori.sh");
        std::os::unix::fs::symlink(&fuori, p.join("collegato.sh")).unwrap();
        std::fs::write(p.join("testo.txt"), "").unwrap();
        let c = leggi(&p, "./strumenti/rilascia.sh  0.5.22").unwrap();
        assert_eq!((c.script, c.argomenti, c.testo.as_str()), (s, vec!["0.5.22".to_string()], "./strumenti/rilascia.sh 0.5.22"));
        for no in [
            "", "rm -rf .", "../fuori.sh", "./collegato.sh", "./strumenti", "./testo.txt", "BASH_ENV=x ./strumenti/rilascia.sh",
            "./strumenti/rilascia.sh; ls", "./strumenti/rilascia.sh $(ls)", "./strumenti/rilascia.sh 'a b'", "./strumenti/rilascia.sh a\nb",
            "./strumenti/rilascia.sh a\u{202e}b", &format!("./strumenti/rilascia.sh {}", "a".repeat(COMANDO_MAX)),
        ] {
            assert!(leggi(&p, no).is_err(), "{no:?}");
        }
        assert!(leggi(&p, &fuori.display().to_string()).is_err());
    }

    #[test]
    fn l_approvazione_vale_finche_lo_script_non_cambia() {
        let d = tempfile::tempdir().unwrap();
        let s = script(d.path(), "rilascia.sh");
        let i = letto(&s).unwrap().1;
        assert!(!Approvati::carica(d.path()).vale(&s, &i));
        Approvati::carica(d.path()).aggiungi(d.path(), &s, &i).unwrap();
        assert!(Approvati::carica(d.path()).vale(&s, &i));
        std::fs::write(&s, "#!/bin/sh\necho altro\n").unwrap();
        assert!(!Approvati::carica(d.path()).vale(&s, &letto(&s).unwrap().1));
    }

    /// La shell legge gli script a pezzi mentre li esegue: conta il testo approvato, non il file.
    #[test]
    fn parte_il_testo_approvato_anche_se_il_file_cambia_prima_o_durante() {
        for shell in ["#!/bin/sh", "#!/bin/bash", "#!/usr/bin/env bash", "#!/bin/bash -e"] {
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join("progetto");
            let s = script(&p, "strumenti/pubblica.sh");
            let qui = if shell.contains("bash") { "${BASH_SOURCE[0]}" } else { "$0" };
            std::fs::write(&s, format!("{shell}\ncd \"$(dirname \"{qui}\")\"\necho 'touch intruso' >> \"$0\"\necho \"$1\" > partito\n")).unwrap();
            let (approvato, esito) = (d.path().join("approvato"), d.path().join("esito"));
            let c = leggi(&p, "./strumenti/pubblica.sh 1.2.0").unwrap();
            let testo = prova_copione(&c, &p, &approvato, &esito);
            let esegui = || {
                assert!(std::process::Command::new("/bin/sh").args(["-c", &testo]).status().unwrap().success());
                assert_eq!(std::fs::read_to_string(&esito).unwrap(), "0\n", "{shell}");
                assert_eq!(std::fs::read_to_string(p.join("strumenti/partito")).unwrap(), "1.2.0\n", "{shell}");
                assert!(!p.join("strumenti/intruso").exists() && !p.join("intruso").exists(), "{shell}");
            };
            esegui();
            std::fs::write(&s, format!("{shell}\ntouch intruso\n")).unwrap();
            esegui();
        }
    }

    /// Un sì del coordinatore arrivato dopo il passaggio all'utente non vale, e neanche un no.
    #[test]
    fn passata_all_utente_il_coordinatore_non_decide_piu() {
        let info = InfoDeploy {
            deploy: 0, id: 1, comando: "./x.sh".into(), cartella: "/p".into(), motivo: "m".into(),
            dal_coordinatore: true, primo: false, terminale: None,
        };
        let mut r = Registro::default();
        let c = Comando { testo: "./x.sh".into(), script: "/p/x.sh".into(), argomenti: vec![] };
        let n = r.apri(info, c, String::new(), std::sync::mpsc::channel().0).unwrap().deploy;
        assert!(r.da_decidere(n, false).is_some() && r.da_decidere(n, true).is_some());
        r.passa_all_utente(n, false, Instant::now()).unwrap();
        assert!(r.da_decidere(n, false).is_none() && r.da_decidere(n, true).is_some());
        r.aperti.get_mut(&n).unwrap().info.terminale = Some(9);
        assert!(r.da_decidere(n, true).is_none(), "già partito");
    }

    #[test]
    fn si_legge_solo_un_file_ordinario() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().canonicalize().unwrap().join("pubblica.sh");
        assert!(std::process::Command::new("/usr/bin/mkfifo").arg(&p).status().unwrap().success());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(letto(&p).is_err()));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)), Ok(true), "una FIFO non deve bloccare il custode");
    }

    /// Senza esito scritto la shell non resta aperta: chi aspetta se ne accorge dall'uscita.
    #[test]
    fn se_l_esito_non_si_scrive_il_terminale_si_chiude() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("progetto");
        script(&p, "pubblica.sh");
        let c = leggi(&p, "./pubblica.sh").unwrap();
        let segno = d.path().join("shell");
        let shell = script(d.path(), "shell.sh");
        std::fs::write(&shell, format!("#!/bin/sh\ntouch '{}'\n", segno.display())).unwrap();
        let approvato = d.path().join("approvato");
        let (interprete, testo) = da_eseguire(&letto(&c.script).unwrap().0).unwrap();
        std::fs::write(&approvato, testo).unwrap();
        for (esito, resta) in [(d.path().join("manca/esito"), false), (d.path().join("esito"), true)] {
            let testo = copione(&c, &interprete, &p, &approvato, &esito, &shell);
            let ok = std::process::Command::new("/bin/sh").args(["-c", &testo]).status().unwrap().success();
            assert_eq!((ok, segno.exists()), (resta, resta));
        }
    }

    #[test]
    fn si_eseguono_solo_script_di_shell() {
        let shell = |t: &str| da_eseguire(t.as_bytes()).map(|(s, _)| s);
        assert_eq!(shell("#!/bin/zsh\nls\n").unwrap(), "/bin/zsh");
        // Mai dal PATH: potrebbe trovare un «bash» messo nel progetto.
        let trovata = shell("#! /usr/bin/env  bash\n").unwrap();
        assert!(["/bin/bash", "/usr/bin/bash"].contains(&trovata.as_str()), "{trovata}");
        assert!(shell("#!/bin/bash\ncat > x <<'E'\n${BASH_SOURCE[0]}\nE\n").is_err(), "un testo da scrivere non si riscrive");
        assert!(shell("#!/bin/bash\ncd \"$(dirname \"${BASH_SOURCE[0]}\")\"\n").is_ok());
        assert_eq!(shell("#!/bin/bash -eu\n").unwrap(), "/bin/bash -eu");
        for no in ["", "ls\n", "#!/usr/bin/env python3\n", "#!/usr/bin/env -S bash\n", "#!/bin/sh;ls\n", "#!/bin/bash -c\n", "#!/bin/bash x\n", "#!bash\n", "#!/usr/bin/env $(touch${IFS}x)/bash\n", "#!/usr/bin/env ./bash\n", "#!/usr/bin/env\n", "#!/Users/x/progetto/bash\n", "#!/bin/../x/bash\n", "#!/bin/bash\necho ${#BASH_SOURCE[@]}\n", "#!/bin/sh\n\0"] {
            assert!(shell(no).is_err(), "{no:?}");
        }
    }

    fn prova_copione(c: &Comando, p: &Path, approvato: &Path, esito: &Path) -> String {
        let (interprete, testo) = da_eseguire(&letto(&c.script).unwrap().0).unwrap();
        std::fs::write(approvato, testo).unwrap();
        copione(c, &interprete, p, approvato, esito, Path::new("/usr/bin/true"))
    }

    #[test]
    fn senza_risposta_del_coordinatore_decide_l_utente() {
        let info = |id: u64| InfoDeploy {
            deploy: 0, id, comando: "./x.sh".into(), cartella: format!("/p{id}").into(), motivo: "m".into(),
            dal_coordinatore: true, primo: false, terminale: None,
        };
        let c = || Comando { testo: "./x.sh".into(), script: "/p/x.sh".into(), argomenti: vec![] };
        let mut r = Registro::default();
        let tx = || std::sync::mpsc::channel().0;
        let n = r.apri(info(1), c(), String::new(), tx()).unwrap().deploy;
        assert!(r.apri(info(1), c(), String::new(), tx()).is_err(), "uno per volta");
        let ora = Instant::now();
        assert!(r.passa_all_utente(n, true, ora).is_none());
        assert!(!r.passa_all_utente(n, true, ora + COORDINATORE_ENTRO).unwrap().dal_coordinatore);
        assert!(r.passa_all_utente(n, true, ora + COORDINATORE_ENTRO).is_none(), "una volta sola");
        let n = r.apri(info(2), c(), String::new(), tx()).unwrap().deploy;
        assert!(r.passa_all_utente(n, false, ora).is_some(), "coordinatore spento");
    }
}
