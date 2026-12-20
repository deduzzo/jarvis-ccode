import 'package:flutter_test/flutter_test.dart';
import 'package:jarvis_ccode/sblocco.dart';

import 'finti.dart';

void main() {
  test('chiuso all\'avvio, si apre solo con un sì', () async {
    final b = BiometriaFinta(risposta: false);
    final s = Sblocco(b);
    expect(s.aperto, isFalse);
    expect(await s.sblocca(), isFalse);
    expect(s.aperto, isFalse);
    b.risposta = true;
    expect(await s.sblocca(), isTrue);
    expect(s.aperto, isTrue);
  });

  test('si richiude dopo più di cinque minuti in background', () async {
    expect(minutiSblocco, 5);
    final s = Sblocco(BiometriaFinta());
    await s.sblocca();
    final t = DateTime(2026, 12, 20, 10);
    s.inBackground(t);
    s.inPrimoPiano(t.add(const Duration(minutes: 4)));
    expect(s.aperto, isTrue);
    s.inBackground(t);
    s.inPrimoPiano(t.add(const Duration(minutes: 6)));
    expect(s.aperto, isFalse);
  });

  test('senza codice né biometria lo dice', () async {
    final s = Sblocco(BiometriaFinta(disponibile: false));
    expect(await s.sblocca(), isFalse);
    expect(s.problema, 'Imposta un codice o la biometria sul telefono');
  });

  test('conferma chiede sempre la biometria e vale solo da aperto', () async {
    final b = BiometriaFinta();
    final s = Sblocco(b);
    expect(await s.conferma('Consenti Bash'), isFalse);
    await s.sblocca();
    expect(await s.conferma('Consenti Bash'), isTrue);
    expect(b.motivi.last, 'Consenti Bash');
    b.risposta = false;
    expect(await s.conferma('Consenti Bash'), isFalse);
  });
}
