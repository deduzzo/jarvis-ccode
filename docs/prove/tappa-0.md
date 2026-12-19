# Tappa 0: esiti delle prove

Piano: `docs/superpowers/plans/2026-12-19-regia-tappa-0.md`. Progetto: `docs/2026-12-19-regia-progetto.md`.

Esito possibile: confermato, smentito, non provato.

## Riassunto

| Prova | Esito | Conseguenza |
|---|---|---|
| 2. Funzione del mosaico | confermato | Tessera intera minima 160 × 72 pt, le altre si riducono a titolo; nel prodotto provare più tagli (caso 1600 × 800) |
| 3. Terminale usabile a mano | confermato, salvo Alt e tasti morti fisici | Alt+ò e tasti morti da provare a mano dall'utente |
| 4. Terminale, vista web ed editor insieme | confermato, salvo i controlli a mano dell'editor (scrittura, Cmd+F, copia e incolla) e del clic su un link esterno | Vista web +9 MB nel processo e +46 MB di processi WebKit, editor +56 MB: l'editor si apre solo quando serve |
| 5. Custode separato | confermato | La finestra si chiude e si riaggancia senza perdere sessioni; custode 3–41 MB; requisiti di robustezza dalla revisione di Codex |
| 6. Permessi nei due modi | confermato | Dialogo nel terminale e pulsante rapido sono attivi insieme fin dall'inizio; anche le domande si rispondono dalla scheda |
| 7. Sessioni vere | confermato fino a 10, 30 non provato | Il peso sono i server MCP (≈ 370 MB a sessione contro 85 MB di `claude`, impronta fisica); 30 sessioni tra ≈ 8 e ≈ 14 GB stimati |

## Modifiche al progetto (approvate e applicate il 2026-12-19)

1. **Permessi, sezione «Come convivono»:** il testo dice che il dialogo compare quando l'hook lascia fare. Nella prova compare subito, mentre l'hook aspetta. Proposta: «Il dialogo nel terminale e il pulsante rapido sono attivi insieme dall'inizio; vale la prima risposta. L'hook aspetta fino a N secondi (più di 8: una persona ci mette di più); quando l'utente risponde nel terminale, Regia chiude la scheda appena la sessione riparte.»
2. **30 sessioni (non provato):** proposta: lasciare la tappa 0 chiusa con la stima e rifare la misura con 30 sessioni all'inizio della tappa 2, quando standby e server MCP condivisi esistono e la misura dice qualcosa sul prodotto; oppure farla ora con il via dell'utente.
3. **Memoria, leva 1:** «Oggi libera circa 775 MB» diventa «impronta di circa 455 MB (85 MB `claude`, ≈ 370 MB di server MCP); il sistema ne recupera circa 270, perché parte delle pagine è condivisa». La frase sulle leve che non si sommano parla di ≈ 85 MB invece di 250. I 775 MB di prima erano RSS sommato, che conta più volte le pagine condivise: la differenza viene soprattutto dal metodo, non da un cambiamento di Claude Code. La regola resta la stessa.

## 2. Funzione del mosaico

- **Domanda:** una disposizione pesata può tenere ferma la tessera in cui si scrive e restare leggibile con 30 tessere?
- **Come è stata provata:** libreria pura `spike/mosaico` con 8 test automatici (copertura senza sovrapposizioni, peso, tessera ferma, 30 tessere, spazio insufficiente, tessera ferma più grande della finestra, stabilità, nessun panico ai bordi).
- **Esito:** confermato. Con 30 tessere (3 con richiesta, 9 in produzione, 18 in standby): in 1280 × 700 tutte intere; in 1600 × 800 29 intere e 1 solo titolo; in 800 × 500 13 intere e 17 solo titolo. Il caso 1600 × 800 mostra che la divisione non è ottima: una finestra più grande perde una tessera che una più piccola tiene. Da migliorare nel prodotto, provando più tagli prima di ridurre una tessera a titolo.
- **Conseguenza per il progetto:** dimensione minima di una tessera intera 160 × 72 punti; quando lo spazio non basta, le tessere di peso minore si riducono a una barra del titolo alta 18 punti in una colonna laterale. Limite noto: se la tessera ferma occupa tutta la larghezza, la colonna dei titoli le si sovrappone.

