import 'dart:async';
import 'dart:ui';

import 'package:app_links/app_links.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'collegamento.dart';
import 'custodia.dart';
import 'dettatura.dart';
import 'lettore.dart';
import 'notifiche.dart';
import 'nucleo.dart';
import 'sblocco.dart';
import 'schermate/abbina.dart';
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

  @override
  State<JarvisApp> createState() => _JarvisAppState();
}

class _JarvisAppState extends State<JarvisApp> with WidgetsBindingObserver {
  late final Sblocco sblocco = Sblocco(widget.biometria);
  late final Collegamento collegamento = Collegamento(widget.nucleo);
  final _navigatore = GlobalKey<NavigatorState>();
  StreamSubscription<String>? _link;
  Uint8List? _segreto;
  String? _mac;
  bool _pronto = false;
  String? _linkInArrivo;
  bool _privato = false;
  bool _daSfondo = false;
  bool _abbinaAltro = false;
  String? _erroreAvvio;
  Timer? _orologio;
  final _messaggi = GlobalKey<ScaffoldMessengerState>();
  StreamSubscription<RispostaNotifica>? _tocchi;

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
    collegamento.suRelay = _relayDelMac;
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
    collegamento.dispose();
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
    String? mac;
    try {
      final letto = await widget.custodia.segreto();
      if (letto == null) {
        s = widget.nucleo.nuovaIdentita();
        await widget.custodia.salvaSegreto(s);
      } else {
        s = letto;
      }
      mac = await widget.custodia.mac();
    } catch (e) {
      if (mounted) setState(() => _erroreAvvio = 'Il portachiavi del telefono non risponde: $e');
      return;
    }
    if (!mounted || !sblocco.aperto) return;
    setState(() {
      _erroreAvvio = null;
      _segreto = s;
      _mac = mac;
      _pronto = true;
    });
    if (mac != null && !collegamento.attivo) collegamento.avvia(s, mac);
    if (mac != null) await _preparaNotifiche();
    if (!_inizialeLetta) {
      _inizialeLetta = true;
      _sospesa ??= await widget.notifiche.iniziale();
    }
    final r = _sospesa;
    _sospesa = null;
    if (r != null && mac != null) {
      await _gestisci(r);
    } else {
      await widget.notifiche.pulisci();
    }
  }

  /// Chiave (creata al primo giro), permesso e token: il Mac li riceve a ogni collegamento. Le
  /// notifiche sono un di più: se qualcosa manca l'app funziona lo stesso.
  static bool _uguali(List<int> a, List<int> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  Future<void> _preparaNotifiche() async {
    try {
      var k = await widget.notifiche.chiave();
      if (k == null || k.length != 32) {
        k = widget.nucleo.nuovaChiaveNotifiche();
        await widget.notifiche.salvaChiave(k);
        // Una chiave che il portachiavi non ha tenuto non si manda al Mac: le notifiche
        // arriverebbero illeggibili.
        final salvata = await widget.notifiche.chiave();
        if (salvata == null || !_uguali(salvata, k)) return;
      }
      if (!await widget.notifiche.chiediPermesso()) return;
      final t = await widget.notifiche.token();
      if (t != null) collegamento.registraNotifiche(t.piattaforma, t.token, k);
    } catch (_) {
      // Portachiavi o servizio di notifiche non disponibili: niente notifiche.
    }
  }

  void _inArrivo(RispostaNotifica r) {
    if (!sblocco.aperto || !_pronto || _mac == null) {
      _sospesa = r;
      return;
    }
    _gestisci(r);
  }

  void _avvisa(String testo) => _messaggi.currentState?.showSnackBar(SnackBar(content: Text(testo)));

  /// Un tocco su una notifica, ad app sbloccata: si decifra con la chiave del telefono e si
  /// porta l'utente dove serve. Consenti passa sempre dalla lettura e dalla biometria.
  Future<void> _gestisci(RispostaNotifica r) async {
    NotificaApp n;
    try {
      final k = await widget.notifiche.chiave();
      if (k == null) throw Exception('chiave mancante');
      n = widget.nucleo.apriNotifica(k, r.blob);
    } catch (_) {
      _avvisa('Notifica illeggibile: apri le attese dall\'elenco');
      return;
    }
    await widget.notifiche.pulisci();
    if (!mounted) return;
    final nav = _navigatore.currentState;
    final permesso = n.tipo == 'permesso';
    if (r.azione == 'consenti' && permesso && n.consentibile) {
      nav?.popUntil((r) => r.isFirst);
      nav?.push(MaterialPageRoute<void>(
        builder: (_) => SchermataNotifica(notifica: n, nucleo: widget.nucleo, collegamento: collegamento, sblocco: sblocco),
      ));
    } else if (r.azione == 'nega' && permesso) {
      nav?.popUntil((r) => r.isFirst);
      _quandoCollegato(() => _negaSeAperta(n));
    } else {
      // Apri: l'elenco mostra già ciò che aspetta te.
      nav?.popUntil((r) => r.isFirst);
    }
  }

  /// «Nega» da una notifica: solo se il Mac ha ancora aperta proprio quella richiesta (stesso
  /// numero, sessione e comando). Un numero da solo potrebbe essere di un'altra richiesta, per
  /// esempio dopo un riavvio del Mac. Le richieste arrivano un po' dopo il collegamento.
  void _negaSeAperta(NotificaApp n) {
    // Il dettaglio di una notifica può essere tagliato: basta che sia l'inizio di quello vero.
    bool uguale(Attesa a) =>
        a is Attesa_Permesso && a.richiesta == n.numero && a.id == n.sessione && a.strumento == n.strumento && a.dettaglio.startsWith(n.dettaglio);
    bool aperta() => collegamento.stato == StatoCollegamento.collegato && collegamento.attese.any(uguale);
    var fatto = false;
    Timer? limite;
    void decidi(bool si) {
      if (fatto) return;
      fatto = true;
      limite?.cancel();
      if (si) {
        widget.nucleo.nega(n.numero);
        _avvisa('Negato: ${n.titolo}');
      } else {
        _avvisa('Questa richiesta sul Mac è già chiusa');
      }
    }

    if (aperta()) return decidi(true);
    void ascolta() {
      if (aperta()) {
        collegamento.removeListener(ascolta);
        decidi(true);
      }
    }

    collegamento.addListener(ascolta);
    limite = Timer(SchermataNotifica.attesaRichieste, () {
      collegamento.removeListener(ascolta);
      decidi(aperta());
    });
  }

  /// Esegue `fai` appena il Mac è collegato (al più un minuto di attesa).
  void _quandoCollegato(VoidCallback fai) {
    if (collegamento.stato == StatoCollegamento.collegato) return fai();
    late final VoidCallback ascolta;
    final scadenza = Timer(const Duration(minutes: 1), () {
      collegamento.removeListener(ascolta);
      _avvisa('Il Mac non risponde: riprova dall\'elenco');
    });
    ascolta = () {
      if (collegamento.stato != StatoCollegamento.collegato) return;
      scadenza.cancel();
      collegamento.removeListener(ascolta);
      fai();
    };
    collegamento.addListener(ascolta);
  }

  void _sbloccoCambiato() {
    if (!sblocco.aperto) {
      // Chiuso: via il terminale e le finestre aperte; sbloccata, si riparte dall'elenco.
      _navigatore.currentState?.popUntil((r) => r.isFirst);
      if (collegamento.attivo) collegamento.ferma();
    }
    setState(() {});
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState stato) {
    final ora = widget.adesso();
    switch (stato) {
      case AppLifecycleState.paused || AppLifecycleState.hidden || AppLifecycleState.detached:
        sblocco.inBackground(ora);
        _daSfondo = true;
        // In sfondo il telefono si scollega: così il Mac sa di dovergli mandare le notifiche.
        if (stato == AppLifecycleState.paused && collegamento.attivo) collegamento.ferma();
      case AppLifecycleState.resumed:
        sblocco.inPrimoPiano(ora);
        if (_daSfondo && !sblocco.aperto && !sblocco.inCorso) {
          _sblocca();
        } else if (_daSfondo && sblocco.aperto) {
          sblocco.tocco(ora);
          final (s, mac) = (_segreto, _mac);
          if (s != null && mac != null && !collegamento.attivo) {
            collegamento.avvia(s, mac);
            _preparaNotifiche();
          }
          widget.notifiche.pulisci();
        }
        _daSfondo = false;
      case AppLifecycleState.inactive:
        break;
    }
    // Nel selettore delle app il contenuto resta coperto.
    setState(() => _privato = stato != AppLifecycleState.resumed && sblocco.aperto);
  }

  /// Il Mac ha comunicato un relay nuovo: si salva (il collegamento lo usa già).
  Future<void> _relayDelMac(String mac) async {
    try {
      await widget.custodia.salvaMac(mac);
      if (mounted) setState(() => _mac = mac);
    } catch (_) {
      // Portachiavi non disponibile: al prossimo avvio si riparte dal relay di prima.
    }
  }

  /// Un relay scelto sul telefono: con la biometria, perché cambia la strada verso il Mac.
  Future<String?> _impostaRelay(String relay) async {
    final mac = _mac, s = _segreto;
    if (mac == null || s == null) return 'Nessun Mac abbinato';
    String nuovo;
    try {
      nuovo = widget.nucleo.impostaRelay(mac, relay);
    } catch (e) {
      return 'Relay non valido: $e';
    }
    if (!await sblocco.conferma('Cambia il relay')) return null;
    try {
      await widget.custodia.salvaMac(nuovo);
    } catch (e) {
      return 'Il portachiavi non risponde: $e';
    }
    setState(() => _mac = nuovo);
    await collegamento.ferma();
    collegamento.avvia(s, nuovo);
    await _preparaNotifiche();
    return null;
  }

  Future<void> _abbinato(String mac) async {
    // Un Mac nuovo al posto di un altro: il vecchio non deve più poter leggere le notifiche.
    if (_mac != null && _mac != mac) await _cambiaChiaveNotifiche();
    setState(() {
      _mac = mac;
      _linkInArrivo = null;
      _abbinaAltro = false;
    });
    await collegamento.ferma();
    collegamento.avvia(_segreto!, mac);
    await _preparaNotifiche();
  }

  Future<void> _dimentica() async {
    // Senza Mac il prossimo abbinamento non chiede conferme: dimenticarlo vuole la biometria.
    if (!await sblocco.conferma('Dimentica il Mac abbinato')) return;
    await collegamento.ferma();
    await widget.custodia.dimentica();
    await _cambiaChiaveNotifiche();
    setState(() => _mac = null);
  }

  /// Una chiave delle notifiche nuova: quelle di un Mac dimenticato (o sostituito), che ha ancora
  /// la vecchia, restano illeggibili sul telefono.
  Future<void> _cambiaChiaveNotifiche() async {
    try {
      await widget.notifiche.salvaChiave(widget.nucleo.nuovaChiaveNotifiche());
    } catch (_) {
      // Portachiavi non disponibile: le notifiche erano già spente.
    }
  }

  String _relayMostrato() {
    final m = _mac;
    if (m == null) return '';
    try {
      return widget.nucleo.relayDelMac(m);
    } catch (_) {
      return '';
    }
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
    if (_mac == null || _linkInArrivo != null || _abbinaAltro) {
      return SchermataAbbina(
        key: ValueKey('abbina-$_linkInArrivo'),
        nucleo: widget.nucleo,
        custodia: widget.custodia,
        sblocco: sblocco,
        macAttuale: _mac,
        segreto: _segreto!,
        iniziale: _linkInArrivo,
        fotocamera: widget.fotocamera,
        onAbbinato: _abbinato,
        onAnnulla: _mac == null
            ? null
            : () => setState(() {
                  _linkInArrivo = null;
                  _abbinaAltro = false;
                }),
      );
    }
    return SchermataSessioni(
      key: const ValueKey('sessioni'),
      nucleo: widget.nucleo,
      collegamento: collegamento,
      sblocco: sblocco,
      onDimentica: _dimentica,
      onAbbinaAltro: () => setState(() => _abbinaAltro = true),
      onRelay: _impostaRelay,
      relay: _relayMostrato(),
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
        // Ogni tocco rimanda la chiusura per inattività.
        Listener(behavior: HitTestBehavior.translucent, onPointerDown: (_) => sblocco.tocco(widget.adesso()), child: child!),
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
