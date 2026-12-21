#!/bin/bash
# La prova completa: custode di prova in una cartella temporanea, ponte senza relay e con
# l'archivio in memoria (niente portachiavi del Mac), l'app sul simulatore iOS o sull'emulatore
# Android che si sblocca, si abbina, legge la conversazione, apre uno strumento, scrive nel
# terminale e consente un permesso. Poi va in sottofondo e il Mac apre un altro permesso.
# Il ponte scrive la notifica cifrata senza mandarla ad Apple o a Google. Lo script la consegna con
# `xcrun simctl push` o con il ricevitore di debug di Android; l'app la decifra e la consente.
# Le foto finiscono in docs/immagini/telefono/.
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

T=$(mktemp -d /tmp/jarvis-prova.XXXXXX) || exit 1
mkdir -p "$T/dati" "$T/out" "$T/diari" "$T/progetto/jarvis-demo" "$T/push" "$T/foto" || exit 1
# Anche se l'ambiente indica altre cartelle, il custode e il banco usano solo quelle di prova.
export REGIA_DATI="$T/dati" REGIA_DIARI="$T/diari"
claude="$T/casa/.claude"
echo "cartella di prova: $T"
pid_custode=""
pid_banco=""
pid_emulatore=""
pid_consegna=""

fine() {
  [ -n "$pid_banco" ] && kill "$pid_banco" 2>/dev/null
  [ -n "$pid_consegna" ] && kill "$pid_consegna" 2>/dev/null
  [ -n "$pid_custode" ] && kill -TERM "$pid_custode" 2>/dev/null && wait "$pid_custode" 2>/dev/null
  [ -n "$pid_emulatore" ] && "$adb" -s emulator-5580 emu kill >/dev/null 2>&1
  [ "$piattaforma" = ios ] && [ -n "${udid:-}" ] && xcrun simctl shutdown "$udid" >/dev/null 2>&1
}
trap fine EXIT

(cd "$qui" && cargo build -q -p custode -p ponte) || exit 1

# Il custode di prova: la sessione scrive id e segreto in un file (servono al finto hook).
# Notifiche dopo 3 secondi (20 nell'uso reale), scritte su file invece che mandate.
# HOME finta: la ricerca dei progetti guarda solo $T/casa/dev, mai le cartelle dell'utente.
mkdir -p "$T/casa/dev"
for p in jarvis-demo sito-vetrina app-ricette; do
  mkdir -p "$T/casa/dev/$p"
  echo "Progetto di prova $p per la prova completa." > "$T/casa/dev/$p/README.md"
done
HOME="$T/casa" CLAUDE_CONFIG_DIR="$claude" REGIA_PONTE_ARGOMENTI="--archivio-di-prova --relay nessuno --ritardo-notifiche 3 --push-su-file $T/push" \
  "$qui/target/debug/regia-custode" --dati "$T/dati" \
  --comando-prova "echo \"\$REGIA_SESSIONE \$REGIA_SEGRETO\" >> $T/out/segreti; PS1='\$ ' exec bash --norc" \
  > "$T/custode.log" 2>&1 &
pid_custode=$!
for _ in $(seq 50); do [ -S "$T/dati/custode.sock" ] && break; sleep 0.2; done

python3 -u "$app/strumenti/banco_mac.py" "$T/dati" "$T/out" "$claude/projects" > "$T/banco.log" 2>&1 &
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
      --predicate '(process == "Runner" AND eventMessage CONTAINS "flutter:") OR subsystem == "it.deduzzo.jarvisccode"' 2>/dev/null | grep 'flutter:\|jarvisccode')
    n=$(printf '%s\n' "$righe" | grep -c .)
    if [ "$n" -gt "$visti" ]; then
      printf '%s\n' "$righe" | tail -n +$((visti + 1))
      visti=$n
    fi
    [ -f "$T/out/finito" ] && break
  done
}
smetti_ios() { touch "$T/out/finito"; }

