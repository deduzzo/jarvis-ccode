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

## Decisioni prese durante la tappa

- Task 2: Ruling: «docker_assente» è un test unitario di progetti_docker con un percorso inesistente, e nei test d'integrazione docker è None — costo: nessuno.
- Task 3: Ruling: Cercatore::passo riceve anche la funzione che interroga il kernel, i sottoagenti aperti e se la sessione aspetta un prompt (il brief diceva «albero_visto, vivi») — così è un test puro senza processi veri; un processo orfano riconosciuto anche dall'istante di avvio, contro il riuso dei pid — costo: nessuno, interfaccia interna.
- Task 4: Ruling: i test unitari del coordinatore sono stati scritti insieme al modulo (non visti fallire prima); il test d'integrazione coordinatore_chiede_e_verifica non compilava prima dei collegamenti (RED) — costo: un test unitario che passa per caso; mitigato dalla revisione di Codex.
- Task 4: Ruling: tempi del coordinatore in Config::tempi (Tempi, predefiniti 120 s / 15 min / 120 s / giro 5 s) per poter provare il ciclo vero in pochi secondi — costo: nessuno.
- Task 4: Ruling: richiesta Coordinatore{attivo} oltre a Ferma: l'impostazione vive nella finestra ma la usa il custode; vera finché la finestra non dice altro — costo: senza finestra il coordinatore resta acceso (come da impostazione predefinita).
- Task 4: Ruling: il fermo di un cliente si toglie quando quel cliente si scollega — una finestra morta non blocca il coordinatore per sempre.
- Task 4: Ruling: i sottoagenti nel messaggio sono indicati con il loro agent_id (gli hook non danno una descrizione stabile) — costo: messaggio meno leggibile per Claude, che però conosce i suoi id.
- Task 4: Ruling: Codex 5 (appesi non riletti alla consegna) — la consegna parte subito dopo la decisione, fuori dal filo; un processo morto fra i due resta nominato in un messaggio che chiede solo di controllare — costo: un messaggio con una voce già sparita.
- Task 4: Ruling: Codex 6 (pausa aggirata da insiemi che cambiano) — dopo la verifica i rimasti non si chiedono più (rinunciati), e nessuna richiesta parte durante una verifica — costo: al più una seconda richiesta per lo stesso elemento se sparisce e ricompare con lo stesso pid entro 30 minuti.
- Task 4: Ruling: Codex 10 (demoni lanciati apposta) — per progetto si chiede a Claude, che li lascia e lo dice; poi non si chiede più — costo: una richiesta per ogni server avviato apposta.
- Task 4: Ruling: Codex 12 (consegna fallita registrata come riuscita) — tasti() fallisce solo se il ciclo della PTY è finito, cioè se la sessione è uscita, e allora il coordinatore la dimentica — costo: nessuno.
- Task 4: Ruling: Codex 14 (patch isolato non compila) — il diff mostrato escludeva la finestra, che nel commit c'è — costo: nessuno.
- Task 5: Ruling: icone ⚙ CPU, ▦ memoria, 🐳 Docker, ⚠ appesi rimasti; in tessere strette (< 300 px) o ridotte al titolo solo i valori caldi — costo: estetica da rivedere con l'utente.
- Task 5: Ruling: prova visiva fatta (agenti (+3), CPU 100% in colore caldo, memoria); Docker non provato a vista per non avviare container sul Mac dell'utente — costo: l'icona Docker è vista solo dai test.
- Task 5: Ruling: niente seconda revisione Codex sulla barra (solo disegno, nessun rischio): la regola è un passaggio per le parti delicate, già speso sul coordinatore — costo: nessuno.
- Final: Ruling: declined — background_tasks/agent_id negli hook: verificati dal vero (s01 (+3) e ritorno a 0) — costo: nessuno.
- Final: Ruling: declined — raffica di ~600 caratteri e 0x7f nel campo di Claude: la richiesta vera è arrivata intera e inviata (s02); 0x7f non provato dal vero — costo: un residuo di testo nella riga se l'annullamento scatta.
- Final: Ruling: declined — COMPOSE_PROJECT_NAME=regia-<id> nelle sessioni cambia i nomi dei progetti Compose dell'utente; da rivedere con l'utente — costo: container con nomi diversi da quelli fuori da Regia.

## Rinviati (minori)

- 3 la cancellazione dopo un invio annullato può mangiare tasti dell'utente arrivati nei 400 ms.
- 4 controllo e invio non atomici rispetto a un dialogo che compare nei 400 ms (verificare la riga del prompt sullo schermo).
- 5 CPU a 0 % per un secondo quando muore un figlio con molta CPU (delta per pid).
- 6 Stop con un sottoagente in background conserva anche id fantasma (guardare status running).
- 7 si può chiedere di chiudere un sottoagente in background che lavora davvero da più di 15 minuti.
- 8 doc-comment di uscita() spostato sopra occupata().
- 9 docker ps con output oltre 64 KB va in tempo scaduto (leggere lo stdout prima di aspettare).
- 10 albero() costa una scansione del kernel per nodo (proc_listallpids per giro).
