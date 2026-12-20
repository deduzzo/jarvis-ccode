import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/nucleo.dart';

import 'finti.dart';

/// L'app abbinata e sbloccata, con un orologio che la prova sposta.
Future<(BiometriaFinta, CustodiaFinta, void Function(Duration))> avviaAbbinata(WidgetTester t,
    {NucleoFinto? nucleo, CustodiaFinta? custodia, RiquadroFinto? riquadro}) async {
  final bio = BiometriaFinta();
  final cus = custodia ?? CustodiaFinta(macSalvato: macProva);
  var ora = DateTime(2026, 12, 20, 10);
  await t.pumpWidget(JarvisApp(
    nucleo: nucleo ?? NucleoFinto(),
    custodia: cus,
    biometria: bio,
    link: const Stream.empty(),
    fotocamera: false,
    adesso: () => ora,
    riquadro: riquadro ?? RiquadroFinto(),
  ));
  await t.pumpAndSettle();
  return (bio, cus, (Duration d) => ora = ora.add(d));
}

Future<void> inSfondo(WidgetTester t, void Function(Duration) avanti, Duration quanto) async {
  for (final s in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) {
    t.binding.handleAppLifecycleStateChanged(s);
  }
  await t.pump();
  avanti(quanto);
  for (final s in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) {
    t.binding.handleAppLifecycleStateChanged(s);
  }
  await t.pumpAndSettle();
}

