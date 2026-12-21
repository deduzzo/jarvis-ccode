import 'dart:async';
import 'dart:typed_data';

import 'package:jarvis_ccode/custodia.dart';
import 'package:jarvis_ccode/dettatura.dart';
import 'package:jarvis_ccode/lettore.dart';
import 'package:jarvis_ccode/notifiche.dart';
import 'package:jarvis_ccode/riquadro.dart';
import 'package:jarvis_ccode/nucleo.dart';
import 'package:jarvis_ccode/sblocco.dart';

const macProva = '{"v":1,"nodo":"0123456789abcdef","relay":null,"ind":[],"invito":"","nome":"Mac di casa","n0":false}';

const urlAltro = 'jarvisccode://abbina?v=1&nodo=fff&invito=zzz&nome=Estraneo';

const urlProva = 'jarvisccode://abbina?v=1&nodo=abc&invito=xyz&nome=Mac%20di%20prova';

class BiometriaFinta implements Biometria {
  BiometriaFinta({this.disponibile = true, this.risposta = true});

  bool disponibile;
  bool risposta;
  final motivi = <String>[];

  /// Se c'è, la risposta arriva solo quando la prova la completa.
  Completer<bool>? sospesa;

  @override
  Future<bool> puo() async => disponibile;

  @override
  Future<bool> chiedi(String motivo) async {
    motivi.add(motivo);
    final s = sospesa;
    if (s != null) return s.future;
    return risposta;
  }
}

class CustodiaFinta implements Custodia {
  CustodiaFinta({this.macSalvato});

  Uint8List? s;
  String? macSalvato;

  /// Un portachiavi che non risponde (bloccato, guasto).
  bool rotta = false;

  @override
  Future<Uint8List?> segreto() async {
    if (rotta) throw Exception('portachiavi bloccato');
    return s;
  }
  @override
  Future<void> salvaSegreto(Uint8List x) async => s = x;
  @override
  Future<String?> mac() async => macSalvato;
  @override
  Future<void> salvaMac(String m) async => macSalvato = m;
  @override
  Future<void> dimentica() async => macSalvato = null;

  int passi = 0;
  @override
  Future<int> scalaConversazione() async => passi;
  @override
  Future<void> salvaScalaConversazione(int valore) async => passi = valore;

  String? scelto;
  @override
  Future<String?> filtro() async => scelto;
  @override
  Future<void> salvaFiltro(String? nodo) async => scelto = nodo;

  List<MacSalvato> elenco = [];
  @override
  Future<List<MacSalvato>> macs() async => List.of(elenco);
  @override
  Future<void> salvaMacs(List<MacSalvato> m) async => elenco = List.of(m);
}

/// Un nucleo che registra le chiamate e lascia alle prove i flussi.
class NucleoFinto implements Nucleo {
  final clienti = <String, NucleoFinto>{};
  @override
  NucleoFinto perMac(String nodo) => clienti.putIfAbsent(nodo, () => clienti.isEmpty ? this : NucleoFinto());

  final chiamate = <String>[];
  final prompt = <String?>[];
  final passi = StreamController<PassoAbbinamento>.broadcast();
  final notizie = StreamController<NotiziaApp>.broadcast();

  @override
  Uint8List nuovaIdentita() => Uint8List(32);
  @override
  String chiavePubblica(List<int> segreto) => 'ab' * 32;
  @override
  InvitoApp leggiInvito(String url) {
    if (!url.startsWith('jarvisccode://abbina')) throw Exception('non è un invito di Jarvis CCode');
    return const InvitoApp(nome: 'Mac di prova', nodoBreve: 'abc', relay: null, diretti: 1);
  }

  @override
  Stream<PassoAbbinamento> abbina(List<int> segreto, String url, String nome) {
    chiamate.add('abbina($url,$nome)');
    return passi.stream;
  }

  @override
  void annullaAbbinamento() => chiamate.add('annullaAbbinamento');

  /// Se c'è, `collega` dà questo flusso al posto delle notizie.
  Stream<NotiziaApp>? flussoCollega;

