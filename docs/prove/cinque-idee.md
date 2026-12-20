# Prove delle cinque idee residue

Branch `cinque-idee`, 20 dicembre 2026, macOS. Tutte le prove usano cartelle temporanee
(`REGIA_DATI`, `REGIA_DIARI`, `REGIA_IMPOSTAZIONI`).

## Automatiche

`cargo test --workspace`: tutti i test passano. Prove principali:

- **Server di sviluppo:** `mockup_spegne_il_server_figlio_solo_all_approvazione`,
  `mockup_non_spegne_un_server_estraneo`, `mockup_non_spegne_il_server_se_disattivato`. I test usano
  un server vero, figlio della shell di prova, e un server non discendente che resta vivo.
- **Sospendi ora:** `sospendi_*` e `regia_sospendi_solo_dalla_porta_dei_comandi`. Coprono i rifiuti
  per sessione al lavoro, permesso o mockup aperti, coordinatore e id inesistente.
- **Foto del mockup:** `foto_mockup::tests`, `immagine_del_mockup_in_png` (vera conversione di AppKit
  in PNG, con permessi 0600) e `pulisci_foto_*`.
- **Registro:** i test in `custode/src/decisioni.rs` e quelli d'integrazione in `custode/tests/custode.rs`.
  Coprono il file 0600, nessun segreto nel JSONL e la revisione consegnata solo a sessione libera. Una
  revisione non concede mai permessi e una sessione inesistente viene rifiutata.
- **Varianti affiancate:** le funzioni pure di `finestra/src/affianca.rs`, tra cui la sincronizzazione
  senza eco.

## Visive

- `cinque-idee-decisioni.png` mostra il pannello Decisioni (⇧⌘D) con un registro di prova: filtri,
  ricerca, dettaglio con la foto del mockup e «Rivedi decisione». Come rifarlo è spiegato in
  `registro-decisioni.md`.
- `cinque-idee-affianca.png` mostra tre varianti locali di altezze diverse a tutto schermo, dopo aver
  portato la prima a metà pagina. Le altre due seguono alla stessa posizione proporzionale: la prova
  stampa `Colonna 1/2/3 a Some(0.5)`. La foto di GPUI non contiene le viste native, quindi l'immagine
  è composta dalla cattura della finestra e dalle tre foto WKWebView delle colonne. Come rifarlo è
  spiegato in `varianti-affiancate.md`.
- `cinque-idee-sospendi.png` mostra il menu ◐ «Questo terminale» con «Sospendi ora». La sessione di
  prova è un `cat`, in stato sconosciuto, quindi la voce è spenta e dice il motivo.

## Non provato

- La foto della vista web e la sincronizzazione su Linux e Windows: lì la vista web incorporata non
  c'è.
- La consegna di una revisione a una sessione Claude vera. È provata con la shell di prova.
- Il registro sul telefono: non è fatto.
