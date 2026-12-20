import 'dart:async';
import 'dart:ui';

import 'package:app_links/app_links.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'collegamento.dart';
import 'custodia.dart';
import 'dettatura.dart';
import 'lettore.dart';
import 'mac_abbinati.dart';
import 'notifiche.dart';
import 'prova.dart';
import 'riquadro.dart';
import 'nucleo.dart';
import 'sblocco.dart';
import 'schermate/abbina.dart';
import 'schermate/coordinatore.dart';
import 'schermate/terminale.dart';
import 'schermate/notifica.dart';
import 'schermate/sessioni.dart';
import 'tema.dart';

/// I link `jarvisccode://abbina` valgono solo nelle build di prova (simulatore, emulatore,
/// test): un link arriva da fuori, da una pagina o da un messaggio, e non deve poter proporre
/// un Mac. Sul telefono vero si abbina solo dallo scanner dentro l'app.
const linkDiProva = kDebugMode || bool.fromEnvironment('JARVIS_LINK_DI_PROVA');

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await caricaNucleo();
  runApp(JarvisApp(
    nucleo: NucleoRust(),
    custodia: CustodiaPortachiavi(),
    biometria: BiometriaVera(),
    dettatura: DettaturaVera(),
    lettore: LettoreVero(),
    notifiche: NotificheNative(),
    riquadro: RiquadroNativo(),
    link: linkDiProva ? AppLinks().uriLinkStream.map((u) => u.toString()) : const Stream.empty(),
  ));
}

/// L'app: sblocco obbligatorio, poi abbinamento o sessioni.
class JarvisApp extends StatefulWidget {
  const JarvisApp({
    super.key,
    required this.nucleo,
    required this.custodia,
    required this.biometria,
    required this.link,
    this.fotocamera = true,
    this.accettaLink = linkDiProva,
    this.adesso = DateTime.now,
    this.dettatura,
    this.lettore,
    this.vistaWeb = true,
    this.notifiche = const NotificheAssenti(),
    this.riquadro = const RiquadroAssente(),
    this.nucleoProva = NucleoProva.new,
    this.secondoNucleoProva = NucleoProva.secondo,
  });

  final Nucleo nucleo;
  final Custodia custodia;
  final Biometria biometria;

  /// Gli indirizzi `jarvisccode://abbina…` aperti dal sistema.
  final Stream<String> link;

  /// Le prove la spengono: niente fotocamera nei test.
  final bool fotocamera;

  /// Falso nelle build di release: i link in arrivo si ignorano.
  final bool accettaLink;

  /// L'orologio per i minuti in sfondo (le prove lo spostano).
  final DateTime Function() adesso;

  /// La dettatura per i campi: `null` la nasconde (prove).
  final Dettatura? dettatura;

  /// La voce che legge le risposte del coordinatore: `null` la nasconde (prove).
  final Lettore? lettore;

  /// Le prove la spengono: niente vista web.
  final bool vistaWeb;

  /// Le notifiche del sistema (le prove ne usano di finte).
  final Notifiche notifiche;

  /// Il widget della schermata Home e la Live Activity: solo il numero delle attese.
  final Riquadro riquadro;

  /// I due Mac finti, nuovi a ogni ingresso nella prova.
  final Nucleo Function() nucleoProva;
  final Nucleo Function() secondoNucleoProva;

  @override
  State<JarvisApp> createState() => _JarvisAppState();
}

class _JarvisAppState extends State<JarvisApp> with WidgetsBindingObserver {
  late final Sblocco sblocco = Sblocco(widget.biometria);
  late final mac = MacAbbinati(widget.nucleo, widget.custodia, widget.notifiche, widget.riquadro);
  final _navigatore = GlobalKey<NavigatorState>();
  StreamSubscription<String>? _link;
  Uint8List? _segreto;
  String? _filtro;
  String? _filtroProva;
  Future<void> _salvataggioFiltro = Future.value();
  bool _pronto = false;
  String? _linkInArrivo;
  bool _privato = false;
  bool _daSfondo = false;
  bool _abbinaAltro = false;
  AppLifecycleState? _vita;
  String? _erroreAvvio;
  Timer? _orologio;
  final _messaggi = GlobalKey<ScaffoldMessengerState>();
  StreamSubscription<RispostaNotifica>? _tocchi;

