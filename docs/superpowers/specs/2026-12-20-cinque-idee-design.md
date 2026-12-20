# Le cinque idee residue: progetto

Le cinque idee di `spec-regia.md` rimaste senza codice (riga «Residui» di `conformita.md`).
L'utente le ha volute tutte, il 20 dicembre 2026. Un commit per idea, ognuno con la sua voce nel
`CHANGELOG.md`.

## 1. Foto del mockup nello storico

- **Quando.** Alla decisione su un mockup che chiude la domanda: «Approva» e «Chiedi modifica».
  «Rimanda» non fa foto. Il pannello non ha un «Rifiuta»: rifiutare vuol dire chiedere una
  modifica o rimandare.
- **Come.** Sul Mac `WKWebView takeSnapshotWithConfiguration:completionHandler:` sulla variante in
  vista, poi da `NSImage` a PNG con `NSBitmapImageRep`. La foto si chiede prima di togliere la vista
  web. Il blocco tiene viva la vista finché la foto non arriva, al più 3 s. Su Linux e Windows
  la vista web non c'è e quindi nemmeno la foto: resta la scheda di testo.
- **Dove.** Nella cartella `<dati>/foto-mockup/` (`REGIA_DATI` nelle prove), con permessi 0700.
  Ogni decisione salva due file 0600: `m<mockup>-<ms dall'epoca>.png` e il `.json` accanto, con
  domanda, variante, esito, ora, id e nome della sessione. La finestra manda il nome della foto
  nel campo nuovo e facoltativo `foto` di `RispondiMockup`. Il custode accetta solo un nome
  semplice, `[A-Za-z0-9._-]`, che finisca in `.png` e senza `/` né `..`. Lo scrive nel registro
  delle decisioni (punto 5).
- **Pulizia.** Il custode toglie all'avvio, e poi una volta al giorno, le foto e le schede più
  vecchie di 30 giorni.

## 2. Spegnere il server di sviluppo dopo l'approvazione

- **Quando.** Solo all'«Approva» (`EsitoMockup::Approvato`). Con una modifica il server serve
  ancora, per la versione rivista. Lo fa il custode, se è accesa l'impostazione «Spegni il server
  del mockup dopo la decisione» (Impostazioni → Generali, accesa di serie). La finestra la manda
  con `Richiesta::SpegniServerMockup { attivo }`.
- **Condizioni, tutte insieme:**
  1. l'URL della variante approvata è `http(s)://localhost|127.0.0.1|[::1]` con una porta
     esplicita, oppure la porta predefinita dello schema;
  2. nessun altro mockup aperto usa la stessa porta;
  3. il processo in ascolto sulla porta (`lsof -nP -iTCP:<porta> -sTCP:LISTEN -t`, su macOS e
     Linux; su Windows non si spegne niente) discende dal processo della sessione che ha chiesto
     il mockup (`sistema::processi::albero(pid della sessione)`);
  4. non è il processo della sessione stessa.
- **Come.** Si manda SIGTERM al gruppo del processo solo se il gruppo non è quello della sessione e
  tutti i suoi membri discendono dalla sessione; altrimenti SIGTERM al solo processo. Dopo 3 s, se
  è ancora vivo, SIGKILL allo stesso bersaglio, controllato di nuovo. Non si toccano mai processi
  di altri: con un dubbio non si fa niente.
- **Risposta.** `Evento::RispostaMockup` riceve il campo facoltativo `nota`. `regia mcp` lo
  aggiunge al testo per la sessione: «Server di sviluppo sulla porta N fermato.»

## 3. Varianti affiancate a tutto schermo

- **Pulsante.** «Affianca» nel pannello di un mockup con almeno 2 varianti. Apre una vista che
  occupa tutta la finestra, con 2 o 3 colonne. Con più di 3 varianti, le pillole in alto scelgono
  quali tre si vedono. Ogni colonna ha il suo nome e «Scegli questa», che approva quella variante.
  Esc torna al pannello normale.
- **Scorrimento sincronizzato.** Il canale resta chiuso: niente gestori di messaggi né script
  utente permanenti. La finestra, ogni 100 ms, chiede a ogni vista
  `evaluateJavaScript("(scrollY/(scrollHeight-innerHeight))")` e legge solo un numero, riportato
  tra 0 e 1. Quando una vista si muove, le altre ricevono `scrollTo(0, p*(…))`. Lo script gira
  solo su pagine `localhost`, `127.0.0.1`, `[::1]`, `file:` della cartella o `data:`. Per gli
  altri indirizzi, che la vista web comunque blocca, le colonne restano affiancate e un avviso
  dice «non sincronizzate».
- **Fuori dal Mac.** Non c'è una vista web incorporata. Il limite va nella guida: le varianti si
  aprono nel browser una per volta.

## 4. «Sospendi ora»

- **Dove si chiede.** Una voce nel menu ◐ della tessera (rinominato «Questo terminale»), il menu
  «Sessione → Sospendi ora» per la tessera attiva e `regia sospendi <id>`, che passa dalla porta
  dei comandi: le sessioni non la possono usare. Nessuno strumento MCP: il coordinatore ha già il
  suo `standby`.
