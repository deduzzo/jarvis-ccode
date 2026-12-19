//! Ciò che la finestra mostra del coordinatore, senza disegno: filtro per tag, ordine delle
//! sessioni in discussione, sezioni di «Da fare».

use protocollo::{InfoDiscussione, Scheda, Sintesi};
use std::collections::HashMap;

/// I tag delle sessioni nel mosaico, ordinati e senza ripetizioni.
pub fn tag_di(ids: &[u64], schede: &HashMap<u64, Scheda>) -> Vec<String> {
    let mut v: Vec<String> = ids.iter().filter_map(|i| schede.get(i)).flat_map(|s| s.tag.iter().cloned()).collect();
    v.sort_by_key(|t| t.to_lowercase());
    v.dedup();
    v
}

/// Le sessioni da mostrare con il filtro `tag` (nessun filtro: tutte).
pub fn filtra_per_tag(ids: &[u64], schede: &HashMap<u64, Scheda>, tag: Option<&str>) -> Vec<u64> {
    match tag {
        None => ids.to_vec(),
        Some(t) => ids.iter().copied().filter(|i| schede.get(i).is_some_and(|s| s.tag.iter().any(|x| x == t))).collect(),
    }
}

/// Le sessioni in una discussione confermata si affiancano, con chi chiede al centro del suo
/// gruppo; il gruppo sta dove compare il primo dei suoi membri.
pub fn ordine_discussioni(ids: &[u64], discussioni: &[InfoDiscussione]) -> Vec<u64> {
    let dentro = |x: u64| ids.contains(&x);
    let membri = |capo: u64| -> Vec<u64> {
        let mut m: Vec<u64> = discussioni.iter().filter(|d| d.confermata && d.da == capo && dentro(d.a) && d.a != capo).map(|d| d.a).collect();
        m.sort_by_key(|x| ids.iter().position(|i| i == x));
        m.dedup();
        m
    };
    let capo_di = |x: u64| -> u64 {
        if !membri(x).is_empty() {
            return x;
        }
        discussioni.iter().find(|d| d.confermata && d.a == x && dentro(d.da)).map_or(x, |d| d.da)
    };
    let mut fuori: Vec<u64> = Vec::with_capacity(ids.len());
    for &x in ids {
        if fuori.contains(&x) {
            continue;
        }
        let capo = capo_di(x);
        let m: Vec<u64> = membri(capo).into_iter().filter(|y| !fuori.contains(y)).collect();
        let meta = m.len() / 2;
        for y in m[..meta].iter().copied().chain((!fuori.contains(&capo)).then_some(capo)).chain(m[meta..].iter().copied()) {
            if !fuori.contains(&y) {
                fuori.push(y);
            }
        }
    }
    fuori
}

/// Una riga di «In corso» o «In standby».
#[derive(Clone, Debug, PartialEq)]
pub struct Lavoro {
    pub id: u64,
    pub nome: String,
    pub compito: String,
    pub attivita: String,
}

fn lavoro(id: u64, nome: &str, s: Option<&Scheda>) -> Lavoro {
    let s = s.cloned().unwrap_or_default();
    // Senza coordinatore: l'ultimo prompt e l'ultimo strumento, dagli hook.
    let compito = if s.compito.is_empty() { s.ultimo_prompt } else { s.compito };
    let attivita = if s.attivita.is_empty() { s.ultimo_strumento } else { s.attivita };
    Lavoro { id, nome: nome.to_string(), compito, attivita }
}

/// «In corso»: le sessioni che lavorano. «In standby»: quelle chiuse per memoria, con il compito.
pub fn da_fare(sessioni: &[(u64, String, Sintesi)], standby: &[(u64, String)], schede: &HashMap<u64, Scheda>) -> (Vec<Lavoro>, Vec<Lavoro>) {
    let in_corso = sessioni.iter().filter(|(_, _, s)| *s == Sintesi::InProduzione).map(|(id, n, _)| lavoro(*id, n, schede.get(id))).collect();
    let fermi = standby.iter().map(|(id, n)| lavoro(*id, n, schede.get(id))).collect();
    (in_corso, fermi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheda(tag: &[&str]) -> Scheda {
        Scheda { tag: tag.iter().map(|t| t.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn filtro_per_tag() {
        let schede = HashMap::from([(1, scheda(&["api", "urgente"])), (2, scheda(&["web"])), (3, scheda(&["api"]))]);
        let ids = [1, 2, 3, 4];
        assert_eq!(filtra_per_tag(&ids, &schede, None), ids);
        assert_eq!(filtra_per_tag(&ids, &schede, Some("api")), [1, 3]);
        assert!(filtra_per_tag(&ids, &schede, Some("altro")).is_empty());
        assert_eq!(tag_di(&ids, &schede), ["api", "urgente", "web"]);
    }

    fn disc(da: u64, a: u64, confermata: bool) -> InfoDiscussione {
        InfoDiscussione { discussione: da * 10 + a, da, a, progetto: String::new(), argomento: String::new(), confermata, attesa: None }
    }

    #[test]
    fn ordine_discussioni_affiancate() {
        let ids = [1, 2, 3, 4, 5];
        assert_eq!(ordine_discussioni(&ids, &[]), ids);
        // 3 chiede a 1 e a 5: chi chiede al centro, il gruppo dove compare il primo.
        assert_eq!(ordine_discussioni(&ids, &[disc(3, 1, true), disc(3, 5, true)]), [1, 3, 5, 2, 4]);
        // Da confermare: niente cambia.
        assert_eq!(ordine_discussioni(&ids, &[disc(3, 1, false)]), ids);
        // Una catena 1 → 4 → 2: nessuna sessione due volte.
        let o = ordine_discussioni(&ids, &[disc(1, 4, true), disc(4, 2, true)]);
        let mut s = o.clone();
        s.sort();
        assert_eq!(s, ids);
        assert_eq!(&o[..2], [1, 4]);
    }

    #[test]
    fn da_fare_in_corso_e_standby() {
        let mut schede = HashMap::new();
        schede.insert(1, Scheda { compito: "Menu nuovo".into(), attivita: "test".into(), ultimo_prompt: "rifai".into(), ..Default::default() });
        schede.insert(2, Scheda { ultimo_prompt: "aggiungi il login".into(), ultimo_strumento: "Edit".into(), ..Default::default() });
        schede.insert(9, Scheda { compito: "Report".into(), ..Default::default() });
        let sessioni = [(1, "web".to_string(), Sintesi::InProduzione), (2, "api".to_string(), Sintesi::InProduzione), (3, "doc".to_string(), Sintesi::AspettaPrompt)];
        let (in_corso, fermi) = da_fare(&sessioni, &[(9, "report".into())], &schede);
        assert_eq!(in_corso.iter().map(|l| (l.compito.as_str(), l.attivita.as_str())).collect::<Vec<_>>(), [("Menu nuovo", "test"), ("aggiungi il login", "Edit")]);
        assert_eq!(fermi, [Lavoro { id: 9, nome: "report".into(), compito: "Report".into(), attivita: String::new() }]);
    }
}
