import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';

import 'finti.dart';

/// L'app abbinata e sbloccata, con un orologio che la prova sposta.
Future<(BiometriaFinta, CustodiaFinta, void Function(Duration))> avviaAbbinata(WidgetTester t) async {
  final bio = BiometriaFinta();
  final cus = CustodiaFinta(macSalvato: macProva);
  var ora = DateTime(2026, 12, 20, 10);
  await t.pumpWidget(JarvisApp(
    nucleo: NucleoFinto(),
    custodia: cus,
    biometria: bio,
    link: const Stream.empty(),
    fotocamera: false,
    adesso: () => ora,
  ));
  await t.pumpAndSettle();
  return (bio, cus, (Duration d) => ora = ora.add(d));
}

Future<void> inSfondo(WidgetTester t, void Function(Duration) avanti, Duration quanto) async {
  for (final s in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) {
    t.binding.handleAppLifecycleStateChanged(s);
  }
  await t.pump();
  avanti(quanto);
  for (final s in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) {
    t.binding.handleAppLifecycleStateChanged(s);
  }
  await t.pumpAndSettle();
}

void main() {
  testWidgets('dopo cinque minuti in sfondo lo sblocco copre anche le finestre aperte', (t) async {
    final (bio, _, avanti) = await avviaAbbinata(t);
    await t.tap(find.byTooltip('Nuova sessione'));
    await t.pumpAndSettle();
    expect(find.text('Cartella sul Mac'), findsOneWidget);
    bio.risposta = false;
    await inSfondo(t, avanti, const Duration(minutes: 6));
    expect(find.text('Sblocca').hitTestable(), findsOneWidget);
    expect(find.text('Cartella sul Mac'), findsNothing, reason: 'la finestra aperta prima non resta sopra');
    // Sbloccato di nuovo, si riparte dall'elenco.
    bio.risposta = true;
    await t.tap(find.text('Sblocca'));
    await t.pumpAndSettle();
    expect(find.byTooltip('Nuova sessione'), findsOneWidget);
    expect(find.text('Cartella sul Mac'), findsNothing);
  });

  testWidgets('Dimentica il Mac chiede la biometria', (t) async {
    final (bio, cus, _) = await avviaAbbinata(t);
    Future<void> dimentica() async {
      await t.tap(find.byType(PopupMenuButton<String>));
      await t.pumpAndSettle();
      await t.tap(find.text('Dimentica il Mac'));
      await t.pumpAndSettle();
      await t.tap(find.text('Dimentica'));
      await t.pumpAndSettle();
    }

    bio.risposta = false;
    await dimentica();
    expect(cus.macSalvato, isNotNull, reason: 'senza biometria il Mac resta');
    expect(bio.motivi.last, contains('Dimentica'));
    bio.risposta = true;
    await dimentica();
    // La chiusura del collegamento finto passa da un flusso vero: un attimo di tempo reale.
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(cus.macSalvato, isNull);
  });
}
