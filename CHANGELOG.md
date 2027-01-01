# Changelog

Le novità di Jarvis CCode, versione per versione. Si leggono anche dentro l'app: un clic sulla
versione nella barra in alto, o il menu Aiuto → Novità.

Regole: a ogni funzione nuova, miglioramento o correzione si aggiunge una voce sotto
`## [Unreleased]`, nello stesso commit del codice, in una delle sezioni `### Novità`,
`### Miglioramenti`, `### Correzioni`. Una voce è una riga `- testo`, scritta per chi usa l'app.
Versione, data e ora (italiana) le scrive `crates/finestra/rilascia.sh`: non rinominare
`[Unreleased]` a mano.

## [Unreleased]

## [v0.5.30] - 2027-01-02 00:25

### Novità

- Le istanze si parlano e si affidano lavori direttamente, senza passare dal coordinatore e senza conferme, quando usano lo stesso account. Chi affida un lavoro prosegue subito e riceve l'esito come messaggio; se il progetto è chiuso si apre da solo.
- Un'istanza che chiude il messaggio chiedendoti una decisione o un ok, per esempio «Procedo?», diventa gialla e compare fra le cose in sospeso, in basso e in «Da fare», finché rispondi. Se non serve rispondere la togli con ×. Anche il telefono la segna come «Aspetta te».

### Miglioramenti

- Fra istanze con account diversi il lavoro passa da solo al coordinatore, che lo inoltra senza un tuo clic. Se è spento, l'istanza lo sa subito e prosegue.
- Se chiudi il lucchetto a un'istanza, i lavori che ha affidato e non sono ancora partiti li decidi tu. Se chiudi il collegamento fra due istanze, i messaggi in attesa non partono e chi li ha scritti lo sa.
- Ogni istanza può vedere quali altre sono aperte o in standby, e una domanda a una sessione in standby la riprende.
- Tutto ciò che aspetta una tua risposta è dello stesso giallo: tessere, riquadri, elenco in basso e «Da fare».

### Correzioni

- Un'istanza può fare una seconda domanda alla stessa sessione senza aspettare la prima risposta, e quando una domanda non può partire il messaggio spiega come proseguire.
- I messaggi lunghi scritti da Jarvis CCode in una sessione, come proposte e domande, arrivano interi. Oltre circa 2.000 caratteri Claude Code ne perdeva qualcuno.
- Un terminale aperto nella cartella di un progetto non viene più scambiato per la sua sessione quando un'altra istanza chiede di aprirlo.

## [v0.5.29] - 2027-01-01 17:47

### Correzioni

- Una domanda di Claude Code si vede subito nella chat appena porti la sessione in primo piano, e anche se arriva mentre ce l'hai davanti. Prima spariva col riquadro e restava solo nella barra in alto, per un minuto.
- Nella sessione attiva una domanda che la chat non può mostrare, per esempio rimasta da un riavvio, ha il riquadro al centro come nelle altre.
- Un clic su una domanda del coordinatore porta al suo terminale, dove la leggi e rispondi.
- Dopo il login una sessione con il lucchetto chiuso non resta più su «Please run /login»: su Mac riceve l'accesso nuovo entro pochi secondi, senza riavviarsi, e una domanda di un'altra sessione in sospeso non blocca più la ripartenza. La domanda le viene riproposta.
- Su Mac le sessioni con il lucchetto chiuso non perdono più l'accesso dopo qualche ora, quando un'altra sessione lo rinnova, la rete manca o il Mac è stato in stop.
- Il terminale di accesso dice che basta completare il login nel browser: il codice serve solo se il browser lo mostra.

## [v0.5.28] - 2027-01-01 11:13

### Miglioramenti

- Le sessioni attive di recente restano sempre accanto a quella in primo piano: chi ha appena finito e quella che hai appena lasciato non finiscono più dall'altro lato. Si allontanano dopo 15 minuti senza attività.
- La misura delle sessioni segue il lavoro: fra le vicine, chi ha qualcosa in corso è un po' più grande di chi è fermo.

### Correzioni

- Il nome di una sessione si legge sempre, anche nelle tessere piccole. Dei collegamenti con altre sessioni, se non c'è posto, resta il numero: **⇄ +2**, con l'elenco al passaggio del mouse.

## [v0.5.27] - 2026-12-31 01:56

### Novità

- I comandi proposti dagli agenti si riconoscono quasi tutti, non più solo quelli con password o accesso: hanno un fondo colorato e **un clic li avvia** in un terminale. Quelli ricomposti da più righe, con un segnaposto da riempire o letti nell'output di uno strumento si scrivono soltanto e aspettano il tuo Invio.
- Il consiglio del coordinatore sotto una sessione ora serve a qualcosa: un clic lo apre per intero e **Metti nel prompt** lo scrive nella sessione, da adattare e inviare. Si toglie con la × e sparisce al messaggio successivo.
- I terminali in basso si chiudono con una **×**, sulla finestra e sul pulsante.

### Miglioramenti

- I terminali nati per un comando, un deploy o un accesso si chiudono da soli dopo 10 minuti che nessuno li usa. Quelli aperti da te restano.
- Nessun limite al numero di terminali aperti: prima erano al più otto.

### Correzioni

- Il riquadro «Ha un mockup da mostrarti» e gli altri al centro di una sessione si chiudono con una **×** o con un clic fuori. La richiesta resta nella barra della sessione.
- Il consiglio del coordinatore era tagliato e, con molte sessioni, scritto troppo piccolo: ora la riga resta leggibile.
- Login e cambio di account con il lucchetto chiuso: `/login` di Claude Code apre un terminale di accesso, con il browser, dove il codice viene accettato. Poi le sessioni bloccate ripartono da sole con il nuovo account e la stessa conversazione.
- Anche con il lucchetto aperto, un clic su un link di accesso apre il browser di sistema e non più una pagina dentro Jarvis CCode, che Google e altri siti rifiutano.
- Le pagine aperte dentro Jarvis CCode hanno **Apri nel browser**, anche sul Mac: serve quando una pagina porta a un login che lì non riesce.
- Un terminale aperto nella tua cartella utente non impedisce più di aprire o far ripartire le sessioni bloccate.
- Dopo `/login`, `/model` e gli altri comandi locali non serve più scrivere un messaggio perché il lucchetto e **Riavvia tutte le sessioni** funzionino.

## [v0.5.26] - 2026-12-30 00:43

### Miglioramenti

- Nessun limite al numero di sessioni aperte: tolti il massimo di 12, le tre aperture all'ora per sessione e le sei in tutto. Anche una sessione aperta da un'altra può aprire progetti. Ogni cartella ha sempre una sola sessione.

## [v0.5.25] - 2026-12-29 12:29

### Miglioramenti

- Jarvis CCode non chiede più autorizzazioni sue: aperture di progetti, domande fra sessioni, revisioni e deploy partono subito. L'unico permesso è quello che l'agente ti chiede nel suo terminale. Attenzione ai deploy: se l'agente lavora senza chiedere permessi, partono senza un tuo sì.
- I permessi si danno solo nel terminale: niente più riquadro e pulsanti **Consenti** e **Nega** sopra la sessione. Chi ne aspetta uno resta segnalato accanto al coordinatore e un clic ti porta lì.
- Il coordinatore Claude ti chiede il permesso, nel suo terminale, prima di aprire una sessione. Se non rispondi entro un minuto vale un no e prosegue.
- Troppe aperture chieste dalle sessioni si rifiutano subito, con il motivo, invece di restare in attesa di una tua risposta.

