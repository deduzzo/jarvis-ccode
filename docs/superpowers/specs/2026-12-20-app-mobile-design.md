# App per telefono (Android e iPhone) — design

## Perché

L'utente vuole un'app per Android e iPhone che **gestisca tutto** Jarvis CCode da lontano: che
parli con il coordinatore ma anche con **ogni singola sessione**, che si colleghi **da sola con
un QR code**, che funzioni **anche dietro NAT e firewall** senza aprire porte, e che dia il
**controllo totale**.

Oggi Jarvis CCode si usa solo davanti al Mac. Le sessioni però lavorano per ore: il momento in cui
servi tu (un permesso, una domanda, una proposta del coordinatore, una sessione ferma) arriva
quando non sei alla scrivania, e la sessione resta ferma finché non torni. Il telefono serve a
**non essere il collo di bottiglia**: vedere chi aspetta, rispondere, rimettere in moto, parlare
con il coordinatore.

Il terreno è già pronto: la finestra parla con il custode solo con il protocollo JSON a righe
(`crates/protocollo`, `Richiesta`/`Evento`). Il custode manda già gli schermi **renderizzati**
(`Evento::Righe` con `Linea` e `Tratto`), non il flusso grezzo del terminale: il telefono non ha
bisogno di un emulatore di terminale, deve solo disegnare una griglia di caratteri colorati. Il
telefono è, in sostanza, **un'altra finestra**, lontana e con meno poteri.

**È finito quando:**
- dal Mac, in Impostazioni → Telefono, «Abbina un telefono» mostra un QR; il telefono lo inquadra,
  sul Mac compare il codice di conferma, l'utente conferma e l'abbinamento è fatto, senza
  password, account o porte aperte;
- dal telefono, su rete cellulare e con il Mac dietro un router qualsiasi, si vedono tutte le
  sessioni con il loro stato, si apre il terminale di una sessione, ci si scrive, si risponde a
  permessi e domande, si parla con il coordinatore (anche a voce);
- con l'app chiusa arriva una notifica quando una sessione chiede un permesso o il coordinatore ha
  bisogno di te, e il contenuto della notifica non passa in chiaro per nessun server;
- dal Mac si revoca un telefono e da quel momento non si collega più.

## Obiettivi

- **Mosaico ed elenco** delle sessioni con stato (aspetta te, aspetta un prompt, in produzione),
  scheda del coordinatore (compito, attività, consiglio, tag), tipo (Claude, Codex, Goose, locale).
- **Terminale** di una sessione: lettura in tempo reale e scrittura.
- **Richieste**: permessi, domande di Claude, «Da fare» del coordinatore, proposte di prompt,
  revisioni da confermare. Dal telefono risponde **l'utente**, quindi può approvare.
- **Coordinatore**: chat e voce.
- **Notifiche push** sugli eventi che contano, cifrate da capo a capo.
- **Aprire sessioni** con i profili (Claude, Codex, Goose, locali, server aziendali) e cercare
  progetti come con ⌘K.
- **Collegamento automatico**: QR una volta, poi il telefono trova il Mac da solo, ovunque sia.
- Più telefoni per Mac, più Mac per telefono.

## Non-obiettivi (per ora)

- Sostituire la finestra del Mac: niente editor di file, temi, effetto retrò, impostazioni
  complete sul telefono.
- Un terminale «libero» sul Mac dal telefono (una shell qualsiasi fuori dalle sessioni).
- Far girare agenti sul telefono: il lavoro resta sul Mac.
- App per tablet o orologio dedicate (il telefono in orizzontale basta; l'orologio può arrivare
  dopo con le notifiche).
- Versione web/PWA: il browser non può fare hole punching come un'app e complica le chiavi.

## Anti-obiettivi (cose che non deve diventare)

- **Un servizio cloud nostro che vede il lavoro.** Nessun server centrale legge schermi, prompt,
  codice o notifiche. Se un server c'è (relay, invio push), vede solo byte cifrati e metadati.
- **Una porta d'ingresso per le sessioni.** Il telefono non dà alle sessioni o al coordinatore
  poteri che oggi non hanno: la regola «nessuna sessione e nessun coordinatore approva un
  permesso» resta intatta. Il telefono è l'utente, non un agente.
- **Una password da ricordare o un account da creare.** Il legame è una coppia di chiavi.
- **Porte aperte, UPnP, IP pubblici da configurare.** Solo connessioni in uscita.
- **Un'app che scarica la batteria** tenendo una connessione aperta in background.

## Che cosa vede e fa l'utente sul telefono

### Prima apertura

1. Sul Mac: **Impostazioni → Telefono → Abbina un telefono**. Compare un QR (scade in 5 minuti).
2. Sul telefono: l'app chiede la fotocamera e inquadra il QR.
3. Il telefono si collega al Mac; **sul Mac** compare «Abbinare “iPhone di …”? Codice 482 913» e
   lo stesso codice sul telefono. L'utente conferma **sul Mac**. Fatto.
4. Il telefono chiede il permesso per le notifiche e attiva Face ID / impronta per l'app.

### Schermata principale: le sessioni

- In alto le **cose che aspettano te**, come nel mosaico: permessi, domande, «Da fare», proposte,
  ciascuna con i pulsanti della risposta.
- Sotto, l'**elenco delle sessioni** (vista a schede o a mosaico ridotto, a scelta): nome del
  progetto, stato con il colore della tessera, etichetta Codex/Goose/locale, compito e attività
  dalla scheda, sottoagenti attivi, CPU e memoria. Le sessioni nella pila e in standby in una
  sezione a parte, riprendibili con un tocco.
- Barra in alto: Mac collegato (diretto o tramite relay), coordinatore attivo, risorse del Mac.
- **Cerca** (come ⌘K): progetti e sessioni.
- **+**: nuova sessione, scegliendo cartella (dai progetti trovati) e profilo (Claude, Codex,
  Goose, profili salvati, modelli di Unsloth Studio, con la ★ del predefinito).

### Il terminale di una sessione

- Lo schermo della sessione com'è sul Mac, con i suoi colori, aggiornato dal vivo.
- **Le dimensioni del terminale non cambiano**: il telefono non ridimensiona il PTY (cambierebbe
  la tessera sul Mac e farebbe riflusso a Claude Code). Si guarda con zoom a pizzico, scorrimento
  orizzontale e, meglio, in orizzontale. Opzione futura: «adatta al telefono» solo se il Mac è
  inattivo, con ritorno alle misure di prima alla chiusura.
- Scorrimento dello storico (richiesta `Scorri`).
- **Scrittura**: un campo di testo in basso che invia con `Incolla` (il custode già pulisce i
  caratteri di controllo) e Invio separato, più una fila di tasti speciali (Esc, Tab, frecce,
  ⌃C, ⇧Tab per i modi di Claude Code, `/`). Mentre si scrive la sessione è **tenuta ferma**
  (`Ferma`), così il coordinatore non ci scrive sopra, come accade quando scrivi nella tessera.
- Pulsante **dettatura** (riconoscimento vocale del telefono, sul dispositivo) che riempie il
  campo; parte solo con «Invia».
- Scheda della sessione, sottoagenti, appesi, revisioni e rapporti (testo) a portata di mano.

### Permessi e domande

- Un permesso mostra strumento e dettaglio come nella tessera. **Consenti** solo se il dettaglio è
  `completo` (stessa regola della finestra: altrimenti si può solo negare o lasciare al
  terminale). Consenti chiede **Face ID / impronta**; Nega no.
- Le domande di Claude (`AskUserQuestion`) mostrano le opzioni, anche multiple.
- Dalle notifiche: **Nega** e **Apri** direttamente; **Consenti** dalla notifica solo con
  autenticazione del dispositivo (iOS lo permette con le azioni che richiedono lo sblocco).
- «Da fare»: aprire un progetto, aprire una sessione locale (con compito e profilo per intero),
  revisioni da confermare, discussioni fra sessioni da accettare.
