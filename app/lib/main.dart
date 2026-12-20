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
import 'prova.dart';
import 'riquadro.dart';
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

  /// Il Mac finto di «Prova senza Mac»: uno nuovo a ogni ingresso (le prove lo tengono fermo).
  final Nucleo Function() nucleoProva;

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

  /// Tutti i Mac abbinati, ciascuno con la sua chiave delle notifiche; `_mac` è quello collegato.
  List<MacSalvato> _macs = const [];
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

  /// «Prova senza Mac»: il Mac finto con il suo collegamento, del tutto separati da quelli veri.
  /// Niente di ciò che succede qui passa dal portachiavi, dalle notifiche o dal riquadro.
  ({Nucleo nucleo, Collegamento collegamento})? _prova;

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
    collegamento.addListener(_contaAttese);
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
    _prova?.collegamento.dispose();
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
      _macs = await _elencoMac(mac);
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
    // Durante la prova il Mac vero resta scollegato: riparte quando si esce.
    if (mac != null && !collegamento.attivo && _prova == null) collegamento.avvia(s, mac);
    if (mac != null && _prova == null) await _preparaNotifiche();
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

  /// L'elenco dei Mac; la prima volta dopo la Fase 2 nasce dal Mac salvato e dalla sua chiave.
  Future<List<MacSalvato>> _elencoMac(String? mac) async {
    var l = await widget.custodia.macs();
    if (mac != null && !l.any((m) => m.nodo == nodoDi(mac))) {
      // Una chiave sola nel nativo, di nessun altro Mac: è quella che questo Mac conosce già.
      Uint8List? vecchia;
      try {
        final k = await widget.notifiche.chiave();
        if (k != null && k.length == 32 && !l.any((m) => m.chiave != null && _uguali(m.chiave!, k))) vecchia = k;
      } catch (_) {}
      l = [...l, MacSalvato(mac, vecchia)];
      await widget.custodia.salvaMacs(l);
    }
    return l;
  }

  /// Le chiavi di tutti i Mac, una dopo l'altra, dove le legge la parte nativa (estensione delle
  /// notifiche su iOS, servizio di Firebase su Android). Vero se il portachiavi le ha tenute.
  Future<bool> _chiaviAlNativo() async {
    final tutte = <int>[for (final m in _macs) ...?m.chiave];
    final ora = await widget.notifiche.chiave();
    if (ora != null && _uguali(ora, tutte)) return true;
    await widget.notifiche.salvaChiave(Uint8List.fromList(tutte));
    final salvata = await widget.notifiche.chiave();
    return salvata != null && _uguali(salvata, tutte);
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
    final mac = _mac;
    if (mac == null) return;
    final nodo = nodoDi(mac);
    // Dopo ogni attesa: se intanto il Mac attivo è cambiato, questa chiave non va più mandata.
    bool cambiato() => nodoDi(_mac ?? '') != nodo;
    try {
      // Ogni Mac ha la sua chiave: uno non legge le notifiche dell'altro.
      var i = _macs.indexWhere((m) => m.nodo == nodoDi(mac));
      if (i < 0) {
        _macs = [..._macs, MacSalvato(mac, null)];
        i = _macs.length - 1;
      }
      var k = _macs[i].chiave;
      if (k == null) {
        k = widget.nucleo.nuovaChiaveNotifiche();
        _macs = [for (final (j, m) in _macs.indexed) j == i ? m.conChiave(k) : m];
        await widget.custodia.salvaMacs(_macs);
        if (cambiato()) return;
      }
      // Una chiave che il portachiavi non ha tenuto non si manda al Mac: le notifiche
      // arriverebbero illeggibili.
      if (!await _chiaviAlNativo() || cambiato()) return;
      if (!await widget.notifiche.chiediPermesso() || cambiato()) return;
      final t = await widget.notifiche.token();
      if (t != null && !cambiato()) collegamento.registraNotifiche(t.piattaforma, t.token, k, nodo);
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
    // Una notifica è di un Mac vero: si esce dalla prova prima di guardarla.
    if (_prova != null) await _esciDallaProva();
    // Si apre con la chiave del Mac che l'ha mandata: così si sa anche di quale Mac è.
    NotificaApp? n;
    MacSalvato? da;
    for (final m in _macs) {
      final k = m.chiave;
      if (k == null) continue;
      try {
        n = widget.nucleo.apriNotifica(k, r.blob);
        da = m;
        break;
      } catch (_) {}
    }
    if (n == null || da == null) {
      _avvisa('Notifica illeggibile: apri le attese dall\'elenco');
      return;
    }
    final notifica = n;
    await widget.notifiche.pulisci();
    if (!mounted) return;
    // Di un altro Mac: prima si passa a quello.
    if (da.nodo != nodoDi(_mac ?? '')) await _passaA(da.mac);
    if (!mounted) return;
    final nav = _navigatore.currentState;
    final permesso = notifica.tipo == 'permesso';
    if (r.azione == 'consenti' && permesso && notifica.consentibile) {
      nav?.popUntil((r) => r.isFirst);
      nav?.push(MaterialPageRoute<void>(
        builder: (_) => SchermataNotifica(notifica: notifica, nucleo: widget.nucleo, collegamento: collegamento, sblocco: sblocco),
      ));
    } else if (r.azione == 'nega' && permesso) {
      nav?.popUntil((r) => r.isFirst);
      _quandoCollegato(() => _negaSeAperta(notifica));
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
    // Finita la richiesta di biometria con l'app davvero in sfondo: ora sì, si scollega.
    // Su Android il risultato del codice arriva prima del ritorno in primo piano: si decide
    // un attimo dopo, quando il Consenti è partito e lo stato dell'app è quello vero.
    if (!sblocco.chiedendo && _vita == AppLifecycleState.paused && collegamento.attivo) {
      Timer(const Duration(milliseconds: 800), () {
        if (!mounted || sblocco.chiedendo || _vita != AppLifecycleState.paused || !collegamento.attivo) return;
        sblocco.inBackground(widget.adesso());
        _daSfondo = true;
        collegamento.ferma();
      });
    }
    if (!sblocco.aperto) {
      // Chiuso: via il terminale e le finestre aperte; sbloccata, si riparte dall'elenco.
      _navigatore.currentState?.popUntil((r) => r.isFirst);
      if (collegamento.attivo) collegamento.ferma();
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
        if (stato == AppLifecycleState.paused && collegamento.attivo) collegamento.ferma();
      case AppLifecycleState.resumed:
        sblocco.inPrimoPiano(ora);
        if (_daSfondo && !sblocco.aperto && !sblocco.inCorso) {
          _sblocca();
        } else if (_daSfondo && sblocco.aperto) {
          sblocco.tocco(ora);
          final (s, mac) = (_segreto, _mac);
          if (s != null && mac != null && !collegamento.attivo && _prova == null) {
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

  int? _contate;

  /// Il numero delle attese al riquadro, quando cambia e solo da collegati (scollegati resta
  /// l'ultimo saputo, con la sua ora).
  void _contaAttese() {
    if (collegamento.stato != StatoCollegamento.collegato) return;
    final n = collegamento.attese.length;
    if (n == _contate) return;
    _contate = n;
    widget.riquadro.attese(n);
  }

  /// Il Mac (JSON) al posto di quello con la stessa chiave pubblica, o in fondo se è nuovo.
  Future<void> _aggiornaElenco(String mac) async {
    final nodo = nodoDi(mac);
    final c = _macs.any((m) => m.nodo == nodo);
    _macs = c ? [for (final m in _macs) m.nodo == nodo ? m.conMac(mac) : m] : [..._macs, MacSalvato(mac, null)];
    await widget.custodia.salvaMacs(_macs);
  }

  /// Passa a un altro Mac abbinato: uno solo collegato alla volta.
  Future<void> _passaA(String mac) async {
    final s = _segreto;
    if (s == null) return;
    await widget.custodia.salvaMac(mac);
    if (!mounted) return;
    setState(() => _mac = mac);
    await collegamento.ferma();
    collegamento.avvia(s, mac);
    await _preparaNotifiche();
  }

  /// Il Mac ha comunicato un relay nuovo: si salva (il collegamento lo usa già).
  Future<void> _relayDelMac(String mac) async {
    try {
      await widget.custodia.salvaMac(mac);
      await _aggiornaElenco(mac);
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
      await _aggiornaElenco(nuovo);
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
    // Un Mac in più (o lo stesso abbinato di nuovo): gli altri restano, ciascuno con la sua chiave.
    await _aggiornaElenco(mac);
    setState(() {
      _linkInArrivo = null;
      _abbinaAltro = false;
    });
    await _passaA(mac);
  }

  Future<void> _dimentica() async {
    // Senza Mac il prossimo abbinamento non chiede conferme: dimenticarlo vuole la biometria.
    if (!await sblocco.conferma('Dimentica il Mac abbinato')) return;
    final via = nodoDi(_mac ?? '');
    await collegamento.ferma();
    await widget.custodia.dimentica();
    // La sua chiave delle notifiche sparisce: quelle che manda ancora restano illeggibili.
    _macs = [for (final m in _macs) if (m.nodo != via) m];
    var tolta = false;
    try {
      await widget.custodia.salvaMacs(_macs);
      tolta = await _chiaviAlNativo();
    } catch (_) {}
    if (!tolta) _avvisa('Non sono riuscito a togliere la chiave delle notifiche di quel Mac: riapri l\'app e riprova');
    // Le attese del Mac dimenticato non contano più.
    _contate = 0;
    widget.riquadro.attese(0);
    if (_macs.isNotEmpty) {
      await _passaA(_macs.first.mac);
    } else {
      setState(() => _mac = null);
    }
  }

  /// Entra nella prova: il Mac vero (se c'è) si scollega e nulla si salva.
  void _entraNellaProva() {
    if (_prova != null) return;
    // Non si aspetta la chiusura: il nuovo avvio del Mac vero, all'uscita, si mette in coda.
    if (collegamento.attivo) unawaited(collegamento.ferma());
    final n = widget.nucleoProva();
    final c = Collegamento(n);
    // Nessun segreto e nessun Mac salvato: il nucleo finto non li guarda.
    c.avvia(const [], 'prova');
    _navigatore.currentState?.popUntil((r) => r.isFirst);
    setState(() {
      _prova = (nucleo: n, collegamento: c);
      _abbinaAltro = false;
    });
  }

  /// Esce dalla prova: il Mac finto si spegne e, se c'è un Mac abbinato, si ricollega quello.
  Future<void> _esciDallaProva() async {
    final p = _prova;
    if (p == null) return;
    _navigatore.currentState?.popUntil((r) => r.isFirst);
    setState(() => _prova = null);
    unawaited(p.collegamento.ferma());
    final (s, mac) = (_segreto, _mac);
    if (s != null && mac != null && sblocco.aperto && !collegamento.attivo && mounted) {
      collegamento.avvia(s, mac);
      await _preparaNotifiche();
    }
  }

  /// Gli altri Mac abbinati, per il menu: nome e Mac salvato.
  List<({String nome, String mac})> _altri() => [
        for (final m in _macs)
          if (m.nodo != nodoDi(_mac ?? '')) (nome: macSalvato(m.mac).nome, mac: m.mac),
      ];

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
    final prova = _prova;
    if (prova != null) {
      return SchermataSessioni(
        key: const ValueKey('prova'),
        nucleo: prova.nucleo,
        collegamento: prova.collegamento,
        sblocco: sblocco,
        onDimentica: _esciDallaProva,
        onAbbinaAltro: _esciDallaProva,
        onEsciDallaProva: _esciDallaProva,
        dettatura: widget.dettatura,
        lettore: widget.lettore,
        vistaWeb: widget.vistaWeb,
      );
    }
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
        onProva: _entraNellaProva,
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
      altri: _altri(),
      onPassaA: _passaA,
      onProva: _entraNellaProva,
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

/// «Prova · Mac finto»: sempre in vista durante la prova, con il modo per uscire.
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
              child: Text('Prova · Mac finto', style: TextStyle(color: Colori.ambra, fontWeight: FontWeight.w700, fontSize: 13)),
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
