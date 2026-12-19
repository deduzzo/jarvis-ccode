# Tappa 1c — Progetti, apertura su richiesta e pila: esiti delle prove

Prova del 2026-12-19 con Claude Code 2.1.353 in modalità auto. Custode del bundle in release;
progetti in `progetto-prova/t1c/a` (`negozio`, `magazzino`, `fatture`) e `progetto-prova/t1c/b`
(`fatture`, per avere un nome ambiguo), ciascuno con il suo `REGIA.md`.

| Prova | Esito |
|---|---|
| Ricerca da una parola del REGIA.md | ✅ `regia progetti giacenze` trova «magazzino — Magazzino: Gestione delle scorte…» (la parola sta solo nelle parole chiave). |
| Apertura automatica | ✅ La sessione `claude` in `negozio`, con i comandi spiegati dal prompt di sistema, lancia `regia apri-progetto magazzino --motivo …`: «aperto «magazzino» nella sessione 3 di Regia». |
| Nome ambiguo → domanda | ✅ `regia apri-progetto fatture`: «chiesto all'utente se aprire «fatture»: deciderà dalla finestra di Regia». La domanda arriva alla finestra con il motivo; la risposta «Sì» la chiude e apre la sessione. |
| Pila | ✅ Con l'attesa portata a 1 minuto, le tre sessioni `claude` ferme al prompt entrano nella pila (una subito, perché era già ferma da più di un minuto; le altre dopo 52 e 62 s). Lo schermo di Claude fermo non conta come attività. |
| Uscita dalla pila | ✅ Un prompt scritto nella sessione la fa uscire in meno di un secondo. |
| Finestra | ✅ Con le foto interne: barra in alto, «Pila (2)», la sessione con la domanda resta nel mosaico con «Aprire «magazzino»? Sì No» nel titolo; ricerca vuota (sessioni, pila, progetti) e con testo («ma» → magazzino). |

## Non provato dal vero

- I tasti della ricerca (Cmd+K, frecce, Invio, Esc) e il clic su Sì/No nella finestra: la finestra
  di prova non era raggiungibile dagli strumenti di controllo. Coperti dai test puri
  (`campo_di_testo`, `risultati_uniti`, `tasti_al_terminale_senza_fuoco`); da provare a mano.
- Il dialogo «Ti fidi di questa cartella?» di Claude in una cartella nuova: Regia non lo accetta
  mai al posto dell'utente; la prova è stata spostata in una cartella già fidata.

## Revisione

Codex, un passaggio, sul canale delle aperture: cinque rilievi, tutti corretti (decisione e
apertura sotto lo stesso lucchetto, quota contata solo per le aperture riuscite, domande chiuse
quando la sessione esce, pulizia periodica delle aperture, percorsi non scrivibili nel prompt di
sistema). Dalla revisione automatica di sicurezza: le sessioni aperte dal coordinatore non ne
aprono altre da sole, al più 6 aperture automatiche all'ora in tutto, al più 4 domande in attesa
per sessione, elenco delle sessioni letto dopo aver preso il lucchetto, sessioni nascenti contate.
Durante la prova: una sessione con una domanda in attesa non va nella pila.

## Decisioni prese durante la tappa

- Task 1: Config::radici (predefinita ~/dev) oltre a Cartelle dalla finestra, così il custode ha un indice anche senza finestra — costo: nessuno.
- Task 2: i test d'integrazione sono stati scritti dopo il codice (passati al primo colpo); quelli puri di aperture.rs visti fallire — costo: un test che passa per caso; mitigato da Codex.
- Task 2: limiti oltre il piano (aperture automatiche: 6/ora in tutto, nessuna da sessioni aperte dal coordinatore; domande: 4 per sessione, scadenza 4 h) — la regola «3 all'ora per sessione» da sola lascia crescere catene di sessioni — costo: qualche domanda in più all'utente.
- Task 2: istruzioni di sistema omesse se il percorso di regia non è UTF-8 o contiene caratteri di controllo o apici inversi — costo: in quel caso raro l'agente non sa dei comandi.
- Task 4: corsa tra apertura e pubblicazione corretta senza un test che la riproduca (non deterministica) — costo: una regressione futura non verrebbe vista dai test.
- Task 4: prova visiva con le foto interne; tastiera non provata a mano — costo: un difetto di tasti visibile solo all'uso.
- Task 4: cartelle dei progetti solo nel file delle impostazioni (nessun editor di percorsi nel pannello) — costo: per cambiarle si modifica `impostazioni.json`.

## Revisione finale

Revisore nuovo sul ramo intero: nessun problema critico, i cinque punti del piano verificati.
Corretti in un passaggio:
- un clic su un terminale o sul fondo chiude la ricerca;
- l'indice non è mai vuoto mentre si rilegge;
- la finestra ripulisce la pila quando perde il custode o una sessione esce;
- il ridisegno dopo un ridimensionamento non conta come attività;
- il carattere si adatta alle sole sessioni del mosaico;
- con tutte le sessioni nella pila c'è un messaggio al posto del tavolo vuoto (verificato con la foto);
- «Pila (N)» mostra solo la pila;
- la domanda mostra la cartella che si aprirà;
- niente caratteri di controllo stampati da `regia progetti`;
- il «Sì» apre sotto il lucchetto delle aperture.

Senza test che fallisca prima, perché stanno nei gestori della finestra o sono corse non
deterministiche: il clic che chiude la ricerca, la resa (carattere, messaggio, solo pila,
cartella nel suggerimento), il «Sì» sotto il lucchetto.

Limiti noti, invariati dalla tappa 1b: una sessione dello stesso utente può leggere il segreto
di un'altra dalle variabili d'ambiente, e un processo staccato dall'albero sfugge al controllo
della porta comandi. Il contenuto di un `REGIA.md` arriva agli agenti: un file scritto da altri
potrebbe contenere istruzioni.

## Minori rinviati

- `regia chiudi` su una sessione ferma al dialogo di fiducia di Claude non la chiude subito.
- Con due finestre collegate, la sessione «in primo piano» per la pila è quella dell'ultima finestra.
