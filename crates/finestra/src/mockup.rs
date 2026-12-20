//! I mockup come li vede la finestra: quelli aperti dalle sessioni, quello in vista nel
//! pannello (variante, misura, commento) e le risposte costruite dal pannello.

use crate::ricerca::Campo;
use protocollo::{EsitoMockup, Evento, InfoMockup};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

/// Un clic sui pulsanti vale solo dopo che il pannello è in vista da tanto così.
pub const RITARDO_CLIC: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misura {
    Telefono,
    Tablet,
    Desktop,
}

impl Misura {
    pub const TUTTE: [Misura; 3] = [Misura::Telefono, Misura::Tablet, Misura::Desktop];

    pub fn nome(self) -> &'static str {
        match self {
            Misura::Telefono => "Telefono",
            Misura::Tablet => "Tablet",
            Misura::Desktop => "Desktop",
        }
    }

    /// Larghezza della pagina nel pannello, mai oltre lo spazio che c'è.
    pub fn larghezza(self, disponibile: f32) -> f32 {
        match self {
            Misura::Telefono => 390f32.min(disponibile),
            Misura::Tablet => 820f32.min(disponibile),
            Misura::Desktop => disponibile,
        }
    }
}

/// Il mockup nel pannello.
pub struct InVista {
    pub mockup: u64,
    pub variante: usize,
    pub misura: Misura,
    pub commento: Campo,
    /// I tasti vanno al commento.
    pub scrivendo: bool,
    pub da: Instant,
}

/// Che cosa risponde il pannello.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scelta {
    Approva,
    ApprovaColonna(usize),
    Modifica,
    Rimanda,
}

#[derive(Default)]
pub struct MockupVista {
    aperti: BTreeMap<u64, InfoMockup>,
    pub in_vista: Option<InVista>,
    /// Il pannello si è chiuso senza che l'utente lo volesse: i tasti non vanno a nessuno finché
    /// non fa clic su una tessera o preme Esc. Dentro, il commento che stava scrivendo.
    pub sospeso: Option<String>,
}

impl MockupVista {
    /// Un evento del custode; `true` se il mockup in vista si è chiuso (il pannello va tolto).
    pub fn evento(&mut self, e: &Evento) -> bool {
        match e {
            Evento::MockupAperto { info } => {
                self.aperti.entry(info.mockup).or_insert_with(|| info.clone());
                false
            }
            Evento::MockupChiuso { mockup, .. } => {
                self.aperti.remove(mockup);
                self.togli_se(|v| v.mockup == *mockup)
            }
            _ => false,
        }
    }

    /// Toglie il pannello se mostra un mockup che non c'è più o che `via` indica.
    fn togli_se(&mut self, via: impl Fn(&InVista) -> bool) -> bool {
        let togli = self.in_vista.as_ref().is_some_and(|v| via(v) || !self.aperti.contains_key(&v.mockup));
        if togli {
            self.sospeso = self.in_vista.take().map(|v| v.commento.testo);
        }
        togli
    }

    pub fn scollegato(&mut self) {
        self.aperti.clear();
        if let Some(v) = self.in_vista.take() {
            self.sospeso = Some(v.commento.testo);
        }
    }

    /// L'utente ha ripreso in mano la finestra: i tasti tornano ai terminali.
    pub fn riprendi_tasti(&mut self) {
        self.sospeso = None;
    }

    /// La sessione è uscita; `true` se il suo mockup era in vista.
    pub fn uscita(&mut self, id: u64) -> bool {
        self.aperti.retain(|_, m| m.id != id);
        self.togli_se(|_| false)
    }

    /// Mostra il mockup nel pannello (dalla prima variante, a tutta larghezza).
    pub fn apri(&mut self, mockup: u64, ora: Instant) -> bool {
        if !self.aperti.contains_key(&mockup) {
            return false;
        }
        self.in_vista = Some(InVista { mockup, variante: 0, misura: Misura::Desktop, commento: Campo::default(), scrivendo: false, da: ora });
        true
    }

    /// Chiude il pannello senza rispondere: il mockup resta «da vedere».
    pub fn chiudi(&mut self) {
        self.in_vista = None;
    }

