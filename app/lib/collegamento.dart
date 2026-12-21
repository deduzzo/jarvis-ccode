import 'dart:async';

import 'package:flutter/foundation.dart';

import 'custodia.dart' show nodoDi;
import 'nucleo.dart';

/// Lo stato del collegamento con il Mac, come lo vede l'interfaccia.
class Collegamento extends ChangeNotifier {
  Collegamento(this.nucleo, {this.nodo = '', this.nomeMac, this.indice = 0, DateTime Function()? orologio}) : adesso = orologio ?? DateTime.now;

  final Nucleo nucleo;
  final String nodo;

  /// Presenti nella vista con più Mac, anche quando il filtro ne mostra uno solo.
  String? nomeMac;
  int indice;

  /// Gli identificativi del custode sono locali al suo Mac.
  String chiave(String locale) => nodo.isEmpty ? locale : '$nodo:$locale';

  /// L'ora di adesso (le prove la decidono loro).
  final DateTime Function() adesso;

  /// Quando è arrivato l'ultimo evento dal Mac: resta anche da scollegati, così si vede da
  /// quanto il telefono non sa niente (in sfondo su iOS restano solo le notifiche).
  DateTime? ultimoEvento;
  StreamSubscription<NotiziaApp>? _flusso;

  StatoCollegamento? stato;
  bool? diretto;
  String messaggio = '';
  List<SessioneApp> sessioni = const [];
  bool sessioniArrivate = false;
  List<Attesa> attese = const [];
  bool atteseArrivate = false;
  SchermoApp? schermo;
  List<ProgettoApp>? progetti;
  ProfiliApp? profili;
  CoordinatoreApp? coordinatore;
  RisorseApp? risorse;
  List<RevisioneApp> revisioni = const [];
  List<MockupApp> mockup = const [];

  /// Le anteprime degli schermi per il mosaico, per sessione (le ultime arrivate).
  Map<BigInt, AnteprimaApp> anteprime = const {};

  /// La chat del coordinatore: le ultime voci lette dalla sua conversazione.
  List<VoceApp> voci = const [];
  BigInt? vociDi;
  String? erroreVoci;

  /// I rapporti delle revisioni già chiesti, per numero.
  final rapporti = <BigInt, String>{};

  /// Il Mac ha cambiato relay: il Mac salvato aggiornato, da rimettere nel portachiavi.
  void Function(String mac)? suRelay;

  /// Il nucleo ha smesso di rispondere (un errore nel flusso): si può riprovare.
  String? errore;
  List<int>? _segreto;
  String? _mac;

  final _avvisi = StreamController<String>.broadcast();
  final _nuove = StreamController<Attesa>.broadcast();
  final _conversazioni = StreamController<NotiziaApp_Conversazione>.broadcast();

  /// Ogni pagina va alle viste di questo Mac. Il collegamento non conserva
  /// la trascrizione dopo la chiusura della vista.
  Stream<NotiziaApp_Conversazione> get conversazioni => _conversazioni.stream;

  /// Avvisi da mostrare (sessione chiusa, errori del Mac).
  Stream<String> get avvisi => _avvisi.stream;

  /// Attese appena arrivate: banner e vibrazione.
  Stream<Attesa> get nuoveAttese => _nuove.stream;

  /// Dove mandare le notifiche: si passa al nucleo a ogni avvio (il nucleo la ripete a ogni
  /// ricollegamento).
  /// La chiave è di un Mac preciso: si ripete solo a quel Mac, mai a un altro.
  ({String piattaforma, String token, List<int> chiave, String nodo})? _notifiche;

  /// `nodo`: il Mac a cui appartiene la chiave, deciso da chi l'ha preparata. Se non è quello
  /// collegato adesso non si manda e non si tiene.
  void registraNotifiche(String piattaforma, String token, List<int> chiave, String nodo) {
    if (nodo.isEmpty || nodo != nodoDi(_mac ?? '')) return;
    _notifiche = (piattaforma: piattaforma, token: token, chiave: chiave, nodo: nodo);
    if (_flusso != null) nucleo.registraNotifiche(piattaforma, token, chiave);
  }

  /// Acceso (anche se il nucleo deve ancora rispondere).
  bool get attivo => _attivo;
  bool _attivo = false;

  /// Ogni avvio o fermata cambia giro: le risposte di un giro vecchio non contano più.
  int _giro = 0;

  /// La chiusura in corso: un avvio aspetta che finisca, così `scollega` non spegne il nuovo.
  Future<void> _chiusura = Future.value();

  void avvia(List<int> segreto, String mac) {
    if (nodo.isNotEmpty && nodoDi(mac) != nodo) throw ArgumentError('Mac diverso da quello del collegamento');
    final giro = ++_giro;
    _attivo = true;
    _segreto = segreto;
    _mac = mac;
    stato = StatoCollegamento.collegamento;
    errore = null;
    final vecchio = _flusso;
    _flusso = null;
    if (vecchio != null) _chiusura = _chiusura.then((_) => vecchio.cancel());
    _chiusura.then((_) {
      if (giro != _giro) return;
      try {
        _flusso = nucleo
            .collega(segreto, mac)
            .listen(
              (n) {
                if (giro == _giro) applica(n);
              },
              onError: (Object e) {
                if (giro != _giro) return;
                // Mai uno schermo vuoto: si dice che cosa è successo e si offre di riprovare.
                _flusso?.cancel();
                _interrotto('Collegamento interrotto: $e');
              },
              onDone: () {
                if (giro != _giro || stato == StatoCollegamento.revocato) return;
                _interrotto('Collegamento chiuso');
              },
            );
      } catch (e) {
        return _interrotto('Collegamento interrotto: $e');
      }
      final n = _notifiche;
      // Solo nel giro corrente e solo per il Mac di quella chiave.
      if (n != null && giro == _giro && n.nodo == nodoDi(mac)) nucleo.registraNotifiche(n.piattaforma, n.token, n.chiave);
    });
    notifyListeners();
  }

