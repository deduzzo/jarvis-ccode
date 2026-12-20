# Prova visiva delle varianti affiancate

Con la feature `foto`, `REGIA_PROVA_AFFIANCA=1` apre direttamente il confronto di tre
pagine HTML temporanee di altezze diverse. La prova non avvia il custode e non invia
risposte alle sessioni. Dalla radice del repository, in Bash o Zsh, esegui

```bash
cargo build -p finestra --features foto
(
set -eu
d=$(mktemp -d)
echo "$d"
mkdir -p "$d/dati" "$d/diari"
export HOME="$d" REGIA_DATI="$d/dati" REGIA_DIARI="$d/diari" REGIA_IMPOSTAZIONI="$d/imp.json"
export REGIA_PROVA_AFFIANCA=1 REGIA_FOTO="$d/confronto.png"
target/debug/regia-finestra
)
```

Sul Mac scorri **Notte** fino in fondo e poi riporta **Salvia** in cima. Le altre
due pagine devono seguire in proporzione. Premi **Esc** mentre la tastiera è in una
pagina. Ritrovi il pannello normale. Scrivi un commento, riapri **Affianca** ed esci
con **Esc** per controllare che il commento sia rimasto. Riapri il confronto e premi
**Scegli questa** su **Notte** dopo mezzo secondo. In `dati/foto-mockup` verifica che
la scheda riporti **Notte** e che il PNG mostri solo la pagina blu. Chiudi con ⌘Q.

Su Linux e Windows controlla i nomi, gli indirizzi e **Apri nel browser** nelle tre
colonne. La scelta salva solo la scheda.

Per la prova in secondo piano sul Mac sostituisci `REGIA_PROVA_AFFIANCA=1` con
`REGIA_PROVA_AFFIANCA=foto`. La prima pagina scorre fino a metà. Dopo un secondo
il terminale riporta le tre posizioni, tutte vicine a 0,5. La cattura di GPUI in
`confronto.png` mostra la cornice e i comandi della finestra. Le tre pagine native
sono in `dati/colonna-1.png`, `dati/colonna-2.png` e `dati/colonna-3.png`.
Interrompi con Ctrl+C.
