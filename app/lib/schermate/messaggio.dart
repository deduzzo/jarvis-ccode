import 'package:flutter/material.dart';

import '../nucleo.dart';
import '../tema.dart';

/// Come nella chat del coordinatore, le domande stanno a destra e le risposte a sinistra.
class MessaggioConversazione extends StatelessWidget {
  const MessaggioConversazione({super.key, required this.messaggio});

  final MessaggioApp messaggio;

  @override
  Widget build(BuildContext context) {
    final strumento = messaggio.strumento;
    if (strumento != null) {
      return _RigaStrumento(key: ValueKey(messaggio.chiave), strumento: strumento);
    }
    final mia = messaggio.ruolo == 'utente';
    final autore = mia
        ? 'Tu'
        : messaggio.ruolo == 'coordinatore'
        ? 'Coordinatore'
        : 'Agente';
    final accento = mia ? Colori.azzurro : Colori.viola;
    return Padding(
      padding: EdgeInsets.fromLTRB(mia ? 24 : 0, 4, mia ? 0 : 24, 4),
      child: Align(
        alignment: mia ? Alignment.centerRight : Alignment.centerLeft,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          decoration: BoxDecoration(
            color: Color.alphaBlend(mia ? accento.withValues(alpha: 0.12) : Colori.vetro, Colori.fondo),
            borderRadius: BorderRadius.only(
              topLeft: const Radius.circular(16),
              topRight: const Radius.circular(16),
              bottomLeft: Radius.circular(mia ? 16 : 4),
              bottomRight: Radius.circular(mia ? 4 : 16),
            ),
          ),
          child: Semantics(
            container: true,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  autore,
                  style: TextStyle(color: accento, fontWeight: FontWeight.bold),
                ),
                const SizedBox(height: 4),
                if (mia) Text(messaggio.testo, style: _corpo) else ..._markdown(messaggio.testo),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

const _corpo = TextStyle(fontSize: 16, height: 1.4, color: Colori.testo);
const _codice = TextStyle(fontFamily: 'monospace', fontSize: 15, height: 1.4, color: Colori.testo);

final _elenco = RegExp(r'^([ \t]*)[-+*][ \t]+', multiLine: true);
final _inLinea = RegExp(r'`([^`\n]+)`|\*\*([^*\n]+)\*\*|__([^_\n]+)__|\[([^\[\]\n]+)\]\(([^)\n]+)\)');

/// Solo testo stilizzato. Anche i link mostrano la destinazione senza azioni, anteprime o rete.
Text _paragrafo(String testo) {
  final t = testo.replaceAllMapped(_elenco, (m) => '${m[1]}• ');
  final parti = <TextSpan>[];
  var da = 0;
  for (final m in _inLinea.allMatches(t)) {
    if (da < m.start) parti.add(TextSpan(text: t.substring(da, m.start)));
    if (m[1] != null) {
      parti.add(
        TextSpan(
          text: m[1],
          style: _codice.copyWith(backgroundColor: Colori.fondo),
        ),
      );
    } else if (m[4] != null) {
      parti.add(
        TextSpan(
          text: '${m[4]} (${m[5]})',
          style: const TextStyle(color: Colori.azzurro),
        ),
      );
    } else {
      parti.add(
        TextSpan(
          text: m[2] ?? m[3],
          style: const TextStyle(fontWeight: FontWeight.bold),
        ),
      );
    }
    da = m.end;
  }
  if (da < t.length) parti.add(TextSpan(text: t.substring(da)));
  return Text.rich(TextSpan(children: parti), style: _corpo);
}

/// L'ultimo blocco di codice può essere ancora aperto mentre l'agente scrive.
Iterable<Widget> _markdown(String testo) sync* {
  final righe = <String>[];
  String? delimitatore;
  for (final riga in testo.replaceAll('\r\n', '\n').split('\n')) {
    final t = riga.trimLeft();
    if (delimitatore == null && (t.startsWith('```') || t.startsWith('~~~'))) {
      if (righe.isNotEmpty) yield _paragrafo(righe.join('\n'));
      delimitatore = t.substring(0, 3);
    } else if (delimitatore != null && t.trimRight() == delimitatore) {
      yield _blocco(righe);
      delimitatore = null;
    } else {
      righe.add(riga);
      continue;
    }
    righe.clear();
  }
  if (righe.isNotEmpty) yield delimitatore == null ? _paragrafo(righe.join('\n')) : _blocco(righe);
}

Widget _blocco(List<String> righe) => Container(
  margin: const EdgeInsets.symmetric(vertical: 6),
  padding: const EdgeInsets.all(10),
  decoration: BoxDecoration(color: Colori.fondo, borderRadius: BorderRadius.circular(8)),
  child: SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    primary: false,
    child: Text(righe.join('\n'), softWrap: false, style: _codice),
  ),
);

class _RigaStrumento extends StatefulWidget {
  const _RigaStrumento({super.key, required this.strumento});

  final StrumentoChatApp strumento;

  @override
  State<_RigaStrumento> createState() => _RigaStrumentoState();
}

class _RigaStrumentoState extends State<_RigaStrumento> {
  bool _aperta = false;

  @override
  Widget build(BuildContext context) {
    final s = widget.strumento;
    final nomeFile = s.argomenti.split(RegExp(r'[/\\]')).last;
    final (nome, breve) = switch (s.nome) {
      'Edit' || 'MultiEdit' => ('Modifica', nomeFile),
      'Read' => ('Lettura', nomeFile),
      'Write' => ('Scrittura', nomeFile),
      'exec_command' => ('Comando', s.argomenti),
      _ => (s.nome, s.argomenti),
    };
    final sintesi = breve.isEmpty ? nome : '$nome: $breve';
    final (stato, icona, colore) = switch (s.riuscito) {
      true => ('riuscito', Icons.check_rounded, Colori.verde),
      false => ('errore', Icons.error_outline_rounded, Colori.rosso),
      null => ('in corso', Icons.schedule_rounded, Colori.ambra),
    };
    return Material(
      color: Colori.fondo,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            container: true,
            button: true,
            expanded: _aperta,
            child: InkWell(
              onTap: () => setState(() => _aperta = !_aperta),
              child: Container(
                constraints: const BoxConstraints(minHeight: 48),
                padding: const EdgeInsets.symmetric(vertical: 6, horizontal: 8),
                child: Row(
                  children: [
                    Icon(_aperta ? Icons.expand_more_rounded : Icons.chevron_right_rounded, color: Colori.azzurro),
                    const SizedBox(width: 4),
                    Expanded(
                      child: Text(
                        sintesi,
                        semanticsLabel: 'Strumento $sintesi, $stato',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: _corpo,
                      ),
                    ),
                    const SizedBox(width: 8),
                    Icon(icona, color: colore, size: 20),
                  ],
                ),
              ),
            ),
          ),
          if (_aperta)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (s.argomenti.isNotEmpty) Text(s.argomenti, style: _codice),
                  const SizedBox(height: 8),
                  Text(
                    'Esito: $stato',
                    style: TextStyle(color: colore, fontWeight: FontWeight.bold),
                  ),
                  if (s.estratto.isNotEmpty) Text(s.estratto, style: _codice),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
