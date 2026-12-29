# Regia: documento di progetto

19 dicembre 2026. Sostituisce `docs/spec-regia.md`, che resta come storico.

Nel testo, «deciso» indica una scelta dell'utente; «proposta» indica una scelta di chi ha scritto il documento, che l'utente può correggere.

## Che cos'è e perché

Regia è un'app per Mac che riunisce in una sola finestra tutte le sessioni Claude Code aperte sui vari progetti.

Oggi le sessioni vivono in finestre e terminali sparsi: si perde di vista quale aspetta una risposta, quale ha un mockup da mostrare, quale sta lavorando. E ogni sessione occupa memoria anche quando è ferma.

Regia mostra tutte le sessioni come un mosaico di terminali veri, dà più spazio a quelle che hanno bisogno dell'utente, e tiene sotto controllo la memoria.

## Obiettivi

- Vedere tutte le sessioni insieme, fino a 30, e capire a colpo d'occhio chi aspetta l'utente.
- Rispondere a una sessione senza cercarla: la sessione che ha bisogno si ingrandisce da sola.
- Consumare poca memoria e poco processore: è il criterio che decide ogni scelta tecnica.
- Avere sempre un riassunto di che cosa sta facendo ogni sessione e di che cosa resta da fare.

## Fuori dal progetto, per ora

- Sessioni e mockup su server remoti. Il progetto riguarda solo il Mac; l'architettura non deve però impedirlo in futuro.
- Sessioni aperte fuori da Regia (in VS Code o in un altro terminale): Regia non le pilota. Dalla tappa 2 le conta nella striscia delle risorse, con la loro memoria, senza tessera (proposta).
- Windows e Linux.

## Che cosa lo renderebbe un fallimento

- Un terminale che cambia dimensione o posto mentre l'utente ci sta scrivendo.
- Un permesso approvato senza un'azione dell'utente.
- Un'app che pesa quanto le sessioni che dovrebbe alleggerire.
- Card e pulsanti al posto dei terminali: le sessioni si devono vedere e usare come terminali veri.

## Vincoli

- Tutto in Rust, interfaccia compresa (deciso).
- Solo macOS, su Apple Silicon.
- Nessun codice GPL: gli effetti retrò si riscrivono da zero (deciso, delegato).
- Nessun servizio esposto in rete.

## Strade considerate

| Strada | Pro | Contro | Esito |
| --- | --- | --- | --- |
| Swift e AppKit, demone in Rust, motore di Ghostty | Terminale già pronto e molto veloce | Tre linguaggi; stabilità della libreria completa di Ghostty da verificare | Scartata: l'utente vuole tutto in Rust |
| Rust con `winit` e `wgpu`, tutto scritto a mano | Controllo totale, minimo peso | Testo, disposizione, tastiera e vista web da scrivere da capo | Tenuta come ripiego, non servito |
| Rust con GPUI (motore di Zed) e `alacritty_terminal` | Interfaccia accelerata già pronta; vista web e editor disponibili | Libreria giovane, versione 0.3.0 | **Scelta** dall'utente e confermata dalla prova tecnica |

### Che cosa ha mostrato la prova tecnica

La prova è in `spike/regia-spike` ed è usa e getta: il prodotto si scrive da capo.

| Misura | Risultato |
| --- | --- |
| 30 terminali veri, a riposo | 144 MB, 0% di processore |
| 10 terminali su 30 che scrivono di continuo | 231–238 MB, 0,4% di processore |
| Costruzione di un fotogramma con 30 terminali | circa 0,3 ms |
| Una sessione Claude Code | circa 775 MB: 250 MB `claude`, 530 MB i suoi server MCP |
| Vista web con una pagina | circa 50 MB di processi di sistema in più |
| Tappa 0, custode separato con 30 terminali | custode 46 MB + finestra 78 MB (processo unico, stesso metodo: 143 MB); tasto → schermo 12,7 ms (mediana) |
| Tappa 0, 10 sessioni Claude vere | custode 14 MB, finestra 45 MB; per sessione impronta 85 MB `claude` + ≈ 370 MB di server MCP (5 processi), il sistema ne recupera ≈ 270 all'uscita; ripresa per id 1,3 s; senza server MCP 83 MB |
| Tappa 0, 5 sessioni su 10 al lavoro | 22–27 fotogrammi al secondo, 0,2 ms per fotogramma, finestra 12% di processore |
| Tappa 0, editor di codice | circa 56 MB in più |

