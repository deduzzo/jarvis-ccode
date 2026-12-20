import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../collegamento.dart';
import '../dettatura.dart';
import '../lettore.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';
import '../terminale_pittore.dart';
import 'attese.dart';
import 'coordinatore.dart';
import 'mockup.dart';
import 'nuova.dart';
import 'revisioni.dart';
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
    this.onRelay,
    this.relay = '',
    this.altri = const [],
    this.onPassaA,
    this.dettatura,
    this.lettore,
    this.vistaWeb = true,
    this.onProva,
    this.onEsciDallaProva,
  });

  final Nucleo nucleo;
  final Dettatura? dettatura;
  final Lettore? lettore;
  final Collegamento collegamento;

  /// Cambia il relay del Mac salvato: restituisce l'errore, se c'è.
  final Future<String?> Function(String relay)? onRelay;

  /// Il relay del Mac salvato (vuoto: quello del Mac).
  final String relay;

  /// Gli altri Mac abbinati: si passa a uno di loro dal menu.
  final List<({String nome, String mac})> altri;
  final Future<void> Function(String mac)? onPassaA;

  /// Le prove la spengono: niente vista web nei test.
  final bool vistaWeb;
  final Sblocco sblocco;

  /// Dimentica il Mac e torna all'abbinamento.
  final Future<void> Function() onDimentica;

  /// Apre lo scanner per abbinare un altro Mac (con conferma e biometria).
  final VoidCallback onAbbinaAltro;

  /// «Prova senza Mac» dal menu: il Mac vero si scollega e i suoi dati restano dove sono.
  final VoidCallback? onProva;

  /// C'è solo nella prova: il menu ha «Esci dalla prova» al posto delle voci del Mac vero.
  final VoidCallback? onEsciDallaProva;

  @override
  State<SchermataSessioni> createState() => _SchermataSessioniState();
}

class _SchermataSessioniState extends State<SchermataSessioni> {
  final _iscrizioni = <StreamSubscription<Object>>[];
  String? _banner;
  Timer? _via;

  /// Il testo della ricerca fra le sessioni (nome, progetto, compito).
  final _cerca = TextEditingController();

  /// La vista a mosaico: anteprime degli schermi in una griglia.
  bool _mosaico = false;