  @override
  Stream<NotiziaApp> collega(List<int> segreto, String mac) {
    chiamate.add('collega($mac)');
    return flussoCollega ?? notizie.stream;
  }

  @override
  Future<void> scollega() async => chiamate.add('scollega');
  @override
  void apri(String cartella) => chiamate.add('apri($cartella)');
  @override
  void guarda(BigInt id) => chiamate.add('guarda($id)');
  @override
  void smetti() => chiamate.add('smetti');
  @override
  void scrivi(BigInt id, String testo, {String? prompt}) {
    this.prompt.add(prompt);
    chiamate.add('scrivi($id,$testo)');
  }
  @override
  void tasto(BigInt id, TastoApp t, {String? prompt}) {
    this.prompt.add(prompt);
    chiamate.add('tasto($id,${t.name})');
  }
  @override
  void consenti(Attesa_Permesso letto) => chiamate.add('consenti(${letto.richiesta})');
  @override
  void nega(BigInt richiesta) => chiamate.add('nega($richiesta)');
  @override
  void lascia(BigInt richiesta) => chiamate.add('lascia($richiesta)');
  @override
  void rispondiDomanda(BigInt richiesta, List<String> risposte) => chiamate.add('rispondi($richiesta,${risposte.join("|")})');
  @override
  void inviaProposta(BigInt proposta) => chiamate.add('invia($proposta)');
  @override
  void scartaProposta(BigInt proposta) => chiamate.add('scarta($proposta)');
  @override
  void rispondiApertura(BigInt domanda, bool si) => chiamate.add('apertura($domanda,$si)');
  @override
  void confermaRevisione(BigInt revisione, bool si) => chiamate.add('revisione($revisione,$si)');
  @override
  void confermaDiscussione(BigInt discussione, bool si) => chiamate.add('discussione($discussione,$si)');
  @override
  void tieniFerma(BigInt id, bool ferma) => chiamate.add('ferma($id,$ferma)');
  @override
  void scorri(BigInt id, int righe) => chiamate.add('scorri($id,$righe)');
  @override
  void anteprime() => chiamate.add('anteprime');
  @override
  void cerca(String testo) => chiamate.add('cerca($testo)');
  @override
  void chiediProfili() => chiamate.add('profili');
  @override
  void apriProfilo(String cartella, String profilo) => chiamate.add('apriProfilo($cartella,$profilo)');
  @override
  void apriLocale(String cartella, String modello) => chiamate.add('apriLocale($cartella,$modello)');
  @override
  void riprendi(BigInt id) => chiamate.add('riprendi($id)');
  @override
  void scegliCoordinatore(String modo, bool voce) => chiamate.add('coordinatore($modo,$voce)');
  @override
  void ultimeRisposte(BigInt id) => chiamate.add('risposte($id)');
  @override
  void conversazione(BigInt id, {String? prima, String? versione}) => chiamate.add('conversazione($id,$prima,$versione)');
  @override
  void rapporto(BigInt revisione) => chiamate.add('rapporto($revisione)');
  @override
  void rispondiMockup(BigInt mockup, String esito, String variante, String commento) =>
      chiamate.add('mockup($mockup,$esito,$variante,$commento)');
  @override
  Future<String> apriMockup(BigInt mockup, int variante) async {
    chiamate.add('apriMockup($mockup,$variante)');
    return 'http://127.0.0.1:1/__jc/prova';
  }

  @override
  void chiudiMockup() => chiamate.add('chiudiMockup');
  @override
  String impostaRelay(String mac, String relay) {
    if (relay.isNotEmpty && !relay.startsWith('https://')) throw Exception('il relay deve essere https');
    chiamate.add('relay($relay)');
    return mac.replaceFirst('"relay":null', '"relay":"$relay"');
  }

