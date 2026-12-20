import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/terminale.dart';
import 'package:jarvis_ccode/terminale_pittore.dart';

import 'finti.dart';

const indice = 0x01000000;

SchermoApp schermo(int id, List<String> righe) => SchermoApp(
      id: BigInt.from(id),
      cols: 40,
      righe: righe.length,
      cursoreRiga: 0,
      cursoreColonna: 2,
      linee: [for (final r in righe) LineaApp(testo: r, tratti: const [])],
      appCursore: false,
    );

Future<(NucleoFinto, Collegamento)> apri(WidgetTester t) async {
  final nuc = NucleoFinto();
  final c = Collegamento(nuc);
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
  c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa')]));
  await t.pumpWidget(MaterialApp(
    home: Builder(
      builder: (ctx) => Scaffold(
        body: Center(
          child: TextButton(
            onPressed: () => Navigator.of(ctx).push(MaterialPageRoute<void>(builder: (_) => SchermataTerminale(id: BigInt.one, collegamento: c))),
            child: const Text('apri'),
          ),
        ),
      ),
    ),
  ));
  await t.tap(find.text('apri'));
  await t.pumpAndSettle();
  return (nuc, c);
}

void main() {
  test('colori del terminale', () {
    expect(coloreTerminale(indice | 16, fondo: false), const Color(0xFFD8DEE9));
    expect(coloreTerminale(indice | 17, fondo: true), const Color(0xFF0A0D14));
    expect(coloreTerminale(0x123456, fondo: false), const Color(0xFF123456));
    expect(coloreTerminale(indice | 1, fondo: false), isNot(coloreTerminale(indice | 2, fondo: false)));
  });

  test('misura del terminale', () {
    final m = PittoreTerminale.misura(80, 24, 10);
    expect(m.width, closeTo(80 * 6.0, 0.01));
    expect(m.height, closeTo(24 * 12.0, 0.01));
  });

  testWidgets('scrive, tasti, fuoco', (t) async {
    final (nuc, c) = await apri(t);
    expect(nuc.chiamate, contains('guarda(1)'));
    c.applica(NotiziaApp.schermo(schermo: schermo(1, ['\$ ls', 'file.txt'])));
    await t.pump();
    await t.tap(find.byType(TextField));
    await t.pump();
    expect(nuc.chiamate, contains('ferma(1,true)'));
    await t.enterText(find.byType(TextField), 'ls');
    await t.tap(find.text('Invia'));
    await t.pump();
    expect(nuc.chiamate, containsAllInOrder(['scrivi(1,ls)', 'tasto(1,invio)']));
    await t.tap(find.text('⌃C'));
    await t.tap(find.text('Esc'));
    await t.tap(find.text('↑'));
    await t.pump();
    expect(nuc.chiamate, containsAllInOrder(['tasto(1,ctrlC)', 'tasto(1,esc)', 'tasto(1,su)']));
    // Uscita: smette di guardare e libera la sessione.
    await t.pageBack();
    await t.pumpAndSettle();
    expect(nuc.chiamate, containsAllInOrder(['ferma(1,false)', 'smetti']));
  });

  testWidgets('sessione chiusa mentre la guardi: torna all\'elenco', (t) async {
    final (_, c) = await apri(t);
    c.applica(NotiziaApp.schermo(schermo: schermo(1, ['x'])));
    await t.pump();
    expect(find.byType(SchermataTerminale), findsOneWidget);
    c.applica(const NotiziaApp.schermo(schermo: null));
    c.applica(const NotiziaApp.sessioni(sessioni: []));
    await t.pumpAndSettle();
    expect(find.byType(SchermataTerminale), findsNothing);
    expect(find.text('apri'), findsOneWidget);
  });

  testWidgets('un id riusato per un altro progetto non riapre il terminale della bozza', (t) async {
    final (nuc, c) = await apri(t);
    await t.enterText(find.byType(TextField), 'solo per alfa');
    await c.ferma();
    nuc.chiamate.clear();
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
    c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'beta')]));
    await t.pumpAndSettle();
    expect(nuc.chiamate, isNot(contains('guarda(1)')));
    expect(nuc.chiamate, isNot(contains('ferma(1,true)')));
    expect(find.byType(SchermataTerminale), findsNothing);
  });

  /// Le chiamate `scorri` mandate, in ordine.
  List<int> scorse(NucleoFinto nuc) => [
        for (final c in nuc.chiamate)
          if (c.startsWith('scorri(1,')) int.parse(c.substring(9, c.length - 1)),
      ];

  testWidgets('trascinare in giù oltre il bordo scorre indietro nello storico', (t) async {
    final (nuc, c) = await apri(t);
    c.applica(NotiziaApp.schermo(schermo: schermo(1, ['\$ ls', 'file.txt'])));
    await t.pump();
    expect(find.text('In fondo'), findsNothing);
    await t.drag(find.byKey(const ValueKey('schermo')), const Offset(0, 400));
    await t.pump(const Duration(milliseconds: 300));
    final indietro = scorse(nuc);
    expect(indietro, isNotEmpty, reason: 'il trascinamento chiede le righe di prima');
    expect(indietro.every((n) => n > 0), isTrue, reason: '$indietro');
    final totale = indietro.fold<int>(0, (a, n) => a + n);
    // Poche richieste anche per un trascinamento lungo: le righe si sommano.
    expect(indietro.length, lessThanOrEqualTo(3));
    await t.pumpAndSettle();
    expect(find.text('In fondo'), findsOneWidget);
    nuc.chiamate.clear();
    await t.tap(find.text('In fondo'));
    await t.pumpAndSettle();
    expect(scorse(nuc), [-totale]);
    expect(find.text('In fondo'), findsNothing);
  });

  testWidgets('in fondo, trascinare in su non manda niente', (t) async {
    final (nuc, c) = await apri(t);
    c.applica(NotiziaApp.schermo(schermo: schermo(1, ['x'])));
    await t.pump();
    await t.drag(find.byKey(const ValueKey('schermo')), const Offset(0, -400));
    await t.pump(const Duration(milliseconds: 300));
    expect(scorse(nuc), isEmpty, reason: 'niente frecce mandate a chi è già in fondo');
  });

  testWidgets('scrivere mentre guardi lo storico torna in fondo', (t) async {
    final (nuc, c) = await apri(t);
    c.applica(NotiziaApp.schermo(schermo: schermo(1, ['x'])));
    await t.pump();
    await t.drag(find.byKey(const ValueKey('schermo')), const Offset(0, 400));
    await t.pump(const Duration(milliseconds: 300));
    final totale = scorse(nuc).fold<int>(0, (a, n) => a + n);
    expect(totale, greaterThan(0));
    nuc.chiamate.clear();
    await t.enterText(find.byType(TextField), 'ls');
    await t.tap(find.text('Invia'));
    await t.pump();
    expect(nuc.chiamate.where((x) => !x.startsWith('ferma')), ['scorri(1,${-totale})', 'scrivi(1,ls)', 'tasto(1,invio)']);
  });
}
