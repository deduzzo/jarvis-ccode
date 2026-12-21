import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/prova.dart';

void main() {
  testWidgets('nel Mac di prova i cursori restano validi anche dopo un nuovo messaggio', (t) async {
    final c = Collegamento(NucleoProva(battito: null, pausa: Duration.zero));
    c.avvia(const [], 'prova');
    addTearDown(c.dispose);
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final pagine = <NotiziaApp_Conversazione>[];
    c.conversazioni.listen(pagine.add);
    final id = BigInt.from(4);
    for (var i = 0; i < 16; i++) {
      c.nucleo.scrivi(id, 'Controllo $i');
      c.nucleo.tasto(id, TastoApp.invio);
      await t.pump(Duration.zero);
    }
    c.nucleo.conversazione(id);
    await t.pump();
    final coda = pagine.single;
    expect(coda.precedente, isNotNull);
    c.nucleo.scrivi(id, 'Altra domanda');
    c.nucleo.tasto(id, TastoApp.invio);
    await t.pump(Duration.zero);
    c.nucleo.conversazione(id, prima: coda.precedente);
    await t.pump();
    expect(pagine.last.prima, coda.precedente);
    expect(pagine.last.precedente, isNull);
    final messaggi = [...pagine.last.messaggi, ...coda.messaggi];
    expect(messaggi.where((m) => m.ruolo == 'utente').skip(1).map((m) => m.testo), List.generate(16, (i) => 'Controllo $i'));
    c.nucleo.conversazione(id, prima: 'scaduto');
    await t.pump();
    expect(pagine.last.errore, isNotNull);
  });

  testWidgets('la conversazione resta sul suo Mac e riceve solo le versioni nuove', (t) async {
    final mini = Collegamento(NucleoProva(battito: null, pausa: const Duration(milliseconds: 100)));
    final portatile = Collegamento(NucleoProva.secondo(battito: null));
    for (final c in [mini, portatile]) {
      c.avvia(const [], 'prova');
      addTearDown(c.dispose);
    }
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));

    final pagine = <NotiziaApp_Conversazione>[];
    final altre = <NotiziaApp_Conversazione>[];
    mini.conversazioni.listen(pagine.add);
    portatile.conversazioni.listen(altre.add);
    final id = BigInt.two;
    mini.nucleo.conversazione(id);
    portatile.nucleo.conversazione(id);
    await t.pump();
    final prima = pagine.single;
    expect(prima.id, id);
    expect(prima.messaggi.first.testo, "aggiungi il carrello con il riepilogo dell'ordine");
    expect(prima.messaggi.map((m) => m.strumento?.nome), contains('Edit'));
    expect(altre.single.messaggi.first.testo, 'Crea gli album del viaggio in Sicilia');
    mini.nucleo.conversazione(id, versione: prima.versione);
    await t.pump();
    expect(pagine, hasLength(1));

    mini.nucleo.consenti(mini.attese.whereType<Attesa_Permesso>().single);
    mini.nucleo.conversazione(id, versione: prima.versione);
    await t.pump();
    expect(pagine.last.messaggi.last.strumento?.argomenti, 'npm test');
    expect(pagine.last.messaggi.last.strumento?.riuscito, isTrue);
    await t.pump(const Duration(milliseconds: 400));
    mini.nucleo.scrivi(id, 'Controlla il conto');
    mini.nucleo.tasto(id, TastoApp.invio);
    await t.pump(const Duration(milliseconds: 250));
    mini.nucleo.conversazione(id, versione: pagine.last.versione);
    await t.pump();
    expect(pagine, hasLength(3));
    expect(pagine.last.messaggi.first.chiave, prima.messaggi.first.chiave);
    expect(pagine.last.messaggi.last.ruolo, 'agente');
    expect(pagine.last.messaggi.last.testo, contains('Fatto'));
    expect(pagine.last.messaggi.where((m) => m.ruolo == 'utente').last.testo, 'Controlla il conto');
    expect(altre, hasLength(1));
  });
}
