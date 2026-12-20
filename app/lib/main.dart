import 'package:flutter/material.dart';
import 'package:jarvis_ccode/src/rust/api.dart';
import 'package:jarvis_ccode/src/rust/frb_generated.dart';

Future<void> main() async {
  await RustLib.init();
  runApp(MaterialApp(home: Scaffold(body: Center(child: Text('chiave: ${chiavePubblica(segreto: nuovaIdentita()).substring(0, 8)}')))));
}
