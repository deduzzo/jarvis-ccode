import 'dart:async';

import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../dettatura.dart';
import '../lettore.dart';
import '../nucleo.dart';
import '../schermo.dart';
import '../tema.dart';
import 'mac.dart';

/// Il coordinatore come una chat: le bolle lette dalla sua conversazione (o il suo schermo), il
/// campo per scrivergli (anche a voce) e il modo (spento, Claude, Codex). Le risposte si possono
/// ascoltare; con «mani libere» il telefono, dopo averle lette, ascolta la domanda successiva e la
/// manda dopo tre secondi, mostrandola e lasciando il tempo di annullarla. Solo testo: il
/// coordinatore non approva permessi, e la voce nemmeno.
class SchermataCoordinatore extends StatefulWidget {
  const SchermataCoordinatore({super.key, required this.collegamento, this.dettatura, this.lettore});

  final Collegamento collegamento;
  final Dettatura? dettatura;
  final Lettore? lettore;

  /// Ogni quanto si rileggono le risposte mentre la chat è aperta.
  static const giro = Duration(seconds: 4);

  /// Il tempo per annullare un invio a mani libere.
  static const conto = 3;

  @override
  State<SchermataCoordinatore> createState() => _SchermataCoordinatoreState();
}

class _SchermataCoordinatoreState extends State<SchermataCoordinatore> {
  final _testo = TextEditingController();
  BigInt? _guardato;
  bool _bolle = true;
  bool _ascolta = false;
  bool _maniLibere = false;
  Timer? _giro;

  /// L'ultima risposta del coordinatore già vista o letta: si legge solo ciò che arriva dopo.
  String? _ultima;
  bool _primaLettura = true;
  bool _inLettura = false;

  /// Il conto alla rovescia di un invio a mani libere (null: nessuno).
  int? _mancano;
  Timer? _contoTimer;
  Timer? _dopo;

  @override
  void initState() {
    super.initState();
    widget.collegamento.addListener(_cambio);
    _giro = Timer.periodic(SchermataCoordinatore.giro, (_) => _chiedi());
    _cambio();
  }

  BigInt? get _id {
    final c = widget.collegamento;
    final id = c.coordinatore?.id;
    if (id != null) return id;
    for (final s in c.sessioni) {
      if (s.tipo == 'coordinatore') return s.id;
    }
    return null;
  }

  void _chiedi() {
    final id = _id;
    if (id != null && widget.collegamento.stato == StatoCollegamento.collegato) widget.collegamento.nucleo.ultimeRisposte(id);
  }

  void _cambio() {
    final id = _id;
    if (id != _guardato) {
      _guardato = id;
      _primaLettura = true;
      if (id != null) {
        widget.collegamento.guarda(this, id);
        widget.collegamento.nucleo.ultimeRisposte(id);
      } else {
        widget.collegamento.smetti(this);
      }
    }
    _nuoveRisposte();
    if (mounted) setState(() {});
  }

  List<VoceApp> get _voci {
    final c = widget.collegamento;
    return c.vociDi != null && c.vociDi == _id ? c.voci : const [];
  }

  /// Una risposta nuova del coordinatore: si legge se l'ascolto è acceso (mai la storia vecchia).
  void _nuoveRisposte() {
    final v = _voci;
    if (v.isEmpty) return;
    final ultima = v.last.ruolo == 'coordinatore' ? v.last.testo : null;
    if (_primaLettura) {
      _primaLettura = false;
      _ultima = ultima;
      return;
    }
    if (ultima == null || ultima == _ultima) return;
    _ultima = ultima;
    if (_ascolta) _leggi(ultima);
  }

  Future<void> _leggi(String testo) async {
    final l = widget.lettore;
    if (l == null) return;
    _inLettura = true;
    await l.leggi(daLeggere(testo));
    _inLettura = false;
    if (mounted && _maniLibere && _mancano == null) await _ascoltaDomanda();
  }

  /// Mani libere: ascolta la domanda e, finita, la manda dopo il conto alla rovescia.
  Future<void> _ascoltaDomanda() async {
    final d = widget.dettatura;
    if (d == null || !await d.disponibile()) return;
    _testo.clear();
    await d.ascolta((testo, finale) {
      if (!mounted || !_maniLibere) return;
      _testo.value = TextEditingValue(text: testo, selection: TextSelection.collapsed(offset: testo.length));
      if (finale && testo.trim().isNotEmpty) _avviaConto();
    });
  }

