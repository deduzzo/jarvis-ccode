# Regia tappa 4 «Coordinatore» — piano di realizzazione

> **Per chi esegue:** superpowers:executing-plans (in linea), un task alla volta, test prima del codice.

**Obiettivo:** coordinatore Claude o Codex in una fascia della finestra, con strumenti MCP, schede
e tag, prompt proposti che partono col clic dell'utente, avvisi sugli eventi importanti, e
sessioni che si parlano con una conferma iniziale.

**Architettura:** il coordinatore è una sessione del custode con il segno `coordinatore`; i suoi
strumenti e quelli delle discussioni passano da `regia mcp` alla porta dei segnali come
`Richiesta::Strumento`, autenticati dal segreto. Le parti con regole (schede, avvisi,
discussioni) sono moduli puri del custode con test propri.

**Tecnologie:** Rust, GPUI 0.3, Claude Code 2.1.353, Codex CLI 0.177.4.

**Spec:** `docs/superpowers/specs/2026-12-19-regia-coordinatore-design.md`

## Vincoli globali

- Nessuno strumento approva un permesso, scrive a una sessione o conferma una discussione: lo fa solo l'utente dalla porta dei comandi.
- Scritture da programma: per id, testo e Invio separati da 400 ms, mai con una richiesta aperta o in stato sconosciuto.
- Il coordinatore non vede mai il terminale libero.
- Avvisi al coordinatore: al più uno ogni 120 s, solo se è libero.
- Commit e push dopo ogni task.

## Punti da verificare

1. Uno strumento del coordinatore chiamato da una sessione normale (o con il segreto sbagliato): rifiutato. Test in Task 2.
2. Discussione a giro (A chiede a B che chiede ad A): la seconda domanda è rifiutata con spiegazione. Test in Task 5.
3. Proposta inviata quando la sessione ha nel frattempo una richiesta aperta: non si scrive e l'utente lo vede. Test in Task 2.
4. Chiusura della discussione con una chiamata in attesa: la chiamata riceve «discussione chiusa dall'utente». Test in Task 5.
5. Avvisi durante un turno lungo del coordinatore: si accumulano, partono in uno solo quando è libero. Test in Task 4.

---

### Task 1: Schede delle sessioni

**File:** `protocollo` (`Scheda`, `Evento::Scheda`), nuovo `custode/src/schede.rs`, `server.rs`, `stato_file.rs`.

**Interfacce:** `Scheda { compito, attivita, consiglio: String, tag: Vec<String>, ultimo_prompt, ultimo_strumento: String }`; `Schede::{aggiorna(id, parziale) -> Scheda, dagli_hook(id, evento) -> Option<Scheda>, togli(id)}`.

- [ ] Test `scheda_dal_coordinatore` (campi ripuliti e limitati, tag unici ≤ 8), `scheda_dagli_hook` (ultimo prompt e strumento), d'integrazione `schede_salvate_e_mandate` (riavvio e Iscriviti).
- [ ] Commit.

### Task 2: Sessione coordinatore e i suoi strumenti

**File:** `protocollo` (`Richiesta::{Coordinatore, Strumento, InviaProposta, ScartaProposta}`, `Evento::{EsitoStrumento, Proposta, PropostaChiusa}`, `Info.{coordinatore, sola_lettura}`), `custode/src/{server.rs, sessione.rs, strumenti.rs}`.

- [ ] Test d'integrazione `coordinatore_avviato_e_fermato`, `strumento_solo_dal_coordinatore`, `proposta_parte_col_clic`, `proposta_non_scrive_con_richiesta_aperta`, `apri_in_sola_lettura`, `apri_in_scrittura_chiede`.
- [ ] Commit.

### Task 3: `regia mcp` per coordinatore e discussioni

**File:** `custode/src/mcp.rs`, `bin/regia.rs`, `hook.rs` (permessi degli strumenti).

- [ ] Test `strumenti_del_coordinatore` (elenco), `strumenti_delle_sessioni`, d'integrazione `regia_mcp_strumento_dal_vero`.
- [ ] Commit.

### Task 4: Avvisi al coordinatore

**File:** nuovo `custode/src/avvisi.rs`, `lib.rs`, `protocollo` (`Richiesta::FileSalvato`).

- [ ] Test `avvisi_raggruppati_ogni_due_minuti`, `avvisi_solo_se_libero`, `niente_avvisi_senza_coordinatore`, d'integrazione `avviso_arriva_al_coordinatore`.
- [ ] Commit.

### Task 5: Discussioni fra sessioni

**File:** nuovo `custode/src/discussioni.rs`, `server.rs`, `protocollo` (`InfoDiscussione`, eventi, `Richiesta::{ConfermaDiscussione, ChiudiDiscussione}`).

- [ ] Test `discussione_da_confermare`, `domande_seguenti_senza_conferma`, `niente_giri`, `chiusura_sblocca_chi_aspetta`, d'integrazione `discussione_a_tre`.
- [ ] Commit.

### Task 6: La finestra

**File:** `finestra/src/{main.rs, coordinatore_vista.rs, impostazioni.rs, richieste.rs, mosaico_vista.rs, sovrapposta.rs}`.

- [ ] Test puri: `filtro_per_tag`, `ordine_discussioni` (gruppi affiancati, chi chiede al centro), `da_fare_in_corso_e_standby`.
- [ ] Fascia del coordinatore con tastiera e tag, consiglio nella tessera, proposte con Invia/Scarta, conferma e chiusura delle discussioni, segno animato, impostazioni (coordinatore, voce), avviso dopo un salvataggio. Foto. Commit.

### Task 7: Prova vera e resoconto

- [ ] Coordinatore Claude vero e tre sessioni: elenco, scheda, proposta, discussione a tre. Coordinatore Codex: avvio e uno strumento.
- [ ] `docs/prove/tappa-4.md`, Codex un passaggio, correzioni, commit.
