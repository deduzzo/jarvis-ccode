# Tappa 2 «Richieste» — prove

Prove del 2026-12-19 su Mac con 32 GB e Claude Code 2.1.353, con il custode in release. Le
cartelle sono sotto `progetto-prova`, già fidata; nessuna impostazione dell'utente è stata toccata.

## Permessi e domande dal vero

Per questa prova la sessione è partita con `claude --permission-mode default`, così il permesso
viene chiesto davvero. Le risposte sono passate dalla porta comandi, la stessa del pulsante.

| Prova | Esito |
|---|---|
| «Nega» a `touch prova-t2.txt` | Claude: «Denied by PermissionRequest hook», con «Negato dall'utente in Regia.»; file non creato |
| Domanda `AskUserQuestion` (Blu/Rosso), risposta «Blu» da Regia | Claude: «Answered Claude's questions: … → Blu», poi «Hai scelto Blu.» |
| Permesso aperto in Regia e dialogo nel terminale insieme; Esc nel terminale | dialogo visibile nel terminale mentre Regia aspettava; dopo Esc la richiesta in Regia si chiude subito (l'hook muore, il custode se ne accorge) |
| «Consenti» | **da provare all'utente**: approvare un permesso è un'azione sua |

## Standby dal vero

5 sessioni vere (`s01..s05`, senza prompt), pila dopo 1 minuto e standby dopo 1 minuto di pila
(impostati dalla porta comandi solo per la prova; i valori normali sono 30 minuti e 2 ore).

- Pila dopo 76 s, standby dopo un altro minuto, tutte insieme; uscita entro 1 s.
- Memoria liberata, misurata per ciascuna subito prima della chiusura: 443–446 MB a sessione,
  **2,2 GB in tutto**. La memoria delle sessioni di Regia è passata da 2,2 GB a 0.
- La memoria libera del Mac (indice di `memory_pressure`) è rimasta al 69 %: con tanta memoria
  libera il sistema comprimeva già le sessioni ferme, e l'indice cambia poco.
- Dei ≈ 445 MB di una sessione, ≈ 370 MB sono dei server MCP (Firebase e Playwright, avviati con
  `npm exec`, e DaVinci Resolve): la striscia delle risorse lo mostra.
- Ripresa: `riprendi` della sessione 3 la riapre con lo stesso id nella sua cartella.

La prova ha trovato un difetto: chiudendosi, una sessione in standby scriveva ancora e risultava
«fuori dalla pila» per un attimo. Corretto: dopo lo standby gli annunci della pila si ignorano
(test `standby_e_ripresa_stesso_id`, con un programma di prova che scrive alla chiusura).

## Prova visiva (foto interne della finestra)

«Da fare (3)» in alto; la striscia delle risorse («Mac 69 % libera · Regia … · MCP … · fuori 1»);
nella barra delle tessere: «Consenti» e «Nega» per un Bash intero, solo «Nega» per un Write (del
contenuto non si vede niente), le opzioni della domanda con «Terminale». La prova ha trovato la
barra di una tessera stretta che nascondeva il nome della sessione: corretto.

## Revisioni

- Codex (un passaggio) sul canale dei permessi: corretti 5 punti (risposta tardiva, risposta dopo
  l'uscita, hook morto, pulizia con una fotografia vecchia, domande con lo stesso testo); uno
  lasciato come decisione (due richieste uguali in corsa si chiudono insieme, esito sicuro).
- Revisione automatica di sicurezza (due giri): da Regia si consente solo ciò che si vede per
  intero. Caratteri ammessi a elenco, a capo visibili, nessun campo oltre quello mostrato e quelli
  innocui; per Write, Edit, MCP, Glob e Grep da Regia si può solo negare.

## Da provare a mano

- «Consenti» su un permesso vero, dalla tessera.
- I clic su «Da fare», su un'opzione di una domanda e su «Terminale».
- Una sessione in standby scelta dalla ricerca (⌘K), segnata con ◌.

## Revisione finale (opus, un passaggio di correzioni)

Nessun problema critico; i cinque punti delicati e gli invarianti di sicurezza tengono, nessun
blocco reciproco fra i lucchetti. Corretti, ciascuno con un test che prima falliva:
- «Consenti» accanto a un comando accorciato: ora solo se il dettaglio si vede intero;
- opzioni che sul pulsante sembrano uguali: la domanda va al terminale;
- `stato.json` salvato da più fili insieme: un salvataggio alla volta, temporanei distinti;
- un clic su una richiesta appena comparsa (meno di mezzo secondo) non vale;
- un indirizzo WebFetch si consente da Regia solo se è ASCII (niente lettere che si confondono).

Decisioni prese strada facendo (con il costo se sbagliate):
- tetto di 4 richieste aperte per sessione — la quinta va solo al terminale;
- le domande di Claude bloccano il terminale finché si risponde in Regia (al più 60 s): da Regia
  solo domande singole, a scelta singola, con al più 6 opzioni; «Terminale» le rimanda subito lì;
- due richieste uguali in corsa si chiudono insieme al primo esito — esito sicuro, decide il terminale;
- da Regia si consente solo ciò che si vede per intero: Write, Edit, MCP, Glob e Grep solo dal
  terminale;
- memoria liberata = memoria dei processi della sessione misurata prima di chiuderla;
- aprire il progetto di una sessione in standby la riprende, invece di aprirne una seconda;
- una sessione ripresa non torna subito in standby: parte «sconosciuta» e la pila si azzera.

Rinviati (minori): conferma «Fatto» a una richiesta appena scaduta; la finestra toglie la
richiesta prima dell'esito; chiusura di una sessione mentre va in standby; percorso della
cartella in standby confrontato senza risolvere i collegamenti; conteggi mosaico/pila/standby
non separati nella striscia.
