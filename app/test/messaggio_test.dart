import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/schermate/messaggio.dart';
import 'package:jarvis_ccode/tema.dart';

Future<void> mostra(WidgetTester t, List<MessaggioApp> messaggi, {double scala = 1}) async {
  await t.pumpWidget(
    MaterialApp(
      theme: tema(),
      home: Scaffold(
        body: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(scala)),
          child: SizedBox(
            width: 300,
            child: ListView(
              children: [for (final m in messaggi) MessaggioConversazione(key: ValueKey(m.chiave), messaggio: m)],
            ),
          ),
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('bolle distinte, con autore e testo anche per chi ascolta', (t) async {
    await mostra(t, const [
      MessaggioApp(chiave: '1', ruolo: 'utente', testo: '**Ciao**'),
      MessaggioApp(chiave: '2', ruolo: 'agente', testo: 'Ecco!'),
    ], scala: 2);
    final mia = find.text('**Ciao**');
    final sua = find.text('Ecco!');
    expect(t.getCenter(mia).dx, greaterThan(t.getCenter(sua).dx));
    expect(t.getSemantics(mia).label, contains('Tu'));
    expect(t.getSemantics(mia).label, contains('Ciao'));
    expect(t.getSemantics(sua).label, contains('Agente'));
    expect(t.getSemantics(sua).label, contains('Ecco!'));
    expect(t.getSize(sua).height, greaterThan(30));
    expect(t.takeException(), isNull);
  });

  testWidgets('Markdown con elenchi, grassetto e collegamenti leggibili ma inattivi', (t) async {
    await mostra(t, const [MessaggioApp(chiave: '1', ruolo: 'agente', testo: '- **Prova**\n- [guida](https://esempio.it)')]);
    final elenco = find.textContaining('• Prova');
    final testo = t.widget<Text>(elenco).textSpan!;
    expect(testo.toPlainText(), contains('• guida'));
    expect(testo.toPlainText(), contains('https://esempio.it'));
    final grassetto = testo.getSpanForPosition(const TextPosition(offset: 2))!;
    expect(grassetto.style?.fontWeight, FontWeight.bold);
    expect(t.getSemantics(elenco), containsSemantics(isLink: false, hasTapAction: false));
  });

  testWidgets('il codice conserva i caratteri e scorre in orizzontale a scala doppia', (t) async {
    const codice = 'printf "**letterale** e una riga davvero molto lunga"';
    await mostra(t, const [MessaggioApp(chiave: '1', ruolo: 'agente', testo: 'Esempio\n```bash\n$codice\n```')], scala: 2);
    final blocco = find.text(codice);
    final x = t.getTopLeft(blocco).dx;
    await t.dragFrom(Offset(x + 180, t.getCenter(blocco).dy), const Offset(-160, 0));
    await t.pumpAndSettle();
    expect(t.getTopLeft(blocco).dx, lessThan(x));
    expect(t.takeException(), isNull);
  });

  testWidgets('il codice in arrivo non interpreta gli asterischi come grassetto', (t) async {
    await mostra(t, const [MessaggioApp(chiave: '1', ruolo: 'agente', testo: 'Esempio\n```\n**incompleto**')]);
    expect(find.text('**incompleto**'), findsOneWidget);
  });

  testWidgets('la modifica mostra il nome del file e conserva il percorso nei dettagli', (t) async {
    const percorso = '/progetto/crates/servizio/tests/auth_test.rs';
    await mostra(t, const [
      MessaggioApp(
        chiave: '1',
        ruolo: 'strumento',
        testo: '',
        strumento: StrumentoChatApp(nome: 'Edit', argomenti: percorso, estratto: ''),
      ),
    ]);
    final riga = find.text('Modifica: auth_test.rs');
    expect(riga, findsOneWidget);
    await t.tap(riga);
    await t.pumpAndSettle();
    expect(find.text(percorso), findsOneWidget);
  });

  testWidgets('lo strumento è un pulsante di almeno 48 dp che apre e chiude i dettagli', (t) async {
    await mostra(t, const [
      MessaggioApp(
        chiave: '1',
        ruolo: 'strumento',
        testo: '',
        strumento: StrumentoChatApp(nome: 'Bash', argomenti: 'cargo test', riuscito: true, estratto: 'Tutto bene…'),
      ),
    ]);
    final riga = find.text('Bash: cargo test');
    final nodo = t.getSemantics(riga);
    expect(nodo.label, contains('Strumento'));
    expect(nodo.label, contains('riuscito'));
    expect(nodo, containsSemantics(isButton: true, isExpanded: false, hasExpandedState: true, hasTapAction: true));
    expect(nodo.rect.height, greaterThanOrEqualTo(48));
    expect(find.text('Tutto bene…'), findsNothing);
    await t.tap(riga);
    await t.pumpAndSettle();
    expect(t.getSemantics(riga), containsSemantics(isExpanded: true));
    expect(find.text('cargo test'), findsOneWidget);
    expect(find.text('Tutto bene…'), findsOneWidget);
    await t.tap(riga);
    await t.pumpAndSettle();
    expect(find.text('Tutto bene…'), findsNothing);
  });

  testWidgets('l’esito arrivato dopo l’apertura resta leggibile a scala doppia', (t) async {
    const argomenti = 'cargo test --workspace --all-targets';
    MessaggioApp prova(bool? riuscito) => MessaggioApp(
      chiave: '42',
      ruolo: 'strumento',
      testo: '',
      strumento: StrumentoChatApp(
        nome: 'Bash',
        argomenti: argomenti,
        riuscito: riuscito,
        estratto: riuscito == null ? '' : 'Errore inatteso',
      ),
    );
    await mostra(t, [prova(null)], scala: 2);
    final riga = find.textContaining('Bash');
    expect(t.getSemantics(riga).label, contains('in corso'));
    await t.tap(riga);
    await t.pumpAndSettle();
    expect(find.text(argomenti), findsOneWidget);
    await mostra(t, [prova(false)], scala: 2);
    expect(t.getSemantics(riga).label, contains('errore'));
    expect(find.text('Errore inatteso'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
