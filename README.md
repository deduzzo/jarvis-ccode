<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode

**Italiano** · [English](README.en.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Jarvis CCode è un'app per Mac che riunisce tutte le sessioni di **Claude Code** in una sola finestra: un mosaico di terminali veri che porta in primo piano la sessione che aspetta una tua decisione.

<p align="center"><img src="docs/immagini/mosaico.gif" width="860" alt="Il mosaico di Jarvis CCode con nove sessioni: si apre un file nell'editor, una sessione mostra un mockup da approvare, un link chiede conferma prima del browser, un comando apre un terminale libero, una sessione chiede un permesso e viene in primo piano"></p>

- **Mosaico di terminali veri**: ci scrivi direttamente; la tessera in cui scrivi resta ferma.
- **Permessi e domande in primo piano**, con i pulsanti delle risposte. Nessuna sessione approva da sola: decidi sempre tu.
- **Sessioni sempre vive**: le tiene un processo separato, il custode, anche se chiudi la finestra. Le sessioni ferme escono dal mosaico e, dopo un po', vanno in standby per liberare memoria; riprendono dalla stessa conversazione.
- **Coordinatore** (Claude o ChatGPT/Codex): segue le sessioni, consiglia, scrive loro e propone di aprire progetti, anche a voce.
- **Revisioni con altri modelli**: avversariali con Codex o GLM, di sicurezza periodiche con GLM, e sull'uso di strumenti e skill. I revisori lavorano in una sandbox senza accesso alle credenziali.
- **Editor, immagini, mockup e terminale libero** sopra il mosaico, con ⌘+clic da un terminale.
- **Dettatura** con trascrizione in tempo reale, temi, effetto retrò per terminale, pulizia Docker e misura delle risorse.
- **Aggiornamento automatico** dalle release di GitHub, con verifica sha256 e ritorno alla versione precedente se la nuova non parte.

La guida completa è in [docs/guida.md](docs/guida.md) e dentro l'app, dal menu **Aiuto → Guida di Jarvis CCode** (⌘?).

## Installazione

1. Scarica `jarvis-ccode-X.Y.Z.dmg` dall'[ultima release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Aprilo e trascina Jarvis CCode sulla cartella Applicazioni, poi aprila da lì.

Serve macOS 13 o successivo, con [Claude Code](https://code.claude.com) installato. Codex, GLM, Docker e SoX sono facoltativi.

Le versioni nuove arrivano da sole: nella barra in alto compare «Jarvis CCode X disponibile · Aggiorna». La versione installata è sempre nella barra: un clic apre le novità ([CHANGELOG.md](CHANGELOG.md)).

## Dal codice sorgente

Serve Rust (edizione 2024).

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
