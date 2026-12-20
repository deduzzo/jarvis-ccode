// «Prova senza Mac» sul simulatore o sull'emulatore, con la vista web vera: il mockup della prova
// è una pagina `data:` e deve aprirsi anche in WKWebView (iOS). Il Mac finto non usa la rete.
// Le righe «PROVA:foto:…» servono a chi guida la prova per fare le foto al momento giusto.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/prova.dart';
import 'package:webview_flutter/webview_flutter.dart';

import '../test/finti.dart';

Future<void> pausa(WidgetTester t, int ms) async {
  final fine = DateTime.now().add(Duration(milliseconds: ms));
  while (DateTime.now().isBefore(fine)) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

Future<void> aspetta(WidgetTester t, Finder f, {int secondi = 30}) async {
  final fine = DateTime.now().add(Duration(seconds: secondi));
  while (DateTime.now().isBefore(fine)) {
    await t.pump(const Duration(milliseconds: 250));
    if (f.evaluate().isNotEmpty) return;
  }
  fail('non arriva: $f');
}

void foto(String nome) {
  // ignore: avoid_print
  print('PROVA:foto:$nome');
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('la prova apre il mockup nella vista web vera', (t) async {
    await t.pumpWidget(JarvisApp(
      nucleo: NucleoFinto(),
      custodia: CustodiaFinta(),
      biometria: BiometriaFinta(),
      link: const Stream.empty(),
      fotocamera: false,
      riquadro: RiquadroFinto(),
      nucleoProva: () => NucleoProva(),
    ));
    await aspetta(t, find.text('Prova senza Mac'));
    await t.tap(find.text('Prova senza Mac'));
    await aspetta(t, find.text('Come mostro la ricetta sul telefono?'));
    await pausa(t, 6000);
    await t.tap(find.text('Come mostro la ricetta sul telefono?'));
    await aspetta(t, find.byType(WebViewWidget));
    await pausa(t, 4000);
    foto('mockup-schede');
    await pausa(t, 4000);
    await t.tap(find.text('Elenco'));
    await pausa(t, 4000);
    foto('mockup-elenco');
    await pausa(t, 4000);
    expect(find.textContaining('non si apre'), findsNothing);
  });
}
