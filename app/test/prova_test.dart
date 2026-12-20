import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/prova.dart';
import 'package:jarvis_ccode/schermate/mockup.dart';
import 'package:jarvis_ccode/terminale_pittore.dart';

import 'finti.dart';

const _pausa = Duration(seconds: 2);

/// L'app sbloccata; con `custodia` vuota parte dalla schermata di abbinamento.
Future<(BiometriaFinta, CustodiaFinta, NucleoFinto)> avvia(WidgetTester t, {CustodiaFinta? custodia, Duration? battito}) async {
  // Un telefono alto: l'elenco intero sta sullo schermo (ListView costruisce solo ciò che si vede).
  t.view.physicalSize = const Size(2400, 6000);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final bio = BiometriaFinta();
  final cus = custodia ?? CustodiaFinta();
  final nuc = NucleoFinto();
  await t.pumpWidget(JarvisApp(
    nucleo: nuc,
    custodia: cus,
    biometria: bio,
    link: const Stream.empty(),
    fotocamera: false,
    vistaWeb: false,
    riquadro: RiquadroFinto(),
    nucleoProva: () => NucleoProva(battito: battito, pausa: _pausa),
  ));
  await t.pumpAndSettle();
  return (bio, cus, nuc);
}

/// Il Mac finto risponde dopo un attimo, come uno vero.
Future<void> collegato(WidgetTester t) async {
  await t.pumpAndSettle();
  await passi(t, 5);
  await t.pumpAndSettle();
  // Il banner delle attese appena arrivate copre la barra in alto per qualche secondo.
  await t.pump(const Duration(seconds: 5));
  await t.pumpAndSettle();
}

Future<void> entra(WidgetTester t) async {
  await t.tap(find.text('Prova senza Mac'));
  await collegato(t);
}

Future<void> menu(WidgetTester t, String voce) async {
  await t.tap(find.byType(PopupMenuButton<String>));
  await t.pumpAndSettle();
  await t.tap(find.text(voce));
  await t.pumpAndSettle();
}

