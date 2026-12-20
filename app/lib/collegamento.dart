import 'dart:async';

import 'package:flutter/foundation.dart';

import 'nucleo.dart';

/// Lo stato del collegamento con il Mac, come lo vede l'interfaccia.
class Collegamento extends ChangeNotifier {
  Collegamento(this.nucleo);

  final Nucleo nucleo;
  StreamSubscription<NotiziaApp>? _flusso;

  StatoCollegamento? stato;
  bool? diretto;
  String messaggio = '';
  List<SessioneApp> sessioni = const [];
  bool sessioniArrivate = false;
  List<Attesa> attese = const [];
  SchermoApp? schermo;

  final _avvisi = StreamController<String>.broadcast();
  final _nuove = StreamController<Attesa>.broadcast();

  /// Avvisi da mostrare (sessione chiusa, errori del Mac).
  Stream<String> get avvisi => _avvisi.stream;

  /// Attese appena arrivate: banner e vibrazione.
  Stream<Attesa> get nuoveAttese => _nuove.stream;

  bool get attivo => _flusso != null;

  void avvia(List<int> segreto, String mac) {
    _flusso?.cancel();
    stato = StatoCollegamento.collegamento;
    _flusso = nucleo.collega(segreto, mac).listen(applica);
    notifyListeners();
  }

  Future<void> ferma() async {
    await _flusso?.cancel();
    _flusso = null;
    await nucleo.scollega();
    stato = null;
    sessioni = const [];
    sessioniArrivate = false;
    attese = const [];
    schermo = null;
    notifyListeners();
  }

  @visibleForTesting
  void applica(NotiziaApp n) {
    switch (n) {
      case NotiziaApp_Collegamento(:final stato, :final diretto, :final messaggio):
        this.stato = stato;
        this.diretto = diretto;
        this.messaggio = messaggio;
      case NotiziaApp_Sessioni(:final sessioni):
        this.sessioni = sessioni;
        sessioniArrivate = true;
      case NotiziaApp_Attese(:final attese):
        final prima = this.attese.map(chiaveAttesa).toSet();
        for (final a in attese) {
          if (!prima.contains(chiaveAttesa(a))) _nuove.add(a);
        }
        this.attese = attese;
      case NotiziaApp_Schermo(:final schermo):
        this.schermo = schermo;
      case NotiziaApp_Avviso(:final testo):
        _avvisi.add(testo);
    }
    notifyListeners();
  }

  SessioneApp? sessione(BigInt id) {
    for (final s in sessioni) {
      if (s.id == id) return s;
    }
    return null;
  }

  @override
  void dispose() {
    _flusso?.cancel();
    _avvisi.close();
    _nuove.close();
    super.dispose();
  }
}

/// Una chiave stabile per riconoscere un'attesa già vista.
String chiaveAttesa(Attesa a) => switch (a) {
      Attesa_Permesso(:final richiesta) => 'r$richiesta',
      Attesa_Domanda(:final richiesta) => 'r$richiesta',
      Attesa_Proposta(:final proposta) => 'p$proposta',
      Attesa_Apertura(:final domanda) => 'a$domanda',
      Attesa_Revisione(:final revisione) => 'v$revisione',
      Attesa_Discussione(:final discussione) => 'd$discussione',
    };

/// L'attesa con il suo contenuto: due attese con lo stesso numero ma un testo diverso (un custode
/// riavviato riparte da 1) hanno firme diverse, e ciò che era stato letto non vale più.
String firmaAttesa(Attesa a) => switch (a) {
      Attesa_Permesso(:final sessione, :final strumento, :final dettaglio, :final completo) =>
        '${chiaveAttesa(a)}\u0000$sessione\u0000$strumento\u0000$completo\u0000$dettaglio',
      Attesa_Proposta(:final sessione, :final testo) => '${chiaveAttesa(a)}\u0000$sessione\u0000$testo',
      _ => '${chiaveAttesa(a)}\u0000$a',
    };

/// Il titolo breve di un'attesa, per il banner.
String titoloAttesa(Attesa a) => switch (a) {
      Attesa_Permesso(:final sessione, :final strumento) => '$sessione chiede il permesso: $strumento',
      Attesa_Domanda(:final sessione) => '$sessione ha una domanda',
      Attesa_Proposta(:final sessione) => 'Proposta per $sessione',
      Attesa_Apertura(:final progetto) => 'Aprire $progetto?',
      Attesa_Revisione(:final progetto) => 'Revisione su $progetto',
      Attesa_Discussione(:final progetto) => 'Discussione su $progetto',
    };
