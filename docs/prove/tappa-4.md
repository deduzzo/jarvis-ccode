# Prova della tappa 4 «Coordinatore» — 19 dicembre 2026

## Prova vera (Claude Code 2.1.353, Codex CLI 0.177.4)

Custode vero, dati e tre progetti (`api`, `web`, `app`) dentro la cartella di prova fidata. Nessun
permesso approvato da me: tutte le azioni dell'utente erano clic simulati sui comandi di Regia
(«Invia» di una proposta, «Consenti» di una discussione).

- **Coordinatore Claude**: partito nella sua cartella con il server MCP in modalità coordinatore.
  Ha usato `elenca_sessioni`, `leggi_schermo`, `aggiorna_scheda` (compito e tag `ordini` comune) e
  `proponi_prompt` per `web`. La proposta è partita solo con «Invia» e `web` l'ha eseguita.
- **Discussione**: `web` ha chiamato `chiedi_a_sessione` verso `api`. La discussione è rimasta da
  confermare fino al «Consenti». Poi la domanda è arrivata ad `api` come prompt; `api` ha risposto con
  `rispondi_a_sessione` e la risposta è tornata a `web`, che l'ha riportata (pagina e per_pagina,
  massimo 50, date ISO 8601 UTC).
- **Avvisi**: il coordinatore ha ricevuto il riepilogo raggruppato e ha aggiornato le schede da solo.
- **Coordinatore Codex**: partito con `codex`, ha usato `elenca_sessioni` («3 sessioni: api, web e
  app»). Con `notify` il custode ha visto la fine del turno e lo ha rimesso libero.

## Corretto dopo la prova

- Il coordinatore non poteva ritirare una proposta superata: nuovo strumento `ritira_proposta`.
- Il coordinatore ha preso il suggerimento grigio di Claude dopo `❯` per testo scritto
  dall'utente: le istruzioni ora lo avvertono.

## Foto

`tappa-4-coordinatore.png`: fascia del coordinatore con i tag, consiglio e proposta nelle
tessere, discussione da confermare (Consenti/Nega) e discussione in attesa con il segno animato.

## Da provare a mano

- Clic sui tag della fascia (filtro del mosaico) e clic nella fascia per scrivere al coordinatore.
- «Voce all'avvio» con un microfono vero: `/voice call` (Claude) e `/realtime` (Codex).
- Salvataggio dall'editor (⌘S) e avviso al coordinatore.

## Revisione Codex (un passaggio) e correzioni

- Stallo fra lucchetti (hook contro `elenca_sessioni`, e nei controlli «sessione libera»): un
  lucchetto alla volta. Test `hook_e_elenco_senza_stallo`, fermo senza la correzione.
- Proposta, avvisi e domande ricontrollano tutto (richieste, bozza, mockup, discussione ancora
  aperta) prima dell'Invio; un avviso non consegnato torna in coda.
- Una domanda non nasce per una sessione appena uscita; una discussione mai confermata e
  annullata si chiude.
- Coordinatore Codex: l'Invio dell'utente apre il turno e toglie la bozza
  (`codex_invio_dell_utente_apre_il_turno`).
- Finestra: Sì/No in «Da fare» per le aperture chieste dal coordinatore; una tessera mostra tutte
  le sue discussioni, ognuna con la sua chiusura.
