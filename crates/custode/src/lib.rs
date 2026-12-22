//! Il custode di Jarvis CCode: possiede le sessioni e i loro terminali, riceve gli hook,
//! parla con finestre e comandi su un socket locale privato.

pub mod hook;
mod ambiente;
mod isolamento;
#[cfg(target_os = "macos")]
pub mod open;
mod temporanee;
pub mod locale;
pub mod profili;
pub mod server;
mod server_sviluppo;
pub mod aperture;
pub mod appesi;
pub mod allarmi;
pub mod avvisi;
pub mod comandi;
pub mod coordinatore;
mod decisioni;
pub mod deploy;
pub mod discussioni;
pub mod mcp;
pub mod misure;
pub mod mockup;
pub mod pila;
pub mod progetti;
pub mod pulizia;
pub mod richieste;
pub mod risorse;
pub mod schede;
pub mod sessione;
pub mod stato_file;
pub mod strumenti;
pub mod revisioni;
pub mod telefono;
pub mod trascrizione;
mod conversazione;
mod pagine;
pub use telefono::AvvioPonte;

use std::fs::{File, TryLockError};
use std::io;
use sistema::ipc::Ascolto;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use server::{Condiviso, Porta, blocca};

/// Che cosa gira in una sessione.
#[derive(Clone, Debug)]
pub enum Comando {
    /// `claude --session-id <uuid> --settings <file>` (o `--resume <uuid>`), da una shell di login.
    Claude,
    /// Comando di shell senza argomenti, per le prove.
    Shell(String),
    /// Programma avviato con gli stessi argomenti di `claude`, per le prove.
    Programma(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Cartella dei dati: socket, lock, stato, impostazioni delle sessioni.
    pub dati: PathBuf,
    pub comando: Comando,
    /// Percorso del comando `regia`, chiamato dagli hook.
    pub regia: PathBuf,
    /// Dove Claude Code salva le conversazioni (`~/.claude/projects`).
    pub conversazioni: PathBuf,
    /// Il comando `docker`, se c'è: serve a sapere quali sessioni hanno container attivi.
    pub docker: Option<PathBuf>,
    /// Il comando `rec` di SoX, se c'è: senza, la dettatura di Claude Code non funziona.
    pub rec: Option<PathBuf>,
    /// Homebrew, se c'è: con lui Jarvis CCode può installare SoX quando manca.
    pub brew: Option<PathBuf>,
    /// La dettatura ha bisogno di SoX? Su macOS no: Claude Code registra con un modulo nativo
    /// (SoX e arecord sono il ripiego su Linux).
    pub sox_necessario: bool,
    /// Codex e GLM, per le revisioni chieste dal coordinatore.
    pub revisori: revisioni::Revisori,
    pub tempi: Tempi,
    /// Cartelle dei progetti finché la finestra non dice altro.
    pub radici: Vec<PathBuf>,
    /// La shell dei terminali liberi.
    pub libera: Libera,
    /// Il ponte del telefono, acceso quando l'utente attiva il telefono.
    pub ponte: AvvioPonte,
}

/// La shell dei terminali liberi e dove sono i file di zsh dell'utente.
#[derive(Clone, Debug)]
pub struct Libera {
    pub shell: PathBuf,
    /// Cartella dei file di zsh dell'utente (`$ZDOTDIR` o la casa); `None`: nessun comando pronto con zsh.
    pub zdotdir: Option<PathBuf>,
}

impl Default for Libera {
    fn default() -> Self {
        let shell = std::env::var_os("SHELL").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| {
            // Senza $SHELL: la shell di sistema (zsh su macOS, bash su Linux).
            if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/bash" }.into()
        });
        let zdotdir = std::env::var_os("ZDOTDIR").map(PathBuf::from).or_else(std::env::home_dir);
        Libera { shell, zdotdir }
    }
}

/// `~/dev`, se c'è.
pub fn radici_predefinite() -> Vec<PathBuf> {
    let casa = sistema::cartelle::casa();
    let dev = casa.join("dev");
    if dev.is_dir() { vec![dev] } else { vec![] }
}

/// Gli stati precedenti al salvataggio delle radici non contengono ancora
/// la scelta della finestra. Leggi solo quel campo, nel profilo del custode.
fn radici_iniziali(cfg: &Config, salvato: &stato_file::StatoFile) -> Vec<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Scelta {
        cartelle: Vec<String>,
    }
    if let Some(radici) = &salvato.radici {
        return radici.clone();
    }
    if let Ok(file) = File::open(cfg.dati.join("impostazioni.json"))
        && let Ok(scelta) = serde_json::from_reader::<_, Scelta>(file)
    {
        let mut radici = sistema::cartelle::radici_progetti(&scelta.cartelle, &sistema::cartelle::casa());
        radici.truncate(16);
        return radici;
    }
    cfg.radici.clone()
}

