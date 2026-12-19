# Progetti, apertura su richiesta e pila delle sessioni ferme

## Perché

Con molte sessioni lunghe servono tre cose:
- trovare subito un progetto, aperto o no;
- lasciare che un agente che ha bisogno di un altro progetto lo faccia aprire senza fermarsi;
- togliere dal mosaico le sessioni che non fanno niente da tempo, senza chiuderle.

## Decisioni dell'utente

- Lo standard per descrivere un progetto è un file **`REGIA.md`** nella sua cartella, separato
  dal README, così non tocca ciò che esiste.
- Apertura su richiesta: **se serve davvero, il coordinatore apre da solo; se ha dubbi, chiede
  all'utente**.
- Le sessioni ferme da tempo e senza compiti vanno in una **pila in cui si può cercare**.
- In alto c'è una **barra di ricerca** su tutti i progetti della cartella, per nome e per testo.

## Scelte mie (correggibili)

- La cartella dei progetti predefinita è `~/dev`. Nelle impostazioni si possono indicare più
  cartelle. Un progetto è una sottocartella diretta, non nascosta.
- Il coordinatore apre da solo quando valgono tutte queste condizioni:
  - il nome indica un solo progetto;
  - il progetto non è già aperto;
  - l'agente ha dato un motivo;
  - le sessioni aperte sono meno di 12;
  - quella sessione ha fatto meno di 3 aperture automatiche nell'ultima ora.

  Altrimenti chiede all'utente con un pulsante nella barra della sessione che ha fatto la
  richiesta. Se il progetto è già aperto, risponde con il numero della sessione.
- Una sessione va nella pila quando:
  - aspetta un prompt;
  - non ha sottoagenti né appesi;
  - non è attiva né ferma nella finestra;
  - non ha attività (eventi degli hook o schermo che cambia) da 30 minuti.

  Il processo resta vivo. Torna nel mosaico da sola alla prima attività, oppure scegliendola
  dalla ricerca o dalla pila.

## Formato di `REGIA.md`

```markdown
# Nome del progetto
Una o due righe: che cosa fa.

parole chiave: fatture, yii2, deploy
```

La ricerca legge, in quest'ordine:
- il nome della cartella;
- il titolo, la descrizione e le parole chiave di `REGIA.md`;
- se `REGIA.md` manca, il primo paragrafo del README;
- il testo di `REGIA.md` e del README, fino a 64 KB.

Tutte le parole cercate devono comparire. Contano prima il nome, poi le parole chiave, poi la
descrizione, poi il resto del testo.

## Come si fa

- **Custode, indice.** Un filo rilegge le cartelle ogni 60 secondi e rilegge un progetto solo
  se i suoi file sono cambiati. Le richieste sono:
  - `Cerca{testo}`, che risponde con `Trovati{progetti}`: al più 30 progetti, ognuno con nome,
    cartella, descrizione e l'eventuale sessione aperta;
  - `Cartelle{radici}`, che manda la finestra.
- **Dalle sessioni.** Il comando `regia` aggiunge due sottocomandi:
  - `regia progetti [testo]`;
  - `regia apri-progetto <nome> --motivo "…"`.

  Passano dalla porta dei segnali, con l'id e il segreto della sessione. Indicano i progetti
  per nome e mai per percorso. Ogni sessione parte con `--append-system-prompt`, poche righe
  che le spiegano questi comandi.
- **Il dubbio.** Il caso dubbio produce `Evento::Domanda{id, progetto, motivo}`. Il motivo resta
  solo nell'interfaccia, ripulito dai caratteri di controllo e lungo al più 200 caratteri. La
  risposta dell'utente arriva come `Rispondi{domanda, si}`.
- **La pila.** Il custode tiene l'ultima attività di ogni sessione e manda
  `Evento::Pila{id, in_pila}`. La richiesta `Riprendi{id}` riporta una sessione nel mosaico.
- **La finestra.**
  - In alto c'è la barra di ricerca (Cmd+K). I risultati sono le sessioni aperte, quelle nella
    pila e i progetti chiusi. Invio attiva una sessione, la riprende dalla pila o apre il
    progetto. Esc chiude la ricerca.
  - Accanto alla barra un'etichetta «Pila (N)» apre l'elenco della pila.
  - Il pulsante della domanda compare nella barra del titolo della sessione che ha fatto la
    richiesta.

## Che cosa non si fa

- Niente ricerca nel codice dei progetti: solo `REGIA.md` e README.
- Niente chiusura automatica delle sessioni nella pila.
- Una sessione non può aprire percorsi arbitrari né comandare il custode in altro modo.
