import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart' show AnyhowException;
import 'package:mobile_scanner/mobile_scanner.dart';

import '../custodia.dart';
import '../main.dart' show nomeTelefonoPredefinito;
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';

/// `conferma`: avviso e biometria per aggiungere un Mac; scanner fermo e campo bloccato.
enum _Fase { pronto, conferma, inAttesa, codice, fatto }

/// Abbina il telefono al Mac: QR con la fotocamera o indirizzo incollato, poi il codice da
/// confermare sul Mac.
class SchermataAbbina extends StatefulWidget {
  const SchermataAbbina({
    super.key,
    required this.nucleo,
    required this.custodia,
    required this.sblocco,
    required this.segreto,
    required this.onAbbinato,
    this.iniziale,
    this.fotocamera = true,
    this.onAnnulla,
    this.macAttuale,
    this.onProva,
  });

  final Nucleo nucleo;
  final Custodia custodia;
  final Sblocco sblocco;

  /// Il Mac già abbinato (JSON del nucleo): aggiungerne un altro chiede conferma e biometria.
  final String? macAttuale;
  final Uint8List segreto;
  final String? iniziale;
  final bool fotocamera;
  final Future<void> Function(String mac) onAbbinato;

  /// Già abbinato a un Mac: si può tornare indietro.
  final VoidCallback? onAnnulla;

  /// «Prova senza Mac»: l'app con un Mac finto, senza abbinare niente.
  final VoidCallback? onProva;

  @override
  State<SchermataAbbina> createState() => _SchermataAbbinaState();
}

/// Nome e inizio della chiave del Mac salvato.
({String nome, String chiave}) macSalvato(String json) {
  try {
    final m = jsonDecode(json) as Map<String, dynamic>;
    final nodo = (m['nodo'] as String?) ?? '';
    final nome = (m['nome'] as String?) ?? '';
    return (nome: nome.isEmpty ? 'Mac' : nome, chiave: nodo.length > 10 ? nodo.substring(0, 10) : nodo);
  } catch (_) {
    return (nome: 'Mac', chiave: '?');
  }
}

String codiceLeggibile(String c) => c.length == 6 ? '${c.substring(0, 3)} ${c.substring(3)}' : c;

class _SchermataAbbinaState extends State<SchermataAbbina> {
  final _indirizzo = TextEditingController();
  // Solo QR, a risoluzione piena: un QR fitto a 640×480 non si legge.
  final _scanner = MobileScannerController(formats: const [BarcodeFormat.qrCode], cameraResolution: const Size(1920, 1080));
  final _nome = TextEditingController(text: nomeTelefonoPredefinito());
  InvitoApp? _invito;
  String? _errore;
  String? _codice;
  _Fase _fase = _Fase.pronto;
  StreamSubscription<PassoAbbinamento>? _passi;

  @override
  void initState() {
    super.initState();
    if (widget.iniziale != null) {
      _indirizzo.text = widget.iniziale!;
      _leggi(widget.iniziale!);
    }
  }

  @override
  void dispose() {
    // Chiusa a metà (la X durante il codice): il tentativo nel nucleo si ferma davvero.
    if (_fase == _Fase.inAttesa || _fase == _Fase.codice) widget.nucleo.annullaAbbinamento();
    _passi?.cancel();
    _indirizzo.dispose();
    _scanner.dispose();
    _nome.dispose();
    super.dispose();
  }

  void _leggi(String url) {
    url = url.trim();
    setState(() {
      if (url.isEmpty) {
        _invito = null;
        _errore = null;
        return;
      }
      try {
        _invito = widget.nucleo.leggiInvito(url);
        _errore = null;
      } catch (e) {
        _invito = null;
        _errore = _pulito(e);
      }
    });
  }

  String _pulito(Object e) {
    if (e is AnyhowException) return e.message;
    final s = e.toString();
    return s.startsWith('Exception: ') ? s.substring(11) : s;
  }

  void _letto(BarcodeCapture c) {
    if (_fase != _Fase.pronto) return;
    for (final b in c.barcodes) {
      final v = b.rawValue;
      if (v != null && v.startsWith('jarvisccode://abbina') && v != _indirizzo.text) {
        _indirizzo.text = v;
        _leggi(v);
      }
    }
  }

