// Kästchen mit animiertem Häkchen, ohne Text und ohne Tippen. Die ganze Zeile zum Antippen ist AppCheck.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../themes/theme.dart';

/// Ändert sich [value], wächst die Farbe aus der Mitte und der Haken zeichnet sich, beim Abwählen rückwärts.
/// Ohne Animationen (Systemeinstellung) wechselt es sofort.
class CheckMark extends StatefulWidget {
  const CheckMark({super.key, required this.value, this.size = 21});

  /// Eckenradius im Verhältnis zur Größe.
  static const cornerRatio = 4 / 21;

  final bool value;
  final double size;

  @override
  State<CheckMark> createState() => _CheckMarkState();
}

class _CheckMarkState extends State<CheckMark> with SingleTickerProviderStateMixin {
  late final AnimationController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(vsync: this, value: widget.value ? 1 : 0);
  }

  @override
  void didUpdateWidget(CheckMark oldWidget) {
    super.didUpdateWidget(oldWidget);

    if (widget.value == oldWidget.value) return;

    _controller.duration = context.motion(400);
    widget.value ? _controller.forward() : _controller.reverse();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      CustomPaint(size: Size.square(widget.size), painter: _CheckMarkPainter(_controller, context.palette));
}

class _CheckMarkPainter extends CustomPainter {
  _CheckMarkPainter(this.progress, this.palette) : super(repaint: progress);

  static const _fill = Interval(0, 0.45, curve: Curves.easeIn);
  // Schießt kurz über das Ziel hinaus, dadurch federt der lange Strich nach
  static const _tick = Interval(0.45, 1, curve: Curves.easeOutBack);

  // Haken als Anteil der Kästchengröße
  static const _tickStart = Offset(0.27, 0.54);
  static const _tickCorner = Offset(0.44, 0.71);
  static const _tickEnd = Offset(0.75, 0.31);
  static const _tickWidth = 0.12;
  static const _borderWidth = 2 / 21;

  final Animation<double> progress;
  final Palette palette;

  @override
  void paint(Canvas canvas, Size size) {
    final fill = _fill.transform(progress.value);
    final tick = _tick.transform(progress.value);

    if (fill < 1) _paintEmptyBox(canvas, size);
    if (fill > 0) canvas.drawRRect(_box(size, size.width * fill), Paint()..color = palette.accent);
    if (tick > 0) _paintTick(canvas, size, tick);
  }

  void _paintEmptyBox(Canvas canvas, Size size) {
    final borderWidth = size.width * _borderWidth;
    final outer = _box(size, size.width);
    canvas.drawRRect(outer, Paint()..color = palette.surface);
    canvas.drawDRRect(outer, outer.deflate(borderWidth), Paint()..color = palette.muted);
  }

  /// Mittig im Kästchen. Ganz klein ist es ein Punkt, weil der Eckenradius gleich bleibt.
  RRect _box(Size size, double width) => RRect.fromRectAndRadius(
    Rect.fromCenter(center: size.center(Offset.zero), width: width, height: width),
    Radius.circular(math.min(size.width * CheckMark.cornerRatio, width / 2)),
  );

  void _paintTick(Canvas canvas, Size size, double drawn) {
    final shortArm = _tickCorner - _tickStart;
    final longArm = _tickEnd - _tickCorner;
    final length = drawn * (shortArm.distance + longArm.distance);
    final shortPart = math.min(length / shortArm.distance, 1.0);
    final longPart = math.max((length - shortArm.distance) / longArm.distance, 0.0);

    final bend = (_tickStart + shortArm * shortPart) * size.width;
    final path = Path()
      ..moveTo(_tickStart.dx * size.width, _tickStart.dy * size.width)
      ..lineTo(bend.dx, bend.dy);
    if (longPart > 0) {
      final tip = (_tickCorner + longArm * longPart) * size.width;
      path.lineTo(tip.dx, tip.dy);
    }
    canvas.drawPath(
      path,
      Paint()
        ..color = palette.onAccent
        ..style = PaintingStyle.stroke
        ..strokeWidth = size.width * _tickWidth
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
  }

  @override
  bool shouldRepaint(_CheckMarkPainter oldDelegate) =>
      oldDelegate.palette != palette || oldDelegate.progress != progress;
}
