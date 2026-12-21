import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'nucleo.dart';

/// «Prova senza Mac»: un'istanza per ogni Mac finto, tutta in memoria. Risponde agli stessi messaggi del nucleo
/// vero con sessioni di esempio, così l'app si prova per intero senza abbinare niente.
///
/// Non apre connessioni, non usa iroh, non registra notifiche e non tocca il portachiavi: chi lo
/// usa (l'app) gli dà un suo `Collegamento`, separato da quello del Mac vero.
class NucleoProva implements Nucleo {
  NucleoProva({this.battito = const Duration(seconds: 2), this.pausa = const Duration(milliseconds: 1200)}) : _portatile = false {
    _semina();
  }

  NucleoProva.secondo({this.battito = const Duration(seconds: 2), this.pausa = const Duration(milliseconds: 1200)}) : _portatile = true {
    _seminaPortatile();
  }

  final bool _portatile;

  /// Ogni quanto le sessioni al lavoro vanno avanti da sole; `null`: mai (prove).
  final Duration? battito;

  /// Il tempo «di lavoro» prima di una risposta (una sessione che finisce, il coordinatore).
  final Duration pausa;

  static const _cols = 62;
  static const _righe = 30;

  StreamController<NotiziaApp>? _uscita;
  Timer? _cuore;
  final _timer = <Timer>{};
  BigInt? _guardata;
  int _giri = 0;

  final _sessioni = <_Sessione>[];
  final _attese = <Attesa>[];
  final _mockup = <MockupApp>[];
  final _revisioni = <RevisioneApp>[];
  final _voci = <VoceApp>[];
  String _modo = 'claude';
  bool _voce = false;
  int _prossimoId = 10;
  int _prossimaRichiesta = 200;
  int _risposteDate = 0;

  static final _coordinatore = BigInt.one;

  // ───────────────────────── il collegamento ─────────────────────────

  @override
  Stream<NotiziaApp> collega(List<int> segreto, String mac) {
    _chiudi();
    final c = StreamController<NotiziaApp>();
    c.onListen = () {
      c.add(const NotiziaApp.collegamento(stato: StatoCollegamento.collegamento, messaggio: 'Mac finto: niente si collega davvero'));
      _dopo(const Duration(milliseconds: 350), () {
        _manda(const NotiziaApp.collegamento(stato: StatoCollegamento.collegato, messaggio: 'Mac finto'));
        _tutto();
      });
      final b = battito;
      if (b != null) _cuore = Timer.periodic(b, (_) => _battito());
    };
    c.onCancel = _chiudi;
    _uscita = c;
    return c.stream;
  }

  @override
  Future<void> scollega() async => _chiudi();

  void _chiudi() {
    _cuore?.cancel();
    _cuore = null;
    for (final t in _timer) {
      t.cancel();
    }
    _timer.clear();
    final u = _uscita;
    _uscita = null;
    if (u != null && !u.isClosed) u.close();
  }

  /// Fra poco, solo se intanto il collegamento finto è ancora aperto.
  void _dopo(Duration d, void Function() fai) {
    late final Timer t;
    t = Timer(d, () {
      _timer.remove(t);
      if (_uscita != null) fai();
    });
    _timer.add(t);
  }

  void _manda(NotiziaApp n) {
    final u = _uscita;
    if (u != null && !u.isClosed) u.add(n);
  }

  void _tutto() {
    _mandaCoordinatore();
    _mandaSessioni();
    _mandaAttese();
    _mandaRisorse();
    _manda(NotiziaApp.revisioni(revisioni: List.of(_revisioni)));
    _manda(NotiziaApp.mockup(mockup: List.of(_mockup)));
  }

  void _mandaSessioni() => _manda(NotiziaApp.sessioni(sessioni: [
        for (final s in _sessioni)
          if (s.id != _coordinatore || _modo != 'nessuno') s.app(),
      ]));

  void _mandaAttese() => _manda(NotiziaApp.attese(attese: List.of(_attese)));

  void _mandaCoordinatore() =>
      _manda(NotiziaApp.coordinatore(coordinatore: CoordinatoreApp(modo: _modo, voce: _voce, id: _modo == 'nessuno' ? null : _coordinatore)));

  void _mandaRisorse() {
    final mb = _sessioni.where((s) => !s.standby).fold<int>(0, (a, s) => a + s.memoriaMb);
    _manda(NotiziaApp.risorse(risorse: RisorseApp(memoriaGb: _portatile ? 16 : 32, liberaPct: (_portatile ? 68 : 41) - (_giri % 5), sessioniMb: mb, mcpMb: 640)));
  }

  void _mandaSchermo() {
    final id = _guardata;
    final s = id == null ? null : _sessione(id);
    _manda(NotiziaApp.schermo(schermo: s == null ? null : _schermo(s)));
  }

  /// Una sessione è cambiata: elenco e, se è quella guardata, il suo schermo.
  void _cambiata(_Sessione s) {
    _mandaSessioni();
    if (_guardata == s.id) _mandaSchermo();
  }

  _Sessione? _sessione(BigInt id) {
    for (final s in _sessioni) {
      if (s.id == id) return s;
    }
    return null;
  }

  /// Il passo di una sessione al lavoro: una riga nuova, i secondi che passano.
  void _battito() {
    _giri++;
    for (final s in _sessioni) {
      if (s.sintesi != 'in_produzione' || s.standby) continue;
      s.secondi += battito?.inSeconds ?? 1;
      s.cpu = 18 + Random(_giri + s.id.toInt()).nextInt(40).toDouble();
      final ciclo = s.ciclo;
      if (ciclo.isNotEmpty && _giri % 2 == 0) {
        final (attivita, righe) = ciclo[s.passo % ciclo.length];
        s.passo++;
        s.attivita = attivita;
        s.linee.addAll(righe);
        s.messaggio('agente', attivita);
      }
    }
    _mandaSessioni();
    _mandaRisorse();
    _mandaSchermo();
  }

  // ───────────────────────── lo schermo ─────────────────────────