# L'app in sottofondo: si apre un'altra app, il banco apre il permesso, la prima notifica scritta
# dal ponte si consegna al sistema, poi l'app torna in primo piano.
in_sfondo() {
  if [ "$piattaforma" = ios ]; then
    xcrun simctl launch "$udid" com.apple.Preferences >/dev/null 2>&1
  else
    "$adb" shell am start -a android.settings.SETTINGS >/dev/null 2>&1
  fi
  touch "$T/out/sfondo"
  f=""
  # Il ponte vede il telefono scollegato quando l'app chiude il collegamento o, se il sistema la
  # sospende prima, alla scadenza della connessione: fino a tre minuti.
  for _ in $(seq 360); do
    f=$(ls "$T/push"/*.json 2>/dev/null | head -1)
    [ -n "$f" ] && break
    sleep 0.5
  done
  if [ -z "$f" ]; then echo "nessuna notifica scritta dal ponte"; return; fi
  echo "notifica scritta dal ponte: $(basename "$f")"
  if [ "$piattaforma" = ios ]; then
    xcrun simctl push "$udid" it.deduzzo.jarvisccode "$f"
  else
    blob=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["message"]["data"]["jc"])' "$f")
    collasso=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["message"]["data"]["collasso"])' "$f")
    "$adb" shell am broadcast -n it.deduzzo.jarvisccode/it.deduzzo.jarvis_ccode.ProvaPush --es jc "'$blob'" --es collasso "$collasso" >/dev/null
    sleep 2
    "$adb" shell cmd statusbar expand-notifications
    sleep 2
    scatta "$foto/android-11b-notifica-di-sistema.png" && echo "foto: android-11b-notifica-di-sistema.png"
    "$adb" shell cmd statusbar collapse
  fi
  sleep 3
  if [ "$piattaforma" = ios ]; then
    xcrun simctl launch "$udid" it.deduzzo.jarvisccode >/dev/null 2>&1
  else
    "$adb" shell am start -n it.deduzzo.jarvisccode/it.deduzzo.jarvis_ccode.MainActivity >/dev/null 2>&1
  fi
}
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
      # Android: il permesso delle notifiche lo dà lo script, prima che l'app lo chieda.
      [ "$piattaforma" = android ] && [ "$nome" = 01-sblocco ] &&
        "$adb" shell pm grant it.deduzzo.jarvisccode android.permission.POST_NOTIFICATIONS 2>/dev/null
      scatta "$T/foto/$nome.png" && [ -s "$T/foto/$nome.png" ] &&
        mv "$T/foto/$nome.png" "$foto/$piattaforma-$nome.png" &&
        touch "$T/out/foto-$nome" && echo "foto: $piattaforma-$nome.png"
      ;;
    *PROVA:sblocca*) sblocca & ;;
    *PROVA:sfondo*) in_sfondo & pid_consegna=$! ;;
    *PROVA:notifica:*) echo "notifica decifrata sul telefono: ${riga##*PROVA:notifica:}" ;;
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
# Flutter può segnalare un errore di impaginazione anche dopo «PROVA:fine».
if grep -Eq 'EXCEPTION CAUGHT|Some tests failed' "$T/flutter.log"; then esito=1; fi
# Una foto rimasta dalla prova precedente non vale come scatto di questa esecuzione.
for nome in 06-conversazione 06b-strumento-aperto 06c-caratteri-grandi; do
  [ -f "$T/out/foto-$nome" ] || { echo "foto mancante: $piattaforma-$nome.png"; esito=1; }
done

echo "--- lato Mac"
cat "$T/banco.log"
decisione=$(cat "$T/out/decisione" 2>/dev/null)
echo "decisione arrivata all'hook: ${decisione:-nessuna}"
case "$decisione" in *'"esito": "consenti"'*) ;; *) esito=1 ;; esac
decisione2=$(cat "$T/out/decisione2" 2>/dev/null)
echo "decisione dalla notifica: ${decisione2:-nessuna}"
case "$decisione2" in *'"esito": "consenti"'*) ;; *) esito=1 ;; esac
mockup=$(cat "$T/out/mockup" 2>/dev/null)
echo "risposta al mockup: ${mockup:-nessuna}"
case "$mockup" in *'"approvato"'*'"Chiara"'*) ;; *) esito=1 ;; esac
# Il contenuto delle notifiche non è mai in chiaro nei file per Apple/Google.
if grep -l "build-di-prova" "$T/push"/*.json >/dev/null 2>&1; then echo "contenuto in chiaro nella notifica!"; esito=1; fi
[ $esito = 0 ] && echo "PROVA RIUSCITA ($piattaforma)" || { echo "PROVA FALLITA ($piattaforma): log in $T"; trap - EXIT; fine; }
exit $esito
