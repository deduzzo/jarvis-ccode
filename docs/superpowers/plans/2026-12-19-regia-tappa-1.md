# Regia, tappa 1: Mosaico — piano di realizzazione

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** la prima Regia usabile: un custode che possiede le sessioni Claude Code e una finestra GPUI che le mostra come mosaico pesato di terminali veri, con stati ricavati dagli hook.

**Architecture:** un workspace Cargo nella radice con quattro crate. `mosaico` (funzione pura), `protocollo` (messaggi e stato di sessione, puro), `custode` (binari `regia-custode` e `regia`: sessioni, socket, hook, stato su disco), `finestra` (binario `Regia`: GPUI). La prova in `spike/` resta come riferimento e si copia solo ciò che serve, ripulito.

**Tech Stack:** Rust stabile, GPUI 0.3.0 (+ `gpui_platform` con `font-kit`), `alacritty_terminal` 0.26.0, `serde`/`serde_json`, `base64`, `uuid`.

**Spec:** `docs/2026-12-19-regia-progetto.md`; esiti della tappa 0 in `docs/prove/tappa-0.md`.

## Global Constraints

- Tutto in Rust; solo macOS su Apple Silicon; nessun codice GPL; nessun servizio in rete.
- Socket locali accessibili solo all'utente: cartella `~/Library/Application Support/Regia/` con permessi 0700, socket 0600. I permessi si cambiano solo su quella cartella, creata da Regia.
- Ogni scrittura da programma va a una sessione indicata da un id che non cambia, mai «alla tessera attiva». Testo e Invio separati da 400 ms.
- Nessuna operazione approva un permesso. Gli hook di Regia nella tappa 1 osservano soltanto: non stampano mai una decisione.
- Gli hook si configurano per sessione con `claude --settings <file>`; `~/.claude/settings.json` non si tocca mai. Ogni sessione riceve `REGIA_SESSIONE` (id) e `REGIA_SEGRETO` (32 caratteri esadecimali casuali); il custode scarta un evento il cui segreto non corrisponde.
- Ogni sessione parte con `--session-id <uuid>` scelto dal custode e con `COMPOSE_PROJECT_NAME=regia-<id>`; alla ripartenza del custode si riprende con `--resume <uuid>`.
- Pesi del mosaico: aspetta te 8, aspetta un prompt 8, tessera in cui si scrive 7, in produzione 2, sconosciuto 2, standby 0,55. Tessera intera minima 160 × 72 pt, titolo 18 pt.
- La tessera in cui l'utente scrive non cambia mai dimensione né posto finché l'utente non invia (Invio) o non ne esce (clic altrove, Esc).
- Titolo della tessera = nome della cartella. Stati mostrati: «aspetta te», «aspetta un prompt», «in produzione», «sconosciuto».
- Disegno: al più un fotogramma ogni 16 ms; si ridisegnano solo le tessere cambiate. Storico 2.000 righe.
- Stato salvato in `~/Library/Application Support/Regia/stato.json`, leggibile, scrittura atomica (file temporaneo + `rename`).
- Requisiti dalla revisione del custode (tappa 0, sezione 5): coda di scrittura limitata per ogni finestra con disconnessione di chi resta indietro; nessuna scrittura bloccante sul thread dell'interfaccia; una sola richiesta pendente di schermo per sessione; uscita letta fino in fondo (`drain_on_exit`); `aperta` e `uscita` mandate a tutte le finestre; mutex globale mai tenuto mentre si legge un terminale; byte in coda verso un PTY limitati (1 MB).
- Codex (`gpt-6.3-astra`) per le revisioni avversariali importanti, un solo passaggio.

## Review Focus

1. Evento di hook con segreto sbagliato o di una sessione che non esiste: scartato, nessun cambio di stato. Test in Task 3.
2. Finestra che non legge: il custode la disconnette entro 2 s e le altre continuano a ricevere. Test in Task 3.
3. Custode riavviato con sessioni nello stato: ogni sessione riparte con `--resume <uuid>` nella sua cartella; una cartella sparita dà errore per quella sessione e non ferma le altre. Test in Task 4.
4. Evento `Stop` arrivato dopo un `PermissionRequest` ancora aperto, o eventi fuori ordine: lo stato non torna mai «in produzione» con una richiesta aperta senza un `PostToolUse` o un `UserPromptSubmit`. Test in Task 2.
5. Finestra più larga che perde tessere rispetto a una più piccola (caso 1600 × 800 della tappa 0): con lo stesso insieme, una finestra più grande in entrambe le dimensioni non ha meno tessere intere. Test in Task 1.

