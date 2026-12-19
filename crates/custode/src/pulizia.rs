//! Pulizia Docker: risorse dei progetti Compose `regia-<id>` di sessioni né aperte né in
//! standby. Solo con l'etichetta di Compose, solo il Docker locale, mai senza conferma.

use protocollo::{Residuo, TipoResiduo};
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const ETICHETTA: &str = "com.docker.compose.project";
const TEMPO: Duration = Duration::from_secs(15);

/// `regia-12` → 12. Niente altro: un progetto con un altro nome non è di Regia.
pub fn sessione_di(progetto: &str) -> Option<u64> {
    let n = progetto.trim().strip_prefix("regia-")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || n.len() > 18 {
        return None;
    }
    n.parse().ok()
}

/// Dalle righe `id\tnome\t[stato\t]progetto` ai residui di sessioni non vive.
pub fn leggi(tipo: &TipoResiduo, uscita: &str, vive: &HashSet<u64>) -> Vec<Residuo> {
    let container = matches!(tipo, TipoResiduo::Container { .. });
    uscita
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            let (id, nome, stato, progetto) = match (container, c.as_slice()) {
                (true, [id, nome, stato, progetto]) => (*id, *nome, *stato, *progetto),
                (false, [id, nome, progetto]) => (*id, *nome, "", *progetto),
                _ => return None,
            };
            let sessione = sessione_di(progetto)?;
            if id.is_empty() || vive.contains(&sessione) {
                return None;
            }
            let tipo = match tipo {
                TipoResiduo::Container { .. } => TipoResiduo::Container { attivo: matches!(stato, "running" | "restarting" | "paused") },
                t => t.clone(),
            };
            Some(Residuo { tipo, id: id.to_string(), nome: crate::schede::riga(nome, 120), sessione })
        })
        .collect()
}

/// Esegue `docker` con una scadenza; l'uscita si legge mentre gira.
fn esegui(docker: &Path, args: &[&str]) -> Result<String, String> {
    let mut f = Command::new(docker)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("docker non si avvia: {e}"))?;
    let mut fuori = f.stdout.take().unwrap();
    let mut err = f.stderr.take().unwrap();
    let lettore = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = fuori.read_to_string(&mut s);
        s
    });
    let lettore_err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let fine = Instant::now() + TEMPO;
    let stato = loop {
        match f.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= fine => {
                let _ = f.kill();
                let _ = f.wait();
                return Err("docker non risponde".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let testo = lettore.join().unwrap_or_default();
    let errore = lettore_err.join().unwrap_or_default();
    if stato.success() { Ok(testo) } else { Err(errore.trim().lines().last().unwrap_or("docker ha dato errore").to_string()) }
}

/// Tutti i residui, e la riga della cache di build.
pub fn elenca(docker: &Path, vive: &HashSet<u64>) -> Result<(Vec<Residuo>, Option<String>), String> {
    let filtro = format!("label={ETICHETTA}");
    let lab = format!("{{{{.Label \"{ETICHETTA}\"}}}}");
    let mut v = leggi(
        &TipoResiduo::Container { attivo: false },
        &esegui(docker, &["ps", "-a", "--filter", &filtro, "--format", &format!("{{{{.ID}}}}\t{{{{.Names}}}}\t{{{{.State}}}}\t{lab}")])?,
        vive,
    );
    v.extend(leggi(&TipoResiduo::Rete, &esegui(docker, &["network", "ls", "--filter", &filtro, "--format", &format!("{{{{.ID}}}}\t{{{{.Name}}}}\t{lab}")])?, vive));
    v.extend(leggi(&TipoResiduo::Volume, &esegui(docker, &["volume", "ls", "--filter", &filtro, "--format", &format!("{{{{.Name}}}}\t{{{{.Name}}}}\t{lab}")])?, vive));
    let immagini = esegui(docker, &["image", "ls", "-q", "--no-trunc", "--filter", &filtro])?;
    let ids: Vec<&str> = immagini.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !ids.is_empty() {
        let mut args = vec!["image", "inspect", "--format"];
        let formato = format!("{{{{.Id}}}}\t{{{{if .RepoTags}}}}{{{{index .RepoTags 0}}}}{{{{else}}}}{{{{.Id}}}}{{{{end}}}}\t{{{{index .Config.Labels \"{ETICHETTA}\"}}}}");
        args.push(&formato);
        args.extend(ids.iter().copied());
        v.extend(leggi(&TipoResiduo::Immagine, &esegui(docker, &args)?, vive));
    }
    let cache = esegui(docker, &["system", "df", "--format", "{{.Type}}\t{{.Size}}\t{{.Reclaimable}}"])
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("Build Cache")).map(|l| l.split('\t').skip(1).collect::<Vec<_>>().join(", di cui recuperabili ")));
    Ok((v, cache))
}

