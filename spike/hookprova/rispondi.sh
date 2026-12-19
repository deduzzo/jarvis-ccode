#!/bin/zsh
# rispondi.sh <id> allow|deny|<etichetta> : la risposta del pulsante rapido a una richiesta in attesa.
qui="${0:A:h}"
id="$1"; decisione="$2"
# Per una domanda (AskUserQuestion) il secondo argomento è l'etichetta dell'opzione scelta.
if [[ ! "$id" =~ '^[0-9A-F-]{36}$' || -z "$decisione" || "$decisione" == *$'\n'* ]]; then
  print -u2 "uso: rispondi.sh <id> allow|deny|<etichetta>"; exit 2
fi
if [[ -e "$qui/scadute/$id" ]]; then
  print -u2 "richiesta $id scaduta: la risposta non vale più"; exit 1
fi
if [[ ! -e "$qui/attese/$id" ]]; then
  print -u2 "nessuna richiesta $id in attesa"; exit 1
fi
mkdir -p "$qui/risposte"
print -r -- "$decisione" > "$qui/risposte/$id.nuovo" && mv "$qui/risposte/$id.nuovo" "$qui/risposte/$id"
