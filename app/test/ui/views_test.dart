// Jede Ansicht, die der Server liefern kann, auf kleinen und großen Bildschirmen.
import 'dart:convert';
import 'dart:io';

import 'package:arynta/data/repositories/game_data.dart';
import 'package:arynta/data/services/connection.dart';
import 'package:arynta/domain/models/models.dart';
import 'package:arynta/ui/games/widgets/buzzer.dart';
import 'package:arynta/ui/core/widgets/shared.dart';
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:arynta/ui/lobby/widgets/invite_qr_dialog.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../helpers/harness.dart';

void main() {
  setUpAll(prepare);
  final fixtures = loadFixtures();

  /// Der Knopf mit genau dieser Beschriftung.
  Finder button(String label) => find.byWidgetPredicate((w) => w is AppButton && w.label == label);

  Future<void> tap(WidgetTester tester, Finder finder) async {
    await tester.ensureVisible(finder);
    await tester.pumpAndSettle();
    await tester.tap(finder);
    await tester.pumpAndSettle();
  }

  for (final size in const [Size(320, 640), Size(390, 844), Size(1280, 800)]) {
    testWidgets('alle Ansichten passen auf ${size.width.toInt()} × ${size.height.toInt()}', (tester) async {
      final app = await pumpApp(tester, size: size);
      for (final MapEntry(key: name, value: state) in fixtures.entries) {
        app.show(state);
        await tester.pump(const Duration(seconds: 1));
        expect(tester.takeException(), isNull, reason: name);
        if (name.startsWith('lobby_')) {
          // Auch aufgeklappt darf nichts überlaufen
          app.controller.setSettingsOpen(true);
          await tester.pump();
          await tester.pump(const Duration(seconds: 1));
          expect(tester.takeException(), isNull, reason: '$name aufgeklappt');
          app.controller.setSettingsOpen(false);
          await tester.pump(const Duration(seconds: 1));
        }
      }
    });
  }

  for (final (size, scale) in const [
    (Size(280, 653), 1.0), // zugeklapptes Falthandy
    (Size(360, 740), 1.3),
    (Size(360, 740), 2.0),
    (Size(740, 360), 2.0),
  ]) {
    testWidgets('alle Ansichten passen bei ${size.width.toInt()} × ${size.height.toInt()} und ${scale}facher Schrift', (
      tester,
    ) async {
      tester.platformDispatcher.textScaleFactorTestValue = scale;
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      final app = await pumpApp(tester, size: size);
      expect(tester.takeException(), isNull, reason: 'Startseite');
      for (final MapEntry(key: name, value: state) in fixtures.entries) {
        app.show(state);
        await tester.pump(const Duration(seconds: 1));
        expect(tester.takeException(), isNull, reason: name);
      }
    });
  }

  testWidgets('Lobby: QR-Code enthält den Einladungslink und lässt sich schließen', (tester) async {
    final app = await pumpApp(tester, size: const Size(320, 640));
    final state = fixtures['lobby_impostor_host']!;
    final code = state['code'] as String;
    app.show(state);
    await tester.pumpAndSettle();

    await tap(tester, button('QR-Code'));
    expect(tester.widget<InviteQrDialog>(find.byType(InviteQrDialog)).url, testInviteUrl(code));
    expect(find.bySemanticsLabel('QR-Code für Raum $code'), findsOneWidget);
    expect(tester.takeException(), isNull);

    await tap(tester, button('Schließen'));
    expect(find.byType(InviteQrDialog), findsNothing);
  });

  testWidgets('Lobby: ohne bekannte Webadresse kein QR-Code', (tester) async {
    final app = await pumpApp(tester, inviteUrl: (_) => null);
    app.show(fixtures['lobby_impostor_host']!);
    await tester.pumpAndSettle();
    expect(button('QR-Code'), findsNothing);
    expect(button('Link teilen'), findsOneWidget);
  });

  testWidgets('Lobby: Host startet, wählt ein Spiel und ändert Einstellungen', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['lobby_impostor_host']!;
    app.show(state);
    await tester.pumpAndSettle();
    expect(find.text(state['code'] as String), findsOneWidget);
    expect(tester.widget<AppButton>(button('Spiel starten')).onPressed, isNull);

    await tap(tester, button('Ich bin bereit'));
    expect(app.link.sent.last, {'type': 'setReady', 'ready': true});

    await tap(tester, find.byKey(const ValueKey(GameType.werwolf)));
    expect(app.link.sent.last, {'type': 'selectGame', 'game': 'WERWOLF'});

    await tap(tester, find.text('Spieleinstellungen'));
    expect(app.storage.values['arynta.settingsOpen'], 'true');
    await tap(tester, find.text('Impostor sieht die Kategorie'));
    expect(app.link.sent.last, {
      'type': 'configureImpostor',
      'impostorSeesCategory': false,
      'customWord': '',
      'customImpostorWord': '',
    });
    app.show(state); // Antwort des Servers, vorher geht die nächste Änderung nicht raus
    await tap(tester, find.text('Essen und Trinken'));
    expect(app.link.sent.last, {
      'type': 'setImpostorCategories',
      'categories': ['animals', 'food', 'places'],
    });
  });

  testWidgets('Lobby: Host stellt Geo-Bingo-Kartengröße und eigene Begriffe ein', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_geo_bingo_host']!);
    app.controller.setSettingsOpen(true);
    await tester.pumpAndSettle();

    await tap(
      tester,
      find.byWidgetPredicate(
        (w) => w is AppButton && w.label == '+' && (w.semanticLabel?.contains('Kartengröße') ?? false),
      ),
    );
    expect(app.link.sent.last, {'type': 'configureGeoBingo', 'minutes': 15, 'size': 4});
    app.show(fixtures['lobby_geo_bingo_host']!);

    final field = find.descendant(
      of: find.byWidgetPredicate((w) => w is AppField && w.label == 'Eigene Begriffe'),
      matching: find.byType(TextField),
    );
    await tester.ensureVisible(field);
    await tester.enterText(field, '  Möwe ');
    await tap(tester, button('Hinzufügen'));
    expect(app.link.sent.last, {
      'type': 'setGeoBingoMotifs',
      'motifs': ['Möwe'],
    });
  });

  testWidgets('Lobby: Gäste sehen die Einstellungen, aber keine Knöpfe dafür', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_werwolf_guest']!);
    app.controller.setSettingsOpen(true);
    await tester.pumpAndSettle();
    expect(button('Spiel starten'), findsNothing);
    expect(find.byType(AppCheck), findsNothing);
    expect(find.byType(SettingsSummary), findsOneWidget);
    expect(find.textContaining('Seherin, Dieb', findRichText: true), findsOneWidget);
  });

  testWidgets('Impostor-Karte zeigt das Wort nur, solange sie hochgezogen ist', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['impostor_word_crew']!;
    final word = (state['impostor'] as Json)['word'] as String;
    app.show(state);
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.byType(ImpostorCard));
    await tester.pumpAndSettle();
    expect(find.text(word), findsNothing);

    // Antippen allein deckt nichts auf
    await tester.tap(find.byType(ImpostorCard));
    await tester.pumpAndSettle();
    expect(find.text(word), findsNothing);

    final place = tester.getTopLeft(find.byType(ImpostorCard));
    final lift = await tester.startGesture(tester.getCenter(find.byType(ImpostorCard)));
    await lift.moveBy(const Offset(0, -200));
    await tester.pump();
    expect(find.text(word), findsOneWidget);
    // Die Karte zieht das Cover hoch, die Seite scrollt dabei nicht
    expect(tester.getTopLeft(find.byType(ImpostorCard)), place);
    await tester.pump(const Duration(seconds: 2));
    expect(find.text(word), findsOneWidget);
    await lift.up();
    await tester.pumpAndSettle();
    expect(find.text(word), findsNothing);
  });

  testWidgets('Doppelgänger: Karte zeigt ein Wort, nie „Impostor“', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['doppelgaenger_word']!;
    final word = (state['impostor'] as Json)['word'] as String;
    app.show(state);
    await tester.pumpAndSettle();
    expect(find.text('DOPPELGÄNGER · RUNDE ${state['round']}'), findsOneWidget);
    await tester.ensureVisible(find.byType(ImpostorCard));
    await tester.pumpAndSettle();
    final lift = await tester.startGesture(tester.getCenter(find.byType(ImpostorCard)));
    await lift.moveBy(const Offset(0, -200));
    await tester.pump();
    final figures = tester
        .widgetList<Image>(find.descendant(of: find.byType(ImpostorCard), matching: find.byType(Image)))
        .map((image) => (image.image as AssetImage).assetName);
    expect(playerCards[GameType.doppelgaenger], containsAll(figures));
    expect(figures, hasLength(1));
    expect(find.text(word), findsOneWidget);
    expect(tester.widget<ImpostorCardContent>(find.byType(ImpostorCardContent)).isImpostor, isFalse);
    await lift.up();
    await tester.pumpAndSettle();
  });

  testWidgets('Doppelgänger: Auflösung zeigt beide Wörter', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['doppelgaenger_result_host']!;
    final result = (state['impostor'] as Json)['result'] as Json;
    app.show(state);
    await tester.pumpAndSettle();
    expect(find.text('DOPPELGÄNGER · RUNDE ${state['round']}'), findsOneWidget);
    expect(find.text('Das Wort der Impostor war'), findsOneWidget);
    expect(find.textContaining(result['word'] as String, findRichText: true), findsWidgets);
    expect(find.textContaining(result['impostorWord'] as String, findRichText: true), findsWidgets);
  });

  testWidgets('Doppelgänger-Lobby: Wort für die Impostor statt Häkchen, die nichts bewirken', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_doppelgaenger_host']!);
    app.controller.setSettingsOpen(true);
    await tester.pumpAndSettle();
    expect(find.text('Impostor sieht die Kategorie'), findsNothing);
    expect(find.text('Impostor sehen sich'), findsNothing);
    final fields = find.byType(TextField);
    await tester.ensureVisible(fields.last);
    await tester.enterText(fields.at(fields.evaluate().length - 2), 'Friedrich Merz');
    await tester.enterText(fields.last, 'KI');
    await tap(tester, button('Wort übernehmen'));
    expect(app.link.sent.last, {
      'type': 'configureImpostor',
      'impostorSeesCategory': false,
      'customWord': 'Friedrich Merz',
      'customImpostorWord': 'KI',
    });

    app.show(fixtures['lobby_doppelgaenger_custom_words']!);
    await tester.pumpAndSettle();
    expect(find.textContaining('KI', findRichText: true), findsWidgets);
  });

  testWidgets('Werwolf: Karte zeigt die eigene Rolle, die Spielleitung sieht alle', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['werwolf_night_wolf']!);
    await tester.pumpAndSettle();
    final hold = await tester.startGesture(tester.getCenter(find.byType(SecretCard)));
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.byType(Image), findsOneWidget);
    await hold.up();
    await tester.pump();

    app.show(fixtures['werwolf_night_game_master']!);
    await tester.pumpAndSettle();
    expect(find.text('Alle Rollen'), findsOneWidget);
    expect(find.byType(SecretCard), findsNothing);
    await tap(tester, button('Weiter zum Tag'));
    expect(app.link.types.last, 'nextPhase');
  });

  testWidgets('Doppeltipp: Der zweite Tipp trifft nicht, was erst gerade erschienen ist', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['werwolf_night_game_master']!);
    app.controller.nextPhase();
    expect(app.link.sent.last, {'type': 'nextPhase', 'phase': 'NIGHT', 'round': 1});
    // Der Server antwortet schon zwischen den beiden Tipps
    app.show(fixtures['werwolf_day_game_master']!);
    app.controller.nextPhase();
    expect(app.link.types.where((type) => type == 'nextPhase'), hasLength(1));
    await tester.pump(const Duration(seconds: 1));
    app.controller.nextPhase();
    expect(app.link.sent.last['phase'], 'DAY');

    final turn = fixtures['tabu_turn_explainer']!;
    final word = ((turn['tabu'] as Json)['card'] as Json)['word'];
    app.show(turn);
    await tester.pump(const Duration(seconds: 1));
    app.controller.wordCorrect();
    expect(app.link.sent.last, {'type': 'wordCorrect', 'word': word});
  });

  testWidgets('Schnelles Tippen in der Lobby: jede Änderung baut auf der vorigen auf', (tester) async {
    final app = await pumpApp(tester);
    final lobby = fixtures['lobby_impostor_host']!;
    app.show(lobby);
    final controller = app.controller;
    final [first, second, ...rest] = controller.room!.impostorSettings.selectedCategories;
    final limit = controller.room!.playerLimit.value;
    controller.toggleCategory(first, false);
    controller.toggleCategory(second, false);
    controller.changePlayerLimit(-1);
    controller.changePlayerLimit(-1);
    expect(app.link.types, ['setImpostorCategories'], reason: 'erst auf die Antwort warten');

    Json after(List<String> categories, int limit) => {
      ...lobby,
      'impostorSettings': {...lobby['impostorSettings'] as Json, 'selectedCategories': categories},
      'playerLimit': {...lobby['playerLimit'] as Json, 'value': limit},
    };
    app.show(after([second, ...rest], limit));
    expect(app.link.sent.last['categories'], rest);
    app.show(after(rest, limit));
    expect(app.link.sent.last['playerLimit'], limit - 1);
    app.show(after(rest, limit - 1));
    expect(app.link.sent.last['playerLimit'], limit - 2);
    app.show(after(rest, limit - 2));
    expect(app.link.sent, hasLength(4));
  });

  testWidgets('Schnelles Tippen in der Lobby: Fehler und Abbruch blockieren nichts', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_impostor_host']!);
    app.controller.changePlayerLimit(-1);
    app.controller.changePlayerLimit(-1);
    app.receive({'type': 'error', 'message': 'Geht nicht', 'key': 'error.room.playerLimit'});
    expect(app.link.sent, hasLength(1), reason: 'was auf der abgelehnten Änderung aufbaut, fällt weg');
    app.controller.changePlayerLimit(-1);
    expect(app.link.sent, hasLength(2));

    app.controller.changePlayerLimit(-1);
    app.link.onStatus(ConnectionStatus.offline);
    app.link.onStatus(ConnectionStatus.online);
    app.show(fixtures['lobby_impostor_host']!);
    expect(app.link.sent, hasLength(2), reason: 'nach dem Abbruch kommt nichts Altes nach');
    app.controller.changePlayerLimit(-1);
    expect(app.link.sent, hasLength(3));
    await tester.pump(const Duration(seconds: 5));
  });

  testWidgets('Werwolf: Spielleitung hakt ab, wer aufwacht und wer tot ist', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['werwolf_night_game_master']!);
    await tester.pumpAndSettle();
    final check = find.byWidgetPredicate((w) => w is AppCheck && w.label.startsWith('Seherin · '));
    await tap(tester, check);
    expect(tester.widget<AppCheck>(check).value, isTrue);
    // Die Spielleitung selbst hat keine Rolle, also auch keinen Knopf
    expect(find.bySemanticsLabel('Anna ist tot'), findsNothing);
    await tap(tester, find.bySemanticsLabel('Ben ist tot'));
    expect(app.link.types.last, 'setAlive');
    expect(app.link.sent.last['alive'], false);

    app.show(fixtures['werwolf_night_player']!);
    await tester.pumpAndSettle();
    expect(find.byType(AppCheck), findsNothing);
    expect(find.bySemanticsLabel('Ben ist tot'), findsNothing);
  });

  testWidgets('Später dazugekommen: Warteseite statt Spiel, zwischen den Runden mit Bereit-Knopf', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['waiting_werwolf']!);
    await tester.pumpAndSettle();
    expect(find.text('Du bist gleich dabei'), findsOneWidget);
    expect(button('Ich bin bereit'), findsNothing);
    expect(button('Raum verlassen'), findsOneWidget);

    app.show(fixtures['waiting_between_rounds']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Ich bin bereit'));
    expect(app.link.types.last, 'setReady');
  });

  testWidgets('Impostor: Abstimmen schickt die Stimme', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['impostor_voting']!);
    await tester.pumpAndSettle();
    await tap(tester, find.byType(VoteOption).first);
    expect(app.link.types.last, 'vote');
    expect(app.link.sent.last['targetId'], isNot((fixtures['impostor_voting']!['you'] as Json)['id']));
  });

  testWidgets('Tabu: jede Rolle bekommt nur ihre Knöpfe', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['tabu_ready_explainer']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Uhr starten'));
    expect(app.link.types.last, 'startTurn');

    app.show(fixtures['tabu_turn_explainer']!);
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(ForbiddenCard), findsOneWidget);
    expect(find.byType(Countdown), findsOneWidget);
    expect(button('Verboten!'), findsNothing);
    await tester.tap(button('Richtig'));
    await tester.tap(button('Überspringen'));
    expect(app.link.types.sublist(app.link.types.length - 2), ['wordCorrect', 'wordSkip']);

    app.show(fixtures['tabu_turn_watcher']!);
    await tester.pump(const Duration(seconds: 1));
    expect(button('Richtig'), findsNothing);
    await tester.tap(button('Verboten!'));
    expect(app.link.types.last, 'buzz');

    for (final name in ['tabu_turn_guesser', 'tabu_turn_other']) {
      app.show(fixtures[name]!);
      await tester.pump(const Duration(seconds: 1));
      expect(find.byType(ForbiddenCard), findsNothing, reason: name);
    }
  });

  testWidgets('Tabu: Erklärer und Host brechen den Zug nach Rückfrage ab, andere nicht', (tester) async {
    final app = await pumpApp(tester);
    final explainer = fixtures['tabu_turn_explainer']!;
    final guesser = fixtures['tabu_turn_guesser']!;
    Json as(Json state, {required bool host}) => {
      ...state,
      'you': {...state['you'] as Json, 'host': host},
    };

    for (final state in [as(explainer, host: false), as(guesser, host: true)]) {
      app.show(state);
      await tester.pumpAndSettle();
      await tap(tester, button('Zug abbrechen'));
      expect(app.link.types.where((t) => t == 'cancelTurn'), isEmpty);
      await tap(tester, button('Ja, abbrechen'));
      expect(app.link.types.last, 'cancelTurn');
      app.link.sent.clear();
    }

    app.show(as(guesser, host: false));
    await tester.pumpAndSettle();
    expect(button('Zug abbrechen'), findsNothing);
  });

  testWidgets('Tabu: späte Bestätigung trifft nicht den nächsten Zug', (tester) async {
    final app = await pumpApp(tester);
    final turn = fixtures['tabu_turn_explainer']!;
    app.show(turn);
    await tester.pumpAndSettle();
    await tap(tester, button('Zug abbrechen'));
    app.show({...turn, 'round': 2});
    await tap(tester, button('Ja, abbrechen'));
    expect(app.link.types, isNot(contains('cancelTurn')));
  });

  testWidgets('Nobody is Perfect: Antwort bleibt beim Tippen stehen und wird abgeschickt', (tester) async {
    final app = await pumpApp(tester);
    final writing = fixtures['nobody_writing_host']!;
    app.show(writing);
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Eine Lüge');
    // Neue Ansicht derselben Frage: der Entwurf darf nicht verschwinden
    app.show(writing);
    await tester.pumpAndSettle();
    expect(app.controller.answerInput.text, 'Eine Lüge');
    await tap(tester, button('Antwort abgeben'));
    expect(app.link.sent.last, {'type': 'submitAnswer', 'answer': 'Eine Lüge'});

    app.show(fixtures['nobody_guessing']!);
    await tester.pumpAndSettle();
    expect(app.controller.answerInput.text, isEmpty);
    // Die eigene Antwort steht jedes Mal woanders und lässt sich nicht antippen
    await tap(tester, find.byWidgetPredicate((w) => w is VoteOption && w.onPressed != null).last);
    expect(app.link.types.last, 'guessAnswer');
  });

  testWidgets('Quiz-Duell: Host wählt Kategorien, Spieler tippen eine Antwort', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_quiz_host']!);
    app.controller.setSettingsOpen(true);
    await tester.pumpAndSettle();
    await tap(tester, find.text('Geschichte'));
    expect(app.link.sent.last, {
      'type': 'setQuizDuelCategories',
      'categories': ['rivers', 'history', 'space'],
    });

    app.show(fixtures['quiz_guessing']!);
    await tester.pumpAndSettle();
    expect(find.text('Richtige Antwort'), findsNothing);
    await tap(tester, find.byType(VoteOption).last);
    expect(app.link.sent.last, {'type': 'guessAnswer', 'choice': 'D'});

    app.show(fixtures['quiz_reveal_host']!);
    await tester.pumpAndSettle();
    expect(find.textContaining('Richtige Antwort'), findsOneWidget);
    expect(find.text(app.controller.room!.quizDuel!.explanation!), findsOneWidget);
    await tap(tester, button('Nächste Frage'));
    expect(app.link.types.last, 'nextQuestion');
  });

  testWidgets('Wavelength: Host stellt die Hinweise ein, der Hinweis geht an den Server', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['lobby_wavelength_host']!);
    app.controller.setSettingsOpen(true);
    await tester.pumpAndSettle();
    await tap(
      tester,
      find.byWidgetPredicate((w) => w is AppButton && w.label == '+' && (w.semanticLabel?.contains('Hinweise') ?? false)),
    );
    expect(app.link.sent.last, {'type': 'configureWavelength', 'cluesPerPlayer': 2});

    app.show(fixtures['wavelength_writing_giver']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Hinweis geben'));
    expect(app.controller.toast, 'Schreib zuerst einen Hinweis.');
    await tester.enterText(find.byType(TextField), 'Kaffee');
    await tap(tester, button('Hinweis geben'));
    expect(app.link.sent.last, {'type': 'submitClue', 'clue': 'Kaffee'});
  });

  testWidgets('Wavelength: Zeiger ziehen schickt erst beim Festlegen etwas ab', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['wavelength_guessing_open']!;
    app.show(state);
    await tester.pumpAndSettle();
    final dial = find.byType(WavelengthDial);
    await tester.ensureVisible(dial);
    await tester.pumpAndSettle();
    final place = tester.getRect(dial);
    Offset at(int position) => place.topLeft + pointOf(position, 120) * (place.width / 400);
    int shown() => tester.widget<WavelengthDial>(dial).pointers.single.position;

    final finger = await tester.startGesture(at(50));
    for (final position in [40, 30, 20]) {
      await finger.moveTo(at(position));
      await tester.pump();
    }
    await finger.up();
    await tester.pumpAndSettle();
    expect(shown(), 20);
    expect(tester.getRect(dial), place, reason: 'Die Seite scrollt beim Ziehen nicht');
    expect(app.link.types, isNot(contains('tipPosition')));

    // Neue Ansicht derselben Runde, z. B. weil ein anderer getippt hat
    app.show(state);
    await tester.pumpAndSettle();
    expect(shown(), 20);
    await tap(tester, button('Zeiger festlegen'));
    expect(app.link.sent.last, {'type': 'tipPosition', 'position': 20});
  });

  testWidgets('Wavelength: Der Regler geht auch mit der Tastatur', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['wavelength_guessing_open']!);
    await tester.pumpAndSettle();
    bool onSlider() => FocusManager.instance.primaryFocus?.context?.findAncestorWidgetOfExactType<Slider>() != null;
    for (var i = 0; i < 20 && !onSlider(); i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
    }
    expect(onSlider(), isTrue);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    await tap(tester, button('Zeiger festlegen'));
    expect(app.link.sent.last, {'type': 'tipPosition', 'position': 51});
  });

  testWidgets('Wavelength: Das Ziel sieht vor der Auflösung nur der Hinweisgeber', (tester) async {
    final app = await pumpApp(tester);
    int? shownTarget() => tester.widget<WavelengthDial>(find.byType(WavelengthDial)).target;
    for (final (name, visible) in const [
      ('wavelength_writing_giver', true),
      ('wavelength_writing_other', false),
      ('wavelength_guessing_giver', true),
      ('wavelength_guessing_open', false),
      ('wavelength_reveal_guest', true),
    ]) {
      app.show(fixtures[name]!);
      await tester.pumpAndSettle();
      expect(shownTarget(), visible ? isNotNull : isNull, reason: name);
    }
    expect(tester.widget<WavelengthDial>(find.byType(WavelengthDial)).pointers, hasLength(4));

    app.show(fixtures['wavelength_reveal_host']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Nächster Hinweis'));
    expect(app.link.types.last, 'nextQuestion');
  });

  testWidgets('Wavelength: Gleiche Anfangsbuchstaben haben verschiedene Farben, am Zeiger und in der Liste', (
    tester,
  ) async {
    final app = await pumpApp(tester);
    Future<Map<int, PlayerMark>> marksSeenBy(String fixture) async {
      final state = fixtures[fixture]!;
      app.show({
        ...state,
        'players': [
          for (final player in state['players'] as List) {...player as Json, 'name': 'R${player['id']}'},
        ],
      });
      await tester.pumpAndSettle();
      final dial = tester.widget<WavelengthDial>(find.byType(WavelengthDial));
      return {for (final pointer in dial.pointers) pointer.position: pointer.mark};
    }

    final marks = await marksSeenBy('wavelength_reveal_host');
    expect(marks.values.map((mark) => mark.initial).toSet(), {'R'});
    expect(marks.values.map((mark) => mark.color).toSet(), hasLength(marks.length));

    final tips = app.controller.room!.wavelength!.tips;
    for (final tip in tips) {
      final row = find.ancestor(of: find.text('R${tip.playerId}'), matching: find.byType(NameLine));
      final badge = find.descendant(of: row, matching: find.byType(PlayerBadge));
      expect(tester.widget<PlayerBadge>(badge).mark, marks[tip.position], reason: tip.playerId);
    }

    expect(await marksSeenBy('wavelength_reveal_guest'), marks, reason: 'auf jedem Handy dieselben Farben');
  });

  test('Jeder Spieler eines vollen Raums hat eine eigene Farbe, auf der weiße Schrift lesbar ist', () {
    final colors = {for (var seat = 0; seat < maxPlayers; seat++) playerColor(seat)};
    expect(colors, hasLength(maxPlayers));
    for (final color in colors) {
      expect(1.05 / (color.computeLuminance() + 0.05), greaterThanOrEqualTo(4.5), reason: '$color');
    }
  });

  test('Wavelength: Jede Stelle der Skala lässt sich treffen', () {
    for (var position = 0; position <= WavelengthRules.scaleEnd; position++) {
      expect(positionAt(pointOf(position, 120)), position);
    }
    // Unterhalb der Mitte zählt das nähere Ende
    expect(positionAt(const Offset(20, 235)), 0);
    expect(positionAt(const Offset(380, 235)), WavelengthRules.scaleEnd);
  });

  testWidgets('Älterer Server ohne Wavelength: Lobby bleibt lesbar', (tester) async {
    final app = await pumpApp(tester);
    final state = {...fixtures['lobby_impostor_host']!}..remove('wavelengthSettings');
    app.show(state);
    await tester.pumpAndSettle();
    expect(app.controller.room, isNotNull);
  });

  testWidgets('Buzzer zählt schon beim Antippen', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['buzzer_player_open']!);
    await tester.pumpAndSettle();
    final press = await tester.startGesture(tester.getCenter(find.byType(BuzzerButton)));
    expect(app.link.types.last, 'pressBuzzer');
    await press.up();
    await tester.pumpAndSettle();
    expect(app.link.types.where((t) => t == 'pressBuzzer'), hasLength(1));

    app.show(fixtures['buzzer_player_first']!);
    await tester.pumpAndSettle();
    expect(find.text('Du warst Erster!'), findsOneWidget);
    await tester.tap(find.byType(BuzzerButton));
    expect(app.link.types.where((t) => t == 'pressBuzzer'), hasLength(1));
  });

  testWidgets('Buzzer: Richtig und Falsch meinen immer den Ersten', (tester) async {
    final app = await pumpApp(tester);
    final state = fixtures['buzzer_host_pressed']!;
    app.show(state);
    await tester.pumpAndSettle();
    final first = (((state['buzzer'] as Json)['presses'] as List).first as Json)['playerId'];
    await tap(tester, button('Falsch'));
    expect(app.link.sent.last, {'type': 'judgeBuzzer', 'targetId': first, 'correct': false});
    await tap(tester, button('Richtig'));
    expect(app.link.sent.last, {'type': 'judgeBuzzer', 'targetId': first, 'correct': true});
    app.show(fixtures['buzzer_host_empty']!);
    await tester.pumpAndSettle();
    expect(button('Richtig'), findsNothing);
  });

  // Die Spieluhr tickt ständig, deshalb pump statt pumpAndSettle
  testWidgets('Geo-Bingo: abstimmen schickt die Stimme, eigene Meldung sperrt die Karte', (tester) async {
    final app = await pumpApp(tester);
    final vote = fixtures['geo_bingo_vote']!;
    app.show(vote);
    await tester.pump();
    final claimId = ((vote['geoBingo'] as Json)['claims'] as List).single['id'];
    // Das Straßenbild zeigt den Fund, solange darf man selbst nichts melden
    expect(find.textContaining('zeigt gerade den Fund'), findsOneWidget);
    final voteBoard = ((vote['geoBingo'] as Json)['board'] as List).cast<String>();
    expect(
      tester
          .widgetList<Pressable>(
            find.byWidgetPredicate(
              (w) => w is Pressable && voteBoard.any((m) => w.semanticLabel?.startsWith(m) ?? false),
            ),
          )
          .where((t) => t.onPressed != null),
      isEmpty,
    );
    await tester.ensureVisible(button('Ja, stimmt'));
    await tester.tap(button('Ja, stimmt'));
    expect(app.link.sent.last, {'type': 'voteGeoBingo', 'claimId': claimId, 'accept': true});

    app.show(fixtures['geo_bingo_claimer']!);
    await tester.pump();
    expect(find.text('Ja, stimmt'), findsNothing);
    final board = ((fixtures['geo_bingo_claimer']!['geoBingo'] as Json)['board'] as List).cast<String>();
    final tiles = tester.widgetList<Pressable>(
      find.byWidgetPredicate((w) => w is Pressable && board.any((m) => w.semanticLabel?.startsWith(m) ?? false)),
    );
    expect(tiles, hasLength(9));
    expect(tiles.where((t) => t.onPressed != null), isEmpty);
  });

  testWidgets('Geo-Bingo: ohne geladenes Straßenbild wird nichts gemeldet', (tester) async {
    final app = await pumpApp(tester);
    final start = fixtures['geo_bingo_start']!;
    app.show(start);
    await tester.pump();
    final motif = ((start['geoBingo'] as Json)['board'] as List).first as String;
    final tile = find.byWidgetPredicate((w) => w is Pressable && w.semanticLabel == motif);
    await tester.ensureVisible(tile);
    await tester.tap(tile);
    await tester.pump();
    expect(app.link.types, isNot(contains('claimGeoBingoField')));
    expect(app.controller.toast, 'Das Straßenbild ist noch nicht geladen.');
  });

  testWidgets('Geo-Bingo: Bingo-Karte lässt sich ein- und ausklappen', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['geo_bingo_start']!);
    await tester.pump();
    final panelLeft = tester.getTopLeft(find.textContaining('GEO-BINGO')).dx;
    expect(panelLeft, greaterThan(0));

    // Eingeklappt liegt die Karte links außerhalb, der Griff bleibt am Rand
    // Erst neu aufbauen, dann die Animation durchlaufen lassen (pumpAndSettle geht nicht, die Uhr tickt)
    await tester.tap(find.bySemanticsLabel('Bingo-Karte einklappen'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(tester.getTopLeft(find.textContaining('GEO-BINGO')).dx, lessThan(0));
    expect(tester.getTopLeft(find.bySemanticsLabel('Bingo-Karte ausklappen')).dx, greaterThanOrEqualTo(0));

    await tester.tap(find.bySemanticsLabel('Bingo-Karte ausklappen'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(tester.getTopLeft(find.textContaining('GEO-BINGO')).dx, panelLeft);
  });

  testWidgets('Gesperrtes Spiel zeigt „Bald verfügbar“ und lässt sich nicht wählen', (tester) async {
    final app = await pumpApp(tester);
    final state = jsonDecode(jsonEncode(fixtures['lobby_impostor_host'])) as Json;
    for (final g in state['games'] as List) {
      if (g['type'] == 'GEO_BINGO') g['locked'] = true;
    }
    app.show(state);
    await tester.pumpAndSettle();
    expect(find.text('Bald verfügbar'), findsOneWidget);
    final poster = find.byKey(const ValueKey(GameType.geoBingo));
    expect(find.descendant(of: poster, matching: find.byType(Image)), findsOneWidget);
    await tap(tester, find.text('Geo-Bingo'));
    expect(app.link.types, isNot(contains('selectGame')));
  });

  test('Jedes Spiel hat eine Spielkarte und ein großes Bild', () {
    for (final game in GameType.values) {
      for (final image in [gamePosters[game], gameHeroes[game]]) {
        expect(image, isNotNull, reason: game.wire);
        expect(File(image!).existsSync(), isTrue, reason: image);
      }
    }
  });

  testWidgets('Kachel ohne Namen im Bild: Der Name bricht nicht mitten im Wort um', (tester) async {
    final app = await pumpApp(tester, size: const Size(390, 844));
    final state = jsonDecode(jsonEncode(fixtures['lobby_wavelength_host'])) as Json;
    // Beim Buzzer schreibt die App den Namen auf das Bild, er ist aber zu kurz für den Umbruch
    (state['games'] as List).cast<Json>().firstWhere((g) => g['type'] == 'BUZZER')['name'] = 'Wavelength';
    app.show(state);
    await tester.pumpAndSettle();
    final name = find.descendant(of: find.byKey(const ValueKey(GameType.buzzer)), matching: find.text('Wavelength'));
    final paragraph = tester.renderObject<RenderParagraph>(find.descendant(of: name, matching: find.byType(RichText)));
    expect(paragraph.getBoxesForSelection(const TextSelection(baseOffset: 0, extentOffset: 12)), hasLength(1));
  });

  testWidgets('Ein Spiel, das die offene Seite noch nicht kennt, fehlt nur in der Auswahl', (tester) async {
    final app = await pumpApp(tester);
    final state = jsonDecode(jsonEncode(fixtures['lobby_impostor_host'])) as Json;
    final games = state['games'] as List;
    games.insert(0, {...games.first as Json, 'type': 'SPIEL_VON_MORGEN', 'name': 'Spiel von morgen'});
    app.show(state);
    await tester.pumpAndSettle();
    expect(find.text('Spiel von morgen'), findsNothing);
    expect(app.controller.room!.games, hasLength(games.length - 1));
  });

  testWidgets('Raum verlassen geht in jedem Spiel, auch für den Host', (tester) async {
    final app = await pumpApp(tester);
    final inGame = fixtures.entries.where((e) => e.value['phase'] != 'LOBBY');
    expect(inGame.where((e) => (e.value['you'] as Json)['host'] as bool), isNotEmpty);
    for (final MapEntry(key: name, value: state) in inGame) {
      app.show(state);
      await tester.pump(const Duration(seconds: 1));
      expect(button('Raum verlassen'), findsOneWidget, reason: name);
    }

    app.show(fixtures['buzzer_host_pressed']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Raum verlassen'));
    await tap(tester, button('Ja, verlassen'));
    expect(app.link.types.last, 'leave');
  });

  testWidgets('Rückfrage: Nein bricht ab, Ja führt aus', (tester) async {
    final app = await pumpApp(tester);
    app.show(fixtures['buzzer_host_pressed']!);
    await tester.pumpAndSettle();
    await tap(tester, button('Spiel beenden'));
    await tap(tester, button('Nein'));
    expect(app.link.types, isNot(contains('backToLobby')));
    await tap(tester, button('Spiel beenden'));
    await tap(tester, button('Ja, beenden'));
    expect(app.link.types.last, 'backToLobby');
  });
}
