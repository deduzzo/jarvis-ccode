import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/custodia.dart';
import 'package:jarvis_ccode/main.dart';
import 'package:jarvis_ccode/notifiche.dart';

import 'finti.dart';
import 'notifiche_test.dart' show permesso;

const macUfficio = '{"v":1,"nodo":"fedcba9876543210","relay":null,"ind":[],"invito":"","nome":"Mac ufficio","n0":false}';

void main() {
  testWidgets('più Mac: chiavi separate, notifica dell\'altro Mac porta a lui, dimentica passa all\'altro', (t) async {
    final nuc = NucleoFinto();
    final notif = NotificheFinte();
    final bio = BiometriaFinta();
    final casa = Uint8List.fromList(List.filled(32, 1));
    final ufficio = Uint8List.fromList(List.filled(32, 2));
    // Dalla Fase 2: un Mac salvato e la sua chiave solo nel nativo; l'ufficio già nell'elenco.
    notif.k = casa;
    final cus = CustodiaFinta(macSalvato: macProva)..elenco = [MacSalvato(macUfficio, ufficio)];
    nuc.notificheFinte['blob-ufficio'] = permesso(consentibile: false);
    nuc.chiaviFinte['blob-ufficio'] = ufficio;
    await t.pumpWidget(JarvisApp(nucleo: nuc, custodia: cus, biometria: bio, link: const Stream.empty(), fotocamera: false, notifiche: notif));
    await t.pumpAndSettle();
    // La chiave di prima resta del Mac di casa; il nativo le ha tutte e due.
    expect(cus.elenco.map((m) => m.nodo), ['fedcba9876543210', '0123456789abcdef']);
    expect(cus.elenco[1].chiave, casa);
    expect(notif.k, [...ufficio, ...casa]);
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')).last, contains('Mac di casa'));
    // Dal menu si passa all'altro: da qui il telefono registra solo la chiave dell'ufficio.
    nuc.chiaviRegistrate.clear();
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    expect(find.text('Passa a Mac ufficio'), findsOneWidget);
    await t.tap(find.text('Passa a Mac ufficio'));
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')).last, contains('Mac ufficio'));
    expect(cus.macSalvato, macUfficio);
    expect(nuc.chiaviRegistrate, isNotEmpty);
    expect(nuc.chiaviRegistrate, everyElement(2), reason: 'la chiave di casa non va mai all\'ufficio');
    // Torna a casa; una notifica dell'ufficio si apre con la sua chiave e riporta all'ufficio.
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    await t.tap(find.text('Passa a Mac di casa'));
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    notif.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'blob-ufficio'));
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')).last, contains('Mac ufficio'));
    expect(find.textContaining('illeggibile'), findsNothing);
    // Dimentica l'ufficio: resta casa, e la chiave dell'ufficio sparisce anche dal nativo.
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    await t.tap(find.text('Dimentica il Mac'));
    await t.pumpAndSettle();
    await t.tap(find.text('Dimentica'));
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(cus.elenco.map((m) => m.nodo), ['0123456789abcdef']);
    expect(notif.k, casa);
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')).last, contains('Mac di casa'));
    notif.tocchi.add(const RispostaNotifica(azione: 'apri', blob: 'blob-ufficio'));
    await t.pumpAndSettle();
    expect(find.textContaining('illeggibile'), findsOneWidget, reason: 'il Mac dimenticato non si legge più');
  });

  testWidgets('cambio di Mac mentre si prepara la chiave: la chiave vecchia non va al Mac nuovo', (t) async {
    final nuc = NucleoFinto();
    final notif = NotificheFinte()..tokenSospeso = Completer<void>();
    final casa = Uint8List.fromList(List.filled(32, 1));
    final ufficio = Uint8List.fromList(List.filled(32, 2));
    final cus = CustodiaFinta(macSalvato: macProva)..elenco = [MacSalvato(macProva, casa), MacSalvato(macUfficio, ufficio)];
    await t.pumpWidget(JarvisApp(nucleo: nuc, custodia: cus, biometria: BiometriaFinta(), link: const Stream.empty(), fotocamera: false, notifiche: notif));
    await t.pumpAndSettle();
    // La preparazione per casa è ferma sul token: intanto si passa all'ufficio.
    expect(nuc.chiaviRegistrate, isEmpty);
    await t.tap(find.byType(PopupMenuButton<String>));
    await t.pumpAndSettle();
    await t.tap(find.text('Passa a Mac ufficio'));
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    notif.tokenSospeso!.complete();
    await t.pumpAndSettle();
    await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((c) => c.startsWith('collega(')).last, contains('Mac ufficio'));
    expect(nuc.chiaviRegistrate, isNotEmpty);
    expect(nuc.chiaviRegistrate, everyElement(2), reason: 'mai la chiave di casa al Mac dell\'ufficio');
  });
}
