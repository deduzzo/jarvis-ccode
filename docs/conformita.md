# Conformità di Jarvis CCode al progetto

Confronto del prototipo (versione 0.3.0, 19 dicembre 2026) con il progetto in
[2026-12-19-regia-progetto.md](2026-12-19-regia-progetto.md). Il progetto sostituisce la specifica
precedente ([spec-regia.md](spec-regia.md)). Ogni riga rimanda al resoconto in `docs/prove` che ne
contiene la prova.

## Tappe

| Tappa | Condizione di fine | Stato | Prova |
| --- | --- | --- | --- |
| 0. Prove | Ogni prova ha un esito scritto, nessuna smentisce il progetto | Fatta | `tappa-0.md` |
| 1. Mosaico | L'utente lavora un giorno con 10 sessioni senza tornare al terminale di prima | Fatta la parte tecnica con 10 sessioni vere; **manca la giornata d'uso dell'utente** | `tappa-1.md`, `tappa-1b.md`, `tappa-1c.md` |
| 2. Richieste | Un permesso si approva da Regia, una sessione ferma libera memoria, 30 sessioni nei 32 GB | Fatta: 30 sessioni vere in 14 GB, permessi dal vero, standby e ripresa | `tappa-2-misura.md`, `tappa-2.md` |
| 3. Finestre | Due sessioni completano un ciclo di mockup, modifica compresa | Fatta, con due sessioni Claude vere | `tappa-3a.md`, `tappa-3b.md` |
| 4. Coordinatore | Un comando scritto raggiunge la sessione giusta; una discussione a tre si vede nel mosaico | Fatta, con Claude e con Codex | `tappa-4.md` |
| 5. Rifiniture | Temi, effetto retrò, pulizia Docker, voce: ciascuna a sé | Fatte; **la dettatura col microfono vero resta da provare a mano** | `tappa-5.md` |

## Obiettivi e fallimenti

| Punto del progetto | Stato |
| --- | --- |
| Tutte le sessioni insieme, fino a 30 | Provato con 30 sessioni vere |
| La sessione che ha bisogno si ingrandisce da sola | Provato con permessi e domande veri |
| Poca memoria e processore | Custode 3–41 MB; misure in `tappa-0.md` e `tappa-2-misura.md`; il costo dell'effetto retrò è misurato e segnalato |
| Riassunto di ogni sessione | Schede del coordinatore (compito, riassunto, tag) |
| Fallimento: terminale che si sposta mentre scrivi | Tessera ferma, provata nel mosaico (`tappa-1.md`) |
| Fallimento: permesso approvato senza l'utente | Nessuna via da programma: il coordinatore e le sessioni non possono approvare (`tappa-2.md`, `tappa-4.md`) |
| Fallimento: card al posto dei terminali | Ogni tessera è un terminale vero (alacritty_terminal) |
| Vincoli: tutto in Rust, solo macOS, niente GPL, nessun servizio in rete | Rispettati: socket Unix con permessi dell'utente; effetti retrò riscritti da zero |

## Aggiunte richieste durante il lavoro

| Richiesta | Stato | Prova |
| --- | --- | --- |
| Revisioni con altri modelli (Codex, GLM), sicurezza periodica, uso degli strumenti | Fatte, con prove vere | `tappa-5.md`, «Revisioni con altri modelli» |
| Tema ed effetto diversi per ogni terminale | Fatto | `tappa-5.md` |
| Diario di debug | Fatto | `tappa-5.md`, «Diario…» |
| App installata, rilasci su GitHub, aggiornamento automatico | Fatti; aggiornamento provato con clic veri e ritorno alla versione precedente | `tappa-5.md` |
| Nome Jarvis CCode, repository `deduzzo/jarvis-ccode` | Fatto, con spostamento automatico dei dati | `tappa-5.md` |
| Documentazione e guida dentro l'app | Fatte: `guida.md`, `README.md`, menu Aiuto e ⌘? | `tappa-5.md` |

## Provato nell'installazione dell'utente

- Jarvis CCode 0.3.0 in `/Applications`, con s01 e il coordinatore ripresi dopo il passaggio dai dati di Regia.
- Coordinatore Claude: fiducia nella cartella data su indicazione dell'utente; alla richiesta «fai fare una revisione avversariale di s01 a glm» ha chiesto la revisione, l'utente l'ha confermata, GLM l'ha eseguita (s01 è vuoto: nessun problema inventato) e il coordinatore ne ha riportato l'esito nella scheda.

- Aggiornamento automatico vero: la 0.3.0 installata ha mostrato «Jarvis CCode 0.3.1 disponibile · Aggiorna»; con «Aggiorna» e «Riavvia» è passata alla 0.3.1, col custode nuovo e le sessioni riprese.

## Rimandato dal progetto

- Conferma automatica dei ritocchi minori ai mockup: il progetto la rimanda a dopo la prima versione.
- Sessioni e mockup su server remoti; Windows e Linux.

## Aperto: serve l'utente

- La giornata d'uso con 10 sessioni (condizione di fine della tappa 1) e le impressioni su cui correggere.
- La dettatura con un microfono vero.
