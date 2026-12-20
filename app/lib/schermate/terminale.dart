import 'dart:async';

import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../dettatura.dart';
import '../nucleo.dart';
import '../schermo.dart';
import '../tema.dart';
import 'mac.dart';

/// Lo schermo di una sessione, con il campo per scrivere e i tasti che la tastiera non ha.
class SchermataTerminale extends StatefulWidget {
  const SchermataTerminale({super.key, required this.id, required this.collegamento, this.dettatura});

  final BigInt id;
  final Collegamento collegamento;
  final Dettatura? dettatura;

  @override
  State<SchermataTerminale> createState() => _SchermataTerminaleState();
}

class _SchermataTerminaleState extends State<SchermataTerminale> {
  final _testo = TextEditingController();
  final _fuoco = FocusNode();
  bool _fermata = false;
  bool _uscita = false;
  bool _daRiaprire = false;
  String? _cartella;

  /// Quante righe indietro nello storico si sta guardando (0: in fondo, dal vivo).
  int _indietro = 0;

  /// Le righe chieste e non ancora mandate: un trascinamento diventa poche richieste.
  int _daMandare = 0;
  Timer? _manda;

  @override
  void initState() {
    super.initState();
    _cartella = widget.collegamento.sessione(widget.id)?.cartella;
    widget.collegamento.guarda(this, widget.id);
    widget.collegamento.addListener(_cambio);
    // Mentre scrivi, il coordinatore non scrive nella stessa sessione.
    _fuoco.addListener(() => _ferma(_fuoco.hasFocus));
  }

  void _ferma(bool f) {
    if (_uscita || f == _fermata) return;
    _fermata = f;
    widget.collegamento.nucleo.tieniFerma(widget.id, f);
  }

  void _cambio() {
    if (_uscita) return;
    final c = widget.collegamento;
    if (c.sessioniArrivate) {
      final s = c.sessione(widget.id);
      // Anche se il custode ha riusato il numero, la bozza non deve
      // passare al terminale di un altro progetto.
      if (s == null || (_cartella != null && s.cartella != _cartella)) {
        _uscita = true;
        if (ModalRoute.isCurrentOf(context) == true) Navigator.of(context).maybePop();
        return;
      }
      _cartella ??= s.cartella;
    }
    if (!c.attivo && c.stato == null && !c.sessioniArrivate) _daRiaprire = true;
    if (_daRiaprire && _pronta && ModalRoute.isCurrentOf(context) == true) {
      _daRiaprire = false;
      c.guarda(this, widget.id);
      if (_fermata) c.nucleo.tieniFerma(widget.id, true);
    }
    setState(() {});
  }

  /// Il dito trascina oltre il bordo: `righe` positive vanno indietro nello storico. In fondo
  /// non si va oltre (in un programma a schermo intero diventerebbero frecce).
  void _storico(int righe) {
    final r = righe < -_indietro ? -_indietro : righe;
    if (r == 0) return;
    final prima = _indietro;
    _indietro += r;
    _daMandare += r;
    _manda ??= Timer(const Duration(milliseconds: 120), _svuota);
    if ((prima == 0) != (_indietro == 0)) setState(() {});
  }

  void _svuota() {
    _manda?.cancel();
    _manda = null;
    final n = _daMandare;
    _daMandare = 0;
    if (n != 0) widget.collegamento.nucleo.scorri(widget.id, n);
  }

  /// Torna allo schermo dal vivo.
  void _inFondo() {
    if (_indietro == 0 && _daMandare == 0) return;
    _storico(-_indietro);
    _svuota();
    setState(() {});
  }

  @override
  void dispose() {
    _manda?.cancel();
    widget.collegamento.removeListener(_cambio);
    _ferma(false);
    widget.collegamento.smetti(this);
    _fuoco.dispose();
    _testo.dispose();
    super.dispose();
  }

  bool get _pronta {
    final c = widget.collegamento;
    return !_uscita && c.stato == StatoCollegamento.collegato && c.sessioniArrivate && c.sessione(widget.id)?.inStandby == false;
  }

  bool _puoScrivere() {
    if (_pronta) return true;
    avvisaScollegato(context, widget.collegamento);
    return false;
  }

