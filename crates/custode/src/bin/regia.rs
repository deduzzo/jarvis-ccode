//! regia: comandi per il custode, con risposta JSON su una riga.
//!
//!   regia elenco
//!   regia apri <cartella>
//!   regia sospendi <id>                           (mette in standby una sessione ferma)
//!   regia chiudi <id>
//!   regia segnale      (dagli hook: evento su stdin; esce sempre 0 e senza output)
//!   regia mcp [--coordinatore]                     (server MCP su stdio)
//!   regia notifica-codex                           (fine turno del coordinatore Codex)
//!   regia progetti [parole]                        (anche da una sessione)
//!   regia apri-progetto <nome> --motivo "…"        (solo da una sessione)
//!   regia profili                                  (profili e modelli di Unsloth Studio)
//!   regia apri-con <profilo> <cartella>            (Claude, Codex o un profilo salvato)
//!   regia locale <modello> <cartella> [compito]    (sessione con un modello di Unsloth Studio)
//!   regia profilo-predefinito [nome]               (il profilo di ⌘N; senza nome: Claude)
//!
//! Dentro una sessione, anche gli strumenti del server MCP (`regia aiuto` li elenca): sessioni,
//! schermo, scheda, proponi, standby, primo-piano, chiedi, mockup… Vedi `custode::comandi`.

use protocollo::{Evento, Richiesta, leggi_riga};
use std::io::{BufReader, Read, Write};
use sistema::ipc::Flusso;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn dati() -> PathBuf {
    std::env::var_os("REGIA_DATI").map(PathBuf::from).unwrap_or_else(custode::dati_predefiniti)
}

/// Manda una richiesta e restituisce la prima risposta che non sia un aggiornamento.
fn chiedi(r: &Richiesta, tempo: Duration) -> std::io::Result<Evento> {
    invia(protocollo::comandi::collega(&dati())?, r, Some(tempo))
}

fn chiedi_a(socket: &std::path::Path, r: &Richiesta, tempo: Duration) -> std::io::Result<Evento> {
    chiedi_fino(socket, r, Some(tempo))
}

/// Come `chiedi_a`; senza `tempo` aspetta finché il custode risponde (una decisione dell'utente).
fn chiedi_fino(socket: &std::path::Path, r: &Richiesta, tempo: Option<Duration>) -> std::io::Result<Evento> {
    invia(Flusso::connect(socket)?, r, tempo)
}

fn invia(mut s: Flusso, r: &Richiesta, tempo: Option<Duration>) -> std::io::Result<Evento> {
    s.set_read_timeout(tempo)?;
    s.set_write_timeout(Some(tempo.unwrap_or(Duration::from_secs(10))))?;
    let mut j = serde_json::to_string(r)?;
    j.push('\n');
    s.write_all(j.as_bytes())?;
    let mut l = BufReader::new(s);
    loop {
        let Some(riga) = leggi_riga(&mut l)? else {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "il custode ha chiuso"));
        };
        let e: Evento = serde_json::from_str(&riga)?;
        if !matches!(e, Evento::Righe { .. } | Evento::Stato { .. }) {
            return Ok(e);
        }
    }
}

/// Dagli hook. Tutto il lavoro in un thread; il principale esce comunque dopo 500 ms.
fn segnale() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let fatto = || -> Option<()> {
            let id = std::env::var("REGIA_SESSIONE").ok()?.parse::<u64>().ok()?;
            let segreto = std::env::var("REGIA_SEGRETO").ok()?;
            let socket = std::env::var_os("REGIA_SEGNALI")?;
            let mut testo = String::new();
            std::io::stdin().take(1024 * 1024).read_to_string(&mut testo).ok()?;
            let evento = custode::hook::normalizza(serde_json::from_str(&testo).ok()?);
            chiedi_a(socket.as_ref(), &Richiesta::Segnale { id, segreto, evento }, Duration::from_millis(400)).ok()?;
            Some(())
        };
        let _ = fatto();
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_millis(500));
}

