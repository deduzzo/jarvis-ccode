#!/bin/sh
# Prova della finestra su Linux: la avvia su uno schermo virtuale (Xvfb, con il Vulkan software di
# Mesa) con casa, dati, diari e impostazioni in una cartella temporanea, e controlla che dopo 20
# secondi sia ancora in piedi e collegata al custode che ha avviato da sé.
#
# Uso: ci/linux/prova-finestra.sh [eseguibile]   (predefinito: target/debug/regia-finestra)
# Serve regia-custode accanto all'eseguibile.
#
# Limite: lo schermo virtuale fotografato con ImageMagick resta nero (il disegno con Vulkan
# software non arriva alla finestra di X), e `render_to_image` di GPUI su Linux non c'è: questa
# prova dice che la finestra parte, si collega e non crolla, non che cosa disegna.
set -eu
bin=$(realpath "${1:-target/debug/regia-finestra}")
dir=$(mktemp -d)
mkdir -p "$dir/casa"
# Configurazione iniziale già fatta e nessuna cartella dei progetti: la finestra parte vuota.
printf '{"configurata":true,"cartelle":[]}' >"$dir/impostazioni.json"

export HOME="$dir/casa" REGIA_DATI="$dir/dati" REGIA_DIARI="$dir/diari" REGIA_IMPOSTAZIONI="$dir/impostazioni.json"
# L'esito si scrive in un file («viva» o il codice d'uscita): xvfb-run non lo passa sempre.
xvfb-run -a -s "-screen 0 1600x1000x24" sh -c '
  "$1" & p=$!
  sleep 20
  if kill -0 "$p" 2>/dev/null; then
    echo viva >"$2"; kill "$p"; wait "$p" || true
  else
    wait "$p"; echo "$?" >"$2"
  fi' prova "$bin" "$dir/esito" >"$dir/uscita.txt" 2>&1 || true
esito=$(cat "$dir/esito" 2>/dev/null || echo "sconosciuto")
# Il custode avviato dalla finestra resta vivo: si ferma qui.
pkill -f "$(dirname "$bin")/regia-custode" 2>/dev/null || true

collegata=no
grep -q "collegato al custode" "$dir/diari/finestra.log" 2>/dev/null && collegata=sì
if [ "$esito" != viva ] || [ "$collegata" != sì ]; then
  echo "La finestra non è rimasta in piedi o non si è collegata (esito: $esito, collegata: $collegata). Uscita:"
  cat "$dir/uscita.txt"
  echo "Diari:"
  cat "$dir"/diari/* 2>/dev/null || true
  exit 1
fi
echo "La finestra è rimasta in piedi per 20 secondi, collegata al custode."