### Correzioni

- Le sessioni di Claude Code restavano ferme per minuti o ore su «In attesa della risposta dell'utente»: ora un mockup, una domanda a un'altra sessione o un deploy passano in sottofondo dopo tre secondi, la sessione prosegue e riceve la risposta quando arriva. Vale per le sessioni aperte o riprese dopo l'aggiornamento.
- Anche Codex e Goose non restano più fermi su un mockup, una domanda a un'altra sessione o un deploy: proseguono dopo tre secondi e la risposta arriva come messaggio.
- Un permesso di Claude Code o Codex a cui nessuno risponde non blocca più la sessione: dopo un minuto scade con un no, la sessione prosegue e ti dice che cosa è rimasto da autorizzare.
- Una domanda di Claude Code senza risposta non blocca più la sessione: dopo un minuto o due prosegue da sola.
- Una sessione con un mockup ancora da guardare riceve lo stesso le domande delle altre.

## [v0.5.24] - 2026-12-26 09:15

### Miglioramenti

- Tolto l'avviso all'avvio sulla versione di Claude Code diversa da quella provata: Claude Code si aggiorna di continuo e l'avviso compariva quasi sempre, senza niente da fare. Non arriva più nemmeno al coordinatore.
- Le sessioni in scrittura e il coordinatore lavorano in piena libertà: niente più gabbia di sistema. Si compila anche con Xcode e SwiftPM, e `open`, `launchctl` e gli altri comandi funzionano come nel Terminale. Codex, che non chiede conferme, ora non ha più limiti di sistema attorno. Per una sessione che non deve toccare niente resta il lucchetto chiuso.
- Ogni istanza sa di dover lavorare solo nella sua cartella, di passare il resto alla sessione di quel progetto e di avvisarla dei cambiamenti che la riguardano. Se con i suoi strumenti modifica un file di un altro progetto, il coordinatore riceve un avviso e controlla.

## [v0.5.23] - 2026-12-23 01:03

### Miglioramenti

- Quando scegli una sessione la vedi arrivare: vola dal suo posto a quello grande sopra le altre, con un contorno acceso, mentre le altre si attenuano. Dura meno di due decimi di secondo.
- La pila di chi ti aspetta non segnala più la sessione in cui sei già, se la richiesta è lì davanti a te. Se te ne vai senza rispondere, il tassello torna.
- Il messaggio che il coordinatore ti suggerisce è più chiaro e non disturba: una riga **◆ Suggerimento** sul bordo del prompt, che non copre testo. Un clic la apre in una scheda col testo intero, il perché e **Invia**, **Modifica** o **Scarta**. Compare solo quando la sessione ha finito e tu non stai scrivendo, e sparisce se vai avanti con un altro messaggio.

### Correzioni

- Con il coordinatore in un riquadro in basso le sessioni saltavano da un posto all'altro senza animazione: ora si muovono come nelle altre posizioni.
- Un mockup aperto dalla sessione in cui stai scrivendo si vede subito, nel riquadro al centro con **Guarda**: prima c'era solo una scritta nella barra e la sessione sembrava bloccata.
- Se a un mockup rispondi scrivendo nel terminale, la sessione legge il messaggio e prosegue. Prima restava ferma ad aspettare il pannello.

## [v0.5.22] - 2026-12-22 18:17

### Novità

- **Sessione → Riavvia tutte le sessioni**: dopo aver aggiornato Claude Code, Codex o Goose, gli agenti ripartono con la versione nuova e la stessa conversazione, senza chiudere Jarvis CCode. Chi sta lavorando riparte appena ha finito.
- **Chiudi tutto e riparti da zero**, fra le scelte di ⌘Q, e **Sessione → Chiudi tutte le sessioni…**: dopo una conferma chiude ogni sessione, che non si riapre da sola.
- Accanto al coordinatore c'è la pila di chi ti aspetta: un tassello ambra che pulsa per ogni sessione che attende una tua risposta, dalla più vecchia. Un clic la porta in primo piano; quando hai risposto il tassello sparisce.

### Miglioramenti

- I terminali di servizio sono finestre libere sopra le sessioni: si spostano trascinando il titolo, si ridimensionano dall'angolo e non bloccano né oscurano niente. Puoi scrivere in una sessione col terminale aperto accanto.
- **▣ Terminale** apre a ventaglio tutti i terminali. Con **—** ognuno si riduce a un pulsante in basso a destra, in una striscia che non copre le sessioni.
- Le schede piccole sono tutte allineate a una griglia: in ogni zona hanno la stessa misura, oppure esattamente il doppio. Niente più schede diverse per pochi punti.
- I bordi si trascinano a scatti: la sessione attiva e il coordinatore di un ventesimo alla volta, il confine fra schede grandi e piccole di un dodicesimo, l'altezza del riquadro del coordinatore a un quarto, un terzo, metà, due terzi o tre quarti. Le misure salvate si portano da sole allo scatto più vicino. Le singole schede piccole non si ridimensionano più una per una.

### Correzioni

- Nei terminali i prompt di oh-my-zsh e simili (frecce, ramo di git, lucchetto) si vedono con qualunque carattere, senza riquadri strani né righe spostate.
- Il terminale di servizio con zsh ritrova la cronologia dei tuoi comandi e la aggiorna: prima ne usava una vuota, persa alla chiusura.

## [v0.5.21] - 2026-12-22 14:47

### Novità

- Il coordinatore può stare anche nel riquadro in basso a sinistra: **◆ Coordinatore → Riquadro in basso a sinistra**. La sessione attiva sta allora a destra, a tutta altezza, con le altre accanto e sopra il coordinatore.
- Le sessioni possono fare deploy e rilasci: chiedono di eseguire uno script del progetto fuori dalla gabbia, in un terminale che puoi guardare. La prima volta decidi tu, poi basta il coordinatore finché lo script non cambia. Ogni scelta resta nel registro delle decisioni.
- Quando una sessione che non è quella attiva aspetta una tua scelta, al suo centro compare un riquadro ben visibile con i pulsanti per rispondere. Se la porti in primo piano, la richiesta torna nella barra in alto.
- Chi sta lavorando si riconosce a colpo d'occhio: una stellina verde animata accanto al nome e la barra del titolo che si colora di verde. Con «Riduci movimento» il segno resta, ma fermo.

### Miglioramenti

- Le sessioni che lavorano o aspettano te stanno accanto a quella scelta e sono più grandi; quelle ferme sono piccole e più lontane.
- Il mosaico si muove molto meno: ogni tessera tiene il suo posto, chi finisce si riduce solo dopo 20 secondi e niente si sposta mentre hai il mouse sopra una tessera. Scegliendo un'altra sessione, le due si scambiano il posto.
- La sessione attiva sta sempre in alto a sinistra e prende tutta l'altezza, fino al coordinatore se è in basso. Occupa il 60% della larghezza e non si riduce quando cambiano le altre, che si dividono lo spazio a destra. Trascina il suo bordo per scegliere un'altra misura.
- Quando passi a scrivere al coordinatore, l'ultima sessione scelta resta grande e al suo posto.
- Quando apri o riprendi una sessione, diventa subito quella attiva e puoi scriverci senza cliccarla. Le sessioni aperte dal coordinatore o dal telefono non ti tolgono la tastiera.
- Le revisioni del codice con Codex e GLM partono da sole, senza chiederti conferma. Resta da confermare, la prima volta, solo quella sugli strumenti, perché manda fuori i comandi recenti.

