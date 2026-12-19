#!/bin/zsh
# Installa JCCode in /Applications. JCCode dev'essere chiusa (⌘Q: chiede se ci sono modifiche da
# salvare); il custode si ferma qui (chiude le sessioni, che riprendono). La copia nuova si prepara
# accanto alla vecchia, che si toglie solo a copia riuscita.
set -e
cd "$(dirname "$0")/../.."
DEST=/Applications/JCCode.app
# Processi il cui eseguibile è esattamente quello indicato.
processi() { ps -axo pid=,comm= | awk -v p="$1" '{ pid=$1; $1=""; sub(/^ +/, ""); if ($0 == p) print pid }'; }
VECCHIA=/Applications/Regia.app   # il nome di prima
for app in "$DEST" "$PWD/target/JCCode.app" "$VECCHIA" "$PWD/target/Regia.app"; do
  if [ -n "$(processi "$app/Contents/MacOS/regia-finestra")" ]; then
    echo "JCCode è aperta ($app): chiudila con ⌘Q e riprova"; exit 1
  fi
done
./crates/finestra/impacchetta.sh >/dev/null
VECCHIA=/Applications/Regia.app   # il nome di prima
for app in "$DEST" "$PWD/target/JCCode.app" "$VECCHIA" "$PWD/target/Regia.app"; do
  c="$app/Contents/MacOS/regia-custode"
  for p in $(processi "$c"); do kill -TERM "$p"; done
  i=0; while [ -n "$(processi "$c")" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done
  [ -z "$(processi "$c")" ] || { echo "il custode di $app non si ferma"; exit 1; }
done
rm -rf "$DEST.nuova" "$DEST.vecchia"
ditto target/JCCode.app "$DEST.nuova"
[ -d "$DEST" ] && mv "$DEST" "$DEST.vecchia"
if mv "$DEST.nuova" "$DEST"; then rm -rf "$DEST.vecchia"; else [ -d "$DEST.vecchia" ] && mv "$DEST.vecchia" "$DEST"; exit 1; fi
# L'app col nome di prima si toglie: i dati passano a JCCode al primo avvio.
rm -rf "$VECCHIA"
open "$DEST"
echo "$DEST ($(plutil -extract CFBundleShortVersionString raw -o - "$DEST/Contents/Info.plist"))"
