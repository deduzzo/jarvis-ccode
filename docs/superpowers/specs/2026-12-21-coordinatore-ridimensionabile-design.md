# Coordinatore ridimensionabile, preset e finestra separata

## Perché
La fascia del coordinatore occupa tutta la larghezza in basso (22% dell'altezza, 120–240 pt) e toglie spazio al mosaico. L'utente vuole scegliere dove e quanto è grande, con caratteri leggibili.

## Cosa (deciso con l'utente)
- **Preset**, scelti da un menu nella barra del coordinatore e ricordati tra un avvio e l'altro:
  1. **Fascia** in basso (com'è oggi). Si ridimensiona trascinando il bordo superiore.
  2. **Colonna** a destra o a sinistra, alta quanto l'area del mosaico. Si ridimensiona trascinando il bordo interno.
  3. **Riquadro in basso a destra**, piccolo e più alto che largo, sopra il mosaico o accanto. Si ridimensiona trascinando l'angolo in alto a sinistra.
  4. **Finestra separata** (flottante): una finestra di sistema a sé, spostabile anche su un altro schermo, con opzione «sempre in primo piano». Chiuderla riporta il coordinatore al preset precedente.
- **Ogni preset è ridimensionabile.** La misura (altezza, larghezza o dimensioni del riquadro) si salva per preset, con limiti minimi e massimi sensati, e si adatta quando la finestra cambia dimensione.
- **Il mosaico** usa sempre lo spazio che il coordinatore lascia libero. Nel preset riquadro il mosaico lascia libero l'angolo in basso a destra, senza sovrapposizioni.
- **Caratteri**:
  - *Automatico* (predefinito): la grandezza si sceglie in base allo spazio, così una riga tiene circa 60 colonne, entro i limiti di leggibilità delle impostazioni di accessibilità.
  - *Manuale*: A− e A+ nella barra del coordinatore, oppure ⌘− e ⌘+ quando il coordinatore è attivo; «Auto» torna all'automatico. La scelta si salva.

- **Anche le tessere del mosaico sono ridimensionabili** (richiesta dell'utente). Si trascina il bordo tra due tessere vicine per spostare spazio dall'una all'altra. La disposizione automatica resta (più spazio all'attiva e a chi lavora), ma moltiplica i propri pesi per le proporzioni scelte dall'utente, salvate per sessione (id stabile) e ricordate tra un avvio e l'altro. Doppio clic sul bordo, o «Disposizione automatica» nel menu, azzera le proporzioni. Durante il trascinamento la disposizione non si ricalcola da sola; le tessere in primo piano e la ferma esistente restano come oggi.

## Vincoli
- Rust, GPUI 0.3, `crates/finestra`. Impostazioni salvate come le altre in `impostazioni.json` (campi nuovi con default che riproducono il comportamento di oggi).
- Le prove non toccano i dati dell'utente.
- Voce in CHANGELOG sotto `## [Unreleased]`, `### Novità`.
- Le scorciatoie esistenti non cambiano significato fuori dal coordinatore.

## Lasciato a chi costruisce
Grafica del menu e delle maniglie, i limiti esatti delle misure, come la finestra separata condivide lo stato con la finestra principale.
