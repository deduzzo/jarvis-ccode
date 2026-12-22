// Impostazioni generali e di accessibilità, con il calcolo della dimensione dei caratteri.
//
// La dimensione è automatica: dipende da quanti terminali ci sono e da quanto è grande la
// finestra. Il fattore la moltiplica (accessibilità) e la minima impedisce che scenda sotto
// una soglia leggibile. In alternativa si può fissare una dimensione unica.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Peso nel mosaico della tessera in primo piano e di quelle a riposo.
pub const PESO_ATTIVO: f32 = 7.0;
pub const PESO_RIPOSO: f32 = 0.55;

/// Colonne che si vogliono vedere, a fattore 100%, nella tessera in primo piano e nelle altre.
const COLONNE_PRIMO: f32 = 110.0;
const COLONNE_MOSAICO: f32 = 60.0;
/// Le tessere a riposo sono in media larghe circa il doppio di quanto sono alte.
const FORMATO_MOSAICO: f32 = 1.8;

/// La tessera attiva prende il 60% del mosaico, finché non se ne trascina il bordo.
pub const LARGHEZZA_ATTIVA: f32 = 0.6;
pub const FATTORE: (f32, f32) = (0.6, 2.5);
pub const MINIMA: (f32, f32) = (6.0, 18.0);
pub const FISSA: (f32, f32) = (6.0, 28.0);
/// Limiti delle soglie degli avvisi (gli stessi del custode).
pub const CONTESTO_ALTO: (u8, u8) = (50, 99);
pub const MINUTI_BLOCCATA: (u32, u32) = (1, 240);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    #[default]
    Fascia,
    Sinistra,
    Destra,
    Riquadro,
    RiquadroSinistra,
    Separata,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Uscita {
    #[default]
    Chiedi,
    Iberna,
    Background,
}

/// Misure in punti. Finché non si trascina un bordo vale la misura automatica.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Coordinatore {
    pub preset: Preset,
    pub precedente: Preset,
    pub fascia: Option<f32>,
    pub sinistra: Option<f32>,
    pub destra: Option<f32>,
    pub riquadro: Option<(f32, f32)>,
    pub separata: Option<(f32, f32)>,
    pub in_primo_piano: bool,
    /// Con `None` il carattere segue lo spazio disponibile.
    pub carattere: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Impostazioni {
    pub uscita: Uscita,
    pub coordinatore: Coordinatore,
    /// Moltiplicatori dei pesi del mosaico, per ID persistente del custode.
    pub confine: Option<crate::zone::Confine>,
    /// Parte della larghezza del mosaico che spetta alla tessera attiva.
    pub larghezza_attiva: f32,
    /// La dimensione dei caratteri si adatta a terminali e finestra.
    pub automatica: bool,
    /// Moltiplica la dimensione automatica (1.0 = 100%).
    pub fattore: f32,
    /// Sotto questa dimensione (in punti) i caratteri non scendono mai.
    pub minima: f32,
    /// Dimensione unica, usata quando `automatica` è spenta.
    pub fissa: f32,
    /// Niente animazioni: il primo piano compare già sollevato.
    pub riduci_movimento: bool,
    /// Carattere dei terminali; se manca si sceglie il primo con le icone disponibile.
    pub carattere: Option<String>,
    /// Il coordinatore chiede alle sessioni di chiudere processi e sottoagenti appesi.
    pub chiedi_appesi: bool,
    /// Dopo l'approvazione il custode spegne il server del mockup.
    pub spegni_server_mockup: bool,
    /// La prima domanda fra due sessioni aperte aspetta la conferma.
    pub conferma_domande: bool,
    /// Cartelle che contengono i progetti (`~` = la cartella di casa).
    pub cartelle: Vec<String>,
    /// Minuti senza attività prima che una sessione ferma vada nella pila.
    pub minuti_pila: u32,
    /// Ore nella pila prima dello standby: la sessione si chiude e si riprende quando serve.
    pub ore_standby: u32,
    /// Il tema di colore, per nome; se manca o non c'è più, «Notte».
    pub tema: Option<String>,
    /// Effetto retrò: spento, solo la tessera attiva, tutte.
    pub retro: crate::retro::Modo,
    /// Il profilo retrò, per nome; se manca, quello predefinito.
    pub profilo_retro: Option<String>,
    /// Tema ed effetto retrò dei singoli terminali, per chiave di sessione (vedi `aspetto::chiave`).
    pub aspetti: std::collections::BTreeMap<String, crate::aspetto::Aspetto>,
    /// Ogni quante ore Jarvis CCode ricorda al coordinatore le revisioni di sicurezza (0: mai).
    pub ore_sicurezza: u32,
    /// Percentuale del contesto oltre la quale una sessione è segnalata (contesto alto).
    pub contesto_alto: u8,
    /// Minuti senza progressi, mentre lavora, prima che una sessione sia «bloccata».
    pub minuti_bloccata: u32,
    /// Indirizzo di Unsloth Studio (`host:porta`); vuoto: quello che dice Unsloth, di solito
    /// 127.0.0.1:8888.
    pub unsloth_indirizzo: String,
    /// Variabili d'ambiente in più per le sessioni locali.
    pub unsloth_variabili: std::collections::BTreeMap<String, String>,
    /// La configurazione iniziale (cartella, coordinatore, progetti) è fatta. Un file salvato
    /// prima che esistesse vale come «fatta»: la vede solo chi non ha ancora un file.
    pub configurata: bool,
}

