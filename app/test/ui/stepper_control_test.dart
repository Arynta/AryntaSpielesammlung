// Der Stepper: wandernde Zahl, Knöpfe an den Grenzen und die Systemeinstellung „weniger Bewegung“.
import 'dart:math' as math;

import 'package:arynta/ui/core/themes/theme.dart';
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  final steps = <int>[];
  setUp(steps.clear);

  Future<void> pumpStepper(WidgetTester tester, int value, {int max = 10, bool reduceMotion = false}) =>
      tester.pumpWidget(
        MaterialApp(
          theme: ThemeData(extensions: const [Palette.dusk]),
          builder: (context, child) => MediaQuery(
            data: MediaQuery.of(context).copyWith(disableAnimations: reduceMotion),
            child: child!,
          ),
          home: Center(
            child: StepperControl(
              value: value,
              min: 1,
              max: max,
              onStep: steps.add,
              lessLabel: 'weniger',
              moreLabel: 'mehr',
            ),
          ),
        ),
      );

  final less = find.widgetWithText(AppButton, '−');
  final more = find.widgetWithText(AppButton, '+');
  double numberX(WidgetTester tester) => tester.getCenter(find.byType(RollingNumber)).dx;

  testWidgets('die Zahl wandert mit dem Wert und rollt beim Wechsel', (tester) async {
    await pumpStepper(tester, 5);
    expect(tester.hasRunningAnimations, isFalse);
    final before = numberX(tester);

    await pumpStepper(tester, 6);
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('5'), findsOneWidget);
    expect(find.text('6'), findsOneWidget);
    // Steigt der Wert, kommt die neue Zahl von oben
    expect(tester.getCenter(find.text('6')).dy, lessThan(tester.getCenter(find.text('5')).dy));

    await tester.pumpAndSettle();
    expect(find.text('5'), findsNothing);
    expect(numberX(tester), greaterThan(before));
  });

  testWidgets('an der Grenze verschwindet der Knopf, davor bleibt er gut zu treffen', (tester) async {
    await pumpStepper(tester, 9);
    expect(tester.getSize(more).width, greaterThanOrEqualTo(44));
    await tester.tap(more);
    await tester.tap(less);
    expect(steps, [1, -1]);

    await pumpStepper(tester, 10);
    await tester.pumpAndSettle();
    expect(tester.getSize(more).width, 0);

    await pumpStepper(tester, 1);
    await tester.pumpAndSettle();
    expect(tester.getSize(less).width, 0);
    expect(tester.takeException(), isNull);
  });

  testWidgets('ein Tipp auf die Zahl setzt sie nur an der Grenze zurück', (tester) async {
    Future<void> pumpTabuSeconds(int seconds) => tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(extensions: const [Palette.dusk]),
        home: Center(
          child: AppStepper(
            label: 'Sekunden',
            value: seconds,
            min: 30,
            max: 180,
            defaultValue: 60,
            stepSize: 15,
            onStep: steps.add,
          ),
        ),
      ),
    );
    final number = find.byType(RollingNumber);

    await pumpTabuSeconds(165);
    await tester.tap(number);
    expect(steps, isEmpty);

    await pumpTabuSeconds(180);
    await tester.pump(const Duration(milliseconds: 200));
    await tester.tap(number, warnIfMissed: false);
    expect(steps, isEmpty, reason: 'Die Zahl ist noch unterwegs');

    await tester.pumpAndSettle();
    await tester.tap(number, warnIfMissed: false);
    expect(steps, [-8]);

    await pumpTabuSeconds(30);
    await tester.pumpAndSettle();
    await tester.tap(number, warnIfMissed: false);
    expect(steps, [-8, 2]);
  });

  testWidgets('steht an der Grenze schon der Standard, bewirkt ein Tipp nichts', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(extensions: const [Palette.dusk]),
        home: Center(
          child: AppStepper(label: 'Teams', value: 2, min: 2, max: 4, defaultValue: 2, onStep: steps.add),
        ),
      ),
    );
    await tester.tap(find.byType(RollingNumber));
    expect(steps, isEmpty);
  });

  testWidgets('die Zahl federt beim Schritt nach und wird am Rand gestaucht', (tester) async {
    final number = find.byType(RollingNumber);
    final box = find.ancestor(of: number, matching: find.byType(DecoratedBox)).first;

    /// Kleinste Breite und weiteste Mitte auf dem Weg zur Ruhelage.
    Future<({double narrowest, double farthest})> watch() async {
      var narrowest = double.infinity;
      var farthest = 0.0;
      for (var frame = 0; frame < 40; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
        narrowest = math.min(narrowest, tester.getSize(box).width);
        farthest = math.max(farthest, tester.getCenter(box).dx);
        expect(tester.getRect(box).right, lessThanOrEqualTo(tester.getRect(find.byType(StepperControl)).right));
      }
      await tester.pumpAndSettle();
      return (narrowest: narrowest, farthest: farthest);
    }

    await pumpStepper(tester, 5);
    await pumpStepper(tester, 6);
    final step = await watch();
    expect(step.farthest, greaterThan(tester.getCenter(box).dx + 3));
    expect(step.narrowest, moreOrLessEquals(40));

    await pumpStepper(tester, 10);
    final impact = await watch();
    expect(impact.narrowest, inInclusiveRange(20, 36));
    expect(tester.getSize(box).width, moreOrLessEquals(40));
  });

  testWidgets('ohne Spielraum bleiben beide Knöpfe gesperrt stehen', (tester) async {
    await pumpStepper(tester, 1, max: 1);
    await tester.tap(less);
    await tester.tap(more);
    expect(steps, isEmpty);
  });

  testWidgets('wechselt ohne Animationen sofort', (tester) async {
    await pumpStepper(tester, 5, reduceMotion: true);
    await pumpStepper(tester, 10, reduceMotion: true);
    await tester.pump();
    expect(tester.hasRunningAnimations, isFalse);
    expect(find.text('5'), findsNothing);
    expect(tester.getSize(more).width, 0);
  });
}
