import 'dart:async';

import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../tema.dart';
import 'mac.dart';

/// Una sessione nuova: si sceglie il profilo (★ il predefinito del Mac), si cerca il progetto
/// come con ⌘K oppure si scrive una cartella. Un progetto già aperto porta alla sua sessione:
/// la pagina si chiude restituendo il suo id.
class SchermataNuova extends StatefulWidget {
  const SchermataNuova({super.key, required this.collegamento});

  final Collegamento collegamento;

  @override
  State<SchermataNuova> createState() => _SchermataNuovaState();
}

class _SchermataNuovaState extends State<SchermataNuova> {
  final _cerca = TextEditingController();
  final _cartella = TextEditingController();
  Timer? _attesa;
  String? _profilo;
  bool _richiesti = false;

  @override
  void initState() {
    super.initState();
    widget.collegamento.progetti = null;
    widget.collegamento.profili = null;
    widget.collegamento.addListener(_cambio);
    _cambio();
  }

  void _cambio() {
    final c = widget.collegamento;
    if (c.stato != StatoCollegamento.collegato) {
      _attesa?.cancel();
      _richiesti = false;
    } else if (!_richiesti) {
      _richiesti = true;
      c.nucleo.chiediProfili();
      c.nucleo.cerca(_cerca.text.trim());
    }
  }

  @override
  void dispose() {
    widget.collegamento.removeListener(_cambio);
    _attesa?.cancel();
    _cerca.dispose();
    _cartella.dispose();
    super.dispose();
  }

  void _scrive(String t) {
    _attesa?.cancel();
    if (widget.collegamento.stato != StatoCollegamento.collegato) return;
    _attesa = Timer(const Duration(milliseconds: 250), () => widget.collegamento.nucleo.cerca(t.trim()));
  }

  String? _scelto(ProfiliApp? p) {
    if (p == null || p.profili.isEmpty) return null;
    final s = _profilo;
    if (s != null) return p.profili.any((x) => x.nome == s) ? s : null;
    if (p.profili.any((x) => x.nome == p.predefinito)) return p.predefinito;
    return p.profili.first.nome;
  }

  bool get _puoAprire {
    final c = widget.collegamento;
    return c.stato == StatoCollegamento.collegato && c.profili != null && (_profilo == null || _scelto(c.profili) != null);
  }