## 3. Terminale usabile a mano

- **Domanda:** un terminale disegnato con GPUI si usa davvero a mano, con tastiera italiana, incolla, selezione e storico?
- **Come è stata provata:** con l'app vera in finestra, guidata da Claude con mouse e tastiera simulati e verificata guardando lo schermo; l'utente ha provato a mano Claude Code. Cmd+V e Cmd+C sono stati attivati da un canale di prova (`REGIA_COMANDI`) che chiama le stesse funzioni, perché lo strumento di controllo non preme mai quelle combinazioni.
- **Esito:** confermato, salvo Alt e tasti morti fisici.

| Controllo | Esito |
| --- | --- |
| Clic su una tessera: si ingrandisce e riceve la tastiera | ok |
| `è à ù ò ì é` | ok |
| `@ # [ ] { } ~ \|` come testo | ok |
| Alt+ò, Alt+à e tasti morti premuti davvero | da provare a mano: lo strumento li blocca |
| Incolla di 200 righe con un Ctrl+C nascosto | ok: file identico all'originale, Ctrl+C tolto |
| Selezione trascinando e copia | ok: negli appunti esattamente il testo selezionato |
| Rotella sullo storico | ok |
| Freccia su nello storico della shell | ok |
| `vim`: scrittura, Esc, `:q!`, ritorno allo schermo di prima | ok |
| Claude Code con un prompt scritto a mano | ok (provato dall'utente) |
| Tessera ferma mentre si scrive | ok nei test del mosaico; nella prova nulla cambia i pesi, va riprovato con gli stati veri |

- **Conseguenza per il progetto:**
  - Incollando molto testo in un comando che legge riga per riga, l'eco a schermo perde un pezzo, mentre i dati arrivano intatti. È quasi certamente il kernel di macOS che salta l'eco sotto carico. Nel prodotto l'incolla va spezzato in blocchi, come fanno gli altri terminali.
  - Il canale di comandi da file si è rivelato utile per le prove automatiche: nel prodotto lo sostituisce l'interfaccia di comando del custode.
  - Con un solo terminale attivo e gli altri in standby, alcune tessere escono strette e alte: la funzione del mosaico va rifinita sulle proporzioni.

## 4. Terminale, vista web ed editor nella stessa finestra

- **Domanda:** una vista web (WKWebView) e l'editor di `gpui-component` possono stare sopra i terminali nella stessa finestra GPUI, senza rubare la tastiera e a quale costo di memoria?
- **Come è stata provata:** nell'app della prova (non in un `insieme.rs` a parte, vedi registro), Cmd+1 apre l'anteprima web e Cmd+2 l'editor con un file Rust, in un pannello sopra il mosaico; Esc o un clic fuori chiudono. Provato con lo strumento di controllo dell'app e il canale comandi; misure con `footprint`, 12 terminali.

| Controllo | Esito |
|---|---|
| Il pannello copre il terminale, non il contrario | ok (vista web nativa e editor) |
| Testo scritto in un campo della pagina resta nella pagina | ok, il terminale sotto non riceve nulla |
| Esc con il cursore in un campo della pagina chiude | ok (`reserve_action`) |
| Dopo Esc si scrive di nuovo nel terminale | ok |
| Clic fuori dal pannello chiude | ok |
| Navigazione: `https://example.com`, `file:///etc/hosts`, `http://localhost.example.com` | rifiutate, riga su stderr |
| Navigazione: `http://127.0.0.1:8765/` | ammessa, pagina mostrata |
| Archivio dati della vista web | non persistente (`nonPersistentDataStore`) |
| Editor: evidenziazione Rust | ok (tree-sitter) |
| Editor: scrivere, Cmd+F, copia e incolla; clic su un collegamento esterno | da controllare a mano (lo strumento non scrive nell'editor in sottofondo e non clicca collegamenti) |

| Memoria (`phys_footprint`) | MB |
|---|---|
| App con 12 terminali, senza pannelli | 116 |
| Con la vista web aperta | 125 (+9), più 46 nei processi di WebKit (contenuto 27, GPU 14, rete 5) |
| Con anche l'editor aperto | 181 (+56) |

- **Esito:** confermato, con una sorpresa sulla memoria dell'editor.
- **Conseguenza per il progetto:** la vista web costa poco e si può tenere viva. L'editor di `gpui-component` costa circa 56 MB alla prima apertura (grammatica, temi, tree-sitter): va creato solo quando serve e liberato alla chiusura, oppure sostituito da un visualizzatore più leggero per la sola lettura. Il `Root` di `gpui-component` non va usato come radice della finestra: lega Tab alla navigazione tra controlli e lo toglierebbe alla shell.

## 5. Custode separato

- **Domanda:** un processo separato (il custode) può tenere PTY e terminali, così che la finestra si possa chiudere, uccidere e riaprire senza perdere sessioni né processi? Quanto costa in memoria e latenza?
- **Come è stata provata:** `spike/custode` (socket Unix 0600 in cartella 0700, righe JSON: `elenco`, `apri`, `tasti`, `dimensione`, `schermo`; avvisi `cambiato` al più ogni 16 ms, `uscita`) e `spike/regia-spike/src/bin/finestra.rs`, che disegna gli schermi del custode e chiede `schermo` solo per le tessere visibili. Prova del piano: custode, 30 shell, finestra; 5 terminali scrivono una riga ogni 50 ms; `kill -9` della finestra; riavvio.

| Controllo | Esito |
|---|---|
| Dopo `kill -9` della finestra il custode continua | ok: le sessioni 1 e 5 hanno continuato a scrivere (riga 1382 e 91 a finestra morta) |
| Riavvio: stesse sessioni | ok: 30 sessioni, stessi id e stessi pid |
| Processi figli mai terminati | ok: 30 su 30 vivi |
| Contenuto | ok: la finestra riagganciata mostra la numerazione continua fino all'ultima riga scritta |
| Richieste sbagliate | rispondono con `{"ev":"errore",…}`, il custode non cade |
| Socket già in uso | il secondo custode rifiuta di partire |

| Misura | Valore |
|---|---|
| Custode con 30 terminali (`phys_footprint`) | 41 MB |
| Finestra agganciata, 30 tessere | 85 MB |
| Totale dei due processi | 126 MB. Misura di controllo con lo stesso metodo (`footprint`) e 30 shell in entrambi: custode 46 MB + finestra 78 MB = 124 MB, processo unico attuale 143 MB |
| Shell di prova (30 alberi `login` + `zsh`, RSS) | 590 MB: il costo vero sono i processi figli, non Regia |
| Eco interna (tasto al PTY → risveglio del terminale, `cat`, 100 tasti) | mediana 0,08 ms, 90° percentile 0,12 ms |
| Tasto dalla finestra → schermo ricevuto, senza il disegno (`cat`, 100 tasti, 30 shell ferme) | mediana 12,7 ms, 90° percentile 22,2 ms |
| Messaggio `schermo` di una tessera 24×13 | circa 1,1 KB |

- **Esito:** confermato.
- **Conseguenza per il progetto:** la separazione regge e costa una memoria paragonabile a quella del processo unico (124 contro 143 MB): la finestra di prova non ha impostazioni, selezione né pannelli, quindi la differenza non va attribuita alla separazione. La scomposizione che segue è un ragionamento sul codice, non una misura: la latenza di 12,7 ms verrebbe quasi tutta dall'attesa del fotogramma di 16 ms nel custode e dalla richiesta dello schermo dopo l'avviso. Il processo unico aspetta anche lui un fotogramma fisso di 16 ms dopo l'eco prima di disegnare; il confronto viene dal codice, non da una misura a parte. Per il prodotto: il primo cambiamento dopo un periodo di quiete si manda subito (poi al più uno ogni 16 ms) e insieme all'avviso viaggiano le righe cambiate, invece dell'avviso seguito dalla richiesta dello schermo intero. Lo stato intero resta per l'aggancio iniziale; durante il lavoro conviene mandare le differenze per riga: una tessera grande (140×75) pesa 15–20 KB a fotogramma.
- **Revisione di Codex del custode (un passaggio), requisiti per il prodotto:** una coda di scrittura limitata per ogni finestra, con disconnessione di chi resta indietro; nessuna scrittura bloccante sul thread dell'interfaccia; una sola richiesta di schermo pendente per sessione; sessioni uscite archiviate e liberate; `aperto` e uscita mandati a tutte le finestre e riconciliati per id; mutex globale mai tenuto mentre si legge un terminale; un limite ai byte in coda verso un PTY che non legge; supervisione del thread di ogni sessione. Due punti vengono da `alacritty_terminal` 0.26: un errore di `TIOCSWINSZ` chiude l'intero processo (`die!`) e un `chdir` fallito viene ignorato. Nel prodotto vanno coperti prima di metterci 30 sessioni. Già corretti nella prova: un cliente lento non blocca più gli altri (timeout di scrittura impostato prima della registrazione), l'output finale viene letto prima di dichiarare l'uscita, la misura dell'eco non va in panico senza campioni.

## 6. Permessi nei due modi

- **Domanda:** una richiesta di permesso si può risolvere sia dal pulsante rapido (hook) sia dal dialogo normale nel terminale, senza che una risposta finisca alla richiesta sbagliata?
- **Come è stata provata:** `spike/hookprova/hook.sh` (hook `PermissionRequest`) registra ogni richiesta con un proprio id e aspetta al più 8 s il file `risposte/<id>` scritto da `rispondi.sh`; il consenso vale solo per `touch prova-N.txt`. Sessioni Claude Code 2.1.353 vere (modello Haiku), aperte e guidate attraverso il custode della sezione 5: testo e Invio separati da 400 ms, sempre alla sessione indicata per id.

| Prova | Esito |
|---|---|
| 1. `allow` rapido | ok: file creato, «Allowed by PermissionRequest hook», nessun dialogo da chiudere |
| 2. `deny` rapido | ok: file non creato, Claude riceve il messaggio e non riprova |
| 3. Nessuna risposta | ok: il dialogo nel terminale risponde a «1» + Invio scritti a mano, file creato |
| 4. Risposta dopo la scadenza | ok: `rispondi.sh` la rifiuta («scaduta»), nessun effetto, nessun file |
| 5. Due sessioni insieme | ok: `allow` alla sessione 1 e `deny` alla sessione 2, ognuna ha avuto la sua |
| 6. Sessione uccisa (`kill -9`) durante l'attesa | ok: nessun `hook.sh` dopo 15 s, nessuna attesa rimasta; anche i server MCP della sessione sono spariti |
| 7. Sessione in modalità automatica | l'hook non viene chiamato: il classificatore ha consentito da solo il comando innocuo |
| `AskUserQuestion` con hook `PreToolUse` e `updatedInput.answers` | ok: la risposta «Blu» data dal pulsante è arrivata alla sessione («hai scelto Blu») |

Scoperte:
- **Il dialogo compare subito**, già dopo 1 s, mentre l'hook sta ancora aspettando: le due strade sono attive insieme fin dall'inizio, non una dopo l'altra. Se l'utente risponde nel terminale, l'hook resta in attesa fino alla scadenza e la sua risposta non serve più: Regia deve chiudere la scheda «Da fare» appena vede che la sessione è andata avanti.
- **La regola di sicurezza ha tenuto:** al primo tentativo Haiku ha aggiunto `&& rtk ls -l prova-1.txt` al comando; non corrispondeva al comando innocuo esatto, l'hook non ha consentito ed è comparso il dialogo, chiuso con Esc senza approvare.
- In modalità automatica il pulsante rapido serve solo quando il classificatore chiede davvero.
- Un errore nella prova a secco dell'hook: in zsh `EPOCHSECONDS` richiede `zmodload zsh/datetime`; senza, l'attesa non scadeva mai e una risposta tardiva sarebbe stata applicata. Corretto prima delle prove vere.

- **Esito:** confermato.
- **Conseguenza per il progetto:** le due strade convivono. Il pulsante rapido risponde finché l'hook aspetta (8 s sono pochi per una persona: nel prodotto l'attesa va allungata, il dialogo nel terminale resta comunque disponibile da subito). Ogni richiesta ha il suo id e una risposta tardiva o doppia non può essere applicata a un'altra. Anche le domande (`AskUserQuestion`) si possono rispondere dalla scheda.

## 7. Sessioni vere

- **Domanda:** quanto costano davvero le sessioni Claude Code dentro custode e finestra, e quante ne regge il Mac da 32 GB?
- **Come è stata provata:** custode e finestra della sezione 5; sessioni `claude --model haiku` (2.1.353) vere in `spike/hookprova`; misure con `spike/misura.sh` (impronta fisica da `footprint` per custode, finestra e processo `claude`; RSS per i discendenti) dopo 60 s di riposo.

| Livello | Custode | Finestra | `claude` (media) | Server MCP e figli (media) | Memoria libera | Swap |
|---|---|---|---|---|---|---|
| 1 sessione | 3 MB | 45 MB | 87 MB | 5 processi, 529 MB (RSS) | 70% | 0 |
| 10 sessioni | 14 MB | 45 MB | 87 MB | 50 processi, 515 MB (RSS) | 68% | 0 |

- **Il costo vero sono i server MCP**, non Claude né Regia. La tabella somma l'RSS dei figli, che conta più volte le pagine condivise; misurati di nuovo con `footprint` su 3 sessioni: `claude` 83–86 MB, i 5 server MCP insieme 368–372 MB (RSS 529–531 MB). Chiudendo una sessione la memoria usata dal sistema (attiva + fissa + compressa) è scesa di 273 MB: è quanto si libera davvero, meno dell'impronta perché una parte è condivisa con le altre sessioni. Con `--strict-mcp-config` la sessione non ha figli e pesa 83 MB.
- **Cinque sessioni al lavoro insieme** (stesso prompt, 10 aperte): finestra a 22–27 fotogrammi al secondo, costruzione media 0,17–0,26 ms per fotogramma, CPU della finestra 11,8% in media e 19,4% al massimo su 20 s. Il custode resta sotto l'1%.
- **Riposo e ripresa:** chiudere 5 sessioni con `/exit` libera anche i loro server MCP (da 10 a 5 sessioni: da 50 a 26 processi figli; il processo in più rispetto ai 25 attesi non è stato spiegato). Avvio fino al prompt: nuova 1,3 s, `--continue` 1,9 s, `--strict-mcp-config` 1,8 s. Ripresa per id, come servirà al prodotto: una sessione con una parola di controllo chiusa con `/exit` e riaperta con `claude --resume <id>` mostra la stessa conversazione, parola compresa, in 1,3 s.
- **Pulizia:** chiudere il custode chiude tutte le sessioni; nessun `claude` rimasto nella cartella di prova.
- **30 sessioni non provate:** il piano chiede il via esplicito dell'utente prima di occupare circa 23 GB e lanciare 30 copie dei server MCP, e il via non c'è. Dalle misure: tra 30 × 273 MB ≈ 8 GB (memoria che il sistema recupera) e 30 × 455 MB ≈ 14 GB (impronta) con i server MCP attuali, 30 × 83 MB ≈ 2,5 GB senza.

- **Esito:** confermato fino a 10; 30 non provato (stima sopra).
- **Conseguenza per il progetto:** Regia costa poco (custode + finestra ≈ 60 MB con 10 sessioni). Per arrivare a 30 la leva è condividere o spegnere i server MCP delle sessioni in riposo, non ottimizzare Regia. Mettere a riposo una sessione (uscita + `--resume <id>`) libera circa 270 MB e costa circa 1,3 s alla ripresa.
