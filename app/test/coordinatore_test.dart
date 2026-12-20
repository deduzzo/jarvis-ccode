import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/coordinatore.dart';

import 'finti.dart';

Future<(NucleoFinto, Collegamento, DettaturaFinta)> mostra(WidgetTester t, {BigInt? id}) async {
  final nuc = NucleoFinto();
  final c = Collegamento(nuc);
  final voce = DettaturaFinta();
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
  c.applica(NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: id == null ? 'nessuno' : 'claude', voce: false, id: id)));
  await t.pumpWidget(MaterialApp(home: SchermataCoordinatore(collegamento: c, dettatura: voce)));
  await t.pumpAndSettle();
  return (nuc, c, voce);
}

void main() {
  testWidgets('coordinatore cambia modo', (t) async {
    final (nuc, c, _) = await mostra(t);
    expect(find.textContaining('spento'), findsWidgets);
    expect(t.widget<ChoiceChip>(find.byKey(const ValueKey('modo-nessuno'))).selected, isTrue);
    await t.tap(find.text('Codex'));
    await t.pump();
    expect(nuc.chiamate, contains('coordinatore(codex,false)'));
    c.applica(NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: 'codex', voce: false, id: BigInt.from(9))));
    await t.pumpAndSettle();
    expect(t.widget<ChoiceChip>(find.byKey(const ValueKey('modo-codex'))).selected, isTrue);
    expect(nuc.chiamate, contains('guarda(9)'), reason: 'acceso: si guarda il suo schermo');
  });

  testWidgets('coordinatore scrive e invia', (t) async {
    final (nuc, _, _) = await mostra(t, id: BigInt.from(9));
    expect(nuc.chiamate, contains('guarda(9)'));
    await t.enterText(find.byType(TextField), 'fai il punto');
    await t.tap(find.text('Invia'));
    await t.pump();
    expect(nuc.chiamate, containsAllInOrder(['scrivi(9,fai il punto)', 'tasto(9,invio)']));
  });

  testWidgets('in riconnessione anche il coordinatore conserva la bozza e avvisa', (t) async {
    final (nuc, c, _) = await mostra(t, id: BigInt.from(9));
    await t.enterText(find.byType(TextField), 'fai il punto');
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: 'spento'));
    await t.pumpAndSettle();
    await t.testTextInput.receiveAction(TextInputAction.send);
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((x) => x.startsWith('scrivi') || x.startsWith('tasto')), isEmpty);
    expect(find.text('fai il punto'), findsOneWidget);
    expect(find.textContaining('Non collegato'), findsOneWidget);
  });

  testWidgets('dettatura riempie il campo senza inviare', (t) async {
    final (nuc, _, voce) = await mostra(t, id: BigInt.from(9));
    await t.enterText(find.byType(TextField), 'Ciao');
    await t.tap(find.byTooltip('Detta'));
    await t.pumpAndSettle();
    expect(voce.inAscolto, isTrue);
    voce.parla('controlla i');
    await t.pump();
    voce.parla('controlla i test', finale: true);
    await t.pumpAndSettle();
    expect(find.text('Ciao controlla i test'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('scrivi') || c.startsWith('tasto')), isEmpty, reason: 'mai inviato da sola');
    expect(find.byTooltip('Detta'), findsOneWidget);
    // Senza permessi lo dice.
    voce.pronta = false;
    await t.tap(find.byTooltip('Detta'));
    await t.pumpAndSettle();
    expect(find.textContaining('Dettatura non disponibile'), findsOneWidget);
  });
}
