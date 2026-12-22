# Guida di Jarvis CCode (Jarvis Coordinated Code)

Jarvis CCode riunisce in una sola finestra le sessioni dei tuoi agenti di programmazione, Claude Code, Codex e Goose. Ogni sessione è un terminale vero, in un mosaico che mette in primo piano chi aspetta una tua decisione. Un processo separato, il custode, tiene aperte le sessioni e può ibernarle quando esci.

Questa guida si apre anche dentro l'app, dal menu **Aiuto → Guida di Jarvis CCode** (⌘?) o dal pulsante **Guida** nella barra in alto.

## Installazione

1. Scarica `jarvis-ccode-X.Y.Z.zip` dall'ultima release su GitHub (repository `deduzzo/jarvis-ccode`) e scompattalo.
2. Sposta `Jarvis CCode.app` in **Applicazioni** e aprila.

Chi ha il codice sorgente può installare con `crates/finestra/installa.sh`, a Jarvis CCode chiusa. Lo script compila, prepara la copia nuova accanto a quella installata e la sostituisce solo a copia riuscita.

Servono **Claude Code** (il comando `claude`) e, per alcune funzioni, Codex, GLM, Docker e SoX. Le funzioni che li usano dicono da sole se manca qualcosa.

## La finestra

### Il mosaico

Ogni sessione è una tessera con il suo terminale. Ci scrivi direttamente: tasti, copia e incolla e scorrimento funzionano come in un terminale normale.

- La **sessione attiva** sta in alto a sinistra e prende tutta l'altezza, fino al coordinatore se è in basso. Occupa il 60% della larghezza e non si riduce quando le altre cambiano stato. Le altre si dividono lo spazio a destra. Se passi a scrivere al coordinatore, resta al suo posto.
- Chi **sta lavorando** ha una stellina verde animata accanto al nome e la barra del titolo verde. Se aspetta una tua risposta il verde sparisce e torna l'ambra.
- Accanto alla sessione attiva stanno, **più grandi**, quelle che lavorano, aspettano te o sono in una discussione. Quelle ferme su un prompt sono **piccole**, verso il bordo esterno o in basso.
- Il mosaico cambia il meno possibile. Chi comincia a lavorare si avvicina dopo un secondo e mezzo, chi finisce si allontana solo dopo **20 secondi**. Le altre tengono il loro ordine.
- **Con il mouse sopra una tessera non si muove niente**, salvo sessioni che si aprono o si chiudono. I cambi in sospeso arrivano quando sposti il mouse sulla sessione attiva o fuori, o dopo un minuto che non lo tocchi.
- Quando scegli un'altra sessione, quella passa a sinistra e la precedente prende il suo posto. Finché non ne scegli una, tutte si dividono il mosaico.
- Una sessione che aspetta una tua scelta (**permesso**, **domanda**, apertura di un progetto, mockup) mostra un **riquadro al centro**, con i pulsanti delle risposte. Puoi rispondere da lì senza spostare la tastiera, oppure fare clic sul riquadro per andare alla sessione. Nella sessione attiva la richiesta sta nella barra in alto; solo il mockup mostra il riquadro anche lì. Vale la prima risposta, anche se arriva dal terminale.
- Sulla sessione attiva il riquadro non copre il testo: la richiesta sta nella barra del titolo. Ci resta anche nelle tessere troppo piccole per il riquadro.
- **Consenti** compare solo se il comando si legge tutto. Altrimenti **Apri** ti porta al terminale, che lo mostra intero.
- Le dimensioni dei caratteri si adattano al numero di tessere e alla finestra (vedi le impostazioni).

Per allargare o stringere la sessione attiva, trascina il suo bordo destro (va a scatti, un ventesimo alla volta): la misura vale anche per le prossime che scegli. Mentre hai un testo non inviato il bordo resta fisso. In una finestra troppo stretta per due colonne, le altre vanno sotto e il bordo da trascinare è quello in basso.

Le altre schede stanno su una griglia: in ogni zona sono tutte uguali, oppure una occupa esattamente due posti. Per dare più spazio a quelle grandi o a quelle piccole trascina il confine fra le due zone: va a scatti e resta dove lo lasci. Manca quando il coordinatore è in un riquadro e le schede gli stanno attorno, o quando non entrano tutte. Il mosaico aspetta che tu rilasci il bordo prima di reagire ai cambi di stato.

Per tornare alle misure automatiche fai **doppio clic sul bordo** oppure scegli **Disposizione automatica** nel menu del coordinatore. I bordi che sposterebbero una tessera ferma o in primo piano restano fissi.

Passando il mouse su una tessera, il bordo e la barra del titolo si illuminano leggermente. Con un **clic** la tessera riceve subito la tastiera e passa a sinistra.

Per portare una tessera **in primo piano**, fai clic sull’icona **⤢** a destra nella barra del titolo oppure fai **doppio clic sulla barra**. La tessera occupa quasi tutto il mosaico e puoi scriverci subito.

Le altre tessere restano in una striscia in basso, anche quando il coordinatore ne mette una in evidenza. Se il coordinatore è nel riquadro in basso a destra, possono disporsi anche sopra di lui. Se lo spazio è poco, restano visibili i titoli. Il colore di «aspetta te» segnala un permesso, una domanda o un mockup da valutare. Per vedere i dettagli puoi aprire **Da fare** o ingrandire la tessera.

Per tornare al **mosaico automatico**, fai clic su **⤡** nella tessera ingrandita. Per passare direttamente a un’altra tessera, fai clic sul suo pulsante **⤢**. In entrambi i casi funziona anche il doppio clic sulla rispettiva barra del titolo. Se la sessione in primo piano si chiude, va in pila o in standby, il mosaico torna da solo alla disposizione automatica.

Nel terminale il doppio clic seleziona una parola ed Esc resta a disposizione della sessione.

### Uscire e riprendere le conversazioni

Con **⌘Q** o **Esci** scegli cosa fare delle sessioni aperte. Se non ce ne sono, Jarvis CCode esce senza chiedere. Se hai modificato un file nell’editor, prima puoi salvarlo.

- **Iberna** è la scelta consigliata. Le sessioni che aspettano un prompt si chiudono subito. Le altre hanno fino a 60 secondi per finire il turno. La finestra indica quante ne restano. Con **Iberna subito** interrompi l’attesa. Il custode salva lo stato e si spegne.
- **Lascia lavorare in background** chiude la finestra e lascia attivi il custode e le sessioni. Gli agenti possono continuare a consumare memoria e token.
- **Chiudi tutto e riparti da zero…** chiude ogni sessione, anche quelle al lavoro, dopo una conferma. Alla riapertura non ne trovi nessuna e apri tu quelle che ti servono. Restano il coordinatore e le sessioni in standby. Per farlo senza uscire usa **Sessione → Chiudi tutte le sessioni…**.

