// Einladungslink als QR-Code, zum Abscannen am Tisch.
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
    return Dialog(
      backgroundColor: p.surface,
      insetPadding: const EdgeInsets.all(16),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: p.line, width: 2),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 384),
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
                child: AspectRatio(aspectRatio: 1, child: CustomPaint(painter: QrPainter(url))),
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
    );
  }
}

/// Immer schwarz auf weiß: Umgekehrte Farben erkennen manche Kameras nicht.
class QrPainter extends CustomPainter {
  QrPainter(this.url) : _image = QrImage(QrCode(payload: QrPayload.fromString(url)));

  /// Der weiße Rand, den die QR-Norm verlangt, in Kästchen.
  static const _quietZone = 4;

  final String url;
  final QrImage _image;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(8)),
      Paint()..color = const Color(0xFFFFFFFF),
    );
    final module = size.width / (_image.moduleCount + 2 * _quietZone);
    final dark = Path();
    for (var row = 0; row < _image.moduleCount; row++) {
      for (var column = 0; column < _image.moduleCount; column++) {
        if (!_image.isDark(row, column)) continue;
        dark.addRect(Rect.fromLTWH((column + _quietZone) * module, (row + _quietZone) * module, module, module));
      }
    }
    // Ohne Kantenglättung bleiben zwischen den Kästchen keine hellen Linien stehen
    canvas.drawPath(
      dark,
      Paint()
        ..color = const Color(0xFF000000)
        ..isAntiAlias = false,
    );
  }

  @override
  bool shouldRepaint(QrPainter old) => old.url != url;
}
