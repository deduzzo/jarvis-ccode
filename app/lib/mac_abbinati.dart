import 'dart:async';

import 'package:flutter/foundation.dart';

import 'collegamento.dart';
import 'custodia.dart';
import 'notifiche.dart';
import 'nucleo.dart';
import 'riquadro.dart';

/// Un cliente per chiave pubblica. Il filtro appartiene alla schermata e non
/// partecipa al ciclo di vita dei collegamenti, alle notifiche o al riquadro.
class MacAbbinati {
  MacAbbinati(this.nucleo, this.custodia, this.notifiche, this.riquadro);

  final Nucleo nucleo;
  final Custodia custodia;
  final Notifiche notifiche;
  final Riquadro riquadro;
  final _salvati = <String, MacSalvato>{};
  final _clienti = <String, Collegamento>{};
  final _conteggi = <String, int>{};
  int? _totale;
  int _giro = 0;

  List<Collegamento> get tutti => _clienti.values.toList();
  bool get attivi => _clienti.values.any((c) => c.attivo);
  String? get primo => _salvati.values.firstOrNull?.mac;
  String? salvato(String? nodo) => _salvati[nodo]?.mac ?? primo;
  bool contiene(Collegamento c) => _clienti[c.nodo] == c;

  /// I relay di due Mac possono cambiare nello stesso istante. Ogni scrittura
  /// parte dall'elenco lasciato dalla precedente, anche se quella è fallita.
  Future<void> _coda = Future.value();
  Future<T> _inOrdine<T>(Future<T> Function() azione) {
    final esito = _coda.then((_) => azione());
    _coda = esito.then<void>((_) {}, onError: (Object _) {});
    return esito;
  }

  Future<void> carica() async {
    final ultimo = await custodia.mac();
    final elenco = await custodia.macs();
    for (final m in elenco) {
      _salvati[m.nodo] = m;
    }
    // Migrazione del vecchio abbinamento singolo. Una chiave già assegnata
    // nell'elenco non può essere quella di un altro Mac.
    if (ultimo != null && !_salvati.containsKey(nodoDi(ultimo))) {
      Uint8List? vecchia;
      try {
        final k = await notifiche.chiave();
        if (k != null && k.length == 32 && !elenco.any((m) => listEquals(m.chiave, k))) vecchia = k;
      } catch (_) {}
      await aggiorna(ultimo, chiave: vecchia);
    }
    _sincronizza();
  }

  void _sincronizza() {
    final nomi = _salvati.values.map((m) => macSalvato(m.mac)).toList();
    for (final (i, nodo) in _salvati.keys.indexed) {
      final c = _clienti.putIfAbsent(nodo, () {
        final nuovo = Collegamento(nucleo.perMac(nodo), nodo: nodo);
        nuovo.suRelay = (mac) async {
          try {
            await aggiorna(mac, da: nuovo);
          } catch (_) {
            // Al prossimo avvio si riparte dal relay di prima.
          }
        };
        nuovo.addListener(() => _conta(nuovo));
        return nuovo;
      });
      final m = nomi[i];
      final omonimo = nomi.where((x) => x.nome == m.nome).length > 1;
      c.indice = i;
      c.nomeMac = nomi.length == 1 ? null : (omonimo ? '${m.nome} · ${m.chiave}' : m.nome);
    }
  }

  Future<void> aggiorna(String mac, {Collegamento? da, Uint8List? chiave}) => _inOrdine(() async {
    final nodo = nodoDi(mac);
    if (da != null && _clienti[nodo] != da) return;
    final m = _salvati[nodo]?.conMac(mac) ?? MacSalvato(mac, chiave);
    await custodia.salvaMacs({..._salvati, nodo: m}.values.toList());
    _salvati[nodo] = m;
    _sincronizza();
  });

  String relay(Collegamento c) {
    try {
      return c.nucleo.relayDelMac(_salvati[c.nodo]!.mac);
    } catch (_) {
      return '';
    }
  }

  String conRelay(Collegamento c, String relay) => c.nucleo.impostaRelay(_salvati[c.nodo]!.mac, relay);