  /// Mentre il mosaico è visibile, le anteprime si chiedono di nuovo ogni tanto.
  Timer? _anteprime;
  static const _ogniAnteprime = Duration(seconds: 4);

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
    _anteprime?.cancel();
    _cerca.dispose();
    super.dispose();
  }

  void _scegliVista(bool mosaico) {
    if (mosaico == _mosaico) return;
    HapticFeedback.selectionClick();
    setState(() => _mosaico = mosaico);
    _anteprime?.cancel();
    _anteprime = null;
    if (!mosaico) return;
    _chiediAnteprime();
    _anteprime = Timer.periodic(_ogniAnteprime, (_) => _chiediAnteprime());
  }

  /// Solo se si vede: con il terminale aperto sopra, o scollegati, non si chiede niente.
  void _chiediAnteprime() {
    if (!mounted || !_mosaico) return;
    if (widget.collegamento.stato != StatoCollegamento.collegato) return;
    if (ModalRoute.of(context)?.isCurrent == false) return;
    widget.nucleo.anteprime();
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
      builder: (_) => SchermataCoordinatore(nucleo: widget.nucleo, collegamento: widget.collegamento, dettatura: widget.dettatura, lettore: widget.lettore),
    ));
  }

  void _apriRevisioni() {
    Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => SchermataRevisioni(nucleo: widget.nucleo, collegamento: widget.collegamento),
    ));
  }

  void _apriMockup(MockupApp m) {
    Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => SchermataMockup(nucleo: widget.nucleo, collegamento: widget.collegamento, mockup: m, vista: widget.vistaWeb),
    ));
  }

  Future<void> _relay() async {
    final testo = TextEditingController(text: widget.relay);
    final nuovo = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: const Color(0xFF141926),
        title: const Text('Relay'),
        content: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Text(
              'Il relay del Mac (un iroh-relay tuo, https://…). Il telefono lo segue da solo quando il Mac lo cambia: scrivilo qui solo se il Mac ha cambiato relay mentre il telefono non riusciva a collegarsi.',
              style: TextStyle(color: Colori.tenue, fontSize: 13)),
          const SizedBox(height: 12),
          TextField(
            key: const ValueKey('campo-relay'),
            controller: testo,
            autocorrect: false,
            keyboardType: TextInputType.url,
            decoration: const InputDecoration(hintText: 'https://relay.esempio.it'),
          ),
        ]),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('Annulla')),
          TextButton(onPressed: () => Navigator.pop(ctx, testo.text.trim()), child: const Text('Salva')),
        ],
      ),
    );
    testo.dispose();
    if (nuovo == null || nuovo == widget.relay) return;
    final errore = await widget.onRelay?.call(nuovo);
    if (mounted && errore != null) ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(content: Text(errore)));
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
                      onSelected: (v) => switch (v) {
                        'revisioni' => _apriRevisioni(),
                        'relay' => _relay(),
                        'altro' => widget.onAbbinaAltro(),
                        'dimentica' => _dimentica(),
                        'prova' => widget.onProva?.call(),
                        'esci-prova' => widget.onEsciDallaProva?.call(),
                        _ => widget.onPassaA?.call(v.substring(4)),
                      },
                      itemBuilder: (_) => widget.onEsciDallaProva != null
                          ? const [
                              PopupMenuItem(value: 'revisioni', child: Text('Revisioni')),
                              PopupMenuItem(value: 'esci-prova', child: Text('Esci dalla prova')),
                            ]
                          : [
                              for (final a in widget.altri) PopupMenuItem(value: 'mac:${a.mac}', child: Text('Passa a ${a.nome}')),
                              const PopupMenuItem(value: 'revisioni', child: Text('Revisioni')),
                              if (widget.onRelay != null) const PopupMenuItem(value: 'relay', child: Text('Relay')),
                              const PopupMenuItem(value: 'altro', child: Text('Abbina un altro Mac')),
                              const PopupMenuItem(value: 'dimentica', child: Text('Dimentica il Mac')),
                              if (widget.onProva != null) const PopupMenuItem(value: 'prova', child: Text('Prova senza Mac')),
                            ],
                    ),
                  ]),
                  const SizedBox(height: 12),
                  BarraCollegamento(collegamento: c, onAbbinaDiNuovo: widget.onDimentica),
                  if (c.risorse != null && c.stato == StatoCollegamento.collegato) ...[
                    const SizedBox(height: 8),
                    BarraRisorse(risorse: c.risorse!),
                  ],
                  AnimatedSize(
                    duration: durata,
                    curve: Curves.easeOutCubic,
                    alignment: Alignment.topCenter,
                    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                      if (c.mockup.isNotEmpty) ...[
                        const SizedBox(height: 24),
                        const _Titolo('Mockup da scegliere'),
                        for (final m in c.mockup)
                          Padding(
                            key: ValueKey('mockup-${m.mockup}'),
                            padding: const EdgeInsets.only(bottom: 12),
                            child: GestureDetector(
                              onTap: () => _apriMockup(m),
                              child: Vetro(
                                bordo: Colori.viola.withValues(alpha: 0.5),
                                child: Row(children: [
                                  const Icon(Icons.web_rounded, color: Colori.viola),
                                  const SizedBox(width: 12),
                                  Expanded(
                                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                                      Text(m.sessione, style: const TextStyle(fontWeight: FontWeight.w700)),
                                      Text(m.domanda, maxLines: 2, overflow: TextOverflow.ellipsis, style: const TextStyle(color: Colori.tenue)),
                                    ]),
                                  ),
                                  Text('${m.varianti.length} varianti', style: const TextStyle(color: Colori.tenue, fontSize: 12)),
                                ]),
                              ),
                            ),
                          ),
                      ],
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
                  Row(children: [
                    const Expanded(child: _Titolo('Sessioni')),
                    _SceltaVista(mosaico: _mosaico, onScegli: _scegliVista),
                  ]),
                  if (c.sessioni.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 32),
                      child: Text(
                        c.stato == StatoCollegamento.collegato ? 'Nessuna sessione aperta sul Mac' : 'Le sessioni arrivano appena il Mac risponde',
                        textAlign: TextAlign.center,
                        style: const TextStyle(color: Colori.tenue),
                      ),
                    )
                  else ...[
                    CampoCerca(controller: _cerca, onChanged: (_) => setState(() {})),
                    const SizedBox(height: 12),
                  ],
                  ...(() {
                    final trovate = filtraSessioni(c.sessioni, _cerca.text);
                    final vive = trovate.where((s) => !s.inStandby).toList();
                    if (c.sessioni.isNotEmpty && trovate.isEmpty) {
                      return [
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 24),
                          child: Text('Nessuna sessione per «${_cerca.text.trim()}»',
                              key: const ValueKey('nessuna-trovata'), textAlign: TextAlign.center, style: const TextStyle(color: Colori.tenue)),
                        ),
                      ];
                    }
                    return [
                      AnimatedSwitcher(
                        duration: durata,
                        transitionBuilder: passaggio,
                        child: _mosaico
                            ? GrigliaMosaico(
                                key: const ValueKey('mosaico'),
                                sessioni: vive,
                                anteprime: c.anteprime,
                                onTap: _apriTerminale,
                              )
                            : Column(key: const ValueKey('elenco'), crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                                for (final s in vive)
                                  Padding(
                                    key: ValueKey('s${s.id}'),
                                    padding: const EdgeInsets.only(bottom: 12),
                                    child: SchedaSessione(sessione: s, onTap: () => _apriTerminale(s), onRiprendi: s.inPila ? () => widget.nucleo.riprendi(s.id) : null),
                                  ),
                              ]),
                      ),
                    ];
                  })(),
                  if (filtraSessioni(c.sessioni, _cerca.text).any((s) => s.inStandby)) ...[
                    const SizedBox(height: 12),
                    const _Titolo('In standby'),
                    for (final s in filtraSessioni(c.sessioni, _cerca.text).where((s) => s.inStandby))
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
              if (c.ultimoEvento != null) UltimoEvento(collegamento: c),
            ]),
          ),
          if (revocato) PulsanteVetro(testo: 'Abbina di nuovo', onPressed: () => onAbbinaDiNuovo()),
          if (!revocato && c.errore != null) PulsanteVetro(testo: 'Riprova', onPressed: c.riprova),
        ]),
      ),
    );
  }
}

