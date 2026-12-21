import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/custodia.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/notifiche.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/coordinatore.dart';
import 'package:jarvis_ccode/schermate/sessioni.dart';
import 'package:jarvis_ccode/schermate/conversazione.dart';
import 'package:jarvis_ccode/schermate/terminale.dart';

import 'app_test.dart' show inSfondo;
import 'finti.dart';
import 'notifiche_test.dart' show attesaVera, collegato, permesso;

const macUfficio = '{"v":1,"nodo":"fedcba9876543210","relay":null,"ind":[],"invito":"","nome":"Mac ufficio","n0":false}';
final casa = MacSalvato(macProva, Uint8List.fromList(List.filled(32, 1)));
final ufficio = MacSalvato(macUfficio, Uint8List.fromList(List.filled(32, 2)));

class Banco {
  final custodia = CustodiaFinta(macSalvato: macProva)..elenco = [casa, ufficio];
  final notifiche = NotificheFinte();
  final riquadro = RiquadroFinto();
  final nucleo = NucleoFinto();

  NucleoFinto get a => nucleo.clienti[casa.nodo]!;
  NucleoFinto get b => nucleo.clienti[ufficio.nodo]!;

  Future<void> avvia(WidgetTester t) async {
    t.view.physicalSize = const Size(780, 3600);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    nucleo.notificheFinte['ufficio'] = permesso();
    nucleo.chiaviFinte['ufficio'] = ufficio.chiave!;
    await t.pumpWidget(
      JarvisApp(
        nucleo: nucleo,
        custodia: custodia,
        biometria: BiometriaFinta(),
        link: const Stream.empty(),
        fotocamera: false,
        vistaWeb: false,
        notifiche: notifiche,
        riquadro: riquadro,
      ),
    );
    await t.pumpAndSettle();
  }

  void sessioni() {
    for (final (mac, sessione) in [
      (a, sessioneProva(1, 'cucina', contestoPct: 90)),
      (b, sessioneProva(1, 'agenda', sintesi: 'aspetta_te', bloccataMin: 8)),
    ]) {
      mac.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
      mac.notizie.add(NotiziaApp.sessioni(sessioni: [sessione]));
      mac.notizie.add(const NotiziaApp.attese(attese: []));
    }
  }
}

Future<void> tocca(WidgetTester t, Finder f) async {
  await t.ensureVisible(f);
  await t.pumpAndSettle();
  await t.tap(f);
  await t.pumpAndSettle();
}

