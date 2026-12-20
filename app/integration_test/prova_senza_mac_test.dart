// «Prova senza Mac» sul simulatore o sull'emulatore, con la vista web vera: il mockup della prova
// è una pagina `data:` e deve aprirsi anche in WKWebView (iOS). I Mac finti non usano la rete.
// Le righe «PROVA:foto:…» servono a chi guida la prova per fare le foto al momento giusto.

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

  testWidgets('la prova filtra i Mac e apre il mockup nella vista web vera', (t) async {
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
    final ricetta = find.text('Come mostro la ricetta sul telefono?');
    final fotoViaggio = find.text('Come raggruppo le foto?');
    await aspetta(t, ricetta);
    await pausa(t, 6000);
    final book = find.text('Solo MacBook');
    await t.ensureVisible(book);
    await t.tap(book);
    await pausa(t, 800);
    expect(ricetta, findsNothing);
    expect(fotoViaggio, findsOneWidget);
    final mini = find.text('Solo Mac mini');
    await t.ensureVisible(mini);
    await t.tap(mini);
    await pausa(t, 800);
    expect(fotoViaggio, findsNothing);
    await t.ensureVisible(ricetta);
    await t.tap(ricetta);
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
