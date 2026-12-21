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

/// Legge le notizie in ordine, anche quando il runner dei test è sotto carico.
extension on StreamIterator<NotiziaApp> {
  Future<T> prossima<T extends NotiziaApp>() async {
    while (await moveNext()) {
      final n = current;
      if (n is T) return n;
    }
    fail('Collegamento chiuso prima di ricevere $T');
  }
}

(NucleoProva, StreamIterator<NotiziaApp>) collegaProva() {
  final n = NucleoProva(battito: null, pausa: const Duration(hours: 1));
  final notizie = StreamIterator(n.collega(const [], 'prova'));
  addTearDown(notizie.cancel);
  return (n, notizie);
}

/// L'app sbloccata; con `custodia` vuota parte dalla schermata di abbinamento.
Future<(BiometriaFinta, CustodiaFinta, NucleoFinto)> avvia(WidgetTester t, {CustodiaFinta? custodia, Duration? battito}) async {
  // Un telefono alto: l'elenco intero sta sullo schermo (ListView costruisce solo ciò che si vede).
  t.view.physicalSize = const Size(2400, 9600);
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
    secondoNucleoProva: () => NucleoProva.secondo(battito: battito, pausa: _pausa),
  ));
  await t.pumpAndSettle();
  return (bio, cus, nuc);
}

/// I Mac finti rispondono dopo un attimo, come quelli veri.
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

/// Lo stato mostrato sulla scheda della sessione `id` del Mac indicato.
Finder statoDi(int id, String stato, {String nodo = 'mini'}) =>
    find.descendant(of: find.byKey(ValueKey('$nodo:s$id')), matching: find.text(stato));