  /// Nessun dato della prova passa dal portachiavi, dalle notifiche o dal riquadro.
  List<Collegamento>? _prova;

  /// Un tocco su una notifica arrivato prima dello sblocco: si gestisce dopo.
  RispostaNotifica? _sospesa;
  bool _inizialeLetta = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    // Anche in primo piano: cinque minuti senza tocchi e si richiude.
    _orologio = Timer.periodic(const Duration(seconds: 15), (_) => sblocco.controlla(widget.adesso()));
    _tocchi = widget.notifiche.risposte.listen(_inArrivo);
    sblocco.addListener(_sbloccoCambiato);
    _link = widget.link.listen((u) {
      if (widget.accettaLink && u.startsWith('jarvisccode://abbina')) setState(() => _linkInArrivo = u);
    });
    WidgetsBinding.instance.addPostFrameCallback((_) => _sblocca());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _orologio?.cancel();
    _tocchi?.cancel();
    _link?.cancel();
    sblocco.removeListener(_sbloccoCambiato);
    for (final annulla in _negazioni.values.toList()) {
      annulla();
    }
    mac.dispose();
    for (final c in _prova ?? <Collegamento>[]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _sblocca() async {
    if (await sblocco.sblocca()) {
      sblocco.tocco(widget.adesso());
      await _dopoSblocco();
    }
  }

  /// Solo da sbloccata l'app legge il portachiavi e si collega. Un portachiavi che non risponde
  /// non lascia uno schermo vuoto: lo dice e offre di riprovare.
  Future<void> _dopoSblocco() async {
    Uint8List s;
    try {
      final letto = await widget.custodia.segreto();
      if (letto == null) {
        s = widget.nucleo.nuovaIdentita();
        await widget.custodia.salvaSegreto(s);
      } else {
        s = letto;
      }
      if (!_pronto) {
        await mac.carica();
        final filtro = await widget.custodia.filtro();
        _filtro = mac.tutti.length > 1 && mac.tutti.any((c) => c.nodo == filtro) ? filtro : null;
      }
    } catch (e) {
      if (mounted) setState(() => _erroreAvvio = 'Il portachiavi del telefono non risponde: $e');
      return;
    }
    if (!mounted || !sblocco.aperto) return;
    setState(() {
      _erroreAvvio = null;
      _segreto = s;
      _pronto = true;
    });
    _avvia();
    if (!_inizialeLetta) {
      _inizialeLetta = true;
      _sospesa ??= await widget.notifiche.iniziale();
    }
    await _dopoAvvio();
  }

  Future<void> _dopoAvvio() async {
    final r = _sospesa;
    _sospesa = null;
    if (r != null && mac.primo != null) {
      await _gestisci(r);
    } else {
      await widget.notifiche.pulisci();
    }
  }

  void _avvia({String? riavvia}) {
    final s = _segreto;
    if (mounted && s != null && _prova == null && sblocco.aperto && _vita != AppLifecycleState.paused) {
      mac.avvia(s, riavvia: riavvia);
    }
  }

  void _filtra(String? nodo) {
    setState(() => _filtro = nodo);
    _salvataggioFiltro = _salvataggioFiltro.then((_) => widget.custodia.salvaFiltro(nodo)).catchError((Object _) {
      if (mounted) _avvisa('Impossibile salvare il filtro');
    });
  }

  void _inArrivo(RispostaNotifica r) {
    if (_daSfondo || !sblocco.aperto || !_pronto || mac.primo == null) {
      _sospesa = r;
      return;
    }
    _gestisci(r);
  }

  void _avvisa(String testo) => _messaggi.currentState?.showSnackBar(SnackBar(content: Text(testo)));

  /// Un tocco su una notifica, ad app sbloccata: si decifra con la chiave del telefono e si
  /// porta l'utente dove serve. Consenti passa sempre dalla lettura e dalla biometria.
  Future<void> _gestisci(RispostaNotifica r) async {
    // Una notifica è di un Mac vero: si esce dalla prova prima di guardarla.
    if (_prova != null) await _esciDallaProva();
    final aperta = await mac.apriNotifica(r.blob);
    if (!mounted) return;
    if (aperta == null) {
      _avvisa("Notifica illeggibile: apri le attese dall'elenco");
      return;
    }
    final (c, n) = aperta;
    await widget.notifiche.pulisci();
    if (!mounted || !sblocco.aperto || !mac.contiene(c)) return;
    final nav = _navigatore.currentState;
    nav?.popUntil((r) => r.isFirst);
    // L'apertura di una pagina non altera il filtro della schermata sottostante.
    setState(() {
      _abbinaAltro = false;
      _linkInArrivo = null;
    });
    if (r.azione == 'consenti' && n.tipo == 'permesso' && n.consentibile) {
      nav?.push(
        MaterialPageRoute<void>(
          builder: (_) => SchermataNotifica(notifica: n, collegamento: c, sblocco: sblocco),
        ),
      );
    } else if (r.azione == 'nega' && n.tipo == 'permesso') {
      _negaSeAperta(c, n);
    } else if (r.azione == 'apri' && (n.sessione != BigInt.zero || n.tipo == 'coordinatore')) {
      nav?.push(
        MaterialPageRoute<void>(
          builder: (_) => ListenableBuilder(
            listenable: c,
            builder: (context, _) {
              if (n.tipo == 'coordinatore' || c.sessione(n.sessione)?.tipo == 'coordinatore') {
                return SchermataCoordinatore(collegamento: c, dettatura: widget.dettatura, lettore: widget.lettore);
              }
              if (c.sessione(n.sessione) != null) {
                return SchermataTerminale(id: n.sessione, collegamento: c, dettatura: widget.dettatura);
              }
              return Scaffold(
                appBar: AppBar(title: Text(c.nomeMac ?? n.nome)),
                body: Center(
                  child: Text(
                    c.sessioniArrivate || n.tipo == 'uscita'
                        ? 'Sessione già chiusa'
                        : c.stato == StatoCollegamento.revocato || c.errore != null
                        ? 'Mac non raggiungibile'
                        : 'In attesa della sessione…',
                  ),
                ),
              );
            },
          ),
        ),
      );
    } else if (mac.tutti.length > 1) {
      // Senza sessione mostriamo le attese del mittente. Il filtro scelto
      // esplicitamente resta nel portachiavi per il prossimo avvio.
      setState(() => _filtro = c.nodo);
    }
  }

  final _negazioni = <(Collegamento, BigInt), VoidCallback>{};

  /// Attende solo il Mac della notifica. Un numero riusato dopo il riavvio
  /// del custode non basta per negare una richiesta diversa.
  void _negaSeAperta(Collegamento c, NotificaApp n) {
    final chiave = (c, n.numero);
    _negazioni[chiave]?.call();
    Timer? limite;
    var collegato = false;
    late final VoidCallback ascolta;
    void annulla() {
      limite?.cancel();
      c.removeListener(ascolta);
      _negazioni.remove(chiave);
    }

    void scaduta() {
      annulla();
      _avvisa(collegato ? 'Questa richiesta sul Mac è già chiusa' : "Il Mac non risponde: riprova dall'elenco");
    }

    bool corrisponde(Attesa a) {
      if (a is! Attesa_Permesso || a.richiesta != n.numero || a.id != n.sessione || a.strumento != n.strumento) return false;
      if (n.dettaglio.isNotEmpty || n.testo.isEmpty) return a.dettaglio == n.dettaglio;
      // I permessi lunghi riportano solo le prime parole nella notifica.
      final inizio = n.testo.endsWith('…') ? n.testo.substring(0, n.testo.length - 1) : n.testo;
      return inizio.isNotEmpty && a.dettaglio.startsWith(inizio);
    }

    ascolta = () {
      if (!mounted || !sblocco.aperto || !mac.contiene(c) || !c.attivo) return annulla();
      if (c.stato != StatoCollegamento.collegato) return;
      if (c.atteseArrivate && c.attese.any(corrisponde)) {
        annulla();
        c.nucleo.nega(n.numero);
        _avvisa('Negato: ${n.titolo}');
      } else if (!collegato) {
        collegato = true;
        limite?.cancel();
        limite = Timer(SchermataNotifica.attesaRichieste, scaduta);
      }
    };
    limite = Timer(const Duration(minutes: 1), scaduta);
    _negazioni[chiave] = annulla;
    c.addListener(ascolta);
    ascolta();
  }

  void _sbloccoCambiato() {
    // Finita la richiesta di biometria con l'app davvero in sfondo: ora sì, si scollega.
    // Su Android il risultato del codice arriva prima del ritorno in primo piano: si decide
    // un attimo dopo, quando il Consenti è partito e lo stato dell'app è quello vero.
    if (!sblocco.chiedendo && _vita == AppLifecycleState.paused && mac.attivi) {
      Timer(const Duration(milliseconds: 800), () {
        if (!mounted || sblocco.chiedendo || _vita != AppLifecycleState.paused || !mac.attivi) return;
        sblocco.inBackground(widget.adesso());
        _daSfondo = true;
        mac.ferma();
      });
    }
    if (!sblocco.aperto) {
      // Chiuso: via il terminale e le finestre aperte; sbloccata, si riparte dall'elenco.
      _navigatore.currentState?.popUntil((r) => r.isFirst);
      if (mac.attivi) mac.ferma();
    }
    setState(() {});
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState stato) {
    _vita = stato;
    final ora = widget.adesso();
    // Il codice del telefono su Android mette l'app in pausa: non è un'uscita, e il collegamento
    // deve restare per mandare il Consenti appena confermato.
    if (sblocco.chiedendo) {
      if (stato == AppLifecycleState.resumed) _daSfondo = false;
      setState(() => _privato = stato != AppLifecycleState.resumed && sblocco.aperto);
      return;
    }
    switch (stato) {
      case AppLifecycleState.paused || AppLifecycleState.hidden || AppLifecycleState.detached:
        sblocco.inBackground(ora);
        _daSfondo = true;
        // In sfondo il telefono si scollega: così il Mac sa di dovergli mandare le notifiche.
        if (stato == AppLifecycleState.paused && mac.attivi) mac.ferma();
      case AppLifecycleState.resumed:
        sblocco.inPrimoPiano(ora);
        if (_daSfondo && !sblocco.aperto && !sblocco.inCorso) {
          _sblocca();
        } else if (_daSfondo && sblocco.aperto) {
          sblocco.tocco(ora);
          _avvia();
          unawaited(_dopoAvvio());
        }
        _daSfondo = false;
      case AppLifecycleState.inactive:
        break;
    }
    // Nel selettore delle app il contenuto resta coperto.
    setState(() => _privato = stato != AppLifecycleState.resumed && sblocco.aperto);
  }

  Future<String?> _impostaRelay(Collegamento c, String relay) async {
    String nuovo;
    try {
      nuovo = mac.conRelay(c, relay);
    } catch (e) {
      return 'Relay non valido: $e';
    }
    if (!await sblocco.conferma('Cambia il relay di ${c.nomeMac ?? "questo Mac"}')) return null;
    try {
      await mac.aggiorna(nuovo, da: c);
    } catch (e) {
      return 'Il portachiavi non risponde: $e';
    }
    _avvia(riavvia: c.nodo);
    return null;
  }

  Future<void> _abbinato(String json) async {
    await mac.aggiorna(json);
    if (!mounted) return;
    setState(() {
      _linkInArrivo = null;
      _abbinaAltro = false;
    });
    if (_filtro != null) _filtra(null);
    _avvia(riavvia: nodoDi(json));
  }

  Future<void> _dimentica(Collegamento c) async {
    if (!await sblocco.conferma('Dimentica ${c.nomeMac ?? "il Mac abbinato"}')) return;
    if (!mounted || !mac.contiene(c)) return;
    for (final x in _negazioni.entries.where((x) => x.key.$1 == c).toList()) {
      x.value();
    }
    try {
      final tolta = await mac.dimentica(c);
      if (!mounted) return;
      if (!tolta) _avvisa("Non sono riuscito a togliere la chiave delle notifiche di quel Mac: riapri l'app e riprova");
      if (_filtro == c.nodo || mac.tutti.length < 2) _filtra(null);
      setState(() {});
    } catch (e) {
      _avvisa('Il portachiavi non risponde: $e');
    }
  }

  void _entraNellaProva() {
    if (_prova != null) return;
    mac.ferma();
    final prova = [
      Collegamento(widget.nucleoProva(), nodo: 'mini', nomeMac: 'Mac mini'),
      Collegamento(widget.secondoNucleoProva(), nodo: 'book', nomeMac: 'MacBook', indice: 1),
    ];
    for (final c in prova) {
      c.avvia(const [], '{"nodo":"${c.nodo}"}');
    }
    _navigatore.currentState?.popUntil((r) => r.isFirst);
    setState(() {
      _prova = prova;
      _filtroProva = null;
      _abbinaAltro = false;
    });
  }

  Future<void> _esciDallaProva() async {
    final prova = _prova;
    if (prova == null) return;
    _navigatore.currentState?.popUntil((r) => r.isFirst);
    setState(() => _prova = null);
    for (final c in prova) {
      c.dispose();
    }
    _avvia();
  }

  Widget _corpo() {
    if (!sblocco.aperto) return const SizedBox.shrink(key: ValueKey('sblocco'));
    if (_erroreAvvio != null) {
      return Center(
        key: const ValueKey('errore'),
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            const Icon(Icons.key_off_rounded, color: Colori.ambra, size: 48),
            const SizedBox(height: 16),
            Text(_erroreAvvio!, textAlign: TextAlign.center, style: const TextStyle(color: Colori.testo)),
            const SizedBox(height: 24),
            PulsanteNeon(testo: 'Riprova', icona: Icons.refresh_rounded, onPressed: _dopoSblocco),
          ]),
        ),
      );
    }
    if (!_pronto) return const SizedBox.shrink(key: ValueKey('attesa'));
    final prova = _prova;
    if (prova == null && (mac.primo == null || _linkInArrivo != null || _abbinaAltro)) {
      return SchermataAbbina(
        key: ValueKey('abbina-$_linkInArrivo'),
        nucleo: widget.nucleo,
        custodia: widget.custodia,
        sblocco: sblocco,
        macAttuale: mac.salvato(_filtro),
        segreto: _segreto!,
        iniziale: _linkInArrivo,
        fotocamera: widget.fotocamera,
        onAbbinato: _abbinato,
        onProva: _entraNellaProva,
        onAnnulla: mac.primo == null
            ? null
            : () => setState(() {
                _linkInArrivo = null;
                _abbinaAltro = false;
              }),
      );
    }
    return SchermataSessioni(
      key: ValueKey(prova == null ? 'sessioni' : 'prova'),
      collegamenti: prova ?? mac.tutti,
      filtro: prova == null ? _filtro : _filtroProva,
      onFiltro: prova == null ? _filtra : (nodo) => setState(() => _filtroProva = nodo),
      sblocco: sblocco,
      onDimentica: _dimentica,
      onAbbinaAltro: () => setState(() => _abbinaAltro = true),
      onRelay: prova == null ? _impostaRelay : null,
      relay: mac.relay,
      onProva: prova == null ? _entraNellaProva : null,
      onEsciDallaProva: prova == null ? null : _esciDallaProva,
      dettatura: widget.dettatura,
      lettore: widget.lettore,
      vistaWeb: widget.vistaWeb,
    );
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Jarvis CCode',
      debugShowCheckedModeBanner: false,
      theme: tema(),
      navigatorKey: _navigatore,
      scaffoldMessengerKey: _messaggi,
      builder: (context, child) => Stack(children: [
        // La striscia della prova sta sopra ogni pagina, senza coprirne niente; la struttura
        // resta la stessa con o senza, così il navigatore non riparte.
        Column(children: [
          EtichettaProva(visibile: _prova != null, onEsci: _esciDallaProva),
          Expanded(
            child: MediaQuery.removePadding(
              context: context,
              removeTop: _prova != null,
              // Ogni tocco rimanda la chiusura per inattività.
              child: Listener(behavior: HitTestBehavior.translucent, onPointerDown: (_) => sblocco.tocco(widget.adesso()), child: child!),
            ),
          ),
        ]),
        // Sopra il navigatore: copre anche le pagine e le finestre aperte.
        if (!sblocco.aperto)
          Positioned.fill(
            child: Material(
              color: Colori.fondo,
              child: Sfondo(child: SchermataSblocco(key: const ValueKey('sblocco'), sblocco: sblocco, onSblocca: _sblocca)),
            ),
          ),
        if (_privato)
          Positioned.fill(
            child: BackdropFilter(
              filter: ImageFilter.blur(sigmaX: 30, sigmaY: 30),
              child: const ColoredBox(color: Color(0xCC0A0D14), child: Center(child: Logo())),
            ),
          ),
      ]),
      home: Scaffold(
        body: Sfondo(
          child: AnimatedSwitcher(duration: durata, transitionBuilder: passaggio, child: _corpo()),
        ),
      ),
    );
  }
}

