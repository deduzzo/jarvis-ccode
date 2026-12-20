import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'dettatura.dart';
import 'nucleo.dart';
import 'tema.dart';
import 'terminale_pittore.dart';

/// Lo schermo di una sessione dentro un riquadro arrotondato, ingrandibile con due dita.
class VistaSchermo extends StatelessWidget {
  const VistaSchermo({super.key, required this.schermo, this.vuoto = 'In attesa dello schermo…'});

  /// `null` finché il Mac non lo manda.
  final SchermoApp? schermo;
  final String vuoto;

  @override
  Widget build(BuildContext context) {
    final mio = schermo;
    return ClipRRect(
      borderRadius: BorderRadius.circular(16),
      child: DecoratedBox(
        // Il bordo sopra lo schermo disegnato, altrimenti il fondo del terminale lo copre.
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(border: Border.all(color: Colori.bordo), borderRadius: BorderRadius.circular(16)),
        child: AnimatedSwitcher(
          duration: durata,
          child: mio == null
              ? Center(key: const ValueKey('vuoto'), child: Text(vuoto, textAlign: TextAlign.center, style: const TextStyle(color: Colori.tenue)))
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
                        painter: PittoreTerminale(mio, cella: cella, famiglia: defaultTargetPlatform == TargetPlatform.iOS ? 'Menlo' : 'monospace'),
                      ),
                    );
                  },
                ),
        ),
      ),
    );
  }
}

/// Il campo per scrivere a una sessione, con il microfono per dettare e «Invia». La dettatura
/// riempie il campo e basta: si rilegge e si invia a mano.
class CampoConVoce extends StatefulWidget {
  const CampoConVoce({
    super.key,
    required this.controller,
    required this.onInvia,
    required this.suggerimento,
    this.focusNode,
    this.dettatura,
  });

  final TextEditingController controller;
  final FocusNode? focusNode;
  /// `null`: niente a cui mandare (per esempio il coordinatore spento), «Invia» spento.
  final VoidCallback? onInvia;
  final String suggerimento;
  final Dettatura? dettatura;

  @override
  State<CampoConVoce> createState() => _CampoConVoceState();
}

class _CampoConVoceState extends State<CampoConVoce> {
  bool _ascolto = false;

  Future<void> _voce() async {
    final d = widget.dettatura;
    if (d == null) return;
    if (_ascolto) {
      await d.ferma();
      if (mounted) setState(() => _ascolto = false);
      return;
    }
    if (!await d.disponibile()) {
      if (mounted) {
        ScaffoldMessenger.maybeOf(context)?.showSnackBar(
          const SnackBar(content: Text('Dettatura non disponibile: permetti microfono e riconoscimento vocale')),
        );
      }
      return;
    }
    final prima = widget.controller.text;
    final base = prima.isEmpty || prima.endsWith(' ') ? prima : '$prima ';
    setState(() => _ascolto = true);
    await d.ascolta((testo, finale) {
      if (!mounted) return;
      widget.controller.value = TextEditingValue(text: base + testo, selection: TextSelection.collapsed(offset: (base + testo).length));
      if (finale) setState(() => _ascolto = false);
    });
  }

  @override
  void dispose() {
    if (_ascolto) widget.dettatura?.ferma();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Row(children: [
      Expanded(
        child: TextField(
          controller: widget.controller,
          focusNode: widget.focusNode,
          onSubmitted: (_) => widget.onInvia?.call(),
          textInputAction: TextInputAction.send,
          autocorrect: false,
          enableSuggestions: false,
          minLines: 1,
          maxLines: 4,
          decoration: InputDecoration(hintText: widget.suggerimento, isDense: true),
        ),
      ),
      if (widget.dettatura != null) ...[
        const SizedBox(width: 4),
        AnimatedContainer(
          duration: durata,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            boxShadow: _ascolto ? [BoxShadow(color: Colori.rosso.withValues(alpha: 0.6), blurRadius: 16)] : const [],
          ),
          child: IconButton(
            tooltip: _ascolto ? 'Smetti di dettare' : 'Detta',
            onPressed: _voce,
            icon: Icon(_ascolto ? Icons.mic_rounded : Icons.mic_none_rounded, color: _ascolto ? Colori.rosso : Colori.testo),
          ),
        ),
      ],
      const SizedBox(width: 4),
      PulsanteNeon(testo: 'Invia', onPressed: widget.onInvia),
    ]);
  }
}
