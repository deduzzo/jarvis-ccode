//! Le schede delle sessioni: compito, attività, consiglio e tag dal coordinatore; ultimo prompt
//! e ultimo strumento dagli hook, per quando il coordinatore non c'è.

use protocollo::{CambioScheda, Scheda};
use std::collections::HashMap;

pub const TESTO_MAX: usize = 300;
pub const TAG_MAX: usize = 8;
pub const TAG_LUNGO: usize = 24;

#[derive(Default)]
pub struct Schede {
    schede: HashMap<u64, Scheda>,
    /// Le sessioni il cui turno in corso non l'ha aperto l'utente.
    automatici: std::collections::HashSet<u64>,
}

impl Schede {
    /// Applica un cambio del coordinatore e restituisce la scheda nuova.
    pub fn aggiorna(&mut self, id: u64, c: &CambioScheda) -> Scheda {
        let k = self.schede.entry(id).or_default();
        for (campo, nuovo) in [(&mut k.compito, &c.compito), (&mut k.attivita, &c.attivita), (&mut k.consiglio, &c.consiglio)] {
            if let Some(n) = nuovo {
                *campo = riga(n, TESTO_MAX);
            }
        }
        if let Some(t) = &c.tag {
            let mut tag: Vec<String> = Vec::new();
            for x in t {
                let x = riga(x, TAG_LUNGO).to_lowercase();
                if !x.is_empty() && !tag.contains(&x) && tag.len() < TAG_MAX {
                    tag.push(x);
                }
            }
            k.tag = tag;
        }
        k.clone()
    }

    /// Dagli hook: prompt dell'utente e strumento usato. `Some` se la scheda è cambiata.
    pub fn dagli_hook(&mut self, id: u64, evento: &serde_json::Value) -> Option<Scheda> {
        let campo = |k: &str| evento.get(k).and_then(serde_json::Value::as_str);
        let (dove, valore) = match campo("hook_event_name")? {
            "UserPromptSubmit" => (0, riga(crate::aspetta::senza_involucro(campo("prompt")?), TESTO_MAX)),
            // Solo il nome dello strumento: i suoi argomenti possono contenere dati dell'utente.
            "PreToolUse" => (1, riga(campo("tool_name")?, 80)),
            "Stop" => return self.fine_turno(id, campo("last_assistant_message")?),
            _ => return None,
        };
        let automatico = dove == 0 && campo("prompt").is_some_and(crate::aspetta::prompt_automatico);
        if dove == 0 {
            if automatico { self.automatici.insert(id) } else { self.automatici.remove(&id) };
        }
        let k = self.schede.entry(id).or_default();
        let risposto = dove == 0 && !automatico && !std::mem::take(&mut k.aspetta).is_empty();
        // Un turno nuovo: il consiglio riguardava quello di prima.
        let superato = dove == 0 && !std::mem::take(&mut k.consiglio).is_empty();
        let c = if dove == 0 { &mut k.ultimo_prompt } else { &mut k.ultimo_strumento };
        let nuovo = *c != valore && !valore.is_empty();
        if nuovo {
            *c = valore;
        }
        (nuovo || superato || risposto).then(|| k.clone())
    }

    /// Un turno aperto da un programma che non chiede niente lascia aperta la domanda di prima:
    /// l'utente non ha ancora risposto.
    fn fine_turno(&mut self, id: u64, risposta: &str) -> Option<Scheda> {
        let chiede = crate::aspetta::cosa_chiede(risposta);
        if chiede.is_none() && self.automatici.contains(&id) {
            return None;
        }
        self.metti_attesa(id, chiede.unwrap_or_default())
    }

    /// L'utente non deve più rispondere.
    pub fn togli_attesa(&mut self, id: u64) -> Option<Scheda> {
        self.metti_attesa(id, String::new())
    }

    fn metti_attesa(&mut self, id: u64, testo: String) -> Option<Scheda> {
        if testo.is_empty() && !self.schede.contains_key(&id) {
            return None;
        }
        let k = self.schede.entry(id).or_default();
        (k.aspetta != testo).then(|| {
            k.aspetta = testo;
            k.clone()
        })
    }

    /// La sessione aspetta una decisione chiesta nel testo.
    pub fn aspetta(&self, id: u64) -> bool {
        self.di(id).is_some_and(|k| !k.aspetta.is_empty())
    }

    pub fn di(&self, id: u64) -> Option<&Scheda> {
        self.schede.get(&id)
    }

    pub fn metti(&mut self, id: u64, s: Scheda) {
        self.schede.insert(id, s);
    }

    pub fn togli(&mut self, id: u64) {
        self.schede.remove(&id);
        self.automatici.remove(&id);
    }

    pub fn tutte(&self) -> impl Iterator<Item = (&u64, &Scheda)> {
        self.schede.iter()
    }
}