- Claude Code gira dentro i terminali della prova e riceve un prompt scritto da programma.
- Testo e Invio vanno mandati separati (400 ms nella prova): insieme vengono trattati come un incolla.
- L'hook `PermissionRequest` riceve nome dello strumento e comando, e la sua risposta «consenti» sblocca la sessione. Vale solo con la sessione in modalità manuale dei permessi.
- `gpui_platform` va compilato con l'opzione `font-kit`, altrimenti il testo non si disegna.
- Non verificati: tastiera e clic reali, aspetto della vista web sovrapposta, fluidità sotto carico con la finestra in primo piano.

## Come si presenta

```
┌───────────────────────────────────────────────────────────────┐
│ ┌──────────────────────┐ ┌────────────┐ ┌─────┐ ┌─────┐       │
│ │ portale-ferie        │ │ catalogo   │ │ sb  │ │ sb  │       │
│ │ aspetta te 0:42      │ │ in produz. │ └─────┘ └─────┘       │
│ │ ...terminale vero... │ │ ...        │ ┌─────┐ ┌─────┐       │
│ │ ◆ coordinatore: ...  │ └────────────┘ │ sb  │ │ sb  │       │
│ └──────────────────────┘                └─────┘ └─────┘       │
├─────────────────────────────────────────┬─────────────────────┤
│ Coordinatore (aspetto da terminale)     │ Da fare             │
│ [tutte] [aspetta te] [frontend] ...     │  Tocca a te         │
│ ❯ prompt                                │  In corso           │
├─────────────────────────────────────────┴─────────────────────┤
│ Memoria ▓▓▓░ 15,9 di 32 GB   CPU 38%   in produzione 8  ...   │
└───────────────────────────────────────────────────────────────┘
```

Il riferimento visivo completo è il prototipo `docs/prototipi/mosaico.html`: dove questo documento tace sull'aspetto, vale il prototipo.

### Mosaico

- Ogni sessione è una tessera con un terminale vero. Le tessere riempiono tutta l'area, senza sovrapporsi.
- Lo spazio dipende dal bisogno (deciso, variante «pesato»). I pesi del prototipo sono il punto di partenza: richiesta in attesa 8, tessera in cui si scrive 7, in discussione 4 per membro, in produzione 2, standby 0,55.
- La tessera in cui l'utente scrive o interagisce non cambia mai dimensione né posto; le altre si ridispongono attorno. Rientra nel mosaico quando l'utente invia o ne esce (deciso).
- Deve reggere 30 sessioni e adattarsi quando ne entrano o escono.
- Il titolo di ogni tessera è il nome della cartella del progetto, non il titolo dato da Claude (deciso).
- Ogni tessera mostra lo stato: «aspetta te», «mockup da vedere», «aspetta un prompt», «in produzione», «standby», «in discussione».
- Un clic su una tessera la porta in primo piano e le dà la tastiera.

### Coordinatore, filtri e «Da fare»

- Il coordinatore sta in basso, ha l'aspetto di un terminale semplice, con il suo prompt.
- Assegna i tag alle sessioni. Accanto al prompt c'è l'elenco dei tag: un clic filtra il mosaico.
- È proattivo: segue le sessioni e dà consigli, sia nel suo riquadro sia dentro la tessera della sessione, sotto le opzioni, con una riga «◆ coordinatore: …».
- La card «Da fare», in basso a destra, ha tre parti: «Tocca a te» (richieste in attesa, con consiglio e tempo di attesa), «In corso» (che cosa fa ogni sessione e il suo compito), «In standby». Un clic su una voce apre la sessione; se è un mockup, apre il mockup.
- Le risorse stanno in una striscia sottile in fondo: memoria, processore, sessioni attive e in standby, memoria liberata, residui Docker.

### Finestre sovrapposte

Si aprono sopra il mosaico e restano agganciate alla sessione. Un clic fuori o Esc le chiude.

