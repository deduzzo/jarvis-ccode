# App per il telefono, Fase 3 — piano

> **Per chi esegue:** superpowers:executing-plans, un compito alla volta, TDD, commit a ogni compito
> con la voce del CHANGELOG sotto `## [Unreleased]`.

**Obiettivo:** completare l'app (voce nei due sensi e bolle del coordinatore, revisioni e
rapporti, risorse e misure, mockup attraverso il ponte, relay che segue il Mac, più Mac, widget e
Live Activity) e chiudere i minori rimasti dalla Fase 2.

**Architettura:** il protocollo guadagna due richieste di sola lettura (`UltimeRisposte`,
`Rapporto`) che il custode serve dal suo stato; il ponte le ammette al livello Osserva. I mockup non
passano dal custode: il telefono apre sul collegamento iroh uno **stream in più** per ogni pagina
richiesta, il ponte la prende solo dalle varianti di un mockup aperto (filtro esaustivo) e risponde
con stato, tipo e corpo; nel telefono un piccolo server su `127.0.0.1` con un biscotto casuale
serve la vista web. Più Mac: un elenco nel portachiavi, uno collegato alla volta, una chiave delle
notifiche per Mac (l'estensione prova le chiavi una per una).

**Tecnologie:** Rust 2024 (iroh 1.7, tokio, reqwest), Flutter 3.35.5, `flutter_tts`,
`webview_flutter`, WidgetKit/ActivityKit (Swift), AppWidgetProvider (Kotlin).

**Spec:** `docs/superpowers/specs/2026-12-20-app-mobile-design.md` (Fase 3; decisioni dell'utente).

## Vincoli globali

- Nessuna sessione né coordinatore approva un permesso; dal telefono solo `ConsentiLetto` con
  impronta e biometria.
- La voce non approva mai e non invia mai al coordinatore senza che l'utente veda il testo (mani
  libere: testo visibile con conto alla rovescia annullabile, solo verso il coordinatore).
- Mockup: solo indirizzi locali già approvati sul Mac (varianti di un mockup aperto), solo `GET`,
  nessun redirect seguito, nessun altro host o porta.
- Segreti: `protocollo::Segreto` nei messaggi, mai nel diario o nelle stampe.
- Prove solo su simulatore «Jarvis CCode prova» e AVD `Jarvis_CCode_prova`, HOME finta,
  `REGIA_DIARI` e `--dati` temporanei.

## Attenzione in revisione

1. Un custode riavviato riusa gli id: «ferme» e schermo guardato non devono finire su un'altra
   sessione (controllo per `uuid`).
2. Percorsi dei mockup con `..`, `%2e%2e`, `//host`, `\`, caratteri di controllo: rifiutati.
3. Biometria su Android che manda l'app in pausa durante «Consenti»: il permesso deve partire.
4. Credenziali push salvate illeggibili: salvarne una sola non deve cancellare l'altra.
5. Mac aggiunto, poi dimenticato: le sue notifiche non devono più aprirsi.

---

### Compito 1: minori del ponte

**File:** `crates/ponte/src/{postino.rs,ponte.rs,archivio.rs,vedetta.rs}`, `crates/protocollo/src/notifica.rs`,
`crates/ponte/tests/ponte.rs`.

- **Raggruppamento opaco**: `protocollo::notifica::collasso(chiave: &[u8;32], mac: &str, interno: &str) -> String`
  = 32 cifre esadecimali di HMAC-SHA256(chiave, `mac|interno`). Il ponte lo calcola per ogni
  telefono; APNs `apns-collapse-id`, FCM `collapse_key` e `data.collasso` portano solo quello.
  Prova: `collasso_opaco` (non contiene `r7`, cambia con chiave e Mac, stabile).
- **Cache delle credenziali**: JWT di APNs e token di FCM ricordano l'impronta (SHA-256) delle
  credenziali con cui sono nati; impronta diversa → si rifanno. Prova: `cache_cambia_con_le_credenziali`
  sul finto FCM (due account, due token chiesti).
- **Credenziali illeggibili**: `Ponte::credenziali` con voce `push` illeggibile accetta solo se
  arrivano sia APNs sia FCM; altrimenti errore «credenziali salvate illeggibili: inserisci di nuovo
  sia APNs sia FCM». Prova in `ponte.rs`.
- **Gara del token scaduto**: `Archivio::dimentica_push(chiave, token) -> Result<bool,String>`
  atomico sotto il blocco dell'archivio; lo usa `notifica()`. Prova: registrazione nuova fra invio e
  scadenza non viene cancellata.
- **Sessione chiusa**: `Vedetta::applica(Uscita{id})` toglie ogni genere con `sessione == id`
  (anche apertura, revisione, discussione). Prova `uscita_toglie_ogni_attesa`.
- **Ferme dopo un riavvio**: `Ricordo` tiene `ferme: BTreeMap<u64, String /*uuid*/>` e
  `guardata: Option<(u64, String)>`; dopo `Iscriviti` le rimanda solo quando arriva `Sessioni` e
  l'uuid coincide. Prova unitaria su `Ricordo`.

### Compito 2: ferme e schermo nel nucleo del telefono

**File:** `crates/telefono/src/{stato.rs,cliente.rs}`. Stessa regola del ponte: dopo il
ricollegamento `Ferma` e `Schermo` partono solo all'arrivo di `Sessioni` e per id con lo stesso
uuid; altrimenti si dimenticano e l'app riceve l'avviso «La sessione aperta si è chiusa». Prova
`ferme_solo_con_lo_stesso_uuid`.

### Compito 3: richieste nuove nel protocollo e nel custode

**File:** `crates/protocollo/src/lib.rs`, `crates/custode/src/{server.rs,trascrizione.rs(nuovo)}`,
`crates/ponte/src/filtro.rs`.

- `Richiesta::UltimeRisposte { id }` → `Evento::Risposte { id, voci: Vec<VoceChat>, errore: Option<String> }`,
  `VoceChat { ruolo: String /*utente|coordinatore*/, testo: String }`. Solo per la sessione del
  coordinatore (altrimenti errore). Claude: `revisioni::conversazione`; Codex:
  `$CODEX_HOME/sessions` o `~/.codex/sessions`, file `*<uuid>.jsonl`. Si leggono gli ultimi
  512 KB, al più 30 voci di 4000 caratteri. Prove su file finti in `trascrizione.rs`.
- `Richiesta::Rapporto { revisione }` → `Evento::Rapporto { revisione, testo }` (o `Errore`), con
  la stessa lettura di `leggi_revisione`.
- Filtro: entrambe Osserva; `RispondiMockup` passa a Risponde (decide l'utente, come la finestra).
  `Risposte` e `Rapporto` escono al telefono.
- `Accoglienza::Benvenuto` porta anche `relay: Option<String>` e `n0: bool` (`serde(default)`).

### Compito 4: mockup attraverso il ponte

**File:** `crates/protocollo/src/telefono.rs` (`ChiestaMockup { mockup, variante: u32, percorso }`,
`TestaMockup { stato: u16, tipo: String, lunghezza: u64 }`), `crates/ponte/src/mockup.rs` (nuovo),
`crates/ponte/src/ponte.rs`, `crates/telefono/src/mockup.rs` (nuovo).

- Ponte: `bersaglio(v: &Variante, cartella: &Path, percorso: &str) -> Result<Bersaglio, String>`
  con `Bersaglio::Http { url, host }` (sempre `127.0.0.1`/`[::1]`, `Host` originale) o
  `Bersaglio::File(PathBuf)` (canonico, dentro la cartella). Rifiuta percorsi senza `/` iniziale,
  con `\`, `//` iniziale, `..` anche codificato, controllo, oltre 2048 caratteri; https non
  supportato. Prove su ogni caso.
- Ponte, `sessione()`: `conn.accept_bi()` in più; ogni stream legge una `ChiestaMockup` (riga ≤ 4 KB),
  la controlla con il `Ricordo` (mockup aperti con sessione e varianti, cartelle delle sessioni)
  e risponde; GET senza redirect, 15 s, corpo ≤ 16 MB.
- Telefono: `ServerMockup::avvia(conn_slot, mockup, variante) -> (porta, gettone)`; prima richiesta
  `/__jc/<gettone>` → biscotto `jc` e 302 a `/`; senza biscotto 403. API Dart
  `apri_mockup(mockup, variante) -> String`, `chiudi_mockup()`, `rispondi_mockup(...)`.
- Prova d'integrazione in `crates/ponte/tests/ponte.rs`: custode di prova + server HTTP locale,
  mockup aperto, il telefono legge la pagina; un'altra porta e un percorso `..` rifiutati.

### Compito 5: nucleo e app — bolle, voce, revisioni, risorse, relay

**File:** `crates/telefono/src/{stato.rs,cliente.rs,api/mod.rs}`, `app/lib/...`.

- Stato: `RisorseApp { memoria_gb, libera_pct, sessioni_mb }`, `RevisioneApp` (ogni stato),
  `appesi` nella sessione, `MockupApp`, `Notizia::{Risposte, Rapporto, Risorse, Revisioni, Mockup, Relay}`.
- Benvenuto con relay diverso dal salvato → `NotiziaApp::Relay { mac }` (il Mac aggiornato da salvare).
- App: coordinatore con bolle (aggiornate a ogni cambio di stato del coordinatore e ogni 5 s se
  lavora), «Leggi ad alta voce» con `flutter_tts`, «Mani libere» (ascolta dopo la lettura,
  testo visibile e invio dopo 3 s annullabile); schermata Revisioni (rapporto in testo); barra
  risorse; misure e appesi nelle schede; mockup con `webview_flutter` e risposta; impostazioni del
  Mac (relay proprio modificabile, ripristino).
- Prove Flutter: `coordinatore_test` (bolle, mani libere annullabile, mai invio senza testo
  visibile), `revisioni_test`, `mockup_test`, `relay_test`.

### Compito 6: più Mac e chiavi delle notifiche per Mac

**File:** `app/lib/{custodia.dart,main.dart,schermate/sessioni.dart}`, `ios/Notifiche/Condivisa.swift`,
`android/.../NotificheCifrate.kt`.

- Custodia: `macs() -> List<MacSalvato>` (`{mac, chiave}`), `salvaMacs`, `scelto`, migrazione dalla
  voce `mac`. La parte nativa tiene le chiavi concatenate (32 byte ciascuna) e prova tutte.
- Tocco su una notifica: si decifra con le chiavi dei Mac; quello che apre indica il Mac, e l'app
  passa a lui. Dimenticare un Mac toglie la sua chiave.
- Prove: `piu_mac_test` (cambio, notifica del Mac non scelto, dimentica).

### Compito 7: biometria su Android, widget, Live Activity, icona

- Ciclo di vita: mentre `Sblocco` chiede la biometria (`chiede`), pausa e ripresa non chiudono il
  collegamento né contano come sfondo. Prova widget con un ciclo di vita finto durante la conferma.
- Widget iOS (WidgetKit) e Live Activity (ActivityKit) nell'estensione `Widget`, Android
  `WidgetAttese`; l'app scrive solo il numero e l'ora (gruppo `group.it.deduzzo.jarvisccode`,
  preferenze su Android) dal canale `jarvis/widget`. Mai nomi o contenuti.
- Icona da `crates/finestra/risorse/icona.svg` per iOS (senza trasparenza) e Android (adattiva).

### Compito 8: prova completa, foto, documenti

`app/strumenti/prova-completa.sh` e `banco_mac.py` estesi: mockup su un server locale di prova,
revisione finta pronta nel custode di prova, bolle del coordinatore (con un coordinatore finto),
foto nuove `ios-14…`, `android-14…`. Spec («Fase 3: com'è fatta», «Prova della Fase 3»),
`app/README.md`.

### Compito 9: revisione del ramo (sottoagente opus) e un passaggio di correzioni
