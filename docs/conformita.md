# Conformità di Jarvis CCode alle specifiche

Confronto di Jarvis CCode 0.5.5 (20 dicembre 2026, con «Prova senza Mac» sul telefono) con il
progetto [2026-12-19-regia-progetto.md](2026-12-19-regia-progetto.md), con le specifiche in
`docs/superpowers/specs/`, con le decisioni in [decisioni.md](decisioni.md) e con le funzioni
aggiunte su richiesta e scritte nel [CHANGELOG](../CHANGELOG.md). La specifica precedente
([spec-regia.md](spec-regia.md)) conta solo dove il progetto non l'ha sostituita.

Ogni riga è stata controllata sul codice, non sui titoli. Gli stati sono tre:

- **Fatto e provato**: il codice c'è e un test automatico o un resoconto in `docs/prove` lo copre.
- **Fatto, non provato**: il codice c'è, ma manca la prova; la colonna dice quale.
- **Mancante o parziale**: manca del tutto o in parte; la colonna dice che cosa e dove.

I test si cercano per nome: `cargo test <nome>` nel crate indicato, `flutter test` in `app/`. Dove non
è detto altro, i test del custode sono in `crates/custode/tests/custode.rs`.

## In breve

- Le sei tappe del progetto sono fatte nella parte tecnica. Restano due prove che può fare solo
  l'utente: la giornata con 10 sessioni (tappa 1) e la dettatura con un microfono vero (tappa 5).
- Coordinatore, richieste, mockup, finestre, rifiniture, revisioni, sessioni locali, Codex e Goose
  sono quasi tutti fatti e provati. I buchi veri sono pochi: il confine tra progetti non è una regola
  che nega le modifiche, una cartella può avere due sessioni in scrittura, il coordinatore legge
  anche quello che l'utente sta scrivendo nel prompt.
- Il telefono è fatto e provato su simulatore iOS ed emulatore Android, mai su un telefono vero:
  notifiche push vere, Face ID, fotocamera, riquadro e Live Activity aspettano l'utente.
- Windows e Linux: il codice si divide per sistema, Linux compila e passa le prove; **la CI di
  Windows è rossa dalla 0.5.0** e i rilasci 0.5.0–0.5.5 sono usciti così. Da 88725fb `rilascia.sh`
  si ferma se la CI non è verde. Pacchetti, aggiornamento e vista web fuori dal Mac non ci sono ancora.

## Tappe del progetto

| Tappa | Condizione di fine | Stato | Prova |
| --- | --- | --- | --- |
| 0. Prove | Ogni prova ha un esito scritto, nessuna smentisce il progetto | Fatto e provato. Da provare a mano: Alt e tasti morti su tastiera fisica, scrittura e ⌘F nell'editor | `tappa-0.md` |
| 1. Mosaico | Un giorno con 10 sessioni senza tornare al terminale di prima | Fatto, non provato: **manca la giornata d'uso dell'utente** | `tappa-1.md`, `tappa-1b.md`, `tappa-1c.md` |
| 2. Richieste | Un permesso si approva da Jarvis CCode, lo standby libera memoria, 30 sessioni nei 32 GB | Fatto e provato: 30 sessioni in 14 GB, 2,2 GB liberati. Dal vero solo «Nega» e una domanda; **«Consenti» su un permesso vero resta all'utente** | `tappa-2-misura.md`, `tappa-2.md`; `permesso_consentito_dalla_finestra` |
| 3. Finestre | Due sessioni completano un ciclo di mockup, modifica compresa | Fatto e provato con due sessioni Claude vere. Il ⌘+clic su file e comandi è provato solo col clic simulato (`REGIA_PROVA_CLIC`) | `tappa-3a.md`, `tappa-3b.md`; `due_sessioni_due_mockup`, `mockup_con_modifica` |
| 4. Coordinatore | Un comando scritto raggiunge la sessione giusta; una discussione a tre si vede nel mosaico | Fatto e provato con Claude e con Codex | `tappa-4.md`; `discussione_a_tre` |
| 5. Rifiniture | Temi, effetto retrò, pulizia Docker, voce: ciascuna a sé | Fatto e provato; **la dettatura col microfono vero resta all'utente** | `tappa-5.md` |

## Obiettivi, fallimenti, vincoli

| Punto del progetto | Stato | Prova o cosa manca |
| --- | --- | --- |
| Tutte le sessioni insieme, fino a 30, chi aspetta si vede | Fatto e provato | `trenta_tessere_restano_leggibili`, `trenta_tessere_sotto_un_millisecondo` (mosaico); `tappa-2-misura.md` |
| Poca memoria e processore | Fatto e provato | Custode 3–41 MB; `tappa-0.md`, `tappa-2-misura.md` |
| Riassunto e compito di ogni sessione | Fatto e provato | `custode/src/schede.rs`; `scheda_dal_coordinatore`, `scheda_dagli_hook` |
| Fallimento: terminale che si sposta mentre scrivi | Fatto e provato | `la_ferma_non_si_muove`, `ferma_resta_ferma`, `invio_libera`; `tappa-1.md` |
| Fallimento: permesso approvato senza l'utente | Fatto e provato | `risposta_dalla_porta_segnali_rifiutata`, `strumento_solo_dal_coordinatore`. Eccezione voluta da registrare: `dai_direttiva` scrive alle sessioni locali senza clic (`custode/src/mcp.rs:81`) |
| Fallimento: card al posto dei terminali | Fatto e provato | Ogni tessera è un terminale `alacritty_terminal`; `tappa-1.md` |
| Vincolo: tutto in Rust | Parziale, per scelta | L'app del telefono è in Flutter/Dart; il nucleo del telefono (`crates/telefono`) è Rust. Da registrare in `decisioni.md` |
| Vincolo: niente GPL | Fatto, non provato | Effetti retrò riscritti da zero (`finestra/src/retro.rs`); nessun controllo automatico delle licenze (`cargo-deny`) e nessun file `LICENSE` |
| Vincolo: nessun servizio esposto in rete | Parziale, per scelta | Socket Unix solo dell'utente (`socket_privato_e_istanza_unica`). Il ponte del telefono apre un endpoint iroh, spento di serie e autenticato (`telefono_spento_di_serie`). Da registrare in `decisioni.md` |
| Vincolo: solo macOS | Superato | Si porta su Windows e Linux: vedi la sezione «Windows e Linux» |

