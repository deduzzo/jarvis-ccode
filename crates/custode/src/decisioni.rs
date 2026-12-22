//! Decisioni dell'utente. Il registro conserva solo la parte mostrabile di una risposta.

use crate::server::{self, Condiviso, Ordine, blocca};
use crate::sessione::Sessione;
use protocollo::{EsitoMockup, Evento, Richiesta, TipoDecisione, TipoRichiesta, VoceDecisione};
use regex::Regex;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DURATA: u64 = 90 * 86_400;
const CARTELLA_MAX: usize = 300;
const SESSIONE_CAMBIATA: &str = "La sessione non è più quella della decisione.";

pub(crate) fn adesso() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Un solo lucchetto per il numero, la scrittura e la lettura delle voci.
pub(crate) struct Registro {
    file: PathBuf,
    ultimo: u64,
    righe: Vec<Riga>,
}

struct Riga {
    voce: VoceDecisione,
    /// Il percorso completo resta solo in memoria per la consegna.
    cartella_originale: Option<String>,
    /// La virgola tra due voci occupa quanto l'a capo del file.
    byte: usize,
}

fn apri_file(file: &Path) -> io::Result<std::fs::File> {
    let mut opzioni = OpenOptions::new();
    opzioni.create(true).append(true).read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opzioni.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let f = opzioni.open(file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if f.metadata()?.permissions().mode() & 0o777 != 0o600 {
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(f)
}

impl Registro {
    pub(crate) fn apri(dati: &Path, ora: u64) -> io::Result<Self> {
        let file = dati.join("decisioni.jsonl");
        let mut lettore = BufReader::new(apri_file(&file)?);
        let ultimo = std::fs::read_to_string(file.with_extension("ultimo")).ok().and_then(|n| n.trim().parse().ok()).unwrap_or_default();
        let mut registro = Self { file, ultimo, righe: Vec::new() };
        let mut riga = Vec::new();
        let mut da_riscrivere = false;
        while lettore.read_until(b'\n', &mut riga)? != 0 {
            // Anche l'ultima riga troncata va sistemata prima della prossima aggiunta.
            let senza_a_capo = !riga.ends_with(b"\n");
            da_riscrivere |= senza_a_capo;
            if let Ok(v) = serde_json::from_slice::<VoceDecisione>(&riga) {
                registro.ultimo = registro.ultimo.max(v.n);
                registro.righe.push(Riga { voce: v, cartella_originale: None, byte: riga.len() + usize::from(senza_a_capo) });
            } else {
                da_riscrivere = true;
            }
            riga.clear();
        }
        drop(lettore);
        if (da_riscrivere || registro.righe.iter().any(|r| ora.saturating_sub(r.voce.quando) > DURATA))
            && let Err(e) = registro.pota(ora)
        {
            protocollo::guaio!("pulizia del registro delle decisioni: {e}");
        }
        Ok(registro)
    }

    pub(crate) fn pota(&mut self, ora: u64) -> io::Result<()> {
        let recente = |r: &Riga| ora.saturating_sub(r.voce.quando) <= DURATA;
        let dati = self.file.parent().unwrap();
        // Se sparisce l'ultima voce, resta solo il numero per il prossimo avvio.
        if self.righe.iter().any(|r| r.voce.n == self.ultimo && !recente(r)) {
            let mut numero = tempfile::NamedTempFile::new_in(dati)?;
            writeln!(numero, "{}", self.ultimo)?;
            numero.as_file().sync_all()?;
            numero.persist(self.file.with_extension("ultimo"))?;
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dati)?;
        sistema::file::solo_utente(tmp.path())?;
        for r in self.righe.iter().filter(|r| recente(r)) {
            writeln!(tmp, "{}", serde_json::to_string(&r.voce)?)?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist(&self.file)?;
        self.righe.retain(recente);
        Ok(())
    }

    fn aggiungi(&mut self, mut voce: VoceDecisione) -> io::Result<VoceDecisione> {
        let cartella_originale = Some(voce.cartella.clone());
        ripulisci(&mut voce);
        voce.n = self.ultimo.checked_add(1).ok_or_else(|| io::Error::other("numeri delle decisioni esauriti"))?;
        let mut riga = serde_json::to_vec(&voce)?;
        riga.push(b'\n');
        apri_file(&self.file)?.write_all(&riga)?;
        self.ultimo = voce.n;
        self.righe.push(Riga { voce: voce.clone(), cartella_originale, byte: riga.len() });
        Ok(voce)
    }

    fn da_rivedere(&self, n: u64) -> Result<VoceDecisione, &'static str> {
        let r = self.righe.iter().rev().find(|r| r.voce.n == n).ok_or("La decisione non è più nel registro.")?;
        let mut voce = r.voce.clone();
        if let Some(cartella) = &r.cartella_originale {
            voce.cartella.clone_from(cartella);
        } else if voce.cartella.contains('…') || voce.cartella.chars().count() >= CARTELLA_MAX {
            // Dopo il riavvio il percorso potrebbe essere oscurato o troncato.
            protocollo::nota!("decisione {n}, revisione rifiutata: cartella incerta");
            return Err(SESSIONE_CAMBIATA);
        }
        Ok(voce)
    }

    pub(crate) fn elenco(&self, dal: Option<u64>, sessione: Option<u64>, testo: &str, quante: u32) -> Vec<VoceDecisione> {
        // Lascia spazio al tipo di evento e all'involucro JSON.
        let mut spazio = protocollo::RIGA_MAX - 128;
        self.righe
            .iter()
            .rev()
            .filter(|r| dal.is_none_or(|t| r.voce.quando >= t) && sessione.is_none_or(|id| id == r.voce.sessione) && r.voce.corrisponde(testo))
            .take(quante.min(500) as usize)
            .map_while(|r| {
                spazio = spazio.checked_sub(r.byte)?;
                Some(r.voce.clone())
            })
            .collect()
    }
}

pub(crate) fn oscura_valori(s: &str) -> std::borrow::Cow<'_, str> {
    static CHIAVI: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(?i)([\w.-]*(?:token|key|secret|password|pass|pwd|auth|bearer|api)[\w.-]*["']?\s*[:=]\s*|\bbearer\s+)"#,
            r#"(?:(?:bearer|basic)\s+)?(?:"(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?|[^\s,;»"']+)"#
        ))
        .unwrap()
    });
    CHIAVI.replace_all(s, "$1…")
}

