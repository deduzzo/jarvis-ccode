# Regia tappa 3a «Mockup» — piano di realizzazione

> **Per chi esegue:** superpowers:executing-plans (in linea), un task alla volta, test prima del codice.

**Obiettivo:** una sessione chiama `mostra_mockup`, Regia mostra le varianti in una vista web
sopra il mosaico, l'utente approva, chiede una modifica o rimanda, e l'esito torna alla sessione.

**Architettura:** `regia mcp` (server MCP su stdio, avviato da Claude Code grazie a
`--mcp-config`) inoltra la chiamata alla porta dei segnali col segreto della sessione e aspetta;
il custode tiene i mockup (`mockup.rs`, puro) e accetta le risposte solo dalla porta comandi; la
finestra apre un pannello con una WKWebView (codice della prova della tappa 0).

**Tecnologie:** Rust, GPUI 0.3, objc2 (WKWebView), MCP 2025-06-18 su stdio (JSON-RPC 2.0).

**Spec:** `docs/superpowers/specs/2026-12-19-regia-mockup-design.md`

## Vincoli globali

- Risposte ai mockup solo dalla porta comandi; la porta dei segnali apre e aspetta, mai risponde.
- Indirizzi: `http://localhost|127.0.0.1|[::1]` (ogni porta) e `file://` dentro la cartella della
  sessione; controllati nel custode e nella vista web.
- Testo dalla sessione (domanda, nomi) e commento dell'utente ripuliti dai caratteri di controllo.
- Nessuna scadenza; un mockup si chiude quando l'utente risponde, la sessione esce o la chiamata
  si interrompe (connessione chiusa): in quel caso nessuna consegna.
- Sessione con un mockup aperto: mai in pila né in standby.
- Commit e push dopo ogni task, con le righe di attribuzione.

## Punti da verificare

1. Risposta a un mockup la cui chiamata si è interrotta: rifiutata. Test in Task 1.
2. URL con `..` o collegamenti che escono dalla cartella della sessione: rifiutato. Test in Task 1.
3. `regia mcp` riceve richieste MCP sconosciute o malformate: errore JSON-RPC, non si chiude. Test in Task 2.
4. Il pannello aperto non ruba tasti al terminale dopo la chiusura (Esc). Prova visiva in Task 3.
5. Due sessioni con un mockup ciascuna: le risposte vanno alla sessione giusta. Test in Task 1.

---

### Task 1: Mockup nel custode

**File:** nuovo `crates/custode/src/mockup.rs`; `protocollo/src/lib.rs`, `custode/src/{server.rs,lib.rs,sessione.rs}`; test in `custode/tests/custode.rs`.

**Interfacce prodotte:**
- `protocollo::Variante{nome, url}`, `protocollo::EsitoMockup::{Approvato{variante}, Modifica{variante, commento}, Rimandato}`
- `Richiesta::Mockup{id, segreto, varianti: Vec<Variante>, domanda}` (segnali) → `Evento::RispostaMockup{esito: Result<EsitoMockup, String>}`
- `Richiesta::RispondiMockup{mockup: u64, esito: EsitoMockup}` (comandi)
- `Evento::MockupAperto{info: InfoMockup{mockup, id, domanda, varianti}}`, `Evento::MockupChiuso{mockup, risposto: bool}`
- `mockup::ammesso(url: &str, cartella: &Path) -> Result<(), String>`; `mockup::Registro::{apri, rispondi, chiudi, di_sessione, info}`

- [ ] Test puri: `indirizzi_ammessi` (localhost con porta, 127.0.0.1, [::1], file dentro; rifiutati https esterno, file fuori, `..`, localhost.example.com), `una_sola_risposta_al_mockup`, `domanda_ripulita`.
- [ ] Test d'integrazione: `mockup_approvato`, `mockup_con_modifica`, `chiamata_interrotta_niente_consegna`, `mockup_dalla_porta_segnali_non_si_risponde`, `due_sessioni_due_mockup`, `con_un_mockup_non_va_nella_pila`, `url_non_ammesso_spiegato`.
- [ ] Il custode avvia `claude` con `--mcp-config` (server `regia` = `<regia> mcp`) e `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS=0`.
- [ ] Commit «feat(custode): mockup con una sola risposta dalla finestra».

### Task 2: `regia mcp`

**File:** nuovo `crates/custode/src/mcp.rs` (puro: messaggi), `custode/src/bin/regia.rs`.

**Interfacce prodotte:** `mcp::risposta(richiesta: &Value) -> Azione::{Rispondi(Value), Chiama{id, varianti, domanda, avanzamento}, Niente}`; `mcp::esito(id, Result<EsitoMockup,String>) -> Value`.

- [ ] Test puri: `inizializza`, `elenca_mostra_mockup`, `chiamata_valida`, `metodo_sconosciuto_errore`, `notifiche_senza_risposta`, `esito_in_testo`.
- [ ] Test d'integrazione: `regia_mcp_dal_vero` (processo `regia mcp` con stdin/stdout: initialize, tools/list, tools/call; la finestra approva; risposta con l'esito; notifica di avanzamento se c'è un `progressToken`).
- [ ] Commit «feat: server MCP mostra_mockup».

### Task 3: Finestra del mockup

**File:** nuovo `crates/finestra/src/{vista_web.rs,mockup.rs}`; `finestra/src/main.rs`, `finestra/Cargo.toml`.

- [ ] Test puri (`mockup.rs`): `mockup_della_finestra` (aperto, chiuso, scollegato, da vedere), `misure_delle_viste`, `vista_web_solo_locali` (stesso controllo del custode).
- [ ] Pannello sopra il mosaico: schede delle varianti, telefono/tablet/desktop, la vista web, la domanda, «Approva», «Chiedi modifica» (campo di testo), «Rimanda»; Esc o clic fuori chiude senza rispondere e la tessera mostra «◆ mockup da vedere»; voce in «Da fare».
- [ ] Prova visiva con le foto. Commit «feat(finestra): pannello del mockup».

### Task 4: Prova vera e resoconto

- [ ] Due sessioni Claude in `progetto-prova`, ciascuna con una pagina locale: mostra, «Chiedi modifica», nuova versione, «Approva».
- [ ] `docs/prove/tappa-3a.md`. Commit.
