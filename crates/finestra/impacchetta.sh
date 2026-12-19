#!/bin/zsh
# Crea target/Jarvis CCode.app con la finestra, il custode e il comando `regia`.
# I programmi dentro l'app tengono i nomi interni (regia-finestra, regia-custode, regia).
# macOS concede i permessi alle app con un identificativo, non ai binari nudi.
set -e
cd "$(dirname "$0")/../.."
cargo build --release -p finestra -p custode
A="target/Jarvis CCode.app"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf "$A"
mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
cp target/release/regia-finestra target/release/regia-custode target/release/regia "$A/Contents/MacOS/"
cp crates/finestra/risorse/icona.icns "$A/Contents/Resources/icona.icns"
cat > "$A/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>it.deduzzo.jarvis-ccode</string>
<key>CFBundleName</key><string>Jarvis CCode</string>
<key>CFBundleExecutable</key><string>regia-finestra</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$V</string>
<key>CFBundleShortVersionString</key><string>$V</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>CFBundleIconFile</key><string>icona</string>
<key>CFBundleDisplayName</key><string>Jarvis CCode</string>
<key>NSMicrophoneUsageDescription</key><string>Per la dettatura nelle sessioni (⌃⌥D).</string>
</dict></plist>
P
# Con un certificato Developer ID (o REGIA_FIRMA) si firma per la distribuzione, col runtime
# protetto che la notarizzazione chiede; senza, firma locale come prima.
FIRMA="${REGIA_FIRMA:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)}"
if [ -n "$FIRMA" ]; then
  for b in regia-custode regia regia-finestra; do
    codesign --force --timestamp --options runtime --entitlements crates/finestra/risorse/diritti.plist --sign "$FIRMA" "$A/Contents/MacOS/$b"
  done
  codesign --force --timestamp --options runtime --entitlements crates/finestra/risorse/diritti.plist --sign "$FIRMA" "$A"
  codesign --verify --deep --strict "$A"
  echo "firmata con: $FIRMA" >&2
else
  codesign --force --sign - "$A" 2>/dev/null
  echo "firma locale (nessun certificato Developer ID nel portachiavi)" >&2
fi
echo "$PWD/$A"
