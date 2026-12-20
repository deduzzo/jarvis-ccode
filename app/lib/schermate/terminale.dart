import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../tema.dart';
import '../terminale_pittore.dart';

/// Lo schermo di una sessione, con il campo per scrivere e i tasti che la tastiera non ha.
class SchermataTerminale extends StatefulWidget {
  const SchermataTerminale({super.key, required this.id, required this.nucleo, required this.collegamento});

  final BigInt id;
  final Nucleo nucleo;
  final Collegamento collegamento;

  @override
  State<SchermataTerminale> createState() => _SchermataTerminaleState();
}

class _SchermataTerminaleState extends State<SchermataTerminale> {
  final _testo = TextEditingController();
  final _fuoco = FocusNode();
  bool _fermata = false;
  bool _uscita = false;

  @override
  void initState() {
    super.initState();
    widget.nucleo.guarda(widget.id);
    widget.collegamento.addListener(_cambio);
    // Mentre scrivi, il coordinatore non scrive nella stessa sessione.
    _fuoco.addListener(() => _ferma(_fuoco.hasFocus));
  }

  void _ferma(bool f) {
    if (f == _fermata) return;
    _fermata = f;
    widget.nucleo.tieniFerma(widget.id, f);
  }

  void _cambio() {
    final c = widget.collegamento;
    if (!_uscita && c.sessioniArrivate && c.sessione(widget.id) == null) {
      // La sessione si è chiusa: si torna all'elenco, dove arriva l'avviso.
      _uscita = true;
      Navigator.of(context).maybePop();
      return;
    }
    setState(() {});
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    _ferma(false);
    widget.nucleo.smetti();
    _fuoco.dispose();
    _testo.dispose();
    super.dispose();
  }

  void _invia() {
    final t = _testo.text;
    if (t.isNotEmpty) widget.nucleo.scrivi(widget.id, t);
    widget.nucleo.tasto(widget.id, TastoApp.invio);
    _testo.clear();
  }

  void _tasto(TastoApp t) => widget.nucleo.tasto(widget.id, t);

  @override
  Widget build(BuildContext context) {
    final s = widget.collegamento.sessione(widget.id);
    final schermo = widget.collegamento.schermo;
    final mio = schermo != null && schermo.id == widget.id ? schermo : null;
    final tasti = <(String, VoidCallback)>[
      ('Esc', () => _tasto(TastoApp.esc)),
      ('Tab', () => _tasto(TastoApp.tab)),
      ('⇧Tab', () => _tasto(TastoApp.shiftTab)),
      ('↑', () => _tasto(TastoApp.su)),
      ('↓', () => _tasto(TastoApp.giu)),
      ('←', () => _tasto(TastoApp.sinistra)),
      ('→', () => _tasto(TastoApp.destra)),
      ('⌃C', () => _tasto(TastoApp.ctrlC)),
      ('/', () => widget.nucleo.scrivi(widget.id, '/')),
      ('Invio', () => _tasto(TastoApp.invio)),
    ];
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(s?.nome ?? 'Sessione', style: const TextStyle(fontWeight: FontWeight.w700)),
          if (s != null && s.attivita.isNotEmpty)
            Text(s.attivita, style: const TextStyle(fontSize: 12, color: Colori.tenue), overflow: TextOverflow.ellipsis),
        ]),
      ),
      body: SafeArea(
        top: false,
        child: Column(children: [
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(16),
                child: DecoratedBox(
                  // Il bordo sopra lo schermo disegnato, altrimenti il fondo del terminale lo copre.
                  position: DecorationPosition.foreground,
                  decoration: BoxDecoration(border: Border.all(color: Colori.bordo), borderRadius: BorderRadius.circular(16)),
                  child: AnimatedSwitcher(
                    duration: durata,
                    child: mio == null
                        ? const Center(key: ValueKey('vuoto'), child: Text('In attesa dello schermo…', style: TextStyle(color: Colori.tenue)))
                        : LayoutBuilder(
                            key: const ValueKey('schermo'),
                            builder: (context, box) {
                              final cella = (box.maxWidth / (mio.cols * PittoreTerminale.larghezza)).clamp(5.0, 16.0);
                              return InteractiveViewer(
                                constrained: false,
                                minScale: 0.5,
                                maxScale: 4,
                                boundaryMargin: const EdgeInsets.all(40),
                                child: CustomPaint(
                                  size: PittoreTerminale.misura(mio.cols, mio.righe, cella),
                                  painter: PittoreTerminale(mio,
                                      cella: cella, famiglia: defaultTargetPlatform == TargetPlatform.iOS ? 'Menlo' : 'monospace'),
                                ),
                              );
                            },
                          ),
                  ),
                ),
              ),
            ),
          ),
          SizedBox(
            height: 52,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              children: [
                for (final (etichetta, azione) in tasti) Padding(padding: const EdgeInsets.only(right: 6), child: _Tasto(etichetta, azione)),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
            child: Row(children: [
              Expanded(
                child: TextField(
                  controller: _testo,
                  focusNode: _fuoco,
                  onSubmitted: (_) => _invia(),
                  textInputAction: TextInputAction.send,
                  autocorrect: false,
                  enableSuggestions: false,
                  decoration: InputDecoration(hintText: 'Scrivi a ${s?.nome ?? 'Claude'}…', isDense: true),
                ),
              ),
              const SizedBox(width: 8),
              PulsanteNeon(testo: 'Invia', onPressed: _invia),
            ]),
          ),
        ]),
      ),
    );
  }
}

class _Tasto extends StatelessWidget {
  const _Tasto(this.etichetta, this.azione);

  final String etichetta;
  final VoidCallback azione;

  @override
  Widget build(BuildContext context) => Material(
        color: Colori.vetro,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10), side: const BorderSide(color: Colori.bordo)),
        child: InkWell(
          borderRadius: BorderRadius.circular(10),
          onTap: azione,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: Center(child: Text(etichetta, style: const TextStyle(fontWeight: FontWeight.w600))),
          ),
        ),
      );
}