/// Ogni 60 secondi rilegge i progetti, ogni giorno pulisce le foto e il registro.
fn indicizza(st: Arc<Condiviso>) {
    let mut ultima_pulizia = std::time::SystemTime::now();
    while !st.fine.load(Ordering::Acquire) {
        let ora = std::time::SystemTime::now();
        if ora.duration_since(ultima_pulizia).is_ok_and(|d| d.as_secs() >= 86_400) {
            mockup::pulisci_foto(&st.cfg.dati, ora);
            if let Err(e) = server::blocca(&st.decisioni).pota(decisioni::adesso()) {
                protocollo::guaio!("pulizia del registro delle decisioni: {e}");
            }
            ultima_pulizia = ora;
        }
        // Si aggiorna una copia: chi cerca intanto trova l'indice di prima, mai uno vuoto.
        // Se le cartelle cambiano durante la lettura, si rilegge subito con quelle nuove.
        loop {
            let radici = st.radici.lock().unwrap().clone();
            let mut nuovo = st.indice.lock().unwrap().clone();
            nuovo.aggiorna(&radici);
            *st.indice.lock().unwrap() = nuovo;
            if *st.radici.lock().unwrap() == radici {
                break;
            }
        }
        dormi(&st, std::time::Duration::from_secs(60));
    }
}

/// Tempi del coordinatore degli appesi.
#[derive(Clone, Copy, Debug)]
pub struct Tempi {
    /// Da quanto un processo dev'essere orfano.
    pub processo: std::time::Duration,
    /// Da quanto un sottoagente dev'essere aperto mentre la sessione aspetta un prompt.
    pub agente: std::time::Duration,
    /// Dopo quanto si verifica una richiesta.
    pub verifica: std::time::Duration,
    /// Ogni quanto si cercano gli appesi.
    pub giro: std::time::Duration,
    /// Inattività prima che una sessione ferma vada nella pila.
    pub pila: std::time::Duration,
    /// Tempo nella pila prima dello standby (chiusura vera, ripresa con `--resume`).
    pub standby: std::time::Duration,
    /// Distanza minima fra due avvisi al coordinatore.
    pub avvisi: std::time::Duration,
    /// Tempo senza progressi, mentre lavora, dopo cui una sessione è bloccata.
    pub bloccata: std::time::Duration,
}

impl Default for Tempi {
    fn default() -> Self {
        Tempi {
            processo: appesi::ATTESA_PROCESSO,
            agente: appesi::ATTESA_AGENTE,
            verifica: coordinatore::VERIFICA,
            giro: std::time::Duration::from_secs(5),
            pila: pila::ATTESA,
            standby: pila::STANDBY,
            avvisi: avvisi::INTERVALLO,
            bloccata: allarmi::BLOCCATA_DOPO,
        }
    }
}

/// Consegna al coordinatore, se è libero: prima la voce all'avvio (una volta), poi gli avvisi.
fn avvisa_il_coordinatore(st: &Arc<server::Condiviso>, ora: std::time::Instant, intervallo: std::time::Duration) {
    let (modo, voce, id) = {
        let c = st.coord.lock().unwrap();
        (c.modo, c.voce && !c.voce_avviata, c.id)
    };
    let Some(s) = id.and_then(|id| st.sessioni().into_iter().find(|s| s.id == id)) else { return };
    if blocca(&st.interrotte).contains(&s.id) || st.consegna_coord.load(Ordering::Acquire) || !server::libera_per_prompt(st, &s) {
        return;
    }
    let testo = if voce {
        st.coord.lock().unwrap().voce_avviata = true;
        match modo {
            protocollo::ModoCoordinatore::Codex => "/realtime".to_string(),
            _ => "/voice call".to_string(),
        }
    } else {
        match st.avvisi.lock().unwrap().pronto(ora, true, intervallo) {
            Some(m) => m,
            None => return,
        }
    };
    st.consegna_coord.store(true, Ordering::Release);
    let (st, s) = (st.clone(), s.clone());
    thread::spawn(move || {
        let scritto = s.consegna(&testo, || server::libera_per_prompt(&st, &s), std::time::Duration::from_millis(400));
        // Non scritto: l'avviso torna in coda (la voce no, si riprova da sola al prossimo giro).
        if !scritto {
            if voce {
                st.coord.lock().unwrap().voce_avviata = false;
            } else {
                st.avvisi.lock().unwrap().rimetti(testo.clone());
            }
        }
        // Il coordinatore Codex non ha hook di invio. Il turno finisce con `notify`.
        if scritto && modo == protocollo::ModoCoordinatore::Codex {
            s.stato.lock().unwrap().applica(&serde_json::json!({ "hook_event_name": "UserPromptSubmit" }));
        }
        st.consegna_coord.store(false, Ordering::Release);
    });
}

fn avvisa_versione_claude(st: &Condiviso) {
    use sistema::programmi::{CLAUDE_CODE_PROVATA, avviso_versione_claude, versione_claude};
    let Some(installata) = versione_claude() else { return };
    match avviso_versione_claude(&installata, CLAUDE_CODE_PROVATA) {
        Some(m) => {
            protocollo::guaio!("{m}");
            st.avvisi.lock().unwrap().aggiungi(m);
        }
        None => protocollo::traccia!("Claude Code {installata}: la versione provata"),
    }
}

/// Il primo `docker` eseguibile nel PATH o nei posti soliti di Docker Desktop e Homebrew.
/// `rec` di SoX: nel PATH o nelle cartelle di Homebrew (le app avviate dal Finder hanno un PATH corto).
pub fn rec_predefinito() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from))
        .map(|d| d.join("rec"))
        .find(|p| p.is_file())
}