## Progetto principale, punto per punto

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Pesi del mosaico 8/7/4 per membro/2/0,55 | Parziale | `protocollo/src/lib.rs:700-709` | `pesi`, `pesi_da_stati`. «Aspetta un prompt» vale 8 come una richiesta; il peso «in discussione, 4 per membro» non esiste; lo standby esce dal mosaico (`PESO_STANDBY` inutilizzato) |
| Titolo = nome della cartella, stati nella tessera, clic dà primo piano e tastiera | Fatto e provato | `custode/src/sessione.rs`, `finestra/src/main.rs:1579-1600` | `titolo_con_agenti`; `tappa-1.md` |
| Primo piano che si solleva, «Riduci il movimento» | Fatto e provato | `finestra/src/mosaico_vista.rs` | `tappa-1b.md` |
| Coordinatore in basso con tag e filtro | Fatto, non provato | `finestra/src/fascia.rs`, `coordinatore_vista.rs:16` | `filtro_per_tag` prova la logica; il clic sui tag va fatto a mano |
| «◆ coordinatore: …» dentro la tessera | Fatto e provato | `finestra/src/fascia.rs:355` | Foto in `tappa-4.md` |
| «Da fare» in tre parti, un clic apre sessione o mockup | Fatto, non provato | `coordinatore_vista.rs:74`, `custode/src/richieste.rs:82` | `da_fare_in_corso_e_standby`, `da_fare_in_ordine_di_attesa`; clic veri a mano |
| Striscia delle risorse | **Parziale** | `finestra/src/main.rs:714-749` | `risorse_alla_finestra`. Mancano CPU totale, numero di sessioni nel mosaico, in pila e in standby, residui Docker |
| Sessioni fuori da Jarvis CCode contate a parte | Fatto e provato | `custode/src/risorse.rs:24` | `fuori_da_regia_esclude_i_discendenti_del_custode` |
| Custode e finestra separati, riaggancio, ripresa con `--resume` | Fatto e provato | `crates/custode`, `stato_file.rs` | `tests/ripresa.rs` (5 test), `sigterm_chiude_le_sessioni` |
| Stato su disco con le richieste aperte | **Parziale** | `custode/src/stato_file.rs:48-60` | `stato_rotto`, `salvataggi_concorrenti`. Richieste e mockup aperti stanno solo in memoria: un riavvio del custode li perde |
| Socket solo dell'utente, segreto per sessione | Fatto e provato | `sistema/src/ipc.rs` | `socket_privato_e_istanza_unica`, `segnale_con_segreto` |
| Server MCP del coordinatore | Fatto e provato | `custode/src/mcp.rs:67-83` | `strumenti_del_coordinatore`, `regia_mcp_strumento_dal_vero` |
| Comando `regia` con le stesse operazioni dell'MCP | **Parziale** | `custode/src/bin/regia.rs:328-389` | Ha elenco, apri, chiudi, progetti, profili; mancano scheda, standby, proposte, revisioni, discussioni |
| Strumento `porta_in_primo_piano` | **Mancante** | — | Nessuno strumento né comando |
| Avvisi fissi di contesto alto e di memoria | **Parziale** | `finestra/src/mosaico_vista.rs:81` | `colori_soglia`: la memoria cambia colore, nessun avviso di contesto alto |
| Senza coordinatore: ultimo prompt e ultimo strumento nella scheda | Fatto e provato | `custode/src/schede.rs:38-55` | `scheda_dagli_hook` |
| Stati dagli hook, «sconosciuto», quattro stati separati | Fatto e provato | `protocollo/src/stato.rs`, `custode/src/hook.rs` | 13 test in `stato.rs` |
| Hook per sessione senza toccare le impostazioni globali | Fatto e provato | `custode/src/hook.rs:31-57` | `impostazioni_per_sessione`. Eccezione: `/voice` del coordinatore tocca le impostazioni globali di Claude |
| Versione di Claude Code dichiarata, avviso se diversa | **Mancante** | — | Nessun controllo della versione |
| Nessuna scrittura con richiesta aperta o stato sconosciuto | Fatto e provato | `custode/src/coordinatore.rs`, `pila.rs:27` | `non_scrive_se_aspetta_te`, `non_scrive_se_ferma` |
| Nessun «Sì» preselezionato, la richiesta non sposta la tastiera | Fatto, non provato | `finestra/src/main.rs:1157` | `clic_troppo_presto_ignorato`; lo spostamento del fuoco va guardato a mano |
| Server MCP condivisi tra le sessioni | **Mancante** | — | Decisione ancora aperta; lo standby basta per le 30 sessioni (`tappa-2-misura.md`) |
| Ridisegno al più ogni 16 ms, storico di 2000 righe | Fatto e provato | `custode/src/server.rs:26`, `sessione.rs:22` | `righe_solo_cambiate` |
| Etichetta Docker `regia.session` | Parziale, per scelta | `custode/src/pulizia.rs:11`, `sessione.rs:332` | Si usa il progetto Compose `regia-<id>`; da registrare in `decisioni.md` |
| Temi personalizzabili e retrò su tutte o sull'attiva | Fatto e provato | `finestra/src/temi.rs`, `retro.rs` | `tema_toml_rotto_si_ignora`, `profili_validi`; `tappa-5.md` |
| Residui di `spec-regia.md`: fissare un'istanza, foto del mockup nello storico, spegnere il server di sviluppo, varianti con scorrimento sincronizzato, «Sospendi» a mano, registro delle decisioni | Mancante | — | Probabilmente superati dal mosaico e dallo standby automatico; l'utente dice se toglierli |

