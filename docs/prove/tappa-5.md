# Tappa 5 — rifiniture: prova vera

Data: 19 dicembre 2026.

## Pulizia Docker

- Risorse vere create a mano con l'etichetta di Compose `regia-99` (container fermo, rete,
  volume, da `alpine` già presente: nessun download). Il pannello «Pulizia Docker» le ha
  elencate con l'avviso sul volume e la conferma con il conto
  (`tappa-5-docker.png`); la rimozione dal custode le ha tolte tutte e tre, nient'altro toccato.
- Dopo la revisione: solo Docker locale (contesto `unix://`, niente `DOCKER_HOST` remoto),
  ogni voce ricontrollata subito prima di rimuoverla (etichetta esatta della sua sessione,
  sessione non viva, container scelto fermo non ripartito), immagini senza potare i genitori,
  elenco e rimozione in un filo a parte.

## Temi

- Notte, Carta, Fosforo, Ambra; i colori ANSI viaggiano come indici e li risolve il tema, gli
  RGB espliciti restano (`tappa-5-tema-carta.png`, `tappa-5-tema-fosforo.png`).

## Effetto retrò

- I 14 profili di cool-retro-term con i valori dei sorgenti originali, più tre di Regia.
  Conversione dei colori con la stessa formula dell'originale; rasterizzazione, rumore, riga
  luminosa, sfarfallio, sincronismo, tremolio, persistenza, bagliore, sfasamento, luce ambiente.
  Foto: `tappa-5-retro-neon-cyan.png`, `tappa-5-retro-ambra.png`, `tappa-5-retro-apple.png`.
- Costo di costruzione misurato con 10 tessere: 0,3–0,4 ms per fotogramma, sotto la soglia di
  2 ms. Regia mostra il costo nelle impostazioni e avvisa quando alleggerisce l'effetto.
- Non resi: la deformazione del testo e i caratteri d'epoca (GPUI non deforma l'immagine).

## Dettatura

- Sessione Claude vera: senza SoX Regia spiega «brew install sox» e non scrive. Con un `rec`
  finto nel PATH `/voice` è partito e Claude ha risposto «Turned on voice mode (hold)».
- Attenzione: `/voice` è un interruttore di Claude Code che si salva nelle sue impostazioni
  globali (`voiceEnabled`, `voice` in `~/.claude/settings.json`): vale per tutte le sessioni.

### SoX e trascrizione

- Su macOS Claude Code registra con un modulo nativo; SoX (`rec`) e `arecord` sono il ripiego su
  Linux (documentazione ufficiale della dettatura). Regia quindi chiede SoX solo fuori da macOS.
- Dove serve e manca, Regia lo propone («Installa SoX», `tappa-5-sox.png`) e lo installa con
  Homebrew su conferma. Prova vera: richiesta al custode → `brew install sox` → SoX 14.4.2 in
  `/opt/homebrew/bin/rec`.
- La trascrizione è in tempo reale: il testo compare nel prompt mentre si parla (attenuato finché
  non è definitivo). Modo «hold»: si tiene premuto Spazio; modo «tap»: un tocco per iniziare, uno
  per inviare. L'audio va ai server di Anthropic; serve l'accesso con claude.ai.

## Effetto retrò: schermo curvo

- Il bordo curvo segue la distorsione dell'originale ed è solo sul corpo della tessera; il testo,
  che non si deforma, rientra nel rettangolo dentro la curva (`tappa-5-retro-curvo.png`).

## Da controllare a mano

- ⌃⌥D e il menu «Sessione → Dettatura» con un microfono vero (serve SoX).
- ⌘Q con un file modificato nell'editor: «Salva ed esci / Esci senza salvare / Annulla».
- Effetto retrò a finestra in primo piano: fluidità e avviso di costo.

## Tema ed effetto per terminale

- Il pulsante ◐ nel titolo di ogni tessera apre «Questo terminale»: tema e retrò con ‹ ›
  («come gli altri», spento, ogni profilo) e «Come gli altri» per tornare alle scelte generali.
  Esc chiude. La scelta si ricorda per conversazione (uuid), o per cartella.
- Foto: un terminale con Commodore PET, gli altri senza effetto (`tappa-5-aspetto-per-terminale.png`).
- I 14 profili di cool-retro-term portano i loro colori, come nell'originale: il tema scelto conta
  senza retrò o con i tre profili di Regia.

