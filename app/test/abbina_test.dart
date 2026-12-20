import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/abbina.dart';
import 'package:jarvis_ccode/schermate/sessioni.dart';

import 'finti.dart';

Future<void> avvia(WidgetTester t,
    {required BiometriaFinta bio, required CustodiaFinta cus, required NucleoFinto nuc, Stream<String>? link, bool accettaLink = true}) async {
  await t.pumpWidget(JarvisApp(nucleo: nuc, custodia: cus, biometria: bio, link: link ?? const Stream.empty(), fotocamera: false, accettaLink: accettaLink));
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

  testWidgets('in release un link non apre l\'abbinamento', (t) async {
    final nuc = NucleoFinto();
    final link = StreamController<String>();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(macSalvato: macProva), nuc: nuc, link: link.stream, accettaLink: false);
    link.add(urlProva);
    await t.pumpAndSettle();
    expect(find.byType(SchermataAbbina), findsNothing);
    expect(find.byType(SchermataSessioni), findsOneWidget);
    // Nemmeno senza Mac abbinato il link compila il campo.
    final nuc2 = NucleoFinto();
    final link2 = StreamController<String>();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(), nuc: nuc2, link: link2.stream, accettaLink: false);
    link2.add(urlProva);
    await t.pumpAndSettle();
    expect(find.text('Mac: Mac di prova'), findsNothing);
  });

  testWidgets('abbinare un altro Mac chiede avviso e biometria', (t) async {
    final nuc = NucleoFinto();
    final bio = BiometriaFinta();
    final cus = CustodiaFinta(macSalvato: macProva);
    final link = StreamController<String>();
    await avvia(t, bio: bio, cus: cus, nuc: nuc, link: link.stream);
    link.add(urlProva);
    await t.pumpAndSettle();
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    expect(find.text('Abbinare un altro Mac?'), findsOneWidget);
    expect(find.text('Già abbinato a Mac di casa'), findsOneWidget);
    expect(find.text('chiave 0123456789…'), findsOneWidget);
    expect(find.text('Nuovo: Mac di prova'), findsOneWidget);
    expect(find.text('chiave abc…'), findsOneWidget);
    // Biometria negata: niente abbinamento.
    bio.risposta = false;
    await t.tap(find.widgetWithText(TextButton, 'Abbina'));
    await t.pumpAndSettle();
    expect(bio.motivi.last, contains('Abbina un altro Mac'));
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(')), isEmpty);
    expect(find.textContaining('Abbinamento non confermato'), findsOneWidget);
    // Annulla: niente biometria, niente abbinamento.
    final prima = bio.motivi.length;
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    await t.tap(find.text('Annulla'));
    await t.pumpAndSettle();
    expect(bio.motivi.length, prima);
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(')), isEmpty);
    // Biometria sì: si abbina.
    bio.risposta = true;
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(TextButton, 'Abbina'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(')), hasLength(1));
  });

  testWidgets('indirizzo cambiato durante la conferma: mai il nuovo', (t) async {
    final nuc = NucleoFinto();
    final link = StreamController<String>();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(macSalvato: macProva), nuc: nuc, link: link.stream);
    link.add(urlProva);
    await t.pumpAndSettle();
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    expect(find.text('Abbinare un altro Mac?'), findsOneWidget);
    // Durante la conferma il campo è bloccato.
    final campo = t.widget<TextField>(find.widgetWithText(TextField, 'Indirizzo di abbinamento'));
    expect(campo.enabled, isFalse);
    // Qualcosa cambia l'indirizzo mentre il dialogo è aperto.
    campo.controller!.text = urlAltro;
    await t.tap(find.widgetWithText(TextButton, 'Abbina'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(') && c.contains('Estraneo')), isEmpty);
    expect(nuc.chiamate.where((c) => c.startsWith('abbina(')), anyOf(isEmpty, everyElement(contains(urlProva))));
    expect(find.textContaining('cambiato'), findsOneWidget);
  });

  testWidgets('la X durante il codice annulla l\'abbinamento nel nucleo', (t) async {
    final nuc = NucleoFinto();
    final link = StreamController<String>();
    await avvia(t, bio: BiometriaFinta(), cus: CustodiaFinta(macSalvato: macProva), nuc: nuc, link: link.stream);
    link.add(urlProva);
    await t.pumpAndSettle();
    await t.tap(find.text('Abbina'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(TextButton, 'Abbina'));
    await t.pumpAndSettle();
    nuc.passi.add(const PassoAbbinamento.codice(codice: '123456'));
    await t.pumpAndSettle();
    expect(find.text('123 456'), findsOneWidget);
    expect(nuc.chiamate, isNot(contains('annullaAbbinamento')));
    await t.tap(find.byIcon(Icons.close_rounded));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('annullaAbbinamento'));
    expect(find.byType(SchermataSessioni), findsOneWidget);
  });
}
