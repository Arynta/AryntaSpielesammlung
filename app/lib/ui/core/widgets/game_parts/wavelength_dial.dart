// Die Skala von Wavelength: Sternenscheibe mit Wellenrand, weißer Fläche, Streifen fürs Ziel und Zeigern.
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../../../data/repositories/game_data.dart';
import '../../themes/theme.dart';

const _night = Color(0xFF0B1036);
const _knobRed = Color(0xFFD01F30);

/// Farbe der Streifen nach Punkten.
const _zoneColors = {4: Color(0xFF4792B1), 3: Color(0xFFFF5000), 2: Color(0xFFFFB10E)};

/// Gezeichnet auf 400 × 384 Einheiten, dann auf die Breite des Geräts gestreckt.
const _canvas = Size(400, 384);
const _center = Offset(200, 200);
const _discRadius = 179.0;
const _faceRadius = 157.0;
const _knobRadius = 36.0;

/// So viel Grad fehlen der weißen Fläche links und rechts zum Halbkreis.
const _edgeDegrees = 8.0;

/// Ab hier unten gehört die Berührung der Seite, damit man an der Skala vorbeiscrollen kann.
const _touchHeight = 240.0;

/// Woran man einen Spieler erkennt, am Zeiger und in der Punkteliste.
typedef PlayerMark = ({String initial, Color color});
typedef DialPointer = ({int position, PlayerMark mark});

/// Platznummern wie „S12“ brauchen kleinere Schrift.
double markFontSize(String initial) => initial.length > 2 ? 11 : 15;

class WavelengthDial extends StatelessWidget {
  const WavelengthDial({
    super.key,
    required this.left,
    required this.right,
    this.clue,
    this.target,
    this.pointers = const [],
    this.onMoved,
    this.semanticLabel,
  });

  final String left;
  final String right;
  final String? clue;
  final int? target;
  final List<DialPointer> pointers;

  /// Gesetzt, solange man den Zeiger ziehen darf.
  final ValueChanged<int>? onMoved;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    // Bei sehr großer Schrift passt der Text nicht mehr in die Scheibe
    final textInside = MediaQuery.textScalerOf(context).scale(10) <= 13;
    final texts = _DialTexts(left: left, right: right, clue: clue, inside: textInside);
    return Column(
      children: [
        Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: _canvas.width),
            child: AspectRatio(
              aspectRatio: _canvas.aspectRatio,
              child: LayoutBuilder(
                builder: (context, box) {
                  final scale = box.maxWidth / _canvas.width;
                  return Stack(
                    children: [
                      Positioned.fill(
                        child: Semantics(
                          label: semanticLabel,
                          image: semanticLabel != null,
                          child: RepaintBoundary(
                            child: CustomPaint(
                              painter: DialPainter(target: target, pointers: pointers),
                            ),
                          ),
                        ),
                      ),
                      if (textInside)
                        Positioned.fromRect(
                          rect: Rect.fromLTRB(44 * scale, 240 * scale, 356 * scale, 352 * scale),
                          child: texts,
                        ),
                      if (onMoved case final onMoved?)
                        Positioned(
                          left: 0,
                          right: 0,
                          top: 0,
                          height: _touchHeight * scale,
                          child: _TouchArea(onTouched: (at) => onMoved(positionAt(at / scale))),
                        ),
                    ],
                  );
                },
              ),
            ),
          ),
        ),
        if (!textInside) Padding(padding: const EdgeInsets.only(top: 12), child: texts),
      ],
    );
  }
}

/// Die Stelle auf der Skala, auf die ein Punkt der Zeichnung zeigt.
@visibleForTesting
int positionAt(Offset point) {
  final fromCenter = point - _center;
  final degrees = math.atan2(math.max(0, -fromCenter.dy), fromCenter.dx) * 180 / math.pi;
  return ((180 - _edgeDegrees - degrees) / (180 - 2 * _edgeDegrees) * WavelengthRules.scaleEnd).round().clamp(
    0,
    WavelengthRules.scaleEnd,
  );
}

