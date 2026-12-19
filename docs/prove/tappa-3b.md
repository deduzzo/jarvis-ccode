# Prove della tappa 3b «Finestre» (2026-12-19)

## Automatiche

- `finestra`: `bersaglio` (percorsi relativi e assoluti, `:riga[:colonna]`, immagini, fuori dalla
  cartella anche con `..` e link simbolici, comando ripulito da prompt, `Bash(…)`, controlli e
  bidi), `editor` (salvataggio che non scavalca modifiche sul disco o file spariti, permessi
  conservati, nessun file temporaneo rimasto; solo testo UTF-8 ≤ 2 MB), `link_esterni_nel_browser`
  (solo http(s), niente `@` o `\` prima del percorso, host mostrato intero).
- `custode`: `terminale_libero_comando_scritto_non_eseguito` (zsh vera: i file dell'utente sono
  letti, il comando compare nella riga e parte solo con l'Invio; un a capo nel comando non è un
  Invio), `terminale_libero_non_salvato_ne_in_pila` (fuori da stato e pila, sopravvive alla
  sessione d'origine), `terminale_libero_senza_segreto` (la porta dei segnali lo rifiuta).

## Visive (foto della finestra, ⌘+clic simulato con `REGIA_PROVA_CLIC`)

- `Update(src/main.rs:5)` → editor con colori Rust, numeri di riga, cursore alla riga 5.
- `Salvato logo.png` → anteprima dell'immagine.
- `$ ls -la src` → terminale libero con il prompt vero dell'utente e `ls -la src` scritto, non
  eseguito.
- Link esterno in un mockup → «Bloccato un link a example.com» con «Apri example.com nel browser».

## Da provare a mano (servono clic veri)

- ⌘+clic in una sessione Claude vera su un file citato, su un'immagine e su un comando.
- Nell'editor: scrivere, ⌘S, ⌘F, chiudere con modifiche non salvate (Salva e chiudi / Chiudi
  senza salvare / Annulla), file cambiato sul disco nel frattempo.
- Terminale libero: Invio, ✕ (resta nella pillola in basso a destra), ⌘W (si chiude).
- «Apri … nel browser» in un mockup con un link esterno.
