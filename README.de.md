<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode

[Italiano](README.md) · [English](README.en.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch**

Jarvis CCode ist eine Mac-App, die alle deine **Claude Code**-Sitzungen in einem Fenster zusammenführt: ein Mosaik echter Terminals, das die Sitzung nach vorn holt, die auf deine Entscheidung wartet.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Zwölf Claude-Code-Sitzungen im Mosaik von Jarvis CCode: Sie arbeiten, warten auf einen Prompt, öffnen eine Browser-Vorschau und ein Mockup; der Koordinator öffnet neue Sitzungen, schlägt Prompts vor und legt ruhende auf den Stapel; eine Sitzung bittet um eine Erlaubnis"></p>

- **Ein Mosaik echter Terminals**: Du tippst direkt hinein; die Kachel, in der du tippst, bleibt stehen.
- **Berechtigungen und Fragen im Vordergrund**, mit Schaltflächen für die Antworten. Keine Sitzung genehmigt etwas selbst: Du entscheidest immer.
- **Sitzungen bleiben am Leben**: Ein eigener Prozess, der Wächter, hält sie, auch wenn du das Fenster schließt. Ruhende Sitzungen verlassen das Mosaik und gehen nach einer Weile in den Standby, um Speicher freizugeben; sie machen in derselben Unterhaltung weiter.
- **Koordinator** (Claude oder ChatGPT/Codex): verfolgt die Sitzungen, berät, schreibt ihnen und schlägt vor, Projekte zu öffnen, auch per Sprache.
- **Reviews durch andere Modelle**: adversarial mit Codex oder GLM, regelmäßige Sicherheitsreviews mit GLM und zur Nutzung von Werkzeugen und Skills. Die Reviewer laufen in einer Sandbox ohne Zugriff auf Zugangsdaten.
- **Editor, Bilder, Mockups und freies Terminal** über dem Mosaik, mit ⌘+Klick aus einem Terminal.
- **Diktat** mit Live-Transkription, Themes, Retro-Effekt pro Terminal, Docker-Aufräumen und Ressourcenanzeige.
- **Automatische Updates** aus den GitHub-Releases, mit sha256-Prüfung und Rückkehr zur vorherigen Version, falls die neue nicht startet.

Die Oberfläche und die vollständige Anleitung ([docs/guida.md](docs/guida.md), auch in der App unter **Aiuto → Guida di Jarvis CCode**, ⌘?) sind auf Italienisch.

## Installation

1. Lade `jarvis-ccode-X.Y.Z.dmg` aus dem [neuesten Release](https://github.com/deduzzo/jarvis-ccode/releases/latest) herunter.
2. Öffne es, zieh Jarvis CCode auf den Ordner Programme und öffne die App von dort.

Benötigt macOS 13 oder neuer mit installiertem [Claude Code](https://code.claude.com). Codex, GLM, Docker und SoX sind optional.

Neue Versionen kommen von selbst: In der oberen Leiste erscheint „Jarvis CCode X disponibile · Aggiorna“. Die installierte Version steht immer in der Leiste: Ein Klick öffnet die Neuerungen ([CHANGELOG.md](CHANGELOG.md)).

## Aus dem Quellcode

Benötigt Rust (Edition 2024).

```sh
cargo test --workspace              # alle Tests
./crates/finestra/impacchetta.sh    # erstellt target/Jarvis CCode.app
./crates/finestra/installa.sh       # installiert sie in /Applications (bei geschlossenem Jarvis CCode)
```

### Eine Version veröffentlichen

```sh
./crates/finestra/rilascia.sh 0.2.0
```

Neuerungen werden laufend in [CHANGELOG.md](CHANGELOG.md) unter `## [Unreleased]` eingetragen, im selben Commit wie der Code. Das Skript macht daraus die neue Version mit Datum und Uhrzeit, nutzt sie als Release-Notes, erhöht die Version, führt alle Tests aus, paketiert, erstellt Commit und Tag und veröffentlicht das GitHub-Release mit `jarvis-ccode-0.2.0.dmg` (zum Herunterladen) und `jarvis-ccode-0.2.0.zip` mit `.sha256` (danach sucht das automatische Update). Mit einem Developer-ID-Zertifikat im Schlüsselbund werden App und Disk-Image für die Verteilung signiert. Benötigt ein angemeldetes `gh`. Schlägt vor dem Commit etwas fehl, wird nichts veröffentlicht.

## Aufbau

| Ordner | Inhalt |
| --- | --- |
| `crates/finestra` | Die App: Fenster, Mosaik, Overlays, Einstellungen, Updates (GPUI) |
| `crates/custode` | Der Wächter: Sitzungen und Terminals (alacritty_terminal), Hooks, Koordinator, Reviews, Docker-Aufräumen; der Befehl `regia`, den die Sitzungen nutzen |
| `crates/protocollo` | Nachrichten zwischen Fenster und Wächter (JSON über Unix-Socket), Protokoll |
| `crates/mosaico` | Anordnung der Kacheln |
| `docs` | Anleitung, Spezifikation, Entscheidungen und Testberichte |

## Protokoll und Fehlermeldungen

Jarvis CCode schreibt ein Protokoll in `~/Library/Logs/jarvis-ccode/`: Art und Anzahl der Nachrichten, nie den Text, Tastenanschläge oder Geheimnisse. Häng es an, wenn du ein Problem meldest.
