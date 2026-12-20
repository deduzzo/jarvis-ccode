import 'package:flutter/foundation.dart';
import 'package:local_auth/local_auth.dart';

/// Dopo quanti minuti in background, o senza tocchi in primo piano, l'app chiede di nuovo lo
/// sblocco.
const minutiSblocco = 5;

const _senzaProtezione = 'Imposta un codice o la biometria sul telefono';

/// Face ID, impronta o codice del telefono.
abstract class Biometria {
  /// Il telefono ha un codice o una biometria impostati?
  Future<bool> puo();

  /// Chiede lo sblocco, con il motivo mostrato dal sistema.
  Future<bool> chiedi(String motivo);
}

class BiometriaVera implements Biometria {
  final _auth = LocalAuthentication();

  @override
  Future<bool> puo() async {
    try {
      return await _auth.isDeviceSupported();
    } on Exception {
      return false;
    }
  }

  @override
  Future<bool> chiedi(String motivo) async {
    try {
      // `biometricOnly: false`: se la biometria non va, vale il codice del telefono.
      return await _auth.authenticate(localizedReason: motivo, biometricOnly: false, persistAcrossBackgrounding: true);
    } on Exception {
      // Annullato, bloccato dopo troppi tentativi, nessun codice: resta chiuso.
      return false;
    }
  }
}

/// Lo sblocco dell'app: chiuso all'avvio, si apre con la biometria, si richiude dopo
/// [minutiSblocco] minuti in background o senza tocchi sullo schermo.
class Sblocco extends ChangeNotifier {
  Sblocco(this.biometria);

  final Biometria biometria;
  bool _aperto = false;
  bool _inCorso = false;
  String? _problema;
  DateTime? _via;
  DateTime? _tocco;

  bool get aperto => _aperto;

  /// Perché lo sblocco non è possibile o non è riuscito.
  String? get problema => _problema;

  bool get inCorso => _inCorso;

  /// Il sistema sta chiedendo biometria o codice (sblocco o conferma). Su Android il codice
  /// apre una schermata del sistema e l'app va in pausa: non è uscire dall'app.
  bool get chiedendo => _inCorso || _conferme > 0;
  int _conferme = 0;

  Future<bool> sblocca() async {
    if (_aperto) return true;
    if (_inCorso) return false;
    _inCorso = true;
    notifyListeners();
    try {
      if (!await biometria.puo()) {
        _problema = _senzaProtezione;
        return false;
      }
      final ok = await biometria.chiedi('Sblocca Jarvis CCode');
      _aperto = ok;
      _problema = ok ? null : 'Sblocco non riuscito: riprova';
      return ok;
    } finally {
      _inCorso = false;
      notifyListeners();
    }
  }

  /// Una conferma in più per le azioni importanti (Consenti): sempre con la biometria.
  Future<bool> conferma(String motivo) async {
    if (!_aperto) return false;
    if (!await biometria.puo()) {
      _problema = _senzaProtezione;
      notifyListeners();
      return false;
    }
    _conferme++;
    try {
      return await biometria.chiedi(motivo);
    } finally {
      _conferme--;
      notifyListeners();
    }
  }

  void inBackground(DateTime t) {
    _via ??= t;
  }

  void inPrimoPiano(DateTime t) {
    final via = _via;
    _via = null;
    if (via != null && _aperto && t.difference(via) > const Duration(minutes: minutiSblocco)) {
      _chiudi();
      return;
    }
    controlla(t);
  }

  /// L'utente ha toccato lo schermo: l'inattività riparte da qui.
  void tocco(DateTime t) {
    if (_aperto) _tocco = t;
  }

  /// Chiude se da più di [minutiSblocco] minuti nessuno tocca lo schermo, anche in primo piano.
  void controlla(DateTime t) {
    final ultimo = _tocco;
    if (_aperto && _via == null && ultimo != null && t.difference(ultimo) > const Duration(minutes: minutiSblocco)) _chiudi();
  }

  void _chiudi() {
    _aperto = false;
    _problema = null;
    _tocco = null;
    notifyListeners();
  }
}
