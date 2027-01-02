// Einladungslink als QR-Code, zum Abscannen am Tisch.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:qr/qr.dart';

import '../../../l10n/l10n.dart';
import '../../core/themes/theme.dart';
import '../../core/widgets/widgets.dart';

Future<void> showInviteQr(BuildContext context, {required String code, required String url}) => showDialog<void>(
  context: context,
  barrierColor: const Color(0xA6140A0B),
  builder: (_) => InviteQrDialog(code: code, url: url),
);

class InviteQrDialog extends StatelessWidget {
  const InviteQrDialog({super.key, required this.code, required this.url});

  final String code;
  final String url;

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final image = QrImage(QrCode(payload: QrPayload.fromString(url)));
    return Dialog(
      backgroundColor: p.surface,
      insetPadding: const EdgeInsets.all(16),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: p.line, width: 2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 384),
        child: SmoothScroll(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: Gap(
              spacing: 16,
              children: [
                Text(
                  code,
                  textAlign: TextAlign.center,
                  style: display(48, height: 1, color: p.accent, letterSpacing: 6),
                ),
                Semantics(
                  label: texts.qrCodeLabel(code),
                  image: true,
                  child: AspectRatio(
                    aspectRatio: 1,
                    child: TweenAnimationBuilder(
                      tween: Tween(begin: 0.0, end: 1.0),
                      duration: context.motion(900),
                      builder: (_, progress, _) => CustomPaint(painter: QrPainter(image, progress)),
                    ),
                  ),
                ),
                Text(
                  texts.qrCodeHint,
                  textAlign: TextAlign.center,
                  style: TextStyle(color: p.muted),
                ),
                AppButton(texts.close, autofocus: true, onPressed: () => Navigator.of(context).pop()),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Immer schwarz auf weiß: Umgekehrte Farben erkennen manche Kameras nicht.
///
/// Mit [progress] von 0 bis 1 läuft ein Ring aus der Mitte nach außen, hinter ihm wachsen die Kästchen.
class QrPainter extends CustomPainter {
  QrPainter(this.image, this.progress);

  /// Der weiße Rand in Kästchen. Die QR-Norm verlangt 4, das wirkt hier aber zu breit.
  static const quietZone = 2;

  /// Kantenlänge der drei Suchmuster in den Ecken, in Kästchen.
  static const _finderSize = 7;

  // Maße in Kästchen. Stärker gerundet fiele die Mitte der Eckkästchen weg, und Kameras lesen genau dort.
  static const _dotSize = 0.9;
  static const _dotRadius = 0.3;
  static const _finderRadius = 1.6;
  static const _finderHoleRadius = 1.0;
  static const _finderCoreRadius = 0.5;

  /// Anteil der Zeit, bis der Ring außen ist. Im Rest wachsen die letzten Kästchen fertig.
  static const _ringShare = 0.65;

  final QrImage image;
  final double progress;

  @override
  void paint(Canvas canvas, Size size) {
    final card = RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(16));
    canvas.drawRRect(card, Paint()..color = const Color(0xFFFFFFFF));
    canvas.drawPath(_darkShapes(size), Paint()..color = const Color(0xFF000000));
    if (progress < _ringShare) _paintRing(canvas, size, card);
  }

  Path _darkShapes(Size size) {
    final module = size.width / (image.moduleCount + 2 * quietZone);
    // evenOdd stanzt das Loch in die Suchmuster
    final dark = Path()..fillType = PathFillType.evenOdd;

    void addSquare(Offset center, num width, double radius) {
      final scale = module * _growthAt(center * module, size);
      if (scale == 0) return;
      final square = Rect.fromCenter(center: center * module, width: width * scale, height: width * scale);
      dark.addRRect(RRect.fromRectAndRadius(square, Radius.circular(radius * scale)));
    }

    for (final center in _finderCenters) {
      addSquare(center, _finderSize, _finderRadius);
      addSquare(center, _finderSize - 2, _finderHoleRadius);
      addSquare(center, _finderSize - 4, _finderCoreRadius);
    }
    for (var row = 0; row < image.moduleCount; row++) {
      for (var column = 0; column < image.moduleCount; column++) {
        if (image.isDark(row, column) && !_inFinder(row, column)) {
          addSquare(_center(row, column), _dotSize, _dotRadius);
        }
      }
    }
    return dark;
  }

  List<Offset> get _finderCenters {
    const near = _finderSize ~/ 2;
    final far = image.moduleCount - 1 - near;
    return [_center(near, near), _center(near, far), _center(far, near)];
  }

  bool _inFinder(int row, int column) {
    final farEdge = image.moduleCount - _finderSize;
    final top = row < _finderSize;
    final left = column < _finderSize;
    return top && left || top && column >= farEdge || left && row >= farEdge;
  }

  Offset _center(int row, int column) => Offset(column + quietZone + 0.5, row + quietZone + 0.5);

  double _growthAt(Offset point, Size size) {
    final ringArrival = (point - size.center(Offset.zero)).distance / _reach(size) * _ringShare;
    return Curves.easeOut.transform(((progress - ringArrival) / (1 - _ringShare)).clamp(0.0, 1.0));
  }

  /// Von der Mitte bis in die Ecke.
  double _reach(Size size) => size.width / math.sqrt2;

  void _paintRing(Canvas canvas, Size size, RRect card) {
    final travelled = progress / _ringShare;
    canvas
      ..save()
      ..clipRRect(card)
      ..drawCircle(
        size.center(Offset.zero),
        _reach(size) * travelled,
        Paint()
          ..color = Color.fromRGBO(0, 0, 0, 0.35 * (1 - travelled))
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5,
      )
      ..restore();
  }

  @override
  bool shouldRepaint(QrPainter old) => old.image != image || old.progress != progress;
}
