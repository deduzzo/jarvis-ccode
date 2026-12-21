import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/sblocco.dart';
import 'package:jarvis_ccode/schermate/attese.dart';
import 'package:jarvis_ccode/tema.dart';

import 'finti.dart';

Future<NucleoFinto> mostra(WidgetTester t, Attesa attesa, {double scala = 2}) async {
  final nucleo = NucleoFinto();
  final c = Collegamento(nucleo);
  final sblocco = Sblocco(BiometriaFinta());
  await sblocco.sblocca();
  addTearDown(c.dispose);
  addTearDown(sblocco.dispose);
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
  c.applica(NotiziaApp.attese(attese: [attesa]));
  await t.pumpWidget(
    MaterialApp(
      theme: tema(),
      home: Scaffold(
        body: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(scala)),
          child: SizedBox(
            width: 300,
            child: ListView(
              children: [SchedaAttesa(attesa: attesa, collegamento: c, sblocco: sblocco)],
            ),
          ),
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
  return nucleo;
}

Attesa permesso() => Attesa.permesso(
  richiesta: BigInt.from(5),
  id: BigInt.one,
  sessione: 'alfa',
  strumento: 'Bash',
  dettaglio: 'cargo test',
  completo: true,
);

const opzione = 'Esegui le prove del progetto';
Attesa domanda({required bool multipla, String testo = 'Che cosa faccio?'}) => Attesa.domanda(
  richiesta: BigInt.from(8),
  id: BigInt.one,
  sessione: 'alfa',
  domande: [
    DomandaApp(testo: testo, intestazione: 'Prove', opzioni: [opzione, 'Altro'], multipla: multipla),
  ],
);

void pulsante(WidgetTester t, String titolo) {
  final nodo = t.getSemantics(find.text(titolo));
  expect(nodo, containsSemantics(isButton: true, hasTapAction: true));
  final tocco = t.getSize(find.ancestor(of: find.text(titolo), matching: find.byType(InkWell)).first);
  expect(tocco.height, greaterThanOrEqualTo(48), reason: titolo);
  expect(tocco.width, greaterThanOrEqualTo(48), reason: titolo);
}

void main() {
  testWidgets('il permesso si annuncia una volta e mantiene le azioni a scala doppia', (t) async {
    final nucleo = await mostra(t, permesso());
    const titolo = 'alfa chiede il permesso: Bash';
    expect(t.getSemantics(find.byType(SchedaAttesa)).label, titolo);
    expect(find.bySemanticsLabel(titolo), findsOneWidget);
    expect(find.text('cargo test'), findsOneWidget);
    for (final etichetta in ['Consenti', 'Nega', 'Al terminale']) {
      pulsante(t, etichetta);
    }
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(nucleo.chiamate, ['consenti(5)']);
    expect(t.takeException(), isNull);
  });

  testWidgets('i bersagli nel permesso restano di almeno 48 dp anche a scala normale', (t) async {
    await mostra(t, permesso(), scala: 1);
    for (final etichetta in ['Consenti', 'Nega', 'Al terminale']) {
      pulsante(t, etichetta);
    }
    await expectLater(t, meetsGuideline(textContrastGuideline));
  });

  testWidgets('la selezione resta agli aggiornamenti ma si azzera se cambia la domanda', (t) async {
    final scelta = find.text('Altro');
    await mostra(t, domanda(multipla: true), scala: 1);
    await t.tap(scelta);
    await t.pumpAndSettle();
    await mostra(t, domanda(multipla: true), scala: 1);
    expect(t.getSemantics(scelta), containsSemantics(isSelected: true));
    await mostra(t, domanda(multipla: true, testo: 'Che cosa rimando?'), scala: 1);
    expect(t.getSemantics(scelta), containsSemantics(isSelected: false));
    expect(t.getSemantics(find.text('Rispondi')), containsSemantics(hasTapAction: false));
  });

  for (final multipla in [false, true]) {
    testWidgets('la domanda ${multipla ? "multipla" : "semplice"} va a capo e offre scelte accessibili al 200%', (t) async {
      final nucleo = await mostra(t, domanda(multipla: multipla));
      final scelta = find.text(opzione);
      expect(t.getSize(scelta).height, greaterThan(60), reason: 'nessuna risposta troncata a una riga');
      expect(t.getSemantics(find.byType(SchedaAttesa)).label, 'alfa ha una domanda');
      pulsante(t, opzione);
      await t.tap(scelta);
      await t.pumpAndSettle();
      if (multipla) {
        expect(t.getSemantics(scelta), containsSemantics(isSelected: true));
        await Scrollable.ensureVisible(t.element(find.text('Rispondi')), alignment: 0.5);
        await t.pumpAndSettle();
        pulsante(t, 'Rispondi');
        await t.tap(find.text('Rispondi'));
      }
      expect(nucleo.chiamate, ['rispondi(8,$opzione)']);
      expect(t.takeException(), isNull);
    });
  }
}
