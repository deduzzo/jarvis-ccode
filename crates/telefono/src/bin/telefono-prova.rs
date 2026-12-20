//! telefono-prova --dir CARTELLA abbina 'URL' | sessioni | schermo ID | consenti N | nega N | misura
//!
//! Un telefono finto da terminale per la prova della Fase 0. L'identità sta in `CARTELLA/identita`
//! (permessi 0600) e l'indirizzo del Mac in `CARTELLA/mac`: solo per la prova, il telefono vero
//! le tiene nel portachiavi.

use protocollo::telefono::InvitoQr;
use protocollo::{Evento, Richiesta};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use telefono::{Canale, Identita};

const USO: &str = "uso: telefono-prova --dir CARTELLA abbina 'URL' | sessioni | schermo ID | consenti N | nega N | misura";
const ATTESA: Duration = Duration::from_secs(15);

fn esci(m: &str) -> ! {
    eprintln!("{m}");
    std::process::exit(1)
}

fn identita(dir: &Path) -> Identita {
    let p = dir.join("identita");
    if let Ok(t) = std::fs::read_to_string(&p) {
        let mut segreto = [0u8; 32];
        for (i, b) in segreto.iter_mut().enumerate() {
            *b = t.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or_else(|| esci("identità illeggibile"));
        }
        return Identita { segreto };
    }
    let id = Identita::nuova();
    let testo: String = id.segreto.iter().map(|b| format!("{b:02x}")).collect();
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    o.mode(0o600);
    let mut f = o.open(&p).unwrap_or_else(|e| esci(&format!("identità: {e}")));
    f.write_all(testo.as_bytes()).unwrap_or_else(|e| esci(&format!("identità: {e}")));
    id
}

fn mac(dir: &Path) -> InvitoQr {
    let t = std::fs::read_to_string(dir.join("mac")).unwrap_or_else(|_| esci("nessun Mac abbinato: prima `abbina`"));
    InvitoQr::da_url(&t).unwrap_or_else(|e| esci(&e))
}

async fn collega(dir: &Path) -> Canale {
    telefono::collega(&identita(dir), &mac(dir)).await.unwrap_or_else(|e| esci(&format!("collegamento: {e}")))
}

