# Regia, tappa 3a «Mockup» — design

## Perché

Quando una sessione prepara un'interfaccia, oggi l'utente deve aprire il browser, trovare
l'indirizzo giusto e poi tornare a scrivere nel terminale che cosa cambiare. Con il mockup la
sessione mostra le varianti dentro Regia e aspetta: l'utente le guarda (telefono, tablet,
desktop), approva, chiede una modifica con un commento o rimanda, e la risposta torna alla
sessione come esito dello strumento.

**È finita quando** (dal documento di progetto): due sessioni completano un ciclo di mockup,
modifica compresa.

## Deciso nel documento di progetto

- Strumento `mostra_mockup`, offerto da Regia come server MCP. Richiesta: `varianti` (nome e
  URL, una o più), `domanda`. Risposta: `esito` (`approvato`, `modifica`, `rimandato`),
  `variante`, `commento`.
- Superato dopo la 0.5.23 (ora `3000`, la chiamata va in sottofondo). In origine la sessione
  aspettava davvero: `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS=0` e un segnale di
  avanzamento periodico dal server.
- Solo indirizzi locali; ogni vista web ha un archivio dati temporaneo e separato e nessun canale
  verso Regia oltre al necessario.
- Ogni richiesta ha identificativo e stato. Una sessione con un mockup in attesa non va in pila né
  in standby. Se la chiamata si interrompe, Regia lo mostra e non consegna risposte a una
  richiesta che non esiste più.
- Al più 3 viste web vive insieme.
- Chiudere il mockup senza rispondere lascia la sessione segnalata «mockup da vedere»; un clic
  sulla tessera segnalata (o sulla voce in «Da fare») lo riapre.
- Finestra sovrapposta al mosaico, agganciata alla sessione; Esc o un clic fuori la chiude.

## Approcci

- **Server MCP come comando di Regia (scelto).** Il custode avvia ogni sessione con
  `--mcp-config` che punta a `regia mcp`, lo stesso binario degli hook. `regia mcp` parla MCP su
  stdio e inoltra la chiamata alla porta dei segnali, col segreto della sessione, come
  `regia attendi`. Nessun processo in più da tenere vivo, stessa difesa delle richieste.
- Server MCP unico nel custode (HTTP locale): un servizio in rete in più e un'autenticazione da
  inventare. Scartato.
- Niente MCP, solo un comando `regia mockup` da shell: la sessione non aspetterebbe la risposta
  come esito di uno strumento, e i comandi Bash hanno un tempo massimo. Scartato.

## Scelte mie (correggibili)

- **Indirizzi ammessi:** `http://localhost`, `http://127.0.0.1` e `http://[::1]` con qualsiasi
  porta, e `file://` solo dentro la cartella della sessione. Il resto è rifiutato al momento
  della richiesta (errore spiegato alla sessione) e anche durante la navigazione, con conferma
  dell'utente per aprirlo fuori, nel browser.
- **Una vista web per volta:** il pannello mostra una variante alla volta, con le schede delle
  varianti in alto; si apre un solo mockup per volta. Così le viste vive sono al più una (il
  tetto di 3 è rispettato da sé).
- **Misure:** telefono 390, tablet 820, desktop: tutta la larghezza del pannello.
- **Risposta:** «Approva» (la variante in vista), «Chiedi modifica» con un campo di testo,
  «Rimanda». Il commento si scrive nel pannello e non passa mai da un terminale.
- **Attesa:** nessuna scadenza; il mockup resta aperto finché l'utente risponde o la sessione
  esce. Avanzamento ogni 20 s.
- **Ripristino:** le richieste di mockup vivono nel custode; se il custode si riavvia, le sessioni
  ripartono e le chiamate in corso sono comunque finite.

## Sicurezza

- Le risposte ai mockup arrivano solo dalla porta comandi (la finestra), come per i permessi.
- Domanda, nomi delle varianti e commento ripuliti dai caratteri di controllo; l'URL si controlla
  nel custode e di nuovo nella vista web.
- La vista web non ha canali verso Regia: niente script iniettati, niente messaggi dalla pagina.

## Prove

- Test automatici: indirizzi ammessi e no, una sola risposta, chiamata interrotta (nessuna
  consegna), mockup in attesa fuori da pila e standby, `regia mcp` che parla MCP (inizializza,
  elenca lo strumento, chiama, riceve la risposta, avanzamento).
- Dal vero: due sessioni Claude, ciascuna mostra un mockup locale; una riceve «Chiedi modifica»,
  cambia la pagina e lo rimostra; poi «Approva».
