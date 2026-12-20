# Modello di decisione davanti al coordinatore: prova su casi reali

Data: 20 dicembre 2026. Mac M4, 32 GB.

## Che cosa si è provato

Oggi il custode avvisa il coordinatore alla fine di **ogni** turno di ogni sessione, a ogni errore
e a ogni richiesta, raggruppando al più un messaggio ogni 2 minuti. L'idea era mettere davanti un
modello di decisione locale che lasci passare solo i turni con un problema.

- Modello: Perplexity Decider Flash v1.3 (pesi aperti), servito in locale da decider-mlx
  (non ufficiale, Apache 2.0), modo `isolated`.
- Casi: 121 fini turno vere, prese dai transcript di Claude Code sul Mac (34 file, 10 progetti).
  I doppioni di un transcript biforcato sono stati tolti. Tutto è rimasto sul Mac.
- Verità: ogni caso è stato etichettato a mano, guardando anche che cosa ha fatto l'utente subito
  dopo (correzione, interruzione, «non vedo nulla»…). Sono risultati 19 problemi veri:
  - interruzioni;
  - errori dell'API;
  - un hook che bloccava il commit;
  - credenziali nel repo o da cambiare;
  - un push non riuscito;
  - un clic non arrivato;
  - processi bloccati;
  - un crash inatteso;
  - un turno con 62 errori;
  - due casi visibili solo all'utente.

  Gli altri 102 sono avanzamenti, domande all'utente e attese normali.

## Risultati

| Filtro | Avvisi | Problemi presi | Falsi allarmi |
|---|---|---|---|
| Oggi: avviso a ogni fine turno | 121 | 19/19 | 102 |
| Regola: errori, API, interruzione | 49 | 12/19 | 37 |
| Regola: ≥3 errori, API, interruzione | 22 | 10/19 | 12 |
| Modello, soglia 0.3 | 49 | 15/19 | 34 |
| Modello, soglia 0.5 | 34 | 12/19 | 22 |
| Regola con parole di rischio (*) | 63 | 17/19 | 46 |

(*) Le parole sono state scelte guardando questi stessi casi: il risultato è ottimista.

Note sui problemi:
- Nessun filtro può prendere i 2 problemi che si vedevano solo sullo schermo dell'utente.
- Il modello capisce il senso, quindi prende credenziali esposte e hook che bloccano anche senza
  errori degli strumenti. Sbaglia invece frasi italiane sottili come «il push non è passato» o «il
  clic non è arrivato».
- I falsi allarmi più forti sono i permessi rifiutati in una prova voluta, i passi che l'utente
  deve fare con le credenziali e le diagnosi di crash già in corso.

Costi misurati:
- Memoria: 6,0 GB.
- Tempo per decisione: mediana 1,5 s, peggiore 2,0 s.
- Preparazione a **ogni** avvio del server: 111 s.
- Serve un ambiente Python con MLX fuori dall'app.

## Conclusione

A parità di avvisi (49), il modello prende 15 problemi su 19, contro i 12 della regola semplice.
Rispetto a oggi taglia circa il 60 % degli avvisi e perde 4 problemi, 2 dei quali invisibili a
chiunque. Il guadagno sulla regola semplice c'è, ma è piccolo: 3 problemi su 121 turni. Il costo è
alto: 6 GB fissi, due minuti di preparazione a ogni avvio e un motore non ufficiale da mantenere.

Indicazione: per ora non integrarlo. Conviene prima una regola gratuita nel custode, cioè errori,
API, interruzioni e qualche parola di rischio, e lasciare il giudizio fine al coordinatore, che è
già un modello grande. Il modello di decisione si potrà riprovare con questa stessa prova:
- quando ci sarà un motore ufficiale per Mac che non ripete la preparazione;
- oppure se i falsi allarmi del coordinatore diventeranno un costo vero.
