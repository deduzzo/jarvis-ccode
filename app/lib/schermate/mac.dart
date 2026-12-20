import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../tema.dart';

void avvisaScollegato(BuildContext context, Collegamento c) {
  const messaggio = 'Non collegato alla sessione. Riprova fra poco.';
  final testo = c.nomeMac == null ? messaggio : '${c.nomeMac} · $messaggio';
  ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(testo)));
}

/// Lo stesso colore in filtri, stato e schede, anche selezionando un solo Mac.
Color coloreMac(Collegamento c) {
  const colori = [Colori.azzurro, Colori.viola, Colori.verde, Colori.ambra, Color(0xFFFF98C3)];
  return colori[c.indice % colori.length];
}

class EtichettaMac extends StatelessWidget {
  const EtichettaMac(this.collegamento, {super.key});

  final Collegamento collegamento;

  @override
  Widget build(BuildContext context) {
    final nome = collegamento.nomeMac;
    if (nome == null) return const SizedBox.shrink();
    return Text(
      nome,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: TextStyle(color: coloreMac(collegamento), fontSize: 12, fontWeight: FontWeight.w700),
    );
  }
}

/// Il Mac resta riconoscibile anche dopo l'apertura di una scheda.
class TitoloMac extends StatelessWidget {
  const TitoloMac(this.collegamento, this.titolo, {super.key});

  final Collegamento collegamento;
  final String titolo;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    mainAxisSize: MainAxisSize.min,
    children: [
      if (collegamento.nomeMac != null) EtichettaMac(collegamento),
      Text(
        titolo,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
    ],
  );
}