/// Oscura i valori prima di accorciare il testo: un taglio potrebbe spezzare un segreto.
pub(crate) fn oscura(s: &str) -> String {
    static SEQUENZE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(concat!(r"(?i)\b(?:sk-|ghp_)[a-z0-9_+/-]+=*|", r"[a-z0-9+/_-]{24,}={0,2}|[a-z0-9+/_-]{23}=|[a-z0-9+/_-]{22}==")).unwrap());
    SEQUENZE.replace_all(&oscura_valori(s), "…").into_owned()
}

fn breve(s: &str, max: usize) -> String {
    oscura(&crate::schede::riga(s, usize::MAX)).chars().take(max).collect()
}

/// In un percorso le barre separano i nomi, anche se sono caratteri validi in base64.
pub(crate) fn percorso_breve(s: &str, max: usize) -> String {
    let s = crate::schede::riga(s, usize::MAX);
    oscura_valori(&s).split('/').map(oscura).collect::<Vec<_>>().join("/").chars().take(max).collect()
}

fn url_sicuro(url: &str, cartella: &Path) -> String {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    if protocollo::indirizzo_locale(url, cartella).is_err() {
        return String::new();
    }
    percorso_breve(url, 200)
}

/// Prima di scrivere e pubblicare una voce, anche se rivede una decisione letta dal file.
fn ripulisci(v: &mut VoceDecisione) {
    match &mut v.tipo {
        TipoDecisione::Permesso { strumento, descrizione } => {
            *strumento = breve(strumento, 80);
            *descrizione = percorso_breve(descrizione, 120);
        }
        TipoDecisione::Domanda { domande } => {
            for (testo, opzioni) in domande {
                *testo = breve(testo, 200);
                for opzione in opzioni {
                    *opzione = breve(opzione, 120);
                }
            }
        }
        TipoDecisione::Mockup { domanda, varianti } => {
            *domanda = breve(domanda, 200);
            for variante in varianti {
                variante.nome = breve(&variante.nome, 60);
                variante.url = url_sicuro(&variante.url, Path::new(&v.cartella));
            }
        }
        TipoDecisione::Discussione { progetto } => *progetto = breve(progetto, 80),
        TipoDecisione::Deploy { comando } => *comando = percorso_breve(comando, 200),
    }
    v.nome = breve(&v.nome, 100);
    v.cartella = percorso_breve(&v.cartella, CARTELLA_MAX);
    v.esito = breve(&v.esito, 160);
    v.provenienza = breve(&v.provenienza, 100);
    v.foto = v.foto.take().filter(|n| crate::mockup::nome_foto_valido(n) && oscura(n) == *n);
}

