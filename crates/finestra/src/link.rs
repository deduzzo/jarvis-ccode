//! I link nello schermo di una sessione: quelli scritti per esteso, anche spezzati su più righe,
//! e quelli che il programma mette sotto un testo (OSC 8). Solo `http` e `https`.

use std::ops::Range;

use protocollo::Linea;

use crate::griglia::Punto;

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub indirizzo: String,
    /// Dove si vede: riga e caratteri (l'ultimo escluso).
    pub tratti: Vec<(u16, Range<u16>)>,
    /// `indirizzo` è un comando da scrivere in un terminale, non una pagina.
    pub comando: bool,
    /// Il comando sta di sicuro in ciò che scrive l'agente, non nell'output di uno strumento.
    pub proposto: bool,
}

/// Quante colonne può lasciare vuote a destra un programma quando spezza un indirizzo.
const MARGINE: usize = 3;

/// Un carattere che può stare in un indirizzo scritto in un testo.
fn ammesso(c: char) -> bool {
    c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '`' | '{' | '}' | '|' | '\\' | '^' | '\'')
}

/// Toglie dalla fine la punteggiatura della frase e le parentesi che l'indirizzo non ha aperto.
fn senza_coda(c: &[char]) -> usize {
    let mut n = c.len();
    while n > 0 {
        let via = match c[n - 1] {
            '.' | ',' | ';' | ':' | '!' | '?' | '*' | '_' => true,
            chiusa @ (')' | ']') => {
                let aperta = if chiusa == ')' { '(' } else { '[' };
                let conta = |x: char| c[..n].iter().filter(|y| **y == x).count();
                conta(chiusa) > conta(aperta)
            }
            _ => false,
        };
        if !via {
            break;
        }
        n -= 1;
    }
    n
}

/// Qui comincia un indirizzo?
fn comincia(c: &[char]) -> bool {
    ["https://", "http://"].iter().any(|s| s.chars().enumerate().all(|(i, x)| c.get(i) == Some(&x)))
}

/// Il testo mostra l'indirizzo di un sito diverso da quello a cui porta `url`?
fn mostra_altro_sito(testo: &str, url: &str) -> bool {
    let vero = crate::mockup::host_esterno(url).unwrap_or_default();
    ["https://", "http://", "www."].iter().any(|segno| {
        testo.match_indices(segno).any(|(i, _)| {
            let da = if *segno == "www." { i } else { i + segno.len() };
            let sito: String = testo[da..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '@')).collect();
            !sito.trim_end_matches(['.', ':']).eq_ignore_ascii_case(&vero)
        })
    })
}

