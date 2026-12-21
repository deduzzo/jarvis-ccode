import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;

import 'custodia.dart' show nodoDi;
import 'src/rust/api.dart' as rust;
import 'src/rust/frb_generated.dart' show RustLib;
import 'src/rust/stato.dart' show Attesa_Permesso;
import 'src/rust/api.dart' show InvitoApp, NotificaApp, NotiziaApp, PassoAbbinamento, TastoApp;

export 'src/rust/api.dart'
    show
        InvitoApp,
        NotificaApp,
        NotiziaApp,
        NotiziaApp_Collegamento,
        NotiziaApp_Sessioni,
        NotiziaApp_Attese,
        NotiziaApp_Schermo,
        NotiziaApp_Avviso,
        NotiziaApp_Progetti,
        NotiziaApp_Profili,
        NotiziaApp_Coordinatore,
        NotiziaApp_Relay,
        NotiziaApp_Risorse,
        NotiziaApp_Revisioni,
        NotiziaApp_Mockup,
        NotiziaApp_Risposte,
        NotiziaApp_Conversazione,
        NotiziaApp_Rapporto,
        NotiziaApp_Anteprime,
        PassoAbbinamento,
        PassoAbbinamento_Codice,
        PassoAbbinamento_Fatto,
        PassoAbbinamento_Errore,
        TastoApp;
export 'src/rust/cliente.dart' show StatoCollegamento;
export 'src/rust/stato.dart';

/// Carica il nucleo in Rust. Su iOS sta dentro il framework del pod `telefono_frb` (cargokit
/// lo collega lì), non in un `telefono.framework` come si aspetterebbe flutter_rust_bridge.
Future<void> caricaNucleo() => RustLib.init(
      externalLibrary: Platform.isIOS ? ExternalLibrary.open('telefono_frb.framework/telefono_frb') : null,
    );

/// Il nucleo in Rust visto dall'app: un'interfaccia, così le prove usano un nucleo finto.
abstract class Nucleo {
  /// Un cliente indipendente, riservato al Mac con questa chiave pubblica.
  Nucleo perMac(String nodo);

  Uint8List nuovaIdentita();
  String chiavePubblica(List<int> segreto);

  /// Lancia un'eccezione se l'indirizzo non è un invito.
  InvitoApp leggiInvito(String url);
  Stream<PassoAbbinamento> abbina(List<int> segreto, String url, String nome);

  /// Ferma l'abbinamento in corso (la schermata si chiude con la X).
  void annullaAbbinamento();
  Stream<NotiziaApp> collega(List<int> segreto, String mac);
  Future<void> scollega();

  void apri(String cartella);
  void guarda(BigInt id);
  void smetti();
  /// La conversazione manda l'UUID del prompt sia sul testo sia sull'Invio.
  /// Nel terminale, che permette di rispondere ai dialoghi, resta assente.
  void scrivi(BigInt id, String testo, {String? prompt});
  void tasto(BigInt id, TastoApp t, {String? prompt});
  /// Consente il permesso letto: il Mac lo accetta solo se ha ancora quel contenuto.
  void consenti(Attesa_Permesso letto);
  void nega(BigInt richiesta);
  void lascia(BigInt richiesta);
  void rispondiDomanda(BigInt richiesta, List<String> risposte);
  void inviaProposta(BigInt proposta);
  void scartaProposta(BigInt proposta);
  void rispondiApertura(BigInt domanda, bool si);
  void confermaRevisione(BigInt revisione, bool si);
  void confermaDiscussione(BigInt discussione, bool si);
  void tieniFerma(BigInt id, bool ferma);
  void scorri(BigInt id, int righe);

  /// Le anteprime degli schermi di tutte le sessioni (il mosaico): risponde con
  /// `NotiziaApp_Anteprime`.
  void anteprime();

  /// Cerca fra i progetti del Mac: risponde con `NotiziaApp_Progetti`.
  void cerca(String testo);

  /// Chiede profili e modelli: risponde con `NotiziaApp_Profili`.
  void chiediProfili();
  void apriProfilo(String cartella, String profilo);
  void apriLocale(String cartella, String modello);

  /// Riporta una sessione dalla pila o dallo standby.
  void riprendi(BigInt id);

  /// `claude`, `codex` o `nessuno`.
  void scegliCoordinatore(String modo, bool voce);

  /// Le ultime voci della chat del coordinatore: risponde con `NotiziaApp_Risposte`.
  void ultimeRisposte(BigInt id);

  /// Senza cursore legge i messaggi più recenti. Se la versione è già nota
  /// il Mac risponde solo dopo un cambiamento.
  void conversazione(BigInt id, {String? prima, String? versione});

  /// Il testo del rapporto di una revisione pronta: risponde con `NotiziaApp_Rapporto`.
  void rapporto(BigInt revisione);

  /// `approvato` o `modifica` (con commento) per una variante, oppure `rimandato`.
  void rispondiMockup(BigInt mockup, String esito, String variante, String commento);

  /// L'indirizzo locale da aprire nella vista web per una variante di un mockup.
  Future<String> apriMockup(BigInt mockup, int variante);
  void chiudiMockup();

  /// Il Mac salvato con il relay scelto (vuoto: invariato); lancia un'eccezione se non è valido.
  String impostaRelay(String mac, String relay);

  /// Il relay del Mac salvato (vuoto: nessuno).
  String relayDelMac(String mac);

  Uint8List nuovaChiaveNotifiche();

  /// Dove mandare le notifiche e con che chiave cifrarle: il nucleo lo ripete a ogni collegamento.
  void registraNotifiche(String piattaforma, String token, List<int> chiave);