## Coordinatore (tappa 4)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Coordinatore Claude, Codex o nessuno | Fatto e provato | `custode/src/server.rs:569,637`; `finestra/src/pannello.rs:411` | `coordinatore_avviato_e_fermato`; `tappa-4.md` con entrambi |
| Voce nativa e «Voce all'avvio» | Fatto, non provato | `custode/src/lib.rs:159-182` | `voce_all_avvio_del_coordinatore` solo per Claude; manca `/realtime` di Codex; microfono vero a mano |
| Avvisi: fine lavoro, attesa dell'utente, mockup, file salvato | Fatto in parte | `server.rs:1855, 2156-2263` | `avviso_arriva_al_coordinatore`, 6 test in `avvisi.rs`. Nessun test per «file salvato»; «resta bloccata» c'è solo come `StopFailure`, senza soglia di tempo |
| Avvisi raggruppati, al più uno ogni 2 minuti, solo a coordinatore libero | Fatto e provato | `custode/src/avvisi.rs:6, 97-122` | `avvisi_raggruppati_ogni_due_minuti`, `avvisi_solo_se_libero` |
| Fine turno nel riepilogo, subito solo se grave (0.3.4) | Fatto e provato | `custode/src/avvisi.rs:6-30` | `fine_turno_*` |
| Coordinatore fuori da mosaico, pila e standby | Fatto, non provato | `custode/src/lib.rs:256` | Nessun test diretto |
| Testo e Invio separati, mai con una richiesta aperta | Fatto e provato | `server.rs:753-773` | `risposta_a_un_permesso_non_blocca_il_coordinatore`, `hook_e_elenco_senza_stallo` |
| Il coordinatore non legge il terminale libero | Fatto, non provato | `custode/src/strumenti.rs:67-71` | Manca il test |
| Il coordinatore non legge quello che l'utente sta scrivendo | **Mancante** | `custode/src/strumenti.rs:81-88` | `leggi_schermo` restituisce lo schermo intero, compresa la bozza nella riga del prompt |
| Strumenti MCP (elenco, schermo, scheda, proposta, apertura, standby…) | Fatto e provato, con due lacune | `mcp.rs:67-74`, `strumenti.rs:75-157` | `proposta_parte_col_clic`, `proposta_non_scrive_con_richiesta_aperta`, `apri_in_sola_lettura_o_chiedendo`. Manca il campo «attesa» in `elenca_sessioni` (`strumenti.rs:254`); lo strumento standby (`strumenti.rs:121-127`) non controlla sottoagenti, processi appesi e domande d'apertura come fa lo standby automatico |
| Consiglio nella tessera, «Da fare → In corso» | Fatto e provato | `fascia.rs:345-357`, `coordinatore_vista.rs:73-89` | `da_fare_in_corso_e_standby` |
| Schede e tag dopo il riavvio | Fatto e provato | `strumenti.rs:93` | `schede_salvate_e_mandate` |
| Sola lettura con `--permission-mode plan`, scritta nel titolo | Fatto, non provato | `custode/src/sessione.rs:358`, `finestra/src/main.rs:1769` | Il test vede solo il segno; Claude può uscire dal modo plan, quindi non è una vera sola lettura |
| Al più una sessione in scrittura per cartella | **Parziale** | Controllo solo in `server.rs:687` e `aperture.rs:47` | ⌘N (`finestra/src/main.rs:1256`) e la configurazione iniziale (`benvenuto.rs:191`) passano da `apri_in` (`server.rs:1517`), che apre una seconda sessione in scrittura |
| Discussioni: conferma una per discussione, niente giri, chiusura | Fatto e provato | `server.rs:814-937`, `discussioni.rs` | `discussione_a_tre`, `niente_giri`, `chiusura_sblocca_chi_aspetta`; `tappa-4.md` |
| Progetto senza sessione: la discussione lo apre in sola lettura | Fatto, non provato | `server.rs:882-893` | Manca il test |
| Affiancamento e segno animato | Fatto e provato | `coordinatore_vista.rs:23-53`, `fascia.rs:397-411` | `ordine_discussioni_affiancate` |
| Stato «in discussione» | **Mancante** | `protocollo/src/lib.rs:218` | C'è solo il segno ⇄; nessuno stato né peso |
| Agenti e processi appesi chiesti alla sessione, mai chiusi direttamente | Fatto e provato | `custode/src/strumenti.rs` | `tappa-4.md` |

## Richieste (tappa 2)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Permessi dalla tessera, nei due modi | Fatto e provato; «Consenti» dal vero no | `custode/src/hook.rs:46`, `server.rs:2194`, `finestra/src/main.rs:884` | `permesso_consentito_dalla_finestra`, `permesso_negato`; «Nega» dal vero in `tappa-2.md` |
| Domande (AskUserQuestion) dalla tessera | Fatto e provato | `hook.rs:47` | `domanda_di_claude_con_risposta`; prova dal vero |
| «Da fare (N)» in ordine di attesa | Fatto, non provato | `finestra/src/main.rs:752` | `da_fare_in_ordine_di_attesa`; clic a mano |
| Standby e ripresa, anche dopo il riavvio e quando un'altra sessione chiede quel progetto | Fatto e provato | `custode/src/lib.rs:265-283`, `server.rs:1463-1523` | `standby_e_ripresa_stesso_id`, `standby_sopravvive_al_riavvio`, `apertura_di_un_progetto_in_standby_lo_riprende` |
| Porta comandi, 60 s, una sola risposta, testo ripulito | Fatto e provato | `custode/src/richieste.rs` | `risposta_dalla_porta_segnali_rifiutata`, `scade_dopo_sessanta_secondi`, `testo_ripulito` |
| Hook con attesa di 70 s | Fatto e provato | `hook.rs:29` | `permessi_e_domande_aspettano_regia` |
| Niente pila né standby con richieste, sottoagenti o appesi | Fatto e provato (automatico) | `lib.rs:265-274` | `con_una_domanda_non_va_nella_pila`, `mai_se_lavora_o_ha_agenti` |
| Lo standby non tocca Docker | Fatto, non provato | `server.rs:734-741` | Manca il test |

## Progetti e pila

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| `REGIA.md`, README, ricerca, indice ogni 60 s | Fatto e provato | `custode/src/progetti.rs`, `lib.rs:107-122` | 7 test in `progetti.rs`, `indice_pronto_all_avvio`, `cerca_dalla_finestra`; `tappa-1c.md` |
| Più cartelle dei progetti | **Parziale** | `finestra/src/benvenuto.rs:153` | Solo modificando il JSON; il clic su 📁 le riduce a una |
| `regia progetti` e `regia apri-progetto` | Fatto e provato | `custode/src/bin/regia.rs:331-333` | `comandi_regia_dalla_sessione` |
| Apertura automatica o domanda | Fatto e provato | `aperture.rs:37-58` | `decide_apertura`, `apertura_da_sessione`; Sì/No a mano |
| Pila, ⌘K, «Pila (N)» | Fatto e provato; tasti a mano | `pila.rs`, `finestra/src/main.rs:537, 2516` | `pila_dal_vero`, `esce_alla_prima_attivita`, `risultati_uniti` |
| Niente chiusura automatica nella pila | Diverso, per scelta | `lib.rs:281` | Lo standby a 2 ore la chiude; da registrare in `decisioni.md` |

