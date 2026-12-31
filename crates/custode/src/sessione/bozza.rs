//! Testo da restituire alla persona all'uscita. Conserviamo anche gli incolla che
//! l'agente mostra abbreviati. Completamenti e cronologia interni alla PTY non sono
//! testo digitato e non sono ricostruibili in modo affidabile dallo schermo.

use super::{Sessione, blocca};
use crate::server::TASTI_MAX;
use protocollo::Sintesi;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

impl Sessione {
    /// Concedi all'hook un breve intervallo per annunciare il turno. Un comando
    /// locale o un Invio a vuoto non devono tenere il custode acceso per un minuto.
    pub(crate) fn invio_recente(&self) -> bool {
        self.bozza.load(Ordering::Acquire) && blocca(&self.consegna).bozza.invio_recente(Instant::now())
    }

    pub(super) fn accetta_bozza(&self) -> bool {
        !self.libera && matches!(blocca(&self.stato).sintesi(), Sintesi::AspettaPrompt | Sintesi::InProduzione)
    }

    /// Un comando locale (`/login`, `/model`) non apre un turno e nessun hook lo conferma: dopo
    /// l'Invio la riga è vuota, ma la sessione risulterebbe per sempre «con del testo».
    pub(crate) fn scorda_comando_locale(&self) {
        let c = blocca(&self.consegna);
        if c.bozza.inviata.is_some() && c.bozza.vuota() && !c.bozza.invio_recente(Instant::now()) {
            self.bozza.store(false, Ordering::Release);
        }
    }

    pub(crate) fn testo_bozza(&self) -> Option<String> {
        let c = blocca(&self.consegna);
        let b = &c.bozza;
        if b.vuota() {
            return None;
        }
        let mut testo = b.prima.clone();
        testo.extend(b.dopo.chars().rev());
        Some(testo)
    }
}

/// Il suffisso è rovesciato per spostare il cursore senza copiare la bozza a ogni tasto.
#[derive(Default)]
pub(super) struct Bozza {
    prima: String,
    dopo: String,
    inviata: Option<Instant>,
}

impl Bozza {
    fn invio_recente(&self, ora: Instant) -> bool {
        self.inviata.is_some_and(|t| ora.duration_since(t) < Duration::from_secs(2))
    }

    fn vuota(&self) -> bool {
        self.prima.is_empty() && self.dopo.is_empty()
    }

    /// Dopo Invio, il testo corrente è già quello del prompt successivo.
    pub(super) fn conferma(&mut self, da_jarvis: bool) -> bool {
        if !da_jarvis && self.inviata.take().is_none() {
            *self = Self::default();
        }
        !self.vuota()
    }

    fn inserisci(&mut self, c: char) {
        if self.prima.len() + self.dopo.len() + c.len_utf8() <= TASTI_MAX {
            self.prima.push(c);
        }
    }

    pub(super) fn incolla(&mut self, testo: &str) {
        for c in testo.replace("\r\n", "\n").replace('\r', "\n").chars() {
            if !c.is_control() || matches!(c, '\n' | '\t') {
                self.inserisci(c);
            }
        }
    }

