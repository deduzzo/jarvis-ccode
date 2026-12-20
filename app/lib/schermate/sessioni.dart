import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../collegamento.dart';
import '../dettatura.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';
import 'attese.dart';
import 'coordinatore.dart';
import 'nuova.dart';
import 'terminale.dart';

/// Le sessioni del Mac, con in cima ciò che aspetta te.
class SchermataSessioni extends StatefulWidget {
  const SchermataSessioni({
    super.key,
    required this.nucleo,
    required this.collegamento,
    required this.sblocco,
    required this.onDimentica,
    required this.onAbbinaAltro,
    this.dettatura,
  });

  final Nucleo nucleo;
  final Dettatura? dettatura;
  final Collegamento collegamento;
  final Sblocco sblocco;

  /// Dimentica il Mac e torna all'abbinamento.
  final Future<void> Function() onDimentica;

  /// Apre lo scanner per abbinare un altro Mac (con conferma e biometria).
  final VoidCallback onAbbinaAltro;

  @override
  State<SchermataSessioni> createState() => _SchermataSessioniState();
}

class _SchermataSessioniState extends State<SchermataSessioni> {
  final _iscrizioni = <StreamSubscription<Object>>[];
  String? _banner;
  Timer? _via;

  @override
  void initState() {
    super.initState();
    _iscrizioni.add(widget.collegamento.avvisi.listen((a) {
      if (mounted) ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(content: Text(a)));
    }));
    // Un'attesa nuova: banner dall'alto e vibrazione (solo ad app aperta, niente push).
    _iscrizioni.add(widget.collegamento.nuoveAttese.listen((a) {
      if (!mounted) return;
      HapticFeedback.mediumImpact();
      _via?.cancel();
      setState(() => _banner = titoloAttesa(a));
      _via = Timer(const Duration(seconds: 4), () {
        if (mounted) setState(() => _banner = null);
      });
    }));
  }

  @override
  void dispose() {
    for (final i in _iscrizioni) {
      i.cancel();
    }
    _via?.cancel();
    super.dispose();
  }

  void _apriTerminale(SessioneApp s) {
    if (s.inStandby) {
      widget.nucleo.riprendi(s.id);
      return;
    }
    if (s.tipo == 'coordinatore') {
      _apriCoordinatore();
      return;
    }
    _vaiAlTerminale(s.id);
  }

  void _vaiAlTerminale(BigInt id) {
    Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => SchermataTerminale(id: id, nucleo: widget.nucleo, collegamento: widget.collegamento, dettatura: widget.dettatura),
    ));
  }

  void _apriCoordinatore() {
    Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => SchermataCoordinatore(nucleo: widget.nucleo, collegamento: widget.collegamento, dettatura: widget.dettatura),
    ));
  }

  Future<void> _nuovaSessione() async {
    final aperta = await Navigator.of(context).push<BigInt>(MaterialPageRoute<BigInt>(
      builder: (_) => SchermataNuova(nucleo: widget.nucleo, collegamento: widget.collegamento),
    ));
    // Un progetto già aperto: dritti alla sua sessione.
    if (aperta != null && mounted) _vaiAlTerminale(aperta);
  }

  Future<void> _dimentica() async {
    final si = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: const Color(0xFF141926),
        title: const Text('Dimenticare il Mac?'),
        content: const Text('Per collegarti di nuovo dovrai abbinare il telefono dal Mac.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Annulla')),
          TextButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Dimentica', style: TextStyle(color: Colori.rosso))),
        ],
      ),
    );
    if (si == true) await widget.onDimentica();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colors.transparent,
      floatingActionButton: PulsanteNuovo(onPressed: _nuovaSessione),
      body: SafeArea(
        child: ListenableBuilder(
          listenable: widget.collegamento,
          builder: (context, _) {
            final c = widget.collegamento;
            return Stack(children: [
              ListView(
                padding: const EdgeInsets.fromLTRB(16, 16, 16, 96),
                children: [
                  Row(children: [
                    const Expanded(child: TestoNeon('Jarvis CCode', stile: TextStyle(fontSize: 28, fontWeight: FontWeight.w800))),
                    IconButton(tooltip: 'Coordinatore', onPressed: _apriCoordinatore, icon: const Icon(Icons.hub_rounded)),
                    PopupMenuButton<String>(
                      icon: const Icon(Icons.more_vert_rounded),
                      color: const Color(0xFF141926),
                      onSelected: (v) => v == 'altro' ? widget.onAbbinaAltro() : _dimentica(),
                      itemBuilder: (_) => const [
                        PopupMenuItem(value: 'altro', child: Text('Abbina un altro Mac')),
                        PopupMenuItem(value: 'dimentica', child: Text('Dimentica il Mac')),
                      ],
                    ),
                  ]),
                  const SizedBox(height: 12),
                  BarraCollegamento(collegamento: c, onAbbinaDiNuovo: widget.onDimentica),
                  AnimatedSize(
                    duration: durata,
                    curve: Curves.easeOutCubic,
                    alignment: Alignment.topCenter,
                    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                      if (c.attese.isNotEmpty) ...[
                        const SizedBox(height: 24),
                        const _Titolo('Aspettano te'),
                        for (final a in c.attese)
                          Padding(
                            key: ValueKey(chiaveAttesa(a)),
                            padding: const EdgeInsets.only(bottom: 12),
                            child: SchedaAttesa(attesa: a, nucleo: widget.nucleo, sblocco: widget.sblocco),
                          ),
                      ],
                    ]),
                  ),
                  const SizedBox(height: 24),
                  const _Titolo('Sessioni'),
                  if (c.sessioni.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 32),
                      child: Text(
                        c.stato == StatoCollegamento.collegato ? 'Nessuna sessione aperta sul Mac' : 'Le sessioni arrivano appena il Mac risponde',
                        textAlign: TextAlign.center,
                        style: const TextStyle(color: Colori.tenue),
                      ),
                    ),
                  for (final s in c.sessioni.where((s) => !s.inStandby))
                    Padding(
                      key: ValueKey('s${s.id}'),
                      padding: const EdgeInsets.only(bottom: 12),
                      child: SchedaSessione(sessione: s, onTap: () => _apriTerminale(s), onRiprendi: s.inPila ? () => widget.nucleo.riprendi(s.id) : null),
                    ),
                  if (c.sessioni.any((s) => s.inStandby)) ...[
                    const SizedBox(height: 12),
                    const _Titolo('In standby'),
                    for (final s in c.sessioni.where((s) => s.inStandby))
                      Padding(
                        key: ValueKey('s${s.id}'),
                        padding: const EdgeInsets.only(bottom: 12),
                        child: SchedaSessione(sessione: s, onTap: () => _apriTerminale(s), onRiprendi: () => widget.nucleo.riprendi(s.id)),
                      ),
                  ],
                ],
              ),
              // Il banner di un'attesa nuova scende dall'alto.
              Positioned(
                left: 12,
                right: 12,
                top: 8,
                child: IgnorePointer(
                  ignoring: _banner == null,
                  child: AnimatedSlide(
                    duration: durata,
                    curve: Curves.easeOutCubic,
                    offset: _banner == null ? const Offset(0, -1.6) : Offset.zero,
                    child: AnimatedOpacity(
                      duration: durata,
                      opacity: _banner == null ? 0 : 1,
                      child: Vetro(
                        bordo: Colori.ambra.withValues(alpha: 0.6),
                        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                        child: Row(children: [
                          const Icon(Icons.notifications_active_rounded, color: Colori.ambra),
                          const SizedBox(width: 10),
                          Expanded(child: Text(_banner ?? '', style: const TextStyle(fontWeight: FontWeight.w600))),
                        ]),
                      ),
                    ),
                  ),
                ),
              ),
            ]);
          },
        ),
      ),
    );
  }
}