/// «aggiornato 12 s fa»: da quanto è arrivato l'ultimo evento dal Mac.
String quantoFa(DateTime quando, DateTime ora) {
  final d = ora.difference(quando);
  String due(int n) => n.toString().padLeft(2, '0');
  final alle = '${due(quando.hour)}:${due(quando.minute)}';
  if (d.inSeconds < 5) return 'aggiornato adesso';
  if (d.inSeconds < 60) return 'aggiornato ${d.inSeconds} s fa';
  if (d.inMinutes < 60) return 'aggiornato ${d.inMinutes} min fa';
  final stessoGiorno = quando.year == ora.year && quando.month == ora.month && quando.day == ora.day;
  return stessoGiorno ? 'aggiornato alle $alle' : 'aggiornato il ${due(quando.day)}/${due(quando.month)} alle $alle';
}

/// L'ora dell'ultimo evento ricevuto, discreta, ridisegnata ogni secondo.
class UltimoEvento extends StatefulWidget {
  const UltimoEvento({super.key, required this.collegamento});

  final Collegamento collegamento;

  @override
  State<UltimoEvento> createState() => _UltimoEventoState();
}

class _UltimoEventoState extends State<UltimoEvento> {
  Timer? _passo;

  @override
  void initState() {
    super.initState();
    _passo = Timer.periodic(const Duration(seconds: 1), (_) => setState(() {}));
  }

  @override
  void dispose() {
    _passo?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.collegamento;
    final quando = c.ultimoEvento;
    if (quando == null) return const SizedBox.shrink();
    return Text(
      quantoFa(quando, c.adesso()),
      key: const ValueKey('ultimo-evento'),
      style: const TextStyle(color: Colori.tenue, fontSize: 11),
    );
  }
}

/// Memoria del Mac: quanta ne usano le sessioni e gli MCP, e quanta ne resta libera.
class BarraRisorse extends StatelessWidget {
  const BarraRisorse({super.key, required this.risorse});

  final RisorseApp risorse;

  @override
  Widget build(BuildContext context) {
    final r = risorse;
    final libera = r.liberaPct.clamp(0, 100) / 100;
    final colore = r.liberaPct < 10 ? Colori.rosso : (r.liberaPct < 25 ? Colori.ambra : Colori.verde);
    return Vetro(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          const Icon(Icons.memory_rounded, size: 16, color: Colori.tenue),
          const SizedBox(width: 8),
          Expanded(
            child: Text('Memoria: ${r.liberaPct}% libera di ${r.memoriaGb} GB',
                maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600)),
          ),
        ]),
        const SizedBox(height: 2),
        Text('Sessioni ${r.sessioniMb} MB · MCP ${r.mcpMb} MB', style: const TextStyle(color: Colori.tenue, fontSize: 12)),
        const SizedBox(height: 6),
        ClipRRect(
          borderRadius: BorderRadius.circular(4),
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: 1 - libera),
            duration: durata,
            builder: (_, v, _) => LinearProgressIndicator(value: v, minHeight: 5, color: colore, backgroundColor: Colori.vetro),
          ),
        ),
      ]),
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
          if (haAllarmi(s)) ...[
            const SizedBox(height: 8),
            Allarmi(sessione: s),
          ],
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
                if (s.appesi > 0) '${s.appesi} appesi',
                if (s.docker) 'docker',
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
  const _Etichetta(this.testo, this.colore, {super.key});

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