| Finestra | Si apre quando | Contenuto |
| --- | --- | --- |
| Mockup | La sessione chiama `mostra_mockup`, o clic sulla tessera segnalata | Vista web con una o più varianti e le viste telefono, tablet, desktop |
| Editor | Clic su un percorso di file nel terminale | Editor leggero con numeri di riga, copia e incolla, ricerca, salvataggio |
| Immagine | Clic su un percorso di immagine | Anteprima |
| Terminale libero | Clic su un comando nel terminale | Shell senza Claude, nella cartella del progetto, con il comando già scritto: parte quando l'utente preme Invio (deciso) |

- Chiudere il mockup senza rispondere lascia la sessione segnalata come «mockup da vedere».
- Nel terminale libero le password le scrive l'utente. Passano da Regia come ogni tasto, ma Regia non le registra, non le salva e non le passa al coordinatore.
- Dopo un salvataggio dall'editor, il coordinatore propone di avvisare la sessione che il file è cambiato.

### Sessioni che si parlano

- Una sessione può chiedere di aprire o interpellare la sessione di un altro progetto. Serve sempre la conferma dell'utente (deciso).
- Anche l'utente può farlo, scegliendo una cartella di lavoro.
- Ogni sessione lavora solo nel proprio progetto: Regia la avvia con regole di Claude Code che negano le modifiche fuori dalla cartella. Le letture restano permesse. Non è un muro invalicabile: ferma gli errori, non un comando di shell costruito apposta (deciso).
- In una cartella c'è una sola sessione in lettura e scrittura. Le altre, aperte dal coordinatore, sono in sola lettura: partono senza strumenti di modifica (deciso).
- La conferma si dà una volta, all'apertura della discussione, vedendo chi chiede, a chi e che cosa. Poi le sessioni si scambiano domande e risposte da sole; l'utente può interrompere in ogni momento (deciso).
- Le sessioni in discussione si affiancano nel mosaico, con chi chiede al centro e un'animazione che mostra chi aspetta chi.
- Possono esserci più discussioni insieme, e una sessione può interpellarne più di una.

### Temi ed effetti

- Temi di colore personalizzabili, sul modello di Oh My Zsh (deciso).
- Effetto retrò opzionale sul modello di cool-retro-term: scanline, bagliore, rumore, sfarfallio, riga luminosa, sfasamento dei colori, vignetta. Si applica a tutte le tessere o solo a quella attiva.
- I 14 profili di cool-retro-term si importano come valori; il codice è riscritto in un solo passaggio shader.
- Gli effetti sono spenti sulle tessere in standby e a frequenza ridotta su quelle piccole.

## Come funziona

### Due processi: custode e finestra (deciso)

- **Custode:** un piccolo programma Rust senza interfaccia. Possiede i terminali e le sessioni, tiene lo stato, riceve gli hook, misura le risorse.
- **Finestra:** l'app GPUI. Disegna il mosaico e manda al custode tasti e comandi.

Se la finestra va in crash o viene chiusa, le sessioni e il lavoro in corso continuano; alla riapertura la finestra si riaggancia. Se si ferma il custode, le sessioni si chiudono e alla ripartenza vengono riprese con `claude --resume` usando l'ID salvato. Lo stato (cartelle, ID di sessione, tag, compiti, richieste aperte) è salvato su disco in un file leggibile.

I due processi si parlano su un socket locale accessibile solo all'utente. Il costo in memoria del custode si misura nella tappa 0.

### Interfaccia di comando aperta (deciso)

Il custode si comanda dall'esterno, così il coordinatore può essere una sessione Claude oppure un altro modello, per esempio ChatGPT. Le stesse operazioni sono offerte in due forme (proposta):

- un server MCP, per i modelli che lo parlano;
- un comando da terminale, `regia`, con risposta in JSON, per tutto il resto.

Le operazioni sono quelle elencate sotto «Coordinatore». Chi le usa riceve un codice segreto con poteri limitati: nessuna operazione permette di approvare un permesso.

### Moduli

| Modulo | Che cosa fa | Da che cosa dipende |
| --- | --- | --- |
| Sessioni (custode) | Apre, sospende, riprende e chiude le sessioni; possiede i terminali | `alacritty_terminal` |
| Segnali (custode) | Riceve gli hook di Claude Code e ne ricava lo stato di ogni sessione | Socket locale |
| Comandi (custode) | Server MCP e comando `regia` per il coordinatore | Sessioni, Segnali |
| Mosaico | Calcola la disposizione dai pesi e rispetta la tessera ferma | Niente: funzione pura, provabile da sola |
| Terminale | Disegna una griglia di celle e traduce la tastiera | GPUI |
| Finestre | Mockup, editor, immagine, terminale libero | GPUI, `WKWebView`, `gpui-component` |
| Coordinatore | Consigli, tag, comandi, voce | Sessioni, Segnali |
| Risorse | Misura memoria e processore per sessione, sommando i processi figli | Sistema |
| Pulizia | Residui Docker | Docker locale |

