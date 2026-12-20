//! Mockup delle sessioni: indirizzi ammessi, una sola risposta, chiusura quando la chiamata
//! finisce o la sessione esce. Risponde solo l'utente, dalla finestra.

use protocollo::{EsitoMockup, InfoMockup, Variante};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::{Duration, SystemTime};

pub const VARIANTI_MAX: usize = 8;
const NOME_MAX: usize = 60;
const DOMANDA_MAX: usize = 300;
const COMMENTO_MAX: usize = 4000;

/// Il nome ricevuto dalla finestra o dal telefono deve restare dentro `foto-mockup`.
pub(crate) fn nome_foto_valido(nome: &str) -> bool {
    nome.len() <= 80
        && nome.ends_with(".png")
        && !nome.contains("..")
        && nome.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Toglie foto e schede più vecchie di trenta giorni, senza seguire collegamenti.
pub(crate) fn pulisci_foto(dati: &Path, ora: SystemTime) {
    let Some(soglia) = ora.checked_sub(Duration::from_secs(30 * 86_400)) else { return };
    let cartella = dati.join("foto-mockup");
    if !cartella.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(voci) = std::fs::read_dir(cartella) else { return };
    for voce in voci.flatten() {
        let percorso = voce.path();
        if !matches!(percorso.extension().and_then(|e| e.to_str()), Some("png" | "json")) {
            continue;
        }
        let Ok(m) = voce.metadata() else { continue };
        if m.is_file() && m.modified().is_ok_and(|t| t < soglia) && let Err(e) = std::fs::remove_file(percorso) {
            protocollo::guaio!("pulizia delle foto dei mockup: {e}");
        }
    }
}

/// L'indirizzo è locale? Vedi [`protocollo::indirizzo_locale`].
pub fn ammesso(url: &str, cartella: &Path) -> Result<(), String> {
    protocollo::indirizzo_locale(url, cartella)
}

/// Testo dalla sessione o dall'utente: senza caratteri di controllo (a capo ammessi se `righe`).
pub fn pulito(s: &str, max: usize, righe: bool) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\n' if righe => Some('\n'),
            c if c.is_whitespace() && c.is_control() => Some(' '),
            c if c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}') => None,
            c => Some(c),
        })
        .take(max)
        .collect()
}

/// Varianti controllate e ripulite, o il motivo per cui il mockup non si apre.
pub fn controlla(varianti: &[Variante], cartella: &Path) -> Result<Vec<Variante>, String> {
    if varianti.is_empty() || varianti.len() > VARIANTI_MAX {
        return Err(format!("servono da 1 a {VARIANTI_MAX} varianti"));
    }
    let mut v = Vec::new();
    for x in varianti {
        ammesso(&x.url, cartella)?;
        let nome = pulito(&x.nome, NOME_MAX, false);
        if nome.trim().is_empty() || v.iter().any(|y: &Variante| y.nome == nome) {
            return Err("ogni variante vuole un nome, diverso dagli altri".into());
        }
        v.push(Variante { nome, url: x.url.clone() });
    }
    Ok(v)
}

/// Il prompt per la sessione ripresa con l'esito di un mockup rimasto aperto al riavvio.
pub fn testo_dopo_riavvio(m: &InfoMockup, esito: &EsitoMockup) -> String {
    let cosa = match esito {
        EsitoMockup::Approvato { variante } => format!("approvo la variante «{variante}»"),
        EsitoMockup::Modifica { variante, commento } => format!("sulla variante «{variante}» vorrei queste modifiche: {}", pulito(commento, COMMENTO_MAX, false)),
        EsitoMockup::Rimandato => "rimando la decisione, per ora non fare nulla".to_string(),
    };
    format!("{} mi avevi mostrato un mockup («{}»): {cosa}.", crate::richieste::DOPO_RIAVVIO, m.domanda)
}

/// Il commento dell'utente, ripulito.
pub fn commento(esito: EsitoMockup) -> EsitoMockup {
    match esito {
        EsitoMockup::Modifica { variante, commento } => {
            EsitoMockup::Modifica { variante: pulito(&variante, NOME_MAX, false), commento: pulito(&commento, COMMENTO_MAX, true) }
        }
        EsitoMockup::Approvato { variante } => EsitoMockup::Approvato { variante: pulito(&variante, NOME_MAX, false) },
        EsitoMockup::Rimandato => EsitoMockup::Rimandato,
    }
}