Con **Ricorda la scelta** salti la domanda le volte successive. Puoi cambiare idea in **Impostazioni → Generali → All’uscita**. Scegli **Chiedi** per rivedere la domanda.

Se spegni o riavvii il Mac, il custode avvia l’ibernazione anche quando hai scelto di lavorare in background. Il tempo per finire i turni può essere più breve.

Alla riapertura ritrovi le conversazioni salvate dagli agenti, le schede, le domande, le proporzioni del mosaico e il coordinatore. Se usi Codex come coordinatore, la conversazione si riapre se Codex ha comunicato il suo identificativo prima dell’uscita. Le sessioni già in standby restano in standby. I permessi in sospeso non vengono concessi. I terminali liberi si chiudono e non vengono ricreati.

Se vedi **Interrotta durante il turno**, premi **Continua** per inviare a quella sessione «Sei stato interrotto dall'ibernazione: riprendi da dove eri.» Il messaggio parte solo al tuo clic, quando l’agente aspetta un prompt. Rispondi prima alle richieste aperte e verifica che la riga sia libera. **Ignora** chiude l’avviso senza scrivere. Anche l’invio di un altro prompt lo chiude.

Per riprendere un testo non inviato, usa **Copia bozza**, incollalo e controllalo prima di inviarlo. **Scarta** elimina la copia salvata. Il custode conserva il testo digitato o incollato nella riga del prompt fino a 1 MiB. Il testo richiamato dalla cronologia o completato dall’agente e gli spostamenti tra righe possono sfuggire al recupero.

### Leggere un progetto senza modificarlo

Per chiedere assistenza su un repository, cerca il progetto con **⌘K** e aprilo in sola lettura con **⌘↩**. Se hai già una sessione aperta, fai clic sul **lucchetto aperto** nella barra della tessera. Il custode riavvia l'agente e riprende la stessa conversazione. Quando vedi il lucchetto chiuso e «sola lettura», il blocco è attivo. Rimane tale dopo lo standby e dopo un riavvio. Sul telefono lo leggi accanto al nome.

- Cambia il lucchetto quando la sessione aspetta un prompt. Se sta lavorando, ha una bozza, un permesso, una domanda, un mockup o un sottoagente in corso, il custode rifiuta il cambio. Prima di cambiare ruolo o usare **Sospendi ora**, invia o scarta le proposte del coordinatore e attendi che l’agente abbia ricevuto i prompt inviati e concluso il turno.
- Per tornare a scrivere, fai clic sul **lucchetto chiuso** e conferma con **Sblocca**. Se un'altra sessione ha la scrittura nella stessa cartella, anche in standby, devi prima chiuderla o bloccarla.
- Il coordinatore può aprire una sessione in sola lettura con `apri_sessione` o bloccarne una con `blocca_sessione`. Solo tu puoi sbloccarla dalla finestra. Il coordinatore e i terminali liberi non hanno il lucchetto.
- Se una sessione bloccata chiede di aprire un altro progetto, anche la nuova sessione si apre in sola lettura.

Anche i comandi della shell approvati nella tessera restano in sola lettura sui progetti. Per gli appunti usa la cartella privata indicata da `TMPDIR`, eliminata alla chiusura del processo. L'agente può conservare la conversazione nelle proprie cartelle di servizio. L'editor della tessera permette di leggere e copiare il testo. Da qui non puoi aprire un terminale libero. Il blocco riguarda questa sessione. Le altre applicazioni, i servizi esterni e i terminali aperti separatamente mantengono i propri permessi.

Con il lucchetto chiuso Claude Code parte di proposito in **modalità piano** (`plan mode`). Può leggere il progetto e proporre modifiche. Cambiare modalità nel terminale lascia attivo il lucchetto. Claude può leggere le memorie del progetto in `memory/`. Solo una sessione sbloccata può aggiornarle.

La gabbia nasconde i dati del custode e la presa dei comandi. Tieni i progetti e le cartelle di servizio degli agenti separati dai dati di Jarvis CCode.

Su Mac e Linux, con il lucchetto chiuso, la gabbia nasconde le cartelle personali di SSH, GPG, Docker, Kubernetes e dei principali servizi cloud, i file delle credenziali Git e i file dei portachiavi. Blocca i socket abituali di Docker e degli agenti SSH e GPG. Altri file fuori dal progetto possono restare leggibili. Le credenziali ammesse per il programma sono accessibili anche ai suoi comandi.

**Limiti degli hook.** Anche i comandi avviati dall’agente ereditano il segreto della sessione (`REGIA_SEGRETO`). Possono usare `segnali.sock` a suo nome, per esempio inviare uno stato di fine turno, chiudere una propria richiesta o proporre l’apertura di un progetto. La finestra richiede comunque la tua conferma per le aperture soggette ad approvazione, i permessi e lo sblocco. Gli strumenti del coordinatore restano riservati al suo ruolo. Questi limiti valgono anche per Claude Code, Codex e Goose in scrittura.

**Profilo di Claude.** La gabbia nasconde le altre conversazioni, anche nello stesso progetto, e il file personale `~/.claude.json`. Il custode conserva nella copia temporanea il tema, lo stato della configurazione iniziale e la fiducia già concessa alla cartella corrente. Se apri una cartella nuova, la scelta resta a te. Le impostazioni e i plugin ammessi sono in sola lettura. Su Mac le sessioni bloccate non possono eseguire `/usr/bin/security`. Se usi il portachiavi per Claude, il custode fornisce alla sessione una copia temporanea in sola lettura. Anche i comandi della sessione possono leggere il token di accesso. Il token di rinnovo resta al custode, che prima della scadenza verifica con Claude che account e organizzazione rimangano gli stessi. Se l’accesso scade, rinnovalo da un terminale esterno e riapri la sessione.

Gli hook di avvio di Claude possono salvare il loro ambiente in `session-env/<uuid>` per la sola conversazione aperta. Su Mac il socket dei messaggi tra sessioni sta nella temporanea privata. Se hai impostato un percorso temporaneo troppo lungo per il socket, i messaggi possono restare disattivati. Se la pulizia dei file temporanei si interrompe, il custode la ritenta al riavvio.

Su Linux occorre **bubblewrap** funzionante (su Ubuntu, `sudo apt install bubblewrap`). Su Windows il processo isolato non raggiunge i server locali. Su macOS alcuni comandi di Codex che richiedono un secondo ambiente isolato possono fallire.

Se il custode non riesce a verificare la conversazione, preparare la protezione o riavviare l’agente, la sessione resta in standby. Riprova dalla ricerca con **⌘K**. Alla riapertura ritrovi la scheda, le domande e i mockup in attesa.

### La barra in alto

