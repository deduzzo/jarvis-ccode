# Regia, tappa 3b «Finestre» — design

## Perché

Dal terminale di una sessione si vedono percorsi di file, immagini e comandi. Oggi per guardarli
bisogna uscire da Regia. Con la 3b un gesto sul testo del terminale apre, sopra il mosaico e
agganciata alla sessione, la finestra giusta: l'editor per un file, l'anteprima per
un'immagine, un terminale libero per un comando. Esc o un clic fuori la chiudono, come il
mockup.

**È finita quando:** dal terminale di una sessione vera si apre un file nell'editor, lo si
modifica e lo si salva; si apre l'anteprima di un'immagine; si apre un terminale libero con un
comando già scritto, che parte solo con l'Invio dell'utente.

## Deciso nel documento di progetto

| Finestra | Si apre quando | Contenuto |
| --- | --- | --- |
| Editor | Clic su un percorso di file nel terminale | Numeri di riga, copia e incolla, ricerca, salvataggio |
| Immagine | Clic su un percorso di immagine | Anteprima |
| Terminale libero | Clic su un comando nel terminale | Shell senza Claude, nella cartella del progetto, con il comando già scritto: parte quando l'utente preme Invio |

- Nel terminale libero le password le scrive l'utente: Regia non le registra, non le salva e non
  le passa al coordinatore.
- Dopo un salvataggio dall'editor, il coordinatore propone di avvisare la sessione.
- Editor con `gpui-component` (prova della tappa 0: circa 56 MB, quindi creato solo al primo uso).

## Scelte mie (correggibili)

- **Il gesto è ⌘+clic** sul testo del terminale. Un clic semplice resta quello di oggi (attiva la
  tessera, seleziona): nessun clic per sbaglio apre finestre.
  - Parola sotto il clic che è un file esistente (relativo alla cartella della sessione o
    assoluto, anche con `:riga` in coda): immagine (png, jpg, jpeg, gif, webp, svg) → anteprima;
    altro file di testo → editor (alla riga indicata).
  - Altrimenti la riga sotto il clic, ripulita dai segni del prompt (`$ `, `❯ `, `Bash(`…`)`),
    diventa il comando del terminale libero.
- **Solo file dentro la cartella della sessione** (come i mockup): un percorso fuori non si apre.
  Editor solo per file di testo fino a 2 MB.
- **Editor:** salvataggio con ⌘S; un file cambiato sul disco nel frattempo non si sovrascrive in
  silenzio (si chiede). Chiudere con modifiche non salvate chiede conferma.
- **Avviso alla sessione dopo il salvataggio:** spetta al coordinatore, che arriva con la
  tappa 4. Qui il pannello lo ricorda («salvato: la sessione non lo sa ancora»), senza scrivere
  nella sessione.
- **Terminale libero:** una shell di login dell'utente (`$SHELL`) avviata dal custode nella cartella
  del progetto, fuori dalla pila e dallo standby, mai salvata nello stato né ripresa al riavvio.
  Il comando è messo nella riga di zsh (`print -z`), senza Invio. Chiudere la finestra lo
  nasconde; ⌘W nella finestra lo chiude davvero. Il contenuto non va su disco.
- **Una finestra sovrapposta per volta** (mockup compreso).

## Prove

- Test automatici: riconoscimento del percorso o del comando dal testo sotto il clic; percorsi
  fuori dalla cartella rifiutati; terminale libero con il comando scritto e non eseguito (il
  custode lo avvia e il programma non vede l'Invio); salvataggio che non sovrascrive un file
  cambiato.
- Dal vero, con una sessione Claude: ⌘+clic su un file che ha appena scritto, modifica e
  salvataggio; ⌘+clic su un'immagine; ⌘+clic su un comando, Invio, uscita.
