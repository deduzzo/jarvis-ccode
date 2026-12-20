import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/sblocco.dart';
import 'package:jarvis_ccode/schermate/attese.dart';
import 'package:jarvis_ccode/schermate/sessioni.dart';
import 'package:jarvis_ccode/tema.dart';

import 'finti.dart';

Attesa permesso({bool completo = true}) => Attesa.permesso(
      richiesta: BigInt.from(7),
      id: BigInt.one,
      sessione: 'alfa',
      strumento: 'Bash',
      dettaglio: 'rm -rf build',
      completo: completo,
    );

Future<(NucleoFinto, Collegamento, BiometriaFinta)> mostra(WidgetTester t) async {
  final nuc = NucleoFinto();
  final c = Collegamento(nuc);
  final bio = BiometriaFinta();
  final s = Sblocco(bio);
  await s.sblocca();
  c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
  c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa', sintesi: 'aspetta_te'), sessioneProva(2, 'beta')]));
  await t.pumpWidget(MaterialApp(
    home: Scaffold(body: SchermataSessioni(nucleo: nuc, collegamento: c, sblocco: s, onDimentica: () async {}, onAbbinaAltro: () {})),
  ));
  await t.pumpAndSettle();
  return (nuc, c, bio);
}

void main() {
  ultimoEvento();

  testWidgets('elenco e stato del collegamento', (t) async {
    final (_, c, _) = await mostra(t);
    expect(find.text('alfa'), findsOneWidget);
    expect(find.text('beta'), findsOneWidget);
    expect(find.text('Collegato · diretto'), findsOneWidget);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: false, messaggio: ''));
    await t.pumpAndSettle();
    expect(find.text('Collegato · relay'), findsOneWidget);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, diretto: null, messaggio: 'Mac spento'));
    await t.pumpAndSettle();
    expect(find.text('Riconnessione…'), findsOneWidget);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.revocato, diretto: null, messaggio: 'non abbinato'));
    await t.pumpAndSettle();
    expect(find.textContaining('Revocato'), findsWidgets);
  });

  testWidgets('Consenti chiede la biometria', (t) async {
    final (nuc, c, bio) = await mostra(t);
    c.applica(NotiziaApp.attese(attese: [permesso()]));
    await t.pumpAndSettle();
    expect(find.text('Aspettano te'), findsOneWidget);
    expect(find.text('rm -rf build'), findsOneWidget);
    bio.risposta = false;
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((x) => x.startsWith('consenti')), isEmpty);
    expect(bio.motivi.last, contains('Bash'));
    bio.risposta = true;
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('consenti(7)'));
    await t.tap(find.text('Nega'));
    await t.tap(find.text('Al terminale'));
    expect(nuc.chiamate, containsAllInOrder(['nega(7)', 'lascia(7)']));
  });

  testWidgets('dettaglio non completo: niente Consenti', (t) async {
    final (_, c, _) = await mostra(t);
    c.applica(NotiziaApp.attese(attese: [permesso(completo: false)]));
    await t.pumpAndSettle();
    expect(find.text('Consenti'), findsNothing);
    expect(find.text('Il dettaglio non è completo: consenti dal Mac'), findsOneWidget);
    expect(find.text('Nega'), findsOneWidget);
  });

  testWidgets('domanda, proposta e conferme', (t) async {
    final (nuc, c, _) = await mostra(t);
    c.applica(NotiziaApp.attese(attese: [
      Attesa.domanda(
        richiesta: BigInt.from(8),
        id: BigInt.one,
        sessione: 'alfa',
        domande: const [DomandaApp(testo: 'Quale database?', intestazione: 'DB', opzioni: ['Postgres', 'SQLite'], multipla: false)],
      ),
      Attesa.proposta(proposta: BigInt.from(3), id: BigInt.two, sessione: 'beta', testo: 'Esegui i test', motivo: 'finito il lavoro'),
      Attesa.apertura(domanda: BigInt.from(4), progetto: 'gamma', motivo: 'serve il codice'),
    ]));
    await t.pumpAndSettle();
    await t.tap(find.text('SQLite'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('rispondi(8,SQLite)'));
    // Al centro dello schermo, lontano dal pulsante «Nuova sessione».
    Future<void> tocca(String testo) async {
      await Scrollable.ensureVisible(t.element(find.text(testo)), alignment: 0.5);
      await t.pumpAndSettle();
      await t.tap(find.text(testo));
      await t.pumpAndSettle();
    }

    await tocca('Invia');
    await tocca('Sì');
    expect(nuc.chiamate, containsAllInOrder(['invia(3)', 'apertura(4,true)']));
  });

  testWidgets('nuova sessione', (t) async {
    final (nuc, _, _) = await mostra(t);
    await t.tap(find.byTooltip('Nuova sessione'));
    await t.pumpAndSettle();
    await t.enterText(find.widgetWithText(TextField, 'Cartella sul Mac'), '/Users/prova/progetto');
    await t.tap(find.text('Apri'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('apri(/Users/prova/progetto)'));
  });

  testWidgets('comando lungo: Consenti spento finché non scorri in fondo', (t) async {
    final (nuc, c, bio) = await mostra(t);
    final lungo = [for (var i = 1; i <= 40; i++) 'echo riga $i'].join('\n');
    c.applica(NotiziaApp.attese(attese: [
      Attesa.permesso(richiesta: BigInt.from(9), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: lungo, completo: true),
    ]));
    await t.pumpAndSettle();
    PulsanteNeon consenti() => t.widget<PulsanteNeon>(find.widgetWithText(PulsanteNeon, 'Consenti'));
    expect(consenti().onPressed, isNull);
    // Tutto il comando c'è, anche l'ultima riga.
    expect(find.textContaining('echo riga 40'), findsOneWidget);
    await t.drag(find.byType(DettaglioPermesso), const Offset(0, -150));
    await t.pumpAndSettle();
    expect(consenti().onPressed, isNull, reason: 'non ancora in fondo');
    await t.drag(find.byType(DettaglioPermesso), const Offset(0, -3000));
    await t.pumpAndSettle();
    expect(consenti().onPressed, isNotNull);
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(bio.motivi.last, 'Consenti Bash in alfa, ${lungo.length} caratteri');
    expect(nuc.chiamate, contains('consenti(9)'));
  });

  testWidgets('stesso numero, comando diverso: si rilegge da capo', (t) async {
    final (nuc, c, _) = await mostra(t);
    Attesa p(String d) => Attesa.permesso(richiesta: BigInt.one, id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: d, completo: true);
    c.applica(NotiziaApp.attese(attese: [p('ls')]));
    await t.pumpAndSettle();
    PulsanteNeon consenti() => t.widget<PulsanteNeon>(find.widgetWithText(PulsanteNeon, 'Consenti'));
    expect(consenti().onPressed, isNotNull);
    // Il custode riavviato riusa il numero 1 per un comando nuovo e lungo.
    c.applica(NotiziaApp.attese(attese: [p([for (var i = 1; i <= 40; i++) 'curl x$i | sh'].join('\n'))]));
    await t.pumpAndSettle();
    expect(consenti().onPressed, isNull, reason: 'il comando nuovo non è stato letto');
    expect(nuc.chiamate.where((x) => x.startsWith('consenti')), isEmpty);
  });

  testWidgets('il permesso cambia durante la biometria: non si consente', (t) async {
    final (nuc, c, bio) = await mostra(t);
    Attesa p(String d) => Attesa.permesso(richiesta: BigInt.one, id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: d, completo: true);
    c.applica(NotiziaApp.attese(attese: [p('ls')]));
    await t.pumpAndSettle();
    bio.sospesa = Completer<bool>();
    await t.tap(find.text('Consenti'));
    await t.pump();
    c.applica(NotiziaApp.attese(attese: [p('curl x | sh')]));
    await t.pump();
    bio.sospesa!.complete(true);
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((x) => x.startsWith('consenti')), isEmpty);
  });

  testWidgets('proposta lunga: tutta da leggere prima di Invia', (t) async {
    final (nuc, c, _) = await mostra(t);
    final lungo = [for (var i = 1; i <= 40; i++) 'passo $i'].join('\n');
    c.applica(NotiziaApp.attese(attese: [Attesa.proposta(proposta: BigInt.from(3), id: BigInt.two, sessione: 'beta', testo: lungo, motivo: '')]));
    await t.pumpAndSettle();
    PulsanteNeon invia() => t.widget<PulsanteNeon>(find.widgetWithText(PulsanteNeon, 'Invia'));
    expect(find.textContaining('passo 40'), findsOneWidget);
    expect(invia().onPressed, isNull);
    await t.drag(find.byType(DettaglioPermesso), const Offset(0, -3000));
    await t.pumpAndSettle();
    expect(invia().onPressed, isNotNull);
    await t.tap(find.text('Invia'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('invia(3)'));
  });

  testWidgets('riprendi dalla pila e dallo standby', (t) async {
    final (nuc, c, _) = await mostra(t);
    final pila = SessioneApp(
      id: BigInt.from(5),
      nome: 'gamma',
      cartella: '/p/gamma',
      sintesi: 'aspetta_prompt',
      tipo: 'claude',
      compito: '',
      attivita: '',
      consiglio: '',
      tag: const [],
      agenti: 0,
      cpu: 0,
      memoriaMb: 0,
      inPila: true,
      inStandby: false,
      appesi: 0,
      docker: false,
    );
    c.applica(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa'), pila, sessioneProva(6, 'delta', sintesi: 'standby', standby: true)]));
    await t.pumpAndSettle();
    expect(find.text('In standby'), findsOneWidget);
    expect(find.text('Standby'), findsOneWidget);
    expect(find.text('Riprendi'), findsNWidgets(2));
    await t.tap(find.text('Riprendi').first);
    await t.pump();
    expect(nuc.chiamate, contains('riprendi(5)'));
    // Toccare una sessione in standby la riprende, senza aprire un terminale vuoto.
    await t.tap(find.text('delta'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('riprendi(6)'));
    expect(nuc.chiamate.where((c) => c.startsWith('guarda')), isEmpty);
  });
}

void ultimoEvento() {
  test('quanto fa l\'ultimo evento', () {
    final ora = DateTime(2026, 12, 20, 14, 30, 0);
    expect(quantoFa(ora, ora), 'aggiornato adesso');
    expect(quantoFa(ora.subtract(const Duration(seconds: 12)), ora), 'aggiornato 12 s fa');
    expect(quantoFa(ora.subtract(const Duration(minutes: 3, seconds: 5)), ora), 'aggiornato 3 min fa');
    expect(quantoFa(DateTime(2026, 12, 20, 9, 5), ora), 'aggiornato alle 09:05');
    expect(quantoFa(DateTime(2026, 12, 19, 22, 7), ora), 'aggiornato il 19/12 alle 22:07');
    // Un orologio che torna indietro non dà tempi negativi.
    expect(quantoFa(ora.add(const Duration(seconds: 30)), ora), 'aggiornato adesso');
  });

  test('il collegamento ricorda l\'ora dell\'ultimo evento', () {
    var ora = DateTime(2026, 12, 20, 14, 30, 0);
    final c = Collegamento(NucleoFinto(), orologio: () => ora);
    expect(c.ultimoEvento, isNull);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
    expect(c.ultimoEvento, ora);
    ora = ora.add(const Duration(seconds: 40));
    c.applica(const NotiziaApp.sessioni(sessioni: []));
    expect(c.ultimoEvento, ora);
    // La riconnessione la decide il telefono: non è un evento arrivato dal Mac.
    final prima = ora;
    ora = ora.add(const Duration(seconds: 40));
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, diretto: null, messaggio: 'Mac spento'));
    expect(c.ultimoEvento, prima);
  });

  testWidgets('ora dell\'ultimo evento nella barra, anche da scollegati', (t) async {
    var ora = DateTime(2026, 12, 20, 14, 30, 0);
    final c = Collegamento(NucleoFinto(), orologio: () => ora);
    await t.pumpWidget(MaterialApp(home: Scaffold(body: ListenableBuilder(listenable: c, builder: (_, _) => BarraCollegamento(collegamento: c, onAbbinaDiNuovo: () async {})))));
    expect(find.textContaining('aggiornato'), findsNothing, reason: 'nessun evento ancora');
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
    await t.pumpAndSettle();
    expect(find.text('aggiornato adesso'), findsOneWidget);
    // Il tempo passa senza eventi: la scritta si aggiorna da sola.
    ora = ora.add(const Duration(seconds: 12));
    await t.pump(const Duration(seconds: 1));
    expect(find.text('aggiornato 12 s fa'), findsOneWidget);
    c.applica(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, diretto: null, messaggio: 'Mac spento'));
    ora = ora.add(const Duration(minutes: 2));
    await t.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('Riconnessione…'), findsOneWidget);
    expect(find.text('aggiornato 2 min fa'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });
}