- Proposte del coordinatore: si leggono, si inviano o si scartano (`InviaProposta`,
  `ScartaProposta`), come il pulsante «Invia» della tessera.

### Il coordinatore: chat e voce

- Il coordinatore è una sessione come le altre (Claude Code o Codex nel suo terminale). Sul
  telefono ha una vista dedicata **a chat**: in basso il campo di testo e il microfono, sopra il
  suo schermo. Fase 1: lo schermo del terminale. Fase 3: le risposte come bolle di testo, lette
  dalla trascrizione della conversazione del coordinatore (serve una richiesta nuova, vedi sotto).
- **Voce in ingresso**: riconoscimento vocale del telefono (Speech di Apple o SpeechRecognizer di
  Android, sul dispositivo quando c'è), poi invio. Modo «mani libere» facoltativo: invio dopo una
  pausa.
- **Voce in uscita** (fase 3): sintesi vocale del telefono sulle risposte del coordinatore, con le
  cuffie. Niente audio verso il Mac: la voce nativa del coordinatore sul Mac resta com'è.
- Cambio di coordinatore (Claude ⇄ Codex) e accensione/spegnimento (`ScegliCoordinatore`).

### Notifiche

Arrivano solo per ciò che chiede te, raccolte per non disturbare:
- permesso o domanda aperti da più di N secondi (predefinito 20: se rispondi dal Mac non suona);
- «Da fare» del coordinatore, proposte di prompt, revisioni da confermare;
- sessione uscita con errore, coordinatore fermo;
- facoltative: fine turno delle sessioni locali, riepilogo del coordinatore.

Ogni notifica porta alla schermata giusta. Una notifica superata (richiesta chiusa) si toglie da
sola alla notifica successiva o all'apertura dell'app.

## Abbinamento con QR code

### Che cosa c'è nel QR

Un indirizzo `jarvisccode://abbina?…` con:

| Campo | Che cos'è |
| --- | --- |
| `v` | versione del protocollo di abbinamento |
| `nodo` | la **chiave pubblica** del ponte del Mac (identità iroh, Ed25519): il telefono si collegherà solo a quella |
| `relay` | l'indirizzo del relay da usare (pubblico o dell'utente) |
| `ind` | gli indirizzi diretti del Mac in quel momento (rete locale), per collegarsi subito se si è sulla stessa rete |
| `invito` | un segreto casuale di 128 bit, **monouso**, valido 5 minuti |
| `nome` | il nome del Mac, da mostrare |

**Niente password e niente chiavi segrete durevoli.** La chiave pubblica non è un segreto;
l'invito vale una volta sola e per pochi minuti.

### Come si svolge

1. Il telefono crea la **sua** coppia di chiavi (Ed25519 per iroh), salvata nel portachiavi del
   telefono come non esportabile e non inclusa nei backup (`ThisDeviceOnly` su iOS, Keystore su
   Android).
2. Si collega al `nodo` del QR (diretto o via relay). La connessione è già cifrata e autenticata
   in entrambi i sensi dalle due chiavi.
3. Presenta l'`invito`, il nome del dispositivo e la propria chiave pubblica.
4. Entrambi calcolano un **codice di conferma a 6 cifre** dalle due chiavi pubbliche e
   dall'invito, e lo mostrano. L'utente conferma **sul Mac**. Così una foto del QR fatta da altri
   non basta: chi la usa per primo appare sul Mac con il suo nome e il suo codice, e l'utente
   rifiuta.
5. Il ponte aggiunge la chiave del telefono all'**elenco dei dispositivi** e brucia l'invito.
6. Il telefono genera la **chiave delle notifiche** (256 bit, casuale) e la manda al Mac dentro il
   canale cifrato, insieme al token APNs/FCM.

