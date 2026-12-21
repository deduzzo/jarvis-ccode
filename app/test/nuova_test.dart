import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/nuova.dart';

import 'finti.dart';

const profili = ProfiliApp(
  profili: [
    ProfiloApp(nome: 'Claude', tipo: 'claude', descrizione: 'Claude Code'),
    ProfiloApp(nome: 'Codex', tipo: 'codex', descrizione: 'Codex CLI'),
  ],
  predefinito: 'Codex',
  modelli: [],
);

Future<(NucleoFinto, Collegamento, List<BigInt?>)> mostra(WidgetTester t) async {
  final nuc = NucleoFinto();
  final c = Collegamento(nuc);
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
  final esiti = <BigInt?>[];
  await t.pumpWidget(MaterialApp(
    home: Builder(
      builder: (ctx) => Scaffold(
        body: Center(
          child: TextButton(
            onPressed: () async => esiti.add(await Navigator.of(ctx).push<BigInt>(MaterialPageRoute(builder: (_) => SchermataNuova(collegamento: c)))),
            child: const Text('vai'),
          ),
        ),
      ),
    ),
  ));
  await t.tap(find.text('vai'));
  await t.pumpAndSettle();
  return (nuc, c, esiti);
}

void main() {
  testWidgets('cerca progetti e apri con profilo', (t) async {
    final (nuc, c, esiti) = await mostra(t);
    expect(nuc.chiamate, containsAll(['profili', 'cerca()']));
    c.applica(const NotiziaApp.profili(profili: profili));
    c.applica(const NotiziaApp.progetti(progetti: [
      ProgettoApp(nome: 'alfa', cartella: '/p/alfa', descrizione: 'il primo'),
      ProgettoApp(nome: 'beta', cartella: '/p/beta', descrizione: ''),
    ]));
    await t.pumpAndSettle();
    // Il predefinito ha la stella ed è già scelto.
    expect(find.text('★ Codex'), findsOneWidget);
    expect(t.widget<ChoiceChip>(find.byKey(const ValueKey('profilo-Codex'))).selected, isTrue);
    await t.enterText(find.widgetWithText(TextField, 'Cerca un progetto'), 'al');
    await t.pump(const Duration(milliseconds: 300));
    expect(nuc.chiamate, contains('cerca(al)'));
    // Un altro profilo e poi il progetto.
    await t.tap(find.byKey(const ValueKey('profilo-Claude')));
    await t.pumpAndSettle();
    await t.tap(find.text('alfa'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('apriProfilo(/p/alfa,Claude)'));
    expect(esiti, [null]);
    expect(find.byType(SchermataNuova), findsNothing);
  });

  testWidgets('progetto già aperto restituisce la sessione', (t) async {
    final (nuc, c, esiti) = await mostra(t);
    c.applica(const NotiziaApp.profili(profili: profili));
    c.applica(NotiziaApp.progetti(progetti: [ProgettoApp(nome: 'alfa', cartella: '/p/alfa', descrizione: '', sessione: BigInt.from(4))]));
    await t.pumpAndSettle();
    expect(find.text('aperta'), findsOneWidget);
    await t.tap(find.text('alfa'));
    await t.pumpAndSettle();
    expect(esiti, [BigInt.from(4)]);
    expect(nuc.chiamate.where((c) => c.startsWith('apri')), isEmpty);
  });

  testWidgets('cartella libera con il profilo predefinito', (t) async {
    final (nuc, c, _) = await mostra(t);
    c.applica(const NotiziaApp.profili(profili: profili));
    await t.pumpAndSettle();
    await t.enterText(find.widgetWithText(TextField, 'Cartella sul Mac'), ' /Users/prova/x ');
    await t.tap(find.text('Apri'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('apriProfilo(/Users/prova/x,Codex)'));
  });
}
