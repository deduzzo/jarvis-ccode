import 'dart:async';

import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../tema.dart';
import 'mac.dart';
import 'attese.dart';

/// Il permesso arrivato con una notifica e toccato su «Consenti»: si mostra il comando decifrato
/// per intero, da leggere fino in fondo; Consenti chiede la biometria e manda l'impronta di
/// questo contenuto, che il Mac confronta con il suo. I pulsanti si accendono a Mac collegato.
class SchermataNotifica extends StatefulWidget {
  const SchermataNotifica({super.key, required this.notifica, required this.collegamento, required this.sblocco});

  final NotificaApp notifica;
  final Collegamento collegamento;
  final Sblocco sblocco;

  /// Quanto aspettare, a Mac collegato, che arrivino le richieste aperte.
  static const attesaRichieste = Duration(seconds: 3);

  @override
  State<SchermataNotifica> createState() => _SchermataNotificaState();
}

class _SchermataNotificaState extends State<SchermataNotifica> {
  bool _vista = false;
  bool _chiusa = false;
  Timer? _attendi;

  late final Attesa_Permesso _attesa = Attesa_Permesso(
    richiesta: widget.notifica.numero,
    id: widget.notifica.sessione,
    sessione: widget.notifica.nome,
    strumento: widget.notifica.strumento,
    dettaglio: widget.notifica.dettaglio,
    completo: true,
  );

  @override
  void initState() {
    super.initState();
    widget.collegamento.addListener(_cambio);
    // Se il Mac è già collegato la richiesta si guarda subito: aperta ora vuol dire che, quando
    // sparirà, è perché qualcuno l'ha risposta, non perché era già chiusa.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _cambio();
    });
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    _attendi?.cancel();
    super.dispose();
  }

  /// Quando il Mac non ha più la richiesta (risposta o chiusa), la pagina si chiude. Appena
  /// collegato il Mac manda prima le sessioni e poi, un po' dopo, le richieste aperte: una
  /// richiesta mai vista si dà per chiusa solo dopo [attesaRichieste] di collegamento senza.
  void _cambio() {
    final c = widget.collegamento;
    if (c.stato != StatoCollegamento.collegato || !c.sessioniArrivate) {
      _attendi?.cancel();
      _attendi = null;
      return setState(() {});
    }
    // Stesso numero e stesso contenuto: un numero riusato (Mac riavviato) non è questa richiesta.
    final aperta = c.attese.any((a) => firmaAttesa(a) == firmaAttesa(_attesa));
    if (aperta) {
      _vista = true;
      _attendi?.cancel();
      _attendi = null;
    } else if (!_chiusa) {
      if (_vista) return _chiudi(null);
      _attendi ??= Timer(SchermataNotifica.attesaRichieste, () {
        if (mounted && !_vista) _chiudi('Questa richiesta sul Mac è già chiusa');
      });
    }
    setState(() {});
  }

  void _chiudi(String? avviso) {
    if (_chiusa) return;
    _chiusa = true;
    _attendi?.cancel();
    if (avviso != null) ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(content: Text(avviso)));
    if (ModalRoute.isCurrentOf(context) == true) Navigator.of(context).maybePop();
  }

  @override
  Widget build(BuildContext context) {
    final collegato = widget.collegamento.stato == StatoCollegamento.collegato;
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: TitoloMac(widget.collegamento, widget.notifica.titolo)),
      body: Sfondo(
        child: SafeArea(
          top: false,
          child: ListView(padding: const EdgeInsets.all(16), children: [
            AnimatedSwitcher(
              duration: durata,
              child: collegato
                  ? const SizedBox.shrink()
                  : const Padding(
                      padding: EdgeInsets.only(bottom: 12),
                      child: Row(children: [
                        Icon(Icons.sync_rounded, size: 18, color: Colori.azzurro),
                        SizedBox(width: 10),
                        Text('Collegamento al Mac…', style: TextStyle(color: Colori.tenue)),
                      ]),
                    ),
            ),
            AnimatedOpacity(
              duration: durata,
              opacity: collegato ? 1 : 0.5,
              child: IgnorePointer(
                ignoring: !collegato,
                child: SchedaAttesa(attesa: _attesa, collegamento: widget.collegamento, sblocco: widget.sblocco),
              ),
            ),
          ]),
        ),
      ),
    );
  }
}