impl Default for Impostazioni {
    fn default() -> Self {
        Self {
            uscita: Uscita::Chiedi,
            coordinatore: Coordinatore::default(),
            confine: None,
            larghezza_attiva: LARGHEZZA_ATTIVA,
            automatica: true,
            fattore: 1.0,
            minima: 7.0,
            fissa: 12.0,
            riduci_movimento: false,
            carattere: None,
            chiedi_appesi: true,
            spegni_server_mockup: true,
            conferma_domande: false,
            cartelle: vec!["~/dev".into()],
            minuti_pila: 30,
            ore_standby: 2,
            tema: None,
            retro: crate::retro::Modo::Spento,
            profilo_retro: None,
            aspetti: Default::default(),
            ore_sicurezza: 24,
            contesto_alto: 85,
            minuti_bloccata: 10,
            unsloth_indirizzo: String::new(),
            unsloth_variabili: Default::default(),
            configurata: true,
        }
    }
}

/// Un percorso sotto la casa si scrive con `~`, come nelle impostazioni.
pub fn con_tilde(p: &std::path::Path, casa: &std::path::Path) -> String {
    match p.strip_prefix(casa) {
        Ok(r) if r.as_os_str().is_empty() => "~".into(),
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

fn entro(v: f32, (min, max): (f32, f32), altrimenti: f32) -> f32 {
    if v.is_finite() { v.clamp(min, max) } else { altrimenti }
}

impl Impostazioni {
    /// In automatico si punta a 60 colonne, senza superare il 125% del carattere
    /// del mosaico. In una colonna stretta ne teniamo almeno 40 se la minima lo consente.
    pub fn carattere_coordinatore(&self, larghezza_testo: f32, rapporto: f32, mosaico: f32) -> f32 {
        let f = self.coordinatore.carattere.unwrap_or_else(|| {
            let rapporto = rapporto_valido(rapporto);
            let punti = larghezza_testo / (COLONNE_MOSAICO * rapporto) * self.fattore;
            let tetto = (mosaico * 1.25).min(larghezza_testo / (40. * rapporto));
            // Arrotonda il tetto per difetto per non perdere l'ultima colonna.
            (punti * 2.).round().min((tetto * 2.).floor()) / 2.
        });
        f.clamp(self.minima, FISSA.1)
    }

    /// La cartella dei progetti come si legge in alto: la prima, più quante altre ce ne sono.
    pub fn etichetta_cartelle(&self) -> String {
        match self.cartelle.as_slice() {
            [] => "Scegli la cartella dei progetti".into(),
            [una] => una.clone(),
            [prima, altre @ ..] => format!("{prima} +{}", altre.len()),
        }
    }

    /// La richiesta che porta al custode le soglie degli avvisi.
    pub fn soglie_avvisi(&self) -> protocollo::Richiesta {
        protocollo::Richiesta::SoglieAvvisi { contesto_pct: self.contesto_alto, minuti_bloccata: self.minuti_bloccata }
    }

    /// La richiesta che porta al custode indirizzo di Unsloth e variabili delle sessioni locali.
    pub fn impostazioni_locali(&self) -> protocollo::Richiesta {
        protocollo::Richiesta::ImpostazioniLocali {
            indirizzo: self.unsloth_indirizzo.clone(),
            variabili: self.unsloth_variabili.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        }
    }

    /// Le cartelle dei progetti come percorsi assoluti.
    pub fn radici(&self) -> Vec<PathBuf> {
        sistema::cartelle::radici_progetti(&self.cartelle, &sistema::cartelle::casa())
    }

    /// Riporta i valori nei loro limiti (un file modificato a mano può contenere di tutto).
    pub fn sistemata(mut self) -> Self {
        let d = Self::default();
        self.fattore = (entro(self.fattore, FATTORE, d.fattore) * 20.).round() / 20.;
        self.minima = entro(self.minima, MINIMA, d.minima).round();
        self.fissa = entro(self.fissa, FISSA, d.fissa).round();
        let c = &mut self.coordinatore;
        if c.precedente == Preset::Separata {
            c.precedente = Preset::Fascia;
        }
        c.carattere = c.carattere.filter(|v| v.is_finite()).map(|v| v.clamp(FISSA.0, FISSA.1));
        c.separata = c.separata.filter(|(w, h)| w.is_finite() && h.is_finite() && *w > 0. && *h > 0.);
        self.carattere = self.carattere.filter(|c| !c.trim().is_empty());
        self.minuti_pila = self.minuti_pila.clamp(5, 240);
        self.ore_standby = self.ore_standby.clamp(1, 24);
        self.confine = self.confine.filter(|(_, q)| q.is_finite()).map(|(verso, q)| (verso, crate::zone::scatto(q)));
        // A scatti anche le misure salvate quando il bordo era libero.
        self.larghezza_attiva = (entro(self.larghezza_attiva, (0.05, 0.95), d.larghezza_attiva) * 20.).round() / 20.;
        self.aspetti.retain(|_, a| !a.vuoto());
        self.ore_sicurezza = self.ore_sicurezza.min(168);
        self.contesto_alto = self.contesto_alto.clamp(CONTESTO_ALTO.0, CONTESTO_ALTO.1);
        self.minuti_bloccata = self.minuti_bloccata.clamp(MINUTI_BLOCCATA.0, MINUTI_BLOCCATA.1);
        self
    }

    /// Legge il file; se è rovinato restituisce le impostazioni predefinite. Se manca è il primo
    /// avvio su questo Mac: le predefinite, con la configurazione iniziale da fare.
    pub fn carica(percorso: &Path) -> Self {
        match std::fs::read_to_string(percorso) {
            Ok(testo) => serde_json::from_str::<Self>(&testo).unwrap_or_default().sistemata(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self { configurata: false, ..Self::default() },
            Err(_) => Self::default(),
        }
    }

    /// Scrive su un file a parte e poi lo rinomina: un'interruzione non lascia il file a metà.
    pub fn salva(&self, percorso: &Path) -> std::io::Result<()> {
        if let Some(cartella) = percorso.parent() {
            std::fs::create_dir_all(cartella)?;
        }
        // Nome del provvisorio diverso per ogni processo: due Jarvis CCode aperte non si pestano i piedi.
        let provvisorio = percorso.with_extension(format!("json.{}.nuovo", std::process::id()));
        let mut f = std::fs::File::create(&provvisorio)?;
        std::io::Write::write_all(&mut f, &serde_json::to_vec_pretty(self).expect("sempre serializzabile"))?;
        f.sync_all()?;
        std::fs::rename(provvisorio, percorso)
    }
}

/// Le variabili delle sessioni locali scritte in una riga: `NOME=valore`, separate da spazi.
/// Nomi in maiuscolo (lettere, cifre, `_`), valori senza spazi.
pub fn analizza_variabili(testo: &str) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut v = std::collections::BTreeMap::new();
    for pezzo in testo.split_whitespace() {
        let (k, x) = pezzo.split_once('=').ok_or_else(|| format!("«{pezzo}»: manca «=»"))?;
        let nome_buono = !k.is_empty() && !k.starts_with(|c: char| c.is_ascii_digit()) && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if !nome_buono {
            return Err(format!("«{k}»: il nome va in maiuscolo, con lettere, cifre e _"));
        }
        v.insert(k.to_string(), x.to_string());
    }
    Ok(v)
}

/// Le variabili in una riga, come le legge [`analizza_variabili`].
pub fn scrivi_variabili(v: &std::collections::BTreeMap<String, String>) -> String {
    v.iter().map(|(k, x)| format!("{k}={x}")).collect::<Vec<_>>().join(" ")
}

/// Dove stanno le impostazioni: `REGIA_IMPOSTAZIONI`, altrimenti Application Support.
pub fn percorso() -> PathBuf {
    if let Some(p) = std::env::var_os("REGIA_IMPOSTAZIONI") {
        return PathBuf::from(p);
    }
    sistema::cartelle::dati(&sistema::cartelle::casa()).join("impostazioni.json")
}

/// Dimensioni dei caratteri, in punti, per la tessera in primo piano e per le altre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimensioni {
    pub primo: f32,
    pub mosaico: f32,
}

fn rapporto_valido(rapporto: f32) -> f32 {
    if rapporto.is_finite() && rapporto > 0.1 { rapporto } else { 0.6 }
}

impl Impostazioni {
    fn rifinisci(&self, grezza: f32, min: f32, max: f32) -> f32 {
        let d = grezza.clamp(min, max) * self.fattore;
        (d.max(self.minima) * 2.).round() / 2.
    }

    /// Si calcola prima dei tagli. Dipende solo dall'area del mosaico, dal numero
    /// di terminali e dal carattere scelto, così resta stabile al cambio di attiva.
    pub fn carattere_mosaico(&self, area: (f32, f32), terminali: usize, rapporto: f32) -> f32 {
        if !self.automatica {
            return self.fissa;
        }
        let n = terminali.max(1) as f32;
        let quota = if n > 1. { PESO_RIPOSO / (PESO_ATTIVO + PESO_RIPOSO * (n - 1.)) } else { 1. };
        let superficie = area.0.max(0.) * area.1.max(0.) * quota;
        let larghezza = (superficie * FORMATO_MOSAICO).sqrt().min(area.0.max(0.));
        self.rifinisci(larghezza / (COLONNE_MOSAICO * rapporto_valido(rapporto)), 7., 12.)
    }

    /// Dopo i tagli conosciamo anche lo spazio disponibile per ingrandire l'attiva.
    pub fn dimensioni(&self, mosaico: f32, larghezza_primo: Option<f32>, rapporto: f32) -> Dimensioni {
        let primo = match larghezza_primo {
            Some(l) if self.automatica => self.rifinisci(l / (COLONNE_PRIMO * rapporto_valido(rapporto)), 10., 16.).max(mosaico),
            _ => mosaico,
        };
        Dimensioni { primo, mosaico }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    const R: f32 = 0.6;

    fn dimensioni(imp: &Impostazioni, area: (f32, f32), n: usize, primo: Option<f32>, rapporto: f32) -> Dimensioni {
        imp.dimensioni(imp.carattere_mosaico(area, n, rapporto), primo, rapporto)
    }

    #[test]
    fn coordinatore_in_fascia_larga_limitato_dal_mosaico() {
        let mut imp = auto();
        assert_eq!(imp.carattere_coordinatore(1370., R, 12.), 15.);
        assert_eq!(imp.carattere_coordinatore(1370., R, 8.), 10.);
        imp.coordinatore.carattere = Some(25.);
        assert_eq!(imp.carattere_coordinatore(1370., R, 8.), 25.);
    }

    #[test]
    fn coordinatore_stretto_tiene_quaranta_colonne_se_la_minima_lo_consente() {
        let mut imp = Impostazioni { fattore: 2., ..auto() };
        assert_eq!(imp.carattere_coordinatore(240., R, 16.), 10.);
        imp.minima = 12.;
        assert_eq!(imp.carattere_coordinatore(240., R, 16.), 12.);
    }

    #[test]
    fn coordinatore_automatico_circa_sessanta_colonne_e_accessibilita() {
        let mut imp = auto();
        assert_eq!(imp.carattere_coordinatore(360., R, 12.), 10.);
        assert_eq!(imp.carattere_coordinatore(600., 0.5, 16.), 20.);
        imp.fattore = 1.5;
        imp.minima = 12.;
        assert_eq!(imp.carattere_coordinatore(360., R, 18.), 15.);
        assert_eq!(imp.carattere_coordinatore(80., R, 18.), 12.);
        assert_eq!(imp.carattere_coordinatore(4000., R, 24.), 28.);
        assert_eq!(imp.carattere_coordinatore(360., f32::NAN, 18.), 15.);
    }

    #[test]
    fn coordinatore_con_carattere_indipendente_dal_mosaico() {
        let mut imp = Impostazioni { automatica: false, fissa: 18., ..auto() };
        imp.coordinatore.carattere = Some(13.);
        assert_eq!(imp.carattere_coordinatore(600., R, imp.fissa), 13.);
        assert_eq!(imp.carattere_coordinatore(300., R, imp.fissa), 13.);
        imp.coordinatore.carattere = None;
        assert_eq!(imp.carattere_coordinatore(360., R, imp.fissa), 10.);
        assert_eq!(imp.fissa, 18.);
    }

    #[test]
    fn coordinatore_con_valori_non_validi_puo_sempre_rientrare() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        std::fs::write(&f, r#"{"coordinatore":{"precedente":"separata","carattere":420,"separata":[-5,0]},"confine":[true,7.0],"larghezza_attiva":0.6372,"proporzioni":{"7":1.5}}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert_eq!(imp.coordinatore.precedente, Preset::Fascia);
        assert_eq!(imp.coordinatore.carattere, Some(28.));
        assert_eq!(imp.coordinatore.separata, None);
        assert_eq!(imp.confine, Some((true, 11. / 12.)));
        assert_eq!(imp.larghezza_attiva, 0.65, "una misura salvata quando il bordo era libero");
    }

    #[test]
    fn coordinatore_di_serie_anche_con_il_vecchio_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        std::fs::write(&f, r#"{"fattore":1.25,"tema":"Notte"}"#).unwrap();
        let letta = Impostazioni::carica(&f);
        assert_eq!(letta.fattore, 1.25);
        for imp in [letta, auto()] {
            let v = serde_json::to_value(imp).unwrap();
            assert_eq!(v["coordinatore"]["preset"], "fascia");
            assert!(v["coordinatore"]["fascia"].is_null());
            assert!(v["coordinatore"]["carattere"].is_null());
            assert!(v["confine"].is_null());
        }
    }

    #[test]
    fn coordinatore_e_confine_sopravvivono_al_riavvio() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        let c = serde_json::json!({
            "preset": "separata", "precedente": "sinistra", "fascia": 240.0,
            "sinistra": 380.0, "destra": 320.0, "riquadro": [300.0,450.0], "separata": [620.0,410.0],
            "in_primo_piano": true, "carattere": 13.0
        });
        let confine = serde_json::json!([false, 0.5]);
        std::fs::write(&f, serde_json::json!({"coordinatore": c, "confine": confine}).to_string()).unwrap();
        Impostazioni::carica(&f).salva(&f).unwrap();
        let imp = serde_json::to_value(Impostazioni::carica(&f)).unwrap();
        for (campo, valore) in c.as_object().unwrap() {
            assert_eq!(&imp["coordinatore"][campo], valore, "{campo}");
        }
        assert_eq!(imp["confine"], confine);
    }

    /// Un file salvato prima che esistesse l'impostazione la lascia accesa.
    #[test]
    fn appesi_acceso_nei_file_vecchi() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        std::fs::write(&f, r#"{"automatica":true,"fattore":1.2}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert!(imp.chiedi_appesi);
        assert!((imp.fattore - 1.2).abs() < 1e-6);
    }
    fn auto() -> Impostazioni {
        Impostazioni::default()
    }

    #[test]
    fn piu_terminali_caratteri_piu_piccoli() {
        let pochi = dimensioni(&auto(), (1600., 1000.), 4, None, R).mosaico;
        let tanti = dimensioni(&auto(), (1600., 1000.), 30, None, R).mosaico;
        assert!(tanti < pochi, "4 terminali {pochi}, 30 terminali {tanti}");
    }

    #[test]
    fn finestra_piu_grande_caratteri_piu_grandi() {
        let piccola = dimensioni(&auto(), (800., 500.), 12, None, R).mosaico;
        let grande = dimensioni(&auto(), (2400., 1400.), 12, None, R).mosaico;
        assert!(grande > piccola, "piccola {piccola}, grande {grande}");
    }

    #[test]
    fn il_primo_piano_non_e_mai_piu_piccolo_del_mosaico() {
        let d = dimensioni(&auto(), (1600., 1000.), 12, Some(300.), R);
        assert!(d.primo >= d.mosaico);
        let d = dimensioni(&auto(), (1600., 1000.), 12, Some(860.), R);
        assert!(d.primo > d.mosaico, "{d:?}");
    }

    #[test]
    fn il_fattore_ingrandisce() {
        let normale = dimensioni(&auto(), (1600., 1000.), 12, Some(860.), R);
        let grande = dimensioni(&Impostazioni { fattore: 1.5, ..auto() }, (1600., 1000.), 12, Some(860.), R);
        assert!(grande.primo > normale.primo && grande.mosaico > normale.mosaico);
    }

    #[test]
    fn la_minima_vale_sempre() {
        let imp = Impostazioni { minima: 11., ..auto() };
        let d = dimensioni(&imp, (800., 500.), 30, Some(200.), R);
        assert!(d.mosaico >= 11. && d.primo >= 11., "{d:?}");
    }

    #[test]
    fn la_fissa_ignora_terminali_e_finestra() {
        let imp = Impostazioni { automatica: false, fissa: 15., ..auto() };
        let d = dimensioni(&imp, (800., 500.), 30, Some(200.), R);
        assert_eq!(d, Dimensioni { primo: 15., mosaico: 15. });
    }

    #[test]
    fn mezzi_punti_e_valori_strani() {
        let d = dimensioni(&auto(), (1600., 1000.), 12, Some(860.), R);
        assert_eq!((d.primo * 2.).fract(), 0.);
        assert_eq!((d.mosaico * 2.).fract(), 0.);
        let d = dimensioni(&auto(), (0., 0.), 0, Some(f32::NAN), f32::NAN);
        assert!(d.primo.is_finite() && d.mosaico >= auto().minima);
    }

    #[test]
    fn file_rovinato_o_assurdo() {
        let cartella = std::env::temp_dir().join(format!("regia-prova-{}", std::process::id()));
        let f = cartella.join("impostazioni.json");
        std::fs::create_dir_all(&cartella).unwrap();
        std::fs::write(&f, "{ non è json").unwrap();
        assert_eq!(Impostazioni::carica(&f), Impostazioni::default());
        std::fs::write(&f, r#"{"fattore": 40, "minima": -3, "fissa": 1e9, "carattere": "  "}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert_eq!((imp.fattore, imp.minima, imp.fissa, imp.carattere), (2.5, 6., 28., None));
        assert!(imp.automatica, "i campi mancanti prendono il predefinito");
        std::fs::remove_dir_all(&cartella).unwrap();
    }

    #[test]
    fn cartella_dei_progetti_in_alto() {
        let casa = std::path::Path::new("/Users/prova");
        let imp = Impostazioni { cartelle: vec!["~/dev".into()], ..auto() };
        assert_eq!(imp.etichetta_cartelle(), "~/dev");
        let imp = Impostazioni { cartelle: vec!["~/dev".into(), "/Volumes/Lavoro".into()], ..auto() };
        assert_eq!(imp.etichetta_cartelle(), "~/dev +1");
        let imp = Impostazioni { cartelle: vec![], ..auto() };
        assert_eq!(imp.etichetta_cartelle(), "Scegli la cartella dei progetti");
        assert_eq!(con_tilde(std::path::Path::new("/Users/prova/dev/x"), casa), "~/dev/x");
        assert_eq!(con_tilde(casa, casa), "~");
        assert_eq!(con_tilde(std::path::Path::new("/Volumes/Lavoro"), casa), "/Volumes/Lavoro");
    }

    #[test]
    fn primo_avvio_solo_senza_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        // Nessun file: Mac nuovo, la configurazione iniziale è da fare.
        assert!(!Impostazioni::carica(&f).configurata);
        // Un file di una versione di prima, senza il campo: chi c'era già non la vede.
        std::fs::write(&f, r#"{"automatica":true,"cartelle":["~/lavoro"]}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert!(imp.configurata);
        assert_eq!(imp.cartelle, vec!["~/lavoro".to_string()]);
        // Un file rovinato non la fa ricomparire.
        std::fs::write(&f, "{ rotto").unwrap();
        assert!(Impostazioni::carica(&f).configurata);
    }

    #[test]
    fn primo_avvio_giro_completo() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("sotto/impostazioni.json");
        let mut imp = Impostazioni::carica(&f);
        assert!(!imp.configurata);
        // Scelta la cartella si salva, ma la configurazione non è finita: se si esce ricompare.
        imp.cartelle = vec!["~/progetti".into()];
        imp.salva(&f).unwrap();
        let mut imp = Impostazioni::carica(&f);
        assert!(!imp.configurata && imp.cartelle == vec!["~/progetti".to_string()]);
        // «Fatto»: non ricompare più.
        imp.configurata = true;
        imp.salva(&f).unwrap();
        assert!(Impostazioni::carica(&f).configurata);
        // «Rifai la configurazione iniziale» la riapre senza perdere il resto.
        let mut imp = Impostazioni::carica(&f);
        imp.configurata = false;
        imp.salva(&f).unwrap();
        let imp = Impostazioni::carica(&f);
        assert!(!imp.configurata && imp.cartelle == vec!["~/progetti".to_string()]);
    }

    #[test]
    fn salva_e_rilegge() {
        let cartella = std::env::temp_dir().join(format!("regia-prova-salva-{}", std::process::id()));
        let f = cartella.join("sotto/impostazioni.json");
        let imp = Impostazioni { fattore: 1.25, riduci_movimento: true, carattere: Some("Menlo".into()), ..auto() };
        imp.salva(&f).unwrap();
        assert_eq!(Impostazioni::carica(&f), imp);
        assert!(!f.with_extension(format!("json.{}.nuovo", std::process::id())).exists());
        std::fs::remove_dir_all(&cartella).unwrap();
    }

    #[test]
    fn conferma_domande_spenta_di_serie_e_scelta_salvata() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        for (prima, attivo) in [(r#"{"automatica":true}"#, false), (r#"{"conferma_domande":true}"#, true)] {
            std::fs::write(&f, prima).unwrap();
            Impostazioni::carica(&f).salva(&f).unwrap();
            assert_eq!(Impostazioni::carica(&f).conferma_domande, attivo);
        }
    }

    #[test]
    fn spegni_server_mockup_di_serie_e_scelta_salvata() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        for (prima, attivo) in [(r#"{"automatica":true}"#, true), (r#"{"spegni_server_mockup":false}"#, false)] {
            std::fs::write(&f, prima).unwrap();
            Impostazioni::carica(&f).salva(&f).unwrap();
            let dopo: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
            assert_eq!(dopo["spegni_server_mockup"], attivo);
        }
    }

    #[test]
    fn soglie_degli_avvisi() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        // Un file di prima: le soglie di sempre, 85% e 10 minuti.
        std::fs::write(&f, r#"{"automatica":true}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert_eq!((imp.contesto_alto, imp.minuti_bloccata), (85, 10));
        // Valori assurdi tornano nei limiti.
        std::fs::write(&f, r#"{"contesto_alto": 5, "minuti_bloccata": 0}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert_eq!((imp.contesto_alto, imp.minuti_bloccata), (50, 1));
        std::fs::write(&f, r#"{"contesto_alto": 120, "minuti_bloccata": 9999}"#).unwrap();
        let imp = Impostazioni::carica(&f);
        assert_eq!((imp.contesto_alto, imp.minuti_bloccata), (99, 240));
        // Scelte e salvate, si rileggono uguali.
        let imp = Impostazioni { contesto_alto: 70, minuti_bloccata: 20, ..auto() };
        imp.salva(&f).unwrap();
        assert_eq!(Impostazioni::carica(&f), imp);
    }

    #[test]
    fn variabili_delle_sessioni_locali() {
        let v = analizza_variabili("  CLAUDE_CODE_MAX_OUTPUT_TOKENS=8000   API_TIMEOUT_MS=600000 ").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v["API_TIMEOUT_MS"], "600000");
        assert_eq!(scrivi_variabili(&v), "API_TIMEOUT_MS=600000 CLAUDE_CODE_MAX_OUTPUT_TOKENS=8000");
        assert_eq!(analizza_variabili(&scrivi_variabili(&v)).unwrap(), v);
        assert!(analizza_variabili("").unwrap().is_empty());
        assert!(analizza_variabili("SENZA_UGUALE").is_err());
        assert!(analizza_variabili("minuscolo=1").is_err());
        assert!(analizza_variabili("1X=1").is_err());
        // Arrivano al custode con l'indirizzo; un file di prima non li ha.
        let imp = Impostazioni { unsloth_indirizzo: "127.0.0.1:9999".into(), unsloth_variabili: v, ..auto() };
        assert!(matches!(imp.impostazioni_locali(), protocollo::Richiesta::ImpostazioniLocali { indirizzo, variabili } if indirizzo == "127.0.0.1:9999" && variabili.len() == 2));
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("impostazioni.json");
        std::fs::write(&f, r#"{"automatica":true}"#).unwrap();
        let vecchie = Impostazioni::carica(&f);
        assert!(vecchie.unsloth_indirizzo.is_empty() && vecchie.unsloth_variabili.is_empty());
        imp.salva(&f).unwrap();
        assert_eq!(Impostazioni::carica(&f), imp);
    }

    #[test]
    fn ibernazione_chiedi_per_default_e_ricorda_entrambe_le_scelte() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("impostazioni.json");
        for (prima, dopo) in [("{}", "chiedi"), (r#"{"uscita":"iberna"}"#, "iberna"), (r#"{"uscita":"background"}"#, "background")] {
            std::fs::write(&file, prima).unwrap();
            Impostazioni::carica(&file).salva(&file).unwrap();
            let impostazioni: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert_eq!(impostazioni["uscita"], dopo);
        }
    }
}