  SchermoApp _schermo(_Sessione s) {
    final corpo = <LineaApp>[...s.linee, ...s.richiesta, semplice('')];
    int? cursore;
    var colonna = 0;
    if (s.richiesta.isEmpty) {
      if (s.sintesi == 'in_produzione') {
        corpo.add(riga([('✻ ', 13, false), ('${s.attivita}… ', 13, true), ('(${s.secondi}s · esc per interrompere)', 8, false)]));
      } else {
        final simbolo = switch (s.tipo) { 'codex' => '› ', 'goose' => '( O)> ', _ => '> ' };
        corpo.add(riga([(simbolo, 8, true), (s.bozza, null, false)]));
        colonna = simbolo.length + s.bozza.length;
      }
    }
    // Nello storico: lo schermo sale di `indietro` righe, senza cursore (come sul Mac).
    final indietro = min(s.indietro, max(0, corpo.length - _righe));
    final fine = corpo.length - indietro;
    final vis = corpo.sublist(max(0, fine - _righe), fine);
    if (indietro == 0 && s.richiesta.isEmpty && s.sintesi != 'in_produzione') cursore = vis.length - 1;
    return SchermoApp(id: s.id, cols: _cols, righe: _righe, cursoreRiga: cursore, cursoreColonna: colonna, linee: vis, appCursore: false);
  }

  // ───────────────────────── le sessioni ─────────────────────────

  @override
  void conversazione(BigInt id, {String? prima, String? versione}) {
    final s = _sessione(id);
    if (s == null) return;
    final v = s.messaggi.length.toString();
    if (prima == null && versione == v) return;
    final fine = prima == null ? s.messaggi.length : int.tryParse(prima);
    if (fine == null || fine < 0 || fine > s.messaggi.length) {
      _manda(NotiziaApp.conversazione(id: id, prima: prima, versione: '', messaggi: const [], errore: 'Pagina non valida'));
      return;
    }
    final inizio = max(0, fine - 30);
    _manda(NotiziaApp.conversazione(
      id: id,
      prima: prima,
      versione: v,
      precedente: inizio == 0 ? null : inizio.toString(),
      messaggi: s.messaggi.sublist(inizio, fine),
    ));
  }

  @override
  void guarda(BigInt id) {
    _guardata = id;
    _mandaSchermo();
  }

  @override
  void smetti() {
    _guardata = null;
    _manda(const NotiziaApp.schermo());
  }

  @override
  void scrivi(BigInt id, String testo, {String? prompt}) {
    final s = _sessione(id);
    if (s == null || (prompt != null && prompt != s.uuid)) return;
    s.bozza += testo;
    if (_guardata == id) _mandaSchermo();
  }

  @override
  void tasto(BigInt id, TastoApp t, {String? prompt}) {
    final s = _sessione(id);
    if (s == null || (prompt != null && prompt != s.uuid)) return;
    switch (t) {
      case TastoApp.invio:
        final testo = s.bozza.trim();
        s.bozza = '';
        if (s.richiesta.isNotEmpty) {
          // Il permesso lasciato al terminale: «1» (o Invio) consente, «2»/«3» negano.
          final p = _permessoDi(s.id);
          if (testo.isEmpty || testo == '1') {
            _accetta(s, p);
          } else {
            _rifiuta(s, p);
          }
        } else if (id == _coordinatore) {
          _alCoordinatore(testo);
        } else if (testo.isNotEmpty) {
          _lavora(s, testo);
        } else {
          _cambiata(s);
        }
      case TastoApp.esc || TastoApp.ctrlC:
        s.bozza = '';
        if (s.richiesta.isNotEmpty) {
          _rifiuta(s, _permessoDi(s.id));
        } else if (s.sintesi == 'in_produzione') {
          s.linee.add(riga([('  └  ', 8, false), ('Interrotto da te', 3, false)]));
          _pronta(s, 'Interrotta: aspetta istruzioni');
        }
        _cambiata(s);
      default:
        break;
    }
  }

  /// Una richiesta scritta nel terminale di una sessione: ci lavora un po' e risponde.
  void _lavora(_Sessione s, String testo) {
    s.messaggio('utente', testo);
    s.linee
      ..add(semplice(''))
      ..add(riga([('> ', 8, true), (testo, 15, false)]));
    s.sintesi = 'in_produzione';
    s.attivita = 'Ci lavoro';
    s.secondi = 0;
    _cambiata(s);
    _dopo(pausa * 2, () {
      s.risposta('Fatto. In questa prova il lavoro è finto: nessun file cambia davvero.');
      _pronta(s, 'Ha finito: aspetta il prossimo compito');
      _cambiata(s);
    });
  }

  void _pronta(_Sessione s, String attivita) {
    s.sintesi = 'aspetta_prompt';
    s.attivita = attivita;
    s.cpu = 1;
  }

  @override
  void tieniFerma(BigInt id, bool ferma) {}

  /// Positivo: indietro nello storico; non oltre la prima riga né oltre lo schermo dal vivo.
  @override
  void scorri(BigInt id, int righe) {
    final s = _sessione(id);
    if (s == null) return;
    // Le righe di `_schermo`: storico, richiesta, una vuota e il prompt (o «al lavoro»).
    final tutte = s.linee.length + s.richiesta.length + 1 + (s.richiesta.isEmpty ? 1 : 0);
    s.indietro = (s.indietro + righe).clamp(0, max(0, tutte - _righe)).toInt();
    if (_guardata == id) _mandaSchermo();
  }

  /// Le ultime righe scritte di ogni sessione viva, come il custode le manda al mosaico.
  @override
  void anteprime() {
    const quante = 12;
    final fuori = <AnteprimaApp>[];
    for (final s in _sessioni) {
      if (s.standby || (s.id == _coordinatore && _modo == 'nessuno')) continue;
      final linee = [...s.linee, ...s.richiesta];
      if (s.richiesta.isEmpty && s.sintesi == 'in_produzione') {
        linee.add(riga([('✻ ', 13, false), ('${s.attivita}… ', 13, true), ('(${s.secondi}s)', 8, false)]));
      }
      while (linee.isNotEmpty && linee.last.testo.trim().isEmpty) {
        linee.removeLast();
      }
      fuori.add(AnteprimaApp(id: s.id, cols: _cols, linee: linee.sublist(max(0, linee.length - quante))));
    }
    _dopo(const Duration(milliseconds: 60), () => _manda(NotiziaApp.anteprime(anteprime: fuori)));
  }