/// Hook di permessi e domande: apre la richiesta e aspetta la risposta data dall'utente in Jarvis CCode.
/// Stampa una decisione solo se la risposta c'è ed è del tipo giusto per l'evento; altrimenti
/// niente, e decide il terminale come senza Jarvis CCode. Un permesso a cui nessuno risponde, qui
/// o nel terminale, scade con un no: la sessione prosegue. Esce sempre con 0.
fn attendi() {
    let fatto = || -> Option<String> {
        let (id, segreto, socket) = sessione()?;
        let mut testo = String::new();
        std::io::stdin().take(1024 * 1024).read_to_string(&mut testo).ok()?;
        let evento: serde_json::Value = serde_json::from_str(&testo).ok()?;
        let r = Richiesta::Attendi { id, segreto, evento: evento.clone() };
        let inizio = std::time::Instant::now();
        let Ok(Evento::Decisione { esito }) = chiedi_a(&socket, &r, Duration::from_secs(65)) else {
            return None;
        };
        match esito {
            Some(esito) => decisione(&evento, &esito),
            None => scaduto(&evento, inizio.elapsed()),
        }
        .map(|v| v.to_string())
    };
    if let Some(riga) = fatto() {
        println!("{riga}");
    }
}

/// `regia confine <cartella> [--sola-lettura] [--profilo-claude <dir>] [--memoria <nome>]…`.
/// Un evento illeggibile non decide niente: restano `blockWritesOutsideWorkingDirectories` e le regole deny.
fn confine(cartella: &Path, sola_lettura: bool, memorie: &[String], profilo: Option<&Path>) {
    let mut dati = Vec::new();
    let _ = std::io::stdin().take(4 * 1024 * 1024).read_to_end(&mut dati);
    let Ok(evento) = serde_json::from_slice::<serde_json::Value>(&dati) else { return };
    if let Some(v) = custode::hook::esito_confine_con(&evento, cartella, sola_lettura, memorie, &sistema::cartelle::casa(), profilo) {
        println!("{v}");
    }
}

/// Nessuna risposta: se è passato tutto il tempo il permesso si nega, e mai si concede. Prima
/// della scadenza la richiesta è stata lasciata al terminale: lì qualcuno se ne occupa.
fn scaduto(evento: &serde_json::Value, passato: Duration) -> Option<serde_json::Value> {
    if evento["hook_event_name"] != "PermissionRequest" || passato < custode::richieste::SCADENZA {
        return None;
    }
    Some(serde_json::json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny",
        "message": "Nessuno ha risposto alla richiesta di permesso entro un minuto. Non ripeterla e non aggirarla: prosegui con ciò che non ne ha bisogno e alla fine di' all'utente che cosa è rimasto da autorizzare."}}}))
}

/// La decisione nel formato degli hook di Claude Code.
fn decisione(evento: &serde_json::Value, esito: &protocollo::Esito) -> Option<serde_json::Value> {
    use protocollo::Esito;
    use serde_json::json;
    match (evento["hook_event_name"].as_str()?, esito) {
        ("PermissionRequest", Esito::Consenti) => {
            Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}}))
        }
        ("PermissionRequest", Esito::Nega) => Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "Negato dall'utente in Jarvis CCode."}}})),
        ("PreToolUse", Esito::Risposte { risposte }) if evento["tool_name"] == "AskUserQuestion" => {
            let input = evento["tool_input"].as_object()?;
            let domande = input.get("questions")?.as_array()?;
            if domande.len() != risposte.len() {
                return None;
            }
            let mut answers = serde_json::Map::new();
            for (q, r) in domande.iter().zip(risposte) {
                answers.insert(q["question"].as_str()?.to_string(), r.clone().into());
            }
            let mut nuovo = input.clone();
            nuovo.insert("answers".into(), answers.into());
            Some(json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow",
                "permissionDecisionReason": "Risposta data dall'utente in Jarvis CCode", "updatedInput": nuovo}}))
        }
        _ => None,
    }
}