### Stato di una sessione

| Stato | Da che cosa si ricava |
| --- | --- |
| Aspetta te | Hook `PermissionRequest`; hook `PreToolUse` su `AskUserQuestion` |
| Mockup da vedere | Chiamata a `mostra_mockup` |
| Aspetta un prompt | Hook `Stop` |
| In produzione | Hook `UserPromptSubmit`, `PreToolUse`, `PostToolUse` |
| Standby | Sospesa da Regia |
| In discussione | Richiesta tra sessioni in corso |
| Sconosciuto | Segnali mancanti o contraddittori |

Lo stato mostrato è una sintesi. Sotto, Regia tiene separate quattro cose, perché possono valere insieme: se il processo è vivo, se sta lavorando, quali richieste ha aperte, a quali discussioni partecipa. Contano anche l'uscita del processo e gli hook `SessionStart`, `StopFailure` e `PostToolUseFailure`. Nello stato «sconosciuto» Regia non manda nulla alla sessione e non la mette in standby.

Gli hook si configurano per sessione, senza toccare le impostazioni globali dell'utente (proposta: file di impostazioni passato all'avvio della sessione). Ogni hook manda l'evento a Regia su un socket locale accessibile solo all'utente. Ogni sessione riceve all'avvio un proprio codice segreto: Regia accetta un evento solo se il codice corrisponde alla sessione che dice di mandarlo.

### Permessi e domande

Si risponde in due modi, a scelta dell'utente (deciso):

- **Nel terminale:** il dialogo originale di Claude Code, dentro la tessera. È la strada principale e funziona sempre.
- **Dalla card «Da fare»:** un pulsante rapido «Consenti» e uno «Nega» accanto alla richiesta, per le richieste semplici.

Come convivono (confermato nella tappa 0): il dialogo nel terminale e il pulsante rapido sono attivi insieme dall'inizio, e vale la prima risposta. L'hook `PermissionRequest` avvisa Regia con un id per richiesta e aspetta la risposta del pulsante più di 8 secondi, perché una persona ci mette di più; scaduto il tempo, la richiesta resta solo nel terminale e una risposta tardiva non vale. Se l'utente risponde nel terminale, Regia chiude la scheda «Da fare» appena la sessione riparte. Allo stesso modo le domande di Claude (`AskUserQuestion`) si rispondono dalla scheda con un hook `PreToolUse`.

Nessuna sessione e nessun coordinatore può approvare un permesso: serve sempre un'azione dell'utente.

Regole che lo garantiscono (proposta, dopo la revisione):

- Ogni scrittura da programma è indirizzata a una sessione precisa tramite un identificativo che non cambia, mai «alla tessera attiva». Testo e Invio vanno alla stessa sessione o a nessuna.
- Regia non scrive nulla da programma in una sessione che ha una richiesta aperta o è in stato «sconosciuto».
- Nessuna opzione è preselezionata su «Sì», e una richiesta che arriva non sposta la tastiera: l'utente ci va con un clic.
- Ogni richiesta ha un identificativo e accetta una sola risposta; alla scadenza o alla chiusura della sessione viene annullata.
- La versione di Claude Code con cui Regia è provata è dichiarata; con una versione diversa Regia avvisa.

### Mockup

La sessione chiama lo strumento `mostra_mockup`, offerto da Regia come server MCP, e aspetta la risposta.

| Campo | Verso | Contenuto |
| --- | --- | --- |
| `varianti` | Richiesta | Una o più voci con nome e URL |
| `domanda` | Richiesta | Che cosa deve decidere l'utente |
| `esito` | Risposta | `approvato`, `modifica` o `rimandato` |
| `variante` | Risposta | La variante scelta |
| `commento` | Risposta | Il testo della modifica richiesta |

