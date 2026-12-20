import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/notifiche.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/attese.dart';
import 'package:jarvis_ccode/tema.dart';

import 'finti.dart';

NotificaApp permesso({bool consentibile = true}) => NotificaApp(
      tipo: 'permesso',
      titolo: 'alfa: permesso per Bash',
      testo: 'rm -rf build',
      sessione: BigInt.one,
      nome: 'alfa',
      numero: BigInt.from(7),
      strumento: 'Bash',
      dettaglio: 'rm -rf build',
      consentibile: consentibile,
    );

Future<(NucleoFinto, NotificheFinte, BiometriaFinta)> avvia(WidgetTester t, {NotificheFinte? notifiche, bool sblocca = true}) async {
  final nuc = NucleoFinto();
  final notif = notifiche ?? NotificheFinte();
  final bio = BiometriaFinta(risposta: sblocca);
  nuc.notificheFinte['blob-permesso'] = permesso();
  nuc.notificheFinte['blob-lungo'] = permesso(consentibile: false);
  await t.pumpWidget(JarvisApp(
    nucleo: nuc,
    custodia: CustodiaFinta(macSalvato: macProva),
    biometria: bio,
    link: const Stream.empty(),
    fotocamera: false,
    notifiche: notif,
  ));
  await t.pumpAndSettle();
  return (nuc, notif, bio);
}

void collegato(NucleoFinto nuc, {List<Attesa> attese = const []}) {
  nuc.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
  nuc.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa', sintesi: 'aspetta_te')]));
  nuc.notizie.add(NotiziaApp.attese(attese: attese));
}

final attesaVera = Attesa.permesso(richiesta: BigInt.from(7), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: 'rm -rf build', completo: true);

