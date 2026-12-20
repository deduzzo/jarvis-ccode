import 'package:flutter/services.dart';

/// Il riquadro sulla schermata Home (widget) e, su iPhone, la Live Activity: solo quante cose
/// aspettano l'utente. Mai nomi di sessioni, progetti o comandi.
abstract class Riquadro {
  Future<void> attese(int n);
}

class RiquadroAssente implements Riquadro {
  const RiquadroAssente();
  @override
  Future<void> attese(int n) async {}
}

/// Il canale `jarvis/riquadro` verso la parte nativa.
class RiquadroNativo implements Riquadro {
  static const _canale = MethodChannel('jarvis/riquadro');

  @override
  Future<void> attese(int n) async {
    try {
      await _canale.invokeMethod<void>('attese', n);
    } on Exception {
      // Niente riquadro su questa piattaforma: l'app va lo stesso.
    }
  }
}