- **Cerca progetti e sessioni (⌘K)**: trova un progetto nelle cartelle dei progetti e lo apre, oppure riporta in primo piano una sessione aperta o ferma.
- **Da fare (n)**: le richieste del coordinatore che aspettano una tua scelta, per esempio aprire un progetto.
- **Docker**: la pulizia delle risorse lasciate dalle sessioni chiuse.
- **Guida**: questa guida.
- **La versione** (per esempio `v0.3.2`), sempre visibile anche nel titolo della finestra: un clic apre le **Novità**, cioè che cosa è cambiato in ogni versione. Si aprono anche dal menu Aiuto → Novità.
- **Avviso di versione nuova**: compare quando su GitHub c'è una versione nuova (vedi Aggiornamenti).
- **Risorse**: processore e memoria del Mac e quanta ne usano le sessioni e i loro server MCP. Passa sopra con il puntatore per il dettaglio.

### Aggiornare Claude Code, Codex o Goose senza chiudere

Un agente aperto continua con la versione con cui è partito. Aggiorna il programma da **▣ Terminale**, per esempio con `claude update`, poi scegli **Sessione → Riavvia tutte le sessioni**. Ogni agente, coordinatore compreso, riparte nella sua tessera con la stessa conversazione.

Chi sta lavorando, aspetta una risposta o ha una bozza riparte appena si libera. Un avviso dice quante sessioni restano.

### La pila e lo standby

Una sessione ferma e senza compiti esce dal mosaico dopo un po' (**Minuti prima della pila**). Resta viva e la ritrovi con ⌘K.

Se resta nella pila a lungo (**Ore nella pila prima dello standby**), Jarvis CCode la chiude per liberare memoria. Quando la scegli riparte da dove era, con la stessa conversazione.

Per liberare memoria subito, apri il menu **◐** della tessera e scegli **Sospendi ora**. Per la tessera attiva puoi anche usare **Sessione → Sospendi ora**. Per riprenderla, cercala con **⌘K** e premi Invio.

Puoi sospendere una sessione quando aspetta un prompt, anche se ha la tastiera. Se hai ingrandito la tessera in primo piano, riportala prima al mosaico con **⤡**. Spostare la tastiera su un’altra tessera lascia attiva la protezione, anche per il comando `regia sospendi`. Se stai scrivendo, se ci sono permessi, domande o mockup aperti, oppure se restano sottoagenti attivi o processi appesi, Jarvis CCode ti spiega perché la sessione resta aperta. Il coordinatore e i terminali liberi restano sempre fuori dallo standby.

Da un terminale esterno a Jarvis CCode, usa `regia elenco` per trovare l'id e `regia sospendi <id>` per sospendere la sessione. Il comando non è disponibile dal telefono o dall'interno delle sessioni.

### Aprire file, immagini, link e comandi

Con **⌘+clic** su ciò che compare in un terminale:

- **file di testo**: si apre nell'editor sopra il mosaico, alla riga indicata. ⌘S salva, ⌘F cerca, ⌘W o ✕ chiude. Se ci sono modifiche non salvate, Jarvis CCode chiede prima di chiudere. La sessione non sa del salvataggio: diglielo tu se serve (il coordinatore è avvisato).
- **immagine**: si apre in grande. Esc chiude.
- **link**: basta un clic, senza ⌘. Sul Mac la pagina si apre sopra il mosaico. **Stacca** la sposta in una finestra legata a Jarvis CCode, che si chiude con lui. ⌘W o ✕ chiude. Il browser di sistema non si apre da solo. Gli accessi ai siti restano salvati, separati da quelli di Safari e Chrome. Alcuni siti, come Google, possono rifiutare il login in una pagina incorporata: in quel caso usa un altro metodo, per esempio l’email. Su Linux e Windows trovi **Apri nel browser**.
- **comando**: si apre in un **terminale libero**, già scritto ma non avviato. Parte solo con il tuo Invio. **—** lo riduce a un pulsante in basso, ⌘W lo chiude.

### Terminali di servizio

Con **▣ Terminale** nella barra in alto apri la tua shell sopra il mosaico, utile per login, `sudo` e programmi interattivi. Parte nella cartella della sessione attiva, oppure nella tua casa se la sessione è bloccata o non ce n’è una. **+ Nuovo**, in basso a destra, ne apre un altro, fino a otto.

Ogni terminale è una finestra libera: trascinala dal titolo, ridimensionala dall’angolo in basso a destra e continua a usare le sessioni accanto. I tasti vanno dove hai fatto l’ultimo clic. **—** la riduce a un pulsante in basso, senza fermare niente; un clic sul pulsante la riapre dov’era. **▣ Terminale** le apre tutte a ventaglio e, se sono già tutte aperte, le riduce. ⌘W chiude il terminale che ha la tastiera. Sono fuori dalla gabbia e il coordinatore non li vede.

### Comandi da eseguire a mano

I comandi che chiedono una password, un accesso o i tuoi tasti non funzionano con `!` nella sessione: per esempio `sudo`, `gcloud auth login`, `ssh`, `git rebase -i`, `docker exec -it`. Jarvis CCode li **evidenzia** nel testo della sessione. Con un clic il comando compare già scritto in un terminale di servizio, nella cartella della sessione: controllalo e premi **Invio** per eseguirlo. Un comando che continua sulla riga dopo non si evidenzia, per non scriverlo a metà: allarga la tessera oppure copialo. Dalle sessioni in sola lettura il clic non apre il terminale.

### Trascinare immagini e file

Trascina uno o più file dal Finder su una sessione, sul coordinatore o sul terminale libero. Il bordo si accende e il percorso compare nella riga, pronto per il tuo Invio. Claude Code allega le immagini. Vale per i file sul disco: un’immagine trascinata direttamente da una pagina web va prima salvata.

### Mockup

Una sessione può mostrarti un mockup con lo strumento `mostra_mockup`. Apri il pannello sopra il mosaico, scegli una variante e approvala, chiedi una modifica o rimanda. La risposta torna alla sessione in attesa. Puoi anche rispondere scrivendo nel terminale della sessione: con Invio il mockup si chiude e l’agente legge il tuo messaggio.

Con almeno due varianti, **Affianca** apre il confronto a tutta finestra. Se le varianti sono più di tre, fai clic in alto sul nome di una variante visibile, poi su quella che vuoi mettere al suo posto. **Scegli questa** approva la variante della colonna e ha lo stesso effetto di **Approva**. Con **Esc** torni al pannello senza rispondere e ritrovi il commento che stavi scrivendo.

Sul Mac, scorri una pagina locale e le altre seguono in proporzione alla loro altezza. La vista web blocca le pagine esterne. Su Linux e Windows ogni colonna mostra il nome e l’indirizzo della variante. Usa **Apri nel browser** per vedere le pagine una alla volta, poi torna al confronto per scegliere. Su questi sistemi mancano l’anteprima incorporata e lo scorrimento sincronizzato.

