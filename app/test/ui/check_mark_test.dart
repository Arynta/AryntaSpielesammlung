// Das animierte Kästchen: Ruhezustände, Ablauf und die Systemeinstellung „weniger Bewegung“.
import 'package:arynta/ui/core/themes/theme.dart';
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Future<void> pumpMark(WidgetTester tester, bool value, {bool reduceMotion = false}) => tester.pumpWidget(
  MediaQuery(
    data: MediaQueryData(disableAnimations: reduceMotion),
    child: Theme(
      data: ThemeData(extensions: const [Palette.dusk]),
      child: Center(child: CheckMark(value: value)),
    ),
  ),
);

void main() {
  final mark = find.byType(CheckMark);
  final filled = paints..rrect(color: Palette.dusk.accent);
  final ticked = paints..path(color: Palette.dusk.onAccent);

  testWidgets('steht beim ersten Anzeigen sofort richtig', (tester) async {
    await pumpMark(tester, true);
    expect(tester.hasRunningAnimations, isFalse);
    expect(mark, ticked);
  });

  testWidgets('füllt sich erst, dann kommt der Haken, beim Abwählen rückwärts', (tester) async {
    await pumpMark(tester, false);
    expect(mark, isNot(filled));

    await pumpMark(tester, true);
    await tester.pump(const Duration(milliseconds: 100));
    expect(
      mark,
      paints
        ..rrect(color: Palette.dusk.surface)
        ..drrect()
        ..rrect(color: Palette.dusk.accent),
    );
    expect(mark, isNot(ticked));
    await tester.pumpAndSettle();
    expect(mark, ticked);

    await pumpMark(tester, false);
    await tester.pump(const Duration(milliseconds: 300));
    expect(mark, isNot(ticked));
    await tester.pumpAndSettle();
    expect(
      mark,
      paints
        ..rrect(color: Palette.dusk.surface)
        ..drrect(),
    );
    expect(mark, isNot(ticked));
  });

  testWidgets('wechselt ohne Animationen sofort', (tester) async {
    await pumpMark(tester, false, reduceMotion: true);
    await pumpMark(tester, true, reduceMotion: true);
    await tester.pump();
    expect(tester.hasRunningAnimations, isFalse);
    expect(mark, ticked);
  });
}