/// Le sessioni che corrispondono alla ricerca: ogni parola deve stare nel nome, nella cartella
/// del progetto, nel compito o nei tag (senza badare a maiuscole e accenti).
List<SessioneApp> filtraSessioni(List<SessioneApp> sessioni, String testo) {
  final parole = senzaAccenti(testo.toLowerCase()).split(RegExp(r'\s+')).where((p) => p.isNotEmpty).toList();
  if (parole.isEmpty) return sessioni;
  return sessioni.where((s) {
    final dove = senzaAccenti([s.nome, s.cartella, s.compito, ...s.tag].join(' ').toLowerCase());
    return parole.every(dove.contains);
  }).toList();
}

/// Le lettere accentate italiane come lettere semplici, per la ricerca.
String senzaAccenti(String s) {
  const da = 'àáâäèéêëìíîïòóôöùúûü';
  const a = 'aaaaeeeeiiiioooouuuu';
  final b = StringBuffer();
  for (final r in s.runes) {
    final c = String.fromCharCode(r);
    final i = da.indexOf(c);
    b.write(i < 0 ? c : a[i]);
  }
  return b.toString();
}

/// Il campo per cercare fra le sessioni, in cima all'elenco.
class CampoCerca extends StatelessWidget {
  const CampoCerca({super.key, required this.controller, required this.onChanged});

  final TextEditingController controller;
  final ValueChanged<String> onChanged;

  @override
  Widget build(BuildContext context) => TextField(
        key: const ValueKey('cerca-sessioni'),
        controller: controller,
        onChanged: onChanged,
        autocorrect: false,
        textInputAction: TextInputAction.search,
        decoration: InputDecoration(
          hintText: 'Cerca fra le sessioni',
          prefixIcon: const Icon(Icons.search_rounded),
          isDense: true,
          suffixIcon: ListenableBuilder(
            listenable: controller,
            builder: (_, _) => controller.text.isEmpty
                ? const SizedBox.shrink()
                : IconButton(
                    key: const ValueKey('cerca-vuota'),
                    tooltip: 'Cancella',
                    icon: const Icon(Icons.close_rounded, size: 18),
                    onPressed: () {
                      controller.clear();
                      onChanged('');
                    },
                  ),
          ),
        ),
      );
}

/// L'interruttore fra elenco e mosaico.
class _SceltaVista extends StatelessWidget {
  const _SceltaVista({required this.mosaico, required this.onScegli});

  final bool mosaico;
  final ValueChanged<bool> onScegli;

  Widget _pulsante(String chiave, String aiuto, IconData icona, bool scelto, VoidCallback premi) => Tooltip(
        message: aiuto,
        child: GestureDetector(
          key: ValueKey(chiave),
          onTap: premi,
          child: AnimatedContainer(
            duration: durata,
            curve: Curves.easeOutCubic,
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(10),
              color: scelto ? Colori.azzurro.withValues(alpha: 0.16) : Colors.transparent,
              border: Border.all(color: scelto ? Colori.azzurro.withValues(alpha: 0.5) : Colors.transparent),
            ),
            child: Icon(icona, size: 18, color: scelto ? Colori.azzurro : Colori.tenue),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(bottom: 10),
        child: Container(
          padding: const EdgeInsets.all(3),
          decoration: BoxDecoration(color: Colori.vetro, borderRadius: BorderRadius.circular(13), border: Border.all(color: Colori.bordo)),
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            _pulsante('vista-elenco', 'Elenco', Icons.view_agenda_rounded, !mosaico, () => onScegli(false)),
            const SizedBox(width: 2),
            _pulsante('vista-mosaico', 'Mosaico', Icons.grid_view_rounded, mosaico, () => onScegli(true)),
          ]),
        ),
      );
}

/// La sessione ha un allarme del Mac (contesto quasi pieno, ferma da tanto)?
bool haAllarmi(SessioneApp s) => s.contestoPct != null || s.bloccataMin != null;

