# Progetti, apertura su richiesta e pila — piano

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** barra di ricerca dei progetti (con `REGIA.md`), apertura di un progetto chiesta da un agente, pila delle sessioni ferme.

**Architecture:** l'indice dei progetti e le decisioni stanno nel custode. Le sessioni chiedono attraverso la porta dei segnali, con il loro segreto. La finestra disegna la barra di ricerca, la pila e il pulsante della domanda.

**Tech Stack:** Rust, GPUI 0.3, alacritty_terminal 0.26, JSON lines su socket Unix.

**Spec:** `docs/superpowers/specs/2026-12-19-regia-progetti-e-pila-design.md`

## Global Constraints

- Restano tutti i vincoli delle tappe precedenti. Una sessione non comanda mai il custode dalla porta comandi. Mai approvare permessi.
- Progetti: sottocartelle dirette e non nascoste delle radici. Radice predefinita `~/dev`. Si indicano per nome, mai per percorso.
- Si legge `REGIA.md`, oppure il README (primo paragrafo); testo letto al più 64 KB per file.
- Cerca: tutte le parole devono comparire, senza distinzione fra maiuscole e minuscole. Ordine: nome, parole chiave, descrizione, testo. Al più 30 risultati.
- Apertura automatica solo se valgono tutte queste condizioni:
  - il nome indica un solo progetto;
  - il progetto non è aperto;
  - c'è un motivo (non vuoto);
  - le sessioni aperte sono meno di 12;
  - la sessione ha fatto meno di 3 aperture automatiche nell'ultima ora.

  Altrimenti si chiede all'utente con `Domanda`.
- Motivo: senza caratteri di controllo, al più 200 caratteri. Non viene mai scritto in un terminale.
- Pila: una sessione ci va quando:
  - aspetta un prompt;
  - ha 0 sottoagenti e 0 appesi;
  - la finestra non la tiene ferma;
  - non è attiva;
  - è inattiva da 30 minuti.

  Esce alla prima attività o con `Riprendi`. Il processo resta vivo.

## Review Focus

1. Un nome di progetto con `..`, `/` o caratteri strani non deve mai uscire dalle radici. Test in Task 1.
2. Una richiesta con un segreto sbagliato o dalla porta comandi da parte di una sessione: rifiutata. Test in Task 2.
3. Dieci richieste di fila dalla stessa sessione: al più 3 aperture automatiche, poi domande. Test in Task 2.
4. Una sessione nella pila che riceve output o un evento degli hook torna nel mosaico. Test in Task 3.
5. La barra di ricerca non ruba i tasti a un terminale quando non ha il fuoco. Test in Task 4.

---

### Task 1: Indice dei progetti

**Files:** Create `crates/custode/src/progetti.rs`. Modify `crates/protocollo/src/lib.rs`, `crates/custode/src/lib.rs`, `crates/custode/src/server.rs`.

**Interfaces:**
- Produces:
  - `Progetto { nome, cartella: PathBuf, descrizione: String, parole: Vec<String> }`;
  - `Indice::aggiorna(&mut self, radici: &[PathBuf])`;
  - `Indice::cerca(&self, testo: &str) -> Vec<&Progetto>`;
  - `Indice::per_nome(&self, nome) -> Vec<&Progetto>`.
- Protocollo:
  - richieste `Cerca{testo}` e `Cartelle{radici}`;
  - evento `Trovati{progetti: Vec<ProgettoInfo{nome, cartella, descrizione, sessione: Option<u64>}>}`.

- [ ] Test che falliscono:
  - `legge_regia_md` (titolo, descrizione, parole chiave);
  - `ripiega_sul_readme`;
  - `ordine_dei_risultati`;
  - `tutte_le_parole`;
  - `nomi_non_escono_dalle_radici` (`per_nome("../x")` e `per_nome("a/b")` vuoti);
  - `nascoste_ignorate`.
- [ ] Implementare. Un filo nel custode aggiorna ogni 60 s; si rilegge un progetto solo se cambia la data di modifica.
- [ ] Test d'integrazione `cerca_dalla_finestra`.
- [ ] Commit `feat(custode): indice dei progetti con REGIA.md`.

### Task 2: Apertura chiesta da una sessione

