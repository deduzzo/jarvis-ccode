import 'package:flutter/material.dart';
import 'package:webview_flutter/webview_flutter.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../tema.dart';
import 'mac.dart';

/// Un mockup aperto da una sessione: le varianti (ciascuna si guarda nella vista web, solo dagli
/// indirizzi già approvati sul Mac) e la risposta: approva, chiedi una modifica o rimanda.
class SchermataMockup extends StatefulWidget {
  const SchermataMockup({super.key, required this.collegamento, required this.mockup, this.vista = true});

  final Collegamento collegamento;
  final MockupApp mockup;

  /// Le prove la spengono: niente vista web nei test.
  final bool vista;

  @override
  State<SchermataMockup> createState() => _SchermataMockupState();
}

class _SchermataMockupState extends State<SchermataMockup> {
  int _variante = 0;
  WebViewController? _web;
  String? _errore;
  final _commento = TextEditingController();

  @override
  void initState() {
    super.initState();
    widget.collegamento.addListener(_cambio);
    _apri(0);
  }

  bool get _aperto => widget.collegamento.mockup.any((m) => m.mockup == widget.mockup.mockup);

  void _cambio() {
    // Risposto sul Mac o chiuso: si torna indietro.
    if (!_aperto && mounted && ModalRoute.isCurrentOf(context) == true) Navigator.of(context).maybePop();
  }

  Future<void> _apri(int v) async {
    setState(() {
      _variante = v;
      _errore = null;
    });
    try {
      final url = await widget.collegamento.nucleo.apriMockup(widget.mockup.mockup, v);
      if (!mounted || !widget.vista) return;
      final w = WebViewController()
        ..setJavaScriptMode(JavaScriptMode.unrestricted)
        ..setBackgroundColor(Colori.fondo)
        ..setNavigationDelegate(NavigationDelegate(
          // Solo il server locale del telefono: nessun altro indirizzo si apre qui.
          onNavigationRequest: (r) => stessaOrigine(r.url, url) ? NavigationDecision.navigate : NavigationDecision.prevent,
        ))
        ..loadRequest(Uri.parse(url));
      setState(() => _web = w);
    } catch (e) {
      if (mounted) setState(() => _errore = '$e');
    }
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    widget.collegamento.nucleo.chiudiMockup();
    _commento.dispose();
    super.dispose();
  }

  void _rispondi(String esito) {
    final nome = widget.mockup.varianti.isEmpty ? '' : widget.mockup.varianti[_variante];
    widget.collegamento.nucleo.rispondiMockup(widget.mockup.mockup, esito, nome, _commento.text);
    Navigator.of(context).maybePop();
  }

  Future<void> _modifica() async {
    final si = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: const Color(0xFF141926),
        title: Text('Modifica «${widget.mockup.varianti[_variante]}»'),
        content: TextField(controller: _commento, autofocus: true, minLines: 2, maxLines: 5, decoration: const InputDecoration(hintText: 'Che cosa cambiare?')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Annulla')),
          TextButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Manda')),
        ],
      ),
    );
    if (si == true && _commento.text.trim().isNotEmpty) _rispondi('modifica');
  }

  @override
  Widget build(BuildContext context) {
    final m = widget.mockup;
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: TitoloMac(widget.collegamento, 'Mockup · ${m.sessione}')),
      body: SafeArea(
        top: false,
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(padding: const EdgeInsets.fromLTRB(16, 4, 16, 8), child: Text(m.domanda, style: const TextStyle(fontWeight: FontWeight.w600))),
          SizedBox(
            height: 44,
            child: ListView(scrollDirection: Axis.horizontal, padding: const EdgeInsets.symmetric(horizontal: 12), children: [
              for (final (i, nome) in m.varianti.indexed)
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: ChoiceChip(
                    key: ValueKey('variante-$i'),
                    label: Text(nome),
                    selected: _variante == i,
                    onSelected: (_) => _apri(i),
                    selectedColor: Colori.viola.withValues(alpha: 0.35),
                    backgroundColor: Colori.vetro,
                    side: const BorderSide(color: Colori.bordo),
                  ),
                ),
            ]),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.all(8),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(14),
                child: _errore != null
                    ? Center(child: Text(_errore!, textAlign: TextAlign.center, style: const TextStyle(color: Colori.ambra)))
                    : _web == null
                        ? Center(child: widget.vista ? const CircularProgressIndicator() : const Text('Anteprima', style: TextStyle(color: Colori.tenue)))
                        : WebViewWidget(controller: _web!),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
            child: Wrap(alignment: WrapAlignment.spaceBetween, crossAxisAlignment: WrapCrossAlignment.center, spacing: 8, runSpacing: 8, children: [
              PulsanteVetro(testo: 'Rimanda', onPressed: () => _rispondi('rimandato')),
              PulsanteVetro(testo: 'Modifica…', onPressed: m.varianti.isEmpty ? null : _modifica),
              PulsanteNeon(testo: 'Approva', icona: Icons.check_rounded, onPressed: m.varianti.isEmpty ? null : () => _rispondi('approvato')),
            ]),
          ),
        ]),
      ),
    );
  }
}

/// Stesso schema, host e porta del server locale del mockup (niente utente, niente altre porte).
bool stessaOrigine(String url, String server) {
  // La prova senza Mac dà la pagina già scritta (`data:`): si apre quella e nient'altro. Il
  // nucleo vero dà sempre un indirizzo http, dove questa regola non entra.
  if (server.startsWith('data:')) return url == server;
  final a = Uri.tryParse(url), b = Uri.tryParse(server);
  if (a == null || b == null) return false;
  return a.scheme == 'http' && a.scheme == b.scheme && a.host == b.host && a.port == b.port && a.userInfo.isEmpty;
}