- Per non bloccare la sessione, `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` va a `3000` (era `0`): la chiamata passa in sottofondo, la risposta arriva da sola e il server manda un segnale di avanzamento periodico.
- I mockup aprono solo indirizzi locali; gli altri richiedono conferma. Vale anche per i rimandi e le navigazioni dentro la pagina. Ogni vista web ha un archivio dati temporaneo e separato, e nessun canale verso Regia oltre a quelli strettamente necessari.
- Ogni richiesta di mockup è salvata con identificativo e stato. Una sessione con un mockup in attesa non va in standby. Se la chiamata si interrompe, Regia lo mostra e non consegna risposte a una richiesta che non esiste più.
- Al massimo 3 viste web vive insieme; le altre diventano immagini fisse.
- La conferma automatica dei ritocchi minori, prevista dalla specifica precedente, è rimandata a dopo la prima versione (proposta).

### Coordinatore

Il coordinatore è un modello esterno al custode (Claude, o un altro) che usa l'interfaccia di comando. Tiene aggiornati compiti, riassunti, tag e consigli di ogni sessione: è compito suo (deciso).

Che cosa può fare da solo (deciso):

- aggiornare riassunti, compiti, tag e consigli;
- mettere in standby le sessioni ferme e riprenderle quando servono;
- aprire sessioni in sola lettura per informarsi su un progetto.

Che cosa richiede un clic dell'utente: scrivere un prompt a una sessione e aprire una sessione in lettura e scrittura. Non può mai rispondere a un permesso né scrivere a una sessione con una richiesta aperta.

Sotto il coordinatore restano regole fisse senza IA: ordine di «Da fare», avvisi di contesto alto e di memoria. Finché il coordinatore non c'è, o quando è spento, la card mostra come compito l'ultimo prompt dell'utente e come attività l'ultima azione della sessione (proposta).

| Strumento | Effetto |
| --- | --- |
| `elenca_sessioni` | Cartella, stato, tag e attesa di ogni sessione |
| `leggi_riassunto` | Riassunto breve di una sessione |
| `scrivi_a` | Scrive un prompt a una sessione |
| `apri_sessione` | Apre una sessione in una cartella: in sola lettura da solo, in lettura e scrittura con conferma |
| `aggiorna_riassunto` | Scrive compito, attività e consiglio di una sessione |
| `sospendi`, `riprendi` | Mette o toglie una sessione dallo standby |
| `metti_tag` | Assegna i tag a una sessione |
| `porta_in_primo_piano` | Mostra una sessione o un mockup |

La voce diventa testo e segue lo stesso percorso dei comandi scritti. È l'ultima cosa da costruire.

### Memoria

Il peso sta nelle sessioni, non in Regia. Le leve, in ordine di effetto:

1. **Standby:** una sessione ferma viene chiusa e ripresa con `claude --resume <id>` quando serve (1,3 s nella tappa 0). Oggi ha un'impronta di circa 455 MB (85 MB `claude`, ≈ 370 MB di server MCP) e il sistema ne recupera circa 270, perché parte delle pagine è condivisa.
2. **Server MCP condivisi:** i server che lo permettono girano una volta sola per tutte le sessioni, invece di una copia per sessione. Vale solo per i server che accettano più client e li tengono separati; gli altri restano per sessione.

Le due leve non si sommano: con i server condivisi, lo standby di una sessione libera circa 85 MB e non 270. La striscia delle risorse mostra la memoria davvero liberata, misurata prima e dopo, non una stima.
3. **Disegno:** si ridisegna solo ciò che cambia, con al più un fotogramma ogni 16 ms; le tessere in standby non si ridisegnano.
4. **Storico dei terminali:** 2.000 righe per le tessere, come nella prova.

### Pulizia Docker

Ogni sessione marca ciò che crea con l'etichetta `regia.session` e usa un proprio `COMPOSE_PROJECT_NAME`. Regia agisce solo su queste etichette e solo sul Docker locale.

| Residuo | Regola |
| --- | --- |
| Container fermi, reti e immagini orfane di sessioni chiuse | Proposti per la rimozione, con conferma |
| Container attivi | Conferma dell'utente |
| Volumi | Conferma dell'utente, con avviso che i dati si perdono |
| Cache di build | Solo segnalata |
| Risorse senza etichetta | Mai toccate |

