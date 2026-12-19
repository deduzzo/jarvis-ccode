# Tappa 0: esiti delle prove

Piano: `docs/superpowers/plans/2026-12-19-regia-tappa-0.md`. Progetto: `docs/2026-12-19-regia-progetto.md`.

Esito possibile: confermato, smentito, non provato.

## 2. Funzione del mosaico

- **Domanda:** una disposizione pesata può tenere ferma la tessera in cui si scrive e restare leggibile con 30 tessere?
- **Come è stata provata:** libreria pura `spike/mosaico` con 7 test automatici (copertura senza sovrapposizioni, peso, tessera ferma, 30 tessere, spazio insufficiente, tessera ferma più grande della finestra, stabilità).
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

- **Domanda:** 
- **Come è stata provata:** 
- **Esito:** non provato
- **Conseguenza per il progetto:** 

## 6. Permessi nei due modi

- **Domanda:** 
- **Come è stata provata:** 
- **Esito:** non provato
- **Conseguenza per il progetto:** 

## 7. Sessioni Claude vere, finestra in primo piano

- **Domanda:** 
- **Come è stata provata:** 
- **Esito:** non provato
- **Conseguenza per il progetto:** 
