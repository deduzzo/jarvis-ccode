import 'dart:math';

import 'package:flutter/material.dart';

import 'nucleo.dart';
import 'tema.dart';

/// Bit che segna un colore del tema (come `protocollo::INDICE`).
const _indice = 0x01000000;

/// I 16 colori ANSI, nei toni dell'app.
const _ansi = [
  Color(0xFF1B2030), Color(0xFFFF5C7A), Color(0xFF5CF2A8), Color(0xFFFFC857), //
  Color(0xFF4D8DFF), Color(0xFFB388FF), Color(0xFF00E5FF), Color(0xFFD8DEE9),
  Color(0xFF4C566A), Color(0xFFFF7A93), Color(0xFF7DFFC0), Color(0xFFFFE08A),
  Color(0xFF7AA8FF), Color(0xFFCDB0FF), Color(0xFF6CF3FF), Color(0xFFFFFFFF),
];

/// Un colore del custode: `INDICE | i` per la tavolozza (16 testo, 17 fondo), altrimenti RGB.
Color coloreTerminale(int c, {required bool fondo}) {
  if (c & _indice != 0) {
    final i = c & 0xFF;
    if (i < 16) return _ansi[i];
    if (i == 16) return Colori.testo;
    if (i == 17) return Colori.fondo;
    return fondo ? Colori.fondo : Colori.testo;
  }
  return Color(0xFF000000 | (c & 0xFFFFFF));
}

/// Disegna lo schermo di una sessione: una riga di testo per linea, fondi e cursore.
class PittoreTerminale extends CustomPainter {
  PittoreTerminale(this.schermo, {required this.cella, this.famiglia});

  final SchermoApp schermo;

  /// Corpo del carattere; la cella è larga `0.6 * cella` e alta `1.2 * cella`.
  final double cella;
  final String? famiglia;

  static const larghezza = 0.6;
  static const altezza = 1.2;

  static Size misura(int cols, int righe, double cella) => Size(cols * larghezza * cella, righe * altezza * cella);

  TextStyle _stile(Color c, bool grassetto) => TextStyle(
        fontFamily: famiglia,
        fontFamilyFallback: const ['Menlo', 'Roboto Mono', 'monospace', 'Courier'],
        fontSize: cella,
        height: altezza,
        color: c,
        fontWeight: grassetto ? FontWeight.w700 : FontWeight.w400,
      );

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = Colori.fondo);
    final h = altezza * cella;
    final testoBase = _stile(Colori.testo, false);
    for (var r = 0; r < schermo.linee.length; r++) {
      final l = schermo.linee[r];
      final t = l.testo;
      final y = r * h;
      final pezzi = <TextSpan>[];
      var da = 0;
      for (final s in l.tratti) {
        final a0 = max(da, min(s.da, t.length)), a1 = min(s.a, t.length);
        if (a0 > da) pezzi.add(TextSpan(text: t.substring(da, a0), style: testoBase));
        if (a1 > a0) pezzi.add(TextSpan(text: t.substring(a0, a1), style: _stile(coloreTerminale(s.fg, fondo: false), s.grassetto)));
        da = max(da, a1);
      }
      if (da < t.length) pezzi.add(TextSpan(text: t.substring(da), style: testoBase));
      final tp = TextPainter(text: TextSpan(children: pezzi, style: testoBase), textDirection: TextDirection.ltr)..layout();
      for (final s in l.tratti) {
        final bg = s.bg;
        if (bg == null) continue;
        final p = Paint()..color = coloreTerminale(bg, fondo: true);
        for (final b in tp.getBoxesForSelection(TextSelection(baseOffset: min(s.da, t.length), extentOffset: min(s.a, t.length)))) {
          canvas.drawRect(Rect.fromLTRB(b.left, y, b.right, y + h), p);
        }
      }
      tp.paint(canvas, Offset(0, y));
      if (schermo.cursoreRiga == r) {
        final col = schermo.cursoreColonna;
        final x = col <= t.length
            ? tp.getOffsetForCaret(TextPosition(offset: col), Rect.zero).dx
            : tp.width + (col - t.length) * larghezza * cella;
        canvas.drawRect(Rect.fromLTWH(x, y + 1, larghezza * cella, h - 2), Paint()..color = Colori.azzurro.withValues(alpha: 0.55));
      }
      tp.dispose();
    }
  }

  @override
  bool shouldRepaint(PittoreTerminale old) => old.schermo != schermo || old.cella != cella;
}