### Correzioni

- Il pannello del coordinatore scorre con il trackpad e la rotella, con Claude e con Codex, anche se la tastiera è su un'altra sessione.
- Il secondo clic di un doppio clic non sceglie più la sessione che nel frattempo è finita sotto il puntatore.
- L'uscita e l'ibernazione non restano più appese quando il custode non riesce a chiudere subito le sue connessioni, per esempio con troppi file aperti.
- I suggerimenti che Claude Code propone nella riga del prompt sono più spenti del testo normale: prima sembravano già scritti. Vale per tutto il testo attenuato nei terminali.

## [v0.5.20] - 2026-12-22 11:43

### Novità

- I comandi che hanno bisogno di un terminale vero (`sudo`, accessi come `gh auth login`, `ssh`, `docker exec -it`…) sono evidenziati nelle sessioni. Con un clic si aprono in un terminale di Jarvis CCode già scritti, e partono quando premi Invio.
- Con **▣ Terminale** nella barra apri uno o più terminali di servizio dentro Jarvis CCode, anche senza sessioni aperte. Partono nella cartella della sessione attiva. Passi da uno all'altro con le schede, ✕ li nasconde e ⌘W chiude quello in vista.
- Sul Mac i link nei terminali sono sottolineati e si aprono con un clic in una pagina dentro Jarvis CCode, anche dal coordinatore. Funzionano pure gli indirizzi spezzati su più righe e quelli nascosti sotto un testo. Al passaggio del puntatore leggi l'indirizzo vero.
- Dalla pagina puoi tornare indietro, ricaricare e copiare l'indirizzo. **Stacca** la sposta in una finestra di sistema che resta legata a Jarvis CCode e si chiude con lui. Gli accessi ai siti restano salvati, così entri in claude.ai una volta sola.

### Miglioramenti

- Le sessioni aperte si fanno domande senza chiederti ogni volta conferma, e il coordinatore segue domande e risposte. Per aprire un progetto decidi sempre tu. Se vuoi tornare a confermare, accendi **Conferma le domande fra sessioni** nelle impostazioni.
- Il clic su una tessera è immediato: prima il mosaico aspettava mezzo secondo un eventuale doppio clic. Anche l’animazione dura circa la metà.
- Passando il mouse su una tessera, bordo e barra del titolo si illuminano leggermente, così vedi quale stai per scegliere.

### Correzioni

- Puoi trascinare immagini e file su una sessione, sul coordinatore o sul terminale libero, come in un terminale normale. Il percorso arriva già scritto e Claude Code allega le immagini. La sessione che riceve il file prende la tastiera e parte solo con il tuo Invio.
- ⌘+clic su un link non lo scrive più in un terminale come se fosse un comando.
- Le sessioni in sola lettura e i revisori non possono leggere gli accessi salvati delle pagine aperte in Jarvis CCode.

## [v0.5.19] - 2026-12-21 17:05

### Novità

- Con ⌘Q puoi ibernare le sessioni o lasciarle al lavoro in background e ricordare la scelta. Alla riapertura recuperi le bozze e scegli se continuare i turni interrotti, anche dopo un riavvio del Mac.
- Sul telefono le sessioni si aprono nella vista Conversazione. Tocca uno strumento per vedere il risultato, rispondi alle richieste nelle schede e scrivi o detta un messaggio. Regola il testo con A− e A+ e ritrova il terminale nel menu ⋯.
- Sul telefono puoi leggere i messaggi delle sessioni e risalire nella cronologia anche con il livello Osserva. Il Mac invia solo la pagina richiesta e abbrevia i risultati degli strumenti.
- Quando scrivi dalla conversazione, il Mac verifica che la sessione sia ancora la stessa e che non ci siano richieste aperte, anche prima di premere Invio.

### Miglioramenti

- Anche nella chat del coordinatore puoi leggere elenchi e grassetto e scorrere in orizzontale i blocchi di codice.
- Nella documentazione dell'app per Android e iOS trovi le foto della vista Conversazione, anche con uno strumento aperto e con i caratteri ingranditi.

### Correzioni

- In automatico il testo del coordinatore resta proporzionato al mosaico anche nella fascia larga. Le tessere conservano spazio per almeno sei righe di testo e circa trenta colonne, anche quando cambi sessione o trascini un bordo. Un clic semplice lascia intatte le proporzioni salvate.
- Dopo l’ibernazione anche il coordinatore Codex riprende la sua conversazione quando Codex ne ha comunicato l’identificativo.
- Su Mac e Linux le sessioni ricevono il segnale di chiusura del custode e hanno il tempo di salvare la conversazione prima dell’uscita.
- Sul telefono, se il Mac cambia una domanda o le sue opzioni, la scheda cancella le scelte precedenti per evitare di inviare una risposta sbagliata.

## [v0.5.18] - 2026-12-21 11:27

### Novità

- Puoi tenere il coordinatore in basso, di lato, in un riquadro o in una finestra separata anche su un altro schermo. Regola i caratteri con A−, A+ e Auto e trascina i bordi per ridimensionare anche le tessere. Jarvis CCode ricorda le tue scelte.

### Correzioni

- Su Mac e Linux il custode recupera i nuovi turni di una conversazione Codex ripresa anche se nel frattempo si apre un altro terminale.

## [v0.5.17] - 2026-12-21 11:12

### Miglioramenti

- Anche Goose, con il lucchetto aperto, lavora nella gabbia come Claude Code e Codex: vede tutto ma non può scrivere negli altri progetti né nei dati di Jarvis CCode. Su Windows e su Linux senza bubblewrap la finestra ti avvisa che manca la protezione.

## [v0.5.16] - 2026-12-21 10:05

### Miglioramenti

- Su Mac puoi ancora usare `open` per aprire nel browser un indirizzo HTTP o HTTPS oppure l’anteprima di un file del tuo progetto. Il custode controlla l’indirizzo.
- La finestra segnala le cartelle dei progetti mancanti e ti ricorda quando riavviare le sessioni e il coordinatore per applicare le nuove cartelle.
- La finestra ti avvisa dei limiti di scrittura su Windows e quando Goose parte senza gabbia.

### Correzioni

- Su Linux senza bubblewrap Claude Code e Codex partono lo stesso con un avviso nella finestra; Codex in quel caso usa il proprio sandbox e non salta le conferme. Su Mac, o se la gabbia c’è ma non funziona, la sessione non parte.
- Su Mac e Linux Claude Code, Codex e il coordinatore non partono se manca la gabbia e non possono affidare comandi esterni ai servizi di avvio del sistema. Su Linux il portachiavi di Git e GitHub richiede `xdg-dbus-proxy`.
- Il custode verifica l’identità della finestra, del ponte del telefono e di `regia` anche quando un processo si stacca dal terminale.
- Su Mac la protezione degli altri progetti e dei dati del custode comprende anche la creazione di collegamenti fisici ai loro file.
- Su Linux, come su Mac, le sessioni protette non possono spostare o rinominare le cartelle che contengono i progetti o i dati del custode. La cartella personale resta scrivibile.
- Su Mac e Linux il custode avvisa nel diario se all’avvio di una sessione in scrittura manca una cartella dei progetti scelta nelle impostazioni.

## [v0.5.15] - 2026-12-21 07:39

### Miglioramenti