/// Solo il campo dello strumento, mai il dettaglio generico (può contenere un pattern o tutto l'input).
pub(crate) fn descrizione_hook(strumento: &str, input: &serde_json::Value, cartella: &Path) -> String {
    let campo = match strumento.to_ascii_lowercase().as_str() {
        "read" | "write" | "edit" | "multiedit" => "file_path",
        "notebookedit" => "notebook_path",
        "glob" | "grep" => "path",
        _ => "command",
    };
    descrizione_sicura(strumento, input[campo].as_str().unwrap_or_default(), cartella)
}

fn descrizione_sicura(strumento: &str, dettaglio: &str, cartella: &Path) -> String {
    match strumento.to_ascii_lowercase().as_str() {
        "bash" | "bashoutput" | "shell" | "exec" | "sh" | "zsh" | "powershell" => {
            for parola in shlex::Shlex::new(dettaglio) {
                let programma = parola.split([';', '&', '|', '>', '<']).next().unwrap_or_default();
                if let Some((chiave, valore)) = programma.split_once('=') {
                    // Niente espansioni della shell: una parola successiva potrebbe essere un argomento.
                    if chiave.is_empty()
                        || !chiave.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        || valore.contains("$(")
                        || valore.contains('`')
                        || parola != programma
                    {
                        return String::new();
                    }
                    continue;
                }
                let nome = Path::new(programma).file_name().and_then(|n| n.to_str()).unwrap_or_default();
                return if nome.chars().all(|c| c.is_alphanumeric() || "._-+".contains(c)) { breve(nome, 120) } else { String::new() };
            }
            String::new()
        }
        "read" | "write" | "edit" | "multiedit" | "notebookedit" | "glob" | "grep" => {
            let p = Path::new(dettaglio);
            let relativo = p.strip_prefix(cartella).unwrap_or(p);
            if relativo.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
                return String::new();
            }
            percorso_breve(&relativo.to_string_lossy(), 120)
        }
        _ => String::new(),
    }
}

/// Ora del luogo alla data della decisione, UTC dove non è disponibile.
fn orario(quando: u64) -> String {
    #[cfg(unix)]
    {
        let t = quando as libc::time_t;
        let mut tm = std::mem::MaybeUninit::<libc::tm>::uninit();
        // SAFETY: localtime_r inizializza tm se restituisce un puntatore non nullo.
        if !unsafe { libc::localtime_r(&t, tm.as_mut_ptr()) }.is_null() {
            let tm = unsafe { tm.assume_init() };
            return format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
        }
    }
    format!("{:02}:{:02}", quando / 3600 % 24, quando / 60 % 60)
}

fn messaggio(v: &VoceDecisione, nuova: &str) -> String {
    let oggetto = match &v.tipo {
        TipoDecisione::Permesso { strumento, .. } => format!("permesso per {strumento}"),
        TipoDecisione::Discussione { progetto } => format!("discussione con {progetto}"),
        TipoDecisione::Deploy { comando } => format!("deploy {comando}"),
        TipoDecisione::Mockup { domanda, .. } => domanda.clone(),
        TipoDecisione::Domanda { domande } => domande.iter().map(|(d, _)| d.as_str()).collect::<Vec<_>>().join(" · "),
    };
    let mut testo = format!(
        "L'utente ha rivisto la decisione delle {} su «{}»: prima «{}», ora sceglie «{}». Valuta l'impatto e, se ha senso, procedi per la nuova via; se non è più possibile spiegalo.",
        orario(v.quando),
        breve(&oggetto, 300),
        breve(&v.esito, 160),
        breve(nuova, 160)
    );
    if matches!(v.tipo, TipoDecisione::Permesso { .. } | TipoDecisione::Discussione { .. }) {
        testo.push_str(" Questa non è un'autorizzazione: se devi rifare l'azione, chiedi di nuovo il permesso come sempre.");
    }
    testo
}