pub const SOX_NECESSARIO: bool = !cfg!(target_os = "macos");

pub fn brew_predefinito() -> Option<PathBuf> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"].map(PathBuf::from).into_iter().find(|p| p.is_file())
}

pub fn docker_predefinito() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/usr/local/bin", "/opt/homebrew/bin", "/Applications/Docker.app/Contents/Resources/bin"].map(PathBuf::from))
        .map(|d| d.join(if cfg!(windows) { "docker.exe" } else { "docker" }))
        .find(|p| sistema::file::e_eseguibile(p))
}

/// Ogni secondo misura le sessioni e manda al regista ciò che è cambiato in modo visibile.
fn misura(st: Arc<Condiviso>, docker: Arc<Mutex<std::collections::HashSet<String>>>) {
    let mut cronometro = misure::Cronometro::default();
    let mut inviate: std::collections::HashMap<u64, misure::Valori> = Default::default();
    let tempi = st.cfg.tempi;
    let mut cercatori: std::collections::HashMap<u64, appesi::Cercatore> = Default::default();
    let mut coord = coordinatore::Coordinatore::con(tempi.verifica);
    let mut ultimo_giro = std::time::Instant::now();
    let mut risorse_inviate: Option<risorse::Risorse> = None;
    let mut ultime_risorse = std::time::Instant::now() - RISORSE_OGNI;
    // Consegne in corso, fuori da questo filo: le misure non aspettano i 400 ms.
    let (fatte_tx, fatte) = std::sync::mpsc::channel::<(u64, Option<std::time::Instant>)>();
    let mut in_consegna: std::collections::HashSet<u64> = Default::default();
    while !st.fine.load(Ordering::Acquire) {
        if st.ibernando() {
            // Nessuna consegna automatica o passaggio in standby durante l'arresto.
            dormi(&st, std::time::Duration::from_millis(100));
            continue;
        }
        while let Ok((id, inviata)) = fatte.try_recv() {
            in_consegna.remove(&id);
            if let Some(t) = inviata {
                coord.chiesto(id, t);
            }
        }
        let ora = std::time::Instant::now();
        let sessioni = st.sessioni();
        let giro = ora.duration_since(ultimo_giro) >= tempi.giro;
        if giro {
            ultimo_giro = ora;
            if st.schede_da_salvare.swap(false, Ordering::AcqRel) {
                st.salva();
            }
        }
        let mut sessioni_byte = 0u64;
        for s in sessioni.iter().filter(|s| !s.uscita()) {
            // I terminali liberi non vanno in pila né in standby e non hanno compiti.
            let giro = giro && !s.libera && !s.coordinatore;
            let albero = misure::albero(s.pid as i32);
            let mut vai_in_standby = false;
            if giro && s.attiva_da_sola()
                && let Some(c) = st.pila.lock().unwrap().attivita(s.id, ora)
            {
                st.ordina(server::Ordine::Pila(s.id, c));
            }
            if giro && !in_consegna.contains(&s.id) {
                let (consegna, senza_appesi) = cerca_appesi(&st, s, &albero, ora, &mut cercatori, &mut coord);
                {
                    let mut appesi = st.con_appesi.lock().unwrap();
                    if senza_appesi {
                        appesi.remove(&s.id);
                    } else {
                        appesi.insert(s.id);
                    }
                }
                let ferma_senza_compiti = server::ferma_senza_compiti(&st, s);
                let attesa = std::time::Duration::from_secs(st.attesa_pila_s.load(Ordering::Acquire));
                let standby = std::time::Duration::from_secs(st.standby_s.load(Ordering::Acquire));
                let mut pila = st.pila.lock().unwrap();
                if let Some(c) = pila.passo(s.id, ora, ferma_senza_compiti, attesa) {
                    st.ordina(server::Ordine::Pila(s.id, c));
                }
                vai_in_standby = ferma_senza_compiti && pila.da_standby(s.id, ora, attesa, standby) && !server::in_standby(&st, s.id);
                if let Some(testo) = consegna && !blocca(&st.interrotte).contains(&s.id) {
                    in_consegna.insert(s.id);
                    let (st, s, tx) = (st.clone(), s.clone(), fatte_tx.clone());
                    thread::spawn(move || {
                        let ancora = || {
                            st.coordinatore.load(Ordering::Acquire)
                                && !st.ibernando()
                                && !s.occupata()
                                && !s.uscita()
                                && s.stato.lock().unwrap().sintesi() == protocollo::Sintesi::AspettaPrompt
                        };
                        let scritto = s.consegna(&testo, ancora, std::time::Duration::from_millis(400));
                        let _ = tx.send((s.id, scritto.then(std::time::Instant::now)));
                    });
                }
            }
            let (cpu_ns, byte) = misure::campione(&albero);
            sessioni_byte += byte;
            let valori = misure::Valori {
                agenti: s.stato.lock().unwrap().agenti() as u32,
                cpu: cronometro.cpu(s.id, ora, cpu_ns),
                memoria_mb: (byte / (1 << 20)) as u32,
                docker: docker.lock().unwrap().contains(&format!("regia-{}", s.id)),
            };
            if giro {
                let lavora = s.stato.lock().unwrap().sintesi() == protocollo::Sintesi::InProduzione;
                let soglie = allarmi::Soglie {
                    contesto_pct: st.contesto_alto_pct.load(Ordering::Acquire),
                    bloccata: std::time::Duration::from_millis(st.bloccata_ms.load(Ordering::Acquire)),
                };
                let (mostrato, fatti) = st.allarmi.lock().unwrap().passo(s.id, ora, lavora, soglie, s.locale.is_none());
                if let Some((contesto_pct, bloccata_min)) = mostrato {
                    st.ordina(server::Ordine::Attenzione(s.id, protocollo::Evento::Attenzione { id: s.id, contesto_pct, bloccata_min }));
                }
                for f in fatti {
                    server::fatto(&st, s.id, &f);
                }
            }
            if vai_in_standby {
                server::metti_in_standby(&st, s, valori.memoria_mb);
            }
            if misure::da_mandare(inviate.get(&s.id), &valori) {
                inviate.insert(s.id, valori);
                st.ordina(server::Ordine::Misure(s.id, valori));
            }
        }
        if giro {
            server::promemoria_sicurezza(&st, ora);
            avvisa_il_coordinatore(&st, ora, tempi.avvisi);
            server::consegna_domande(&st);
            decisioni::consegna_revisioni(&st);
        }
        if ora.duration_since(ultime_risorse) >= RISORSE_OGNI {
            ultime_risorse = ora;
            let progetti = docker.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let r = misura_risorse(&st, &sessioni, sessioni_byte, &progetti);
            if risorse::da_mandare(risorse_inviate.as_ref(), &r) {
                st.ordina(server::Ordine::Risorse(protocollo::Evento::Risorse {
                    memoria_gb: r.memoria_gb,
                    libera_pct: r.libera_pct,
                    sessioni_mb: r.sessioni_mb,
                    mcp_mb: r.mcp_mb,
                    fuori: r.fuori.clone(),
                    liberati_mb: r.liberati_mb,
                    residui_docker: r.residui_docker,
                }));
                risorse_inviate = Some(r);
            }
        }
        let vivi = sessioni.iter().map(|s| s.id).collect();
        cronometro.dimentica(&vivi);
        inviate.retain(|id, _| vivi.contains(id));
        cercatori.retain(|id, _| vivi.contains(id));
        st.pila.lock().unwrap().dimentica(&vivi);
        st.allarmi.lock().unwrap().dimentica(&vivi);
        {
            // Sotto il lucchetto delle aperture: una sessione appena aperta è già tra le tutte.
            let mut aperture = blocca(&st.aperture);
            let tutte = st.tutte().iter().map(|s| s.id).collect();
            aperture.dimentica(&tutte);
            drop(aperture);
            server::pulisci_domande(&st, &tutte);
            server::pulisci_richieste(&st);
        }
        coord.dimentica(&vivi);
        dormi(&st, tempi.giro.min(std::time::Duration::from_secs(1)));
    }
}

