import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'dettatura.dart';
import 'nucleo.dart';
import 'tema.dart';
import 'terminale_pittore.dart';

/// Lo schermo di una sessione dentro un riquadro arrotondato, ingrandibile con due dita.
///
/// Con `onStorico`, un dito che trascina oltre il bordo dello schermo scorre lo storico: in giù
/// le righe di prima (numero positivo), in su quelle dopo.
class VistaSchermo extends StatefulWidget {
  const VistaSchermo({super.key, required this.schermo, this.vuoto = 'In attesa dello schermo…', this.onStorico});

  /// `null` finché il Mac non lo manda.
  final SchermoApp? schermo;
  final String vuoto;
  final void Function(int righe)? onStorico;

  @override
  State<VistaSchermo> createState() => _VistaSchermoState();
}

class _VistaSchermoState extends State<VistaSchermo> {
  final _vista = TransformationController();

  /// Lo spostamento verticale dell'ultimo passo e i pixel trascinati oltre il bordo non ancora
  /// diventati righe.
  double _y = 0;
  double _oltre = 0;
  double _riga = 12;

  @override
  void dispose() {
    _vista.dispose();
    super.dispose();
  }

  void _inizio(ScaleStartDetails _) {
    _y = _vista.value.getTranslation().y;
    _oltre = 0;
  }

  void _passo(ScaleUpdateDetails d) {
    final y = _vista.value.getTranslation().y;
    final mosso = y - _y;
    _y = y;
    final storico = widget.onStorico;
    if (storico == null || d.pointerCount != 1) return;
    // Ciò che il dito ha fatto e lo schermo no: è arrivato al bordo.
    _oltre += d.focalPointDelta.dy - mosso;
    final righe = (_oltre / _riga).truncate();
    if (righe == 0) return;
    _oltre -= righe * _riga;
    storico(righe);
  }

  @override
  Widget build(BuildContext context) {
    final mio = widget.schermo;
    return ClipRRect(
      borderRadius: BorderRadius.circular(16),
      child: DecoratedBox(
        // Il bordo sopra lo schermo disegnato, altrimenti il fondo del terminale lo copre.
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(border: Border.all(color: Colori.bordo), borderRadius: BorderRadius.circular(16)),
        child: AnimatedSwitcher(
          duration: durata,
          child: mio == null
              ? Center(key: const ValueKey('vuoto'), child: Text(widget.vuoto, textAlign: TextAlign.center, style: const TextStyle(color: Colori.tenue)))
              : LayoutBuilder(
                  key: const ValueKey('schermo'),
                  builder: (context, box) {
                    final cella = (box.maxWidth / (mio.cols * PittoreTerminale.larghezza)).clamp(5.0, 16.0);
                    _riga = cella * PittoreTerminale.altezza;
                    return InteractiveViewer(
                      transformationController: _vista,
                      constrained: false,
                      minScale: 0.5,
                      maxScale: 4,
                      boundaryMargin: const EdgeInsets.all(40),
                      onInteractionStart: _inizio,
                      onInteractionUpdate: _passo,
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
    if (!mounted) return;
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
    final grande = MediaQuery.textScalerOf(context).scale(16) > 20;
    final tastiera = MediaQuery.viewInsetsOf(context).bottom > 0;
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
          maxLines: grande ? (tastiera ? 1 : 2) : 4,
          decoration: InputDecoration(
            hintText: widget.suggerimento,
            hintMaxLines: 1,
            hintStyle: const TextStyle(color: Colori.testo),
            isDense: true,
            constraints: const BoxConstraints(minHeight: 48),
          ),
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
      if (grande)
        IconButton.filled(
          tooltip: 'Invia',
          onPressed: widget.onInvia,
          icon: const Icon(Icons.send_rounded),
        )
      else
        PulsanteNeon(testo: 'Invia', onPressed: widget.onInvia),
    ]);
  }
}