/// Server MCP di Jarvis CCode su stdio: risponde ai messaggi e inoltra `mostra_mockup` al custode.
/// Ogni chiamata aspetta in un suo filo; intanto si leggono ancora ping e annullamenti.
fn mcp(ruolo: custode::mcp::Ruolo) {
    use custode::mcp::{self, Azione};
    use std::io::BufRead;
    let fuori = Arc::new(Mutex::new(std::io::stdout()));
    let passo = std::env::var("REGIA_AVANZAMENTO_S").ok().and_then(|s| s.parse().ok()).unwrap_or(mcp::AVANZAMENTO_S).max(1);
    // Chiamate in corso: la voce nasce qui, prima del filo, e l'annullamento la toglie. Chi
    // trova la sua voce tolta non risponde; il collegamento, quando c'è, si chiude.
    let in_corso: InCorso = Default::default();
    for riga in std::io::stdin().lock().lines() {
        let Ok(riga) = riga else { break };
        match mcp::azione_come(&riga, ruolo) {
            Azione::Rispondi(v) => scrivi(&fuori, &v),
            Azione::Niente => {}
            Azione::Annulla(id) => {
                if let Some(Some(s)) = in_corso.lock().unwrap().remove(&id.to_string()) {
                    let _ = s.shutdown(std::net::Shutdown::Both);
                }
            }
            Azione::Chiama { id, varianti, domanda, avanzamento } => chiama(
                &fuori,
                &in_corso,
                passo,
                id,
                avanzamento,
                move |sid, segreto| Richiesta::Mockup { id: sid, segreto, varianti, domanda },
                |e| match e {
                    Evento::RispostaMockup { esito, nota } => Some(esito.map(|e| (e, nota))),
                    _ => None,
                },
                mcp::esito,
            ),
            Azione::Strumento { id, nome, argomenti, avanzamento } => chiama(
                &fuori,
                &in_corso,
                passo,
                id,
                avanzamento,
                move |sid, segreto| Richiesta::Strumento { id: sid, segreto, nome, argomenti },
                |e| match e {
                    Evento::EsitoStrumento { esito } => Some(esito),
                    _ => None,
                },
                mcp::esito_strumento,
            ),
        }
    }
    // Claude ha chiuso: le chiamate in corso si interrompono.
    for s in in_corso.lock().unwrap().drain().filter_map(|(_, s)| s) {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
}

type InCorso = Arc<Mutex<std::collections::HashMap<String, Option<Flusso>>>>;
type Fuori = Arc<Mutex<std::io::Stdout>>;

fn scrivi(fuori: &Fuori, v: &serde_json::Value) {
    let mut o = fuori.lock().unwrap();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}

/// Una chiamata che aspetta il custode in un suo filo, con l'avanzamento periodico; la risposta
/// non si scrive se nel frattempo Claude l'ha annullata.
#[allow(clippy::too_many_arguments)]
fn chiama<T: Send + 'static>(
    fuori: &Fuori,
    in_corso: &InCorso,
    passo: u64,
    id: serde_json::Value,
    avanzamento: Option<serde_json::Value>,
    richiesta: impl FnOnce(u64, String) -> Richiesta + Send + 'static,
    estrai: fn(Evento) -> Option<Result<T, String>>,
    risposta: fn(serde_json::Value, Result<T, String>) -> serde_json::Value,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    let chiave = id.to_string();
    if in_corso.lock().unwrap().insert(chiave.clone(), None).is_some() {
        // Stesso id di una chiamata ancora aperta: JSON-RPC non lo ammette.
        scrivi(fuori, &risposta(id, Err("id già in uso da un'altra chiamata".into())));
        return;
    }
    let (fuori, in_corso) = (fuori.clone(), in_corso.clone());
    std::thread::spawn(move || {
        let finito = Arc::new(AtomicBool::new(false));
        if let Some(token) = avanzamento {
            let (fuori, finito) = (fuori.clone(), finito.clone());
            std::thread::spawn(move || {
                for n in 1.. {
                    std::thread::sleep(Duration::from_secs(passo));
                    let mut o = fuori.lock().unwrap();
                    if finito.load(Ordering::Acquire) {
                        break;
                    }
                    let _ = writeln!(o, "{}", custode::mcp::avanzamento(&token, n));
                    let _ = o.flush();
                }
            });
        }
        let r = (|| -> Result<T, String> {
            let (sid, segreto, socket) = sessione().ok_or("non si è dentro una sessione di Jarvis CCode")?;
            let mut s = Flusso::connect(&socket).map_err(|e| format!("Jarvis CCode non raggiungibile: {e}"))?;
            let copia = s.try_clone().map_err(|e| e.to_string())?;
            match in_corso.lock().unwrap().get_mut(&chiave) {
                Some(posto) => *posto = Some(copia),
                None => return Err("annullata".into()),
            }
            let mut j = serde_json::to_string(&richiesta(sid, segreto)).map_err(|e| e.to_string())?;
            j.push('\n');
            s.write_all(j.as_bytes()).map_err(|e| e.to_string())?;
            let mut l = BufReader::new(s);
            loop {
                let riga = leggi_riga(&mut l).ok().flatten().ok_or("chiamata interrotta")?;
                match serde_json::from_str::<Evento>(&riga) {
                    Ok(Evento::Errore { messaggio }) => return Err(messaggio),
                    Ok(e) => {
                        if let Some(r) = estrai(e) {
                            return r;
                        }
                    }
                    _ => {}
                }
            }
        })();
        // Annullata da Claude (voce già tolta): nessuna risposta, qualunque sia l'esito.
        let annullata = in_corso.lock().unwrap().remove(&chiave).is_none();
        let o = fuori.lock().unwrap();
        finito.store(true, Ordering::Release);
        drop(o);
        if !annullata {
            scrivi(&fuori, &risposta(id, r));
        }
    });
}

