# Conformità di Jarvis CCode alle specifiche

Confronto di Jarvis CCode 0.5.7 (20 dicembre 2026, `main` a 22ca15b), più le modifiche del branch
`rifiniture-avvisi-locali-porting` non ancora su `main` (soglie degli avvisi nelle impostazioni,
indirizzo e variabili di Unsloth, marchio colorato delle sessioni locali, stato «in discussione»,
cartella utente dal sistema, job object e chiusura ordinata su Windows, prova della finestra con
Xvfb nella CI), con il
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
- I buchi della 0.5.5 sul coordinatore e sulle sessioni sono chiusi: confine tra progetti e sola
  lettura vera, una sola sessione in scrittura per cartella, `leggi_schermo` senza la bozza, standby
  del coordinatore con i controlli di quello automatico, `porta_in_primo_piano` e «attesa», domande e
  mockup che sopravvivono al riavvio, avvisi di contesto alto e di sessione bloccata, pesi 7/4,
  comando `regia` con le operazioni dell'MCP, avviso di versione di Claude Code.
- Il telefono è fatto e provato su simulatore iOS ed emulatore Android, mai su un telefono vero:
  notifiche push vere, Face ID, fotocamera, riquadro e Live Activity aspettano l'utente. Dalla 0.5.7
  ci sono anche le notifiche di errore e di coordinatore fermo, chi ha risposto e le ultime azioni
  per telefono, ricerca e mosaico, allarmi nell'app e l'interruttore del ponte nella barra.
- Windows e Linux: la CI è verde sui tre sistemi dalla 0.5.6 (`rilascia.sh` si ferma se non lo è).
  Dalla 0.5.7: shell di login, scorciatoie con Ctrl+Maiusc, pacchetti tar.gz e zip, aggiornamento
  che riconosce il sistema, mockup nel browser, mai `cmd.exe`. Su Windows Codex ora esegue le
  revisioni in un AppContainer. Restano la vista web con wry e l'applicazione automatica dei pacchetti.
