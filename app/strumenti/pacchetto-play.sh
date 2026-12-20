#!/bin/zsh
# Prepara il pacchetto per il Play Store (app/build/app/outputs/bundle/release/app-release.aab),
# firmato con la chiave definitiva di ~/.jarvis-ccode-firma. La password si legge dal portachiavi
# (voce «jarvis-ccode-android-firma») e passa a Gradle solo nell'ambiente: mai su disco né a video.
# Uso: app/strumenti/pacchetto-play.sh [numero-build]   (predefinito: data e ora, sempre crescente)
set -euo pipefail
cd "${0:A:h}/.."
CHIAVE="$HOME/.jarvis-ccode-firma/jarvis-ccode-upload.jks"
[[ -f "$CHIAVE" ]] || { echo "manca la chiave $CHIAVE"; exit 1; }
[[ -f android/app/google-services.json ]] || { echo "manca android/app/google-services.json: senza, le notifiche Android non funzionano"; exit 1; }
export JARVIS_FIRMA_PASSWORD="$(security find-generic-password -a "$USER" -s jarvis-ccode-android-firma -w)"
export JAVA_HOME="${JAVA_HOME:-$HOME/Library/Java/JavaVirtualMachines/jbr-21.0.11/Contents/Home}"
export GRADLE_OPTS="-Dorg.gradle.java.home=$JAVA_HOME"
NUMERO="${1:-$(date +%y%m%d%H)}"
VERSIONE="$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)"
flutter build appbundle --release --build-name "$VERSIONE" --build-number "$NUMERO"
AAB=build/app/outputs/bundle/release/app-release.aab
"$JAVA_HOME/bin/jarsigner" -verify "$AAB" >/dev/null && echo "firmato: $AAB (versione $VERSIONE, build $NUMERO)"
"$JAVA_HOME/bin/keytool" -printcert -jarfile "$AAB" | grep -m1 "Proprietario\|Owner"
