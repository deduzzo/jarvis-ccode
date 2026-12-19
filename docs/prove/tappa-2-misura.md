# Tappa 2 — Misura con 30 sessioni Claude vere

Prova del 2026-12-19 su Mac con 32 GB, Claude Code 2.1.353, custode del bundle in release.
Sessioni aperte a gruppi di 5 in `progetto-prova/s01..s30`, senza prompt (nessun consumo di
token), con i server MCP dell'utente. Impronta = memoria fisica dell'albero di processi di ogni
sessione, come la misura il custode.

| Sessioni | Al prompt | Impronta sommata | Per sessione | Memoria del sistema (compressa) | Libera |
|---|---|---|---|---|---|
| 0 | — | — | — | 19,4 GB (5,1) | 74 % |
| 5 | 5 | 2,5 GB | 496 MB | 19,8 GB (5,7) | 72 % |
| 10 | 10 | 4,9 GB | 490 MB | 19,7 GB (6,1) | 70 % |
| 15 | 15 | 7,1 GB | 471 MB | 20,6 GB (7,3) | 66 % |
| 20 | 20 | 9,4 GB | 472 MB | 21,3 GB (8,5) | 62 % |
| 25 | 25 | 11,8 GB | 472 MB | 22,3 GB (10,2) | 56 % |
| 30 | 30 | 14,0 GB | 465 MB | 23,4 GB (12,1) | 49 % |

A regime: impronta fra 448 e 490 MB per sessione, 13,6 GB in tutto.

**Esito: 30 sessioni stanno nei 32 GB**, con metà della memoria ancora libera; il sistema
comprime le pagine delle sessioni ferme (+7 GB di memoria compressa).

## Chiusura di 10 sessioni

Chiuderne 10 ha liberato circa 3,6 GB di memoria usata (≈ 360 MB a sessione): è l'ordine di
grandezza che lo standby può recuperare.

La prova ha trovato un difetto: le sessioni chiuse restavano nell'elenco, con `claude` bloccato in
uscita (stato «E»). Alla chiusura il custode smetteva di leggere il terminale, e Claude, che uscendo
ripristina lo schermo, restava fermo a scrivere. Corretto: si chiude con SIGHUP al gruppo della
sessione continuando a leggere, poi SIGKILL dopo 3 s; test `chiusura_con_tanto_output_finale`.
Ripetuto con 3 sessioni vere: chiuse in meno di 2 s, nessun processo rimasto.
