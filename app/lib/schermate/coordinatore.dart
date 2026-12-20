import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../dettatura.dart';
import '../nucleo.dart';
import '../schermo.dart';
import '../tema.dart';

/// Il coordinatore come una chat: il suo schermo, il campo per scrivergli (anche a voce) e il
/// modo (spento, Claude, Codex). Non approva permessi: quelli restano all'utente.
class SchermataCoordinatore extends StatefulWidget {
  const SchermataCoordinatore({super.key, required this.nucleo, required this.collegamento, this.dettatura});

  final Nucleo nucleo;
  final Collegamento collegamento;
  final Dettatura? dettatura;

  @override
  State<SchermataCoordinatore> createState() => _SchermataCoordinatoreState();
}

class _SchermataCoordinatoreState extends State<SchermataCoordinatore> {
  final _testo = TextEditingController();
  BigInt? _guardato;

  @override
  void initState() {
    super.initState();
    widget.collegamento.addListener(_cambio);
    _cambio();
  }

  BigInt? get _id {
    final c = widget.collegamento;
    final id = c.coordinatore?.id;
    if (id != null) return id;
    for (final s in c.sessioni) {
      if (s.tipo == 'coordinatore') return s.id;
    }
    return null;
  }

  void _cambio() {
    final id = _id;
    if (id != _guardato) {
      _guardato = id;
      if (id != null) {
        widget.nucleo.guarda(id);
      } else {
        widget.nucleo.smetti();
      }
    }
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    if (_guardato != null) widget.nucleo.smetti();
    _testo.dispose();
    super.dispose();
  }

  void _invia() {
    final id = _id;
    if (id == null) return;
    final t = _testo.text;
    if (t.isNotEmpty) widget.nucleo.scrivi(id, t);
    widget.nucleo.tasto(id, TastoApp.invio);
    _testo.clear();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.collegamento;
    final modo = c.coordinatore?.modo ?? (_id != null ? 'claude' : 'nessuno');
    final voce = c.coordinatore?.voce ?? false;
    final id = _id;
    final schermo = c.schermo;
    final mio = id != null && schermo != null && schermo.id == id ? schermo : null;
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: const Text('Coordinatore', style: TextStyle(fontWeight: FontWeight.w700))),
      body: SafeArea(
        top: false,
        child: Column(children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
            child: Row(children: [
              for (final (valore, etichetta) in const [('nessuno', 'Spento'), ('claude', 'Claude'), ('codex', 'Codex')])
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: ChoiceChip(
                    key: ValueKey('modo-$valore'),
                    label: Text(etichetta),
                    selected: modo == valore,
                    onSelected: (_) => widget.nucleo.scegliCoordinatore(valore, voce),
                    selectedColor: Colori.viola.withValues(alpha: 0.35),
                    backgroundColor: Colori.vetro,
                    side: const BorderSide(color: Colori.bordo),
                  ),
                ),
            ]),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8),
              child: id == null
                  ? const Center(
                      child: Padding(
                        padding: EdgeInsets.all(24),
                        child: Text('Il coordinatore è spento: scegli Claude o Codex per accenderlo.', textAlign: TextAlign.center, style: TextStyle(color: Colori.tenue)),
                      ),
                    )
                  : VistaSchermo(schermo: mio),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 8, 8, 8),
            child: CampoConVoce(
              controller: _testo,
              onInvia: id == null ? null : _invia,
              dettatura: widget.dettatura,
              suggerimento: id == null ? 'Coordinatore spento' : 'Chiedi al coordinatore…',
            ),
          ),
        ]),
      ),
    );
  }
}
