import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Un tocco su una notifica (o su un suo pulsante): che cosa, e il contenuto cifrato da aprire.
@immutable
class RispostaNotifica {
  const RispostaNotifica({required this.azione, required this.blob});

  /// `apri`, `consenti` o `nega`.
  final String azione;
  final String blob;

  @override
  bool operator ==(Object other) => other is RispostaNotifica && other.azione == azione && other.blob == blob;

  @override
  int get hashCode => Object.hash(azione, blob);
}

/// Le notifiche del sistema viste dall'app. La parte nativa tiene la chiave (iOS nel portachiavi
/// condiviso con l'estensione che decifra, Android avvolta da una chiave del Keystore) e riporta i
/// tocchi; l'app decifra con il nucleo e decide.
abstract class Notifiche {
  /// Chiede il permesso di mostrare notifiche (una volta: poi risponde il sistema).
  Future<bool> chiediPermesso();

  /// Il token del sistema e la piattaforma (`apns` o `fcm`), se c'è.
  Future<({String piattaforma, String token})?> token();

  /// Perché le notifiche non funzionano (es. «notifiche Android non configurate»), se si sa.
  Future<String?> problema();

  Future<void> salvaChiave(Uint8List k);
  Future<Uint8List?> chiave();

  /// I tocchi sulle notifiche ad app già aperta.
  Stream<RispostaNotifica> get risposte;

  /// Il tocco che ha aperto l'app, se l'ha aperta una notifica.
  Future<RispostaNotifica?> iniziale();

  /// Toglie le notifiche mostrate: l'app aperta le mostra già.
  Future<void> pulisci();
}

/// Nessuna notifica: per le prove e per le piattaforme senza.
class NotificheAssenti implements Notifiche {
  const NotificheAssenti();

  @override
  Future<bool> chiediPermesso() async => false;
  @override
  Future<({String piattaforma, String token})?> token() async => null;
  @override
  Future<String?> problema() async => null;
  @override
  Future<void> salvaChiave(Uint8List k) async {}
  @override
  Future<Uint8List?> chiave() async => null;
  @override
  Stream<RispostaNotifica> get risposte => const Stream.empty();
  @override
  Future<RispostaNotifica?> iniziale() async => null;
  @override
  Future<void> pulisci() async {}
}

/// Il canale `jarvis/notifiche` verso la parte nativa (AppDelegate su iOS, MainActivity su Android).
class NotificheNative implements Notifiche {
  /// `provvisorie`: solo nella prova completa, il permesso senza la domanda del sistema.
  NotificheNative({this.provvisorie = false}) {
    _canale.setMethodCallHandler((c) async {
      if (c.method == 'risposta') {
        final r = _leggi(c.arguments);
        if (r != null) _risposte.add(r);
      }
    });
  }

  final bool provvisorie;
  static const _canale = MethodChannel('jarvis/notifiche');
  final _risposte = StreamController<RispostaNotifica>.broadcast();

  static RispostaNotifica? _leggi(Object? a) {
    if (a is! Map) return null;
    final azione = a['azione'], blob = a['blob'];
    if (azione is! String || blob is! String || blob.isEmpty) return null;
    return RispostaNotifica(azione: azione, blob: blob);
  }

  @override
  Future<bool> chiediPermesso() async {
    try {
      return await _canale.invokeMethod<bool>('chiediPermesso', {'provvisorio': provvisorie}) ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<({String piattaforma, String token})?> token() async {
    try {
      final m = await _canale.invokeMapMethod<String, Object?>('token');
      final p = m?['piattaforma'], t = m?['token'];
      if (p is String && t is String && t.isNotEmpty) return (piattaforma: p, token: t);
    } on PlatformException {
      // Niente token: le notifiche non arriveranno, l'app funziona lo stesso.
    } on MissingPluginException {
      // Piattaforma senza notifiche.
    }
    return null;
  }

  @override
  Future<String?> problema() async {
    try {
      return await _canale.invokeMethod<String>('problema');
    } on Exception {
      return null;
    }
  }

  @override
  Future<void> salvaChiave(Uint8List k) => _canale.invokeMethod<void>('salvaChiave', k);

  @override
  Future<Uint8List?> chiave() async {
    try {
      return await _canale.invokeMethod<Uint8List>('chiave');
    } on PlatformException {
      return null;
    }
  }

  @override
  Stream<RispostaNotifica> get risposte => _risposte.stream;

  @override
  Future<RispostaNotifica?> iniziale() async {
    try {
      return _leggi(await _canale.invokeMethod<Object?>('iniziale'));
    } on Exception {
      return null;
    }
  }

  @override
  Future<void> pulisci() async {
    try {
      await _canale.invokeMethod<void>('pulisci');
    } on Exception {
      // Niente da togliere.
    }
  }
}