- Ogni tessera ha nella barra un pulsante «×» per chiudere la sessione: il primo clic chiede conferma, il secondo chiude (come Cmd+W).
- Con il lucchetto aperto Claude Code, Codex e il coordinatore usano il tuo login, il portachiavi, SSH, GitHub e Docker. Possono leggere tutti i file accessibili al tuo account.
- Su Mac e Linux, nelle cartelle dei progetti che hai scelto ogni sessione può modificare solo il proprio progetto. Il coordinatore affida le modifiche alle sessioni. Fuori da queste cartelle restano i normali permessi del tuo account, salvo le protezioni di Jarvis CCode.
- Se serve lavorare su un altro progetto, Claude Code e Codex sanno chiedere aiuto alla sessione giusta o al coordinatore e chiedere di aprirne una.
- Su Windows e quando la protezione di sistema manca, un avviso segnala che gli altri progetti potrebbero essere modificati. Codex mantiene il proprio sandbox.

### Correzioni

- Al riavvio il custode applica le cartelle dei progetti scelte anche prima che si colleghi la finestra.
- Su Windows, quando non ci sono terminali attivi, il custode evita di rifiutare i comandi della finestra a causa di vecchi identificativi di processo.
- Quando la gabbia è attiva, anche i processi che si staccano dal terminale di Claude Code o Codex restano esclusi dai comandi riservati alla finestra.

## [v0.5.14] - 2026-12-21 06:34

### Correzioni

- La tessera attiva non copre più la barra del titolo di quelle sopra e sotto: nome, lucchetto e stato restano interi.

## [v0.5.13] - 2026-12-21 05:12

### Correzioni

- Su Mac le sessioni isolate di Claude Code non possono più sostituire il login nel portachiavi. Il custode lo rinnova solo dopo aver verificato che account e organizzazione siano gli stessi.
- Su Mac Claude Code in sola lettura ritrova il login nel portachiavi. Il custode gli fornisce solo le credenziali di Claude e blocca `/usr/bin/security` in tutte le sessioni isolate.
- Claude Code in sola lettura ricorda la fiducia già concessa al progetto aperto senza importare le impostazioni degli altri progetti.
- Su Mac e Linux le sessioni isolate nascondono chiavi SSH, credenziali Git e cloud, portachiavi e conversazioni degli altri agenti. Codex può ancora creare commit nel progetto. Per il push usa un terminale esterno.
- Le sessioni isolate su Mac e Linux bloccano anche i collegamenti ai socket di Docker e degli agenti SSH e GPG nei percorsi abituali.
- Su Windows il revisore rifiuta anche gli eseguibili nelle cartelle riservate. Quando manca la gabbia, Codex non riceve più variabili vuote degli altri fornitori.
- Se Codex parte senza la gabbia di sistema, l’avviso chiarisce quali file possono restare accessibili e il rischio sui volumi senza permessi di accesso.

## [v0.5.12] - 2026-12-21 03:13

### Miglioramenti

- Nel mosaico la tessera su cui fai clic diventa sempre la più grande, anche quando le altre sono ferme. Dopo vengono le sessioni che aspettano te, poi quelle che lavorano, poi quelle ferme su un prompt.

### Correzioni

- Con il lucchetto chiuso Claude Code può riprendere la propria conversazione senza leggere quelle delle altre sessioni. Anche Codex in scrittura e i revisori restano esclusi dalle conversazioni di Claude.
- Le sessioni isolate e i revisori ricevono nell’ambiente solo le chiavi del fornitore che usano.
- Su Windows il custode verifica ogni avvio in gabbia e lascia al sistema la scelta della cartella temporanea. Claude può aprire i file della sessione senza poter elencare le altre conversazioni.
- Dopo un arresto improvviso su Windows, il custode recupera i profili isolati rimasti aperti, revoca i permessi e segnala nel diario eventuali errori di pulizia.
- Le sessioni Codex in scrittura e il coordinatore eseguono i comandi senza chiedere permessi a ogni passo, anche dopo lo standby. La gabbia di Jarvis CCode consente Git e la rete e protegge le altre cartelle.
- Un telefono abbinato in sola osservazione non può più scorrere i terminali: nei programmi che usano il mouse lo scorrimento arriva come rotella e potrebbe muovere la selezione di un menu.
- Puoi selezionare il testo trascinando anche su una tessera non ancora attiva: lo stesso clic la attiva e comincia la selezione.
- Con il trackpad o la rotella ora scorri anche le sessioni di Claude Code a tutto schermo (`"tui": "fullscreen"`) e gli altri programmi che usano il mouse: lo scorrimento arriva al programma nel punto in cui si trova il puntatore.

## [v0.5.11] - 2026-12-21 01:48

### Novità

- Sul telefono vedi insieme le sessioni, le richieste e gli allarmi di tutti i Mac abbinati. Puoi filtrare per Mac senza scollegare gli altri e provare la vista con due Mac finti.
- Con il lucchetto puoi mettere una sessione in sola lettura e continuare la stessa conversazione. Anche i comandi della shell lasciano intatto il progetto. Il coordinatore può bloccare la sessione, solo tu puoi sbloccarla con una conferma.
- Anche su Windows puoi chiedere a Codex di rivedere il progetto in sola lettura, in un ambiente isolato dalle tue chiavi SSH e dagli altri progetti.
- Con un clic sull’icona ⤢ o un doppio clic sulla barra del titolo porti una tessera in primo piano e puoi scriverci subito. Le altre restano visibili e si colorano quando aspettano te. Fai clic su ⤡ per tornare al mosaico o su ⤢ per ingrandire un’altra tessera.
- Nel terminale puoi selezionare una parola con un doppio clic.
- Su macOS e Linux, quando approvi un mockup, Jarvis CCode spegne il server locale avviato dalla sessione se nessun altro mockup usa la stessa porta. Puoi disattivare questa opzione in Impostazioni → Generali.
- Con «Sospendi ora» nel menu ◐ della tessera o nel menu Sessione puoi liberare subito la memoria di una sessione ferma e riprenderla più tardi con ⌘K.
- Quando approvi un mockup o chiedi una modifica, Jarvis CCode conserva per 30 giorni la scheda della scelta e, sul Mac, una foto della variante che stai guardando.
- Con Sessione → Decisioni… (⇧⌘D) puoi cercare le scelte degli ultimi 90 giorni e comunicare alla sessione che hai cambiato idea, senza concedere nuovi permessi.
- Con «Affianca» puoi confrontare fino a tre varianti di un mockup a tutta finestra e scegliere quella che preferisci. Sul Mac le pagine locali scorrono insieme.

### Miglioramenti

- La tessera che hai ingrandito resta in primo piano anche se scrivi altrove. Per sospenderla, riportala prima al mosaico con ⤡.
- Il telefono ricorda il filtro scelto, apre le notifiche sul Mac di origine e mostra nel riquadro e nella Live Activity il totale delle attese.
- Sui telefoni stretti i pulsanti dei mockup, le opzioni del coordinatore e i messaggi di abbinamento vanno a capo quando serve.

### Correzioni

