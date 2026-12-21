import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/lettore.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/coordinatore.dart';
import 'package:jarvis_ccode/schermate/mockup.dart';
import 'package:jarvis_ccode/schermate/revisioni.dart';

import 'finti.dart';

VoceApp v(String ruolo, String testo) => VoceApp(ruolo: ruolo, testo: testo);

Future<(NucleoFinto, Collegamento, DettaturaFinta, LettoreFinto)> coordinatore(WidgetTester t) async {
  final nuc = NucleoFinto();
  final c = Collegamento(nuc);
  final voce = DettaturaFinta();
  final lettore = LettoreFinto();
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
  c.applica(NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: 'claude', voce: false, id: BigInt.from(9))));
  await t.pumpWidget(MaterialApp(home: SchermataCoordinatore(collegamento: c, dettatura: voce, lettore: lettore)));
  await t.pumpAndSettle();
  return (nuc, c, voce, lettore);
}

void main() {
  testWidgets('bolle dalla conversazione del coordinatore', (t) async {
    final (nuc, c, _, _) = await coordinatore(t);
    expect(nuc.chiamate, contains('risposte(9)'));
    c.applica(NotiziaApp.risposte(id: BigInt.from(9), voci: [v('utente', 'fai il punto'), v('coordinatore', '**Tre** sessioni al lavoro')]));
    await t.pumpAndSettle();
    expect(find.text('fai il punto'), findsOneWidget);
    expect(find.text('Tre sessioni al lavoro'), findsOneWidget);
    // Si rilegge a giri mentre la chat è aperta.
    nuc.chiamate.clear();
    await t.pump(SchermataCoordinatore.giro);
    expect(nuc.chiamate, contains('risposte(9)'));
    // Le voci di un'altra sessione non si mostrano; l'errore sì.
    c.applica(NotiziaApp.risposte(id: BigInt.from(3), voci: [v('coordinatore', 'altro')]));
    await t.pumpAndSettle();
    expect(find.text('altro'), findsNothing);
    c.applica(NotiziaApp.risposte(id: BigInt.from(9), voci: const [], errore: 'conversazione non trovata'));
    await t.pumpAndSettle();
    expect(find.text('conversazione non trovata'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('legge solo le risposte nuove, e mani libere manda dopo il conto con annulla', (t) async {
    final (nuc, c, voce, lettore) = await coordinatore(t);
    c.applica(NotiziaApp.risposte(id: BigInt.from(9), voci: [v('coordinatore', 'vecchia')]));
    await t.pumpAndSettle();
    await t.tap(find.byTooltip('Leggi le risposte ad alta voce'));
    await t.pump();
    c.applica(NotiziaApp.risposte(id: BigInt.from(9), voci: [v('coordinatore', 'vecchia'), v('utente', 'e ora?'), v('coordinatore', 'Fatto, **due** test')]));
    await t.pumpAndSettle();
    expect(lettore.letti, ['Fatto, due test'], reason: 'la storia vecchia non si legge');
    // Mani libere: ascolta, mostra il testo e lo manda dopo tre secondi.
    await t.tap(find.byKey(const ValueKey('mani-libere')));
    await t.pumpAndSettle();
    expect(voce.inAscolto, isTrue);
    voce.parla('controlla le revisioni', finale: true);
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('controlla le revisioni'), findsOneWidget, reason: 'visibile prima di partire');
    expect(find.text('Invio fra 3 s'), findsOneWidget);
    await t.tap(find.text('Annulla'));
    await t.pump(const Duration(seconds: 4));
    expect(nuc.chiamate.where((x) => x.startsWith('scrivi')), isEmpty, reason: 'annullato');
    expect(nuc.chiamate.where((x) => x.startsWith('consenti')), isEmpty);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('mani libere invia allo scadere', (t) async {
    final (nuc, c, voce, _) = await coordinatore(t);
    await t.tap(find.byKey(const ValueKey('mani-libere')));
    await t.pumpAndSettle();
    voce.parla('fai il punto', finale: true);
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    await t.pump(const Duration(seconds: 1));
    expect(nuc.chiamate.where((x) => x.startsWith('scrivi')), isEmpty);
    await t.pump(const Duration(seconds: 1));
    expect(nuc.chiamate, containsAllInOrder(['scrivi(9,fai il punto)', 'tasto(9,invio)']));
    expect(nuc.chiamate.where((x) => x.startsWith('consenti')), isEmpty);
    c.applica(NotiziaApp.risposte(id: BigInt.from(9), voci: const []));
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('mani libere non manda niente se il coordinatore aspetta te, né testo vuoto', (t) async {
    final (nuc, c, voce, _) = await coordinatore(t);
    c.applica(NotiziaApp.attese(attese: [
      Attesa.permesso(richiesta: BigInt.from(3), id: BigInt.from(9), sessione: 'coordinatore', strumento: 'Bash', dettaglio: 'rm -rf x', completo: true),
    ]));
    await t.tap(find.byKey(const ValueKey('mani-libere')));
    await t.pumpAndSettle();
    voce.parla('sì', finale: true);
    await t.pump();
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(seconds: 1));
    }
    expect(nuc.chiamate.where((x) => x.startsWith('scrivi') || x.startsWith('tasto')), isEmpty, reason: 'mai una risposta a voce al posto tuo');
    expect(find.textContaining('aspetta una tua risposta'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  test('vista web solo sul server locale del mockup', () {
    const s = 'http://127.0.0.1:5000/__jc/abc';
    expect(stessaOrigine('http://127.0.0.1:5000/pagina', s), isTrue);
    expect(stessaOrigine('http://127.0.0.1:50000/', s), isFalse);
    expect(stessaOrigine('http://127.0.0.1:5000@evil.example/', s), isFalse);
    expect(stessaOrigine('https://evil.example/', s), isFalse);
  });

  testWidgets('revisioni e rapporto', (t) async {
    final nuc = NucleoFinto();
    final c = Collegamento(nuc);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
    RevisioneApp r(int n, String stato) => RevisioneApp(
        revisione: BigInt.from(n), id: BigInt.one, progetto: 'alfa', revisore: 'Codex', tipo: 'sicurezza', stato: stato, motivo: '', sintesi: stato == 'pronta' ? '2 problemi' : '');
    c.applica(NotiziaApp.revisioni(revisioni: [r(5, 'pronta'), r(4, 'in_corso')]));
    await t.pumpWidget(MaterialApp(home: SchermataRevisioni(collegamento: c)));
    await t.pumpAndSettle();
    expect(find.text('Pronta'), findsOneWidget);
    expect(find.text('In corso'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('rev-4')));
    await t.pumpAndSettle();
    expect(nuc.chiamate, isNot(contains('rapporto(4)')), reason: 'solo le pronte hanno un rapporto');
    await t.tap(find.byKey(const ValueKey('rev-5')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(nuc.chiamate, contains('rapporto(5)'));
    c.applica(NotiziaApp.rapporto(revisione: BigInt.from(5), testo: '# Rapporto\n- un problema'));
    await t.pumpAndSettle();
    expect(find.textContaining('un problema'), findsOneWidget);
  });

  testWidgets('mockup: varianti, risposta e chiusura', (t) async {
    final nuc = NucleoFinto();
    final c = Collegamento(nuc);
    final m = MockupApp(mockup: BigInt.from(4), id: BigInt.from(3), sessione: 'web', domanda: 'Quale home?', varianti: const ['A', 'B']);
    c.applica(NotiziaApp.mockup(mockup: [m]));
    await t.pumpWidget(MaterialApp(home: Builder(
      builder: (ctx) => TextButton(
        onPressed: () => Navigator.of(ctx).push(MaterialPageRoute<void>(builder: (_) => SchermataMockup(collegamento: c, mockup: m, vista: false))),
        child: const Text('apri'),
      ),
    )));
    await t.tap(find.text('apri'));
    await t.pumpAndSettle();
    expect(find.text('Quale home?'), findsOneWidget);
    expect(nuc.chiamate, contains('apriMockup(4,0)'));
    await t.tap(find.byKey(const ValueKey('variante-1')));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('apriMockup(4,1)'));
    await t.tap(find.text('Approva'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, containsAllInOrder(['mockup(4,approvato,B,)', 'chiudiMockup']));
    expect(find.text('Quale home?'), findsNothing);
    // Chiuso sul Mac mentre è aperto: si torna indietro.
    await t.tap(find.text('apri'));
    await t.pumpAndSettle();
    c.applica(const NotiziaApp.mockup(mockup: []));
    await t.pumpAndSettle();
    expect(find.text('Quale home?'), findsNothing);
  });

  test('relay del Mac salvato tramite il collegamento', () {
    final nuc = NucleoFinto();
    final c = Collegamento(nuc);
    String? salvato;
    c.suRelay = (m) => salvato = m;
    c.applica(const NotiziaApp.relay(mac: '{"relay":"https://r.esempio.it"}'));
    expect(salvato, '{"relay":"https://r.esempio.it"}');
  });

  test('testo da leggere senza codice né segni', () {
    expect(daLeggere('Ecco:\n```rust\nfn x() {}\n```\n**fatto** `ok`'), 'Ecco: (codice) fatto ok');
    expect(daLeggere('a' * 700).length, 601);
  });
}
