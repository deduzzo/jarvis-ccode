# Regia, tappa 0: prove che possono cambiare il progetto. Piano di costruzione

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dare un esito scritto a ogni dubbio tecnico rimasto, prima di scrivere il prodotto.

**Architecture:** Tutto il codice di questa tappa è usa e getta e vive in `spike/`. Fa eccezione la funzione del mosaico (Task 2), scritta con test come libreria pura: è l'unico pezzo pensato per essere riportato nel prodotto. Ogni prova scrive il suo esito in `docs/prove/tappa-0.md`.

**Tech Stack:** Rust 1.100.1, `gpui` 0.3.0, `gpui_platform` 0.3.0 (opzioni `font-kit`, `test-support`), `alacritty_terminal` 0.26.0, `gpui-component` 1.0.0, `objc2` 0.6, Claude Code 2.1.353, macOS su Apple Silicon.

**Spec:** `docs/2026-12-19-regia-progetto.md`

## Global Constraints

- Tutto in Rust. Nessun codice GPL.
- Solo macOS su Apple Silicon.
- Nessun servizio esposto in rete: solo socket locali accessibili all'utente.
- Nessuna prova modifica `~/.claude/settings.json`: hook e impostazioni si passano per sessione o per cartella di prova.
- Nessuna prova approva un permesso senza un'azione dell'utente, salvo dentro `spike/hookprova` con il comando innocuo `touch`.
- Testo e Invio si mandano separati (400 ms) e sempre a una sessione indicata per identificativo, mai «alla tessera attiva».
- Pesi del mosaico: richiesta in attesa 8, tessera in cui si scrive 7, in discussione 4 per membro, in produzione 2, standby 0,55.
- Storico dei terminali: 2.000 righe. Al più un fotogramma ogni 16 ms.
- Commit solo dopo il via dell'utente (la cartella oggi non è un repository git: lo crea il Task 1).
- Testi e commenti in italiano.

## Review Focus

