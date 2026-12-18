#!/bin/zsh
# Hook di prova. Registra la richiesta e risponde «consenti» SOLO al comando
# innocuo della prova; per ogni altra richiesta non decide nulla, e compare
# il normale dialogo di Claude Code.
qui="$(dirname "$0")"
richiesta="$(cat)"
print -r -- "$richiesta" >> "$qui/richieste.jsonl"
strumento="$(print -r -- "$richiesta" | jq -r '.tool_name // empty')"
comando="$(print -r -- "$richiesta" | jq -r '.tool_input.command // empty')"
if [[ "$strumento" == "Bash" && "$comando" == "touch prova-hook.txt" ]]; then
  print -r -- '{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}'
fi
exit 0