Nella prima versione la pulizia elenca soltanto e rimuove solo su conferma: anche un container fermo può contenere dati. Una sessione in standby non è una sessione chiusa: i suoi container non si toccano. `COMPOSE_PROJECT_NAME` e l'identificativo di sessione si passano come variabili d'ambiente fin dalla tappa 1; i container creati con `docker run` senza etichetta restano fuori dalla pulizia.

## Ordine di costruzione

Ogni tappa produce un'app che si può usare.

| Tappa | Contenuto | È finita quando |
| --- | --- | --- |
| 0. Prove che possono cambiare il progetto | Tastiera italiana, incolla, selezione e scorrimento in un terminale vero; mosaico pesato con 30 tessere e dimensione minima; terminale, vista web ed editor nella stessa finestra; permessi con scadenza, risposta tardiva e chiusura improvvisa, e convivenza tra dialogo nel terminale e pulsante rapido; custode separato con finestra che si chiude e si riaggancia, e suo costo in memoria; 1, 10 e 30 sessioni Claude vere con la finestra in primo piano | Ogni prova ha un esito scritto e nessuna smentisce le scelte di questo documento |
| 1. Mosaico | Custode e finestra, sessioni, terminali veri, disposizione pesata, tessera ferma, titoli, stati dagli hook | L'utente lavora un giorno con 10 sessioni dentro Regia senza tornare al terminale di prima |
| 2. Richieste | Prima di tutto la misura con 30 sessioni Claude vere, rimandata dalla tappa 0; poi permessi e domande nella tessera, card «Da fare» con le regole fisse, striscia delle risorse, standby e ripresa | Un permesso si approva da Regia, una sessione ferma libera davvero memoria e 30 sessioni stanno nei 32 GB |
| 3. Finestre | Mockup con `mostra_mockup`, editor, anteprima immagini, terminale libero | Due sessioni completano un ciclo di mockup, modifica compresa |
| 4. Coordinatore | Sessione dedicata, tag e filtri, consigli, sessioni che si parlano | Un comando scritto raggiunge la sessione giusta e una discussione a tre si vede nel mosaico |
| 5. Rifiniture | Temi, effetto retrò, pulizia Docker, voce | Ciascuna a sé |

## Lasciato a chi costruisce

- La struttura interna dei moduli e dei file.
- Il formato del file di stato e dei messaggi sul socket.
- L'algoritmo esatto del mosaico, purché rispetti i pesi e la tessera ferma, e non scenda sotto una dimensione minima leggibile.
- Come riconoscere percorsi e comandi cliccabili nel testo del terminale.
- Il font predefinito, purché abbia le icone usate dai prompt della shell (nella prova, Menlo non le aveva).

## Ancora da decidere

Nessuna di queste blocca le tappe 1 e 2.

- Dopo quanta inattività una sessione va in standby da sola, o se lo propone soltanto il coordinatore.
- La licenza del progetto.
- Se il riconoscimento vocale deve restare tutto in locale.
- Quali server MCP condividere tra le sessioni, e come.

## Revisioni

Il documento è stato letto da un revisore interno e, in un solo passaggio, da Codex (modello riportato: «GPT-6 (Codex)»; il «6.3» richiesto non è stato confermato). Le osservazioni accolte sono nel testo: regole sui permessi, stati separati, mockup durevoli, limiti della vista web, conteggio della memoria, pulizia Docker prudente, tappa 0.

Le otto scelte rimaste all'utente sono state prese il 19 dicembre 2026 e sono nel testo, segnate «deciso».

### Nota per la tappa 4 (richiesta dell'utente, 2026-12-19)

Il coordinatore può essere Claude (Claude Code, abbonamento) o ChatGPT (Codex CLI con accesso
ChatGPT), senza consumo di API. Voce come opzione, con le funzioni native dei due programmi:
Claude Code 2.1.353 ha `/voice` (dettatura, serve SoX) e `/voice call` (conversazione parlata,
con il login di claude.ai); Codex CLI 0.177.4 ha `/realtime` (conversazione vocale, voce e
dispositivi a scelta). Da verificare nella tappa 4: il permesso del microfono di macOS per un
processo avviato dal custode, e che `/realtime` usi l'abbonamento ChatGPT.
Decisione dell'utente: il coordinatore scelto usa la sua voce nativa (`/voice call` per Claude,
`/realtime` per Codex), attivabile come opzione.
