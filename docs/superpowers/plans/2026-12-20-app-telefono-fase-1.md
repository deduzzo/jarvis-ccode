# App per il telefono, Fase 1 (MVP): piano

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** l'utente abbina il telefono dalle Impostazioni del Mac con un QR, e da un'app Flutter
(iPhone e Android) sbloccata con la biometria vede le sessioni, apre il terminale, ci scrive e
risponde a permessi, domande e proposte.

**Architecture:** il custode avvia `jarvis-ponte` come figlio con stdin e stdout collegati a due
tubi: i comandi della finestra (`Abbina`, `ConfermaAbbinamento`, `Dispositivi`,
`RevocaDispositivo`) scendono come `ComandoPonte`, le notizie del ponte salgono come
`NotiziaPonte` e il custode le pubblica alla finestra come `Evento`. Verso i telefoni il ponte
filtra anche gli eventi in uscita: quelli dell'abbinamento non escono mai. Il nucleo
`crates/telefono` tiene lo stato già pronto per l'interfaccia (sessioni, attese, schermo
ricomposto) e la riconnessione, e lo espone a Flutter con flutter_rust_bridge dal modulo
`telefono::api`.

**Tech Stack:** Rust 2024, iroh 1.7, tokio, GPUI 0.3 con gpui-component, qrcode 0.14, Flutter
3.35.5 (Dart 3.9, da non aggiornare), flutter_rust_bridge 2.x con cargokit, rustup per i bersagli
iOS e Android, plugin `local_auth`, `flutter_secure_storage`, `mobile_scanner`, `app_links`.