#[derive(Default)]
pub struct Registro {
    aperti: BTreeMap<u64, InfoMockup>,
    prossimo: u64,
    /// Tornati dal file dopo un riavvio: nessuna chiamata li aspetta, l'esito va alla sessione
    /// ripresa come prompt.
    ripristinati: BTreeSet<u64>,
}

impl Registro {
    pub fn apri(&mut self, id: u64, domanda: &str, varianti: Vec<Variante>) -> InfoMockup {
        self.prossimo += 1;
        let info = InfoMockup { mockup: self.prossimo, id, domanda: pulito(domanda, DOMANDA_MAX, false), varianti };
        self.aperti.insert(self.prossimo, info.clone());
        info
    }

    /// Vale solo la prima risposta; la variante deve essere una di quelle mostrate.
    pub fn rispondi(&mut self, n: u64, esito: &EsitoMockup) -> Result<u64, String> {
        let m = self.aperti.get(&n).ok_or("mockup già chiuso")?;
        let variante = match esito {
            EsitoMockup::Approvato { variante } | EsitoMockup::Modifica { variante, .. } => Some(variante),
            EsitoMockup::Rimandato => None,
        };
        if variante.is_some_and(|v| !m.varianti.iter().any(|x| &x.nome == v)) {
            return Err("variante sconosciuta".into());
        }
        self.ripristinati.remove(&n);
        Ok(self.aperti.remove(&n).expect("appena letto").id)
    }

    pub fn chiudi(&mut self, n: u64) -> bool {
        self.ripristinati.remove(&n);
        self.aperti.remove(&n).is_some()
    }

    pub fn chiudi_sessione(&mut self, id: u64) -> Vec<u64> {
        let via: Vec<u64> = self.aperti.values().filter(|m| m.id == id).map(|m| m.mockup).collect();
        for n in &via {
            self.chiudi(*n);
        }
        via
    }

    /// Dopo un riavvio del custode: tornano i mockup delle sessioni riprese (`cartelle`, per id),
    /// con gli indirizzi controllati di nuovo. La chiamata che li aspettava è finita con la sessione;
    /// l'esito lo riceverà come prompt la sessione ripresa. Restituisce i numeri ripristinati.
    pub fn ripristina(&mut self, salvati: &[InfoMockup], cartelle: &HashMap<u64, std::path::PathBuf>) -> Vec<u64> {
        let mut fatti = Vec::new();
        for m in salvati {
            self.prossimo = self.prossimo.max(m.mockup);
            let Some(cartella) = cartelle.get(&m.id) else { continue };
            let Ok(varianti) = controlla(&m.varianti, cartella) else { continue };
            if self.aperti.contains_key(&m.mockup) || self.di_sessione(m.id) {
                continue;
            }
            let info = InfoMockup { mockup: m.mockup, id: m.id, domanda: pulito(&m.domanda, DOMANDA_MAX, false), varianti };
            self.aperti.insert(m.mockup, info);
            self.ripristinati.insert(m.mockup);
            fatti.push(m.mockup);
        }
        fatti
    }

    /// La sessione e la domanda di un mockup ripristinato ancora aperto.
    pub fn ripristinato(&self, n: u64) -> Option<InfoMockup> {
        self.ripristinati.contains(&n).then(|| self.aperti.get(&n).cloned()).flatten()
    }

    /// Chiude i ripristinati della sessione: è andata avanti (un prompt, un mockup nuovo).
    pub fn chiudi_ripristinati(&mut self, id: u64) -> Vec<u64> {
        let via: Vec<u64> = self.aperti.values().filter(|m| m.id == id && self.ripristinati.contains(&m.mockup)).map(|m| m.mockup).collect();
        for n in &via {
            self.chiudi(*n);
        }
        via
    }

    pub fn di_sessione(&self, id: u64) -> bool {
        self.di_sessione_da(id, true)
    }

    /// Come `di_sessione`; senza `ripristinati` conta solo quelli che una chiamata aspetta.
    pub fn di_sessione_da(&self, id: u64, ripristinati: bool) -> bool {
        self.aperti.values().any(|m| m.id == id && (ripristinati || !self.ripristinati.contains(&m.mockup)))
    }

    pub fn info(&self) -> Vec<InfoMockup> {
        self.aperti.values().cloned().collect()
    }

