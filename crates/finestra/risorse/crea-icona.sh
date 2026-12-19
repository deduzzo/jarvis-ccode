#!/bin/zsh
# Rifà icona.icns da icona.svg (servono rsvg-convert e iconutil).
set -e
cd "$(dirname "$0")"
T=$(mktemp -d)/icona.iconset
mkdir -p "$T"
for s in 16 32 128 256 512; do
  rsvg-convert -w $s -h $s icona.svg -o "$T/icon_${s}x${s}.png"
  rsvg-convert -w $((s*2)) -h $((s*2)) icona.svg -o "$T/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$T" -o icona.icns
echo "$PWD/icona.icns"
