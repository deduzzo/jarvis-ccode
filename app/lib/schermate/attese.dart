import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';
import 'mac.dart';

/// Una cosa che aspetta l'utente, con i pulsanti per rispondere.
class SchedaAttesa extends StatefulWidget {
  const SchedaAttesa({super.key, required this.attesa, required this.collegamento, required this.sblocco});

  final Attesa attesa;
  final Collegamento collegamento;
  final Sblocco sblocco;

  @override
  State<SchedaAttesa> createState() => _SchedaAttesaState();
}

class _SchedaAttesaState extends State<SchedaAttesa> {
  /// Le scelte per domanda (domande a più risposte o con più domande).
  final _scelte = <int, Set<String>>{};
  bool _occupata = false;

  /// Il dettaglio del permesso è stato letto fino in fondo (o ci sta tutto).
  bool _lettoTutto = false;

  @override
  void didUpdateWidget(SchedaAttesa vecchia) {
    super.didUpdateWidget(vecchia);
    if (identical(vecchia.attesa, widget.attesa)) return;
    if (firmaAttesa(vecchia.attesa) != firmaAttesa(widget.attesa)) {
      _lettoTutto = false;
      _scelte.clear();
    } else if (_scelte.isNotEmpty && !_stesseDomande(vecchia.attesa, widget.attesa)) {
      _scelte.clear();
    }
  }

  // La firma non include il contenuto di DomandaApp e la stessa lista di
  // opzioni viene ricreata ogni volta che il Mac rimanda le attese.
  bool _stesseDomande(Attesa prima, Attesa ora) {
    if (prima is! Attesa_Domanda || ora is! Attesa_Domanda || prima.domande.length != ora.domande.length) return false;
    for (final (i, a) in prima.domande.indexed) {
      final b = ora.domande[i];
      if (a.testo != b.testo || a.intestazione != b.intestazione || a.multipla != b.multipla || !listEquals(a.opzioni, b.opzioni)) {
        return false;
      }
    }
    return true;
  }

  Nucleo get n => widget.collegamento.nucleo;

  /// Consenti chiede sempre la biometria, anche ad app sbloccata.
  Future<void> _consenti(Attesa_Permesso letto) async {
    if (_occupata || !_lettoTutto) return;
    final Attesa_Permesso(:strumento, :sessione, :dettaglio) = letto;
    final firma = firmaAttesa(letto);
    setState(() => _occupata = true);
    try {
      final motivo = 'Consenti $strumento in $sessione, ${migliaia(dettaglio.characters.length)} caratteri';
      final nome = widget.collegamento.nomeMac;
      final si = await widget.sblocco.conferma(nome == null ? motivo : '$nome · $motivo');
      // Si consente solo ciò che il motivo descriveva: se nel frattempo è cambiato, niente.
      if (si && mounted && firmaAttesa(widget.attesa) == firma && _lettoTutto) n.consenti(letto);
    } finally {
      if (mounted) setState(() => _occupata = false);
    }
  }

  void _inFondo() {
    if (!_lettoTutto && mounted) setState(() => _lettoTutto = true);
  }