    pub fn della(&self, id: u64) -> Option<&InfoMockup> {
        self.aperti.values().find(|m| m.id == id)
    }

    /// I mockup aperti, dal più vecchio.
    pub fn elenco(&self) -> Vec<&InfoMockup> {
        self.aperti.values().collect()
    }

    pub fn quanti(&self) -> usize {
        self.aperti.len()
    }

    /// Il mockup in vista e l'indirizzo della variante scelta.
    pub fn pagina(&self) -> Option<(&InfoMockup, &str)> {
        let v = self.in_vista.as_ref()?;
        let m = self.aperti.get(&v.mockup)?;
        Some((m, m.varianti.get(v.variante)?.url.as_str()))
    }

    /// La risposta del pannello, se vale: non prima di `RITARDO_CLIC`, e «Modifica» solo con un
    /// commento. Data la risposta il mockup sparisce subito, senza aspettare il custode.
    pub fn rispondi(&mut self, scelta: Scelta, ora: Instant) -> Option<(InfoMockup, EsitoMockup)> {
        let v = self.in_vista.as_ref()?;
        if ora.saturating_duration_since(v.da) < RITARDO_CLIC {
            return None;
        }
        let indice = match scelta {
            Scelta::ApprovaColonna(i) => i,
            _ => v.variante,
        };
        let variante = self.pagina()?.0.varianti.get(indice)?.nome.clone();
        let commento = v.commento.testo.trim().to_string();
        let esito = match scelta {
            Scelta::Approva | Scelta::ApprovaColonna(_) => EsitoMockup::Approvato { variante },
            Scelta::Modifica if commento.is_empty() => return None,
            Scelta::Modifica => EsitoMockup::Modifica { variante, commento },
            Scelta::Rimanda => EsitoMockup::Rimandato,
        };
        let info = self.aperti.remove(&v.mockup)?;
        self.in_vista = None;
        Some((info, esito))
    }
}

/// Solo pagine locali, anche dopo una navigazione dentro la variante.
#[cfg(any(target_os = "macos", test))]
pub fn sincronizzabile(url: &str, cartella: &Path) -> bool {
    url.starts_with("data:")
        || protocollo::porta_locale(url).is_some()
        || (url.starts_with("file:///") && protocollo::file_locale(url, cartella).is_ok())
}

#[cfg(any(feature = "foto", test))]
pub fn url_di_prova(percorso: &str) -> String {
    let file = percorso.replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('?', "%3F");
    format!("file:///{}", file.trim_start_matches('/'))
}

/// La vista web può aprire questo indirizzo? Le pagine vuote e quelle locali dei mockup.
// Serve alla vista web, che per ora c'è solo su macOS.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn navigazione_ammessa(url: &str, cartella: &Path) -> bool {
    url == "about:blank" || protocollo::indirizzo_locale(url, cartella).is_ok()
}

/// Un indirizzo bloccato si può proporre di aprire nel browser? Solo http(s), senza spazi né
/// caratteri di controllo.
pub fn apribile_nel_browser(url: &str) -> bool {
    host_esterno(url).is_some()
}