Future<void> scegliMac(WidgetTester t, String nome) async {
  expect(find.text('Su quale Mac?'), findsOneWidget);
  await t.tap(find.descendant(of: find.byType(SimpleDialog), matching: find.text(nome)));
  await t.pumpAndSettle();
}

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
    expect(find.text('Due Mac finti con sessioni di esempio. Niente si collega davvero.'), findsOneWidget);
    await entra(t);

    expect(find.text('Prova · Due Mac finti'), findsOneWidget);
    for (final nome in ['negozio-web', 'api-prenotazioni', 'app-ricette', 'sito-studio', 'diario-viaggi']) {
      expect(find.text(nome), findsWidgets, reason: nome);
    }
    expect(find.text('Aspettano te'), findsOneWidget);
    expect(find.text('negozio-web chiede il permesso: Bash'), findsOneWidget);
    expect(find.text('Mockup da scegliere'), findsOneWidget);
    expect(find.text('Tutti'), findsOneWidget);
    expect(find.text('Solo Mac mini'), findsOneWidget);
    expect(find.text('Solo MacBook'), findsOneWidget);
    expect(find.text('diario-viaggi ha una domanda'), findsOneWidget);
    expect(find.textContaining('Memoria:'), findsNWidgets(2));
    expect(find.text('Collegato'), findsNWidgets(2));
    expect(statoDi(2, 'Aspetta te'), findsOneWidget);
    expect(statoDi(2, 'Aspetta te', nodo: 'book'), findsOneWidget);
    expect(statoDi(3, 'Al lavoro'), findsOneWidget);
    expect(statoDi(4, 'Pronta'), findsOneWidget);
    final prima = t.getTopLeft(find.byKey(const ValueKey('mini:s2'))).dy;
    final seconda = t.getTopLeft(find.byKey(const ValueKey('book:s2'))).dy;
    expect(prima, lessThan(seconda));
    expect(seconda, lessThan(t.getTopLeft(find.byKey(const ValueKey('mini:s3'))).dy));

    await menu(t, 'Esci dalla prova');
    expect(find.text('Abbina il Mac'), findsOneWidget);
    expect(find.text('Prova · Due Mac finti'), findsNothing);
    // Nessun Mac salvato, nessun abbinamento, il nucleo vero mai chiamato.
    expect(cus.macSalvato, isNull);
    expect(cus.elenco, isEmpty);
    expect(nuc.chiamate, isEmpty);
  });

  testWidgets('il filtro della prova è temporaneo e due richieste con gli stessi numeri restano indipendenti', (t) async {
    final (_, custodia, _) = await avvia(t);
    await entra(t);
    await t.tap(find.text('Per città'));
    await t.pumpAndSettle();
    expect(statoDi(2, 'Al lavoro', nodo: 'book'), findsOneWidget);
    expect(statoDi(2, 'Aspetta te'), findsOneWidget);
    expect(find.text('Consenti'), findsOneWidget);
    await t.tap(find.text('Solo MacBook'));
    await t.pumpAndSettle();
    expect(find.text('Consenti'), findsNothing);
    expect(find.textContaining('Memoria:'), findsOneWidget);
    expect(find.text('Collegato'), findsOneWidget);
    expect(find.text('diario-viaggi'), findsOneWidget);
    expect(find.text('negozio-web'), findsNothing);
    expect(await custodia.filtro(), isNull);
    await t.tap(find.text('Solo Mac mini'));
    await t.pumpAndSettle();
    expect(find.text('diario-viaggi'), findsNothing);
    expect(find.text('Consenti'), findsOneWidget);
    await t.tap(find.text('Tutti'));
    await t.pump(_pausa * 2);
    await t.pumpAndSettle();
    expect(statoDi(2, 'Pronta', nodo: 'book'), findsOneWidget);
    expect(statoDi(2, 'Aspetta te'), findsOneWidget);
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
    expect(find.byKey(const ValueKey('mini:s4')), findsOneWidget);
    expect(find.byKey(const ValueKey('mini:s2')), findsNothing);
    expect(find.byKey(const ValueKey('book:s2')), findsNothing);
    await t.tap(find.byKey(const ValueKey('cerca-vuota')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('vista-mosaico')));
    await passi(t, 5);
    await t.pumpAndSettle();
    for (final (nodo, id) in [('mini', 1), ('mini', 2), ('mini', 3), ('mini', 4), ('book', 1), ('book', 2)]) {
      final tessera = find.byKey(ValueKey('$nodo:tessera-$id'));
      expect(tessera, findsOneWidget);
      expect(find.descendant(of: tessera, matching: find.byKey(ValueKey('anteprima-$id'))), findsOneWidget);
    }
    expect(find.byKey(const ValueKey('mini:tessera-5')), findsNothing, reason: 'lo standby resta nella sua sezione');
    expect(find.text('◔ 88%'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('mini:tessera-3')));
    await t.pumpAndSettle();
    expect(find.textContaining('api-prenotazioni'), findsWidgets);
  });

  test('le anteprime della prova sono le ultime righe di ogni sessione viva', () async {
    final (p, notizie) = collegaProva();
    await notizie.prossima<NotiziaApp_Sessioni>();
    p.anteprime();
    final a = (await notizie.prossima<NotiziaApp_Anteprime>()).anteprime;
    expect(a.map((x) => x.id.toInt()), [1, 2, 3, 4]);
    expect(a.every((x) => x.linee.length <= 12 && x.linee.isNotEmpty), isTrue);
    expect(a.every((x) => x.linee.last.testo.trim().isNotEmpty), isTrue, reason: 'niente righe vuote in fondo');
    expect(a.firstWhere((x) => x.id == BigInt.two).linee.map((l) => l.testo).join('\n'), contains('Vuoi procedere?'));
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
    expect(find.text('Prova · Due Mac finti'), findsOneWidget);
    expect(nuc.chiamate.last, 'scollega', reason: 'il Mac vero si scollega durante la prova');
    final prima = nuc.chiamate.length;

    // Nella prova il menu non ha le voci del Mac vero.
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    expect(find.text('Dimentica il Mac'), findsNothing);
    expect(find.text('Abbina un altro Mac'), findsNothing);
    await t.tap(find.text('Esci dalla prova'));
    await t.pumpAndSettle();

    expect(find.text('Prova · Due Mac finti'), findsNothing);
    // La cancellazione del flusso di prova completa il Future nella zona reale.
    await t.runAsync(() => Future<void>.delayed(Duration.zero));
    await t.pumpAndSettle();
    expect(nuc.chiamate.skip(prima).firstOrNull, 'collega($macProva)', reason: 'uscendo si ricollega il Mac vero');
    expect(cus.macSalvato, macProva);
    expect(cus.elenco.map((m) => m.mac), elenco.map((m) => m.mac));
  });

  testWidgets('il coordinatore risponde e la sessione nuova compare nell\'elenco', (t) async {
    await avvia(t);
    await entra(t);

    await t.tap(find.byTooltip('Coordinatore'));
    await t.pumpAndSettle();
    await scegliMac(t, 'Mac mini');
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
    await scegliMac(t, 'Mac mini');
    expect(find.text('★ Claude'), findsOneWidget);
    await t.tap(find.text('gestionale-magazzino'));
    await t.pumpAndSettle();
    await t.pump(_pausa);
    await t.pumpAndSettle();
    expect(find.text('gestionale-magazzino'), findsWidgets);
    expect(find.textContaining('Sessione aperta: gestionale-magazzino'), findsOneWidget);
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
    await scegliMac(t, 'Mac mini');
    expect(find.text('negozio-web'), findsWidgets);
    await t.tap(find.textContaining('quantità negative').first);
    await t.pumpAndSettle();
    expect(find.textContaining('abbassa il prezzo'), findsOneWidget);
  });

  testWidgets('con Solo MacBook i progetti e il rapporto arrivano dal portatile', (t) async {
    await avvia(t);
    await entra(t);
    await t.tap(find.text('Solo MacBook'));
    await t.pumpAndSettle();
    await t.tap(find.byTooltip('Nuova sessione'));
    await t.pumpAndSettle();
    expect(find.text('Su quale Mac?'), findsNothing);
    expect(find.text('atlante-sentieri'), findsOneWidget);
    expect(find.text('negozio-web'), findsNothing);

    // Il progetto già aperto porta alla sessione 2 di MacBook, non alla 2 del Mac mini.
    await t.tap(find.text('diario-viaggi'));
    await t.pumpAndSettle();
    expect(find.text('Crea gli album del viaggio in Sicilia'), findsOneWidget);
    await t.pageBack();
    await t.pumpAndSettle();

    // Entrambi i Mac hanno una revisione numero 3.
    await menu(t, 'Revisioni');
    await t.tap(find.textContaining('nessun duplicato'));
    await t.pumpAndSettle();
    expect(find.textContaining('data e posizione originali'), findsOneWidget);
    expect(find.textContaining('abbassa il prezzo'), findsNothing);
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
    Future<void> apriTerminale() async {
      await t.tap(find.byTooltip('Altre opzioni'));
      await passi(t, 5);
      await t.tap(find.text('Terminale'));
      await passi(t, 7);
    }

    Future<void> tornaAlleSessioni() async {
      await t.pageBack();
      await passi(t, 5);
      await t.pageBack();
      await passi(t, 5);
    }

    await t.tap(find.text('api-prenotazioni'));
    await passi(t, 10);
    expect(find.text('sposta le query su sqlx con i controlli a compilazione'), findsOneWidget);
    await apriTerminale();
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
    await tornaAlleSessioni();
    await t.tap(find.byKey(const ValueKey('mini:s4')));
    await passi(t, 5);
    await apriTerminale();
    await t.enterText(find.byType(TextField), 'rivedi i testi lunghi');
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(milliseconds: 100));
    expect(schermo(), contains('rivedi i testi lunghi'));
    await t.pump(_pausa * 3);
    expect(schermo(), contains('Fatto.'));

    expect(rete.tentativi, isEmpty);
    // Uscire ferma i battiti (nessun timer resta acceso).
    await tornaAlleSessioni();
    await t.tap(find.byKey(const ValueKey('esci-prova')));
    await passi(t, 5);
    expect(find.text('Abbina il Mac'), findsOneWidget);
  });

  group('il Mac finto da solo', () {
    test('sessioni di Claude, Codex e Goose in stati diversi, e un permesso per npm test', () async {
      final (_, notizie) = collegaProva();
      final s = (await notizie.prossima<NotiziaApp_Sessioni>()).sessioni;
      expect(s.map((x) => x.tipo).toSet(), containsAll(['claude', 'codex', 'goose', 'coordinatore']));
      expect(s.map((x) => x.sintesi).toSet(), containsAll(['aspetta_te', 'in_produzione', 'aspetta_prompt']));
      final p = (await notizie.prossima<NotiziaApp_Attese>()).attese.whereType<Attesa_Permesso>().single;
      expect((p.strumento, p.dettaglio, p.completo), ('Bash', 'npm test', true));
      expect((await notizie.prossima<NotiziaApp_Mockup>()).mockup.single.varianti, hasLength(2));
    });

    test('consenti e nega cambiano lo stato della sessione', () async {
      for (final consenti in [true, false]) {
        final (n, notizie) = collegaProva();
        final p = (await notizie.prossima<NotiziaApp_Attese>()).attese.whereType<Attesa_Permesso>().single;
        if (consenti) {
          n.consenti(p);
        } else {
          n.nega(p.richiesta);
        }
        expect((await notizie.prossima<NotiziaApp_Attese>()).attese.whereType<Attesa_Permesso>(), isEmpty);
        final sessioni = (await notizie.prossima<NotiziaApp_Sessioni>()).sessioni;
        expect(sessioni.firstWhere((s) => s.id == p.id).sintesi, consenti ? 'in_produzione' : 'aspetta_prompt');
      }
    });

    test('aprire un progetto in standby lo riprende senza doppioni', () async {
      final (n, notizie) = collegaProva();
      await notizie.prossima<NotiziaApp_Sessioni>();
      n.apri('/Users/prova/progetti/sito-studio');
      final sessioni = (await notizie.prossima<NotiziaApp_Sessioni>()).sessioni;
      final studio = sessioni.where((s) => s.nome == 'sito-studio').toList();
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
    final (p, notizie) = collegaProva();
    final elenco = (await notizie.prossima<NotiziaApp_Sessioni>()).sessioni;
    final id = elenco.firstWhere((s) => s.id != BigInt.one && s.sintesi == 'aspetta_prompt' && !s.inStandby && !s.inPila).id;
    // Abbastanza righe da riempire più di uno schermo.
    for (var i = 0; i < 40; i++) {
      p.scrivi(id, 'compito $i');
      p.tasto(id, TastoApp.invio);
    }
    p.guarda(id);
    Future<SchermoApp> ultimo() async => (await notizie.prossima<NotiziaApp_Schermo>()).schermo!;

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
  });
}