/// Codex, a fine turno (`notify`): per Jarvis CCode è l'hook Stop del coordinatore. Esce sempre 0.
fn notifica_codex(dati: Option<&str>) {
    let Some((id, segreto, socket)) = sessione() else { return };
    let mut evento = serde_json::json!({ "hook_event_name": "Stop" });
    if let Some(notifica) = dati.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        && let Some(sid) = notifica["thread-id"].as_str()
    {
        evento["session_id"] = sid.into();
    }
    let _ = chiedi_a(&socket, &Richiesta::Segnale { id, segreto, evento }, Duration::from_secs(3));
}

/// Id, segreto e socket dei segnali, se si è dentro una sessione di Jarvis CCode.
fn sessione() -> Option<(u64, String, PathBuf)> {
    let id = std::env::var("REGIA_SESSIONE").ok()?.parse().ok()?;
    let segreto = std::env::var("REGIA_SEGRETO").ok()?;
    Some((id, segreto, PathBuf::from(std::env::var_os("REGIA_SEGNALI")?)))
}

const USO: &str = "uso: regia elenco | apri <cartella> | apri-con <profilo> <cartella> | locale <modello> <cartella> [compito] | profili | profilo-predefinito [nome] | sospendi <id> | chiudi <id> | progetti [parole] | apri-progetto <nome> --motivo \"…\" | aiuto";

fn esci_con(e: std::io::Result<Evento>) -> Evento {
    match e {
        Ok(Evento::Errore { messaggio }) => {
            eprintln!("regia: {messaggio}");
            std::process::exit(1);
        }
        Ok(e) => e,
        Err(e) => {
            eprintln!("regia: custode non raggiungibile: {e}");
            std::process::exit(1);
        }
    }
}

/// Uscita pensata per chi legge, persona o Claude.
fn progetti(parole: &[&str]) {
    let testo = parole.join(" ");
    let t = Duration::from_secs(10);
    let e = match sessione() {
        Some((id, segreto, socket)) => chiedi_a(&socket, &Richiesta::CercaDa { id, segreto, testo }, t),
        None => chiedi(&Richiesta::Cerca { testo }, t),
    };
    let Evento::Trovati { progetti } = esci_con(e) else { std::process::exit(1) };
    if progetti.is_empty() {
        println!("nessun progetto trovato");
    }
    // Nomi e descrizioni vengono da cartelle e file qualsiasi: niente caratteri di controllo
    // al terminale di chi legge.
    let pulito = |s: &str| s.chars().filter(|c| !c.is_control()).collect::<String>();
    for p in progetti {
        let (nome, descrizione) = (pulito(&p.nome), pulito(&p.descrizione));
        let aperto = p.sessione.map(|s| format!(" [aperto nella sessione {s}]")).unwrap_or_default();
        let descr = if descrizione.is_empty() { String::new() } else { format!(" — {descrizione}") };
        println!("{nome}{descr}{aperto}");
    }
}

