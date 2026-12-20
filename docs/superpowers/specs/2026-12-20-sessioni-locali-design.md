# Sessioni locali — design

## Perché

L'utente vuole far scrivere codice a istanze di Claude Code che usano un **modello locale**, sul
Mac, al posto dei modelli di Anthropic. Il coordinatore (Claude o Codex) le guida: le avvia, ne
verifica il lavoro con più attenzione delle altre, dà le direttive e fa correggere. Il modello
locale fa la quantità; il coordinatore garantisce la qualità.

**È finito quando:** con Unsloth Studio aperto e un modello caricato, il coordinatore elenca i
modelli disponibili, l'utente li vede a video, una sessione locale parte su un progetto con il
modello scelto, è segnata come locale nella tessera, scrive codice, e il coordinatore ne riceve
ogni fine turno, la verifica e le manda la direttiva successiva.

## Decisioni dell'utente (20 dicembre 2026)

- **Unsloth Studio è il fornitore predefinito** («plugin di default»): i modelli si caricano lì.
  Altri fornitori (Ollama, LM Studio, llama.cpp) potranno aggiungersi con la stessa interfaccia.
- **Nessuna configurazione globale**: Claude Code usa il modello locale solo in quella sessione,
  con variabili d'ambiente passate al suo processo. `~/.claude/settings.json` non si tocca.
- Le sessioni locali sono **marcate come locali** e la revisione del coordinatore è **più precisa**.
- Per provare: un modello piccolo e veloce, non l'ultimo. Scelto Qwen3.5-9B in Q4_K_M (circa
  6 GB): si scarica presto e lascia memoria alle altre sessioni sul Mac da 32 GB.

## Come funziona

### Il fornitore Unsloth Studio

- Indirizzo predefinito `http://127.0.0.1:8888` (cambiabile nelle impostazioni).
- **Ambiente della sessione:** Jarvis CCode chiama `unsloth start claude --model <id>
  --no-launch`, che carica il modello se serve e restituisce l'ambiente giusto per Claude Code
  (indirizzo, chiave locale, nome del modello). Così le regole di Unsloth restano sue, e la chiave
  passa dal suo comando al processo della sessione senza essere scritta in un file o nel diario.
- **Elenco dei modelli:** `GET /v1/models` (con `loaded` per quelli in memoria) e i GGUF già
  scaricati. Studio spento: la funzione lo dice e non elenca niente.
- In più, sempre per la sessione: `CLAUDE_CODE_ATTRIBUTION_HEADER=0` (senza, la cache del modello
  locale si invalida a ogni turno), `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`,
  `DISABLE_PROMPT_CACHING=1`, `CLAUDE_CODE_MAX_CONTEXT_TOKENS` uguale al contesto caricato.

### La sessione locale

- Nello stato del custode la sessione porta `locale: { fornitore, modello }`, così una ripresa
  dallo standby riparte con lo stesso modello.
- La tessera mostra un'etichetta **«locale · <modello>»** con un colore suo.
- Permessi: come tutte le altre. Il coordinatore non li approva mai.

### Il coordinatore

- Strumento **`modelli_locali`**: i modelli disponibili, con quelli caricati in testa.
- Strumento **`apri_sessione_locale(progetto, modello, compito)`**: apre la sessione e le dà il
  primo compito.
- Strumento **`dai_direttiva(id, testo)`** — **scelta mia, correggibile**: solo per le sessioni
  locali, il coordinatore scrive direttamente il prompt successivo, senza aspettare «Invia».
  L'utente vuole che il coordinatore «dia le direttive e corregga»: con «Invia» a ogni turno
  la sessione locale starebbe ferma ad aspettarlo. Regole: solo quando la sessione aspetta un
  prompt e non ha richieste aperte; testo e Invio separati (400 ms), come le altre scritture; mai
  approvazioni di permessi; ogni direttiva finisce nel diario (tipo e lunghezza, non il testo) e
  nella scheda.
- **Revisione più precisa:** ogni fine turno di una sessione locale è un avviso immediato, non
  un riepilogo. Le istruzioni del coordinatore dicono di leggere lo schermo e le modifiche (diff e
  test) prima di accettare, di dare direttive piccole e verificabili, di correggere gli errori
  tipici dei modelli locali (chiamate agli strumenti sbagliate, file non salvati, test non
  eseguiti) e di chiedere una revisione avversariale prima di considerare finito un passaggio
  delicato.

### A video

- **Nuova sessione locale** nel menu Sessione: un pannello elenca i modelli del fornitore (nome,
  dimensione, «caricato» o «scaricato»), si sceglie modello e cartella, e parte.
- Il coordinatore può fare lo stesso da solo; quando apre una sessione locale lo scrive nella sua
  barra.

### Comando per le prove

`regia locale modelli` e `regia locale avvia <cartella> --modello <id>`: le stesse funzioni da
terminale, per provarle senza la finestra.

## Approcci considerati

1. **Variabili d'ambiente per sessione ottenute da `unsloth start --no-launch` (scelto).**
   Nessun file di configurazione, la chiave non passa da Jarvis CCode in chiaro su disco.
2. **Leggere da Jarvis CCode il file delle chiavi di Unsloth.** Scartato: è un dettaglio interno
   di Unsloth che può cambiare, e Jarvis CCode maneggerebbe un segreto di un altro programma.
3. **Un proxy di Jarvis CCode davanti al modello.** Scartato per ora: serve solo se un fornitore
   non parla l'API di Anthropic, e Unsloth la parla.
