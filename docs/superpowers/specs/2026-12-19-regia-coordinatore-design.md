# Regia tappa 4 «Coordinatore» — design

## Perché

Con tante sessioni aperte l'utente perde il filo: chi ha finito, chi aspetta, che cosa fa
ciascuna. Il coordinatore è un assistente che segue le sessioni al posto suo, dà consigli, tiene
compiti e tag, propone i prompt e fa parlare le sessioni fra loro. Non decide mai al posto
dell'utente: permessi, prompt alle sessioni e aperture in scrittura passano da un suo clic.

## Scelte dell'utente (deciso)

- Il coordinatore può essere Claude (Claude Code) o ChatGPT (Codex CLI), con l'abbonamento e
  senza consumo di API. Si sceglie nelle impostazioni; c'è anche «nessuno».
- Usa la voce nativa del programma scelto: `/voice call` per Claude, `/realtime` per Codex.
  L'opzione «Voce all'avvio» la attiva da sola quando il coordinatore parte.
- Proattivo sugli eventi importanti: Regia lo avvisa quando una sessione finisce un lavoro,
  aspetta l'utente, resta bloccata, ha un mockup da vedere o un file salvato dall'editor. Gli
  avvisi sono raggruppati, al più uno ogni 2 minuti e solo quando il coordinatore è libero.
- Tappa unica: coordinatore e sessioni che si parlano insieme.

## Il coordinatore

- È una sessione del custode con il segno `coordinatore`, avviata con `claude` o `codex` nella
  cartella `coordinatore` dei dati di Regia, con il server MCP di Regia in modalità coordinatore
  e istruzioni di sistema sul suo ruolo.
- Sta in basso nella finestra, in una fascia con l'aspetto di un terminale e il suo prompt. Un
  clic gli dà la tastiera. Accanto al prompt ci sono i tag: un clic su un tag filtra il mosaico,
  un altro clic toglie il filtro.
- Fuori dal mosaico, dalla pila e dallo standby. Si riprende con `--resume` (Claude) come le
  altre sessioni; con Codex riparte nuovo.
- Gli avvisi gli arrivano come prompt scritti da Regia, con le regole di sempre: indirizzati per
  id, testo e Invio separati, mai con una richiesta aperta o in stato sconosciuto.
- Non riceve mai il contenuto del terminale libero né quello che l'utente scrive nelle sessioni
  mentre lo scrive.

## Strumenti del coordinatore (MCP)

Arrivano al custode dalla porta dei segnali con il segreto del coordinatore; solo la sessione
coordinatore li può usare.

| Strumento | Effetto |
| --- | --- |
| `elenca_sessioni` | Id, nome, cartella, stato, tag, compito, attività, consiglio, attesa, richieste aperte |
| `leggi_schermo` | Le ultime righe (al più 200) di una sessione; mai di un terminale libero |
| `aggiorna_scheda` | Compito, attività, consiglio e tag di una sessione |
| `proponi_prompt` | Un prompt per una sessione, con il motivo: compare nella tessera e parte solo con «Invia» dell'utente |
| `standby` / `riprendi` | Mette in standby una sessione ferma senza compiti, o la riprende |
| `apri_sessione` | In sola lettura apre da solo; in lettura e scrittura chiede all'utente (Sì/No nella tessera) |

- Il consiglio compare nella tessera come «◆ coordinatore: …»; compito e attività nella card
  «Da fare», sezione «In corso».
- Senza coordinatore la card mostra come compito l'ultimo prompt dell'utente e come attività
  l'ultimo strumento usato (dagli hook).
- Scheda e tag sono salvati nello stato e sopravvivono al riavvio del custode.
- Sola lettura: la sessione parte con `--permission-mode plan` (Claude non modifica file) e il
  titolo della tessera lo dice. In una cartella c'è al più una sessione in lettura e scrittura.

## Sessioni che si parlano

- Una sessione chiama lo strumento `chiedi_a_sessione` (progetto o id, domanda) e aspetta la
  risposta, come per il mockup.
- La prima domanda fra due sessioni apre una discussione da confermare: nella tessera di chi
  chiede e in «Da fare» compaiono chi chiede, a chi e che cosa, con «Consenti» e «Nega». Solo un
  clic dell'utente la apre; il coordinatore non può confermarla.
- Se il progetto richiesto non ha una sessione aperta, la conferma la apre in sola lettura.
- Confermata, la domanda arriva alla sessione interpellata come prompt («Domanda dalla sessione
  X: …; rispondi con `rispondi_a_sessione`»), quando è libera. La risposta torna a chi aspetta.
  Le domande seguenti nella stessa discussione passano senza conferma.
- Una sessione può interpellarne più di una e possono esserci più discussioni insieme. Una
  sessione non può interpellare se stessa né aprire un giro (A aspetta B che aspetta A): la
  seconda domanda è rifiutata con una spiegazione.
- L'utente può interrompere una discussione in ogni momento («Chiudi discussione» nella tessera):
  le chiamate in attesa ricevono «discussione chiusa dall'utente».
- Le sessioni in discussione hanno lo stato «in discussione», si affiancano nel mosaico con chi
  chiede al centro, e un segno animato nella tessera dice chi aspetta chi.

## Regole che restano

- Nessuna sessione e nessun coordinatore può approvare un permesso.
- Il coordinatore non scrive a una sessione: propone, e l'utente invia.
- Il segreto del coordinatore, come quello delle sessioni, sta nell'ambiente del suo processo:
  ferma gli errori e le altre sessioni distratte, non un processo dello stesso utente costruito
  apposta. I suoi poteri sono limitati per questo.

## Approcci considerati

- **Coordinatore come sessione vera nel riquadro (scelto):** voce nativa e abbonamento gratis,
  stesso terminale delle altre sessioni.
- Coordinatore come chiamate API dal custode: consuma API e perde la voce nativa; scartato.
- Coordinatore dentro una delle sessioni di lavoro: mescola i ruoli; scartato.

## Lasciato a chi costruisce

Testo degli avvisi e delle istruzioni, disposizione della fascia, forma dell'animazione,
formato dello stato.
