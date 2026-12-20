# Prova visiva del registro delle decisioni

Con la feature `foto`, `REGIA_PROVA_DECISIONI=1` apre il pannello al primo collegamento.
`REGIA_FOTO` indica il PNG che la finestra riscrive ogni secondo. Esegui dalla radice
del repository in una shell Bash dedicata e chiudi la finestra con ⌘Q alla fine della prova.
Il custode usa `cat` al posto di Claude e il registro contiene solo esempi.
Per scattare la foto in secondo piano usa `REGIA_PROVA_DECISIONI=foto` al posto di
`1`. Aspetta qualche fotogramma per dare tempo al custode di inviare l’elenco e
alla finestra di caricare l’immagine, poi interrompi la prova dal terminale con Ctrl+C.

```bash
cargo build -p custode -p finestra --features finestra/foto --bin regia-custode --bin regia-finestra
(
set -eu
d=$(mktemp -d)
export REGIA_DATI="$d/dati" REGIA_DIARI="$d/diari" REGIA_IMPOSTAZIONI="$d/imp.json"
export REGIA_PROVA_DECISIONI=1 REGIA_FOTO="$d/decisioni.png"
export HOME="$d" CLAUDE_CONFIG_DIR="$d/claude" REGIA_AGGIORNAMENTI="file://$d/aggiornamenti.json"
mkdir -p "$REGIA_DATI/foto-mockup" "$REGIA_DIARI" "$d/dev/Sito" "$d/dev/Servizio"
cat > "$d/aggiornamenti.json" <<EOF
{"tag_name":"v0.0.1","assets":[{"name":"jarvis-ccode-0.0.1.zip","browser_download_url":""},{"name":"jarvis-ccode-0.0.1.zip.sha256","browser_download_url":""}]}
EOF
cp docs/prove/tappa-5-tema-carta.png "$REGIA_DATI/foto-mockup/m1-123.png"
printf '{"configurata":true,"cartelle":["%s/dev"]}\n' "$d" > "$REGIA_IMPOSTAZIONI"
cat > "$REGIA_DATI/stato.json" <<EOF
{"versione":1,"prossimo_id":4,"sessioni":[{"id":1,"cartella":"$d/dev/Sito","uuid":"finta"}],"standby":[{"id":2,"cartella":"$d/dev/Servizio","uuid":"sospesa"}]}
EOF
ora=$(date +%s)
cat > "$REGIA_DATI/decisioni.jsonl" <<EOF
{"n":1,"quando":$((ora-86400)),"sessione":3,"nome":"Archivio","cartella":"$d/dev/Archivio","tipo":"discussione","progetto":"Sito","esito":"rifiutata","provenienza":"Mac"}
{"n":2,"quando":$((ora-3300)),"sessione":2,"nome":"Servizio","cartella":"$d/dev/Servizio","tipo":"permesso","strumento":"Bash","descrizione":"cargo","esito":"consentito","provenienza":"telefono «Anna»"}
{"n":3,"quando":$((ora-1200)),"sessione":1,"nome":"Sito","cartella":"$d/dev/Sito","tipo":"domanda","domande":[["Come ordiniamo i progetti?",["Per nome","Per data"]]],"esito":"Per nome","provenienza":"Mac"}
{"n":4,"quando":$ora,"sessione":1,"nome":"Sito","cartella":"$d/dev/Sito","tipo":"mockup","domanda":"Quale tema preferisci per il mosaico?","varianti":[{"nome":"Carta","url":"http://localhost:3000/carta"},{"nome":"Notte","url":"http://localhost:3000/notte"}],"esito":"Approvato «Carta»","foto":"m1-123.png","provenienza":"Mac"}
EOF
echo "$REGIA_FOTO"
target/debug/regia-custode --dati "$REGIA_DATI" --comando-prova cat &
custode=$!
trap 'kill "$custode" 2>/dev/null || true' EXIT
while [ ! -S "$REGIA_DATI/custode.sock" ]; do kill -0 "$custode"; sleep 0.1; done
target/debug/regia-finestra
)
```

Controlla l’anteprima di **Carta**, poi scegli **Rivedi decisione**. Deve comparire
**Notte**. Prova anche **Servizio** (sospesa, con **Riprendi**), **Archivio** (chiusa,
revisione disattivata), il filtro **Ieri**, la ricerca di «progetti» e **Esc**.