const RISORSE_OGNI: std::time::Duration = std::time::Duration::from_secs(5);

/// Memoria del Mac, delle sessioni e dei loro server MCP, sessioni fuori da Jarvis CCode.
fn misura_risorse(st: &Condiviso, sessioni: &[Arc<sessione::Sessione>], sessioni_byte: u64, docker: &std::collections::HashSet<String>) -> risorse::Risorse {
    let processi = risorse::processi();
    let mb = |pids: &[i32]| (misure::campione(pids).1 >> 20) as u32;
    let mcp_mb = sessioni
        .iter()
        .filter(|s| !s.uscita())
        .flat_map(|s| risorse::mcp_di(s.pid as i32, &processi))
        .map(|p| mb(&misure::albero(p)))
        .sum();
    let fuori = risorse::fuori_da_regia(std::process::id() as i32, &processi)
        .into_iter()
        .map(|p| (p as u32, mb(&misure::albero(p))))
        .collect();
    let (memoria_gb, libera_pct) = risorse::memoria_mac();
    // Fuori dal letterale: lì il lucchetto di `standby` resterebbe preso fino alla fine e
    // `vive_per_docker`, che lo riprende, si bloccherebbe per sempre.
    let liberati_mb = blocca(&st.standby).values().filter_map(|v| v.liberati_mb).sum();
    risorse::Risorse {
        memoria_gb,
        libera_pct,
        sessioni_mb: (sessioni_byte >> 20) as u32,
        mcp_mb,
        fuori,
        liberati_mb,
        residui_docker: if docker.is_empty() { 0 } else { risorse::residui_docker(docker, &server::vive_per_docker(st)) },
    }
}

