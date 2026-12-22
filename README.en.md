<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode (Jarvis Coordinated Code)

[Italiano](README.md) · **English** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

**Jarvis CCode** is a control room for coding agents (**Claude Code**, **Codex** and **Goose**): it keeps dozens of sessions open in one window, as a mosaic of real terminals, and hands them to a **coordinator**. The coordinator is itself an agent, Claude Code or Codex as you prefer: it follows them all, understands who is stuck and why, and gets them moving again. You are left with only the decisions that matter.

Written entirely in **Rust** (GPUI for the window, alacritty_terminal for the terminals): light, fast, no Electron. Each session can be Claude Code, Codex or Goose, on your subscription, a model on your Mac or a company server: to the coordinator they are all alike, with the same alerts and the same messaging between instances.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Twelve Claude Code sessions in the Jarvis CCode mosaic: they work, wait for a prompt, open a browser preview and a mockup; the coordinator opens new sessions, proposes prompts and moves idle ones to the stack; a session asks for permission"></p>

### The coordinator

- **Claude Code or Codex**, switched with one click (⇄) in its bar. It uses your subscription, no API keys, and starts with the native voice mode of the chosen program.
- **Follows every session**: for each one it keeps a card with the task, the activity, a suggestion and tags, shown on the tile.
- **Gets notified on its own** when a session asks a question, stops on an error or ends a turn with problems. Quiet turn ends arrive bundled in a summary, so it is not interrupted all the time.
- **Gets stuck sessions moving again**: it proposes the right prompt in the session, which starts when you press «Invia».
- **Opens and closes**: it opens a session on another project when needed (and asks you when in doubt), moves idle sessions to the stack and to standby, and resumes them from the same conversation.
- **Has the work reviewed** by other models: adversarial reviews with Codex or GLM on delicate changes, periodic security reviews, checks on the use of tools and skills. Reviewers work in a sandbox with no access to credentials.
- **Never approves a permission**: by design, no session and no coordinator can. You always decide.

### Agents, local models and company servers

Each session starts with the program and model you pick in **Jarvis CCode → Nuova sessione con…** (the app speaks Italian) (⇧⌘N). The ★ picks the one for ⌘N.

- **Claude Code** with your Anthropic account.
- **Codex** with your ChatGPT account: the same hooks as Claude Code, so the same alerts, permissions decided by you on the tile, questions between sessions, and the conversation resumed after standby.
- **Goose** (Block, open source, in Rust): with the provider from its own configuration, or your Claude subscription. It is the choice for models Claude Code and Codex don't use: Ollama, servers compatible with OpenAI or Anthropic. It confirms risky actions in its own terminal.
- **Local AI on your Mac** with [Unsloth Studio](https://unsloth.ai): the panel lists the downloaded models, loaded ones first. Jarvis CCode loads the model optimized (8-bit KV cache, one slot per session, vision off, trimmed system prompt: in tests the first prompt drops from 36,620 to 18,592 tokens and later turns only read what is new) and configures Claude Code for that session only, without touching the global configuration.
- **Company AI on a server**: give the coordinator the address, model and key if any, and it saves the profile (for Claude Code or Goose) together with a settings file you can also use outside. Keys stay in files only you can read.

With a local or company model **the session writes the code and the coordinator checks it**: it proposes the session with a small, verifiable first task, which starts only when you say yes, gets every turn end right away, checks the work and gives the next directive.

### The mosaic

- **Real terminals**, up to 30 sessions at once: you type straight into them, and the tile you are typing in stays put.
- **Whoever needs you comes forward**: permissions and questions lift up with their answer buttons; every tile shows its state (working, waiting for a prompt, asking permission), active subagents and hung ones.
- **Sessions that stay alive**: a separate process, the keeper, holds them even when you close the window. Idle ones leave the mosaic, go to the stack and later to standby to free memory.
- **Projects at hand**: ⌘K searches projects and sessions; each project can describe itself in a `REGIA.md` file, and a session can ask to open another project when the work needs it.
- **Text that adapts** to the number of tiles and to the window, with an adjustable factor.

### Above the mosaic

⌘+click on what appears in a terminal:

- **file** → editor with line numbers, search and save;
- **image** → large preview;
- **link** → page inside Jarvis CCode, with a plain click (on Linux and Windows: browser, on request);
- **command** → free terminal with the command already typed, which runs only when you press Enter;
- **mockup** → a session shows you the variants of a page, you approve, ask for a change or postpone, and the answer goes back to the session.

### And more

- **Resources in check**: CPU and memory of the Mac and of every session, forgotten processes and subagents (it asks the session first, then verifies), cleanup of leftover Docker resources.
- **Dictation** with live transcription, **themes** even per terminal, a **retro effect** faithful to cool-retro-term.
- **Automatic updates** from GitHub, with sha256 check and rollback if the new version does not start. Signed and notarized by Apple.
- **A log** of everything it does, never recording text, keystrokes or secrets.

The interface and the full guide ([docs/guida.md](docs/guida.md), also in the app under **Aiuto → Guida di Jarvis CCode**, ⌘?) are in Italian.

## Install

1. Download `jarvis-ccode-X.Y.Z.dmg` from the [latest release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Open it, drag Jarvis CCode onto the Applications folder and open it from there.

Requires macOS 13 or later with [Claude Code](https://code.claude.com) installed. Codex, GLM, Docker and SoX are optional.

New versions arrive by themselves: the top bar shows «Jarvis CCode X disponibile · Aggiorna». The installed version is always in the bar: a click opens what changed ([CHANGELOG.md](CHANGELOG.md)).

## From source

Requires Rust 1.100 or later (2024 edition): `rustup update stable`. With an older Rust the build stops right away. On the Mac you also need Xcode with the Metal Toolchain, which compiles the window's shaders: `xcodebuild -downloadComponent MetalToolchain`.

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

## License

MIT: see [LICENSE](LICENSE).
