import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;

import 'src/rust/api.dart' as rust;
import 'src/rust/frb_generated.dart' show RustLib;
import 'src/rust/stato.dart' show Attesa_Permesso;
import 'src/rust/api.dart' show InvitoApp, NotiziaApp, PassoAbbinamento, TastoApp;

export 'src/rust/api.dart'
    show InvitoApp, NotiziaApp, NotiziaApp_Collegamento, NotiziaApp_Sessioni, NotiziaApp_Attese, NotiziaApp_Schermo, NotiziaApp_Avviso, PassoAbbinamento, PassoAbbinamento_Codice, PassoAbbinamento_Fatto, PassoAbbinamento_Errore, TastoApp;
export 'src/rust/cliente.dart' show StatoCollegamento;
export 'src/rust/stato.dart';

/// Carica il nucleo in Rust. Su iOS sta dentro il framework del pod `telefono_frb` (cargokit
/// lo collega lì), non in un `telefono.framework` come si aspetterebbe flutter_rust_bridge.
Future<void> caricaNucleo() => RustLib.init(
      externalLibrary: Platform.isIOS ? ExternalLibrary.open('telefono_frb.framework/telefono_frb') : null,
    );

/// Il nucleo in Rust visto dall'app: un'interfaccia, così le prove usano un nucleo finto.
abstract class Nucleo {
  Uint8List nuovaIdentita();
  String chiavePubblica(List<int> segreto);

  /// Lancia un'eccezione se l'indirizzo non è un invito.
  InvitoApp leggiInvito(String url);
  Stream<PassoAbbinamento> abbina(List<int> segreto, String url, String nome);
  Stream<NotiziaApp> collega(List<int> segreto, String mac);
  Future<void> scollega();

  void apri(String cartella);
  void guarda(BigInt id);
  void smetti();
  void scrivi(BigInt id, String testo);
  void tasto(BigInt id, TastoApp t);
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
}

class NucleoRust implements Nucleo {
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
  Stream<NotiziaApp> collega(List<int> segreto, String mac) => rust.collega(segreto: segreto, mac: mac);
  @override
  Future<void> scollega() => rust.scollega();
  @override
  void apri(String cartella) => rust.apri(cartella: cartella);
  @override
  void guarda(BigInt id) => rust.guarda(id: id);
  @override
  void smetti() => rust.smetti();
  @override
  void scrivi(BigInt id, String testo) => rust.scrivi(id: id, testo: testo);
  @override
  void tasto(BigInt id, TastoApp t) => rust.tasto(id: id, t: t);
  @override
  void consenti(Attesa_Permesso letto) =>
      rust.consenti(richiesta: letto.richiesta, sessione: letto.id, strumento: letto.strumento, dettaglio: letto.dettaglio);
  @override
  void nega(BigInt richiesta) => rust.nega(richiesta: richiesta);
  @override
  void lascia(BigInt richiesta) => rust.lascia(richiesta: richiesta);
  @override
  void rispondiDomanda(BigInt richiesta, List<String> risposte) =>
      rust.rispondiDomanda(richiesta: richiesta, risposte: risposte);
  @override
  void inviaProposta(BigInt proposta) => rust.inviaProposta(proposta: proposta);
  @override
  void scartaProposta(BigInt proposta) => rust.scartaProposta(proposta: proposta);
  @override
  void rispondiApertura(BigInt domanda, bool si) => rust.rispondiApertura(domanda: domanda, si: si);
  @override
  void confermaRevisione(BigInt revisione, bool si) => rust.confermaRevisione(revisione: revisione, si: si);
  @override
  void confermaDiscussione(BigInt discussione, bool si) => rust.confermaDiscussione(discussione: discussione, si: si);
  @override
  void tieniFerma(BigInt id, bool ferma) => rust.tieniFerma(id: id, ferma: ferma);
  @override
  void scorri(BigInt id, int righe) => rust.scorri(id: id, righe: righe);
}
