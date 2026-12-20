// Ricerca, mosaico e allarmi in «Prova senza Mac», sul simulatore o sull'emulatore. Le righe
// «PROVA:foto:…» servono a chi guida la prova per fare le foto al momento giusto.

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/prova.dart';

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

/// Annuncia la foto e lascia il tempo di farla.
Future<void> foto(WidgetTester t, String nome) async {
  // ignore: avoid_print
  print('PROVA:foto:$nome');
  await pausa(t, 3500);
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('ricerca, allarmi e mosaico nella prova', (t) async {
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
    // In cima ci sono le richieste che aspettano: il campo di ricerca è più in basso.
    await aspetta(t, find.text('Consenti'));
    // Il banner dell'attesa appena arrivata se ne va da solo.
    await pausa(t, 5000);
    await t.scrollUntilVisible(find.byKey(const ValueKey('cerca-sessioni')), 200, scrollable: find.byType(Scrollable).first);
    await pausa(t, 800);
    await foto(t, 'cerca-e-interruttore');
    await t.scrollUntilVisible(find.byKey(const ValueKey('allarme-bloccata-3')), 300, scrollable: find.byType(Scrollable).first);
    await pausa(t, 800);
    await foto(t, 'elenco-allarmi');
    await t.scrollUntilVisible(find.byKey(const ValueKey('cerca-sessioni')), -200, scrollable: find.byType(Scrollable).first);
    await t.enterText(find.byKey(const ValueKey('cerca-sessioni')), 'api');
    await t.testTextInput.receiveAction(TextInputAction.search);
    await pausa(t, 1200);
    expect(find.byKey(const ValueKey('s2')), findsNothing);
    await foto(t, 'ricerca');
    await t.tap(find.byKey(const ValueKey('cerca-vuota')));
    await pausa(t, 600);
    await t.scrollUntilVisible(find.byKey(const ValueKey('vista-mosaico')), -200, scrollable: find.byType(Scrollable).first);
    await t.tap(find.byKey(const ValueKey('vista-mosaico')));
    await aspetta(t, find.byKey(const ValueKey('anteprima-3')));
    await t.scrollUntilVisible(find.byKey(const ValueKey('tessera-2')), 300, scrollable: find.byType(Scrollable).first);
    await pausa(t, 1500);
    await foto(t, 'mosaico');
    await t.scrollUntilVisible(find.byKey(const ValueKey('tessera-4')), 300, scrollable: find.byType(Scrollable).first);
    await pausa(t, 800);
    await foto(t, 'mosaico-sotto');
    await t.tap(find.byKey(const ValueKey('tessera-3')));
    await pausa(t, 2500);
    await foto(t, 'terminale-dal-mosaico');
  });
}
