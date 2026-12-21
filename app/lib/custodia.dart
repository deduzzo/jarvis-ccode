import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Un Mac abbinato: il suo JSON (dal nucleo) e la chiave delle notifiche che conosce solo lui.
class MacSalvato {
  const MacSalvato(this.mac, this.chiave);

  final String mac;
  final Uint8List? chiave;

  /// La chiave pubblica del Mac: lo identifica anche se cambia relay o indirizzi.
  String get nodo => nodoDi(mac);

  MacSalvato conMac(String m) => MacSalvato(m, chiave);
  MacSalvato conChiave(Uint8List k) => MacSalvato(mac, k);

  Map<String, Object?> json() => {'mac': mac, if (chiave != null) 'chiave': base64Encode(chiave!)};

  static MacSalvato? daJson(Object? j) {
    if (j is! Map || j['mac'] is! String) return null;
    final k = j['chiave'];
    final chiave = k is String ? base64Decode(k) : null;
    return MacSalvato(j['mac'] as String, chiave != null && chiave.length == 32 ? chiave : null);
  }
}

/// La chiave pubblica scritta nel JSON di un Mac salvato (vuota se illeggibile).
String nodoDi(String mac) {
  try {
    final m = jsonDecode(mac);
    return m is Map && m['nodo'] is String ? m['nodo'] as String : '';
  } catch (_) {
    return '';
  }
}

/// Nome e inizio della chiave del Mac salvato.
({String nome, String chiave}) macSalvato(String json) {
  try {
    final m = jsonDecode(json) as Map<String, dynamic>;
    final nodo = (m['nodo'] as String?) ?? '';
    final nome = (m['nome'] as String?) ?? '';
    return (nome: nome.isEmpty ? 'Mac' : nome, chiave: nodo.length > 10 ? nodo.substring(0, 10) : nodo);
  } catch (_) {
    return (nome: 'Mac', chiave: '?');
  }
}

/// Dove l'app tiene l'identità del telefono e il Mac abbinato.
abstract class Custodia {
  Future<Uint8List?> segreto();
  Future<void> salvaSegreto(Uint8List s);

  /// Il Mac abbinato (JSON dato dal nucleo), o `null`.
  Future<String?> mac();
  Future<void> salvaMac(String m);

  /// Dimentica il Mac; l'identità del telefono resta.
  Future<void> dimentica();

  /// Tutti i Mac abbinati, ciascuno con la sua chiave delle notifiche.
  Future<List<MacSalvato>> macs();
  Future<void> salvaMacs(List<MacSalvato> m);

  /// Il nodo da mostrare, oppure null per «Tutti».
  Future<String?> filtro();
  Future<void> salvaFiltro(String? nodo);

  /// Passi di ingrandimento rispetto alla dimensione scelta nel sistema.
  Future<int> scalaConversazione();
  Future<void> salvaScalaConversazione(int passi);
}

/// Il portachiavi del telefono: su iOS solo su questo dispositivo e mai in iCloud, su Android
/// cifrato con il Keystore. I backup sono spenti nel manifest.
class CustodiaPortachiavi implements Custodia {
  /// La prova completa ha chiavi proprie. Su Android anche un eventuale
  /// ripristino automatico del Keystore deve restare nel suo archivio.
  CustodiaPortachiavi({String? archivio})
      : _prefisso = archivio == null ? '' : '$archivio.',
        _p = FlutterSecureStorage(
          iOptions: const IOSOptions(accessibility: KeychainAccessibility.unlocked_this_device, synchronizable: false),
          aOptions: AndroidOptions(storageNamespace: archivio),
        );

  final FlutterSecureStorage _p;
  final String _prefisso;
  String get _segreto => '${_prefisso}identita';
  String get _mac => '${_prefisso}mac';
  String get _macs => '${_prefisso}macs';
  String get _scala => '${_prefisso}scalaConversazione';

  @override
  Future<int> scalaConversazione() async => int.tryParse(await _p.read(key: _scala) ?? '') ?? 0;

  @override
  Future<void> salvaScalaConversazione(int passi) => _p.write(key: _scala, value: passi.toString());

  String get _filtro => '${_prefisso}filtroMac';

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

  @override
  Future<List<MacSalvato>> macs() async {
    final s = await _p.read(key: _macs);
    if (s == null) return const [];
    final l = jsonDecode(s);
    return l is List ? [for (final j in l) ?MacSalvato.daJson(j)] : const [];
  }

  @override
  Future<void> salvaMacs(List<MacSalvato> m) => _p.write(key: _macs, value: jsonEncode([for (final x in m) x.json()]));

  @override
  Future<String?> filtro() => _p.read(key: _filtro);

  @override
  Future<void> salvaFiltro(String? nodo) => _p.write(key: _filtro, value: nodo);
}
