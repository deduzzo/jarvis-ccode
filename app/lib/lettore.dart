import 'dart:async';

import 'package:flutter_tts/flutter_tts.dart';

/// La sintesi vocale delle risposte del coordinatore. Legge e basta: non manda niente al Mac.
abstract class Lettore {
  /// Legge `testo` e finisce quando ha finito di leggere (o è stato fermato).
  Future<void> leggi(String testo);
  Future<void> ferma();
}

/// La voce del sistema, in italiano.
class LettoreVero implements Lettore {
  final _tts = FlutterTts();
  bool _pronto = false;

  Future<void> _prepara() async {
    if (_pronto) return;
    _pronto = true;
    await _tts.setLanguage('it-IT');
    await _tts.awaitSpeakCompletion(true);
  }

  @override
  Future<void> leggi(String testo) async {
    try {
      await _prepara();
      await _tts.speak(testo);
    } catch (_) {
      // Niente voce sul telefono: si legge sullo schermo.
    }
  }

  @override
  Future<void> ferma() async {
    try {
      await _tts.stop();
    } catch (_) {}
  }
}

/// Il testo da leggere: senza blocchi di codice né segni di formattazione, al più 600 caratteri.
String daLeggere(String testo) {
  var t = testo.replaceAll(RegExp(r'```[\s\S]*?(```|$)'), ' (codice) ');
  t = t.replaceAll(RegExp(r'[`*_#>|]'), ' ').replaceAll(RegExp(r'\s+'), ' ').trim();
  return t.length > 600 ? '${t.substring(0, 600)}…' : t;
}