/// Il tempo che passa a piccoli passi (con i battiti accesi l'app non si ferma mai).
Future<void> passi(WidgetTester t, int quanti) async {
  for (var i = 0; i < quanti; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

/// Lo stato mostrato sulla scheda della sessione `id`.
Finder statoDi(int id, String stato) => find.descendant(of: find.byKey(ValueKey('s$id')), matching: find.text(stato));

/// Tutto ciò che, in Dart, aprirebbe una connessione: qui si annota e si rifiuta.
class _ReteVietata extends IOOverrides {
  final tentativi = <String>[];

  @override
  Future<Socket> socketConnect(dynamic host, int port, {dynamic sourceAddress, int sourcePort = 0, Duration? timeout}) {
    tentativi.add('connect $host:$port');
    return Future.error(const SocketException('rete vietata nella prova'));
  }

  @override
  Future<ConnectionTask<Socket>> socketStartConnect(dynamic host, int port, {dynamic sourceAddress, int sourcePort = 0}) {
    tentativi.add('startConnect $host:$port');
    return Future.error(const SocketException('rete vietata nella prova'));
  }

  @override
  Future<ServerSocket> serverSocketBind(dynamic address, int port, {int backlog = 0, bool v6Only = false, bool shared = false}) {
    tentativi.add('bind $address:$port');
    return Future.error(const SocketException('rete vietata nella prova'));
  }
}

class _HttpVietato extends HttpOverrides {
  _HttpVietato(this.tentativi);
  final List<String> tentativi;

  @override
  HttpClient createHttpClient(SecurityContext? context) {
    tentativi.add('http');
    throw const SocketException('rete vietata nella prova');
  }
}

void main() {
  storicoProva();

  testWidgets('dalla schermata di abbinamento la prova mostra le sessioni finte e uscendo non resta niente', (t) async {
    final (_, cus, nuc) = await avvia(t);
    expect(find.text('Abbina il Mac'), findsOneWidget);
    expect(find.text('Un Mac finto con sessioni di esempio: niente si collega davvero.'), findsOneWidget);
    await entra(t);

    expect(find.text('Prova · Mac finto'), findsOneWidget);
    for (final nome in ['negozio-web', 'api-prenotazioni', 'app-ricette', 'sito-studio']) {
      expect(find.text(nome), findsWidgets, reason: nome);
    }
    expect(find.text('Aspettano te'), findsOneWidget);
    expect(find.text('negozio-web chiede il permesso: Bash'), findsOneWidget);
    expect(find.text('Mockup da scegliere'), findsOneWidget);
    expect(find.textContaining('Memoria:'), findsOneWidget);
    expect(statoDi(2, 'Aspetta te'), findsOneWidget);
    expect(statoDi(3, 'Al lavoro'), findsOneWidget);
    expect(statoDi(4, 'Pronta'), findsOneWidget);
    expect(find.text('Collegato'), findsOneWidget);

    await menu(t, 'Esci dalla prova');
    expect(find.text('Abbina il Mac'), findsOneWidget);
    expect(find.text('Prova · Mac finto'), findsNothing);
    // Nessun Mac salvato, nessun abbinamento, il nucleo vero mai chiamato.
    expect(cus.macSalvato, isNull);
    expect(cus.elenco, isEmpty);
    expect(nuc.chiamate, isEmpty);
  });

  testWidgets('Consenti chiede la biometria e manda avanti la sessione', (t) async {
    final (bio, _, _) = await avvia(t);
    await entra(t);

    // Senza biometria non succede niente.
    bio.risposta = false;
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(bio.motivi.last, contains('Consenti Bash in negozio-web'));
    expect(find.text('negozio-web chiede il permesso: Bash'), findsOneWidget);
    expect(statoDi(2, 'Aspetta te'), findsOneWidget);

    bio.risposta = true;
    await t.tap(find.text('Consenti'));
    await t.pumpAndSettle();
    expect(find.text('negozio-web chiede il permesso: Bash'), findsNothing);
    expect(statoDi(2, 'Al lavoro'), findsOneWidget);
    await t.pump(_pausa * 4);
    await t.pumpAndSettle();
    expect(statoDi(2, 'Pronta'), findsOneWidget);
  });

  testWidgets('nella prova: allarmi, ricerca e mosaico con le anteprime', (t) async {
    await avvia(t);
    await entra(t);
    expect(find.text('◔ contesto al 88%'), findsOneWidget);
    expect(find.text('⏸ ferma da 12 min'), findsOneWidget);
    await t.enterText(find.byKey(const ValueKey('cerca-sessioni')), 'ricette');
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('s4')), findsOneWidget);
    expect(find.byKey(const ValueKey('s2')), findsNothing);
    await t.tap(find.byKey(const ValueKey('cerca-vuota')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('vista-mosaico')));
    await passi(t, 5);
    await t.pumpAndSettle();
    for (final id in [1, 2, 3, 4]) {
      expect(find.byKey(ValueKey('tessera-$id')), findsOneWidget, reason: 'tessera $id');
      expect(find.byKey(ValueKey('anteprima-$id')), findsOneWidget, reason: 'anteprima $id');
    }
    expect(find.byKey(const ValueKey('tessera-5')), findsNothing, reason: 'lo standby resta nella sua sezione');
    expect(find.text('◔ 88%'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('tessera-3')));
    await t.pumpAndSettle();
    expect(find.textContaining('api-prenotazioni'), findsWidgets);
  });

  test('le anteprime della prova sono le ultime righe di ogni sessione viva', () async {
    final p = NucleoProva(battito: null, pausa: const Duration(hours: 1));
    final notizie = <NotiziaApp>[];
    final flusso = p.collega(const [], '').listen(notizie.add);
    await Future<void>.delayed(const Duration(milliseconds: 500));
    p.anteprime();
    await Future<void>.delayed(const Duration(milliseconds: 200));
    final a = notizie.whereType<NotiziaApp_Anteprime>().last.anteprime;
    expect(a.map((x) => x.id.toInt()), [1, 2, 3, 4]);
    expect(a.every((x) => x.linee.length <= 12 && x.linee.isNotEmpty), isTrue);
    expect(a.every((x) => x.linee.last.testo.trim().isNotEmpty), isTrue, reason: 'niente righe vuote in fondo');
    expect(a.firstWhere((x) => x.id == BigInt.two).linee.map((l) => l.testo).join('\n'), contains('Vuoi procedere?'));
    await flusso.cancel();
  });

  testWidgets('Nega toglie la richiesta e la sessione aspetta istruzioni', (t) async {
    final (bio, _, _) = await avvia(t);
    await entra(t);
    await t.tap(find.text('Nega'));
    await t.pumpAndSettle();
    expect(find.text('negozio-web chiede il permesso: Bash'), findsNothing);
    expect(statoDi(2, 'Pronta'), findsOneWidget);
    expect(bio.motivi.where((m) => m.contains('Consenti')), isEmpty, reason: 'negare non chiede la biometria');
  });

  testWidgets('con un Mac abbinato la prova è nel menu e non tocca i dati veri', (t) async {
    final custodia = CustodiaFinta(macSalvato: macProva);
    final (_, cus, nuc) = await avvia(t, custodia: custodia);
    final elenco = List.of(cus.elenco);
    expect(nuc.chiamate, contains('collega($macProva)'));
    expect(find.text('Prova senza Mac'), findsNothing);

    await menu(t, 'Prova senza Mac');
    await collegato(t);
    expect(find.text('Prova · Mac finto'), findsOneWidget);
    expect(nuc.chiamate.last, 'scollega', reason: 'il Mac vero si scollega durante la prova');
    final prima = nuc.chiamate.length;

    // Nella prova il menu non ha le voci del Mac vero.
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    expect(find.text('Dimentica il Mac'), findsNothing);
    expect(find.text('Abbina un altro Mac'), findsNothing);
    await t.tap(find.text('Esci dalla prova'));
    await t.pumpAndSettle();

    expect(find.text('Prova · Mac finto'), findsNothing);
    // La chiusura del collegamento finto passa da un flusso vero: un attimo di tempo reale.
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate.sublist(prima).first, 'collega($macProva)', reason: 'uscendo si ricollega il Mac vero');
    expect(cus.macSalvato, macProva);
    expect(cus.elenco.map((m) => m.mac), elenco.map((m) => m.mac));
  });

  testWidgets('il coordinatore risponde e la sessione nuova compare nell\'elenco', (t) async {
    await avvia(t);
    await entra(t);

    await t.tap(find.byTooltip('Coordinatore'));
    await t.pumpAndSettle();
    expect(find.text('Come vanno le sessioni?'), findsOneWidget);
    await t.enterText(find.byType(TextField), 'ciao');
    await t.tap(find.text('Invia'));
    await t.pump(_pausa + const Duration(milliseconds: 100));
    await t.pumpAndSettle();
    expect(find.text('ciao'), findsOneWidget);
    expect(find.textContaining('coordinatore finto della prova'), findsOneWidget);
    await t.pageBack();
    await t.pumpAndSettle();

    await t.tap(find.byTooltip('Nuova sessione'));
    await t.pumpAndSettle();
    expect(find.text('★ Claude'), findsOneWidget);
    await t.tap(find.text('gestionale-magazzino'));
    await t.pumpAndSettle();
    await t.pump(_pausa);
    await t.pumpAndSettle();
    expect(find.text('gestionale-magazzino'), findsWidgets);
    expect(find.text('Sessione aperta: gestionale-magazzino'), findsOneWidget);
    // Poco dopo fa una domanda, a cui si risponde dal telefono.
    await t.pump(_pausa * 2);
    await t.pumpAndSettle();
    expect(find.text('gestionale-magazzino ha una domanda'), findsWidgets);
    await t.tap(find.text('Eseguire i test'));
    await t.pumpAndSettle();
    await t.pump(const Duration(seconds: 5));
    await t.pumpAndSettle();
    expect(find.text('gestionale-magazzino ha una domanda'), findsNothing);
  });

  testWidgets('il mockup si approva e le revisioni hanno il rapporto', (t) async {
    await avvia(t);
    await entra(t);
    await t.tap(find.text('Come mostro la ricetta sul telefono?'));
    await t.pumpAndSettle();
    expect(find.text('Schede'), findsOneWidget);
    expect(find.text('Elenco'), findsOneWidget);
    await t.tap(find.text('Elenco'));
    await t.pumpAndSettle();
    await t.tap(find.text('Approva'));
    await t.pumpAndSettle();
    expect(find.text('Mockup da scegliere'), findsNothing);
    expect(find.textContaining('approvata «Elenco»'), findsOneWidget);

    await menu(t, 'Revisioni');
    expect(find.text('negozio-web'), findsWidgets);
    await t.tap(find.textContaining('quantità negative').first);
    await t.pumpAndSettle();
    expect(find.textContaining('abbassa il prezzo'), findsOneWidget);
  });

  testWidgets('il terminale si aggiorna da solo e la prova non apre la rete', (t) async {
    final rete = _ReteVietata();
    final http = _HttpVietato(rete.tentativi);
    final (vecchioIo, vecchioHttp) = (IOOverrides.current, HttpOverrides.current);
    IOOverrides.global = rete;
    HttpOverrides.global = http;
    addTearDown(() {
      IOOverrides.global = vecchioIo;
      HttpOverrides.global = vecchioHttp;
    });

    // La trappola funziona: una connessione vera verrebbe annotata.
    await expectLater(Socket.connect('127.0.0.1', 9), throwsA(isA<SocketException>()));
    expect(rete.tentativi, ['connect 127.0.0.1:9']);
    rete.tentativi.clear();

    await avvia(t, battito: const Duration(seconds: 1));
    await t.tap(find.text('Prova senza Mac'));
    await passi(t, 10);
    await t.tap(find.text('api-prenotazioni'));
    await passi(t, 10);
    String schermo() {
      final w = t.widget<CustomPaint>(find.byWidgetPredicate((w) => w is CustomPaint && w.painter is PittoreTerminale));
      return (w.painter! as PittoreTerminale).schermo.linee.map((l) => l.testo).join('\n');
    }

    final prima = schermo();
    expect(prima, contains('OpenAI Codex'));
    await t.pump(const Duration(seconds: 3));
    await t.pump(const Duration(milliseconds: 100));
    expect(schermo(), isNot(prima), reason: 'la sessione al lavoro va avanti da sola');

    // Si scrive nel terminale: la sessione riceve e risponde.
    await t.pageBack();
    await passi(t, 5);
    await t.tap(find.byKey(const ValueKey('s4')));
    await passi(t, 5);
    await t.enterText(find.byType(TextField), 'rivedi i testi lunghi');
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(milliseconds: 100));
    expect(schermo(), contains('rivedi i testi lunghi'));
    await t.pump(_pausa * 3);
    expect(schermo(), contains('Fatto.'));

    expect(rete.tentativi, isEmpty);
    // Uscire ferma i battiti (nessun timer resta acceso).
    await t.pageBack();
    await passi(t, 5);
    await t.tap(find.byKey(const ValueKey('esci-prova')));
    await passi(t, 5);
    expect(find.text('Abbina il Mac'), findsOneWidget);
  });

  group('il Mac finto da solo', () {
    /// Collega il nucleo finto e raccoglie le notizie; `ultime` dà l'ultima di ogni tipo.
    Future<(NucleoProva, List<NotiziaApp>)> collega() async {
      final n = NucleoProva(battito: null, pausa: const Duration(milliseconds: 5));
      final notizie = <NotiziaApp>[];
      final via = n.collega(const [], 'prova').listen(notizie.add);
      addTearDown(via.cancel);
      await Future<void>.delayed(const Duration(milliseconds: 400));
      return (n, notizie);
    }

    List<SessioneApp> sessioni(List<NotiziaApp> l) => l.whereType<NotiziaApp_Sessioni>().last.sessioni;
    List<Attesa> attese(List<NotiziaApp> l) => l.whereType<NotiziaApp_Attese>().last.attese;

    test('sessioni di Claude, Codex e Goose in stati diversi, e un permesso per npm test', () async {
      final (_, l) = await collega();
      final s = sessioni(l);
      expect(s.map((x) => x.tipo).toSet(), containsAll(['claude', 'codex', 'goose', 'coordinatore']));
      expect(s.map((x) => x.sintesi).toSet(), containsAll(['aspetta_te', 'in_produzione', 'aspetta_prompt']));
      final p = attese(l).whereType<Attesa_Permesso>().single;
      expect((p.strumento, p.dettaglio, p.completo), ('Bash', 'npm test', true));
      expect(l.whereType<NotiziaApp_Mockup>().last.mockup.single.varianti, hasLength(2));
    });

    test('consenti e nega cambiano lo stato della sessione', () async {
      final (n, l) = await collega();
      final p = attese(l).whereType<Attesa_Permesso>().single;
      n.consenti(p);
      await Future<void>.delayed(Duration.zero);
      expect(attese(l), isNot(contains(p)));
      expect(sessioni(l).firstWhere((s) => s.id == p.id).sintesi, 'in_produzione');

      final (n2, l2) = await collega();
      n2.nega(p.richiesta);
      await Future<void>.delayed(Duration.zero);
      expect(attese(l2).whereType<Attesa_Permesso>(), isEmpty);
      expect(sessioni(l2).firstWhere((s) => s.id == p.id).sintesi, 'aspetta_prompt');
    });

    test('aprire un progetto in standby lo riprende senza doppioni', () async {
      final (n, l) = await collega();
      n.apri('/Users/prova/progetti/sito-studio');
      await Future<void>.delayed(const Duration(milliseconds: 50));
      final studio = sessioni(l).where((s) => s.nome == 'sito-studio').toList();
      expect(studio, hasLength(1));
      expect(studio.single.inStandby, isFalse);
    });
  });

  test('il mockup della prova si apre solo all\'indirizzo che il nucleo finto ha dato', () {
    const pagina = 'data:text/html;base64,AAAA';
    expect(stessaOrigine(pagina, pagina), isTrue);
    expect(stessaOrigine('data:text/html;base64,BBBB', pagina), isFalse);
    expect(stessaOrigine('https://esempio.it', pagina), isFalse);
    // Con il server vero (http) un `data:` resta vietato.
    expect(stessaOrigine(pagina, 'http://127.0.0.1:4000/__jc/x'), isFalse);
  });
}