  /// Decifra una notifica; lancia un'eccezione se la chiave non è quella giusta.
  NotificaApp apriNotifica(List<int> chiave, String blob);
}

class NucleoRust implements Nucleo {
  NucleoRust() : _nodo = null;
  NucleoRust._(this._nodo);

  final String? _nodo;
  late final _cliente = rust.ClienteApp.nuovo();

  @override
  Nucleo perMac(String nodo) => NucleoRust._(nodo);

  @override
  Uint8List nuovaIdentita() => rust.nuovaIdentita();
  @override
  String chiavePubblica(List<int> segreto) => rust.chiavePubblica(segreto: segreto);
  @override
  InvitoApp leggiInvito(String url) => rust.leggiInvito(url: url);
  @override
  Stream<PassoAbbinamento> abbina(List<int> segreto, String url, String nome) =>
      rust.abbina(segreto: segreto, url: url, nomeTelefono: nome);
  @override
  void annullaAbbinamento() => rust.annullaAbbinamento();
  @override
  Stream<NotiziaApp> collega(List<int> segreto, String mac) {
    if (_nodo != null && nodoDi(mac) != _nodo) {
      return Stream.error(StateError('Il Mac non corrisponde al collegamento'));
    }
    try {
      return _cliente.collega(segreto: segreto, mac: mac);
    } catch (e, stack) {
      return Stream.error(e, stack);
    }
  }

  @override
  Future<void> scollega() async => _cliente.scollega();
  @override
  void apri(String cartella) => _cliente.apri(cartella: cartella);
  @override
  void guarda(BigInt id) => _cliente.guarda(id: id);
  @override
  void smetti() => _cliente.smetti();
  @override
  void scrivi(BigInt id, String testo, {String? prompt}) => _cliente.scrivi(id: id, testo: testo, prompt: prompt);
  @override
  void tasto(BigInt id, TastoApp t, {String? prompt}) => _cliente.tasto(id: id, t: t, prompt: prompt);
  @override
  void consenti(Attesa_Permesso letto) =>
      _cliente.consenti(richiesta: letto.richiesta, sessione: letto.id, strumento: letto.strumento, dettaglio: letto.dettaglio);
  @override
  void nega(BigInt richiesta) => _cliente.nega(richiesta: richiesta);
  @override
  void lascia(BigInt richiesta) => _cliente.lascia(richiesta: richiesta);
  @override
  void rispondiDomanda(BigInt richiesta, List<String> risposte) =>
      _cliente.rispondiDomanda(richiesta: richiesta, risposte: risposte);
  @override
  void inviaProposta(BigInt proposta) => _cliente.inviaProposta(proposta: proposta);
  @override
  void scartaProposta(BigInt proposta) => _cliente.scartaProposta(proposta: proposta);
  @override
  void rispondiApertura(BigInt domanda, bool si) => _cliente.rispondiApertura(domanda: domanda, si: si);
  @override
  void confermaRevisione(BigInt revisione, bool si) => _cliente.confermaRevisione(revisione: revisione, si: si);
  @override
  void confermaDiscussione(BigInt discussione, bool si) => _cliente.confermaDiscussione(discussione: discussione, si: si);
  @override
  void tieniFerma(BigInt id, bool ferma) => _cliente.tieniFerma(id: id, ferma: ferma);
  @override
  void scorri(BigInt id, int righe) => _cliente.scorri(id: id, righe: righe);
  @override
  void anteprime() => _cliente.anteprime();
  @override
  void cerca(String testo) => _cliente.cerca(testo: testo);
  @override
  void chiediProfili() => _cliente.chiediProfili();
  @override
  void apriProfilo(String cartella, String profilo) => _cliente.apriProfilo(cartella: cartella, profilo: profilo);
  @override
  void apriLocale(String cartella, String modello) => _cliente.apriLocale(cartella: cartella, modello: modello);
  @override
  void riprendi(BigInt id) => _cliente.riprendi(id: id);
  @override
  void scegliCoordinatore(String modo, bool voce) => _cliente.scegliCoordinatore(modo: modo, voce: voce);
  @override
  void ultimeRisposte(BigInt id) => _cliente.ultimeRisposte(id: id);
  @override
  void conversazione(BigInt id, {String? prima, String? versione}) =>
      _cliente.conversazione(id: id, prima: prima, versione: versione);
  @override
  void rapporto(BigInt revisione) => _cliente.rapporto(revisione: revisione);
  @override
  void rispondiMockup(BigInt mockup, String esito, String variante, String commento) =>
      _cliente.rispondiMockup(mockup: mockup, esito: esito, variante: variante, commento: commento);
  @override
  Future<String> apriMockup(BigInt mockup, int variante) => _cliente.apriMockup(mockup: mockup, variante: variante);
  @override
  void chiudiMockup() => _cliente.chiudiMockup();
  @override
  String impostaRelay(String mac, String relay) => rust.impostaRelay(mac: mac, relay: relay);
  @override
  String relayDelMac(String mac) => rust.relayDelMac(mac: mac);
  @override
  Uint8List nuovaChiaveNotifiche() => rust.nuovaChiaveNotifiche();
  @override
  void registraNotifiche(String piattaforma, String token, List<int> chiave) =>
      _cliente.registraNotifiche(piattaforma: piattaforma, token: token, chiave: chiave);
  @override
  NotificaApp apriNotifica(List<int> chiave, String blob) => rust.apriNotifica(chiave: chiave, blob: blob);
}
