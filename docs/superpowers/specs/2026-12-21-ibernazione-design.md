# Ibernazione delle sessioni alla chiusura

## Perché
Chiudendo la finestra il custode resta acceso e le sessioni continuano a consumare memoria e token. Al riavvio del custode (aggiornamento, riavvio del Mac) le conversazioni ripartono con `--resume`, ma un turno interrotto a metà si perde senza che l'utente lo sappia.

## Cosa (approvato dall'utente)
1. **⌘Q / Esci** chiede: «Iberna» (consigliato) o «Lascia lavorare in background», con la casella «Ricorda la scelta» (modificabile poi in Impostazioni). Se nessuna sessione è aperta non chiede nulla.
2. **Iberna**:
   - le sessioni che aspettano un prompt si chiudono subito;
   - quelle al lavoro hanno fino a 60 secondi per finire il turno (la finestra mostra quante ne restano e un pulsante «Iberna subito»); allo scadere vengono interrotte e segnate «interrotta durante il turno»;
   - si salvano schede, domande, bozze non inviate, disposizione e coordinatore; poi il custode si spegne e la finestra si chiude.
3. **Spegnimento o riavvio del Mac** (il custode riceve SIGTERM / la sessione utente termina): stessa procedura, con il tempo concesso dal sistema; ciò che non finisce in tempo viene segnato «interrotta durante il turno».
4. **Alla riapertura** tornano tutte le sessioni, ciascuna con la sua conversazione (come oggi). Nelle sessioni interrotte durante il turno compare un avviso con il pulsante **«Continua»**, che manda il prompt «Sei stato interrotto dall'ibernazione: riprendi da dove eri.» Il prompt parte solo con il clic dell'utente, mai da solo. L'avviso si chiude anche con «Ignora» o se l'utente scrive un altro prompt.
5. «Lascia lavorare in background» mantiene il comportamento attuale.

## Vincoli
- Le regole esistenti sulla scrittura nelle sessioni valgono: il prompt di «Continua» parte per id, testo e Invio separati da 400 ms, e mai con una richiesta aperta o uno stato sconosciuto.
- Nessuna sessione o coordinatore approva permessi: le richieste di permesso aperte non si ripristinano come approvate.
- Stato in `stato.json` con campi nuovi compatibili con le versioni precedenti.
- Prove senza dati dell'utente; voce in CHANGELOG `### Novità`; guida aggiornata.

## Lasciato a chi costruisce
Come il custode decide che un turno è finito (stato «aspetta un prompt» già noto), il formato del segno «interrotta», la grafica del dialogo e dell'avviso.