/// Caratteri che non si vedono ma cambiano il testo: direzionali, a larghezza zero, BOM,
/// trattino morbido. Quello che l'utente legge deve essere quello che parte.
pub fn invisibile(c: char) -> bool {
    matches!(c,
        // Formato (Cf), separatori di riga e paragrafo (Zl, Zp), uniti invisibili.
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{0600}'..='\u{0605}' | '\u{06DD}' | '\u{070F}' | '\u{08E2}'
        | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}'
        | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
        | '\u{110BD}' | '\u{110CD}' | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
        // Tag, selettori di variante supplementari, uso privato e piani non assegnati.
        | '\u{E0000}'..='\u{E0FFF}' | '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

/// Una riga sola, senza caratteri di controllo né direzionali, al più `max` caratteri.
pub fn riga(s: &str, max: usize) -> String {
    let pulito: String = s
        .chars()
        .map(|c| if c == '\n' || c == '\t' || c == '\r' { ' ' } else { c })
        .filter(|c| !c.is_control() && !invisibile(*c))
        .collect();
    pulito.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scheda_dal_coordinatore() {
        let mut s = Schede::default();
        let c = CambioScheda {
            compito: Some("  rifare il login\\n\u{1b}[31m ".into()),
            consiglio: Some("x".repeat(900)),
            tag: Some(vec!["web".into(), " Web ".into(), "".into(), "api\n".into(), "a".repeat(40)]),
            ..Default::default()
        };
        let k = s.aggiorna(4, &c);
        assert_eq!(k.compito, "rifare il login\\n[31m");
        assert_eq!(k.consiglio.chars().count(), TESTO_MAX);
        assert_eq!(k.tag, vec!["web".to_string(), "api".into(), "a".repeat(TAG_LUNGO)]);
        // Un cambio parziale lascia il resto.
        let k = s.aggiorna(4, &CambioScheda { attivita: Some("test".into()), ..Default::default() });
        assert_eq!((k.compito.as_str(), k.attivita.as_str()), ("rifare il login\\n[31m", "test"));
        let molti: Vec<String> = (0..20).map(|i| format!("t{i}")).collect();
        assert_eq!(s.aggiorna(4, &CambioScheda { tag: Some(molti), ..Default::default() }).tag.len(), TAG_MAX);
    }

    #[test]
    fn scheda_dagli_hook() {
        let mut s = Schede::default();
        let p = s.dagli_hook(2, &json!({"hook_event_name": "UserPromptSubmit", "prompt": "aggiungi i test\nper favore"})).unwrap();
        assert_eq!(p.ultimo_prompt, "aggiungi i test per favore");
        let t = s.dagli_hook(2, &json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "rm -rf x"}})).unwrap();
        assert_eq!(t.ultimo_strumento, "Bash");
        assert_eq!(t.ultimo_prompt, "aggiungi i test per favore");
        assert!(s.dagli_hook(2, &json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})).is_none(), "uguale: niente");
        assert!(s.dagli_hook(2, &json!({"hook_event_name": "Stop"})).is_none());
        // Il consiglio vale fino al prossimo prompt, anche se è uguale all'ultimo.
        s.aggiorna(2, &CambioScheda { consiglio: Some("verifica la CI".into()), ..Default::default() });
        assert!(s.dagli_hook(2, &json!({"hook_event_name": "PreToolUse", "tool_name": "Read"})).unwrap().consiglio == "verifica la CI");
        let p = s.dagli_hook(2, &json!({"hook_event_name": "UserPromptSubmit", "prompt": "aggiungi i test\nper favore"})).unwrap();
        assert_eq!(p.consiglio, "");
    }

    #[test]
    fn la_domanda_nel_testo_resta_finche_risponde_l_utente() {
        let mut s = Schede::default();
        let prompt = |p: &str| json!({"hook_event_name": "UserPromptSubmit", "prompt": p});
        let stop = |t: &str| json!({"hook_event_name": "Stop", "last_assistant_message": t});
        s.dagli_hook(3, &prompt("correggi"));
        assert_eq!(s.dagli_hook(3, &stop("Corretto.\n\nPubblico?")).unwrap().aspetta, "Pubblico?");
        // Un messaggio di un'altra istanza apre un turno, ma all'utente resta da rispondere.
        s.dagli_hook(3, &prompt("[Jarvis CCode] Domanda 4 dalla sessione 1"));
        assert!(s.aspetta(3));
        assert!(s.dagli_hook(3, &stop("Risposto.")).is_none() && s.aspetta(3));
        assert_eq!(s.dagli_hook(3, &prompt("sì")).unwrap().aspetta, "");
        assert!(s.dagli_hook(3, &stop("Pubblicato.")).is_none());
        s.dagli_hook(3, &stop("Fatto. Procedo?"));
        assert_eq!(s.togli_attesa(3).unwrap().aspetta, "");
        assert!(s.togli_attesa(3).is_none() && s.togli_attesa(99).is_none());
    }

    #[test]
    fn invisibili_tolti() {
        let t = "a\u{E0041}\u{FE0F}\u{3164}\u{E000}\u{2028}\u{115F}\u{1D173}\u{F0001}b è ✓";
        assert_eq!(riga(t, 100), "ab è ✓");
    }
}