/// Gli allarmi di una sessione, come nel titolo della sua tessera sul Mac: «◔ 87%» e «⏸ 12 min».
class Allarmi extends StatelessWidget {
  const Allarmi({super.key, required this.sessione, this.compatti = false});

  final SessioneApp sessione;

  /// Nel mosaico: solo il simbolo e il numero.
  final bool compatti;

  @override
  Widget build(BuildContext context) {
    final s = sessione;
    final c = s.contestoPct, b = s.bloccataMin;
    return Wrap(spacing: 6, runSpacing: 4, children: [
      if (c != null)
        _Etichetta(compatti ? '◔ $c%' : '◔ contesto al $c%', c >= 95 ? Colori.rosso : Colori.ambra, key: ValueKey('allarme-contesto-${s.id}')),
      if (b != null)
        _Etichetta(compatti ? '⏸ $b min' : '⏸ ferma da $b min', Colori.ambra, key: ValueKey('allarme-bloccata-${s.id}')),
    ]);
  }
}

/// Il mosaico compatto: una griglia di anteprime degli schermi; un tocco apre il terminale.
class GrigliaMosaico extends StatelessWidget {
  const GrigliaMosaico({super.key, required this.sessioni, required this.anteprime, required this.onTap});

  final List<SessioneApp> sessioni;
  final Map<BigInt, AnteprimaApp> anteprime;
  final ValueChanged<SessioneApp> onTap;

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, vincoli) {
        final colonne = vincoli.maxWidth >= 640 ? 3 : 2;
        return GridView.count(
          crossAxisCount: colonne,
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          padding: EdgeInsets.zero,
          mainAxisSpacing: 12,
          crossAxisSpacing: 12,
          childAspectRatio: 0.78,
          children: [
            for (final s in sessioni)
              TesseraMosaico(key: ValueKey('tessera-${s.id}'), sessione: s, anteprima: anteprime[s.id], onTap: () => onTap(s)),
          ],
        );
      });
}

/// Una tessera del mosaico: stato, nome, allarmi e l'anteprima dello schermo.
class TesseraMosaico extends StatelessWidget {
  const TesseraMosaico({super.key, required this.sessione, required this.anteprima, required this.onTap});

  final SessioneApp sessione;
  final AnteprimaApp? anteprima;
  final VoidCallback onTap;

  static const _cella = 10.0;

  @override
  Widget build(BuildContext context) {
    final s = sessione;
    final (colore, stato) = _sintesi(s.sintesi);
    final a = anteprima;
    return GestureDetector(
      onTap: onTap,
      child: Vetro(
        padding: const EdgeInsets.all(10),
        raggio: 16,
        bordo: colore.withValues(alpha: s.sintesi == 'aspetta_te' ? 0.7 : 0.3),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(shape: BoxShape.circle, color: colore, boxShadow: [BoxShadow(color: colore.withValues(alpha: 0.7), blurRadius: 6)]),
            ),
            const SizedBox(width: 6),
            Expanded(child: Text(s.nome, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w700))),
          ]),
          const SizedBox(height: 2),
          Text(stato, style: TextStyle(color: colore, fontSize: 11, fontWeight: FontWeight.w600)),
          if (haAllarmi(s)) ...[
            const SizedBox(height: 4),
            Allarmi(sessione: s, compatti: true),
          ],
          const SizedBox(height: 6),
          Expanded(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(10),
              child: Container(
                color: Colori.fondo,
                padding: const EdgeInsets.all(4),
                child: AnimatedSwitcher(
                  duration: durata,
                  child: a == null || a.linee.isEmpty
                      ? Align(
                          key: const ValueKey('senza'),
                          alignment: Alignment.topLeft,
                          child: Text(s.attivita.isNotEmpty ? s.attivita : s.compito,
                              maxLines: 6, overflow: TextOverflow.ellipsis, style: const TextStyle(color: Colori.tenue, fontSize: 11)),
                        )
                      : FittedBox(
                          key: ValueKey('anteprima-${s.id}'),
                          fit: BoxFit.contain,
                          alignment: Alignment.bottomLeft,
                          child: CustomPaint(
                            size: PittoreTerminale.misura(a.cols, a.linee.length, _cella),
                            painter: PittoreTerminale(
                              SchermoApp(id: a.id, cols: a.cols, righe: a.linee.length, cursoreColonna: 0, linee: a.linee, appCursore: false),
                              cella: _cella,
                            ),
                          ),
                        ),
                ),
              ),
            ),
          ),
        ]),
      ),
    );
  }
}