Da quel momento il telefono ritrova il Mac da solo con la chiave pubblica (iroh risolve
l'indirizzo attuale), anche se il Mac cambia rete.

### Scadenza e revoca

- QR: 5 minuti, un uso, uno alla volta. Chiudere la finestra del QR lo annulla.
- **Impostazioni → Telefono** elenca i dispositivi: nome, livello, data di abbinamento, ultimo
  collegamento, tipo di collegamento (diretto/relay). **Revoca** toglie la chiave e chiude
  subito la connessione aperta; il token push viene dimenticato.
- Facoltativo: un dispositivo non usato da 30 giorni scade e va riabbinato.
- **Spegni il ponte**: un interruttore (anche nella barra in alto) chiude tutto l'accesso remoto
  in un colpo.

## Raggiungibilità oltre NAT e firewall

Il problema: il Mac e il telefono sono entrambi dietro NAT (router di casa, rete aziendale, rete
cellulare con CGNAT). Nessuno dei due può ricevere connessioni dall'esterno. Serve un punto
d'incontro, e possibilmente un collegamento diretto quando la rete lo consente.

### Approcci considerati

**1. Relay cifrato nostro (WebSocket su HTTPS) + cifratura applicativa (Noise).**
Mac e telefono aprono una connessione in uscita verso un server (VPS o Cloudflare Workers/Durable
Objects); il server inoltra i byte; sopra si fa un handshake Noise (crate `snow`) fra le due
chiavi.
- Pro: semplicissimo da capire; passa ovunque (TCP 443, come una pagina web), anche nelle reti
  aziendali più chiuse.
- Contro: **tutto** passa sempre dal server (latenza in più, banda a carico nostro); crittografia
  di trasporto da scrivere e mantenere noi; il server va gestito, aggiornato, pagato; niente
  collegamento diretto nemmeno sulla stessa rete Wi‑Fi.
- Costi: VPS piccolo, circa 5 €/mese; banda modesta (schermi di testo).
- Privacy: il server vede IP, orari e volumi, non i contenuti.

**2. WebRTC (DataChannel) con STUN/TURN.**
Lo standard dei browser per il peer‑to‑peer: ICE prova il collegamento diretto (STUN), se fallisce
passa da un TURN; DTLS cifra.
- Pro: standard maturo, hole punching collaudato, librerie mobili ovunque.
- Contro: servono comunque **due** servizi (segnalazione per scambiare le offerte + TURN, per
  esempio coturn); molti pezzi (ICE, DTLS, SCTP) per mandare righe JSON; in Rust lo stack è in
  transizione: `webrtc` (webrtc-rs) ha congelato le funzioni alla 0.17 (gennaio 2026) e si sta
  spostando su un nucleo sans‑I/O nella linea 0.20 in beta; l'alternativa `str0m` è attiva (0.23)
  ma è anch'essa sans‑I/O, quindi più lavoro di integrazione.
- Costi: TURN su VPS come sopra; segnalazione gratuita su Workers o simili.
- Privacy: TURN vede solo DTLS cifrato; la segnalazione vede chi parla con chi.

**3. Rete sovrapposta: Tailscale o Headscale.**
Mac e telefono entrano in una rete privata WireGuard; il ponte ascolta sull'indirizzo Tailscale.
- Pro: **zero codice di rete** da parte nostra; WireGuard, ACL, hole punching e relay DERP già
  fatti; Headscale (0.29.7, ottobre 2026) permette un server di controllo proprio.
- Contro: l'utente deve installare l'app Tailscale e avere un account (o gestire Headscale);
  su iOS e Android si può avere **una sola VPN attiva** alla volta, quindi entra in conflitto con
  VPN aziendali; niente abbinamento con un QR nostro: il «collegamento automatico» chiesto
  dall'utente diventa «installa e configura un altro prodotto»; incorporare Tailscale nell'app
  (tsnet) è codice Go, fuori dal nostro mondo Rust, e su Android ha limiti noti.
- Costi: piano personale gratuito; Headscale su VPS.
- Privacy: ottima (WireGuard); il server di coordinamento conosce i dispositivi.

**4. iroh (Rust, QUIC, «chiama una chiave, non un IP»).**
Ogni estremo è identificato dalla sua chiave pubblica Ed25519; la connessione è QUIC con TLS 1.3
autenticato dalle chiavi; iroh tenta il **collegamento diretto con hole punching** e, se non
riesce, passa da un **relay** che inoltra pacchetti già cifrati su HTTPS (porta 443).
- Pro: **Rust nativo**, si integra con il resto di Jarvis CCode; un solo pezzo fa scoperta,
  cifratura, hole punching e ripiego sul relay; cifratura da capo a capo per costruzione (il relay
  non ha le chiavi); collegamento diretto quando possibile (stessa Wi‑Fi: rete locale; altrove
  spesso diretto); relay pubblici gratuiti di n0 per iniziare e **relay proprio** (`iroh-relay`,
  binari pubblicati) quando si vuole; **binding ufficiali Swift e Kotlin** (iroh-ffi, generati con
  uniffi) dalla 1.0; progetto molto attivo: 1.0 nel 2026, poi 1.4, 1.5, 1.6 e **1.7.0 il
  10 dicembre 2026** con scambio di chiavi post‑quantistico predefinito e protocollo del relay v3.
- Contro: progetto giovane (la 1.x è recente, anche se l'API ora è stabile); n0 ritira i relay
  pubblici delle versioni vecchie (quelli della 0.35 chiudono il 31 dicembre 2026), quindi
  l'app va tenuta aggiornata o si usa un relay proprio; la scoperta predefinita pubblica
  chiave → relay su DNS/pkarr di n0 (metadato evitabile mettendo relay e indirizzi nel QR e
  configurando la scoperta); in background il telefono perde comunque la connessione (vale per
  tutti gli approcci).
- Costi: zero con i relay pubblici; circa 5 €/mese per un relay proprio.
- Privacy: il relay vede IP, chiavi pubbliche, orari e volumi; mai i contenuti.

### Raccomandazione: iroh

iroh risponde esattamente alla richiesta («QR, collegamento automatico, bypass del firewall») con
**un solo componente in Rust**, senza server da scrivere: la chiave pubblica nel QR è l'indirizzo,
la cifratura è inclusa, il relay è un ripiego che non legge nulla, e il collegamento diretto rende
il terminale reattivo. Il relay nostro (approccio 1) ci farebbe scrivere crittografia e server;
WebRTC (2) porta molta complessità per un canale di testo, con lo stack Rust in transizione;
Tailscale (3) è ottimo ma sposta il problema su un altro prodotto e sulla VPN del telefono.

Scelte di contorno:
- **Inizio con i relay pubblici di n0**, campo «relay» nelle impostazioni per passare a un
  `iroh-relay` proprio (VPS o un server dell'utente) senza riabbinare: il relay è un parametro,
  l'identità è la chiave.
- **Tailscale resta possibile come via di riserva**: il ponte può ascoltare anche
  sull'interfaccia Tailscale/rete locale con lo stesso protocollo, per chi ce l'ha già. Non è
  la via principale.
- Reti che bloccano UDP: iroh ripiega sul relay via HTTPS, che passa come navigazione web.

## Sicurezza

### Modello

Il telefono abbinato **è l'utente**: può fare ciò che fa la finestra. Per questo la sua chiave
vale quanto la tastiera del Mac, e la protezione si concentra su quattro punti: chi può
collegarsi, che cosa può chiedere, chi lo ha fatto, che cosa succede se il telefono si perde.

### Cifratura e autenticazione

- **Da capo a capo**: QUIC/TLS 1.3 di iroh fra la chiave del ponte e quella del telefono. Il relay
  inoltra pacchetti cifrati. Nessun nostro server esiste nel percorso dei dati.
- **Autenticazione per dispositivo**: il ponte accetta solo connessioni da chiavi nell'elenco dei
  dispositivi (controllo all'handshake, prima di leggere un solo messaggio). Il telefono accetta
  solo la chiave del Mac abbinato. Niente password, niente token riutilizzabili.
- Un protocollo applicativo con nome e versione (ALPN `jarvis-ccode/1`): versioni incompatibili
  si rifiutano con un messaggio chiaro («aggiorna l'app» / «aggiorna Jarvis CCode»).

### Che cosa può chiedere il telefono

Il ponte **non inoltra il protocollo così com'è**: filtra ogni `Richiesta` con un elenco esplicito
per livello del dispositivo.

| Livello | Può |
| --- | --- |
| **Osserva** | `Iscriviti`, `Elenco`, `Schermo`, `Scorri`, `Cerca`, `ModelliLocali` (senza chiavi), leggere schede, richieste, revisioni |
| **Risponde** | in più: `RispondiPermesso`, `RispondiDomanda`, `Rispondi`, `Lascia`, `InviaProposta`, `ScartaProposta`, `ConfermaDiscussione`, `ChiudiDiscussione`, `ConfermaRevisione`, `Riprendi` |
| **Completo** | in più: `Tasti`, `Incolla`, `Ferma`, `Apri`, `ApriProfilo`, `ApriLocale`, `Chiudi`, `ScegliCoordinatore` |

**Mai**, a nessun livello: le richieste della porta dei segnali (`Segnale`, `Strumento`,
`Attendi`, `Mockup`, `CercaDa`, `ChiediApertura`), `Dimensione` (vedi terminale), `ApriLibero`,
`InstallaSox`, `RimuoviDocker`, `ProfiloPredefinito`, le impostazioni (`MinutiPila`,
`MinutiStandby`, `OreSicurezza`, `Cartelle`, `Coordinatore`), la gestione dei dispositivi. Il
telefono non può abbinare altri telefoni né alzare il proprio livello.

In più: limiti di frequenza e dimensione (tasti e incolla sotto i limiti del custode), `Consenti`
solo con `completo` vero, Face ID/impronta richiesti dall'app per Consenti e, nel livello
Completo, per sbloccare la scrittura dopo 5 minuti di inattività.

Nota onesta su «controllo totale»: scrivere in una sessione di Claude Code equivale a poter far
eseguire comandi sul Mac (`!comando`, o un prompt). Il livello Completo è quindi potente quanto
la tastiera del Mac; per questo è legato a un dispositivo, sbloccato con la biometria e
registrato.

### Le sessioni restano fuori

Oggi il custode rifiuta sulla porta dei comandi i processi discendenti delle sessioni. Il ponte
introduce una via nuova verso quella porta, quindi:
- il ponte lo avvia il custode (non una sessione), e si collega alla porta dei comandi come la
  finestra: il controllo sulla discendenza continua a valere;
- **la chiave del ponte e l'elenco dei dispositivi stanno nel portachiavi del Mac**, con accesso
  limitato all'app firmata, non in file della cartella dati: una sessione (stesso utente Unix)
  potrebbe altrimenti aggiungere la propria chiave all'elenco e rientrare da fuori come «telefono»;
- l'abbinamento si conferma solo dalla finestra (azione dell'utente), mai da `regia` o dagli
  strumenti MCP del coordinatore.

### Che cosa protegge il portachiavi, e che cosa no (Fase 0)

Come è fatto oggi (`crates/ponte/src/archivio.rs`). Regola generale: si fallisce in modo chiuso.

- **Uso reale: solo il portachiavi a protezione dati** (`kSecUseDataProtectionKeychain`), gruppo
  di accesso `J9B2J29CRS.it.deduzzo.jarvis-ccode`, non sincronizzato. Lo leggono e lo scrivono
  solo i programmi firmati dal team J9B2J29CRS con quel diritto (`keychain-access-groups`).
  Se il diritto manca, `jarvis-ponte` **non parte** e lo scrive nel diario. Nessuna ricaduta
  silenziosa sul portachiavi di login.
- **Sviluppo: `--portachiavi-di-sviluppo`**. Usa il portachiavi di login, dove un processo dello
  stesso utente può preparare voci sue; per questo all'avvio chiave ed elenco si **cancellano e
  si ricreano** (nessuna voce esistente vale) e ogni avvio richiede un nuovo abbinamento. Il
  diario lo segnala con un avviso in grande.
- **Prove**: archivio in memoria (`Memoria`), mai il portachiavi.
- Ogni voce si crea **solo con SecItemAdd**, mai con SecItemUpdate (che lascerebbe in piedi
  l'ACL di chi ha creato la voce). Se dopo la cancellazione la voce c'è di nuovo
  (`errSecDuplicateItem`) è manomissione: errore e stop.
- L'elenco dei dispositivi è **sigillato con un HMAC-SHA256** la cui chiave deriva dalla chiave del
  ponte (etichetta `jarvis-ccode/dispositivi`). Sigillo assente o sbagliato: l'elenco vale come
  vuoto, il diario scrive «elenco dei dispositivi manomesso: ignorato», nessun `Ciao` passa.

Che cosa **non** protegge:
- nel modo di sviluppo, un processo dello stesso utente che legge la voce `chiave` dopo l'avvio
  del ponte (macOS chiede il permesso all'utente, ma un «Consenti sempre» lo apre) può
  falsificare il sigillo e aggiungere la propria chiave fino al riavvio successivo;
- il sigillo da solo ferma chi scrive nell'elenco senza conoscere la chiave, non chi la conosce.
  Contro questo vale solo la protezione dati dell'app firmata.

**Da fare in Fase 1 (app firmata)**: mettere `jarvis-ponte` dentro il pacchetto dell'app, firmato
dal team J9B2J29CRS con il diritto `keychain-access-groups = [J9B2J29CRS.it.deduzzo.jarvis-ccode]`
(e il profilo di provisioning che lo autorizza); provare che il ponte firmato parte e scrive lì,
che un binario non firmato riceve `errSecMissingEntitlement` (-34018) e non parte, e che
`security find-generic-password -s it.deduzzo.jarvis-ccode.ponte` non vede le voci. Le voci si creano con
`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` (leggibili a Mac bloccato dopo il primo sblocco,
mai nei backup): provare anche il ponte firmato **a Mac bloccato**, con un telefono che si ricollega. In Fase 0
questo ramo del codice non è provato: il binario di sviluppo non è firmato.

### Registro delle azioni

- Il diario del ponte registra collegamenti, scollegamenti, rifiuti e ogni richiesta con
  dispositivo, tipo, sessione e lunghezza: **mai il testo**, come il resto del diario.
- In Impostazioni → Telefono, per ogni dispositivo, le ultime azioni (es. «ha consentito Bash in
  jarvis-code alle 14:02», «ha scritto 42 caratteri nella sessione 7»).
- Il custode registra la provenienza delle risposte ai permessi (finestra o dispositivo X), così
  si sa sempre chi ha approvato.

### Se il telefono si perde

1. L'app è chiusa da Face ID/impronta/codice: chi trova il telefono sbloccato non entra comunque
   senza la biometria (dopo il timeout).
2. Dal Mac, **Revoca**: la chiave esce dall'elenco, la connessione si chiude subito, le notifiche
   smettono (il token è dimenticato). Il telefono non ha nulla da riusare: la sua chiave non apre
   più niente.
3. Se il Mac non è a portata, la gestione dei dispositivi resta comunque solo sul Mac (scelta
   voluta: nessun telefono può toccare gli altri). Fino al ritorno al Mac protegge la biometria
   dell'app; in più, se attivata, la scadenza automatica dei dispositivi inattivi. Un «revoca
   tutti gli altri» da un secondo telefono è possibile in futuro, ma allarga la superficie e va
   deciso apposta.
4. Le chiavi del telefono non finiscono nei backup iCloud/Google: un ripristino su un altro
   telefono richiede un nuovo abbinamento.

## Tecnologia dell'app

Requisiti che contano qui: **terminale fluido** (una griglia fino a ~200×60 celle aggiornata
molte volte al secondo), **push** con decifratura sul dispositivo, **voce**, e **condivisione del
codice Rust** (tipi del protocollo, iroh, cifratura).

| | Terminale | Push/voce | Codice Rust condiviso | Una sola interfaccia | Note |
| --- | --- | --- | --- | --- | --- |
| **Flutter** (3.50, novembre 2026) | ottimo: `CustomPainter` disegna la griglia a 60 fps | plugin maturi; estensione iOS in Swift | `flutter_rust_bridge` (2.x) chiama il crate Rust direttamente | sì | Dart in mezzo |
| **React Native / Expo** (SDK 57, RN 0.86) | buono, ma griglia in JS o vista nativa da scrivere | ottimi (expo-notifications) | via moduli nativi (uniffi‑bindgen‑react‑native) | sì | più strati fra Rust e schermo |
| **Nativo Swift + Kotlin** | il migliore | il migliore | uniffi (0.32, giugno 2026), come fa iroh-ffi | **no, due** | più lavoro e due interfacce da tenere allineate |
| **Kotlin Multiplatform** + Compose Multiplatform (iOS stabile dalla 1.8) | buono | da scrivere per piattaforma | uniffi genera Kotlin per JVM/Android; per iOS serve un generatore di terze parti | sì | doppio ponte Rust→Kotlin/Native |
| **Nucleo Rust + uniffi** (sotto una delle UI) | — | — | protocollo, iroh, cifratura in un crate | — | è il pezzo comune, non un'alternativa alla UI |

### Raccomandazione: Flutter con un nucleo Rust condiviso

- **Nucleo Rust** (crate nuovo `crates/telefono`, compilato per iOS e Android): usa
  **direttamente `crates/protocollo`** (gli stessi `Richiesta`/`Evento`, nessuna copia dei tipi
  in un'altra lingua), iroh per il collegamento, l'abbinamento, la decifratura delle notifiche, la
  riconnessione e lo stato delle sessioni. All'interfaccia arrivano strutture già pronte.
- **Interfaccia in Flutter** tramite `flutter_rust_bridge`: una sola interfaccia per i due
  telefoni, con il terminale disegnato su `CustomPainter` dalle `Linea`/`Tratto` (nessun
  emulatore: il custode renderizza già).
- **Pezzi nativi piccoli dove servono**: estensione delle notifiche su iOS (Swift, decifra con
  CryptoKit o con la stessa libreria Rust), servizio FCM su Android (Kotlin), riconoscimento e
  sintesi vocale con le API di sistema via plugin.

Perché non il nativo doppio: sarebbe la scelta più curata, ma raddoppia le interfacce da tenere
allineate a ogni funzione nuova del Mac, proprio il problema che il porting su Windows e Linux ha
voluto evitare. Perché non React Native: tutto ciò che conta qui (rete, cifratura, protocollo) è
già Rust, e JS aggiunge uno strato senza vantaggi. Perché non KMP: il collegamento fra Rust e
Kotlin/Native su iOS è oggi di terze parti. Se l'utente preferisce interfacce native, il nucleo
Rust resta identico e si cambia solo lo strato sopra (con uniffi al posto di
flutter_rust_bridge).

## Lato Mac: il ponte

### Processo separato

Un binario nuovo, **`jarvis-ponte`** (crate `crates/ponte`), dentro il pacchetto dell'app. Il
custode lo avvia quando il telefono è attivato nelle impostazioni (spento di serie) e lo riavvia
se cade.

Perché separato e non un thread del custode:
- il custode possiede i PTY di tutte le sessioni: la rete verso Internet (iroh, tokio, TLS) non
  deve stare nel processo che, se cade, chiude tutto;
- superficie d'attacco isolata: un difetto nel codice di rete non ha in mano i terminali;
- «spegnere il telefono» = fermare un processo; il custode non cambia.

### Come espone il protocollo

```
telefono ──iroh/QUIC (TLS 1.3, chiavi)──▶ jarvis-ponte ──socket Unix (porta comandi)──▶ custode
```

- Il ponte è **un cliente del custode come la finestra**: apre la porta dei comandi, si iscrive,
  riceve gli eventi. Per ogni telefono collegato tiene una connessione al custode (o una sola con
  smistamento; da decidere in implementazione).
- Sul canale iroh viaggiano **le stesse righe JSON** del protocollo, in uno stream QUIC. Il ponte:
  - **filtra** le richieste per livello (tabella sopra) e aggiunge la provenienza;
  - **dosa gli schermi**: inoltra `Righe` solo della sessione aperta sul telefono, al più
    ~10 aggiornamenti al secondo (unisce le differenze intermedie), schermo completo alla
    (ri)connessione; compressione facoltativa;
  - **toglie ciò che non serve o non deve uscire**: percorsi assoluti abbreviati se si vuole,
    nessuna chiave dei profili (già oggi `ProfiloInfo` non ne contiene).
- Richieste nuove, solo dalla finestra (porta comandi, non inoltrabili dal ponte):
  `Telefono { attivo }`, `Abbina` (→ evento con il contenuto del QR e poi il codice di conferma),
  `ConfermaAbbinamento { si }`, `Dispositivi`, `RevocaDispositivo { chiave }`,
  `LivelloDispositivo { chiave, livello }`. Il ponte stesso parla con il custode per queste cose
  con un segreto suo, come gli hook.
- Richiesta nuova per la chat (fase 3): `UltimeRisposte { id }` restituisce le ultime risposte
  testuali del coordinatore dalla sua trascrizione, per le bolle e la sintesi vocale.

### Notifiche push senza un server che legga

Quando l'app è in background il sistema chiude la connessione: servono APNs (iPhone) e FCM
(Android). Il ponte decide **quando** notificare (eventi della lista sopra, con ritardo e
raggruppamento) e manda **solo contenuto cifrato**:

- **Chiave delle notifiche** generata dal telefono all'abbinamento e condivisa col ponte dentro il
  canale iroh. Il ponte cifra `{titolo, testo, sessione, richiesta}` con ChaCha20‑Poly1305 e un
  nonce nuovo.
- **iPhone**: notifica con `mutable-content: 1`, testo di ripiego generico («Jarvis CCode: una
  sessione ti aspetta») e il cifrato nel payload; l'**estensione delle notifiche** (Notification
  Service Extension) lo decifra con la chiave condivisa via App Group/portachiavi e sostituisce il
  testo. Se la decifratura fallisce si vede solo il ripiego generico. `apns-collapse-id` per
  richiesta, così le notifiche superate si rimpiazzano.
- **Android**: messaggio FCM di soli dati ad alta priorità; l'app lo decifra e mostra la
  notifica locale.
- **Chi invia**:
  - *Uso personale (proposto per iniziare)*: l'app la compila e firma l'utente con il suo account
    sviluppatore; la chiave APNs (.p8) e l'account di servizio Firebase stanno nel portachiavi del
    Mac, e **il ponte invia direttamente** ad APNs e FCM via HTTPS. Nessun server nostro. Apple e
    Google vedono token, orario e byte cifrati.
  - *Distribuzione pubblica*: le credenziali push non possono stare sui Mac degli utenti. Serve un
    **inoltro push minimo** (es. una funzione serverless) che riceve `{token, cifrato}` e lo passa
    ad APNs/FCM senza conservarlo. Vede metadati, non contenuti, e il codice è pubblico.
  - *Android senza Google*: UnifiedPush/ntfy auto‑ospitato come alternativa, stesso cifrato.

## Fasi di rilascio

**Fase 0 — prova di fattibilità (giorni).** `jarvis-ponte` con iroh e il filtro; un cliente da
riga di comando (`regia telefono …`) che dal Mac di un amico o da un VPS si abbina con il
contenuto del QR, elenca le sessioni, legge uno schermo e risponde a un permesso. Misure: tempo
di collegamento, quota di collegamenti diretti vs relay, latenza di un tasto, banda di uno
schermo.

**Fase 1 — MVP.** App Flutter su iPhone e Android (TestFlight e APK diretto): abbinamento con QR
e codice di conferma, elenco sessioni con stato e scheda, terminale in lettura con scrittura dal
campo di testo e tasti speciali, permessi/domande/«Da fare»/proposte, Face ID, gestione e revoca
dei dispositivi sul Mac, registro. Notifiche solo ad app aperta.

**Fase 2 — sempre in tasca.** Notifiche push cifrate (APNs/FCM dal ponte), azioni dalla
notifica, apertura sessioni con profili e ricerca progetti, coordinatore con vista chat e
dettatura, pila e standby, livelli dei dispositivi.

**Fase 3 — completo.** Voce in entrambe le direzioni con il coordinatore e bolle dalla
trascrizione, revisioni e rapporti, risorse e misure, mockup (il ponte inoltra solo gli
indirizzi locali approvati del mockup attraverso iroh), relay proprio dalle impostazioni, più Mac
nello stesso telefono, widget e Live Activity («3 sessioni ti aspettano»).

## Misure della Fase 0 (20 dicembre 2026)

Prova sullo stesso Mac (MacBook Air, Wi‑Fi di casa), build di debug, custode di prova in una
cartella temporanea (`regia-custode --dati <tmp> --comando-prova "bash --norc"`), ponte con
`--relay pubblico --archivio-di-prova`, relay n0 `euc1-1.relay.n0.iroh.link`. Tre giri per caso.

| Caso | Collegamento | Percorso | Andata e ritorno di `Elenco` (20 prove) | Schermo completo |
| --- | --- | --- | --- | --- |
| QR completo (indirizzi diretti + relay) | 34–49 ms | diretto da subito | mediana 0,9–1,3 ms, massimo 4,7–7,7 ms | 2535 byte (shell 80×24) |
| QR senza indirizzi diretti (solo relay) | 407–433 ms | relay al collegamento, diretto dopo le prove (hole punching) | mediana 0,9–2,5 ms, massimo 3,5–43,9 ms | 2535 byte |

Visti anche: codice di conferma uguale ai due lati (772907), conferma dal terminale del Mac,
`sessioni`, `schermo 1`, `consenti 4242` → il custode risponde «richiesta già chiusa» (passa il
filtro, decide il custode). Il diario del ponte registra solo tipo, sessione e lunghezza.

Che cosa queste misure **non** dicono: sullo stesso Mac il percorso diretto è la rete locale.
Restano da misurare il tempo di collegamento e la quota diretto/relay **da un'altra rete fisica**
(per esempio un portatile sull'hotspot del telefono, o un VPS), e la latenza di un tasto.

### Prova da un'altra rete (da fare a mano)

Sul Mac (custode di prova, non quello di tutti i giorni):

```sh
cargo build -p custode --bin regia-custode -p ponte -p telefono
T=$(mktemp -d); mkdir -p $T/dati $T/diari $T/progetto
REGIA_DIARI=$T/diari target/debug/regia-custode --dati $T/dati --comando-prova "bash --norc" &
REGIA_DIARI=$T/diari target/debug/jarvis-ponte --dati $T/dati --relay pubblico --archivio-di-prova abbina
# copia la riga jarvisccode://… stampata; alla domanda «Abbinare …? Codice …» rispondi s
```

Sull'altro computer, su un'altra rete (hotspot del telefono o VPS), con lo stesso repository:

```sh
cargo build -p telefono
target/debug/telefono-prova --dir /tmp/tel abbina 'jarvisccode://…'   # stesso codice del Mac
target/debug/telefono-prova --dir /tmp/tel sessioni
target/debug/telefono-prova --dir /tmp/tel misura                     # ripetere 3 volte
```

Per una sessione da guardare, sul Mac: `printf '{"op":"apri","cartella":"%s"}\n' $T/progetto | nc -U $T/dati/custode.sock`.
Annotare qui collegamento, percorso (diretto/relay al collegamento e dopo), mediana e massimo.
Alla fine fermare ponte e custode di prova (Ctrl-C, `kill %1`) e cancellare `$T` e `/tmp/tel`.

## Prova della Fase 1 (20 dicembre 2026)

Prova completa automatica, `app/strumenti/prova-completa.sh ios|android`: custode di prova in
una cartella temporanea (`--dati`, archivio `Memoria`, relay disattivato), il suo ponte, e l'app
vera sul simulatore iOS (iPhone 16 Pro, iOS 18.6, simulatore dedicato «Jarvis CCode prova») e
sull'emulatore Android (AVD dedicato `Jarvis_CCode_prova`, Android 16, arm64). Il lato Mac lo fa
`app/strumenti/banco_mac.py` sulle prese del custode di prova: accende il telefono, chiede
l'indirizzo di abbinamento, conferma il codice, e quando nel terminale compare `ciao` apre un
permesso finto (Bash `touch prova-dal-telefono.txt`) come farebbe l'hook.

Passi riusciti su **entrambi**:

1. sblocco all'avvio con la biometria vera del sistema (Face ID del simulatore; su Android il PIN
   del dispositivo, perché l'emulatore senza GUI non offre un'impronta da toccare);
2. abbinamento incollando l'indirizzo, codice uguale ai due lati, «Collegato · diretto»;
3. nuova sessione da una cartella, terminale, `echo ciao` + Invio, `ciao` disegnato dall'app;
4. permesso in «Aspettano te», Consenti, biometria di nuovo, e l'hook riceve
   `{"esito": "consenti"}`.

Foto: `docs/immagini/telefono/ios-01…09-*.png` e `android-02…09-*.png`. Su Android lo sblocco
di sistema vieta le schermate (FLAG_SECURE): le foto 01 e 08 sarebbero nere e non ci sono.

Note per chi la ripete: su iOS `flutter test` reinstalla l'app e così perde il permesso di Face
ID (che il simulatore chiede con un avviso non toccabile da una prova); lo script costruisce la
prova come app, scrive il permesso nel database privacy del simulatore dedicato e legge le stampe
dal registro di sistema.

Che cosa **non** è provato e resta a mano: firma con l'account Apple e la chiave Android
dell'utente, installazione sui telefoni veri, QR inquadrato con la fotocamera vera, prova da
un'altra rete (vedi sopra), riconnessione dopo un cambio di rete reale, ritorno dopo più di 5
minuti in sottofondo su un telefono vero.

## Fase 2: com'è fatta (20 dicembre 2026)

- **Notifiche.** Il telefono genera una chiave di 256 bit al primo sblocco (iOS: portachiavi con
  il gruppo condiviso `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.condivisa`,
  `AfterFirstUnlockThisDeviceOnly`; Android: preferenze private avvolte da una chiave AES del
  Keystore) e la manda al ponte con `RegistraNotifiche { piattaforma, token, chiave }` a ogni
  collegamento. Il ponte la intercetta prima del filtro, non la passa mai al custode e la tiene
  nel record del dispositivo (via con la revoca). La **vedetta** del ponte ha una connessione sua
  al custode: un permesso, una domanda, una proposta, un'apertura, una revisione da confermare o
  una discussione aperti da 20 secondi diventano una notifica, una volta sola, ai telefoni **non
  collegati** (l'app in sottofondo chiude il collegamento). Contenuto `ChaCha20-Poly1305` con AAD
  `jarvis-ccode/notifica/1`; ad Apple vanno solo il ripiego «Jarvis CCode / Una sessione ti
  aspetta», `mutable-content` e il blob; a Google un messaggio di soli dati.
- **Azioni.** iPhone: estensione «Notifiche» (Notification Service Extension) che decifra con
  CryptoKit e sceglie i pulsanti; Android: `FirebaseMessagingService` che decifra con
  `ChaCha20/Poly1305` (Android 9+, prima resta il ripiego). «Consenti…» c'è solo per un permesso
  `completo` con il dettaglio intero (al più 1500 byte); tutti i pulsanti aprono l'app, che
  chiede la biometria, mostra il comando decifrato per intero e manda `ConsentiLetto` con
  l'impronta di quel contenuto. «Nega» aspetta il collegamento e poi nega.
- **Credenziali.** Impostazioni → Telefono → Notifiche push: Team ID, Key ID, chiave .p8,
  «Sandbox», account di servizio FCM. La finestra legge i file e li passa al custode, che li dà
  al ponte; il ponte li controlla (chiave P-256, JSON di servizio con `token_uri` di Google e
  nessun altro) e li salva nel suo portachiavi (voce `push`). Non tornano mai indietro: la
  finestra vede solo «configurato sì/no» e l'ultimo errore. APNs con JWT ES256 su HTTP/2, FCM v1
  con JWT RS256 scambiato per un token di accesso; redirect spenti; un token scaduto (APNs 410,
  FCM `UNREGISTERED`) si dimentica.
- **App.** Nuova sessione con profili (★ il predefinito) e ricerca dei progetti; coordinatore come
  chat (il suo schermo, il campo, il modo); dettatura con `speech_to_text` in italiano che riempie
  il campo e non invia; sessioni in pila e in standby con «Riprendi»; sblocco anche dopo 5 minuti
  senza tocchi in primo piano; errori del portachiavi o del collegamento con «Riprova»; la X
  durante l'abbinamento ferma davvero il tentativo; «Tieni ferma» rimandata a ogni
  ricollegamento; pulsante «+» rotondo.

### Che cosa deve fare l'utente per le notifiche vere

1. **Apple**: nel portale sviluppatori (team `J9B2J29CRS`) abilitare «Push Notifications»
   sull'identificativo `it.deduzzo.jarvisccode`, creare l'identificativo
   `it.deduzzo.jarvisccode.Notifiche` per l'estensione e un gruppo portachiavi condiviso (lo
   gestisce Xcode con la firma automatica), poi in *Keys* creare una chiave APNs e scaricare il
   file `AuthKey_XXXXXXXXXX.p8` (si scarica una volta sola).
2. In Xcode aprire `app/ios/Runner.xcworkspace`, scegliere il team per i target **Runner** e
   **Notifiche**, installare sul telefono. Un'app installata da Xcode usa i server di sviluppo:
   in Impostazioni → Telefono spuntare «Sandbox».
3. **Android**: creare un progetto Firebase con un'app Android `it.deduzzo.jarvisccode`,
   scaricare `google-services.json` in `app/android/app/` (è nel `.gitignore`) e, in Impostazioni
   del progetto → Account di servizio, generare una chiave privata (un JSON).
4. Sul Mac: Impostazioni → Telefono → Notifiche push, inserire Team ID, Key ID, il percorso del
   `.p8` e del JSON di servizio, «Salva nel portachiavi», poi «Notifica di prova».
5. Sul telefono: aprire l'app una volta e consentire le notifiche (al primo sblocco).

## Prova della Fase 2 (20 dicembre 2026)

Stessa prova automatica della Fase 1 (`app/strumenti/prova-completa.sh ios|android`), allungata.
Il custode di prova gira con una HOME finta (`$T/casa`, tre progetti finti in `dev/`): la ricerca
non vede mai le cartelle dell'utente. Il ponte ha `--ritardo-notifiche 3` e `--push-su-file`:
scrive il corpo che manderebbe ad APNs o FCM in un file invece di spedirlo. Passi riusciti su
**entrambi**, oltre a quelli della Fase 1:

5. nuova sessione con i profili (★ Claude predefinito) e l'elenco dei progetti trovati sul Mac;
6. pagina del coordinatore (spento, Claude, Codex);
7. l'app va in sottofondo (lo script apre le Impostazioni): chiude il collegamento, il ponte la
   vede scollegata, il banco apre un secondo permesso (`rm -rf build-di-prova`), dopo 3 secondi
   la vedetta scrive **una** notifica cifrata; lo script controlla che il comando non compaia in
   chiaro nel file e la consegna al sistema;
8. il telefono la decifra: su Android il servizio la mostra già decifrata con «Consenti…» e
   «Nega» (foto `android-11b`); su iOS vedi la nota sotto;
9. «Consenti…» dalla notifica: l'app mostra il comando decifrato per intero, Consenti, biometria,
   e l'hook riceve `{"esito": "consenti"}` tramite `ConsentiLetto` con l'impronta.

Foto nuove: `ios-10…13-*.png`, `android-10…13-*.png` e `android-11b-notifica-di-sistema.png`.

Note per chi la ripete:

- **iOS: `simctl push` non passa dall'estensione.** Con Xcode 27 e il simulatore iOS 18.6 il
  `CoreSimulatorBridge` aggiunge la notifica direttamente al centro notifiche: l'estensione
  «Notifiche» non viene avviata e si vede il ripiego. Per questo il codice dell'estensione
  (`preparaNotifica` in `ios/Notifiche/Condivisa.swift`) è condiviso con l'app, e la prova lo
  esegue dall'app sul blob arrivato (con la chiave letta dal portachiavi condiviso): prova
  cifratura compatibile (ring ↔ CryptoKit), chiave nel gruppo condiviso e scelta dei pulsanti
  (`JC_CONSENTI`), non l'avvio dell'estensione da parte di iOS. Quello va visto su un iPhone vero
  con APNs.
- Sul simulatore la domanda di permesso delle notifiche non si può toccare: la prova chiede
  l'autorizzazione provvisoria (niente banner); su Android il permesso lo dà lo script con
  `pm grant`.
- Il tocco sul pulsante della notifica non è automatizzato: la prova manda all'app il messaggio
  nativo che il tocco produrrebbe (azione + blob vero arrivato).
- Su Android 16 lo sblocco di sistema vieta ancora le schermate (foto 01 e 08 assenti).
- Il ponte vede l'app scollegata quando chiude il collegamento andando in sottofondo (iOS le dà
  qualche secondo con `beginBackgroundTask`); se il sistema la sospende prima, solo alla
  scadenza della connessione QUIC.

Che cosa **non** è provato e resta a mano: invio vero ad APNs e FCM (servono le credenziali, vedi
sopra), l'estensione avviata da iOS, la notifica a telefono bloccato, «Consenti» dalla notifica
con l'app chiusa del tutto su un telefono vero.

## Fase 3: com'è fatta (20 dicembre 2026)

- **Chat del coordinatore.** Nuova richiesta `UltimeRisposte { id }` (livello Osserva): il
  custode risponde solo per la sessione che è il coordinatore, leggendo la coda (512 KB) della sua
  conversazione — il JSONL di Claude in `~/.claude/projects` o il rollout di Codex in
  `$CODEX_HOME/sessions` — e restituisce al più 30 voci `utente`/`coordinatore` (ciascuna al più
  4000 caratteri; niente messaggi di sistema, sidechain o testi che iniziano con `<`). L'app le
  mostra a bolle e le rilegge ogni 4 secondi mentre la chat è aperta; il suo schermo resta a un
  tocco.
- **Voce.** «Leggi le risposte» legge con la sintesi del sistema (`flutter_tts`, italiano) solo le
  risposte arrivate dopo l'apertura, senza codice né segni di formattazione. «Mani libere»: dopo
  la lettura il telefono ascolta (`speech_to_text`), mette il testo nel campo e lo manda dopo un
  conto alla rovescia di 3 secondi con «Annulla». Solo testo al coordinatore con `Scrivi` e
  `Tasto(invio)`: nessuna via vocale arriva a `Consenti` o `ConsentiLetto`, e l'invio a voce non
  parte se il testo è vuoto o se il coordinatore aspetta te (un suo permesso o una sua domanda
  aperti, o stato «aspetta te»): con Codex un Invio nel terminale potrebbe rispondere «sì».
- **Revisioni e rapporti.** L'elenco delle revisioni (`Evento::Revisione`), le più recenti prima;
  quelle pronte aprono il rapporto con la richiesta nuova `Rapporto { revisione }` (Osserva), che
  il custode legge dal file del rapporto solo per revisioni pronte.
- **Risorse e misure.** Sopra le sessioni la memoria del Mac (libera, sessioni, MCP); sulle schede
  i processi appesi e Docker (`Evento::Misure`, `Appesi`, `Risorse`).
- **Mockup attraverso il ponte.** Le pagine viaggiano su stream iroh in più della stessa
  connessione: il telefono manda `ChiestaMockup { mockup, variante, percorso }` (una riga), il
  ponte risponde `TestaMockup { stato, tipo, lunghezza, posizione }` e il corpo (al più 16 MB).
  Il ponte serve **solo** varianti di un mockup aperto adesso (tiene i `MockupAperto`/`Chiuso` e
  le cartelle delle sessioni della connessione), ricontrolla ogni variante con
  `indirizzo_locale`, e poi: `http://localhost|127.0.0.1|[::1]:porta` → sempre `127.0.0.1` o
  `[::1]` sulla **stessa porta** con l'intestazione `Host` originale; `file://` → solo file
  accanto a quello della variante, dentro la cartella della sessione, dopo `canonicalize` (niente
  collegamenti che escono). Percorsi rifiutati: senza `/` iniziale, con `//`, `\`, `#`, spazi o
  caratteri di controllo, `.`/`..` anche codificati, `%2f`, più di 2048 byte. Solo `GET`, niente
  redirect seguiti (un 3xx torna al telefono solo se resta nella variante), 15 secondi, 8 pagine
  insieme per telefono, varianti `https` non supportate. Sul telefono un server su `127.0.0.1`
  (porta a caso) per la vista web: la prima visita a `/__jc/<gettone casuale>` dà un biscotto
  `HttpOnly; SameSite=Strict`; senza biscotto risponde 403 (le altre app del telefono possono
  raggiungere `127.0.0.1`). La vista web naviga solo su quel server. Risposta con «Approva»,
  «Modifica…» (con commento) o «Rimanda»: `RispondiMockup` è passato dal «mai» al livello
  Risponde, come le domande.
- **Relay.** Il benvenuto del ponte dice il relay del Mac (`relay`, `n0`, campi con default): se
  è un URL valido e diverso da quello salvato, il telefono lo segue e lo salva. Dal menu «Relay»
  si può scrivere a mano (solo `https://`, spegne n0, con la biometria) per il caso in cui il Mac
  ha cambiato relay mentre il telefono non riusciva a collegarsi.
- **Più Mac.** «Abbina un altro Mac» aggiunge (con avviso e biometria) invece di sostituire;
  dal menu «Passa a …». Uno collegato alla volta. Ogni Mac ha la sua chiave delle notifiche
  (elenco `macs` nel portachiavi dell'app); la parte nativa riceve tutte le chiavi una dopo
  l'altra (32 byte ciascuna) e prova ognuna, così un Mac non legge le notifiche dell'altro;
  toccare la notifica di un altro Mac porta a quel Mac. «Dimentica» toglie la chiave di quel Mac
  e passa a un altro, se c'è. La chiave della Fase 2 passa al Mac salvato senza abbinare di nuovo.
- **Riquadro e Live Activity.** Widget «Ti aspettano» (iOS: estensione `Riquadro`, WidgetKit;
  Android: `WidgetAttese`) e, su iPhone, la Live Activity «3 sessioni ti aspettano». Solo il
  numero e l'ora in cui l'app l'ha saputo (iOS: in un gruppo del portachiavi solo per il conto,
  `…jarvisccode.riquadro`, separato dalle chiavi delle notifiche; Android: preferenze private). Si aggiornano ad app aperta e collegata: **niente push verso le Live Activity**,
  perché Apple vedrebbe il numero in chiaro.
- **Icona.** Quella del Mac (`crates/finestra/risorse/icona.svg`): `app/strumenti/crea-icone.sh`
  la ritaglia a tutto campo per iOS (senza trasparenza) e fa l'icona adattiva di Android
  (tessere in primo piano, sfumatura sul fondo).
- **Minori della Fase 2.** Raggruppamento delle notifiche opaco (`collapse-id`, `collapse_key` e
  `data.collasso` sono un HMAC-SHA256 con la chiave del telefono, 32 cifre esadecimali); cache
  dei JWT e dei token di accesso legate all'impronta delle credenziali; credenziali illeggibili
  nel portachiavi: salvarne una sola non cancella l'altra (errore che chiede di inserirle
  entrambe); un token scaduto si dimentica solo se è ancora quello registrato (niente gara con
  una registrazione nuova); niente notifiche di aperture, revisioni o discussioni di sessioni
  chiuse; «ferme» e schermo guardato si rimandano dopo un riavvio del Mac solo se uuid e cartella
  sono gli stessi; il PIN di Android durante «Consenti» non chiude più il collegamento.

### Che cosa deve fare l'utente (Fase 3)

1. **Apple**: per il widget creare l'identificativo `it.deduzzo.jarvisccode.Riquadro` e il
   gruppo portachiavi `it.deduzzo.jarvisccode.riquadro` (solo app e widget: il widget non vede
   le chiavi delle notifiche), poi scegliere il team anche per il target **Riquadro** in Xcode.
2. Sul telefono: aggiungere il riquadro «Ti aspettano» dalla schermata Home; su iPhone lasciare
   attive le Live Activity per Jarvis CCode (Impostazioni → Jarvis CCode).
3. La prima volta che si usa «Leggi le risposte» o «Mani libere» il telefono chiede microfono e
   riconoscimento vocale.

## Prova della Fase 3 (20 dicembre 2026)

Stessa prova automatica (`app/strumenti/prova-completa.sh ios|android`), riuscita su **entrambi**.
In più rispetto alla Fase 2:

10. dopo il primo permesso il banco del Mac apre, come `regia mcp`, un mockup con due varianti
    (`http://localhost:<porta>/` e `/chiara.html`) servite da un piccolo server HTTP su
    `127.0.0.1` del Mac; il telefono lo vede in «Mockup da scegliere» (foto `14`);
11. la vista web apre le due varianti: le pagine vengono dal server del Mac **attraverso il
    ponte** (stream iroh, server locale del telefono con il biscotto) — foto `15` e `16`;
12. «Approva» sulla seconda: la sessione riceve `{"esito":"approvato","variante":"Chiara"}`, e lo
    script lo controlla;
13. il menu con Revisioni, Relay, «Abbina un altro Mac» e Dimentica (foto `17`) e l'elenco delle
    revisioni (vuoto nel custode di prova, foto `18`);
14. su Android «Consenti» chiede il PIN (che mette l'app in pausa) e il consenso arriva lo stesso:
    è il caso della correzione del PIN.

La barra della memoria compare sopra le sessioni in tutte le foto da `04`.

Che cosa **non** è nella prova automatica (coperto dalle prove dei widget e del nucleo, da
vedere a mano su un telefono vero): la chat a bolle con un coordinatore acceso (nel custode di
prova è spento: accenderlo vorrebbe Claude o Codex veri), la sintesi vocale e «Mani libere»
(il simulatore non ha microfono), il riquadro sulla schermata Home e la Live Activity (vanno
aggiunti a mano dalla Home), il passaggio fra due Mac veri e la notifica di un secondo Mac, il
relay che cambia sul Mac.

## Rischi

- **Potenza del livello Completo**: chi ha il telefono sbloccato e la biometria ha in mano il Mac.
  Mitigazioni: biometria, livelli, registro, revoca, spegnimento; niente approvazioni senza
  `completo`.
- **Sessioni dello stesso utente Unix** che toccano chiavi o elenco del ponte: chiavi nel
  portachiavi legate all'app firmata; da provare esplicitamente con un test di sicurezza.
- **Background su iOS**: la connessione cade dopo pochi secondi; tutto il «tempo reale fuori
  dall'app» dipende dalle push. Se le push non arrivano (modalità concentrazione, risparmio
  energetico) l'utente non lo sa: mostrare nell'app l'ora dell'ultimo evento ricevuto.
- **Dipendenza dai relay pubblici di n0**: ritirano le versioni vecchie; mitigazione: app
  aggiornata e campo «relay proprio».
- **Leggibilità**: Claude Code su 120+ colonne su uno schermo da telefono è scomodo; il valore
  vero sta nelle schede, nelle richieste e nella chat; il terminale è la riserva.
- **Revisione dell'App Store**: le app di terminale remoto sono ammesse, ma la descrizione deve
  essere chiara; per l'uso personale basta TestFlight o la firma di sviluppo.
- **Evoluzione del protocollo**: ogni cambio in `Richiesta`/`Evento` tocca anche l'app.
  Mitigazione: il nucleo usa lo stesso crate `protocollo`, versione negoziata all'handshake,
  campi nuovi sempre con `#[serde(default)]`.
- **Batteria e dati**: dosaggio degli schermi e nessuna connessione in background.

## Decisioni dell'utente (20 dicembre 2026)

1. **Uso personale.** L'app la firma l'utente con i suoi account Apple e Google. Le notifiche
   partono direttamente dal ponte verso APNs e FCM con le sue credenziali, che stanno nel
   portachiavi del Mac. Nessun server nostro, nessun inoltro push.
2. **Controllo completo.** Ogni telefono abbinato ha il livello Completo. I livelli Osserva e
   Risponde restano nel filtro del ponte, ma non si scelgono nell'interfaccia. L'elenco «Mai»
   vale sempre.
3. **Sblocco biometrico obbligatorio all'avvio.** L'app non mostra nulla e non si collega finché
   Face ID, impronta o il codice del telefono non la sbloccano. Confermato dall'utente: lo
   sblocco si chiede anche quando l'app torna in primo piano dopo più di 5 minuti in background, e dopo 5 minuti senza tocchi con l'app aperta (confermato anche questo il 20 dicembre 2026).
   Consenti nei permessi chiede sempre la biometria.
4. **Flutter** con il nucleo Rust condiviso, come raccomandato.
5. **iPhone e Android insieme**, perché Flutter dà un'interfaccia sola. La scrittura nel terminale
   è nell'MVP, perché il controllo è completo.
6. **Relay** (l'utente non ha scelto): si parte con i relay pubblici di n0. Nelle impostazioni del
   Mac c'è un campo per l'indirizzo di un `iroh-relay` proprio.

## Fonti (verificate il 20 dicembre 2026)

- iroh, rilasci (1.7.0 del 10 dicembre 2026, relay v3, post‑quantistico):
  https://github.com/n0-computer/iroh/releases
- iroh 1.0 e binding ufficiali Swift/Kotlin: https://iroh.computer/blog/v1 ·
  https://docs.iroh.computer/languages/swift · https://docs.iroh.computer/languages/kotlin ·
  https://github.com/n0-computer/iroh-swift
- uniffi-rs (0.32.0, giugno 2026): https://github.com/mozilla/uniffi-rs/blob/main/CHANGELOG.md
- webrtc-rs, congelamento della 0.17 e passaggio al nucleo sans‑I/O:
  https://webrtc.rs/blog/2026/01/31/webrtc-v0.17.0-feature-freeze-sansio-shift.html
- str0m: https://docs.rs/crate/str0m/0.23.1
- Headscale 0.29.7: https://newreleases.io/project/github/juanfont/headscale/release/v0.29.7
- Tailscale e altre VPN su iOS/Android (una VPN alla volta): https://tailscale.com/kb/1105/other-vpns
- tsnet incorporato in Flutter e limiti su Android: https://pub.dev/documentation/tsnet_flutter/0.3.0
- Flutter (3.50, novembre 2026): https://docs.flutter.dev/release/whats-new
- flutter_rust_bridge: https://github.com/fzyzcjy/flutter_rust_bridge
- Expo SDK 57: https://expo.dev/changelog/sdk-57
- Compose Multiplatform per iOS stabile (1.8.0) e 1.11:
  https://blog.jetbrains.com/kotlin/2025/05/compose-multiplatform-1-8-0-released-compose-multiplatform-for-ios-is-stable-and-production-ready/ ·
  https://blog.jetbrains.com/kotlin/2026/05/compose-multiplatform-1-11-0
- Estensione delle notifiche iOS e `mutable-content`:
  https://developer.apple.com/documentation/usernotifications/unnotificationserviceextension