  @override
  void riprendi(BigInt id) {
    final s = _sessione(id);
    if (s == null || !s.standby) return;
    s.standby = false;
    s.memoriaMb = 380;
    _pronta(s, 'Riaperta: aspetta il prossimo compito');
    s.risposta('Riprendo da dove avevo lasciato.');
    _cambiata(s);
    _mandaRisorse();
    _manda(NotiziaApp.avviso(testo: '${s.nome} è di nuovo aperta'));
  }

  // ───────────────────────── le attese ─────────────────────────

  Attesa_Permesso? _permessoDi(BigInt sessione) {
    for (final a in _attese) {
      if (a is Attesa_Permesso && a.id == sessione) return a;
    }
    return null;
  }

  void _togli(bool Function(Attesa) quale) {
    _attese.removeWhere(quale);
    _mandaAttese();
  }

  @override
  void consenti(Attesa_Permesso letto) {
    final s = _sessione(letto.id);
    if (s == null || !_attese.any((a) => a is Attesa_Permesso && a.richiesta == letto.richiesta)) return;
    _accetta(s, letto);
  }

  @override
  void nega(BigInt richiesta) {
    for (final a in _attese) {
      if (a is Attesa_Permesso && a.richiesta == richiesta) {
        final s = _sessione(a.id);
        if (s != null) _rifiuta(s, a);
        return;
      }
    }
  }

  void _accetta(_Sessione s, Attesa_Permesso? p) {
    if (p != null) _togli((a) => a is Attesa_Permesso && a.richiesta == p.richiesta);
    s.richiesta = const [];
    s.messaggio('strumento', '', StrumentoChatApp(
      nome: 'Bash', argomenti: p?.dettaglio ?? 'npm test', riuscito: true, estratto: 'Test: 24 superati, 24 totali (3,1 s)',
    ));
    s.linee.addAll([
      riga([('● ', 2, true), ('Bash', 15, true), ('(${p?.dettaglio ?? 'npm test'})', null, false)]),
      riga([('  └  ', 8, false), ('PASS', 2, true), (' src/carrello/totale.test.ts', null, false)]),
      riga([('  └  ', 8, false), ('PASS', 2, true), (' src/carrello/Riepilogo.test.tsx', null, false)]),
      riga([('  └  ', 8, false), ('Test: 24 superati, 24 totali (3,1 s)', 2, false)]),
    ]);
    s.sintesi = 'in_produzione';
    s.attivita = 'Rifinisce il riepilogo dell\'ordine';
    s.secondi = 0;
    _cambiata(s);
    _dopo(pausa * 3, () {
      s.risposta('Tutti i test passano: il carrello è pronto per la revisione.');
      _pronta(s, 'Ha finito: aspetta il prossimo compito');
      _cambiata(s);
    });
  }

  void _rifiuta(_Sessione s, Attesa_Permesso? p) {
    if (p != null) _togli((a) => a is Attesa_Permesso && a.richiesta == p.richiesta);
    s.richiesta = const [];
    s.linee.addAll([
      riga([('● ', 1, true), ('Bash', 15, true), ('(${p?.dettaglio ?? 'npm test'})', null, false)]),
      riga([('  └  ', 8, false), ('Negato da te', 1, false)]),
    ]);
    s.risposta('Va bene, non eseguo i test. Dimmi tu come preferisci andare avanti.');
    _pronta(s, 'Aspetta istruzioni');
    _cambiata(s);
  }

  @override
  void lascia(BigInt richiesta) {
    // La richiesta torna al terminale: resta lì, con le sue scelte, finché non rispondi.
    final a = _attese.where((a) => switch (a) {
          Attesa_Permesso(richiesta: final r) || Attesa_Domanda(richiesta: final r) => r == richiesta,
          _ => false,
        }).toList();
    if (a.isEmpty) return;
    final nome = switch (a.first) { Attesa_Permesso(:final sessione) || Attesa_Domanda(:final sessione) => sessione, _ => '' };
    _togli((x) => a.contains(x));
    _manda(NotiziaApp.avviso(testo: 'La richiesta di $nome resta nel terminale'));
  }

  @override
  void rispondiDomanda(BigInt richiesta, List<String> risposte) {
    Attesa_Domanda? d;
    for (final a in _attese) {
      if (a is Attesa_Domanda && a.richiesta == richiesta) d = a;
    }
    if (d == null) return;
    _togli((a) => a == d);
    final s = _sessione(d.id);
    if (s == null) return;
    s.richiesta = const [];
    s.messaggio('utente', risposte.join(', '));
    s.linee.add(riga([('  └  ', 8, false), ('Hai scelto: ${risposte.join(', ')}', 6, false)]));
    s.sintesi = 'in_produzione';
    s.attivita = risposte.first;
    s.secondi = 0;
    _cambiata(s);
    _dopo(pausa * 2, () {
      s.risposta('Fatto: «${risposte.first}». Aspetto il prossimo compito.');
      _pronta(s, 'Ha finito: aspetta il prossimo compito');
      _cambiata(s);
    });
  }

  @override
  void inviaProposta(BigInt proposta) => _togli((a) => a is Attesa_Proposta && a.proposta == proposta);
  @override
  void scartaProposta(BigInt proposta) => _togli((a) => a is Attesa_Proposta && a.proposta == proposta);
  @override
  void rispondiApertura(BigInt domanda, bool si) => _togli((a) => a is Attesa_Apertura && a.domanda == domanda);
  @override
  void confermaDiscussione(BigInt discussione, bool si) => _togli((a) => a is Attesa_Discussione && a.discussione == discussione);

  @override
  void confermaRevisione(BigInt revisione, bool si) {
    _togli((a) => a is Attesa_Revisione && a.revisione == revisione);
    _statoRevisione(revisione, si ? 'in_corso' : 'rifiutata', '');
    if (si) {
      _dopo(pausa * 4, () => _statoRevisione(revisione, 'pronta', 'Nessun problema: i testi tradotti sono coerenti, 3 suggerimenti di stile.'));
    }
  }

  void _statoRevisione(BigInt revisione, String stato, String sintesi) {
    final i = _revisioni.indexWhere((r) => r.revisione == revisione);
    if (i < 0) return;
    final r = _revisioni[i];
    _revisioni[i] = RevisioneApp(
        revisione: r.revisione, id: r.id, progetto: r.progetto, revisore: r.revisore, tipo: r.tipo, stato: stato, motivo: r.motivo, sintesi: sintesi);
    _manda(NotiziaApp.revisioni(revisioni: List.of(_revisioni)));
  }

