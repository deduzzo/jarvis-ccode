# Regia tappa 5 «Rifiniture» — design

## Perché

Le prime quattro tappe hanno dato a Regia tutto ciò che serve per lavorare. Questa tappa la rende
comoda da tenere aperta tutto il giorno: niente container dimenticati, colori scelti
dall'utente, un effetto retrò per chi lo vuole e la dettatura nelle sessioni. Il progetto
(`docs/2026-12-19-regia-progetto.md`) dice «ciascuna a sé»: ogni parte si consegna da sola.

## Scelte dell'utente (deciso, 20 dicembre 2026)

- Ordine: pulizia Docker, temi, effetto retrò, voce.
- Voce: dettatura nelle sessioni, attivando `/voice` di Claude Code nella sessione attiva. La
  voce del coordinatore c'è già (tappa 4).

## 1. Pulizia Docker

Dal progetto (deciso): Regia tocca solo ciò che porta le sue etichette e solo il Docker locale;
nella prima versione elenca e rimuove solo con conferma.

- Ogni sessione ha `COMPOSE_PROJECT_NAME=regia-<id>` dalla tappa 1. Compose mette l'etichetta
  `com.docker.compose.project` su container, reti, volumi e immagini che costruisce: è questa
  l'etichetta che Regia guarda.
- Residuo: una risorsa di un progetto `regia-<id>` la cui sessione non è aperta e non è in
  standby. Le sessioni in standby non si toccano.
- Il custode li elenca su richiesta (`docker ps -a`, `network ls`, `volume ls`, `images`, con il
  filtro dell'etichetta) e la cache di build solo come numero (`docker system df`).
- La finestra li mostra in un pannello «Pulizia Docker», aperto dall'icona di Docker nella
  striscia delle risorse. Ogni voce ha la sua casella; i volumi hanno l'avviso «i dati si
  perdono»; i container attivi lo dicono. «Rimuovi» chiede una conferma con il conto.
- Prima di rimuovere, il custode ricontrolla ogni voce: etichetta ancora `regia-<id>` e sessione
  ancora chiusa. Una voce cambiata nel frattempo si salta e lo si dice.
- Risorse senza etichetta: mai elencate, mai toccate. Docker assente o spento: il pannello lo dice.

## 2. Temi

Dal progetto (deciso): temi di colore personalizzabili, sul modello di Oh My Zsh.

- Un tema dà i colori dell'interfaccia (tavolo, tessere, bordi, testo, accento, colore caldo) e
  del terminale (16 colori ANSI, testo, fondo, cursore, selezione).
- Regia ne ha quattro suoi: «Notte» (quello di oggi, predefinito), «Carta» (chiaro), «Fosforo»
  (verde su nero), «Ambra». Altri si aggiungono come file TOML nella cartella `temi` dei dati;
  uno sbagliato non si carica e lo si dice, senza fermare l'app.
- Si sceglie nelle impostazioni («Tema») e vale per tutte le finestre.
- I 16 colori ANSI viaggiano dal custode come indici e la finestra li risolve con il tema; i
  colori a 256 e quelli RGB restano come sono.

## 3. Effetto retrò

Dal progetto (deciso): opzionale, sul modello di cool-retro-term, codice riscritto da zero
(nessun codice GPL). Scanline, bagliore, rumore, sfarfallio, riga luminosa, sfasamento dei
colori, vignetta; su tutte le tessere o solo su quella attiva; spento sulle tessere in standby e
più lento su quelle piccole.

- GPUI non permette shader propri: l'effetto si compone con ciò che offre. Scanline, rumore e
  vignetta sono immagini generate da Regia e posate sopra il testo; la riga luminosa è una fascia
  che scorre; lo sfarfallio è l'opacità; il bagliore e lo sfasamento dei colori sono copie del
  testo spostate e trasparenti.
- Si sceglie nelle impostazioni: spento (predefinito), solo la tessera attiva, tutte. Profili:
  i 14 di cool-retro-term con i loro valori (letti dai sorgenti originali, confermato dall'utente)
  più tre di Regia sui colori del tema («Leggero», «Monitor», «Vecchio terminale»); predefinito
  «Neon Cyan», quello dell'utente. Le grandezze seguono l'originale: conversione dei colori con
  tinta, saturazione, contrasto, bagliore e luminosità; rumore e riga luminosa riscalati dal
  bagliore; 20 aggiornamenti al secondo. Curvatura e caratteri d'epoca restano fuori (GPUI non
  deforma l'immagine).
- L'effetto pesa sulle prestazioni e va segnalato (richiesta dell'utente): Regia misura costo di
  costruzione e fotogrammi ottenuti, lo mostra nelle impostazioni e avvisa quando alleggerisce.
- Con «Riduci il movimento» restano solo le parti ferme (scanline, vignetta). Va misurato il
  costo per fotogramma con 10 sessioni: se supera i 2 ms le copie del testo si tolgono dalle
  tessere non attive.

## 4. Voce: dettatura

- ⌃⌥D (anche dal menu «Sessione») scrive `/voice` nella sessione attiva, con le regole di sempre:
  solo se aspetta un prompt, senza richieste aperte, senza testo non inviato. Altrimenti lo dice.
- Claude Code ha bisogno di SoX per la dettatura: se `rec` non c'è nel PATH, Regia lo dice con
  il comando per installarlo (`brew install sox`) invece di mandare `/voice`.
- La sessione mostra il suo stato di dettatura nel terminale, come oggi.

## 5. Uscita con l'editor modificato

Rimasto dalla tappa 3b: ⌘Q con un file modificato nell'editor chiede «Salva / Non salvare /
Annulla» come ⌘W.

## Approcci considerati

- **Effetti composti con gli elementi di GPUI (scelto):** nessuna dipendenza nuova, funziona
  con la GPUI di oggi; meno fedele di uno shader.
- Shader proprio dentro una copia di GPUI: fedele, ma significa mantenere una GPUI modificata;
  scartato.
- Effetto dipinto dal custode sui fotogrammi: il custode non disegna; scartato.

## Lasciato a chi costruisce

Colori esatti dei temi, valori dei profili retrò, disposizione del pannello Docker.