## Mockup (tappa 3a)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| `mostra_mockup` con attesa vera | Fatto e provato | `custode/src/mcp.rs:28,205`, `sessione.rs:334` | `regia_mcp_dal_vero`, `claude_con_il_server_mcp`; `tappa-3a.md` |
| Solo indirizzi locali; vista web isolata | Fatto e provato | `custode/src/mockup.rs:14`, `finestra/src/vista_web.rs:164-201` | `indirizzi_ammessi`, `regole_ancorate`, `vista_web_solo_locali` |
| Link esterno bloccato con «Apri nel browser» | Fatto, non provato | `pannello_mockup.rs:285-301` | `link_esterni_nel_browser`; il clic vero a mano |
| Una risposta per richiesta; chiamata interrotta mostrata | Fatto e provato | `custode/src/mockup.rs` | `una_sola_risposta_al_mockup`, `chiamata_interrotta_niente_consegna` |
| Approva, Chiedi modifica, Rimanda; misure 390/820/intera | Fatto e provato | `pannello_mockup.rs`, `finestra/src/mockup.rs:34` | `risposte_dal_pannello`, `misure_delle_viste` |
| «Mockup da vedere» riaperto con un clic | Fatto, con una differenza | `pannello_mockup.rs:80-97`, `main.rs:1916-1930` | Lo riapre il segno «◆» o «Da fare», non il clic sulla tessera |
| Pannello sovrapposto chiuso da Esc o clic fuori | Fatto, non provato | `pannello_mockup.rs:2, 339` | `chiusura_non_voluta_sospende_i_tasti`; clic a mano |
| Al più 3 viste web vive | Fatto (una sola) | `pannello_mockup.rs:24` | Per costruzione |
| Commento del mockup ripulito | Fatto, non provato | `custode/src/mockup.rs` | Manca il test |

## Finestre (tappa 3b)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| ⌘+clic su file, immagine o comando | Fatto, non provato dal vero | `finestra/src/main.rs:1904-1914`, `bersaglio.rs` | `percorso_relativo_e_assoluto`, `fuori_dalla_cartella`, `comando_dalla_riga`; il clic vero in una sessione Claude manca |
| Editor: righe numerate, ricerca, riga indicata, fino a 2 MB | Fatto e provato | `sovrapposta.rs:49-58`, `editor.rs:6-22` | `solo_testo_piccolo`, `linguaggi`; ⌘F e copia-incolla a mano |
| File cambiato sul disco durante la modifica: si chiede | **Parziale** | `finestra/src/editor.rs:25-29` | `salva_se_non_cambiato`: rifiuta il salvataggio, mancano «Sovrascrivi» e «Ricarica» |
| Chiusura con modifiche chiede conferma; ⌘Q con editor modificato | Fatto e provato a mano | `sovrapposta.rs:136-157` | `tappa-5.md` (tasti veri) |
| Dopo il salvataggio, avviso al coordinatore | Fatto, non provato | `sovrapposta.rs:169,179`, `server.rs:1855` | Manca il test di `FileSalvato` |
| Terminale libero: comando scritto, parte con Invio, fuori da pila e coordinatore | Fatto e provato | `server.rs:1540-1600` | `terminale_libero_comando_scritto_non_eseguito`, `terminale_libero_non_salvato_ne_in_pila`, `terminale_libero_senza_segreto` |
| ✕ nasconde, ⌘W chiude, una finestra sovrapposta alla volta | Fatto, non provato | `sovrapposta.rs:84-87, 185-197, 445` | A mano |

## Rifiniture (tappa 5)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Pulizia Docker: solo residui di sessioni chiuse, ricontrollo, conferma col conto, solo Docker locale | Fatto e provato | `custode/src/pulizia.rs`, `finestra/src/pulizia_vista.rs` | `pulizia_docker_ricontrolla_e_rimuove`, `pulizia_docker_salta_chi_e_cambiato`, `pulizia_docker_solo_locale`; `tappa-5.md` |
| Quattro temi, TOML nella cartella `temi`, ANSI come indici | Fatto e provato | `finestra/src/temi.rs` | `quattro_temi_propri`, `ansi_indicizzati_col_tema` |
| Retrò: 14+3 profili, spento in standby, lento sulle piccole, «Riduci il movimento» | Fatto e provato | `finestra/src/retro.rs` | `retro_spento_in_standby_e_lento_se_piccola`; foto in `tappa-5.md` |
| Costo del retrò misurato, oltre 2 ms alleggerisce | Fatto, provato in parte | `finestra/src/main.rs:2070-2090` | 0,3–0,4 ms con 10 tessere; in primo piano a mano |
| Tema ed effetto per terminale (◐) | Fatto e provato | `finestra/src/aspetto.rs` | 3 test; clic veri in `tappa-5.md` |
| Dettatura ⌃⌥D solo a sessione libera, SoX solo dove serve | Fatto, provato senza microfono | `main.rs:2304-2322`, `sox_vista.rs` | `dettatura_solo_se_libera`, `dettatura_senza_sox_spiega`; microfono vero a mano |

## Revisioni con altri modelli

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| `chiedi_revisione` solo dal coordinatore, consenso per progetto e revisore | Fatto e provato | `server.rs:1185-1240`, `revisioni.rs:576` | `revisione_chiesta_confermata_e_letta`, `revisione_rifiutata_non_parte`, `consensi_per_cartella_e_revisore`; `tappa-5.md` |
| Revisore in sola lettura (Codex in sandbox, GLM, gabbia bwrap su Linux) | Fatto e provato | `revisioni.rs:117-145, 362-505` | `codex_in_sandbox_di_sola_lettura`, `il_revisore_non_legge_le_credenziali` |
| Rapporto `N.md`, stato nella tessera, `leggi_revisione` come dati | Fatto e provato | `finestra/src/revisioni_vista.rs:113`, `server.rs:1336` | `i_numeri_continuano_dopo_i_rapporti_vecchi` |
| Uso degli strumenti con i segreti oscurati | Fatto e provato | `revisioni.rs:299` | `i_segreti_nei_comandi_non_escono` |
| Promemoria di sicurezza ogni N ore | Fatto e provato | `server.rs:1369-1405` | `promemoria_solo_con_commit_nuovi` |
| Codex respinto per le revisioni di sicurezza; limite di 30 minuti | Fatto, non provato | `server.rs:1194`, `revisioni.rs:17` | Mancano i due test |