- Su Mac e Linux il lucchetto impedisce alla sessione di chiedere al desktop di avviare programmi fuori dalla sola lettura.
- In sola lettura Claude Code può salvare la propria conversazione senza modificare le trascrizioni o il registro delle altre sessioni, anche nello stesso progetto.
- Il custode impedisce alle sessioni e al coordinatore di sbloccare una sessione, rispondere ai permessi o inviare tasti al posto tuo. In sola lettura restano inaccessibili anche i dati e la presa dei comandi del custode.
- Su Windows il custode riconosce la finestra e il comando `regia` anche quando il sistema restituisce l’identificativo del processo senza indicarne la lunghezza.
- Quando blocchi una sessione di Claude Code, gli hook di avvio possono salvare il proprio ambiente e su Mac il socket dei messaggi resta nella cartella temporanea privata.
- Se la pulizia di una cartella temporanea fallisce mentre parte un altro processo, il custode può riprovarla già al primo riavvio.
- Su Windows una sessione in sola lettura non può modificare o cancellare le memorie del progetto di Claude, nemmeno quelle create dopo l’avvio.
- Se sospendi una sessione mentre apri lo stesso progetto, una sola sessione conserva la scrittura.
- Se l’agente si chiude prima di completare la ripresa, ritrovi la conversazione in standby con la sua scheda e il suo profilo.
- Il lucchetto e «Sospendi ora» aspettano che l’agente confermi i prompt già inviati.
- Se il custode non riesce a verificare la conversazione di Claude, la lascia in standby e puoi riprovare senza perdere il filo.
- Le domande e i mockup rimangono disponibili anche quando la sessione non riesce a ripartire al riavvio.
- Puoi ancora inviare o scartare una proposta del coordinatore prima di cambiare il lucchetto o sospendere la sessione.
- Al riavvio il custode riprova a eliminare i file temporanei delle sessioni bloccate rimasti dopo un arresto o un errore.
- In sola lettura Claude può salvare la conversazione senza modificare le memorie condivise del progetto.
- Su Windows, macOS e Linux ogni revisione con Codex usa una cartella temporanea privata e non può più modificare le tue impostazioni di Codex.
- In una pagina aperta da una notifica vedi gli errori del Mac anche se è escluso dal filtro. Se manca il collegamento, il testo da inviare resta nel campo.
- Il terminale aperto da una notifica conserva la bozza quando torni all’app dopo una breve pausa e verifica che la sessione sia ancora nello stesso progetto.
- Se tocchi una notifica di una sessione in standby, puoi riprenderla sul Mac di origine prima di aprire il terminale.
- Se dimentichi il Mac mostrato temporaneamente da una notifica, il telefono ripristina il filtro che avevi scelto.
- Se un Mac si scollega mentre tocchi la scheda del coordinatore, al rilascio del dito non si apre più il coordinatore di un altro Mac.
- Dopo una riconnessione, la schermata della nuova sessione recupera la ricerca e verifica il profilo scelto prima di aprire la cartella.
- Se la connessione si interrompe durante la lettura di un rapporto, il telefono lo ricarica appena il Mac conferma la stessa revisione.
- La prova completa dell’app usa un archivio separato e lascia intatti gli abbinamenti, il filtro e le chiavi delle notifiche del telefono.
- Quando il Mac ritira o cambia un mockup, il telefono chiude anche il dialogo di modifica e impedisce che il commento arrivi a un’altra sessione.
- Il telefono può restare collegato a più Mac sullo stesso relay anche quando uno lo usa in automatico e l’altro lo ha configurato a mano.
- Se il QR tarda più di 20 secondi, ora puoi riprovare. Spegnere il ponte non genera più un falso errore nel diario.
- L'aggiornamento non resta più bloccato sulla versione vecchia quando il custode è appeso: dopo 10 secondi viene chiuso a forza e l'app nuova si installa.

## [v0.5.10] - 2026-12-20 22:31

### Correzioni

- Con Docker acceso e un progetto attivo il custode si bloccava dopo pochi secondi: il QR per abbinare il telefono non compariva più, la finestra smetteva di aggiornarsi e alla chiusura il custode restava appeso.

## [v0.5.9] - 2026-12-20 21:44


### Novità

- Jarvis CCode è software libero con licenza MIT: chiunque può usarlo, modificarlo e ridistribuirlo.

### Correzioni

- Il QR per abbinare il telefono è molto meno fitto: conteneva tutti gli indirizzi di rete del Mac e la fotocamera non riusciva a leggerlo. Ora porta solo i due indirizzi della rete di casa (il resto il telefono lo trova da solo) e l'app lo cerca a risoluzione piena.

## [v0.5.8] - 2026-12-20 21:11

### Novità

- Impostazioni → Coordinatore: si sceglie oltre quale parte del contesto una sessione è segnalata (di serie 85%) e dopo quanti minuti senza progressi una sessione che lavora è «bloccata» (di serie 10).
- Nuova sessione → Unsloth Studio: si sceglie l'indirizzo di Unsloth (di serie 127.0.0.1:8888, solo indirizzi di questo Mac) e si aggiungono variabili d'ambiente per le sessioni locali.

### Miglioramenti

- Le sessioni locali partono con le impostazioni consigliate per i modelli sul Mac: attribuzione spenta (la cache del modello non si invalida a ogni turno), niente traffico non essenziale, niente cache dei prompt di Anthropic, contesto uguale a quello caricato.
- Windows: quando il custode si chiude, anche se crolla, si porta via tutti i processi che aveva avviato, invece di lasciarli orfani.
- Windows e Linux: la cartella dell'utente si chiede al sistema invece di leggere solo `HOME`.
- Le sessioni in una discussione confermata mostrano lo stato «in discussione» nella tessera (se non aspettano te, che resta in primo piano); anche il coordinatore lo vede nell'elenco delle sessioni.
- Le tessere delle sessioni locali, Codex e Goose hanno un marchio col loro colore accanto al nome: viola «locale · modello», verde «Codex», azzurro «Goose».

### Correzioni

- `regia profilo-predefinito` aspettava 10 secondi e poi diceva «custode non raggiungibile» anche quando il profilo predefinito era già stato cambiato: ora risponde subito.

## [v0.5.7] - 2026-12-20 20:13

### Novità

- Il comando `regia` ha le stesse operazioni che il coordinatore usa dentro Jarvis CCode: `regia sessioni`, `schermo`, `scheda`, `proponi`, `standby`, `riprendi`, `primo-piano`, `apri-sessione`, `revisione`, `direttiva`, le domande fra sessioni e i mockup (`regia aiuto` le elenca). Funzionano solo dentro una sessione di Jarvis CCode e con gli stessi limiti: nessuna approva un permesso, e quelle del coordinatore valgono solo dal coordinatore.
- Se la versione di Claude Code installata non è quella con cui Jarvis CCode è stato provato (oggi la 2.1.353), all'avvio compare un avviso nella fascia in basso, una volta sola; lo riceve anche il coordinatore e resta nel diario. Più nuova o più vecchia, qualcosa potrebbe comportarsi in modo diverso.
- Telefono: arriva una notifica quando una sessione si chiude da sola con un errore e quando il coordinatore si ferma e non si riapre più da solo. Come le altre è cifrata e dice solo il nome della sessione e il codice d'uscita, mai quello che c'era sullo schermo.
- Impostazioni → Telefono: sotto ogni telefono abbinato si leggono le sue ultime azioni («ha consentito Bash in jarvis-code, oggi alle 14:02», «ha scritto 42 caratteri in api»), mai il contenuto. Il diario del Mac dice per ogni risposta a un permesso o a una domanda se è arrivata dal Mac o da quale telefono.
- Telefono: in cima all'elenco delle sessioni c'è un campo per cercarle per nome, progetto, compito o tag, e un interruttore passa dall'elenco al mosaico: una griglia compatta con l'anteprima dello schermo di ogni sessione, aggiornata ogni pochi secondi; un tocco apre il terminale. Funziona anche in «Prova senza Mac».
- Telefono: la scheda di una sessione mostra gli allarmi del Mac, «◔ contesto al 87%» quando il contesto supera l'85% e «⏸ ferma da 12 min» quando lavora da 10 minuti senza progressi.