  @override
  Widget build(BuildContext context) {
    final a = widget.attesa;
    final titolo = titoloAttesa(a);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: titolo,
      child: Vetro(
        bordo: Colori.ambra.withValues(alpha: 0.45),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (widget.collegamento.nomeMac != null) EtichettaMac(widget.collegamento),
          ExcludeSemantics(child: Row(children: [
            Icon(_icona(a), color: Colori.ambra, size: 20),
            const SizedBox(width: 8),
            Expanded(child: Text(titolo, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 15))),
          ])),
          const SizedBox(height: 10),
          ..._corpo(a),
        ]),
      ),
    );
  }

  IconData _icona(Attesa a) => switch (a) {
        Attesa_Permesso() => Icons.shield_outlined,
        Attesa_Domanda() => Icons.help_outline_rounded,
        Attesa_Proposta() => Icons.lightbulb_outline_rounded,
        Attesa_Apertura() => Icons.folder_open_rounded,
        Attesa_Revisione() => Icons.fact_check_outlined,
        Attesa_Discussione() => Icons.forum_outlined,
      };

  List<Widget> _corpo(Attesa a) {
    switch (a) {
      case Attesa_Permesso(:final richiesta, :final dettaglio, :final completo):
        return [
          // Sempre per intero: niente di nascosto dopo i puntini.
          DettaglioPermesso(
            key: ValueKey(firmaAttesa(a)),
            testo: dettaglio,
            onInFondo: _inFondo,
          ),
          if (completo && !_lettoTutto)
            const Padding(
              padding: EdgeInsets.only(top: 6),
              child: Text('Scorri fino in fondo per poter consentire', style: TextStyle(color: Colori.testo, fontSize: 12)),
            ),
          if (!completo)
            const Padding(
              padding: EdgeInsets.only(top: 8),
              child: Text('Il dettaglio non è completo: consenti dal Mac', style: TextStyle(color: Colori.ambra, fontSize: 13)),
            ),
          const SizedBox(height: 12),
          _Pulsanti([
            if (completo)
              PulsanteNeon(
                testo: 'Consenti',
                onPressed: _occupata || !_lettoTutto ? null : () => _consenti(a),
              ),
            PulsanteVetro(testo: 'Nega', colore: const Color(0xFFFF96AA), onPressed: () => n.nega(richiesta)),
            PulsanteVetro(testo: 'Al terminale', onPressed: () => n.lascia(richiesta)),
          ]),
        ];
      case Attesa_Domanda(:final richiesta, :final domande):
        final semplice = domande.length == 1 && !domande.first.multipla;
        final complete = [for (var i = 0; i < domande.length; i++) _scelte[i]?.isNotEmpty ?? false].every((x) => x);
        return [
          for (final (i, d) in domande.indexed) ...[
            if (d.intestazione.isNotEmpty)
              Text(d.intestazione.toUpperCase(), style: const TextStyle(color: Colori.testo, fontSize: 12, letterSpacing: 1)),
            Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Text(d.testo)),
            Wrap(spacing: 8, runSpacing: 8, children: [
              for (final o in d.opzioni)
                semplice
                    ? PulsanteVetro(testo: o, onPressed: () => n.rispondiDomanda(richiesta, [o]))
                    : _opzione(i, d, o),
            ]),
            const SizedBox(height: 8),
          ],
          const SizedBox(height: 4),
          _Pulsanti([
            if (!semplice)
              PulsanteNeon(
                testo: 'Rispondi',
                onPressed: complete ? () => n.rispondiDomanda(richiesta, [for (var i = 0; i < domande.length; i++) _scelte[i]!.join(', ')]) : null,
              ),
            PulsanteVetro(testo: 'Al terminale', onPressed: () => n.lascia(richiesta)),
          ]),
        ];
      case Attesa_Proposta(:final proposta, :final testo, :final motivo):
        return [
          // Quello che si scriverà nella sessione, per intero: va letto prima di inviarlo.
          DettaglioPermesso(key: ValueKey(firmaAttesa(a)), testo: testo, onInFondo: _inFondo),
          if (!_lettoTutto)
            const Padding(
              padding: EdgeInsets.only(top: 6),
              child: Text('Scorri fino in fondo per poter inviare', style: TextStyle(color: Colori.testo, fontSize: 12)),
            ),
          if (motivo.isNotEmpty)
            Padding(padding: const EdgeInsets.only(top: 8), child: Text(motivo, style: const TextStyle(color: Colori.testo, fontSize: 13))),
          const SizedBox(height: 12),
          _Pulsanti([
            PulsanteNeon(testo: 'Invia', onPressed: _lettoTutto ? () => n.inviaProposta(proposta) : null),
            PulsanteVetro(testo: 'Scarta', onPressed: () => n.scartaProposta(proposta)),
          ]),
        ];
      case Attesa_Apertura(:final domanda, :final motivo):
        return _siNo(motivo, (si) => n.rispondiApertura(domanda, si));
      case Attesa_Revisione(:final revisione, :final revisore, :final motivo):
        return _siNo('Il codice va a $revisore per la prima volta. $motivo', (si) => n.confermaRevisione(revisione, si));
      case Attesa_Discussione(:final discussione, :final argomento):
        return _siNo(argomento, (si) => n.confermaDiscussione(discussione, si));
    }
  }

  // Le opzioni possono essere frasi lunghe: un chip le ridurrebbe a una riga.
  Widget _opzione(int i, DomandaApp d, String testo) {
    final scelta = _scelte[i]?.contains(testo) ?? false;
    return OutlinedButton.icon(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size.square(48),
        visualDensity: VisualDensity.standard,
        foregroundColor: scelta ? Colori.azzurro : Colori.testo,
      ),
      icon: Icon(scelta ? Icons.check_circle_rounded : Icons.circle_outlined),
      label: Semantics(selected: scelta, child: Text(testo)),
      onPressed: () => setState(() {
        final s = _scelte.putIfAbsent(i, () => <String>{});
        if (!d.multipla) s.clear();
        scelta ? s.remove(testo) : s.add(testo);
      }),
    );
  }

  List<Widget> _siNo(String testo, void Function(bool) rispondi) => [
        if (testo.trim().isNotEmpty) Text(testo, style: const TextStyle(color: Colori.testo)),
        const SizedBox(height: 12),
        _Pulsanti([
          PulsanteNeon(testo: 'Sì', onPressed: () => rispondi(true)),
          PulsanteVetro(testo: 'No', onPressed: () => rispondi(false)),
        ]),
      ];
}