## Prove con tasti e clic veri (istanza di prova con identificativo suo)

- ◐ apre «Questo terminale»; ‹ › cambiano tema e retrò del solo terminale; Esc chiude.
- ⌃⌥D arriva al custode: su una sessione finta risponde «lo stato della sessione non è noto: non scrivo».
- ⌘Q con il file modificato chiede «Salva ed esci / Esci senza salvare / Annulla»; «Salva ed esci»
  salva il file ed esce.
- Trovato e corretto: dopo «Annulla» il fuoco non è più nella finestra e il secondo ⌘Q usciva
  subito, perdendo le modifiche. Ora il ⌘Q globale passa sempre dalla finestra.
- Trovato e corretto: accendendo il retrò su un terminale, la misura dei fotogrammi contava i due
  secondi senza animazione e segnalava una lentezza falsa. Ora la misura riparte.

## Revisioni con altri modelli (prova vera)

Progetto finto `conti.py` con un'iniezione SQL voluta e una divisione per zero, nella finestra di
prova con il custode reale, coordinatore simulato via `segnali.sock`.

- `chiedi_revisione` → la tessera chiede «Mandare il codice a Codex (OpenAI) per una revisione di
  sicurezza? Sì No»; nessun processo parte prima del clic. «Sì» → Codex in sola lettura, rapporto in
  circa 20 s, la tessera mostra «✓ revisione: …» e un clic apre il rapporto nell'editor.
- **Codex (`gpt-6.3-astra`) rifiuta le revisioni di sicurezza**, anche con una richiesta difensiva:
  da qui la regola «sicurezza solo con glm».
- **GLM** (lancio isolato di glm-review con la richiesta di Regia): in 50 s ha trovato l'iniezione SQL
  come critica, più `SELECT *` e la divisione per zero. Il consenso era stato dato prima di un
  riavvio del custode: la revisione è partita senza chiedere di nuovo.
- Tipo «strumenti»: la tessera chiede a parte «Mandare a … i comandi recenti e l'elenco delle
  skill?»; provato «No» (stato rifiutata, niente su disco) e «Sì» con un custode avviato su una casa
  finta con due skill finte (così non è uscito niente di vero): Codex ha letto il riassunto e
  consigliato le skill pertinenti con il perché.
- Revisione di sicurezza automatica dopo il commit: dei comandi ora esce solo l'inizio
  («rtk git log …»), mai gli argomenti; il revisore gira dentro `sandbox-exec` che nega la lettura di
  `.ssh`, `.aws`, `.gnupg`, portachiavi, cookie, `.netrc`, gh, docker, kube. Provato: Codex dentro la
  sandbox esegue `git log` e riceve «Operation not permitted» su `~/.ssh`; GLM rivede normalmente.
- Pannello delle impostazioni: le descrizioni lunghe spingevano i comandi fuori dal bordo (Tema,
  Effetto retrò, Coordinatore); ora il testo va a capo e i comandi restano interi. «−» su
  «Revisioni di sicurezza» porta 24 h a 12 h e lo salva.
- Revisione avversariale di Codex sulle modifiche (un passaggio): corretti, ognuno con test rosso →
  verde, lo stato «non riuscita» illeggibile (campo `motivo` doppio), i numeri che ripartivano da 1
  sovrascrivendo i rapporti, i revisori che sopravvivevano al custode, le conferme in sospeso che
  bloccavano il progetto dopo l'uscita della sessione, il riassunto che perdeva le chiamate recenti
  e le skill. Corretti anche: finestra che dimenticava revisioni aperte o ne nascondeva di nuove dopo
  la riconnessione, HEAD preso all'inizio, rtk cercato senza shell, un solo limite di 30 minuti,
  «vista» solo se il rapporto si apre. Lasciato: la scrittura di `consensi.json` sotto il lucchetto
  (file minuscolo, scritto solo al primo consenso).

![Conferma nella tessera](tappa-5-revisioni.png)

![Revisioni di sicurezza nel pannello](tappa-5-pannello.png)

## Diario, app installata, rilasci e aggiornamento automatico

