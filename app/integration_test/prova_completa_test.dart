// La prova completa sul simulatore o sull'emulatore, con il nucleo vero, il portachiavi vero e
// la biometria vera. La guida `strumenti/prova-completa.sh`: legge le righe «PROVA:…» stampate
// qui per fare le foto e per sbloccare (Face ID o PIN) al momento giusto.

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/sblocco.dart';
import 'package:jarvis_ccode/schermate/attese.dart';
import 'package:jarvis_ccode/schermate/messaggio.dart';
import 'package:jarvis_ccode/schermate/nuova.dart';
import 'package:jarvis_ccode/terminale_pittore.dart';
import 'package:jarvis_ccode/tema.dart';

import 'archivio_prova.dart';

const url = String.fromEnvironment('URL');
const cartella = String.fromEnvironment('CARTELLA');

Future<void> aspetta(WidgetTester t, Finder f, {int secondi = 60, String? cosa}) async {
  final fine = DateTime.now().add(Duration(seconds: secondi));
  while (DateTime.now().isBefore(fine)) {
    await t.pump(const Duration(milliseconds: 250));
    if (f.evaluate().isNotEmpty) return;
  }
  fail('non arriva: ${cosa ?? f}');
}

Future<void> pausa(WidgetTester t, int ms) async {
  final fine = DateTime.now().add(Duration(milliseconds: ms));
  while (DateTime.now().isBefore(fine)) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

Future<void> foto(WidgetTester t, String nome) async {
  await pausa(t, 800);
  // ignore: avoid_print
  print('PROVA:foto:$nome');
  await pausa(t, 2500);
}

Future<void> provaConversazione(WidgetTester t) async {
  final domanda = find.text('Come verifico la home?');
  final bolla = find.ancestor(of: domanda, matching: find.byType(MessaggioConversazione));
  final elenco = find.textContaining('• Titolo della pagina\n• Menu su telefono');
  final risposta = find.ancestor(of: elenco, matching: find.byType(MessaggioConversazione));
  final lettura = find.text('Lettura: package.json');
  final esito = find.textContaining('"test": "vitest run"');
  final consenti = find.descendant(of: find.byType(SchedaAttesa), matching: find.text('Consenti'));

  await aspetta(t, lettura, cosa: 'la trascrizione di Claude');
  await aspetta(t, consenti, cosa: 'il permesso nella conversazione');
  await t.pumpAndSettle();
  // La cronologia costruisce anche messaggi fuori schermo. Controlliamo quelli visibili.
  expect(find.descendant(of: bolla, matching: find.text('Tu')).hitTestable(), findsOneWidget);
  expect(domanda.hitTestable(), findsOneWidget);
  expect(find.descendant(of: risposta, matching: find.text('Agente')).hitTestable(), findsOneWidget);
  expect(elenco.hitTestable(), findsOneWidget);
  expect(find.descendant(of: risposta, matching: find.text('npm test')).hitTestable(), findsOneWidget);
  expect(lettura.hitTestable(), findsOneWidget);
  expect(esito, findsNothing);
  expect(find.text('Bash: npm test').hitTestable(), findsOneWidget);
  expect(find.widgetWithText(DettaglioPermesso, 'npm test').hitTestable(), findsOneWidget);
  expect(consenti.hitTestable(), findsOneWidget);
  await foto(t, '06-conversazione');

  await t.tap(lettura);
  await t.pumpAndSettle();
  expect(find.text('jarvis-demo/package.json').hitTestable(), findsOneWidget);
  expect(find.text('Esito: riuscito').hitTestable(), findsOneWidget);
  expect(esito.hitTestable(), findsOneWidget);
  await foto(t, '06b-strumento-aperto');
  await t.tap(lettura);
  await t.pumpAndSettle();
  expect(esito, findsNothing);

  // Solo per questa foto, senza cambiare le preferenze del telefono.
  t.platformDispatcher.textScaleFactorTestValue = 2.0;
  try {
    await t.pumpAndSettle();
    final cronologia = find.byWidgetPredicate((w) => w is Scrollable && w.axisDirection == AxisDirection.up);
    await t.scrollUntilVisible(bolla, 200, scrollable: cronologia);
    // La cronologia parte dal fondo. Portiamo la domanda in alto, sopra la risposta.
    await Scrollable.ensureVisible(t.element(bolla), alignment: 1);
    await t.pumpAndSettle();
    expect(MediaQuery.textScalerOf(t.element(domanda)).scale(16), 32);
    expect(domanda.hitTestable(), findsOneWidget);
    expect(elenco.hitTestable(), findsOneWidget);
    await foto(t, '06c-caratteri-grandi');
  } finally {
    t.platformDispatcher.clearTextScaleFactorTestValue();
    await t.pumpAndSettle();
  }
}

void sblocca() {
  // ignore: avoid_print
  print('PROVA:sblocca');
}

final schermo = find.descendant(
  of: find.byKey(const ValueKey('schermo')),
  matching: find.byWidgetPredicate((w) => w is CustomPaint && w.painter is PittoreTerminale),
);

List<String> righeDelTerminale(WidgetTester t) {
  if (schermo.evaluate().isEmpty) return const [];
  return (t.widget<CustomPaint>(schermo).painter! as PittoreTerminale).schermo.linee.map((l) => l.testo).toList();
}

void segnale(String s) {
  // ignore: avoid_print
  print('PROVA:$s');
}

/// Il tocco su un pulsante della notifica, come lo riporta la parte nativa.
void toccaNotifica(String azione, String blob) {
  ServicesBinding.instance.channelBuffers.push(
    'jarvis/notifiche',
    const StandardMethodCodec().encodeMethodCall(MethodCall('risposta', {'azione': azione, 'blob': blob})),
    (_) {},
  );
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  // Senza semantica: altrimenti a fine prova resta attivo un SemanticsHandle e la prova fallisce
  // dopo «PROVA:fine».
  testWidgets(semanticsEnabled: false, 'prova completa', (t) async {
    expect(url, startsWith('jarvisccode://abbina'), reason: 'passa --dart-define=URL=…');
    await caricaNucleo();
    final custodia = await custodiaDellaProva();
    await custodia.salvaScalaConversazione(0);
    final notifiche = NotificheDellaProva();
    await t.pumpWidget(JarvisApp(
      nucleo: NucleoRust(),
      custodia: custodia,
      biometria: BiometriaVera(),
      link: const Stream.empty(),
      fotocamera: false,
      notifiche: notifiche,
    ));
    await pausa(t, 1500);
    await foto(t, '01-sblocco');
    sblocca();
    await aspetta(t, find.widgetWithText(TextField, 'Indirizzo di abbinamento'), cosa: 'lo sblocco');

    await t.enterText(find.widgetWithText(TextField, 'Indirizzo di abbinamento'), url);
    await t.pump();
    await aspetta(t, find.textContaining('Mac: '));
    FocusManager.instance.primaryFocus?.unfocus();
    await foto(t, '02-abbina');
    await t.tap(find.text('Abbina'));
    await aspetta(t, find.text('Confermalo sul Mac'), cosa: 'il codice');
    await foto(t, '03-codice');

    await aspetta(t, find.textContaining('Collegato'), secondi: 60, cosa: 'il collegamento');
    await pausa(t, 1500);
    await foto(t, '04-collegato');

    await t.tap(find.byTooltip('Nuova sessione'));
    final campoCartella = find.widgetWithText(TextField, 'Cartella sul Mac');
    await aspetta(t, find.text('Cerca un progetto'), cosa: 'la pagina della nuova sessione');
    // Il tempo di avere i profili dal Mac: si apre con il predefinito (qui Claude).
    await aspetta(t, find.byType(ChoiceChip), cosa: 'i profili');
    await t.scrollUntilVisible(campoCartella, 200,
        scrollable: find.descendant(of: find.byType(SchermataNuova), matching: find.byType(Scrollable)).first);
    await t.enterText(campoCartella, cartella);
    await t.tap(find.text('Apri'));
    final nome = cartella.split('/').where((x) => x.isNotEmpty).last;
    await aspetta(t, find.text(nome), cosa: 'la sessione nuova');
    await pausa(t, 1500);
    await foto(t, '05-sessione');

    await t.ensureVisible(find.text(nome));
    await t.tap(find.text(nome).hitTestable());
    await aspetta(t, find.byTooltip('Altre opzioni'), cosa: 'la conversazione');
    await provaConversazione(t);
    await t.tap(find.byTooltip('Altre opzioni'));
    await t.pumpAndSettle();
    await t.tap(find.text('Terminale'));
    await aspetta(t, schermo, cosa: 'lo schermo del terminale');
    // Il Mac può già aver mandato lo schermo mentre l’elenco sta ancora uscendo di scena.
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('cerca-sessioni')), findsNothing);
    final scrivi = find.byKey(const ValueKey('scrivi-terminale'));
    final campo = find.descendant(of: scrivi, matching: find.byType(TextField));
    await t.tap(campo.hitTestable());
    await t.enterText(campo, 'echo ciao');
    await t.tap(find.descendant(of: scrivi, matching: find.text('Invia')));
    final fine = DateTime.now().add(const Duration(seconds: 20));
    while (!righeDelTerminale(t).any((r) => r.trim() == 'ciao')) {
      if (DateTime.now().isAfter(fine)) fail('«ciao» non compare: ${righeDelTerminale(t)}');
      await t.pump(const Duration(milliseconds: 250));
    }
    FocusManager.instance.primaryFocus?.unfocus();
    await foto(t, '06-terminale');
    await t.pageBack();
    await t.pumpAndSettle();

    await t.pageBack();
    await aspetta(t, find.widgetWithText(PulsanteNeon, 'Consenti'), cosa: 'il permesso');
    await pausa(t, 1000);
    await foto(t, '07-permesso');
    await t.tap(find.text('Consenti'));
    await pausa(t, 1000);
    await foto(t, '08-conferma');
    sblocca();
    final via = DateTime.now().add(const Duration(seconds: 30));
    while (find.text('Consenti').evaluate().isNotEmpty) {
      if (DateTime.now().isAfter(via)) fail('il permesso non si chiude');
      await t.pump(const Duration(milliseconds: 250));
    }
    await pausa(t, 1000);
    await foto(t, '09-consentito');

    // Nuova sessione con profili e ricerca.
    await t.tap(find.byTooltip('Nuova sessione'));
    await aspetta(t, find.text('Cerca un progetto'), cosa: 'la pagina della nuova sessione');
    await pausa(t, 2500);
    await foto(t, '10-nuova');
    await t.pageBack();
    await pausa(t, 800);

    // Il coordinatore a chat (spento nel custode di prova).
    await t.tap(find.byTooltip('Coordinatore'));
    await aspetta(t, find.text('Spento'), cosa: 'la pagina del coordinatore');
    await pausa(t, 1000);
    await foto(t, '11-coordinatore');
    await t.pageBack();
    await pausa(t, 800);

    // Il mockup della sessione: le varianti arrivano dal Mac attraverso il ponte, solo dagli
    // indirizzi locali approvati; la risposta torna alla sessione.
    await aspetta(t, find.text('Mockup da scegliere'), cosa: 'il mockup');
    await pausa(t, 1000);
    await foto(t, '14-mockup-in-elenco');
    await t.tap(find.text('Quale home per il sito?'));
    await aspetta(t, find.byKey(const ValueKey('variante-1')), cosa: 'le varianti');
    await pausa(t, 5000);
    await foto(t, '15-mockup');
    await t.tap(find.byKey(const ValueKey('variante-1')));
    await pausa(t, 5000);
    await foto(t, '16-mockup-chiara');
    await t.tap(find.text('Approva'));
    await aspetta(t, find.byTooltip('Nuova sessione'), cosa: 'il ritorno all\'elenco');
    await pausa(t, 1000);

    // Il menu con le voci nuove: revisioni, relay, più Mac.
    await t.tap(find.byType(PopupMenuButton<String>));
    await pausa(t, 1200);
    await foto(t, '17-menu');
    await t.tap(find.text('Revisioni'));
    await pausa(t, 1500);
    await foto(t, '18-revisioni');
    await t.pageBack();
    await pausa(t, 800);

    // L'app va in sottofondo (lo script apre le Impostazioni): il Mac apre un permesso, la
    // vedetta del ponte scrive la notifica cifrata e lo script la consegna al sistema.
    final stati = <AppLifecycleState>[];
    final osserva = AppLifecycleListener(onStateChange: stati.add);
    segnale('sfondo');
    final limite = DateTime.now().add(const Duration(minutes: 5));
    while (!(stati.contains(AppLifecycleState.paused) && stati.last == AppLifecycleState.resumed)) {
      if (DateTime.now().isAfter(limite)) fail('l\'app non torna in primo piano: $stati');
      await t.pump(const Duration(milliseconds: 250));
    }
    osserva.dispose();
    await pausa(t, 1500);

    // La notifica è nel centro notifiche e il telefono la decifra. Su Android la mostra già
    // decifrata il servizio; su iOS `simctl push` consegna senza passare dall'estensione, e il
    // titolo lo ricava lo stesso codice dell'estensione, eseguito dall'app sul blob arrivato.
    String decifrato(Map<Object?, Object?> n) => '${n['estensione'] ?? n['titolo']}';
    List<Map<Object?, Object?>> consegnate = const [];
    final entro = DateTime.now().add(const Duration(seconds: 20));
    while (consegnate.where((n) => decifrato(n).contains('permesso per Bash')).isEmpty) {
      if (DateTime.now().isAfter(entro)) fail('notifica non decifrata dal telefono: $consegnate');
      consegnate = (await canale.invokeListMethod<Map<Object?, Object?>>('consegnate')) ?? const [];
      await pausa(t, 500);
    }
    final n = consegnate.firstWhere((n) => decifrato(n).contains('permesso per Bash'));
    segnale('notifica:${decifrato(n)} · mostrata come «${n['titolo']}» · ${n['categoria'] ?? ''}');
    notifiche.blobDellaProva = n['blob'] as String;

    // «Consenti…» dalla notifica: il comando decifrato per intero, poi la biometria.
    toccaNotifica('consenti', '${n['blob']}');
    await aspetta(t, find.text('rm -rf build-di-prova'), cosa: 'il permesso della notifica');
    await aspetta(t, find.widgetWithText(PulsanteNeon, 'Consenti'), cosa: 'Consenti nella notifica');
    await pausa(t, 1500);
    await foto(t, '12-notifica');
    await t.tap(find.widgetWithText(PulsanteNeon, 'Consenti').last);
    sblocca();
    final chiusa = DateTime.now().add(const Duration(seconds: 30));
    while (find.text('rm -rf build-di-prova').evaluate().isNotEmpty) {
      if (DateTime.now().isAfter(chiusa)) fail('il permesso della notifica non si chiude');
      await t.pump(const Duration(milliseconds: 250));
    }
    await pausa(t, 1000);
    await foto(t, '13-dopo-la-notifica');
    // iOS accende la semantica da sé (per Face ID) e ne tiene un SemanticsHandle che la prova
    // non ha aperto: lo si spegne qui, altrimenti a fine prova risulta «attivo».
    t.binding.platformDispatcher.semanticsEnabledTestValue = false;
    addTearDown(t.binding.platformDispatcher.clearSemanticsEnabledTestValue);
    segnale('fine');
  }, timeout: const Timeout(Duration(minutes: 10)));
}