  @override
  String relayDelMac(String mac) => RegExp(r'"relay":"([^"]*)"').firstMatch(mac)?.group(1) ?? '';
  int _chiavi = 0;
  @override
  Uint8List nuovaChiaveNotifiche() => Uint8List.fromList(List.filled(32, 7 + _chiavi++));
  @override
  void registraNotifiche(String piattaforma, String token, List<int> chiave) {
    chiamate.add('registra($piattaforma,$token)');
    chiaviRegistrate.add(chiave.first);
  }

  /// Il primo byte di ogni chiave registrata, in ordine.
  final chiaviRegistrate = <int>[];

  /// Le notifiche «cifrate» delle prove: il blob è una chiave di questa mappa.
  final notificheFinte = <String, NotificaApp>{};
  /// Se un blob è qui, si apre solo con questa chiave (come la notifica di un Mac preciso).
  final chiaviFinte = <String, List<int>>{};

  @override
  NotificaApp apriNotifica(List<int> chiave, String blob) {
    final n = notificheFinte[blob];
    final k = chiaviFinte[blob];
    if (n == null || (k != null && k.join(',') != chiave.join(','))) throw Exception('notifica illeggibile');
    return n;
  }
}

SessioneApp sessioneProva(int id, String nome,
        {String uuid = 'uuid-prova', String sintesi = 'in_produzione', bool standby = false, String compito = 'Scrive i test', int? contestoPct, int? bloccataMin}) =>
    SessioneApp(
      id: BigInt.from(id),
      uuid: standby ? '' : uuid,
      nome: nome,
      cartella: '/Users/prova/$nome',
      sintesi: sintesi,
      tipo: 'claude',
      compito: compito,
      attivita: 'legge i file',
      consiglio: '',
      tag: const ['rust'],
      agenti: 1,
      cpu: 3.5,
      memoriaMb: 120,
      inPila: false,
      inStandby: standby,
      appesi: 0,
      docker: false,
      contestoPct: contestoPct,
      bloccataMin: bloccataMin,
    );

/// Una voce finta: ricorda che cosa ha letto.
class LettoreFinto implements Lettore {
  final letti = <String>[];
  @override
  Future<void> leggi(String testo) async => letti.add(testo);
  @override
  Future<void> ferma() async {}
}

/// Una dettatura comandata dalla prova: `parla` manda il testo riconosciuto.
class DettaturaFinta implements Dettatura {
  bool pronta = true;
  void Function(String, bool)? _suTesto;
  bool get inAscolto => _suTesto != null;

  @override
  Future<bool> disponibile() async => pronta;
  @override
  Future<void> ascolta(void Function(String testo, bool finale) suTesto) async => _suTesto = suTesto;
  @override
  Future<void> ferma() async => _suTesto = null;

  void parla(String testo, {bool finale = false}) {
    _suTesto?.call(testo, finale);
    if (finale) _suTesto = null;
  }
}

class NotificheFinte implements Notifiche {
  Uint8List? k;
  bool permesso = true;
  int richiestePermesso = 0;
  int pulite = 0;
  RispostaNotifica? primo;
  final tocchi = StreamController<RispostaNotifica>.broadcast();

  @override
  Future<bool> chiediPermesso() async {
    richiestePermesso++;
    return permesso;
  }

  @override
  Future<({String piattaforma, String token})?> token() async {
    final s = tokenSospeso;
    if (s != null) await s.future;
    return (piattaforma: 'apns', token: 'tok');
  }

  /// Se c'è, il token arriva solo quando la prova lo completa.
  Completer<void>? tokenSospeso;
  @override
  Future<String?> problema() async => null;
  @override
  Future<void> salvaChiave(Uint8List x) async => k = x;
  @override
  Future<Uint8List?> chiave() async => k;
  @override
  Stream<RispostaNotifica> get risposte => tocchi.stream;
  @override
  Future<RispostaNotifica?> iniziale() async => primo;
  @override
  Future<void> pulisci() async => pulite++;
}

/// Il riquadro finto: ricorda i numeri ricevuti.
class RiquadroFinto implements Riquadro {
  final numeri = <int>[];
  @override
  Future<void> attese(int n) async => numeri.add(n);
}
