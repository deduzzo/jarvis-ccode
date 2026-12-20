#!/bin/bash
# La prova completa della Fase 1: custode di prova in una cartella temporanea, ponte senza relay
# e con l'archivio in memoria (niente portachiavi del Mac), l'app sul simulatore iOS o
# sull'emulatore Android che si sblocca, si abbina, apre una sessione, scrive nel terminale e
# consente un permesso. Le foto finiscono in docs/immagini/telefono/.
#
# uso: app/strumenti/prova-completa.sh ios|android
#
# Non tocca il custode, le impostazioni o il portachiavi dell'utente; usa un simulatore e un
# emulatore suoi («Jarvis CCode prova», «Jarvis_CCode_prova»), creati se mancano.
set -u
piattaforma=${1:?uso: prova-completa.sh ios|android}
qui=$(cd "$(dirname "$0")/../.." && pwd)
app="$qui/app"
foto="$qui/docs/immagini/telefono"
export PATH="/Users/deduzzo/dev/librerie/flutter/bin:$HOME/.cargo/bin:$PATH"
sdk="$HOME/Library/Android/sdk"
adb="$sdk/platform-tools/adb"
mkdir -p "$foto"

T=$(mktemp -d /tmp/jarvis-prova.XXXXXX)
mkdir -p "$T/dati" "$T/out" "$T/diari" "$T/progetto/jarvis-demo"
# I diari del custode e del ponte di prova restano qui, mai in quelli dell'utente.
export REGIA_DIARI="$T/diari"
echo "cartella di prova: $T"
pid_custode=""
pid_banco=""
pid_emulatore=""

fine() {
  [ -n "$pid_banco" ] && kill "$pid_banco" 2>/dev/null
  [ -n "$pid_custode" ] && kill -TERM "$pid_custode" 2>/dev/null && wait "$pid_custode" 2>/dev/null
  [ -n "$pid_emulatore" ] && "$adb" -s emulator-5580 emu kill >/dev/null 2>&1
  [ "$piattaforma" = ios ] && [ -n "${udid:-}" ] && xcrun simctl shutdown "$udid" >/dev/null 2>&1
}
trap fine EXIT

(cd "$qui" && cargo build -q -p custode -p ponte) || exit 1

# Il custode di prova: la sessione scrive id e segreto in un file (servono al finto hook).
REGIA_PONTE_ARGOMENTI="--archivio-di-prova --relay nessuno" \
  "$qui/target/debug/regia-custode" --dati "$T/dati" \
  --comando-prova "echo \"\$REGIA_SESSIONE \$REGIA_SEGRETO\" >> $T/out/segreti; PS1='\$ ' exec bash --norc" \
  > "$T/custode.log" 2>&1 &
pid_custode=$!
for _ in $(seq 50); do [ -S "$T/dati/custode.sock" ] && break; sleep 0.2; done

python3 -u "$app/strumenti/banco_mac.py" "$T/dati" "$T/out" > "$T/banco.log" 2>&1 &
pid_banco=$!
for _ in $(seq 100); do [ -s "$T/out/url" ] && break; sleep 0.2; done
url=$(cat "$T/out/url" 2>/dev/null) || { echo "nessun QR"; cat "$T/banco.log"; exit 1; }
echo "indirizzo: $url"

case "$piattaforma" in
ios)
  udid=$(xcrun simctl list devices | grep "Jarvis CCode prova (" | head -1 | sed -E 's/.*\(([0-9A-F-]{36})\).*/\1/')
  if [ -z "$udid" ]; then
    udid=$(xcrun simctl create "Jarvis CCode prova" com.apple.CoreSimulator.SimDeviceType.iPhone-16-Pro com.apple.CoreSimulator.SimRuntime.iOS-18-6)
  fi
  avvia_simulatore() {
    xcrun simctl boot "$udid" 2>/dev/null
    xcrun simctl bootstatus "$udid" -b >/dev/null
    # Face ID iscritto nel simulatore.
    xcrun simctl spawn "$udid" notifyutil -s com.apple.BiometricKit.enrollmentChanged 1
    xcrun simctl spawn "$udid" notifyutil -p com.apple.BiometricKit.enrollmentChanged
  }
  avvia_simulatore
  dispositivo=$udid
  scatta() { xcrun simctl io "$udid" screenshot "$1" >/dev/null 2>&1; }
  sblocca() { sleep 2; xcrun simctl spawn "$udid" notifyutil -p com.apple.BiometricKit_Sim.pearl.match; }
  ;;
