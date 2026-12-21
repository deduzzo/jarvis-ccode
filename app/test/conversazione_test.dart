import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/sblocco.dart';
import 'package:jarvis_ccode/schermate/attese.dart';
import 'package:jarvis_ccode/schermate/sessioni.dart';
import 'package:jarvis_ccode/schermate/terminale.dart';
import 'package:jarvis_ccode/tema.dart';

import 'finti.dart';

class Banco {
  final nucleo = NucleoFinto();
  final voce = DettaturaFinta();
  final bio = BiometriaFinta();
  late final c = Collegamento(nucleo);
  final id = BigInt.one;
  late final permesso = Attesa.permesso(
    id: id,
    richiesta: BigInt.two,
    sessione: 'orto',
    strumento: 'Bash',
    dettaglio: 'ls',
    completo: true,
  );

  void stato(String sintesi) => c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'orto', sintesi: sintesi)]));
  void attese(List<Attesa> a) => c.applica(NotiziaApp.attese(attese: a));

  Future<void> apri(WidgetTester t, {bool note = true}) async {
    final sblocco = Sblocco(bio);
    await sblocco.sblocca();
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: ''));
    stato('aspetta_prompt');
    if (note) attese([]);
    await t.pumpWidget(
      MaterialApp(
        theme: tema(),
        home: Scaffold(
          body: SchermataSessioni(
            collegamenti: [c],
            onFiltro: (_) {},
            sblocco: sblocco,
            dettatura: voce,
            onDimentica: (_) async {},
            onAbbinaAltro: () {},
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('orto'));
    await t.pumpAndSettle();
  }

  void pagina(List<int> numeri, {String? prima, String? precedente, String versione = 'v1', String? errore, BigInt? sessione}) {
    c.applica(
      NotiziaApp.conversazione(
        id: sessione ?? id,
        versione: versione,
        prima: prima,
        precedente: precedente,
        errore: errore,
        messaggi: [for (final i in numeri) MessaggioApp(chiave: i.toString(), ruolo: 'utente', testo: 'messaggio $i')],
      ),
    );
  }

  Iterable<String> get invii => nucleo.chiamate.where((x) => x.startsWith('scrivi') || x.startsWith('tasto'));
}

void main() {
  testWidgets('elenco, conversazione predefinita e terminale nel menu', (t) async {
    final b = Banco();
    await b.apri(t);
    expect(b.nucleo.chiamate, contains('conversazione(1,null,null)'));
    expect(b.nucleo.chiamate, isNot(contains('guarda(1)')));
    await t.tap(find.byTooltip('Altre opzioni'));
    await t.pumpAndSettle();
    await t.tap(find.text('Terminale'));
    await t.pumpAndSettle();
    expect(find.byType(SchermataTerminale), findsOneWidget);
    expect(b.nucleo.chiamate, contains('guarda(1)'));
    b.nucleo.chiamate.clear();
    await t.pump(const Duration(seconds: 5));
    expect(b.nucleo.chiamate, isEmpty);
  });

  testWidgets('dettatura e invio per id in due tempi, senza duplicazioni', (t) async {
    final b = Banco();
    await b.apri(t);
    expect(find.text('Aspetta un prompt'), findsOneWidget);
    await t.tap(find.byTooltip('Detta'));
    await t.pumpAndSettle();
    b.voce.parla('controlla qui', finale: true);
    await t.pumpAndSettle();
    expect(b.invii, isEmpty);
    await t.tap(find.text('Invia'));
    await t.pump();
    expect(b.invii, ['scrivi(1,controlla qui)']);
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(milliseconds: 450));
    expect(b.invii, ['scrivi(1,controlla qui)', 'tasto(1,invio)']);
    expect(b.nucleo.prompt, ['uuid-prova', 'uuid-prova']);
    expect(find.text('controlla qui'), findsNothing);
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(seconds: 1));
    expect(b.invii, hasLength(2));
  });

  testWidgets('nuova sessione con stesso id e cartella chiude la bozza e annulla Invio', (t) async {
    final b = Banco();
    await b.apri(t);
    await t.enterText(find.byType(TextField), 'qui');
    await t.tap(find.text('Invia'));
    b.c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'orto', uuid: 'altra')]));
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 1));
    expect(b.invii, ['scrivi(1,qui)']);
    expect(find.byTooltip('Ingrandisci il testo'), findsNothing);
  });

  testWidgets('lasciando il campo durante una disconnessione si libera la sessione', (t) async {
    final b = Banco();
    await b.apri(t);
    await t.enterText(find.byType(TextField), 'qui');
    expect(b.nucleo.chiamate, contains('ferma(1,true)'));
    b.c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: ''));
    FocusManager.instance.primaryFocus?.unfocus();
    await t.pumpAndSettle();
    expect(b.nucleo.chiamate, contains('ferma(1,false)'));
  });

  testWidgets('un messaggio che supera un MiB in UTF-8 resta in bozza senza Invio', (t) async {
    final b = Banco();
    await b.apri(t);
    final campo = t.widget<TextField>(find.byType(TextField));
    final lungo = 'è' * (512 * 1024 + 1);
    campo.controller!.text = lungo;
    campo.onSubmitted!(lungo);
    final rimasto = campo.controller!.text.length;
    campo.controller!.clear();
    await t.pump(const Duration(seconds: 1));
    expect(rimasto, lungo.length);
    expect(b.invii, isEmpty);
    expect(find.textContaining('troppo lungo'), findsOneWidget);
  });

  testWidgets('controlla stato e attese anche dalla tastiera e prima di Invio', (t) async {
    final b = Banco();
    await b.apri(t, note: false);
    await t.enterText(find.byType(TextField), 'bozza');
    await t.testTextInput.receiveAction(TextInputAction.send);
    await t.pump();
    b.attese([]);
    for (final s in ['sconosciuto', 'aspetta_te']) {
      b.stato(s);
      await t.pump();
      await t.tap(find.text('Invia'));
      await t.pump(const Duration(seconds: 1));
    }
    expect(b.invii, isEmpty);
    expect(find.text('bozza'), findsOneWidget);
    b.stato('in_produzione');
    await t.pump();
    expect(find.text('Al lavoro'), findsOneWidget);
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(milliseconds: 100));
    b.attese([b.permesso]);
    await t.pump(const Duration(milliseconds: 500));
    expect(b.invii, ['scrivi(1,bozza)']);
    expect(find.text('Richiesta aperta'), findsOneWidget);
  });

  testWidgets('schede della sola sessione, permesso biometrico e domanda, a scala 2', (t) async {
    final b = Banco();
    await b.apri(t);
    t.view.physicalSize = const Size(320, 700);
    t.view.devicePixelRatio = 1;
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    final domanda = Attesa.domanda(
      id: b.id,
      richiesta: BigInt.from(4),
      sessione: 'orto',
      domande: const [
        DomandaApp(testo: 'Dove?', intestazione: '', opzioni: ['Qui', 'Lì'], multipla: false),
      ],
    );
    b.attese([
      b.permesso,
      Attesa.permesso(id: BigInt.two, richiesta: BigInt.from(3), sessione: 'altra', strumento: 'Bash', dettaglio: 'altro', completo: true),
    ]);
    b.pagina([1]);
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(find.byType(SchedaAttesa), findsOneWidget);
    await Scrollable.ensureVisible(t.element(find.text('Consenti')), alignment: 0.5);
    await t.pumpAndSettle();
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(b.bio.motivi.last, contains('Bash'));
    expect(b.nucleo.chiamate, contains('consenti(2)'));
    b.attese([domanda]);
    await t.pumpAndSettle();
    await Scrollable.ensureVisible(t.element(find.text('Qui')), alignment: 0.5);
    await t.pumpAndSettle();
    await t.tap(find.text('Qui'));
    await t.pump();
    expect(b.nucleo.chiamate, contains('rispondi(4,Qui)'));
    expect(t.takeException(), isNull);
  });

  testWidgets('unisce pagine e aggiornamenti senza altre sessioni né doppioni', (t) async {
    final b = Banco();
    await b.apri(t);
    b.pagina([2, 3], precedente: 'p2');
    await t.pumpAndSettle();
    await t.tap(find.text('Messaggi precedenti'));
    expect(b.nucleo.chiamate, contains('conversazione(1,p2,null)'));
    b.pagina([1], prima: 'p2');
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 2));
    expect(b.nucleo.chiamate, contains('conversazione(1,null,v1)'));
    b.pagina([3, 4], versione: 'v2', precedente: 'p3');
    b.pagina([5], sessione: BigInt.two);
    await t.pumpAndSettle();
    for (var i = 1; i <= 4; i++) {
      expect(find.text('messaggio $i'), findsOneWidget);
    }
    expect(find.text('messaggio 5'), findsNothing);
    expect(find.text('Messaggi precedenti'), findsNothing);
  });

  testWidgets('segue la coda e conserva il punto di lettura se si risale', (t) async {
    final b = Banco();
    await b.apri(t);
    b.pagina(List.generate(30, (i) => i));
    await t.pumpAndSettle();
    expect(find.text('messaggio 29').hitTestable(), findsOneWidget);
    b.pagina([29, 30], versione: 'v2', precedente: 'p');
    await t.pumpAndSettle();
    expect(find.text('messaggio 30').hitTestable(), findsOneWidget);
    await t.drag(find.text('messaggio 28'), const Offset(0, 320));
    await t.pumpAndSettle();
    final y = t.getTopLeft(find.text('messaggio 25')).dy;
    b.pagina([30, 31, 32], versione: 'v3', precedente: 'q');
    await t.pumpAndSettle();
    expect(t.getTopLeft(find.text('messaggio 25')).dy, closeTo(y, 1));
  });

  testWidgets('file assente propone il terminale e riprova', (t) async {
    final b = Banco();
    await b.apri(t);
    b.pagina([], errore: 'Conversazione non disponibile');
    await t.pumpAndSettle();
    expect(find.text('Apri il terminale'), findsOneWidget);
    b.pagina([1]);
    await t.pumpAndSettle();
    expect(find.text('Apri il terminale'), findsNothing);
    expect(find.text('messaggio 1'), findsOneWidget);
  });

  testWidgets('una nuova scheda non sposta i messaggi che si stanno leggendo', (t) async {
    final b = Banco();
    await b.apri(t);
    b.pagina(List.generate(30, (i) => i));
    await t.pumpAndSettle();
    await t.drag(find.text('messaggio 28'), const Offset(0, 320));
    await t.pumpAndSettle();
    final y = t.getTopLeft(find.text('messaggio 25')).dy;
    b.attese([b.permesso]);
    await t.pumpAndSettle();
    expect(t.getTopLeft(find.text('messaggio 25')).dy, closeTo(y, 1));
    expect(find.text('Richiesta aperta'), findsOneWidget);
  });

  testWidgets('se arriva più di una pagina si resta sul messaggio letto finché si sceglie di passare ai nuovi', (t) async {
    final b = Banco();
    await b.apri(t);
    b.pagina(List.generate(30, (i) => i));
    await t.pumpAndSettle();
    await t.drag(find.text('messaggio 28'), const Offset(0, 320));
    await t.pumpAndSettle();
    final y = t.getTopLeft(find.text('messaggio 25')).dy;
    b.pagina(List.generate(40, (i) => i + 70), versione: 'v2', precedente: 'p70');
    await t.pumpAndSettle();
    expect(t.getTopLeft(find.text('messaggio 25')).dy, closeTo(y, 1));
    await t.drag(find.text('messaggio 25'), const Offset(0, -600));
    await t.pumpAndSettle();
    await t.tap(find.text('Nuovi messaggi'));
    await t.pumpAndSettle();
    expect(find.text('messaggio 109').hitTestable(), findsOneWidget);
  });

  testWidgets('testo doppio con tastiera, bozza lunga e pulsanti accessibili', (t) async {
    final b = Banco();
    await b.apri(t);
    t.view.physicalSize = const Size(320, 568);
    t.view.devicePixelRatio = 1;
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    b.pagina([1]);
    await t.pumpAndSettle();
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    await expectLater(t, meetsGuideline(textContrastGuideline));
    t.view.viewInsets = const FakeViewPadding(bottom: 295);
    await t.enterText(find.byType(TextField), 'Un messaggio da rivedere. ' * 10);
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(t.widget<TextField>(find.byType(TextField)).maxLines, 1);
    await t.tap(find.byTooltip('Invia'));
    await t.pump(const Duration(milliseconds: 450));
    expect(b.invii.last, 'tasto(1,invio)');
  });
}
