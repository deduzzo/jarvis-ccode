<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode

[Italiano](README.md) · **English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Jarvis CCode is a Mac app that gathers all your **Claude Code** sessions in one window: a mosaic of real terminals that brings forward the session waiting for your decision.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Twelve Claude Code sessions in the Jarvis CCode mosaic: they work, wait for a prompt, open a browser preview and a mockup; the coordinator opens new sessions, proposes prompts and moves idle ones to the stack; a session asks for permission"></p>

- **A mosaic of real terminals**: type straight into them; the tile you are typing in stays put.
- **Permissions and questions up front**, with buttons for the answers. No session approves anything by itself: you always decide.
- **Sessions that stay alive**: a separate process, the keeper, holds them even when you close the window. Idle sessions leave the mosaic and, after a while, go to standby to free memory; they resume from the same conversation.
- **Coordinator** (Claude or ChatGPT/Codex): follows the sessions, gives advice, writes to them and suggests opening projects, also by voice.
- **Reviews by other models**: adversarial with Codex or GLM, periodic security reviews with GLM, and on the use of tools and skills. Reviewers run in a sandbox with no access to credentials.
- **Editor, images, mockups and a free terminal** over the mosaic, with ⌘+click from a terminal.
- **Dictation** with live transcription, themes, a per-terminal retro effect, Docker cleanup and resource usage.
- **Automatic updates** from GitHub releases, with sha256 check and rollback if the new version does not start.

The interface and the full guide ([docs/guida.md](docs/guida.md), also in the app under **Aiuto → Guida di Jarvis CCode**, ⌘?) are in Italian.

## Install

1. Download `jarvis-ccode-X.Y.Z.dmg` from the [latest release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Open it, drag Jarvis CCode onto the Applications folder and open it from there.

Requires macOS 13 or later with [Claude Code](https://code.claude.com) installed. Codex, GLM, Docker and SoX are optional.

New versions arrive by themselves: the top bar shows «Jarvis CCode X disponibile · Aggiorna». The installed version is always in the bar: a click opens what changed ([CHANGELOG.md](CHANGELOG.md)).

## From source

Requires Rust (2024 edition).

```sh
cargo test --workspace              # all tests
./crates/finestra/impacchetta.sh    # builds target/Jarvis CCode.app
./crates/finestra/installa.sh       # installs it in /Applications (with Jarvis CCode closed)
```

### Publishing a version

```sh
./crates/finestra/rilascia.sh 0.2.0
```

Changes are written as you go in [CHANGELOG.md](CHANGELOG.md), under `## [Unreleased]`, in the same commit as the code. The script turns them into the new version with date and time, uses them as release notes, bumps the version, runs every test, packages, commits, tags and publishes the GitHub release with `jarvis-ccode-0.2.0.dmg` (to download) and `jarvis-ccode-0.2.0.zip` with `.sha256` (what the automatic update looks for). With a Developer ID certificate in the keychain the app and the disk image are signed for distribution. Needs an authenticated `gh`. If anything fails before the commit, nothing is published.

## Layout

| Folder | Contents |
| --- | --- |
| `crates/finestra` | The app: window, mosaic, overlays, settings, updates (GPUI) |
| `crates/custode` | The keeper: sessions and terminals (alacritty_terminal), hooks, coordinator, reviews, Docker cleanup; the `regia` command used by sessions |
| `crates/protocollo` | Messages between window and keeper (JSON over a Unix socket), log |
| `crates/mosaico` | Tile layout |
| `docs` | Guide, specification, decisions and test reports |

## Log and bug reports

Jarvis CCode writes a log in `~/Library/Logs/jarvis-ccode/`: message types and counts, never the text, keystrokes or secrets. Attach it when you report a problem.
