# Informativa sulla privacy – Jarvis CCode per iPhone e Android

*Ultimo aggiornamento: 21 dicembre 2026*

Jarvis CCode per il telefono è il telecomando di Jarvis CCode, l'app per Mac che coordina le tue
sessioni di Claude Code, Codex e Goose. Questa pagina spiega quali dati usa e dove vanno.

## In breve

- L'app **non ha un server suo**, non ha account, non usa pubblicità né statistiche d'uso.
- Parla **solo con il tuo Mac**, quello che hai abbinato con il QR e il codice di conferma.
- Tutto quello che passa fra telefono e Mac è **cifrato da capo a capo**.

## Che cosa passa fra telefono e Mac

Le sessioni aperte sul Mac, il testo dei loro terminali, le richieste di permesso, le schede del
coordinatore, i mockup da approvare e quello che scrivi o detti dal telefono. Quando apri una
conversazione, il Mac legge la trascrizione e invia al telefono abbinato i messaggi, gli argomenti
brevi degli strumenti e gli estratti dei risultati. L'app tiene le pagine in memoria finché la
vista è aperta. Evita di scrivere segreti nei messaggi.

Il collegamento è diretto quando possibile. Altrimenti passa da un relay (di serie quelli pubblici del progetto
iroh, oppure uno scelto da te sul Mac), che vede solo dati cifrati e non può leggerli.

## Notifiche

Quando una sessione aspetta una tua risposta e non sei al Mac, il Mac manda una notifica tramite
Apple (APNs) su iPhone o Google (Firebase Cloud Messaging) su Android. Il contenuto della notifica
è cifrato con una chiave che conoscono solo il tuo telefono e il tuo Mac: Apple e Google vedono
solo il token del dispositivo e dati illeggibili, non il testo, il tipo o il numero della notifica.

## Dati che restano sul telefono

- Le chiavi dell'abbinamento e delle notifiche, nel portachiavi sicuro del sistema (Keychain su
  iPhone, Keystore su Android).
- Le impostazioni dell'app, compresa la dimensione del testo delle conversazioni.
- Il riquadro «Ti aspettano» mostra solo un numero e un'ora.

## Permessi chiesti

- **Fotocamera**: solo per leggere il QR dell'abbinamento.
- **Face ID / impronta / codice**: per aprire l'app e confermare i permessi. La biometria è
  gestita dal sistema: l'app non vede né conserva impronte o volti.
- **Microfono e riconoscimento vocale** (facoltativi): per dettare. Il riconoscimento usa il
  servizio vocale del sistema operativo.
- **Notifiche**: per avvisarti quando una sessione ti aspetta.

## Condivisione e conservazione

Nessun dato viene venduto, condiviso con terzi o usato per profilarti. Togliendo l'abbinamento
(«Dimentica» sul telefono, «Revoca» sul Mac) o disinstallando l'app, le chiavi sul telefono
vengono cancellate.

## Contatti

Domande o segnalazioni: apri una issue su
[github.com/deduzzo/jarvis-ccode](https://github.com/deduzzo/jarvis-ccode/issues).

---

# Privacy policy – Jarvis CCode for iPhone and Android

The app has no server of its own, no accounts, no ads and no analytics. It talks only to the Mac
you paired with a QR code, over an end-to-end encrypted connection (direct, or through an iroh
relay that only sees encrypted data). Notifications go through Apple APNs or Google FCM with an
encrypted payload only your phone and Mac can read. Keys stay in the system Keychain/Keystore.
Camera is used only to scan the pairing QR; biometrics are handled by the OS; microphone and
speech recognition are optional, for dictation. No data is sold or shared. Contact: GitHub issues
at github.com/deduzzo/jarvis-ccode.
