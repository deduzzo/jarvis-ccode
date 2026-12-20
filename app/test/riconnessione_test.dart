import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/collegamento.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/nuova.dart';
import 'package:jarvis_ccode/schermate/revisioni.dart';

import 'finti.dart';
import 'nuova_test.dart' show mostra, profili;

const collegato = NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: '');
const caduto = NotiziaApp.collegamento(stato: StatoCollegamento.riconnessione, messaggio: 'Rete assente');
const elenco = NotiziaApp.profili(profili: profili);

RevisioneApp revisione(int numero, {String sintesi = 'Un problema'}) => RevisioneApp(
  revisione: BigInt.from(numero),
  id: BigInt.one,
  progetto: 'alfa',
  revisore: 'Codex',
  tipo: 'avversariale',
  stato: 'pronta',
  motivo: '',
  sintesi: sintesi,
);

void main() {
  testWidgets('al rientro ricarica la ricerca e aspetta di verificare il profilo scelto prima di aprire', (t) async {
    final (nuc, c, _) = await mostra(t);
    c.applica(elenco);
    await t.pumpAndSettle();
    final claude = find.byKey(const ValueKey('profilo-Claude'));
    await t.tap(claude);
    await t.enterText(find.widgetWithText(TextField, 'Cartella sul Mac'), '/cartella');
    await t.enterText(find.widgetWithText(TextField, 'Cerca un progetto'), 'alfa');
    nuc.chiamate.clear();
    await c.ferma();
    await t.pump(const Duration(milliseconds: 300));
    c.avvia(const [], macProva);
    await t.pump();
    c.applica(collegato);
    c.applica(
      const NotiziaApp.progetti(
        progetti: [ProgettoApp(nome: 'progetto', cartella: '/alfa', descrizione: '')],
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('progetto'));
    await t.tap(find.text('Apri'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((x) => x.startsWith('apri')), isEmpty);
    expect(find.byType(SchermataNuova), findsOneWidget);
    c.applica(elenco);
    c.applica(collegato); // Un cambio di percorso non è un nuovo collegamento.
    await t.pumpAndSettle();
    expect(nuc.chiamate, ['scollega', 'collega($macProva)', 'profili', 'cerca(alfa)']);
    expect(t.widget<ChoiceChip>(claude).selected, isTrue);
    await t.tap(find.text('Apri'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.last, 'apriProfilo(/cartella,Claude)');
    c.dispose();
  });

  testWidgets('se il profilo è sparito al ricollegamento serve una scelta esplicita', (t) async {
    final (nuc, c, _) = await mostra(t);
    c.applica(elenco);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('profilo-Claude')));
    await t.enterText(find.widgetWithText(TextField, 'Cartella sul Mac'), '/cartella');
    nuc.chiamate.clear();
    c.applica(caduto);
    c.applica(collegato);
    await t.pumpAndSettle();
    expect(nuc.chiamate, ['profili', 'cerca()']);
    expect(find.byType(ChoiceChip), findsNothing);
    c.applica(
      const NotiziaApp.profili(
        profili: ProfiliApp(
          profili: [ProfiloApp(nome: 'Codex', tipo: 'codex', descrizione: '')],
          predefinito: 'Codex',
          modelli: [],
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(find.textContaining('non è più disponibile'), findsOneWidget);
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pumpAndSettle();
    expect(nuc.chiamate.where((x) => x.startsWith('apri')), isEmpty);
    await t.tap(find.byKey(const ValueKey('profilo-Codex')));
    await t.pumpAndSettle();
    await t.tap(find.text('Apri'));
    await t.pumpAndSettle();
    expect(nuc.chiamate.last, 'apriProfilo(/cartella,Codex)');
  });

  testWidgets('il rapporto si ricarica una volta, solo al ritorno della stessa revisione', (t) async {
    final nuc = NucleoFinto();
    final c = Collegamento(nuc);
    final r = revisione(5);
    c.applica(collegato);
    c.applica(NotiziaApp.revisioni(revisioni: [r]));
    await t.pumpWidget(
      MaterialApp(
        home: SchermataRapporto(collegamento: c, revisione: r),
      ),
    );
    c.applica(NotiziaApp.rapporto(revisione: r.revisione, testo: 'Primo testo'));
    await t.pumpAndSettle();
    expect(find.text('Primo testo'), findsOneWidget);
    nuc.chiamate.clear();
    c.applica(caduto);
    c.applica(collegato);
    // Rust manda prima un elenco vuoto e poi le revisioni una alla volta.
    c.applica(const NotiziaApp.revisioni(revisioni: []));
    c.applica(NotiziaApp.revisioni(revisioni: [revisione(4)]));
    await t.pump();
    expect(nuc.chiamate, isEmpty);
    c.applica(NotiziaApp.revisioni(revisioni: [revisione(4), revisione(5)]));
    c.applica(collegato);
    expect(nuc.chiamate, ['rapporto(5)']);
    c.applica(NotiziaApp.rapporto(revisione: r.revisione, testo: 'Testo ricaricato'));
    await t.pumpAndSettle();
    expect(find.text('Testo ricaricato'), findsOneWidget);
    expect(nuc.chiamate, ['rapporto(5)']);
  });

  testWidgets('il numero riusato con un’altra sintesi non basta per chiedere o mostrare il rapporto', (t) async {
    final nuc = NucleoFinto();
    final c = Collegamento(nuc);
    final r = revisione(5);
    c.applica(collegato);
    c.applica(NotiziaApp.revisioni(revisioni: [r]));
    await t.pumpWidget(
      MaterialApp(
        home: SchermataRapporto(collegamento: c, revisione: r),
      ),
    );
    nuc.chiamate.clear();
    await c.ferma();
    c.applica(collegato);
    c.applica(NotiziaApp.revisioni(revisioni: [revisione(5, sintesi: 'Altro lavoro')]));
    c.applica(NotiziaApp.rapporto(revisione: r.revisione, testo: 'Rapporto estraneo'));
    await t.pumpAndSettle();
    expect(nuc.chiamate, ['scollega']);
    expect(find.text('Rapporto estraneo'), findsNothing);
    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.textContaining('non è disponibile'), findsOneWidget);
  });
}