/// Legge la domanda ancora aperta. Solo una risposta riuscita farà scrivere la voce.
pub(crate) fn prepara(st: &Condiviso, r: &Richiesta) -> Option<VoceDecisione> {
    let mut foto = None;
    let (id, tipo, esito) = match r {
        Richiesta::RispondiPermesso { richiesta, .. } | Richiesta::ConsentiLetto { richiesta, .. } => {
            let aperte = blocca(&st.richieste);
            let (id, TipoRichiesta::Permesso { strumento, .. }, descrizione) = aperte.per_decisione(*richiesta)? else { return None };
            let tipo = TipoDecisione::Permesso { strumento: strumento.clone(), descrizione: descrizione.to_owned() };
            let nega = matches!(r, Richiesta::RispondiPermesso { consenti: false, .. });
            (id, tipo, if nega { "negato" } else { "consentito" }.to_owned())
        }
        Richiesta::RispondiDomanda { richiesta, risposte } => {
            let aperte = blocca(&st.richieste);
            let (id, TipoRichiesta::Domanda { domande }, _) = aperte.per_decisione(*richiesta)? else { return None };
            if domande.len() != risposte.len() {
                return None;
            }
            let domande = domande.iter().map(|d| (d.testo.clone(), d.opzioni.clone())).collect();
            let esito = risposte.iter().map(|s| breve(&crate::richieste::pulito(s), 120)).collect::<Vec<_>>().join(" · ");
            (id, TipoDecisione::Domanda { domande }, esito)
        }
        Richiesta::RispondiMockup { mockup, esito, foto: nome } => {
            let (azione, variante) = match esito {
                EsitoMockup::Rimandato => return None,
                EsitoMockup::Approvato { variante } => ("Approvato", variante),
                EsitoMockup::Modifica { variante, .. } => ("Modifica", variante),
            };
            let m = blocca(&st.mockup).info().into_iter().find(|m| m.mockup == *mockup)?;
            foto = nome.clone();
            let tipo = TipoDecisione::Mockup { domanda: m.domanda, varianti: m.varianti };
            let scelta = crate::mockup::pulito(variante, 60, false);
            (m.id, tipo, format!("{azione} «{scelta}»"))
        }
        Richiesta::ConfermaDiscussione { discussione, si } => {
            let info = blocca(&st.discussioni).info(*discussione)?;
            let tipo = TipoDecisione::Discussione { progetto: info.progetto };
            (info.da, tipo, if *si { "accettata" } else { "rifiutata" }.to_owned())
        }
        Richiesta::RispondiDeploy { deploy, si } => {
            let info = blocca(&st.deploy).info(*deploy)?;
            return voce_deploy(st, &info, if *si { "consentito" } else { "negato" }, "");
        }
        _ => return None,
    };
    voce(st, id, tipo, esito, foto)
}

pub(crate) fn voce_deploy(st: &Condiviso, info: &protocollo::InfoDeploy, esito: &str, provenienza: &str) -> Option<VoceDecisione> {
    let v = voce(st, info.id, TipoDecisione::Deploy { comando: info.comando.clone() }, esito.into(), None)?;
    Some(VoceDecisione { provenienza: provenienza.into(), ..v })
}

fn voce(st: &Condiviso, id: u64, tipo: TipoDecisione, esito: String, foto: Option<String>) -> Option<VoceDecisione> {
    let s = st.trova(id)?;
    Some(VoceDecisione {
        n: 0,
        quando: adesso(),
        sessione: id,
        nome: s.nome.clone(),
        cartella: s.cartella.to_string_lossy().into_owned(),
        tipo,
        esito,
        provenienza: String::new(),
        foto,
        rivede: None,
    })
}

pub(crate) fn registra(st: &Condiviso, voce: VoceDecisione) -> io::Result<u64> {
    let mut registro = blocca(&st.decisioni);
    let voce = registro.aggiungi(voce)?;
    let n = voce.n;
    st.ordina(Ordine::Tutti(Evento::DecisioneRegistrata { voce: Box::new(voce) }));
    Ok(n)
}

pub(crate) struct Consegna {
    id: u64,
    cartella: PathBuf,
    testo: String,
    voce: u64,
}

/// Controlla il progetto anche durante la ripresa. In standby la consegna aspetta.
fn destinataria(st: &Condiviso, id: u64, cartella: &Path) -> Result<Option<Arc<Sessione>>, &'static str> {
    let standby = blocca(&st.standby);
    let (attuale, viva) = if let Some(v) = standby.get(&id) {
        (v.sessione.cartella.clone(), None)
    } else {
        let s = st.tutte().into_iter().find(|s| s.id == id && !s.uscita() && !s.libera)
            .ok_or("La sessione non esiste più. Puoi solo consultare la decisione.")?;
        (s.cartella.clone(), Some(s))
    };
    drop(standby);
    if !server::stessa_cartella(&attuale, cartella) {
        return Err(SESSIONE_CAMBIATA);
    }
    Ok(viva)
}