/// Un giro del coordinatore per la sessione `s`: manda gli avvisi e dice che cosa scrivere.
fn cerca_appesi(
    st: &Condiviso,
    s: &sessione::Sessione,
    albero: &[i32],
    ora: std::time::Instant,
    cercatori: &mut std::collections::HashMap<u64, appesi::Cercatore>,
    coord: &mut coordinatore::Coordinatore,
) -> (Option<String>, bool) {
    let aspetta = |s: &sessione::Sessione| s.stato.lock().unwrap().sintesi() == protocollo::Sintesi::AspettaPrompt;
    let agenti: Vec<String> = s.stato.lock().unwrap().sottoagenti.iter().cloned().collect();
    let aspetta_prompt = aspetta(s);
    let tempi = st.cfg.tempi;
    let trovati = cercatori
        .entry(s.id)
        .or_insert_with(|| appesi::Cercatore::con(tempi.processo, tempi.agente))
        .passo(ora, albero, appesi::info_di, &agenti, aspetta_prompt);
    let contesto = coordinatore::Contesto {
        attivo: st.coordinatore.load(Ordering::Acquire),
        aspetta_prompt,
        ferma: s.occupata(),
    };
    let mut da_scrivere = None;
    for azione in coord.passo(s.id, ora, &trovati, &contesto) {
        match azione {
            coordinatore::Azione::Avvisa { processi, agenti, chiesto } => {
                let e = protocollo::Evento::Appesi { id: s.id, processi, agenti, chiesto };
                st.ordina(server::Ordine::Appesi(s.id, e));
            }
            coordinatore::Azione::Chiedi(testo) => da_scrivere = Some(testo),
        }
    }
    (da_scrivere, trovati.vuoto())
}

/// Ogni 5 secondi chiede a Docker quali progetti Compose hanno container attivi.
fn guarda_docker(st: Arc<Condiviso>, comando: PathBuf, progetti: Arc<Mutex<std::collections::HashSet<String>>>) {
    while !st.fine.load(Ordering::Acquire) {
        if let Some(p) = misure::progetti_docker(&comando, std::time::Duration::from_secs(3)) {
            *progetti.lock().unwrap() = p;
        }
        dormi(&st, std::time::Duration::from_secs(5));
    }
}

/// Dorme fino a `tempo`, ma si sveglia presto se il custode si ferma.
fn dormi(st: &Condiviso, tempo: std::time::Duration) {
    let fine = std::time::Instant::now() + tempo;
    while std::time::Instant::now() < fine && !st.fine.load(Ordering::Acquire) {
        thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// `$CLAUDE_CONFIG_DIR/projects`, altrimenti `~/.claude/projects`.
pub fn conversazioni_predefinite() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) => PathBuf::from(d).join("projects"),
        None => sistema::cartelle::casa().join(".claude").join("projects"),
    }
}

