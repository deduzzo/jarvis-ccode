# REGIA.md

Un file `REGIA.md` nella cartella di un progetto dice a Regia come si chiama il progetto e di che
cosa tratta. Regia lo usa per la ricerca (la barra in alto e `regia progetti`) e per le richieste
di apertura delle sessioni. È un file a parte: non tocca README, CLAUDE.md né altri file del
progetto, e si può lasciare fuori dal controllo di versione.

## Dove

Nella cartella principale del progetto, che deve stare direttamente dentro una delle cartelle
dei progetti di Regia (impostazioni, voce `cartelle`; predefinita `~/dev`):

```
~/dev/
  magazzino/
    REGIA.md
```

Il **nome** del progetto è sempre il nome della cartella (`magazzino`): è quello che le sessioni
usano con `regia apri-progetto <nome>`.

## Forma

```markdown
# Magazzino
Gestione delle scorte e dei movimenti di magazzino.

parole chiave: scorte, inventario, giacenze, carico, scarico

Tutto il resto del file è testo libero: anche questo si cerca.
```

- **Prima riga `# Titolo`** e la riga (o le righe) subito sotto: diventano la descrizione,
  «Titolo: corpo», al più 200 caratteri.
- **`parole chiave:`** (oppure `keywords:`), separate da virgole: pesano più del testo libero.
- **Il resto**: cercato per ultimo, letto fino a 64 KB.

## Ordine dei risultati

Tutte le parole cercate devono comparire. Prima i progetti che le hanno nel nome, poi nelle
parole chiave, poi nella descrizione, poi nel testo. Al più 30 risultati.

## Senza REGIA.md

Regia usa il README (`README.md`, `README`, `README.txt` e simili): la descrizione è il primo paragrafo che non è un titolo,
e il resto del file si cerca come testo. Un progetto senza nessuno dei due si trova solo per nome.

Le cartelle nascoste (che cominciano con `.`) non sono progetti. Un file cambiato si rilegge al
giro successivo dell'indice (ogni minuto).