android)
  if [ ! -d "$HOME/.android/avd/Jarvis_CCode_prova.avd" ]; then
    echo no | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd -n Jarvis_CCode_prova \
      -k "system-images;android-36;google_apis_playstore;arm64-v8a" -d medium_phone >/dev/null
  fi
  "$sdk/emulator/emulator" -avd Jarvis_CCode_prova -port 5580 -no-audio -no-boot-anim -no-snapshot-save > "$T/emulatore.log" 2>&1 &
  pid_emulatore=$!
  export ANDROID_SERIAL=emulator-5580
  "$adb" wait-for-device
  until [ "$("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do sleep 2; done
  # Un PIN sul telefono di prova: l'app si sblocca con il codice del telefono.
  "$adb" shell locksettings set-pin 1234 >/dev/null 2>&1
  "$adb" shell svc power stayon true
  "$adb" shell input keyevent KEYCODE_WAKEUP
  "$adb" shell wm dismiss-keyguard
  sleep 1
  "$adb" shell input text 1234; "$adb" shell input keyevent 66
  dispositivo=emulator-5580
  scatta() { "$adb" exec-out screencap -p > "$1"; }
  sblocca() { sleep 3; "$adb" shell input text 1234; "$adb" shell input keyevent 66; }
  J=/Users/deduzzo/Library/Java/JavaVirtualMachines/jbr-21.0.11/Contents/Home
  export JAVA_HOME=$J GRADLE_OPTS="-Dorg.gradle.java.home=$J"
  ;;
esac

esito=1
cd "$app"
definizioni=(--dart-define=URL="$url" --dart-define=CARTELLA="$T/progetto/jarvis-demo")

# iOS: `flutter test` disinstalla e reinstalla l'app, e così si perde il permesso di Face ID.
# Si costruisce la prova come app, si installa, si dà il permesso nel database privacy di QUESTO
# simulatore (a simulatore spento), poi si lancia e si legge la sua uscita.
esegui_ios() {
  flutter build ios --simulator --debug -t integration_test/prova_completa_test.dart "${definizioni[@]}" > "$T/build.log" 2>&1 ||
    { echo "costruzione fallita: $T/build.log"; return; }
  xcrun simctl uninstall "$udid" it.deduzzo.jarvisccode 2>/dev/null
  xcrun simctl install "$udid" build/ios/iphonesimulator/Runner.app
  xcrun simctl shutdown "$udid"
  sqlite3 "$HOME/Library/Developer/CoreSimulator/Devices/$udid/data/Library/TCC/TCC.db" \
    "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version) VALUES ('kTCCServiceFaceID', 'it.deduzzo.jarvisccode', 0, 2, 2, 1);"
  avvia_simulatore
  # Le stampe di Flutter su iOS vanno nel registro di sistema. `log stream` le trattiene finché
  # non riempie un blocco, così si rilegge il registro ogni secondo e si passano le righe nuove.
  inizio=$(date '+%Y-%m-%d %H:%M:%S')
  # Appena acceso, SpringBoard può rifiutare l'avvio: si riprova.
  for _ in $(seq 30); do
    xcrun simctl launch --terminate-running-process "$udid" it.deduzzo.jarvisccode >/dev/null 2>&1 && break
    sleep 2
  done
  visti=0
  for _ in $(seq 480); do
    sleep 1
    righe=$(xcrun simctl spawn "$udid" log show --start "$inizio" --style compact \
      --predicate 'process == "Runner" AND eventMessage CONTAINS "flutter:"' 2>/dev/null | grep 'flutter:')
    n=$(printf '%s\n' "$righe" | grep -c .)
    if [ "$n" -gt "$visti" ]; then
      printf '%s\n' "$righe" | tail -n +$((visti + 1))
      visti=$n
    fi
    [ -f "$T/out/finito" ] && break
  done
}
smetti_ios() { touch "$T/out/finito"; }
smetti_android() { :; }

esegui_android() {
  flutter test integration_test/prova_completa_test.dart -d "$dispositivo" "${definizioni[@]}"
}

esegui_"$piattaforma" 2>&1 |
  while IFS= read -r riga; do
    riga=${riga//$'\r'/}
    echo "$riga" >> "$T/flutter.log"
    case "$riga" in
    *PROVA:foto:*)
      nome=${riga##*PROVA:foto:}
      scatta "$foto/$piattaforma-$nome.png" && echo "foto: $piattaforma-$nome.png"
      ;;
    *PROVA:sblocca*) sblocca & ;;
    *PROVA:fine*)
      echo "app: fine della prova"
      touch "$T/out/passata"
      [ "$piattaforma" = ios ] && { sleep 1; xcrun simctl terminate "$udid" it.deduzzo.jarvisccode; smetti_ios; }
      ;;
    *"EXCEPTION CAUGHT"*)
      echo "$riga"
      eccezione=25
      [ "$piattaforma" = ios ] && (sleep 5; xcrun simctl terminate "$udid" it.deduzzo.jarvisccode; smetti_ios) &
      ;;
    *"All tests passed"* | *"Some tests failed"*) echo "$riga"; [ "$piattaforma" = ios ] && smetti_ios ;;
    *"Expected:"* | *"Actual:"* | *"non arriva"* | *"The following"*) echo "$riga" ;;
    *) [ "${eccezione:-0}" -gt 0 ] && echo "$riga" ;;
    esac
    # Le righe che seguono un'eccezione dicono che cosa è successo: si mostrano tutte.
    [ "${eccezione:-0}" -gt 0 ] && eccezione=$((eccezione - 1))
  done
[ -f "$T/out/passata" ] && esito=0

echo "--- lato Mac"
cat "$T/banco.log"
decisione=$(cat "$T/out/decisione" 2>/dev/null)
echo "decisione arrivata all'hook: ${decisione:-nessuna}"
case "$decisione" in *'"esito": "consenti"'*) ;; *) esito=1 ;; esac
[ $esito = 0 ] && echo "PROVA RIUSCITA ($piattaforma)" || { echo "PROVA FALLITA ($piattaforma): log in $T"; trap - EXIT; fine; }
exit $esito
