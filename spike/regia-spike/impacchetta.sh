#!/bin/zsh
# Crea «Regia Spike.app» attorno all'eseguibile della prova: macOS concede i
# permessi (schermo, accessibilità) alle app con un identificativo, non ai binari nudi.
set -e
cd "$(dirname "$0")"
A="target/Regia Spike.app"
rm -rf "$A"
mkdir -p "$A/Contents/MacOS"
cp "target/release/${1:-regia-spike}" "$A/Contents/MacOS/regia-spike"
cat > "$A/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>it.deduzzo.regia-spike</string>
<key>CFBundleName</key><string>Regia Spike</string>
<key>CFBundleExecutable</key><string>regia-spike</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$A" 2>/dev/null
echo "$PWD/$A"
