//! L'accesso all'account da una sessione con il lucchetto chiuso. La gabbia non apre il browser e
//! dà le credenziali in sola lettura: lì `/login` non può riuscire. Si fa in un terminale
//! dell'utente, fuori dalla gabbia, con il suo profilo vero; poi le sessioni bloccate dello stesso
//! agente ripartono, con la stessa conversazione, e leggono le credenziali nuove.
//!
//! Dalla sessione arriva solo la richiesta: comando e cartella del terminale li decide il custode.

use crate::server::{self, Condiviso, Ordine, blocca};
use crate::sessione::{Pulizia, Sessione};
use protocollo::{Evento, Sintesi};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Fra un terminale di accesso e il successivo: una sessione non ne apre a raffica.
const PAUSA: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Registro {
    /// Il terminale aperto per ogni agente (`true`: Codex).
    aperti: BTreeMap<bool, u64>,
    ultimo: Option<Instant>,
    /// Le sessioni che si chiudono per ripartire con l'accesso nuovo: le loro discussioni restano.
    pub(crate) ripartono: std::collections::BTreeSet<u64>,
}

/// La sessione bloccata `s` chiede l'accesso: apre il terminale, o rimanda a quello già aperto.
pub(crate) fn chiedi(st: &Arc<Condiviso>, s: &Sessione) -> Result<(), String> {
    if cfg!(not(unix)) {
        return Err("apri un terminale ed esegui «claude auth login» o «codex login», poi riapri la sessione".into());
    }
    if s.libera || s.goose || s.locale.is_some() {
        return Err("questa sessione non usa un account di Claude o di OpenAI".into());
    }
    if !s.sola_lettura {
        return Err("in scrittura l'accesso si fa nella sessione".into());
    }
    let codex = s.codex;
    let mut reg = blocca(&st.accesso);
    if let Some(terminale) = reg.aperti.get(&codex) {
        st.ordina(Ordine::Tutti(Evento::Accesso { terminale: *terminale, da: s.id }));
        return Ok(());
    }
    if reg.ultimo.is_some_and(|t| t.elapsed() < PAUSA) {
        return Err("il terminale di accesso si è appena chiuso: riprova fra qualche secondo".into());
    }
    let casa = sistema::cartelle::casa();
    let (terminale, esito) = server::apri_deploy(st, &casa, Pulizia::Comunque, |dir, _| Ok(copione(codex, &dir.join("esito"))))?;
    reg.aperti.insert(codex, terminale.id);
    drop(reg);
    // Prima dell'apertura: la finestra sa così che il terminale va mostrato.
    st.ordina(Ordine::Tutti(Evento::Accesso { terminale: terminale.id, da: s.id }));
    blocca(&st.nascenti).push(terminale.clone());
    st.ordina(Ordine::Aperta(terminale.clone(), None));
    let st = st.clone();
    std::thread::spawn(move || segui(&st, codex, &terminale, &esito));
    Ok(())
}

/// Un tentativo fallito o interrotto si può ripetere: il terminale non resta mai senza uscita.
fn copione(codex: bool, esito: &Path) -> String {
    let (nome, comando) = if codex { ("Codex", "codex login") } else { ("Claude Code", "claude auth login") };
    let e = format!("'{}'", esito.display().to_string().replace('\'', "'\\''"));
    format!(
        "trap : INT\nprintf '[Jarvis CCode] Accesso a {nome}. Completa l’accesso nel browser. Se ti dà un codice, incollalo qui; altrimenti non serve altro.\\n\\n'\n\
         until {comando}; do\n\
         \x20 printf '\\n[Jarvis CCode] Accesso non riuscito. Premi Invio per riprovare o chiudi il terminale.\\n'\n\
         \x20 read -r _ || exit 1\n\
         done\n\
         printf '\\n[Jarvis CCode] Accesso riuscito. Le sessioni bloccate lo ricevono da sole.\\n'\n\
         printf 'ok\\n' > {e}\nsleep 2\n"
    )
}

fn segui(st: &Arc<Condiviso>, codex: bool, terminale: &Sessione, esito: &Path) {
    let riuscito = loop {
        if esito.exists() {
            break true;
        }
        if terminale.uscita() {
            break false;
        }
        if st.fine.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    {
        let mut reg = blocca(&st.accesso);
        reg.aperti.remove(&codex);
        reg.ultimo = Some(Instant::now());
    }
    protocollo::nota!("accesso a {}: {}", if codex { "Codex" } else { "Claude Code" }, if riuscito { "riuscito" } else { "lasciato" });
    if riuscito {
        server::riavvia_bloccate(st, codex);
    }
}

/// `/login` in una sessione bloccata prova ad aprire il browser: passa di qui (`regia accedi`).
/// La sua richiesta di codice va chiusa, perché quello del browser vale per il terminale.
pub(crate) fn dal_navigatore(st: &Arc<Condiviso>, s: &Arc<Sessione>, url: &str) -> Result<(), String> {
    if !protocollo::accesso_agente(url) {
        return Err("da una sessione bloccata si apre solo la pagina di accesso a Claude o a OpenAI".into());
    }
    chiedi(st, s)?;
    // Mai durante un turno: lì Esc lo interromperebbe.
    if blocca(&s.stato).sintesi() == Sintesi::AspettaPrompt {
        let s = s.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            if blocca(&s.stato).sintesi() == Sintesi::AspettaPrompt && s.testo_bozza().is_none() {
                s.tasti(vec![0x1b]);
            }
        });
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Il copione con un finto `claude` che riesce al secondo tentativo.
    #[test]
    fn un_tentativo_fallito_si_ripete_e_poi_scrive_l_esito() {
        use std::io::Write as _;
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let finto = d.path().join("claude");
        std::fs::write(&finto, "#!/bin/sh\n[ \"$1 $2\" = 'auth login' ] || exit 9\n[ -e \"$PROVA/uno\" ] && exit 0\n: > \"$PROVA/uno\"\nexit 1\n").unwrap();
        std::fs::set_permissions(&finto, std::fs::Permissions::from_mode(0o755)).unwrap();
        let esito = d.path().join("l'esito");
        let prova = |ingresso: &[u8]| {
            let mut p = std::process::Command::new("/bin/sh")
                .args(["-c", &copione(false, &esito)])
                .env("PATH", format!("{}:/usr/bin:/bin", d.path().display()))
                .env("PROVA", d.path())
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            p.stdin.take().unwrap().write_all(ingresso).unwrap();
            p.wait().unwrap().success()
        };
        assert!(!prova(b"") && !esito.exists(), "senza nessuno che risponde si chiude, senza esito");
        std::fs::remove_file(d.path().join("uno")).unwrap();
        assert!(prova(b"\n") && esito.exists());
        assert!(copione(true, &esito).contains("until codex login; do"));
    }
}
