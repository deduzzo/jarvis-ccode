# Regia per istanze Claude Code: specifica

Dec 18, 2026 · @Roberto De Domenico

## Sintesi

La regia è un’app nativa per Mac che riunisce tutte le istanze Claude Code e porta in primo piano quella che aspetta una decisione. Un demone in Rust tiene la mappa delle sessioni, misura le risorse e ripulisce i residui Docker. Un’istanza coordinatrice riceve comandi scritti o vocali e li distribuisce.

I requisiti vengono dalle richieste raccolte finora. Le scelte tecniche sono proposte da confermare, e nessuna parte è ancora stata costruita o misurata.

## Problema e requisiti

Con molte istanze aperte in finestre VS Code e terminali si perde di vista quale aspetta una risposta, quale ha un mockup da mostrare e quale sta ancora lavorando.

| ID | Requisito |
| --- | --- |
| R1 | Un’unica app mostra tutte le istanze, in stile videochiamata |
| R2 | Le istanze che aspettano una decisione passano da sole in primo piano |
| R3 | Una cartella base contiene tutti i progetti, con la mappa tra cartelle e istanze |
| R4 | I mockup si aprono, si dispongono, si confermano e si chiudono in automatico |
| R5 | Un coordinatore conosce il contesto di ogni istanza, scrive a ciascuna e apre nuovi terminali |
| R6 | Il coordinatore si comanda anche a voce |
| R7 | Il terminale incorporato è il più veloce disponibile |
| R8 | I mockup girano in un browser veloce, con il minimo uso di memoria |
| R9 | I residui Docker delle istanze vengono ripuliti man mano |
| R10 | Una card mostra l’uso di processore, memoria e altre risorse |

## Architettura

L’app mostra e raccoglie le decisioni; il demone possiede le sessioni e continua a lavorare anche se l’app si chiude.

*Diagram: Il demone sta al centro: stato, regia e pulizia passano da lì (Architettura: app, demone, istanze, coordinatore e Docker)*

| Componente | Scelta proposta | Motivo |
| --- | --- | --- |
| Interfaccia | Swift e AppKit | Evita il Chromium incorporato di Electron |
| Demone | Rust | Processo residente leggero, separato dall’interfaccia |
| Terminale | Motore di Ghostty (libghostty, in Zig) | È nato per essere incorporato e nel test citato è il più veloce su Mac |
| Mockup | WKWebView | Usa il motore web già presente in macOS |
| Comunicazione | Socket locale, hook e MCP | Nessun servizio esposto in rete |