/// «Prova · Due Mac finti»: sempre in vista durante la prova, con il modo per uscire.
class EtichettaProva extends StatelessWidget {
  const EtichettaProva({super.key, required this.visibile, required this.onEsci});

  final bool visibile;
  final VoidCallback onEsci;

  @override
  Widget build(BuildContext context) {
    if (!visibile) return const SizedBox(width: double.infinity);
    return Material(
      color: const Color(0xFF2A2210),
      child: Container(
        padding: EdgeInsets.only(top: MediaQuery.paddingOf(context).top),
        decoration: BoxDecoration(border: Border(bottom: BorderSide(color: Colori.ambra.withValues(alpha: 0.5)))),
        child: SizedBox(
          height: 34,
          child: Row(children: [
            const SizedBox(width: 14),
            const Icon(Icons.science_rounded, color: Colori.ambra, size: 18),
            const SizedBox(width: 8),
            const Expanded(
              child: Text('Prova · Due Mac finti', style: TextStyle(color: Colori.ambra, fontWeight: FontWeight.w700, fontSize: 13)),
            ),
            InkWell(
              key: const ValueKey('esci-prova'),
              onTap: onEsci,
              child: const Padding(
                padding: EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                child: Text('Esci', style: TextStyle(color: Colori.ambra, fontSize: 13)),
              ),
            ),
          ]),
        ),
      ),
    );
  }
}

