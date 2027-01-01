//! Che cosa il telefono può chiedere al custode, per livello del dispositivo.

use protocollo::{Evento, Richiesta};
use serde::{Deserialize, Serialize};

/// Quanto può fare un dispositivo abbinato. Ogni livello comprende i precedenti.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Livello {
    /// Legge sessioni, schermi e richieste.
    Osserva,
    /// In più risponde a permessi, domande e proposte.
    Risponde,
    /// In più scrive nelle sessioni, le apre e le chiude.
    Completo,
}

/// `r` può arrivare al custode da un dispositivo di livello `l`?
///
/// Elenco positivo con `match` esaustivo e senza `_`: una richiesta nuova del protocollo non
/// compila finché qualcuno non decide in quale gruppo sta.
pub fn ammessa(r: &Richiesta, l: Livello) -> bool {
    use Richiesta as R;
    let serve = match r {
        R::Iscriviti
        | R::Elenco
        | R::Schermo { .. }
        | R::Cerca { .. }
        | R::ModelliLocali
        // Sola lettura: la chat del coordinatore (il custode la dà solo per la sua sessione) e il
        // testo di un rapporto di revisione.
        | R::UltimeRisposte { .. }
        | R::Conversazione { .. }
        | R::Rapporto { .. }
        // Le anteprime degli schermi per il mosaico: sola lettura, come `Schermo`.
        | R::Anteprime => Livello::Osserva,
        R::RispondiPermesso { consenti: false, .. }
        | R::ConsentiLetto { .. }
        | R::RispondiDomanda { .. }
        | R::Rispondi { .. }
        | R::Lascia { .. }
        | R::InviaProposta { .. }
        | R::ScartaProposta { .. }
        | R::TogliConsiglio { .. }
        | R::IgnoraAttesa { .. }
        | R::ConfermaDiscussione { .. }
        | R::ChiudiDiscussione { .. }
        | R::ConfermaRevisione { .. }
        // La scelta su un mockup è dell'utente, come nella finestra: il telefono è l'utente.
        | R::RispondiMockup { .. }
        | R::Riprendi { .. }
        // Con un programma che usa il mouse lo scorrimento diventa un evento della rotella scritto
        // nel terminale (può muovere la selezione di un menu): non è più sola lettura.
        | R::Scorri { .. } => Livello::Risponde,
        R::Tasti { .. }
        | R::Incolla { .. }
        | R::ModificaProposta { .. }
        | R::UsaConsiglio { .. }
        | R::Ferma { .. }
        | R::Apri { .. }
        | R::ApriSolaLettura { .. }
        | R::ApriProfilo { .. }
        | R::ApriLocale { .. }
        | R::Chiudi { .. }
        | R::ScegliCoordinatore { .. } => Livello::Completo,
        // Mai, a nessun livello: porta dei segnali, terminale libero, impostazioni, Docker e
        // ciò che la spec non ha ancora assegnato. Un «Consenti» senza impronta potrebbe valere
        // per un comando mai letto (un custode riavviato riusa i numeri): dal telefono no.
        R::RispondiPermesso { consenti: true, .. }
        | R::RispondiDeploy { .. }
        | R::Iberna { .. }
        | R::Continua { .. }
        | R::IgnoraInterruzione { .. }
        | R::ScartaBozza { .. }
        | R::Segnale { .. }
        | R::Strumento { .. }
        | R::Attendi { .. }
        | R::Mockup { .. }
        | R::CercaDa { .. }
        | R::ChiediApertura { .. }
        | R::Dimensione { .. }
        | R::Blocca { .. }
        | R::Sblocca { .. }
        | R::ApriLibero { .. }
        | R::ApriServizio { .. }
        | R::Accedi { .. }
        | R::InstallaSox
        | R::RimuoviDocker { .. }
        | R::ProfiloPredefinito { .. }
        | R::MinutiPila { .. }
        | R::MinutiStandby { .. }
        | R::Sospendi { .. }
        | R::RiavviaSessioni
        | R::Decisioni { .. }
        | R::RivediDecisione { .. }
        | R::SpegniServerMockup { .. }
        | R::ConfermaDomande { .. }
        | R::SoglieAvvisi { .. }
        | R::ImpostazioniLocali { .. }
        | R::OreSicurezza { .. }
        | R::Cartelle { .. }
        | R::Coordinatore { .. }
        | R::FileSalvato { .. }
        | R::Dettatura { .. }
        | R::Attiva { .. }
        | R::Ingrandita { .. }
        | R::ResiduiDocker
        // La gestione del telefono sta solo nella finestra: nessun telefono abbina o revoca.
        | R::Telefono { .. }
        | R::Abbina
        | R::AnnullaAbbinamento
        | R::ConfermaAbbinamento { .. }
        | R::Dispositivi
        | R::RevocaDispositivo { .. }
        // Le notifiche: la registrazione la intercetta il ponte prima del filtro, le credenziali
        // e la prova stanno nella finestra.
        | R::RegistraNotifiche { .. }
        | R::CredenzialiPush { .. }
        | R::ProvaNotifica
        // Chi risponde lo dice il ponte, mai il telefono: un telefono non si spaccia per un altro.
        | R::Provenienza { .. } => return false,
    };
    l >= serve
}