  @override
  void rapporto(BigInt revisione) {
    final rapporti = _portatile ? _rapportiPortatile : _rapporti;
    _manda(NotiziaApp.rapporto(revisione: revisione, testo: rapporti[revisione.toInt()] ?? _rapportoVuoto));
  }

  // ───────────────────────── il coordinatore ─────────────────────────

  @override
  void scegliCoordinatore(String modo, bool voce) {
    _modo = modo;
    _voce = voce;
    if (modo == 'nessuno' && _guardata == _coordinatore) _guardata = null;
    _mandaCoordinatore();
    _mandaSessioni();
  }

  @override
  void ultimeRisposte(BigInt id) => _manda(NotiziaApp.risposte(id: id, voci: List.of(_voci)));

  void _alCoordinatore(String domanda) {
    final s = _sessione(_coordinatore);
    if (s == null || domanda.isEmpty) return;
    _voci.add(VoceApp(ruolo: 'utente', testo: domanda));
    s.messaggio('utente', domanda);
    s.linee.addAll(_aCapo('> $domanda', 15));
    s.sintesi = 'in_produzione';
    s.attivita = 'Pensa alla risposta';
    s.secondi = 0;
    _cambiata(s);
    ultimeRisposte(_coordinatore);
    _dopo(pausa, () {
      final r = _rispostaPer(domanda);
      _voci.add(VoceApp(ruolo: 'coordinatore', testo: r));
      s.messaggio('agente', r);
      s.linee.addAll(_aCapo('● $r', null));
      _pronta(s, 'Tiene d\'occhio le sessioni');
      _cambiata(s);
      ultimeRisposte(_coordinatore);
    });
  }

  String _rispostaPer(String domanda) {
    final d = domanda.toLowerCase();
    if (d.contains('ciao') || d.contains('buongiorno')) {
      return 'Ciao! Sono il coordinatore finto della prova: chiedimi come vanno le sessioni, oppure di fermarne una.';
    }
    if (_portatile || d.contains('come va') || d.contains('stato') || d.contains('sessioni')) return _riepilogo();
    if (d.contains('ferma') || d.contains('stop') || d.contains('basta')) {
      return 'Fatto: ho chiesto ad api-prenotazioni di fermarsi dopo i test e di scrivermi un riepilogo. Te lo passo appena arriva.';
    }
    if (d.contains('test')) {
      return 'I test di negozio-web aspettano il tuo permesso (Bash: npm test). Li trovi in cima, in «Aspettano te».';
    }
    const altre = [
      'Ricevuto. Lo passo alla sessione giusta e ti avviso quando ha finito.',
      'Ci penso io: intanto app-ricette ha finito le traduzioni, ti va di guardare il mockup che ha preparato?',
      'Questa è una prova: nessun Mac riceve davvero i tuoi messaggi. Con un Mac abbinato ti risponde Claude o Codex.',
    ];
    return altre[_risposteDate++ % altre.length];
  }

  String _riepilogo() {
    final parti = <String>[];
    for (final s in _sessioni) {
      if (s.id == _coordinatore || s.standby) continue;
      parti.add(switch (s.sintesi) {
        'aspetta_te' => '${s.nome} aspetta te',
        'in_produzione' => '${s.nome} sta lavorando (${s.attivita.toLowerCase()})',
        _ => '${s.nome} ha finito e aspetta un compito',
      });
    }
    return 'Ecco come vanno: ${parti.join('; ')}.';
  }

  /// Il testo spezzato in righe larghe come il terminale.
  List<LineaApp> _aCapo(String testo, int? colore) {
    final out = <LineaApp>[];
    var resto = testo;
    var primo = true;
    while (resto.isNotEmpty) {
      final max = _cols - 2;
      var taglio = resto.length <= max ? resto.length : resto.lastIndexOf(' ', max);
      if (taglio <= 0) taglio = min(max, resto.length);
      out.add(semplice('${primo ? '' : '  '}${resto.substring(0, taglio).trimRight()}', colore));
      resto = resto.substring(taglio).trimLeft();
      primo = false;
    }
    return out;
  }

  // ───────────────────────── sessioni nuove ─────────────────────────

  @override
  void cerca(String testo) {
    final t = testo.trim().toLowerCase();
    _manda(NotiziaApp.progetti(progetti: [
      for (final (nome, descrizione) in _portatile ? _progettiPortatile : _progetti)
        if (t.isEmpty || nome.contains(t) || descrizione.toLowerCase().contains(t))
          ProgettoApp(nome: nome, cartella: '$_cartellaProgetti/$nome', descrizione: descrizione, sessione: _apertaIn(nome)),
    ]));
  }

  BigInt? _apertaIn(String nome) {
    for (final s in _sessioni) {
      if (s.nome == nome && !s.standby && s.id != _coordinatore) return s.id;
    }
    return null;
  }

  @override
  void chiediProfili() => _manda(const NotiziaApp.profili(
        profili: ProfiliApp(
          profili: [
            ProfiloApp(nome: 'Claude', tipo: 'claude', descrizione: 'Claude Code'),
            ProfiloApp(nome: 'Codex', tipo: 'codex', descrizione: 'ChatGPT (Codex)'),
            ProfiloApp(nome: 'Goose', tipo: 'endpoint', descrizione: 'Goose con un modello del Mac'),
          ],
          predefinito: 'Claude',
          modelli: [ModelloApp(id: 'qwen3-coder', nome: 'Qwen3 Coder 30B', caricato: false)],
        ),
      ));

  @override
  void apri(String cartella) => _nuova(cartella, 'claude');
  @override
  void apriProfilo(String cartella, String profilo) => _nuova(cartella, switch (profilo.toLowerCase()) {
        'codex' => 'codex',
        'goose' => 'goose',
        _ => 'claude',
      });
  @override
  void apriLocale(String cartella, String modello) => _nuova(cartella, 'locale');

