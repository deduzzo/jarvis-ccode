# Regia, tappa 2 «Richieste» — design

## Perché

Con molte sessioni aperte, chi lavora perde tempo a cercare la sessione che lo aspetta e a
tenerne vive di inutili. La tappa 2 porta in un solo posto quello che aspetta l'utente
(permessi, domande di Claude, aperture di progetti), mostra quanta memoria si usa e la libera
davvero dalle sessioni ferme.

**È finita quando** (dal documento di progetto): un permesso si approva da Regia, una sessione
ferma libera davvero memoria e 30 sessioni stanno nei 32 GB. Il terzo punto è già verificato
(`docs/prove/tappa-2-misura.md`: 13,6 GB per 30 sessioni, metà memoria libera).

## Obiettivi

1. **Permessi dalla tessera.** Una richiesta di permesso compare nella barra del titolo della sua
   tessera con «Consenti» e «Nega», e nell'elenco «Da fare». Il dialogo di Claude nel terminale
   resta attivo insieme: vale la prima risposta.
2. **Domande di Claude dalla tessera.** `AskUserQuestion` mostra le opzioni nella tessera; la
   scelta torna a Claude come risposta.
3. **Da fare.** Nella barra in alto «Da fare (N)» elenca le richieste aperte di tutte le sessioni
   (permessi, domande di Claude, domande di apertura progetto), dalla più vecchia; un clic porta
   la sessione in primo piano.
4. **Striscia delle risorse.** Memoria delle sessioni di Regia, memoria libera del Mac, sessioni nel
   mosaico, nella pila e in standby, memoria liberata dallo standby (misurata, non stimata), e le
   sessioni `claude` aperte fuori da Regia con la loro memoria, e quanta memoria va ai server MCP.
5. **Standby e ripresa.** Una sessione nella pila da 2 ore (decisione dell'utente; modificabile)
   viene chiusa davvero e resta nella pila come «in standby». Si riprende con
   `claude --resume <uuid>`, stesso id, quando l'utente la sceglie o quando una sessione chiede quel
   progetto.

## Non obiettivi

- Server MCP condivisi (seconda leva di memoria): esclusi dall'utente dopo la verifica. I suoi
  server pesanti tengono uno stato per sessione (Firebase lavora sul progetto della cartella,
  Playwright pilota un browser); l'unico condivisibile (DaVinci Resolve) pesa 35 MB. La striscia
  delle risorse mostra però quanto pesano i server MCP. Lo standby libera ≈ 360 MB a sessione
  (misura).
- Regole automatiche sui permessi («consenti sempre X»): mai in questa tappa.
- Il coordinatore che risponde a qualcosa: non può, per costruzione.

## Regole di sicurezza (vincolanti)

- **Nessuna sessione e nessun coordinatore può approvare un permesso**: la risposta arriva solo
  dalla porta comandi, che rifiuta i processi discendenti dalle sessioni. La porta dei segnali,
  usata dagli hook, può solo aprire una richiesta, mai risponderle.
- Ogni richiesta ha un id del custode, accetta una sola risposta, scade (60 s, proposta mia: più
  degli 8 s della tappa 0, perché una persona ci mette di più) e si annulla quando la sessione
  esce o riparte. Una risposta tardiva o ripetuta è rifiutata e non ha effetto.
- Nessun pulsante preselezionato, nessuna richiesta sposta la tastiera; Invio nel terminale resta
  del terminale.
- Il testo che arriva dalla sessione (comando, percorso, domanda, opzioni) si mostra ripulito dai
  caratteri di controllo e accorciato; non finisce mai in un terminale.
- Senza risposta dalla finestra entro la scadenza, l'hook non stampa nulla: decide il dialogo nel
  terminale, come senza Regia.
- Uno standby non tocca i container Docker della sessione.
- Una sessione con una richiesta aperta, una domanda di apertura, sottoagenti o appesi non va in
  pila né in standby; una in stato «sconosciuto» nemmeno.

## Come funziona

- **Hook.** `PermissionRequest` e `PreToolUse` con matcher `AskUserQuestion` chiamano un nuovo
  `regia attendi` (timeout dell'hook 70 s) invece di `regia segnale`; gli altri eventi restano
  osservati come oggi. `regia attendi` manda l'evento al custode, aspetta la risposta fino a 60 s e
  stampa la decisione nel formato degli hook (`allow`/`deny`; per le domande `updatedInput` con le
  risposte, provato nella tappa 0). Se il custode non risponde, non stampa nulla.
- **Custode.** Tiene le richieste aperte per sessione; le manda alla finestra (`Richiesta` aperta e
  chiusa, rimandate alle finestre che si iscrivono dopo); accetta `RispondiPermesso` e
  `RispondiDomanda` solo dalla porta comandi.
- **Standby.** Il custode misura l'impronta, chiude la sessione (SIGHUP al gruppo, già corretto),
  ricorda id, cartella e uuid, e annuncia `Standby { id, liberati_mb }`; la memoria liberata è la
  differenza misurata della memoria usata dal Mac prima e dopo. La ripresa riapre con `--resume`.
  Dopo un riavvio del custode, le sessioni in standby restano in standby.
- **Fuori da Regia.** Processi `claude` dell'utente che non discendono dal custode: contati con la
  loro impronta, senza tessera.

## Lasciato a chi costruisce

Forma dei messaggi, disposizione grafica della striscia e dell'elenco «Da fare» (in linea con la
barra di ricerca), ordine dei pulsanti.

## Prove

- Test automatici per richieste (una sola risposta, scadenza, uscita della sessione, porta
  sbagliata), standby e ripresa (stesso id, `--resume`, riavvio del custode), risorse.
- Dal vero: «Nega» dalla tessera con una sessione in modalità permessi predefinita (lo fa Claude
  Code, non Regia: negare non concede nulla); **«Consenti» lo prova l'utente**, perché approvare un
  permesso è un'azione sua. Standby di sessioni vere con la memoria liberata misurata. Domanda di
  Claude con risposta dalla tessera.