## Sessioni locali, Codex, Goose, profili

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Ambiente da `unsloth start --no-launch`, mai su disco; elenco modelli | Fatto e provato | `custode/src/locale.rs:198-232` | `ambiente_di_unsloth`, `modelli_caricati_per_primi`; `modelli-locali.md` |
| Caricamento ottimizzato (cache q8_0, uno slot, prompt ridotto) | Fatto e provato | `locale.rs:63-96`, `server.rs:506-526` | `ottimizza_scende_con_la_memoria`; misure in `modelli-locali.md` |
| Indirizzo di Unsloth configurabile | **Parziale** | `locale.rs:15` | Costante fissa 8888, nessuna impostazione |
| Variabili per i modelli locali (attribuzione, traffico non essenziale, contesto) | **Parziale** | `custode/src/profili.rs:230-238` | Ci sono solo per i profili server, non per Unsloth |
| Ripresa di una sessione locale con lo stesso modello | Fatto, non provato | `stato_file.rs:14-16`, `server.rs:401` | Manca il test |
| Tessera «locale · modello» con un colore suo | **Parziale** | `finestra/src/main.rs:1770-1775` | C'è il testo, non il colore (anche per Codex e Goose) |
| Sessioni locali solo col sì dell'utente; direttive del coordinatore | Fatto e provato a metà | `server.rs:702-728, 1086-1104` | `sessione_locale_solo_con_il_si_dell_utente`; per `dai_direttiva` solo il rifiuto è provato |
| Pannello «Nuova sessione con…» (⇧⌘N) con ★ | Fatto, non provato | `finestra/src/locali_vista.rs` | A mano |
| Prova intera nell'app con Unsloth acceso | Fatto, non provato | — | `modelli-locali.md` prova solo `claude -p`; serve l'utente con Unsloth Studio |
| Comandi `regia profili`, `apri-con`, `locale`, `profilo-predefinito` | Fatto, non provato | `bin/regia.rs:361-372` | Manca il test; sintassi diversa dalla spec |
| ★ predefinito solo dall'utente, tolto se il coordinatore lo sostituisce | Fatto e provato | `profili.rs:162-185` | Test in `profili.rs` |
| Profili server Anthropic/OpenAI, file di impostazioni esterno | Fatto e provato | `profili.rs:139, 218-268` | `la_chiave_non_esce`, `goose_con_abbonamento_o_server` |
| Sessione legata al profilo approvato | Fatto e provato per Goose | `profili.rs:72`, `server.rs:450-503` | `impronta_cambia_con_il_server`, `profilo_cambiato_…`; il ramo dei profili server senza test d'insieme |
| Sessioni Codex e Goose nel mosaico, riprese dopo lo standby | Fatto e provato | `sessione.rs:249-280` | Test d'insieme per Codex e Goose |
| Modello di decisione per gli avvisi | Non integrato, per scelta | `avvisi.rs` | `modello-decisione.md`: basta la regola semplice |

## Telefono