- Mosaico con spazio insufficiente (30 tessere, più richieste aperte, finestra piccola): nessuna tessera sotto la dimensione minima; chi non ci sta viene ridotto a sola barra del titolo, non sovrapposto. Test in Task 2.
- Tessera ferma che non entra più nella finestra dopo un ridimensionamento della finestra: viene ridotta quanto basta, senza spostarsi d'angolo. Test in Task 2.
- Tasti morti e composizione della tastiera italiana (`è`, `à`, `` ` `` + vocale, Alt+ò per `@`): arrivano al terminale come un solo carattere corretto. Controllo in Task 3.
- Risposta al permesso che arriva dopo la scadenza dell'hook, o due volte: non viene applicata a una richiesta diversa. Prova in Task 6.
- Finestra chiusa mentre una sessione scrive: il custode non si blocca e non perde output oltre lo storico. Prova in Task 5.

---

### Task 1: Repository e registro degli esiti

**Files:**
- Create: `.gitignore`, `docs/prove/tappa-0.md`

- [ ] **Step 1:** `git init` in `/Users/deduzzo/dev/jarvis-code`. `.gitignore` con: `target/`, `.superpowers/`, `.playwright-mcp/`, `spike/hookprova/richieste.jsonl`, `spike/hookprova/prova-hook.txt`.
- [ ] **Step 2:** Creare `docs/prove/tappa-0.md` con una sezione per prova (2–7), ciascuna con le voci: «Domanda», «Come è stata provata», «Esito» (confermato, smentito, non provato), «Conseguenza per il progetto».
- [ ] **Step 3:** Verifica: `git status --short` non elenca nulla sotto `target/`.
- [ ] **Step 4:** Commit: `chore: repository e registro delle prove`.

### Task 2: Funzione del mosaico

**Files:**
- Create: `spike/mosaico/Cargo.toml`, `spike/mosaico/src/lib.rs`
- Test: nello stesso file, modulo `tests`

**Interfaces:**
- Produces:
  ```rust
  pub struct Rett { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
  pub struct Tessera { pub id: u32, pub peso: f32 }
  pub struct Ferma { pub id: u32, pub rett: Rett }
  pub enum Posto { Intera(Rett), SoloTitolo(Rett) }
  pub const MIN_W: f32 = 160.0;
  pub const MIN_H: f32 = 72.0;
  pub const TITOLO_H: f32 = 18.0;
  pub fn disponi(area: Rett, tessere: &[Tessera], ferma: Option<Ferma>) -> Vec<(u32, Posto)>
  ```

- [ ] **Step 1: Test che falliscono.** Scrivere, con questi nomi e controlli:
  - `copre_senza_sovrapporsi`: 12 tessere con pesi misti in 1600×800; nessuna coppia di rettangoli si interseca, tutti dentro l'area, somma delle aree ≥ 98% dell'area.
  - `il_peso_decide_lo_spazio`: una tessera di peso 8 e undici di peso 0,55; l'area della prima è almeno 6 volte la media delle altre.
  - `la_ferma_non_si_muove`: con `ferma = Some(Ferma { id: 3, rett: R })`, il risultato per `id 3` è `Intera(R)` identico, e nessun'altra tessera interseca `R`; ripetuto cambiando i pesi delle altre.
  - `trenta_tessere_restano_leggibili`: 30 tessere (3 di peso 8, 9 di peso 2, 18 di peso 0,55) in 1600×800; ogni `Intera` ha `w ≥ MIN_W` e `h ≥ MIN_H`.
  - `senza_spazio_restano_i_titoli`: 30 tessere in 800×500; nessuna `Intera` sotto il minimo; le eccedenti sono `SoloTitolo` con `h == TITOLO_H`, senza sovrapposizioni; a perdere il corpo sono per prime quelle di peso minore.
  - `ferma_piu_grande_della_finestra`: `ferma` con rettangolo che esce dall'area; il risultato per quell'id ha lo stesso angolo in alto a sinistra ed è ritagliato sull'area.
  - `stabile`: due chiamate con gli stessi ingressi danno lo stesso risultato; l'ordine di `tessere` in ingresso non cambia il rettangolo assegnato a ciascun id.
- [ ] **Step 2:** `cargo test -p mosaico` in `spike/mosaico`: FAIL, `disponi` non definita.
- [ ] **Step 3: Implementare `disponi`.** Divisione binaria pesata dell'area (come `taglia` e `attorno` in `docs/prototipi/mosaico.html`): si ordina per id, si divide l'insieme in due gruppi di peso simile, si taglia il lato lungo in proporzione. Con `ferma`, l'area attorno al rettangolo fermo si divide in al più quattro fasce e le tessere si distribuiscono tra le fasce in proporzione all'area. Dopo la divisione, finché qualcuna è sotto il minimo, la tessera di peso minore passa a `SoloTitolo` in una colonna a destra e si ricalcola.
- [ ] **Step 4:** `cargo test -p mosaico`: PASS, 7 test.
- [ ] **Step 5:** Esito in `docs/prove/tappa-0.md`, sezione 2, con la dimensione minima adottata. Commit: `feat(spike): funzione del mosaico con tessera ferma`.

### Task 3: Terminale usabile a mano

**Files:**
- Modify: `spike/regia-spike/src/main.rs`
- Modify: `spike/regia-spike/Cargo.toml` (aggiungere `mosaico = { path = "../mosaico" }`)

**Interfaces:**
- Consumes: `mosaico::disponi`.

- [ ] **Step 1:** Sostituire `griglia` con `mosaico::disponi`; peso 7 e `Ferma` per la tessera attiva, 0,55 per le altre.
- [ ] **Step 2:** Tastiera: ricevere il testo composto dal sistema (gestore di immissione testo di GPUI, come in `gpui-0.3.0/examples/input.rs`) al posto di `key_char`, così tasti morti e Alt funzionano. Aggiungere Cmd+V (incolla tra `ESC[200~` e `ESC[201~` se il terminale ha attivo l'incolla tra parentesi), Cmd+C sulla selezione, selezione col mouse, rotella per lo storico.
- [ ] **Step 3:** Font: variabile `REGIA_FONT`, predefinito il primo disponibile tra «JetBrainsMono Nerd Font», «MesloLGS NF», «Menlo».
- [ ] **Step 4:** `cargo build --release`: `Finished`.
- [ ] **Step 5: Controllo a mano dell'utente**, finestra in primo piano, con questa lista: `è à ù ò ì`, `@ # [ ] { }`, `` ` `` + `a`; incolla di 200 righe in `cat`; selezione e copia; rotella; freccia su nello storico della shell; `vim` e uscita; Claude Code con un prompt scritto a mano; il terminale in cui si scrive non cambia dimensione mentre un altro riceve output.
- [ ] **Step 6:** Esito in sezione 3, voce per voce. Commit: `feat(spike): tastiera, incolla, selezione e mosaico vero`.

### Task 4: Terminale, vista web ed editor nella stessa finestra

**Files:**
- Create: `spike/regia-spike/src/bin/insieme.rs`

- [ ] **Step 1:** Una finestra con: un terminale (codice del Task 3), sopra un pannello sovrapposto che contiene a scelta la `NativeView` con `WKWebView` (da `src/bin/vista.rs`) oppure l'editor di `gpui-component` in modalità codice con un file Rust caricato. Cmd+1 apre la vista web, Cmd+2 l'editor, Esc chiude il pannello e ridà la tastiera al terminale. Clic fuori dal pannello: chiude.
- [ ] **Step 2:** Vista web: archivio dati non persistente; navigazione ammessa solo verso `127.0.0.1` e `localhost`, il resto rifiutato con una riga su stderr.
- [ ] **Step 3:** `cargo build --release --bin insieme`: `Finished`.
- [ ] **Step 4: Controllo a mano dell'utente:** il pannello copre il terminale e non il contrario; Esc funziona anche con il cursore in un campo della pagina; dopo Esc si scrive nel terminale; l'editor evidenzia la sintassi, cerca con Cmd+F, copia e incolla; un link esterno nella pagina non si apre.
- [ ] **Step 5:** Misura con `footprint`: finestra sola, con vista web, con editor. Esito in sezione 4. Commit: `feat(spike): vista web ed editor sopra il terminale`.

### Task 5: Custode separato

**Files:**
- Create: `spike/custode/Cargo.toml`, `spike/custode/src/main.rs`
- Create: `spike/regia-spike/src/bin/finestra.rs`

**Interfaces:**
- Produces: socket `~/Library/Application Support/regia-spike/custode.sock`, permessi `0600`. Messaggi a righe JSON:
  - dalla finestra: `{"op":"elenco"}`, `{"op":"apri","cwd":"…","cmd":"…"}`, `{"op":"tasti","id":1,"b64":"…"}`, `{"op":"dimensione","id":1,"cols":80,"righe":24}`, `{"op":"schermo","id":1}`
  - dal custode: `{"ev":"schermo","id":1,"cols":80,"righe":24,"celle":"…"}`, `{"ev":"cambiato","id":1}`, `{"ev":"uscita","id":1}`

- [ ] **Step 1:** Custode: processo senza interfaccia che possiede i `Term` e i PTY (codice di `Terminale::apri`), ascolta sul socket, risponde a `schermo` con lo stato intero della griglia e manda `cambiato` al più ogni 16 ms.
- [ ] **Step 2:** Finestra: come il Task 3, ma i terminali sono quelli del custode; a ogni `cambiato` chiede `schermo` solo per le tessere visibili.
- [ ] **Step 3:** Prova: avviare il custode, aprire 30 shell, avviare la finestra, uccidere la finestra con `kill -9` mentre 5 terminali scrivono, riavviarla. Atteso: stessi 30 terminali, stesso contenuto, processi figli mai terminati (stessi pid).
- [ ] **Step 4:** Misure con `footprint`: custode con 30 terminali; finestra agganciata; latenza tasto→eco con `REGIA_SCRIVI` e marca temporale su stderr, mediana su 100 tasti, confrontata con il processo unico.
- [ ] **Step 5:** Esito in sezione 5: memoria dei due processi contro i 144 MB del processo unico, latenza, e raccomandazione sul formato dello scambio (stato intero o differenze). Commit: `feat(spike): custode separato e finestra che si riaggancia`.

### Task 6: Permessi nei due modi

**Files:**
- Modify: `spike/hookprova/hook.sh`, `spike/hookprova/.claude/settings.json`
- Create: `spike/hookprova/rispondi.sh`

- [ ] **Step 1:** `hook.sh`: registra la richiesta con un identificativo proprio (`uuidgen`) in `richieste.jsonl`, poi aspetta al più `ATTESA` secondi (predefinito 8) che compaia `risposte/<id>`; se compare, stampa la decisione `allow` o `deny` e cancella il file; se non compare, esce con codice 0 senza stampare nulla.
- [ ] **Step 2:** `rispondi.sh <id> allow|deny`: scrive `risposte/<id>`.
- [ ] **Step 3: Prove**, ciascuna con il prompt «Esegui con Bash: touch prova-N.txt» in una sessione avviata con `--permission-mode default`:
  1. risposta rapida `allow` entro 8 s: il file esiste, nessun dialogo nel terminale;
  2. risposta rapida `deny`: il file non esiste;
  3. nessuna risposta: dopo 8 s compare il dialogo originale nel terminale e risponde a un «1» + Invio scritti a mano;
  4. risposta dopo la scadenza: non ha effetto e non viene applicata alla richiesta successiva;
  5. due richieste di due sessioni insieme: ogni risposta va alla sua;
  6. sessione uccisa durante l'attesa: nessun processo `hook.sh` orfano dopo 15 s;
  7. sessione avviata in modalità automatica: annotare se l'hook viene chiamato.
- [ ] **Step 4:** Ripetere la prova 1 con `AskUserQuestion` e hook `PreToolUse` che risponde con `updatedInput`: annotare se la risposta arriva alla sessione.
- [ ] **Step 5:** Esito in sezione 6, prova per prova, con la conclusione: le due strade convivono, oppure resta solo il terminale. Commit: `feat(spike): permessi dal pulsante rapido e dal terminale`.

### Task 7: Sessioni Claude vere, finestra in primo piano

**Files:**
- Create: `spike/misura.sh` (da `scratchpad/misura.sh` di questa sessione)

- [ ] **Step 1:** Chiedere il via all'utente: 30 sessioni vere occupano circa 23 GB su 32 e avviano 30 copie dei server MCP. Senza via, fermarsi a 10 e annotarlo.
- [ ] **Step 2:** Con custode e finestra del Task 5, finestra in primo piano: 1, 10 e (con il via) 30 sessioni `claude` in cartelle di prova. Per ciascun livello, dopo 60 s a riposo: memoria di custode, finestra, ogni albero di sessione (`claude` e server MCP separati), memoria libera e swap (`vm_stat`, `sysctl vm.swapusage`), processore.
- [ ] **Step 3:** Con 10 sessioni, 5 ricevono insieme il prompt «Elenca i file di questa cartella e descrivili»: fotogrammi al secondo e tempo di costruzione dal contatore su stderr, processore della finestra.
- [ ] **Step 4:** Standby: chiudere una sessione, misurare la memoria davvero liberata, riprenderla con `claude --resume <id>` e controllare che la conversazione ci sia.
- [ ] **Step 5:** Una sessione avviata con `--strict-mcp-config` e nessun server: memoria dell'albero. È la stima del guadagno massimo dai server condivisi.
- [ ] **Step 6:** Chiudere tutto e controllare che non restino processi `claude` o server MCP avviati dalla prova.
- [ ] **Step 7:** Esito in sezione 7, con tabella. Commit: `docs: misure con sessioni vere`.

### Task 8: Conclusioni

**Files:**
- Modify: `docs/2026-12-19-regia-progetto.md`, `docs/decisioni.md`

- [ ] **Step 1:** In testa a `docs/prove/tappa-0.md`, una tabella riassuntiva: prova, esito, conseguenza.
- [ ] **Step 2:** Per ogni esito «smentito» o «non provato», scrivere la modifica proposta al documento di progetto e portarla all'utente; applicarla solo dopo la sua risposta.
- [ ] **Step 3:** Aggiornare nel documento di progetto la tabella delle misure e una riga in `docs/decisioni.md` per ogni decisione presa. Commit: `docs: esiti della tappa 0`.
