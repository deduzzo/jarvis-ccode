import 'dart:ui';

import 'package:flutter/material.dart';

/// I colori dell'app: fondo scuro, vetro, neon azzurro → viola.
abstract final class Colori {
  static const fondo = Color(0xFF0A0D14);
  static const testo = Color(0xFFD8DEE9);
  static const tenue = Color(0xFF8A93A6);
  static const azzurro = Color(0xFF00E5FF);
  static const viola = Color(0xFFB388FF);
  static const verde = Color(0xFF5CF2A8);
  static const ambra = Color(0xFFFFC857);
  static const rosso = Color(0xFFFF5C7A);
  static const vetro = Color(0x0FFFFFFF); // bianco 6%
  static const bordo = Color(0x1AFFFFFF); // bianco 10%
  static const neon = LinearGradient(colors: [azzurro, viola]);
}

const durata = Duration(milliseconds: 300);
const sfocatura = 18.0;

/// Pagine che entrano con dissolvenza e un breve scorrimento.
class TransizioneMorbida extends PageTransitionsBuilder {
  const TransizioneMorbida();

  @override
  Widget buildTransitions<T>(PageRoute<T> route, BuildContext context, Animation<double> animation,
      Animation<double> secondaryAnimation, Widget child) {
    final curva = CurvedAnimation(parent: animation, curve: Curves.easeOutCubic);
    return FadeTransition(
      opacity: curva,
      child: SlideTransition(
        position: Tween(begin: const Offset(0, 0.04), end: Offset.zero).animate(curva),
        child: child,
      ),
    );
  }
}

/// Dissolvenza e scorrimento per `AnimatedSwitcher`.
Widget passaggio(Widget child, Animation<double> a) => FadeTransition(
      opacity: a,
      child: SlideTransition(
        position: Tween(begin: const Offset(0, 0.03), end: Offset.zero).animate(a),
        child: child,
      ),
    );

ThemeData tema() {
  const morbida = TransizioneMorbida();
  final base = ThemeData(brightness: Brightness.dark, useMaterial3: true);
  return base.copyWith(
    scaffoldBackgroundColor: Colori.fondo,
    colorScheme: const ColorScheme.dark(
      primary: Colori.azzurro,
      secondary: Colori.viola,
      surface: Colori.fondo,
      error: Colori.rosso,
      onSurface: Colori.testo,
    ),
    textTheme: base.textTheme.apply(bodyColor: Colori.testo, displayColor: Colori.testo),
    appBarTheme: const AppBarTheme(backgroundColor: Colors.transparent, elevation: 0, centerTitle: false),
    pageTransitionsTheme: const PageTransitionsTheme(builders: {
      TargetPlatform.iOS: morbida,
      TargetPlatform.android: morbida,
      TargetPlatform.macOS: morbida,
    }),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: Colori.vetro,
      labelStyle: const TextStyle(color: Colori.tenue),
      border: OutlineInputBorder(borderRadius: BorderRadius.circular(14), borderSide: const BorderSide(color: Colori.bordo)),
      enabledBorder: OutlineInputBorder(borderRadius: BorderRadius.circular(14), borderSide: const BorderSide(color: Colori.bordo)),
      focusedBorder: OutlineInputBorder(borderRadius: BorderRadius.circular(14), borderSide: const BorderSide(color: Colori.azzurro)),
    ),
    snackBarTheme: const SnackBarThemeData(
      behavior: SnackBarBehavior.floating,
      backgroundColor: Color(0xFF1A2030),
      contentTextStyle: TextStyle(color: Colori.testo),
    ),
  );
}

/// Un pannello di vetro: sfocatura dietro, bianco al 6%, bordo al 10%.
class Vetro extends StatelessWidget {
  const Vetro({super.key, required this.child, this.padding = const EdgeInsets.all(16), this.raggio = 20, this.bordo});

  final Widget child;
  final EdgeInsetsGeometry padding;
  final double raggio;
  final Color? bordo;

  @override
  Widget build(BuildContext context) {
    return ClipRRect(
      borderRadius: BorderRadius.circular(raggio),
      child: BackdropFilter(
        filter: ImageFilter.blur(sigmaX: sfocatura, sigmaY: sfocatura),
        child: AnimatedContainer(
          duration: durata,
          padding: padding,
          decoration: BoxDecoration(
            color: Colori.vetro,
            borderRadius: BorderRadius.circular(raggio),
            border: Border.all(color: bordo ?? Colori.bordo),
          ),
          child: child,
        ),
      ),
    );
  }
}

/// Un testo colorato con il gradiente neon.
class TestoNeon extends StatelessWidget {
  const TestoNeon(this.testo, {super.key, this.stile});

  final String testo;
  final TextStyle? stile;

  @override
  Widget build(BuildContext context) => ShaderMask(
        blendMode: BlendMode.srcIn,
        shaderCallback: (r) => Colori.neon.createShader(r),
        child: Text(testo, style: stile),
      );
}

/// Il pulsante principale: gradiente neon con un alone.
class PulsanteNeon extends StatelessWidget {
  const PulsanteNeon({super.key, required this.testo, required this.onPressed, this.icona});

  final String testo;
  final VoidCallback? onPressed;
  final IconData? icona;

  @override
  Widget build(BuildContext context) {
    final attivo = onPressed != null;
    return Semantics(
      button: true,
      enabled: attivo,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
        child: AnimatedOpacity(
          duration: durata,
          opacity: attivo ? 1 : 0.4,
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: Colori.neon,
              borderRadius: BorderRadius.circular(14),
              boxShadow: attivo ? [BoxShadow(color: Colori.azzurro.withValues(alpha: 0.35), blurRadius: 18)] : null,
            ),
            child: Material(
              color: Colors.transparent,
              child: InkWell(
                borderRadius: BorderRadius.circular(14),
                onTap: onPressed,
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
                  child: Row(mainAxisSize: MainAxisSize.min, mainAxisAlignment: MainAxisAlignment.center, children: [
                    if (icona != null) ...[Icon(icona, color: Colori.fondo, size: 20), const SizedBox(width: 8)],
                    Flexible(child: Text(testo, textAlign: TextAlign.center, style: const TextStyle(color: Colori.fondo, fontWeight: FontWeight.w700, fontSize: 16))),
                  ]),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Un pulsante secondario, di vetro.
class PulsanteVetro extends StatelessWidget {
  const PulsanteVetro({super.key, required this.testo, required this.onPressed, this.colore = Colori.testo});

  final String testo;
  final VoidCallback? onPressed;
  final Color colore;

  @override
  Widget build(BuildContext context) => OutlinedButton(
        onPressed: onPressed,
        style: OutlinedButton.styleFrom(
          minimumSize: const Size(48, 48),
          foregroundColor: colore,
          side: BorderSide(color: colore.withValues(alpha: 0.4)),
          backgroundColor: Colori.vetro,
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        ),
        child: Text(testo),
      );
}

/// Il fondo dell'app: scuro con due aloni neon sfumati.
class Sfondo extends StatelessWidget {
  const Sfondo({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
        decoration: const BoxDecoration(
          color: Colori.fondo,
          gradient: RadialGradient(
            center: Alignment(-0.9, -1.0),
            radius: 1.3,
            colors: [Color(0x2200E5FF), Color(0x00000000)],
          ),
        ),
        child: DecoratedBox(
          decoration: const BoxDecoration(
            gradient: RadialGradient(
              center: Alignment(1.0, 1.0),
              radius: 1.2,
              colors: [Color(0x22B388FF), Color(0x00000000)],
            ),
          ),
          child: child,
        ),
      );
}