/// `1240` → `1 240`.
String migliaia(int n) {
  final s = n.toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write('\u00A0');
    b.write(s[i]);
  }
  return b.toString();
}

/// Il dettaglio di un permesso, intero, a capo e selezionabile, in un riquadro che scorre.
/// `onInFondo` arriva quando l'ultima riga è stata vista (subito, se ci sta tutto).
class DettaglioPermesso extends StatefulWidget {
  const DettaglioPermesso({super.key, required this.testo, required this.onInFondo});

  final String testo;
  final VoidCallback onInFondo;

  @override
  State<DettaglioPermesso> createState() => _DettaglioPermessoState();
}

class _DettaglioPermessoState extends State<DettaglioPermesso> {
  final _scorri = ScrollController();

  @override
  void initState() {
    super.initState();
    _scorri.addListener(_controlla);
    WidgetsBinding.instance.addPostFrameCallback((_) => _controlla());
  }

  void _controlla() {
    if (!_scorri.hasClients) return;
    final p = _scorri.position;
    if (p.pixels >= p.maxScrollExtent - 2) widget.onInFondo();
  }

  @override
  void dispose() {
    _scorri.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Container(
        constraints: const BoxConstraints(maxHeight: 220),
        decoration: BoxDecoration(color: const Color(0x66000000), borderRadius: BorderRadius.circular(10)),
        child: Scrollbar(
          controller: _scorri,
          thumbVisibility: true,
          child: SingleChildScrollView(
            controller: _scorri,
            padding: const EdgeInsets.all(10),
            child: SizedBox(
              width: double.infinity,
              child: SelectableText(
                widget.testo,
                style: const TextStyle(fontFamily: 'monospace', fontFamilyFallback: ['Menlo'], fontSize: 13),
              ),
            ),
          ),
        ),
      );
}

class _Pulsanti extends StatelessWidget {
  const _Pulsanti(this.figli);

  final List<Widget> figli;

  @override
  Widget build(BuildContext context) => Wrap(spacing: 10, runSpacing: 10, crossAxisAlignment: WrapCrossAlignment.center, children: figli);
}
