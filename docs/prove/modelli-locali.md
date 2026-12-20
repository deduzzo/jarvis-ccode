# Prova: Claude Code con un modello locale (Unsloth Studio)

20 dicembre 2026. Mac con Apple M4 e 32 GB, Unsloth Studio 2026.12.13, Claude Code 2.1.353,
modello `unsloth/Qwen3.5-9B-GGUF` in Q4_K_M (6,1 GB), contesto 65.536.

## Che cosa ho fatto

1. `unsloth start claude --model unsloth/Qwen3.5-9B-GGUF --gguf-variant Q4_K_M --no-launch`:
   scarica e carica il modello e stampa l'ambiente per Claude Code (`unset …`, `export …`).
   La chiave locale resta nell'ambiente del processo, mai in un file di Jarvis CCode.
2. `claude -p` in una cartella temporanea con quell'ambiente: il modello ha scritto `somma.py`
   con la funzione e il test. Funziona, ma il primo turno è lentissimo.
3. Ottimizzazioni, una per volta, lette dal diario di llama-server.

## Misure

| | Predefinito di Unsloth | Ottimizzato |
| --- | --- | --- |
| Token del primo prompt | 36.620 | 18.592 (`--lean`) |
| Primo turno | 265 s di prompt + 11 s | 135 s di prompt + 2 s |
| Turno successivo | tutto da rifare (4 slot, cache persa) | 3.126 token, 27 s (cache del prefisso) |
| Generazione | 12,4 token/s | 15,9 token/s |
| Elaborazione del prompt | 138 token/s | 137 token/s |

Parametri ottimizzati, passati a `POST /v1/load` di Unsloth:
`cache_type_kv: q8_0` (cache KV quantizzata, metà memoria), `n_parallel: 1` per sessione (ogni
sessione tiene il suo prefisso in cache), `disable_vision: true` (niente proiettore delle
immagini), `n_batch: 2048`, `n_ubatch: 1024`. Per Claude Code, come `unsloth start --lean`:
`--exclude-dynamic-system-prompt-sections --tools=Bash,Read,Edit,Write`.

`unsloth start claude --no-launch` senza `--model` non ricarica: usa il modello già in memoria con
i parametri di Jarvis CCode.

## Conclusioni

- Il limite resta l'elaborazione del prompt (circa 137 token/s per un 9B denso sul M4): il primo
  turno di una sessione costa due minuti, i successivi mezzo minuto. Un modello MoE con 3B attivi
  la triplicherebbe, ma pesa 18 GB.
- Il coordinatore deve dare direttive piccole e verificabili: ogni turno in più costa poco, un
  contesto lungo costa molto.
