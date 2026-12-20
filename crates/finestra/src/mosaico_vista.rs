//! Logica del mosaico nella finestra, senza interfaccia: pesi dagli stati, tessera ferma,
//! colori degli stati e animazione degli spostamenti.

use mosaico::{Ferma, Rett, Tessera};
use protocollo::{Sintesi, peso};

/// Pesi delle tessere: dallo stato di ogni sessione; quella in cui si scrive pesa almeno 7, chi è
/// in una discussione confermata almeno 4, quella che il coordinatore vuole mostrare quanto una che aspetta.
pub fn pesi(sessioni: &[(u64, Sintesi)], attivo: Option<u64>, evidenziata: Option<u64>, discussioni: &[protocollo::InfoDiscussione]) -> Vec<Tessera> {
    let in_discussione = |id| protocollo::stato::in_discussione(id, discussioni);
    sessioni
        .iter()
        .map(|&(id, s)| Tessera {
            id,
            peso: if evidenziata == Some(id) { peso(Sintesi::AspettaTe, false, false) } else { peso(s, attivo == Some(id), in_discussione(id)) },
        })
        .collect()
}

/// Quanto resta in evidenza una tessera chiesta dal coordinatore.
pub const EVIDENZA: std::time::Duration = std::time::Duration::from_secs(8);

/// La tessera che il coordinatore vuole mostrare all'utente: si ingrandisce e si colora per
/// qualche secondo. Non diventa attiva e non prende la tastiera: quello lo fa solo un clic.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evidenza(Option<(u64, std::time::Instant)>);

impl Evidenza {
    pub fn chiedi(&mut self, id: u64, ora: std::time::Instant) {
        self.0 = Some((id, ora));
    }

    /// La tessera in evidenza adesso, se c'è.
    pub fn di(&self, ora: std::time::Instant) -> Option<u64> {
        self.0.filter(|(_, t)| ora.saturating_duration_since(*t) < EVIDENZA).map(|(id, _)| id)
    }

    /// Un clic dell'utente (o la tessera chiusa) la toglie.
    pub fn togli(&mut self) {
        self.0 = None;
    }
}

/// La tessera in cui si scrive resta dov'è finché non si invia.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fermo {
    pub ferma: Option<Ferma>,
    /// Il primo tasto è arrivato prima che la tessera fosse disposta: si ferma al prossimo disegno.
    pub in_attesa: Option<u64>,
}

impl Fermo {
    /// Un tasto (o un clic nel corpo) nella tessera `id`, che ora sta in `rett`.
    pub fn tasto(&mut self, id: u64, rett: Option<Rett>, invio: bool) {
        if invio {
            return self.libera();
        }
        if self.ferma.is_some_and(|f| f.id == id) {
            return;
        }
        self.ferma = rett.map(|rett| Ferma { id, rett });
        self.in_attesa = if rett.is_none() { Some(id) } else { None };
    }

    pub fn libera(&mut self) {
        *self = Fermo::default();
    }

    /// Dopo una disposizione: completa una ferma rimasta in attesa.
    pub fn disposta(&mut self, rett_di: impl Fn(u64) -> Option<Rett>) {
        if let Some(id) = self.in_attesa.take() {
            self.ferma = rett_di(id).map(|rett| Ferma { id, rett });
        }
    }
}

/// Colore dell'etichetta «in discussione», quello del segno della discussione.
pub const COLORE_DISCUSSIONE: u32 = 0xd9ccff;

/// Etichetta e colore dello stato nella tessera, con «in discussione» (vedi
/// `protocollo::stato::etichetta`).
pub fn stato(s: Sintesi, in_discussione: bool) -> (&'static str, u32) {
    let e = protocollo::stato::etichetta(s, in_discussione);
    (e, if e == "in discussione" { COLORE_DISCUSSIONE } else { colore(s) })
}

/// Colore dell'etichetta dello stato.
pub fn colore(s: Sintesi) -> u32 {
    match s {
        Sintesi::AspettaTe => 0xffb454,
        Sintesi::AspettaPrompt => 0x5ee0d0,
        Sintesi::InProduzione => 0xc8d3e6,
        Sintesi::Sconosciuto => 0x9fb3d1,
    }
}

/// Rettangolo a metà strada fra `da` e `a`, con `t` da 0 a 1 e un'uscita morbida.
pub fn tra(da: Rett, a: Rett, t: f32) -> Rett {
    let t = t.clamp(0., 1.);
    let e = 1. - (1. - t).powi(3);
    let m = |x: f32, y: f32| if t >= 1. { y } else { x + (y - x) * e };
    Rett { x: m(da.x, a.x), y: m(da.y, a.y), w: m(da.w, a.w), h: m(da.h, a.h) }
}

