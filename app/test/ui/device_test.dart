// Was das Handy während eines Spiels tut: Display anlassen, tönen und vibrieren.
import 'package:arynta/domain/models/models.dart';
import 'package:arynta/ui/games/widgets/buzzer.dart';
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

  group('Lokales Spiel geht nicht aus Versehen verloren', () {
    testWidgets('vor dem Neuladen wird nur während einer Runde gefragt', (tester) async {
      final app = await pumpApp(tester);
      app.controller.openLocal();
      expect(app.device.leaveWarnings, isEmpty);
      app.controller.local!.startRound();
      expect(app.device.leaveWarnings, [true]);
      app.controller.closeLocal();
      expect(app.device.leaveWarnings, [true, false]);
      await tester.pump();
    });

    testWidgets('die Zurück-Taste fragt erst', (tester) async {
      final app = await pumpApp(tester);
      app.controller.openLocal();
      app.controller.local!.startRound();
      await tester.pumpAndSettle();

      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(find.text('Lokales Spiel beenden?'), findsOneWidget);
      await tester.tap(find.text('Nein'));
      await tester.pumpAndSettle();
      expect(app.controller.local!.stage, isNot(Stage.setup));

      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      await tester.tap(find.text('Ja, beenden'));
      await tester.pumpAndSettle();
      expect(app.controller.local, isNull);
    });
  });

  group('Ton und Vibration', () {
    Future<TestApp> after(WidgetTester tester, List<String> states) async {
      final app = await pumpApp(tester);
      for (final name in states) {
        app.show(fixtures[name]!);
      }
      return app;
    }

    void expectSignals(TestApp app, {int beeps = 0, int vibrations = 0}) {
      expect(app.device.beeps, beeps);
      expect(app.device.vibrations, vibrations);
    }

    testWidgets('Tabu, Zeit um: das Handy des Erklärers tönt einmal', (tester) async {
      final app = await after(tester, ['tabu_ready_explainer', 'tabu_turn_explainer', 'tabu_turn_explainer']);
      expectSignals(app);
      final nextTurn = {...fixtures['tabu_ready_explainer']!, 'round': 2};
      app.show(nextTurn);
      app.show(nextTurn);
      expectSignals(app, beeps: 1);
    });

    testWidgets('Tabu, Zeit um: die anderen Handys vibrieren', (tester) async {
      final app = await after(tester, ['tabu_turn_guesser']);
      app.show({...fixtures['tabu_ready_other']!, 'round': 2});
      expectSignals(app, vibrations: 1);
    });

    testWidgets('Tabu: ein abgebrochener Zug ist still', (tester) async {
      expectSignals(await after(tester, ['tabu_turn_explainer', 'tabu_ready_explainer']));
      expectSignals(await after(tester, ['tabu_turn_guesser', 'tabu_ready_other']));
    });

    testWidgets('Tabu: ein Sieg ist still', (tester) async {
      expectSignals(await after(tester, ['tabu_turn_explainer', 'tabu_over_host']));
    });

    testWidgets('Buzzer: Spielleitung hört den Ersten, danach nichts mehr', (tester) async {
      final app = await after(tester, ['buzzer_host_empty', 'buzzer_host_pressed', 'buzzer_host_pressed']);
      expectSignals(app, beeps: 1);
      app.show(fixtures['buzzer_host_empty']!);
      app.show(fixtures['buzzer_host_pressed']!);
      expectSignals(app, beeps: 2);
    });

    testWidgets('Seite neu geladen, während schon gebuzzert ist: still', (tester) async {
      expectSignals(await after(tester, ['buzzer_host_pressed']));
    });

    testWidgets('Buzzer: eigenes Handy vibriert beim Drücken', (tester) async {
      final app = await after(tester, ['buzzer_player_open']);
      await tester.pump();
      await tester.tap(find.byType(BuzzerButton));
      expectSignals(app, vibrations: 1);
      expect(app.link.types.last, 'pressBuzzer');
      await tester.pumpAndSettle();
    });

    testWidgets('Lokales Tabu: tönt, wenn die Zeit um ist', (tester) async {
      final app = await pumpApp(tester);
      app.controller.openLocal();
      final local = app.controller.local!
        ..selectGame(GameType.tabu)
        ..startRound()
        ..startTurn();
      expect(local.stage, Stage.tabuTurn);
      final later = DateTime.now().add(const Duration(hours: 1));
      local
        ..tick(later)
        ..tick(later);
      expectSignals(app, beeps: 1);
      await tester.pump();
    });
  });
}