/// Rivedere una scelta accoda solo un messaggio, senza riaprire richieste né dare permessi.
pub(crate) fn rivedi(st: &Condiviso, voce: u64, nuova: String, provenienza: String) -> Result<(), String> {
    let v = blocca(&st.decisioni).da_rivedere(voce)?;
    let id = v.sessione;
    let cartella = PathBuf::from(&v.cartella);
    let sospesa = destinataria(st, id, &cartella)
        .inspect_err(|e| protocollo::nota!("decisione {voce}, revisione rifiutata per la sessione {id}: {e}"))?
        .is_none();
    if !v.alternative().contains(&nuova) {
        return Err("Scegli una delle alternative diverse dalla scelta originale.".into());
    }
    let testo = messaggio(&v, &nuova);
    let fatto = format!("l'utente ha rivisto una decisione: prima {}, ora {}", breve(&v.esito, 60), breve(&nuova, 60));
    let nome = v.nome.clone();
    let rivista = VoceDecisione { quando: adesso(), esito: nuova, provenienza, rivede: Some(voce), foto: None, ..v };
    {
        let mut coda = blocca(&st.revisioni_da_consegnare);
        let n = registra(st, rivista).map_err(|e| format!("Revisione non registrata: {e}"))?;
        coda.push(Consegna { id, cartella, testo, voce: n });
    }
    if sospesa && blocca(&st.coord).id.is_some() {
        blocca(&st.avvisi).aggiungi(format!("s{id:02} «{nome}»: {fatto}"));
    } else {
        server::fatto(st, id, &fatto);
    }
    Ok(())
}