double _angleOf(num position) =>
    (180 + _edgeDegrees + (180 - 2 * _edgeDegrees) * position / WavelengthRules.scaleEnd) * math.pi / 180;

/// Punkt der Zeichnung zu einer Stelle auf der Skala, im Abstand [radius] von der Mitte.
@visibleForTesting
Offset pointOf(num position, double radius) => _center + Offset.fromDirection(_angleOf(position), radius);

class _TouchArea extends StatelessWidget {
  const _TouchArea({required this.onTouched});

  final ValueChanged<Offset> onTouched;

  @override
  Widget build(BuildContext context) => MouseRegion(
    cursor: SystemMouseCursors.grab,
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true, // Dafür gibt es den Regler darunter
      dragStartBehavior: DragStartBehavior.down,
      onTapUp: (tap) => onTouched(tap.localPosition),
      // Beide Richtungen festhalten, damit die Seite unter dem Finger nicht wegscrollt
      onVerticalDragUpdate: (drag) => onTouched(drag.localPosition),
      onHorizontalDragUpdate: (drag) => onTouched(drag.localPosition),
    ),
  );
}

/// Dunkler Saum um die Buchstaben, damit kein Stern wie ein Punkt oder Akzent aussieht.
const _starless = [
  Shadow(color: _night, blurRadius: 3),
  Shadow(color: _night, blurRadius: 5),
  Shadow(color: _night, blurRadius: 5),
];

class _DialTexts extends StatelessWidget {
  const _DialTexts({required this.left, required this.right, required this.clue, required this.inside});

  final String left;
  final String right;
  final String? clue;

  /// In der Scheibe ist der Platz fest, dort wird zu langer Text kleiner.
  final bool inside;

  @override
  Widget build(BuildContext context) {
    final color = inside ? Colors.white : context.palette.text;
    final shadows = inside ? _starless : null;
    final endStyle = TextStyle(color: color, fontSize: 16, height: 1.15, fontWeight: FontWeight.w700, shadows: shadows);
    final ends = Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 12,
      children: [
        Expanded(child: _fitted(left, endStyle, TextAlign.left)),
        Expanded(child: _fitted(right, endStyle, TextAlign.right)),
      ],
    );
    final clueText = _fitted(
      clue ?? '',
      display(26, height: 1.05, color: color).copyWith(shadows: shadows),
      TextAlign.center,
    );
    if (!inside) return Column(spacing: 8, children: [ends, if (clue != null) clueText]);
    return Column(
      children: [
        Expanded(flex: 5, child: ends),
        Expanded(flex: 6, child: FractionallySizedBox(widthFactor: 0.72, child: clueText)),
      ],
    );
  }

  Widget _fitted(String text, TextStyle style, TextAlign align) {
    final line = Text(text, style: style, textAlign: align);
    if (!inside) return SizedBox(width: double.infinity, child: line);
    return LayoutBuilder(
      builder: (context, box) => FittedBox(
        fit: BoxFit.scaleDown,
        alignment: align == TextAlign.center ? Alignment.center : Alignment.topCenter,
        child: SizedBox(width: box.maxWidth, child: line),
      ),
    );
  }
}

class DialPainter extends CustomPainter {
  const DialPainter({required this.target, required this.pointers});

