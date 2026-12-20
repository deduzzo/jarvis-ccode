import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Dove l'app tiene l'identità del telefono e il Mac abbinato.
abstract class Custodia {
  Future<Uint8List?> segreto();
  Future<void> salvaSegreto(Uint8List s);

  /// Il Mac abbinato (JSON dato dal nucleo), o `null`.
  Future<String?> mac();
  Future<void> salvaMac(String m);

  /// Dimentica il Mac; l'identità del telefono resta.
  Future<void> dimentica();
}

/// Il portachiavi del telefono: su iOS solo su questo dispositivo e mai in iCloud, su Android
/// cifrato con il Keystore. I backup sono spenti nel manifest.
class CustodiaPortachiavi implements Custodia {
  static const _segreto = 'identita';
  static const _mac = 'mac';

  final _p = const FlutterSecureStorage(
    iOptions: IOSOptions(accessibility: KeychainAccessibility.unlocked_this_device, synchronizable: false),
    aOptions: AndroidOptions(),
  );

  @override
  Future<Uint8List?> segreto() async {
    final s = await _p.read(key: _segreto);
    return s == null ? null : base64Decode(s);
  }

  @override
  Future<void> salvaSegreto(Uint8List s) => _p.write(key: _segreto, value: base64Encode(s));

  @override
  Future<String?> mac() => _p.read(key: _mac);

  @override
  Future<void> salvaMac(String m) => _p.write(key: _mac, value: m);

  @override
  Future<void> dimentica() => _p.delete(key: _mac);
}