  void _nuova(String cartella, String tipo) {
    final pezzi = cartella.split('/').where((p) => p.isNotEmpty);
    final nome = pezzi.isEmpty ? 'progetto' : pezzi.last;
    final esistente = _apertaIn(nome);
    if (esistente != null) {
      _manda(NotiziaApp.avviso(testo: '$nome è già aperta'));
      return;
    }
    // In standby: si riprende quella, come fa il Mac.
    for (final s in _sessioni) {
      if (s.nome == nome && s.standby) return riprendi(s.id);
    }
    _dopo(pausa, () {
      final s = _Sessione(
        id: BigInt.from(_prossimoId++),
        nome: nome,
        tipo: tipo,
        sintesi: 'in_produzione',
        compito: 'Sessione appena aperta dal telefono',
        attivita: 'Legge il progetto',
        tag: const ['nuova'],
        memoriaMb: 310,
        cpu: 22,
        linee: [..._intestazione(tipo, nome), semplice('')],
      )..risposta('Ciao! Leggo il progetto per capire come è fatto.');
      _sessioni.add(s);
      _cambiata(s);
      _mandaRisorse();
      _manda(NotiziaApp.avviso(testo: 'Sessione aperta: $nome'));
      _dopo(pausa * 2, () {
        // La sessione nuova fa una domanda (come AskUserQuestion di Claude).
        final r = BigInt.from(_prossimaRichiesta++);
        s.risposta('Ho letto il progetto. Da dove comincio?');
        s.sintesi = 'aspetta_te';
        s.attivita = 'Ti chiede da dove cominciare';
        s.cpu = 2;
        _attese.add(Attesa.domanda(richiesta: r, id: s.id, sessione: nome, domande: const [
          DomandaApp(testo: 'Da dove comincio?', intestazione: 'Primo passo', opzioni: ['Leggere il README', 'Eseguire i test', 'Elencare i TODO'], multipla: false),
        ]));
        _cambiata(s);
        _mandaAttese();
      });
    });
  }

  // ───────────────────────── i mockup ─────────────────────────

  @override
  void rispondiMockup(BigInt mockup, String esito, String variante, String commento) {
    final i = _mockup.indexWhere((m) => m.mockup == mockup);
    if (i < 0) return;
    final m = _mockup.removeAt(i);
    _manda(NotiziaApp.mockup(mockup: List.of(_mockup)));
    final testo = switch (esito) {
      'approvato' => 'approvata «$variante»',
      'modifica' => 'modifica a «$variante»: $commento',
      _ => 'rimandato',
    };
    _manda(NotiziaApp.avviso(testo: 'Risposta mandata a ${m.sessione}: $testo'));
    final s = _sessione(m.id);
    if (s == null) return;
    s.messaggio('utente', 'Mockup: $testo');
    s.linee
      ..add(semplice(''))
      ..add(riga([('> ', 8, true), ('Mockup: $testo', 15, false)]));
    if (esito == 'rimandato') {
      _cambiata(s);
      return;
    }
    s.sintesi = 'in_produzione';
    s.attivita = 'Costruisce la schermata scelta';
    s.secondi = 0;
    _cambiata(s);
    _dopo(pausa * 3, () {
      s.risposta('Schermata della ricetta pronta, come nel mockup.');
      _pronta(s, 'Ha finito: aspetta il prossimo compito');
      _cambiata(s);
    });
  }

  /// La pagina della variante, già scritta: niente server, niente rete.
  @override
  Future<String> apriMockup(BigInt mockup, int variante) async {
    final html = variante == 0 ? _mockupSchede : _mockupElenco;
    return 'data:text/html;charset=utf-8;base64,${base64Encode(utf8.encode(html))}';
  }

  @override
  void chiudiMockup() {}

  // ───────────────────────── ciò che la prova non fa ─────────────────────────

  @override
  Nucleo perMac(String nodo) => throw UnsupportedError('Ogni Mac finto ha già il suo nucleo');
  @override
  Uint8List nuovaIdentita() => Uint8List(32);
  @override
  String chiavePubblica(List<int> segreto) => '';
  @override
  InvitoApp leggiInvito(String url) => throw Exception('Nella prova non si abbina nessun Mac');
  @override
  Stream<PassoAbbinamento> abbina(List<int> segreto, String url, String nome) =>
      Stream.value(const PassoAbbinamento.errore(messaggio: 'Nella prova non si abbina nessun Mac'));
  @override
  void annullaAbbinamento() {}
  @override
  String impostaRelay(String mac, String relay) => throw Exception('Il Mac finto non ha un relay');
  @override
  String relayDelMac(String mac) => '';
  @override
  Uint8List nuovaChiaveNotifiche() => Uint8List(32);
  @override
  void registraNotifiche(String piattaforma, String token, List<int> chiave) {}
  @override
  NotificaApp apriNotifica(List<int> chiave, String blob) => throw Exception('Il Mac finto non manda notifiche');

  // ───────────────────────── il contenuto di esempio ─────────────────────────

  void _seminaCoordinatore(String riepilogo) {
    final coord = _Sessione(
      id: _coordinatore,
      nome: 'Coordinatore',
      tipo: 'coordinatore',
      sintesi: 'aspetta_prompt',
      compito: 'Tiene d\'occhio le sessioni e ti risponde',
      attivita: 'Tiene d\'occhio le sessioni',
      tag: const ['regia'],
      memoriaMb: 290,
      linee: _intestazione(_modo, 'coordinatore'),
    );
    _voci.addAll([
      const VoceApp(ruolo: 'utente', testo: 'Come vanno le sessioni?'),
      VoceApp(ruolo: 'coordinatore', testo: riepilogo),
    ]);
    for (final v in _voci) {
      coord.messaggio(v.ruolo == 'utente' ? 'utente' : 'agente', v.testo);
      coord.linee.addAll(_aCapo('${v.ruolo == 'utente' ? '>' : '●'} ${v.testo}', v.ruolo == 'utente' ? 15 : null));
    }
    _sessioni.add(coord);
  }

