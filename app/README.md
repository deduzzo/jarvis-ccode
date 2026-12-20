# Jarvis CCode sul telefono

App Flutter per iOS e Android. Il nucleo (collegamento al Mac, stato, terminale) è in Rust,
nel crate `crates/telefono`, collegato con flutter_rust_bridge 2.13 attraverso cargokit
(`rust_builder/`).

## Strumenti

- Flutter 3.35.5 (`/Users/deduzzo/dev/librerie/flutter`).
- Rust con rustup e i target `aarch64-apple-ios`, `aarch64-apple-ios-sim`,
  `aarch64-linux-android`, `x86_64-linux-android`: cargokit li usa da solo.
- CocoaPods per iOS; JDK 21 per Android (`JAVA_HOME` e
  `GRADLE_OPTS=-Dorg.gradle.java.home=$JAVA_HOME`).
- `flutter_rust_bridge_codegen 2.13.0` e `cargo-expand` solo per rigenerare il ponte.

## Comandi

```sh
flutter_rust_bridge_codegen generate   # dopo ogni modifica a crates/telefono/src/api
flutter test
flutter build ios --simulator --debug
flutter build apk --debug --target-platform android-arm64
```

Il simulatore iOS è solo arm64 (`ARCHS[sdk=iphonesimulator*] = arm64`): il `lipo` di Xcode 27
non accetta più architetture insieme nel controllo di Flutter 3.35.

## Prova completa

`strumenti/prova-completa.sh ios` o `android` (dalla radice del repository): custode e ponte di
prova in `/tmp/jarvis-prova.*`, app vera su un simulatore o un emulatore dedicato creati per la
prova, foto in `docs/immagini/telefono/`. Non tocca il custode, i dati o il portachiavi
dell'utente. Su iOS usa Face ID del simulatore, su Android il PIN 1234 dell'emulatore.

Dalla Fase 2 la prova porta anche l'app in sottofondo e consegna una notifica cifrata scritta
dal ponte (`--push-su-file`): su iOS con `xcrun simctl push`, su Android con il ricevitore di
debug `ProvaPush`. Dettagli e limiti nella spec, «Prova della Fase 2».

## Notifiche vere

- iOS: estensione `ios/Notifiche` (aggiunta al progetto con `strumenti/aggiungi_estensione.rb`),
  chiave nel portachiavi condiviso `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.condivisa`.
- Android: serve `android/app/google-services.json` del progetto Firebase dell'utente (nel
  `.gitignore`); senza, l'app costruisce lo stesso e dice «notifiche Android non configurate».
- Le credenziali per mandarle (chiave APNs .p8, account di servizio FCM) si inseriscono sul Mac
  in Impostazioni → Telefono → Notifiche push. Passi completi nella spec.