Con **Approva** o **Chiedi modifica**, Jarvis CCode conserva per 30 giorni una scheda locale della scelta senza il commento e, sul Mac, una foto della variante in vista. Con **Rimanda** non salva nulla.

Su macOS e Linux, **Approva** spegne il server locale della variante scelta se la sessione lo ha avviato e nessun altro mockup aperto usa la stessa porta. Se vuoi tenerlo acceso, disattiva **Spegni il server del mockup dopo la decisione** in **Impostazioni → Generali**.

## Sessioni

- **Nuova sessione (⌘N)**: scegli una cartella e parte Claude Code lì dentro. La sessione che apri o riprendi diventa subito quella attiva, con la tastiera. Se nel frattempo ne scegli un'altra con un clic, resti lì. Quelle aperte dal coordinatore, dal telefono o da un'altra sessione non ti tolgono la tastiera.
- **Chiudi sessione (⌘W)**: chiude la sessione attiva.
- Una sessione può chiedere di aprire **un altro progetto** quando il lavoro lo richiede. Il comando `regia apri-progetto` è dentro l'app: se il coordinatore ha dubbi lo chiede a te in «Da fare».
- Ogni progetto può avere un file `REGIA.md` con nome e descrizione, usati dalla ricerca. Non tocca i file del progetto che già esistono.
- **Processi dimenticati**: se una sessione lascia processi o sottoagenti appesi, Jarvis CCode lo chiede alla sessione, che decide se chiuderli. Puoi spegnere la domanda nelle impostazioni.

### Permessi

Per approvare un permesso serve una tua azione. Anche quando autorizzi un comando della shell in una sessione in gabbia, il custode rifiuta i tentativi della sessione, del coordinatore e dei loro processi figli di rispondere al posto tuo, inviare tasti o sbloccare una sessione. Puoi controllare i rifiuti nel diario del custode.

La gabbia separa i comandi della finestra dai segnali delle sessioni. Anche un programma che si stacca dal terminale di Claude Code, Codex o Goose resta nella stessa gabbia. La finestra, il ponte del telefono e `regia` lanciato dal Terminale si identificano con una chiave che cambia a ogni avvio del custode. La gabbia nasconde questa chiave anche ai processi che si staccano dal terminale. Se sostituisci a mano i programmi, aggiornali e riavviali insieme al custode.

### Quando serve un altro progetto

Con il lucchetto aperto le sessioni possono leggere anche gli altri progetti. Per lavorare su un altro progetto chiedono alla sessione aperta su di esso o al coordinatore. Se la gabbia nega un’operazione, devono fermarsi e chiedere aiuto. Non devono riprovare né cercare di aggirare il blocco.

- Con `regia progetti <nome>` cercano la sessione che segue quel progetto. Possono fare una domanda a quella sessione o a `@coordinatore` con `chiedi_a_sessione` o `regia chiedi`. Fra sessioni aperte la domanda parte subito: la vedi nel mosaico e il coordinatore riceve sia la domanda sia la risposta. Se il progetto non ha una sessione aperta, confermi tu l’apertura. Per confermare anche la prima domanda fra due sessioni accendi **Conferma le domande fra sessioni** nelle impostazioni.
- Se manca la sessione, chiedono al coordinatore di aprirla con `regia apri-progetto <nome> --motivo "…"`. Puoi ricevere la richiesta in **Da fare**. Per le modifiche il lavoro resta alla sessione del progetto interessato.
- Se il coordinatore è spento e nessuna sessione può aiutare, chiedono a te.

### Deploy e rilasci

La gabbia impedisce a una sessione di firmare, pubblicare o modificare altri progetti. Quando le chiedi un deploy, la sessione può domandare di eseguire **uno script del progetto fuori dalla gabbia**, con lo strumento `esegui_deploy` o con `regia deploy --motivo "…" ./rilascia.sh 1.2.0`.

- **La prima volta decidi tu.** Vedi comando, cartella e motivo, con **Esegui** e **Nega**. Con il tuo sì lo script resta approvato.
- **Poi basta il coordinatore**, finché lo script non cambia. Se è spento, ha un dubbio o non risponde entro 5 minuti, la scelta torna a te.
- Il deploy gira in un **terminale di servizio**: aprilo con un clic su **▶** nella barra della sessione. Alla fine la sessione riceve l'esito e le ultime righe. Il terminale resta aperto.
- Si accettano solo script di shell (`sh`, `bash`, `zsh`) eseguibili dentro la cartella del progetto, fino a 100 KB, con argomenti semplici: niente variabili, apici o comandi concatenati. Un deploy per volta in ogni progetto.
- Con `#!/usr/bin/env bash` parte la bash del sistema (su Mac la 3.2). Se ti serve quella di Homebrew scrivi `#!/opt/homebrew/bin/bash`. Per la cartella dello script usa `$0`: `BASH_SOURCE` è accettato solo prima di un eventuale `<<`.
- Le sessioni in sola lettura non possono chiederlo e dal telefono non si può autorizzare. Per ora funziona su Mac e Linux.
- Se chiudi il terminale o fermi il custode, il deploy si interrompe.

**Che cosa controlla Jarvis CCode.** Parte il testo approvato, anche se nel frattempo il file cambia. L'approvazione riguarda però solo lo script indicato, non i file e i programmi che lo script usa a sua volta: una sessione può modificare quelli del progetto e quelli installati con Homebrew. Lo script gira con le tue credenziali e può toccare tutto ciò che puoi toccare tu. Approva solo script di progetti di cui ti fidi. Per togliere le approvazioni cancella `deploy.json` nella cartella dei dati.

### Registro delle decisioni

Apri **Sessione → Decisioni…** (⇧⌘D) per ritrovare le ultime 500 scelte su permessi, domande, mockup e discussioni fra sessioni. Puoi scegliere una sessione, filtrare per **Oggi**, **Ieri**, **7 giorni** o **Tutto** e cercare una parola nella domanda, nell’esito, nel nome della sessione o dello strumento. Seleziona una voce per vedere i dettagli e, se disponibile, la foto del mockup. **Esc** chiude il pannello.

Con **Rivedi decisione** puoi scegliere un’altra opzione o variante, oppure cambiare la risposta a un permesso o a una discussione. Quando fai clic sull’alternativa, il registro aggiunge una voce collegata alla prima e il custode mette in coda un messaggio per la sessione. Se usi il coordinatore, riceve un breve avviso. La sessione valuta se può ancora cambiare strada. **La revisione non autorizza alcuna azione** e non riapre le richieste. Se serve un permesso, la sessione deve chiederlo di nuovo.

Per un mockup, se il server locale della variante scelta risponde, ritrovi le varianti affiancate. La colonna con **scelta prima** indica la decisione che stai rivedendo. Usa **Scegli questa** su un’altra colonna per comunicarla alla sessione oppure **Esc** per tornare al registro. Se il server non risponde, puoi scegliere fra i nomi delle varianti e consultare la foto, se disponibile.

