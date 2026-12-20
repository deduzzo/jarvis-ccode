# App per il telefono, Fase 2 («sempre in tasca»): piano

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** con l'app chiusa arriva una notifica cifrata da capo a capo quando una sessione o il
coordinatore aspettano l'utente; dalla notifica si apre, si nega o si consente (con biometria e
legato al contenuto); dall'app si aprono sessioni con i profili cercando i progetti, si parla con
il coordinatore (anche dettando) e si riprendono le sessioni in pila e in standby.

**Architecture:** il ponte apre una connessione in più al custode, la *vedetta*, che guarda le
attese e, passati 20 secondi senza risposta, cifra il contenuto con la chiave delle notifiche del
telefono (ChaCha20-Poly1305, `ring`) e lo manda direttamente ad APNs o FCM con le credenziali
dell'utente salvate nel portachiavi del Mac. Il telefono registra token e chiave sul canale iroh
con `RegistraNotifiche`, che il ponte intercetta e non inoltra mai al custode. Su iOS
un'estensione delle notifiche (Swift, CryptoKit) decifra e sostituisce il testo di ripiego; su
Android un servizio Kotlin decifra e mostra la notifica. Le azioni aprono l'app: sbloccata con la
biometria, Consenti mostra il permesso decifrato e manda `ConsentiLetto` con l'impronta di ciò
che si è letto.

