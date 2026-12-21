# Vista «Conversazione» nell'app del telefono

## Perché
L'app (Android e iPhone, Flutter in `app/`) mostra il terminale di ogni sessione: sul telefono il testo è minuscolo e poco usabile. L'utente vuole un'interfaccia interattiva, strutturata e accessibile, simile all'app Claude per Android.

## Cosa (approvato dall'utente)
- Aprendo una sessione si vede la **Conversazione** (predefinita); il terminale resta nel menu «⋯».
- **Messaggi a bolle**: utente e agente, testo dell'agente in Markdown (elenchi, codice con scorrimento orizzontale, grassetto, link non cliccabili automaticamente).
- **Strumenti** in una riga compatta («▸ Bash: cargo test ✓», «▸ Modifica: auth_test.rs»), espandibile al tocco per vedere comando/argomenti e un estratto del risultato (troncato).
- **Permessi e domande aperti** come schede nella conversazione con pulsanti grandi (riusano le richieste esistenti: RispondiPermesso, RispondiDomanda, ConsentiLetto…), con le stesse regole di livello del dispositivo.
- **In basso**: stato della sessione (al lavoro / aspetta un prompt / richiesta aperta) e campo di testo con invio e dettatura esistente. L'invio usa le richieste già previste per scrivere un prompt (livello Completo), rispettando le regole: per id, testo e Invio separati, mai con una richiesta aperta o stato sconosciuto.
- **Accessibilità**: il testo segue la scala dei caratteri di sistema, più A−/A+ nell'app (salvati); semantica per TalkBack/VoiceOver su ogni messaggio e scheda; bersagli tattili ≥ 48 dp; contrasto alto (WCAG AA); niente informazioni affidate solo al colore.
- Aggiornamento in tempo reale mentre l'agente lavora (nuovi messaggi in coda, scorrimento automatico solo se si è in fondo).

## Come (deciso)
- Il **custode** legge il file della conversazione della sessione (Claude: il `transcript_path` JSONL già noto dagli hook; Codex: il rollout JSONL della sessione; Goose: il suo file di sessione se leggibile, altrimenti la conversazione resta non disponibile e l'app propone il terminale) e lo converte in una lista di messaggi strutturati (ruolo, testo, strumento con nome/argomenti brevi/esito/estratto). Il telefono non legge mai file.
- Nuove richiesta/evento del protocollo, sola lettura (livello Osserva) per leggere la conversazione e riceverne gli aggiornamenti, con limite di messaggi e di byte per risposta e paginazione all'indietro. Il filtro del ponte (`crates/ponte/src/filtro.rs`) va aggiornato nel `match` esaustivo.
- I contenuti passano dal canale cifrato esistente; nessun dato nuovo lascia il Mac oltre al ponte abbinato. Niente segreti: gli estratti dei risultati degli strumenti sono troncati e non includono variabili d'ambiente.
- Il coordinatore, che ha già una chat (`UltimeRisposte`), può passare alla stessa vista.

## Vincoli
- Flutter già installato in /Users/deduzzo/dev/librerie/flutter (3.35.5): non aggiornarlo.
- Prove: Rust con cartelle temporanee (REGIA_DATI, REGIA_DIARI, `--dati`); Flutter con `flutter test` e prove di widget (anche con scala caratteri 2.0 e semantica).
- Voce in CHANGELOG `### Novità`; guida aggiornata.