/// L'host (con la porta) di un indirizzo http(s) da aprire nel browser: è quello mostrato per
/// intero all'utente. `None` se l'indirizzo non è apribile: non ASCII visibile, senza host, con
/// `@` o `\` prima del percorso (l'host letto non sarebbe quello aperto).
pub fn host_esterno(url: &str) -> Option<String> {
    if !url.bytes().all(|b| b.is_ascii_graphic()) || url.contains('\\') {
        return None;
    }
    let resto = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = resto.split(['/', '?', '#']).next().unwrap_or_default();
    (!host.is_empty() && !host.contains('@')).then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::Variante;

    fn info(mockup: u64, id: u64, varianti: &[&str]) -> InfoMockup {
        InfoMockup {
            mockup,
            id,
            domanda: "Quale?".into(),
            varianti: varianti.iter().map(|n| Variante { nome: (*n).into(), url: format!("http://localhost:5173/{n}") }).collect(),
        }
    }

    #[test]
    fn mockup_della_finestra() {
        let mut m = MockupVista::default();
        assert!(!m.evento(&Evento::MockupAperto { info: info(1, 3, &["A", "B"]) }));
        m.evento(&Evento::MockupAperto { info: info(2, 4, &["C"]) });
        assert_eq!((m.quanti(), m.della(3).map(|i| i.mockup)), (2, Some(1)));
        // Non si apre da solo: resta «da vedere» finché l'utente lo apre.
        assert!(m.in_vista.is_none());
        let ora = Instant::now();
        assert!(m.apri(1, ora));
        assert!(!m.apri(9, ora));
        assert_eq!(m.pagina().map(|p| p.1), Some("http://localhost:5173/A"));
        m.in_vista.as_mut().unwrap().variante = 1;
        assert_eq!(m.pagina().map(|p| p.1), Some("http://localhost:5173/B"));
        m.chiudi();
        assert_eq!(m.quanti(), 2, "chiuso senza rispondere: resta");
        m.apri(1, ora);
        assert!(m.evento(&Evento::MockupChiuso { mockup: 1, risposto: false }), "chiuso dal custode mentre era in vista");
        assert!(m.in_vista.is_none());
        m.apri(2, ora);
        assert!(m.uscita(4));
        assert_eq!(m.quanti(), 0);
        m.evento(&Evento::MockupAperto { info: info(5, 6, &["A"]) });
        m.scollegato();
        assert_eq!(m.quanti(), 0);
    }

    /// Chiuso dal custode mentre era in vista: i tasti restano sospesi (mai al terminale) finché
    /// l'utente non fa clic altrove, e il commento non va perso.
    #[test]
    fn chiusura_non_voluta_sospende_i_tasti() {
        let mut m = MockupVista::default();
        m.evento(&Evento::MockupAperto { info: info(1, 3, &["A"]) });
        m.apri(1, Instant::now());
        m.in_vista.as_mut().unwrap().commento.inserisci("più grande");
        assert!(m.evento(&Evento::MockupChiuso { mockup: 1, risposto: false }));
        assert_eq!(m.sospeso.as_deref(), Some("più grande"));
        m.riprendi_tasti();
        assert!(m.sospeso.is_none());
        // Chiuso dall'utente (Esc): niente sospensione.
        m.evento(&Evento::MockupAperto { info: info(2, 3, &["A"]) });
        m.apri(2, Instant::now());
        m.chiudi();
        assert!(m.sospeso.is_none());
        // Uscita della sessione con il pannello aperto: sospeso anche qui.
        m.apri(2, Instant::now());
        assert!(m.uscita(3));
        assert_eq!(m.sospeso.as_deref(), Some(""));
    }

    #[test]
    fn link_esterni_nel_browser() {
        for ok in ["https://example.com/", "http://example.com/a?b=1#c"] {
            assert!(apribile_nel_browser(ok), "{ok}");
        }
        assert_eq!(host_esterno("https://example.com:8443/a/b?c"), Some("example.com:8443".into()));
        assert_eq!(host_esterno("https://example.com"), Some("example.com".into()));
        for no in ["https://google.com@evil.com/", "https://a\\b.com/", "https://evil.com\\@google.com/"] {
            assert!(!apribile_nel_browser(no) && host_esterno(no).is_none(), "{no:?}");
        }
        for no in ["", "file:///etc/hosts", "javascript:alert(1)", "data:text/html,x", "https://a b.com/", "https://x.com/\u{202E}", "https://x.com/\n", "HTTPS://", "https://"] {
            assert!(!apribile_nel_browser(no), "{no:?}");
        }
    }

    #[test]
    fn misure_delle_viste() {
        assert_eq!(Misura::Telefono.larghezza(1200.), 390.);
        assert_eq!(Misura::Tablet.larghezza(1200.), 820.);
        assert_eq!(Misura::Desktop.larghezza(1200.), 1200.);
        assert_eq!(Misura::Tablet.larghezza(600.), 600.);
    }

    #[test]
    fn risposte_dal_pannello() {
        let mut m = MockupVista::default();
        m.evento(&Evento::MockupAperto { info: info(1, 3, &["A", "B"]) });
        let ora = Instant::now();
        m.apri(1, ora);
        assert_eq!(m.rispondi(Scelta::Approva, ora + Duration::from_millis(100)), None, "clic troppo presto");
        let dopo = ora + RITARDO_CLIC;
        assert_eq!(m.rispondi(Scelta::Modifica, dopo), None, "modifica senza commento");
        let v = m.in_vista.as_mut().unwrap();
        v.variante = 1;
        v.commento.inserisci("  più aria  ");
        assert_eq!(
            m.rispondi(Scelta::Modifica, dopo),
            Some((info(1, 3, &["A", "B"]), EsitoMockup::Modifica { variante: "B".into(), commento: "più aria".into() }))
        );
        assert!(m.in_vista.is_none() && m.quanti() == 0);
        m.evento(&Evento::MockupAperto { info: info(2, 3, &["A"]) });
        m.apri(2, ora);
        assert_eq!(m.rispondi(Scelta::Approva, dopo), Some((info(2, 3, &["A"]), EsitoMockup::Approvato { variante: "A".into() })));
        m.evento(&Evento::MockupAperto { info: info(3, 3, &["A"]) });
        m.apri(3, ora);
        assert_eq!(m.rispondi(Scelta::Rimanda, dopo), Some((info(3, 3, &["A"]), EsitoMockup::Rimandato)));
        assert_eq!(m.rispondi(Scelta::Rimanda, dopo), None, "niente in vista");
    }

    #[test]
    fn dal_confronto_si_approva_la_colonna_dopo_il_ritardo() {
        let mut m = MockupVista::default();
        let ora = Instant::now();
        m.evento(&Evento::MockupAperto { info: info(1, 3, &["A", "B", "C", "D"]) });
        m.apri(1, ora);
        let dopo = ora + RITARDO_CLIC;
        assert_eq!(m.rispondi(Scelta::ApprovaColonna(3), ora), None);
        assert_eq!(m.rispondi(Scelta::ApprovaColonna(4), dopo), None);
        assert_eq!(m.pagina().unwrap().1, "http://localhost:5173/A");
        let (_, esito) = m.rispondi(Scelta::ApprovaColonna(3), dopo).unwrap();
        assert_eq!(esito, EsitoMockup::Approvato { variante: "D".into() });
        assert_eq!(m.quanti(), 0);
    }

    #[test]
    fn indirizzi_di_prova_anche_su_windows() {
        assert_eq!(url_di_prova(r"C:\Utenti\Prova A\a.html"), "file:///C:/Utenti/Prova%20A/a.html");
        assert_eq!(url_di_prova("/tmp/a #1%?.html"), "file:///tmp/a%20%231%25%3F.html");
    }

    #[test]
    fn sincronizzazione_solo_sulle_pagine_locali_del_mockup() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("progetto");
        std::fs::create_dir(&c).unwrap();
        std::fs::write(c.join("a b.html"), "x").unwrap();
        std::fs::write(d.path().join("fuori.html"), "x").unwrap();
        let file = |nome: &str| url_di_prova(&c.join(nome).to_string_lossy());
        for si in ["http://localhost:5173/", "https://127.0.0.1", "http://[::1]:8080/x", "data:text/html,x", &file("a b.html")] {
            assert!(sincronizzabile(si, &c), "{si}");
        }
        for no in [
            "about:blank", "blob:http://localhost/a", "javascript:1", "https://example.com/", "http://localhost.example.com/",
            "http://localhost:80@esterno/", "https://[::1]x/", "http://127.0.0.1:65536/", &file("../fuori.html"), &file("assente"),
        ] {
            assert!(!sincronizzabile(no, &c), "{no}");
        }
    }

    #[test]
    fn vista_web_solo_locali() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().canonicalize().unwrap();
        std::fs::write(c.join("a.html"), "x").unwrap();
        for ok in ["about:blank", "http://localhost:5173/x", "http://127.0.0.1/", &format!("file://{}/a.html", c.display())] {
            assert!(navigazione_ammessa(ok, &c), "{ok}");
        }
        for no in ["https://example.com/", "http://localhost.example.com/", "file:///etc/hosts", "about:srcdoc", "data:text/html,x", "blob:http://localhost/x"] {
            assert!(!navigazione_ammessa(no, &c), "{no}");
        }
    }
}
