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
- **Come è stata provata:** `spike/regia-spike` ora usa il mosaico pesato, riceve dal sistema il testo già composto, incolla con Cmd+V, copia con Cmd+C, seleziona trascinando e scorre con la rotella. Verificato dalla foto automatica: 30 tessere disposte dal mosaico, font con le icone (`MesloLGS NF`), testo accentato inviato da programma («perché così è più città») disegnato correttamente.
- **Esito:** non provato per la parte a mano. Tasti veri, tasti morti, incolla, selezione, rotella e tessera ferma mentre si scrive aspettano il controllo dell'utente.
- **Conseguenza per il progetto:** nessuna finora. Nota: con un solo terminale attivo e 29 in standby alcune tessere risultano strette e alte (24 colonne); la funzione del mosaico va rifinita sulle proporzioni.

Lista per il controllo a mano, con la finestra in primo piano:

- [ ] `è à ù ò ì é`
- [ ] `@ # [ ] { }` (con Alt)
- [ ] accento grave seguito da `a` (tasto morto)
- [ ] Cmd+V di circa 200 righe dentro `cat`
- [ ] trascinare per selezionare, Cmd+C, incollare altrove
- [ ] rotella sullo storico dopo un `ls -la /usr/bin`
- [ ] freccia su nello storico della shell
- [ ] `vim`, scrivere, uscire con `:q!`
- [ ] `claude` e un prompt scritto a mano
- [ ] mentre scrivi in un terminale, lanciarne un altro con molto output: quello in cui scrivi non cambia dimensione né posto; dopo Invio rientra nel mosaico

## 4. Terminale, vista web ed editor nella stessa finestra

- **Domanda:** 
- **Come è stata provata:** 
- **Esito:** non provato
- **Conseguenza per il progetto:** 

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
