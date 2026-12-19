# Regia tappa 2 «Richieste» — piano di realizzazione

> **Per chi esegue:** superpowers:executing-plans (in linea), un task alla volta, test prima del codice.

**Obiettivo:** permessi e domande di Claude risolti dalla tessera, elenco «Da fare», striscia delle
risorse, standby dopo 2 ore nella pila con ripresa via `--resume`.

**Architettura:** un nuovo hook `regia attendi` apre una richiesta sulla porta dei segnali e aspetta;
il custode tiene le richieste (`richieste.rs`, puro) e accetta le risposte solo dalla porta comandi.
Lo standby è un secondo stadio della pila: il custode chiude il processo e ricorda la sessione.
Le risorse le misura il filo delle misure.

**Tecnologie:** Rust, GPUI 0.3, alacritty_terminal 0.26, libc (`host_statistics64`, `proc_listallpids`).

**Spec:** `docs/superpowers/specs/2026-12-19-regia-richieste-design.md`

## Vincoli globali

- Nessuna sessione e nessun coordinatore risponde a una richiesta: `RispondiPermesso` e
  `RispondiDomanda` solo dalla porta comandi; la porta dei segnali accetta `Attendi` col segreto.
- Ogni richiesta: id del custode, una sola risposta, scadenza 60 s, annullata se la sessione esce o
  riparte. Senza risposta `regia attendi` non stampa nulla (decide il terminale).
- Testo dalla sessione ripulito dai caratteri di controllo, al più 300 caratteri, mai in un terminale.
- Standby dopo 2 ore nella pila (`Tempi::standby`, impostazione «Ore prima dello standby», 1–24).
- Pila e standby mai con richieste aperte, domande di apertura, sottoagenti, appesi, stato sconosciuto.
- Standby non tocca Docker. Le sessioni in standby sopravvivono al riavvio del custode.
- Commit e push dopo ogni task, con le righe di attribuzione.

## Punti da verificare

1. Una risposta arrivata dopo la scadenza o due volte: rifiutata, nessun effetto. Test in Task 1.
2. La sessione esce mentre `regia attendi` aspetta: l'hook finisce senza decisione. Test in Task 1.
3. L'utente risponde nel terminale: la richiesta si chiude appena la sessione riparte. Test in Task 1.
4. Una sessione in standby che riceve una richiesta di apertura dalla ricerca o da un'altra sessione si
   riprende con lo stesso id. Test in Task 2.
5. Un riavvio del custode non riprende da sole le sessioni in standby. Test in Task 2.

---

### Task 1: Richieste nel custode e `regia attendi`

**File:** nuovo `crates/custode/src/richieste.rs`; `protocollo/src/lib.rs`, `custode/src/{server.rs,hook.rs,lib.rs}`, `custode/src/bin/regia.rs`; test in `custode/tests/custode.rs`.

**Interfacce prodotte:**
- `protocollo::Richiesta::{Attendi{id,segreto,evento}, RispondiPermesso{richiesta:u64, consenti:bool}, RispondiDomanda{richiesta:u64, risposte:Vec<String>}}`
- `protocollo::Evento::{RichiestaAperta{info: InfoRichiesta}, RichiestaChiusa{richiesta:u64}, Decisione{esito: Option<Esito>}}`
- `InfoRichiesta{richiesta, id, aperta_da_s, tipo: TipoRichiesta}`; `TipoRichiesta::{Permesso{strumento, dettaglio}, Domanda{domande: Vec<DomandaClaude{testo, intestazione, opzioni: Vec<String>, multipla: bool}>}}`
- `Esito::{Consenti, Nega, Risposte(Vec<String>)}`
- `richieste::Registro::{apri(sessione, tipo, ora) -> u64, rispondi(n, esito, ora) -> Result<(u64, Esito), String>, scadute(ora) -> Vec<u64>, di_sessione(id) -> Vec<u64>, chiudi(n)}`

