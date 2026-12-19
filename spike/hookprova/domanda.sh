#!/bin/zsh
# Hook PreToolUse su AskUserQuestion: la domanda va al pulsante rapido.
# Registra la domanda con un id in richieste.jsonl e aspetta al più ATTESA secondi (8) che
# compaia risposte/<id> con l'etichetta scelta per la prima domanda. Se arriva, risponde con
# updatedInput (domande originali + answers); altrimenti esce senza decidere e la domanda
# compare nel terminale come sempre.
zmodload zsh/datetime
qui="${0:A:h}"
attesa="${ATTESA:-8}"
richiesta="$(cat)"
id="$(uuidgen)"
mkdir -p "$qui/risposte" "$qui/scadute" "$qui/attese"
print -r -- "$richiesta" | jq -c --arg id "$id" '. + {regia_id: $id}' >> "$qui/richieste.jsonl"
: > "$qui/attese/$id"
fine=$(( EPOCHSECONDS + attesa ))
scelta=""
while (( EPOCHSECONDS < fine )); do
  if [[ -f "$qui/risposte/$id" ]]; then
    scelta="$(<"$qui/risposte/$id")"; rm -f "$qui/risposte/$id"; break
  fi
  sleep 0.2
done
rm -f "$qui/attese/$id"
if [[ -z "$scelta" ]]; then
  : > "$qui/scadute/$id"; exit 0
fi
print -r -- "$richiesta" | jq -c --arg scelta "$scelta" '
  .tool_input as $in
  | {hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "allow",
      permissionDecisionReason: "Risposta dal pulsante rapido di Regia",
      updatedInput: ($in + {answers: {($in.questions[0].question): $scelta}})}}'
exit 0