  void _avviaConto() {
    _contoTimer?.cancel();
    setState(() => _mancano = SchermataCoordinatore.conto);
    _contoTimer = Timer.periodic(const Duration(seconds: 1), (t) {
      if (!mounted) return t.cancel();
      final m = (_mancano ?? 1) - 1;
      if (m <= 0) {
        t.cancel();
        setState(() => _mancano = null);
        _inviaAMani();
      } else {
        setState(() => _mancano = m);
      }
    });
  }

  /// Il coordinatore aspetta una risposta (un permesso, una domanda nel suo terminale): un
  /// invio automatico potrebbe rispondere al posto dell'utente. Lì la voce non manda niente.
  bool get _aspettaTe {
    final id = _id;
    final c = widget.collegamento;
    return c.attese.any((a) => switch (a) {
          Attesa_Permesso(id: final i) || Attesa_Domanda(id: final i) => i == id,
          _ => false,
        }) ||
        c.sessioni.any((s) => s.id == id && s.sintesi == 'aspetta_te');
  }

  /// L'invio a mani libere: solo testo non vuoto, solo se il coordinatore non aspetta te.
  void _inviaAMani() {
    if (_testo.text.trim().isEmpty) return;
    if (_aspettaTe) {
      ScaffoldMessenger.maybeOf(context)?.showSnackBar(
        const SnackBar(content: Text('Il coordinatore aspetta una tua risposta: niente invio a voce. Rispondi tu.')),
      );
      return;
    }
    _invia();
  }

  void _annullaConto() {
    _contoTimer?.cancel();
    setState(() => _mancano = null);
  }

  Future<void> _cambiaManiLibere(bool si) async {
    if (si) {
      final d = widget.dettatura;
      if (d == null || !await d.disponibile()) {
        if (mounted) {
          ScaffoldMessenger.maybeOf(context)?.showSnackBar(
            const SnackBar(content: Text('Mani libere non disponibile: permetti microfono e riconoscimento vocale')),
          );
        }
        return;
      }
    } else {
      _contoTimer?.cancel();
      _mancano = null;
      await widget.dettatura?.ferma();
    }
    if (!mounted) return;
    setState(() {
      _maniLibere = si;
      if (si) _ascolta = true;
    });
    if (si && !_inLettura) await _ascoltaDomanda();
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    _giro?.cancel();
    _contoTimer?.cancel();
    _dopo?.cancel();
    widget.lettore?.ferma();
    if (_maniLibere) widget.dettatura?.ferma();
    if (_guardato != null) widget.collegamento.smetti(this);
    _testo.dispose();
    super.dispose();
  }