/// Rimuove le voci scelte che risultano ancora residui adesso (stesso tipo e id); le altre si
/// saltano con il motivo.
pub fn rimuovi(docker: &Path, voci: &[Residuo], vive: &HashSet<u64>) -> Vec<(Residuo, Option<String>)> {
    let adesso = match elenca(docker, vive) {
        Ok((v, _)) => v,
        Err(e) => return voci.iter().map(|r| (r.clone(), Some(e.clone()))).collect(),
    };
    // Prima i container, che tengono occupati reti, volumi e immagini.
    let mut ordine: Vec<&Residuo> = voci.iter().collect();
    ordine.sort_by_key(|r| match r.tipo {
        TipoResiduo::Container { .. } => 0,
        TipoResiduo::Rete => 1,
        TipoResiduo::Volume => 2,
        TipoResiduo::Immagine => 3,
    });
    ordine
        .into_iter()
        .map(|r| {
            let ora = adesso.iter().find(|x| x.id == r.id && std::mem::discriminant(&x.tipo) == std::mem::discriminant(&r.tipo));
            let esito = match ora {
                None => Some("cambiata nel frattempo (sessione riaperta o già rimossa): saltata".to_string()),
                Some(x) => {
                    let args: Vec<&str> = match x.tipo {
                        TipoResiduo::Container { .. } => vec!["rm", "-f", &x.id],
                        TipoResiduo::Rete => vec!["network", "rm", &x.id],
                        TipoResiduo::Volume => vec!["volume", "rm", &x.id],
                        TipoResiduo::Immagine => vec!["image", "rm", &x.id],
                    };
                    esegui(docker, &args).err()
                }
            };
            (r.clone(), esito)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessione_dal_progetto() {
        assert_eq!(sessione_di("regia-12"), Some(12));
        for p in ["regia-", "regia-1a", "altro-3", "xregia-1", "regia--1", "regia-1_x"] {
            assert_eq!(sessione_di(p), None, "{p}");
        }
    }

    #[test]
    fn residui_solo_di_sessioni_chiuse() {
        let vive = HashSet::from([2, 5]);
        let uscita = "a1\tregia-1-db-1\texited\tregia-1\nb2\tregia-2-web-1\trunning\tregia-2\nc3\tmio\trunning\tmioprogetto\nd4\tregia-7-api-1\trunning\tregia-7\nrotta\n";
        let v = leggi(&TipoResiduo::Container { attivo: false }, uscita, &vive);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!((v[0].id.as_str(), v[0].sessione, &v[0].tipo), ("a1", 1, &TipoResiduo::Container { attivo: false }));
        assert_eq!(v[1].tipo, TipoResiduo::Container { attivo: true });
        let vol = leggi(&TipoResiduo::Volume, "regia-1_dati\tregia-1_dati\tregia-1\nregia-5_x\tregia-5_x\tregia-5\n", &vive);
        assert_eq!(vol.iter().map(|r| r.nome.as_str()).collect::<Vec<_>>(), ["regia-1_dati"]);
    }
}
