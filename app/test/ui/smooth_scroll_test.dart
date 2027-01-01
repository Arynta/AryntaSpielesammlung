// Weiches Scrollen: Mausrad gleitet, Finger und die Systemeinstellung „weniger Bewegung“ bleiben wie gewohnt.
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const contentHeight = 2000.0;

Future<void> pumpPage(WidgetTester tester, {bool reduceMotion = false, VoidCallback? onTap}) => tester.pumpWidget(
  MaterialApp(
    home: MediaQuery(
      data: MediaQueryData(disableAnimations: reduceMotion),
      child: SmoothScroll(
        child: SingleChildScrollView(
          child: GestureDetector(
            onTap: onTap,
            child: const ColoredBox(
              color: Color(0xFF000000),
              child: SizedBox(height: contentHeight, width: double.infinity),
            ),
          ),
        ),
      ),
    ),
  ),
);

void main() {
  final page = find.byType(SingleChildScrollView);

  ScrollPosition position(WidgetTester tester) => tester.state<ScrollableState>(find.byType(Scrollable).first).position;

  Future<void> turnWheel(WidgetTester tester, double delta) async {
    final mouse = TestPointer(1, PointerDeviceKind.mouse)..hover(tester.getCenter(page));
    await tester.sendEventToBinding(mouse.scroll(Offset(0, delta)));
    await tester.pump();
  }

  testWidgets('Mausrad gleitet zum Ziel, erst schnell, dann langsamer', (tester) async {
    await pumpPage(tester);
    await turnWheel(tester, 100);
    expect(position(tester).pixels, 0);

    await tester.pump(const Duration(milliseconds: 100));
    final early = position(tester).pixels;
    await tester.pump(const Duration(milliseconds: 100));
    final later = position(tester).pixels - early;
    expect(early, inExclusiveRange(0, 100));
    expect(later, inExclusiveRange(0, early));

    await tester.pumpAndSettle();
    expect(position(tester).pixels, 100);
  });

  testWidgets('Schnelles Drehen zählt zusammen und endet am Rand', (tester) async {
    await pumpPage(tester);
    await turnWheel(tester, 100);
    await tester.pump(const Duration(milliseconds: 50));
    await turnWheel(tester, 100);
    await tester.pumpAndSettle();
    expect(position(tester).pixels, 200);

    await turnWheel(tester, 2 * contentHeight);
    await tester.pumpAndSettle();
    expect(position(tester).pixels, position(tester).maxScrollExtent);
  });

  testWidgets('Während des Gleitens lässt sich tippen', (tester) async {
    var taps = 0;
    await pumpPage(tester, onTap: () => taps++);
    await turnWheel(tester, 300);
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tap(page, kind: PointerDeviceKind.mouse);
    expect(taps, 1);
    await tester.pumpAndSettle();
  });

  testWidgets('Der Finger übernimmt sofort', (tester) async {
    await pumpPage(tester);
    await turnWheel(tester, 300);
    await tester.pump(const Duration(milliseconds: 50));
    final before = position(tester).pixels;
    await tester.timedDrag(page, const Offset(0, -100), const Duration(seconds: 1));
    await tester.pumpAndSettle();
    expect(position(tester).pixels, closeTo(before + 100, 40));
  });

  testWidgets('springt ohne Animationen sofort', (tester) async {
    await pumpPage(tester, reduceMotion: true);
    await turnWheel(tester, 100);
    expect(position(tester).pixels, 100);
    expect(tester.hasRunningAnimations, isFalse);
  });
}
