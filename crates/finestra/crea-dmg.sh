#!/bin/zsh
# Crea target/rilasci/jarvis-ccode-X.dmg: l'app e il collegamento ad Applicazioni su uno sfondo
# con la freccia, da trascinare. Firma l'immagine se c'è un certificato Developer ID.
set -e
cd "$(dirname "$0")/../.."
APP="target/Jarvis CCode.app"
V=$(plutil -extract CFBundleShortVersionString raw -o - "$APP/Contents/Info.plist")
OUT="target/rilasci/jarvis-ccode-$V.dmg"
NOME="Jarvis CCode"
mkdir -p target/rilasci
T=$(mktemp -d)
mkdir -p "$T/dentro/.sfondo"
ditto "$APP" "$T/dentro/$NOME.app"
ln -s /Applications "$T/dentro/Applications"
cp crates/finestra/risorse/sfondo-dmg.tiff "$T/dentro/.sfondo/sfondo.tiff"
hdiutil create -quiet -srcfolder "$T/dentro" -volname "$NOME" -fs HFS+ -format UDRW -ov "$T/rw.dmg"
# Un volume con lo stesso nome già montato confonderebbe il Finder.
[ -d "/Volumes/$NOME" ] && hdiutil detach -quiet "/Volumes/$NOME" || true
DEV=$(hdiutil attach -readwrite -noverify -noautoopen "$T/rw.dmg" | awk '/Apple_HFS/{print $1}')
sleep 1
# La disposizione la scrive il Finder (.DS_Store); se non può, l'immagine resta valida ma in ordine sparso.
osascript <<A || echo "disposizione non applicata: il Finder non ha risposto" >&2
tell application "Finder"
  tell disk "$NOME"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 560}
    set o to the icon view options of container window
    set arrangement of o to not arranged
    set icon size of o to 112
    set text size of o to 13
    set background picture of o to file ".sfondo:sfondo.tiff"
    set position of item "$NOME.app" of container window to {170, 205}
    set position of item "Applications" of container window to {490, 205}
    update without registering applications
    delay 1
    close
  end tell
end tell
A
chflags hidden "/Volumes/$NOME/.sfondo" 2>/dev/null || true
sync
hdiutil detach -quiet "$DEV"
rm -f "$OUT"
hdiutil convert -quiet "$T/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$OUT"
FIRMA="${REGIA_FIRMA:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)}"
[ -n "$FIRMA" ] && codesign --force --timestamp --sign "$FIRMA" "$OUT"
rm -rf "$T"
echo "$PWD/$OUT"