/// Il primo evento che soddisfa `f`, entro `ATTESA`.
async fn aspetta(c: &mut Canale, f: impl Fn(&Evento) -> bool) -> Option<Evento> {
    tokio::time::timeout(ATTESA, async {
        while let Some(e) = c.ricevi().await {
            if f(&e) {
                return Some(e);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
}

fn percorso(c: &Canale) -> &'static str {
    match c.diretto() {
        Some(true) => "diretto",
        Some(false) => "relay",
        None => "sconosciuto",
    }
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let (Some("--dir"), Some(dir)) = (args.next().as_deref(), args.next()) else { esci(USO) };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| esci(&format!("{e}")));
    #[cfg(unix)]
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let resto: Vec<String> = args.collect();
    match resto.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["abbina", url] => {
            let qr = InvitoQr::da_url(url).unwrap_or_else(|e| esci(&e));
            println!("Mac «{}». Collegamento…", qr.nome);
            let c = telefono::abbina(&identita(&dir), &qr, "telefono-prova", |codice| println!("Codice di conferma: {codice} (deve essere uguale sul Mac)"))
                .await
                .unwrap_or_else(|e| esci(&format!("abbinamento: {e}")));
            std::fs::write(dir.join("mac"), qr.in_url()).unwrap_or_else(|e| esci(&format!("{e}")));
            println!("Abbinato ({}).", percorso(&c));
            c.chiudi().await;
        }
        ["sessioni"] => {
            let mut c = collega(&dir).await;
            c.manda(&Richiesta::Elenco).await.unwrap_or_else(|e| esci(&e));
            let Some(Evento::Sessioni { sessioni }) = aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await else { esci("nessuna risposta") };
            for s in sessioni {
                println!("{:>4}  {:<24} {:<18} {}", s.id, s.nome, s.sintesi.etichetta(), s.cartella.display());
            }
            c.chiudi().await;
        }
        ["schermo", id] => {
            let id: u64 = id.parse().unwrap_or_else(|_| esci(USO));
            let mut c = collega(&dir).await;
            c.manda(&Richiesta::Schermo { id }).await.unwrap_or_else(|e| esci(&e));
            let Some(Evento::Righe { linee, .. }) = aspetta(&mut c, |e| matches!(e, Evento::Righe { id: i, completo: true, .. } if *i == id)).await else { esci("nessuno schermo") };
            for (_, l) in linee {
                println!("{}", l.t.trim_end());
            }
            c.chiudi().await;
        }
        [verbo @ ("consenti" | "nega"), n] => {
            let richiesta: u64 = n.parse().unwrap_or_else(|_| esci(USO));
            let mut c = collega(&dir).await;
            let r = if *verbo == "consenti" {
                // Il sì vale per il contenuto mostrato: prima si legge il permesso aperto.
                c.manda(&Richiesta::Iscriviti).await.unwrap_or_else(|e| esci(&e));
                let Some(Evento::RichiestaAperta { info }) = aspetta(&mut c, |e| matches!(e, Evento::RichiestaAperta { info } if info.richiesta == richiesta)).await else { esci("richiesta non aperta") };
                let protocollo::TipoRichiesta::Permesso { strumento, dettaglio, .. } = &info.tipo else { esci("non è un permesso") };
                println!("{strumento}: {dettaglio}");
                Richiesta::ConsentiLetto { richiesta, impronta: protocollo::impronta_permesso(info.id, strumento, dettaglio) }
            } else {
                Richiesta::RispondiPermesso { richiesta, consenti: false }
            };
            c.manda(&r).await.unwrap_or_else(|e| esci(&e));
            match aspetta(&mut c, |e| matches!(e, Evento::Fatto | Evento::Errore { .. })).await {
                Some(Evento::Fatto) => println!("Fatto."),
                Some(Evento::Errore { messaggio }) => println!("Il Mac risponde: {messaggio}"),
                _ => esci("nessuna risposta"),
            }
            c.chiudi().await;
        }
        ["misura"] => misura(&dir).await,
        _ => esci(USO),
    }
}

/// Tempo di collegamento, percorso, latenza di `Elenco` su 20 prove, byte di uno schermo.
async fn misura(dir: &Path) {
    let (id, qr) = (identita(dir), mac(dir));
    let t0 = Instant::now();
    let mut c = telefono::collega(&id, &qr).await.unwrap_or_else(|e| esci(&format!("collegamento: {e}")));
    let collegamento = t0.elapsed();
    let percorso_subito = percorso(&c);
    let Some(Evento::Sessioni { sessioni }) = aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await else { esci("nessun elenco") };
    let mut tempi = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        c.manda(&Richiesta::Elenco).await.unwrap_or_else(|e| esci(&e));
        aspetta(&mut c, |e| matches!(e, Evento::Sessioni { .. })).await.unwrap_or_else(|| esci("nessuna risposta"));
        tempi.push(t.elapsed());
    }
    tempi.sort();
    let schermo = match sessioni.first() {
        Some(s) => {
            c.manda(&Richiesta::Schermo { id: s.id }).await.unwrap_or_else(|e| esci(&e));
            aspetta(&mut c, |e| matches!(e, Evento::Righe { id, completo: true, .. } if *id == s.id))
                .await
                .map(|e| format!("{} byte ({} della sessione {})", serde_json::to_string(&e).map(|j| j.len()).unwrap_or(0), "schermo completo", s.id))
        }
        None => None,
    };
    let ms = |d: Duration| format!("{:.1} ms", d.as_secs_f64() * 1000.0);
    println!("collegamento:      {}", ms(collegamento));
    println!("percorso:          {percorso_subito} al collegamento, {} dopo le prove", percorso(&c));
    if let Some(r) = c.rtt() {
        println!("rtt del percorso:  {}", ms(r));
    }
    println!("Elenco (20 prove): mediana {}, massimo {}", ms(tempi[tempi.len() / 2]), ms(tempi[tempi.len() - 1]));
    println!("schermo:           {}", schermo.unwrap_or_else(|| "nessuna sessione aperta".into()));
    c.chiudi().await;
}
