#!/bin/sh
# Compila e prova Jarvis CCode su Linux nel container `jarvis-linux` (da ci/linux/Dockerfile).
# Uso: ci/linux/prova.sh [comando cargo…]   (predefinito: cargo test --workspace)
#
# --init raccoglie i processi orfani (un revisore fermato non resta zombie); SYS_ADMIN e i
# profili di sicurezza aperti servono a bubblewrap, la gabbia dei revisori, per creare i suoi
# spazi dei nomi dentro Docker. REGIA_BWRAP_OBBLIGATORIO fa fallire la prova della gabbia se
# bubblewrap non funziona, invece di saltarla.
set -e
cd "$(dirname "$0")/../.."
[ $# -eq 0 ] && set -- cargo test --workspace
exec docker run --rm --init \
  --cap-add SYS_ADMIN --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
  -e REGIA_BWRAP_OBBLIGATORIO=1 \
  -v "$PWD":/src -v jarvis-target:/target -v jarvis-cargo-reg:/usr/local/cargo/registry \
  -w /src jarvis-linux "$@"
