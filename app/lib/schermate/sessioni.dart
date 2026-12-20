import 'package:flutter/material.dart';

import '../collegamento.dart';
import '../nucleo.dart';
import '../sblocco.dart';

/// Le sessioni del Mac (completata nel passo successivo).
class SchermataSessioni extends StatelessWidget {
  const SchermataSessioni({super.key, required this.nucleo, required this.collegamento, required this.sblocco, required this.onDimentica});

  final Nucleo nucleo;
  final Collegamento collegamento;
  final Sblocco sblocco;
  final Future<void> Function() onDimentica;

  @override
  Widget build(BuildContext context) => const Center(child: Text('Sessioni'));
}