fn apri_progetto(nome: &str, motivo: &str) {
    use protocollo::EsitoApertura as E;
    let Some((id, segreto, socket)) = sessione() else {
        eprintln!("regia: apri-progetto funziona solo dentro una sessione di Jarvis CCode");
        std::process::exit(2);
    };
    let r = Richiesta::ChiediApertura { id, segreto, progetto: nome.into(), motivo: motivo.into() };
    let Evento::Apertura { esito } = esci_con(chiedi_a(&socket, &r, Duration::from_secs(20))) else {
        std::process::exit(1)
    };
    match esito {
        E::Aperta { id } => println!("aperto «{nome}» nella sessione {id} di Jarvis CCode"),
        E::GiaAperta { id } => println!("«{nome}» è già aperto nella sessione {id} di Jarvis CCode"),
        E::Chiesta { .. } => println!("chiesto all'utente se aprire «{nome}»: deciderà dalla finestra di Jarvis CCode"),
        E::Rifiutata { motivo } => {
            // Può contenere un percorso: niente caratteri di controllo al terminale.
            println!("non aperto: {}", motivo.chars().filter(|c| !c.is_control()).collect::<String>());
            std::process::exit(1);
        }
    }
}

/// Un comando degli strumenti MCP: la stessa richiesta di `regia mcp`, col segreto della sessione.
/// Stampa l'esito in JSON su una riga; un errore va su stderr con uscita 1.
fn strumento(op: custode::comandi::Operazione) {
    use custode::comandi::{ATTESA, Operazione};
    let Some((id, segreto, socket)) = sessione() else {
        eprintln!("regia: questo comando funziona solo dentro una sessione di Jarvis CCode (gli strumenti del coordinatore solo dal coordinatore)");
        std::process::exit(2);
    };
    let (r, tempo) = match op {
        Operazione::Strumento { nome, argomenti, aspetta_utente } => {
            (Richiesta::Strumento { id, segreto, nome, argomenti }, (!aspetta_utente).then_some(ATTESA))
        }
        Operazione::Mockup { varianti, domanda } => (Richiesta::Mockup { id, segreto, varianti, domanda }, None),
    };
    let esito = match esci_con(chiedi_fino(&socket, &r, tempo)) {
        Evento::EsitoStrumento { esito } => esito,
        Evento::RispostaMockup { esito, nota } => esito.map(|e| custode::mcp::dati_mockup(&e, nota)),
        e => Err(format!("risposta inattesa: {}", serde_json::to_string(&e).unwrap_or_default())),
    };
    match esito {
        Ok(v) => println!("{v}"),
        Err(m) => {
            eprintln!("regia: {}", m.chars().filter(|c| *c == '\n' || !c.is_control()).collect::<String>());
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parole: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some(op) = custode::comandi::da_argomenti(&parole) {
        match op {
            Ok(op) => return strumento(op),
            Err(m) => {
                eprintln!("regia: {m}\n\n{}", custode::comandi::USO);
                std::process::exit(2);
            }
        }
    }
    if matches!(parole.as_slice(), ["aiuto"] | ["--help"] | ["-h"]) {
        println!("{USO}\n\n{}", custode::comandi::USO);
        return;
    }
    match parole.as_slice() {
        ["progetti", parole @ ..] => return progetti(parole),
        ["apri-progetto", nome] => return apri_progetto(nome, ""),
        ["apri-progetto", nome, "--motivo", motivo @ ..] => return apri_progetto(nome, &motivo.join(" ")),
        _ => {}
    }
    let richiesta = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["mcp"] => {
            mcp(custode::mcp::Ruolo::Sessione);
            std::process::exit(0);
        }
        ["mcp", "--coordinatore"] => {
            mcp(custode::mcp::Ruolo::Coordinatore);
            std::process::exit(0);
        }
        // Dal JSON di Codex inoltra soltanto l'id, mai il contenuto del turno.
        ["notifica-codex", resto @ ..] => {
            notifica_codex(resto.first().copied());
            std::process::exit(0);
        }
        ["attendi"] => {
            attendi();
            std::process::exit(0);
        }
        // L'hook del confine: legge l'evento e stampa solo un diniego, mai un consenso.
        ["confine", cartella, resto @ ..] => {
            let memorie: Vec<String> = resto.windows(2).filter(|w| w[0] == "--memoria").map(|w| w[1].to_string()).collect();
            let profilo = resto.windows(2).find(|w| w[0] == "--profilo-claude").map(|w| Path::new(w[1]));
            confine(Path::new(cartella), resto.contains(&"--sola-lettura"), &memorie, profilo);
            std::process::exit(0);
        }
        ["segnale"] => {
            // Un hook non deve mai bloccare né decidere: nessun output, sempre 0.
            segnale();
            // Uscita immediata: il thread può essere ancora fermo sullo stdin.
            std::process::exit(0);
        }
        ["elenco"] => Richiesta::Elenco,
        ["profili"] => Richiesta::ModelliLocali,
        ["apri-con", profilo, c] => {
            let p = PathBuf::from(c);
            Richiesta::ApriProfilo { cartella: std::fs::canonicalize(&p).unwrap_or(p), profilo: profilo.to_string() }
        }
        ["locale", modello, c, compito @ ..] => {
            let p = PathBuf::from(c);
            let compito = (!compito.is_empty()).then(|| compito.join(" "));
            Richiesta::ApriLocale { cartella: std::fs::canonicalize(&p).unwrap_or(p), modello: modello.to_string(), compito }
        }
        ["profilo-predefinito"] => Richiesta::ProfiloPredefinito { nome: String::new() },
        ["profilo-predefinito", nome] => Richiesta::ProfiloPredefinito { nome: nome.to_string() },
        ["apri", c] => {
            let p = PathBuf::from(c);
            Richiesta::Apri { cartella: std::fs::canonicalize(&p).unwrap_or(p) }
        }
        [comando @ ("chiudi" | "sospendi"), id] => match id.parse() {
            Ok(id) if *comando == "sospendi" => Richiesta::Sospendi { id },
            Ok(id) => Richiesta::Chiudi { id },
            Err(_) => {
                eprintln!("id non valido: {id}");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("{USO}\n\n{}", custode::comandi::USO);
            std::process::exit(2);
        }
    };
    // Unsloth Studio può metterci un po' a rispondere.
    let attesa = match richiesta {
        Richiesta::ModelliLocali | Richiesta::ApriProfilo { .. } => 60,
        // Il primo caricamento ottimizzato del modello.
        Richiesta::ApriLocale { .. } => 300,
        _ => 10,
    };
    match chiedi(&richiesta, Duration::from_secs(attesa)) {
        Ok(e) => {
            println!("{}", serde_json::to_string(&e).unwrap());
            if matches!(e, Evento::Errore { .. }) {
                std::process::exit(1);
            }
        }
        Err(e) => {
            println!("{}", serde_json::json!({"ev": "errore", "messaggio": format!("custode non raggiungibile: {e}")}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_permesso_senza_risposta_scade_con_un_no() {
        let permesso = serde_json::json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash" });
        let domanda = serde_json::json!({ "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion" });
        let scadenza = custode::richieste::SCADENZA;
        assert_eq!(scaduto(&permesso, scadenza).unwrap()["hookSpecificOutput"]["decision"]["behavior"], "deny");
        // Lasciato al terminale prima della scadenza: decide lui.
        assert_eq!(scaduto(&permesso, scadenza - Duration::from_secs(1)), None);
        assert_eq!(scaduto(&domanda, scadenza), None);
    }
}