  /// La sessione 2 e la richiesta 101 esistono anche sul Mac mini, con contenuti diversi.
  void _seminaPortatile() {
    _modo = 'codex';
    _seminaCoordinatore('diario-viaggi ha importato le foto. Aspetta che tu scelga come raggrupparle.');
    const domanda = 'Come raggruppo le foto?';
    const album = 'Crea gli album del viaggio in Sicilia';
    final diario = _Sessione(
      id: BigInt.two,
      nome: 'diario-viaggi',
      tipo: 'claude',
      sintesi: 'aspetta_te',
      compito: 'Organizza le foto del viaggio in Sicilia',
      attivita: 'Aspetta la tua scelta per gli album',
      tag: const ['swift', 'foto'],
      memoriaMb: 360,
      linee: [
        ..._intestazione('claude', 'diario-viaggi'),
        semplice(''),
        semplice('> $album'),
      ],
    )
      ..messaggio('utente', album)
      ..risposta('Ho importato 82 foto. $domanda');
    _sessioni.add(diario);
    _attese.add(Attesa.domanda(richiesta: BigInt.from(101), id: diario.id, sessione: diario.nome, domande: const [
      DomandaApp(testo: domanda, intestazione: 'Album', opzioni: ['Per data', 'Per città'], multipla: false),
    ]));
    _revisioni.add(RevisioneApp(
      revisione: BigInt.from(3),
      id: diario.id,
      progetto: diario.nome,
      revisore: 'Codex',
      tipo: 'strumenti',
      stato: 'pronta',
      motivo: 'Controllo delle foto importate',
      sintesi: '82 foto importate, nessun duplicato.',
    ));
  }

  void _semina() {
    _seminaCoordinatore('negozio-web aspetta il tuo permesso per eseguire i test. api-prenotazioni sta spostando le query su SQLx. '
        'app-ricette ha finito le traduzioni e ti ha preparato un mockup da scegliere.');

    const carrello = "aggiungi il carrello con il riepilogo dell'ordine";
    final negozio = _Sessione(
      id: BigInt.two,
      nome: 'negozio-web',
      tipo: 'claude',
      sintesi: 'aspetta_te',
      compito: 'Aggiunge il carrello con il riepilogo dell\'ordine',
      attivita: 'Chiede di eseguire npm test',
      tag: const ['react', 'typescript'],
      cpu: 2,
      memoriaMb: 540,
      contestoPct: 88,
      linee: [
        ..._intestazione('claude', 'negozio-web'),
        semplice(''),
        riga([('> ', 8, true), (carrello, 15, false)]),
        semplice(''),
        riga([('● ', 15, true), ('Leggo come è fatto il carrello adesso.', null, false)]),
        riga([('  └  ', 8, false), ('Read ', 6, true), ('src/carrello/Carrello.tsx (142 righe)', null, false)]),
        riga([('● ', 15, true), ('Aggiungo il riepilogo e il calcolo del totale.', null, false)]),
        riga([('  └  ', 8, false), ('Edit ', 6, true), ('src/carrello/totale.ts ', null, false), ('(+38 −4)', 2, false)]),
        riga([('  └  ', 8, false), ('Write ', 6, true), ('src/carrello/Riepilogo.tsx (96 righe)', null, false)]),
      ],
    )
      ..messaggio('utente', carrello)
      ..messaggio('agente', 'Aggiungo il **riepilogo** e il calcolo del totale.')
      ..messaggio('strumento', '', const StrumentoChatApp(nome: 'Edit', argomenti: 'src/carrello/totale.ts', riuscito: true, estratto: '+38 −4'))
      ..risposta('Eseguo i test prima di andare avanti.')
      ..richiesta = _riquadro([
        [('Comando Bash', 15, true)],
        [('  npm test', 3, false)],
        [('  Esegue i test del carrello', 8, false)],
        [],
        [('Vuoi procedere?', null, true)],
        [('❯ 1. Sì', 6, true)],
        [('  2. Sì, e non chiedere più per npm test', null, false)],
        [('  3. No, e dimmi cosa fare diversamente', null, false)],
      ]);

    const query = 'sposta le query su sqlx con i controlli a compilazione';
    final api = _Sessione(
      id: BigInt.from(3),
      nome: 'api-prenotazioni',
      tipo: 'codex',
      sintesi: 'in_produzione',
      compito: 'Sposta le query del database su SQLx',
      attivita: 'Modifica src/db/prenotazioni.rs',
      tag: const ['rust', 'postgres'],
      agenti: 2,
      cpu: 34,
      memoriaMb: 720,
      bloccataMin: 12,
      linee: [
        ..._intestazione('codex', 'api-prenotazioni'),
        semplice(''),
        riga([('› ', 8, true), (query, 15, false)]),
        semplice(''),
        riga([('• ', 6, true), ('Leggo src/db/mod.rs e le migrazioni', null, false)]),
        riga([('  └ ', 8, false), ('7 file, 1 240 righe', 8, false)]),
        riga([('• ', 6, true), ('Modifico src/db/prenotazioni.rs', null, false)]),
        riga([('  └ ', 8, false), ('+24 ', 2, false), ('−17', 1, false)]),
      ],
    )
      ..messaggio('utente', query)
      ..messaggio('agente', 'Leggo `src/db/mod.rs` e le migrazioni.')
      ..messaggio('strumento', '', const StrumentoChatApp(nome: 'Edit', argomenti: 'src/db/prenotazioni.rs', riuscito: true, estratto: '+24 −17'))
      ..ciclo = [
        ('Esegue cargo check', [riga([('• ', 6, true), ('Eseguo cargo check', null, false)]), riga([('  └ ', 8, false), ('0 errori, 2 avvisi', 3, false)])]),
        ('Riscrive la query delle disponibilità', [riga([('• ', 6, true), ('Riscrivo la query delle disponibilità con query_as!', null, false)])]),
        ('Esegue i test del database', [riga([('• ', 6, true), ('Eseguo cargo test db::', null, false)]), riga([('  └ ', 8, false), ('18 superati', 2, false)])]),
        ('Aggiorna la migrazione', [riga([('• ', 6, true), ('Aggiungo la migrazione 0007_indice_date.sql', null, false)])]),
        ('Modifica src/db/clienti.rs', [riga([('• ', 6, true), ('Modifico src/db/clienti.rs', null, false)]), riga([('  └ ', 8, false), ('+11 ', 2, false), ('−9', 1, false)])]),
      ];

    const traduci = "traduci l'app in inglese";
    const tradotto = 'Ho tradotto 214 testi. Restano da rivedere i 6 più lunghi.';
    const mockup = 'Ti ho preparato anche un mockup della schermata ricetta.';
    final ricette = _Sessione(
      id: BigInt.from(4),
      nome: 'app-ricette',
      tipo: 'goose',
      sintesi: 'aspetta_prompt',
      compito: 'Traduce l\'app in inglese',
      attivita: 'Ha finito: traduzioni pronte',
      consiglio: 'Prossimo passo: rivedere i 6 testi più lunghi',
      tag: const ['flutter', 'i18n'],
      cpu: 1,
      memoriaMb: 410,
      linee: [
        ..._intestazione('goose', 'app-ricette'),
        semplice(''),
        riga([('( O)> ', 8, true), (traduci, 15, false)]),
        semplice(''),
        riga([('─── text_editor | developer ───', 5, false)]),
        riga([('path: ', 8, false), ('lib/l10n/app_en.arb', null, false)]),
        riga([('command: ', 8, false), ('write', null, false)]),
        semplice(''),
        riga([(tradotto, null, false)]),
        riga([(mockup, null, false)]),
      ],
    )
      ..messaggio('utente', traduci)
      ..messaggio('agente', '$tradotto\n\n$mockup');

    final studio = _Sessione(
      id: BigInt.from(5),
      nome: 'sito-studio',
      tipo: 'claude',
      sintesi: 'aspetta_prompt',
      compito: 'Aggiorna le pagine dei servizi',
      attivita: 'In standby per liberare memoria',
      tag: const ['astro'],
      memoriaMb: 0,
      cpu: 0,
      standby: true,
      linee: _intestazione('claude', 'sito-studio'),
    );

    _sessioni.addAll([negozio, api, ricette, studio]);
    _attese.addAll([
      Attesa.permesso(richiesta: BigInt.from(101), id: negozio.id, sessione: negozio.nome, strumento: 'Bash', dettaglio: 'npm test', completo: true),
      Attesa.revisione(revisione: BigInt.from(5), progetto: 'app-ricette', revisore: 'GLM', motivo: 'Controllo dei testi tradotti.'),
    ]);
    _mockup.add(MockupApp(
      mockup: BigInt.from(7),
      id: ricette.id,
      sessione: ricette.nome,
      domanda: 'Come mostro la ricetta sul telefono?',
      varianti: const ['Schede', 'Elenco'],
    ));
    _revisioni.addAll([
      RevisioneApp(
        revisione: BigInt.from(3),
        id: negozio.id,
        progetto: 'negozio-web',
        revisore: 'Codex',
        tipo: 'avversariale',
        stato: 'pronta',
        motivo: 'Il carrello tocca i pagamenti',
        sintesi: '2 problemi: il totale accetta quantità negative; manca un test sugli sconti.',
      ),
      RevisioneApp(
        revisione: BigInt.from(4),
        id: api.id,
        progetto: 'api-prenotazioni',
        revisore: 'GLM',
        tipo: 'sicurezza',
        stato: 'in_corso',
        motivo: 'Query nuove sul database',
        sintesi: '',
      ),
      RevisioneApp(
        revisione: BigInt.from(5),
        id: ricette.id,
        progetto: 'app-ricette',
        revisore: 'GLM',
        tipo: 'strumenti',
        stato: 'da_confermare',
        motivo: 'Controllo dei testi tradotti',
        sintesi: '',
      ),
    ]);
  }

