# Regia — revisioni con altri modelli, chieste dal coordinatore

## Perché

L'utente vuole che il coordinatore, seguendo i lavori, possa chiedere una revisione avversariale
a un altro modello (Codex, GLM) sui passaggi delicati, e soprattutto revisioni periodiche di
sicurezza. Il revisore controlla anche l'uso corretto degli strumenti (per esempio rtk) e
consiglia skill utili ai lavori.

## Scelte

- **Strumento MCP `chiedi_revisione`** del coordinatore: sessione, revisore (`codex` o `glm`),
  tipo (`avversariale`, `sicurezza`, `strumenti`), punto su cui concentrarsi, motivo.
- **Il codice esce dal Mac**: la prima revisione di un progetto con un revisore la conferma
  l'utente nella tessera («Mandare il codice di X a Codex (OpenAI)?»). Il consenso si ricorda per
  progetto e revisore; le successive partono da sole. Un «No» non lancia niente.
- **Solo lettura**: Codex con `exec --sandbox read-only --ephemeral`; GLM con il suo script, che
  usa una sessione isolata e strumenti di sola lettura. Il revisore non modifica file.
- **Modello**: per Codex il migliore (`gpt-6.3-astra`, ragionamento alto); per GLM quello
  predefinito dello script.
- **Rapporto**: in `dati/revisioni/N.md`. La tessera mostra lo stato (da confermare, in corso,
  pronta, fallita); un clic su «pronta» apre il rapporto nell'editor. Il coordinatore riceve un
  avviso e legge il rapporto con `leggi_revisione`, poi propone correzioni alla sessione
  (proposta: invia sempre l'utente).
- **Strumenti e skill**: per il tipo `strumenti` Regia prepara un riassunto delle ultime chiamate
  di strumenti della sessione (dalla conversazione di Claude Code), se rtk è installato, e
  l'elenco delle skill disponibili; il revisore giudica l'uso e consiglia skill.
- **Periodiche di sicurezza**: ogni N ore (impostazione, predefinito 24, 0 = spente) Regia
  ricorda al coordinatore i progetti aperti con commit nuovi dall'ultima revisione di sicurezza;
  il coordinatore la chiede.
- Una revisione alla volta per progetto; al più 30 minuti, poi si ferma.

## Approcci considerati

- **Revisione chiesta dal coordinatore, eseguita dal custode (scelto)**: il coordinatore decide
  quando serve, il custode controlla consenso, sola lettura e tempi.
- Il coordinatore lancia da sé `codex` dal suo terminale: niente consenso né controllo, e il
  coordinatore non ha permessi di scrittura nei progetti. Scartato.
- Revisioni automatiche senza coordinatore: senza giudizio su quando servono, costano e
  disturbano. Restano solo i promemoria periodici.

## Decisioni prese provando dal vivo

- **Codex non fa revisioni di sicurezza.** Con `gpt-6.3-astra` ha rifiutato due volte, anche con
  la richiesta difensiva («non posso svolgere una ricerca mirata di vulnerabilità»). Il custode
  respinge subito `codex` + `sicurezza` e dice di usare `glm`, senza disturbare l'utente. GLM,
  sullo stesso progetto di prova, ha trovato l'iniezione SQL come critica.
- **GLM senza il passo «solo diff».** `glm-companion.sh` rivede soltanto un diff (con un solo
  commit risponde «nothing to review»). Regia ne carica le funzioni senza `main` e usa il suo
  lancio isolato in sola lettura (`run_reviewer`) con la propria richiesta. Se lo script cambia
  forma, Regia si ferma con «versione non riconosciuta». Si usa `eval` perché il bash 3.2 di
  macOS non regge `source <(…)`.
- **Consenso a parte per «strumenti».** Quel tipo non manda il codice ma i comandi recenti della
  sessione e l'elenco delle skill, che dicono altro sull'utente. La tessera lo dice («Mandare a
  GLM i comandi recenti e l'elenco delle skill?») e il consenso si chiede separatamente.
- **Segreti oscurati nei comandi** (`oscura`): valori di variabili come `TOKEN=`, l'argomento di
  `--password`, `Bearer` e simili, stringhe lunghe che sembrano chiavi.
- **Il rapporto è un dato, non un'istruzione:** `leggi_revisione` lo consegna con una nota che lo
  ricorda al coordinatore.
