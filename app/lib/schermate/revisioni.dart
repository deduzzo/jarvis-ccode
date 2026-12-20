import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../tema.dart';

(Color, String) statoRevisione(String s) => switch (s) {
      'da_confermare' => (Colori.ambra, 'Da confermare'),
      'in_corso' => (Colori.azzurro, 'In corso'),
      'pronta' => (Colori.verde, 'Pronta'),
      'fallita' => (Colori.rosso, 'Fallita'),
      'rifiutata' => (Colori.tenue, 'Rifiutata'),
      _ => (Colori.tenue, s),
    };

/// Le revisioni del Mac, le più recenti prima; un tocco su una pronta apre il rapporto.
class SchermataRevisioni extends StatelessWidget {
  const SchermataRevisioni({super.key, required this.nucleo, required this.collegamento});

  final Nucleo nucleo;
  final Collegamento collegamento;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: const Text('Revisioni', style: TextStyle(fontWeight: FontWeight.w700))),
      body: ListenableBuilder(
        listenable: collegamento,
        builder: (context, _) {
          final r = collegamento.revisioni;
          if (r.isEmpty) {
            return const Center(child: Text('Nessuna revisione su questo Mac', style: TextStyle(color: Colori.tenue)));
          }
          return ListView.separated(
            padding: const EdgeInsets.all(16),
            itemCount: r.length,
            separatorBuilder: (_, _) => const SizedBox(height: 12),
            itemBuilder: (context, i) {
              final v = r[i];
              final (colore, stato) = statoRevisione(v.stato);
              return GestureDetector(
                key: ValueKey('rev-${v.revisione}'),
                onTap: v.stato == 'pronta'
                    ? () => Navigator.of(context).push(MaterialPageRoute<void>(
                          builder: (_) => SchermataRapporto(nucleo: nucleo, collegamento: collegamento, revisione: v),
                        ))
                    : null,
                child: Vetro(
                  bordo: v.stato == 'pronta' ? Colori.verde.withValues(alpha: 0.4) : null,
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Row(children: [
                      Expanded(child: Text(v.progetto, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700))),
                      Text(stato, style: TextStyle(color: colore, fontWeight: FontWeight.w600)),
                    ]),
                    const SizedBox(height: 4),
                    Text('${v.revisore} · ${v.tipo}', style: const TextStyle(color: Colori.tenue, fontSize: 13)),
                    if (v.sintesi.isNotEmpty) ...[const SizedBox(height: 6), Text(v.sintesi, maxLines: 3, overflow: TextOverflow.ellipsis)],
                    if (v.motivo.isNotEmpty && v.sintesi.isEmpty) ...[
                      const SizedBox(height: 6),
                      Text(v.motivo, maxLines: 2, overflow: TextOverflow.ellipsis, style: const TextStyle(color: Colori.tenue)),
                    ],
                  ]),
                ),
              );
            },
          );
        },
      ),
    );
  }
}

/// Il rapporto di una revisione pronta, in sola lettura.
class SchermataRapporto extends StatefulWidget {
  const SchermataRapporto({super.key, required this.nucleo, required this.collegamento, required this.revisione});

  final Nucleo nucleo;
  final Collegamento collegamento;
  final RevisioneApp revisione;

  @override
  State<SchermataRapporto> createState() => _SchermataRapportoState();
}

class _SchermataRapportoState extends State<SchermataRapporto> {
  @override
  void initState() {
    super.initState();
    widget.nucleo.rapporto(widget.revisione.revisione);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: Text('Rapporto · ${widget.revisione.progetto}', style: const TextStyle(fontWeight: FontWeight.w700))),
      body: ListenableBuilder(
        listenable: widget.collegamento,
        builder: (context, _) {
          final t = widget.collegamento.rapporti[widget.revisione.revisione];
          return AnimatedSwitcher(
            duration: durata,
            child: t == null
                ? const Center(key: ValueKey('attesa'), child: CircularProgressIndicator())
                : SingleChildScrollView(
                    key: const ValueKey('testo'),
                    padding: const EdgeInsets.all(16),
                    child: SelectableText(t, style: const TextStyle(fontFamily: 'Menlo', fontSize: 13, height: 1.4)),
                  ),
          );
        },
      ),
    );
  }
}