- [ ] Test puri in `richieste.rs`: `una_sola_risposta`, `scade_dopo_sessanta_secondi`, `chiude_alla_ripartenza`, `testo_ripulito`.
- [ ] Test d'integrazione: `permesso_consentito_dalla_finestra` (lo stdout di `regia attendi` contiene `"behavior":"allow"`), `permesso_negato`, `nessuna_risposta_nessuna_decisione`, `risposta_dalla_porta_segnali_rifiutata`, `domanda_di_claude_con_risposta` (`updatedInput.answers`), `uscita_della_sessione_chiude_la_richiesta`.
- [ ] Hook: `PermissionRequest` e `PreToolUse` con matcher `AskUserQuestion` aggiungono `regia attendi` (timeout 70 s); gli osservatori restano.
- [ ] Un evento successivo della stessa sessione (`PostToolUse`, `PostToolUseFailure`, `UserPromptSubmit`, `Stop`, `SessionEnd`) chiude le sue richieste aperte e sblocca l'hook senza decisione.
- [ ] Commit «feat(custode): permessi e domande di Claude risolti da Regia».

### Task 2: Standby e ripresa

**File:** `custode/src/pila.rs`, `custode/src/{lib.rs,server.rs,sessione.rs}`, `protocollo/src/lib.rs`.

**Interfacce prodotte:** `Evento::Standby{id, liberati_mb: Option<u32>}`, `Evento::Ripresa{id}`; `Richiesta::OreStandby{ore:u32}`; `Info` ha in più `standby: bool`; `Pila::passo` restituisce `Cambio::{Pila(bool), Standby}`.

- [ ] Test puri: `standby_dopo_due_ore_nella_pila`, `mai_standby_fuori_dalla_pila`.
- [ ] Test d'integrazione: `standby_e_ripresa_stesso_id` (il comando di prova riceve `--resume <uuid>`), `standby_sopravvive_al_riavvio`, `apertura_di_un_progetto_in_standby_lo_riprende`.
- [ ] Commit «feat(custode): standby e ripresa delle sessioni ferme».

### Task 3: Risorse

**File:** nuovo `custode/src/risorse.rs`; `custode/src/lib.rs`, `protocollo/src/lib.rs`.

**Interfacce prodotte:** `Evento::Risorse{memoria_mac_gb, libera_pct, sessioni_mb, mcp_mb, fuori: Vec<(u32 pid, u32 mb)>, liberati_mb}`, mandato ogni 5 s se cambia di oltre 2 %.

- [ ] Test puri: `mcp_sono_i_figli_di_claude`, `fuori_da_regia_esclude_i_discendenti_del_custode`, `da_mandare_solo_se_cambia`.
- [ ] Commit «feat(custode): risorse del Mac e delle sessioni».

### Task 4: Finestra

**File:** `finestra/src/{main.rs,ricerca.rs,impostazioni.rs,pannello.rs}`, nuovo `finestra/src/richieste.rs` (puro).

- [ ] Test puri: `richieste_della_finestra` (aperta, chiusa, scollegato), `da_fare_in_ordine_di_attesa`, `dettaglio_accorciato`.
- [ ] Nella barra del titolo della tessera: permesso «Bash: <dettaglio> Consenti Nega»; domanda: le opzioni della prima domanda come pulsanti (più domande: «Rispondi…» apre l'elenco). Nessun pulsante preselezionato.
- [ ] Barra in alto: «Da fare (N)» apre l'elenco delle richieste (permessi, domande, aperture) dalla più vecchia; striscia delle risorse a destra.
- [ ] Sessioni in standby nella pila con «◌ in standby»; sceglierle le riprende. Impostazione «Ore prima dello standby» (2).
- [ ] Prova visiva con le foto interne. Commit «feat(finestra): richieste, Da fare, risorse e standby».

### Task 5: Prova vera e resoconto

- [ ] Sessione `claude --permission-mode default` (solo per la prova): «Nega» dalla tessera.
- [ ] «Consenti» dalla tessera: lo prova l'utente.
- [ ] Domanda di Claude con risposta dalla tessera.
- [ ] Standby di 5 sessioni vere, tempo accorciato: memoria liberata misurata; ripresa.
- [ ] `docs/prove/tappa-2.md`. Commit.
