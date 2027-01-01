// Die wandernde Beschriftung: Ruhezustand, Antippen, ausgefülltes Feld, Vorlesen und große Schrift.
import 'package:arynta/ui/core/themes/theme.dart';
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Future<void> pumpField(WidgetTester tester, {String name = '', double textScale = 1}) async {
  final controller = TextEditingController(text: name);
  addTearDown(controller.dispose);
  await tester.pumpWidget(
    MaterialApp(
      theme: ThemeData(extensions: const [Palette.dusk]),
      home: MediaQuery(
        data: MediaQueryData(textScaler: TextScaler.linear(textScale)),
        child: Scaffold(
          body: Center(
            child: SizedBox(
              width: 152,
              child: AppField(
                controller: controller,
                floatingLabel: 'Spieler 1',
                hint: 'z. B. Anna',
                semanticLabel: 'Name von Spieler 1',
                maxLength: 20,
                dense: true,
              ),
            ),
          ),
        ),
      ),
    ),
  );
}

void main() {
  final label = find.text('Spieler 1');
  final field = find.byType(TextField);
  double labelCenter(WidgetTester tester) => tester.getRect(label).center.dy;

  testWidgets('wandert beim Antippen auf den Rahmen und beim Verlassen zurück', (tester) async {
    await pumpField(tester);
    final resting = labelCenter(tester);
    expect(resting, moreOrLessEquals(tester.getCenter(field).dy, epsilon: 2));

    await tester.tap(field);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));
    final top = tester.getTopLeft(field).dy;
    expect(labelCenter(tester), inExclusiveRange(top, resting));
    await tester.pumpAndSettle();
    expect(labelCenter(tester), moreOrLessEquals(top, epsilon: 2));

    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    expect(labelCenter(tester), resting);
  });

  testWidgets('bleibt über einem eingetragenen Namen stehen', (tester) async {
    await pumpField(tester, name: 'Anna');
    expect(labelCenter(tester), moreOrLessEquals(tester.getTopLeft(field).dy, epsilon: 2));
  });

  testWidgets('wird nicht doppelt vorgelesen', (tester) async {
    final semantics = tester.ensureSemantics();
    await pumpField(tester, name: 'Anna');
    expect(find.bySemanticsLabel('Name von Spieler 1'), findsOneWidget);
    expect(find.bySemanticsLabel(RegExp(r'^Spieler 1|\nSpieler 1')), findsNothing);
    semantics.dispose();
  });

  testWidgets('ragt auch bei doppelter Schriftgröße nicht aus dem Baustein', (tester) async {
    await pumpField(tester, name: 'Anna', textScale: 2);
    expect(tester.takeException(), isNull);
    // 6 px Spielraum: Die Zeile ist höher als die Buchstaben darin
    expect(tester.getRect(label).top, greaterThanOrEqualTo(tester.getTopLeft(find.byType(AppField)).dy - 6));
  });
}