Le prove del telefono sono di tre tipi: test Rust, test Flutter (`app/test`) e la prova completa su
simulatore iOS ed emulatore Android (`app/strumenti/prova-completa.sh`,
`app/integration_test/prova_completa_test.dart`, foto in `docs/immagini/telefono`, resoconto nella
spec). **Nessuna prova su un telefono vero.**

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Abbinamento: QR, invito monouso di 5 minuti, codice di 6 cifre confermato sul Mac | Fatto e provato | `protocollo/src/telefono.rs`, `ponte/src/ponte.rs:238-446` | `invito_monouso_e_scaduto`, `abbinamento_rifiutato`, `conferma_dopo_la_partenza`; prova completa |
| Nome del telefono senza caratteri invisibili | Fatto, non provato | `protocollo/src/telefono.rs:160` | Manca il test di `nome_pulito` |
| QR letto con la fotocamera | Fatto, non provato | `app/lib/schermate/abbina.dart` | Fotocamera vera su telefono vero |
| Chiavi del telefono solo sul dispositivo, senza backup | Fatto, non provato | `app/lib/custodia.dart:63-66` | `identita_e_chiave`; ripristino da backup su telefono vero |
| Biometria all'avvio, dopo 5 minuti in sfondo o senza tocchi | Fatto e provato (automatico) | `app/lib/sblocco.dart` | `sblocco_test`, `app_test`; Face ID e impronta veri a mano |
| «Consenti» con biometria, solo per il comando letto | Fatto e provato | `ponte/src/filtro.rs`, `custode/src/server.rs:1889` | `consenti_letto_vale_solo_per_il_contenuto_letto`; prova completa |
| Domande, proposte, aperture, revisioni, discussioni dal telefono | Fatto e provato | `app/lib/schermate/attese.dart` | Test Flutter; `proposta_e_apertura_e_revisione_e_discussione` |
| Autenticazione all'aggancio, filtro delle richieste, elenco «Mai» | Fatto e provato | `ponte/src/ponte.rs:367-398`, `filtro.rs` | `sconosciuto_rifiutato`, `cliente_revocato`, 5 test del filtro |
| Limiti di frequenza delle richieste | **Parziale** | `ponte/src/coda.rs`, `ponte.rs:745` | Limiti di dimensione sì (`riga_troppo_lunga`, `telefono_lento_chiuso`), richieste al secondo no |
| Portachiavi del Mac con sigillo | Fatto e provato (archivio in memoria) | `ponte/src/archivio.rs` | 15 test in `archivio.rs` |
| Ponte firmato nell'app, voci invisibili a `security`, Mac bloccato | Fatto, non provato | `finestra/impacchetta.sh`, `risorse/diritti-ponte.plist` | Prova a mano sull'app firmata |
| Custode che accende, riaccende e ricorda il ponte; spento di serie | Fatto e provato | `custode/src/telefono.rs` | `custode/tests/telefono.rs` (6 test) |
| Impostazioni → Telefono: QR, elenco, revoca immediata | Fatto e provato | `finestra/src/telefono_vista.rs` | `revoca_chiude`, `revoca_dimentica_le_notifiche`. L'ultimo collegamento vale solo per l'accensione corrente (`protocollo/src/lib.rs:208`) |
| Spegnere il ponte dalla barra in alto | **Mancante** | `finestra/src/main.rs:447` | Solo dalle Impostazioni |
| Ultime azioni per telefono, e chi ha risposto nel custode | **Mancante** | `ponte/src/ponte.rs:757`, `custode/src/server.rs:1885-1903` | Solo nel diario del ponte; il custode non sa se la risposta viene dal telefono |
| Scadenza dell'abbinamento a 30 giorni (facoltativa) | Mancante | — | — |
| iroh diretto o relay, relay proprio senza i server di n0 | Fatto e provato sullo stesso Mac | `ponte/src/ponte.rs:179-192`, `telefono/src/cliente.rs:181-187` | `relay_proprio_dal_telefono`; altra rete e relay vero mai provati |
| Misure da un'altra rete e latenza di un tasto | **Mancante** | — | Serve un secondo computer o un hotspot |
| Schermi al più 10 al secondo, solo la sessione aperta | Fatto e provato | `ponte/src/dosatore.rs` | 7 test del dosatore, `righe_solo_della_sessione_aperta` |
| Elenco delle sessioni con stato, scheda, risorse, pila e standby | Fatto e provato | `app/lib/schermate/sessioni.dart` | Test Flutter; prova completa |
| Vista a mosaico e ricerca delle sessioni sul telefono | **Mancante** | `app/lib/schermate/nuova.dart:111` | C'è solo la ricerca dei progetti in «Nuova» |
| Terminale: colori, dal vivo, zoom, tasti speciali, sessione ferma mentre scrivi | Fatto e provato | `app/lib/schermo.dart`, `terminale_pittore.dart`, `schermate/terminale.dart` | Test Flutter, `byte_dei_tasti`; prova completa |
| Storico del terminale (scorrere indietro) | **Mancante** | `crates/telefono/src/api/mod.rs:471` | L'API esiste, nessuna schermata la chiama |
| Dettatura che riempie il campo senza inviare | Fatto, non provato | `app/lib/dettatura.dart` | Microfono vero su telefono vero |
| Nuova sessione con profili e ricerca dei progetti | Fatto e provato | `app/lib/schermate/nuova.dart` | `nuova_test`; prova completa |
| Coordinatore come chat a bolle, modo spento/Claude/Codex | Fatto e provato (automatico) | `schermate/coordinatore.dart`, `custode/src/trascrizione.rs` | `coordinatore_test`, `claude_solo_testi`, `codex_e_il_suo_file`; col coordinatore acceso solo a mano |
| Lettura ad alta voce e «Mani libere», mai verso «Consenti» | Fatto, non provato | `app/lib/lettore.dart` | `fase3_test`; sintesi e microfono veri |
| Revisioni e rapporti, mockup attraverso il ponte | Fatto e provato | `ponte/src/mockup.rs`, `schermate/mockup.dart` | `mockup_dal_telefono_solo_varianti_approvate`, `senza_biscotto_vietato`; prova completa |
| Notifiche cifrate da capo a capo, inviate dal Mac ad APNs e FCM senza server di mezzo | Fatto e provato contro server finti | `ponte/src/notifica.rs`, `postino.rs`, `vedetta.rs` | `collasso_opaco`, `apns_senza_chiaro`, 9 test della vedetta, 7 contro server finto; **invio vero con le credenziali dell'utente mai fatto** |
| Decifrazione sul telefono: estensione iOS e servizio Android | Android provato su emulatore, iOS no | `app/ios/Notifiche/`, `NotificheCifrate.kt` | L'estensione iOS la avvia solo un iPhone vero con APNs |
| «Consenti…» e «Nega» dalla notifica | Fatto, provato in parte | `app/ios/Runner/AppDelegate.swift`, `app/lib/notifiche.dart` | `notifiche_test` (11); tocco vero ad app chiusa e telefono bloccato a mano |
| Notifiche di uscita con errore e di coordinatore fermo | **Mancante** | `ponte/src/notifica.rs:26-35` | Esistono solo permessi, domande, aperture, revisioni, discussioni |
| Credenziali push nel portachiavi del Mac, «Notifica di prova» | Fatto e provato | `ponte/src/ponte.rs:326-357` | `credenziali_dal_custode_nel_portachiavi`, `prova_notifica_a_tutti` |
| Più Mac nello stesso telefono | Fatto e provato (automatico) | `app/lib/custodia.dart:80-95` | `piu_mac_test`; due Mac veri a mano |
| Riquadro «Ti aspettano» e Live Activity | Fatto, non provato | `app/ios/Riquadro/`, `WidgetAttese.kt` | Test Flutter sul contenuto; schermata Home vera |
| Relay del Mac seguito dal telefono | Fatto e provato (automatico) | `telefono/src/cliente.rs:181-187` | Test Flutter e Rust |
| Ora dell'ultimo evento ricevuto | **Mancante** | — | — |
| Firma e installazione su telefoni veri | **Parziale** | `app/strumenti/pacchetto-play.sh` | Servono account Apple e Google e i telefoni |
| «Prova senza Mac» (0.5.5) | Fatto e provato (automatico) | `app/lib/prova.dart`, `main.dart:92` | `prova_test.dart` (11 test), `prova_senza_mac_test.dart` su simulatore; nessuna foto né resoconto |
| PIN invece dell'impronta su Android non scollega (0.5.2) | Fatto e provato | — | Prova completa, passo 14 |

## Windows e Linux

