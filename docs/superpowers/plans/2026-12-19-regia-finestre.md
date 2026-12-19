# Regia tappa 3b «Finestre» — piano di realizzazione

> **Per chi esegue:** superpowers:executing-plans (in linea), un task alla volta, test prima del codice.

**Obiettivo:** ⌘+clic sul testo di un terminale apre l'editor (file), l'anteprima (immagine) o un
terminale libero (comando già scritto, parte con l'Invio dell'utente), sopra il mosaico.

**Architettura:** il riconoscimento del bersaglio è puro (`finestra/src/bersaglio.rs`); il
terminale libero è una sessione del custode con `libera: true` (shell di login, fuori da pila,
standby e stato); la finestra disegna le tre finestre sovrapposte come il mockup, una per volta.

**Tecnologie:** Rust, GPUI 0.3, gpui-component 1.0 (editor), zsh (`print -z`).

**Spec:** `docs/superpowers/specs/2026-12-19-regia-finestre-design.md`

## Vincoli globali

- Solo file dentro la cartella della sessione (percorsi canonici); editor solo testo UTF-8 ≤ 2 MB.
- Il comando del terminale libero non parte mai senza l'Invio dell'utente; nulla del terminale
  libero va su disco, nei registri o allo stato.
- Una finestra sovrapposta per volta; mentre è aperta nessun tasto va ai terminali del mosaico.
- Commit e push dopo ogni task, con le righe di attribuzione.

## Punti da verificare

1. Percorso con `..` o collegamento che esce dalla cartella: niente editor. Test in Task 2.
2. File cambiato sul disco mentre è aperto: il salvataggio non lo sovrascrive in silenzio. Test in Task 4.
3. Comando con a capo o caratteri di controllo: ripulito, mai eseguito da solo. Test in Task 2 e 3.
4. Terminale libero quando la sessione d'origine esce: resta suo, si chiude solo con ⌘W o uscita della shell. Test in Task 3.
5. Link esterno di un mockup: si apre nel browser solo con il clic dell'utente e solo se http(s). Test in Task 1.

---

### Task 1: «Apri nel browser» per i link bloccati del mockup

**File:** `finestra/src/mockup.rs` (`apribile_nel_browser(url) -> bool`), `pannello_mockup.rs`, `vista_web.rs`.

- [ ] Test `apribile_nel_browser`: http/https sì; file, javascript, data, controllo/spazi, vuoto no.
- [ ] Pulsante accanto a «Bloccato: …»; il clic apre con `NSWorkspace openURL`. Commit.

### Task 2: Bersaglio sotto il clic

**File:** nuovo `finestra/src/bersaglio.rs`.

**Interfacce:** `enum Bersaglio { File { percorso: PathBuf, riga: Option<u32> }, Immagine(PathBuf), Comando(String) }`; `bersaglio(riga: &str, col: usize, cartella: &Path) -> Option<Bersaglio>`.

- [ ] Test `percorso_relativo_e_assoluto`, `riga_in_coda`, `immagini`, `fuori_dalla_cartella`, `comando_dalla_riga` (toglie `$ `, `❯ `, `Bash(`…`)`, `⏺`; vuoto → None), `comando_ripulito`.
- [ ] Commit.

### Task 3: Terminale libero nel custode

**File:** `protocollo` (`Info.libera`, `Richiesta::ApriLibero { da, comando }`), `custode/src/{server.rs,sessione.rs,lib.rs,stato_file.rs}`.

- [ ] Test d'integrazione `terminale_libero_comando_scritto_non_eseguito` (zsh con HOME di prova: il comando compare, l'uscita no; dopo l'Invio sì), `terminale_libero_non_salvato`, `terminale_libero_fuori_dalla_pila`, `terminale_libero_sopravvive_alla_sessione`.
- [ ] Commit.

### Task 4: Finestre sovrapposte nella finestra

**File:** nuovi `finestra/src/{editor.rs,sovrapposta.rs}`; `main.rs`, `Cargo.toml` (gpui-component).

- [ ] Test puri `editor.rs`: `salva_se_non_cambiato` (impronta di lettura; cambiato → errore), `solo_testo_piccolo`.
- [ ] ⌘+clic → bersaglio → editor (numeri di riga, ricerca, ⌘S, conferma se non salvato), immagine, terminale libero (tasti alla sessione libera, ⌘W la chiude). Prova visiva. Commit.

### Task 5: Prova vera e resoconto

- [ ] Sessione Claude vera: ⌘+clic su file, immagine, comando (azioni dell'utente dove servono clic veri; dal codice le stesse azioni dove la finestra non è visibile).
- [ ] `docs/prove/tappa-3b.md`, revisione finale, commit.