- **Diario** (`protocollo::diario`): `~/Library/Logs/Regia/finestra.log` e `custode.log`, permessi
  600, rotazione a 10 MB su `.1`. Debug acceso per la fase di prova (`REGIA_DEBUG=0` lo spegne):
  richieste ed eventi del protocollo con tipo e id, mai contenuto; i messaggi a raffica (fotogrammi,
  tasti, misure) restano fuori senza nemmeno serializzarli; degli avvisi al coordinatore solo la
  misura; i panici con posizione.
- **App vera**: `crates/finestra/installa.sh` la mette in `/Applications/Regia.app` (con Regia chiusa;
  la copia nuova si prepara accanto e la vecchia si toglie solo a copia riuscita).
- **Rilasci**: `crates/finestra/rilascia.sh X.Y.Z "note"` aggiorna la versione, prova tutto,
  impacchetta, fa commit, tag e release su GitHub con `Regia-X.Y.Z.zip` e `.sha256`.
- **Aggiornamento automatico**: la finestra guarda l'ultima release all'avvio e ogni 6 ore; «Regia X
  disponibile · Aggiorna» scarica, verifica sha256, identificativo, versione ed eseguibili; «Riavvia
  per passare a X» lancia uno script che aspetta l'uscita, ferma il custode di quell'app (cercato per
  eseguibile esatto), prepara la nuova accanto, scambia, riapre, e se la nuova non si apre entro 15 s
  rimette la vecchia. Se il riavvio chiuderebbe revisioni in corso o il terminale libero, lo dice e
  chiede un secondo clic.
- Revisione avversariale di Codex (un passaggio) sulle prime versioni: corretti, con test rosso →
  verde dove verificabile, la cancellazione dell'app prima della copia, il backup tolto prima del
  riavvio, il testo degli avvisi nel diario, `pgrep -f` troppo largo, aggiornamenti concorrenti,
  versioni accettate fuori formato, il blocco del gestore dei panici, la rotazione fallita, il lavoro
  inutile sui messaggi frequenti, il rilascio fallito a metà. `installa.sh` non chiude più Regia da
  sé (la chiusura da AppleScript salterebbe la domanda sulle modifiche non salvate).
- Prova del percorso intero su un'app vera (bundle di prova con dati propri via `LSEnvironment`,
  release finta in `file://`): la 0.1.1 vede la 0.1.2, lo script aspetta l'uscita della finestra,
  ferma il custode, scambia, riapre con `open` e toglie la vecchia. Con una 0.1.3 la cui finestra
  non parte, dopo 15 s torna la 0.1.2 e si riapre. Test `scambio_vero` (ignorato, con `AGG_*`).
  L'identificativo atteso è quello dell'app in uso, così l'app di prova si aggiorna solo con sé stessa.
- Prova coi clic veri (app di prova, release finta 0.2.1): la guida si apre da menu, ⌘? e pulsante,
  scorre, mostra le tabelle e si chiude con Esc. «Aggiorna» scarica e verifica, «Riavvia» chiude,
  sostituisce e riapre in meno di un secondo. La prova ha trovato un difetto della 0.2.0: lo script
  veniva scritto in una cartella di cache nuova e inesistente («script: No such file or
  directory»); ora sta accanto all'app preparata (test `lo_script_va_accanto_all_app_preparata`).
- Nome definitivo: **Jarvis CCode** nell'app (`Jarvis CCode.app`, identificativo
  `it.deduzzo.jarvis-ccode`); **jarvis-ccode** per repository (`deduzzo/jarvis-ccode`), release
  (`jarvis-ccode-X.zip`) e cartelle di dati, diari e cache. Al primo avvio si spostano le cartelle
  col nome di prima (JCCode o Regia). Il percorso dell'app ha uno spazio: hook tra apici, MCP con
  comando e argomenti separati, Codex con stringhe TOML.
- Difetto trovato all'installazione vera: il test `sigterm_chiude_le_sessioni` avvia il binario del
  custode senza `REGIA_DATI`, e il custode spostava i dati dell'utente nelle cartelle col nome
  nuovo mentre la Regia installata li usava. Ora lo spostamento lo fa solo la finestra, e non
  sposta niente se nella cartella vecchia risponde un custode
  (`con_un_custode_vivo_non_si_sposta_niente`, rosso → verde); il diario dei custodi di prova
  resta nella cartella della prova. Lo stato dell'utente non si è perso.
