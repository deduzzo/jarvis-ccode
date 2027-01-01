//! Una sessione che chiude il turno chiedendo qualcosa nel testo («Procedo?») aspetta l'utente
//! quanto una con una domanda aperta, ma gli hook dicono solo che ha finito. Lo si capisce dalla
//! fine dell'ultima risposta.

const MAX: usize = 300;

/// Richieste senza punto interrogativo. Solo forme che si rivolgono all'utente: «se vuoi posso…» è
/// un'offerta e non ferma niente.
const FRASI: [&str; 40] = [
    "fammi sapere", "dimmi se", "dimmi quale", "dimmi quali", "dimmi come", "dimmi quando", "dimmi cosa", "dimmi che cosa",
    "aspetto il tuo", "aspetto la tua", "aspetto un tuo", "aspetto una tua", "aspetto che tu",
    "attendo il tuo", "attendo la tua", "attendo un tuo", "attendo una tua", "attendo conferma", "attendo istruzioni", "attendo che tu",
    "in attesa del tuo", "in attesa della tua", "in attesa di un tuo", "in attesa di una tua",
    "serve il tuo", "serve la tua", "serve un tuo", "serve una tua", "serve che tu", "ho bisogno che tu", "ho bisogno del tuo", "ho bisogno della tua",
    "decidi tu", "let me know", "waiting for your", "awaiting your", "please confirm", "need your", "tell me which", "tell me whether",
];

/// Che cosa chiede all'utente la fine della risposta, in una frase. `None`: non chiede niente.
pub fn cosa_chiede(risposta: &str) -> Option<String> {
    let blocchi = blocchi(risposta);
    let (ultimo, prima) = blocchi.split_last()?;
    let frasi_di = |b: &[String]| b.iter().flat_map(|r| frasi(r)).collect::<Vec<_>>();
    if let Some(f) = frasi_di(ultimo).iter().rev().find(|f| f.ends_with('?') || rivolta(f)) {
        return Some(crate::schede::riga(f, MAX));
    }
    // Dopo la domanda possono venire le alternative fra cui scegliere, un consiglio o una nota:
    // si guarda il paragrafo di testo più vicino, e vale solo se si chiude con la domanda.
    let testo = prima.iter().rev().take(3).find(|b| !b.iter().all(|r| voce(r)))?;
    let fine = testo.iter().rposition(|r| !voce(r))?;
    let f = frasi_di(&testo[..=fine]).pop().filter(|f| f.ends_with('?'))?;
    let inizio = f.to_lowercase();
    // «Perché succedeva?» introduce la spiegazione che segue.
    let retorica = ["perché ", "come mai ", "why "].iter().any(|p| inizio.starts_with(p));
    (!retorica && (ultimo.iter().all(|r| voce(r)) || f.chars().count() >= 30)).then(|| crate::schede::riga(&f, MAX))
}

/// Un prompt scritto da un programma (un'altra sessione, un avviso, un compito finito in
/// sottofondo): non è la risposta che la sessione aspettava dall'utente.
pub fn prompt_automatico(prompt: &str) -> bool {
    let p = senza_involucro(prompt);
    if p.starts_with("<task-notification") || p.starts_with("Jarvis CCode: risultano ancora attivi") {
        return true;
    }
    p.starts_with("[Jarvis CCode]") && !p.starts_with(crate::richieste::DOPO_RIAVVIO) && !p.starts_with("[Jarvis CCode] Mockup:")
}

/// Claude Code avvolge un testo incollato lungo in `<pasted_content id="…">`: qui serve com'era.
pub fn senza_involucro(prompt: &str) -> &str {
    let p = prompt.trim_start();
    match p.strip_prefix("<pasted_content").and_then(|r| r.split_once('>')) {
        Some((_, dentro)) => dentro.rsplit_once("</pasted_content").map_or(dentro, |(t, _)| t).trim(),
        None => p,
    }
}

/// Le righe di testo in paragrafi, senza blocchi di codice, codice in linea e righe di tabella.
fn blocchi(t: &str) -> Vec<Vec<String>> {
    let mut v: Vec<Vec<String>> = vec![vec![]];
    let mut codice = false;
    for r in t.lines() {
        let r = r.trim();
        if r.starts_with("```") || r.starts_with("~~~") {
            codice = !codice;
            continue;
        }
        if codice || r.starts_with('|') {
            continue;
        }
        let vuota = r.is_empty() || r.chars().all(|c| matches!(c, '-' | '*' | '_' | ' '));
        // Un titolo non è una domanda all'utente («## Perché?»).
        if vuota || r.starts_with('#') {
            if v.last().is_some_and(|b| !b.is_empty()) {
                v.push(vec![]);
            }
            continue;
        }
        v.last_mut().unwrap().push(senza_codice(r));
    }
    v.retain(|b| !b.is_empty());
    v
}

fn senza_codice(r: &str) -> String {
    let pari = r.matches('`').count().is_multiple_of(2);
    r.split('`').enumerate().map(|(i, p)| if pari && i % 2 == 1 { "…" } else { p }).collect::<String>().replace("**", "")
}