Il messaggio parte quando la sessione aspetta un nuovo prompt, senza bozze né richieste aperte. Se è sospesa, scegli **Riprendi**. Se è chiusa, puoi solo consultare le sue decisioni. **La coda è in memoria**. Chiudendo la sessione o riavviando il custode prima della consegna perdi il messaggio, anche se la revisione resta nel registro.

Il registro locale (`decisioni.jsonl` nella cartella dei dati) conserva le voci per 90 giorni e le foto restano disponibili per 30 giorni. Nei permessi trovi solo lo strumento e, quando possibile, il programma o il percorso relativo al progetto. Il registro esclude i comandi completi, i contenuti dei file, i commenti ai mockup e gli argomenti delle discussioni. Oscura i valori che sembrano segreti con «…». Vedi anche le scelte fatte dal telefono, ma dal telefono non puoi consultare il registro né rivedere le decisioni.

## Sessioni con Codex, Goose e modelli locali

**Jarvis CCode → Nuova sessione con…** (⇧⌘N) elenca con che cosa può partire una sessione:

- **Claude**: Claude Code con il tuo account, come sempre.
- **Codex** usa il tuo account ChatGPT. In scrittura esegue i comandi senza chiedere conferma, anche quando riprendi la conversazione dopo lo standby. Per esaminare codice senza modificarlo usa il lucchetto.
- **Goose** usa il fornitore della sua configurazione o il tuo abbonamento Claude se non ne ha uno. Le azioni rischiose te le fa confermare nel suo terminale (modalità *smart_approve*); con il lucchetto chiuso chiede il permesso per ogni strumento (*approve*). Rispondi lì. Gli hook di Jarvis CCode per Goose stanno in `~/.agents/plugins/jarvis-ccode` e fuori da Jarvis CCode non fanno nulla.
- **Profili salvati**: un modello di Unsloth Studio, o un server compatibile con l'API di Anthropic o di OpenAI (per esempio un'IA aziendale). Dai al coordinatore indirizzo, modello ed eventuale chiave: lui salva il profilo. Per un server Claude Code scrive anche un file di impostazioni in `profili/` nella cartella dei dati, usabile fuori con `claude --settings <file>`.
- **Modelli di Unsloth Studio**: Claude Code con un modello sul Mac, caricato ottimizzato (cache KV a 8 bit, uno slot per sessione, prompt ridotto). Vale solo per quella sessione: la configurazione di Claude non cambia. Il primo turno è lento, perché il modello legge il prompt di sistema.

La **★** accanto a un profilo lo rende il predefinito di ⌘N. Lo sceglie solo l'utente: il coordinatore può salvare profili, non renderli predefiniti.

Le sessioni con un modello locale o con un server segnato «da verificare» le guida il coordinatore: le propone, partono solo con il tuo sì in «Da fare» (vedi compito e profilo per intero), ogni loro fine turno gli arriva subito, la verifica e dà la direttiva successiva. Le tessere sono segnate «locale · modello», «Codex» o «Goose», ognuna col suo colore.

In fondo al pannello «Nuova sessione», sotto **Unsloth Studio**, scegli l'indirizzo di Unsloth (vuoto: 127.0.0.1:8888, o quello che dice Unsloth; solo indirizzi di questo Mac) e le variabili d'ambiente in più per le sessioni locali, scritte `NOME=valore` separate da spazi. Invio salva. Attribuzione spenta, niente traffico non essenziale, niente cache dei prompt e contesto uguale a quello caricato li imposta già Jarvis CCode.

Dal terminale: `regia profili`, `regia apri-con <profilo> <cartella>`, `regia locale <modello> <cartella> [compito]`, `regia profilo-predefinito [nome]`.

### Dove possono scrivere Claude Code, Codex e Goose

Se scegli `~/dev` come cartella dei progetti e apri `~/dev/api`, la sessione può leggere `~/dev/web` ma può modificare solo `api` dentro `~/dev`. Può scrivere nella tua cartella personale e altrove, con i permessi del tuo account. Su Mac e Linux la gabbia applica questi limiti anche alla shell, agli hook e ai processi figli. Protegge inoltre i dati del custode dalle modifiche e lascia disponibile solo la presa dei segnali di Jarvis CCode.

Il **coordinatore** usa una cartella temporanea, svuotata alla chiusura. Può leggere tutti i progetti. Per modificarli si rivolge alle rispettive sessioni. Le conferme di Jarvis CCode restano a te.

**Login e strumenti.** Con il lucchetto aperto gli agenti e il coordinatore usano il profilo reale, il portachiavi e gli agenti SSH e GPG. Puoi usare `git push`, `gh`, `ssh` e `docker` con le tue credenziali abituali. Claude Code e Goose mantengono le loro richieste di permesso. Codex in gabbia può eseguire comandi senza conferma (nel terminale vedi **YOLO mode**). Se `.git` rimanda a un’altra cartella protetta, come in alcuni worktree, la scrittura lì resta vietata.

**Su Mac**, per aprire un login o un’anteprima nel browser, usa per esempio `open https://example.com` oppure `open http://localhost:3000`. Il comando `open` della sessione accetta un solo indirizzo, senza opzioni. Puoi anche aprire in Safari un file esistente del tuo progetto con un URL come `file:///Users/anna/dev/api/anteprima.html`. Il custode verifica la richiesta e apre l’indirizzo. I percorsi semplici, `open -a`, i comandi diretti a `/usr/bin/open`, `launchctl` e `osascript` sono bloccati.

**Su Linux** installa `bubblewrap` e, per il portachiavi usato da Git e `gh`, `xdg-dbus-proxy` (su Ubuntu, `sudo apt install bubblewrap xdg-dbus-proxy`). Riavvia il custode dopo l’installazione. Il filtro D-Bus lascia passare il servizio delle credenziali e impedisce di avviare unità tramite `systemd --user`. Senza il filtro la sessione perde l’accesso al portachiavi D-Bus.

**Cartelle mancanti o cambiate.** La finestra ti avvisa se una cartella dei progetti non è disponibile all’avvio. Le altre restano protette. Se cambi la scelta o ricolleghi un disco, **riavvia le sessioni in scrittura già aperte e il coordinatore** per applicare i nuovi limiti. Se non scegli nessuna cartella, restano solo le protezioni del custode. Scegli la cartella che contiene i progetti. Se scegli tutta la casa, anche i profili dei programmi al suo interno possono diventare di sola lettura.

**Su Windows e su Linux senza bubblewrap** le sessioni in scrittura partono con un avviso nella finestra. Jarvis CCode non può impedire agli agenti e al coordinatore di modificare gli altri progetti o i dati del custode. Claude Code e Goose continuano a chiederti i permessi. Codex usa `workspace-write` con rete e senza richieste di conferma. Git può ricevere un errore su `.git/index.lock`.