**Files:** Modify `crates/custode/src/bin/regia.rs`, `server.rs`, `sessione.rs` (`--append-system-prompt`), `coordinatore.rs` o un nuovo `aperture.rs`.

**Interfaces:**
- Richieste sulla porta dei segnali:
  - `CercaDa{id, segreto, testo}`;
  - `ChiediApertura{id, segreto, progetto, motivo}`.
- Risposta: `Apertura{esito: Aperta{id} | GiaAperta{id} | Chiesta | Rifiutata{motivo}}`.
- Evento `Domanda{domanda: u64, id, progetto, motivo}`.
- Richiesta dalla finestra: `Rispondi{domanda, si}`.

- [ ] Test che falliscono (puri): `decide_apertura`, che copre:
  - un solo progetto → apre;
  - già aperto → `GiaAperta`;
  - ambiguo → `Chiesta`;
  - motivo vuoto → `Chiesta`;
  - tetto → `Chiesta`;
  - più di 3 aperture in un'ora → `Chiesta`;
  - nessun progetto → `Rifiutata`.
- [ ] Test che falliscono (integrazione):
  - `apertura_da_sessione`;
  - `segreto_sbagliato_rifiutato`;
  - `domanda_e_risposta`.
- [ ] `regia progetti [testo]` e `regia apri-progetto <nome> --motivo …` leggono `REGIA_SESSIONE`, `REGIA_SEGRETO` e `REGIA_SEGNALI`.
- [ ] Ogni sessione parte con `--append-system-prompt`, un testo breve che spiega i due comandi.
- [ ] Commit `feat: apertura di un progetto chiesta da una sessione`.

### Task 3: Pila delle sessioni ferme

**Files:** Create `crates/custode/src/pila.rs`. Modify `lib.rs`, `server.rs`, protocollo.

**Interfaces:**
- `Pila::passo(ora, id, ferma: bool, attiva: bool, idle_da) -> Option<bool>`, che restituisce il cambio.
- Evento `Pila{id, in_pila}`.
- Richieste `Riprendi{id}` e `Attiva{id}`. Con `Attiva` la finestra dice quale sessione è in primo piano.

- [ ] Test che falliscono:
  - `entra_dopo_trenta_minuti`;
  - `mai_se_lavora_o_ha_agenti`;
  - `esce_alla_prima_attivita`;
  - `riprendi`.
- [ ] Attività significa un evento degli hook o un cambio dello schermo (`proxy.cambiato`).
- [ ] Commit `feat(custode): pila delle sessioni ferme`.

### Task 4: Finestra: ricerca, pila, domanda

**Files:** Modify `crates/finestra/src/main.rs`. Create `crates/finestra/src/ricerca.rs`.

- [ ] Test che falliscono (puri, in `ricerca.rs`):
  - `campo_di_testo` (inserisci, cancella, cursore);
  - `risultati_uniti` (prima le sessioni, poi la pila, poi i progetti; niente doppioni);
  - `tasti_al_terminale_senza_fuoco`.
- [ ] Barra in alto, alta 30 px; il mosaico parte sotto. Cmd+K mette il fuoco sulla barra. Esc toglie il fuoco. Frecce e Invio scelgono. Elenco al più 12 righe.
- [ ] Un'etichetta «Pila (N)» apre l'elenco della pila. Le sessioni nella pila non stanno nel mosaico.
- [ ] Pulsanti «Apri <progetto>» e «No» nella barra del titolo della sessione che ha fatto la domanda.
- [ ] Impostazioni: «Cartelle dei progetti» (`~/dev`) e «Minuti prima della pila» (30).
- [ ] Prova visiva.
- [ ] Commit `feat(finestra): barra di ricerca, pila e domande`.

### Task 5: Prova vera e standard

- [ ] `docs/regia-md.md`: lo standard, con esempio.
- [ ] Prova con sessioni `claude` vere:
  - una sessione chiede `regia apri-progetto` → si apre da sola;
  - un nome ambiguo → domanda → Sì;
  - la ricerca trova un progetto da una parola del suo `REGIA.md`;
  - la pila, con il tempo accorciato.
- [ ] Esiti in `docs/prove/tappa-1c.md`. Commit.
