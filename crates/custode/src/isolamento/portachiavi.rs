//! Il custode rinnova il login del profilo standard. La sessione riceve
//! solo l'accesso, mai il refresh o le altre sezioni della voce.
mod oauth;
#[cfg(test)]
mod server_prova;
#[cfg(test)]
mod tests;

use crate::decisioni::adesso;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SERVIZIO: &str = "Claude Code-credentials";
const LIMITE: u64 = 64 * 1024;
const ANTICIPO: u64 = 5 * 60;
type Esito<T> = Result<T, &'static str>;

pub(super) struct Accesso {
    pub(super) file: PathBuf,
    fine: mpsc::Sender<()>,
    filo: Option<JoinHandle<()>>,
}

struct Login {
    gruppo: Arc<Gruppo>,
    originale: Value,
    file: PathBuf,
}

// Le PTY aperte con la stessa voce condividono solo i rinnovi verificati
// dal custode. Nessuna credenziale resta nel registro a sessioni chiuse.
struct Gruppo {
    security: PathBuf,
    utente: String,
    stato: Mutex<Stato>,
}

struct Stato {
    voce: Value,
    incerto: bool,
}

fn leggi(security: &Path, utente: &str) -> Option<Value> {
    let o = Command::new(security)
        .env_clear()
        .args(["find-generic-password", "-a", utente, "-s", SERVIZIO, "-w"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !o.status.success() || o.stdout.len() as u64 > LIMITE {
        return None;
    }
    serde_json::from_slice(&o.stdout).ok()
}

fn copia(voce: &Value) -> Vec<u8> {
    let oauth = &voce["claudeAiOauth"];
    let mut dati = json!({});
    for nome in ["accessToken", "expiresAt", "scopes", "subscriptionType", "rateLimitTier"] {
        if let Some(valore) = oauth.get(nome) {
            dati[nome] = valore.clone();
        }
    }
    json!({"claudeAiOauth": dati}).to_string().into_bytes()
}

fn pubblica(file: &Path, voce: &Value) -> io::Result<()> {
    let mut f = std::fs::File::options().write(true).create_new(true).mode(0o600).open(file)?;
    f.write_all(&copia(voce))
}

impl Accesso {
    pub(super) fn prepara(privata: &Path, security: &Path) -> io::Result<Option<Self>> {
        let Some(login) = Login::apri(privata, security)? else { return Ok(None) };
        let servizio = oauth::Servizio {
            #[cfg(test)]
            base: String::new(), // nessun indirizzo reale nelle prove
        };
        login.avvia(servizio).map(Some)
    }
}

impl Drop for Accesso {
    fn drop(&mut self) {
        let _ = self.fine.send(());
        if let Some(filo) = self.filo.take()
            && filo.join().is_err()
        {
            protocollo::diario::scrivi("WARN", "Rinnovo di Claude interrotto");
        }
    }
}

impl Login {
    fn apri(privata: &Path, security: &Path) -> io::Result<Option<Self>> {
        // L'account viene dal sistema, mai dal progetto o dall'ambiente della PTY.
        let id = Command::new("/usr/bin/id").env_clear().arg("-un").output()?;
        let utente = String::from_utf8_lossy(&id.stdout).trim().to_owned();
        if !id.status.success()
            || utente.is_empty()
            || !utente.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Ok(None);
        }
        static GRUPPI: Mutex<Vec<Weak<Gruppo>>> = Mutex::new(Vec::new());
        let mut gruppi = GRUPPI.lock().map_err(|_| io::Error::other("registro dei rinnovi interrotto"))?;
        gruppi.retain(|g| g.strong_count() > 0);
        let attivo =
            gruppi.iter().rev().filter_map(Weak::upgrade).find(|g| g.security == security && g.utente == utente);
        let stato = attivo
            .as_ref()
            .map(|g| g.stato.lock())
            .transpose()
            .map_err(|_| io::Error::other("rinnovo precedente interrotto"))?;
        let Some(originale) = leggi(security, &utente) else { return Ok(None) };
        let oauth = &originale["claudeAiOauth"];
        if !oauth["accessToken"].as_str().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())) {
            return Ok(None);
        }
        let gruppo = if let Some(g) = &attivo
            && stato.is_some_and(|s| s.voce == originale)
        {
            g.clone()
        } else {
            // Un login esterno avvia un gruppo distinto, anche se il
            // portachiavi ha ancora lo stesso nome di servizio.
            let g = Arc::new(Gruppo {
                security: security.into(),
                utente,
                stato: Mutex::new(Stato { voce: originale.clone(), incerto: false }),
            });
            gruppi.push(Arc::downgrade(&g));
            g
        };
        drop(gruppi);
        let file = privata.join(".credentials.json");
        pubblica(&file, &originale)?;
        Ok(Some(Self { gruppo, originale, file }))
    }

    fn avvia(mut self, servizio: oauth::Servizio) -> io::Result<Accesso> {
        let file = self.file.clone();
        let (fine, stop) = mpsc::channel();
        let filo = thread::Builder::new().name("rinnovo-claude".into()).spawn(move || {
            if let Err(motivo) = self.sorveglia(&servizio, &stop) {
                protocollo::diario::scrivi("WARN", &format!("Rinnovo di Claude sospeso: {motivo}"));
            }
        })?;
        Ok(Accesso { file, fine, filo: Some(filo) })
    }

    fn sorveglia(&mut self, servizio: &oauth::Servizio, stop: &mpsc::Receiver<()>) -> Esito<()> {
        loop {
            let scadenza = self.originale["claudeAiOauth"]["expiresAt"].as_u64().ok_or("scadenza assente")?;
            let restano = (scadenza / 1000).saturating_sub(adesso());
            if restano > oauth::DURATA_MAX {
                return Err("scadenza originale fuori dai limiti");
            }
            // Ricalcola dopo il risveglio del Mac. La chiusura della PTY
            // interrompe l'attesa, senza avviare un rinnovo alla chiusura.
            let attesa = restano.saturating_sub(ANTICIPO).min(60);
            if stop.recv_timeout(Duration::from_secs(attesa)) != Err(mpsc::RecvTimeoutError::Timeout) {
                return Ok(());
            }
            if attesa == 0 {
                self.rinnova(servizio, stop)?;
            }
        }
    }

    fn rinnova(&mut self, servizio: &oauth::Servizio, stop: &mpsc::Receiver<()>) -> Esito<()> {
        let g = &self.gruppo;
        let mut stato = g.stato.lock().map_err(|_| "rinnovo precedente interrotto")?;
        if stato.incerto {
            return Err("esito del rinnovo precedente incerto");
        }
        let controlla = |voce: &Value| {
            if stop.try_recv() != Err(mpsc::TryRecvError::Empty) {
                return Err("sessione terminata");
            }
            self.invariato(voce)
        };
        controlla(&stato.voce)?;
        if stato.voce == self.originale {
            // Prima di consumare il refresh escludi le voci già troppo grandi.
            g.riga(&self.originale).map_err(|_| "voce troppo lunga per il portachiavi")?;
            let nuova = servizio.rinnova(&self.originale, || {
                controlla(&self.originale)?;
                // Da qui il fornitore potrebbe aver già ruotato il token.
                // Nemmeno una seconda PTY deve ritentare in caso di errore.
                stato.incerto = true;
                Ok(())
            })?;
            // A POST avvenuto completa la verifica anche se la PTY è uscita.
            self.invariato(&self.originale)?;
            g.salva(&nuova).map_err(|_| "salvataggio nel portachiavi non confermato")?;
            stato.voce = nuova;
            stato.incerto = false;
        }
        let nuova = stato.voce.clone();
        drop(stato);
        let temporaneo = self.file.with_extension("json.nuovo");
        pubblica(&temporaneo, &nuova)
            .and_then(|_| std::fs::rename(temporaneo, &self.file))
            .map_err(|_| "copia della sessione non aggiornata")?;
        self.originale = nuova;
        Ok(())
    }

    fn invariato(&self, attesa: &Value) -> Esito<()> {
        // La copia serve soltanto a rilevare manomissioni. Non interpretarla.
        let mut dati = Vec::new();
        sistema::file::apri_senza_collegamenti(&self.file)
            .and_then(|f| f.take(LIMITE + 1).read_to_end(&mut dati))
            .map_err(|_| "copia della sessione illeggibile")?;
        if dati != copia(&self.originale) {
            return Err("copia della sessione modificata");
        }
        if leggi(&self.gruppo.security, &self.gruppo.utente).as_ref() != Some(attesa) {
            return Err("voce del portachiavi cambiata o illeggibile");
        }
        Ok(())
    }
}

impl Gruppo {
    fn riga(&self, nuova: &Value) -> io::Result<String> {
        // Niente segreti negli argomenti o nell'ambiente. -X accetta solo
        // esadecimale, così neanche virgolette o a capo diventano comandi.
        use std::fmt::Write as _;
        let mut riga = format!("add-generic-password -U -a \"{}\" -s \"{SERVIZIO}\" -X ", self.utente);
        for b in nuova.to_string().bytes() {
            write!(riga, "{b:02x}").unwrap();
        }
        riga.push('\n');
        // security -i spezza le righe lunghe. Non rischiare di troncare la voce.
        if riga.len() >= 4096 {
            return Err(io::Error::other("voce troppo lunga per security -i"));
        }
        Ok(riga)
    }

    fn salva(&self, nuova: &Value) -> io::Result<()> {
        let riga = self.riga(nuova)?;
        let mut figlio = Command::new(&self.security)
            .env_clear()
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let scrittura = figlio.stdin.take().unwrap().write_all(riga.as_bytes());
        let esito = figlio.wait()?;
        scrittura?;
        if !esito.success() || leggi(&self.security, &self.utente).as_ref() != Some(nuova) {
            return Err(io::Error::other("rinnovo non salvato"));
        }
        Ok(())
    }
}