/// Titolo della tessera: il nome e, se ce ne sono, i sottoagenti attivi.
pub fn titolo(nome: &str, agenti: u32) -> String {
    if agenti == 0 { nome.to_string() } else { format!("{nome} (+{agenti})") }
}

/// Colori dei motori diversi da Claude, gli stessi del pannello «Nuova sessione».
pub const COLORE_CODEX: u32 = 0x7fd8a8;
pub const COLORE_GOOSE: u32 = 0x8fc7ff;

/// Il marchio della tessera per le sessioni che non usano Claude: «locale · <modello>» con il
/// colore delle sessioni locali, «Codex» e «Goose» con i loro. `None` per Claude.
pub fn marchio(info: &protocollo::Info) -> Option<(String, u32)> {
    match &info.locale {
        Some(m) => Some((format!("locale · {}", m.rsplit('/').next().unwrap_or(m).trim_end_matches("-GGUF")), crate::locali_vista::COLORE_LOCALE)),
        None if info.codex => Some(("Codex".into(), COLORE_CODEX)),
        None if info.goose => Some(("Goose".into(), COLORE_GOOSE)),
        None => None,
    }
}

/// Memoria leggibile: MB sotto il gigabyte, GB con un decimale (virgola) sopra.
pub fn formato_memoria(mb: u32) -> String {
    if mb < 1024 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", mb as f32 / 1024.).replace('.', ",")
    }
}

/// Colore caldo oltre le soglie, altrimenti quello tenue della barra.
pub const CALDO: u32 = 0xffb454;
pub const TENUE: u32 = 0x8b97ab;
pub const CPU_ALTA: f32 = 80.;
pub const MEMORIA_ALTA_MB: u32 = 2048;

pub fn colore_cpu(cpu: f32) -> u32 {
    if cpu > CPU_ALTA { CALDO } else { TENUE }
}

