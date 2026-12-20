#!/bin/sh
# Crea il pacchetto per Linux: target/pacchetti/jarvis-ccode-X.Y.Z-linux-ARCH.tar.gz e il suo .sha256.
# Dentro: i quattro programmi (finestra, custode, `regia`, ponte del telefono), l'icona, il file
# .desktop e `installa.sh`, che mette tutto in ~/.local senza bisogno di root.
# Senza firma (decisione dell'utente). Il nome è quello che cerca l'aggiornamento
# (finestra/src/aggiornamenti.rs, `pacchetto`).
set -eu
cd "$(dirname "$0")/../.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(uname -m)
NOME="jarvis-ccode-$V-linux-$ARCH"
OUT="${CARGO_TARGET_DIR:-target}"
[ "${REGIA_SENZA_COMPILARE:-}" = 1 ] || cargo build --release -p finestra -p custode -p ponte
D="target/pacchetti/$NOME"
rm -rf "$D" "target/pacchetti/$NOME.tar.gz" "target/pacchetti/$NOME.tar.gz.sha256"
mkdir -p "$D/bin" "$D/share/applications" "$D/share/icons/hicolor/scalable/apps"
for b in regia-finestra regia-custode regia jarvis-ponte; do
  install -m 755 "$OUT/release/$b" "$D/bin/$b"
done
cp crates/finestra/risorse/icona.svg "$D/share/icons/hicolor/scalable/apps/jarvis-ccode.svg"
# Exec viene riscritto da installa.sh con il percorso vero.
cat > "$D/share/applications/jarvis-ccode.desktop" <<'Q'
[Desktop Entry]
Type=Application
Name=Jarvis CCode
Comment=Tutte le sessioni di Claude Code e Codex in una finestra
Exec=regia-finestra
Icon=jarvis-ccode
Terminal=false
Categories=Development;
StartupWMClass=regia-finestra
Q
cat > "$D/installa.sh" <<'Q'
#!/bin/sh
# Installa Jarvis CCode per questo utente: programmi in ~/.local/opt/jarvis-ccode, il comando
# `regia` in ~/.local/bin, l'icona e la voce nel menu delle applicazioni. Chiudi prima Jarvis CCode.
set -eu
QUI=$(cd "$(dirname "$0")" && pwd)
DATI="${XDG_DATA_HOME:-$HOME/.local/share}"
DEST="$HOME/.local/opt/jarvis-ccode"
if pgrep -x regia-finestra >/dev/null 2>&1; then
  echo "Jarvis CCode è aperta: chiudila e riprova" >&2; exit 1
fi
# Il custode in uso si ferma: le sessioni riprendono al prossimo avvio.
pkill -TERM -x regia-custode 2>/dev/null || true
i=0; while pgrep -x regia-custode >/dev/null 2>&1 && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done
rm -rf "$DEST.nuova"
mkdir -p "$DEST.nuova" "$HOME/.local/bin" "$DATI/applications" "$DATI/icons/hicolor/scalable/apps"
cp -R "$QUI/bin" "$DEST.nuova/"
rm -rf "$DEST.vecchia"
[ -d "$DEST" ] && mv "$DEST" "$DEST.vecchia"
mv "$DEST.nuova" "$DEST" && rm -rf "$DEST.vecchia"
ln -sf "$DEST/bin/regia" "$HOME/.local/bin/regia"
cp "$QUI/share/icons/hicolor/scalable/apps/jarvis-ccode.svg" "$DATI/icons/hicolor/scalable/apps/"
sed "s|^Exec=.*|Exec=\"$DEST/bin/regia-finestra\"|" "$QUI/share/applications/jarvis-ccode.desktop" > "$DATI/applications/jarvis-ccode.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATI/applications" 2>/dev/null || true
echo "Jarvis CCode installata in $DEST: la trovi nel menu delle applicazioni."
Q
chmod 755 "$D/installa.sh"
tar -C target/pacchetti -czf "target/pacchetti/$NOME.tar.gz" "$NOME"
( cd target/pacchetti && sha256sum "$NOME.tar.gz" > "$NOME.tar.gz.sha256" )
echo "target/pacchetti/$NOME.tar.gz"