Su Mac la sessione non parte mai senza gabbia. Su tutti i sistemi, se la gabbia è presente ma non funziona, il custode ferma l’avvio. Il lucchetto chiuso richiede sempre la gabbia.

**Limiti da tenere presenti.** Usa sessioni in scrittura solo per lavori di cui ti fidi. I comandi e i plugin possono leggere le tue credenziali e le altre conversazioni. Docker può modificare i file delle cartelle montate nei container. Le sessioni possono anche cambiare i file di avvio del tuo account, come `~/.zshrc` e le voci in `~/Library/LaunchAgents`. Quando in seguito apri un altro terminale o accedi al Mac, il sistema può eseguirli fuori dalla gabbia. Per limitare l’accesso ai segreti usa il lucchetto chiuso.

## Il coordinatore

Il coordinatore è una sessione speciale che segue le altre: ne legge lo stato, ti consiglia, scrive alle sessioni e propone di aprire progetti. **Non decide mai al posto tuo**. Usa il tuo abbonamento, niente chiavi API.

Apri **◆ Coordinatore ▾** (o **◆ Menu ▾** se lo spazio è poco) nella sua barra per scegliere la posizione. Jarvis CCode ricorda la posizione e la misura scelta per ciascuna disposizione, adattandola allo spazio disponibile.

- **Fascia in basso** è la disposizione iniziale. Trascina il bordo superiore per cambiarne l’altezza.
- **Colonna a sinistra** e **Colonna a destra** occupano tutta l’altezza del mosaico. Trascina il bordo interno per cambiare la larghezza.
- **Riquadro in basso a destra** lascia spazio alle tessere anche sopra il coordinatore. Trascina l’angolo in alto a sinistra per cambiare larghezza e altezza. L’altezza va a un quarto, un terzo, metà, due terzi o tre quarti: così le schede sopra restano in linea con quelle accanto.
- **Riquadro in basso a sinistra** è lo stesso, dall’altra parte: la sessione attiva sta a destra, a tutta altezza, e le altre fra lei e il bordo sinistro, anche sopra il coordinatore. Si ridimensiona dall’angolo in alto a destra.
- **Finestra separata** libera tutto il mosaico. Puoi spostarla su un altro schermo, ridimensionarla dai bordi e scegliere **Sempre in primo piano** dal suo menu. Su Linux il risultato dipende dal gestore delle finestre. Se chiudi questa finestra, anche con **⌘W**, il coordinatore torna alla posizione precedente e continua la stessa conversazione.

**Chi ti aspetta.** Accanto al coordinatore c’è una pila di tasselli ambra che pulsano: uno per ogni sessione che attende una tua risposta (permesso, domanda, progetto da aprire, mockup, deploy o un dialogo nel terminale), dalla più vecchia. Ogni tassello dice quale sessione è, che cosa chiede e da quanto. Un clic la porta in primo piano; quando hai risposto il tassello sparisce. La sessione in cui sei già non compare, se la richiesta è lì davanti a te: il tassello torna se la lasci senza rispondere. Se non entrano tutte, **+N** apre «Da fare». Con il coordinatore a tutta larghezza la pila è alla sua destra, nelle altre posizioni sotto di lui; a coordinatore spento i primi tasselli stanno nella sua barra. Chi aspetta solo un nuovo prompt non compare.

**Suggerimenti.** Quando una sessione ha finito il turno, il coordinatore può suggerirti il messaggio successivo: compare una riga **◆ Suggerimento** sul bordo del suo prompt (sotto il terminale con Codex e Goose). Fai clic per aprire la scheda con il testo intero e il motivo. **Invia** lo manda, **Modifica** lo mette nel prompt senza inviarlo, **Scarta** o la **×** lo tolgono, **Esc** richiude la scheda. Non parte mai da solo, non compare mentre la sessione lavora o mentre scrivi, e decade quando invii un altro messaggio.

Con **Auto** il testo del coordinatore si adatta alla larghezza disponibile e punta a circa 60 colonne, tenendo conto del fattore di ingrandimento. Nella fascia larga i caratteri superano quelli del mosaico al massimo del 25%. In una colonna stretta si riducono per lasciare almeno 40 colonne, se la dimensione minima lo consente. Per scegliere liberamente la grandezza usa **A−** e **A+** nella sua barra oppure, quando scrivi al coordinatore, **⌘−** e **⌘+** (Ctrl su Linux e Windows). La scelta resta salvata anche dopo la chiusura. Nelle altre tessere le scorciatoie continuano a regolare i caratteri del mosaico.

- In **Impostazioni → Coordinatore** scegli **Claude** o **ChatGPT (Codex)**, oppure **Nessuno**.
- **Voce all'avvio**: il coordinatore parte con la voce nativa del programma scelto.
- Quando una sessione fa una domanda, si ferma con un errore o finisce un turno con dei problemi (molti errori degli strumenti, password o credenziali, crash, qualcosa «non riuscito»), il coordinatore riceve un avviso in una riga appena è libero. Le fini turno senza problemi arrivano insieme, nel riepilogo successivo o al più dopo 10 minuti.
- **Avvisi fissi**: quando il contesto di una sessione supera l'85% e quando una sessione lavora da 10 minuti senza progressi, la tessera lo segnala e il coordinatore lo sa. Le due soglie si cambiano in **Impostazioni → Coordinatore** («Avviso di contesto alto», «Minuti prima di «bloccata»»).

### Revisioni con altri modelli

Il coordinatore può chiedere una **revisione** del lavoro di una sessione a **Codex** o a **GLM**:

- **avversariale**: cerca errori e casi trascurati;
- **sicurezza**: la fa solo GLM. Il coordinatore la chiede da solo per i progetti con commit nuovi, ogni tante ore (**Impostazioni → Revisioni di sicurezza**);
- **strumenti**: controlla che strumenti come `rtk` siano usati bene e consiglia skill utili. Per farla manda al revisore i comandi recenti e l'elenco delle skill.

Le revisioni del codice **partono da sole**, senza chiederti niente: il codice va al servizio esterno del revisore. Solo quella sugli **strumenti**, la prima volta per ogni progetto e revisore, la confermi tu dalla tessera, perché manda fuori anche i comandi recenti, che possono contenere segreti. I revisori lavorano sul progetto in sola lettura. La gabbia protegge le cartelle con le tue credenziali (`~/.ssh`, `~/.aws`, portachiavi, profili dei browser e simili). I rapporti stanno nei dati di Jarvis CCode e si aprono dalla tessera. Per il coordinatore sono dati da valutare, non ordini.

