# Regia, tappa 1b: barra del titolo e agenti appesi — piano di realizzazione

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** la barra del titolo di ogni sessione dice quanti sottoagenti lavorano, quanta CPU e memoria usa e se usa container Docker; il coordinatore trova processi e sottoagenti rimasti appesi e chiede alla sessione di chiuderli, poi verifica.

**Architecture:** il custode misura (albero dei processi di ogni sessione, container Compose `regia-<id>`) e tiene il conto dei sottoagenti dagli hook; manda alla finestra un evento `Misure` solo quando qualcosa cambia in modo visibile. Il coordinatore degli appesi vive nel custode: un controllo periodico, e una sola scrittura per volta nella sessione, solo quando aspetta un prompt e nessuno ci sta scrivendo.

**Tech Stack:** come la tappa 1; `libc` (`proc_listchildpids`, `proc_pidinfo` con `PROC_PIDTASKINFO`) per le misure; il comando `docker` se c'è.

**Spec:** `docs/2026-12-19-regia-progetto.md`; decisioni del 2026-12-19 «Barra del titolo» e «Agenti e processi appesi» in `docs/decisioni.md`.

## Global Constraints

- Tutti i vincoli della tappa 1 restano (`docs/superpowers/plans/2026-12-19-regia-tappa-1.md`, Global Constraints).
- Titolo della tessera: `nome (+N)` con N sottoagenti attivi, solo se N > 0.
- Icone attive con il valore accanto: CPU in % (somma dell'albero dei processi della sessione, media sull'ultimo secondo), memoria in MB o GB (somma delle impronte). CPU sopra 80 % e memoria sopra 2 GB in colore caldo.
- Icona Docker solo se il progetto Compose `regia-<id>` ha almeno un container in esecuzione; controllo ogni 5 s, mai se il comando `docker` manca.
- Misure ogni 1 s in un thread del custode; evento `Misure` solo se cambia N, l'icona Docker, la CPU di almeno 5 punti o la memoria di almeno il 5 %.
- Il coordinatore non chiude mai nulla direttamente. Chiede alla sessione con un messaggio, poi verifica dopo 2 minuti.
- Il messaggio si scrive solo se la sessione «aspetta un prompt», la finestra non la tiene ferma (nessuno ci sta scrivendo) e nessun messaggio del coordinatore è in attesa di verifica per lei. Testo e Invio separati da 400 ms. Mai in «aspetta te» né in «sconosciuto».
- Al più un messaggio ogni 30 minuti per sessione sugli stessi appesi; se dopo la verifica restano, la barra lo segnala e non si chiede di nuovo per loro.
- Interruttore nelle impostazioni «Chiedi alle sessioni di chiudere gli appesi», acceso.

## Review Focus

1. Un sottoagente avviato e mai chiuso (SubagentStop perso): il conto non resta gonfio per sempre: SessionStart, SessionEnd e Stop senza `background_tasks` di tipo subagent lo azzerano. Test in Task 1.
2. Il coordinatore non scrive mai in una sessione in cui l'utente sta scrivendo o che aspetta un permesso, neanche se lo stato cambia fra il controllo e la scrittura. Test in Task 4.
3. Un processo appena nato non è un orfano: serve che sia fuori dall'albero della sessione (padre 1) e vivo da almeno 2 minuti, e che sia stato visto prima nell'albero. Test in Task 3.
4. Docker assente o lento: nessun blocco delle misure né del regista. Test in Task 2.
5. Misure di una sessione uscita: nessun evento dopo `Uscita`. Test in Task 2.

---

### Task 1: Sottoagenti dagli hook

**Files:** Modify `crates/protocollo/src/stato.rs`, `crates/protocollo/src/lib.rs`, `crates/custode/src/hook.rs`.

**Interfaces:** Produces `StatoSessione::agenti() -> usize`; `hook::EVENTI` con `SubagentStart` e `SubagentStop` (11 eventi).

- [ ] Test che falliscono in `stato.rs`: `sottoagenti_contati` (due SubagentStart con `agent_id` diversi, uno SubagentStop → 1; lo stesso `agent_id` due volte → conta una volta); `sottoagenti_azzerati` (SessionStart, SessionEnd e Stop con `background_tasks` senza voci `subagent` → 0; Stop con una voce `subagent` in esecuzione → resta).
- [ ] Implementare con un `BTreeSet<String>` di `agent_id`. Test in `hook.rs`: le impostazioni scritte contengono i due eventi nuovi.
- [ ] `cargo test -p protocollo -p custode`. Commit `feat: sottoagenti contati dagli hook`.

