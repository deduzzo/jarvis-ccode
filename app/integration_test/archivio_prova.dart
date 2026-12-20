import 'dart:io';

import 'package:flutter/services.dart';
import 'package:jarvis_ccode/custodia.dart';
import 'package:jarvis_ccode/notifiche.dart';

Future<Custodia> custodiaDellaProva() async {
  // Sempre separato, anche quando si avvia la prova senza lo script.
  final custodia = CustodiaPortachiavi(archivio: 'prova_completa');
  await custodia.dimentica();
  await custodia.salvaMacs(const []);
  await custodia.salvaFiltro(null);
  return custodia;
}

const canale = MethodChannel('jarvis/notifiche');

/// Il ricevitore di debug Android e il simulatore iOS conservano le chiavi
/// della prova solo in memoria. Lo script consegna la push senza APNs o FCM.
class NotificheDellaProva extends NotificheNative {
  NotificheDellaProva() : super(provvisorie: true);

  String? blobDellaProva;

  @override
  Future<({String piattaforma, String token})?> token() async =>
      Platform.isIOS ? (piattaforma: 'apns', token: 'simulatore') : (piattaforma: 'fcm', token: 'emulatore');
  @override
  Future<void> salvaChiave(Uint8List k) => canale.invokeMethod<void>('salvaChiaveProva', k);
  @override
  Future<Uint8List?> chiave() => canale.invokeMethod<Uint8List>('chiaveProva');
  @override
  Stream<RispostaNotifica> get risposte => super.risposte.where((r) => r.blob == blobDellaProva);
  @override
  Future<RispostaNotifica?> iniziale() async => null;
  @override
  Future<void> pulisci() async {}
}
