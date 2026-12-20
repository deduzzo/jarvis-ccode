import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/mockup.dart';

import 'finti.dart';

MockupApp _mockup({int id = 3, String sessione = 'web', String domanda = 'Quale home?', String seconda = 'B'}) =>
    MockupApp(mockup: BigInt.from(4), id: BigInt.from(id), sessione: sessione, domanda: domanda, varianti: ['A', seconda]);

Future<(NucleoFinto, Collegamento)> _modifica(WidgetTester t) async {
  final nucleo = NucleoFinto();
  final c = Collegamento(nucleo);
  final m = _mockup();
  c.applica(NotiziaApp.mockup(mockup: [m]));
  await t.pumpWidget(MaterialApp(home: Builder(
    builder: (ctx) => TextButton(
      onPressed: () => Navigator.of(ctx).push(MaterialPageRoute<void>(builder: (_) => SchermataMockup(collegamento: c, mockup: m, vista: false))),
      child: const Text('apri'),
    ),
  )));
  await t.tap(find.text('apri'));
  await t.pumpAndSettle();
  await t.tap(find.text('Modifica…'));
  await t.pumpAndSettle();
  await t.enterText(find.byType(TextField), 'Cambia il titolo');
  return (nucleo, c);
}

void main() {
  testWidgets('il dialogo Modifica si chiude se il Mac ritira il mockup e ne riusa il numero', (t) async {
    final (nucleo, c) = await _modifica(t);
    final manda = t.widget<TextButton>(find.widgetWithText(TextButton, 'Manda')).onPressed!;
    c.applica(const NotiziaApp.mockup(mockup: []));
    c.applica(NotiziaApp.mockup(mockup: [_mockup(id: 5, sessione: 'app')]));
    // Anche un tocco già partito prima che Flutter ridisegni non ha effetto.
    manda();
    await t.pumpAndSettle();
    expect(find.text('Manda'), findsNothing);
    expect(nucleo.chiamate.where((s) => s.startsWith('mockup(')), isEmpty);
    expect(find.text('apri'), findsOneWidget);
  });

  testWidgets('il ritiro fra Manda e l’invio invalida anche una richiesta ricomparsa identica', (t) async {
    final (nucleo, c) = await _modifica(t);
    t.widget<TextButton>(find.widgetWithText(TextButton, 'Manda')).onPressed!();
    c.applica(const NotiziaApp.mockup(mockup: []));
    c.applica(NotiziaApp.mockup(mockup: [_mockup()]));
    await t.pumpAndSettle();
    expect(nucleo.chiamate.where((s) => s.startsWith('mockup(')), isEmpty);
    expect(find.text('apri'), findsOneWidget);
  });

  testWidgets('ritirare il mockup non chiude una pagina sopra il dialogo', (t) async {
    final (nucleo, c) = await _modifica(t);
    final nav = Navigator.of(t.element(find.text('Manda')));
    nav.push(MaterialPageRoute<void>(builder: (_) => const Scaffold(body: Text('Notifica'))));
    await t.pumpAndSettle();
    c.applica(const NotiziaApp.mockup(mockup: []));
    await t.pumpAndSettle();
    expect(find.text('Notifica'), findsOneWidget);
    nav.pop();
    await t.pumpAndSettle();
    expect(find.text('apri'), findsOneWidget);
    expect(nucleo.chiamate.where((s) => s.startsWith('mockup(')), isEmpty);
  });

  for (final (campo, nuovo) in [
    ('id', _mockup(id: 7)),
    ('sessione', _mockup(sessione: 'mobile')),
    ('domanda', _mockup(domanda: 'Quale logo?')),
    ('varianti', _mockup(seconda: 'C')),
  ]) {
    testWidgets('Manda ricontrolla il mockup se cambia $campo', (t) async {
      final (nucleo, c) = await _modifica(t);
      t.widget<TextButton>(find.widgetWithText(TextButton, 'Manda')).onPressed!();
      c.applica(NotiziaApp.mockup(mockup: [nuovo]));
      await t.pumpAndSettle();
      expect(nucleo.chiamate.where((s) => s.startsWith('mockup(')), isEmpty);
      expect(find.text('apri'), findsOneWidget);
    });
  }

  testWidgets('un aggiornamento identico del Mac lascia inviare il commento', (t) async {
    final (nucleo, c) = await _modifica(t);
    c.applica(NotiziaApp.mockup(mockup: [_mockup()]));
    await t.pumpAndSettle();
    await t.tap(find.text('Manda'));
    await t.pumpAndSettle();
    expect(nucleo.chiamate, contains('mockup(4,modifica,A,Cambia il titolo)'));
    expect(find.text('apri'), findsOneWidget);
  });
}