pub fn colore_memoria(mb: u32) -> u32 {
    if mb > MEMORIA_ALTA_MB { CALDO } else { TENUE }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mosaico::{Posto, disponi};

    #[test]
    fn evidenza_non_cambia_la_tessera_attiva() {
        let s = [(1, Sintesi::InProduzione), (2, Sintesi::InProduzione), (3, Sintesi::InProduzione)];
        let attivo = Some(1);
        let ora = std::time::Instant::now();
        let mut e = Evidenza::default();
        e.chiedi(3, ora);
        let p = pesi(&s, attivo, e.di(ora), &[]);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        // La tessera chiesta si ingrandisce; quella attiva resta attiva (pesa come prima).
        assert_eq!(di(3), 8.);
        assert_eq!(di(1), pesi(&s, attivo, None, &[]).iter().find(|t| t.id == 1).unwrap().peso);
        assert_eq!(e.di(ora + EVIDENZA), None, "dopo qualche secondo finisce");
    }

    #[test]
    fn titolo_con_agenti() {
        assert_eq!(titolo("s01", 3), "s01 (+3)");
        assert_eq!(titolo("s01", 0), "s01");
    }

    #[test]
    fn marchio_locale_col_suo_colore() {
        let info = |locale: Option<&str>, codex, goose| protocollo::Info {
            id: 1,
            cartella: "/x".into(),
            nome: "x".into(),
            uuid: String::new(),
            sintesi: Sintesi::AspettaPrompt,
            libera: false,
            coordinatore: false,
            sola_lettura: false,
            locale: locale.map(str::to_string),
            codex,
            goose,
        };
        assert_eq!(marchio(&info(Some("unsloth/Qwen3.5-9B-GGUF"), false, false)), Some(("locale · Qwen3.5-9B".into(), crate::locali_vista::COLORE_LOCALE)));
        assert_eq!(marchio(&info(None, true, false)), Some(("Codex".into(), COLORE_CODEX)));
        assert_eq!(marchio(&info(None, false, true)), Some(("Goose".into(), COLORE_GOOSE)));
        assert_eq!(marchio(&info(None, false, false)), None);
        // Tre colori diversi fra loro.
        assert!(crate::locali_vista::COLORE_LOCALE != COLORE_CODEX && COLORE_CODEX != COLORE_GOOSE);
    }

    #[test]
    fn etichetta_in_discussione() {
        assert_eq!(stato(Sintesi::AspettaPrompt, true), ("in discussione", COLORE_DISCUSSIONE));
        assert_eq!(stato(Sintesi::AspettaTe, true), ("aspetta te", colore(Sintesi::AspettaTe)));
        assert_eq!(stato(Sintesi::InProduzione, false), ("in produzione", colore(Sintesi::InProduzione)));
    }

    #[test]
    fn formato_memoria() {
        assert_eq!(super::formato_memoria(850), "850 MB");
        assert_eq!(super::formato_memoria(1229), "1,2 GB");
        assert_eq!(super::formato_memoria(1024), "1,0 GB");
        assert_eq!(super::formato_memoria(0), "0 MB");
    }

    #[test]
    fn colori_soglia() {
        assert_eq!(colore_cpu(79.9), TENUE);
        assert_eq!(colore_cpu(80.1), CALDO);
        assert_eq!(colore_memoria(2048), TENUE);
        assert_eq!(colore_memoria(2049), CALDO);
    }

    const AREA: Rett = Rett { x: 0., y: 0., w: 1600., h: 1000. };

    fn rett(p: &[(u64, Posto)], id: u64) -> Rett {
        p.iter()
            .find_map(|(i, p)| match p {
                Posto::Intera(r) if *i == id => Some(*r),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn pesi_da_stati() {
        let s = [(1, Sintesi::AspettaTe), (2, Sintesi::InProduzione), (3, Sintesi::Sconosciuto), (4, Sintesi::AspettaPrompt)];
        let p = pesi(&s, Some(2), None, &[]);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        assert_eq!((di(1), di(2), di(3), di(4)), (8., 7., 2., 7.));
        // Una sessione che aspetta resta a 8 anche quando ci si scrive.
        assert_eq!(pesi(&s, Some(1), None, &[]).iter().find(|t| t.id == 1).unwrap().peso, 8.);
    }

    /// Chi è in una discussione confermata pesa 4; una discussione da confermare non conta.
    #[test]
    fn pesi_in_discussione() {
        let d = |da, a, confermata| protocollo::InfoDiscussione {
            discussione: 1,
            da,
            a,
            progetto: String::new(),
            argomento: String::new(),
            confermata,
            attesa: None,
        };
        let s = [(1, Sintesi::InProduzione), (2, Sintesi::InProduzione), (3, Sintesi::InProduzione), (4, Sintesi::AspettaTe)];
        let p = pesi(&s, None, None, &[d(1, 2, true), d(3, 4, false), d(4, 1, true)]);
        let di = |id| p.iter().find(|t| t.id == id).unwrap().peso;
        assert_eq!((di(1), di(2), di(3), di(4)), (4., 4., 2., 8.));
        // La sessione che aspetta un prompt sta sopra quella in discussione, sotto la richiesta.
        let s = [(1, Sintesi::AspettaTe), (2, Sintesi::AspettaPrompt), (3, Sintesi::InProduzione)];
        let p = pesi(&s, None, None, &[d(3, 9, true)]);
        let ordine: Vec<f32> = p.iter().map(|t| t.peso).collect();
        assert_eq!(ordine, [8., 7., 4.]);
    }

    #[test]
    fn ferma_resta_ferma() {
        let mut s = vec![(1, Sintesi::InProduzione), (2, Sintesi::InProduzione), (3, Sintesi::AspettaPrompt)];
        let prima = disponi(AREA, &pesi(&s, Some(2), None, &[]), None);
        let mut f = Fermo::default();
        f.tasto(2, Some(rett(&prima, 2)), false);
        s[0].1 = Sintesi::AspettaTe;
        s[2].1 = Sintesi::InProduzione;
        let dopo = disponi(AREA, &pesi(&s, Some(2), None, &[]), f.ferma);
        assert_eq!(rett(&dopo, 2), rett(&prima, 2));
    }

    #[test]
    fn invio_libera() {
        let mut f = Fermo::default();
        let r = Rett { x: 1., y: 2., w: 300., h: 200. };
        f.tasto(5, Some(r), false);
        assert_eq!(f.ferma, Some(Ferma { id: 5, rett: r }));
        // Altri tasti non spostano la ferma.
        f.tasto(5, Some(Rett { x: 9., ..r }), false);
        assert_eq!(f.ferma.unwrap().rett, r);
        f.tasto(5, Some(r), true);
        assert_eq!(f.ferma, None);
        // Senza rettangolo la ferma aspetta la disposizione.
        f.tasto(6, None, false);
        assert_eq!(f.ferma, None);
        f.disposta(|id| (id == 6).then_some(r));
        assert_eq!(f.ferma, Some(Ferma { id: 6, rett: r }));
    }

    #[test]
    fn animazione_agli_estremi() {
        let (a, b) = (Rett { x: 0., y: 0., w: 10., h: 10. }, Rett { x: 100., y: 50., w: 20., h: 30. });
        assert_eq!(tra(a, b, 0.), a);
        assert_eq!(tra(a, b, 1.), b);
        assert_eq!(tra(a, b, 7.), b);
    }
}
