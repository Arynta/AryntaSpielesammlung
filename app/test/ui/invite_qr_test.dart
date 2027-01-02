// Der QR-Code breitet sich aus der Mitte aus. Am Ende muss trotz der Rundungen jedes Kästchen stimmen, sonst lässt er
// sich nicht scannen.
import 'package:arynta/l10n/l10n.dart';
import 'package:arynta/ui/core/themes/theme.dart';
import 'package:arynta/ui/lobby/widgets/invite_qr_dialog.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Future<void> pumpDialog(WidgetTester tester, {bool reduceMotion = false}) => tester.pumpWidget(
  MaterialApp(
    theme: duskTheme,
    localizationsDelegates: const [AppLocalizations.delegate, ...GlobalMaterialLocalizations.delegates],
    supportedLocales: AppLocalizations.supportedLocales,
    home: MediaQuery(
      data: MediaQueryData(disableAnimations: reduceMotion),
      child: const InviteQrDialog(code: 'K7QX', url: 'https://arynta.example/?raum=K7QX'),
    ),
  ),
);

void main() {
  final qr = find.byWidgetPredicate((widget) => widget is CustomPaint && widget.painter is QrPainter);

  /// Die Mitten aller dunklen oder aller hellen Kästchen. Genau dort liest eine Kamera den Code.
  List<Offset> centers(WidgetTester tester, {required bool dark}) {
    final image = (tester.widget<CustomPaint>(qr).painter! as QrPainter).image;
    final module = tester.getSize(qr).width / (image.moduleCount + 2 * QrPainter.quietZone);
    return [
      for (var row = 0; row < image.moduleCount; row++)
        for (var column = 0; column < image.moduleCount; column++)
          if (image.isDark(row, column) == dark)
            Offset(column + QrPainter.quietZone + 0.5, row + QrPainter.quietZone + 0.5) * module,
    ];
  }

  void expectComplete(WidgetTester tester) {
    expect(qr, paints..path(includes: centers(tester, dark: true), excludes: centers(tester, dark: false)));
    expect(qr, isNot(paints..circle()));
  }

  testWidgets('breitet sich hinter dem Ring aus und steht am Ende vollständig da', (tester) async {
    await pumpDialog(tester);
    await tester.pump(const Duration(milliseconds: 300));
    final corner = centers(tester, dark: true).first;
    expect(
      qr,
      paints
        ..path(excludes: [corner])
        ..circle(),
    );

    await tester.pumpAndSettle();
    expectComplete(tester);
  });

  testWidgets('steht ohne Animationen sofort da', (tester) async {
    await pumpDialog(tester, reduceMotion: true);
    await tester.pump();
    expect(tester.hasRunningAnimations, isFalse);
    expectComplete(tester);
  });
}