- Licenze: `cargo deny check licenses` nella CI; la licenza del progetto è ancora da scegliere.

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
| Fallimento: permesso approvato senza l'utente | Fatto e provato | `risposta_dalla_porta_segnali_rifiutata`, `strumento_solo_dal_coordinatore`, `solo_strumenti_mcp_e_mai_permessi` (comandi `regia`). Eccezione voluta, registrata in `decisioni.md`: `dai_direttiva` scrive alle sessioni locali senza clic |
| Fallimento: card al posto dei terminali | Fatto e provato | Ogni tessera è un terminale `alacritty_terminal`; `tappa-1.md` |
| Vincolo: tutto in Rust | Diverso, per scelta | L'app del telefono è in Flutter/Dart; il nucleo del telefono (`crates/telefono`) è Rust. Registrato in `decisioni.md` |
| Vincolo: niente GPL | Fatto e provato | Effetti retrò riscritti da zero (`finestra/src/retro.rs`); `cargo deny check licenses` nella CI con le licenze ammesse in `deny.toml` (le dipendenze Dart dell'app no). Manca il file `LICENSE`: la licenza la sceglie l'utente |
| Vincolo: nessun servizio esposto in rete | Diverso, per scelta | Socket Unix solo dell'utente (`socket_privato_e_istanza_unica`). Il ponte del telefono apre un endpoint iroh, spento di serie e autenticato (`telefono_spento_di_serie`). Registrato in `decisioni.md` |
| Vincolo: solo macOS | Superato | Si porta su Windows e Linux: vedi la sezione «Windows e Linux» |

## Progetto principale, punto per punto

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Pesi del mosaico 8/7/4 per membro/2/0,55 | Fatto e provato | `protocollo/src/lib.rs:727-746`, `finestra/src/mosaico_vista.rs` | `pesi_in_ordine`, `pesi_in_discussione`. «Aspetta un prompt» pesa 7, la discussione confermata 4 per membro; lo standby esce dal mosaico (`PESO_STANDBY` resta solo nei test) |
| Titolo = nome della cartella, stati nella tessera, clic dà primo piano e tastiera | Fatto e provato | `custode/src/sessione.rs`, `finestra/src/main.rs:1579-1600` | `titolo_con_agenti`; `tappa-1.md` |
| Primo piano che si solleva, «Riduci il movimento» | Fatto e provato | `finestra/src/mosaico_vista.rs` | `tappa-1b.md` |
| Coordinatore in basso con tag e filtro | Fatto, non provato | `finestra/src/fascia.rs`, `coordinatore_vista.rs:16` | `filtro_per_tag` prova la logica; il clic sui tag va fatto a mano |
| «◆ coordinatore: …» dentro la tessera | Fatto e provato | `finestra/src/fascia.rs:355` | Foto in `tappa-4.md` |
| «Da fare» in tre parti, un clic apre sessione o mockup | Fatto, non provato | `coordinatore_vista.rs:74`, `custode/src/richieste.rs:82` | `da_fare_in_corso_e_standby`, `da_fare_in_ordine_di_attesa`; clic veri a mano |
| Striscia delle risorse | Fatto e provato | `finestra/src/striscia.rs` | `risorse_alla_finestra`, `cpu_e_sessioni`, `pila_standby_e_residui`, `residui_solo_di_sessioni_non_vive`. CPU, sessioni nel mosaico, in pila e in standby, residui Docker con clic sulla pulizia |
| Sessioni fuori da Jarvis CCode contate a parte | Fatto e provato | `custode/src/risorse.rs:24` | `fuori_da_regia_esclude_i_discendenti_del_custode` |
| Custode e finestra separati, riaggancio, ripresa con `--resume` | Fatto e provato | `crates/custode`, `stato_file.rs` | `tests/ripresa.rs` (5 test), `sigterm_chiude_le_sessioni` |
| Stato su disco con le richieste aperte | Fatto e provato | `custode/src/stato_file.rs`, `richieste.rs`, `mockup.rs` | `domande_e_mockup_sopravvivono_al_riavvio`, `ripristinati_dopo_il_riavvio`. I permessi aperti non tornano, per scelta: nessuno potrebbe più eseguirli |
| Socket solo dell'utente, segreto per sessione | Fatto e provato | `sistema/src/ipc.rs` | `socket_privato_e_istanza_unica`, `segnale_con_segreto` |
| Comandi riservati esclusi per sessioni, coordinatore e figli, anche dopo uno strumento autorizzato | Credenziali sui tre sistemi, prova con PTY su Unix | `sistema/src/ipc.rs`, `processi.rs`, `custode/src/sessione.rs`, `server.rs` | `andata_ritorno_e_chiusura`, `riconosce_il_processo_della_pty_e_i_suoi_figli`, `il_pid_e_riservato_dalla_nascita_fino_all_uscita_della_pty`, `sessione_e_coordinatore_lasciano_il_permesso_alla_finestra` (diario, richiesta ancora aperta, finestra e CLI esterna), `consenso_dal_telefono_legato_al_contenuto_letto` |
| In sola lettura dati e comandi esclusi, segnali con segreto disponibili | Prove macOS, Linux e Windows | `sistema/src/sola_lettura.rs`, `gabbia.rs`, `custode/src/sessione.rs` | `lucchetto_dalla_pty_solo_segnali_con_segreto`, `i_dati_del_custode_non_sono_un_progetto_ne_una_cartella_di_servizio`, `in_sola_lettura_solo_la_presa_dei_segnali`, `nessuna_concessione_ricorsiva_sui_dati_del_custode`. Limiti in `guida.md` e `decisioni.md` |
| Canale delle sessioni e processi staccati in gabbia | Prova Unix con PTY e custode reali, agenti simulati | `custode/tests/custode.rs`, `custode/src/server.rs`, `mcp.rs` | `strumenti_jarvis_dalle_gabbie_di_claude_codex_e_goose` verifica il rifiuto di `custode.sock` dopo `setsid()`, il segreto errato, la ricerca, le domande di apertura, le discussioni e `apri_sessione` del coordinatore |
| Identità dei client e chiave separata dalle sessioni | Prove di autorizzazione, rinnovo e riconnessione | `protocollo/src/comandi.rs`, `custode/src/server.rs` | `senza_identita_non_si_comanda_anche_quando_non_esistono_pty`, `solo_una_riga_dal_file_privato`, `richieste_da_scollegati_non_ripartono`, `il_revisore_non_legge_le_credenziali` |
| Servizi di lancio e browser | Profili di sistema reali, bus di prova su Linux | `sistema/src/scrittura.rs`, `sistema/src/scrittura/bus.rs`, `custode/src/open.rs` | `macos_separa_i_servizi_di_lancio_da_rete_e_portachiavi`, `nega_i_programmi_di_lancio_ma_conserva_security_e_git`, `open_inoltra_un_solo_url_sulla_presa_dei_segnali`, `file_fisico_del_progetto_esclusivamente_nel_browser`, `filtra_il_bus_e_copre_la_presa_privata_di_systemd` |
| Prese e collegamenti fisici | Prove Unix con file e prese temporanei | `sistema/src/scrittura.rs` | `solo_segnali_anche_con_alias_e_percorsi_relativi`, `i_collegamenti_fisici_rispettano_il_confine_di_scrittura` |
| Richieste fra progetti e al coordinatore | Prove automatiche | `custode/src/server.rs`, `hook.rs`, `strumenti.rs` | `istruzioni_anche_senza_percorso_scrivibile`, `discussione_con_il_coordinatore_solo_se_attivo_e_dopo_conferma`, `strumenti_jarvis_dalle_gabbie_di_claude_codex_e_goose` |
| Server MCP del coordinatore | Fatto e provato | `custode/src/mcp.rs:67-83` | `strumenti_del_coordinatore`, `regia_mcp_strumento_dal_vero` |
| Comando `regia` con le stesse operazioni dell'MCP | Fatto e provato | `custode/src/comandi.rs`, `bin/regia.rs` | `regia_comandi_degli_strumenti_dal_vero`, `comandi_tradotti_negli_strumenti_mcp`, `solo_strumenti_mcp_e_mai_permessi`. Ogni comando manda la stessa `Richiesta::Strumento` dell'MCP, col segreto della sessione |
| Strumento `porta_in_primo_piano` | Fatto e provato | `custode/src/strumenti.rs`, `finestra/src/mosaico_vista.rs` | `primo_piano_e_attesa_dal_coordinatore`, `evidenza_non_cambia_la_tessera_attiva` |
| Avvisi fissi di contesto alto e di memoria | Fatto e provato | `custode/src/allarmi.rs`, `finestra/src/mosaico_vista.rs:81`, `finestra/src/pannello.rs` | `contesto_alto_e_sessione_bloccata`, `contesto_alto_dalla_trascrizione`, `colori_soglia`. Soglie in Impostazioni → Coordinatore (di serie 85% e 10 minuti), mandate al custode con `SoglieAvvisi`: `soglie_dalle_impostazioni`, `soglie_degli_avvisi`, `soglia_del_contesto_dalla_finestra` (`custode/tests/soglie.rs`); il pannello a mano |
| Senza coordinatore: ultimo prompt e ultimo strumento nella scheda | Fatto e provato | `custode/src/schede.rs:38-55` | `scheda_dagli_hook` |
| Stati dagli hook, «sconosciuto», quattro stati separati | Fatto e provato | `protocollo/src/stato.rs`, `custode/src/hook.rs` | 13 test in `stato.rs` |
| Hook per sessione senza toccare le impostazioni globali | Fatto e provato | `custode/src/hook.rs:31-57` | `impostazioni_per_sessione`. Eccezione registrata in `decisioni.md`: `/voice` di Claude Code ricorda la scelta nelle impostazioni globali |
| Versione di Claude Code dichiarata, avviso se diversa | Fatto e provato (la logica) | `sistema/src/programmi.rs` (`CLAUDE_CODE_PROVATA`), `finestra/src/aggiornamento_vista.rs`, `custode/src/lib.rs` | `versione_di_claude_letta_e_confrontata`. L'avviso nella fascia si vede solo con una versione diversa: a mano |
| Nessuna scrittura con richiesta aperta o stato sconosciuto | Fatto e provato | `custode/src/coordinatore.rs`, `pila.rs:27` | `non_scrive_se_aspetta_te`, `non_scrive_se_ferma` |
| Nessun «Sì» preselezionato, la richiesta non sposta la tastiera | Fatto, non provato | `finestra/src/main.rs:1157` | `clic_troppo_presto_ignorato`; lo spostamento del fuoco va guardato a mano |
| Server MCP condivisi tra le sessioni | Scartato dall'utente | — | «Niente condivisione», registrato in `decisioni.md`; lo standby basta per le 30 sessioni (`tappa-2-misura.md`) |
| Ridisegno al più ogni 16 ms, storico di 2000 righe | Fatto e provato | `custode/src/server.rs:26`, `sessione.rs:22` | `righe_solo_cambiate` |
| Etichetta Docker `regia.session` | Diverso, per scelta | `custode/src/pulizia.rs:11`, `sessione.rs` | Si usa il progetto Compose `regia-<id>`; motivo registrato in `decisioni.md` |
| Temi personalizzabili e retrò su tutte o sull'attiva | Fatto e provato | `finestra/src/temi.rs`, `retro.rs` | `tema_toml_rotto_si_ignora`, `profili_validi`; `tappa-5.md` |
| Residui di `spec-regia.md` | Fatto e provato | `finestra/src/foto_mockup.rs`, `custode/src/server_sviluppo.rs`, `finestra/src/affianca.rs`, `custode/src/server.rs` (`Sospendi`), `custode/src/decisioni.rs`, `finestra/src/decisioni_vista.rs` | «Fissare un'istanza» è superato dal mosaico (`decisioni.md`). Le altre cinque, branch `cinque-idee` (`docs/prove/cinque-idee.md`): foto del mockup (`approvazione_con_scheda_e_foto_private`, `immagine_del_mockup_in_png`, `pulisci_foto_*`); server di sviluppo spento all'approvazione (`mockup_spegne_il_server_figlio_solo_all_approvazione`, `mockup_non_spegne_un_server_estraneo`); varianti affiancate (`sincronizza`, foto `cinque-idee-affianca.png`); «Sospendi ora» (`sospendi_*`, `regia_sospendi_solo_dalla_porta_dei_comandi`); registro delle decisioni con «Rivedi decisione» (test in `decisioni.rs` e `custode.rs`). Fuori dal Mac niente foto né sincronizzazione; registro non sul telefono |

## Coordinatore (tappa 4)

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Coordinatore Claude, Codex o nessuno | Fatto e provato | `custode/src/server.rs:569,637`; `finestra/src/pannello.rs:411` | `coordinatore_avviato_e_fermato`; `tappa-4.md` con entrambi |
| Voce nativa e «Voce all'avvio» | Fatto, non provato | `custode/src/lib.rs:159-182` | `voce_all_avvio_del_coordinatore` solo per Claude; manca `/realtime` di Codex; microfono vero a mano |
| Avvisi: fine lavoro, attesa dell'utente, mockup, file salvato, sessione bloccata | Fatto in parte | `server.rs`, `custode/src/avvisi.rs`, `allarmi.rs` | `avviso_arriva_al_coordinatore`, 6 test in `avvisi.rs`, `bloccata_dopo_dieci_minuti_senza_progressi`. Nessun test per «file salvato» |
| Avvisi raggruppati, al più uno ogni 2 minuti, solo a coordinatore libero | Fatto e provato | `custode/src/avvisi.rs:6, 97-122` | `avvisi_raggruppati_ogni_due_minuti`, `avvisi_solo_se_libero` |
| Fine turno nel riepilogo, subito solo se grave (0.3.4) | Fatto e provato | `custode/src/avvisi.rs:6-30` | `fine_turno_*` |
| Coordinatore fuori da mosaico, pila e standby | Fatto, non provato | `custode/src/lib.rs:256` | Nessun test diretto |
| Testo e Invio separati, mai con una richiesta aperta | Fatto e provato | `server.rs:753-773` | `risposta_a_un_permesso_non_blocca_il_coordinatore`, `hook_e_elenco_senza_stallo` |
| Il coordinatore non legge il terminale libero | Fatto, non provato | `custode/src/strumenti.rs:67-71` | Manca il test |
| Il coordinatore non legge quello che l'utente sta scrivendo | Fatto e provato | `custode/src/strumenti.rs` (`taglio_bozza`) | `leggi_schermo_senza_bozza`, `claude_riquadro_di_input_tolto`, `claude_dialogo_resta_leggibile`, `codex_e_goose_solo_con_la_bozza` |
| Strumenti MCP (elenco, schermo, scheda, proposta, apertura, standby, primo piano…) | Fatto e provato | `mcp.rs`, `strumenti.rs` | `proposta_parte_col_clic`, `proposta_non_scrive_con_richiesta_aperta`, `apri_in_sola_lettura_o_chiedendo`, `primo_piano_e_attesa_dal_coordinatore` («attesa» in `elenca_sessioni`), `standby_del_coordinatore_aspetta_i_sottoagenti` (stessi controlli dello standby automatico) |
| Consiglio nella tessera, «Da fare → In corso» | Fatto e provato | `fascia.rs:345-357`, `coordinatore_vista.rs:73-89` | `da_fare_in_corso_e_standby` |
| Schede e tag dopo il riavvio | Fatto e provato | `strumenti.rs:93` | `schede_salvate_e_mandate` |
| Lucchetto nella tessera, conferma e stato sul telefono | Fatto, con test di logica | `finestra/src/lucchetto.rs`, `main.rs`, `sovrapposta.rs`, `telefono/src/stato.rs` | `serve_la_conferma_per_la_stessa_conversazione`, `lucchetto_visibile_senza_perdere_lo_stato` |
| Cambio di ruolo, identità, persistenza e scrittrice unica | Fatto e provato | `custode/src/server.rs`, `stato_file.rs`, `strumenti.rs`, `mcp.rs`, `comandi.rs`, `ponte/src/filtro.rs` | `lucchetto_stessa_conversazione_anche_al_riavvio`, `lucchetto_rifiuta_lavoro_permesso_domanda_e_mockup`, `lucchetto_coordinatore_blocca_ma_nessuna_sessione_sblocca` |
| Standby e cambio di ruolo con aperture, prompt e proposte concorrenti | Fatto e provato | `custode/src/server.rs`, `sessione.rs`, `strumenti.rs` | `lucchetto_standby_non_sottrae_la_scrittrice_al_controllo`, `lucchetto_ripresa_ricontrolla_la_scrittrice`, `lucchetto_e_standby_aspettano_la_conferma_del_prompt_inviato`, `lucchetto_e_standby_non_scartano_la_proposta_da_approvare` |
| Ripresa fallita con trascrizione non verificabile, uscita della PTY o richieste aperte | Fatto e provato | `custode/src/lib.rs`, `server.rs`, `stato_file.rs` | `lucchetto_trascrizione_non_verificabile_riprova_con_resume`, `lucchetto_uscita_prima_della_conferma_conserva_profilo_uuid_e_scheda`, `lucchetto_riavvio_fallito_rinvia_domanda_e_mockup_fino_alla_ripresa` |
| Protezione della memoria di Claude e recupero delle temporanee | Prove macOS e CI multipiattaforma | `custode/src/isolamento.rs`, `temporanee.rs`, `sistema/src/sola_lettura.rs`, `gabbia.rs` | `claude_scrive_la_trascrizione_ma_puo_solo_leggere_le_memorie`, `sessione_in_sola_lettura_anche_da_cmd`, `al_riavvio_recupera_solo_le_temporanee_abbandonate_del_custode`, `se_la_cancellazione_fallisce_si_ritenta_al_riavvio` |
| Hook e socket di Claude con il lucchetto chiuso | Claude Code 2.1.353 su macOS e prove automatiche | `custode/src/isolamento.rs`, `temporanee.rs`, `sistema/src/sola_lettura.rs`, `gabbia.rs` | `hook_senza_shebang_con_here_document_nella_gabbia`, `hook_con_here_document_scrive_solo_nella_propria_sessione`, `ambiente_degli_hook_rifiuta_collegamenti_anche_nel_genitore`, `la_temporanea_lascia_spazio_al_socket_di_claude`, `sessione_in_sola_lettura_anche_da_cmd` |
| Gabbia di sessione estesa alla shell e ai figli | Prove macOS e CI multipiattaforma | `sistema/src/sola_lettura.rs`, `gabbia.rs`, `custode/src/isolamento.rs`, `sessione.rs`, `bin/regia-custode.rs` | `la_shell_legge_il_progetto_e_scrive_solo_dove_permesso`, `sessione_in_sola_lettura_anche_da_cmd`, `lucchetto_shell_in_pty_e_pulizia_temporanea`, `le_eccezioni_non_creano_cartelle_nei_progetti`. Eccezioni e limiti in `decisioni.md` |
| Regole degli agenti e confine del progetto | Fatto e provato | `custode/src/hook.rs` (`esito_confine`), `sessione.rs`, `bin/regia.rs` (`regia confine`) | `sola_lettura_nega_gli_strumenti_di_modifica`, `sola_lettura_nega_anche_dentro`, `confine_nega_fuori_e_lascia_dentro`, `confine_segue_i_collegamenti`, `regia_confine_nega_fuori`, `codex_nel_sandbox_del_progetto`, `goose_con_abbonamento_o_server`, `lucchetto_codex_e_goose_riprendono_col_proprio_id`. Uscire dal modo plan non basta più per modificare |
| Al più una sessione in scrittura per cartella | Fatto e provato | `server.rs` (`gia_in_scrittura`), `aperture.rs` | `una_sola_sessione_in_scrittura_per_cartella`: anche ⌘N, ricerca, primo avvio, telefono e profili portano in vista quella che c'è |
| Discussioni: conferma una per discussione, niente giri, chiusura | Fatto e provato | `server.rs:814-937`, `discussioni.rs` | `discussione_a_tre`, `niente_giri`, `chiusura_sblocca_chi_aspetta`; `tappa-4.md` |
| Aperture in sola lettura da discussioni e sessioni bloccate | Fatto e provato | `custode/src/server.rs` | `discussione_apre_il_progetto_in_sola_lettura`, `lucchetto_aperture_automatiche_anche_loro_in_sola_lettura` |
| Affiancamento e segno animato | Fatto e provato | `coordinatore_vista.rs:23-53`, `fascia.rs:397-411` | `ordine_discussioni_affiancate` |
| Stato «in discussione» | Fatto e provato | `protocollo/src/stato.rs` (`etichetta`, `in_discussione`), `finestra/src/mosaico_vista.rs` (`stato`) | Etichetta «in discussione» nella tessera per chi è in una discussione confermata, tranne se aspetta te; pesi invariati (8/7/4). `in_discussione_visibile_senza_cambiare_i_pesi`, `etichetta_in_discussione`, `pesi_in_discussione`. Il coordinatore lo legge in `elenca_sessioni` (`in_discussione`). Non è una `Sintesi` nuova: il telefono non la mostra |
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
| File cambiato sul disco durante la modifica: si chiede | Fatto e provato | `finestra/src/editor.rs`, `sovrapposta.rs` | `cambiato_sul_disco_sovrascrivi_o_ricarica`; «Sovrascrivi» e «Ricarica dal disco» si fotografano con `REGIA_PROVA_CONFLITTO` (feature `foto`) |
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
| `chiedi_revisione` solo dal coordinatore, consenso per progetto e revisore | Fatto e provato | `server.rs` (`chiedi_revisione`), `revisioni.rs` (`Consensi`) | `revisione_chiesta_confermata_e_letta`, `revisione_rifiutata_non_parte`, `consensi_per_cartella_e_revisore`; `tappa-5.md` |
| Revisore in sola lettura (Codex sui tre sistemi, GLM solo su Unix) | Fatto e provato | `revisioni.rs` (`comando`, `lancia`) | `codex_in_sandbox_di_sola_lettura`, `il_revisore_non_legge_le_credenziali`, `revisione_nella_gabbia_su_windows` |
| `CODEX_HOME` privato per ogni revisione con Codex su Windows, macOS e Linux | Fatto, con test automatici | `custode/src/revisioni.rs`, `custode/src/revisioni/codex_home.rs` | `revisione_nella_gabbia_su_unix` e `revisione_nella_gabbia_su_windows` verificano che la gabbia neghi la scrittura nella cartella dell'utente e che il suo `config.toml` resti intatto. Le prove di `codex_home` coprono la configurazione minima, il rifiuto dei collegamenti e i controlli sul rinnovo di `auth.json`. |
| Rapporto `N.md`, stato nella tessera, `leggi_revisione` come dati | Fatto e provato | `finestra/src/revisioni_vista.rs:113`, `server.rs:1336` | `i_numeri_continuano_dopo_i_rapporti_vecchi` |
| Uso degli strumenti con i segreti oscurati | Fatto e provato | `revisioni.rs` (`oscura`) | `i_segreti_nei_comandi_non_escono` |
| Promemoria di sicurezza ogni N ore su Unix | Fatto e provato | `server.rs` (`promemoria_sicurezza`) | `promemoria_solo_con_commit_nuovi` |
| Rifiuto di Codex per le revisioni di sicurezza e limite di 30 minuti | Fatto e provato su Unix | `server.rs` (`chiedi_revisione`), `revisioni.rs` (`sorveglia`) | `codex_respinto_per_le_revisioni_di_sicurezza`, `revisione_fermata_alla_scadenza` |

## Sessioni locali, Codex, Goose, profili

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Ambiente da `unsloth start --no-launch`, mai su disco; elenco modelli | Fatto e provato | `custode/src/locale.rs:198-232` | `ambiente_di_unsloth`, `modelli_caricati_per_primi`; `modelli-locali.md` |
| Caricamento ottimizzato (cache q8_0, uno slot, prompt ridotto) | Fatto e provato | `locale.rs:63-96`, `server.rs:506-526` | `ottimizza_scende_con_la_memoria`; misure in `modelli-locali.md` |
| Indirizzo di Unsloth configurabile | Fatto e provato | `custode/src/locale.rs` (`Impostazioni`, `indirizzo_valido`), `finestra/src/locali_vista.rs` | Campo in «Nuova sessione» → Unsloth Studio, solo indirizzi di questo Mac, mandato al custode con `ImpostazioniLocali`: `indirizzo_e_variabili_dalle_impostazioni`, `indirizzo_di_unsloth_solo_locale`; il campo a mano |
| Variabili per i modelli locali (attribuzione, traffico non essenziale, cache, contesto) | Fatto e provato | `locale.rs` (`completa_ambiente`), `server.rs` (`prepara_locale`) | `CLAUDE_CODE_ATTRIBUTION_HEADER=0`, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, `DISABLE_PROMPT_CACHING=1`, `CLAUDE_CODE_MAX_CONTEXT_TOKENS` dal contesto caricato, più le variabili scelte dall'utente (mai chiave e indirizzo): `indirizzo_e_variabili_dalle_impostazioni`, `variabili_delle_sessioni_locali`. Con Unsloth vero non provato |
| Ripresa di una sessione locale con lo stesso modello | Fatto, non provato | `stato_file.rs:14-16`, `server.rs:401` | Manca il test |
| Tessera «locale · modello» con un colore suo | Fatto e provato | `finestra/src/mosaico_vista.rs` (`marchio`) | Marchio viola «locale · modello», verde «Codex», azzurro «Goose», gli stessi colori del pannello «Nuova sessione»: `marchio_locale_col_suo_colore`; a vista a mano |
| Sessioni locali solo col sì dell'utente; direttive del coordinatore | Fatto e provato a metà | `server.rs:702-728, 1086-1104` | `sessione_locale_solo_con_il_si_dell_utente`; per `dai_direttiva` solo il rifiuto è provato |
| Pannello «Nuova sessione con…» (⇧⌘N) con ★ | Fatto, non provato | `finestra/src/locali_vista.rs` | A mano |
| Prova intera nell'app con Unsloth acceso | Fatto e provato | — | 20 dicembre 2026, app 0.5.8 con Unsloth Studio e Qwen3.5-9B (Q4_K_XL, contesto 64k): `regia locale` apre la sessione, marchio viola «locale · Qwen3.5-9B», legge `LEGGIMI.md` e scrive `RISPOSTA.md` corretto, torna a «aspetta un prompt». Circa 5 minuti per un compito minimo (80 token in quasi 3 minuti), Mac al 32% di memoria libera: troppo lenta per l'uso diretto, adatta a piccoli compiti in sottofondo. Restano da provare un indirizzo diverso da 127.0.0.1:8888 e le variabili in più |
| Comandi `regia profili`, `apri-con`, `locale`, `profilo-predefinito` | Fatto, non provato | `bin/regia.rs:361-372` | Manca il test; sintassi diversa dalla spec |
| ★ predefinito solo dall'utente, tolto se il coordinatore lo sostituisce | Fatto e provato | `profili.rs:162-185` | Test in `profili.rs` |
| Profili server Anthropic/OpenAI, file di impostazioni esterno | Fatto e provato | `profili.rs:139, 218-268` | `la_chiave_non_esce`, `goose_con_abbonamento_o_server` |
| Sessione legata al profilo approvato | Fatto e provato per Goose | `profili.rs:72`, `server.rs:450-503` | `impronta_cambia_con_il_server`, `profilo_cambiato_…`; il ramo dei profili server senza test d'insieme |
| Claude Code, Codex e Goose in scrittura, coordinatore | [Prova di Claude Code e Codex su macOS](decisioni.md#sessioni-in-scrittura-e-coordinatore-21-dicembre-2026) e test automatici | `custode/src/sessione.rs`, `server.rs`, `sistema/src/scrittura.rs` | `strumenti_jarvis_dalle_gabbie_di_claude_codex_e_goose`, `pty_filtra_le_chiavi_solo_in_lettura`, `coordinatore_avviato_e_fermato`, `coordinatore_codex_in_gabbia_fuori_dai_dati_del_custode` |
| Basi dei progetti, ripresa e protezione dei dati | Test Unix | `sistema/src/scrittura.rs`, `scrittura/linux.rs`, `custode/src/stato_file.rs` | `protegge_tutte_le_basi_e_i_dati_anche_per_il_coordinatore`, `protegge_i_dati_anche_dentro_il_montaggio_scrivibile`, `sessione_codex_con_hook_e_ripresa`, `prima_ripresa_usa_le_cartelle_della_finestra_anche_con_lo_stato_vecchio` |
| Bypass di Codex solo in gabbia, ripiego con avviso solo su Windows e su Linux senza bubblewrap | Test automatici | `custode/src/sessione.rs`, `sistema/src/scrittura.rs` | `scrittura_senza_gabbia_solo_se_manca_bubblewrap`, `codex_bypass_solo_in_gabbia_anche_alla_ripresa`, `ripiego_in_scrittura_solo_se_manca_il_motore_e_avvisa`, `codex_e_goose_non_partono_sulla_base_intera`, `intermedio_in_scrittura_rimuove_solo_le_variabili_del_custode` |
| Avvisi per cartelle assenti o cambiate anche con Goose in scrittura | Test Unix | `custode/src/sessione.rs`, `server.rs`, `finestra/src/main.rs` | `avvisi_per_le_cartelle_assenti_e_cambiate_anche_dopo_la_riconnessione`, `strumenti_jarvis_dalle_gabbie_di_claude_codex_e_goose`, `sessione_goose_con_estensione_e_ripresa`, `errore_del_custode_nel_registro_e_nell_avviso` |
| Lucchetto, profili temporanei e ripresa della singola conversazione | Test automatici | `custode/src/isolamento.rs`, `temporanee.rs` | `sessioni_nascondono_i_segreti_e_conservano_il_proprio_login`, `appcontainer_legge_solo_la_propria_conversazione_dal_profilo_ridotto`, `codex_scrive_solo_i_servizi_del_profilo_privato`, `al_riavvio_recupera_i_turni_codex_senza_sovrascrivere`, `ripresa_codex_aggiunge_turni_solo_al_proprio_file`, `ripresa_codex_conserva_entrambe_le_versioni_in_conflitto` |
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
| Nome del telefono senza caratteri invisibili | Fatto e provato | `protocollo/src/telefono.rs:160` | `nome_del_telefono_ripulito` |
| QR letto con la fotocamera | Fatto, non provato | `app/lib/schermate/abbina.dart` | Fotocamera vera su telefono vero |
| Chiavi del telefono solo sul dispositivo, senza backup | Fatto, non provato | `app/lib/custodia.dart` | `identita_e_chiave`, ripristino da backup su telefono vero |
| Biometria all'avvio, dopo 5 minuti in sfondo o senza tocchi | Fatto e provato (automatico) | `app/lib/sblocco.dart` | `sblocco_test`, `app_test`; Face ID e impronta veri a mano |
| «Consenti» con biometria, solo per il comando letto | Fatto e provato | `ponte/src/filtro.rs`, `custode/src/server.rs:1889` | `consenti_letto_vale_solo_per_il_contenuto_letto`; prova completa |
| Domande, proposte, aperture, revisioni, discussioni dal telefono | Fatto e provato | `app/lib/schermate/attese.dart` | Test Flutter; `proposta_e_apertura_e_revisione_e_discussione` |
| Autenticazione all'aggancio, filtro delle richieste, elenco «Mai» | Fatto e provato | `ponte/src/ponte.rs:367-398`, `filtro.rs` | `sconosciuto_rifiutato`, `cliente_revocato`, 5 test del filtro |
| Limiti di frequenza delle richieste | Fatto e provato | `ponte/src/coda.rs`, `ponte.rs` | `riga_troppo_lunga`, `telefono_lento_chiuso`, `raffica_poi_rifiuto`, `troppe_richieste_rifiutate_senza_chiudere`, `freno_unico_per_telefono`: un freno per telefono, le richieste in più rifiutate senza chiudere |
| Portachiavi del Mac con sigillo | Fatto e provato (archivio in memoria) | `ponte/src/archivio.rs` | 15 test in `archivio.rs` |
| Ponte firmato nell'app, voci invisibili a `security`, Mac bloccato | Fatto, non provato | `finestra/impacchetta.sh`, `risorse/diritti-ponte.plist` | Prova a mano sull'app firmata |
| Custode che accende, riaccende e ricorda il ponte; spento di serie | Fatto e provato | `custode/src/telefono.rs` | `custode/tests/telefono.rs` (6 test) |
| Impostazioni → Telefono: QR, elenco, revoca immediata | Fatto e provato | `finestra/src/telefono_vista.rs` | `revoca_chiude`, `revoca_dimentica_le_notifiche` |
| Spegnere il ponte dalla barra in alto | Fatto e provato | `finestra/src/main.rs` (9f6f64e) | `interruttore_nella_barra`; il clic a mano |
| Ultime azioni per telefono, e chi ha risposto nel custode | Fatto e provato | `ponte/src/ponte.rs`, `custode/src/server.rs`, `finestra/src/telefono_vista.rs` (a5f0236) | `risposta_dal_telefono_registrata_per_dispositivo`, `ultime_azioni_del_telefono`, `azioni_del_telefono_nel_custode`; l'ultimo collegamento resta dopo un riavvio (`ultimo_collegamento_dopo_un_riavvio`, `ultimo_collegamento_ricordato`) |
| Scadenza dell'abbinamento a 30 giorni (facoltativa) | Mancante | — | — |
| iroh diretto o relay, relay proprio senza i server di n0 | Fatto e provato sullo stesso Mac | `ponte/src/ponte.rs:179-192`, `telefono/src/cliente.rs:181-187` | `relay_proprio_dal_telefono`; altra rete e relay vero mai provati |
| Misure da un'altra rete e latenza di un tasto | **Mancante** | — | Serve un secondo computer o un hotspot |
| Schermi al più 10 al secondo, solo la sessione aperta | Fatto e provato | `ponte/src/dosatore.rs` | 7 test del dosatore, `righe_solo_della_sessione_aperta` |
| Elenco delle sessioni con stato, scheda, risorse, pila e standby | Fatto e provato | `app/lib/schermate/sessioni.dart` | Test Flutter; prova completa |
| Vista a mosaico e ricerca delle sessioni sul telefono | Fatto e provato (automatico) | `app/lib/schermate/sessioni.dart`, `telefono/src/stato.rs` (14165a0, 125b5f1) | Test Flutter della ricerca e delle anteprime, `anteprime_di_tutte_le_sessioni`, `anteprime_del_mosaico`; prova sull'emulatore con foto |
| Terminale: colori, dal vivo, zoom, tasti speciali, sessione ferma mentre scrivi | Fatto e provato | `app/lib/schermo.dart`, `terminale_pittore.dart`, `schermate/terminale.dart` | Test Flutter, `byte_dei_tasti`; prova completa |
| Storico del terminale (scorrere indietro) | Fatto e provato (automatico) | `app/lib/schermate/terminale.dart`, `app/lib/prova.dart` | Test Flutter del trascinamento oltre il bordo, «In fondo» e ritorno scrivendo; anche in «Prova senza Mac» |
| Dettatura che riempie il campo senza inviare | Fatto, non provato | `app/lib/dettatura.dart` | Microfono vero su telefono vero |
| Nuova sessione con profili e ricerca dei progetti | Fatto e provato | `app/lib/schermate/nuova.dart` | `nuova_test`; prova completa |
| Coordinatore come chat a bolle, modo spento/Claude/Codex | Fatto e provato (automatico) | `schermate/coordinatore.dart`, `custode/src/trascrizione.rs` | `coordinatore_test`, `claude_solo_testi`, `codex_e_il_suo_file`; col coordinatore acceso solo a mano |
| Lettura ad alta voce e «Mani libere», mai verso «Consenti» | Fatto, non provato | `app/lib/lettore.dart` | `fase3_test`; sintesi e microfono veri |
| Revisioni e rapporti, mockup attraverso il ponte | Fatto e provato | `ponte/src/mockup.rs`, `schermate/mockup.dart` | `mockup_dal_telefono_solo_varianti_approvate`, `senza_biscotto_vietato`; prova completa |
| Notifiche cifrate da capo a capo, inviate dal Mac ad APNs e FCM senza server di mezzo | Fatto e provato contro server finti | `ponte/src/notifica.rs`, `postino.rs`, `vedetta.rs` | `collasso_opaco`, `apns_senza_chiaro`, 9 test della vedetta, 7 contro server finto; **invio vero con le credenziali dell'utente mai fatto** |
| Decifrazione sul telefono: estensione iOS e servizio Android | Android provato su emulatore, iOS no | `app/ios/Notifiche/`, `NotificheCifrate.kt` | L'estensione iOS la avvia solo un iPhone vero con APNs |
| «Consenti…» e «Nega» dalla notifica | Fatto, provato in parte | `app/ios/Runner/AppDelegate.swift`, `app/lib/notifiche.dart` | `notifiche_test` (11); tocco vero ad app chiusa e telefono bloccato a mano |
| Notifiche di uscita con errore e di coordinatore fermo | Fatto e provato contro server finti | `ponte/src/notifica.rs`, `custode/src/server.rs` (a5f0236) | `uscita_con_errore_annunciata`, `uscita_con_errore_dopo_il_ritardo`, `coordinatore_fermo_e_ripartito`, `uscita_e_coordinatore_fermo`; invio vero come le altre notifiche |
| Allarmi di contesto alto e sessione bloccata nell'app | Fatto e provato (automatico) | `app/lib/`, `telefono/src/stato.rs` (14165a0) | `allarmi_della_sessione`; prova sull'emulatore (125b5f1). Le soglie sono quelle del Mac: l'app mostra ciò che arriva con `Evento::Attenzione` |
| Credenziali push nel portachiavi del Mac, «Notifica di prova» | Fatto e provato | `ponte/src/ponte.rs:326-357` | `credenziali_dal_custode_nel_portachiavi`, `prova_notifica_a_tutti` |
| Collegamenti simultanei e indipendenti a più Mac | Fatto e provato in locale | `telefono/src/api/mod.rs`, `telefono/src/lib.rs`, `app/lib/mac_abbinati.dart` | `due_mac_stesso_id_chiavi_e_comandi_separati` con due ponti iroh su loopback, `piu_mac_test.dart` con un Mac irraggiungibile. Restano da provare due Mac fisici e i relay esterni |
| Vista unica, filtro persistente e azioni per Mac e sessione | Fatto e provato (automatico) | `app/lib/schermate/sessioni.dart`, `custodia.dart` | `piu_mac_test.dart` e `prova_test.dart` con gli stessi numeri di sessione, richiesta e revisione su due Mac |
| Notifiche aperte sul Mac di origine anche con un filtro | Provato in parte | `mac_abbinati.dart`, `main.dart`, `Condivisa.swift`, `NotificheCifrate.kt` | `piu_mac_test.dart` con notifiche simulate e `testGruppoPerMacESessione` per il raggruppamento iOS. Manca la consegna APNs e FCM su dispositivo |
| Riquadro «Ti aspettano» e Live Activity | Provato in parte | `app/lib/mac_abbinati.dart`, `app/ios/Riquadro/`, `WidgetAttese.kt` | Test Flutter sul totale delle attese anche con filtro e dopo la rimozione di un Mac. Manca la prova sulla schermata Home vera |
| Relay del Mac seguito dal telefono | Fatto e provato (automatico) | `telefono/src/cliente.rs:181-187` | Test Flutter e Rust |
| Ora dell'ultimo evento ricevuto | Fatto e provato (automatico) | `app/lib/` | `quanto fa l'ultimo evento`, `ora dell'ultimo evento nella barra, anche da scollegati` (test Flutter) |
| Firma e installazione su telefoni veri | **Parziale** | `app/strumenti/pacchetto-play.sh` | Servono account Apple e Google e i telefoni |
| «Prova senza Mac» con Mac mini e MacBook finti | Fatto e provato (automatico) | `app/lib/prova.dart`, `main.dart` | `prova_test.dart` con entrambi i Mac. Aggiornate le prove d'integrazione per la vista unita e i filtri |
| PIN invece dell'impronta su Android non scollega (0.5.2) | Fatto e provato | — | Prova completa, passo 14 |

## Windows e Linux

La CI gira a ogni push, su ogni branch, su macOS, Linux e Windows (`.github/workflows/ci.yml`) ed è
verde sui tre sistemi dalla 0.5.6 (cba64f3, efad59d, 27eca18). Su Windows si compila tutto il
workspace e si provano `sistema`, `protocollo`, `mosaico` e le revisioni di `custode`. Le prove
d'insieme di custode e ponte girano solo su Unix. Su Linux, dopo le prove, la finestra vera parte
su uno schermo virtuale. Dalla 0.5.7 due job impacchettano Linux e Windows e provano
l'installazione in una casa finta. Nessuna prova su un PC Windows o Linux vero.

| Requisito | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Tutto ciò che dipende dal sistema in un crate solo | Fatto e provato su Mac e Linux | `crates/sistema` | Test per modulo; CI Linux |
| Cartelle XDG e AppData; casa dell'utente | Fatto e provato | `sistema/src/cartelle.rs` | La casa viene da `std::env::home_dir` (`HOME` o passwd su Unix, `USERPROFILE` o il profilo su Windows); nessun punto legge più `HOME` da sé (resta solo nell'elenco delle variabili passate ai revisori). `cartelle_distinte_e_dentro_la_casa` |
| Canale finestra↔custode | Fatto, diverso dalla spec | `sistema/src/ipc.rs` | AF_UNIX anche su Windows invece delle named pipe (motivato in `ipc.rs:10-16`) |
| Misure di memoria, CPU e figli | Fatto su Linux, base su Windows | `sistema/src/processi.rs` | Nessun test dei figli su Windows |
| Chiusura ordinata su Windows | Fatto e provato in CI, con un limite | `sistema/src/processi.rs` (`segnala_gruppo`, `lega_i_discendenti`), `custode/src/bin/regia-custode.rs` | Il custode si lega i discendenti con un job object che li chiude quando esce, anche se crolla: `figli_legati_su_windows`. Riaggancia e Termina mandano Ctrl-Break al gruppo, che il programma gestisce: `chiusura_ordinata_su_windows`. **Limite:** Ctrl-Break parte solo verso i gruppi nella console di chi chiama; il custode è staccato e le sessioni stanno in ConPTY, quindi per loro resta `TerminateProcess` dopo i 3 secondi della chiusura gentile |
| Sospensione su Windows | Mancante | `processi.rs` | Non serve finché non c'è «Sospendi» a mano (residuo di `spec-regia.md`); lo standby chiude e riprende |
| Sessioni su Linux e Windows | Fatto, provato su Mac e Linux | `sistema/src/programmi.rs` (`nella_shell_di_login`), `custode/src/sessione.rs` (52f13ee, 48677f6) | La shell di login dell'utente (`$SHELL` POSIX, altrimenti zsh, bash o sh) invece di `/bin/zsh -ilc`. Su Windows i programmi si cercano con `.exe`/`.cmd`/`.bat` e **mai con `cmd.exe`**: un `.exe` parte da solo, un comando di npm parte come `node.exe` col suo script, un altro `.cmd`/`.bat` si rifiuta (prova `cfg(windows)` con «a & calc»). Claude vero su Windows non provato |
| Gabbia dei revisori su Linux (bwrap) | Fatto e provato | `custode/src/revisioni.rs` (`in_sandbox`, `argomenti_bwrap`) | `il_revisore_non_legge_le_credenziali` obbligatorio in CI |
| Gabbia dei revisori su Windows (AppContainer) | Fatto e provato | `sistema/src/gabbia.rs`, `custode/src/revisioni.rs`, `.github/workflows/ci.yml` | In `sistema` le prove `la_gabbia_concede_solo_il_necessario`, `le_concessioni_si_tolgono_alla_fine` e `node_nella_gabbia` verificano accessi, revoca e avvio di Node. In `custode` la prova `revisione_nella_gabbia_su_windows` usa uno shim npm e verifica il rapporto e la pulizia. Node è obbligatorio nella CI Windows. |
| Vista web dei mockup con wry | **Mancante** | `finestra/src/vista_web_altri.rs` (4c1d511) | Fuori dal Mac «Apri nel browser» apre la pagina, solo se locale (localhost o file della cartella della sessione). wry non entra ora: GPUI su Linux non è GTK |
| Scorciatoie con Ctrl fuori dal Mac | Fatto e provato | `finestra/src/scorciatoie.rs` (21430fe) | Ctrl+Maiusc al posto di ⌘ (Ctrl da solo resta alle sessioni), Ctrl+clic, Ctrl+, , F1, Ctrl nei campi di testo; etichette e guida col tasto del sistema. Test in `scorciatoie.rs`; tasti veri su Linux e Windows mai |
| Ponte del telefono fuori dal Mac | **Parziale** | `ponte/src/main.rs` | Niente portachiavi; su Windows compila (Ctrl-C al posto dei segnali Unix), le prove solo su Unix |
| Pacchetti tar.gz e zip, aggiornamento senza strumenti del Mac | Fatto e provato in CI, con un limite | `finestra/impacchetta-linux.sh`, `impacchetta-windows.ps1`, `aggiornamenti.rs` (c132913) | Job `pacchetto-linux` e `pacchetto-windows`: impacchettano, installano in una casa finta, controllano sha256. L'aggiornamento cerca il pacchetto del sistema; una release senza non si propone. **Limite:** fuori dal Mac il clic apre la pagina della release, l'applicazione automatica del pacchetto non c'è. Senza firma (SmartScreen la prima volta) |
| `rilascia.sh` rifiuta se la CI non è verde | Fatto, non provato | `finestra/rilascia.sh:25-29` (88725fb) | Da vedere al prossimo rilascio |
| Prova della finestra su Linux con Xvfb | Fatto e provato, senza foto | `ci/linux/prova-finestra.sh`, job Linux della CI | La finestra vera parte su Xvfb con il Vulkan software di Mesa e cartelle temporanee, avvia il custode, si collega e dopo 20 secondi è ancora in piedi. Provata anche nel container `ci/linux/Dockerfile`. **Limite:** la foto no: `render_to_image` di GPUI su Linux non c'è e lo schermo di Xvfb fotografato resta nero |
| Guida e README per Linux e Windows | **Parziale** | `docs/guida.md` | La guida descrive le gabbie di Linux e Windows, i limiti di AppContainer e i tasti. Manca l’installazione dai pacchetti |

## Aggiunte richieste durante il lavoro

| Richiesta | Stato | Dove | Prova o cosa manca |
| --- | --- | --- | --- |
| Coordinatore sempre aperto: si riapre da solo, si ferma dopo tre cadute in due minuti, «Riapri» (0.5.2) | Fatto e provato nel custode | `custode/src/server.rs:312-336, 598-634`, `finestra/src/fascia.rs:27-80` | `coordinatore_chiuso_si_riapre_da_solo`. «Riapri» a mano; il messaggio di `server.rs:631` rimanda a «⇄» invece che a «Riapri» |
| «⏻ Spegni» con conferma, «Accendi Claude» o «Accendi ChatGPT» (0.5.2) | Fatto, non provato | `fascia.rs:248-300` | Clic a mano |
| Passaggio del coordinatore tra Claude e Codex (0.3.3) | Fatto, non provato | `fascia.rs:205`, `server.rs:637` | Manca il test |
| Cartella dei progetti sempre in vista (0.5.1) | Fatto e provato | `finestra/src/main.rs:480-498` | `cartella_dei_progetti_in_alto`; clic a mano |
| Configurazione iniziale cartella → coordinatore → progetti, «Rifai la configurazione iniziale…» (0.5.3) | Fatto, non provato | `finestra/src/benvenuto.rs:18-200`, `main.rs:2537, 2633` | `primo_avvio_solo_senza_file`, `primo_avvio_giro_completo`; il giro dei tre passi a mano. Una cartella che ha già una sessione in scrittura non ne apre una seconda (`una_sola_sessione_in_scrittura_per_cartella`) |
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
| 1 | Licenza del progetto e file `LICENSE` | Progetto | — | Piccolo | Sceglie la licenza |
| 2 | ~~Telefono: notifiche di uscita con errore e coordinatore fermo~~ | App mobile | `ponte/src/notifica.rs` | Fatto nella 0.5.7 (a5f0236) | Per vederle: telefono vero e credenziali |
| 3 | ~~Telefono: chi ha risposto nel custode, ultime azioni per telefono, ultimo collegamento persistente~~ | App mobile | `custode/src/server.rs`, `ponte/src/ponte.rs` | Fatto nella 0.5.7 (a5f0236) | No |
| 4 | ~~Telefono: vista a mosaico e ricerca delle sessioni, allarmi nell'app~~ | App mobile | `app/lib/schermate/` | Fatto nella 0.5.7 (14165a0, 125b5f1) | No |
| 5 | ~~Telefono: interruttore del ponte nella barra in alto~~ | App mobile | `finestra/src/main.rs` | Fatto nella 0.5.7 (9f6f64e) | No |
| 6 | ~~Stato «in discussione» nella sintesi~~ | Progetto, coordinatore | `protocollo/src/stato.rs` | Fatto nel branch `rifiniture-avvisi-locali-porting` (etichetta nella tessera, pesi invariati) | No |
| 7 | ~~Residui di `spec-regia.md`: foto del mockup nello storico, spegnere il server di sviluppo, varianti con scorrimento sincronizzato, «Sospendi» a mano, registro delle decisioni~~ | Spec precedente | vedi sopra | Fatto nel branch `cinque-idee` | No; registro sul telefono da fare in Flutter |
| 8 | ~~Soglie degli avvisi fissi (85%, 10 minuti) nelle impostazioni~~ | Coordinatore | `custode/src/allarmi.rs`, `finestra/src/pannello.rs` | Fatto nel branch `rifiniture-avvisi-locali-porting` | No |
| 9 | Più cartelle dei progetti dall'interfaccia | Progetti e pila | `finestra/src/benvenuto.rs:153` | Medio | Decide se servono |
| 10 | Windows e Linux: vista web con wry, applicazione automatica dei pacchetti fuori dal Mac, ponte senza portachiavi, chiusura gentile delle sessioni in ConPTY, foto della finestra su Linux, guida per installare | Porting | Vedi sezione | Da piccolo a grande | No, ma mancano le macchine vere |
| 11 | ~~Sessioni locali: indirizzo di Unsloth e variabili d'ambiente, colore della tessera~~ | Sessioni locali | `custode/src/locale.rs`, `finestra/src/locali_vista.rs`, `mosaico_vista.rs` | Fatto nel branch `rifiniture-avvisi-locali-porting` | Prova con Unsloth vero |
| 12 | Test mancanti dove il codice c'è: `FileSalvato`, terminale libero escluso da `leggi_schermo`, discussione che apre in sola lettura, passaggio Claude/Codex, `/realtime`, standby e Docker, commento del mockup ripulito, ripresa locale, direttiva consegnata, profili server, comandi `regia profili`/`apri-con`/`locale`/`profilo-predefinito`; figli dei processi su Windows | Varie | Vedi sezioni | Piccolo ciascuno | No |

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
- L'avviso di versione di Claude Code nella fascia, con una versione installata diversa dalla 2.1.353.
- Sessione locale intera con Unsloth Studio acceso, anche con un indirizzo diverso da 127.0.0.1:8888 e con variabili in più; il marchio viola nella tessera.
- Le due soglie degli avvisi in Impostazioni → Coordinatore, cambiate e viste scattare.

Sul telefono vero (servono account Apple e Google e i telefoni):

- Firma e installazione; QR con la fotocamera; Face ID e impronta.
- Notifiche push vere con le credenziali dell'utente; estensione iOS avviata dal sistema; «Consenti» dalla notifica ad app chiusa e telefono bloccato.
- Riquadro sulla Home e Live Activity; lettura ad alta voce e «Mani libere»; chat con il coordinatore acceso.
- Due Mac veri; cambio di rete e collegamento da un'altra rete; ritorno dopo 5 minuti in sfondo; ripristino da backup.

Su un PC Windows o Linux vero (nessuno a disposizione):

- Claude Code e Codex nelle sessioni; tasti Ctrl+Maiusc su tastiera fisica; installazione dai pacchetti e aggiornamento; chiusura del custode con le sessioni aperte su Windows.

## Deviazioni registrate in decisioni.md

Registrate il 20 dicembre 2026: `dai_direttiva` scrive alle sessioni locali senza clic; il ponte del
telefono apre un endpoint iroh; `/voice` tocca le impostazioni globali di Claude Code; l'app del
telefono in Flutter; il progetto Compose `regia-<id>` al posto dell'etichetta `regia.session`; i
server MCP condivisi scartati; «fissare un'istanza» superato dal mosaico. È registrata anche
la scelta di AppContainer per le revisioni con Codex su Windows.

Restano da registrare: la pila chiusa dallo standby a 2 ore; AF_UNIX invece delle named pipe su
Windows; su Linux senza bubblewrap il revisore non parte; una sola vista web per volta; il mockup da vedere si
riapre dal segno «◆» e non dal clic sulla tessera.

## Rimandato

- Conferma automatica dei ritocchi minori ai mockup: dopo la prima versione.
- Sessioni e mockup su server remoti.
- Tailscale come riserva del collegamento col telefono e scadenza a 30 giorni degli abbinamenti: facoltative nella spec.
