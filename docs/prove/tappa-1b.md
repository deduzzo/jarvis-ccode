# Tappa 1b — Barra del titolo e appesi: esiti delle prove

Prova del 2026-12-19 con Claude Code 2.1.353 in modalità auto, tre sessioni `claude` vere
(`progetto-prova/s01..s03`), custode e finestra in release.

| Prova | Esito |
|---|---|
| Sottoagenti nel titolo | ✅ s01 ha lanciato tre Explore in background: titolo «s01 (+3)» mentre lavoravano, «s01» quando hanno finito. |
| CPU e memoria | ✅ Valori accanto alle icone in ogni barra (claude con i suoi server MCP: 440–560 MB, CPU 0–17 %). Con un ciclo di prova la CPU sale a 100 % in colore caldo. |
| Docker | ✅ Un container `alpine` (già presente sul Mac, nessun download) con l'etichetta del progetto Compose `regia-3`: la balena compare nella barra di s03 entro 5 s. |
| Processo orfano | ✅ In s02 `sh -c 'sleep 600 & sleep 12'`: dopo 12 s `sleep` passa a launchd. Due minuti dopo, a sessione ferma sul prompt, il coordinatore scrive «Regia: risultano ancora attivi, forse dimenticati: processo 72917 (sleep). Se non servono più chiudili; …». Claude lo chiude da sé e lo dice in una riga. |
| Verifica | ✅ Due minuti dopo il processo non c'è più: nessun avviso. |

## Non provato dal vero

- La segnalazione «rimasti dopo la verifica» (⚠ nella barra): provata solo nei test
  (`coordinatore_chiede_e_verifica`, `verifica_dopo_due_minuti`), perché Claude ha chiuso il processo.
- Un sottoagente appeso per 15 minuti: provato solo nei test, con i tempi accorciati.

## Revisione

Codex, un passaggio, sul coordinatore: 14 rilievi; otto corretti con test (invio ricontrollato
dopo i 400 ms con il testo cancellato se qualcosa cambia, fermo per cliente, bozza di una persona
che blocca fino al prossimo prompt, padre nell'albero contro i pid riusati, consegna fuori dal
filo delle misure, verifica solo al prompt, attesa continua di 15 minuti, tetto ai sottoagenti),
gli altri motivati nel registro. Dalla revisione automatica di sicurezza: nomi dei processi e
agent_id entrano nel messaggio solo se fatti di lettere, cifre e `._-`.