  /// Con un Mac già abbinato: avviso con i due Mac (nome e chiave), poi la biometria.
  Future<bool> _confermaAggiunta(InvitoApp nuovo) async {
    final attuale = macSalvato(widget.macAttuale!);
    final si = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: const Color(0xFF141926),
        title: const Text('Abbinare un altro Mac?'),
        content: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Text('Il telefono resta abbinato anche al Mac di adesso: passi dall\'uno all\'altro dal menu. Controlla la chiave sul Mac.',
              style: TextStyle(color: Colori.tenue)),
          const SizedBox(height: 16),
          Text('Attuale: ${attuale.nome}'),
          Text('chiave ${attuale.chiave}…', style: const TextStyle(fontFamily: 'monospace', fontFamilyFallback: ['Menlo'], color: Colori.tenue)),
          const SizedBox(height: 10),
          Text('Nuovo: ${nuovo.nome}', style: const TextStyle(color: Colori.ambra)),
          Text('chiave ${nuovo.nodoBreve}…', style: const TextStyle(fontFamily: 'monospace', fontFamilyFallback: ['Menlo'], color: Colori.ambra)),
        ]),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Annulla')),
          TextButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Abbina', style: TextStyle(color: Colori.ambra))),
        ],
      ),
    );
    if (si != true) return false;
    return widget.sblocco.conferma('Abbina un altro Mac: ${nuovo.nome}');
  }

  Future<void> _abbina() async {
    // L'indirizzo approvato è questo: non quello che il campo avrà dopo la conferma.
    final url = _indirizzo.text.trim();
    final invito = _invito;
    if (invito == null) return;
    if (widget.macAttuale != null) {
      setState(() {
        _fase = _Fase.conferma;
        _errore = null;
      });
      final si = await _confermaAggiunta(invito);
      if (!mounted) return;
      if (!si) {
        setState(() {
          _fase = _Fase.pronto;
          _errore = 'Abbinamento non confermato';
        });
        return;
      }
      if (_indirizzo.text.trim() != url) {
        setState(() {
          _fase = _Fase.pronto;
          _errore = 'L\'indirizzo è cambiato durante la conferma: riprova';
        });
        return;
      }
    }
    final nome = _nome.text.trim().isEmpty ? nomeTelefonoPredefinito() : _nome.text.trim();
    setState(() {
      _fase = _Fase.inAttesa;
      _errore = null;
    });
    _passi?.cancel();
    _passi = widget.nucleo.abbina(widget.segreto, url, nome).listen((p) async {
      switch (p) {
        case PassoAbbinamento_Codice(:final codice):
          setState(() {
            _codice = codice;
            _fase = _Fase.codice;
          });
        case PassoAbbinamento_Fatto(:final mac):
          await widget.custodia.salvaMac(mac);
          if (!mounted) return;
          setState(() => _fase = _Fase.fatto);
          await widget.onAbbinato(mac);
        case PassoAbbinamento_Errore(:final messaggio):
          setState(() {
            _errore = messaggio;
            _codice = null;
            _fase = _Fase.pronto;
          });
      }
    }, onError: (Object e) {
      if (mounted) {
        setState(() {
          _errore = _pulito(e);
          _fase = _Fase.pronto;
        });
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      child: ListView(
        padding: const EdgeInsets.fromLTRB(20, 24, 20, 32),
        children: [
          Row(children: [
            const Expanded(child: TestoNeon('Abbina il Mac', stile: TextStyle(fontSize: 28, fontWeight: FontWeight.w800))),
            if (widget.onAnnulla != null) IconButton(onPressed: widget.onAnnulla, icon: const Icon(Icons.close_rounded)),
          ]),
          const SizedBox(height: 8),
          const Text(
            'Sul Mac apri Impostazioni → Telefono → Abbina un telefono, poi inquadra il QR o incolla l\'indirizzo.',
            style: TextStyle(color: Colori.tenue, height: 1.4),
          ),
          if (widget.macAttuale != null) ...[
            const SizedBox(height: 12),
            Text(
              'Abbinato ora a ${macSalvato(widget.macAttuale!).nome}: un Mac nuovo si aggiunge.',
              style: const TextStyle(color: Colori.ambra, fontSize: 13),
            ),
          ],
          if (widget.onProva != null && _fase == _Fase.pronto) ...[
            const SizedBox(height: 16),
            _ProvaSenzaMac(onTap: widget.onProva!),
          ],
          const SizedBox(height: 20),
          if (widget.fotocamera && _fase == _Fase.pronto) ...[
            Vetro(
              padding: EdgeInsets.zero,
              child: SizedBox(
                height: 240,
                child: MobileScanner(
                  controller: _scanner,
                  onDetect: _letto,
                  errorBuilder: (context, e) => const Center(
                    child: Padding(
                      padding: EdgeInsets.all(20),
                      child: Text('Fotocamera non disponibile: incolla l\'indirizzo qui sotto', textAlign: TextAlign.center, style: TextStyle(color: Colori.tenue)),
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(height: 16),
          ],
          TextField(
            controller: _indirizzo,
            enabled: _fase == _Fase.pronto,
            onChanged: _leggi,
            maxLines: 2,
            minLines: 1,
            style: const TextStyle(fontSize: 13),
            decoration: const InputDecoration(labelText: 'Indirizzo di abbinamento', prefixIcon: Icon(Icons.link_rounded)),
          ),
          const SizedBox(height: 12),
          AnimatedSwitcher(duration: durata, transitionBuilder: passaggio, child: _stato()),
          const SizedBox(height: 12),
          TextField(
            controller: _nome,
            enabled: _fase == _Fase.pronto,
            decoration: const InputDecoration(labelText: 'Nome di questo telefono', prefixIcon: Icon(Icons.smartphone_rounded)),
          ),
          const SizedBox(height: 24),
          AnimatedSwitcher(duration: durata, transitionBuilder: passaggio, child: _azione()),
        ],
      ),
    );
  }

  Widget _stato() {
    if (_errore != null) {
      return Text(_errore!, key: ValueKey('e$_errore'), style: const TextStyle(color: Colori.rosso));
    }
    final i = _invito;
    if (i == null) return const SizedBox(key: ValueKey('vuoto'), height: 0);
    final via = i.relay != null ? 'relay ${Uri.tryParse(i.relay!)?.host ?? i.relay}' : '${i.diretti} indirizzi diretti';
    return Vetro(
      key: ValueKey('mac${i.nome}'),
      child: Row(children: [
        const Icon(Icons.laptop_mac_rounded, color: Colori.azzurro),
        const SizedBox(width: 12),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('Mac: ${i.nome}', style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 16)),
            Text('chiave ${i.nodoBreve}… · $via', style: const TextStyle(color: Colori.tenue, fontSize: 12)),
          ]),
        ),
      ]),
    );
  }

  Widget _azione() {
    switch (_fase) {
      case _Fase.pronto:
        return PulsanteNeon(key: const ValueKey('abbina'), testo: 'Abbina', icona: Icons.link_rounded, onPressed: _invito == null ? null : _abbina);
      case _Fase.conferma:
        return const Row(key: ValueKey('conferma'), mainAxisAlignment: MainAxisAlignment.center, children: [
          Icon(Icons.verified_user_outlined, color: Colori.ambra),
          SizedBox(width: 8),
          Text('Conferma l\'abbinamento…', style: TextStyle(color: Colori.ambra)),
        ]);
      case _Fase.inAttesa:
        return const Row(key: ValueKey('attesa'), mainAxisAlignment: MainAxisAlignment.center, children: [
          Icon(Icons.hourglass_top_rounded, color: Colori.tenue),
          SizedBox(width: 8),
          Text('Collegamento al Mac…', style: TextStyle(color: Colori.tenue)),
        ]);
      case _Fase.codice:
        return Vetro(
          key: const ValueKey('codice'),
          bordo: Colori.azzurro.withValues(alpha: 0.5),
          padding: const EdgeInsets.symmetric(vertical: 24, horizontal: 16),
          child: Column(children: [
            TestoNeon(codiceLeggibile(_codice ?? ''), stile: const TextStyle(fontSize: 46, fontWeight: FontWeight.w800, letterSpacing: 4, fontFeatures: [FontFeature.tabularFigures()])),
            const SizedBox(height: 8),
            const Text('Confermalo sul Mac', style: TextStyle(color: Colori.testo, fontSize: 16)),
            const SizedBox(height: 4),
            const Text('Se il codice sul Mac è diverso, rifiuta.', style: TextStyle(color: Colori.tenue, fontSize: 12)),
          ]),
        );
      case _Fase.fatto:
        return const Row(key: ValueKey('fatto'), mainAxisAlignment: MainAxisAlignment.center, children: [
          Icon(Icons.check_circle_rounded, color: Colori.verde),
          SizedBox(width: 8),
          Text('Abbinato', style: TextStyle(color: Colori.verde, fontSize: 18, fontWeight: FontWeight.w600)),
        ]);
    }
  }
}

/// Il pulsante per provare l'app senza un Mac: chi non ne ha uno (o vuole solo guardare) vede
/// tutte le schermate con sessioni di esempio.
class _ProvaSenzaMac extends StatelessWidget {
  const _ProvaSenzaMac({required this.onTap});

  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Material(
        type: MaterialType.transparency,
        child: InkWell(
          key: const ValueKey('prova-senza-mac'),
          borderRadius: BorderRadius.circular(18),
          onTap: onTap,
          child: Vetro(
            bordo: Colori.ambra.withValues(alpha: 0.55),
            child: const Row(children: [
              Icon(Icons.science_rounded, color: Colori.ambra, size: 28),
              SizedBox(width: 14),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text('Prova senza Mac', style: TextStyle(fontWeight: FontWeight.w700, fontSize: 16)),
                  SizedBox(height: 2),
                  Text('Un Mac finto con sessioni di esempio: niente si collega davvero.',
                      style: TextStyle(color: Colori.tenue, fontSize: 13, height: 1.3)),
                ]),
              ),
              Icon(Icons.chevron_right_rounded, color: Colori.ambra),
            ]),
          ),
        ),
      );
}
