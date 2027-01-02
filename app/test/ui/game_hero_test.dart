// Die Spielereihe bleibt beim Durchblättern stehen, egal wie lang Name und Beschreibung des Spiels sind.
import 'package:arynta/domain/models/models.dart';
import 'package:arynta/ui/core/widgets/showcase.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../helpers/harness.dart';

void main() {
  setUpAll(prepare);

  final row = find.byType(GameRow);

  /// Wie in der echten Lobby hat jedes Spiel eine Beschreibung, hier jedes eine andere Länge.
  Json lobbyWithDescriptions() {
    final lobby = loadFixtures()['lobby_impostor_host']!;
    final games = (lobby['games'] as List).cast<Json>();
    return {
      ...lobby,
      'games': [
        for (final (index, game) in games.indexed)
          {...game, 'description': 'Text für ${game['type']}: ${'noch ein Satz. ' * index}'},
      ],
    };
  }

  /// Wählt nacheinander jedes Spiel und prüft, dass die Reihe an derselben Stelle steht.
  Future<void> expectRowStays(WidgetTester tester, void Function(GameType) select) async {
    final positions = <GameType, double>{};
    for (final game in tester.widget<GameRow>(row).games) {
      select(game.type);
      await tester.pumpAndSettle();
      positions[game.type] = tester.getTopLeft(row).dy;
    }
    expect(positions.length, greaterThan(1));
    expect(positions.values.toSet(), hasLength(1), reason: '$positions');
  }

  for (final (size, textScale) in const [
    (Size(320, 640), 1.0),
    (Size(390, 844), 1.0),
    (Size(390, 844), 2.0),
    (Size(1280, 800), 1.0),
    (Size(1900, 910), 1.0),
  ]) {
    final screen = '${size.width.toInt()} breit, Schrift ×$textScale';

    for (final language in const ['de', 'en']) {
      testWidgets('Lobby: $screen, $language', (tester) async {
        tester.platformDispatcher.textScaleFactorTestValue = textScale;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        final app = await pumpApp(tester, size: size, deviceLanguages: [language]);
        final lobby = lobbyWithDescriptions();
        app.show(lobby);
        await tester.pumpAndSettle();
        await expectRowStays(tester, (game) => app.show({...lobby, 'game': game.wire}));
      });

      testWidgets('Lokal: $screen, $language', (tester) async {
        tester.platformDispatcher.textScaleFactorTestValue = textScale;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        final app = await pumpApp(tester, size: size, deviceLanguages: [language]);
        app.controller.openLocal();
        await tester.pumpAndSettle();
        await expectRowStays(tester, app.controller.local!.selectGame);
      });
    }
  }

  testWidgets('Vorgelesen wird nur die Beschreibung des gewählten Spiels', (tester) async {
    final app = await pumpApp(tester);
    app.show(lobbyWithDescriptions());
    await tester.pumpAndSettle();
    for (final game in tester.widget<GameRow>(row).games) {
      final spoken = find.bySemanticsLabel(RegExp(RegExp.escape(game.description)));
      expect(spoken, game.type == GameType.impostor ? findsOneWidget : findsNothing, reason: game.name);
    }
  });
}