  static const _cartellaProgetti = '/Users/prova/progetti';

  static const _progettiPortatile = [
    ('diario-viaggi', 'Album e mappe dei viaggi in Swift'),
    ('atlante-sentieri', 'Una guida ai percorsi di montagna'),
  ];

  static const _progetti = [
    ('negozio-web', 'Negozio online in React con carrello e pagamenti'),
    ('api-prenotazioni', 'API in Rust per le prenotazioni di un ristorante'),
    ('app-ricette', 'App Flutter di ricette con le liste della spesa'),
    ('sito-studio', 'Il sito di uno studio di architettura, fatto con Astro'),
    ('gestionale-magazzino', 'Gestionale del magazzino con Django'),
    ('bot-promemoria', 'Bot di Telegram che ricorda le scadenze'),
    ('libreria-grafici', 'Libreria TypeScript per grafici leggeri'),
  ];

  static const _rapportoVuoto = 'Il rapporto non è ancora pronto.';

  static const _rapportiPortatile = {
    3: 'Revisione di diario-viaggi (Codex)\n\nLe 82 foto importate sono tutte diverse. Ogni foto conserva data e posizione originali.',
  };

  static const _rapporti = {
    3: 'Revisione avversariale di negozio-web (Codex)\n\n'
        '1. src/carrello/totale.ts: il totale accetta quantità negative. Un articolo con quantità -1 '
        'abbassa il prezzo dell\'ordine. Serve un controllo prima della somma.\n\n'
        '2. Manca un test sugli sconti in percentuale sommati a quelli fissi.\n\n'
        'Il resto (riepilogo, arrotondamenti, valuta) è corretto.',
    5: 'Revisione degli strumenti di app-ricette (GLM)\n\n'
        'I 214 testi tradotti sono coerenti. Tre suggerimenti di stile:\n'
        '- «Add to list» invece di «Put in list»;\n'
        '- «Prep time» nelle schede corte;\n'
        '- le unità di misura restano metriche.',
  };

  static List<LineaApp> _intestazione(String tipo, String cartella) => switch (tipo) {
        'codex' => [
            riga([('>_ ', 6, true), ('OpenAI Codex', 15, true), (' (prova)', 8, false)]),
            riga([('   cartella: ', 8, false), ('~/progetti/$cartella', null, false)]),
          ],
        'goose' => [
            riga([('goose', 5, true), (' · sessione di prova', 8, false)]),
            riga([('cartella: ', 8, false), ('~/progetti/$cartella', null, false)]),
          ],
        _ => _riquadro([
            [('✻ ', 13, true), ('Claude Code', 15, true), (' (prova)', 8, false)],
            [],
            [('  cartella: ', 8, false), ('~/progetti/$cartella', null, false)],
          ]),
      };

  /// Righe dentro una cornice, come le finestre di Claude Code.
  static List<LineaApp> _riquadro(List<List<Pezzo>> righe) {
    const largo = 52;
    return [
      semplice('╭${'─' * largo}╮', 7),
      for (final r in righe)
        () {
          final lunghezza = r.fold<int>(0, (a, p) => a + p.$1.length);
          return riga([('│ ', 7, false), ...r, (' ' * max(0, largo - 1 - lunghezza), null, false), ('│', 7, false)]);
        }(),
      semplice('╰${'─' * largo}╯', 7),
    ];
  }
}