/// Una voce di elenco: «- a», «1. a», «A) a».
fn voce(r: &str) -> bool {
    if ["- ", "* ", "• "].iter().any(|s| r.starts_with(s)) {
        return true;
    }
    let (prima, _) = r.split_once(' ').unwrap_or((r, ""));
    prima.len() <= 4 && prima.ends_with(['.', ')', ':']) && prima.chars().next().is_some_and(char::is_alphanumeric)
}

/// Le frasi di una riga, col loro segno finale. Un «?» dentro un indirizzo non chiude una frase.
fn frasi(r: &str) -> Vec<String> {
    let c: Vec<char> = r.chars().collect();
    let mut v = Vec::new();
    let mut inizio = 0;
    for i in 0..c.len() {
        let dopo = c[i + 1..].iter().find(|x| !matches!(x, '*' | '_' | '"' | '»' | '”' | ')' | '\''));
        if matches!(c[i], '?' | '.' | '!') && dopo.is_none_or(|x| x.is_whitespace()) {
            v.push(c[inizio..=i].iter().collect());
            inizio = i + 1;
        }
    }
    v.push(c[inizio..].iter().collect());
    v.into_iter().map(|f: String| f.trim_start_matches(|x: char| !x.is_alphanumeric() && !matches!(x, '«' | '"' | '/' | '…')).trim_end().to_string())
        .filter(|f| f.chars().any(char::is_alphanumeric)).collect()
}

fn rivolta(f: &str) -> bool {
    let f = f.to_lowercase();
    FRASI.iter().any(|p| f.match_indices(p).any(|(i, _)| {
        let intera = f[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let negata = ["non ", "non mi ", "non ti ", "senza che ", "don't ", "no "].iter().any(|n| f[..i].ends_with(n));
        // «In attesa di un tuo messaggio» vuol dire soltanto che ha finito.
        let dopo = f[i + p.len()..].trim_start();
        let generica = ["messaggio", "prompt", "prossim"].iter().any(|g| dopo.starts_with(g));
        intera && !negata && !generica
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riconosce_chi_aspetta_una_decisione_o_un_ok() {
        for (t, atteso) in [
            ("Ho corretto il login.\n\nVuoi che pubblichi la 0.5.30?", "Vuoi che pubblichi la 0.5.30?"),
            ("Pronto.\n\n**Procedo con il deploy?** Ci vogliono due minuti.", "Procedo con il deploy?"),
            ("Quale preferisci?\n\n- **A**: veloce\n- **B**: sicura", "Quale preferisci?"),
            ("Quale strada?\n1. veloce\n2. sicura", "Quale strada?"),
            ("Tutto fatto. Fammi sapere quale server usare.", "Fammi sapere quale server usare."),
            ("La migrazione è pronta: mi serve il tuo ok per lanciarla.", "La migrazione è pronta: mi serve il tuo ok per lanciarla."),
            ("Shall I merge it?", "Shall I merge it?"),
            ("Quale delle due strade preferisci per Windows?\n- spente\n- accese\n\nTi consiglio la prima.", "Quale delle due strade preferisci per Windows?"),
            ("Bastano permessi, domande e schede?\n\nIl porting è ancora in corso.", "Bastano permessi, domande e schede?"),
            ("Uso il server «asp5»? (è quello di prova)", "Uso il server «asp5»?"),
        ] {
            assert_eq!(cosa_chiede(t).as_deref(), Some(atteso), "{t}");
        }
    }

    #[test]
    fn chi_ha_finito_non_aspetta() {
        for t in [
            "", "Fatto: test verdi, commit inviato.",
            "**Perché succedeva?** Il file era vecchio.\n\nOra è corretto e provato.",
            "Ho aggiornato il file.\n\n## Che cosa resta?\n\nNiente.",
            "Vedi https://example.com/a?b=1 per i dettagli.",
            "Fatto.\n\n```sh\necho \"vuoi uscire?\"\n```",
            "Il messaggio ora dice `Continuare?` in tutte le finestre.",
            "Non serve il tuo intervento.", "È partito: aspetto il risultato dei test.",
            "In attesa di un tuo messaggio.", "**Perché succedeva con tutti i server?**\n\nIl file era vecchio.",
            "Se vuoi posso aggiungere anche i grafici.",
        ] {
            assert_eq!(cosa_chiede(t), None, "{t}");
        }
    }

    #[test]
    fn i_prompt_dei_programmi_non_sono_una_risposta() {
        for p in ["[Jarvis CCode] Domanda 3 dalla sessione 2", "[Jarvis CCode] Lavoro 3 dalla sessione 2", "<task-notification>\n<task-id>x", "Jarvis CCode: risultano ancora attivi, forse dimenticati: x", "\n\n<pasted_content id=\"5372\">\n[Jarvis CCode] Lavoro 7 dalla sessione 1\n</pasted_content id=\"5372\">\n"] {
            assert!(prompt_automatico(p), "{p}");
        }
        for p in ["sì", "procedi", "[Jarvis CCode] Mockup: L'utente ha approvato", "[Jarvis CCode] Prima del riavvio di Jarvis CCode mi avevi"] {
            assert!(!prompt_automatico(p), "{p}");
        }
        assert_eq!(senza_involucro("\n<pasted_content id=\"a\">\nuno\ndue\n</pasted_content id=\"a\">\n"), "uno\ndue");
    }
}