La CI gira a ogni push su macOS, Linux e Windows (`.github/workflows/ci.yml`). macOS e Linux sono
verdi; **Windows è rosso dalla 0.5.0** perché `ponte/src/ponte.rs:599,956` usa
`tokio::net::UnixStream` e `telefono/src/bin/telefono-prova.rs` usa `std::os::unix` senza `cfg`.
Il test `figli_e_gruppo` di `sistema` è instabile su Linux.

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Tutto ciò che dipende dal sistema in un crate solo | Fatto e provato su Mac e Linux | `crates/sistema` | Test per modulo; CI Linux |
| Cartelle XDG e AppData | **Parziale** | `sistema/src/cartelle.rs:23-52` | Circa dieci punti leggono ancora `HOME` direttamente (`custode/src/lib.rs:95`, `revisioni.rs:39`, `finestra/src/benvenuto.rs:166`…): su Windows non c'è |
| Canale finestra↔custode | Fatto, diverso dalla spec | `sistema/src/ipc.rs` | AF_UNIX anche su Windows invece delle named pipe (motivato in `ipc.rs:10-16`) |
| Misure di memoria, CPU e figli | Fatto su Linux, base su Windows | `sistema/src/processi.rs` | Nessun test dei figli su Windows |
| Chiusura ordinata e sospensione su Windows | **Mancante** | `processi.rs:509-520` | Ogni segnale diventa `TerminateProcess` |
| Sessioni su Linux e Windows | **Parziale** | `custode/src/sessione.rs:374-398` | `/bin/zsh -ilc` fisso; i programmi non si cercano con `.exe`/`.cmd` |
| Gabbia dei revisori su Linux (bwrap) | Fatto e provato | `custode/src/revisioni.rs:362-505` | `il_revisore_non_legge_le_credenziali` obbligatorio in CI |
| Gabbia dei revisori su Windows | **Mancante** | `revisioni.rs:507-510` | Il revisore non parte |
| Vista web dei mockup con wry | **Mancante** | `finestra/src/vista_web_altri.rs` | Fuori dal Mac il pannello dice solo dov'è la pagina |
| Scorciatoie con Ctrl fuori dal Mac | **Mancante** | `finestra/src/main.rs:2510-2519` | Tutte `cmd-…`: su Linux e Windows diventano il tasto Super/Win |
| Ponte del telefono fuori dal Mac | **Parziale** | `ponte/src/main.rs:70` | Niente portachiavi; su Windows non compila |
| Pacchetti zip e AppImage, aggiornamento senza strumenti del Mac | **Mancante** | `rilascia.sh`, `aggiornamenti.rs:87` | Solo `.app` e DMG; l'aggiornamento usa curl, shasum, ditto |
| `rilascia.sh` rifiuta se la CI non è verde | Fatto, non provato | `finestra/rilascia.sh:25-29` (88725fb) | Da vedere al prossimo rilascio |
| Prova della finestra su Linux in Docker con Xvfb e foto | **Parziale** | `ci/linux/` | Solo `cargo test` |
| Guida e README per Linux e Windows | **Parziale** | `docs/guida.md:101` | Solo bwrap |

## Aggiunte richieste durante il lavoro

| Richiesta | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Coordinatore sempre aperto: si riapre da solo, si ferma dopo tre cadute in due minuti, «Riapri» (0.5.2) | Fatto e provato nel custode | `custode/src/server.rs:312-336, 598-634`, `finestra/src/fascia.rs:27-80` | `coordinatore_chiuso_si_riapre_da_solo`. «Riapri» a mano; il messaggio di `server.rs:631` rimanda a «⇄» invece che a «Riapri» |
| «⏻ Spegni» con conferma, «Accendi Claude» o «Accendi ChatGPT» (0.5.2) | Fatto, non provato | `fascia.rs:248-300` | Clic a mano |
| Passaggio del coordinatore tra Claude e Codex (0.3.3) | Fatto, non provato | `fascia.rs:205`, `server.rs:637` | Manca il test |
| Cartella dei progetti sempre in vista (0.5.1) | Fatto e provato | `finestra/src/main.rs:480-498` | `cartella_dei_progetti_in_alto`; clic a mano |
| Configurazione iniziale cartella → coordinatore → progetti, «Rifai la configurazione iniziale…» (0.5.3) | Fatto, non provato | `finestra/src/benvenuto.rs:18-200`, `main.rs:2537, 2633` | `primo_avvio_solo_senza_file`, `primo_avvio_giro_completo`; il giro dei tre passi a mano. Apre sessioni in scrittura anche in cartelle che ne hanno già una |
| «+» per un progetto nuovo con scelta del terminale (0.5.3, corretto nella 0.5.5) | Fatto, non provato | `benvenuto.rs:203-265`, `progetto_nuovo.rs` | 6 test in `progetto_nuovo.rs`; nome, Esc e scelta del terminale a mano |
| Descrizioni dei progetti senza Markdown (0.5.4) | Fatto e provato | `custode/src/progetti.rs:103-147` | `descrizione_senza_markdown` |
| Diario di debug senza testo né segreti | Fatto e provato | `protocollo/src/diario.rs` | `scrive_ruota_e_tace_il_dettaglio`, `solo_tipo_e_numeri` |
| Aggiornamento automatico con ritorno alla versione di prima | Fatto e provato | `finestra/src/aggiornamenti.rs` | 7 test; aggiornamento vero 0.3.0 → 0.3.1 in `tappa-5.md`. Il secondo clic quando il riavvio chiuderebbe revisioni o terminali liberi non è provato |
| Versione in barra, Novità, «Aggiorna» o «Hai l'ultima versione» | Fatto e provato | `finestra/src/novita.rs`, `aggiornamento_vista.rs` | 3 test in `novita.rs` |
| Guida dentro l'app (menu, ⌘?, pulsante) | Fatto e provato | `sovrapposta.rs:44,105` | Clic veri in `tappa-5.md` |
| App e DMG firmati e notarizzati | Fatto e provato | `finestra/impacchetta.sh`, `crea-dmg.sh`, `rilascia.sh` | `spctl` e `stapler validate` riusciti sulla 0.5.4. Da 88725fb il rilascio si ferma se manca la notarizzazione |
| Permesso del microfono con spiegazione | Fatto, non provato | `finestra/risorse/diritti.plist` | La richiesta vera di macOS va vista dall'utente |
| Nome Jarvis CCode e spostamento dei dati | Fatto e provato | — | `tappa-5.md` |

## Mancante o parziale, in ordine di importanza