Su tutti i sistemi il custode filtra le variabili d’ambiente dei revisori e delle sessioni con il lucchetto chiuso. Passa solo le chiavi API del fornitore in uso. Per Goose conta il fornitore del profilo o, se manca, quello configurato in Goose. Il filtro riguarda le variabili ereditate. I file e gli script che l’agente può leggere possono contenere altre chiavi.

**Su Windows, macOS e Linux** ogni revisione con Codex usa una cartella privata temporanea (`CODEX_HOME`). Jarvis CCode crea un `config.toml` minimo per la revisione, senza importare i tuoi profili, comandi, server MCP o programmi di notifica. Il revisore non può scrivere nella tua cartella di Codex (di solito `~/.codex` o `%USERPROFILE%\.codex`).

Per mantenere l'accesso a Codex, Jarvis CCode copia nella cartella privata solo `auth.json`, se esiste. Accetta file fino a 1 MiB e rifiuta i collegamenti. Se Codex rinnova i token, Jarvis CCode controlla il file aggiornato e sostituisce l'originale solo se era già presente e nel frattempo non è cambiato. Alla fine elimina la cartella privata.

**Su Linux** la gabbia dei revisori è bubblewrap (`sudo apt install bubblewrap`): Jarvis CCode usa solo quello di sistema (`/usr/bin/bwrap` o `/bin/bwrap`, di root), mai uno trovato nel PATH, e senza bubblewrap funzionante il revisore non parte. Nella gabbia il revisore non vede gli altri tuoi programmi, ha una `/tmp` sua (niente agenti SSH e GPG, niente schermo), non raggiunge D-Bus e il portachiavi della sessione e riceve solo le variabili d'ambiente che gli servono (lingua, casa, chiavi e indirizzi delle API). La rete resta, perché i revisori parlano con i loro servizi. **Limite noto:** le socket Unix *astratte* (che non stanno in un file e vivono nella rete del computer, come quelle di alcuni D-Bus o di X11) restano raggiungibili; chiuderle richiederebbe un filtro seccomp.

**Su Windows** ogni revisione di Codex parte in un AppContainer separato. Codex può leggere il progetto, i programmi e i pacchetti che gli servono e le cartelle di sistema accessibili alle app. Il resto del profilo, comprese le chiavi SSH e le cartelle degli altri progetti, resta escluso. Codex può collegarsi a Internet, ma non alla rete locale né a `localhost`. GLM richiede uno script Bash e su Windows non è disponibile. Di conseguenza non sono disponibili le revisioni di sicurezza.

Codex scrive il rapporto in una cartella di lavoro. Se la revisione riesce, Jarvis CCode copia il rapporto nei propri dati. Per i file temporanei Windows assegna a Codex una cartella separata nell'AppContainer (`TEMP` e `TMP`), che viene eliminata insieme al profilo del container alla fine della revisione.

**Permessi su Windows.** A ogni apertura e chiusura di una sessione isolata o di una revisione, Windows aggiorna i permessi (ACL) del progetto e delle cartelle di servizio concesse. Nei progetti grandi può volerci tempo e i programmi di backup possono rilevare le modifiche. Le altre trascrizioni di Claude restano escluse. Se il custode si interrompe, al riavvio riprova a revocare i permessi e a eliminare i profili rimasti inutilizzati. Trovi gli eventuali errori in `custode.log`.

## Voce e dettatura

- **Dettatura (⌃⌥D)**, dal menu **Sessione**: detta nella sessione attiva, con la trascrizione che compare mentre parli.
- Serve **SoX** per il microfono. Se manca, Jarvis CCode propone di installarlo con Homebrew e lo installa con il tuo consenso.

## Aspetto

- **Tema**: colori dell'interfaccia e dei terminali. Altri temi si aggiungono come file `.toml` nella cartella `temi` dei dati di Jarvis CCode.
- **Effetto retrò**: scanline, bagliore, rumore e sfarfallio, con vari profili (ambra, fosforo, schermo curvo e altri). Pesa sulle prestazioni: Jarvis CCode misura quanto costa ogni fotogramma e, oltre i 2 ms, lo limita alla tessera attiva.
- **Per terminale**: il pulsante ◐ su una tessera dà a quel terminale un tema e un effetto suoi.
- **Carattere dei terminali**: meglio uno con le icone (Nerd Font).
- **Riduci il movimento**: niente animazioni per il primo piano e il pannello.

## Impostazioni (⌘,)

| Voce | Che cosa fa |
| --- | --- |
| Dimensione automatica dei caratteri | Si adatta al numero di terminali e alla finestra |
| Fattore di ingrandimento | Quanto più grande è il primo piano rispetto al mosaico |
| Dimensione minima | I caratteri non scendono mai sotto questa misura |
| Dimensione dei caratteri | Misura fissa, se l'automatica è spenta |
| Riduci il movimento | Primo piano e pannello senza animazioni |
| Carattere dei terminali | Il carattere usato nei terminali |
| Chiedi alle sessioni di chiudere gli appesi | Processi e sottoagenti dimenticati: decide la sessione |
| Minuti prima della pila | Dopo quanto una sessione ferma esce dal mosaico |
| Ore nella pila prima dello standby | Dopo quanto una sessione nella pila si chiude per liberare memoria |
| Revisioni di sicurezza | Ogni quante ore il coordinatore le chiede a GLM; «spente» le spegne |
| Coordinatore | Claude, ChatGPT (Codex) o Nessuno |
| Voce all'avvio | Il coordinatore parte con la voce |
| Tema, Effetto retrò, Profilo retrò | L'aspetto |

Le cartelle dei progetti (dove cerca ⌘K) sono nel file delle impostazioni, campo `cartelle`. Il valore predefinito è `~/dev`.

## Telefono

Sul Mac apri **Impostazioni → Telefono → Abbina un telefono**. Sblocca l'app sul telefono, inquadra il QR e controlla che il codice di sei cifre coincida prima di confermare sul Mac. Per aggiungere un altro computer scegli **Abbina un altro Mac** dal menu dell'app e ripeti i passaggi sul nuovo Mac.

Con l'app aperta, il telefono si collega a tutti i Mac abbinati. Una riga per Mac indica lo stato e l'ora dell'ultimo aggiornamento. Se uno è irraggiungibile, il telefono riprova mentre puoi continuare a usare gli altri.

- **Tutti** mostra nella stessa schermata permessi, domande, mockup, stato dei coordinatori e sessioni con i rispettivi allarmi. Le sessioni che aspettano te vengono prima, raggruppate per Mac. Il nome colorato indica da dove arriva ogni voce.
- **Solo Mac mini**, per esempio, limita l'elenco, la ricerca e il mosaico a quel Mac. L'app ricorda il filtro al prossimo avvio. Con un solo Mac i filtri e le etichette spariscono.
- Tocca una sessione per aprire la **Conversazione** o un coordinatore per scrivergli nella sua chat, anche a voce. Le risposte vanno al Mac della scheda. Per **+**, **Revisioni**, il pulsante **Coordinatore**, **Relay** e **Dimentica il Mac**, con **Tutti** scegli su quale Mac agire. Con un filtro l'app usa il Mac selezionato.

