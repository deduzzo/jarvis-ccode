import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/nucleo.dart';

import 'finti.dart';

Future<void> avvia(WidgetTester t, {required BiometriaFinta bio, required CustodiaFinta cus, required NucleoFinto nuc, Stream<String>? link}) async {
  await t.pumpWidget(JarvisApp(nucleo: nuc, custodia: cus, biometria: bio, link: link ?? const Stream.empty(), fotocamera: false));
  await t.pumpAndSettle();
}

void main() {
  testWidgets('senza sblocco niente abbinamento', (t) async {
    final nuc = NucleoFinto();
    await avvia(t, bio: BiometriaFinta(risposta: false), cus: CustodiaFinta(), nuc: nuc);
    expect(find.text('Abbina'), findsNothing);
    expect(find.text('Sblocca'), findsOneWidget);
    expect(nuc.chiamate, isEmpty);
  });

  testWidgets('indirizzo, codice, abbinato', (t) async {
    final nuc = NucleoFinto();
    final cus = CustodiaFinta();
    await avvia(t, bio: BiometriaFinta(), cus: cus, nuc: nuc);
    expect(cus.s, isNotNull, reason: 'identità creata al primo sblocco');
    await t.enterText(find.widgetWithText(TextField, 'Indirizzo di abbinamento'), urlProva);
    await t.pumpAndSettle();
    expect(find.text('Mac: Mac di prova'), findsOneWidget);
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    nuc.passi.add(const PassoAbbinamento.codice(codice: '482913'));
    await t.pumpAndSettle();
    expect(find.text('482 913'), findsOneWidget);
    expect(find.text('Confermalo sul Mac'), findsOneWidget);
    nuc.passi.add(const PassoAbbinamento.fatto(mac: '{"nodo":"abc"}'));
    await t.pumpAndSettle();
    expect(cus.macSalvato, '{"nodo":"abc"}');
    expect(nuc.chiamate.any((c) => c.startsWith('collega(')), isTrue);
  });

  testWidgets('il link in arrivo compila il campo ma non abbina da solo', (t) async {
    final nuc = NucleoFinto();
    final link = StreamController<String>();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(), nuc: nuc, link: link.stream);
    link.add(urlProva);
    await t.pumpAndSettle();
    expect(find.text('Mac: Mac di prova'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(')), isEmpty);
  });

  testWidgets('errore di abbinamento mostrato', (t) async {
    final nuc = NucleoFinto();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(), nuc: nuc);
    await t.enterText(find.widgetWithText(TextField, 'Indirizzo di abbinamento'), 'https://altro');
    await t.pumpAndSettle();
    expect(find.textContaining('non è un invito'), findsOneWidget);
    await t.enterText(find.widgetWithText(TextField, 'Indirizzo di abbinamento'), urlProva);
    await t.pumpAndSettle();
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    nuc.passi.add(const PassoAbbinamento.errore(messaggio: 'rifiutato sul Mac'));
    await t.pumpAndSettle();
    expect(find.textContaining('rifiutato sul Mac'), findsOneWidget);
  });
}
