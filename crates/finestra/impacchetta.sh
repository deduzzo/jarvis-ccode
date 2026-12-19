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
mkdir -p "$A/Contents/MacOS"
cp target/release/regia-finestra target/release/regia-custode target/release/regia "$A/Contents/MacOS/"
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
</dict></plist>
P
codesign --force --sign - "$A" 2>/dev/null
echo "$PWD/$A"