---

### Task 1: Workspace e `mosaico`

**Files:**
- Create: `Cargo.toml` (workspace, `resolver = "2"`, `[profile.release] lto = "thin"`), `crates/mosaico/Cargo.toml`, `crates/mosaico/src/lib.rs`

**Interfaces:**
- Produces: `mosaico::{Rett, Tessera{id: u64, peso: f32}, Ferma{id: u64, rett: Rett}, Posto::{Intera(Rett), SoloTitolo(Rett)}, disponi(area: Rett, tessere: &[Tessera], ferma: Option<Ferma>) -> Vec<(u64, Posto)>, MIN_W, MIN_H, TITOLO_H}`; `mosaico::peso(stato: Sintesi, scrive: bool) -> f32` non sta qui (Task 2).

- [ ] **Step 1:** Copiare `spike/mosaico/src/lib.rs` con i suoi 8 test, portando gli id a `u64`. Eseguire `cargo test -p mosaico`. Expected: 8 passed.
- [ ] **Step 2: test che fallisce** `finestra_piu_grande_non_perde_tessere`: le 30 tessere della tappa 0 (3 di peso 8, 9 di peso 2, 18 di peso 0,55); per ogni coppia di aree (w1 ≤ w2, h1 ≤ h2) prese da {800, 1024, 1280, 1600, 1920} × {500, 700, 800, 1000}, il numero di `Intera` con l'area 2 è ≥ quello con l'area 1. Expected: FAIL su 1280 × 700 contro 1600 × 800.
- [ ] **Step 3:** In `disponi`, prima di ridurre una tessera a titolo, provare i tagli alternativi (orizzontale e verticale a ogni livello della divisione ricorsiva) e tenere la disposizione con più tessere intere; a parità, quella che rispetta meglio i pesi (scarto quadratico tra area e area attesa). Limite: al più 64 disposizioni provate per chiamata.
- [ ] **Step 4:** `cargo test -p mosaico`. Expected: 9 passed. Aggiungere `benches`-like test `trenta_tessere_sotto_un_millisecondo` (media su 100 chiamate < 1 ms in release). Expected: pass in `cargo test --release -p mosaico`.
- [ ] **Step 5:** Commit `feat(mosaico): workspace e disposizione che prova più tagli`.

### Task 2: `protocollo`

**Files:**
- Create: `crates/protocollo/Cargo.toml`, `crates/protocollo/src/lib.rs`, `crates/protocollo/src/stato.rs`

**Interfaces:**
- Produces:
  - `Richiesta` (serde, `#[serde(tag = "op", rename_all = "snake_case")]`): `Iscriviti`, `Elenco`, `Apri{cartella: PathBuf}`, `Chiudi{id: u64}`, `Tasti{id: u64, b64: String}`, `Dimensione{id: u64, cols: u16, righe: u16}`, `Schermo{id: u64}`, `Segnale{id: u64, segreto: String, evento: serde_json::Value}`.
  - `Evento` (serde, `#[serde(tag = "ev", rename_all = "snake_case")]`): `Sessioni{sessioni: Vec<Info>}`, `Aperta{info: Info}`, `Stato{id: u64, sintesi: Sintesi}`, `Righe{id: u64, cols: u16, righe: u16, cursore: Option<(u16,u16)>, completo: bool, linee: Vec<(u16, Linea)>}`, `Uscita{id: u64}`, `Errore{messaggio: String}`, `Fatto`.
  - `Info{id: u64, cartella: PathBuf, nome: String, uuid: String, sintesi: Sintesi}`; `Linea{t: String, s: Vec<Tratto>}`; `Tratto{da: u16, a: u16, fg: u32, bg: Option<u32>, grassetto: bool}` con `da`/`a` in colonne del terminale.
  - `Sintesi::{AspettaTe, AspettaPrompt, InProduzione, Sconosciuto}` con `etichetta(&self) -> &'static str` («aspetta te», «aspetta un prompt», «in produzione», «sconosciuto»).
  - `StatoSessione{vivo: bool, lavora: bool, richieste: BTreeSet<String>}` con `applica(&mut self, evento: &serde_json::Value)` e `sintesi(&self) -> Sintesi`.
  - `peso(s: Sintesi, scrive: bool) -> f32` con i pesi dei Global Constraints.
  - `leggi_riga(r: &mut impl BufRead) -> io::Result<Option<String>>` con limite di 4 MB per riga.