class Logo extends StatelessWidget {
  const Logo({super.key, this.misura = 72});

  final double misura;

  @override
  Widget build(BuildContext context) => Container(
        width: misura,
        height: misura,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          gradient: Colori.neon,
          boxShadow: [BoxShadow(color: Colori.azzurro.withValues(alpha: 0.45), blurRadius: 32)],
        ),
        child: Icon(Icons.terminal_rounded, color: Colori.fondo, size: misura * 0.5),
      );
}

/// Davanti a tutto finché il telefono non sblocca.
class SchermataSblocco extends StatelessWidget {
  const SchermataSblocco({super.key, required this.sblocco, required this.onSblocca});

  final Sblocco sblocco;
  final VoidCallback onSblocca;

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      child: Center(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            const Logo(misura: 96),
            const SizedBox(height: 28),
            const TestoNeon('Jarvis CCode', stile: TextStyle(fontSize: 30, fontWeight: FontWeight.w800)),
            const SizedBox(height: 8),
            const Text('Sblocca con Face ID, impronta o codice', style: TextStyle(color: Colori.tenue)),
            const SizedBox(height: 32),
            PulsanteNeon(testo: 'Sblocca', icona: Icons.lock_open_rounded, onPressed: sblocco.inCorso ? null : onSblocca),
            AnimatedSwitcher(
              duration: durata,
              child: sblocco.problema == null
                  ? const SizedBox(height: 40)
                  : Padding(
                      key: ValueKey(sblocco.problema),
                      padding: const EdgeInsets.only(top: 20),
                      child: Text(sblocco.problema!, textAlign: TextAlign.center, style: const TextStyle(color: Colori.ambra)),
                    ),
            ),
          ]),
        ),
      ),
    );
  }
}

/// Il nome con cui il Mac vede questo telefono, finché l'utente non lo cambia.
String nomeTelefonoPredefinito() => switch (defaultTargetPlatform) {
      TargetPlatform.iOS => 'iPhone',
      _ => 'Telefono Android',
    };