/// Il «+» per una sessione nuova: un cerchio con il bagliore rotondo (il FloatingActionButton
/// disegnava sotto un'ombra quadrata).
class PulsanteNuovo extends StatelessWidget {
  const PulsanteNuovo({super.key, required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => Tooltip(
        message: 'Nuova sessione',
        child: Container(
          width: 60,
          height: 60,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            gradient: Colori.neon,
            boxShadow: [BoxShadow(color: Colori.viola.withValues(alpha: 0.5), blurRadius: 20)],
          ),
          child: Material(
            type: MaterialType.transparency,
            shape: const CircleBorder(),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              customBorder: const CircleBorder(),
              onTap: onPressed,
              child: const Icon(Icons.add_rounded, color: Colori.fondo, size: 30),
            ),
          ),
        ),
      );
}

class _Titolo extends StatelessWidget {
  const _Titolo(this.testo);

  final String testo;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(bottom: 10, left: 4),
        child: Text(testo, style: const TextStyle(color: Colori.tenue, fontSize: 13, fontWeight: FontWeight.w600, letterSpacing: 0.5)),
      );
}

/// Lo stato del collegamento con il Mac.
class BarraCollegamento extends StatelessWidget {
  const BarraCollegamento({super.key, required this.collegamento, required this.onAbbinaDiNuovo});

  final Collegamento collegamento;
  final Future<void> Function() onAbbinaDiNuovo;

