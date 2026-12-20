import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;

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
  @override
  void anteprime() => rust.anteprime();
  @override
  void cerca(String testo) => rust.cerca(testo: testo);
  @override
  void chiediProfili() => rust.chiediProfili();
  @override
  void apriProfilo(String cartella, String profilo) => rust.apriProfilo(cartella: cartella, profilo: profilo);
  @override
  void apriLocale(String cartella, String modello) => rust.apriLocale(cartella: cartella, modello: modello);
  @override
  void riprendi(BigInt id) => rust.riprendi(id: id);
  @override
  void scegliCoordinatore(String modo, bool voce) => rust.scegliCoordinatore(modo: modo, voce: voce);
  @override
  void ultimeRisposte(BigInt id) => rust.ultimeRisposte(id: id);
  @override
  void rapporto(BigInt revisione) => rust.rapporto(revisione: revisione);
  @override
  void rispondiMockup(BigInt mockup, String esito, String variante, String commento) =>
      rust.rispondiMockup(mockup: mockup, esito: esito, variante: variante, commento: commento);
  @override
  Future<String> apriMockup(BigInt mockup, int variante) => rust.apriMockup(mockup: mockup, variante: variante);
  @override
  void chiudiMockup() => rust.chiudiMockup();
  @override
  String impostaRelay(String mac, String relay) => rust.impostaRelay(mac: mac, relay: relay);
  @override
  String relayDelMac(String mac) => rust.relayDelMac(mac: mac);
  @override
  Uint8List nuovaChiaveNotifiche() => rust.nuovaChiaveNotifiche();
  @override
  void registraNotifiche(String piattaforma, String token, List<int> chiave) =>
      rust.registraNotifiche(piattaforma: piattaforma, token: token, chiave: chiave);
  @override
  NotificaApp apriNotifica(List<int> chiave, String blob) => rust.apriNotifica(chiave: chiave, blob: blob);
}
