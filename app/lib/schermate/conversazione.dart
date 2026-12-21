import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../custodia.dart';
import '../dettatura.dart';
import '../nucleo.dart';
import '../sblocco.dart';
import '../schermo.dart';
import '../tema.dart';
import 'attese.dart';
import 'mac.dart';
import 'messaggio.dart';
import 'terminale.dart';

class SchermataConversazione extends StatefulWidget {
  const SchermataConversazione({
    super.key,
    required this.id,
    required this.collegamento,
    required this.sblocco,
    this.custodia,
    this.dettatura,
  });

  final BigInt id;
  final Collegamento collegamento;
  final Sblocco sblocco;
  final Custodia? custodia;
  final Dettatura? dettatura;

  @override
  State<SchermataConversazione> createState() => _SchermataConversazioneState();
}

class _SchermataConversazioneState extends State<SchermataConversazione> {
  final _testo = TextEditingController();
  final _fuoco = FocusNode();
  final _scorri = ScrollController();
  final _messaggi = <MessaggioApp>[];
  late final StreamSubscription<NotiziaApp_Conversazione> _pagine;
  late final Timer _giro;
  String? _cartella;
  String? _uuid;
  String? _versione;
  String? _precedente;
  String? _errore;
  String? _ancora;
  NotiziaApp_Conversazione? _nuovaCoda;
  Timer? _invio;
  bool _uscita = false;
  bool _collegata = false;
  bool _fermata = false;
  bool _conSchede = false;
  int _passi = 0;
  bool _regolata = false;

  Collegamento get c => widget.collegamento;
  SessioneApp? get sessione => c.sessione(widget.id);

  @override
  void initState() {
    super.initState();
    _cartella = sessione?.cartella;
    _pagine = c.conversazioni.listen(_ricevi);
    c.addListener(_cambio);
    _fuoco.addListener(_ferma);
    _giro = Timer.periodic(const Duration(seconds: 2), (_) {
      if (_pronta && ModalRoute.isCurrentOf(context) == true) {
        c.nucleo.conversazione(widget.id, versione: _versione);
      }
    });
    _cambio();
    _leggiScala();
  }

  @override
  void dispose() {
    _giro.cancel();
    _invio?.cancel();
    _pagine.cancel();
    c.removeListener(_cambio);
    if (_fermata && !_uscita) c.nucleo.tieniFerma(widget.id, false);
    _fuoco.dispose();
    _testo.dispose();
    _scorri.dispose();
    super.dispose();
  }

  Future<void> _leggiScala() async {
    try {
      final passi = await widget.custodia?.scalaConversazione();
      if (mounted && !_regolata && passi != null) setState(() => _passi = passi.clamp(-2, 6));
    } on Exception {
      // Il portachiavi può essere bloccato. Resta la scala del sistema.
    }
  }

  Future<void> _regola(int delta) async {
    _regolata = true;
    setState(() => _passi += delta);
    try {
      await widget.custodia?.salvaScalaConversazione(_passi);
    } on Exception {
      if (mounted) ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Dimensione del testo non salvata')));
    }
  }

  bool get _pronta =>
      !_uscita &&
      c.stato == StatoCollegamento.collegato &&
      c.sessioniArrivate &&
      sessione?.inStandby == false &&
      sessione?.cartella == _cartella &&
      sessione?.uuid == _uuid;

  // Come nel terminale, mentre si scrive il coordinatore non interviene.
  void _ferma() {
    if (_uscita || (!_pronta && (_fuoco.hasFocus || !_fermata))) return;
    _fermata = _fuoco.hasFocus;
    c.nucleo.tieniFerma(widget.id, _fermata);
  }

  void _cambio() {
    if (_uscita) return;
    if (c.sessioniArrivate) {
      final s = sessione;
      if (s == null || (_cartella != null && s.cartella != _cartella) || (!s.inStandby && _uuid != null && s.uuid != _uuid)) {
        _uscita = true;
        if (ModalRoute.isCurrentOf(context) == true) Navigator.of(context).maybePop();
      } else {
        _cartella ??= s.cartella;
        if (!s.inStandby) _uuid ??= s.uuid;
      }
    }
    if (!_puoInviare && _invio != null) _interrompi();
    if (_pronta && !_collegata) {
      _versione = null;
      c.nucleo.conversazione(widget.id);
      if (_fuoco.hasFocus) _ferma();
    }
    _collegata = _pronta;
    if (c.stato == StatoCollegamento.revocato || _uscita) {
      _messaggi.clear();
      _nuovaCoda = null;
      _precedente = null;
      _ancora = null;
    }
    final schede = _attese.isNotEmpty;
    if (schede && !_conSchede && _ancora == null) _fissaLettura();
    _conSchede = schede;
    setState(() {});
  }