**Tech Stack:** Rust 2024, iroh 1.7, tokio, `ring` 0.17 (AEAD, ECDSA P-256, RSA PKCS#1),
`reqwest` 0.13 (`rustls-no-provider`, `http2`), hyper 1 per il finto server delle prove, GPUI
nella finestra, Flutter 3.35.5 (non si aggiorna), flutter_rust_bridge 2.13, `speech_to_text`,
Swift/CryptoKit (estensione iOS), Kotlin + `javax.crypto` + `firebase-messaging` (Android).

**Spec:** `docs/superpowers/specs/2026-12-20-app-mobile-design.md` («Notifiche», «Notifiche
push senza un server che legga», «Fasi di rilascio», «Decisioni dell'utente», «Prova della Fase
1»). Piano precedente: `docs/superpowers/plans/2026-12-20-app-telefono-fase-1.md`.

## Global Constraints

- Italiano con gli accenti in testi, commenti e commit; ogni commit finisce con
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` e
  `Claude-Session: https://claude.ai/code/session_01AbhDnsXdcB4wTBUWyvokAx`.
- Ogni commit con codice ha la sua riga in `CHANGELOG.md` sotto `## [Unreleased]`.
- Ramo `app-telefono-fase-2`; niente merge su main, niente rilasci.
- I test non toccano portachiavi, dati, diari o impostazioni dell'utente: cartelle temporanee,
  `REGIA_DIARI`, archivio `Memoria`, `--relay nessuno`, `--dati`.
- Contenuto delle push cifrato con una chiave di 256 bit generata dal telefono e nota solo a
  telefono e Mac; Apple e Google vedono token, orario e un blob. Testo di ripiego in chiaro:
  «Jarvis CCode» / «Una sessione ti aspetta».
- Mai nel diario o nelle stampe: chiavi, token, credenziali APNs/FCM, testo delle notifiche.
- Nessuna sessione e nessun coordinatore approva un permesso; dal telefono `RispondiPermesso`
  con `consenti: true` resta vietato, si consente solo con `ConsentiLetto { richiesta, impronta }`
  e `protocollo::impronta_permesso`, dopo la biometria.
- Ritardo delle notifiche per permessi e domande: 20 secondi (se rispondi dal Mac non suona).
- Lo sblocco si chiede all'avvio, dopo 5 minuti in sottofondo e dopo 5 minuti senza tocchi in
  primo piano (`minutiSblocco = 5`).
- Bundle iOS `it.deduzzo.jarvisccode`, team `J9B2J29CRS`; pacchetto Android
  `it.deduzzo.jarvisccode` (namespace `it.deduzzo.jarvis_ccode`).
- Prove solo su simulatore «Jarvis CCode prova» e AVD `Jarvis_CCode_prova`; niente progetto
  Firebase, niente firma definitiva, niente telefoni veri. `timeout` non esiste: `perl -e 'alarm N; exec @ARGV'`.

## Ruling

- Ruling: `RegistraNotifiche` è una `Richiesta` che il ponte intercetta prima del filtro e non
  inoltra mai; il custode, se la riceve, risponde con un errore. Costo se sbagliato: un campo in
  `Saluto` sarebbe stato più stretto, ma il token cambia e va rimandato a ogni collegamento.
- Ruling: tutte le azioni della notifica aprono l'app (iOS `.foreground`). L'identità del
  telefono si legge solo a telefono sbloccato e l'app si apre solo con la biometria, quindi
  «Nega» senza aprire l'app non è possibile senza indebolire lo sblocco. Costo: un passo in più
  per negare.
- Ruling: Consenti dalla notifica solo se il permesso è `completo` e il dettaglio intero sta nel
  contenuto cifrato (al più 1500 byte); l'app mostra il dettaglio decifrato per intero, chiede di
  scorrerlo fino in fondo e la biometria, poi manda l'impronta di quel contenuto. Se il Mac ha
  altro, il custode rifiuta.
- Ruling: la vedetta non manda notifiche ai telefoni collegati in quel momento (l'app aperta
  mostra già il banner); l'app chiude il collegamento quando va in sottofondo, così le push
  ripartono subito e la batteria non si consuma.
- Ruling: credenziali APNs (Team ID, Key ID, chiave .p8, sandbox sì/no) e account di servizio
  FCM (JSON) si inseriscono in Impostazioni → Telefono; la finestra legge i file e li manda al
  custode, che li passa al ponte, che li tiene nel suo portachiavi (voce `push`). Non tornano mai
  indietro: la finestra vede solo «configurato sì/no» e l'ultimo errore.
- Ruling: la chiave delle notifiche su iOS sta nel portachiavi con il gruppo condiviso
  `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.condivisa` e `AfterFirstUnlockThisDeviceOnly`
  (l'estensione la legge a telefono bloccato); su Android in SharedPreferences private, avvolta da
  una chiave AES-GCM del Keystore.
- Ruling: Android riceve con un `FirebaseMessagingService` nativo; senza `google-services.json`
  Firebase non si inizializza e l'app dice «notifiche Android non configurate». La prova usa un
  ricevitore solo di debug (`adb shell am broadcast`) con il blob vero prodotto dal ponte.
- Ruling: nella prova completa il ponte scrive le push in una cartella (`--push-su-file`) invece
  di mandarle; lo script le consegna con `xcrun simctl push` o con il ricevitore di debug.
- Ruling: i livelli Osserva/Risponde restano solo nel filtro (decisione 2 dell'utente).
- Ruling: «Uscita con errore» e «coordinatore fermo» non hanno oggi un evento con il codice
  d'uscita: rimandati alla Fase 3.

## Review Focus

- Il contenuto della push in chiaro in qualche log, header o campo di ripiego → mai: il corpo HTTP
  verso APNs/FCM contiene solo il ripiego e il blob (test `apns_senza_chiaro`).
- Una notifica per una richiesta già chiusa prima dei 20 s → nessuna notifica (`chiusa_prima_niente`).
- Un custode riavviato che riusa il numero di una richiesta già notificata → notifica nuova solo
  se il contenuto è diverso (`stesso_numero_altro_contenuto`).
- Token scaduto (APNs 410, FCM 404 `UNREGISTERED`) → il ponte dimentica il token
  (`token_scaduto_dimenticato`).
- Revoca di un telefono → token e chiave delle notifiche dimenticati, nessuna push dopo
  (`revoca_dimentica_le_notifiche`).

---

### Task 1: Cifratura delle notifiche e messaggi nuovi del protocollo

**Files:**
- Create: `crates/protocollo/src/notifica.rs`
- Modify: `crates/protocollo/src/lib.rs`, `crates/protocollo/src/telefono.rs`, `crates/protocollo/Cargo.toml`
- Modify (match esaustivi): `crates/ponte/src/filtro.rs`, `crates/custode/src/server.rs`, `crates/finestra/src/main.rs`

**Interfaces:**
- Produces:
  - `notifica::TipoNotifica { Permesso, Domanda, Proposta, Apertura, Revisione, Discussione, Prova }` (snake_case)
  - `notifica::ContenutoNotifica { tipo, titolo: String, testo: String, sessione: u64, nome: String, numero: u64, strumento: String, dettaglio: String, consentibile: bool }`
  - `notifica::cifra(chiave: &[u8; 32], c: &ContenutoNotifica) -> Result<String, String>` (base64 di nonce‖cifrato‖tag, AAD `b"jarvis-ccode/notifica/1"`)
  - `notifica::decifra(chiave: &[u8], blob: &str) -> Result<ContenutoNotifica, String>`
  - `notifica::DETTAGLIO_MAX = 1500`, `notifica::TESTO_MAX = 240`, `notifica::per_permesso(...)` che decide `consentibile`
  - `Richiesta::RegistraNotifiche { piattaforma: String, token: String, chiave: String }` (chiave in esadecimale)
  - `Richiesta::CredenzialiPush { apns: Option<CredenzialiApns>, fcm: Option<String> }`, `Richiesta::ProvaNotifica`
  - `CredenzialiApns { team: String, chiave_id: String, p8: String, sviluppo: bool }` con `Debug` che non mostra `p8`
  - `Evento::StatoPush { apns: bool, fcm: bool, errore: Option<String> }`
  - `ComandoPonte::Credenziali { apns, fcm }`, `ComandoPonte::ProvaNotifica`, `NotiziaPonte::StatoPush { apns, fcm, errore }`

- [ ] Test `andata_e_ritorno`, `chiave_sbagliata_rifiutata`, `blob_alterato_rifiutato`, `nonce_sempre_diverso`, `permesso_lungo_non_consentibile`, `permesso_corto_consentibile`, `testo_tagliato_a_240`.
- [ ] Implementare con `ring::aead::CHACHA20_POLY1305` e nonce da `getrandom`.
- [ ] Filtro: `RegistraNotifiche`, `CredenzialiPush`, `ProvaNotifica` nella lista «mai»; `StatoPush` mai al telefono. Custode: `RegistraNotifiche` → errore «solo dal telefono»; le altre due → `ComandoPonte`; `NotiziaPonte::StatoPush` → `Evento::StatoPush`, ricordato e mandato a chi si iscrive.
- [ ] `cargo test -p protocollo -p ponte -p custode` verde; commit.

### Task 2: Postino (APNs/FCM) con finto server locale

**Files:**
- Create: `crates/ponte/src/postino.rs`, `crates/ponte/tests/postino.rs`, `crates/ponte/tests/chiave_rsa_di_prova.pem`
- Modify: `crates/ponte/Cargo.toml`, `crates/ponte/src/lib.rs`

**Interfaces:**
- Produces:
  - `Piattaforma { Apns, Fcm }`, `Destinazione { piattaforma, token: String }`
  - `ErrorePush { TokenScaduto, SenzaCredenziali, Altro(String) }`
  - `trait Invio: Send + Sync { fn manda<'a>(&'a self, d: &'a Destinazione, blob: &'a str, collasso: &'a str) -> Pin<Box<dyn Future<Output = Result<(), ErrorePush>> + Send + 'a>>; fn stato(&self) -> (bool, bool); }`
  - `Credenziali { apns: Option<CredenzialiApns>, fcm: Option<AccountServizio> }` da/in JSON per l'archivio
  - `jwt_apns(c: &CredenzialiApns, ora: u64) -> Result<String, String>` (ES256, `kid`, `iss`, `iat`; si rinnova ogni 50 minuti)
  - `jwt_fcm(a: &AccountServizio, ora: u64) -> Result<String, String>` (RS256, scope `https://www.googleapis.com/auth/firebase.messaging`, aud `token_uri`)
  - `Postino::nuovo(apns_base: Option<String>) -> Postino` (impl `Invio`; base APNs `https://api.push.apple.com` o `https://api.sandbox.push.apple.com`)
  - `corpo_apns(blob) -> serde_json::Value`, `corpo_fcm(token, blob, collasso) -> serde_json::Value`
  - `PostinoSuFile::nuovo(cartella) -> PostinoSuFile` (impl `Invio`; file `NNN-apns.json` con `"Simulator Target Bundle"`, `NNN-fcm.json`)

- [ ] Test unitari: `jwt_apns_verificabile` (firma verificata con la chiave pubblica di `ring`), `jwt_fcm_verificabile`, `apns_senza_chiaro` (il corpo ha solo ripiego, `mutable-content: 1`, categoria `JC`, `jc`).
- [ ] Test con finto server hyper HTTP/2 in chiaro: `apns_intestazioni` (`authorization: bearer`, `apns-topic: it.deduzzo.jarvisccode`, `apns-push-type: alert`, `apns-priority: 10`, `apns-collapse-id`), `apns_410_token_scaduto`, `fcm_scambia_token_e_manda` (POST al `token_uri`, poi `/v1/projects/<id>/messages:send` con bearer), `fcm_unregistered_token_scaduto`, `senza_credenziali`.
- [ ] Implementare; `rustls::crypto::ring::default_provider().install_default()` all'avvio del client.
- [ ] `cargo test -p ponte postino` verde; commit.

### Task 3: Vedetta, registrazione delle notifiche e credenziali nel ponte

**Files:**
- Create: `crates/ponte/src/vedetta.rs`
- Modify: `crates/ponte/src/archivio.rs`, `crates/ponte/src/ponte.rs`, `crates/ponte/src/main.rs`, `crates/ponte/tests/ponte.rs`

**Interfaces:**
- Consumes: Task 1, Task 2.
- Produces:
  - `archivio::RegistroPush { piattaforma: Piattaforma, token: String, chiave: String }` (Debug senza token e chiave); `Dispositivo.push: Option<RegistroPush>` (`serde(default)`)
  - `Archivio::registra_push(&self, chiave: &str, p: Option<RegistroPush>) -> Result<bool, String>`, `Archivio::credenziali_push() -> Result<Option<Vec<u8>>, String>`, `Archivio::salva_credenziali_push(&[u8]) -> Result<(), String>` (voce `push`)
  - `Vedetta::nuova(ritardo: Duration)`, `applica(&mut self, e: &Evento, ora: Instant)`, `scadute(&mut self, ora: Instant) -> Vec<(String /*collasso*/, ContenutoNotifica)>`
  - `Opzioni { …, ritardo_notifiche: Duration, invio: Arc<dyn Invio> }`; `jarvis-ponte --ritardo-notifiche S --push-su-file DIR` (il secondo solo con `--archivio-di-prova`)

- [ ] Test vedetta: `permesso_dopo_il_ritardo`, `chiusa_prima_niente`, `una_volta_sola`, `stesso_numero_altro_contenuto`, `proposta_e_apertura_e_revisione_e_discussione`, `uscita_toglie_le_attese`.
- [ ] Test integrazione (`tests/ponte.rs`, `Invio` finto che raccoglie): `registra_e_notifica_solo_se_scollegato`, `registrazione_mai_al_custode`, `token_scaduto_dimenticato`, `revoca_dimentica_le_notifiche`, `credenziali_dal_custode_nel_portachiavi` (comando `Credenziali` → `StatoPush { apns: true, … }`), `prova_notifica_a_tutti`.
- [ ] Implementare: la vedetta è un compito con la sua connessione al custode (riprova ogni 500 ms), al rientro si riparte da vuoto ma ricorda le firme già notificate.
- [ ] `cargo test -p ponte` verde; commit.

### Task 4: Nucleo del telefono: notifiche, profili, ricerca, pila, coordinatore, correzioni

**Files:**
- Modify: `crates/telefono/src/api/mod.rs`, `crates/telefono/src/cliente.rs`, `crates/telefono/src/stato.rs`, `crates/telefono/Cargo.toml`; rigenerare `app/lib/src/rust/*` con `flutter_rust_bridge_codegen generate`

**Interfaces:**
- Produces (Rust → Dart):
  - `nuova_chiave_notifiche() -> Vec<u8>` (sync), `registra_notifiche(piattaforma: String, token: String, chiave: Vec<u8>)` (rimandata a ogni collegamento)
  - `apri_notifica(chiave: Vec<u8>, blob: String) -> Result<NotificaApp>` con `NotificaApp { tipo, titolo, testo, sessione: u64, nome, numero: u64, strumento, dettaglio, consentibile }`
  - `annulla_abbinamento()`; `cerca(testo)`, `chiedi_profili()`, `apri_profilo(cartella, profilo)`, `apri_locale(cartella, modello)`, `riprendi(id)`, `scegli_coordinatore(modo: String, voce: bool)`
  - `NotiziaApp::Progetti { progetti: Vec<ProgettoApp> }`, `NotiziaApp::Profili { profili: Vec<ProfiloApp>, predefinito, modelli: Vec<ModelloApp>, errore: Option<String> }`, `NotiziaApp::Coordinatore { modo: String, voce: bool, id: Option<u64> }`
  - `SessioneApp.in_standby: bool` (le sessioni in standby compaiono con `sintesi = "standby"`)

- [ ] Test: `ferme_rimandate_dopo_ricollegamento` (cliente vero contro ponte di prova), `notifiche_rimandate_a_ogni_collegamento`, `apri_notifica_decifra`, `standby_e_ripresa`, `trovati_e_profili`, `coordinatore_modo`, `annulla_abbinamento_ferma_il_compito`.
- [ ] Implementare; rigenerare i binding; `cargo test -p telefono` verde; commit.

### Task 5: App: sblocco per inattività, correzioni della Fase 1, pulsante «+»

**Files:**
- Modify: `app/lib/sblocco.dart`, `app/lib/main.dart`, `app/lib/collegamento.dart`, `app/lib/schermate/abbina.dart`, `app/lib/schermate/sessioni.dart`, `app/lib/nucleo.dart`
- Test: `app/test/sblocco_test.dart`, `app/test/app_test.dart`, `app/test/abbina_test.dart`, `app/test/finti.dart`

**Interfaces:**
- Produces: `Sblocco.tocco(DateTime)`, `Sblocco.controlla(DateTime)` (chiude dopo 5 minuti senza tocchi); `Nucleo.annullaAbbinamento()`; `PulsanteNuovo` (cerchio con ombra rotonda, tooltip «Nuova sessione»).

- [ ] Test: `inattivita_in_primo_piano_chiude`, `tocco_rimanda_la_chiusura`, `portachiavi_rotto_mostra_errore_e_riprova`, `errore_del_flusso_non_lascia_vuoto`, `x_durante_il_codice_annulla`, `sottofondo_chiude_il_collegamento`.
- [ ] Implementare; `flutter analyze && flutter test` verdi; commit.

### Task 6: App: nuova sessione con profili e ricerca, pila e standby, coordinatore a chat, dettatura

**Files:**
- Create: `app/lib/schermate/nuova.dart`, `app/lib/schermate/coordinatore.dart`, `app/lib/dettatura.dart`, `app/lib/schermo.dart` (vista dello schermo condivisa)
- Modify: `app/lib/schermate/sessioni.dart`, `app/lib/schermate/terminale.dart`, `app/lib/collegamento.dart`, `app/pubspec.yaml`, `app/ios/Runner/Info.plist`, `app/android/app/src/main/AndroidManifest.xml`
- Test: `app/test/nuova_test.dart`, `app/test/coordinatore_test.dart`, `app/test/sessioni_test.dart`

**Interfaces:**
- Produces: `abstract class Dettatura { Future<bool> disponibile(); Future<void> ascolta(void Function(String testo, bool finale) suTesto); Future<void> ferma(); }`, `DettaturaVera` (speech_to_text, `it_IT`, sul dispositivo quando c'è); `Collegamento.progetti`, `.profili`, `.predefinito`, `.modelli`, `.coordinatore`.

- [ ] Test: `cerca_progetti_e_apri_con_profilo` (★ sul predefinito, `apriProfilo` chiamato), `progetto_gia_aperto_porta_al_terminale`, `cartella_libera`, `riprendi_dalla_pila`, `coordinatore_cambia_modo`, `coordinatore_scrive_e_invia`, `dettatura_riempie_il_campo_senza_inviare`.
- [ ] Implementare; permessi microfono e riconoscimento vocale (iOS `NSMicrophoneUsageDescription`, `NSSpeechRecognitionUsageDescription`; Android `RECORD_AUDIO` e `<queries>` per `RecognitionService`); test verdi; commit.

### Task 7: Notifiche native: estensione iOS, servizio Android, azioni nell'app

**Files:**
- Create: `app/lib/notifiche.dart`, `app/ios/Notifiche/NotificationService.swift`, `app/ios/Notifiche/Info.plist`, `app/ios/Notifiche/Notifiche.entitlements`, `app/ios/Runner/Runner.entitlements`, `app/strumenti/aggiungi_estensione.rb`, `app/android/app/src/main/kotlin/it/deduzzo/jarvis_ccode/NotificheCifrate.kt`, `…/JarvisFcm.kt`, `app/android/app/src/debug/kotlin/…/ProvaPush.kt`, `app/android/app/src/debug/AndroidManifest.xml`
- Modify: `app/ios/Runner/AppDelegate.swift`, `app/ios/Runner/Info.plist`, `app/ios/Runner.xcodeproj/project.pbxproj`, `MainActivity.kt`, `AndroidManifest.xml`, `app/android/app/build.gradle.kts`, `app/lib/main.dart`
- Test: `app/test/notifiche_test.dart`

**Interfaces:**
- Produces: `abstract class Notifiche { Future<bool> chiediPermesso(); Future<({String piattaforma, String token})?> token(); Future<void> salvaChiave(Uint8List k); Future<Uint8List?> chiave(); Stream<RispostaNotifica> get risposte; Future<RispostaNotifica?> iniziale(); Future<void> pulisci(); }`, `RispostaNotifica { String azione /* apri|consenti|nega */, String blob }`; canale `jarvis/notifiche`.

- [ ] Test Flutter con notifiche finte: `registra_dopo_lo_sblocco`, `consenti_dalla_notifica_chiede_lettura_e_biometria` (manda `consenti` con il contenuto decifrato), `nega_dalla_notifica_aspetta_il_collegamento`, `apri_pulisce_le_notifiche`, `notifica_illeggibile_non_rompe`.
- [ ] Estensione iOS aggiunta con `xcodeproj` (gemma di CocoaPods): decifra con `ChaChaPoly` e AAD, imposta titolo, testo, `categoryIdentifier` (`JC_CONSENTI` | `JC_PERMESSO` | `JC_ATTESA`) e `threadIdentifier`; senza chiave lascia il ripiego.
- [ ] Android: `NotificheCifrate.mostra(context, blob)` decifra con `Cipher("ChaCha20-Poly1305")`, canale «Aspettano te», azioni Consenti/Nega che aprono `MainActivity`.
- [ ] `flutter analyze && flutter test` verdi; build iOS simulatore e APK di debug riuscite; commit.

### Task 8: Finestra: credenziali push in Impostazioni → Telefono

**Files:**
- Modify: `crates/finestra/src/telefono_vista.rs`, `crates/finestra/src/main.rs`

- [ ] Test: `stato_push_applicato`, `credenziali_da_file` (legge .p8 e JSON da una cartella temporanea; errore leggibile se manca il file o non è PEM/JSON).
- [ ] Sezione «Notifiche push»: Team ID (predefinito `J9B2J29CRS`), Key ID, percorso della chiave .p8, «Sandbox (app di sviluppo)», percorso dell'account di servizio FCM, «Salva nel portachiavi», «Notifica di prova», riga di stato. `cargo test -p finestra` verde; commit.

### Task 9: Prova completa con le notifiche, foto, documenti

**Files:**
- Modify: `app/strumenti/prova-completa.sh`, `app/strumenti/banco_mac.py`, `app/integration_test/prova_completa_test.dart`, `docs/superpowers/specs/2026-12-20-app-mobile-design.md` (sezione «Prova della Fase 2» e «Che cosa deve fare l'utente»), `docs/immagini/telefono/*`

- [ ] Prova: sblocco, abbinamento, registrazione delle notifiche, nuova sessione dalla ricerca con profilo, terminale, coordinatore, app in sottofondo → permesso → push consegnata (`simctl push` / broadcast) e fotografata → ritorno, Consenti con biometria → l'hook riceve `consenti`. `testWidgets(semanticsEnabled: false)` per l'avviso del SemanticsHandle.
- [ ] iOS e Android riuscite; foto aggiornate; commit e push del ramo.