  void _invia() {
    if (!_puoScrivere()) return;
    _inFondo();
    final t = _testo.text;
    if (t.isNotEmpty) widget.collegamento.nucleo.scrivi(widget.id, t);
    widget.collegamento.nucleo.tasto(widget.id, TastoApp.invio);
    _testo.clear();
  }

  void _tasto(TastoApp t) {
    if (!_puoScrivere()) return;
    _inFondo();
    widget.collegamento.nucleo.tasto(widget.id, t);
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.collegamento.sessione(widget.id);
    final schermo = widget.collegamento.schermo;
    final mio = schermo != null && schermo.id == widget.id ? schermo : null;
    final tasti = <(String, VoidCallback)>[
      ('Esc', () => _tasto(TastoApp.esc)),
      ('Tab', () => _tasto(TastoApp.tab)),
      ('⇧Tab', () => _tasto(TastoApp.shiftTab)),
      ('↑', () => _tasto(TastoApp.su)),
      ('↓', () => _tasto(TastoApp.giu)),
      ('←', () => _tasto(TastoApp.sinistra)),
      ('→', () => _tasto(TastoApp.destra)),
      ('⌃C', () => _tasto(TastoApp.ctrlC)),
      ('/', () {
        if (!_puoScrivere()) return;
        _inFondo();
        widget.collegamento.nucleo.scrivi(widget.id, '/');
      }),
      ('Invio', () => _tasto(TastoApp.invio)),
    ];
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (widget.collegamento.nomeMac != null) EtichettaMac(widget.collegamento),
          Text(s?.nome ?? 'Sessione', style: const TextStyle(fontWeight: FontWeight.w700)),
          if (widget.collegamento.nomeMac == null && s != null && s.attivita.isNotEmpty)
            Text(s.attivita, style: const TextStyle(fontSize: 12, color: Colori.tenue), overflow: TextOverflow.ellipsis),
        ]),
      ),
      body: SafeArea(
        top: false,
        child: Column(children: [
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8),
              child: Stack(children: [
                Positioned.fill(child: VistaSchermo(schermo: mio, onStorico: _storico)),
                // Mentre guardi lo storico, un tocco riporta allo schermo dal vivo.
                Positioned(
                  right: 12,
                  bottom: 12,
                  child: AnimatedSwitcher(
                    duration: durata,
                    transitionBuilder: passaggio,
                    child: _indietro > 0
                        ? Material(
                            key: const ValueKey('in-fondo'),
                            color: Colori.vetro,
                            shape: const StadiumBorder(side: BorderSide(color: Colori.bordo)),
                            child: InkWell(
                              customBorder: const StadiumBorder(),
                              onTap: _inFondo,
                              child: const Padding(
                                padding: EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                                child: Row(mainAxisSize: MainAxisSize.min, children: [
                                  Icon(Icons.arrow_downward_rounded, size: 16),
                                  SizedBox(width: 6),
                                  Text('In fondo', style: TextStyle(fontWeight: FontWeight.w600)),
                                ]),
                              ),
                            ),
                          )
                        : const SizedBox.shrink(key: ValueKey('dal-vivo')),
                  ),
                ),
              ]),
            ),
          ),
          SizedBox(
            height: 52,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              children: [
                for (final (etichetta, azione) in tasti) Padding(padding: const EdgeInsets.only(right: 6), child: _Tasto(etichetta, azione)),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
            child: CampoConVoce(
              key: const ValueKey('scrivi-terminale'),
              controller: _testo,
              focusNode: _fuoco,
              onInvia: _invia,
              dettatura: widget.dettatura,
              suggerimento: 'Scrivi a ${s?.nome ?? 'Claude'}…',
            ),
          ),
        ]),
      ),
    );
  }
}

class _Tasto extends StatelessWidget {
  const _Tasto(this.etichetta, this.azione);

  final String etichetta;
  final VoidCallback azione;

  @override
  Widget build(BuildContext context) => Material(
        color: Colori.vetro,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10), side: const BorderSide(color: Colori.bordo)),
        child: InkWell(
          borderRadius: BorderRadius.circular(10),
          onTap: azione,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: Center(child: Text(etichetta, style: const TextStyle(fontWeight: FontWeight.w600))),
          ),
        ),
      );
}