In sottofondo i collegamenti si chiudono e puoi ricevere notifiche se le hai configurate sui Mac. Una notifica con una sessione apre quella del Mac che l'ha inviata, anche se il filtro la nasconde. Per **Consenti** devi leggere il comando e confermare con la biometria o il codice del telefono. Il riquadro e la Live Activity mostrano l'ultimo totale noto delle attese di tutti i Mac, indipendentemente dal filtro.

Per esplorare la schermata scegli **Prova senza Mac** all'abbinamento o dal menu. Puoi provare i filtri con un Mac mini e un MacBook finti. Durante la prova i Mac reali rimangono scollegati. **Esci** ripristina i collegamenti e il filtro che avevi scelto.

### Conversazione

Nell'elenco e nel mosaico, tocca una sessione per leggere i tuoi messaggi a destra e le risposte dell'agente a sinistra. Con **A−** e **A+** regoli il testo a partire dalla dimensione scelta nel sistema. L'app ricorda la regolazione. Puoi scorrere in orizzontale i blocchi di codice. I link mostrano la destinazione e restano inattivi.

Tocca la riga di uno strumento per vedere il comando o il file, l'esito e un estratto del risultato, se disponibile. Tocca di nuovo per richiuderla. Il Mac abbrevia i testi lunghi e filtra le variabili d'ambiente riconoscibili negli estratti. Evita di scrivere segreti in chat.

Con la vista aperta l'app controlla ogni due secondi se ci sono novità. In fondo segui i nuovi messaggi automaticamente. Se risali, mantieni il punto di lettura. Usa **Messaggi precedenti** per andare più indietro. Se nel frattempo è arrivata più di una pagina, **Nuovi messaggi** ti porta all'ultima.

Il livello scelto sul Mac stabilisce cosa puoi fare dal telefono.

- **Osserva** permette di leggere la conversazione. Il Mac manda sul collegamento cifrato fino a 40 messaggi per pagina, entro 64 KiB.
- **Risponde** permette anche di rispondere alle domande e ai permessi nelle schede. Per **Consenti** leggi il comando fino in fondo e conferma con la biometria o il codice del telefono.
- **Completo** permette anche di scrivere o dettare. Con **Detta** prepari una bozza, poi tocca **Invia**. Lo stato sopra il campo indica se l'agente lavora, aspetta un prompt o ha una richiesta aperta. L'invio si ferma se manca il collegamento, lo stato è sconosciuto o devi prima rispondere. Se si interrompe dopo l'inserimento del testo, controlla il terminale prima di riprovare.

Se il programma sul Mac non supporta l'incolla protetto, la conversazione sostituisce gli a capo con spazi per evitare di inviare il messaggio a metà.

Per vedere lo schermo originale apri **⋯ → Terminale**. Se il Mac non riesce a leggere la trascrizione, puoi usare direttamente **Apri il terminale**. Per Goose serve un file JSONL della singola sessione. Con il solo archivio condiviso usa il terminale.

## Docker

Il pulsante **Docker** elenca le risorse lasciate dalle sessioni chiuse: container, reti, immagini e volumi con l'etichetta di Jarvis CCode. Le rimuove con la tua conferma. I volumi avvisano che i dati si perdono. La cache di build è solo mostrata. Le risorse senza etichetta e i Docker remoti non vengono mai toccati.

## Aggiornamenti

Jarvis CCode guarda l'ultima release su GitHub all'avvio e ogni 6 ore. Se il controllo non riesce, riprova dopo 15 minuti.

1. Nella barra compare **«Jarvis CCode X disponibile · Aggiorna»**: un clic scarica la versione e ne verifica l'impronta sha256, l'identificativo e la versione.
2. Compare **«Riavvia per passare a X»**. Se il riavvio chiuderebbe revisioni in corso o il terminale libero, Jarvis CCode lo dice e aspetta un secondo clic.
3. Jarvis CCode si chiude. Se ci sono modifiche non salvate nell'editor, prima chiede. Uno script sostituisce l'app e la riapre, e le sessioni riprendono.

Se la versione nuova non si apre entro 15 secondi, torna quella di prima: non resti mai senza Jarvis CCode.

## Diario

Jarvis CCode scrive quello che fa in `~/Library/Logs/jarvis-ccode/finestra.log` e `custode.log`. Il diario registra il tipo e il numero dei messaggi, mai il testo che scrivi, i tasti o i segreti. Il file è leggibile solo da te e ruota a 10 MB. Per spegnere il dettaglio avvia Jarvis CCode con `REGIA_DEBUG=0`.

Se qualcosa non va, il diario è la prima cosa da guardare e da allegare a una segnalazione.

## Dati e privacy

- I dati stanno in `~/Library/Application Support/jarvis-ccode`: stato delle sessioni, cartella del coordinatore e rapporti delle revisioni.
- I socket del custode sono accessibili solo al tuo utente del Mac. Le sessioni non possono comandare il custode.
- Jarvis CCode non manda niente in rete da sé, tranne il controllo delle versioni su GitHub e le revisioni chieste dal coordinatore.
- Le cartelle col nome di prima (Regia) passano a Jarvis CCode da sole al primo avvio.

## Scorciatoie

Su Linux e Windows al posto del tasto Comando del Mac c'è **Ctrl+Maiusc**, come nei terminali di quei sistemi: Ctrl da solo resta alle sessioni (Ctrl+C interrompe, Ctrl+W cancella la parola). Fanno eccezione Ctrl+clic, Ctrl+, per le impostazioni, Ctrl+F nell'editor, Ctrl+più e Ctrl+meno per la grandezza del testo e F1 per la guida; nei campi di testo (ricerca, nome di un progetto) Ctrl+V incolla. Dentro l'app questa guida mostra già i tasti del tuo sistema.

| Tasti | Azione |
| --- | --- |
| ⌘K | Cerca progetti e sessioni |
| ⇧⌘D | Apre il registro delle decisioni |
| ⌘N | Nuova sessione |
| ⌘W | Chiude la sessione o la finestra sopra il mosaico |
| ⌘, | Impostazioni |
| ⌘? | Guida |
| ⌘S | Salva nell'editor |
| ⌘F | Cerca nell'editor |
| ⌃⌥D | Dettatura |
| Clic su ⤢ o ⤡, oppure doppio clic sulla barra del titolo | Porta la tessera in primo piano o torna al mosaico automatico |
| ⌘+clic | Apre file, immagini, link e comandi da un terminale |
| Esc | Chiude la finestra sopra il mosaico |
| ⌘Q | Esce da Jarvis CCode e permette di ibernare le sessioni o lasciarle al lavoro |
