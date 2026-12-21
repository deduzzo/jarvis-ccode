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
strumenti/crea-icone.sh                # rifà le icone da quella del Mac
```

Il simulatore iOS è solo arm64 (`ARCHS[sdk=iphonesimulator*] = arm64`): il `lipo` di Xcode 27
non accetta più architetture insieme nel controllo di Flutter 3.35.

## Prova completa

Dalla radice del repository esegui `app/strumenti/prova-completa.sh android` o
`app/strumenti/prova-completa.sh ios`. La prova avvia il custode e il ponte in
`/tmp/jarvis-prova.*` e salva le foto in `docs/immagini/telefono/`. Non tocca il custode, i dati
o il portachiavi dell'utente. Su iOS usa Face ID del simulatore dedicato, su Android il PIN 1234
dell'emulatore di prova.

La sessione `jarvis-demo` si apre in **Conversazione** con una trascrizione Claude JSONL di
esempio. La prova verifica i messaggi, apre la riga di uno strumento e controlla la scheda del
permesso per `npm test`. Poi apre **⋯ → Terminale**, verifica che `echo ciao` scriva «ciao»
e torna all'elenco per concedere il permesso.

- **Android** · [Conversazione](../docs/immagini/telefono/android-06-conversazione.png) · [Strumento aperto](../docs/immagini/telefono/android-06b-strumento-aperto.png) · [Caratteri grandi (scala 2,0)](../docs/immagini/telefono/android-06c-caratteri-grandi.png)
- **iOS** · [Conversazione](../docs/immagini/telefono/ios-06-conversazione.png) · [Strumento aperto](../docs/immagini/telefono/ios-06b-strumento-aperto.png) · [Caratteri grandi (scala 2,0)](../docs/immagini/telefono/ios-06c-caratteri-grandi.png)

Dalla Fase 2 la prova porta anche l'app in sottofondo e consegna una notifica cifrata scritta
dal ponte (`--push-su-file`): su iOS con `xcrun simctl push`, su Android con il ricevitore di
debug `ProvaPush`. Dettagli e limiti nella spec, «Prova della Fase 2».

Dalla Fase 3 il banco del Mac apre anche un mockup con due varianti servite da un server su
`127.0.0.1`: l'app le guarda nella vista web attraverso il ponte e approva la seconda; la prova
controlla che la risposta arrivi alla sessione. Vedi «Prova della Fase 3».

## Notifiche vere

- iOS: estensione `ios/Notifiche` (aggiunta al progetto con `strumenti/aggiungi_estensione.rb`),
  chiavi (una per Mac, 32 byte ciascuna) nel portachiavi condiviso
  `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.condivisa`.
- Android: serve `android/app/google-services.json` del progetto Firebase dell'utente (nel
  `.gitignore`); senza, l'app costruisce lo stesso e dice «notifiche Android non configurate».
- Le credenziali per mandarle (chiave APNs .p8, account di servizio FCM) si inseriscono sul Mac
  in Impostazioni → Telefono → Notifiche push. Passi completi nella spec.

## Riquadro e Live Activity

- iOS: estensione `ios/Riquadro` (widget e Live Activity, aggiunta con
  `strumenti/aggiungi_riquadro.rb`); il numero delle attese sta nel gruppo del portachiavi
  `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.riquadro`, separato dalle chiavi delle notifiche.
  Serve l'identificativo `it.deduzzo.jarvisccode.Riquadro` e il team scelto anche per quel
  target.
- Android: `WidgetAttese` (ricevitore nel manifest, `res/xml/widget_attese.xml`).
- Solo il numero e l'ora: mai nomi o comandi. Si aggiornano ad app aperta e collegata.
