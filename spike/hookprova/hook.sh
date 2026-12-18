#!/bin/zsh
# Hook di prova: registra la richiesta e risponde «consenti» al posto dell'utente.
cat >> "$(dirname "$0")/richieste.jsonl"; echo >> "$(dirname "$0")/richieste.jsonl"
print -r -- '{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}'