  void avvia(Uint8List segreto, {String? riavvia}) {
    for (final c in _clienti.values) {
      if (c.nodo == riavvia && c.attivo) unawaited(c.ferma());
      if (!c.attivo) c.avvia(segreto, _salvati[c.nodo]!.mac);
    }
    if (_clienti.isNotEmpty) unawaited(_preparaNotifiche(++_giro));
  }

  void ferma() {
    ++_giro;
    for (final c in _clienti.values) {
      if (c.attivo) unawaited(c.ferma());
    }
  }

  void dispose() {
    ++_giro;
    for (final c in _clienti.values) {
      c.dispose();
    }
    _clienti.clear();
  }

  /// L'estensione iOS e il servizio Android leggono le chiavi una dopo l'altra.
  Future<bool> _chiaviAlNativo() async {
    final tutte = Uint8List.fromList([for (final m in _salvati.values) ...?m.chiave]);
    if (listEquals(await notifiche.chiave(), tutte)) return true;
    await notifiche.salvaChiave(tutte);
    return listEquals(await notifiche.chiave(), tutte);
  }

  Future<void> _preparaNotifiche(int giro) async {
    try {
      final salvate = await _inOrdine(() async {
        if (giro != _giro) return false;
        if (_salvati.values.any((m) => m.chiave == null)) {
          final elenco = [for (final m in _salvati.values) m.chiave == null ? m.conChiave(nucleo.nuovaChiaveNotifiche()) : m];
          await custodia.salvaMacs(elenco);
          for (final m in elenco) {
            _salvati[m.nodo] = m;
          }
        }
        return _chiaviAlNativo();
      });
      if (!salvate || giro != _giro || !await notifiche.chiediPermesso() || giro != _giro) return;
      final t = await notifiche.token();
      if (t == null || giro != _giro) return;
      for (final m in _salvati.values) {
        _clienti[m.nodo]?.registraNotifiche(t.piattaforma, t.token, m.chiave!, m.nodo);
      }
    } catch (_) {
      // Il portachiavi o le notifiche non disponibili non fermano le sessioni.
    }
  }

  /// Solo la chiave che apre il messaggio decide dove rispondere.
  Future<(Collegamento, NotificaApp)?> apriNotifica(String blob) async {
    // All'avvio possono essere ancora in corso la migrazione o una scrittura
    // delle chiavi. Il token del servizio push invece può arrivare più tardi.
    await _coda;
    for (final m in _salvati.values) {
      final k = m.chiave;
      if (k == null) continue;
      try {
        return (_clienti[m.nodo]!, nucleo.apriNotifica(k, blob));
      } catch (_) {}
    }
    return null;
  }

  /// Resta l'ultimo conteggio noto di ogni Mac anche mentre si ricollega.
  void _conta(Collegamento c) {
    if (c.stato == StatoCollegamento.revocato) {
      _conteggi.remove(c.nodo);
    } else if (c.stato == StatoCollegamento.collegato && c.atteseArrivate) {
      _conteggi[c.nodo] = c.attese.length + c.mockup.length;
    } else {
      return;
    }
    _aggiornaRiquadro();
  }

  void _aggiornaRiquadro() {
    final n = _conteggi.values.fold(0, (a, b) => a + b);
    if (_totale == n) return;
    _totale = n;
    unawaited(riquadro.attese(n));
  }

  /// Restituisce se anche il servizio nativo ha tolto la chiave.
  Future<bool> dimentica(Collegamento c) => _inOrdine(() async {
    if (!contiene(c)) return true;
    final altri = Map.of(_salvati)..remove(c.nodo);
    if (nodoDi(await custodia.mac() ?? '') == c.nodo) await custodia.dimentica();
    await custodia.salvaMacs(altri.values.toList());
    _salvati.remove(c.nodo);
    _clienti.remove(c.nodo);
    c.dispose();
    _conteggi.remove(c.nodo);
    _aggiornaRiquadro();
    _sincronizza();
    try {
      return await _chiaviAlNativo();
    } catch (_) {
      return false;
    }
  });
}