  Iterable<Attesa> get _attese => c.attese.where(
    (a) => switch (a) {
      Attesa_Permesso(:final id) || Attesa_Domanda(:final id) => id == widget.id,
      _ => false,
    },
  );

  bool get _richiesta => _attese.isNotEmpty || sessione?.sintesi == 'aspetta_te' || c.mockup.any((m) => m.id == widget.id);
  bool get _puoInviare =>
      _pronta &&
      _uuid?.isNotEmpty == true &&
      c.atteseArrivate &&
      !_richiesta &&
      (sessione?.sintesi == 'aspetta_prompt' || sessione?.sintesi == 'in_produzione');

  String get _stato {
    if (!_pronta) return 'Non collegato alla sessione';
    if (_richiesta) return 'Richiesta aperta';
    if (!_puoInviare) return 'Stato sconosciuto';
    return sessione?.sintesi == 'aspetta_prompt' ? 'Aspetta un prompt' : 'Al lavoro';
  }

  void _interrompi() {
    _invio?.cancel();
    _invio = null;
    if (ModalRoute.isCurrentOf(context) == true) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(const SnackBar(content: Text('Invio annullato. Controlla il testo nel terminale prima di riprovare.')));
    }
  }

  void _invia() {
    final testo = _testo.text;
    if (!_puoInviare || _invio != null || testo.trim().isEmpty) return;
    if (utf8.encode(testo).length > 1024 * 1024) {
      ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Messaggio troppo lungo. Dividilo in parti più brevi.')));
      return;
    }
    c.nucleo.scrivi(widget.id, testo, prompt: _uuid);
    _testo.clear();
    // L'agente deve distinguere l'incolla dal tasto Invio. Se arriva una
    // richiesta nel frattempo non si preme il tasto e non si ritenta da soli.
    _invio = Timer(const Duration(milliseconds: 400), () {
      if (_puoInviare && ModalRoute.isCurrentOf(context) == true) {
        c.nucleo.tasto(widget.id, TastoApp.invio, prompt: _uuid);
        _invio = null;
      } else {
        _interrompi();
      }
      setState(() {});
    });
    setState(() {});
  }

  // Quando si risale, i messaggi e le schede nuovi si aggiungono dall'altro
  // lato dell'ancora. Le righe già visibili restano dove sono.
  void _fissaLettura() {
    if (!_scorri.hasClients || _scorri.position.extentBefore <= 1) {
      if (_ancora != null && _scorri.hasClients) _scorri.jumpTo(0);
      _ancora = null;
    } else if (_messaggi.isNotEmpty) {
      _ancora ??= _messaggi.last.chiave;
    }
  }

  void _ricevi(NotiziaApp_Conversazione pagina) {
    if (!_pronta || pagina.id != widget.id) return;
    if (pagina.prima != null && pagina.prima != _precedente) return;
    if (pagina.errore != null) {
      setState(() {
        _errore = pagina.errore;
        _versione = null;
      });
      return;
    }
    _fissaLettura();
    setState(() {
      _errore = null;
      if (pagina.prima != null) {
        _messaggi.insertAll(0, pagina.messaggi);
        _precedente = pagina.precedente;
        return;
      }
      _versione = pagina.versione;
      // Sovrascrivi la parte comune: una chiamata può ora avere un risultato.
      final prima = pagina.messaggi.firstOrNull?.chiave;
      final da = _messaggi.indexWhere((m) => m.chiave == prima);
      // Più di una pagina dall'ultimo giro. Non accostare due parti
      // separate della cronologia né buttare via quella in lettura.
      if (da < 0 && _ancora != null && pagina.precedente != null) {
        _nuovaCoda = pagina;
        return;
      }
      _nuovaCoda = null;
      if (da <= 0) {
        _messaggi.clear();
        _precedente = pagina.precedente;
      } else {
        _messaggi.removeRange(da, _messaggi.length);
      }
      _messaggi.addAll(pagina.messaggi);
    });
  }

  void _mostraNuovi() {
    final pagina = _nuovaCoda;
    if (pagina == null || !_pronta) return;
    _scorri.jumpTo(_scorri.position.minScrollExtent);
    _ricevi(pagina);
  }

  Future<void> _terminale() async {
    if (_uscita) return;
    _fuoco.unfocus();
    await Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => SchermataTerminale(id: widget.id, collegamento: c, dettatura: widget.dettatura),
      ),
    );
    if (!mounted) return;
    if (_uscita) {
      Navigator.of(context).maybePop();
    } else if (_pronta) {
      c.nucleo.conversazione(widget.id, versione: _versione);
    }
  }

  Widget _cronologia() {
    const centro = ValueKey('cronologia');
    final indice = _ancora == null ? -1 : _messaggi.indexWhere((m) => m.chiave == _ancora);
    final fino = indice < 0 ? _messaggi.length : indice + 1;
    Widget messaggio(MessaggioApp m) => MessaggioConversazione(key: ValueKey(m.chiave), messaggio: m);
    final schede = [
      if (_pronta)
        for (final a in _attese)
          Padding(
            key: ValueKey(chiaveAttesa(a)),
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: SchedaAttesa(attesa: a, collegamento: c, sblocco: widget.sblocco),
          ),
      if (_nuovaCoda != null)
        Center(
          child: PulsanteVetro(testo: 'Nuovi messaggi', onPressed: _pronta ? _mostraNuovi : null),
        ),
      if (_errore != null || _messaggi.isEmpty)
        Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            children: [
              Text(
                _errore ?? (_versione == null ? 'In attesa della conversazione…' : 'Ancora nessun messaggio'),
                textAlign: TextAlign.center,
              ),
              if (_errore != null) ...[const SizedBox(height: 12), PulsanteVetro(testo: 'Apri il terminale', onPressed: _terminale)],
            ],
          ),
        ),
    ];
    return CustomScrollView(
      controller: _scorri,
      reverse: true,
      center: centro,
      slivers: [
        if (indice >= 0) SliverList.list(children: [for (final m in _messaggi.skip(fino)) messaggio(m), ...schede.reversed]),
        SliverList.list(
          key: centro,
          children: [
            if (indice < 0) ...schede,
            for (var i = fino - 1; i >= 0; i--) messaggio(_messaggi[i]),
            if (_precedente != null)
              Center(
                child: PulsanteVetro(
                  testo: 'Messaggi precedenti',
                  onPressed: _pronta ? () => c.nucleo.conversazione(widget.id, prima: _precedente) : null,
                ),
              ),
          ],
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final scala = MediaQuery.textScalerOf(context);
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(
        toolbarHeight: math.max(kToolbarHeight, scala.scale(44)),
        titleSpacing: 0,
        title: Semantics(namesRoute: true, label: 'Conversazione', child: TitoloMac(c, sessione?.nome ?? 'Sessione')),
        actions: [
          IconButton(
            tooltip: 'Riduci il testo',
            onPressed: _passi > -2 ? () => _regola(-1) : null,
            icon: const Icon(Icons.text_decrease_rounded),
          ),
          IconButton(
            tooltip: 'Ingrandisci il testo',
            onPressed: _passi < 6 ? () => _regola(1) : null,
            icon: const Icon(Icons.text_increase_rounded),
          ),
          PopupMenuButton<String>(
            tooltip: 'Altre opzioni',
            icon: const Icon(Icons.more_horiz_rounded),
            onSelected: (_) => _terminale(),
            itemBuilder: (_) => const [PopupMenuItem(value: 'terminale', child: Text('Terminale'))],
          ),
        ],
      ),
      body: SafeArea(
        top: false,
        minimum: const EdgeInsets.all(8),
        child: MediaQuery(
          data: MediaQuery.of(context).copyWith(textScaler: _Scala(scala, 1 + _passi / 10)),
          child: Column(
            children: [
              Expanded(child: _cronologia()),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 6),
                child: Semantics(
                  liveRegion: true,
                  child: Text(_stato, style: TextStyle(color: _richiesta ? Colori.ambra : Colori.testo)),
                ),
              ),
              CampoConVoce(
                controller: _testo,
                focusNode: _fuoco,
                onInvia: _puoInviare && _invio == null ? _invia : null,
                suggerimento: 'Scrivi un messaggio…',
                dettatura: widget.dettatura,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Preserva anche la scala non lineare di Android.
class _Scala extends TextScaler {
  const _Scala(this.sistema, this.fattore);
  final TextScaler sistema;
  final double fattore;

  @override
  double scale(double fontSize) => sistema.scale(fontSize) * fattore;

  @override
  double get textScaleFactor => scale(16) / 16;
}