  @override
  Widget build(BuildContext context) {
    final c = collegamento;
    final (colore, testo) = switch (c.stato) {
      StatoCollegamento.collegato => (
          Colori.verde,
          switch (c.diretto) {
            true => 'Collegato · diretto',
            false => 'Collegato · relay',
            null => 'Collegato',
          }
        ),
      StatoCollegamento.collegamento => (Colori.azzurro, 'Collegamento…'),
      StatoCollegamento.riconnessione => (Colori.ambra, 'Riconnessione…'),
      StatoCollegamento.revocato => (Colori.rosso, 'Revocato: abbina di nuovo'),
      null => (Colori.tenue, 'Non collegato'),
    };
    final revocato = c.stato == StatoCollegamento.revocato;
    return Vetro(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      child: AnimatedSwitcher(
        duration: durata,
        transitionBuilder: passaggio,
        child: Row(key: ValueKey(testo), children: [
          Container(
            width: 10,
            height: 10,
            decoration: BoxDecoration(shape: BoxShape.circle, color: colore, boxShadow: [BoxShadow(color: colore.withValues(alpha: 0.7), blurRadius: 8)]),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(testo, style: const TextStyle(fontWeight: FontWeight.w600)),
              if (c.errore != null)
                Text(c.errore!, style: const TextStyle(color: Colori.ambra, fontSize: 12), maxLines: 3, overflow: TextOverflow.ellipsis)
              else if (c.messaggio.isNotEmpty && c.stato != StatoCollegamento.collegato)
                Text(c.messaggio, style: const TextStyle(color: Colori.tenue, fontSize: 12), maxLines: 2, overflow: TextOverflow.ellipsis),
            ]),
          ),
          if (revocato) PulsanteVetro(testo: 'Abbina di nuovo', onPressed: () => onAbbinaDiNuovo()),
          if (!revocato && c.errore != null) PulsanteVetro(testo: 'Riprova', onPressed: c.riprova),
        ]),
      ),
    );
  }
}

(Color, String) _sintesi(String s) => switch (s) {
      'aspetta_te' => (Colori.ambra, 'Aspetta te'),
      'aspetta_prompt' => (Colori.azzurro, 'Pronta'),
      'in_produzione' => (Colori.verde, 'Al lavoro'),
      'standby' => (Colori.tenue, 'Standby'),
      _ => (Colori.tenue, 'Sconosciuto'),
    };

/// La scheda di una sessione nell'elenco.
class SchedaSessione extends StatelessWidget {
  const SchedaSessione({super.key, required this.sessione, required this.onTap, this.onRiprendi});

  final SessioneApp sessione;
  final VoidCallback onTap;

  /// Per le sessioni in pila o in standby: le riporta al lavoro.
  final VoidCallback? onRiprendi;

  @override
  Widget build(BuildContext context) {
    final s = sessione;
    final (colore, stato) = _sintesi(s.sintesi);
    return GestureDetector(
      onTap: onTap,
      child: Vetro(
        bordo: s.sintesi == 'aspetta_te' ? Colori.ambra.withValues(alpha: 0.5) : null,
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Container(width: 8, height: 8, decoration: BoxDecoration(shape: BoxShape.circle, color: colore)),
            const SizedBox(width: 8),
            Expanded(child: Text(s.nome, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700), overflow: TextOverflow.ellipsis)),
            _Etichetta(s.tipo, Colori.viola),
            const SizedBox(width: 6),
            _Etichetta(stato, colore),
          ]),
          if (s.compito.isNotEmpty) ...[
            const SizedBox(height: 8),
            Text(s.compito, maxLines: 2, overflow: TextOverflow.ellipsis),
          ],
          if (s.attivita.isNotEmpty) ...[
            const SizedBox(height: 4),
            Text(s.attivita, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(color: Colori.tenue, fontSize: 13)),
          ],
          if (s.consiglio.isNotEmpty) ...[
            const SizedBox(height: 4),
            Text(s.consiglio, maxLines: 2, overflow: TextOverflow.ellipsis, style: const TextStyle(color: Colori.azzurro, fontSize: 13)),
          ],
          const SizedBox(height: 8),
          Row(children: [
            Expanded(child: Wrap(spacing: 6, runSpacing: 4, children: [for (final t in s.tag.take(4)) _Etichetta('#$t', Colori.tenue)])),
            Text(
              [
                if (s.agenti > 0) '${s.agenti} agenti',
                '${s.cpu.toStringAsFixed(0)}%',
                '${s.memoriaMb} MB',
                if (s.inPila) 'in pila',
              ].join(' · '),
              style: const TextStyle(color: Colori.tenue, fontSize: 12),
            ),
          ]),
          if (onRiprendi != null) ...[
            const SizedBox(height: 10),
            Align(alignment: Alignment.centerRight, child: PulsanteVetro(testo: 'Riprendi', onPressed: onRiprendi)),
          ],
        ]),
      ),
    );
  }
}

class _Etichetta extends StatelessWidget {
  const _Etichetta(this.testo, this.colore);

  final String testo;
  final Color colore;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
        decoration: BoxDecoration(
          color: colore.withValues(alpha: 0.12),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: colore.withValues(alpha: 0.35)),
        ),
        child: Text(testo, style: TextStyle(color: colore, fontSize: 11, fontWeight: FontWeight.w600)),
      );
}