- **Richiesta.** `Richiesta::Sospendi { id }`, con le stesse regole dello standby
  (`ferma_senza_compiti`), salvo che l'utente può sospendere la sessione che ha la tastiera.
  La finestra comunica la tessera ingrandita con `Richiesta::Ingrandita`. Il custode rifiuta la
  sospensione se la tessera è in primo piano in una finestra, se la sessione lavora, ha permessi,
  domande, mockup o domande d'apertura aperti oppure ha sottoagenti o processi appesi. Rifiuta
  anche il coordinatore, i terminali liberi e le sessioni inesistenti o già in standby.

  Il motivo arriva con `Evento::Errore` e la finestra lo mostra.
- **Esecuzione.** La stessa di `metti_in_standby`, con la memoria misurata. «Riprendi» resta
  quello di oggi.
- **Telefono.** Non può chiederlo: la richiesta è «mai» nel filtro del ponte.

## 5. Registro delle decisioni e «Rivedi decisione»

- **File.** `<dati>/decisioni.jsonl`, permessi 0600, una voce per riga. Le voci più vecchie di
  90 giorni si tolgono all'avvio e poi una volta al giorno.
- **Voce.** Una voce ha questi campi:
  - `n`, crescente;
  - `quando`, in secondi;
  - `sessione`, `nome`, `cartella`;
  - `tipo`: permesso, mockup, domanda o discussione;
  - `esito` breve: «consentito», «negato», «approvato «B»», «modifica «A»», l'opzione scelta,
    «accettata» o «rifiutata»;
  - `provenienza`: «Mac» o «telefono «nome»»;
  - `foto`, facoltativo;
  - `rivede`, facoltativo: il numero della voce rivista.

  Secondo il tipo, la voce porta anche:
  - **mockup:** la domanda e le varianti, con nome e URL locale di massimo 200 caratteri;
  - **domanda:** domande e opzioni, accorciate;
  - **permesso:** il nome dello strumento e una descrizione sicura:
    - per Bash, solo il nome del programma, senza argomenti;
    - per gli strumenti sui file, il percorso relativo alla cartella, accorciato;
    - per gli altri, solo il nome;
    - in tutti i campi si oscurano i valori delle chiavi che sembrano indicare segreti
      (`token`, `key`, `secret`, `password`, `auth`, `bearer`, `api` e simili) e le sequenze lunghe
      in base64 o esadecimale. Le altre coppie `chiave=valore`, come `colore=blu`, restano leggibili;
  - **discussione:** il progetto interpellato, senza la domanda.

  Non ci vanno mai il testo dei prompt, il contenuto dei file, i comandi interi o i commenti dei
  mockup.
- **Lettura.** `Richiesta::Decisioni { dal, sessione, testo, quante }` risponde con
  `Evento::Decisioni { voci }`; sono i filtri del pannello.
- **Rivedi.** `Richiesta::RivediDecisione { voce, nuova }`. `nuova` è la variante, l'opzione
  scelta o, per permessi e discussioni, l'esito che l'utente avrebbe dato.

  Il custode compone il messaggio: «L'utente ha rivisto la decisione delle HH:MM su «domanda»:
  prima «X», ora sceglie «Y». Valuta l'impatto e, se ha senso, procedi per la nuova via; se non
  è più possibile spiegalo.» Per permessi e discussioni aggiunge che non c'è nessuna
  autorizzazione nuova: se serve rifare l'azione, la sessione chiederà di nuovo il permesso. Il
  custode non concede mai niente a posteriori.

  Il messaggio va in coda e si consegna con `Sessione::consegna`: testo, poi Invio dopo 400 ms,
  solo quando vale `libera_per_prompt`, cioè la sessione aspetta un prompt, senza richieste,
  mockup o bozza e con uno stato noto. Se la sessione è in standby resta in coda finché l'utente
  non la riprende. Se la sessione non c'è più si rifiuta. La coda vive in memoria e non
  sopravvive al riavvio del custode: è un limite scritto nella guida.

  Il coordinatore riceve un fatto breve. La revisione diventa una voce nuova, con `rivede`
  uguale al numero della voce rivista.
- **Finestra.** Il pannello «Decisioni» si apre con ⇧⌘D o dal menu «Sessione → Decisioni…».
  Elenca le voci recenti e si filtra per sessione e per giorno, con una ricerca. A destra mostra
  i dettagli e l'anteprima della foto.

  «Rivedi decisione» offre le altre scelte:
  - **mockup:** se la porta dell'URL risponde, la vista affiancata del punto 3 con «Scegli
    questa»; altrimenti la foto e i nomi delle varianti come pulsanti;
  - **domanda:** le opzioni;
  - **permesso e discussione:** l'esito opposto.

  Il pulsante è spento, con il motivo, se la sessione non esiste più. Se la sessione è in
  standby, il pannello offre «Riprendi» e dice che la consegna arriverà dopo.
- **Telefono.** Il registro non arriva al telefono, per ora: serve l'interfaccia in Flutter. Il
  filtro del ponte rifiuta `Decisioni` e `RivediDecisione` a ogni livello.

## Sicurezza, in breve

- Le richieste nuove (`Sospendi`, `RivediDecisione`, `Decisioni`, `SpegniServerMockup`) passano
  solo dalla porta dei comandi. Le sessioni e i loro discendenti la trovano chiusa, e il filtro
  del ponte rifiuta le richieste nuove.
- Nessuna revisione concede permessi. I messaggi alle sessioni seguono le regole delle consegne
  che ci sono già.
- Il nome della foto che arriva dalla finestra (o da un telefono attraverso `RispondiMockup`) si
  controlla come nome semplice dentro `foto-mockup`.