| # | Che cosa | Origine | Dove | Sforzo | Serve l'utente |
| --- | --- | --- | --- | --- | --- |
| 1 | CI di Windows rossa dalla 0.5.0: ora blocca anche i rilasci | Porting | `ponte/src/ponte.rs:599,956`, `telefono/src/bin/telefono-prova.rs` | Piccolo | No |
| 2 | Il confine tra progetti non nega le modifiche fuori dalla cartella; la sola lettura è il modo plan, da cui Claude può uscire | Progetto, decisioni | `custode/src/hook.rs:52`, `sessione.rs:358` | Piccolo-medio | No |
| 3 | Due sessioni in scrittura nella stessa cartella con ⌘N o dalla configurazione iniziale | Coordinatore, decisioni | `custode/src/server.rs:1517` | Piccolo | Decide se la regola vale anche per le sue aperture |
| 4 | Il coordinatore legge la bozza che l'utente sta scrivendo | Coordinatore | `custode/src/strumenti.rs:81-88` | Piccolo-medio | No |
| 5 | Richieste e mockup aperti persi a un riavvio del custode | Progetto | `custode/src/stato_file.rs:48-60` | Piccolo | No |
| 6 | Lo strumento standby del coordinatore controlla meno dello standby automatico | Coordinatore, richieste | `custode/src/strumenti.rs:121-127` | Piccolo | No |
| 7 | Telefono: storico del terminale non raggiungibile dall'interfaccia | App mobile | `crates/telefono/src/api/mod.rs:471` | Piccolo | No |
| 8 | Editor: file cambiato sul disco rifiutato invece di chiedere «Sovrascrivi» o «Ricarica» | Finestre | `finestra/src/editor.rs:25-29` | Piccolo | No |
| 9 | Avviso di versione di Claude Code diversa da quella dichiarata | Progetto | — | Piccolo | No |
| 10 | Striscia delle risorse senza CPU totale, conteggi di sessioni e residui Docker | Progetto, richieste | `finestra/src/main.rs:714-749` | Piccolo | No |
| 11 | `porta_in_primo_piano`, campo «attesa» in `elenca_sessioni`, comando `regia` con tutte le operazioni | Progetto, coordinatore | `custode/src/bin/regia.rs`, `strumenti.rs:254` | Piccolo-medio | No |
| 12 | Avviso di contesto alto; «resta bloccata» con una soglia di tempo | Progetto, coordinatore | `finestra/src/mosaico_vista.rs:81`, `server.rs:2156` | Medio | Dà le soglie |
| 13 | Stato e peso «in discussione»; peso di «aspetta un prompt» | Progetto, coordinatore | `protocollo/src/lib.rs:218, 700-709` | Piccolo | Un parere |
| 14 | Telefono: notifiche di uscita con errore e coordinatore fermo | App mobile | `ponte/src/notifica.rs:26-35` | Medio | Per vederle: telefono vero e credenziali |
| 15 | Telefono: chi ha risposto (Mac o telefono) nel custode, ultime azioni per telefono, ultimo collegamento persistente | App mobile | `custode/src/server.rs:1885-1903`, `protocollo/src/lib.rs:208` | Medio | No |
| 16 | Telefono: interruttore del ponte nella barra, ora dell'ultimo evento, limiti di frequenza | App mobile | `finestra/src/main.rs:447`, `ponte/src/coda.rs` | Piccolo | No |
| 17 | Telefono: vista a mosaico e ricerca delle sessioni | App mobile | `app/lib/schermate/` | Medio | No |
| 18 | Più cartelle dei progetti dall'interfaccia | Progetti e pila | `finestra/src/benvenuto.rs:153` | Medio | Decide se servono |
| 19 | Windows e Linux: `HOME` diretto, shell fissa, scorciatoie Ctrl, chiusura ordinata, gabbia Windows, vista web con wry, ponte, pacchetti e aggiornamento, prova con Xvfb, guida | Porting | Vedi sezione | Da piccolo a grande | No; le macchine vere mancano |
| 20 | Sessioni locali: indirizzo di Unsloth e variabili d'ambiente, colore della tessera | Sessioni locali | `custode/src/locale.rs:15`, `finestra/src/main.rs:1770` | Piccolo | No |
| 21 | Server MCP condivisi | Progetto | — | Grande | Decide se servono |
| 22 | Test mancanti dove il codice c'è: `FileSalvato`, terminale libero escluso da `leggi_schermo`, discussione che apre in sola lettura, passaggio Claude/Codex, `/realtime`, argomenti plan, standby e Docker, Codex respinto e 30 minuti per le revisioni, commento del mockup ripulito, ripresa locale, direttiva consegnata, profili server, comandi `regia`, `nome_pulito`; test instabile `figli_e_gruppo` | Varie | Vedi sezioni | Piccolo ciascuno | No |

## Fatto, non provato: serve l'utente

Sul Mac, a mano:

- La giornata d'uso con 10 sessioni (tappa 1) e le impressioni su cui correggere.
- «Consenti» su un permesso vero.
- La dettatura e la voce del coordinatore con un microfono vero, e la richiesta del permesso del microfono.
- ⌘+clic su file, immagini e comandi in una sessione Claude vera; editor con ⌘S, ⌘F, copia e incolla; terminale libero con Invio, ✕ e ⌘W.
- Pannello del mockup: la pagina, i clic, Esc, clic fuori, «Apri nel browser».
- Clic su «Da fare», sui tag e sulla fascia; tasti di ⌘K; Sì e No delle aperture.
- «⏻ Spegni», «Accendi…», «Riapri», passaggio Claude/Codex; configurazione iniziale e «+».
- Alt e tasti morti su tastiera fisica; effetto retrò in primo piano.
- Secondo clic dell'aggiornamento con revisioni o terminali liberi aperti.
- Ponte firmato nell'app installata: voci invisibili a `security`, comportamento a Mac bloccato.
- Sessione locale intera con Unsloth Studio acceso.

Sul telefono vero (servono account Apple e Google e i telefoni):

- Firma e installazione; QR con la fotocamera; Face ID e impronta.
- Notifiche push vere con le credenziali dell'utente; estensione iOS avviata dal sistema; «Consenti» dalla notifica ad app chiusa e telefono bloccato.
- Riquadro sulla Home e Live Activity; lettura ad alta voce e «Mani libere»; chat con il coordinatore acceso.
- Due Mac veri; cambio di rete e collegamento da un'altra rete; ritorno dopo 5 minuti in sfondo; ripristino da backup.

## Deviazioni da registrare in decisioni.md

Scelte già nel codice che le specifiche non dicono: `dai_direttiva` scrive alle sessioni locali senza
clic; il ponte del telefono apre un endpoint in rete; `/voice` tocca le impostazioni globali di
Claude; l'app del telefono in Flutter; il progetto Compose `regia-<id>` al posto dell'etichetta
`regia.session`; la pila chiusa dallo standby a 2 ore; AF_UNIX invece delle named pipe su Windows;
sessioni locali solo col sì dell'utente; senza bubblewrap il revisore non parte; una sola vista web
per volta; il mockup da vedere si riapre dal segno «◆» e non dal clic sulla tessera.

## Rimandato

- Conferma automatica dei ritocchi minori ai mockup: dopo la prima versione.
- Sessioni e mockup su server remoti.
- Tailscale come riserva del collegamento col telefono e scadenza a 30 giorni degli abbinamenti: facoltative nella spec.
