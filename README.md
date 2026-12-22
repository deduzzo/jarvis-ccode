<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode (Jarvis Coordinated Code)

**Italiano** · [English](README.en.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

**Jarvis CCode** è una regia per agenti di programmazione (**Claude Code**, **Codex** e **Goose**): tiene aperte decine di sessioni in una sola finestra, come un mosaico di terminali veri, e le affida a un **coordinatore**. Il coordinatore è a sua volta un agente, Claude Code o Codex a tua scelta: le segue tutte, capisce chi è ferma e perché, e le rimette in moto. A te restano solo le decisioni che contano.

Scritta interamente in **Rust** (GPUI per la finestra, alacritty_terminal per i terminali): leggera, veloce, senza Electron. Ogni sessione può essere Claude Code, Codex o Goose, con il tuo abbonamento, un modello sul Mac o un server aziendale: per il coordinatore sono tutte uguali, con gli stessi avvisi e la stessa messaggistica tra istanze.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Dodici sessioni di Claude Code nel mosaico di Jarvis CCode: lavorano, aspettano un prompt, aprono l'anteprima nel browser e un mockup; il coordinatore apre sessioni nuove, propone prompt e manda nella pila quelle ferme; una sessione chiede un permesso"></p>

### Il coordinatore

- **Claude Code o Codex**, da cambiare con un clic (⇄) nella sua barra. Usa il tuo abbonamento, senza chiavi API, e parte con la voce nativa del programma scelto.
- **Segue tutte le sessioni**: per ognuna tiene una scheda con il compito, l'attività, un consiglio e i tag, mostrata nella tessera.
- **È avvisato da solo** quando una sessione fa una domanda, si ferma con un errore o finisce un turno con problemi. Le fini turno tranquille arrivano raccolte in un riepilogo, così non lo interrompono di continuo.
- **Rimette in moto le sessioni ferme**: propone il prompt giusto nella sessione, che parte con il tuo «Invia».
- **Apre e chiude**: apre una sessione su un altro progetto quando serve (se ha dubbi chiede a te), manda nella pila e in standby le sessioni ferme e le riprende dalla stessa conversazione.
- **Fa rivedere il lavoro** da altri modelli: revisioni avversariali con Codex o GLM sui passaggi delicati, revisioni di sicurezza periodiche, controllo dell'uso di strumenti e skill. I revisori lavorano in una sandbox senza accesso alle credenziali.
- **Non approva mai un permesso**: per scelta di sicurezza nessuna sessione e nessun coordinatore può farlo. Decidi sempre tu.

### Agenti, modelli locali e server aziendali

Ogni sessione parte con il programma e il modello che scegli in **Jarvis CCode → Nuova sessione con…** (⇧⌘N). La ★ sceglie quello di ⌘N.

- **Claude Code** con il tuo account Anthropic.
- **Codex** con il tuo account ChatGPT: stessi hook di Claude Code, quindi stessi avvisi, permessi decisi da te nella tessera, domande tra sessioni e ripresa della conversazione dopo lo standby.
- **Goose** (Block, open source, in Rust): con il fornitore della sua configurazione o con il tuo abbonamento Claude. È la scelta per i modelli che Claude Code e Codex non usano: Ollama, server compatibili con OpenAI o Anthropic. Le azioni rischiose te le fa confermare nel suo terminale.
- **IA locale sul Mac** con [Unsloth Studio](https://unsloth.ai): il pannello elenca i modelli scaricati, i caricati per primi. Jarvis CCode carica il modello ottimizzato (cache KV a 8 bit, uno slot per sessione, visione spenta, prompt di sistema ridotto: nelle prove il primo prompt passa da 36.620 a 18.592 token e i turni successivi rileggono solo il nuovo) e configura Claude Code per quella sola sessione, senza toccare la configurazione globale.
- **IA aziendale su un server**: dai al coordinatore indirizzo, modello ed eventuale chiave, e lui salva il profilo (per Claude Code o per Goose) insieme a un file di impostazioni usabile anche fuori. Le chiavi restano in file leggibili solo da te.

Con un modello locale o aziendale **il codice lo scrive la sessione e il coordinatore lo verifica**: propone la sessione con un primo compito piccolo e verificabile, parte solo con il tuo sì, riceve subito ogni fine turno, controlla il lavoro e dà la direttiva successiva.

### Il mosaico

- **Terminali veri**, fino a 30 sessioni insieme: ci scrivi direttamente, e la tessera in cui scrivi resta ferma.
- **Chi ha bisogno di te viene avanti**: permessi e domande si sollevano con i pulsanti delle risposte; ogni tessera mostra lo stato (lavora, aspetta un prompt, chiede un permesso), i sottoagenti attivi e quelli appesi.
- **Sessioni sempre vive**: le tiene un processo separato, il custode, anche se chiudi la finestra. Quelle ferme escono dal mosaico, vanno nella pila e dopo un po' in standby per liberare memoria.
- **Progetti a portata di mano**: ⌘K cerca tra progetti e sessioni; ogni progetto può descriversi in un file `REGIA.md`, e una sessione può chiedere di aprire un altro progetto quando il lavoro lo richiede.
- **Scrittura nel progetto**. Su Mac e Linux, nelle cartelle dei progetti che hai scelto, Claude Code, Codex e Goose possono modificare solo il proprio progetto. Il coordinatore affida le modifiche alle sessioni. Con il lucchetto aperto tutti hanno accesso ai tuoi file e alle credenziali, anche per Git, SSH e Docker. Fuori dalle cartelle dei progetti valgono i permessi del tuo account, salvo le protezioni di Jarvis CCode. Su Windows e su Linux senza bubblewrap, la finestra ti avvisa che manca la protezione. [Dettagli e limiti](docs/guida.md#dove-possono-scrivere-claude-code-codex-e-goose).
- **Caratteri che si adattano** al numero di tessere e alla finestra, con un fattore regolabile.

### Sopra il mosaico

Con ⌘+clic su ciò che compare in un terminale:

- **file** → editor con numeri di riga, ricerca e salvataggio;
- **immagine** → anteprima in grande;
- **link** → pagina dentro Jarvis CCode, con un clic semplice (su Linux e Windows: browser, su richiesta);
- **comando** → terminale libero con il comando già scritto, che parte solo con il tuo Invio;
- **mockup** → una sessione ti mostra le varianti di una pagina, tu approvi, chiedi una modifica o rimandi, e la risposta torna alla sessione.

### Il resto

- **Risorse sotto controllo**: processore e memoria del Mac e di ogni sessione, processi e sottoagenti dimenticati (prima chiede alla sessione, poi verifica), pulizia delle risorse Docker lasciate indietro.
- **Dettatura** con trascrizione in tempo reale, **temi** anche per singolo terminale, **effetto retrò** fedele a cool-retro-term.
- **Aggiornamento automatico** da GitHub, con verifica sha256 e ritorno alla versione precedente se la nuova non parte. App firmata e notarizzata da Apple.
- **Diario** di tutto ciò che fa, senza mai registrare testo, tasti o segreti.

La guida completa è in [docs/guida.md](docs/guida.md) e dentro l'app, dal menu **Aiuto → Guida di Jarvis CCode** (⌘?).

## Installazione

1. Scarica `jarvis-ccode-X.Y.Z.dmg` dall'[ultima release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Aprilo e trascina Jarvis CCode sulla cartella Applicazioni, poi aprila da lì.

Serve macOS 13 o successivo, con [Claude Code](https://code.claude.com) installato. Codex, GLM, Docker e SoX sono facoltativi.

Le versioni nuove arrivano da sole: nella barra in alto compare «Jarvis CCode X disponibile · Aggiorna». La versione installata è sempre nella barra: un clic apre le novità ([CHANGELOG.md](CHANGELOG.md)).

## Dal codice sorgente

Serve Rust 1.100 o successivo (edizione 2024): `rustup update stable`. Con un Rust più vecchio la compilazione si ferma subito. Sul Mac serve anche Xcode con il Metal Toolchain, che compila gli shader della finestra: `xcodebuild -downloadComponent MetalToolchain`.

```sh
cargo test --workspace              # tutti i test
./crates/finestra/impacchetta.sh    # crea target/Jarvis CCode.app
./crates/finestra/installa.sh       # la installa in /Applications (a Jarvis CCode chiusa)
```

### Pubblicare una versione

```sh
./crates/finestra/rilascia.sh 0.2.0
```

Le novità si scrivono man mano in [CHANGELOG.md](CHANGELOG.md), sotto `## [Unreleased]`, nello stesso commit del codice. Lo script le trasforma nella versione nuova con data e ora, le usa come note della release, aggiorna la versione, prova tutto, impacchetta, crea commit e tag e pubblica la release su GitHub con `jarvis-ccode-0.2.0.dmg` (da scaricare) e `jarvis-ccode-0.2.0.zip` con `.sha256` (i file che l'aggiornamento automatico cerca). Con un certificato Developer ID nel portachiavi l'app e l'immagine vengono firmate per la distribuzione. Serve `gh` autenticato. Se qualcosa fallisce prima del commit, non viene pubblicato niente.

Per pubblicare da un altro Mac servono il certificato Developer ID, il profilo e le credenziali di notarizzazione. `./crates/finestra/porta-firma.sh esporta`, sul Mac che pubblica già, mette certificato e profilo in `~/firma-jarvis-ccode`; `porta-firma.sh importa <cartella>` li installa sull'altro e chiede le credenziali ad Apple. La cartella contiene la chiave privata: passala con AirDrop e poi cancellala.

## Struttura

| Cartella | Contenuto |
| --- | --- |
| `crates/finestra` | L'app: finestra, mosaico, sovrapposte, impostazioni, aggiornamenti (GPUI) |
| `crates/custode` | Il custode: sessioni e terminali (alacritty_terminal), hook, coordinatore, revisioni, pulizia Docker; il comando `regia` usato dalle sessioni |
| `crates/protocollo` | Messaggi tra finestra e custode (JSON su socket Unix), diario |
| `crates/mosaico` | La disposizione delle tessere |
| `docs` | Guida, specifica, decisioni e resoconti delle prove |

## Diario e segnalazioni

Jarvis CCode scrive un diario in `~/Library/Logs/jarvis-ccode/`: tipo e numero dei messaggi, mai il testo, i tasti o i segreti. Allegalo quando segnali un problema.

## Licenza

MIT: vedi [LICENSE](LICENSE).