    /// Gli indirizzi di tutte le varianti ancora aperte, anche dopo un riavvio.
    pub fn indirizzi(&self) -> impl Iterator<Item = &str> {
        self.aperti.values().flat_map(|m| m.varianti.iter().map(|v| v.url.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, create_dir};

    #[test]
    fn nome_foto_semplice_e_lungo_al_massimo_ottanta_caratteri() {
        assert!(nome_foto_valido("m12-3456.png"));
        assert!(nome_foto_valido("A_1.b.png"));
        assert!(nome_foto_valido(&format!("{}.png", "a".repeat(76))));
        assert!(!nome_foto_valido(&format!("{}.png", "a".repeat(77))));
        for nome in ["", "a", "m.json", "m.PNG", "/a.png", "a/b.png", r"a\b.png", "a..b.png", "a b.png", "è.png", "a:1.png", "a\n.png"] {
            assert!(!nome_foto_valido(nome), "{nome:?}");
        }
    }

    #[test]
    fn pulisci_foto_toglie_solo_png_e_schede_oltre_trenta_giorni() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("foto-mockup");
        create_dir(&c).unwrap();
        create_dir(c.join("cartella.png")).unwrap();
        let soglia = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let vecchia = soglia - Duration::from_secs(1);
        for nome in ["m1.png", "m1.json", "altro.txt", "cartella.png/m2.png"] {
            File::create(c.join(nome)).unwrap().set_modified(vecchia).unwrap();
        }
        File::create(c.join("m3.json")).unwrap().set_modified(soglia).unwrap();
        File::create(c.join("m3.png")).unwrap().set_modified(soglia + Duration::from_secs(1)).unwrap();
        pulisci_foto(d.path(), soglia + Duration::from_secs(30 * 86_400));
        assert!(!c.join("m1.png").exists());
        assert!(!c.join("m1.json").exists());
        for nome in ["m3.json", "m3.png", "altro.txt", "cartella.png/m2.png"] {
            assert!(c.join(nome).is_file(), "{nome}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn pulisci_foto_non_segue_i_collegamenti() {
        use std::os::unix::fs::symlink;
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("foto-mockup");
        create_dir(&c).unwrap();
        let altra = tempfile::tempdir().unwrap();
        let fuori = altra.path().join("fuori.png");
        File::create(&fuori).unwrap();
        File::create(c.join("normale.png")).unwrap();
        symlink(&fuori, c.join("foto.png")).unwrap();
        symlink(altra.path(), c.join("cartella.json")).unwrap();
        let ora = SystemTime::now() + Duration::from_secs(31 * 86_400);
        pulisci_foto(d.path(), ora);
        assert!(!c.join("normale.png").exists());
        assert!(c.join("foto.png").is_symlink());
        assert!(c.join("cartella.json").is_symlink());
        let dati = tempfile::tempdir().unwrap();
        symlink(altra.path(), dati.path().join("foto-mockup")).unwrap();
        pulisci_foto(dati.path(), ora);
        assert!(fuori.is_file());
    }

    #[test]
    fn indirizzi_ammessi() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().canonicalize().unwrap();
        std::fs::create_dir_all(c.join("ui")).unwrap();
        std::fs::write(c.join("ui/a b.html"), "x").unwrap();
        std::fs::write(d.path().join("..").join(format!("fuori-{}.html", std::process::id())), "x").ok();
        for ok in ["http://localhost:5173/", "http://127.0.0.1:8080/x?y=1", "http://[::1]:3000", "https://localhost/a", "http://localhost"] {
            assert_eq!(ammesso(ok, &c), Ok(()), "{ok}");
        }
        assert_eq!(ammesso(&format!("file://{}/ui/a%20b.html", c.display()), &c), Ok(()));
        for no in [
            "https://example.com/",
            "http://localhost.example.com/",
            "http://user@localhost/",
            "http://127.0.0.2/",
            "javascript:alert(1)",
            "file:///etc/hosts",
            &format!("file://{}/ui/../../fuori.html", c.display()),
            &format!("file://{}/manca.html", c.display()),
            "ftp://localhost/",
            "http://[::1]@3232235777/",
            "http://[::1]x80/",
            "http://localhost:@x/",
        ] {
            assert!(ammesso(no, &c).is_err(), "{no}");
        }
    }

    #[test]
    fn una_sola_risposta_al_mockup() {
        let mut r = Registro::default();
        let v = vec![Variante { nome: "A".into(), url: "http://localhost/".into() }];
        let m = r.apri(3, "Quale?", v);
        assert!(r.rispondi(m.mockup, &EsitoMockup::Approvato { variante: "Z".into() }).is_err(), "variante sconosciuta");
        assert_eq!(r.rispondi(m.mockup, &EsitoMockup::Approvato { variante: "A".into() }), Ok(3));
        assert!(r.rispondi(m.mockup, &EsitoMockup::Rimandato).is_err());
        assert!(!r.di_sessione(3));
    }

    #[test]
    fn ripristinati_dopo_il_riavvio() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().canonicalize().unwrap();
        let mut r = Registro::default();
        let buono = r.apri(1, "Quale?", vec![Variante { nome: "A".into(), url: "http://localhost:5173/".into() }]);
        let senza_sessione = r.apri(2, "Quale?", vec![Variante { nome: "A".into(), url: "http://localhost/".into() }]);
        let fuori = InfoMockup { mockup: 9, id: 3, domanda: "x".into(), varianti: vec![Variante { nome: "A".into(), url: "https://example.com/".into() }] };
        let mut salvati = r.info();
        salvati.push(fuori);
        let salvati: Vec<InfoMockup> = serde_json::from_str(&serde_json::to_string(&salvati).unwrap()).unwrap();
        let cartelle: HashMap<u64, std::path::PathBuf> = [(1, c.clone()), (3, c.clone())].into_iter().collect();
        let mut nuovo = Registro::default();
        assert_eq!(nuovo.ripristina(&salvati, &cartelle), vec![buono.mockup], "né senza sessione né con un indirizzo non ammesso");
        assert!(nuovo.di_sessione(1) && !nuovo.di_sessione(2));
        assert_eq!(nuovo.ripristinato(buono.mockup).map(|m| m.domanda), Some("Quale?".into()));
        assert!(nuovo.apri(4, "Altro?", vec![]).mockup > senza_sessione.mockup.max(9), "numeri nuovi");
        assert_eq!(nuovo.rispondi(buono.mockup, &EsitoMockup::Approvato { variante: "A".into() }), Ok(1));
        assert!(nuovo.ripristinato(buono.mockup).is_none());
        nuovo.ripristina(&salvati, &cartelle);
        assert_eq!(nuovo.chiudi_ripristinati(1), vec![buono.mockup]);
        assert!(nuovo.chiudi_ripristinati(4).is_empty(), "i mockup nuovi restano");
        let t = testo_dopo_riavvio(&buono, &EsitoMockup::Modifica { variante: "A".into(), commento: "più\ngrande".into() });
        assert!(t.contains("Quale?") && t.contains("«A»") && t.contains("più grande") && !t.contains('\n'), "{t}");
    }

    /// La risposta dell'utente arriva alla sessione senza caratteri di controllo né invisibili, con
    /// gli a capo del commento e al più `COMMENTO_MAX` caratteri.
    #[test]
    fn commento_del_mockup_ripulito() {
        let lungo = "x".repeat(COMMENTO_MAX + 50);
        let esito = EsitoMockup::Modifica { variante: "A\u{202E}\x1b".into(), commento: format!("Più aria\x1b[2J\n\u{200B}tra i\tblocchi\u{2066}\x07 {lungo}") };
        let EsitoMockup::Modifica { variante, commento: pulito } = commento(esito) else { panic!() };
        assert_eq!(variante, "A");
        assert!(pulito.starts_with("Più aria[2J\ntra i blocchi x"), "{pulito:?}");
        assert_eq!(pulito.chars().count(), COMMENTO_MAX);
        let nome = "B".repeat(NOME_MAX + 5) + "\u{FEFF}";
        assert_eq!(commento(EsitoMockup::Approvato { variante: format!("\u{200F}{nome}") }), EsitoMockup::Approvato { variante: "B".repeat(NOME_MAX) });
        assert_eq!(commento(EsitoMockup::Rimandato), EsitoMockup::Rimandato);
    }

    #[test]
    fn domanda_ripulita() {
        let mut r = Registro::default();
        let m = r.apri(1, "Quale\x1b[2J\nlayout?", vec![]);
        assert_eq!(m.domanda, "Quale[2J layout?");
        assert_eq!(pulito("riga1\nriga2\x07", 100, true), "riga1\nriga2");
        assert!(controlla(&[], Path::new("/")).is_err());
        let troppe: Vec<Variante> = (0..9).map(|i| Variante { nome: i.to_string(), url: "http://localhost/".into() }).collect();
        assert!(controlla(&troppe, Path::new("/")).is_err());
        let doppie = vec![Variante { nome: "A".into(), url: "http://localhost/".into() }; 2];
        assert!(controlla(&doppie, Path::new("/")).is_err(), "nomi uguali");
    }
}
