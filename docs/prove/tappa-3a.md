# Tappa 3a «Mockup» — prove

Prove del 2026-12-19 su Mac con Claude Code 2.1.353, custode e finestra in release. Le
cartelle sono sotto `progetto-prova`, già fidata; nessuna impostazione dell'utente è stata toccata.

## Ciclo completo con due sessioni Claude vere

Due sessioni (`vetrina`, `cassa`) avviate dal custode con `--programma-prova`: lo stesso `claude`
con gli argomenti di Regia (impostazioni, server MCP `regia mcp`, istruzioni) e
`--permission-mode acceptEdits`, così le pagine si scrivono senza permessi da approvare. Le
risposte sono passate dalla porta comandi, la stessa dei pulsanti del pannello.

| Passo | Esito |
|---|---|
| Compito: crea le pagine e mostrale con `mostra_mockup` | entrambe chiamano lo strumento senza chiedere permesso; Regia apre il mockup 1 (cassa, una variante) e il 2 (vetrina, «A — compatta» e «B — ariosa»), con indirizzi `file://` nella cartella della sessione |
| Attesa | nel terminale «Calling regia… In attesa della risposta dell'utente in Regia», con l'avanzamento ogni 20 s; nessun limite di tempo |
| Cassa: «Approva» | Claude: «Hai approvato lo scontrino così com'è…» |
| Vetrina: «Chiedi modifica» su B, «prezzo in grande verde scuro e pulsante Aggiungi al carrello» | Claude modifica `b.html` (prezzo 34 px `#1f5a32`, 4 pulsanti) e **rimostra il mockup** (numero 3) con la domanda aggiornata |
| Vetrina: «Approva» B | Claude chiude riassumendo le modifiche |

È il criterio della tappa: due sessioni completano un ciclo di mockup, modifica compresa.

## Pannello (foto interne della finestra)

- Mockup in vista: testa con «Mockup di vetrina» e la domanda; schede delle varianti; indirizzo;
  Telefono / Tablet / Desktop; la pagina; il campo del commento; «Chiedi modifica» (spento
  senza commento), «Rimanda», «Approva «Compatta»».
- Telefono: la pagina a 390 px al centro. Con un commento scritto «Chiedi modifica» si accende.
- Risposte date: il pannello si chiude e «Da fare» sparisce.
- Mockup non aperto: «◆ mockup da vedere» nella tessera e «Da fare (1)».
- Le foto di GPUI non contengono la vista web (è una vista nativa): che la pagina sia caricata lo
  dice il registro del server locale (`GET /a.html 200`). **Da vedere all'utente**: la pagina
  dentro il pannello, i clic sulle schede e sui pulsanti, Esc e clic fuori.

## Sicurezza della vista web, dal vero

Pagina locale con immagini e `fetch` verso 127.0.0.1, verso l'indirizzo di rete del Mac e con
tentativi di aggiramento (`http://localhost:1@ESTERNO/`, `http://127.0.0.1:8773@ESTERNO/`,
`http://[::1]@ESTERNO/`). Al server sono arrivate solo le richieste locali: le altre sono
bloccate dalle regole di contenuto (WKContentRuleList). La prima versione delle regole non si
compilava (WebKit non ammette `|`): la pagina allora non si caricava affatto, come voluto.

## Revisioni

- Codex (un passaggio) sul canale del mockup: corretti l'annullamento subito dopo la chiamata, la
  risposta scritta dopo l'annullamento, la chiamata senza risposta col custode irraggiungibile
  (test `regia_mcp_annullato_subito`, `regia_mcp_senza_custode_risponde`), la versione del
  protocollo MCP (`inizializza`), il mockup registrato dopo l'uscita della sessione e la chiusura
  pubblicata prima dell'apertura. Minori lasciati: doppio `MockupAperto` alla riconnessione (la
  finestra lo scarta), `regia mcp` bloccato se nessuno legge la sua uscita, richieste JSON-RPC
  malformate accettate.
- Revisione di sicurezza automatica: risorse non locali e regole non ancorate, entrambe corrette.

## Decisioni

- Il mockup non si apre da solo: un pannello che compare mentre si scrive ruberebbe i tasti.
- `mostra_mockup` è consentito nelle impostazioni di sessione di Regia: mostrare una pagina
  locale non fa nulla da sé, decide l'utente nel pannello.
- Indirizzo esterno nella vista web: bloccato e segnalato nel pannello, senza proposta di aprirlo
  nel browser.