/// Una consegna per sessione e per giro, in ordine. Il testo resta in coda finché parte Invio.
pub(crate) fn consegna_revisioni(st: &Arc<Condiviso>) {
    let mut coda = blocca(&st.revisioni_da_consegnare);
    if coda.is_empty() {
        return;
    }
    let mut viste = std::collections::HashSet::new();
    coda.retain(|c| {
        let id = c.id;
        if !viste.insert(id) {
            return true;
        }
        let s = match destinataria(st, id, &c.cartella) {
            Ok(Some(s)) => s,
            Ok(None) => return true,
            Err(e) => {
                viste.remove(&id);
                protocollo::nota!("revisione {} non consegnata alla sessione {id}: {e}", c.voce);
                return false;
            }
        };
        if !server::libera_per_prompt(st, &s) || !blocca(&st.consegne_domande).insert(id) {
            return true;
        }
        let (st, voce, testo, cartella) = (st.clone(), c.voce, c.testo.clone(), c.cartella.clone());
        std::thread::spawn(move || {
            let libera = || !server::in_standby(&st, id) && server::stessa_cartella(&s.cartella, &cartella) && server::libera_per_prompt(&st, &s);
            if s.consegna(&testo, libera, Duration::from_millis(400)) {
                blocca(&st.revisioni_da_consegnare).retain(|c| c.voce != voce);
            }
            blocca(&st.consegne_domande).remove(&id);
        });
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const ORA: u64 = 10_000_000;

    fn voce(quando: u64, sessione: u64) -> VoceDecisione {
        VoceDecisione {
            n: 0,
            quando,
            sessione,
            nome: "Sito".into(),
            cartella: "/tmp/sito".into(),
            tipo: TipoDecisione::Permesso { strumento: "Bash".into(), descrizione: "cargo".into() },
            esito: "negato".into(),
            provenienza: "Mac".into(),
            foto: None,
            rivede: None,
        }
    }

    #[test]
    fn jsonl_privato_riprende_il_numero_anche_dopo_una_riga_spezzata() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("decisioni.jsonl");
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        assert_eq!(r.aggiungi(voce(ORA, 1)).unwrap().n, 1);
        #[cfg(unix)]
        assert_eq!(sistema::file::bit(&file), 0o600);
        fs::OpenOptions::new().append(true).open(&file).unwrap().write_all(b"rotta\n\xff{").unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        assert_eq!(r.aggiungi(voce(ORA, 2)).unwrap().n, 2);
        let r = Registro::apri(d.path(), ORA).unwrap();
        assert_eq!(r.elenco(None, None, "", 10).iter().map(|v| v.n).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(fs::read_to_string(file).unwrap().lines().count(), 2);
    }

    #[test]
    fn potatura_all_avvio_e_al_giro_successivo_conserva_il_confine_e_i_permessi() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("decisioni.jsonl");
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        r.aggiungi(voce(ORA - 90 * 86_400 - 1, 1)).unwrap();
        r.aggiungi(voce(ORA - 90 * 86_400, 2)).unwrap();
        r.aggiungi(voce(ORA, 3)).unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 2);
        r.pota(ORA + 86_400).unwrap();
        #[cfg(unix)]
        assert_eq!(sistema::file::bit(&file), 0o600);
        let unica: VoceDecisione = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        assert_eq!(unica.n, 3);
        assert!(r.elenco(None, Some(2), "", 10).is_empty());
    }

    #[test]
    fn potatura_fallita_all_avvio_conserva_le_voci_lette() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        let prima = r.aggiungi(voce(ORA, 1)).unwrap();
        // L'ultima voce è scaduta, ma il suo numero non si può scrivere.
        fs::create_dir(d.path().join("decisioni.ultimo")).unwrap();
        let mut r = Registro::apri(d.path(), ORA + DURATA + 1).unwrap();
        assert_eq!(r.elenco(None, None, "", 10), [prima]);
        assert_eq!(r.aggiungi(voce(ORA + DURATA + 1, 2)).unwrap().n, 2);
    }

    #[test]
    fn dopo_la_potatura_completa_non_riusa_un_numero_al_riavvio() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        r.aggiungi(voce(ORA, 1)).unwrap();
        r.pota(ORA + 91 * 86_400).unwrap();
        let mut r = Registro::apri(d.path(), ORA + 91 * 86_400).unwrap();
        assert!(r.elenco(None, None, "", 10).is_empty());
        assert_eq!(r.aggiungi(voce(ORA + 91 * 86_400, 2)).unwrap().n, 2);
    }

    #[test]
    fn anche_con_molte_varianti_il_messaggio_entra_in_una_riga_del_protocollo() {
        let d = tempfile::tempdir().unwrap();
        let mut file = fs::File::create(d.path().join("decisioni.jsonl")).unwrap();
        let mut v = voce(ORA, 1);
        v.tipo = TipoDecisione::Mockup {
            domanda: "🌻".repeat(200),
            varianti: (0..8)
                .map(|i| protocollo::Variante { nome: format!("{i}{}", "🌻".repeat(59)), url: format!("http://localhost/{}", "🌻".repeat(183)) })
                .collect(),
        };
        for n in 1..=500 {
            v.n = n;
            writeln!(file, "{}", serde_json::to_string(&v).unwrap()).unwrap();
        }
        drop(file);
        let r = Registro::apri(d.path(), ORA).unwrap();
        let voci = r.elenco(None, None, "", 500);
        assert_eq!(voci[0].n, 500);
        assert!(serde_json::to_vec(&Evento::Decisioni { voci }).unwrap().len() < protocollo::RIGA_MAX);
    }

    #[test]
    fn ultime_cinquecento_dopo_i_filtri() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        for i in 1..=503 {
            r.aggiungi(voce(ORA + i, 1 + i % 2)).unwrap();
        }
        let v = r.elenco(None, None, "", 900);
        assert_eq!((v.len(), v[0].n, v[499].n), (500, 503, 4));
        let v = r.elenco(Some(ORA + 500), Some(1), "baSH", 10);
        assert_eq!(v.iter().map(|v| v.n).collect::<Vec<_>>(), [502, 500]);
        assert_eq!(r.elenco(None, None, "nega", 1)[0].n, 503);
        assert!(r.elenco(None, None, "inesistente", 1).is_empty());
    }

    #[test]
    fn di_un_comando_resta_solo_il_programma() {
        let cartella = Path::new("/progetto");
        for s in ["Bash", "BashOutput", "shell", "exec"] {
            assert_eq!(
                descrizione_sicura(s, r#"API_KEY=sk-abc X="due parole" /usr/bin/curl -H "Authorization: Bearer xyz" https://esempio.com"#, cartella),
                "curl"
            );
        }
        assert_eq!(descrizione_sicura("Bash", "ls;echo riservato", cartella), "ls");
        assert_eq!(descrizione_sicura("Bash", "ls;X=valore riservato", cartella), "ls");
        assert_eq!(descrizione_sicura("Bash", "X=$(echo riservato qui) ls", cartella), "");
        assert_eq!(descrizione_sicura("Bash", "X=valore", cartella), "");
        assert_eq!(descrizione_sicura("WebFetch", "https://esempio.com", cartella), "");
    }

    #[test]
    fn dei_file_resta_solo_il_percorso_nel_progetto() {
        let cartella = Path::new("/progetto");
        for s in ["Read", "Write", "Edit", "MultiEdit", "NotebookEdit", "Glob", "Grep"] {
            assert_eq!(descrizione_sicura(s, "/progetto/src/lib.rs", cartella), "src/lib.rs");
            assert_eq!(descrizione_sicura(s, "../privato", cartella), "");
            assert_eq!(descrizione_sicura(s, "/progetto2/privato", cartella), "");
            assert_eq!(descrizione_sicura(s, &"à".repeat(130), cartella).chars().count(), 120);
        }
        let input = serde_json::json!({"pattern": "riservato", "path": "src", "content": "nascosto"});
        assert_eq!(descrizione_hook("Grep", &input, cartella), "src");
        assert_eq!(descrizione_hook("Glob", &serde_json::json!({"pattern": "riservato"}), cartella), "");
        assert_eq!(descrizione_hook("Write", &input, cartella), "");
        assert_eq!(descrizione_sicura("Edit", "crates/finestra/src/decisioni_vista.rs", cartella), "crates/finestra/src/decisioni_vista.rs");
    }

    #[test]
    fn oscura_anche_segreti_brevi_virgolettati_e_con_prefisso() {
        assert_eq!(oscura("colore=blu API_KEY=rosso, pwd: verde"), "colore=blu API_KEY=…, pwd: …");
        for s in [
            "Authorization: Bearer nascosto",
            "Bearer nascosto",
            "token = 'valore nascosto'",
            "secret:nascosto",
            r#"{"password": "un valore nascosto"}"#,
            "pass=nascosto",
            "api:nascosto",
            "foo_key=nascosto",
            "sk-nascosto",
            "ghp_nascosto",
            "0123456789abcdef01234567",
            "A+b/C+d/E+f/G+h/I+j/K+l=",
        ] {
            let pulita = oscura(s);
            assert!(pulita.contains('…') && !pulita.contains("nascosto"), "{pulita}");
        }
        assert_eq!(oscura("Mantieni l’opzione A"), "Mantieni l’opzione A");
    }

    #[test]
    fn oscuramento_su_tutti_i_campi_anche_quando_si_salva_una_revisione() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registro::apri(d.path(), ORA).unwrap();
        let mut v = voce(ORA, 1);
        v.rivede = Some(6);
        v.nome = "privato token=riservato".into();
        v.cartella = "/dev/ghp_riservato".into();
        v.esito = "pass=riservato".into();
        v.provenienza = "telefono «auth:riservato»".into();
        v.foto = Some("sk-riservato.png".into());
        v.tipo = TipoDecisione::Mockup {
            domanda: "Colore? API_KEY=riservato".into(),
            varianti: vec![protocollo::Variante { nome: "pwd=riservato".into(), url: "http://localhost/sk-riservato?x=riservato".into() }],
        };
        let scritta = r.aggiungi(v).unwrap();
        let file = fs::read_to_string(d.path().join("decisioni.jsonl")).unwrap();
        assert!(!file.contains("riservato"));
        assert_eq!(scritta, serde_json::from_str::<VoceDecisione>(&file).unwrap());
        assert_eq!(scritta.foto, None);
        assert_eq!(scritta.provenienza, "telefono «auth:…»");
    }

    #[test]
    fn solo_url_locali_senza_parametri_o_frammento() {
        let cartella = Path::new("/progetto");
        assert_eq!(url_sicuro("http://localhost:3000/home?codice=prova#dati", cartella), "http://localhost:3000/home");
        assert_eq!(url_sicuro("http://localhost/pagine/tema/notte", cartella), "http://localhost/pagine/tema/notte");
        assert_eq!(url_sicuro("https://esempio.com/", cartella), "");
        assert_eq!(url_sicuro("data:text/html,testo", cartella), "");
        assert!(url_sicuro(&format!("http://[::1]/{}", "È".repeat(300)), cartella).chars().count() <= 200);
    }

    #[cfg(unix)]
    fn in_standby(st: &Condiviso, cartella: PathBuf) {
        let sessione = crate::stato_file::SessioneSalvata { id: 1, cartella, ..Default::default() };
        blocca(&st.standby).insert(1, crate::stato_file::InStandby { sessione, ..Default::default() });
    }

    #[cfg(unix)]
    #[test]
    fn revisione_dopo_il_riavvio_non_scambia_un_percorso_oscurato_o_tagliato_per_quello_vero() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registro::apri(d.path(), adesso()).unwrap();
        for cartella in ["/sito/ghp_riservato".into(), "/sito".repeat(65)] {
            r.aggiungi(VoceDecisione { cartella, ..voce(adesso(), 1) }).unwrap();
        }
        let cu = server::custode_di_prova(d.path());
        let st = &cu.st;
        let voci = blocca(&st.decisioni).elenco(None, None, "", 10);
        assert_eq!(voci.len(), 2);
        assert_eq!(voci[1].cartella, "/sito/…");
        for v in voci {
            in_standby(st, v.cartella.into());
            assert!(rivedi(st, v.n, "consentito".into(), "Mac".into()).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn revisione_rifiutata_se_id_di_un_altro_progetto_anche_in_standby() {
        let d = tempfile::tempdir().unwrap();
        let cu = server::custode_di_prova(d.path());
        let st = &cu.st;
        // Entrambi i nomi si oscurano nello stesso modo nel registro.
        let prima = d.path().join("a".repeat(24));
        let altra = d.path().join("b".repeat(24));
        fs::create_dir(&prima).unwrap();
        fs::create_dir(&altra).unwrap();
        let v = VoceDecisione { cartella: prima.to_string_lossy().into_owned(), ..voce(adesso(), 1) };
        let n = registra(st, v).unwrap();
        in_standby(st, altra);
        let prova = || {
            let errore = rivedi(st, n, "consentito".into(), "Mac".into()).unwrap_err();
            assert!(errore.contains("La sessione non è più quella della decisione"));
            assert!(blocca(&st.revisioni_da_consegnare).is_empty());
            assert_eq!(blocca(&st.decisioni).elenco(None, None, "", 10).len(), 1);
        };
        prova();
        server::riprendi_standby(st, 1, None).unwrap().unwrap();
        prova();
    }

    #[cfg(unix)]
    #[test]
    fn revisione_in_coda_cade_se_alla_ripresa_la_cartella_e_cambiata() {
        let d = tempfile::tempdir().unwrap();
        let cu = server::custode_di_prova(d.path());
        let st = &cu.st;
        let alias = d.path().join("a".repeat(24));
        std::os::unix::fs::symlink(d.path(), &alias).unwrap();
        let v = VoceDecisione { cartella: alias.to_string_lossy().into_owned(), ..voce(adesso(), 1) };
        let n = registra(st, v).unwrap();
        in_standby(st, d.path().into());
        rivedi(st, n, "consentito".into(), "Mac".into()).unwrap();
        consegna_revisioni(st);
        assert_eq!(blocca(&st.revisioni_da_consegnare).len(), 1);
        let altra = d.path().join("altra");
        fs::create_dir(&altra).unwrap();
        in_standby(st, altra);
        server::riprendi_standby(st, 1, None).unwrap().unwrap();
        consegna_revisioni(st);
        assert!(blocca(&st.revisioni_da_consegnare).is_empty());
    }

    #[test]
    fn revisione_in_una_riga_senza_segreti_o_nuove_autorizzazioni() {
        let mut v = voce(ORA, 1);
        let testo = messaggio(&v, "consentito");
        assert!(testo.contains("su «permesso per Bash»: prima «negato», ora sceglie «consentito»"));
        assert!(testo.contains("Questa non è un'autorizzazione"));
        v.tipo = TipoDecisione::Discussione { progetto: "Prova".into() };
        v.esito = "accettata".into();
        let testo = messaggio(&v, "rifiutata");
        assert!(testo.contains("discussione con Prova") && testo.contains("chiedi di nuovo il permesso"));
        v.tipo = TipoDecisione::Domanda { domande: vec![("Chi?\nkey=nascosto".into(), vec![])] };
        v.esito = "A".into();
        let testo = messaggio(&v, "B");
        assert!(testo.contains("Chi?") && testo.contains("prima «A», ora sceglie «B»"));
        assert!(!testo.contains(['\n', '\r']) && !testo.contains("nascosto") && !testo.contains("autorizzazione"));
        let orario = testo.split_once("delle ").unwrap().1.split_whitespace().next().unwrap();
        assert_eq!(orario.len(), 5);
        assert_eq!(&orario[2..3], ":");
    }
}
