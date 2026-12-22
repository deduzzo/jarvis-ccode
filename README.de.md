<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode (Jarvis Coordinated Code)

[Italiano](README.md) · [English](README.en.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch**

**Jarvis CCode** ist eine Regie für Programmier-Agenten (**Claude Code**, **Codex** und **Goose**): Es hält Dutzende Sitzungen in einem Fenster offen, als Mosaik echter Terminals, und übergibt sie einem **Koordinator**. Der Koordinator ist selbst ein Agent, Claude Code oder Codex nach Wahl: Er verfolgt alle, erkennt, welche feststeckt und warum, und bringt sie wieder in Gang. Dir bleiben nur die Entscheidungen, die zählen.

Komplett in **Rust** geschrieben (GPUI für das Fenster, alacritty_terminal für die Terminals): leicht, schnell, ohne Electron. Jede Sitzung kann Claude Code, Codex oder Goose sein, mit deinem Abo, einem Modell auf dem Mac oder einem Firmenserver: Für den Koordinator sind alle gleich, mit denselben Hinweisen und demselben Austausch zwischen Instanzen.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Zwölf Claude-Code-Sitzungen im Mosaik von Jarvis CCode: Sie arbeiten, warten auf einen Prompt, öffnen eine Browser-Vorschau und ein Mockup; der Koordinator öffnet neue Sitzungen, schlägt Prompts vor und legt ruhende auf den Stapel; eine Sitzung bittet um eine Erlaubnis"></p>

### Der Koordinator

- **Claude Code oder Codex**, mit einem Klick (⇄) in seiner Leiste umschaltbar. Er nutzt dein Abo, ohne API-Schlüssel, und startet mit dem nativen Sprachmodus des gewählten Programms.
- **Verfolgt jede Sitzung**: Für jede führt er eine Karte mit Aufgabe, Tätigkeit, einem Rat und Tags, die auf der Kachel erscheint.
- **Wird von selbst benachrichtigt**, wenn eine Sitzung eine Frage stellt, mit einem Fehler stehen bleibt oder einen Durchgang mit Problemen beendet. Ruhige Durchgangsenden kommen gesammelt in einer Zusammenfassung, damit er nicht ständig unterbrochen wird.
- **Bringt festgefahrene Sitzungen wieder in Gang**: Er schlägt in der Sitzung den passenden Prompt vor, der startet, wenn du «Invia» drückst.
- **Öffnet und schließt**: Er öffnet bei Bedarf eine Sitzung zu einem anderen Projekt (im Zweifel fragt er dich), legt ruhende Sitzungen auf den Stapel und in den Standby und setzt sie im selben Gespräch fort.
- **Lässt die Arbeit prüfen** von anderen Modellen: adversariale Reviews mit Codex oder GLM bei heiklen Änderungen, regelmäßige Sicherheitsreviews, Prüfung des Einsatzes von Tools und Skills. Die Prüfer arbeiten in einer Sandbox ohne Zugriff auf Zugangsdaten.
- **Genehmigt nie eine Erlaubnis**: Mit Absicht kann das weder eine Sitzung noch ein Koordinator. Du entscheidest immer.

### Agenten, lokale Modelle und Firmenserver

Jede Sitzung startet mit dem Programm und dem Modell, das du unter **Jarvis CCode → Nuova sessione con…** (die App ist auf Italienisch) (⇧⌘N) wählst. Der ★ wählt das für ⌘N.

- **Claude Code** mit deinem Anthropic-Konto.
- **Codex** mit deinem ChatGPT-Konto: dieselben Hooks wie Claude Code, also dieselben Hinweise, Berechtigungen, über die du in der Kachel entscheidest, Fragen zwischen Sitzungen und die Unterhaltung, die nach dem Standby weitergeht.
- **Goose** (Block, Open Source, in Rust): mit dem Anbieter aus seiner Konfiguration oder deinem Claude-Abo. Die Wahl für Modelle, die Claude Code und Codex nicht nutzen: Ollama, Server kompatibel mit OpenAI oder Anthropic. Riskante Aktionen bestätigt es im eigenen Terminal.
- **Lokale KI auf dem Mac** mit [Unsloth Studio](https://unsloth.ai): Das Panel listet die heruntergeladenen Modelle, geladene zuerst. Jarvis CCode lädt das Modell optimiert (8-Bit-KV-Cache, ein Slot pro Sitzung, Vision aus, gekürzter System-Prompt: in den Tests sinkt der erste Prompt von 36.620 auf 18.592 Token, spätere Züge lesen nur das Neue) und konfiguriert Claude Code nur für diese Sitzung, ohne die globale Konfiguration anzufassen.
- **Firmen-KI auf einem Server**: Gib dem Koordinator Adresse, Modell und gegebenenfalls den Schlüssel, er speichert das Profil (für Claude Code oder Goose) samt einer Einstellungsdatei, die auch außerhalb funktioniert. Schlüssel liegen in Dateien, die nur du lesen kannst.

Mit einem lokalen oder Firmenmodell **schreibt die Sitzung den Code und der Koordinator prüft ihn**: Er schlägt die Sitzung mit einer kleinen, prüfbaren ersten Aufgabe vor, die erst mit deinem Ja startet, bekommt jedes Zugende sofort, prüft die Arbeit und gibt die nächste Anweisung.

### Das Mosaik

- **Echte Terminals**, bis zu 30 Sitzungen gleichzeitig: Du schreibst direkt hinein, und die Kachel, in der du schreibst, bleibt stehen.
- **Wer dich braucht, kommt nach vorn**: Erlaubnisse und Fragen heben sich mit ihren Antwortknöpfen; jede Kachel zeigt ihren Zustand (arbeitet, wartet auf einen Prompt, bittet um Erlaubnis), aktive und hängende Subagenten.
- **Sitzungen, die weiterleben**: Ein eigener Prozess, der Hüter, hält sie, auch wenn du das Fenster schließt. Ruhende verlassen das Mosaik, kommen auf den Stapel und später in den Standby, um Speicher freizugeben.
- **Projekte griffbereit**: ⌘K sucht in Projekten und Sitzungen; jedes Projekt kann sich in einer `REGIA.md` beschreiben, und eine Sitzung kann ein anderes Projekt öffnen lassen, wenn die Arbeit es verlangt.
- **Schrift, die sich anpasst** an die Zahl der Kacheln und an das Fenster, mit einstellbarem Faktor.

### Über dem Mosaik

⌘+Klick auf das, was in einem Terminal erscheint:

- **Datei** → Editor mit Zeilennummern, Suche und Speichern;
- **Bild** → große Vorschau;
- **Link** → Seite in Jarvis CCode, mit einfachem Klick (unter Linux und Windows: Browser, auf Wunsch);
- **Befehl** → freies Terminal mit dem bereits geschriebenen Befehl, der erst mit deinem Enter startet;
- **Mockup** → eine Sitzung zeigt dir Varianten einer Seite, du gibst frei, bittest um eine Änderung oder verschiebst, und die Antwort geht an die Sitzung zurück.

### Und mehr

- **Ressourcen im Blick**: Prozessor und Speicher des Mac und jeder Sitzung, vergessene Prozesse und Subagenten (er fragt zuerst die Sitzung, dann prüft er), Aufräumen liegen gebliebener Docker-Ressourcen.
- **Diktat** mit Live-Transkription, **Themes** auch pro Terminal, ein **Retro-Effekt** getreu cool-retro-term.
- **Automatische Updates** von GitHub, mit sha256-Prüfung und Rückkehr zur vorherigen Version, falls die neue nicht startet. Von Apple signiert und notarisiert.
- **Ein Protokoll** von allem, was es tut, ohne je Text, Tasten oder Geheimnisse aufzuzeichnen.

Die Oberfläche und die vollständige Anleitung ([docs/guida.md](docs/guida.md), auch in der App unter **Aiuto → Guida di Jarvis CCode**, ⌘?) sind auf Italienisch.

## Installation

1. Lade `jarvis-ccode-X.Y.Z.dmg` aus dem [neuesten Release](https://github.com/deduzzo/jarvis-ccode/releases/latest) herunter.
2. Öffne es, zieh Jarvis CCode auf den Ordner Programme und öffne die App von dort.

Benötigt macOS 13 oder neuer mit installiertem [Claude Code](https://code.claude.com). Codex, GLM, Docker und SoX sind optional.

Neue Versionen kommen von selbst: In der oberen Leiste erscheint „Jarvis CCode X disponibile · Aggiorna“. Die installierte Version steht immer in der Leiste: Ein Klick öffnet die Neuerungen ([CHANGELOG.md](CHANGELOG.md)).

## Aus dem Quellcode

Benötigt Rust 1.100 oder neuer (Edition 2024): `rustup update stable`. Mit einem älteren Rust bricht der Build sofort ab. Auf dem Mac braucht es außerdem Xcode mit der Metal Toolchain, die die Shader des Fensters kompiliert: `xcodebuild -downloadComponent MetalToolchain`.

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

## Lizenz

MIT: siehe [LICENSE](LICENSE).