void main() {
  testWidgets('registra dopo lo sblocco', (t) async {
    final notif = NotificheFinte();
    final (nuc, _, bio) = await avvia(t, notifiche: notif, sblocca: false);
    expect(notif.richiestePermesso, 0, reason: 'niente prima dello sblocco');
    expect(nuc.chiamate.where((c) => c.startsWith('registra')), isEmpty);
    bio.risposta = true;
    await t.tap(find.text('Sblocca'));
    await t.pumpAndSettle();
    expect(notif.k, hasLength(32), reason: 'chiave creata e salvata');
    expect(nuc.chiamate, contains('registra(apns,tok)'));
    // Senza permesso del sistema niente registrazione, ma l'app va.
    final senza = NotificheFinte()..permesso = false;
    final (nuc2, _, _) = await avvia(t, notifiche: senza);
    expect(nuc2.chiamate.where((c) => c.startsWith('registra')), isEmpty);
    expect(find.byTooltip('Nuova sessione'), findsOneWidget);
  });

  testWidgets('consenti dalla notifica chiede lettura e biometria', (t) async {
    final (nuc, notif, bio) = await avvia(t);
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    expect(find.text('rm -rf build'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('consenti')), isEmpty);
    collegato(nuc, attese: [attesaVera]);
    await t.pumpAndSettle();
    expect(find.text('alfa: permesso per Bash'), findsOneWidget, reason: 'la pagina della notifica è aperta');
    // Nella pagina della notifica (l'elenco sotto ha la stessa scheda).
    final consenti = find.widgetWithText(PulsanteNeon, 'Consenti').last;
    bio.risposta = false;
    await t.tap(consenti);
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('consenti')), isEmpty, reason: 'biometria negata');
    bio.risposta = true;
    await t.tap(consenti);
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('consenti(7)'));
    expect(bio.motivi.last, contains('Bash'));
  });

  testWidgets('già collegato: consentita, la pagina si chiude senza dire «già chiusa»', (t) async {
    final (nuc, notif, _) = await avvia(t);
    collegato(nuc, attese: [attesaVera]);
    await t.pumpAndSettle();
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(PulsanteNeon, 'Consenti').last);
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('consenti(7)'));
    nuc.notizie.add(const NotiziaApp.attese(attese: []));
    await t.pumpAndSettle();
    expect(find.text('Questa richiesta sul Mac è già chiusa'), findsNothing);
    expect(find.text('rm -rf build'), findsNothing, reason: 'la pagina si è chiusa');
  });

  testWidgets('già collegato e richiesta già chiusa: lo dice', (t) async {
    final (nuc, notif, _) = await avvia(t);
    collegato(nuc);
    await t.pumpAndSettle();
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    expect(find.text('Questa richiesta sul Mac è già chiusa'), findsNothing, reason: 'le richieste possono ancora arrivare');
    await t.pump(const Duration(seconds: 4));
    await t.pumpAndSettle();
    expect(find.text('Questa richiesta sul Mac è già chiusa'), findsOneWidget);
  });

  testWidgets('dal sottofondo: le richieste arrivano dopo le sessioni, la pagina resta', (t) async {
    final (nuc, notif, _) = await avvia(t);
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    // Ordine vero del Mac: collegato, sessioni, poi (dopo) le richieste aperte.
    nuc.notizie.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, diretto: true, messaggio: ''));
    nuc.notizie.add(const NotiziaApp.attese(attese: []));
    nuc.notizie.add(NotiziaApp.sessioni(sessioni: [sessioneProva(1, 'alfa', sintesi: 'aspetta_te')]));
    await t.pump(const Duration(milliseconds: 500));
    nuc.notizie.add(NotiziaApp.attese(attese: [attesaVera]));
    await t.pump(const Duration(seconds: 4));
    await t.pumpAndSettle();
    expect(find.text('Questa richiesta sul Mac è già chiusa'), findsNothing);
    expect(find.text('alfa: permesso per Bash'), findsOneWidget, reason: 'la pagina della notifica è ancora aperta');
  });

  testWidgets('nega dalla notifica: stesso numero ma un altro comando non si nega', (t) async {
    final (nuc, notif, _) = await avvia(t);
    notif.tocchi.add(const RispostaNotifica(azione: 'nega', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    final altra = Attesa.permesso(richiesta: BigInt.from(7), id: BigInt.one, sessione: 'alfa', strumento: 'Bash', dettaglio: 'git push', completo: true);
    collegato(nuc, attese: [altra]);
    await t.pump(const Duration(seconds: 4));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('nega')), isEmpty);
    expect(find.text('Questa richiesta sul Mac è già chiusa'), findsOneWidget);
  });

  testWidgets('dimenticare il Mac cambia la chiave delle notifiche', (t) async {
    final (nuc, notif, bio) = await avvia(t);
    collegato(nuc);
    await t.pumpAndSettle();
    notif.k = Uint8List(32);
    final prima = List<int>.of(notif.k!);
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    await t.tap(find.text('Dimentica il Mac'));
    await t.pumpAndSettle();
    await t.tap(find.text('Dimentica'));
    await t.pumpAndSettle();
    // Chiudere lo stream finto del collegamento vuole tempo vero.
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(bio.motivi.last, contains('Dimentica'));
    expect(notif.k, isNot(equals(prima)), reason: 'il Mac dimenticato non legge più le notifiche');
  });

  testWidgets('nega dalla notifica aspetta il collegamento', (t) async {
    final (nuc, notif, _) = await avvia(t);
    notif.tocchi.add(const RispostaNotifica(azione: 'nega', blob: 'blob-permesso'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('nega')), isEmpty, reason: 'non ancora collegato');
    collegato(nuc, attese: [attesaVera]);
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('nega(7)'));
  });

  testWidgets('apri pulisce le notifiche e un permesso lungo non si consente dalla notifica', (t) async {
    final (nuc, notif, _) = await avvia(t);
    final prima = notif.pulite;
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'blob-lungo'));
    await t.pumpAndSettle();
    expect(notif.pulite, greaterThan(prima));
    expect(find.byType(SchedaAttesa), findsNothing, reason: 'non consentibile: si apre l\'elenco');
    expect(nuc.chiamate.where((c) => c.startsWith('consenti')), isEmpty);
  });

  testWidgets('notifica illeggibile non rompe', (t) async {
    final (nuc, notif, _) = await avvia(t);
    notif.tocchi.add(const RispostaNotifica(azione: 'consenti', blob: 'manomessa'));
    await t.pumpAndSettle();
    expect(find.textContaining('Notifica illeggibile'), findsOneWidget);
    expect(find.byTooltip('Nuova sessione'), findsOneWidget);
    expect(nuc.chiamate.where((c) => c.startsWith('consenti') || c.startsWith('nega')), isEmpty);
  });

  testWidgets('la notifica che apre l\'app si gestisce dopo lo sblocco', (t) async {
    final notif = NotificheFinte()..primo = const RispostaNotifica(azione: 'nega', blob: 'blob-permesso');
    final (nuc, _, _) = await avvia(t, notifiche: notif);
    collegato(nuc, attese: [attesaVera]);
    await t.pumpAndSettle();
    expect(nuc.chiamate, contains('nega(7)'));
  });
}
