import 'package:arynta/data/repositories/game_data.dart';
import 'package:arynta/ui/core/widgets/showcase.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  // Auf einem halben Pixel bleibt an der Bildkante ein Strich stehen, den der Auslauf nicht wegnimmt.
  const screens = [
    (size: Size(1917, 902), ratio: 1.0),
    (size: Size(1917, 902), ratio: 1.25),
    (size: Size(1917, 902), ratio: 1.5),
    (size: Size(1080, 2400), ratio: 2.625),
  ];
  for (final (:size, :ratio) in screens) {
    testWidgets('Hintergrund endet bei $size und Skalierung $ratio auf ganzen Pixeln', (tester) async {
      tester.view.physicalSize = size;
      tester.view.devicePixelRatio = ratio;
      addTearDown(tester.view.reset);

      await tester.pumpWidget(const MaterialApp(home: Stack(children: [ShowcaseBackdrop(homeImage)])));

      final image = tester.getRect(find.byType(Image));
      for (final edge in [image.left * ratio, image.bottom * ratio]) {
        expect(edge, closeTo(edge.roundToDouble(), 0.001));
      }
    });
  }
}