/// Claude Code ha salvato la conversazione `uuid`? Una sessione senza messaggi non viene salvata,
/// e `--resume` su di lei fallirebbe.
pub(crate) fn conversazione_salvata(radice: &std::path::Path, uuid: &str) -> io::Result<bool> {
    let nome = format!("{uuid}.jsonl");
    let voci = match std::fs::read_dir(radice) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        altre => altre?,
    };
    for voce in voci {
        let cartella = voce?.path();
        if !cartella.metadata()?.is_dir() {
            continue;
        }
        let file = cartella.join(&nome);
        match file.symlink_metadata() {
            Ok(_) if file.metadata()?.is_file() => return File::open(file).map(|_| true),
            Ok(_) => return Err(io::Error::other("la trascrizione non è un file")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

/// La cartella dei dati del sistema (su macOS `~/Library/Application Support/jarvis-ccode`).
pub fn dati_predefiniti() -> PathBuf {
    sistema::cartelle::dati(&sistema::cartelle::casa())
}

pub struct Custode {
    st: Arc<Condiviso>,
    regista: Option<JoinHandle<()>>,
    socket: [PathBuf; 2],
    /// I fili che accettano le connessioni: si svegliano solo con una connessione.
    ascolti: Vec<JoinHandle<()>>,
    fili: Vec<JoinHandle<()>>,
    #[cfg(all(unix, not(target_os = "macos")))]
    _portachiavi: Option<sistema::scrittura::Portachiavi>,
    _lock: File,
}

fn ascolta(st: Arc<Condiviso>, ascolto: Ascolto, porta: Porta) -> JoinHandle<()> {
    thread::spawn(move || {
        for flusso in ascolto.incoming() {
            if st.fine.load(Ordering::Acquire) {
                break;
            }
            if let Ok(f) = flusso {
                let s = st.clone();
                thread::spawn(move || server::servi_cliente(s, f, porta));
            }
        }
    })
}

impl Custode {
    pub fn avvia(mut cfg: Config) -> io::Result<Custode> {
        std::fs::create_dir_all(&cfg.dati)?;
        // Assoluta: le sessioni partono in altre cartelle e gli hook devono ritrovarla.
        cfg.dati = std::fs::canonicalize(&cfg.dati)?;
        // Solo la cartella dei dati di Jarvis CCode, che Jarvis CCode crea e possiede.
        sistema::file::cartella_solo_utente(&cfg.dati)?;
        let lock = File::create(cfg.dati.join("custode.lock"))?;
        // Un custode appena fermato può tenerlo ancora per un attimo: si riprova per un secondo.
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(1);
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if std::time::Instant::now() < fino => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(io::Error::new(io::ErrorKind::AddrInUse, "custode già in esecuzione"));
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
        }
        // Il registro delle ACL comprende anche le temporanee e il socket dei segnali.
        // Revocare i permessi prima che questi percorsi siano eliminati o riusati.
        #[cfg(windows)]
        if let Err(e) = sistema::gabbia::recupera_gabbie(&cfg.dati, |e| protocollo::guaio!("{e}")) {
            protocollo::guaio!("recupero delle gabbie al riavvio: {e}");
        }
        if let Err(e) = temporanee::pulisci(&cfg.dati) {
            protocollo::guaio!("pulizia delle temporanee al riavvio: {e}");
        }
        mockup::pulisci_foto(&cfg.dati, std::time::SystemTime::now());
        // Un registro illeggibile (o un collegamento al suo posto) non deve fermare il custode:
        // si mette da parte e se ne apre uno nuovo.
        let decisioni = match decisioni::Registro::apri(&cfg.dati, decisioni::adesso()) {
            Ok(r) => r,
            Err(e) => {
                protocollo::guaio!("registro delle decisioni illeggibile, messo da parte: {e}");
                let file = cfg.dati.join("decisioni.jsonl");
                let _ = std::fs::rename(&file, file.with_extension("jsonl.rotto"));
                decisioni::Registro::apri(&cfg.dati, decisioni::adesso())?
            }
        };
        let chiave_comandi = protocollo::comandi::rinnova(&cfg.dati)?;
        #[cfg(all(unix, not(target_os = "macos")))]
        let _portachiavi = sistema::scrittura::Portachiavi::avvia(&cfg.dati).unwrap_or_else(|e| {
            protocollo::diario::scrivi("WARN", &format!("Portachiavi D-Bus non disponibile nelle sessioni. Verifica xdg-dbus-proxy. {e}"));
            None
        });
        let socket = [cfg.dati.join("custode.sock"), cfg.dati.join("segnali.sock")];
        let mut ascolti = Vec::new();
        for s in &socket {
            // Con il lock in mano, un socket rimasto è di un custode morto: `ascolta` lo toglie.
            ascolti.push(sistema::ipc::ascolta(s)?);
        }
        let (tx, rx) = channel();
        let salvato = stato_file::StatoFile::carica(&cfg.dati.join("stato.json"));
        let cfg_radici = radici_iniziali(&cfg, &salvato);
        let mut discussioni = discussioni::Discussioni::default();
        discussioni.conferma_prima = salvato.conferma_domande;
        let attesa_pila = cfg.tempi.pila.as_secs().max(1);
        let tempi_standby = cfg.tempi.standby.as_secs().max(1);
        let tempi_bloccata = (cfg.tempi.bloccata.as_millis() as u64).max(1);
        let cfg_dati = cfg.dati.clone();
        let telefono = telefono::Telefono::nuovo(&cfg.dati, cfg.ponte.clone(), tx.clone());
        let st = Arc::new(Condiviso {
            chiave_comandi,
            telefono,
            sessioni: Mutex::new(Vec::new()),
            clienti: Mutex::new(Vec::new()),
            prossimo: AtomicU64::new(1),
            locali: Default::default(),
            codex: Default::default(),
            goose: Default::default(),
            memorie: Default::default(),
            ottimizzati: Default::default(),
            impostazioni_locali: Default::default(),
            carico_locale: Default::default(),
            compiti_iniziali: Default::default(),
            rec: Mutex::new(cfg.rec.clone()),
            installo_sox: AtomicBool::new(false),
            cfg,
            fine: AtomicBool::new(false),
            alla_chiusura: Default::default(),
            interrotte: Mutex::new(salvato.interrotte),
            bozze: Mutex::new(salvato.bozze),
            ordini: tx,
            pty: Default::default(),
            coordinatore: AtomicBool::new(true),
            indice: Mutex::new({
                // Il primo indice si legge prima di aprire le porte: nessuna ricerca lo trova vuoto.
                let mut i = progetti::Indice::default();
                i.aggiorna(&cfg_radici);
                i
            }),
            aperture: Mutex::new(Default::default()),
            domande: Mutex::new(Default::default()),
            prossima_domanda: AtomicU64::new(0),
            nascenti: Default::default(),
            richieste: Default::default(),
            attese: Default::default(),
            mockup: Default::default(),
            attese_mockup: Default::default(),
            // Fino al collegamento della finestra non conosciamo la scelta dell'utente.
            spegni_server_mockup: AtomicBool::new(false),
            pila: Mutex::new(Default::default()),
            con_appesi: Default::default(),
            da_riavviare: Default::default(),
            ultimo_primo_piano: Default::default(),
            attiva: AtomicU64::new(0),
            attesa_pila_s: AtomicU64::new(attesa_pila),
            standby_s: AtomicU64::new(tempi_standby),
            contesto_alto_pct: std::sync::atomic::AtomicU8::new(allarmi::CONTESTO_ALTO_PCT),
            bloccata_ms: AtomicU64::new(tempi_bloccata),
            salvataggio: Mutex::new(()),
            standby: Default::default(),
            radici: Mutex::new(cfg_radici),
            schede: Default::default(),
            schede_da_salvare: AtomicBool::new(false),
            coord: Default::default(),
            proposte: Default::default(),
            avvisi: Default::default(),
            allarmi: Default::default(),
            revisioni: Mutex::new(revisioni::Revisioni::da(&cfg_dati.join("revisioni"))),
            revisori_vivi: Default::default(),
            consensi: Mutex::new(revisioni::Consensi::carica(&cfg_dati.join("revisioni/consensi.json"))),
            ore_sicurezza: std::sync::atomic::AtomicU32::new(24),
            consegna_coord: Arc::new(AtomicBool::new(false)),
            discussioni: Mutex::new(discussioni),
            attese_domande: Default::default(),
            deploy: Default::default(),
            decisioni: Mutex::new(decisioni),
            revisioni_da_consegnare: Default::default(),
            consegne_domande: Default::default(),
            aperte_all_arresto: Default::default(),
            rinviate: Default::default(),
        });
        // Riprende le sessioni salvate, ciascuna nella sua cartella con `--resume`.
        let massimo = salvato.sessioni.iter().chain(salvato.standby.iter().map(|v| &v.sessione)).map(|s| s.id + 1).max().unwrap_or(1);
        // Le sessioni in standby restano chiuse: si riprendono quando servono.
        blocca(&st.standby).extend(salvato.standby.iter().map(|v| (v.sessione.id, v.clone())));
        st.prossimo.store(salvato.prossimo_id.max(massimo), Ordering::Release);
        // Le sessioni locali ripartono con il loro modello, anche dallo standby.
        for s in salvato.sessioni.iter().chain(salvato.standby.iter().map(|v| &v.sessione)) {
            if let Some(l) = &s.locale {
                blocca(&st.locali).insert(s.id, l.clone());
            }
            if s.codex {
                blocca(&st.codex).insert(s.id);
            }
            if let Some(g) = &s.goose {
                blocca(&st.goose).insert(s.id, (g.clone(), s.goose_impronta.clone().unwrap_or_default()));
            }
            // Senza memorie salvate (stato di una versione vecchia) il confine resta stretto:
            // solo la memoria della cartella, senza leggere il repository.
            let m = s.memorie.clone().unwrap_or_else(|| vec![hook::nome_progetto_claude(&s.cartella)]);
            blocca(&st.memorie).insert(s.id, m);
        }
        for (id, k) in &salvato.schede {
            blocca(&st.schede).metti(*id, k.clone());
        }
        for s in &salvato.sessioni {
            let voce = stato_file::InStandby { sessione: s.clone(), ..Default::default() };
            match st.riapri(s) {
                Ok(sessione) => {
                    *blocca(&sessione.ripresa) = Some(voce);
                    blocca(&st.sessioni).push(sessione);
                }
                Err(e) => {
                    // Come prima, una cartella rimossa esce dall'elenco ordinario.
                    // La sessione bloccata resta invece recuperabile anche a volume smontato.
                    if s.sola_lettura || !matches!(s.cartella.try_exists(), Ok(false)) {
                        blocca(&st.standby).insert(s.id, voce);
                    }
                    protocollo::guaio!("sessione {} non ripresa ({}): {e}", s.id, s.cartella.display());
                }
            }
        }
        // Il coordinatore riprende la conversazione se ne conosciamo l'id.
        if let Some(k) = &salvato.coordinatore {
            *blocca(&st.coord) = server::Coord {
                modo: k.modo, voce: k.voce, uuid: k.uuid.clone(), id_codex: k.id_codex.clone(), ..Default::default()
            };
            let id = (k.id > 0).then_some(k.id);
            match server::avvia_coordinatore(&st, id, (!k.uuid.is_empty()).then_some(k.uuid.as_str())) {
                Ok(s) => blocca(&st.sessioni).push(s),
                Err(e) => protocollo::guaio!("coordinatore non ripreso: {e}"),
            }
        }
        // Domande e mockup aperti al riavvio, per le sessioni riprese (i permessi no: vedi
        // `richieste::Registro::ripristina`). Nessuno li aspetta più: la risposta arriverà alla
        // sessione ripresa come prompt.
        {
            let cartelle: std::collections::HashMap<u64, PathBuf> = st.sessioni().iter().map(|s| (s.id, s.cartella.clone())).collect();
            let vive = cartelle.keys().copied().collect();
            // I registri vedono anche i numeri rinviati, per non riassegnarli nel frattempo.
            blocca(&st.richieste).ripristina(&salvato.richieste, &vive, std::time::Instant::now());
            blocca(&st.mockup).ripristina(&salvato.mockup, &cartelle);
            let standby = blocca(&st.standby);
            let mut rinviate = blocca(&st.rinviate);
            for d in salvato.richieste {
                if standby.contains_key(&d.sessione) && matches!(d.tipo, protocollo::TipoRichiesta::Domanda { .. }) {
                    rinviate.entry(d.sessione).or_default().0.push(d);
                }
            }
            for m in salvato.mockup {
                if standby.contains_key(&m.id) {
                    rinviate.entry(m.id).or_default().1.push(m);
                }
            }
        }
        st.salva();
        let s = st.clone();
        let regista = Some(thread::spawn(move || server::regista(s, rx)));
        let mut fili = Vec::new();
        let mut a = ascolti.into_iter();
        let ascolti = vec![ascolta(st.clone(), a.next().unwrap(), Porta::Comandi), ascolta(st.clone(), a.next().unwrap(), Porta::Segnali)];
        let s = st.clone();
        fili.push(thread::spawn(move || indicizza(s)));
        let progetti = Arc::new(Mutex::new(std::collections::HashSet::new()));
        let (s, p) = (st.clone(), progetti.clone());
        fili.push(thread::spawn(move || misura(s, p)));
        if let Some(comando) = st.cfg.docker.clone() {
            let s = st.clone();
            fili.push(thread::spawn(move || guarda_docker(s, comando, progetti)));
        }
        // Con Claude Code vero: se la versione installata non è quella provata, una volta sola nel
        // diario e al coordinatore (la finestra lo mostra nella fascia per conto suo).
        if matches!(st.cfg.comando, Comando::Claude) {
            let s = st.clone();
            thread::spawn(move || avvisa_versione_claude(&s));
        }
        // Il telefono, se l'utente l'aveva acceso: con le porte già aperte, il ponte le trova.
        st.telefono.riprendi();
        Ok(Custode {
            st, socket, regista, ascolti, fili, _lock: lock,
            #[cfg(all(unix, not(target_os = "macos")))]
            _portachiavi,
        })
    }

    /// Nel processo autonomo il regista termina dopo l'ibernazione richiesta
    /// dalla finestra oppure dal sistema. In entrambi i casi segue lo stesso Drop.
    pub fn attendi_arresto(mut self, mut arresto: sistema::processi::Arresto) {
        let ordini = self.st.ordini.clone();
        thread::spawn(move || {
            let segnale = arresto.aspetta();
            protocollo::nota!("arresto (segnale {segnale}): iberno le sessioni");
            let _ = ordini.send(server::Ordine::Iberna { subito: false, sistema: true });
        });
        if let Some(regista) = self.regista.take() {
            let _ = regista.join();
        }
    }

    /// Chiude le sessioni e i clienti, toglie i socket.
    pub fn ferma(self) {
        drop(self);
    }

    fn sveglia_ascolti(&self) {
        for s in &self.socket {
            let _ = sistema::ipc::collega(s);
        }
    }

    fn arresta(&mut self) {
        if self.st.fine.swap(true, Ordering::AcqRel) {
            return;
        }
        // Il ponte del telefono si spegne per primo: è un cliente come gli altri.
        self.st.telefono.ferma();
        // I revisori in corso si fermano col custode: hanno un gruppo di processi loro.
        for g in self.st.revisori_vivi.lock().unwrap().drain() {
            // Un gruppo di processi creato da `revisioni::esegui`.
            sistema::processi::segnala_gruppo(g, sistema::processi::Segnale::Uccidi);
        }
        // Richieste e mockup aperti restano nel file così come sono adesso: chiudere i clienti e
        // le sessioni li chiude, ma per il prossimo avvio sono ancora aperti.
        if !self.st.ibernando() {
            self.st.congela_aperte();
        }
        // Le schede cambiate dall'ultimo giro: prima che le sessioni si chiudano.
        if self.st.schede_da_salvare.swap(false, Ordering::AcqRel) {
            self.st.salva();
        }
        self.sveglia_ascolti();
        for c in self.st.clienti.lock().unwrap().iter() {
            c.chiudi();
        }
        if let Some(regista) = self.regista.take() {
            let _ = regista.join();
        }
        // La connessione può non riuscire, per esempio con troppi file aperti: si riprova. Se il
        // socket non c'è più nessuno potrà svegliarli, e l'arresto non deve restare appeso.
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !self.ascolti.iter().all(|h| h.is_finished()) && std::time::Instant::now() < fino {
            std::thread::sleep(std::time::Duration::from_millis(20));
            self.sveglia_ascolti();
        }
        for h in self.ascolti.drain(..) {
            if h.is_finished() {
                let _ = h.join();
            } else {
                protocollo::guaio!("arresto: un filo in ascolto non risponde, proseguo senza aspettarlo");
            }
        }
        for h in self.fili.drain(..) {
            let _ = h.join();
        }
        // Le sessioni si chiudono davvero prima di uscire: un custode che riparte subito con
        // `--resume` non deve trovare la vecchia sessione ancora viva sulla stessa conversazione.
        // Anche una PTY già nata, ma non ancora pubblicata dal regista, possiede
        // una temporanea da chiudere prima di lasciare il lock del custode.
        let sessioni = self.st.tutte();
        for s in &sessioni {
            if !s.uscita() && !s.chiusa_da_noi.load(Ordering::Acquire) {
                s.chiudi();
            }
        }
        let aspetta = |fino: std::time::Instant| {
            while std::time::Instant::now() < fino && !sessioni.iter().all(|s| s.uscita()) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        aspetta(std::time::Instant::now() + std::time::Duration::from_secs(3));
        for s in &sessioni {
            s.uccidi();
        }
        aspetta(std::time::Instant::now() + std::time::Duration::from_secs(1));
        for s in &self.socket {
            let _ = std::fs::remove_file(s);
        }
        let _ = std::fs::remove_file(self.st.cfg.dati.join(protocollo::comandi::FILE));
    }
}

impl Drop for Custode {
    fn drop(&mut self) {
        self.arresta();
    }
}
