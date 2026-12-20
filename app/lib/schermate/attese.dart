import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';

/// Una cosa che aspetta l'utente, con i pulsanti per rispondere.
class SchedaAttesa extends StatefulWidget {
  const SchedaAttesa({super.key, required this.attesa, required this.nucleo, required this.sblocco});

  final Attesa attesa;
  final Nucleo nucleo;
  final Sblocco sblocco;

  @override
  State<SchedaAttesa> createState() => _SchedaAttesaState();
}

class _SchedaAttesaState extends State<SchedaAttesa> {
  /// Le scelte per domanda (domande a più risposte o con più domande).
  final _scelte = <int, Set<String>>{};
  bool _occupata = false;

  Nucleo get n => widget.nucleo;

  /// Consenti chiede sempre la biometria, anche ad app sbloccata.
  Future<void> _consenti(BigInt richiesta, String strumento) async {
    if (_occupata) return;
    setState(() => _occupata = true);
    try {
      if (await widget.sblocco.conferma('Consenti $strumento')) n.consenti(richiesta);
    } finally {
      if (mounted) setState(() => _occupata = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final a = widget.attesa;
    return Vetro(
      bordo: Colori.ambra.withValues(alpha: 0.45),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Icon(_icona(a), color: Colori.ambra, size: 20),
          const SizedBox(width: 8),
          Expanded(child: Text(titoloAttesa(a), style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 15))),
        ]),
        const SizedBox(height: 10),
        ..._corpo(a),
      ]),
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
      case Attesa_Permesso(:final richiesta, :final strumento, :final dettaglio, :final completo):
        return [
          _Codice(dettaglio),
          if (!completo)
            const Padding(
              padding: EdgeInsets.only(top: 8),
              child: Text('Il dettaglio non è completo: consenti dal Mac', style: TextStyle(color: Colori.ambra, fontSize: 13)),
            ),
          const SizedBox(height: 12),
          _Pulsanti([
            if (completo) PulsanteNeon(testo: 'Consenti', onPressed: _occupata ? null : () => _consenti(richiesta, strumento)),
            PulsanteVetro(testo: 'Nega', colore: Colori.rosso, onPressed: () => n.nega(richiesta)),
            PulsanteVetro(testo: 'Al terminale', onPressed: () => n.lascia(richiesta)),
          ]),
        ];
      case Attesa_Domanda(:final richiesta, :final domande):
        final semplice = domande.length == 1 && !domande.first.multipla;
        final complete = [for (var i = 0; i < domande.length; i++) _scelte[i]?.isNotEmpty ?? false].every((x) => x);
        return [
          for (final (i, d) in domande.indexed) ...[
            if (d.intestazione.isNotEmpty)
              Text(d.intestazione.toUpperCase(), style: const TextStyle(color: Colori.tenue, fontSize: 11, letterSpacing: 1)),
            Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: Text(d.testo)),
            Wrap(spacing: 8, runSpacing: 8, children: [
              for (final o in d.opzioni)
                semplice
                    ? ActionChip(label: Text(o), onPressed: () => n.rispondiDomanda(richiesta, [o]))
                    : FilterChip(
                        label: Text(o),
                        selected: _scelte[i]?.contains(o) ?? false,
                        onSelected: (si) => setState(() {
                          final s = _scelte.putIfAbsent(i, () => <String>{});
                          if (!d.multipla) s.clear();
                          si ? s.add(o) : s.remove(o);
                        }),
                      ),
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
          _Codice(testo),
          if (motivo.isNotEmpty)
            Padding(padding: const EdgeInsets.only(top: 8), child: Text(motivo, style: const TextStyle(color: Colori.tenue, fontSize: 13))),
          const SizedBox(height: 12),
          _Pulsanti([
            PulsanteNeon(testo: 'Invia', onPressed: () => n.inviaProposta(proposta)),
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

  List<Widget> _siNo(String testo, void Function(bool) rispondi) => [
        if (testo.trim().isNotEmpty) Text(testo, style: const TextStyle(color: Colori.tenue)),
        const SizedBox(height: 12),
        _Pulsanti([
          PulsanteNeon(testo: 'Sì', onPressed: () => rispondi(true)),
          PulsanteVetro(testo: 'No', onPressed: () => rispondi(false)),
        ]),
      ];
}

class _Pulsanti extends StatelessWidget {
  const _Pulsanti(this.figli);

  final List<Widget> figli;

  @override
  Widget build(BuildContext context) => Wrap(spacing: 10, runSpacing: 10, crossAxisAlignment: WrapCrossAlignment.center, children: figli);
}

class _Codice extends StatelessWidget {
  const _Codice(this.testo);

  final String testo;

  @override
  Widget build(BuildContext context) => Container(
        width: double.infinity,
        padding: const EdgeInsets.all(10),
        decoration: BoxDecoration(color: const Color(0x66000000), borderRadius: BorderRadius.circular(10)),
        child: Text(testo,
            maxLines: 12,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontFamily: 'monospace', fontFamilyFallback: ['Menlo'], fontSize: 13)),
      );
}