    pub(super) fn tasti(&mut self, tasti: &[u8]) {
        // Le due codifiche delle frecce sono quelle di tasti_per della finestra.
        match tasti {
            b"\x1b[D" | b"\x1bOD" | b"\x02" => self.dopo.extend(self.prima.pop()),
            b"\x1b[C" | b"\x1bOC" | b"\x06" => self.prima.extend(self.dopo.pop()),
            b"\x1b[H" | b"\x1bOH" | b"\x01" => {
                self.dopo.extend(self.prima.chars().rev());
                self.prima.clear();
            }
            b"\x1b[F" | b"\x1bOF" | b"\x05" => {
                self.prima.extend(self.dopo.chars().rev());
                self.dopo.clear();
            }
            b"\x1b[3~" | b"\x04" => { self.dopo.pop(); }
            _ => {
                let Ok(testo) = std::str::from_utf8(tasti) else { return };
                for c in testo.chars() {
                    match c {
                        '\x1b' => break,
                        '\x08' | '\x7f' => { self.prima.pop(); }
                        '\x15' => self.prima.clear(),
                        '\x0b' => self.dopo.clear(),
                        '\x17' => {
                            let parola = self.prima.trim_end();
                            let n = parola.trim_end_matches(|c: char| !c.is_whitespace()).len();
                            self.prima.truncate(n);
                        }
                        '\r' => {
                            if !self.prima.trim().is_empty() || !self.dopo.trim().is_empty() {
                                self.inviata = Some(Instant::now());
                            }
                            self.prima.clear();
                            self.dopo.clear();
                        }
                        '\x03' => *self = Self::default(),
                        '\n' => self.inserisci('\n'),
                        c if !c.is_control() => self.inserisci(c),
                        _ => {}
                    }
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
mod prove {
    use super::*;
    use crate::server::{blocca, custode_di_prova};
    use serde_json::json;

    fn con_sessione(prova: impl FnOnce(&Sessione)) {
        let d = tempfile::tempdir().unwrap();
        let cu = custode_di_prova(d.path());
        let s = cu.st.apri(1, d.path(), &uuid::Uuid::new_v4().to_string(), false).unwrap();
        blocca(&cu.st.sessioni).push(s.clone());
        prova(&s);
    }

    #[test]
    fn mantiene_incolla_multiriga_anche_oltre_lo_schermo_senza_controlli() {
        con_sessione(|s| {
            blocca(&s.stato).applica(&json!({"hook_event_name":"UserPromptSubmit"}));
            let testo = "Anche più righe 🌊\n".repeat(900);
            assert!(s.incolla_persona(&format!("Caffè\r\n{testo}\x07\0")));
            assert_eq!(s.testo_bozza(), Some(format!("Caffè\n{testo}")));
            s.conferma_prompt();
            assert_eq!(s.testo_bozza(), None);
        });
    }

    #[test]
    fn recupera_il_testo_modificato_e_dimentica_una_riga_cancellata_o_inviata() {
        con_sessione(|s| {
            blocca(&s.stato).applica(&json!({"hook_event_name":"SessionStart"}));
            let tasti = |t: &str| assert!(s.tasti_persona(t.as_bytes().to_vec()));
            tasti("Più ì!");
            tasti("\x1b[D");
            tasti("\x7f");
            tasti("caffè");
            tasti("\x1b[3~");
            assert_eq!(s.testo_bozza().as_deref(), Some("Più caffè"));
            tasti("\x17");
            assert_eq!(s.testo_bozza().as_deref(), Some("Più "));
            tasti("\x15");
            assert_eq!(s.testo_bozza(), None);
            tasti("Già inviato\r");
            assert_eq!(s.testo_bozza(), None);
            tasti("Ancora qui");
            tasti("\x03");
            assert_eq!(s.testo_bozza(), None);
        });
    }

    #[test]
    fn non_registra_un_dialogo_o_tasti_prima_dello_stato_noto() {
        con_sessione(|s| {
            assert!(s.incolla_persona("prima dell’avvio"));
            blocca(&s.stato).applica(&json!({"hook_event_name":"PermissionRequest"}));
            assert!(s.tasti_persona(b"si".to_vec()));
            assert!(s.incolla_persona("altra risposta"));
            blocca(&s.stato).applica(&json!({"hook_event_name":"SessionStart"}));
            assert!(s.incolla_persona("la mia bozza"));
            assert_eq!(s.testo_bozza().as_deref(), Some("la mia bozza"));
        });
    }

    #[test]
    fn la_conferma_del_prompt_precedente_non_perde_la_nuova_bozza() {
        con_sessione(|s| {
            blocca(&s.stato).applica(&json!({"hook_event_name":"SessionStart"}));
            assert!(s.tasti_persona(b"Un lavoro\r".to_vec()));
            assert!(s.incolla_persona("Ancora da inviare"));
            s.conferma_prompt();
            assert_eq!(s.testo_bozza().as_deref(), Some("Ancora da inviare"));
            assert!(s.occupata());
        });
    }

    #[test]
    fn conta_solo_un_invio_con_testo_ancora_da_confermare() {
        con_sessione(|s| {
            blocca(&s.stato).applica(&json!({"hook_event_name":"SessionStart"}));
            s.bozza.store(true, Ordering::Release);
            assert!(s.tasti_persona(b"  \r".to_vec()));
            assert!(!s.invio_recente());
            assert!(s.incolla_persona("Avvia le prove"));
            assert!(!s.invio_recente());
            assert!(s.tasti_persona(b"\r".to_vec()));
            assert!(s.invio_recente());
            s.conferma_prompt();
            assert!(!s.invio_recente());
            assert!(s.tasti_persona(b"secondo\r".to_vec()));
            assert!(!s.invio_recente(), "con il flag spento Codex ha già preso in carico l'Invio");
        });
    }

    #[test]
    fn un_comando_locale_senza_hook_non_tiene_la_sessione_in_attesa() {
        let mut b = Bozza::default();
        b.tasti(b"/help\r");
        let ora = Instant::now();
        assert!(b.invio_recente(ora));
        assert!(!b.invio_recente(ora + Duration::from_secs(2)));
    }
}
