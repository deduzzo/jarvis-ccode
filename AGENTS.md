# Regole per chi lavora al progetto

- Parla e scrivi in italiano, con gli accenti giusti.
- **Changelog**: a ogni funzione nuova, miglioramento o correzione aggiungi una voce in
  `CHANGELOG.md` sotto `## [Unreleased]`, nello stesso commit del codice, nella sezione
  `### Novità`, `### Miglioramenti` o `### Correzioni`. Una riga `- testo` scritta per chi usa
  l'app. Non rinominare `[Unreleased]` a mano: versione, data e ora le scrive
  `crates/finestra/rilascia.sh`, che si rifiuta di pubblicare senza voci.
- Ogni rilascio passa da `crates/finestra/rilascia.sh X.Y.Z`: prova tutto, impacchetta e pubblica
  su GitHub i file che l'aggiornamento automatico cerca.
- I test non devono mai toccare i dati, i diari o le impostazioni dell'utente: cartelle
  temporanee, `REGIA_DATI`, `REGIA_DIARI`, `--dati`.