/// Tutti i link dello schermo largo `cols` colonne.
pub fn trova(linee: &[Linea], cols: u16) -> Vec<Link> {
    // Quelli messi dal programma: lo stesso indirizzo su righe vicine è un link solo.
    let mut link: Vec<Link> = Vec::new();
    // Un testo che finge un altro sito toglie il link nascosto ovunque compaia, anche dove va a
    // capo: resta cliccabile l'indirizzo che si legge.
    let falsi: Vec<&str> = linee
        .iter()
        .flat_map(|l| l.l.iter().map(move |c| (c, l)))
        .filter(|(c, l)| {
            let testo: String = l.t.chars().skip(c.da as usize).take(c.a.saturating_sub(c.da) as usize).collect();
            mostra_altro_sito(&testo, &c.url)
        })
        .map(|(c, _)| c.url.as_str())
        .collect();
    for (r, l) in linee.iter().enumerate() {
        for c in l.l.iter().filter(|c| crate::mockup::apribile_nel_browser(&c.url) && !falsi.contains(&c.url.as_str())) {
            let tratto = (r as u16, c.da..c.a);
            match link.last_mut().filter(|k| k.indirizzo == c.url && k.tratti.last().is_some_and(|t| t.0 + 1 == r as u16)) {
                Some(k) => k.tratti.push(tratto),
                None => link.push(Link { indirizzo: c.url.clone(), tratti: vec![tratto], comando: false, proposto: false }),
            }
        }
    }
    let nascosti = link.len();
    let righe: Vec<Vec<char>> = linee.iter().map(|l| l.t.trim_end().chars().collect()).collect();
    // Fin dove una riga è già occupata dalla continuazione di un link di quella sopra.
    let mut da_riga = vec![0usize; righe.len()];
    for r in 0..righe.len() {
        let mut i = da_riga[r];
        while i < righe[r].len() {
            let prima = i.checked_sub(1).map(|p| righe[r][p]);
            if !comincia(&righe[r][i..]) || prima.is_some_and(char::is_alphanumeric) {
                i += 1;
                continue;
            }
            let fine = righe[r][i..].iter().position(|c| !ammesso(*c)).map_or(righe[r].len(), |n| i + n);
            let mut testo: Vec<char> = righe[r][i..fine].to_vec();
            let mut tratti = vec![(r, i..fine)];
            // Arriva in fondo a una riga piena: il resto è all'inizio di quella dopo.
            let mut ultima = r;
            while tratti.last().is_some_and(|t| t.1.end == righe[ultima].len())
                && righe[ultima].len() + MARGINE >= cols as usize
                && senza_coda(&testo) == testo.len()
                && let Some(dopo) = righe.get(ultima + 1)
                && let Some(da) = dopo.iter().position(|c| *c != ' ')
                && ammesso(dopo[da])
                && !comincia(&dopo[da..])
            {
                let a = dopo[da..].iter().position(|c| !ammesso(*c)).map_or(dopo.len(), |n| da + n);
                testo.extend(&dopo[da..a]);
                ultima += 1;
                tratti.push((ultima, da..a));
                da_riga[ultima] = a;
            }
            let mut via = testo.len() - senza_coda(&testo);
            testo.truncate(testo.len() - via);
            while via > 0 && let Some((_, t)) = tratti.last_mut() {
                let n = via.min(t.len());
                t.end -= n;
                via -= n;
                if t.start == t.end {
                    tratti.pop();
                }
            }
            i = if ultima == r { fine } else { righe[r].len() };
            let indirizzo: String = testo.into_iter().collect();
            let tratti: Vec<_> = tratti.into_iter().map(|(r, t)| (r as u16, t.start as u16..t.end as u16)).collect();
            let coperto = link[..nascosti].iter().flat_map(|l| &l.tratti).any(|(r, n)| tratti.iter().any(|(q, t)| q == r && t.start < n.end && n.start < t.end));
            if !coperto && crate::mockup::apribile_nel_browser(&indirizzo) {
                link.push(Link { indirizzo, tratti, comando: false, proposto: false });
            }
        }
    }
    link
}

