# Regia tappa 5 «Rifiniture» — piano

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** pulizia Docker, temi, effetto retrò, dettatura e conferma di ⌘Q, ciascuna a sé.

**Architecture:** il custode elenca e rimuove i residui Docker e manda i colori ANSI come
indici; la finestra applica tema ed effetti con gli elementi di GPUI e scrive `/voice`.

**Tech Stack:** Rust, GPUI 0.3, alacritty_terminal 0.26, `toml`.

**Spec:** `docs/superpowers/specs/2026-12-20-regia-rifiniture-design.md`

## Global Constraints

- Docker: solo risorse con `com.docker.compose.project=regia-<id>` di sessioni né aperte né in standby; mai senza conferma.
- Nessun codice GPL; nessun valore copiato da cool-retro-term.
- `/voice` solo con la sessione che aspetta un prompt, senza richieste né bozza.
- Nessun test modifica `~/.claude/settings.json`.

## Review Focus

1. Un volume di una sessione in standby elencato o rimosso: mai. Test in Task 1.
2. Una voce Docker che cambia fra elenco e rimozione (sessione riaperta): saltata. Test in Task 1.
3. Un tema TOML rotto o incompleto: l'app parte con «Notte» e lo dice. Test in Task 2.
4. Colori ANSI indicizzati e colori RGB espliciti: solo i primi cambiano con il tema. Test in Task 2.
5. `/voice` con testo non inviato nella sessione: non scritto. Test in Task 4.

---

### Task 1: Pulizia Docker

**File:** nuovo `custode/src/pulizia.rs`, `server.rs`, `protocollo` (`Richiesta::{ResiduiDocker, RimuoviDocker}`, `Evento::ResiduiDocker`), `finestra/src/pulizia_vista.rs`.

**Interfacce:** `Residuo { tipo: TipoResiduo (Container{attivo}|Rete|Volume|Immagine), id, nome, progetto, sessione: u64 }`; `pulizia::residui(righe: &str, tipo, vive: &HashSet<u64>) -> Vec<Residuo>` (parsing puro dell'uscita di `docker … --format`).

- [ ] Test `residui_solo_di_sessioni_chiuse` (standby e aperte escluse, senza etichetta escluse), `rimozione_ricontrolla` (sessione riaperta fra elenco e rimozione: saltata), `docker_assente`.
- [ ] Pannello nella finestra con caselle, avviso per i volumi, conferma col conto. Foto. Commit.

### Task 2: Temi

**File:** nuovo `finestra/src/temi.rs`, `custode/src/sessione.rs` (indici ANSI), `protocollo` (`Tratto` con colori indicizzati), `impostazioni.rs`, `pannello.rs`, `main.rs`.

- [ ] Test `tema_toml_rotto_si_ignora`, `quattro_temi_propri`, `ansi_indicizzati_col_tema` (RGB esplicito invariato).
- [ ] Voce «Tema» nelle impostazioni; colori dell'interfaccia dal tema. Foto con «Carta» e «Fosforo». Commit.

### Task 3: Effetto retrò

**File:** nuovo `finestra/src/retro.rs` (immagini generate e profili), `main.rs`, `impostazioni.rs`, `pannello.rs`.

- [ ] Test puri `scanline_generate`, `profili_validi`, `retro_spento_in_standby_e_lento_se_piccola`.
- [ ] Voci «Effetto retrò» (spento/attiva/tutte) e «Profilo». Misura del costo con 10 tessere (`REGIA_FOTOGRAMMI`). Foto. Commit.

### Task 4: Dettatura e ⌘Q

**File:** `finestra/src/main.rs`, `protocollo` (`Richiesta::Dettatura { id }`), `custode/src/server.rs`.

- [ ] Test d'integrazione `dettatura_solo_se_libera` (bozza, richiesta aperta: rifiutata), `dettatura_senza_sox_spiega`.
- [ ] ⌃⌥D e voce di menu; ⌘Q con editor modificato chiede come ⌘W. Commit.

### Task 5: Prova e resoconto

- [ ] Prova vera: container di prova `regia-<id>` creati e rimossi dal pannello; temi e retrò con sessioni Claude vere; `/voice` in una sessione.
- [ ] `docs/prove/tappa-5.md`, Codex un passaggio, correzioni, commit.