### Miglioramenti

- A ogni modifica del codice un controllo automatico verifica che nessuna dipendenza abbia una licenza GPL o comunque non permessa: Jarvis CCode resta libero da codice GPL.
- Impostazioni → Telefono: l'«ultimo collegamento» di ogni telefono resta anche dopo un riavvio del Mac o del ponte.
- Mac: nella barra in alto c'è l'interruttore del ponte del telefono («📱 acceso», «📱 spento» o quanti telefoni sono collegati): un clic lo accende o lo spegne, senza aprire le impostazioni.
- Claude, Codex e Goose partono dalla tua shell di login ($SHELL) invece che sempre da zsh: con bash o un'altra shell il PATH è quello che usi nel terminale. Con fish o senza shell dichiarata si usa zsh, bash o sh, la prima che c'è.
- Linux e Windows: le scorciatoie usano Ctrl+Maiusc al posto di ⌘ (Ctrl da solo resta alle sessioni), Ctrl+clic apre file e link, F1 la guida; i tasti scritti nell'app e nella guida sono quelli del tuo sistema.
- Linux e Windows: quando esce una versione con il pacchetto per il tuo sistema compare «Jarvis CCode X disponibile · Scarica», che apre la pagina della release. L'installazione automatica per ora c'è solo sul Mac.
- Linux e Windows: il pannello del mockup ha «Apri nel browser», che apre la pagina nel browser predefinito (solo pagine locali della sessione); l'anteprima dentro la finestra per ora c'è solo sul Mac.

### Correzioni

- Le sessioni non ricevono più le variabili con cui si indicano a Jarvis CCode cartelle diverse per dati, diari e impostazioni (`REGIA_DATI`, `REGIA_DIARI`, `REGIA_IMPOSTAZIONI`).

## [v0.5.6] - 2026-12-20 19:17

### Novità

- Mosaico: quando una sessione supera l'85% del contesto compare «◔ 87%» nel suo titolo, e quando lavora da 10 minuti senza fare progressi (nessuno strumento, nessun cambio di stato) compare «⏸ 10 min». Il coordinatore riceve l'avviso e può consigliarti di compattare o di guardare la sessione.
- Telefono: nel terminale si può tornare indietro nello storico trascinando lo schermo verso il basso oltre il bordo; «In fondo» riporta allo schermo dal vivo, e scrivere o premere un tasto ci torna da solo. Funziona anche in «Prova senza Mac».
- Telefono: sotto lo stato del collegamento si legge quando è arrivato l'ultimo aggiornamento dal Mac («aggiornato 12 s fa»), anche da scollegati: così si capisce se quello che vedi è recente.
- Il coordinatore può mostrarti una sessione che ha bisogno di te: la sua tessera si ingrandisce e si colora per qualche secondo. Non diventa attiva da sola: quello che scrivi resta dove stai scrivendo, finché non la clicchi.
- Il coordinatore sa da quanto tempo ogni sessione aspetta un prompt o una tua risposta.

### Miglioramenti

- Una cartella non ha mai due sessioni in scrittura: se apri (⌘N, ricerca, primo avvio, telefono) un progetto che ne ha già una, Jarvis CCode porta in vista quella (la riprende dalla pila o dallo standby) e te lo dice, invece di aprirne una seconda. Per affiancarle una sessione in sola lettura scegli il progetto nella ricerca (⌘K) con ⌘↩.
- Mosaico: una sessione che ha finito e aspetta un prompt occupa poco meno spazio di una che aspetta una tua risposta, così le richieste vere restano le più grandi. Le sessioni in una discussione confermata hanno più spazio di quelle che lavorano da sole.
- Telefono: un telefono abbinato che manda troppe richieste in poco tempo viene frenato dal Mac. Le richieste in più non vengono eseguite e il telefono riceve l'avviso di rallentare, ma resta collegato.
- Un riavvio di Jarvis CCode non fa più perdere le domande di Claude e i mockup in attesa: tornano dopo la ripartenza e la tua risposta arriva alla sessione ripresa come messaggio. I permessi aperti invece non tornano, perché nessuno potrebbe più eseguirli: se serve, Claude li richiede.
- Editor: se il file è cambiato sul disco mentre lo modificavi, il salvataggio non viene più solo rifiutato: puoi scegliere «Sovrascrivi» (vince il testo dell'editor) o «Ricarica dal disco» (lasci le tue modifiche e vedi il file com'è ora).
- La striscia delle risorse in alto mostra anche il processore usato dalle sessioni, quante sessioni sono nel mosaico, nella pila e in standby, e i residui Docker di sessioni chiuse ancora attivi: un clic su «Docker: N da pulire» apre la pulizia.
- Ogni sessione modifica solo i file della sua cartella: Claude Code rifiuta di scrivere in un altro progetto (Codex resta nel sandbox del progetto). Per lavorare su un altro progetto serve un'altra sessione.
- Le sessioni in sola lettura lo sono davvero: uscire dal modo plan non basta più a Claude per modificare file; Codex resta nel sandbox di sola lettura e Goose chiede all'utente prima di ogni strumento.
- Il coordinatore non legge più quello che stai scrivendo nel prompt di una sessione: quando guarda lo schermo, la riga di input è tolta.

### Correzioni

- Lo standby chiesto dal coordinatore fa gli stessi controlli di quello automatico: non chiude più una sessione con sottoagenti al lavoro, processi appesi o una domanda d'apertura in sospeso.

## [v0.5.5] - 2026-12-20 18:19

### Novità

- Telefono: «Prova senza Mac» mostra tutta l'app con un Mac finto e sessioni di esempio (terminali, un permesso da consentire o negare, il coordinatore che risponde, un mockup, le revisioni, una sessione nuova), senza collegarsi a niente e senza salvare nulla. Si trova nella schermata di abbinamento e, con un Mac già abbinato, nel menu; una striscia «Prova · Mac finto» resta sempre in vista con «Esci».

### Correzioni

- Nel «+» per un progetto nuovo ora si scrive il nome dalla tastiera: prima le lettere si perdevano e funzionava solo incollare con ⌘V. Esc chiude il riquadro.

## [v0.5.4] - 2026-12-20 17:14

### Correzioni

- Le descrizioni dei progetti (ricerca ⌘K e configurazione iniziale) non mostrano più Markdown grezzo dei README: niente `**`, badge, tag HTML; dei link resta il testo.

## [v0.5.3] - 2026-12-20 16:14

### Novità

- Configurazione iniziale al primo avvio su un Mac: prima la cartella dei progetti, poi il coordinatore (Claude o ChatGPT/Codex, con quale dei due è installato), poi i progetti da aprire subito o uno nuovo. Chi usava già Jarvis CCode non la vede; si rifà dal menu Aiuto → «Rifai la configurazione iniziale…».
- Il «+» accanto alla cartella dei progetti crea un progetto nuovo: scrivi il nome, Jarvis CCode crea la cartella vuota e ti fa scegliere il terminale (Claude, Codex, Goose, profili, modelli locali) che si apre lì, pronto per inizializzare il progetto.

## [v0.5.2] - 2026-12-20 16:04

### Novità