  void _apri(String cartella) {
    final c = cartella.trim();
    if (c.isEmpty || !_puoAprire) return;
    final profilo = _scelto(widget.collegamento.profili);
    // Solo un elenco esplicitamente vuoto permette di aprire Claude senza profilo.
    if (profilo == null) {
      widget.collegamento.nucleo.apri(c);
    } else {
      widget.collegamento.nucleo.apriProfilo(c, profilo);
    }
    Navigator.of(context).pop();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colori.fondo,
      appBar: AppBar(title: TitoloMac(widget.collegamento, 'Nuova sessione')),
      body: Sfondo(
        child: SafeArea(
          top: false,
          child: ListenableBuilder(
            listenable: widget.collegamento,
            builder: (context, _) {
              final c = widget.collegamento;
              final profili = c.profili;
              final scelto = _scelto(profili);
              final puoAprire = _puoAprire;
              final progetti = c.progetti;
              return ListView(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
                children: [
                  const _Titolo('Profilo'),
                  if (profili != null && _profilo != null && scelto == null)
                    Text('Il profilo «$_profilo» non è più disponibile. Scegline un altro.', style: const TextStyle(color: Colori.ambra)),
                  if (profili == null)
                    const Padding(padding: EdgeInsets.only(bottom: 12), child: Text('I profili arrivano dal Mac…', style: TextStyle(color: Colori.tenue)))
                  else if (profili.profili.isEmpty && _profilo != null)
                    TextButton(onPressed: () => setState(() => _profilo = null), child: const Text('Usa Claude'))
                  else if (profili.profili.isEmpty)
                    const Padding(padding: EdgeInsets.only(bottom: 12), child: Text('Claude', style: TextStyle(color: Colori.tenue)))
                  else
                    Wrap(spacing: 8, runSpacing: 8, children: [
                      for (final p in profili.profili)
                        ChoiceChip(
                          key: ValueKey('profilo-${p.nome}'),
                          label: Text(p.nome == profili.predefinito ? '★ ${p.nome}' : p.nome),
                          tooltip: p.descrizione.isEmpty ? null : p.descrizione,
                          selected: p.nome == scelto,
                          onSelected: (_) => setState(() => _profilo = p.nome),
                          selectedColor: Colori.viola.withValues(alpha: 0.35),
                          backgroundColor: Colori.vetro,
                          side: const BorderSide(color: Colori.bordo),
                        ),
                    ]),
                  if (profili?.errore != null)
                    Padding(padding: const EdgeInsets.only(top: 6), child: Text('Modelli locali: ${profili!.errore!}', style: const TextStyle(color: Colori.ambra, fontSize: 12))),
                  const SizedBox(height: 20),
                  TextField(
                    controller: _cerca,
                    onChanged: _scrive,
                    autocorrect: false,
                    decoration: const InputDecoration(labelText: 'Cerca un progetto', prefixIcon: Icon(Icons.search_rounded)),
                  ),
                  const SizedBox(height: 12),
                  AnimatedSize(
                    duration: durata,
                    alignment: Alignment.topCenter,
                    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                      if (progetti == null)
                        const Padding(
                          padding: EdgeInsets.symmetric(vertical: 16),
                          child: Text('Cerco i progetti sul Mac…', textAlign: TextAlign.center, style: TextStyle(color: Colori.tenue)),
                        )
                      else if (progetti.isEmpty)
                        const Padding(
                          padding: EdgeInsets.symmetric(vertical: 16),
                          child: Text('Nessun progetto trovato', textAlign: TextAlign.center, style: TextStyle(color: Colori.tenue)),
                        )
                      else
                        for (final p in progetti.take(30))
                          Padding(
                            key: ValueKey('progetto-${p.cartella}'),
                            padding: const EdgeInsets.only(bottom: 8),
                            child: _Progetto(
                              progetto: p,
                              onTap: p.sessione != null ? () => Navigator.of(context).pop(p.sessione) : puoAprire ? () => _apri(p.cartella) : null,
                            ),
                          ),
                    ]),
                  ),
                  const SizedBox(height: 20),
                  const _Titolo('Oppure una cartella'),
                  Row(children: [
                    Expanded(
                      child: TextField(
                        controller: _cartella,
                        autocorrect: false,
                        onSubmitted: puoAprire ? _apri : null,
                        decoration: const InputDecoration(labelText: 'Cartella sul Mac', hintText: '/Users/…/progetto', isDense: true),
                      ),
                    ),
                    const SizedBox(width: 8),
                    PulsanteNeon(testo: 'Apri', onPressed: puoAprire ? () => _apri(_cartella.text) : null),
                  ]),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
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

class _Progetto extends StatelessWidget {
  const _Progetto({required this.progetto, required this.onTap});

  final ProgettoApp progetto;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final p = progetto;
    final aperto = p.sessione != null;
    return GestureDetector(
      onTap: onTap,
      child: Vetro(
        bordo: aperto ? Colori.verde.withValues(alpha: 0.45) : null,
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
        child: Row(children: [
          Icon(aperto ? Icons.terminal_rounded : Icons.folder_rounded, color: aperto ? Colori.verde : Colori.azzurro),
          const SizedBox(width: 12),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(p.nome, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 16), overflow: TextOverflow.ellipsis),
              Text(
                p.descrizione.isNotEmpty ? p.descrizione : p.cartella,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(color: Colori.tenue, fontSize: 12),
              ),
            ]),
          ),
          if (aperto) const Text('aperta', style: TextStyle(color: Colori.verde, fontSize: 12, fontWeight: FontWeight.w600)),
        ]),
      ),
    );
  }
}