### Task 2: Misure nel custode

**Files:** Create `crates/custode/src/misure.rs`; Modify `crates/custode/src/server.rs`, `crates/protocollo/src/lib.rs`.

**Interfaces:** Produces `Evento::Misure { id, agenti: u32, cpu: f32, memoria_mb: u32, docker: bool }`; `misure::albero(pid) -> Vec<i32>`, `misure::campione(&[i32]) -> (u64 ns di CPU, u64 byte)`.

- [ ] Test che falliscono: `albero_trova_i_nipoti` (sessione `sh -c 'sleep 30 & sleep 30'`: tre processi); `cpu_di_un_ciclo` (sessione con un ciclo attivo: CPU > 50 % entro 3 s); `misure_solo_se_cambiano` (sessione ferma: al più un evento `Misure` in 5 s); `docker_assente` (PATH senza docker: misure regolari, `docker: false`); `niente_misure_dopo_uscita`.
- [ ] Implementare: thread `misure` con passo 1 s; Docker in un thread a parte ogni 5 s, con un tempo massimo di 3 s per comando; l'evento passa dal regista come gli altri.
- [ ] `cargo test -p custode`. Commit `feat(custode): CPU, memoria e Docker per sessione`.

### Task 3: Ricerca degli appesi

**Files:** Create `crates/custode/src/appesi.rs`.

**Interfaces:** Produces `Appesi { processi: Vec<(i32, String)>, agenti: Vec<String> }`; `Cercatore::passo(&mut self, ora, albero_visto, vivi) -> Appesi`.

- [ ] Test che falliscono (puri, con alberi finti): `orfano_dopo_due_minuti` (pid visto nell'albero, poi con padre 1 per 2 minuti → appeso; 1 minuto → no); `mai_visto_non_e_orfano`; `agente_appeso` (sottoagente aperto da più di 15 minuti mentre la sessione aspetta un prompt → appeso).
- [ ] Implementare; il nome del processo da `proc_name`.
- [ ] `cargo test -p custode appesi`. Commit `feat(custode): ricerca di processi e sottoagenti appesi`.

### Task 4: Il coordinatore chiede e verifica

**Files:** Create `crates/custode/src/coordinatore.rs`; Modify `crates/protocollo/src/lib.rs` (richiesta `Ferma { id, ferma: bool }` mandata dalla finestra quando una tessera si ferma o si libera), `crates/finestra/src/main.rs`, `crates/finestra/src/impostazioni.rs`.

**Interfaces:** Produces `Evento::Appesi { id, processi: u32, agenti: u32, chiesto: bool }`.

- [ ] Test che falliscono: `non_scrive_se_ferma`, `non_scrive_se_aspetta_te`, `ricontrolla_prima_di_scrivere` (lo stato cambia fra la decisione e la scrittura: niente scrittura), `una_volta_ogni_mezzora`, `verifica_dopo_due_minuti` (appesi spariti → nessun avviso; rimasti → `Appesi` con `chiesto: true`).
- [ ] Messaggio: «Regia: risultano ancora attivi, forse dimenticati: <elenco breve con pid e nome / descrizione del sottoagente>. Se non servono più chiudili; se servono, lasciali e dimmelo in una riga.»
- [ ] `cargo test --workspace`. Commit `feat: il coordinatore chiede di chiudere gli appesi`.

### Task 5: Barra del titolo nella finestra

**Files:** Modify `crates/finestra/src/main.rs`, `crates/finestra/src/mosaico_vista.rs`.

- [ ] Test che falliscono (puri): `titolo_con_agenti` («s01 (+3)», nessun suffisso con 0); `formato_memoria` (850 MB, 1,2 GB); `colori_soglia`.
- [ ] Disegno: a destra del titolo, prima dello stato: CPU, memoria, Docker se attivo, triangolo «appesi» se `Appesi` con `chiesto: true`. Icone come glifi del font di sistema (niente immagini).
- [ ] Prova visiva con sessioni di prova e un ciclo CPU; una revisione Codex (un passaggio). Commit `feat(finestra): barra del titolo con agenti, CPU, memoria e Docker`.

### Task 6: Prova con sessioni vere

- [ ] Tre sessioni `claude`: una con un sottoagente (Explore), una con un `sleep 600 &` lasciato in background, una con `docker compose up` di un servizio minimo se Docker c'è. Verificare conto, misure, icona, domanda del coordinatore e verifica.
- [ ] Esiti in `docs/prove/tappa-1b.md`. Commit `docs: esiti della tappa 1b`.
