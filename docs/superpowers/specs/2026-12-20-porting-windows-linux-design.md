# Jarvis CCode su Windows e Linux — design

## Perché

L'utente vuole Jarvis CCode anche su Windows e Linux, **identico** a quello per Mac, e vuole che le
tre versioni restino sempre allineate. Oggi l'app funziona solo su macOS.

**È finito quando:**
- lo stesso codice compila, passa i test e si impacchetta su macOS, Windows e Linux;
- ogni rilascio pubblica le tre versioni insieme e l'aggiornamento automatico funziona su tutte;
- su Linux le prove automatiche aprono la finestra vera (Docker, schermo virtuale) e ne
  controllano una foto;
- su Windows compilazione e test passano sui server di GitHub.

## Decisioni dell'utente (20 dicembre 2026)

- Le funzioni e il comportamento sono identici sui tre sistemi, e restano allineati per sempre.
- **Windows per ora senza firma**: la prima volta compare l'avviso di SmartScreen. La firma si
  aggiunge dopo, senza cambiare il resto.
- **Nessun PC Windows o Linux** su cui provare a mano: si usano le prove automatiche (Linux in
  Docker su questo Mac, Windows e Linux su GitHub Actions).

## Che cosa non può essere identico

Non dipende da noi, e lo diciamo nella guida:
- le scorciatoie usano Ctrl al posto di ⌘ (stesso tasto logico, «secondary» di GPUI);
- il menu sta nella finestra e non nella barra di sistema;
- la «gabbia» dei revisori (non possono leggere `~/.ssh`, `~/.aws` e simili) usa uno strumento
  diverso per sistema (vedi sotto).

## Approcci considerati

1. **Un solo codice con un modulo di sistema (scelto).** Tutto ciò che dipende dal sistema passa
   da un crate nuovo, `sistema`, con la stessa interfaccia e un'implementazione per sistema
   (`cfg(target_os)`). Il resto dell'app non cambia. Il Mac tiene il codice che ha oggi, spostato.
   È l'unico approccio che rende possibile «sempre allineati»: una funzione nuova vale subito per
   tutti, e la prova su tre sistemi a ogni commit impedisce le divergenze.
2. **Un ramo o un repository per sistema.** Scartato: le versioni si separano al primo mese.
3. **Riscrivere la finestra in un'altra tecnologia multipiattaforma** (Tauri, Electron).
   Scartato: GPUI e alacritty_terminal funzionano già su Windows e Linux, e la riscrittura
   costerebbe tutto il lavoro fatto e le prestazioni.

## Il modulo `sistema`

| Funzione | macOS (oggi) | Linux | Windows |
| --- | --- | --- | --- |
| Cartelle dei dati, dei log, della cache | `~/Library/...` | XDG (`~/.local/share`, `~/.local/state`, `~/.cache`) | `%APPDATA%`, `%LOCALAPPDATA%` |
| Canale finestra ↔ custode | socket Unix | socket Unix | named pipe, solo per l'utente |
| Memoria, processore, figli di un processo | `proc_pidinfo`, `sysctl` | `/proc` | API dei processi (crate `sysinfo`) |
| Chiudere, sospendere, riprendere | segnali | segnali | `TerminateProcess`, sospensione dei thread |
| Custode staccato dalla finestra | `setsid` | `setsid` | `DETACHED_PROCESS` |
| Arresto ordinato del custode | `sigwait(SIGTERM)` | uguale | evento di chiusura della console |
| Aprire un link nel browser | `NSWorkspace` | `xdg-open` | `ShellExecuteW` |
| Vista web dei mockup | WKWebView | `wry` (WebKitGTK) | `wry` (WebView2) |
| Gabbia dei revisori | `sandbox-exec` | `bwrap` (bubblewrap) | vedi sotto |

Le stesse regole di sicurezza valgono su tutti: solo file della cartella della sessione nella vista
web, link esterni con conferma, socket o pipe leggibili solo dall'utente.

**Gabbia dei revisori su Windows (scelta mia, correggibile).** Windows non ha un equivalente
semplice di `sandbox-exec`. Codex ha una sua sandbox in sola lettura anche su Windows e si usa
quella. Per un revisore senza sandbox, Jarvis CCode lo dice nella conferma e chiede ogni volta,
invece di una volta per progetto. Su Linux senza `bwrap` installato vale la stessa regola, con il
consiglio di installarlo.

## Pacchetti e aggiornamento

- **macOS:** come oggi (DMG firmato e notarizzato, zip per l'aggiornamento).
- **Windows:** cartella portatile in uno zip, installata in `%LOCALAPPDATA%\Programs\Jarvis CCode`.
  L'aggiornamento scarica lo zip, controlla lo SHA-256 e sostituisce la cartella con uno script
  PowerShell che aspetta la chiusura della finestra, come lo script `sh` del Mac.
- **Linux:** AppImage (un file), sostituito allo stesso modo.
- L'aggiornamento automatico diventa Rust puro (download, SHA-256, estrazione) invece di `curl`,
  `shasum`, `ditto`, `plutil`; solo lo script finale di sostituzione è per sistema.
- `rilascia.sh` pubblica le tre versioni insieme e, prima di pubblicare, si rifiuta se la prova su
  GitHub Actions di quel commit non è verde su tutti e tre.

## Prove

- **GitHub Actions**, a ogni push: compilazione e test su `macos-latest`, `ubuntu-latest`,
  `windows-latest`.
- **Docker su questo Mac:** compilazione e test Linux, poi la finestra vera su uno schermo virtuale
  (Xvfb con il rendering software di Mesa) e una foto da guardare.
- I test che oggi usano `libc::kill` o socket Unix passano dal modulo `sistema`.

## Che cosa lascio a chi lo costruisce

L'ordine dei lavori: prima il modulo `sistema` con il codice del Mac spostato (nessun cambiamento
visibile), poi Linux (provabile qui), poi Windows (provabile su GitHub), poi pacchetti e
aggiornamento, poi la guida e i README.
