//! È il regista a chiudere per ibernazione. Fino alla fine restano pubblicate
//! anche le PTY già uscite: nessuna scheda sparisce e il coordinatore non riparte.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Il sistema può toglierci il tempo prima della scadenza. Anche l'aggiornamento
/// aspetta circa 10 s, di cui fino a 4 servono per terminare le PTY.
const ATTESA_SISTEMA: Duration = Duration::from_secs(5);
const ATTESA_UTENTE: Duration = Duration::from_secs(60);

/// Dati provvisori per ogni scrittura su disco durante l'attesa. Le interruzioni
/// precedenti, ancora da mostrare, restano distinte da quelle di questo arresto.
#[derive(Default)]
pub(crate) struct Fotografia {
    pub interrotte: BTreeSet<u64>,
    pub bozze: BTreeMap<u64, String>,
}

#[derive(Default)]
pub(super) struct Ibernazione {
    scadenza: Option<Instant>,
    sistema: bool,
    restano: Option<usize>,
}

impl Ibernazione {
    pub(super) fn chiedi(&mut self, ora: Instant, subito: bool, sistema: bool) {
        let durata = if subito { Duration::ZERO } else if sistema { ATTESA_SISTEMA } else { ATTESA_UTENTE };
        let fino = ora + durata;
        self.scadenza = Some(self.scadenza.map_or(fino, |s| s.min(fino)));
        self.sistema |= sistema;
    }

    pub(super) fn attiva(&self) -> bool {
        self.scadenza.is_some()
    }

    pub(super) fn avanzamento(&self) -> Option<Evento> {
        self.restano.map(|restano| Evento::Ibernazione { restano })
    }

    pub(super) fn passo(&mut self, st: &Condiviso, ora: Instant) -> Option<Evento> {
        let scadenza = self.scadenza?;
        let prima = self.restano.is_none();
        if prima {
            *blocca(&st.alla_chiusura) = Some(Fotografia::default());
        }
        let sessioni = st.tutte();
        let mut interrotte = BTreeSet::new();
        let mut restano = 0;
        for s in &sessioni {
            if s.libera || in_standby(st, s.id) {
                continue;
            }
            let sintesi = blocca(&s.stato).sintesi();
            // Una PTY appena aperta senza alcun turno non è un turno interrotto.
            // Un Invio già spedito, invece, può ancora aspettare il primo hook.
            if matches!(sintesi, Sintesi::InProduzione | Sintesi::AspettaTe) || s.prompt_in_attesa() || s.invio_recente() {
                interrotte.insert(s.id);
                if ora < scadenza && !s.uscita() {
                    restano += 1;
                }
            } else if sintesi == Sintesi::Sconosciuto
                && blocca(&st.alla_chiusura).as_ref().is_some_and(|f| f.interrotte.contains(&s.id))
            {
                // SessionEnd senza Stop: il turno in corso non si è concluso.
                interrotte.insert(s.id);
            }
        }
        let finita = restano == 0;
        if !finita && self.restano == Some(restano) && !st.schede_da_salvare.swap(false, Ordering::AcqRel) {
            return None;
        }
        let bozze = sessioni.iter().filter_map(|s| s.testo_bozza().map(|t| (s.id, t))).collect();
        *blocca(&st.alla_chiusura) = Some(Fotografia { interrotte: interrotte.clone(), bozze });
        if finita {
            st.congela_aperte();
        }
        // Salva prima di chiudere anche la prima sessione. Se il sistema ci
        // interrompe, i turni ancora in corso hanno già il segno sul disco.
        if let Err(e) = st.prova_salva() {
            let messaggio = format!("Non posso salvare le sessioni per l’ibernazione. {e}");
            protocollo::guaio!("{messaggio}");
            if prima && !self.sistema {
                *blocca(&st.alla_chiusura) = None;
                *blocca(&st.aperte_all_arresto) = None;
                *self = Self::default();
                return Some(Evento::IbernazioneFallita { messaggio });
            }
        }
        for s in sessioni {
            if (finita || !interrotte.contains(&s.id)) && !s.uscita() && !s.chiusa_da_noi.load(Ordering::Acquire) {
                s.chiudi();
            }
        }
        if self.restano.replace(restano) == Some(restano) { None } else { self.avanzamento() }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn ibernazione_fino_a_sessanta_secondi_anche_con_due_richieste() {
        let d = tempfile::tempdir().unwrap();
        let cu = custode_di_prova(d.path());
        let st = &cu.st;
        let s = st.apri(7, d.path(), &uuid::Uuid::new_v4().to_string(), false).unwrap();
        blocca(&st.sessioni).push(s.clone());
        blocca(&s.stato).applica(&serde_json::json!({"hook_event_name":"UserPromptSubmit"}));
        let mut attesa = Ibernazione::default();
        let ora = Instant::now();
        attesa.chiedi(ora, false, false);
        assert_eq!(attesa.passo(st, ora), Some(Evento::Ibernazione { restano: 1 }));
        attesa.chiedi(ora + Duration::from_secs(30), false, false);
        attesa.passo(st, ora + Duration::from_millis(59_999));
        assert!(!s.chiusa_da_noi.load(Ordering::Acquire));
        assert_eq!(attesa.passo(st, ora + Duration::from_secs(60)), Some(Evento::Ibernazione { restano: 0 }));
        assert!(s.chiusa_da_noi.load(Ordering::Acquire));
        let file = crate::stato_file::StatoFile::carica(&d.path().join("stato.json"));
        assert_eq!(file.interrotte, [7].into());
    }
}
