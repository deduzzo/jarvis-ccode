# Decisioni prese

Registro delle decisioni aperte della specifica (docs/spec-regia.md), man mano che vengono chiuse.

| Data | Decisione | Scelta |
| --- | --- | --- |
| 2026-12-18 | Istanze e mockup solo sul Mac o anche sui server? | Solo sul Mac per ora. Il protocollo del socket del demone va pensato per aggiungere in futuro un demone per server e un tunnel per i mockup. |
| 2026-12-18 | Che forma ha l'interfaccia? | Mosaico di terminali veri a tutto schermo, con dimensione dinamica in base al bisogno (variante A, «pesato»). Deve reggere 30 istanze. |
| 2026-12-18 | Che cosa succede al terminale in cui si scrive? | Non cambia mai dimensione né posizione mentre si scrive o si interagisce; le altre tessere si ridispongono attorno. Rientra nel mosaico quando l'invio è completato. |
| 2026-12-18 | Come si riconoscono le istanze? | Ogni terminale ha un titolo con nome dell'istanza e percorso, più i badge. I tag li assegna il coordinatore («standby», «in produzione», tema del lavoro) e si filtrano da un elenco di badge accanto al prompt. |
| 2026-12-18 | Dove sta il coordinatore? | In basso, con il prompt e i suggerimenti. È proattivo: segue le istanze e dà consigli. |
| 2026-12-18 | Come si mostrano i mockup? | In una finestra sovrapposta agganciata all'istanza, non come tessera del mosaico. Un clic fuori la chiude senza rispondere e l'istanza resta segnalata come «mockup da vedere». |
| 2026-12-18 | Con che cosa si scrive l'app? | Tutto in Rust, interfaccia compresa (sostituisce Swift e AppKit della specifica). Priorità: memoria e velocità. |
| 2026-12-18 | Temi | Temi e colori personalizzabili, sul modello di Oh My Zsh. |
| 2026-12-18 | Con che cosa si disegna l'interfaccia? | GPUI, il motore grafico di Zed, con `alacritty_terminal` per i terminali. Si parte da una prova tecnica usa e getta; se la vista web per i mockup non si incorpora, si ripiega su `winit` e `wgpu`. |
| 2026-12-18 | Istanze che si parlano | Un'istanza può chiedere di aprire o interpellare l'istanza di un altro progetto, sempre con conferma dell'utente. Ogni istanza lavora solo nel suo progetto. Le due in discussione si affiancano nel mosaico con un'animazione che mostra chi aspetta chi. |
| 2026-12-18 | Effetto retrò | Opzione configurabile sul modello di cool-retro-term (scanline, bagliore, rumore, sfarfallio, riga luminosa, sfasamento RGB, vignetta), applicabile a tutti i terminali o solo a quello attivo. |
| 2026-12-18 | Risorse e coordinatore | Le risorse stanno in una striscia sottile in fondo, non in una card. Il coordinatore ha l'aspetto di un terminale semplice. |
| 2026-12-18 | Discussioni multiple | Possono esserci più discussioni insieme, e un'istanza può interpellarne più di una: il gruppo si affianca con chi chiede al centro. |
| 2026-12-18 | Titolo dei terminali | Il nome della cartella (parte finale del percorso), non il titolo dato da Claude. |
| 2026-12-18 | Effetti retrò: codice | Riscritti da zero in un solo passaggio shader, usando i 14 profili di cool-retro-term come valori. Niente codice GPL: licenza libera. Spenti sulle tessere in standby e a frequenza ridotta sulle tessere piccole. |
| 2026-12-18 | File mostrati dalle istanze | Un clic su un percorso nel terminale apre in una finestra sovrapposta un editor leggero in Rust, con copia e incolla. Le immagini si aprono in anteprima. |
| 2026-12-18 | Comandi mostrati dalle istanze | Un clic su un comando apre in una finestra sovrapposta un terminale nuovo, senza Claude, con il comando già lanciato. Le password le inserisce l'utente in modo interattivo. |
| 2026-12-18 | Card «Da fare» | In basso a destra una card del coordinatore con consigli, cose da fare e stato delle istanze; un clic su una voce apre l'istanza. Il coordinatore mostra il suo consiglio anche dentro il terminale dell'istanza. |
| 2026-12-18 | Esito della prova tecnica | GPUI 0.3.0 + `alacritty_terminal` 0.26.0 confermati: 30 terminali veri in 144 MB e 0% di processore a riposo. Niente ripiego su `winit` + `wgpu`. |
| 2026-12-18 | Prompt alle sessioni | Regia apre lei le sessioni e scrive i prompt nel loro terminale; testo e Invio vanno mandati separati, altrimenti Claude Code li tratta come un incolla. |
| 2026-12-18 | Permessi | Le richieste di permesso arrivano a Regia dall'hook `PermissionRequest`, che può rispondere al posto del dialogo nel terminale. La decisione resta dell'utente. |
| 2026-12-18 | Mockup | Vista web di macOS (`WKWebView`) incorporata con `NativeView` di GPUI. |
| 2026-12-18 | Editor dei file | Componente editor di `gpui-component` 1.0.0 (compila con GPUI 0.3.0; evidenziazione, ricerca e diff inclusi), da provare in uso. |
| 2026-12-18 | Memoria | Il peso è nei server MCP (circa 530 MB per sessione contro 250 MB di `claude`): priorità a standby e server MCP condivisi. |
| 2026-12-19 | Dove si risponde ai permessi | In entrambi i modi: dialogo originale nel terminale, più pulsanti rapidi nella card «Da fare». |
| 2026-12-19 | Processi | Custode separato che possiede terminali e sessioni, comandabile dal coordinatore tramite un'interfaccia aperta (MCP e comando `regia`), così il coordinatore può essere anche un altro modello, per esempio ChatGPT. Sostituisce il processo unico. |
| 2026-12-19 | Comandi cliccabili | Il terminale libero si apre con il comando scritto; parte con Invio. Sostituisce «comando già lanciato». |
| 2026-12-19 | Riassunti e compiti | Li tiene aggiornati il coordinatore. |
| 2026-12-19 | Iniziativa del coordinatore | Autonomo sulle cose sicure: riassunti, tag, standby e ripresa. Prompt alle sessioni e nuove sessioni in scrittura richiedono un clic. |
| 2026-12-19 | Sessioni per cartella | Una sola in lettura e scrittura; quelle in più, aperte dal coordinatore, in sola lettura. |
| 2026-12-19 | Confine tra progetti | Regole di Claude Code che negano le modifiche fuori dalla cartella. |
| 2026-12-19 | Conferme nelle discussioni | Una per discussione. |
| 2026-12-19 | Documento di progetto | `docs/2026-12-19-regia-progetto.md` sostituisce `docs/spec-regia.md`. |
| 2026-12-19 | Primo piano | La tessera attiva si solleva: sborda di 6 pt, superficie più chiara, ombra con luce dall'alto a sinistra, le altre arretrano all'80%. Animazione di 220 ms, spenta da «Riduci il movimento». |
| 2026-12-19 | Dimensione dei caratteri | Automatica: il mosaico dipende da numero di terminali e finestra, il primo piano dalla sua larghezza. Fattore di ingrandimento (60–250%) e dimensione minima nelle impostazioni; in alternativa dimensione fissa. |
| 2026-12-19 | Impostazioni | Pannello con Cmd+, (menu dell'app), sezioni Accessibilità e Generali, salvate in `~/Library/Application Support/Regia/impostazioni.json`. Cmd+ e Cmd− regolano la dimensione ovunque. |
| 2026-12-19 | Esiti della tappa 0 | Cinque prove confermate, 30 sessioni vere non provate (stima tra ≈ 8 e ≈ 14 GB con i server MCP attuali). Esiti in `docs/prove/tappa-0.md`. |
| 2026-12-19 | Custode separato | Confermato: possiede i terminali, la finestra può chiudersi e riagganciarsi. I requisiti di robustezza della revisione sono nella sezione 5 delle prove. |
| 2026-12-19 | Misura della memoria | Impronta fisica (`footprint`) per i processi di Regia e di `claude`; RSS sommato per i figli. |
| 2026-12-19 | Permessi nei due modi | Dialogo nel terminale e pulsante rapido attivi insieme, vale la prima risposta; attesa dell'hook più lunga di 8 s; domande anche dalla scheda. |
| 2026-12-19 | Memoria di una sessione | Impronta ≈ 455 MB (85 `claude` + ≈ 370 server MCP), ≈ 270 MB recuperati all'uscita; sostituisce i 775 MB misurati come RSS. |
| 2026-12-19 | Prova con 30 sessioni | Rimandata all'inizio della tappa 2, quando standby e server MCP condivisi esistono. |
| 2026-12-19 | Esiti della tappa 1 | Mosaico con dieci sessioni vere funzionante; tre difetti trovati e corretti. Esiti e misure in `docs/prove/tappa-1.md`. |
| 2026-12-19 | Ripresa delle sessioni | `--resume` solo se la conversazione è salvata in `~/.claude/projects`; altrimenti `--session-id` con lo stesso uuid. |
| 2026-12-19 | Arresto del custode | SIGTERM, SIGINT, SIGHUP chiudono le sessioni e aspettano fino a 3 s prima di uscire. La finestra riavvia un custode caduto. |
| 2026-12-19 | Nome della finestra | L'eseguibile è `regia-finestra`: il disco di macOS non distingue `Regia` da `regia`. |
| 2026-12-19 | Barra del titolo | Ogni sessione mostra i sottoagenti attivi («s01 (+3)»), CPU e memoria in tempo reale (icone attive con il valore) e un'icona se usa container Docker. |
| 2026-12-19 | Agenti e processi appesi | Il coordinatore li cerca periodicamente ma non li chiude direttamente: chiede alla sessione di chiuderli e verifica che siano spariti. |
| 2026-12-20 | Peso di «aspetta un prompt» | 7, poco meno di una richiesta o domanda (8), pari alla tessera in cui si scrive. Chi è in una discussione confermata pesa almeno 4 (la discussione occupa 4 per membro); vale sempre lo stato più urgente. |
| 2026-12-20 | Sessioni per cartella anche quando apre l'utente | Vale la stessa regola del coordinatore: una sola sessione in scrittura per cartella. Una seconda apertura dall'utente (⌘N, ricerca, primo avvio, telefono, profili) porta in vista quella che c'è, riprendendola dalla pila o dallo standby, con un messaggio; la sola lettura si chiede esplicitamente (⌘↩ nella ricerca, `ApriSolaLettura`) e si apre accanto. |
| 2026-12-20 | Soglie degli avvisi fissi | Contesto alto all'85% del contesto della sessione, letto dalla trascrizione indicata dagli hook (Claude Code: uso dei token dell'ultima risposta; Codex: `token_count` con la dimensione del modello). Sessione bloccata dopo 10 minuti in produzione senza eventi degli hook né cambi di stato: l'output del terminale non conta, perché l'indicatore di Claude Code si muove anche da fermo. Costanti `CONTESTO_ALTO_PCT` e `BLOCCATA_DOPO` in `custode/src/allarmi.rs`, non ancora nelle impostazioni. Avviso nella tessera (`Evento::Attenzione`) e al coordinatore come fatto importante. |
| 2026-12-20 | Direttive alle sessioni locali | Deviazione voluta dalla regola «scrivere un prompt richiede un clic»: con `dai_direttiva` il coordinatore scrive il prompt successivo nelle sessioni locali (modello di Unsloth Studio o profilo locale) senza aspettare l'utente. Vale solo per le sessioni marcate «locale», che l'utente ha aperto con un sì esplicito; solo quando la sessione aspetta un prompt e non ha richieste aperte; i permessi restano sempre all'utente. Motivo: un modello locale va guidato passo per passo e verificato a ogni turno, e un clic per ogni passo renderebbe inutili queste sessioni. |
| 2026-12-20 | Endpoint di rete del ponte | Deviazione voluta dal vincolo «nessun servizio esposto in rete»: il ponte del telefono apre un endpoint iroh (QUIC cifrato, diretto o tramite relay). È spento di serie e si accende solo dalle Impostazioni; accetta solo telefoni abbinati col QR e confermati sul Mac, con chiavi per dispositivo, livelli di permesso, freno delle richieste e revoca immediata. Il custode resta su socket locali dell'utente: il ponte è un suo cliente come la finestra. |
| 2026-12-20 | `/voice` e impostazioni globali | Deviazione voluta da «hook per sessione senza toccare le impostazioni globali»: la voce del coordinatore e la dettatura usano `/voice` e `/voice call` di Claude Code, che ricordano la scelta nelle impostazioni globali di Claude Code dell'utente, non in quelle della sessione. Jarvis CCode non scrive quei file: è il comando di Claude Code a farlo, e solo quando l'utente accende la voce. |
| 2026-12-20 | App del telefono in Flutter | Deviazione voluta da «tutto in Rust»: l'interfaccia del telefono è in Flutter/Dart, perché serve un'app nativa per iOS e Android con fotocamera, biometria, notifiche, riquadri e Live Activity. Il nucleo (collegamento iroh, protocollo, cifratura, chiavi) resta in Rust nel crate `telefono`, usato dall'app tramite `flutter_rust_bridge`. |
| 2026-12-20 | Server MCP condivisi tra sessioni | Scartati dall'utente («Niente condivisione»): ogni sessione tiene i suoi server MCP. La memoria per 30 sessioni la libera lo standby (30 sessioni in 14 GB, `docs/prove/tappa-2-misura.md`). |
| 2026-12-20 | Pulizia Docker con il progetto Compose | Al posto dell'etichetta `regia.session` del progetto, ogni sessione riceve `COMPOSE_PROJECT_NAME=regia-<id>` e la pulizia cerca l'etichetta `com.docker.compose.project` che Docker Compose mette da sé su container, reti e volumi. Basta perché: l'etichetta la scrive Compose senza che Jarvis CCode tocchi i comandi della sessione; il nome `regia-<numero>` si riconosce in modo esatto; si propongono solo i residui di sessioni né aperte né in standby, ricontrollati subito prima della rimozione, solo sul Docker locale e con la conferma dell'utente. Quello che una sessione avvia con `docker run` senza Compose non ha l'etichetta e non viene mai proposto: meglio un residuo in più che rimuovere qualcosa che non è certo di Jarvis CCode. |
| 2026-12-20 | Residui di `spec-regia.md` superati dal mosaico | «Fissare un'istanza sul palco»: il palco non c'è più, tutte le sessioni stanno nel mosaico; la tessera in cui si scrive resta ferma da sola e il primo piano si dà con un clic. |
| 2026-12-20 | Versione di Claude Code provata | Dichiarata in un punto solo, `sistema::programmi::CLAUDE_CODE_PROVATA` (oggi 2.1.353, quella delle prove in `docs/prove`). Con una versione installata diversa, più nuova o più vecchia, la finestra lo dice una volta nella fascia e il custode lo scrive nel diario e lo manda al coordinatore. Dopo una prova con una versione nuova si aggiorna la costante. |
| 2026-12-20 | Controllo delle licenze | `cargo deny check licenses` nella CI (job macOS), con le licenze permissive ammesse in `deny.toml`; le dipendenze con licenza doppia passano per la parte permissiva. I crate del progetto sono `publish = false` finché la licenza del progetto non è scelta. Non copre le dipendenze Dart dell'app del telefono. |
| 2026-12-20 | Gabbia dei revisori su Windows | Un AppContainer nuovo per ogni revisione esclude per difetto il profilo dell'utente e le cartelle degli altri progetti. Il custode concede la lettura del progetto e dei programmi, la scrittura nella cartella temporanea e in `CODEX_HOME` per il rinnovo dei token, poi revoca i permessi. Un token ristretto con bassa integrità impedirebbe le scritture ma lascerebbe leggere quasi tutto il profilo. Creare un utente separato richiederebbe i privilegi di amministratore e una password da gestire. |