- Il coordinatore c'è sempre: se si chiude per qualsiasi motivo (un errore, il programma che esce) si riapre da solo; se cade tre volte in due minuti si ferma e lo dice, e «Riapri» lo riaccende.
- Il coordinatore si spegne solo con «⏻ Spegni» nella sua barra, che chiede conferma perché è sconsigliato; spento, una barra in basso lo dice e lo riaccende con «Accendi Claude» o «Accendi ChatGPT (Codex)».
- Telefono: l'app ha l'icona di Jarvis CCode, come sul Mac.
- Telefono: il riquadro «Ti aspettano» per la schermata Home (iPhone e Android) e, su iPhone, la Live Activity «3 sessioni ti aspettano». Mostrano solo il numero e l'ora in cui l'app l'ha saputo, mai nomi o comandi.
- Telefono: più Mac nello stesso telefono. «Abbina un altro Mac» ora aggiunge invece di sostituire; si passa da un Mac all'altro dal menu, ognuno ha la sua chiave delle notifiche e toccare la notifica di un altro Mac porta a quel Mac.
- Telefono: le revisioni con il loro rapporto, la memoria del Mac sopra le sessioni (con processi appesi e Docker sulle schede), i mockup da scegliere con l'anteprima delle varianti dentro l'app (Approva, Modifica…, Rimanda) e il relay del Mac nel menu.
- Telefono: il coordinatore come una chat a bolle con le sue risposte, che il telefono può leggere ad alta voce; con «Mani libere» ascolta la domanda successiva e la manda dopo tre secondi, mostrandola e lasciandoti annullare (solo testo: la voce non consente mai permessi).
- Ponte del telefono: la chat del coordinatore (le ultime risposte lette dalla sua conversazione, di Claude o di Codex), il testo dei rapporti delle revisioni, la risposta ai mockup e le pagine dei mockup. Le pagine passano dal collegamento cifrato solo dagli indirizzi locali già approvati sul Mac per quel mockup, mai da altri indirizzi o porte.
- Telefono: se sul Mac cambi il relay, il telefono lo segue da solo al primo collegamento, senza abbinarlo di nuovo.

### Correzioni

- Telefono Android: inserire il PIN invece dell'impronta per «Consenti» non chiude più il collegamento con il Mac, e il consenso arriva subito.
- Telefono: Apple e Google non vedono più di che tipo è una notifica né il suo numero: il raggruppamento è un valore cifrato con la chiave del telefono.
- Notifiche push: cambiando le credenziali di Apple o Google, il Mac smette subito di usare i gettoni d'accesso di quelle vecchie; se le credenziali salvate non si leggono più, salvarne una sola non cancella più in silenzio l'altra (il Mac chiede di inserirle entrambe).
- Telefono: un token scaduto non cancella più quello nuovo registrato nello stesso momento, e le notifiche di aperture, revisioni e discussioni di una sessione chiusa non arrivano più.
- Telefono: dopo un riavvio del Mac le sessioni tenute ferme e quella aperta sul telefono si ritrovano solo se sono ancora le stesse, mai su un'altra sessione che ha preso lo stesso numero.

## [v0.5.1] - 2026-12-20 15:42

### Novità

- La cartella dei progetti è sempre in vista in alto a sinistra, accanto a Cerca: un clic la cambia.

### Correzioni

- Le Novità mostrano di nuovo il testo sotto il controllo degli aggiornamenti.

## [v0.5.0] - 2026-12-20 15:18

### Novità

