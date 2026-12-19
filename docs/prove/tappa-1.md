# Tappa 1 — Mosaico: esiti delle prove

Prova del 2026-12-19 con Claude Code 2.1.353, su `target/Regia.app` (custode, finestra e
comando `regia`), dieci sessioni `claude` vere in dieci cartelle di prova.

## Che cosa funziona

| Prova | Esito |
|---|---|
| Dieci sessioni aperte con `regia apri`, tutte nel mosaico | ✅ Tutte «aspetta un prompt» appena partite: gli hook arrivano dal primo istante. |
| Ciclo degli stati | ✅ Prompt → «in produzione» → «aspetta un prompt», con la risposta giusta nella tessera. |
| «Aspetta te» | ✅ Con una domanda (AskUserQuestion: in modalità auto i comandi innocui non chiedono permessi). Risposta data a mano nel terminale → «in produzione» → «aspetta un prompt» (dopo la correzione 1). |
| Tessera ferma | ✅ Scrivendo in s03 senza inviare, s05 è passata da «in produzione» ad «aspetta un prompt» e il mosaico si è ridisposto: s03 non si è mossa di un pixel. |
| `kill -9` della finestra e riapertura | ✅ Dieci sessioni vive, contenuti e stati identici. |
| Arresto del custode e ripartenza | ✅ Le conversazioni riprendono con `--resume`, con la storia (dopo la correzione 2). La finestra si accorge della caduta e riavvia il custode da sola. |
| Un solo custode | ✅ Un secondo avvio trova il lucchetto e si rifiuta («custode già in esecuzione»). |
| Cmd+W | ✅ La prima pressione chiede conferma nella tessera, la seconda chiude; Esc annulla. |
| Testo con accenti e ideogrammi | ✅ `echo città perché 界AB` arriva intatto. |

## Difetti trovati con le sessioni vere (corretti, con test)

1. **Domanda contata due volte.** In modalità auto una domanda arriva come PreToolUse *e* come
   PermissionRequest; dopo la risposta il suo input contiene le risposte, quindi la richiesta di
   permesso non si chiudeva e la tessera restava «aspetta te». Ora la domanda conta solo per id.
   Test `domanda_con_richiesta_di_permesso`.
2. **Sessioni mai usate perse al riavvio.** Claude non salva una conversazione senza messaggi:
   `--resume` falliva e la sessione spariva (6 su 10). Ora il custode riprende solo le
   conversazioni salvate in `~/.claude/projects` e riapre le altre con `--session-id` e lo stesso
   uuid. Test `sessione_mai_usata_riparte_con_lo_stesso_id`.
3. **SIGTERM non chiudeva le sessioni.** Il custode moriva subito; i processi `claude` restavano
   vivi qualche istante e una ripresa immediata li avrebbe trovati sulla stessa conversazione.
   Ora SIGTERM, SIGINT e SIGHUP passano da `ferma`: chiusura gentile, attesa fino a 3 s, poi
   SIGKILL. Test `sigterm_chiude_le_sessioni`.

## Misure (`spike/misura.sh`, dieci sessioni)

| | A riposo | Con due-tre sessioni al lavoro |
|---|---|---|
| Custode | 23 MB, CPU 0,1 % | 27 MB, CPU 0,1 % |
| Finestra | 161 MB, CPU 0,4 % | 189 MB, CPU 3–9 % |
| `claude` (10) | 786 MB, media 78 MB | 799 MB |
| Server MCP e altri figli | 51 processi, RSS 5072 MB (≈ 507 MB a sessione) | 53 processi, 5076 MB |
| Memoria libera del sistema | 69 %, nessuno swap | 68 %, nessuno swap |

Le cinque sessioni al lavoro insieme previste dal piano non si sono potute ottenere dalla
finestra: i racconti di prova finiscono in circa 20 s, meno del tempo per avviarne cinque. La
misura con carico pieno si fa con le 30 sessioni all'inizio della tappa 2.

La finestra pesa il doppio della prova della tappa 0 (78 MB): cache dei glifi per dieci
terminali veri e righe pronte in cache. Da ricontrollare con 30 sessioni.

## Limiti noti

- Il pulsante per rispondere ai permessi dalla tessera arriva nella tappa 2: ora si risponde nel terminale.
- Selezione con caratteri larghi o combinanti: il punto sotto il mouse può cadere un carattere più in là.
- La copia spezza le righe lunghe andate a capo da sole.
- Code della finestra senza limite: da misurare con 30 sessioni.
- Nelle tessere strette, una shell con prompt elaborato (p10k) lascia prompt doppi a ogni ridimensionamento: lo fa la shell, Claude Code non ne risente.
- Il controllo dei mittenti del socket ferma gli errori, non un processo dello stesso utente che si sganci di proposito.
