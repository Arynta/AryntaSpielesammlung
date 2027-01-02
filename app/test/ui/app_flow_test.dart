// Startseite, Wiedereinstieg, gespeicherte Daten, Rechtliches und der lokale Modus.
import 'dart:convert';

import 'package:arynta/data/repositories/game_data.dart';
import 'package:arynta/ui/local/view_model/local_controller.dart';
import 'package:arynta/data/services/connection.dart';
import 'package:arynta/data/services/storage/storage_base.dart';
import 'package:arynta/domain/models/models.dart';
import 'package:arynta/l10n/l10n.dart';
import 'package:arynta/ui/legal/widgets/legal.dart';
import 'package:arynta/ui/core/widgets/shared.dart';
import 'package:arynta/ui/core/widgets/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../helpers/harness.dart';

void main() {
  setUpAll(prepare);

  Finder button(String label) => find.byWidgetPredicate((w) => w is AppButton && w.label == label);
  Finder buttonStarting(String label) => find.byWidgetPredicate((w) => w is AppButton && w.label.startsWith(label));

  Future<void> tap(WidgetTester tester, Finder finder) async {
    await tester.ensureVisible(finder);
    await tester.pumpAndSettle();
    await tester.tap(finder);
    await tester.pumpAndSettle();
  }

  testWidgets('Startseite: ohne Name kein Raum, mit Name und Code beitreten', (tester) async {
    final app = await pumpApp(tester);
    await tap(tester, button('Neuen Raum erstellen'));
    expect(find.text('Gib zuerst deinen Namen ein.'), findsOneWidget);
    expect(app.link.sent, isEmpty);

    await tester.enterText(find.byType(TextField).first, '  Anna ');
    await tap(tester, button('Beitreten'));
    expect(find.text('Gib den Raumcode ein, den dir deine Freunde geschickt haben.'), findsOneWidget);

    await tester.enterText(find.byType(TextField).last, 'k7qx');
    await tap(tester, button('Beitreten'));
    expect(app.link.sent.last, {'type': 'join', 'code': 'K7QX', 'name': 'Anna', 'language': 'de'});
    expect(app.storage.values['werwolf.name'], '"Anna"');
    await tester.pump(const Duration(seconds: 5));
    expect(find.textContaining('Raumcode ein'), findsNothing);

    // Den Raum gibt es nicht: Codefeld rot und wackelt, neue Eingabe nimmt das Rot wieder weg
    AppField codeField() => tester.widget<AppField>(find.byType(AppField).last);
    app.receive({'type': 'error', 'message': 'Diesen Raum gibt es nicht (mehr).', 'key': 'error.rooms.unknown'});
    await tester.pump();
    expect(codeField().invalid, isTrue);
    expect(app.controller.codeRejections, 1);
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).last, 'ABCD');
    await tester.pump();
    expect(codeField().invalid, isFalse);

    // Andere Fehler lassen das Codefeld in Ruhe
    app.receive({'type': 'error', 'message': 'Der Raum ist voll.', 'key': 'error.room.full'});
    await tester.pump();
    expect(codeField().invalid, isFalse);
  });

  testWidgets('Sprachumschalter: Flagge stellt auf Englisch um, die Wahl bleibt gespeichert', (tester) async {
    final flag = find.byKey(const ValueKey('language'));
    final app = await pumpApp(tester);
    expect(find.bySemanticsLabel('Sprache: Deutsch. Auf Englisch umstellen'), findsOneWidget);

    await tap(tester, flag);
    expect(button('Create a new room'), findsOneWidget);
    expect(find.text('Delete my data'), findsOneWidget);
    expect(find.bySemanticsLabel('Language: English. Switch to German'), findsOneWidget);
    expect(app.storage.values['arynta.language'], 'en');
    expect(app.link.sent.last, {'type': 'setLanguage', 'language': 'en'});

    // Neu laden: Englisch bleibt, und wer jetzt beitritt, meldet Englisch an
    final reloaded = await pumpApp(tester, storage: app.storage);
    expect(button('Create a new room'), findsOneWidget);
    await tester.enterText(find.byType(TextField).first, 'Anna');
    await tap(tester, button('Create a new room'));
    expect(reloaded.link.sent.last, {'type': 'create', 'name': 'Anna', 'language': 'en'});

    await tap(tester, flag);
    expect(button('Neuen Raum erstellen'), findsOneWidget);
    expect(reloaded.storage.values['arynta.language'], 'de');
  });

  testWidgets('Gespeicherter Raum: zurückmelden, bei Fehler vergessen', (tester) async {
    final storage = MemoryStorage()..values['werwolf.session'] = '{"code":"ABCD","secret":"geheim"}';
    final app = await pumpApp(tester, storage: storage);
    expect(app.link.sent.single, {'type': 'rejoin', 'code': 'ABCD', 'secret': 'geheim', 'language': 'de'});
    expect(find.textContaining('Du kommst zurück in Raum', findRichText: true), findsOneWidget);

    app.receive({'type': 'error', 'message': 'Diesen Raum gibt es nicht.'});
    await tester.pumpAndSettle();
    expect(find.text('Diesen Raum gibt es nicht.'), findsOneWidget);
    expect(storage.values, isNot(contains('werwolf.session')));
    expect(button('Neuen Raum erstellen'), findsOneWidget);
  });

  testWidgets('Eigene Wörter stehen nach dem Spielstart nicht mehr im Feld', (tester) async {
    final states = loadFixtures();
    final app = await pumpApp(tester);
    final inputs = [app.controller.customWordInput, app.controller.customImpostorWordInput];
    app.show(states['lobby_doppelgaenger_host']!);
    for (final input in inputs) {
      input.text = 'Leuchtturm';
    }
    app.show(states['lobby_doppelgaenger_host']!);
    expect(inputs.map((i) => i.text), everyElement('Leuchtturm'), reason: 'in der Lobby bleibt der Text stehen');

    app.show(states['doppelgaenger_word']!);
    expect(inputs.map((i) => i.text), everyElement(isEmpty));
  });

  testWidgets('Tageslimit beim Zurückmelden: Startseite, aber der Platz bleibt gespeichert', (tester) async {
    const session = '{"code":"ABCD","secret":"geheim"}';
    final storage = MemoryStorage()..values['werwolf.session'] = session;
    final app = await pumpApp(tester, storage: storage);
    app.receive({'type': 'error', 'message': 'Kontingent aufgebraucht.', 'key': 'error.dailyLimit'});
    await tester.pumpAndSettle();
    expect(find.text('Kontingent aufgebraucht.'), findsOneWidget);
    expect(button('Neuen Raum erstellen'), findsOneWidget);
    expect(storage.values['werwolf.session'], session);
  });

  group('Einladung in einen anderen Raum', () {
    final lobby = loadFixtures()['lobby_impostor_host']!;
    final oldCode = lobby['code'] as String;

    MemoryStorage seated() => MemoryStorage()
      ..values['werwolf.name'] = '"Anna"'
      ..values['werwolf.session'] = jsonEncode({'code': oldCode, 'secret': 'geheim'});

    Future<TestApp> openLink(WidgetTester tester, String code) async {
      final app = await pumpApp(tester, storage: seated(), initialCode: code);
      app
        ..receive({'type': 'joined', 'code': oldCode, 'secret': 'geheim'})
        ..show(lobby);
      await tester.pumpAndSettle();
      return app;
    }

    testWidgets('wechseln', (tester) async {
      final app = await openLink(tester, 'WXYZ');
      expect(find.text('Du bist noch in Raum $oldCode'), findsOneWidget);
      await tap(tester, button('Zu Raum WXYZ wechseln'));
      expect(app.link.sent.last, {'type': 'join', 'code': 'WXYZ', 'name': 'Anna', 'language': 'de'});

      app
        ..receive({'type': 'joined', 'code': 'WXYZ', 'secret': 'neu'})
        ..show({...lobby, 'code': 'WXYZ'});
      await tester.pumpAndSettle();
      expect(button('Zu Raum WXYZ wechseln'), findsNothing);
      expect(app.storage.values['werwolf.session'], contains('WXYZ'));
    });

    testWidgets('bleiben', (tester) async {
      final app = await openLink(tester, 'WXYZ');
      await tap(tester, button('In Raum $oldCode bleiben'));
      expect(find.text('Du bist noch in Raum $oldCode'), findsNothing);
      expect(app.link.types, ['rejoin']);
      expect(app.controller.codeInput.text, isEmpty);
    });

    testWidgets('gibt es den neuen Raum nicht, bleibt man im alten', (tester) async {
      final app = await openLink(tester, 'WXYZ');
      await tap(tester, button('Zu Raum WXYZ wechseln'));
      app.receive({'type': 'error', 'message': 'Diesen Raum gibt es nicht (mehr).', 'key': 'error.rooms.unknown'});
      await tester.pumpAndSettle();
      expect(find.text('Diesen Raum gibt es nicht (mehr).'), findsOneWidget);
      expect(app.controller.session!.code, oldCode);
      expect(button('In Raum $oldCode bleiben'), findsOneWidget);
    });

    testWidgets('gibt es den alten Raum nicht mehr, steht nur der neue Code da', (tester) async {
      final app = await pumpApp(tester, storage: seated(), initialCode: 'WXYZ');
      app.receive({'type': 'error', 'message': 'Diesen Raum gibt es nicht (mehr).', 'key': 'error.rooms.unknown'});
      await tester.pumpAndSettle();
      expect(find.text('Diesen Raum gibt es nicht (mehr).'), findsNothing);
      expect(app.controller.codeInput.text, 'WXYZ');
      await tap(tester, button('Beitreten'));
      expect(app.link.types.last, 'join');
    });

    testWidgets('derselbe Raum fragt nicht', (tester) async {
      await openLink(tester, oldCode);
      expect(find.text('Du bist noch in Raum $oldCode'), findsNothing);
    });

    testWidgets('nach „Zur Startseite“ fragt der nächste Raum nicht mehr', (tester) async {
      final app = await openLink(tester, 'WXYZ');
      app.receive({'type': 'replaced'});
      await tester.pumpAndSettle();
      await tap(tester, button('Zur Startseite'));
      app
        ..receive({'type': 'joined', 'code': 'QQQQ', 'secret': 'neu'})
        ..show({...lobby, 'code': 'QQQQ'});
      await tester.pumpAndSettle();
      expect(find.text('Du bist noch in Raum QQQQ'), findsNothing);
    });

    testWidgets('Link kommt an, während die App läuft', (tester) async {
      final app = await openLink(tester, oldCode);
      app.controller.openInvite('WXYZ');
      await tester.pumpAndSettle();
      expect(button('Zu Raum WXYZ wechseln'), findsOneWidget);
    });
  });

  testWidgets('Erster Start: Sprache des Handys, sonst Englisch', (tester) async {
    for (final (languages, label) in [
      (['en', 'de'], 'Create a new room'),
      (['fr', 'de'], 'Neuen Raum erstellen'),
      (['ar'], 'Create a new room'),
    ]) {
      await pumpApp(tester, deviceLanguages: languages);
      expect(button(label), findsOneWidget, reason: '$languages');
    }
    // Eine eigene Wahl geht vor
    await pumpApp(tester, storage: MemoryStorage()..values['arynta.language'] = 'de', deviceLanguages: ['en']);
    expect(button('Neuen Raum erstellen'), findsOneWidget);
  });

  testWidgets('Zweimal tippen erstellt nur einen Raum, nach einer Antwort geht es wieder', (tester) async {
    final app = await pumpApp(tester);
    await tester.enterText(find.byType(TextField).first, 'Anna');
    await tester.tap(button('Neuen Raum erstellen'));
    await tester.tap(button('Neuen Raum erstellen'));
    expect(app.link.types, ['create']);

    app.receive({'type': 'error', 'message': 'Zu viele Räume.'});
    await tap(tester, button('Neuen Raum erstellen'));
    expect(app.link.types, ['create', 'create']);

    // Bricht die Verbindung ab, kommt keine Antwort mehr
    app.link.onStatus(ConnectionStatus.offline);
    app.link.onStatus(ConnectionStatus.online);
    await tester.enterText(find.byType(TextField).last, 'K7QX');
    await tester.pump();
    await tester.tap(button('Beitreten'));
    await tester.tap(button('Beitreten'));
    expect(app.link.types, ['create', 'create', 'join']);

    // Die Antwort kann schon vor dem zweiten Tipp da sein, während noch die Startseite zu sehen ist
    app.receive({'type': 'joined', 'code': 'K7QX', 'secret': 'geheim'});
    await tester.tap(button('Beitreten'));
    expect(app.link.types, ['create', 'create', 'join']);
  });

  testWidgets('Anderswo weitergespielt: Hinweis statt eingefrorener Ansicht, zurückholen nur auf Wunsch', (tester) async {
    const session = '{"code":"ABCD","secret":"geheim"}';
    final storage = MemoryStorage()..values['werwolf.session'] = session;
    final app = await pumpApp(tester, storage: storage);
    app.receive({'type': 'joined', 'code': 'ABCD', 'secret': 'geheim'});
    app.show(loadFixtures()['buzzer_host_pressed']!);
    app.receive({'type': 'replaced'});
    await tester.pumpAndSettle();
    expect(find.text('Du spielst woanders weiter'), findsOneWidget);
    expect(app.device.screen.last, isFalse);

    // Ein neuer Verbindungsaufbau nimmt dem anderen Gerät den Platz nicht weg
    final sent = app.link.sent.length;
    app.link.onOpen();
    expect(app.link.sent, hasLength(sent));

    await tap(tester, button('Hier weiterspielen'));
    expect(app.link.sent.last, {'type': 'rejoin', 'code': 'ABCD', 'secret': 'geheim', 'language': 'de'});

    app.receive({'type': 'replaced'});
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    await tap(tester, button('Zur Startseite'));
    expect(button('Neuen Raum erstellen'), findsOneWidget);
    // Der andere Tab im selben Browser braucht die Anmeldung noch
    expect(storage.values['werwolf.session'], session);
    expect(app.link.types, isNot(contains('leave')));
  });

  testWidgets('Anderswo weitergespielt: „Meine Daten löschen“ führt zur Startseite', (tester) async {
    final storage = MemoryStorage()..values['werwolf.session'] = '{"code":"ABCD","secret":"geheim"}';
    final app = await pumpApp(tester, storage: storage);
    app.receive({'type': 'replaced'});
    await tester.pumpAndSettle();
    await tap(tester, find.text('Meine Daten löschen'));
    await tap(tester, button('Ja, löschen'));
    expect(button('Neuen Raum erstellen'), findsOneWidget);
    expect(app.link.types, ['rejoin']);
  });

  testWidgets('Meine Daten löschen räumt alles weg', (tester) async {
    final storage = MemoryStorage()
      ..values['werwolf.name'] = '"Anna"'
      ..values['werwolf.session'] = '{"code":"ABCD","secret":"geheim"}'
      ..values['arynta.local'] = '{"playerCount":4}'
      ..values['arynta.localPlayed'] = '{"words":["Hund"]}';
    final app = await pumpApp(tester, storage: storage);
    await tap(tester, find.text('Meine Daten löschen'));
    await tap(tester, button('Ja, löschen'));
    expect(app.link.types.last, 'leave');
    expect(storage.values, isEmpty);
    expect(app.controller.nameInput.text, isEmpty);
  });

  testWidgets('Impressum und Datenschutz', (tester) async {
    await pumpApp(tester, size: const Size(320, 640));
    await tap(tester, find.text('Impressum'));
    expect(find.byType(ImpressumScreen), findsOneWidget);
    expect(find.text('Angaben zum Betreiber'), findsOneWidget);
    expect(tester.takeException(), isNull);
    await tap(tester, find.text('Zurück zum Spiel'));
    expect(find.byType(ImpressumScreen), findsNothing);

    await tap(tester, find.text('Datenschutz'));
    expect(find.byType(DatenschutzScreen), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  group('Lokal', () {
    Future<LocalController> open(WidgetTester tester, {MemoryStorage? storage}) async {
      final app = await pumpApp(tester, size: const Size(320, 640), storage: storage);
      await tap(tester, find.text('Lokal'));
      expect(app.link.sent, isEmpty);
      return app.controller.local!;
    }

    testWidgets('Einrichtung übernimmt, was die alte Webseite gespeichert hat', (tester) async {
      final storage = MemoryStorage()
        ..values['arynta.local'] =
            '{"game":"TABU","playerCount":99,"names":["Anna"],"roles":["HEXE","QUATSCH"],'
            '"categories":[],"autoTeams":false,"teams":[1,7,null],"teamCount":2,"werewolfCount":null}';
      final local = await open(tester, storage: storage);
      expect(local.setup.playerCount, 20);
      expect(local.setup.roles, ['HEXE']);
      expect(local.setup.categories, isNotEmpty);
      expect(local.setup.teams, [1, null, null]);
      expect(find.text('Anna'), findsWidgets);
      expect(find.text('17 Spieler haben noch kein Team.'), findsNothing);
      expect(find.text('19 Spieler haben noch kein Team.'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('Gespielte Wörter bleiben nach dem Neuladen gemerkt', (tester) async {
      final animals = gameData.categories.firstWhere((c) => c.id == 'animals').words;
      final storage = MemoryStorage()
        ..values['arynta.local'] = '{"game":"IMPOSTOR","playerCount":3,"categories":["animals"]}'
        ..values['arynta.localPlayed'] = jsonEncode({'words': animals.skip(2).toList(), 'questions': 'kaputt'});

      final first = (await open(tester, storage: storage))..startRound();
      final firstWord = first.impostor!.word;
      await tester.pumpWidget(const SizedBox());
      final second = (await open(tester, storage: storage))..startRound();
      expect({firstWord, second.impostor!.word}, animals.take(2).toSet());
    });

    testWidgets('Minecraft ist wählbar, aber anfangs nicht angehakt, Promis schon', (tester) async {
      final local = await open(tester);
      expect(gameData.categoryIds, contains('minecraft'));
      expect(local.setup.categories, isNot(contains('minecraft')));
      expect(local.setup.categories, contains('celebrities'));
      expect(local.setup.categories, isNot(contains('valorant')));
      expect(local.setup.categories, hasLength(gameData.categoryIds.length - 2));
    });

    testWidgets('Minecraft-Wörter zeigen ein Bild auf der Karte, andere nicht', (tester) async {
      Future<Finder> card(String word) async {
        await tester.pumpWidget(
          MaterialApp(
            home: ImpostorCardContent(isImpostor: false, word: word, category: null, fellowImpostors: const []),
          ),
        );
        return find.byWidgetPredicate((w) => w is Image && w.image is AssetImage);
      }

      expect(gameData.wordIcon('Diamantschwert'), 'assets/game/minecraft/diamond_sword.png');
      expect(await card('Diamantschwert'), findsOneWidget);
      expect(await card('Hund'), findsNothing);
    });

    testWidgets('Stufen für das Impostor-Wort gibt es nur bei Doppelgänger, anfangs sehr nah', (tester) async {
      final local = await open(tester);
      Finder box(String label) => find.byWidgetPredicate((w) => w is AppCheck && w.label == label);
      expect(box(texts.distancePair), findsNothing);
      await tap(tester, find.byKey(const ValueKey(GameType.doppelgaenger)));
      expect(tester.widget<AppCheck>(box(texts.distancePair)).value, isTrue);
      expect(tester.widget<AppCheck>(box(texts.distanceAny)).value, isFalse);
      await tap(tester, box(texts.distanceAny));
      expect(local.setup.impostorWordDistance, ImpostorWordDistance.any);
      expect(tester.widget<AppCheck>(box(texts.distancePair)).value, isFalse);
    });

    testWidgets('Tabu: Kategorien wählbar, Valorant anfangs aus', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.tabu)));
      final valorant = find.byWidgetPredicate((w) => w is AppCheck && w.label == 'Valorant');
      expect(valorant, findsOneWidget);
      expect(tester.widget<AppCheck>(valorant).value, isFalse);
      await tap(tester, valorant);
      expect(local.setup.tabuCategories, contains('valorant'));
    });

    testWidgets('doppelte Namen sperren den Start', (tester) async {
      await open(tester);
      final fields = find.byType(TextField);
      await tester.ensureVisible(fields.at(0));
      await tester.enterText(fields.at(0), 'Anna');
      await tester.enterText(fields.at(1), 'anna');
      await tester.pumpAndSettle();
      expect(find.text('Der Name „anna“ kommt doppelt vor.'), findsOneWidget);
      expect(tester.widget<AppButton>(button('Karten verteilen')).onPressed, isNull);
    });

    testWidgets('Impostor: Karten reihum, dann auflösen', (tester) async {
      final local = await open(tester);
      await tap(tester, button('Karten verteilen'));
      final figures = <ImageProvider>{};
      for (var seat = 1; seat <= 5; seat++) {
        // Ohne Zwischenschirm liegt sofort die nächste Karte da
        expect(find.byType(ImpostorCard), findsOneWidget);
        expect(find.text('Spieler $seat'), findsOneWidget);
        figures.add(
          tester.widget<Image>(find.descendant(of: find.byType(ImpostorCard), matching: find.byType(Image))).image,
        );
        // Jeder bekommt die Karte zugedeckt, auch wenn der Vorige sie gerade offen hatte
        expect(find.byType(ImpostorCardContent), findsNothing);
        expect(button('Weitergeben'), findsNothing);
        final lift = await tester.startGesture(tester.getCenter(find.byType(ImpostorCard)));
        // Kurzes Anheben zeigt das Wort noch nicht, also zählt es nicht
        await lift.moveBy(const Offset(0, -40));
        await tester.pump();
        expect(button('Weitergeben'), findsNothing);
        // Etwa halb hoch reicht, ganz nach oben muss niemand
        await lift.moveBy(const Offset(0, -120));
        await tester.pump();
        expect(find.byType(ImpostorCardContent), findsOneWidget);
        expect(button('Weitergeben'), findsOneWidget);
        expect(tester.takeException(), isNull);
        await lift.up();
        await tester.pumpAndSettle();
        expect(find.byType(ImpostorCardContent), findsNothing);
        await tap(tester, button('Weitergeben'));
      }
      expect(figures, hasLength(5));
      expect(find.text('Alle kennen ihr Wort'), findsOneWidget);
      await tap(tester, button('Auflösen'));
      await tap(tester, button('Ja, auflösen'));
      expect(find.text(local.impostor!.word, findRichText: true), findsNothing);
      expect(find.textContaining(local.impostor!.word, findRichText: true), findsOneWidget);
    });

    testWidgets('Impostor: alle wählbar, „sehen sich“ erst ab zwei und abschaltbar', (tester) async {
      final local = await open(tester);
      AppCheck seeEachOther() => tester.widget<AppCheck>(
        find.byWidgetPredicate((w) => w is AppCheck && w.label == 'Impostor sehen sich'),
      );
      expect(seeEachOther().onChanged, isNull);

      local.changeImpostorCount(99);
      await tester.pumpAndSettle();
      expect(local.setup.impostorCount, 5);
      await tap(tester, find.text('Impostor sehen sich'));
      expect(local.setup.impostorsSeeEachOther, isFalse);

      await tap(tester, button('Karten verteilen'));
      final lift = await tester.startGesture(tester.getCenter(find.byType(ImpostorCard)));
      await lift.moveBy(const Offset(0, -200));
      await tester.pump();
      final card = tester.widget<ImpostorCardContent>(find.byType(ImpostorCardContent));
      expect(card.isImpostor, isTrue);
      expect(card.fellowImpostors, isEmpty);
      await lift.up();
      await tester.pumpAndSettle();
    });

    testWidgets('Doppelgänger: niemand sieht „Impostor“ auf seiner Karte', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.doppelgaenger)));
      expect(find.text('Impostor sieht die Kategorie'), findsNothing);
      await tap(tester, button('Karten verteilen'));
      final deal = local.impostor!;
      expect(deal.impostorWord, isNotNull);
      for (var seat = 0; seat < local.players.length; seat++) {
        final lift = await tester.startGesture(tester.getCenter(find.byType(ImpostorCard)));
        await lift.moveBy(const Offset(0, -200));
        await tester.pump();
        final card = tester.widget<ImpostorCardContent>(find.byType(ImpostorCardContent));
        expect(card.isImpostor, isFalse);
        expect(card.word, deal.wordFor(seat));
        await lift.up();
        await tester.pumpAndSettle();
        await tap(tester, button('Weitergeben'));
      }
      expect(find.text('DOPPELGÄNGER'), findsOneWidget);
      await tap(tester, button('Auflösen'));
      await tap(tester, button('Ja, auflösen'));
      expect(find.text('DOPPELGÄNGER'), findsOneWidget);
      expect(find.text('Das Wort der Impostor war'), findsOneWidget);
    });

    for (final (device, size, besideHeading) in [
      ('Handy', const Size(383, 717), true),
      ('Desktop', const Size(1000, 800), false),
    ]) {
      testWidgets('Karte ($device): Flagge neben der Überschrift nur auf dem Handy', (tester) async {
        await pumpApp(tester, size: size);
        await tap(tester, find.text('Lokal'));
        await tap(tester, button('Karten verteilen'));
        final heading = tester.getRect(find.text('KARTE 1 VON 5'));
        final flag = tester.getRect(find.byKey(const ValueKey('language')));
        expect(flag.top < heading.center.dy && heading.center.dy < flag.bottom, besideHeading);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('Werwolf: Übersicht erst nach Rückfrage', (tester) async {
      await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.werwolf)));
      await tap(tester, button('Karten verteilen'));
      for (var seat = 1; seat <= 5; seat++) {
        await tap(tester, button('Ich bin Spieler $seat, Karte zeigen'));
        expect(tester.takeException(), isNull);
        await tap(tester, buttonStarting('Verstecken'));
      }
      await tap(tester, button('Spielleitung: alle Rollen zeigen'));
      expect(find.byType(RoleOverview), findsNothing);
      await tap(tester, button('Ja, zeigen'));
      expect(find.byType(RoleOverview), findsOneWidget);
    });

    for (final players in [2, 3]) {
      testWidgets('Wavelength zu $players: Ziel und Zeiger bleiben bis zur Auflösung geheim', (tester) async {
        final storage = MemoryStorage()
          ..values['arynta.local'] = '{"game":"WAVELENGTH","playerCount":$players,"cluesPerPlayer":1}';
        final local = await open(tester, storage: storage);
        WavelengthDial dial() => tester.widget<WavelengthDial>(find.byType(WavelengthDial));
        expect(local.setup.playerCount, players);
        await tap(tester, button("Los geht's"));

        for (var round = 1; round <= players; round++) {
          final giver = local.dial!.clueGiver;
          expect(find.byType(WavelengthDial), findsNothing);
          await tap(tester, button('Ich bin Spieler ${giver + 1}, Skala zeigen'));
          expect(dial().target, local.dial!.target);
          await tap(tester, button('Abgeben und weitergeben'));
          expect(local.stage, Stage.dialClue, reason: 'ohne Hinweis geht es nicht weiter');
          await tester.enterText(find.byType(EditableText), 'Kaffee');
          await tap(tester, button('Abgeben und weitergeben'));

          for (var guesser = 1; guesser < players; guesser++) {
            expect(find.byType(WavelengthDial), findsNothing, reason: 'erst das Handy weitergeben');
            await tap(tester, buttonStarting('Ich bin'));
            expect(dial().target, isNull);
            expect(dial().clue, 'Kaffee');
            expect(dial().pointers.single.position, 50, reason: 'der Zeiger des Vorgängers ist weg');
            await tester.tapAt(tester.getRect(find.byType(Slider)).centerLeft + const Offset(30, 0));
            await tester.pumpAndSettle();
            await tap(tester, button('Tipp abgeben und weitergeben'));
          }
          expect(dial().target, local.dial!.target);
          expect(dial().pointers, hasLength(players - 1));
          expect(dial().pointers.map((p) => p.mark.initial), [
            for (var seat = 1; seat <= players; seat++)
              if (seat != giver + 1) 'S$seat',
          ]);
          expect(tester.takeException(), isNull);
          if (round < players) await tap(tester, button('Nächster Hinweis'));
        }
        expect(local.stage, Stage.dialOver);
        await tap(tester, button('Nochmal spielen'));
        expect(local.stage, Stage.dialPass);
        expect(local.dial!.scores, everyElement(0));
      });
    }

    testWidgets('Wavelength: Spiel abbrechen geht beim Hinweis und beim Tippen, nach Rückfrage', (tester) async {
      final storage = MemoryStorage()..values['arynta.local'] = '{"game":"WAVELENGTH","playerCount":2}';
      final local = await open(tester, storage: storage);
      Future<void> cancelFrom(Stage stage) async {
        expect(local.stage, stage);
        await tap(tester, button('Spiel abbrechen'));
        expect(local.stage, stage, reason: 'erst nach der Rückfrage');
        await tap(tester, button('Ja, abbrechen'));
        expect(local.stage, Stage.setup);
      }

      await tap(tester, button("Los geht's"));
      await tap(tester, buttonStarting('Ich bin'));
      await tester.enterText(find.byType(EditableText), 'Kaffee');
      await cancelFrom(Stage.dialClue);

      await tap(tester, button("Los geht's"));
      await tap(tester, buttonStarting('Ich bin'));
      expect(local.answerInput.text, isEmpty, reason: 'der alte Hinweis ist weg');
      await tester.enterText(find.byType(EditableText), 'Tee');
      await tap(tester, button('Abgeben und weitergeben'));
      await tap(tester, buttonStarting('Ich bin'));
      await cancelFrom(Stage.dialGuess);
    });

    testWidgets('Zu zweit geht nur Wavelength: Beim Wechsel kommen wieder genug Plätze dazu', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.wavelength)));
      local.changePlayers(-10);
      expect(local.setup.playerCount, 2);
      await tap(tester, find.byKey(const ValueKey(GameType.impostor)));
      expect(local.setup.playerCount, 3);
    });

    testWidgets('Tabu: Punkte zählen, Zeit läuft ab', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.tabu)));
      await tap(tester, button('Karten verteilen'));
      await tester.ensureVisible(button('Uhr starten (60 s)'));
      await tester.pumpAndSettle();
      await tester.tap(button('Uhr starten (60 s)'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.byType(ForbiddenCard), findsOneWidget);
      await tester.tap(button('Richtig'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(local.match!.scores, [1, 0]);
      expect(tester.takeException(), isNull);

      local.tick(DateTime.now().add(const Duration(seconds: 61)));
      await tester.pumpAndSettle();
      expect(find.text('Team Blau ist dran'), findsOneWidget);
      expect(find.text('Letzter Zug'), findsOneWidget);
    });

    testWidgets('Tabu: Ein Doppeltipp auf „Richtig“ zählt nur einmal', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.tabu)));
      await tap(tester, button('Karten verteilen'));
      await tap(tester, button('Uhr starten (60 s)'));
      await tester.tap(button('Richtig'));
      await tester.pump(const Duration(milliseconds: 150));
      await tester.tap(button('Richtig'));
      await tester.pump(const Duration(seconds: 1));
      expect(local.match!.scores, [1, 0]);
      await tester.tap(button('Richtig'));
      await tester.pump(const Duration(milliseconds: 300));
      expect(local.match!.scores, [2, 0]);
    });

    testWidgets('Tabu: laufender Zug lässt sich nach Rückfrage abbrechen', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.tabu)));
      await tap(tester, button('Karten verteilen'));
      await tap(tester, button('Uhr starten (60 s)'));
      await tap(tester, button('Richtig'));

      await tap(tester, button('Zug abbrechen'));
      expect(local.stage, Stage.tabuTurn);
      await tap(tester, button('Ja, abbrechen'));
      expect(local.match!.scores, [0, 0]);
      expect(local.deadline, isNull);
      expect(find.text('Team Rot ist dran'), findsOneWidget);
      expect(button('Uhr starten (60 s)'), findsOneWidget);
    });

    testWidgets('Quiz-Duell allein: ein Tipp löst sofort auf', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.quizDuel)));
      while (local.setup.playerCount > 1) {
        await tap(tester, find.bySemanticsLabel('Spieler verringern'));
      }
      while (local.setup.quizQuestionCount > 5) {
        await tap(tester, find.bySemanticsLabel('Fragen verringern'));
      }
      await tap(tester, button('Los geht\'s'));
      for (var question = 1; question <= 5; question++) {
        final asked = local.quiz!.question;
        expect(find.text(asked.explanation), findsNothing);
        await tap(tester, find.text(asked.answer));
        expect(find.text(asked.explanation), findsOneWidget);
        expect(tester.takeException(), isNull);
        if (question < 5) await tap(tester, button('Nächste Frage'));
      }
      expect(find.text('5 von 5 richtig'), findsOneWidget);

      await tap(tester, button('Einstellungen ändern'));
      await tap(tester, find.byKey(const ValueKey(GameType.impostor)));
      expect(local.setup.playerCount, 3);
    });

    testWidgets('Quiz-Duell: die Flagge übersetzt die laufende Frage', (tester) async {
      addTearDown(() => appLanguage = Language.de);
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.quizDuel)));
      while (local.setup.playerCount > 1) {
        await tap(tester, find.bySemanticsLabel('Spieler verringern'));
      }
      await tap(tester, button('Los geht\'s'));
      final german = local.quiz!.question;
      expect(find.text(german.question), findsOneWidget);

      await tap(tester, find.byKey(const ValueKey('language')));
      final english = local.quiz!.question;
      expect(english.question, isNot(german.question));
      expect(find.text(english.question), findsOneWidget);
      expect(find.text(german.question), findsNothing);

      await tap(tester, find.text(english.answer));
      expect(local.quiz!.scores, [1]);
      expect(find.text(english.explanation), findsOneWidget);
    });

    testWidgets('Quiz-Duell zu zweit: erst nach beiden wird aufgelöst', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.quizDuel)));
      while (local.setup.playerCount > 2) {
        await tap(tester, find.bySemanticsLabel('Spieler verringern'));
      }
      await tap(tester, button('Los geht\'s'));
      final match = local.quiz!;
      final wrong = match.choices.firstWhere((c) => c.id != match.correctId);
      for (final (seat, text) in [(1, match.question.answer), (2, wrong.text)]) {
        await tap(tester, button('Ich bin Spieler $seat, Frage zeigen'));
        await tap(tester, find.text(text));
        await tap(tester, button('Tipp abgeben und weitergeben'));
        expect(tester.takeException(), isNull);
      }
      expect(match.scores, [1, 0]);
      expect(find.text('Richtige Antwort · Getippt: Spieler 1'), findsOneWidget);
      expect(find.text(match.question.explanation), findsOneWidget);
    });

    testWidgets('Nobody is Perfect: ein ganzes Spiel', (tester) async {
      final local = await open(tester);
      await tap(tester, find.byKey(const ValueKey(GameType.nobodyIsPerfect)));
      while (local.setup.playerCount > 3) {
        await tap(tester, find.bySemanticsLabel('Spieler verringern'));
      }
      while (local.setup.questionCount > 3) {
        await tap(tester, find.bySemanticsLabel('Fragen verringern'));
      }
      await tap(tester, button('Los geht\'s'));
      for (var question = 1; question <= 3; question++) {
        for (var seat = 1; seat <= 3; seat++) {
          await tap(tester, button('Ich bin Spieler $seat, Frage zeigen'));
          await tester.enterText(find.byType(TextField), 'Lüge $seat');
          await tap(tester, button('Abgeben und weitergeben'));
        }
        for (var seat = 1; seat <= 3; seat++) {
          await tap(tester, button('Ich bin Spieler $seat, Antworten zeigen'));
          final right = local.fib!.choices.firstWhere((c) => c.author == null);
          await tap(tester, find.text(right.text));
          await tap(tester, button('Tipp abgeben und weitergeben'));
          expect(tester.takeException(), isNull);
        }
        if (question < 3) await tap(tester, button('Nächste Frage'));
      }
      expect(find.text('Gleichstand: Spieler 1 und Spieler 2 und Spieler 3'), findsOneWidget);
      expect(find.text('Mit 3 Punkten.'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