- Aprendo le Novità (clic sulla versione in alto) Jarvis CCode controlla subito se c'è una versione nuova: se c'è compare «Aggiorna», altrimenti «Hai l'ultima versione».
- Telefono: le notifiche si decifrano sul telefono (su iPhone con un'estensione, su Android con il servizio di Firebase) e hanno i pulsanti «Consenti…» e «Nega»: aprono l'app, mostrano il comando per intero e chiedono Face ID, impronta o codice prima di rispondere.
- Impostazioni → Telefono → Notifiche push: inserisci Team ID, Key ID e chiave .p8 di Apple (con «Sandbox» per l'app installata da Xcode) e l'account di servizio di Firebase; il Mac le tiene nel portachiavi e non le mostra più. «Notifica di prova» ne manda una a ogni telefono abbinato.
- Telefono: nuova sessione con la scelta del profilo (★ il predefinito) e la ricerca dei progetti come con ⌘K; il coordinatore come una chat, con il suo schermo e il modo (spento, Claude, Codex); dettatura con il microfono che riempie il campo senza inviare; le sessioni in pila o in standby si riprendono con un tocco.
- Notifiche sul telefono anche ad app chiusa: quando una sessione chiede un permesso o una risposta e nessuno risponde dal Mac per 20 secondi, il Mac manda una notifica cifrata da capo a capo con una chiave nota solo al Mac e al telefono. Il Mac le manda direttamente ad Apple (APNs) e a Google (FCM) con le tue credenziali, senza server di mezzo: Apple e Google vedono solo dati cifrati.
- Il titolo della finestra mostra il nome per esteso: Jarvis CCode (Jarvis Coordinated Code).
- L'app Jarvis CCode per iPhone e Android: si apre solo con Face ID, impronta o codice (e lo richiede dopo 5 minuti in background), si abbina al Mac con il QR, mostra le sessioni con la loro scheda, apre il terminale di una sessione per leggere e scrivere (con Esc, Tab, frecce e ⌃C), risponde a permessi, domande e proposte (Consenti chiede sempre la biometria) e si ricollega da sola. Sul telefono vero si abbina solo dallo scanner dell'app, e cambiare Mac chiede conferma e biometria.
- Il telefono si accende dalle impostazioni: Jarvis CCode avvia il ponte per il telefono, lo riaccende se cade e lo ricorda ai riavvii. Di serie è spento.
- Impostazioni → Telefono: accendi il ponte per il telefono, abbina un telefono con il QR e il codice di conferma, vedi i telefoni abbinati con l'ultimo collegamento e revocali.
- Prima prova del collegamento dal telefono: `jarvis-ponte` e `telefono-prova` si abbinano con un QR e un codice di conferma, direttamente o attraverso un relay. Non è ancora nell'app.

### Miglioramenti

- Telefono: l'app chiede di nuovo Face ID, impronta o codice anche quando resta aperta per 5 minuti senza tocchi, e in sfondo si scollega dal Mac (così il Mac sa di doverti mandare le notifiche).
- Primo passo verso Windows e Linux: tutto ciò che dipende dal sistema (il collegamento tra la finestra e il custode, le misure di memoria e processore delle sessioni, la chiusura delle sessioni, l'apertura dei link nel browser) passa da un modulo unico. Sul Mac non cambia niente.
- Jarvis CCode si compila e supera tutte le prove anche su Linux. Lì i revisori girano nella gabbia di bubblewrap (`bwrap`), che non lascia leggere chiavi e credenziali della casa; senza bubblewrap il revisore non parte e Jarvis CCode dice di installarlo. L'anteprima dei mockup dentro la finestra per ora c'è solo sul Mac: altrove il pannello mostra dove si trova la pagina, e scelta e risposta funzionano come sempre.
- Su Linux la gabbia dei revisori è più stretta: il revisore non vede né tocca gli altri tuoi programmi, non raggiunge D-Bus e il portachiavi della sessione, e Jarvis CCode usa solo il bubblewrap di sistema (`/usr/bin/bwrap`, di root), mai uno trovato nel PATH.
- Su Linux il revisore riceve solo le variabili d'ambiente che gli servono e ha una `/tmp` tutta sua: non raggiunge più l'agente SSH o GPG né lo schermo.
- A ogni modifica Jarvis CCode si compila e si prova da solo su macOS, Linux e Windows, così le tre versioni restano allineate.

### Correzioni
- Telefono: dopo «Consenti» dalla notifica non compare più «Questa richiesta sul Mac è già chiusa» quando il Mac era già collegato; «Invia» del coordinatore è spento finché il coordinatore è spento.

- Telefono: se il portachiavi del telefono o il collegamento con il Mac danno errore, l'app lo dice e offre «Riprova» invece di restare vuota; il pulsante «+» non ha più l'ombra quadrata.
- Telefono: «Tieni ferma» resta valido anche dopo che il collegamento cade e si riprende, e chiudere l'abbinamento con la X ferma davvero il tentativo in corso.
- Sicurezza: «Consenti» dal telefono vale solo per il comando che hai letto. Se nel frattempo il Mac si è riavviato e allo stesso numero corrisponde un altro permesso, il sì viene rifiutato.
- Telefono: una revoca fatta dalla finestra chiude subito il collegamento aperto di quel telefono.
- Telefono: se il telefono se ne va mentre il Mac chiede la conferma dell'abbinamento, un «sì» dato dopo non lo abbina più.
- Telefono: un telefono che non riesce a stare dietro agli aggiornamenti viene scollegato invece di far crescere la memoria del Mac.
- Telefono: arrivano al telefono solo gli schermi della sessione che sta guardando, non quelli di tutte le sessioni aperte prima.
- Telefono: con un relay proprio, né il Mac né il telefono usano più i server di n0 per trovarsi.
- Sicurezza: il nome del telefono nella conferma dell'abbinamento non può più contenere caratteri invisibili o che girano il testo, che potrebbero far sembrare un telefono un altro.
- Nel pannello «Nuova sessione con…» Codex e Goose hanno la loro descrizione invece di ripetere il nome.
- Sicurezza: una sessione aperta con un profilo resta legata a quello che hai approvato. Se poi il profilo cambia server, modello o chiave, la sessione non riparte con quello nuovo.

## [v0.4.0] - 2026-12-20 09:09

### Novità

- Sessioni Goose nel mosaico (Jarvis CCode → Nuova sessione con… → Goose): con il fornitore della sua configurazione o con il tuo abbonamento Claude, coordinate come le altre e riprese dopo lo standby. I profili salvati possono usare Goose verso un server compatibile con Anthropic o OpenAI.
- Il nome si chiarisce: Jarvis CCode sta per *Jarvis Coordinated Code*.
- Sessioni Codex nel mosaico: si aprono da Jarvis CCode → Nuova sessione con… e il coordinatore le segue come quelle di Claude Code, con gli stessi avvisi, le stesse domande tra sessioni e i permessi decisi da te. Dopo lo standby riprendono la stessa conversazione. La tessera è segnata «Codex».
- Il pannello «Nuova sessione con…» (⇧⌘N) elenca Claude, Codex, i profili salvati e i modelli di Unsloth Studio; la ★ sceglie il profilo con cui partono le sessioni nuove (⌘N).
- Il coordinatore salva e toglie i profili dalle coordinate che gli dai (indirizzo, modello, chiave); il profilo predefinito lo scegli solo tu.
- Sessioni locali: Claude Code con un modello sul Mac, da Unsloth Studio (Jarvis CCode → Nuova sessione con…, ⇧⌘N). Il modello si carica ottimizzato (cache KV a 8 bit, uno slot per sessione, prompt ridotto), solo per quella sessione: la configurazione di Claude non cambia. La tessera è segnata «locale».
- Il coordinatore elenca i modelli locali e propone sessioni locali con un primo compito: si aprono solo con il tuo sì in «Da fare». Poi le guida: ogni loro fine turno gli arriva subito, la verifica e dà la direttiva successiva.
- Profili delle sessioni: oltre a Claude e Codex, profili salvati per modelli di Unsloth Studio o per un server con API compatibile con Anthropic (per esempio un'IA aziendale). Ogni profilo server ha anche un file di impostazioni di Claude Code usabile fuori dall'app.

### Miglioramenti

- Comandi `regia profili`, `regia apri-con <profilo> <cartella>`, `regia locale <modello> <cartella> [compito]` e `regia profilo-predefinito [nome]` per aprire sessioni dal terminale.
- Le sessioni Codex partono senza la proposta di aggiornamento di Codex, che le fermerebbe prima del primo prompt.

### Correzioni

- Il ponte del telefono parte anche nell'app installata: ha un pacchetto suo con il profilo che gli dà il portachiavi protetto del Mac.
- Sicurezza: per le sessioni Codex la fiducia degli hook si salta solo per quelli di Jarvis CCode; se il progetto o una cartella sopra ha una configurazione `.codex` sua, decide Codex come sempre.
- Sicurezza: un profilo predefinito sostituito dal coordinatore smette di essere il predefinito; lo rimetti tu con la ★.

## [v0.3.4] - 2026-12-20 01:50

### Miglioramenti

- Il coordinatore è interrotto meno: una fine turno senza problemi arriva nel riepilogo successivo (al più dopo 10 minuti), mentre una con molti errori o con parole di rischio (password, credenziali, crash, «non è riuscito»…) arriva subito.

## [v0.3.3] - 2026-12-19 23:19

### Novità

- Icona nuova di Jarvis CCode: il mosaico con la sessione in primo piano.
- Per la prima installazione c'è l'immagine disco (`jarvis-ccode-X.dmg`): si apre e si trascina Jarvis CCode in Applicazioni.
- README in italiano, inglese, spagnolo, francese e tedesco.
- Nella barra del coordinatore un pulsante passa da Claude a ChatGPT (Codex) e viceversa con un clic.
- App e immagine disco firmate con il Developer ID e notarizzate da Apple: si aprono senza avvisi.

### Miglioramenti

- L'app chiede il permesso del microfono con una spiegazione (serve alla dettatura) ed è pronta per la firma Developer ID e la notarizzazione.

## [v0.3.2] - 2026-12-19 22:09

### Novità

- La versione è sempre visibile nella barra in alto e nel titolo della finestra: un clic apre queste novità, che si trovano anche nel menu Aiuto → Novità.

## [v0.3.1] - 2026-12-19 17:10

### Correzioni

- Lo spostamento dei dati dai nomi di prima lo fa solo l'app, e mai mentre un custode vecchio li sta usando: prima poteva bloccare il custode della versione precedente.

## [v0.3.0] - 2026-12-19 17:02

### Novità

- Il nome definitivo è Jarvis CCode; il repository è deduzzo/jarvis-ccode.

### Miglioramenti

- Al primo avvio i dati e i diari di Regia o JCCode passano da soli alle cartelle nuove (`jarvis-ccode`), senza perdere le sessioni.

## [v0.2.1] - 2026-12-19 16:57

### Correzioni

- «Riavvia» dell'aggiornamento automatico ora parte: nella 0.2.0 lo script finiva in una cartella che non esisteva.

## [v0.2.0] - 2026-12-19 16:51

### Novità

- Guida completa dentro l'app: menu Aiuto → Guida, ⌘? o il pulsante Guida nella barra.
- README e guida nel repository.

## [v0.1.1] - 2026-12-19 16:40

### Novità

- Prima versione pubblicata.
- Diario di debug in `~/Library/Logs`, con tipo e numero dei messaggi e mai il testo o i segreti.
- Installazione in Applicazioni con `installa.sh` e rilasci su GitHub con `rilascia.sh`.
- Aggiornamento automatico dalle release: verifica sha256, identificativo e versione, e torna alla versione di prima se la nuova non parte.