void main() {
  testWidgets('dopo cinque minuti in sfondo lo sblocco copre anche le finestre aperte', (t) async {
    final (bio, _, avanti) = await avviaAbbinata(t);
    await t.tap(find.byTooltip('Nuova sessione'));
    await t.pumpAndSettle();
    expect(find.text('Cartella sul Mac'), findsOneWidget);
    bio.risposta = false;
    await inSfondo(t, avanti, const Duration(minutes: 6));
    expect(find.text('Sblocca').hitTestable(), findsOneWidget);
    expect(find.text('Cartella sul Mac'), findsNothing, reason: 'la finestra aperta prima non resta sopra');
    // Sbloccato di nuovo, si riparte dall'elenco.
    bio.risposta = true;
    await t.tap(find.text('Sblocca'));
    await t.pumpAndSettle();
    expect(find.byTooltip('Nuova sessione'), findsOneWidget);
    expect(find.text('Cartella sul Mac'), findsNothing);
  });

  testWidgets('Dimentica il Mac chiede la biometria', (t) async {
    final (bio, cus, _) = await avviaAbbinata(t);
    Future<void> dimentica() async {
      await t.tap(find.byType(PopupMenuButton<String>));
      await t.pumpAndSettle();
      await t.tap(find.text('Dimentica il Mac'));
      await t.pumpAndSettle();
      await t.tap(find.text('Dimentica'));
      await t.pumpAndSettle();
    }

    bio.risposta = false;
    await dimentica();
    expect(cus.macSalvato, isNotNull, reason: 'senza biometria il Mac resta');
    expect(bio.motivi.last, contains('Dimentica'));
    bio.risposta = true;
    await dimentica();
    // La chiusura del collegamento finto passa da un flusso vero: un attimo di tempo reale.
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(cus.macSalvato, isNull);
  });

  testWidgets('inattività in primo piano: dopo cinque minuti senza tocchi chiede lo sblocco', (t) async {
    final (bio, _, avanti) = await avviaAbbinata(t);
    avanti(const Duration(minutes: 4));
    await t.pump(const Duration(seconds: 16));
    expect(find.text('Sblocca').hitTestable(), findsNothing);
    // Un tocco rimanda la chiusura.
    await t.tap(find.text('Jarvis CCode'));
    avanti(const Duration(minutes: 4));
    await t.pump(const Duration(seconds: 16));
    expect(find.text('Sblocca').hitTestable(), findsNothing);
    bio.risposta = false;
    avanti(const Duration(minutes: 2));
    await t.pump(const Duration(seconds: 16));
    await t.pumpAndSettle();
    expect(find.text('Sblocca').hitTestable(), findsOneWidget);
  });

  testWidgets('portachiavi rotto: lo dice e si può riprovare', (t) async {
    final cus = CustodiaFinta(macSalvato: macProva)..rotta = true;
    final nuc = NucleoFinto();
    await avviaAbbinata(t, nucleo: nuc, custodia: cus);
    expect(find.textContaining('portachiavi'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), isEmpty);
    cus.rotta = false;
    await t.tap(find.text('Riprova'));
    await t.pumpAndSettle();
    expect(find.byTooltip('Nuova sessione'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(1));
  });

  testWidgets('errore del flusso: niente schermo vuoto, si riprova', (t) async {
    final nuc = NucleoFinto();
    final rotto = StreamController<NotiziaApp>();
    nuc.flussoCollega = rotto.stream;
    await avviaAbbinata(t, nucleo: nuc);
    rotto.addError(Exception('nucleo fermo'));
    await t.pumpAndSettle();
    expect(find.textContaining('Collegamento interrotto'), findsOneWidget);
    nuc.flussoCollega = null;
    await t.tap(find.text('Riprova'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(2));
    expect(find.textContaining('Collegamento interrotto'), findsNothing);
  });

  testWidgets('in sfondo il collegamento si chiude e al ritorno riparte', (t) async {
    final nuc = NucleoFinto();
    final (_, _, avanti) = await avviaAbbinata(t, nucleo: nuc);
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(1));
    await inSfondo(t, avanti, const Duration(minutes: 1));
    // La chiusura del flusso finto vuole un attimo di tempo reale; il nuovo avvio la aspetta.
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('scollega'));
    expect(nuc.chiamate.lastIndexWhere((c) => c.startsWith('collega(')), greaterThan(nuc.chiamate.indexOf('scollega')), reason: 'si ricollega dopo, non prima');
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(2));
    expect(find.text('Sblocca').hitTestable(), findsNothing, reason: 'un minuto non basta per richiudere');
  });

  testWidgets('il codice del telefono (Android) mette in pausa ma non scollega il Consenti', (t) async {
    final nuc = NucleoFinto();
    final (bio, _, avanti) = await avviaAbbinata(t, nucleo: nuc);
    nuc.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
    nuc.notizie.add(NotiziaApp.attese(attese: [
      Attesa.permesso(richiesta: BigInt.from(7), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: 'ls', completo: true),
    ]));
    await t.pumpAndSettle();
    bio.sospesa = Completer<bool>();
    await t.tap(find.text('Consenti'));
    await t.pump();
    // La schermata del codice copre l'app: pausa e ritorno, il collegamento resta.
    await inSfondo(t, avanti, const Duration(seconds: 10));
    expect(nuc.chiamate, isNot(contains('scollega')));
    bio.sospesa!.complete(true);
    bio.sospesa = null;
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('consenti(7)'));
    expect(nuc.chiamate, isNot(contains('scollega')));
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(1));
    // Se invece l'utente esce davvero durante la richiesta, si scollega appena finisce.
    bio.sospesa = Completer<bool>();
    nuc.notizie.add(NotiziaApp.attese(attese: [
      Attesa.permesso(richiesta: BigInt.from(8), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: 'pwd', completo: true),
    ]));
    await t.pumpAndSettle();
    await t.tap(find.text('Consenti'));
    await t.pump();
    for (final s in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) {
      t.binding.handleAppLifecycleStateChanged(s);
    }
    await t.pump();
    bio.sospesa!.complete(false);
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pump();
    expect(nuc.chiamate, contains('scollega'));
    // Al ritorno si ricollega.
    for (final s in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) {
      t.binding.handleAppLifecycleStateChanged(s);
    }
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')), hasLength(2));
  });

  testWidgets('il riquadro riceve solo il numero delle attese, quando cambia', (t) async {
    final nuc = NucleoFinto();
    final r = RiquadroFinto();
    await avviaAbbinata(t, nucleo: nuc, riquadro: r);
    nuc.notizie.add(NotiziaApp.attese(attese: [
      Attesa.permesso(richiesta: BigInt.from(7), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: 'ls', completo: true),
    ]));
    await t.pumpAndSettle();
    expect(r.numeri, isEmpty, reason: 'non ancora collegato: il numero non è sicuro');
    nuc.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
    await t.pumpAndSettle();
    expect(r.numeri, [1]);
    nuc.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa')]));
    await t.pumpAndSettle();
    expect(r.numeri, [1], reason: 'stesso numero: niente aggiornamento');
    nuc.notizie.add(const NotiziaApp.attese(attese: []));
    await t.pumpAndSettle();
    expect(r.numeri, [1, 0]);
  });

  testWidgets('il pulsante «+» è un cerchio senza ombra quadrata', (t) async {
    await avviaAbbinata(t);
    expect(find.byType(FloatingActionButton), findsNothing);
    final c = t.widget<Container>(find.descendant(of: find.byTooltip('Nuova sessione'), matching: find.byType(Container)).first);
    expect((c.decoration! as BoxDecoration).shape, BoxShape.circle);
  });
}
