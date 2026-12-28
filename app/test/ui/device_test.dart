// Was das Handy während eines Spiels tut: Display anlassen.
import 'package:arynta/ui/local/view_model/local_controller.dart';
import 'package:flutter_test/flutter_test.dart';

import '../helpers/harness.dart';

void main() {
  setUpAll(prepare);
  final fixtures = loadFixtures();

  group('Display', () {
    testWidgets('online: bleibt im Spiel an, in der Lobby nicht', (tester) async {
      final app = await pumpApp(tester);
      app.show(fixtures['lobby_impostor_host']!);
      expect(app.device.screen, isEmpty);

      final playing = {...fixtures['lobby_impostor_host']!, 'phase': 'WORD'};
      app.show(playing);
      app.show(playing);
      expect(app.device.screen, [true]);

      app.show(fixtures['lobby_impostor_host']!);
      expect(app.device.screen, [true, false]);
    });

    testWidgets('online: geht wieder aus, wenn man aus dem Raum fliegt', (tester) async {
      final app = await pumpApp(tester);
      app.show({...fixtures['lobby_impostor_host']!, 'phase': 'WORD'});
      app.receive({'type': 'kicked'});
      expect(app.device.screen, [true, false]);
      await tester.pump(const Duration(seconds: 5));
    });

    testWidgets('lokal: bleibt ab dem Austeilen an, bis man das Spiel verlässt', (tester) async {
      final app = await pumpApp(tester);
      app.controller.openLocal();
      expect(app.device.screen, isEmpty);
      final local = app.controller.local!..startRound();
      expect(local.stage, isNot(Stage.setup));
      expect(app.device.screen, [true]);
      app.controller.closeLocal();
      expect(app.device.screen, [true, false]);
      await tester.pump();
    });
  });
}
