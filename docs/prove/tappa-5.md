# Tappa 5 — rifiniture: prova vera

Data: 19 dicembre 2026.

## Pulizia Docker

- Risorse vere create a mano con l'etichetta di Compose `regia-99` (container fermo, rete,
  volume, da `alpine` già presente: nessun download). Il pannello «Pulizia Docker» le ha
  elencate con l'avviso sul volume e la conferma con il conto
  (`tappa-5-docker.png`); la rimozione dal custode le ha tolte tutte e tre, nient'altro toccato.
- Dopo la revisione: solo Docker locale (contesto `unix://`, niente `DOCKER_HOST` remoto),
  ogni voce ricontrollata subito prima di rimuoverla (etichetta esatta della sua sessione,
  sessione non viva, container scelto fermo non ripartito), immagini senza potare i genitori,
  elenco e rimozione in un filo a parte.

## Temi

- Notte, Carta, Fosforo, Ambra; i colori ANSI viaggiano come indici e li risolve il tema, gli
  RGB espliciti restano (`tappa-5-tema-carta.png`, `tappa-5-tema-fosforo.png`).

## Effetto retrò

- I 14 profili di cool-retro-term con i valori dei sorgenti originali, più tre di Regia.
  Conversione dei colori con la stessa formula dell'originale; rasterizzazione, rumore, riga
  luminosa, sfarfallio, sincronismo, tremolio, persistenza, bagliore, sfasamento, luce ambiente.
  Foto: `tappa-5-retro-neon-cyan.png`, `tappa-5-retro-ambra.png`, `tappa-5-retro-apple.png`.
- Costo di costruzione misurato con 10 tessere: 0,3–0,4 ms per fotogramma, sotto la soglia di
  2 ms. Regia mostra il costo nelle impostazioni e avvisa quando alleggerisce l'effetto.
- Non resi: la deformazione del testo e i caratteri d'epoca (GPUI non deforma l'immagine).

## Dettatura

- Sessione Claude vera: senza SoX Regia spiega «brew install sox» e non scrive. Con un `rec`
  finto nel PATH `/voice` è partito e Claude ha risposto «Turned on voice mode (hold)».
- Attenzione: `/voice` è un interruttore di Claude Code che si salva nelle sue impostazioni
  globali (`voiceEnabled`, `voice` in `~/.claude/settings.json`): vale per tutte le sessioni.

### SoX e trascrizione

- Su macOS Claude Code registra con un modulo nativo; SoX (`rec`) e `arecord` sono il ripiego su
  Linux (documentazione ufficiale della dettatura). Regia quindi chiede SoX solo fuori da macOS.
- Dove serve e manca, Regia lo propone («Installa SoX», `tappa-5-sox.png`) e lo installa con
  Homebrew su conferma. Prova vera: richiesta al custode → `brew install sox` → SoX 14.4.2 in
  `/opt/homebrew/bin/rec`.
- La trascrizione è in tempo reale: il testo compare nel prompt mentre si parla (attenuato finché
  non è definitivo). Modo «hold»: si tiene premuto Spazio; modo «tap»: un tocco per iniziare, uno
  per inviare. L'audio va ai server di Anthropic; serve l'accesso con claude.ai.

## Effetto retrò: schermo curvo

- Il bordo curvo segue la distorsione dell'originale ed è solo sul corpo della tessera; il testo,
  che non si deforma, rientra nel rettangolo dentro la curva (`tappa-5-retro-curvo.png`).

## Da controllare a mano

- ⌃⌥D e il menu «Sessione → Dettatura» con un microfono vero (serve SoX).
- ⌘Q con un file modificato nell'editor: «Salva ed esci / Esci senza salvare / Annulla».
- Effetto retrò a finestra in primo piano: fluidità e avviso di costo.

## Tema ed effetto per terminale

- Il pulsante ◐ nel titolo di ogni tessera apre «Questo terminale»: tema e retrò con ‹ ›
  («come gli altri», spento, ogni profilo) e «Come gli altri» per tornare alle scelte generali.
  Esc chiude. La scelta si ricorda per conversazione (uuid), o per cartella.
- Foto: un terminale con Commodore PET, gli altri senza effetto (`tappa-5-aspetto-per-terminale.png`).
- I 14 profili di cool-retro-term portano i loro colori, come nell'originale: il tema scelto conta
  senza retrò o con i tre profili di Regia.

## Prove con tasti e clic veri (istanza di prova con identificativo suo)

- ◐ apre «Questo terminale»; ‹ › cambiano tema e retrò del solo terminale; Esc chiude.
- ⌃⌥D arriva al custode: su una sessione finta risponde «lo stato della sessione non è noto: non scrivo».
- ⌘Q con il file modificato chiede «Salva ed esci / Esci senza salvare / Annulla»; «Salva ed esci»
  salva il file ed esce.
- Trovato e corretto: dopo «Annulla» il fuoco non è più nella finestra e il secondo ⌘Q usciva
  subito, perdendo le modifiche. Ora il ⌘Q globale passa sempre dalla finestra.
- Trovato e corretto: accendendo il retrò su un terminale, la misura dei fotogrammi contava i due
  secondi senza animazione e segnalava una lentezza falsa. Ora la misura riparte.