void main() {
  testWidgets('A+ si somma alla scala di sistema e rimane alla riapertura, A− la riduce', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.sessioni();
    await t.pumpAndSettle();
    await tocca(t, find.text('agenda'));
    double misura() => MediaQuery.textScalerOf(t.element(find.byType(TextField))).scale(16);
    final prima = misura();
    await tocca(t, find.byTooltip('Ingrandisci il testo'));
    final dopo = misura();
    expect(dopo, greaterThan(prima));
    await t.pageBack();
    await t.pumpAndSettle();
    await tocca(t, find.text('agenda'));
    expect(misura(), dopo);
    await tocca(t, find.byTooltip('Riduci il testo'));
    expect(misura(), closeTo(prima, 0.1));
  });

  test('unione per urgenza e per Mac, con ricerca e id uguali', () {
    final a = Collegamento(NucleoFinto(), nodo: casa.nodo);
    final b = Collegamento(NucleoFinto(), nodo: ufficio.nodo);
    a.sessioni = [sessioneProva(1, 'api'), sessioneProva(2, 'altro', sintesi: 'aspetta_te')];
    b.sessioni = [sessioneProva(1, 'api', sintesi: 'aspetta_te'), sessioneProva(2, 'altro')];
    expect(unisciSessioni([a, b], ''), [(a, a.sessioni.last), (b, b.sessioni.first), (a, a.sessioni.first), (b, b.sessioni.last)]);
    expect(unisciSessioni([a, b], 'API'), [(b, b.sessioni.first), (a, a.sessioni.first)]);
  });

  testWidgets('il filtro resta al riavvio e non interrompe nessun collegamento', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.sessioni();
    await t.pumpAndSettle();
    expect(p.a.chiamate, contains('collega($macProva)'));
    expect(p.b.chiamate, contains('collega($macUfficio)'));
    expect(find.text('Collegato'), findsNWidgets(2));
    expect(find.text('◔ contesto al 90%'), findsOneWidget);
    expect(find.text('⏸ ferma da 8 min'), findsOneWidget);
    expect(t.getTopLeft(find.text('agenda')).dy, lessThan(t.getTopLeft(find.text('cucina')).dy));
    await tocca(t, find.text('Solo Mac ufficio'));
    expect(await p.custodia.filtro(), ufficio.nodo);
    expect(find.text('cucina'), findsNothing);
    expect(find.text('agenda'), findsOneWidget);
    expect(p.a.chiamate, isNot(contains('scollega')));
    expect(p.b.chiamate, isNot(contains('scollega')));
    await t.pumpWidget(const SizedBox());
    await p.avvia(t);
    p.sessioni();
    await t.pumpAndSettle();
    expect(find.text('cucina'), findsNothing);
    expect(find.text('agenda'), findsOneWidget);
    await tocca(t, find.byKey(const ValueKey('vista-mosaico')));
    expect(p.a.chiamate, isNot(contains('anteprime')));
    expect(p.b.chiamate, contains('anteprime'));
    await tocca(t, find.text('Tutti'));
    expect(p.custodia.scelto, isNull);
    expect(p.a.chiamate, contains('anteprime'));
    await tocca(t, find.byKey(ValueKey('${ufficio.nodo}:tessera-1')));
    expect(p.b.chiamate, contains('conversazione(1,null,null)'));
    p.b.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'agenda', sintesi: 'aspetta_prompt')]));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'solo in ufficio');
    await t.tap(find.text('Invia'));
    await t.pump(const Duration(milliseconds: 450));
    expect(p.b.chiamate, containsAllInOrder(['scrivi(1,solo in ufficio)', 'tasto(1,invio)']));
    expect(p.a.chiamate.where((x) => x.startsWith('scrivi') || x.startsWith('conversazione') || x.startsWith('tasto')), isEmpty);
  });

  testWidgets('un Mac non raggiungibile non blocca l’altro o la scelta per una nuova sessione', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.a.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: 'spento'));
    collegato(p.b);
    await t.pumpAndSettle();
    expect(find.text('Non raggiungibile'), findsOneWidget);
    expect(find.text('alfa'), findsOneWidget);
    await tocca(t, find.byTooltip('Nuova sessione'));
    await tocca(t, find.descendant(of: find.byType(SimpleDialog), matching: find.text('Mac ufficio')));
    p.b.notizie.add(const NotiziaApp.profili(profili: ProfiliApp(profili: [], predefinito: '', modelli: [])));
    await t.enterText(find.widgetWithText(TextField, 'Cartella sul Mac'), '/progetto');
    await tocca(t, find.text('Apri'));
    expect(p.b.chiamate, containsAllInOrder(['profili', 'cerca()', 'apri(/progetto)']));
    expect(p.a.chiamate, isNot(contains('cerca()')));
    await tocca(t, find.byType(PopupMenuButton<String>));
    expect(find.textContaining('Passa a'), findsNothing);
  });

  testWidgets('se il coordinatore sparisce sotto il dito non si apre quello del Mac successivo', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.sessioni();
    p.a.notizie.add(const NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: 'claude', voce: false)));
    p.b.notizie.add(const NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: 'codex', voce: false)));
    await t.pumpAndSettle();
    final dito = await t.startGesture(t.getCenter(find.text('Coordinatore · Claude')));
    await t.pump(const Duration(milliseconds: 150));
    p.a.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: 'spento'));
    await t.pumpAndSettle();
    expect(find.text('Coordinatore · Claude'), findsNothing);
    await dito.up();
    await t.pumpAndSettle();
    expect(find.byType(SchermataCoordinatore), findsNothing);
    await tocca(t, find.text('Coordinatore · Codex'));
    expect(t.widget<SchermataCoordinatore>(find.byType(SchermataCoordinatore)).collegamento.nodo, ufficio.nodo);
  });

  testWidgets('le risposte e il riquadro distinguono permessi identici, anche con un filtro', (t) async {
    final p = Banco();
    await p.avvia(t);
    collegato(p.a, attese: [attesaVera]);
    collegato(p.b, attese: [attesaVera]);
    await t.pumpAndSettle();
    expect(p.riquadro.numeri.last, 2);
    final seconda = find.byKey(ValueKey('${ufficio.nodo}:r7'));
    await tocca(t, find.descendant(of: seconda, matching: find.text('Consenti')));
    expect(p.b.chiamate, contains('consenti(7)'));
    expect(p.a.chiamate, isNot(contains('consenti(7)')));
    await tocca(t, find.text('Solo Mac di casa'));
    expect(p.riquadro.numeri.last, 2);
    p.b.notizie.add(const NotiziaApp.attese(attese: []));
    await t.pumpAndSettle();
    expect(p.riquadro.numeri.last, 1);
    await tocca(t, find.text('Nega'));
    expect(p.a.chiamate, contains('nega(7)'));
    expect(p.b.chiamate, isNot(contains('nega(7)')));
  });

  testWidgets('una notifica iniziale attende la sessione del Mac che l’ha cifrata', (t) async {
    final p = Banco();
    p.custodia.scelto = casa.nodo;
    p.notifiche.primo = const RispostaNotifica(azione: 'apri', blob: 'ufficio');
    await p.avvia(t);
    collegato(p.a);
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsNothing);
    collegato(p.b);
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsOneWidget);
    expect(find.text('Mac ufficio'), findsOneWidget);
    expect(p.b.chiamate, contains('conversazione(1,null,null)'));
    expect(p.a.chiamate, isNot(contains('conversazione(1,null,null)')));
    expect(p.custodia.scelto, casa.nodo);
  });

  testWidgets('nella conversazione da notifica si vedono gli avvisi del Mac escluso dal filtro e la bozza resta fuori linea', (t) async {
    final p = Banco();
    p.custodia.scelto = casa.nodo;
    await p.avvia(t);
    p.sessioni();
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'ufficio'));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'da non perdere');
    p.b.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: 'rete assente'));
    await t.pumpAndSettle();
    await tocca(t, find.text('Invia'));
    expect(find.text('da non perdere'), findsOneWidget);
    expect(find.textContaining('Non collegato'), findsOneWidget);
    expect(p.b.chiamate.where((x) => x.startsWith('scrivi') || x.startsWith('tasto')), isEmpty);
    await t.pump(const Duration(seconds: 5));
    await t.pumpAndSettle();
    p.b.notizie.add(const NotiziaApp.avviso(testo: 'Errore dal ponte'));
    await t.pumpAndSettle();
    expect(find.text('Mac ufficio · Errore dal ponte'), findsOneWidget);
    await t.pump(const Duration(seconds: 5));
    p.sessioni();
    await t.pumpAndSettle();
    p.b.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'agenda', sintesi: 'aspetta_prompt')]));
    await t.pumpAndSettle();
    await tocca(t, find.text('Invia'));
    await t.pump(const Duration(milliseconds: 450));
    expect(p.b.chiamate, containsAllInOrder(['scrivi(1,da non perdere)', 'tasto(1,invio)']));
    expect(find.text('da non perdere'), findsNothing);
    await t.pageBack();
    await t.pumpAndSettle();
    p.b.notizie.add(const NotiziaApp.avviso(testo: 'Altro errore'));
    await t.pumpAndSettle();
    expect(find.textContaining('Altro errore'), findsNothing);
    expect(find.text('cucina'), findsOneWidget);
    expect(find.text('agenda'), findsNothing);
  });

  testWidgets('la bozza della conversazione aperta da notifica sopravvive allo sfondo fino alla chiusura confermata', (t) async {
    final p = Banco();
    p.notifiche.primo = const RispostaNotifica(azione: 'apri', blob: 'ufficio');
    await p.avvia(t);
    p.sessioni();
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'bozza prima della pausa');
    final stato = t.state(find.byType(SchermataConversazione));
    await inSfondo(t, (_) {}, const Duration(seconds: 2));
    expect(find.text('bozza prima della pausa'), findsOneWidget);
    expect(p.b.chiamate, contains('scollega'));
    // La chiusura del flusso precedente si completa fuori dall'orologio finto.
    await t.runAsync(() => Future<void>.delayed(Duration.zero));
    await t.pumpAndSettle();
    expect(p.b.notizie.hasListener, isTrue);
    p.sessioni();
    await t.pumpAndSettle();
    expect(t.state(find.byType(SchermataConversazione)), same(stato));
    expect(find.text('bozza prima della pausa'), findsOneWidget);
    expect(p.b.chiamate.where((x) => x == 'conversazione(1,null,null)'), hasLength(2));
    p.b.notizie.add(const NotiziaApp.sessioni(sessioni: []));
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsNothing);
    expect(find.text('cucina'), findsOneWidget);
  });

  testWidgets('una push propone di riprendere la sessione in standby solo sul mittente e attende il processo', (t) async {
    final p = Banco();
    p.custodia.scelto = casa.nodo;
    await p.avvia(t);
    collegato(p.a);
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'ufficio'));
    await t.pumpAndSettle();
    // Anche se arriva un elenco di sessioni attive nello stesso frame, conta l'ultimo.
    collegato(p.b);
    p.b.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'agenda', standby: true)]));
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsNothing);
    expect(find.text('Mac ufficio'), findsOneWidget);
    expect(p.b.chiamate, isNot(contains('riprendi(1)')));
    await tocca(t, find.text('Riprendi'));
    expect(p.b.chiamate, contains('riprendi(1)'));
    expect(p.a.chiamate, isNot(contains('riprendi(1)')));
    // Il custode manda FuoriStandby prima di Aperta.
    p.b.notizie.add(const NotiziaApp.sessioni(sessioni: []));
    await t.pumpAndSettle();
    expect(find.text('Sessione già chiusa'), findsNothing);
    expect(find.byType(SchermataConversazione), findsNothing);
    expect(p.b.chiamate, isNot(contains('conversazione(1,null,null)')));
    p.b.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'agenda')]));
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsOneWidget);
    expect(p.b.chiamate, containsAllInOrder(['riprendi(1)', 'conversazione(1,null,null)']));
    expect(p.a.chiamate, isNot(contains('conversazione(1,null,null)')));
  });

  testWidgets('dimenticare il Mac filtrato da una notifica ripristina la scelta salvata fra tre Mac', (t) async {
    final p = Banco();
    p.custodia.elenco.add(MacSalvato(macProva.replaceFirst(casa.nodo, 'aaaabbbbccccdddd').replaceFirst('di casa', 'studio'), null));
    p.custodia.scelto = casa.nodo;
    await p.avvia(t);
    p.sessioni();
    p.nucleo.notificheFinte['ufficio'] = NotificaApp(
      tipo: 'prova',
      titolo: 'Prova',
      testo: '',
      sessione: BigInt.zero,
      nome: '',
      numero: BigInt.zero,
      strumento: '',
      dettaglio: '',
      consentibile: false,
    );
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'ufficio'));
    await t.pumpAndSettle();
    expect(find.text('agenda'), findsOneWidget);
    expect(find.text('cucina'), findsNothing);
    expect(p.custodia.scelto, casa.nodo);
    await tocca(t, find.byType(PopupMenuButton<String>));
    await tocca(t, find.text('Dimentica il Mac'));
    await tocca(t, find.text('Dimentica'));
    expect(p.custodia.elenco, hasLength(2));
    expect(p.custodia.scelto, casa.nodo);
    expect(t.widget<ChoiceChip>(find.widgetWithText(ChoiceChip, 'Solo Mac di casa')).selected, isTrue);
    expect(find.text('cucina'), findsOneWidget);
  });

  testWidgets('notifica con numero uguale su due Mac, consenti e nega vanno all’ufficio', (t) async {
    final p = Banco();
    await p.avvia(t);
    collegato(p.a, attese: [attesaVera]);
    collegato(p.b, attese: [attesaVera]);
    await t.pumpAndSettle();
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'ufficio'));
    await t.pumpAndSettle();
    await tocca(t, find.text('Consenti'));
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'nega', blob: 'ufficio'));
    await t.pumpAndSettle();
    expect(p.b.chiamate, containsAllInOrder(['consenti(7)', 'nega(7)']));
    expect(p.a.chiamate, isNot(contains('nega(7)')));
    expect(p.a.chiamate, isNot(contains('consenti(7)')));
  });

  testWidgets('migrazione, token tardivo, dimentica un solo Mac e rimuove la sua chiave', (t) async {
    final p = Banco();
    p.notifiche.k = casa.chiave;
    p.custodia.elenco = [ufficio];
    p.notifiche.tokenSospeso = Completer<void>();
    await p.avvia(t);
    expect(p.custodia.elenco.last.chiave, casa.chiave);
    expect(p.notifiche.k, [...ufficio.chiave!, ...casa.chiave!]);
    expect(p.a.chiaviRegistrate, isEmpty);
    await tocca(t, find.text('Solo Mac ufficio'));
    p.notifiche.tokenSospeso!.complete();
    await t.pumpAndSettle();
    expect(p.a.chiaviRegistrate, [1]);
    expect(p.b.chiaviRegistrate, [2]);
    collegato(p.a, attese: [attesaVera]);
    collegato(p.b, attese: [attesaVera]);
    await t.pumpAndSettle();
    await tocca(t, find.byType(PopupMenuButton<String>));
    await tocca(t, find.text('Dimentica il Mac'));
    await tocca(t, find.text('Dimentica'));
    expect(p.notifiche.k, casa.chiave);
    expect(p.custodia.elenco.single.nodo, casa.nodo);
    expect(p.custodia.scelto, isNull);
    expect(p.riquadro.numeri.last, 1);
    expect(p.a.chiamate, isNot(contains('scollega')));
    expect(p.b.chiamate, contains('scollega'));
    expect(find.text('Tutti'), findsNothing);
    expect(find.text('Mac di casa'), findsNothing);
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'ufficio'));
    await t.pumpAndSettle();
    expect(find.textContaining('illeggibile'), findsOneWidget);
  });

  testWidgets('due cambi di relay simultanei restano ognuno nel suo abbinamento', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.a.notizie.add(NotiziaApp.relay(mac: macProva.replaceFirst('null', '"https://casa"')));
    p.b.notizie.add(NotiziaApp.relay(mac: macUfficio.replaceFirst('null', '"https://ufficio"')));
    p.b.notizie.add(NotiziaApp.relay(mac: macProva.replaceFirst('null', '"https://sbagliato"')));
    await t.pumpAndSettle();
    expect(p.custodia.elenco.first.mac, contains('https://casa'));
    expect(p.custodia.elenco.last.mac, contains('https://ufficio'));
    expect(p.custodia.elenco.first.chiave, casa.chiave);
    expect(p.custodia.elenco.last.chiave, ufficio.chiave);
  });

  testWidgets('Nega da sfondo aspetta il ritorno e non usa il permesso precedente', (t) async {
    final p = Banco();
    await p.avvia(t);
    collegato(p.a, attese: [attesaVera]);
    collegato(p.b, attese: [attesaVera]);
    await t.pumpAndSettle();
    for (final s in [AppLifecycleState.inactive, AppLifecycleState.hidden, AppLifecycleState.paused]) {
      t.binding.handleAppLifecycleStateChanged(s);
    }
    await t.pump();
    expect(p.a.chiamate, contains('scollega'));
    expect(p.b.chiamate, contains('scollega'));
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'nega', blob: 'ufficio'));
    await t.pump();
    for (final s in [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]) {
      t.binding.handleAppLifecycleStateChanged(s);
    }
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    collegato(p.a, attese: [attesaVera]);
    collegato(p.b);
    await t.pumpAndSettle();
    expect(p.a.chiamate, isNot(contains('nega(7)')));
    expect(p.b.chiamate, isNot(contains('nega(7)')));
    p.b.notizie.add(NotiziaApp.attese(attese: [attesaVera]));
    await t.pumpAndSettle();
    expect(p.b.chiamate, contains('nega(7)'));
    for (final n in [p.a, p.b]) {
      expect(n.chiamate.where((x) => x.startsWith('collega(')), hasLength(2));
    }
  });

  testWidgets('la chiusura del vecchio terminale non spegne quello aperto dalla notifica', (t) async {
    final p = Banco();
    await p.avvia(t);
    p.sessioni();
    await t.pumpAndSettle();
    await tocca(t, find.text('agenda'));
    await tocca(t, find.byTooltip('Altre opzioni'));
    await tocca(t, find.text('Terminale'));
    expect(find.byType(SchermataTerminale), findsOneWidget);
    p.notifiche.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'ufficio'));
    await t.pumpAndSettle();
    expect(find.byType(SchermataConversazione), findsOneWidget);
    await tocca(t, find.byTooltip('Altre opzioni'));
    await tocca(t, find.text('Terminale'));
    expect(p.b.chiamate.last, 'guarda(1)');
    await t.pageBack();
    await t.pumpAndSettle();
    expect(p.b.chiamate, containsAllInOrder(['guarda(1)', 'smetti', 'guarda(1)', 'smetti']));
  });

  testWidgets('il mockup 4 del secondo Mac si apre e si approva solo lì', (t) async {
    final p = Banco();
    await p.avvia(t);
    t.view.physicalSize = const Size(640, 2800);
    p.sessioni();
    for (final (n, nome) in [(p.a, 'cucina'), (p.b, 'agenda')]) {
      n.notizie.add(NotiziaApp.mockup(mockup: [
        MockupApp(mockup: BigInt.from(4), id: BigInt.one, sessione: nome, domanda: 'Quale stile per $nome?', varianti: const ['A', 'B']),
      ]));
    }
    await t.pumpAndSettle();
    expect(p.riquadro.numeri.last, 2);
    await tocca(t, find.text('Quale stile per agenda?'));
    await tocca(t, find.byKey(const ValueKey('variante-1')));
    await tocca(t, find.text('Approva'));
    expect(p.b.chiamate, containsAllInOrder(['apriMockup(4,0)', 'apriMockup(4,1)', 'mockup(4,approvato,B,)', 'chiudiMockup']));
    expect(p.a.chiamate.where((x) => x.toLowerCase().contains('mockup')), isEmpty);
  });

  testWidgets('aggiungendo un Mac il primo resta attivo e riceve solo la sua chiave', (t) async {
    final p = Banco();
    p.custodia.elenco = [casa];
    await p.avvia(t);
    collegato(p.a);
    await t.pumpAndSettle();
    expect(find.text('Tutti'), findsNothing);
    await tocca(t, find.byType(PopupMenuButton<String>));
    await tocca(t, find.text('Abbina un altro Mac'));
    await t.enterText(find.widgetWithText(TextField, 'Indirizzo di abbinamento'), urlProva);
    await t.pumpAndSettle();
    await tocca(t, find.text('Abbina'));
    await tocca(t, find.widgetWithText(TextButton, 'Abbina'));
    p.nucleo.passi.add(const PassoAbbinamento.fatto(mac: macUfficio));
    await t.pumpAndSettle();
    expect(find.text('Tutti'), findsOneWidget);
    expect(find.text('alfa'), findsOneWidget);
    expect(p.a.chiamate.where((x) => x.startsWith('collega(')), hasLength(1));
    expect(p.a.chiamate, isNot(contains('scollega')));
    expect(p.a.chiaviRegistrate, everyElement(1));
    expect(p.b.chiaviRegistrate, [7]);
    expect(p.b.chiamate, contains('collega($macUfficio)'));
  });
}