  void _invia() {
    final id = _id;
    if (id == null) return;
    _contoTimer?.cancel();
    _mancano = null;
    if (widget.collegamento.stato != StatoCollegamento.collegato) {
      return avvisaScollegato(context, widget.collegamento);
    }
    final t = _testo.text;
    if (t.isNotEmpty) widget.collegamento.nucleo.scrivi(id, t);
    widget.collegamento.nucleo.tasto(id, TastoApp.invio);
    _testo.clear();
    setState(() {});
    // La risposta arriva fra poco: si rilegge prima del giro.
    _dopo?.cancel();
    _dopo = Timer(const Duration(seconds: 2), _chiedi);
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.collegamento;
    final modo = c.coordinatore?.modo ?? (_id != null ? 'claude' : 'nessuno');
    final voce = c.coordinatore?.voce ?? false;
    final id = _id;
    final schermo = c.schermo;
    final mio = id != null && schermo != null && schermo.id == id ? schermo : null;
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(
        title: TitoloMac(widget.collegamento, 'Coordinatore'),
        actions: [
          IconButton(
            tooltip: _bolle ? 'Mostra lo schermo' : 'Mostra la chat',
            onPressed: () => setState(() => _bolle = !_bolle),
            icon: Icon(_bolle ? Icons.terminal_rounded : Icons.forum_rounded),
          ),
          if (widget.lettore != null)
            IconButton(
              tooltip: _ascolta ? 'Smetti di leggere le risposte' : 'Leggi le risposte ad alta voce',
              onPressed: () {
                if (_ascolta) widget.lettore?.ferma();
                setState(() => _ascolta = !_ascolta);
              },
              icon: Icon(_ascolta ? Icons.volume_up_rounded : Icons.volume_off_rounded, color: _ascolta ? Colori.azzurro : null),
            ),
        ],
      ),
      body: SafeArea(
        top: false,
        child: Column(children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
            child: Wrap(children: [
              for (final (valore, etichetta) in const [('nessuno', 'Spento'), ('claude', 'Claude'), ('codex', 'Codex')])
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: ChoiceChip(
                    key: ValueKey('modo-$valore'),
                    label: Text(etichetta),
                    selected: modo == valore,
                    onSelected: (_) => widget.collegamento.nucleo.scegliCoordinatore(valore, voce),
                    selectedColor: Colori.viola.withValues(alpha: 0.35),
                    backgroundColor: Colori.vetro,
                    side: const BorderSide(color: Colori.bordo),
                  ),
                ),
              if (widget.dettatura != null && widget.lettore != null && id != null)
                FilterChip(
                  key: const ValueKey('mani-libere'),
                  label: const Text('Mani libere'),
                  selected: _maniLibere,
                  onSelected: _cambiaManiLibere,
                  selectedColor: Colori.azzurro.withValues(alpha: 0.3),
                  backgroundColor: Colori.vetro,
                  side: const BorderSide(color: Colori.bordo),
                ),
            ]),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8),
              child: id == null
                  ? const Center(
                      child: Padding(
                        padding: EdgeInsets.all(24),
                        child: Text('Il coordinatore è spento: scegli Claude o Codex per accenderlo.', textAlign: TextAlign.center, style: TextStyle(color: Colori.tenue)),
                      ),
                    )
                  : AnimatedSwitcher(
                      duration: durata,
                      transitionBuilder: passaggio,
                      child: _bolle
                          ? Bolle(key: const ValueKey('bolle'), voci: _voci, errore: c.vociDi == id ? c.erroreVoci : null)
                          : VistaSchermo(key: const ValueKey('schermo'), schermo: mio),
                    ),
            ),
          ),
          AnimatedSize(
            duration: durata,
            child: _mancano == null
                ? const SizedBox(width: double.infinity)
                : Padding(
                    padding: const EdgeInsets.fromLTRB(12, 8, 12, 0),
                    child: Vetro(
                      bordo: Colori.azzurro.withValues(alpha: 0.6),
                      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                      child: Row(children: [
                        const Icon(Icons.timer_rounded, color: Colori.azzurro),
                        const SizedBox(width: 10),
                        Expanded(child: Text('Invio fra $_mancano s', style: const TextStyle(fontWeight: FontWeight.w600))),
                        PulsanteVetro(testo: 'Annulla', onPressed: _annullaConto),
                      ]),
                    ),
                  ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 8, 8, 8),
            child: CampoConVoce(
              controller: _testo,
              onInvia: id == null ? null : _invia,
              dettatura: _maniLibere ? null : widget.dettatura,
              suggerimento: id == null ? 'Coordinatore spento' : (_maniLibere ? 'Parla: ti ascolto…' : 'Chiedi al coordinatore…'),
            ),
          ),
        ]),
      ),
    );
  }
}

/// La chat: le tue domande a destra, le risposte del coordinatore a sinistra.
class Bolle extends StatelessWidget {
  const Bolle({super.key, required this.voci, this.errore});

  final List<VoceApp> voci;
  final String? errore;

  @override
  Widget build(BuildContext context) {
    if (voci.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Text(errore ?? 'Ancora nessun messaggio: scrivi al coordinatore.', textAlign: TextAlign.center, style: const TextStyle(color: Colori.tenue)),
        ),
      );
    }
    return ListView.builder(
      reverse: true,
      padding: const EdgeInsets.symmetric(vertical: 8),
      itemCount: voci.length,
      itemBuilder: (_, i) {
        final v = voci[voci.length - 1 - i];
        final mia = v.ruolo == 'utente';
        return Align(
          alignment: mia ? Alignment.centerRight : Alignment.centerLeft,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: MediaQuery.sizeOf(context).width * 0.82),
            child: Container(
              margin: const EdgeInsets.symmetric(vertical: 4),
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
              decoration: BoxDecoration(
                gradient: mia ? LinearGradient(colors: [Colori.viola.withValues(alpha: 0.55), Colori.azzurro.withValues(alpha: 0.35)]) : null,
                color: mia ? null : Colori.vetro,
                borderRadius: BorderRadius.only(
                  topLeft: const Radius.circular(16),
                  topRight: const Radius.circular(16),
                  bottomLeft: Radius.circular(mia ? 16 : 4),
                  bottomRight: Radius.circular(mia ? 4 : 16),
                ),
                border: Border.all(color: Colori.bordo),
              ),
              child: SelectableText(v.testo, style: const TextStyle(height: 1.35)),
            ),
          ),
        );
      },
    );
  }
}