- [ ] **Step 1: test che falliscono** in `stato.rs`:
  - `permesso_aperto_e_chiuso`: `SessionStart` → `AspettaPrompt`; `UserPromptSubmit` → `InProduzione`; `PermissionRequest{tool_use_id:"a"}` → `AspettaTe`; `PostToolUse{tool_use_id:"a"}` → `InProduzione`; `Stop` → `AspettaPrompt`.
  - `domanda_con_ask_user_question`: `PreToolUse{tool_name:"AskUserQuestion", tool_use_id:"q"}` → `AspettaTe`; `PostToolUse{tool_use_id:"q"}` → `InProduzione`.
  - `stop_non_cancella_una_richiesta_aperta`: `PermissionRequest` poi `Stop` → resta `AspettaTe`.
  - `prompt_chiude_le_richieste`: `PermissionRequest` poi `UserPromptSubmit` → `InProduzione`, richieste vuote (l'utente ha risposto «No» e ha scritto altro).
  - `evento_sconosciuto_non_cambia`: `{"hook_event_name":"Boh"}` non cambia nulla; senza alcun evento la sintesi è `Sconosciuto`.
  - `stop_failure_e_session_end`: `StopFailure` → `AspettaPrompt`; `SessionEnd` → `vivo=false`, `Sconosciuto`.
  - `pesi`: `peso(AspettaTe,false)=8`, `peso(InProduzione,true)=7`, `peso(InProduzione,false)=2`, `peso(Sconosciuto,false)=2`.
  - `andata_e_ritorno`: ogni variante di `Richiesta` ed `Evento` serializza e deserializza uguale; `leggi_riga` rifiuta una riga di 5 MB con errore.
  Expected: FAIL (non compila).
- [ ] **Step 2:** Implementare. Il campo `tool_use_id` è la chiave delle richieste; se manca si usa `"?"`.
- [ ] **Step 3:** `cargo test -p protocollo`. Expected: tutti passano.
- [ ] **Step 4:** Commit `feat(protocollo): messaggi e stato delle sessioni dagli hook`.

### Task 3: Custode — sessioni, socket, hook

**Files:**
- Create: `crates/custode/Cargo.toml`, `crates/custode/src/lib.rs`, `src/sessione.rs` (terminale e PTY), `src/server.rs` (socket, clienti), `src/hook.rs` (file di impostazioni per sessione), `src/bin/regia-custode.rs`, `src/bin/regia.rs`, `crates/custode/tests/custode.rs`

**Interfaces:**
- Consumes: `protocollo::*`.
- Produces:
  - `custode::Custode::avvia(cartella_dati: &Path, comando: Comando) -> io::Result<Custode>`; `Custode::ferma(self)`. `Comando::Claude` (predefinito) avvia `claude --session-id <uuid> --settings <file>`; `Comando::Shell(String)` serve ai test (es. `cat`).
  - Binario `regia-custode [--dati DIR] [--comando-prova CMD]`.
  - Binario `regia`: `regia elenco`, `regia apri <cartella>`, `regia chiudi <id>`, `regia segnale` (legge l'evento da stdin, usa `REGIA_SESSIONE`, `REGIA_SEGRETO`, `REGIA_DATI`; esce sempre 0 e senza output, anche se il custode non risponde entro 500 ms). Output JSON di una riga.
  - Il file di impostazioni per sessione in `DATI/sessioni/<id>/impostazioni.json` registra `regia segnale` (percorso assoluto del binario accanto a `regia-custode`) per `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PermissionRequest`, `Stop`, `StopFailure`, `SessionEnd`.

- [ ] **Step 1: test che falliscono** in `tests/custode.rs` (con `Comando::Shell("cat")` e una cartella dati temporanea):
  - `apri_scrivi_leggi`: `Apri` → `Aperta`; `Tasti "ciao\r"` → arriva un `Righe` che contiene «ciao».
  - `aperta_e_uscita_a_tutti`: due clienti iscritti ricevono entrambi `Aperta` e, dopo `Chiudi`, `Uscita`.
  - `cliente_lento_disconnesso`: un cliente iscritto che non legge mai, con un'altra sessione che scrive 5 MB; entro 2 s il suo socket è chiuso dal custode e un secondo cliente continua a ricevere `Righe`.
  - `segnale_con_segreto`: `Segnale` con il segreto giusto e `PermissionRequest` → gli iscritti ricevono `Stato{AspettaTe}`; con un segreto sbagliato o un id inesistente → nessun `Stato`, risposta `Errore`.
  - `righe_solo_cambiate`: dopo il primo `Righe` completo, una scrittura di una riga produce un `Righe` con `completo=false` e una sola linea.
  - `impostazioni_per_sessione`: il file creato contiene i nove eventi e nessun campo `decision`; `~/.claude/settings.json` non viene letto né scritto (il test controlla che il suo `mtime` non cambi).
  - `socket_privato`: la cartella dati ha permessi 0700 e il socket 0600; un secondo `Custode::avvia` sulla stessa cartella fallisce con «già in esecuzione».
  Expected: FAIL.
- [ ] **Step 2:** Implementare. Come nella prova (`spike/custode`), ma:
  - per ogni cliente un thread scrittore con coda `sync_channel(256)` di eventi già serializzati; coda piena o scrittura bloccata oltre 2 s → disconnessione;
  - invio delle sole righe cambiate (confronto con l'ultima copia mandata, per sessione), al più ogni 16 ms, il primo cambiamento dopo una pausa subito;
  - elenco delle sessioni clonato sotto il mutex globale e letto fuori;
  - `drain_on_exit: true`; thread della sessione sorvegliato: alla sua fine si manda sempre `Uscita`;
  - byte in coda verso il PTY limitati a 1 MB (oltre: `Errore` e i tasti si scartano);
  - variabili d'ambiente della sessione: `REGIA_SESSIONE`, `REGIA_SEGRETO`, `REGIA_DATI`, `COMPOSE_PROJECT_NAME=regia-<id>`; rimosse `CLAUDECODE` e `CLAUDE_CODE_ENTRYPOINT`;
  - istanza unica con un file di lock (`flock` su `DATI/custode.lock`) invece di provare il socket.
- [ ] **Step 3:** `cargo test -p custode`. Expected: tutti passano.
- [ ] **Step 4:** Revisione avversariale di Codex sul crate `custode` (un passaggio); correggere i problemi importanti con un test ciascuno.
- [ ] **Step 5:** Commit `feat(custode): sessioni, socket privato e segnali dagli hook`.

### Task 4: Custode — stato su disco e ripresa

**Files:**
- Create: `crates/custode/src/stato_file.rs`
- Modify: `crates/custode/src/lib.rs`

**Interfaces:**
- Produces: `StatoFile{versione: 1, prossimo_id: u64, sessioni: Vec<SessioneSalvata{id, cartella, uuid}>}`; `carica(path) -> StatoFile` (file assente o rotto → vuoto, il rotto viene rinominato `stato.json.rotto`); `salva(&self, path)` atomico.

- [ ] **Step 1: test che falliscono:**
  - `ripresa_dopo_riavvio`: avviare un custode con `Comando::Shell`, aprire due sessioni, fermarlo; riavviarlo: `Elenco` restituisce le due sessioni con gli stessi id, cartelle e uuid, e il comando di avvio registrato contiene `--resume <uuid>` (con `Comando::Claude` simulato da uno script che scrive i suoi argomenti in un file).
  - `cartella_sparita`: una delle cartelle salvate non esiste più: quella sessione è segnalata con `Errore` e tolta dallo stato, l'altra riparte.
  - `stato_rotto`: `stato.json` con testo non valido → custode parte vuoto, file rinominato.
  - `id_non_riusati`: dopo la chiusura di una sessione, la successiva ha un id più alto.
  Expected: FAIL.
- [ ] **Step 2:** Implementare; salvare a ogni apertura e chiusura.
- [ ] **Step 3:** `cargo test -p custode`. Expected: tutti passano.
- [ ] **Step 4:** Commit `feat(custode): stato su disco e ripresa con --resume`.

### Task 5: Finestra — terminale e collegamento

**Files:**
- Create: `crates/finestra/Cargo.toml`, `src/main.rs`, `src/collegamento.rs` (socket in un thread, coda verso l'interfaccia, riconnessione ogni secondo), `src/terminale.rs` (griglia ricevuta, disegno, tastiera, incolla, selezione, scorrimento), `src/impostazioni.rs` (da `spike/regia-spike/src/impostazioni.rs`), `impacchetta.sh` (bundle `target/Regia.app`, id `it.deduzzo.regia`)

**Interfaces:**
- Consumes: `protocollo::*`, `mosaico::*`.
- Produces: `Griglia{cols, righe, linee: Vec<Linea>, cursore}` con `applica(&mut self, ev: &Evento::Righe)`; `tasti_per(evento: &KeyDownEvent) -> Option<Vec<u8>>` (portato dalla prova); `prepara_incolla(testo: &str, bracketed: bool) -> Vec<u8>`.

- [ ] **Step 1: test che falliscono** (unitari, senza finestra): `griglia_applica_righe_parziali` (un `Righe` parziale cambia solo le linee indicate; un completo sostituisce tutto; dimensioni nuove ridimensionano); `tasti_italiani` (i casi della tappa 0: lettere accentate, Ctrl+C = 0x03, frecce, Invio = `\r`, Backspace = 0x7f); `incolla_tra_parentesi`; `glifo_tab_e_vuote`. Expected: FAIL.
- [ ] **Step 2:** Implementare portando dalla prova: disegno per tratti, cursore, selezione con il mouse e Cmd+C, Cmd+V, scorrimento con accumulo del trackpad, caratteri automatici e impostazioni (Cmd+,), effetto di primo piano sollevato. Le scritture al socket passano da un thread dedicato (`collegamento.rs`), mai dal thread dell'interfaccia. Una sola richiesta `Schermo` pendente per sessione.
- [ ] **Step 3:** `cargo test -p finestra`. Expected: tutti passano.
- [ ] **Step 4:** Commit `feat(finestra): terminale collegato al custode`.

### Task 6: Finestra — mosaico, tessera ferma, titoli, stati, nuove sessioni

**Files:**
- Create: `crates/finestra/src/mosaico_vista.rs`
- Modify: `crates/finestra/src/main.rs`

**Interfaces:**
- Consumes: `mosaico::disponi`, `protocollo::peso`, `Evento::Stato`.
- Produces: `Ferma` gestita così: un tasto o un clic nel corpo di una tessera la ferma (rettangolo attuale); Invio, Esc, clic su un'altra tessera o fuori la liberano. Avvio di sessioni: Cmd+N apre la scelta della cartella (`cx.prompt_for_paths`, solo cartelle) e manda `Apri`; Cmd+W chiede conferma nella tessera e manda `Chiudi` all'id.

- [ ] **Step 1: test che falliscono** (puri, in `mosaico_vista.rs`): `pesi_da_stati` (tre sessioni con stati diversi danno le tessere con i pesi dei Global Constraints; quella in cui si scrive 7); `ferma_resta_ferma` (con una sessione ferma, un cambio di stato di un'altra non cambia il rettangolo della ferma); `invio_libera` (dopo Invio la ferma è `None`). Expected: FAIL.
- [ ] **Step 2:** Implementare. Titolo = `Info::nome`, etichetta dello stato a destra del titolo con colore per stato (aspetta te: accento caldo; aspetta un prompt: accento freddo; in produzione: neutro; sconosciuto: grigio). Animazione dello spostamento di 220 ms, spenta con «Riduci il movimento». Tessera vuota: «Nessuna sessione. Cmd+N per aprirne una in una cartella».
- [ ] **Step 3:** `cargo test -p finestra`. Expected: tutti passano.
- [ ] **Step 4:** Avviare custode e finestra con 6 shell (`--comando-prova zsh`), guardare lo schermo e farlo rivedere a Codex (un passaggio, con screenshot); correggere ciò che è importante.
- [ ] **Step 5:** Commit `feat(finestra): mosaico pesato, tessera ferma e stati`.

### Task 7: Prova con sessioni Claude vere e consegna

**Files:**
- Create: `docs/prove/tappa-1.md`
- Modify: `docs/decisioni.md`

- [ ] **Step 1:** Custode e finestra veri; 10 sessioni `claude` aperte con `regia apri` in 10 cartelle di prova sotto il blocco appunti (ognuna con un file `LEGGIMI.md`). Controllare: gli stati seguono gli hook (prompt → in produzione → aspetta un prompt; un comando che chiede permesso → aspetta te, la tessera si ingrandisce, risposta data a mano nel terminale → torna in produzione); la tessera in cui si scrive non si muove quando un'altra cambia stato; `kill -9` della finestra e riapertura senza perdite; arresto del custode e ripartenza con le conversazioni riprese (`--resume`).
- [ ] **Step 2:** Misure con `spike/misura.sh` (custode, finestra, sessioni) a riposo e con 5 sessioni al lavoro.
- [ ] **Step 3:** Scrivere `docs/prove/tappa-1.md` (che cosa funziona, misure, limiti) e le decisioni nuove in `docs/decisioni.md`. Chiudere tutti i processi della prova.
- [ ] **Step 4:** Lanciare Regia per l'utente con `target/Regia.app` e indicare come provarla: il criterio della tappa («un giorno di lavoro con 10 sessioni dentro Regia») lo verifica l'utente.
- [ ] **Step 5:** Commit `docs: esiti della tappa 1`.