/// `e` può uscire verso un telefono? Ciò che riguarda l'abbinamento e i dispositivi (il QR con
/// l'invito, i codici, l'elenco) resta sul Mac. Stesso `match` esaustivo senza `_`.
pub fn evento_al_telefono(e: &Evento) -> bool {
    use Evento as E;
    match e {
        E::Ibernazione { .. } | E::IbernazioneFallita { .. } | E::Riavvio { .. } | E::Accesso { .. } | E::Interruzione { .. } | E::Bozza { .. } => false,
        E::StatoTelefono { .. } | E::QrAbbinamento { .. } | E::DaConfermare { .. } | E::AbbinamentoChiuso { .. } | E::Dispositivi { .. } | E::StatoPush { .. } => false,
        // Riguarda il mosaico del Mac: un telefono di una versione precedente non lo conosce.
        E::PrimoPiano { .. } => false,
        // Il registro e le sue notifiche restano nella finestra.
        E::Decisioni { .. } | E::DecisioneRegistrata { .. } => false,
        // Un deploy si autorizza solo dalla finestra.
        E::Deploy { .. } | E::DeployChiuso { .. } => false,
        // Arrivano al telefono come notifiche push; l'app aperta vede già la sessione sparire e il
        // coordinatore spento, e una versione precedente non conosce questi eventi.
        E::UscitaConErrore { .. } | E::CoordinatoreFermo { .. } => false,
        E::ModelliLocali { .. }
        | E::ResiduiDocker { .. }
        | E::DockerRimossi { .. }
        | E::Revisione { .. }
        | E::MancaSox { .. }
        | E::SoxInstallato { .. }
        | E::Discussione { .. }
        | E::DiscussioneChiusa { .. }
        | E::EsitoStrumento { .. }
        | E::Proposta { .. }
        | E::PropostaChiusa { .. }
        | E::StatoCoordinatore { .. }
        | E::Scheda { .. }
        | E::Sessioni { .. }
        | E::Aperta { .. }
        | E::Stato { .. }
        | E::Righe { .. }
        | E::Uscita { .. }
        | E::Misure { .. }
        | E::Appesi { .. }
        | E::Attenzione { .. }
        | E::Trovati { .. }
        | E::Apertura { .. }
        | E::Domanda { .. }
        | E::DomandaChiusa { .. }
        | E::RispostaMockup { .. }
        | E::MockupAperto { .. }
        | E::MockupChiuso { .. }
        | E::RichiestaAperta { .. }
        | E::RichiestaChiusa { .. }
        | E::Decisione { .. }
        | E::Risorse { .. }
        | E::Standby { .. }
        | E::FuoriStandby { .. }
        | E::Pila { .. }
        | E::Errore { .. }
        | E::Risposte { .. }
        | E::Conversazione { .. }
        | E::Rapporto { .. }
        | E::Anteprime { .. }
        | E::Fatto => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocollo::{EsitoMockup, ModoCoordinatore, Richiesta as R};

    fn osserva() -> Vec<R> {
        vec![
            R::Iscriviti,
            R::Elenco,
            R::Schermo { id: 1 },
            R::Cerca { testo: "x".into() },
            R::ModelliLocali,
            R::UltimeRisposte { id: 1 },
            R::Conversazione { id: 1, prima: None, versione: Some("45".into()) },
            R::Conversazione { id: 1, prima: Some("123:2".into()), versione: None },
            R::Rapporto { revisione: 1 },
            R::Anteprime,
        ]
    }
    fn risponde() -> Vec<R> {
        vec![
            R::RispondiPermesso { richiesta: 1, consenti: false },
            R::Scorri { id: 1, righe: 3, punto: None },
            R::ConsentiLetto { richiesta: 1, impronta: "x".into() },
            R::RispondiDomanda { richiesta: 1, risposte: vec![] },
            R::Rispondi { domanda: 1, si: true },
            R::Lascia { richiesta: 1 },
            R::InviaProposta { proposta: 1 },
            R::ScartaProposta { proposta: 1 },
            R::TogliConsiglio { id: 1 },
            R::ConfermaDiscussione { discussione: 1, si: true },
            R::ChiudiDiscussione { discussione: 1 },
            R::ConfermaRevisione { revisione: 1, si: true },
            R::RispondiMockup { mockup: 1, esito: EsitoMockup::Rimandato, foto: None },
            R::RispondiMockup {
                mockup: 2,
                esito: EsitoMockup::Approvato { variante: "A".into() },
                foto: Some("m2-1234.png".into()),
            },
            R::Riprendi { id: 1 },
        ]
    }
    fn completo() -> Vec<R> {
        vec![
            R::Tasti { id: 1, b64: "YQ==".into(), prompt: None },
            R::Incolla { id: 1, testo: "a".into(), prompt: None },
            R::UsaConsiglio { id: 1 },
            R::Ferma { id: 1, ferma: true },
            R::Apri { cartella: "/tmp".into() },
            R::ApriSolaLettura { cartella: "/tmp".into() },
            R::ApriProfilo { cartella: "/tmp".into(), profilo: "p".into() },
            R::ApriLocale { cartella: "/tmp".into(), modello: "m".into(), compito: None },
            R::Chiudi { id: 1 },
            R::ScegliCoordinatore { modo: ModoCoordinatore::Claude, voce: false },
        ]
    }
    fn mai() -> Vec<R> {
        let s = || "s".to_string();
        vec![
            // Dal telefono si consente solo legando il sì al contenuto letto.
            R::RispondiPermesso { richiesta: 1, consenti: true },
            R::Iberna { subito: true },
            R::Continua { id: 1 },
            R::IgnoraInterruzione { id: 1 },
            R::ScartaBozza { id: 1 },
            R::Segnale { id: 1, segreto: s(), evento: serde_json::json!({}) },
            R::Strumento { id: 1, segreto: s(), nome: s(), argomenti: serde_json::json!({}) },
            R::Attendi { id: 1, segreto: s(), evento: serde_json::json!({}) },
            R::Mockup { id: 1, segreto: s(), varianti: vec![], domanda: s() },
            R::CercaDa { id: 1, segreto: s(), testo: s() },
            R::ChiediApertura { id: 1, segreto: s(), progetto: s(), motivo: s() },
            R::Dimensione { id: 1, cols: 80, righe: 24 },
            R::Blocca { id: 1 },
            R::Sblocca { id: 1 },
            R::ApriLibero { da: 1, comando: s(), avvia: true },
            R::ApriServizio { cartella: None },
            R::Accedi { id: 1 },
            R::InstallaSox,
            R::RimuoviDocker { voci: vec![] },
            R::ProfiloPredefinito { nome: s() },
            R::MinutiPila { minuti: 5 },
            R::MinutiStandby { minuti: 5 },
            R::Sospendi { id: 1 },
            R::RiavviaSessioni,
            R::Decisioni { dal: None, sessione: None, testo: String::new(), quante: 10 },
            R::RivediDecisione { voce: 1, nuova: "negato".into() },
            R::SpegniServerMockup { attivo: true },
            R::SpegniServerMockup { attivo: false },
            R::ConfermaDomande { attivo: false },
            R::SoglieAvvisi { contesto_pct: 85, minuti_bloccata: 10 },
            R::ImpostazioniLocali { indirizzo: "127.0.0.1:8888".into(), variabili: vec![] },
            R::OreSicurezza { ore: 1 },
            R::Cartelle { radici: vec![] },
            R::Coordinatore { attivo: true },
            // Non elencate nella spec: «mai» finché non si decide altrimenti.
            R::FileSalvato { id: 1, percorso: "/x".into() },
            R::Dettatura { id: 1 },
            R::Attiva { id: Some(1) },
            R::Ingrandita { id: Some(1) },
            R::ResiduiDocker,
            // La gestione del telefono sta solo nella finestra.
            R::Telefono { attivo: true, relay: String::new() },
            R::Abbina,
            R::AnnullaAbbinamento,
            R::ConfermaAbbinamento { abbinamento: 1, si: true },
            R::Dispositivi,
            R::RevocaDispositivo { chiave: s() },
            R::RegistraNotifiche { piattaforma: "apns".into(), token: s(), chiave: s().into() },
            R::CredenzialiPush { apns: None, fcm: Some(s().into()) },
            R::ProvaNotifica,
            // Chi risponde lo dice solo il ponte.
            R::Provenienza { chiave: s(), nome: s() },
        ]
    }

    #[test]
    fn eventi_mai_al_telefono() {
        use protocollo::{Evento as E, InfoRichiesta, TipoDecisione, TipoRichiesta, VoceDecisione};
        let voce = VoceDecisione {
            n: 1, quando: 123, sessione: 1, nome: "x".into(), cartella: "/tmp/x".into(),
            tipo: TipoDecisione::Discussione { progetto: "y".into() },
            esito: "accettata".into(), provenienza: "Mac".into(), foto: None, rivede: None,
        };
        let no = [
            E::Bozza { id: 1, testo: "privata".into() },
            E::Ibernazione { restano: 1 },
            E::Riavvio { restano: 1 },
            E::Accesso { terminale: 2, da: 1 },
            E::IbernazioneFallita { messaggio: "errore".into() },
            E::Interruzione { id: 1, interrotta: true },
            E::Decisioni { voci: vec![voce.clone()] },
            E::DecisioneRegistrata { voce: Box::new(voce) },
            E::QrAbbinamento { url: "u".into(), scade_s: 300 },
            E::DaConfermare { abbinamento: 1, nome: "n".into(), codice: "1".into() },
            E::AbbinamentoChiuso { abbinamento: 1, esito: "e".into() },
            E::Dispositivi { dispositivi: vec![] },
            E::StatoTelefono { attivo: true, relay: String::new(), acceso: true, errore: None },
            E::StatoPush { apns: true, fcm: false, errore: None },
            E::UscitaConErrore { id: 1, codice: 1 },
            E::CoordinatoreFermo { motivo: "m".into() },
        ];
        for e in no {
            assert!(!evento_al_telefono(&e), "{e:?}");
        }
        let info = InfoRichiesta { richiesta: 1, id: 1, aperta_da_s: 0, nel_terminale: true, tipo: TipoRichiesta::Permesso { strumento: "Bash".into(), dettaglio: "ls".into(), completo: true } };
        let si = [
            E::Sessioni { sessioni: vec![] },
            E::Righe { id: 1, cols: 80, righe: 24, cursore: None, completo: true, linee: vec![], app_cursore: false, scorrimento: 0 },
            E::RichiestaAperta { info },
            E::Anteprime { anteprime: vec![] },
            E::Conversazione { id: 1, prima: None, versione: "45".into(), precedente: None, messaggi: vec![], errore: None },
        ];
        for e in si {
            assert!(evento_al_telefono(&e), "{e:?}");
        }
    }

    #[test]
    fn osserva_ammette_solo_la_lettura() {
        for r in osserva() {
            assert!(ammessa(&r, Livello::Osserva), "{r:?}");
        }
        assert!(!ammessa(&R::Tasti { id: 1, b64: "YQ==".into(), prompt: None }, Livello::Osserva));
    }

    #[test]
    fn risponde_da_risponde_in_su() {
        for r in risponde() {
            assert!(!ammessa(&r, Livello::Osserva), "{r:?}");
            assert!(ammessa(&r, Livello::Risponde), "{r:?}");
            assert!(ammessa(&r, Livello::Completo), "{r:?}");
        }
    }

    #[test]
    fn completo_solo_con_completo() {
        for r in completo() {
            assert!(!ammessa(&r, Livello::Osserva), "{r:?}");
            assert!(!ammessa(&r, Livello::Risponde), "{r:?}");
            assert!(ammessa(&r, Livello::Completo), "{r:?}");
        }
    }

    #[test]
    fn mai_a_nessun_livello() {
        for r in mai() {
            for l in [Livello::Osserva, Livello::Risponde, Livello::Completo] {
                assert!(!ammessa(&r, l), "{r:?} con {l:?}");
            }
        }
    }
}
