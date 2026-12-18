# Tappa 0: esiti delle prove

Piano: `docs/superpowers/plans/2026-12-19-regia-tappa-0.md`. Progetto: `docs/2026-12-19-regia-progetto.md`.

Esito possibile: confermato, smentito, non provato.

## 2. Funzione del mosaico

- **Domanda:** una disposizione pesata può tenere ferma la tessera in cui si scrive e restare leggibile con 30 tessere?
- **Come è stata provata:** libreria pura `spike/mosaico` con 7 test automatici (copertura senza sovrapposizioni, peso, tessera ferma, 30 tessere, spazio insufficiente, tessera ferma più grande della finestra, stabilità).
- **Esito:** confermato. Con 30 tessere (3 con richiesta, 9 in produzione, 18 in standby): in 1280 × 700 tutte intere; in 1600 × 800 29 intere e 1 solo titolo; in 800 × 500 13 intere e 17 solo titolo. Il caso 1600 × 800 mostra che la divisione non è ottima: una finestra più grande perde una tessera che una più piccola tiene. Da migliorare nel prodotto, provando più tagli prima di ridurre una tessera a titolo.
- **Conseguenza per il progetto:** dimensione minima di una tessera intera 160 × 72 punti; quando lo spazio non basta, le tessere di peso minore si riducono a una barra del titolo alta 18 punti in una colonna laterale. Limite noto: se la tessera ferma occupa tutta la larghezza, la colonna dei titoli le si sovrappone.

## 3. Terminale usabile a mano

- **Domanda:** 
- **Come è stata provata:** 
- **Esito:** non provato
- **Conseguenza per il progetto:** 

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