void storicoProva() {
  test('nella prova lo storico del terminale si scorre e torna in fondo', () async {
    final p = NucleoProva(battito: null, pausa: const Duration(hours: 1));
    final notizie = <NotiziaApp>[];
    final flusso = p.collega(const [], '').listen(notizie.add);
    await Future<void>.delayed(const Duration(milliseconds: 500));
    final elenco = notizie.whereType<NotiziaApp_Sessioni>().last.sessioni;
    final id = elenco.firstWhere((s) => s.id != BigInt.one && s.sintesi == 'aspetta_prompt' && !s.inStandby && !s.inPila).id;
    // Abbastanza righe da riempire più di uno schermo.
    for (var i = 0; i < 40; i++) {
      p.scrivi(id, 'compito $i');
      p.tasto(id, TastoApp.invio);
    }
    p.guarda(id);
    Future<SchermoApp> ultimo() async {
      await Future<void>.delayed(Duration.zero);
      return notizie.whereType<NotiziaApp_Schermo>().last.schermo!;
    }

    String testo(LineaApp l) => l.testo;
    final dalVivo = await ultimo();
    expect(dalVivo.cursoreRiga, isNull, reason: 'al lavoro: niente cursore');
    p.scorri(id, 5);
    final su = await ultimo();
    expect(su.linee.length, dalVivo.linee.length);
    expect(su.linee.skip(5).map(testo), dalVivo.linee.take(dalVivo.linee.length - 5).map(testo), reason: 'cinque righe più su');
    // Oltre l'inizio si ferma alla prima riga; in fondo torna lo schermo dal vivo.
    p.scorri(id, 100000);
    expect((await ultimo()).linee.first.testo, isNot(su.linee.first.testo));
    p.scorri(id, -100000);
    expect((await ultimo()).linee.map(testo), dalVivo.linee.map(testo));
    await flusso.cancel();
  });
}
