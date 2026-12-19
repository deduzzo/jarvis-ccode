#!/bin/zsh
# Hook di prova dei permessi nei due modi.
#
# Registra la richiesta con un identificativo proprio in richieste.jsonl, poi aspetta al più
# ATTESA secondi (8) che compaia risposte/<id>, scritto da rispondi.sh (il pulsante rapido).
#   allow -> consente, ma SOLO il comando innocuo della prova «touch prova-N.txt»;
#   deny  -> rifiuta;
#   niente entro il tempo -> esce senza decidere e compare il dialogo normale nel terminale.
# Una risposta arrivata dopo la scadenza trova la richiesta segnata in scadute/ e non vale.
zmodload zsh/datetime
qui="${0:A:h}"
attesa="${ATTESA:-8}"
richiesta="$(cat)"
id="$(uuidgen)"
mkdir -p "$qui/risposte" "$qui/scadute" "$qui/attese"
print -r -- "$richiesta" | jq -c --arg id "$id" '. + {regia_id: $id}' >> "$qui/richieste.jsonl"
strumento="$(print -r -- "$richiesta" | jq -r '.tool_name // empty')"
comando="$(print -r -- "$richiesta" | jq -r '.tool_input.command // empty')"
: > "$qui/attese/$id"
fine=$(( EPOCHSECONDS + attesa ))
decisione=""
while (( EPOCHSECONDS < fine )); do
  if [[ -f "$qui/risposte/$id" ]]; then
    decisione="$(<"$qui/risposte/$id")"
    rm -f "$qui/risposte/$id"
    break
  fi
  sleep 0.2
done
rm -f "$qui/attese/$id"
case "$decisione" in
  allow)
    if [[ "$strumento" == "Bash" && "$comando" =~ '^touch prova-[0-9]+\.txt$' ]]; then
      print -r -- '{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}'
    fi
    ;;
  deny)
    print -r -- '{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Rifiutato dal pulsante rapido di Regia."}}}'
    ;;
  *)
    : > "$qui/scadute/$id"
    ;;
esac
exit 0