**Spec:** `docs/superpowers/specs/2026-12-20-app-mobile-design.md` (decisioni dell'utente,
«Che cosa vede e fa l'utente», Sicurezza, «Lato Mac», misure della Fase 0). Piano precedente:
`docs/superpowers/plans/2026-12-20-ponte-fase-0.md`.

## Global Constraints

- Italiano con gli accenti in testi, commenti e commit; ogni commit finisce con
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` e
  `Claude-Session: https://claude.ai/code/session_01AbhDnsXdcB4wTBUWyvokAx`.
- Ogni funzione nuova, miglioramento o correzione ha la sua riga in `CHANGELOG.md` sotto
  `## [Unreleased]`, nello stesso commit che la porta a chi usa l'app.
- Ramo `app-telefono-fase-1`; niente merge su main, niente rilasci.
- I test non toccano il portachiavi dell'utente, la sua cartella dati, il suo custode o le sue
  impostazioni: cartelle temporanee, archivio `Memoria`, `--relay nessuno`.
- Il telefono è spento di serie (`attivo: false`).
- Ogni telefono abbinato ha livello `Completo`; la lista «mai» del filtro vale sempre, e le
  richieste nuove della Fase 1 vi stanno dentro: dal telefono non si gestiscono i dispositivi.
- Invito: 5 minuti, monouso, uno alla volta; chiudere il QR lo annulla.
- Schermi al telefono: al più 10 al secondo, solo della sessione aperta sul telefono.
- Code verso telefono e custode limitate in byte: `CODA_BYTE = 8 MiB` per verso e per telefono;
  oltre, il telefono si chiude con «il telefono non tiene il passo».
- Nome del dispositivo mostrato sul Mac: niente caratteri di controllo, di formato (fra cui
  U+00AD, U+061C, U+180E, U+200B–U+200F, U+202A–U+202E, U+2060–U+2064, U+2066–U+206F, U+FEFF,
  U+FFF9–U+FFFB), né separatori U+2028 e U+2029; al più 64 caratteri; vuoto → «telefono».
- App: nulla si mostra e nulla si collega prima dello sblocco (Face ID, impronta o codice del
  telefono); di nuovo dopo `minutiSblocco = 5` minuti in background (confermato dall'utente);
  Consenti chiede sempre la biometria. Senza alcun blocco impostato sul telefono l'app non si apre.
- Identità del telefono: 32 byte nel portachiavi (iOS `first_unlock_this_device`, Android
  Keystore con `allowBackup=false`), mai in file normali.
- Flutter `/Users/deduzzo/dev/librerie/flutter` 3.35.5: non si aggiorna.
- Prove dell'app solo su simulatore iOS ed emulatore Android; niente firma definitiva, niente
  store.
- Notifiche push fuori dalla Fase 1: solo avvisi ad app aperta.

## Ruling

- Ruling: canale custode↔ponte sui tubi stdin/stdout del figlio, non un segreto sulla porta dei
  comandi: nessun altro processo può fingersi il ponte, e la porta dei comandi non cambia.
- Ruling: `Telefono { attivo, relay }` porta anche il relay (stringa vuota = relay pubblico n0;
  altrimenti l'URL di un `iroh-relay`). Il custode salva l'ultima scelta in
  `<dati>/telefono.json` e la riprende all'avvio, così il telefono funziona anche a finestra
  chiusa. Accendere il ponte non dà accesso a nessuno: l'elenco dei dispositivi resta nel
  portachiavi.
- Ruling: `ConfermaAbbinamento { abbinamento, si }` porta il numero dell'abbinamento, per non
  confermare per sbaglio quello di un altro telefono arrivato dopo.
- Ruling: richiesta in più `AnnullaAbbinamento` (la finestra del QR si chiude).
- Ruling: «sessione aperta sul telefono» = l'ultimo `Schermo { id }` mandato dal telefono;
  `Schermo { id: 0 }` vuol dire nessuna, e il ponte non lo inoltra.
- Ruling: ultimo collegamento e tipo (diretto/relay) dei dispositivi stanno nella memoria del
  ponte, non nel portachiavi: dopo un riavvio del ponte si vede «non ancora».
- Ruling: il QR porta `n0=1` quando il relay è quello pubblico: solo allora il telefono usa la
  scoperta di n0. Con un relay proprio, né il ponte né il telefono la usano.
- Ruling: il segreto del telefono sta nel portachiavi come byte (iroh ne ha bisogno per firmare):
  Keychain `ThisDeviceOnly` su iOS, EncryptedSharedPreferences con chiave del Keystore su
  Android, fuori dai backup. Non è una chiave «non esportabile» in hardware: Ed25519 non è
  supportato dal Secure Enclave.
- Ruling: `flutter_rust_bridge` si collega direttamente a `crates/telefono` (modulo `api`), senza
  un crate in più: niente tipi copiati.
- Ruling: rustup installato in `~/.rustup` e `~/.cargo/bin` con `--no-modify-path`, solo per i
  bersagli iOS e Android; il Rust di Homebrew resta quello del PATH.
- Ruling: bersagli Android `arm64-v8a` (telefoni ed emulatore su Apple Silicon).
- Ruling: il pacchetto del Mac firma `jarvis-ponte` con il diritto del gruppo portachiavi solo se
  c'è un profilo di provisioning (`REGIA_PROFILO`): senza, il diritto ristretto farebbe rifiutare
  il binario all'avvio. Il ponte senza diritto non parte e la finestra lo dice.
- Ruling: avvisi ad app aperta come banner interni all'app con una vibrazione, non notifiche di
  sistema.
- Ruling: un indirizzo `jarvisccode://` aperto da fuori (link, simulatore) non abbina da solo:
  compila la schermata e l'utente tocca «Abbina».

## Review Focus

- **Il telefono se ne va mentre il Mac chiede la conferma**: il «sì» arrivato dopo non aggiunge
  la chiave e la finestra vede «il telefono non c'è più». Test nel Task 2.
- **Il ponte cade o non parte** (diritto mancante, binario assente): il custode lo riprova con
  attesa crescente fino a 30 s, la finestra vede l'errore, nessun ciclo stretto. Test nel Task 3.
- **Un telefono lento che non legge**: la coda supera `CODA_BYTE`, il telefono viene chiuso,
  custode e altri telefoni non risentono. Test nel Task 2.
- **Il Mac si riavvia o la rete cambia mentre l'app è aperta**: l'app mostra «Riconnessione…»,
  riprova da sola, riapre lo schermo che guardava. Revocata: smette di provare e lo dice. Test
  nel Task 5.
- **Una sessione chiude mentre il telefono guarda il suo terminale**: la vista torna all'elenco
  con un avviso, senza schermo appeso. Test nel Task 5 (stato) e nel Task 8 (widget).

---

### Task 1: Protocollo della Fase 1

**Files:**
- Modify: `crates/protocollo/src/lib.rs`, `crates/protocollo/src/telefono.rs`, `crates/protocollo/src/diario.rs` (se l'elenco è esaustivo), `crates/ponte/src/filtro.rs`, `crates/ponte/src/ponte.rs` (`nome_pulito` condivisa), `crates/custode/src/server.rs` (rami provvisori), `crates/finestra/src/*` (dove un `match` lo chiede)

**Interfaces:**
- Produces in `protocollo`:
  - `Richiesta::Telefono { attivo: bool, #[serde(default)] relay: String }`, `Richiesta::Abbina`,
    `Richiesta::AnnullaAbbinamento`, `Richiesta::ConfermaAbbinamento { abbinamento: u64, si: bool }`,
    `Richiesta::Dispositivi`, `Richiesta::RevocaDispositivo { chiave: String }`
  - `pub struct InfoDispositivo { pub chiave: String, pub nome: String, pub abbinato: u64, pub ultimo: Option<u64>, pub diretto: Option<bool>, pub collegato: bool }`
  - `Evento::StatoTelefono { attivo: bool, relay: String, acceso: bool, errore: Option<String> }`,
    `Evento::QrAbbinamento { url: String, scade_s: u32 }`,
    `Evento::DaConfermare { abbinamento: u64, nome: String, codice: String }`,
    `Evento::AbbinamentoChiuso { abbinamento: u64, esito: String }`,
    `Evento::Dispositivi { dispositivi: Vec<InfoDispositivo> }`
  - in `protocollo::telefono`: `pub fn nome_pulito(n: &str) -> String`; campo `InvitoQr.n0: bool`
    (`&n0=1` nell'URL, assente = falso);
    `#[serde(tag = "op", rename_all = "snake_case")] pub enum ComandoPonte { Invito, AnnullaInvito, Conferma { abbinamento: u64, si: bool }, Dispositivi, Revoca { chiave: String } }`;
    `#[serde(tag = "ev", rename_all = "snake_case")] pub enum NotiziaPonte { Pronto, Invito { url: String, scade_s: u32 }, DaConfermare { abbinamento: u64, nome: String, codice: String }, AbbinamentoChiuso { abbinamento: u64, esito: String }, Dispositivi { dispositivi: Vec<InfoDispositivo> }, Errore { messaggio: String } }`
- Produces in `ponte::filtro`: `pub fn evento_al_telefono(e: &Evento) -> bool`, `match` esaustivo
  senza `_`.

- [ ] **Step 1: test che falliscono**
  - `telefono::tests::nome_ripulito`: `nome_pulito("a\u{202E}b\u{200B}c\u{2066}d\u{FEFF}e\u{2028}f\n")` → `"abcdef"`; `nome_pulito("\u{200F}  ")` → `"telefono"`; 100 `x` → 64.
  - `telefono::tests::url_andata_e_ritorno` esteso con `n0: true`; un URL senza `n0` dà `n0: false`.
  - `telefono::tests::tubi_in_json`: `ComandoPonte::Conferma{abbinamento:3,si:true}` → `{"op":"conferma","abbinamento":3,"si":true}`; `NotiziaPonte::Pronto` → `{"ev":"pronto"}`; andata e ritorno di ogni variante.
  - `tests::andata_e_ritorno` con le sei richieste e i cinque eventi nuovi.
  - `filtro::tests::mai` con le sei richieste nuove rifiutate a ogni livello.
  - `filtro::tests::eventi_mai_al_telefono`: `QrAbbinamento`, `DaConfermare`, `AbbinamentoChiuso`, `Dispositivi`, `StatoTelefono` → `false`; `Sessioni`, `Righe`, `RichiestaAperta` → `true`.
- [ ] **Step 2:** `cargo test -p protocollo -p ponte` → FAIL (varianti mancanti).
- [ ] **Step 3:** implementa. `nome_pulito` con una tabella di intervalli scritta a mano (niente
  dipendenze). Nel custode le richieste nuove rispondono `Errore("telefono non disponibile")`
  finché il Task 3 non le collega.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** commit `feat: protocollo del telefono per la Fase 1` con la voce (Correzioni):
  «Sicurezza: il nome del telefono nella conferma dell'abbinamento non può più contenere caratteri
  invisibili o che girano il testo».

### Task 2: Ponte custodito e correzioni rimandate

**Files:**
- Create: `crates/ponte/src/coda.rs`
- Modify: `crates/ponte/src/ponte.rs`, `crates/ponte/src/main.rs`, `crates/ponte/tests/ponte.rs`, `crates/telefono/src/lib.rs` (preset secondo `n0`)

**Interfaces:**
- Consumes: Task 1.
- Produces:
  - `ponte::coda::coda(limite: usize) -> (Mittente, Ricevente)`; `Mittente::manda(&self, riga: String) -> Result<(), Piena>` non bloccante (byte in coda oltre `limite` → `Err(Piena)`), `Ricevente::ricevi(&mut self) -> Option<String>` asincrona; `pub const CODA_BYTE: usize = 8 * 1024 * 1024`.
  - `DaConfermare.abbinamento: u64`; `Ponte::dispositivi(&self) -> Vec<InfoDispositivo>`.
  - `Opzioni.coda_byte: usize`.
  - `ponte::ponte::custodito(p: Ponte, ingresso: impl AsyncRead + Unpin, uscita: impl AsyncWrite + Unpin)`:
    legge `ComandoPonte` riga per riga, scrive `NotiziaPonte`; `Pronto` all'avvio; a fine
    ingresso ferma il ponte ed esce.
  - `jarvis-ponte … custodito`: il modo usato dal custode. Codice d'uscita 3 se l'archivio non si
    apre (diritto mancante), 2 per gli altri errori di avvio.
- Comportamento:
  - Conferma: l'attesa del «sì» è in `select!` con `conn.closed()`; telefono andato →
    `AbbinamentoChiuso{esito:"il telefono non c'è più"}` e nessuna `aggiungi`. Anche dopo il «sì»,
    prima di `aggiungi`, `conn.close_reason().is_none()`.
  - Righe: `Ricordo.guardata: Option<u64>`; `Schermo{id:0}` la azzera e non si inoltra; un
    `Righe` di altro id non esce.
  - `Relay::Proprio(u)` → `presets::Minimal` + `RelayMode::custom([u])`; QR con `n0` vero solo
    con `Relay::Pubblico`; il telefono usa `presets::N0` solo se `qr.n0`.
  - Code verso telefono e custode: `coda::coda(o.coda_byte)`; `Piena` chiude il telefono con
    «il telefono non tiene il passo».
  - Uscita verso il telefono: solo eventi con `evento_al_telefono`.
- [ ] **Step 1: test che falliscono**, in `crates/ponte/tests/ponte.rs` salvo dove detto:
  - `conferma_dopo_la_partenza`: il cliente chiude dopo `Conferma`; il test aspetta che la
    chiusura arrivi, risponde `true` → archivio vuoto.
  - `righe_solo_della_sessione_aperta`: due sessioni; `Schermo{a}` poi `Schermo{b}` → per 1 s
    nessun `Righe` di `a`; `Schermo{0}` → nessun `Righe`.
  - `telefono_lento_chiuso`: `coda_byte` 64 KiB, il cliente non legge mentre la sessione stampa
    senza sosta (`yes`) → chiuso entro 10 s; un secondo telefono riceve ancora `Sessioni`.
  - `custodito_abbina_e_revoca`: tubi in memoria (`tokio::io::duplex`): `Invito` → `Invito{url}`;
    il cliente si abbina; `DaConfermare{abbinamento}`; `Conferma{si:true}` →
    `AbbinamentoChiuso{esito:"abbinato"}`; `Dispositivi` → uno con `collegato:true`;
    `Revoca{chiave}` → `ricevi` del cliente dà `None` entro 2 s.
  - `coda::tests::limite_in_byte` (unitario): righe da 10 byte, limite 25 → la terza `Err(Piena)`; dopo una `ricevi`, di nuovo `Ok`.
- [ ] **Step 2:** `cargo test -p ponte` → FAIL.
- [ ] **Step 3:** implementa.
- [ ] **Step 4:** `cargo test -p ponte -p telefono -p protocollo` → PASS.
- [ ] **Step 5:** commit `fix: correzioni del ponte rimandate dalla Fase 0` con le voci
  (Correzioni): conferma dopo la partenza del telefono, telefono lento, schermi solo della
  sessione aperta, relay proprio senza i server di n0.

### Task 3: Il custode accende il ponte

**Files:**
- Create: `crates/custode/src/telefono.rs`
- Modify: `crates/custode/src/lib.rs`, `crates/custode/src/server.rs`, `crates/custode/src/bin/regia-custode.rs`, `crates/custode/tests/custode.rs`, `crates/ponte/tests/ponte.rs`

**Interfaces:**
- Consumes: Task 1, Task 2.
- Produces:
  - `pub struct AvvioPonte { pub programma: PathBuf, pub argomenti: Vec<String> }`;
    `Config.ponte: AvvioPonte`, predefinito `jarvis-ponte` accanto all'eseguibile del custode.
    `regia-custode` aggiunge gli argomenti di `REGIA_PONTE_ARGOMENTI` (solo prove, spazi).
  - `telefono::Telefono` in `Condiviso`: `fn imposta(&self, attivo: bool, relay: String)`
    (salva `telefono.json`, accende o spegne), `fn comanda(&self, c: ComandoPonte) -> Result<(), String>`
    (errore «telefono spento» se spento), `fn stato(&self) -> Evento`.
  - Avvio: `programma --dati <dati> --relay <pubblico|url> <argomenti…> custodito`, stdin e stdout
    a tubi, stderr ereditato. Ogni `NotiziaPonte` → `Ordine::Tutti(Evento…)`; `Pronto` →
    `StatoTelefono{acceso:true}`. Uscita → `StatoTelefono{acceso:false, errore}`; codice 3 →
    «manca il diritto del portachiavi: serve l'app firmata». Riavvio dopo 1, 2, 4, … 30 s.
    Spegnere chiude stdin, aspetta 2 s, poi uccide. `Iscriviti` riceve anche `StatoTelefono`.
    `Custode::arresta` ferma il ponte.
- [ ] **Step 1: test che falliscono** in `crates/custode/tests/custode.rs`, con un ponte finto
  (script sh nella cartella temporanea: scrive il suo pid e gli argomenti in un file, stampa
  `{"ev":"pronto"}`, per ogni riga letta stampa `{"ev":"errore","messaggio":"<riga>"}`; con una
  variabile esce subito con 3 e conta gli avvii):
  - `telefono_spento_di_serie`: `Iscriviti` → `StatoTelefono{attivo:false, acceso:false}`; `Abbina` → `Errore` con «telefono spento».
  - `telefono_acceso_e_spento`: `Telefono{attivo:true, relay:""}` → `acceso:true` entro 5 s, argomenti con `--relay pubblico` e `custodito`; `Telefono{attivo:false}` → `acceso:false` e il pid non c'è più.
  - `telefono_ricordato`: acceso, si riavvia il custode sulla stessa cartella → `StatoTelefono{attivo:true, acceso:true}` senza richieste.
  - `ponte_senza_diritto`: uscita 3 → `errore` con «diritto»; in 3 s al più 3 avvii.
  - `comandi_passano_al_ponte`: `Dispositivi` → l'`Errore` del finto con `"op":"dispositivi"` arriva alla finestra.
  - in `crates/ponte/tests/ponte.rs`, `custode_accende_il_ponte_vero`: `AvvioPonte { programma: env!("CARGO_BIN_EXE_jarvis-ponte"), argomenti: ["--archivio-di-prova","--relay","nessuno"] }`, `Telefono{attivo:true}`, `Abbina` → `QrAbbinamento`; il cliente si abbina; `DaConfermare` → `ConfermaAbbinamento{si:true}` → `AbbinamentoChiuso{esito:"abbinato"}`; `Elenco` dal telefono → `Sessioni`; `RevocaDispositivo` → il telefono si chiude; la finestra riceve `QrAbbinamento`, il telefono no.
- [ ] **Step 2:** `cargo test -p custode --test custode telefono` → FAIL.
- [ ] **Step 3:** implementa.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** commit `feat: il custode accende il ponte del telefono` con le voci (Novità e
  Correzioni): il telefono si accende dalle impostazioni e il ponte resta in vita da solo; una
  revoca dalla finestra chiude subito il collegamento aperto.

### Task 4: Impostazioni → Telefono nella finestra e pacchetto

**Files:**
- Create: `crates/finestra/src/telefono_vista.rs`, `crates/finestra/risorse/diritti-ponte.plist`
- Modify: `crates/finestra/src/main.rs`, `crates/finestra/src/pannello.rs`, `crates/finestra/Cargo.toml` (`qrcode = { version = "0.14", default-features = false }`), `crates/finestra/impacchetta.sh`

**Interfaces:**
- Consumes: Task 1, Task 3.
- Produces:
  - `pub struct StatoTelefono` con `fn applica(&mut self, e: &Evento) -> bool`: attivo, relay,
    acceso, errore, QR (`url`, scadenza), abbinamenti da confermare, ultimo esito, dispositivi.
  - `pub fn moduli_qr(testo: &str) -> Option<(usize, Vec<bool>)>`.
  - `pub fn quando(secondi: u64, ora: u64) -> String` («oggi alle 14:02», «ieri alle …», «il 18/12»).
  - `Voce::Telefono` nel pannello, sezione «Telefono»: interruttore; Invio o clic apre il
    pannello del telefono.
  - Pannello del telefono: interruttore, campo relay (`gpui_component::input`), «Abbina un
    telefono» → QR disegnato con quadrati, «Inquadralo con l'app Jarvis CCode. Vale 5 minuti.»
    e conto alla rovescia; Esc o chiusura → `AnnullaAbbinamento`. Conferma sopra tutto, anche a
    pannello chiuso: «Abbinare "<nome>"? Codice NNN NNN» con «Sì» e «No». Dispositivi: nome,
    abbinato, ultimo collegamento con «diretto»/«relay», «collegato ora», «Revoca» con conferma.
    Errore del ponte in rosso.
  - `impacchetta.sh`: compila anche `-p ponte` e copia `jarvis-ponte`; con `REGIA_PROFILO` mette il
    profilo in `Contents/embedded.provisionprofile` e firma il ponte con `diritti-ponte.plist`
    (`keychain-access-groups = [J9B2J29CRS.it.deduzzo.jarvis-ccode]` più i diritti di
    `diritti.plist`); senza, firma il ponte come gli altri e lo scrive.
- [ ] **Step 1: test che falliscono** in `telefono_vista.rs`: `stato_dagli_eventi` (QR,
  attesa, chiusura dello stesso numero con esito, dispositivi, spegnimento che toglie QR e
  attese), `qr_quadrato` (`w*w` moduli, almeno uno scuro), `date_leggibili`.
- [ ] **Step 2:** `cargo test -p finestra telefono_vista` → FAIL.
- [ ] **Step 3:** implementa; `zsh -n crates/finestra/impacchetta.sh`.
- [ ] **Step 4:** `cargo test --workspace` → PASS; foto della finestra (feature `foto`) col QR e
  con la conferma in `docs/immagini/telefono/mac-*.png`.
- [ ] **Step 5:** commit `feat: Impostazioni → Telefono nella finestra` con la voce (Novità).

### Task 5: Nucleo del telefono: stato, tasti e riconnessione

**Files:**
- Create: `crates/telefono/src/stato.rs`, `crates/telefono/src/tasti.rs`, `crates/telefono/src/cliente.rs`
- Modify: `crates/telefono/src/lib.rs`, `crates/telefono/Cargo.toml`, `crates/ponte/tests/ponte.rs`

**Interfaces:**
- Consumes: `telefono::{abbina, collega, Canale, Identita}` della Fase 0, Task 2.
- Produces:
  - `stato::StatoApp::applica(&mut self, e: Evento) -> Cambi`,
    `pub struct Cambi { pub sessioni: bool, pub attese: bool, pub schermo: bool, pub avviso: Option<String> }`;
    `fn sessioni(&self) -> Vec<SessioneApp>` (coordinatore primo, poi «aspetta te», poi per nome),
    `fn attese(&self) -> Vec<Attesa>`, `fn schermo(&self) -> Option<SchermoApp>`, `fn guarda(&mut self, id: u64)`, `fn smetti(&mut self)`.
  - `SessioneApp { id, nome, cartella, sintesi: String, tipo: String /* claude|codex|goose|locale|coordinatore */, compito, attivita, consiglio, tag: Vec<String>, agenti: u32, cpu: f32, memoria_mb: u32, in_pila: bool }`.
  - `enum Attesa { Permesso { richiesta, id, sessione, strumento, dettaglio, completo }, Domanda { richiesta, id, sessione, domande: Vec<DomandaApp> }, Proposta { proposta, id, sessione, testo, motivo }, Apertura { domanda, progetto, motivo }, Revisione { revisione, progetto, revisore, motivo }, Discussione { discussione, progetto, argomento } }`.
  - `SchermoApp { id, cols, righe, cursore: Option<(u16,u16)>, linee: Vec<LineaApp>, app_cursore: bool }`, `LineaApp { testo, tratti: Vec<TrattoApp{da,a,fg,bg: Option<u32>,grassetto}> }`.
  - `tasti::Tasto { Invio, Esc, Tab, ShiftTab, Su, Giu, Sinistra, Destra, CtrlC }`, `fn byte(t: Tasto, app_cursore: bool) -> &'static [u8]`.
  - `cliente::Cliente::avvia(id: Identita, mac: InvitoQr, uscita: impl Fn(Notizia) + Send + Sync + 'static) -> Cliente`;
    `manda(&self, r: Richiesta)`, `guarda(&self, id: u64)`, `smetti(&self)`, `tasto(&self, id, Tasto)`, `ferma(self)`.
    `enum Notizia { Collegamento { stato: StatoCollegamento, diretto: Option<bool>, messaggio: String }, Sessioni(Vec<SessioneApp>), Attese(Vec<Attesa>), Schermo(Option<SchermoApp>), Avviso(String) }`,
    `enum StatoCollegamento { Collegamento, Collegato, Riconnessione, Revocato }`.
  - Riconnessione: attese 1, 2, 4, 8, 15 s poi 15 s; a ogni collegamento `Iscriviti` e lo
    `Schermo` della sessione guardata. Rifiuto con «non abbinato» → `Revocato`, nessun altro
    tentativo.
- [ ] **Step 1: test che falliscono**
  - `stato::tests::differenze_sullo_schermo`, `uscita_chiude_lo_schermo` (avviso con «si è chiusa»), `attese_aperte_e_chiuse` (per ogni tipo d'attesa, apertura e chiusura), `ordine_delle_sessioni`, `righe_di_altre_sessioni_ignorate`.
  - `tasti::tests`: `byte(Su,false) == b"\x1b[A"`, `byte(Su,true) == b"\x1bOA"`, `byte(CtrlC,_) == b"\x03"`, `byte(ShiftTab,_) == b"\x1b[Z"`, `byte(Invio,_) == b"\r"`.
  - in `crates/ponte/tests/ponte.rs`: `cliente_si_riconnette` (ponte fermato e riacceso sulla
    stessa `Memoria`, con un QR aggiornato agli indirizzi nuovi → `Riconnessione`, poi
    `Collegato` entro 20 s, con lo schermo guardato che torna); `cliente_revocato` (→ `Revocato`,
    nessun tentativo in 5 s).
- [ ] **Step 2:** `cargo test -p telefono -p ponte` → FAIL.
- [ ] **Step 3:** implementa.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** commit `feat: nucleo del telefono con stato e riconnessione` (la voce arriva col
  Task 8).

### Task 6: Ponte fra Rust e Flutter

**Files:**
- Create: `crates/telefono/src/api/mod.rs`, `crates/telefono/src/frb_generated.rs` (generato), `app/` (progetto Flutter `jarvis_ccode`, org `it.deduzzo`), `app/flutter_rust_bridge.yaml`, `app/rust_builder/` (cargokit), `app/lib/src/rust/` (generato), `app/README.md`
- Modify: `crates/telefono/Cargo.toml` (`crate-type = ["lib", "staticlib", "cdylib"]`, `flutter_rust_bridge` alla versione esatta del pacchetto Dart), `.gitignore`

**Interfaces:**
- Consumes: Task 5.
- Produces (Dart, generati):
  - `Future<Uint8List> nuovaIdentita()`, `String chiavePubblica({required List<int> segreto})`
  - `InvitoApp leggiInvito({required String url})` (`nome`, `nodoBreve`, `relay`; errore leggibile)
  - `Stream<PassoAbbinamento> abbina({segreto, url, nomeTelefono})`: `codice`, `fatto(macJson)`, `errore`
  - `Stream<Notizia> collega({segreto, macJson})`; comandi `guarda`, `smetti`, `scrivi(id, testo)`
    (`Incolla`), `tasto(id, Tasto)`, `consenti`, `nega`, `lascia`, `rispondiDomanda`,
    `inviaProposta`, `scartaProposta`, `rispondiApertura`, `confermaRevisione`,
    `confermaDiscussione`, `ferma(id, ferma)`, `scorri(id, righe)`, `scollega()`.
  - Un solo collegamento per processo (statico in `api`).
- [ ] **Step 1:** test Rust in `api`: `leggi_invito` valido dà il nome; `https://x` un errore in
  italiano; `chiave_pubblica(nuova_identita())` lunga 64.
- [ ] **Step 2:** `cargo test -p telefono api` → FAIL; implementa; PASS.
- [ ] **Step 3:** progetto Flutter, cargokit in `app/rust_builder` puntato a `../../crates/telefono`,
  `flutter_rust_bridge_codegen generate`.
- [ ] **Step 4:** `flutter build ios --simulator --debug` e `flutter build apk --debug --target-platform android-arm64` → riescono.
- [ ] **Step 5:** commit `feat: app Flutter collegata al nucleo Rust`.

### Task 7: Sblocco, identità e abbinamento nell'app

**Files:**
- Create: `app/lib/main.dart`, `app/lib/tema.dart`, `app/lib/sblocco.dart`, `app/lib/custodia.dart`, `app/lib/nucleo.dart`, `app/lib/schermate/abbina.dart`, `app/test/sblocco_test.dart`, `app/test/abbina_test.dart`, `app/test/finti.dart`
- Modify: `app/pubspec.yaml`, `app/ios/Runner/Info.plist`, `app/android/app/src/main/AndroidManifest.xml`, `app/android/app/build.gradle.kts`, `MainActivity`

**Interfaces:**
- Consumes: Task 6.
- Produces:
  - `abstract class Nucleo` con i metodi del Task 6; `NucleoRust` li chiama; `NucleoFinto` in `test/finti.dart`.
  - `const minutiSblocco = 5;` `class Sblocco extends ChangeNotifier`: `Future<bool> sblocca()`,
    `Future<bool> conferma(String motivo)` (per Consenti), `void inBackground(DateTime t)`,
    `void inPrimoPiano(DateTime t)`, `bool get aperto`, `String? get problema`; dipende da
    `abstract class Biometria { Future<bool> puo(); Future<bool> chiedi(String motivo); }`.
  - `abstract class Custodia` + `CustodiaPortachiavi`: `segreto()`, `salvaSegreto`, `mac()`, `salvaMac`, `dimentica()`.
  - `SchermataAbbina`: fotocamera (`mobile_scanner`), campo «Indirizzo di abbinamento», link in
    arrivo (`app_links`) che compila il campo; «Mac: <nome>», poi il codice grande «482 913 —
    confermalo sul Mac», poi «Abbinato».
  - iOS: `NSFaceIDUsageDescription`, `NSCameraUsageDescription`, schema `jarvisccode`. Android:
    `USE_BIOMETRIC`, `CAMERA`, `allowBackup="false"`, intent-filter `jarvisccode://abbina`,
    `MainActivity : FlutterFragmentActivity`.
- [ ] **Step 1: test che falliscono**: `sblocco_test.dart` (chiuso all'inizio; sì → aperto; no →
  chiuso; 4 min in background → aperto; 6 min → chiuso; `puo()` falso → «Imposta un codice o la
  biometria sul telefono»); `abbina_test.dart` (senza sblocco nessun «Abbina»; indirizzo valido +
  «Abbina» → «482 913»; `fatto` → `salvaMac`).
- [ ] **Step 2:** `flutter test` → FAIL.
- [ ] **Step 3:** implementa. Tema: fondo `#0A0D14`, vetro bianco 6% con bordo 10% e sfocatura 18,
  neon `#00E5FF` → `#B388FF`, transizioni di 300 ms a dissolvenza e scorrimento.
- [ ] **Step 4:** `flutter test` → PASS.
- [ ] **Step 5:** commit `feat: sblocco con biometria e abbinamento nell'app`.

### Task 8: Sessioni, terminale e richieste nell'app

**Files:**
- Create: `app/lib/schermate/sessioni.dart`, `app/lib/schermate/terminale.dart`, `app/lib/terminale_pittore.dart`, `app/lib/schermate/attese.dart`, `app/test/terminale_test.dart`, `app/test/sessioni_test.dart`
- Modify: `CHANGELOG.md`

**Interfaces:**
- Consumes: Task 6, Task 7.
- Produces:
  - `Color coloreTerminale(int c, {required bool fondo})`: `INDICE | i` (i < 16) → tavolozza ANSI;
    `INDICE|16` testo `#D8DEE9`, `INDICE|17` fondo `#0A0D14`; altrimenti RGB.
  - `class PittoreTerminale extends CustomPainter`, `static Size misura(int cols, int righe, double cella)` con cella larga `0.6 * cella`.
  - `SchermataSessioni`: barra del collegamento («Collegato · diretto», «· relay»,
    «Riconnessione…», «Revocato: abbina di nuovo»), «Aspettano te», elenco delle sessioni.
  - `SchermataTerminale`: `InteractiveViewer` sul pittore, campo con «Invia» (`scrivi` poi
    `tasto(Invio)`), tasti Esc, Tab, ⇧Tab, ↑ ↓ ← →, ⌃C, `/`, Invio; `ferma(id,true)` col fuoco,
    `false` senza o all'uscita; `smetti()` all'uscita; sessione uscita → elenco con l'avviso.
  - Attese: Permesso con «Consenti» (solo `completo`, sempre con `Sblocco.conferma`), «Nega»,
    «Al terminale»; non completo → «Il dettaglio non è completo: consenti dal Mac». Domanda con le
    opzioni (multipla se serve). Proposta «Invia»/«Scarta». Apertura, Revisione, Discussione
    «Sì»/«No». Banner con vibrazione all'arrivo di un'attesa nuova.
- [ ] **Step 1: test che falliscono**: `terminale_test.dart` (colori, misura, «ls» + «Invia» →
  `scrivi(1,"ls")` e `tasto(1, invio)`, ⌃C, fuoco → `ferma(1,true)`); `sessioni_test.dart`
  (Consenti con biometria negata → niente; con sì → `consenti(7)`; non completo → nota e niente
  Consenti; `Revocato` → testo «Revocato»; schermo chiuso mentre si guarda → torna all'elenco).
- [ ] **Step 2:** `flutter test` → FAIL.
- [ ] **Step 3:** implementa.
- [ ] **Step 4:** `flutter test` e `cargo test --workspace` → PASS.
- [ ] **Step 5:** commit `feat: app per il telefono, prima versione` con la voce (Novità).

### Task 9: Prova completa su simulatore ed emulatore

**Files:**
- Create: `docs/immagini/telefono/*.png`, `app/strumenti/prova-completa.sh`
- Modify: `docs/superpowers/specs/2026-12-20-app-mobile-design.md` (sezione «Prova della Fase 1»), `app/README.md`

- [ ] **Step 1:** `prova-completa.sh`: cartella temporanea, `regia-custode --dati $T/dati --comando-prova "bash --norc"` con `REGIA_PONTE_ARGOMENTI="--archivio-di-prova --relay nessuno"`, `Telefono{attivo:true}`, `Abbina` → URL stampato; la conferma con `ConfermaAbbinamento` dalla porta dei comandi quando arriva `DaConfermare`.
- [ ] **Step 2:** simulatore iOS: Face ID iscritto con `simctl`, sblocco con `notifyutil … match`, abbinamento con `xcrun simctl openurl booted '<url>'`, apertura di una sessione, `echo ciao` + Invio, un permesso di prova consentito. Foto con `xcrun simctl io booted screenshot`.
- [ ] **Step 3:** emulatore Android: stessa prova con `adb shell am start -d '<url>'` e `adb -e emu finger touch 1`. Foto con `adb exec-out screencap -p`.
- [ ] **Step 4:** spec: che cosa si è provato e che cosa resta a mano (firma, telefoni veri, altra rete).
- [ ] **Step 5:** commit `docs: prova della Fase 1 su simulatore ed emulatore`.