  final int? target;
  final List<DialPointer> pointers;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / _canvas.width);
    canvas.drawPath(_wave, Paint()..color = Colors.white);
    canvas.drawCircle(_center, _discRadius, Paint()..color = _night);
    for (final (at, radius) in _stars) {
      canvas.drawCircle(at, radius, Paint()..color = Colors.white);
    }
    canvas.drawPath(_slice(0, WavelengthRules.scaleEnd), Paint()..color = Colors.white);
    if (target case final target?) _paintZones(canvas, target);
    _paintPointers(canvas);
    canvas.drawCircle(_center, _knobRadius, Paint()..color = _knobRed);
  }

  void _paintZones(Canvas canvas, int target) {
    // Von außen nach innen, die besseren Streifen liegen oben
    for (final zone in WavelengthRules.zones.reversed) {
      canvas.drawPath(
        _slice(target - zone.farthest, target + zone.farthest),
        Paint()..color = _zoneColors[zone.points]!,
      );
    }
    var nearest = 0;
    for (final zone in WavelengthRules.zones) {
      final middle = nearest == 0 ? 0.0 : (nearest + zone.farthest) / 2;
      for (final at in {target - middle, target + middle}) {
        if (at < 1 || at > WavelengthRules.scaleEnd - 1) continue;
        _paintText(canvas, '${zone.points}', pointOf(at, _faceRadius - 13), 16, _night);
      }
      nearest = zone.farthest;
    }
  }

  void _paintPointers(Canvas canvas) {
    final sorted = [...pointers]..sort((a, b) => a.position.compareTo(b.position));
    for (final (i, pointer) in sorted.indexed) {
      final (:initial, :color) = pointer.mark;
      canvas.drawLine(
        _center,
        pointOf(pointer.position, 134),
        Paint()
          ..color = color
          ..strokeWidth = pointers.length == 1 ? 8 : 4
          ..strokeCap = StrokeCap.round,
      );
      if (initial.isEmpty) continue;
      // Nachbarn auf verschiedener Höhe, sonst verdecken sie sich
      final at = pointOf(pointer.position, 120 - 32.0 * (i % 3));
      canvas.drawCircle(at, 15, Paint()..color = Colors.white);
      canvas.drawCircle(at, 13.5, Paint()..color = color);
      _paintText(canvas, initial, at, markFontSize(initial), Colors.white);
    }
  }

  void _paintText(Canvas canvas, String text, Offset center, double size, Color color) {
    final painter = TextPainter(
      text: TextSpan(
        text: text,
        style: TextStyle(
          fontFamily: bodyFont,
          fontFamilyFallback: bodyFallback,
          fontSize: size,
          height: 1,
          fontWeight: FontWeight.w700,
          color: color,
        ),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    painter.paint(canvas, center - painter.size.center(Offset.zero));
    painter.dispose();
  }

  @override
  bool shouldRepaint(DialPainter old) => old.target != target || !_samePointers(old.pointers);

  bool _samePointers(List<DialPointer> other) {
    if (other.length != pointers.length) return false;
    for (var i = 0; i < other.length; i++) {
      if (other[i] != pointers[i]) return false;
    }
    return true;
  }
}

/// Tortenstück der weißen Fläche zwischen zwei Stellen, am Rand der Skala abgeschnitten.
Path _slice(num from, num to) {
  final start = _angleOf(from.clamp(0, WavelengthRules.scaleEnd));
  final end = _angleOf(to.clamp(0, WavelengthRules.scaleEnd));
  return Path()
    ..moveTo(_center.dx, _center.dy)
    ..arcTo(Rect.fromCircle(center: _center, radius: _faceRadius), start, end - start, false)
    ..close();
}

/// Die Wellen gehen nur so weit wie die weiße Fläche.
final _wave = () {
  const radius = 191.0, height = 5.0, waves = 17, steps = 400;
  final path = Path()..moveTo(_center.dx, _center.dy);
  for (var i = 0; i <= steps; i++) {
    final along = i / steps;
    final point = pointOf(
      along * WavelengthRules.scaleEnd,
      radius + height * math.cos((along - 0.5) * 2 * math.pi * waves),
    );
    path.lineTo(point.dx, point.dy);
  }
  return path..close();
}();

/// Mit festem Startwert, damit der Himmel bei jedem Bild gleich aussieht.
final _stars = () {
  final random = math.Random(11);
  return [
    for (var i = 0; i < 200; i++)
      (
        _center +
            Offset.fromDirection(random.nextDouble() * 2 * math.pi, math.sqrt(random.nextDouble()) * (_discRadius - 3)),
        random.nextDouble() < 0.12 ? 1.9 : 0.5 + random.nextDouble() * 0.7,
      ),
  ];
}();