In un [test su MacBook Pro M3](https://www.devtoolreviews.com/reviews/best-terminal-emulators-2026) Ghostty mostra 100.000 righe in 0,7 secondi, contro 0,8 di Kitty e 0,9 di Alacritty. Alacritty, scritto in Rust, usa meno memoria: 22 MB contro 28. La pagina non indica la data delle misure.

[libghostty-vt 1.0](https://www.systemdesign.academy/explained/libghostty-1-0) ha un’interfaccia stabile e licenza MIT, ma non disegna lo schermo e non avvia la shell. Il rendering richiede la libreria completa di Ghostty, la cui stabilità è da verificare. L’alternativa in Rust è `alacritty_terminal`, con il rendering da scrivere.

## Sessioni e regia

L’ordine sul palco segue regole fisse, senza IA: a parità di precedenza passa prima chi aspetta da più tempo.

| Precedenza | Stato | Segnale | Che cosa appare |
| --- | --- | --- | --- |
| 1 | Permesso o domanda | Hook `PermissionRequest`, `PreToolUse` su `AskUserQuestion`, campo `waitingFor` | Scheda con le risposte e il terminale accanto |
| 2 | Mockup pronto | Chiamata a `mostra_mockup` | Finestra del mockup |
| 3 | Finita o fallita | Hook `Stop`, stati `done` e `failed` | Riepilogo e azioni di chiusura |
| 4 | Al lavoro | Stato `working` o `busy` | Miniatura testuale |
| 5 | Sospesa | Registro del demone | Miniatura con il comando Riprendi |

- Il palco non cambia mentre l’utente scrive: le nuove richieste entrano in coda.
- L’utente può fissare un’istanza sul palco o rimandare una richiesta.
- Ogni istanza è legata a una cartella sotto la cartella base e conserva il proprio ID di sessione per la ripresa.
- Il demone ricostruisce la mappa all’avvio con `claude agents --json --all`, il formato che la [documentazione](https://code.claude.com/docs/en/agent-view) indica per gli script.

## Mockup

È la regia ad aprire, disporre e chiudere i mockup; l’istanza riceve la decisione come risultato dello strumento che ha chiamato.

### Ciclo

1. L’istanza chiama `mostra_mockup` e resta in attesa.
2. La regia apre il mockup sul palco, oppure lo mette in coda se l’utente è occupato.
3. L’utente sceglie una variante, conferma, chiede una modifica o rimanda.
4. La risposta torna all’istanza. In caso di modifica, il mockup rivisto rientra in coda.
5. La finestra si chiude, uno screenshot va nello storico e si apre la richiesta successiva.

### Strumento mostra\_mockup

| Campo | Verso | Contenuto |
| --- | --- | --- |
| `varianti` | Richiesta | Una o più voci con nome e URL |
| `domanda` | Richiesta | Che cosa deve decidere l’utente |
| `rischio_proposto` | Richiesta | `minore` o `normale`; decidono comunque le regole del progetto |
| `esito` | Risposta | `approvato`, `modifica` o `rimandato` |
| `variante` | Risposta | La variante scelta, se ce n’è più di una |
| `commento` | Risposta | Il testo della modifica richiesta |

Claude Code sposta in background le chiamate MCP oltre i due minuti e consegna il risultato alla fine. L’istanza non deve restare ferma ad aspettare l’utente: `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` va a `3000` (fino alla 0.5.23 era `0` e il turno restava bloccato fino alla risposta). Serve anche un segnale di avanzamento periodico: senza, una chiamata scade dopo 30 minuti su stdio e dopo 5 su HTTP ([documentazione MCP](https://code.claude.com/docs/en/mcp.md)).

### Disposizione

| Caso | Disposizione |
| --- | --- |
| Una proposta | Finestra singola |
| Revisione di una schermata | Prima e dopo affiancati |
| Più varianti | Affiancate, con scorrimento sincronizzato |
| Pagina responsive | Telefono, tablet e desktop insieme |

### Conferma automatica

- **Ammessa:** ritocchi minori su una schermata già approvata, con conto alla rovescia annullabile.
- **Esclusa:** primo mockup di una schermata, comandi, cancellazioni, deploy e modifiche al database.
- **Chi decide:** le regole scritte dall’utente per progetto. L’istanza può solo proporre il livello di rischio.

## Coordinatore e voce

Il coordinatore è un’istanza Claude che agisce solo attraverso gli strumenti del demone: capisce la richiesta, la smista e riferisce.

| Strumento | Effetto |
| --- | --- |
| `elenca_sessioni` | Restituisce cartella, stato e attesa di ogni istanza |
| `leggi_riassunto` | Restituisce il riassunto breve di un’istanza |
| `scrivi_a` | Invia un messaggio a un’istanza |
| `apri_sessione` | Avvia un’istanza in una cartella sotto la cartella base |
| `sospendi` e `riprendi` | Libera o ripristina un’istanza inattiva |
| `porta_sul_palco` | Mostra un’istanza o un mockup |
| `proponi_pulizia` | Elenca i residui; la rimozione la esegue il demone |

- **Contesto:** il coordinatore riceve riassunti, non trascrizioni intere, per contenere consumi e contesto.
- **Consenso:** un messaggio tra sessioni [non può approvare un permesso](https://code.claude.com/docs/en/cross-session-messaging.md). Le approvazioni arrivano sempre dall’utente.
- **Voce:** il parlato diventa testo e segue lo stesso percorso dei comandi scritti. I comandi distruttivi chiedono conferma sullo schermo.

## Risorse e pulizia Docker

Il risparmio di memoria viene soprattutto dalle sessioni, non dal terminale. Una [misura di settembre 2026 su Windows 11](https://kejid.github.io/ramsleeper/) attribuisce a ogni sessione da 0,3 a 1,3 GB, in gran parte per i server MCP; sul Mac il dato va misurato.

### Risparmio di memoria

- Sospendere le sessioni inattive e riprenderle con `claude --resume`.
- Condividere via HTTP i server MCP che lo permettono, invece di avviarne una copia per sessione.
- Disegnare solo i terminali visibili e mostrare gli altri come testo.
- Tenere attivi al massimo 3 mockup; gli altri diventano screenshot.
- Spegnere il server di sviluppo di un mockup quando viene approvato.

### Card risorse

La card mostra processore, memoria, disco Docker e mockup attivi. Sotto elenca la memoria per sessione, sommando i processi figli, con i comandi Sospendi e Riprendi. Chiude con i residui Docker e lo spazio recuperabile.

### Pulizia Docker

Ogni sessione marca ciò che crea con l’etichetta `regia.session` e usa un proprio `COMPOSE_PROJECT_NAME`. Il demone agisce solo su queste etichette.

| Residuo | Regola |
| --- | --- |
| Container fermi di sessioni chiuse | Rimozione automatica |
| Reti non usate di sessioni chiuse | Rimozione automatica |
| Immagini orfane etichettate | Rimozione automatica |
| Container attivi | Conferma dell’utente |
| Volumi | Conferma dell’utente, con avviso che i dati si perdono |
| Cache di build | Solo segnalata, perché non è attribuibile a una sessione |
| Risorse senza etichetta e Docker remoti | Mai toccate |

La pulizia parte alla chiusura della sessione e viene ripetuta all’avvio del demone, per recuperare le sessioni terminate in modo anomalo. Un `docker system prune` generico è escluso: [rimuove tutti i container fermi](https://docs.docker.com/engine/manage-resources/pruning/), anche di altri progetti.

## Sicurezza e permessi

Nessuna istanza può approvare sé stessa o un’altra: ogni permesso passa da un’azione dell’utente sull’app.

- Il socket del demone è accessibile solo all’utente del Mac.
- Il demone usa solo il contesto Docker locale, così i server restano fuori dalla pulizia.
- I mockup aprono per impostazione predefinita solo indirizzi locali; gli altri richiedono conferma.
- Un registro conserva decisioni, conferme automatiche e rimozioni, con ora e istanza.

## Fasi

Le prime due fasi usano cmux come interfaccia provvisoria, così la regia si prova prima di scrivere l’app.

| Fase | Contenuto | È finita quando |
| --- | --- | --- |
| 1. Demone | Sessioni, stati, risorse e pulizia Docker in sola simulazione | Cinque istanze reali mostrano lo stato corretto e la simulazione elenca solo risorse etichettate |
| 2. Regia dei mockup | `mostra_mockup`, coda, disposizione e conferma automatica | Due istanze completano il ciclo, modifica compresa, senza aprire finestre a mano |
| 3. App nativa | Palco, terminali con libghostty, mockup con WKWebView e card risorse | L’app sostituisce cmux nell’uso quotidiano |
| 4. Coordinatore e voce | Strumenti del coordinatore, poi comandi vocali in italiano | Un comando a voce raggiunge l’istanza giusta e apre una nuova sessione |

La pulizia reale si attiva solo dopo aver controllato i risultati della simulazione.

## Decisioni aperte

La prima risposta da dare riguarda i server, perché cambia il demone.

- [ ] Le istanze e i mockup girano solo sul Mac o anche sui server? Nel secondo caso servono un demone per macchina e un tunnel per i mockup.
- [ ] Va bene cmux come interfaccia provvisoria nelle prime due fasi?
- [ ] Quale licenza avrà il progetto? Riusare codice di cmux comporta la GPL per l’app distribuita.
- [ ] Quanto dura il conto alla rovescia della conferma automatica? La simulazione usa 8 secondi.
- [ ] Dopo quanta inattività si sospende una sessione?
- [ ] Il riconoscimento vocale deve restare tutto in locale?

### Verifiche tecniche

- [ ] Incorporare la libreria completa di Ghostty e valutare quanto è stabile tra una versione e l’altra.
- [ ] Rispondere a `AskUserQuestion` e ai permessi dagli hook, senza passare dal terminale.
- [ ] Tenere aperta a lungo una chiamata a `mostra_mockup` e ricevere la risposta.
- [ ] Misurare sul Mac la memoria per sessione e quella liberata dalla sospensione.
- [ ] Etichettare anche i container creati con `docker run`, fuori da Compose.
- [ ] Scegliere un riconoscimento vocale e una voce che funzionino bene in italiano.

## Alternative esistenti e fonti

Nessuno degli strumenti esaminati dichiara una regia automatica che porta in primo piano l’istanza più urgente.

| Strumento | Che cosa copre già | Licenza o stato |
| --- | --- | --- |
| [Agent view](https://code.claude.com/docs/en/agent-view) | Elenco delle sessioni in background, con quelle in attesa | Anteprima, inclusa in Claude Code |
| [cmux](https://github.com/manaflow-ai/cmux) | Terminale nativo per Mac, avvisi, browser interno e comandi via socket | GPL-3.0 o successiva |
| [Paseo](https://github.com/getpaseo/paseo) | Demone, app desktop e mobile, [voce che controlla gli agenti](https://paseo.sh/docs/voice.md) | Apache-2.0 |
| [Jam](https://dev.to/gad_shalev/how-i-built-a-multi-agent-ai-orchestrator-with-voice-control-architecture-deep-dive-5eb9) | Griglia di terminali dal vivo e comandi vocali | MIT |
| [Orchestrator](https://github.com/OrchestratorInc/agent-orchestrator) | Agente principale per progetto e bacheca con la colonna delle sessioni in attesa | Apache-2.0 |

Altre pagine consultate: [hook di Claude Code](https://code.claude.com/docs/en/hooks) e [confronto tra i modi di lavorare in parallelo](https://code.claude.com/docs/en/agents).