## Licenza (20 dicembre 2026)

L'utente ha scelto la licenza MIT per tutto il progetto: file `LICENSE`, `license = "MIT"` nel workspace Rust. Il controllo `cargo deny` resta per impedire dipendenze GPL.

## Le cinque idee residue (20 dicembre 2026)

L'utente le ha volute tutte. Il progetto è in `docs/superpowers/specs/2026-12-20-cinque-idee-design.md`.

| Data | Decisione | Scelta |
| --- | --- | --- |
| 2026-12-20 | Foto del mockup | Sul Mac una foto della variante all'«Approva» e al «Chiedi modifica», mai al «Rimanda». Sta in `<dati>/foto-mockup`, con permessi 0700 per la cartella e 0600 per i file, e una scheda senza il commento. Si tiene 30 giorni. Il pannello non ha un «Rifiuta». |
| 2026-12-20 | Spegnere il server di sviluppo | Solo all'«Approva», solo per indirizzi `localhost`, solo processi discendenti della sessione, solo se nessun altro mockup aperto usa la stessa porta. Prima SIGTERM, poi SIGKILL dopo 3 s, ricontrollato. Nel dubbio non si fa niente. Impostazione accesa di serie. |
| 2026-12-20 | Varianti affiancate | La posizione si legge con `evaluateJavaScript` come numero, validato e riportato tra 0 e 1. Niente gestori di messaggi né script permanenti, solo pagine locali. Fuori dal Mac le colonne si aprono nel browser. |
| 2026-12-20 | «Sospendi ora» | Solo l'utente può chiederlo dalla tessera, dal menu Sessione o con `regia sospendi`. Valgono le regole dello standby automatico, con un'eccezione per la sessione che ha la tastiera. La tessera ingrandita in una finestra resta protetta anche se la tastiera passa altrove. Il coordinatore ha già `standby`. Il comando manuale è escluso dal telefono. |
| 2026-12-20 | Registro delle decisioni | `decisioni.jsonl` con permessi 0600, si tiene 90 giorni. Per i permessi registra solo il programma o il percorso, con i segreti oscurati. «Rivedi decisione» non concede mai nulla a posteriori: manda alla sessione un messaggio, consegnato solo quando la sessione aspetta un prompt. La coda vive in memoria. Sul telefono il registro non c'è ancora: serve l'interfaccia in Flutter. |