/// Il link sotto un punto dello schermo.
pub fn sotto(link: &[Link], p: Punto) -> Option<&Link> {
    link.iter().find(|l| l.tratti.iter().any(|(r, c)| *r == p.riga && c.contains(&p.car)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::Collegamento;

    fn linee(t: &[&str]) -> Vec<Linea> {
        t.iter().map(|t| Linea { t: t.to_string(), ..Default::default() }).collect()
    }

    fn indirizzo_sotto(l: &[Link], p: Punto) -> Option<&str> {
        sotto(l, p).map(|l| l.indirizzo.as_str())
    }

    fn indirizzi(t: &[&str], cols: u16) -> Vec<String> {
        trova(&linee(t), cols).into_iter().map(|l| l.indirizzo).collect()
    }

    #[test]
    fn link_tra_parentesi_come_lo_scrive_claude() {
        let l = trova(&linee(&["regole e vincoli", "  (https://claude.ai/artifact/DNf1eF). Per ora lo vedi solo tu."]), 100);
        assert_eq!(l, [Link { indirizzo: "https://claude.ai/artifact/DNf1eF".into(), tratti: vec![(1, 3..36)], comando: false, proposto: false }]);
        let p = |car| Punto { riga: 1, car };
        assert_eq!(indirizzo_sotto(&l, p(3)), Some("https://claude.ai/artifact/DNf1eF"));
        assert_eq!(indirizzo_sotto(&l, p(35)), Some("https://claude.ai/artifact/DNf1eF"));
        assert_eq!(indirizzo_sotto(&l, p(36)), None, "la parentesi chiusa non è del link");
        assert_eq!(indirizzo_sotto(&l, Punto { riga: 0, car: 3 }), None);
    }

    #[test]
    fn la_punteggiatura_attorno_resta_fuori() {
        for (riga, atteso) in [
            ("Vai su https://a.it/b.", "https://a.it/b"),
            ("«https://a.it/b», poi", "https://a.it/b"),
            ("[qui](https://a.it/b)", "https://a.it/b"),
            ("https://it.wikipedia.org/wiki/Mercurio_(astronomia)", "https://it.wikipedia.org/wiki/Mercurio_(astronomia)"),
            ("curl 'http://localhost:3000/x?a=1&b=2'", "http://localhost:3000/x?a=1&b=2"),
            ("│ https://a.it/b │", "https://a.it/b"),
        ] {
            assert_eq!(indirizzi(&[riga], 100), [atteso], "{riga}");
        }
    }

    #[test]
    fn due_link_nella_stessa_riga() {
        assert_eq!(indirizzi(&["https://a.it e http://b.it/x"], 80), ["https://a.it", "http://b.it/x"]);
    }

    #[test]
    fn link_spezzato_su_piu_righe() {
        // Largo 30: la riga è piena e il resto continua sotto, rientrato come lo mette Claude Code.
        let righe = ["  https://claude.ai/artifact/D", "  Nf1eFPrjdz8YUVm1yagTbAAAAAAA", "  fine?x=1 e poi altro"];
        let l = trova(&linee(&righe), 30);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].indirizzo, "https://claude.ai/artifact/DNf1eFPrjdz8YUVm1yagTbAAAAAAAfine?x=1");
        assert_eq!(l[0].tratti, [(0, 2..30), (1, 2..30), (2, 2..10)]);
    }

    #[test]
    fn una_riga_non_piena_non_continua_sotto() {
        assert_eq!(indirizzi(&["https://a.it/b", "parola"], 80), ["https://a.it/b"]);
        // Piena, ma finita: dopo il punto non c'è un pezzo di indirizzo.
        assert_eq!(indirizzi(&["https://a.it/b.", "parola"], 15), ["https://a.it/b"]);
        // Un altro link sotto non è la continuazione del primo.
        assert_eq!(indirizzi(&["https://a.it/b", "https://c.it/d"], 14), ["https://a.it/b", "https://c.it/d"]);
    }

    #[test]
    fn niente_link_da_indirizzi_non_apribili() {
        for riga in ["file:///etc/passwd", "javascript:alert(1)", "https://", "http:// a.it", "https://utente@a.it/", "xhttps://a.it"] {
            assert!(indirizzi(&[riga], 80).is_empty(), "{riga}");
        }
    }

    #[test]
    fn link_sotto_un_testo() {
        let mut righe = linee(&["⧉ Protocollo informatico", "https://b.it"]);
        righe[0].l = vec![Collegamento { da: 2, a: 24, url: "https://claude.ai/artifact/X".into() }];
        let l = trova(&righe, 40);
        assert_eq!(l[0], Link { indirizzo: "https://claude.ai/artifact/X".into(), tratti: vec![(0, 2..24)], comando: false, proposto: false });
        assert_eq!(l[1].indirizzo, "https://b.it");
        righe[0].l[0].url = "file:///etc/passwd".into();
        assert_eq!(trova(&righe, 40).len(), 1, "un link nascosto non apribile non è cliccabile");
    }

    #[test]
    fn un_testo_che_mostra_un_sito_non_porta_a_un_altro() {
        let con = |testo: &str, url: &str| {
            let mut righe = linee(&[testo]);
            righe[0].l = vec![Collegamento { da: 0, a: testo.chars().count() as u16, url: url.into() }];
            trova(&righe, 60).into_iter().map(|l| l.indirizzo).collect::<Vec<_>>()
        };
        // Si apre il sito che si legge, mai quello nascosto.
        assert_eq!(con("https://claude.ai/login", "https://malevolo.it/login"), ["https://claude.ai/login"]);
        assert!(con("www.claude.ai", "https://malevolo.it").is_empty());
        // Stesso sito: vale l'indirizzo completo del programma, una volta sola.
        assert_eq!(con("https://claude.ai/artifact/D…", "https://claude.ai/artifact/DNf1"), ["https://claude.ai/artifact/DNf1"]);
        assert_eq!(con("www.claude.ai", "https://www.claude.ai/x"), ["https://www.claude.ai/x"]);
        assert_eq!(con("PR #8", "https://github.com/x/pull/8"), ["https://github.com/x/pull/8"]);
    }
}