  void _interrotto(String perche) {
    _azzera();
    _flusso = null;
    _attivo = false;
    stato = null;
    errore = perche;
    notifyListeners();
  }

  /// Dopo un errore: riparte con lo stesso Mac.
  void riprova() {
    final s = _segreto, m = _mac;
    if (s != null && m != null) avvia(s, m);
  }

  void _azzera() {
    sessioni = const [];
    sessioniArrivate = false;
    attese = const [];
    atteseArrivate = false;
    schermo = null;
    mockup = const [];
    revisioni = const [];
    risorse = null;
    coordinatore = null;
    progetti = null;
    profili = null;
    voci = const [];
    vociDi = null;
    erroreVoci = null;
    rapporti.clear();
    anteprime = const {};
  }

  // Durante la transizione fra due pagine la vecchia può chiudersi dopo
  // che la nuova ha già chiesto lo schermo dello stesso Mac.
  Object? _pagina;
  void guarda(Object pagina, BigInt id) {
    _pagina = pagina;
    nucleo.guarda(id);
  }

  void smetti(Object pagina) {
    if (_pagina != pagina) return;
    _pagina = null;
    nucleo.smetti();
  }

  Future<void> ferma() {
    ++_giro;
    _attivo = false;
    final f = _flusso;
    _flusso = null;
    stato = null;
    errore = null;
    _azzera();
    notifyListeners();
    _chiusura = _chiusura.then((_) async {
      // Prima il nucleo: in sottofondo il sistema può sospendere l'app da un momento all'altro,
      // e il Mac deve vedere subito il telefono scollegato (per mandargli le notifiche).
      final scollega = nucleo.scollega();
      await f?.cancel();
      await scollega;
    });
    return _chiusura;
  }

  @visibleForTesting
  void applica(NotiziaApp n) {
    // Gli stati del collegamento diversi da «collegato» li decide il telefono, non il Mac.
    if (n is! NotiziaApp_Collegamento || n.stato == StatoCollegamento.collegato) ultimoEvento = adesso();
    switch (n) {
      case NotiziaApp_Collegamento(:final stato, :final diretto, :final messaggio):
        if (stato == StatoCollegamento.revocato) _azzera();
        if (stato == StatoCollegamento.riconnessione) {
          // Il nuovo custode può aver riutilizzato i numeri delle vecchie richieste.
          sessioniArrivate = false;
          atteseArrivate = false;
          attese = const [];
          mockup = const [];
          revisioni = const [];
          rapporti.clear();
          profili = null;
          progetti = null;
          anteprime = const {};
        }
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
        atteseArrivate = true;
      case NotiziaApp_Schermo(:final schermo):
        this.schermo = schermo;
      case NotiziaApp_Avviso(:final testo):
        _avvisi.add(testo);
      case NotiziaApp_Progetti(:final progetti):
        this.progetti = progetti;
      case NotiziaApp_Profili(:final profili):
        this.profili = profili;
      case NotiziaApp_Coordinatore(:final coordinatore):
        this.coordinatore = coordinatore;
      case NotiziaApp_Relay(:final mac):
        // Solo per il Mac collegato adesso: una notizia in ritardo del Mac di prima non conta.
        if (nodoDi(mac) == nodoDi(_mac ?? '')) {
          _mac = mac;
          suRelay?.call(mac);
        }
      case NotiziaApp_Risorse(:final risorse):
        this.risorse = risorse;
      case NotiziaApp_Revisioni(:final revisioni):
        this.revisioni = revisioni;
      case NotiziaApp_Mockup(:final mockup):
        this.mockup = mockup;
      case NotiziaApp_Risposte(:final id, :final voci, :final errore):
        vociDi = id;
        this.voci = voci;
        erroreVoci = errore;
      case NotiziaApp_Conversazione():
        _conversazioni.add(n);
        return;
      case NotiziaApp_Rapporto(:final revisione, :final testo):
        rapporti[revisione] = testo;
      case NotiziaApp_Anteprime(:final anteprime):
        this.anteprime = {for (final a in anteprime) a.id: a};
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
    ++_giro;
    if (_attivo) unawaited(nucleo.scollega());
    _flusso?.cancel();
    _avvisi.close();
    _nuove.close();
    _conversazioni.close();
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
  Attesa_Permesso(:final id, :final sessione, :final strumento, :final dettaglio, :final completo) =>
    '${chiaveAttesa(a)}\u0000$id\u0000$sessione\u0000$strumento\u0000$completo\u0000$dettaglio',
  Attesa_Proposta(:final id, :final sessione, :final testo) => '${chiaveAttesa(a)}\u0000$id\u0000$sessione\u0000$testo',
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
