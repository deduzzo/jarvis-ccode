import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/custodia.dart';

import '../integration_test/archivio_prova.dart';
import 'finti.dart' show macProva;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('la prova completa azzera solo i suoi abbinamenti e il suo filtro', () async {
    FlutterSecureStorage.setMockInitialValues({});
    final utente = CustodiaPortachiavi();
    final identita = Uint8List(32)..first = 1;
    final mac = MacSalvato(macProva, Uint8List(32)..first = 2);
    await utente.salvaSegreto(identita);
    await utente.salvaMac(macProva);
    await utente.salvaMacs([mac]);
    await utente.salvaFiltro(mac.nodo);

    final prova = await custodiaDellaProva();
    expect(await prova.segreto(), isNull);
    await prova.salvaSegreto(Uint8List(32));
    await prova.salvaMac('{"nodo":"prova"}');
    await prova.salvaMacs([const MacSalvato('{"nodo":"prova"}', null)]);
    await prova.salvaFiltro('prova');
    final riaperta = await custodiaDellaProva();
    expect(await riaperta.mac(), isNull);
    expect(await riaperta.macs(), isEmpty);
    expect(await riaperta.filtro(), isNull);
    expect(await utente.segreto(), identita);
    expect(await utente.mac(), macProva);
    expect((await utente.macs()).single.json(), mac.json());
    expect(await utente.filtro(), mac.nodo);
  });

  test('la prova non legge né sostituisce le chiavi e il token push dell’utente', () async {
    final messaggero = TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    Uint8List? salvata;
    final chiamate = <String>[];
    messaggero.setMockMethodCallHandler(canale, (MethodCall chiamata) async {
      chiamate.add(chiamata.method);
      if (chiamata.method == 'salvaChiaveProva') salvata = chiamata.arguments as Uint8List;
      if (chiamata.method == 'chiaveProva') return salvata;
      return null;
    });
    addTearDown(() => messaggero.setMockMethodCallHandler(canale, null));
    final prova = NotificheDellaProva();
    final k = Uint8List(32)..first = 3;
    await prova.salvaChiave(k);
    expect(await prova.chiave(), k);
    expect(await prova.token(), isNotNull);
    await prova.iniziale();
    await prova.pulisci();
    expect(chiamate, ['salvaChiaveProva', 'chiaveProva']);
  });
}
