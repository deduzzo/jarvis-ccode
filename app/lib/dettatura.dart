import 'package:speech_to_text/speech_to_text.dart';

/// La dettatura: riempie il campo, non invia mai da sola.
abstract class Dettatura {
  /// Microfono e riconoscimento permessi e disponibili.
  Future<bool> disponibile();

  /// Ascolta: `suTesto` riceve il testo riconosciuto finora e, alla fine, `finale = true`.
  Future<void> ascolta(void Function(String testo, bool finale) suTesto);
  Future<void> ferma();
}

/// Il riconoscimento del sistema, in italiano; sul telefono quando il telefono lo sa fare.
class DettaturaVera implements Dettatura {
  final _voce = SpeechToText();
  bool? _pronta;

  @override
  Future<bool> disponibile() async {
    try {
      return _pronta ??= await _voce.initialize();
    } on Exception {
      return _pronta = false;
    }
  }

  @override
  Future<void> ascolta(void Function(String testo, bool finale) suTesto) async {
    if (!await disponibile()) return;
    await _voce.listen(
      onResult: (r) => suTesto(r.recognizedWords, r.finalResult),
      listenOptions: SpeechListenOptions(localeId: 'it_IT', partialResults: true, cancelOnError: true),
    );
  }

  @override
  Future<void> ferma() => _voce.stop();
}