/// Un pezzo di riga: testo, colore ANSI (0-15, `null` quello normale) e grassetto.
typedef Pezzo = (String testo, int? colore, bool grassetto);

/// Bit che segna un colore della tavolozza (come `protocollo::INDICE`).
const _indice = 0x01000000;

/// Una riga del terminale fatta di pezzi colorati.
LineaApp riga(List<Pezzo> pezzi) {
  final b = StringBuffer();
  final tratti = <TrattoApp>[];
  for (final (testo, colore, grassetto) in pezzi) {
    final da = b.length;
    b.write(testo);
    if (colore != null || grassetto) {
      tratti.add(TrattoApp(da: da, a: b.length, fg: _indice | (colore ?? 16), grassetto: grassetto));
    }
  }
  return LineaApp(testo: b.toString(), tratti: tratti);
}

LineaApp semplice(String testo, [int? colore]) => riga([(testo, colore, false)]);

class _Sessione {
  _Sessione({
    required this.id,
    required this.nome,
    required this.tipo,
    required this.sintesi,
    required this.compito,
    required this.attivita,
    this.consiglio = '',
    this.tag = const [],
    this.agenti = 0,
    this.cpu = 1,
    this.memoriaMb = 200,
    this.standby = false,
    this.contestoPct,
    this.bloccataMin,
    List<LineaApp>? linee,
  }) : linee = linee ?? [];

  final BigInt id;
  String get uuid => standby ? '' : 'prova-$id';
  final String nome;
  final String tipo;
  String sintesi;
  String compito;
  String attivita;
  String consiglio;
  List<String> tag;
  int agenti;
  double cpu;
  int memoriaMb;
  bool standby;

  /// Gli allarmi della sessione: contesto quasi pieno, lavoro fermo da tanti minuti.
  int? contestoPct;
  int? bloccataMin;
  final List<LineaApp> linee;
  final messaggi = <MessaggioApp>[];

  void messaggio(String ruolo, String testo, [StrumentoChatApp? strumento]) {
    messaggi.add(MessaggioApp(chiave: messaggi.length.toString(), ruolo: ruolo, testo: testo, strumento: strumento));
  }

  void risposta(String testo) {
    messaggio('agente', testo);
    linee.add(riga([('● ', 15, true), (testo, null, false)]));
  }

  /// La richiesta aperta nel terminale (la cornice del permesso), sotto le righe.
  List<LineaApp> richiesta = const [];

  /// Quante righe indietro nello storico si guarda (0: in fondo).
  int indietro = 0;

  /// Ciò che si è scritto e non ancora mandato con Invio.
  String bozza = '';
  int secondi = 0;

  /// Le righe che aggiunge da sola mentre lavora, a giro.
  List<(String, List<LineaApp>)> ciclo = const [];
  int passo = 0;

  SessioneApp app() => SessioneApp(
        id: id,
        uuid: uuid,
        nome: nome,
        cartella: '${NucleoProva._cartellaProgetti}/$nome',
        sintesi: sintesi,
        tipo: tipo,
        compito: compito,
        attivita: attivita,
        consiglio: consiglio,
        tag: tag,
        agenti: agenti,
        cpu: cpu,
        memoriaMb: memoriaMb,
        inPila: false,
        inStandby: standby,
        appesi: 0,
        docker: false,
        contestoPct: contestoPct,
        bloccataMin: bloccataMin,
      );
}

const _mockupStile = '''
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
  body { margin: 0; font-family: -apple-system, Roboto, sans-serif; background: #fdf8f3; color: #2b2118; }
  header { padding: 18px 18px 8px; }
  h1 { font-size: 22px; margin: 0 0 4px; }
  .sotto { color: #8a7867; font-size: 14px; }
  .foto { height: 150px; border-radius: 18px; margin: 12px 18px; background: linear-gradient(135deg, #f4a261, #e76f51); display: flex; align-items: flex-end; padding: 14px; color: white; font-weight: 700; box-sizing: border-box; }
  .schede { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; padding: 0 18px 18px; }
  .scheda { background: white; border-radius: 16px; padding: 14px; box-shadow: 0 4px 14px rgba(0,0,0,.06); }
  .scheda b { display: block; font-size: 15px; margin-bottom: 4px; }
  .scheda span { color: #8a7867; font-size: 13px; }
  ul { list-style: none; padding: 0 18px; margin: 0; }
  li { display: flex; justify-content: space-between; padding: 13px 0; border-bottom: 1px solid #eadfd4; font-size: 15px; }
  li span { color: #8a7867; }
  .pulsante { margin: 18px; padding: 14px; border-radius: 14px; background: #2a9d8f; color: white; text-align: center; font-weight: 700; }
</style>''';

const _mockupSchede = '''<!doctype html><html lang="it"><head><meta charset="utf-8">$_mockupStile</head><body>
<header><h1>Pasta alla Norma</h1><div class="sotto">4 persone · 35 minuti · facile</div></header>
<div class="foto">Variante «Schede»</div>
<div class="schede">
  <div class="scheda"><b>Ingredienti</b><span>8 cose, 3 già in dispensa</span></div>
  <div class="scheda"><b>Procedimento</b><span>6 passi</span></div>
  <div class="scheda"><b>Tempi</b><span>15 min + 20 di cottura</span></div>
  <div class="scheda"><b>Varianti</b><span>Senza glutine, al forno</span></div>
</div>
<div class="pulsante">Aggiungi alla lista della spesa</div>
</body></html>''';

const _mockupElenco = '''<!doctype html><html lang="it"><head><meta charset="utf-8">$_mockupStile</head><body>
<header><h1>Pasta alla Norma</h1><div class="sotto">Variante «Elenco» · 4 persone · 35 minuti</div></header>
<ul>
  <li>Melanzane <span>2</span></li>
  <li>Pomodori pelati <span>400 g</span></li>
  <li>Maccheroni <span>320 g</span></li>
  <li>Ricotta salata <span>80 g</span></li>
  <li>Basilico <span>un mazzetto</span></li>
  <li>Aglio <span>1 spicchio</span></li>
  <li>Olio d'oliva <span>q.b.</span></li>
</ul>
<div class="pulsante">Aggiungi alla lista della spesa</div>
</body></html>''';
