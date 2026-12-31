// Regeln des lokalen Modus.
import 'package:arynta/data/repositories/game_data.dart';
import 'package:arynta/domain/rules/local_games.dart';
import 'package:arynta/domain/models/models.dart';
import 'package:arynta/l10n/l10n.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../helpers/support.dart';

/// Immer gleiche Zufallsfolge, damit Tests wiederholbar sind.
Random seeded(int seed) {
  var state = seed;
  return () {
    state = (state * 1103515245 + 12345) % 2147483648;
    return state / 2147483648;
  };
}

int count(List<String> ids, String id) => ids.where((x) => x == id).length;

void main() {
  setUpAll(loadGameData);

  group('Quiz-Duell', () {
    test('zieht nur aus den gewählten Kategorien und wiederholt erst, wenn alle dran waren', () {
      final used = <String>[];
      final random = seeded(3);
      final space = {for (final q in gameData.quizCategories.firstWhere((c) => c.id == 'space').questions) q.question};
      final first = [for (final id in pickQuizQuestions(['space'], space.length - 5, used, random)) gameData.quizQuestion(id).question];
      final second = [for (final id in pickQuizQuestions(['space'], 10, used, random)) gameData.quizQuestion(id).question];
      expect(space.containsAll([...first, ...second]), isTrue);
      expect({...first, ...second}, space);
      expect(second.toSet(), hasLength(10));
    });

    test('mischt vier Antworten und gibt für die richtige einen Punkt', () {
      final random = seeded(4);
      final match = QuizDuelMatch(2, pickQuizQuestions(['rivers'], 5, [], random), random);
      expect([for (final c in match.choices) c.id], ['A', 'B', 'C', 'D']);
      expect({for (final c in match.choices) c.text}, {match.question.answer, ...match.question.wrong});

      match.guesses[0] = match.correctId;
      match.guesses[1] = match.choices.firstWhere((c) => c.id != match.correctId).id;
      revealQuizQuestion(match);
      expect(match.scores, [1, 0]);

      nextQuizQuestion(match, random);
      expect(match.guesses, [null, null]);
    });

    test('Sprachwechsel übersetzt Frage und Antworten, die Buchstaben bleiben', () {
      addTearDown(() => appLanguage = Language.de);
      final random = seeded(5);
      final used = <String>[];
      final match = QuizDuelMatch(1, pickQuizQuestions(['rivers'], 5, used, random), random);
      final german = match.question;
      final germanChoices = match.choices;
      final correctId = match.correctId;

      appLanguage = Language.en;
      final english = match.question;
      expect(english.question, isNot(german.question));
      expect(match.correctId, correctId);
      for (final (place, choice) in match.choices.indexed) {
        expect(choice.id, germanChoices[place].id);
        expect(english.answers.indexOf(choice.text), german.answers.indexOf(germanChoices[place].text));
      }

      final next = pickQuizQuestions(['rivers'], 5, used, random);
      expect(match.questions.toSet().intersection(next.toSet()), isEmpty);
    });

    test('jede Kategorie hat in beiden Sprachen gleich viele vollständige Fragen', () {
      final german = gameDataByLanguage[Language.de]!.quizCategories;
      final english = gameDataByLanguage[Language.en]!.quizCategories;
      expect([for (final c in english) c.id], [for (final c in german) c.id]);
      for (var i = 0; i < german.length; i++) {
        expect(english[i].questions, hasLength(german[i].questions.length));
        for (final q in [...german[i].questions, ...english[i].questions]) {
          expect({q.answer, ...q.wrong}, hasLength(4), reason: q.question);
        }
      }
    });
  });

  group('Wavelength', () {
    WavelengthMatch match(int players, {int clues = 1}) {
      final random = seeded(3);
      return WavelengthMatch(players, pickOppositePairs(players * clues, [], random), random);
    }

    /// Alle Ratenden tippen im genannten Abstand zum Ziel, der Reihe nach.
    void play(WavelengthMatch match, List<int> distances) {
      expect(submitClue(match, 'Kaffee'), isNull);
      for (final distance in distances) {
        final target = match.target;
        match.tips[match.nextGuesser!] = target >= distance ? target - distance : target + distance;
      }
      expect(match.nextGuesser, isNull);
      revealTarget(match);
    }

    test('Punkte nach Abstand, wie im Backend', () {
      for (final (distance, points) in [(0, 4), (3, 4), (4, 3), (9, 3), (10, 2), (15, 2), (16, 0), (50, 0)]) {
        final m = match(3);
        play(m, [distance, distance]);
        expect(m.scores, everyElement(points), reason: 'Abstand $distance');
      }
    });

    test('Hinweisgeber bekommt den gerundeten Durchschnitt', () {
      for (final (distances, average) in [([0, 9], 4), ([0, 50, 50], 1)]) {
        final m = match(distances.length + 1);
        play(m, distances);
        expect(m.scores[m.clueGiver], average);
      }
    });

    test('Zu zweit punktet nur, wer rät', () {
      final m = match(2);
      final first = m.clueGiver;
      play(m, [0]);
      expect(m.scores[first], 0);
      expect(m.scores[1 - first], 4);
    });

    test('Getippt wird ab dem Platz nach dem Hinweisgeber, reihum', () {
      final m = match(4);
      final seats = <int>[];
      while (m.nextGuesser != null) {
        seats.add(m.nextGuesser!);
        m.tips[m.nextGuesser!] = 50;
      }
      expect(seats, [for (var step = 1; step < 4; step++) (m.clueGiver + step) % 4]);
    });

    test('Jeder gibt gleich viele Hinweise, die nächste Runde startet leer', () {
      final m = match(3, clues: 2);
      final random = seeded(4);
      final givers = <int>[];
      while (true) {
        givers.add(m.clueGiver);
        play(m, [0, 0]);
        if (isLastClue(m)) break;
        nextClue(m, random);
        expect(m.clue, isNull);
        expect(m.tips, everyElement(isNull));
        expect(m.gained, everyElement(0));
        expect(m.target, inInclusiveRange(0, 100));
      }
      expect(givers..sort(), [0, 0, 1, 1, 2, 2]);
      expect(m.scores, everyElement(24));
    });

    test('Leerer Hinweis zählt nicht', () {
      final m = match(2);
      expect(submitClue(m, ' \u{200B} '), isNotNull);
      expect(m.clue, isNull);
    });

    test('Gegensätze wiederholen sich erst, wenn alle dran waren', () {
      final used = <String>[];
      final random = seeded(5);
      final all = gameData.oppositePairs.length;
      final first = pickOppositePairs(all - 2, used, random).map((p) => p.left).toSet();
      final second = pickOppositePairs(5, used, random).map((p) => p.left).toList();
      expect(second.take(2).where(first.contains), isEmpty);
      expect(second.toSet(), hasLength(5));
      expect(used, second);
    });
  });

  group('Namen', () {
    test('füllt leere Felder mit Spieler-Nummern', () {
      expect(playerNames(4, ['Anna', '  ', '', 'Ben']), ['Anna', 'Spieler 2', 'Spieler 3', 'Ben']);
      expect(playerNames(2, []), ['Spieler 1', 'Spieler 2']);
    });

    test('entfernt unsichtbare Zeichen', () {
      expect(cleanName('Rich​ard'), 'Richard');
      expect(cleanName('  Ri \t chard '), 'Ri chard');
    });

    test('lässt zusammengesetzte Emojis ganz', () {
      const family = '\u{1F469}\u200D\u{1F467}';
      expect(cleanName('Anna $family'), 'Anna $family');
      expect(cleanName('\u2764\uFE0F'), '\u2764\uFE0F');
      expect(cleanName('An\u200Dna\uFE0F'), 'Anna');
      expect(duplicateName([family, '\u{1F469}\u{1F467}']), isNotNull);
    });

    test('findet doppelte Namen ohne Groß- und Kleinschreibung', () {
      expect(duplicateName(['Anna', 'Ben', 'anna']), 'anna');
      expect(duplicateName(['Anna', 'Ben']), isNull);
    });
  });

  group('Werwolf', () {
    test('verteilt Werwölfe automatisch nach Spielerzahl', () {
      expect([4, 7, 8, 12].map(autoWerewolves), [1, 1, 2, 3]);
    });

    test('gibt jedem genau eine Karte, Rest Dorfbewohner', () {
      final deal = dealWerwolf(8, null, [seer], seeded(1));
      final ids = [for (final r in deal.perPlayer) r.id];
      expect(ids, hasLength(8));
      expect(count(ids, werewolf), 2);
      expect(count(ids, seer), 1);
      expect(count(ids, villager), 5);
      expect(deal.leftover, isEmpty);
    });

    test('blockiert zu viele Rollen', () {
      expect(
        werwolfProblem(4, 2, [seer, 'HEXE', 'JAEGER']),
        'Zu viele Rollen: 5 Rollen für 4 Spieler. Nimm Rollen raus oder weniger Werwölfe.',
      );
      expect(werwolfProblem(3, null, []), 'Es werden mindestens 4 Spieler gebraucht.');
      expect(() => dealWerwolf(4, 2, [seer, 'HEXE', 'JAEGER'], seeded(1)), throwsStateError);
    });

    test('legt mit Dieb zwei Karten zur Seite', () {
      final deal = dealWerwolf(5, null, [thief], seeded(3));
      expect(deal.perPlayer, hasLength(5));
      expect(deal.leftover, hasLength(2));
    });

    test('Rudel kennt sich, Günstling kennt das Rudel, aber nicht umgekehrt', () {
      final names = ['A', 'B', 'C', 'D', 'E', 'F'];
      for (var seed = 0; seed < 20; seed++) {
        final deal = dealWerwolf(6, 1, ['URWOLF', 'GUENSTLING'], seeded(seed));
        for (var i = 0; i < deal.perPlayer.length; i++) {
          final role = deal.perPlayer[i];
          final known = knownWolves(deal, names, i);
          if (role.id == 'GUENSTLING') {
            expect(known, hasLength(2));
          } else if (role.wolfPack) {
            expect(known, hasLength(1));
          } else {
            expect(known, isEmpty);
          }
        }
      }
    });

    test('sortiert die Rollenauswahl wie die Rollenliste', () {
      expect(normalizeRoles(['JAEGER', 'QUATSCH', 'HEXE']), ['HEXE', 'JAEGER']);
    });

    test('jede Sonderrolle hat Namen, Text und ein bekanntes Team', () {
      expect(gameData.specialRoles, hasLength(19));
      for (final role in gameData.specialRoles) {
        expect(role.name, isNotEmpty);
        expect(role.description, isNotEmpty);
        expect(gameData.teamNames, contains(role.team));
      }
    });
  });

  group('Impostor', () {
    test('braucht für jeden Impostor einen Mitspieler', () {
      expect(impostorProblem(3, 1), isNull);
      expect(impostorProblem(2, 1), 'Für Impostor braucht es mindestens 3 Mitspieler.');
      expect(impostorProblem(5, 6), 'Für 6 Impostor braucht es mindestens 6 Mitspieler.');
      expect(impostorProblem(5, 5), isNull);
      expect(impostorProblem(20, maxImpostorsOverall + 1), isNotNull);
    });

    test('alle können Impostor sein, der Startspieler kommt dann aus allen', () {
      final options = ImpostorOptions(impostorCount: 5, randomStartPlayer: true, categories: gameData.categoryIds);
      final deal = dealImpostor(5, options, [], seeded(1));
      expect(deal.impostors, [0, 1, 2, 3, 4]);
      expect(deal.startPlayer, isIn(deal.impostors));
    });

    // Käme der Startspieler nur aus der Crew, wüssten alle: Wer anfängt, ist kein Impostor.
    for (final wordPairs in [false, true]) {
      test('lost die gewünschte Zahl Impostor und einen Startspieler aus allen (Wortpaare: $wordPairs)', () {
        var impostorStarted = false;
        for (var seed = 0; seed < 50; seed++) {
          final options = ImpostorOptions(
            impostorCount: 2,
            randomStartPlayer: true,
            categories: gameData.categoryIds,
            wordPairs: wordPairs,
          );
          final deal = dealImpostor(6, options, [], seeded(seed));
          expect(deal.impostors.toSet(), hasLength(2));
          expect(deal.startPlayer, isNotNull);
          impostorStarted |= deal.impostors.contains(deal.startPlayer);
        }
        expect(impostorStarted, isTrue, reason: 'Auch ein Impostor muss mal anfangen');
      });
    }

    test('lost keinen Startspieler, wenn ausgeschaltet', () {
      final options = ImpostorOptions(impostorCount: 1, randomStartPlayer: false, categories: gameData.categoryIds);
      expect(dealImpostor(3, options, [], seeded(1)).startPlayer, isNull);
    });

    test('Doppelgänger: Impostor bekommen das andere Wort des Paares und wissen nichts davon', () {
      final options = ImpostorOptions(
        impostorCount: 1,
        randomStartPlayer: true,
        categories: gameData.categoryIds,
        wordPairs: true,
      );
      final deal = dealImpostor(4, options, [], seeded(3));
      final impostorWord = deal.impostorWord!;
      expect(impostorWord, isNot(deal.word));
      for (var seat = 0; seat < 4; seat++) {
        expect(deal.knowsIsImpostor(seat), isFalse);
        expect(deal.wordFor(seat), deal.impostors.contains(seat) ? impostorWord : deal.word);
      }
    });

    test('Doppelgänger: jedes Wort eines Paares kann das der Crew sein', () {
      final animals = gameData.categories.firstWhere((c) => c.id == 'animals');
      final random = seeded(11);
      final crewWords = {for (var i = 0; i < 40; i++) pickPair(['animals'], [], random).word};
      expect(crewWords.intersection({for (final (_, second) in animals.pairs) second}), isNotEmpty);
      expect(crewWords.intersection({for (final (first, _) in animals.pairs) first}), isNotEmpty);
    });

    group('Doppelgänger: wie nah das Impostor-Wort liegt', () {
      Set<String> pool(String id) {
        final c = gameData.categories.firstWhere((c) => c.id == id);
        return {...c.words, for (final (a, b) in c.pairs) ...[a, b]};
      }

      late final places = pool('places');
      late final ticked = {...places, ...pool('food')};
      String? partnerOf(String word) => gameData.categories
          .expand((c) => c.pairs)
          .map((p) => p.$1 == word ? p.$2 : (p.$2 == word ? p.$1 : null))
          .nonNulls
          .firstOrNull;
      List<ImpostorDeal> deals(ImpostorWordDistance distance) => [
        for (var seed = 0; seed < 3000; seed++)
          dealImpostor(
            3,
            ImpostorOptions(
              impostorCount: 1,
              randomStartPlayer: true,
              categories: const ['places', 'food'],
              wordPairs: true,
              impostorWordDistance: distance,
            ),
            [],
            seeded(seed),
          ),
      ];

      test('sehr nah: immer das Gegenstück', () {
        for (final deal in deals(ImpostorWordDistance.pair)) {
          expect(deal.impostorWord, partnerOf(deal.word));
        }
      });

      test('mittel: irgendein Wort derselben Kategorie, auch das Gegenstück', () {
        var partner = 0, other = 0;
        for (final deal in deals(ImpostorWordDistance.category).where((d) => places.contains(d.word))) {
          expect(places, contains(deal.impostorWord));
          expect(deal.impostorWord, isNot(deal.word));
          deal.impostorWord == partnerOf(deal.word) ? partner++ : other++;
        }
        expect(other, greaterThan(0));
        expect(partner, greaterThan(0), reason: 'das Gegenstück soll möglich sein');
      });

      test('weit weg: irgendein Wort der angehakten Kategorien', () {
        var otherCategory = 0;
        for (final deal in deals(ImpostorWordDistance.any)) {
          expect(ticked, contains(deal.impostorWord));
          expect(deal.impostorWord, isNot(deal.word));
          if (places.contains(deal.word) != places.contains(deal.impostorWord)) otherCategory++;
        }
        expect(otherCategory, greaterThan(0));
      });

      test('zufällig: jede Runde eine der drei Stufen', () {
        var partner = 0, sameCategory = 0, otherCategory = 0;
        for (final deal in deals(ImpostorWordDistance.mixed).where((d) => places.contains(d.word))) {
          if (deal.impostorWord == partnerOf(deal.word)) {
            partner++;
          } else if (places.contains(deal.impostorWord)) {
            sameCategory++;
          } else {
            otherCategory++;
          }
        }
        expect([partner, sameCategory, otherCategory], everyElement(greaterThan(0)));
      });
    });

    test('Impostor ohne Paar: Impostor kennen ihre Rolle', () {
      final options = ImpostorOptions(impostorCount: 1, randomStartPlayer: false, categories: gameData.categoryIds);
      final deal = dealImpostor(3, options, [], seeded(2));
      expect(deal.impostorWord, isNull);
      expect(deal.knowsIsImpostor(deal.impostors.single), isTrue);
    });

    test('nimmt nur Wörter aus den gewählten Kategorien und wiederholt keine', () {
      final animals = gameData.categories.firstWhere((c) => c.id == 'animals');
      final used = <String>[];
      final random = seeded(7);
      for (var i = 0; i < animals.words.length; i++) {
        final picked = pickWord(['animals'], used, random);
        expect(picked.category, 'Tiere');
        expect(used, isNot(contains(picked.word)));
        used.add(picked.word);
      }
      // Alle verbraucht: dann geht es von vorne los
      used.add('Pizza');
      expect(animals.words, contains(pickWord(['animals'], used, random).word));
      expect(used, ['Pizza']);
    });
  });

  group('Tabu', () {
    test('braucht genug Spieler und vollständige Teams', () {
      expect(tabuProblem(3, 2, true, []), 'Für 2 Teams braucht es mindestens 4 Spieler.');
      expect(tabuProblem(4, 2, true, []), isNull);
      expect(tabuProblem(4, 2, false, [0, 0, 1, null]), '1 Spieler hat noch kein Team.');
      expect(tabuProblem(4, 2, false, [0, 0, 0, 1]), 'Jedes Team braucht mindestens 2 Spieler.');
      expect(tabuProblem(4, 2, false, [0, 1, 0, 1]), isNull);
      // Team 3 gibt es bei 2 Teams nicht mehr, das zählt wie keine Wahl
      expect(tabuProblem(4, 2, false, [0, 1, 0, 3]), '1 Spieler hat noch kein Team.');
    });

    test('verteilt automatisch gleich groß und sonst wie gewählt', () {
      final auto = makeTeams(5, 2, true, [], seeded(1));
      expect(auto.map((t) => t.length), [3, 2]);
      expect(auto.expand((t) => t).toList()..sort(), [0, 1, 2, 3, 4]);
      expect(makeTeams(4, 2, false, [1, 0, 1, 0], seeded(1)), [
        [1, 3],
        [0, 2],
      ]);
    });

    test('Erklärer und Aufpasser kommen aus verschiedenen Teams und wechseln reihum', () {
      final match = TabuMatch([
        [0, 1, 2],
        [3, 4, 5],
      ], 30);
      final explainers = <int>[];
      final watchers = <int>[];
      for (var turn = 0; turn < 6; turn++) {
        expect(match.teams[match.currentTeam], contains(explainerSeat(match)));
        expect(match.teams[watcherTeam(match)], contains(watcherSeat(match)));
        if (match.currentTeam == 0) {
          explainers.add(explainerSeat(match));
          watchers.add(watcherSeat(match));
        }
        endTurn(match);
      }
      expect(explainers, [0, 1, 2]);
      expect(watchers, [3, 4, 5]);
    });

    test('vergibt Punkte richtig und endet bei den Siegpunkten', () {
      final random = seeded(4);
      final match = TabuMatch([
        [0, 1],
        [2, 3],
      ], 3);
      drawCard(match, random);
      scoreCard(match, CardOutcome.correct, random);
      scoreCard(match, CardOutcome.skipped, random);
      scoreCard(match, CardOutcome.buzzed, random);
      expect(match.scores, [1, 0]);
      expect(match.turnResults.map((r) => r.scoringTeam), [0, null, null]);

      scoreCard(match, CardOutcome.correct, random);
      scoreCard(match, CardOutcome.correct, random);
      expect(match.winner, 0);
      expect(match.card, isNull);
      expect(match.lastTurn, hasLength(5));
      scoreCard(match, CardOutcome.correct, random);
      expect(match.scores, [3, 0]);
    });

    test('abgebrochener Zug nimmt nur seine eigenen Punkte zurück', () {
      final random = seeded(4);
      final match = TabuMatch([
        [0, 1],
        [2, 3],
      ], 30);
      void playTurn() {
        drawCard(match, random);
        scoreCard(match, CardOutcome.correct, random);
        scoreCard(match, CardOutcome.skipped, random);
      }

      for (var turn = 0; turn < 2; turn++) {
        playTurn();
        endTurn(match);
      }
      final explainer = explainerSeat(match);
      playTurn();
      cancelTurn(match);

      expect(match.scores, [1, 1]);
      expect(match.currentTeam, 0);
      expect(explainerSeat(match), explainer);
      expect(match.turnResults, isEmpty);
      expect(match.lastTurn, hasLength(2));
      expect(match.card, isNull);
    });

    test('wiederholt keine Karte, bis alle dran waren', () {
      final random = seeded(9);
      final match = TabuMatch([
        [0, 1],
        [2, 3],
      ], 1000);
      final seen = <String>{};
      drawCard(match, random);
      for (var i = 0; i < gameData.tabuCards.length; i++) {
        expect(seen, isNot(contains(match.card!.word)));
        seen.add(match.card!.word);
        scoreCard(match, i.isOdd ? CardOutcome.skipped : CardOutcome.correct, random);
      }
      expect(seen, hasLength(gameData.tabuCards.length));
    });

    test('zieht nur Karten aus den gewählten Kategorien', () {
      final random = seeded(4);
      final match = TabuMatch(
        [
          [0, 1],
          [2, 3],
        ],
        1000,
        categories: ['valorant'],
      );
      final valorant = {for (final c in gameData.tabuCardsIn(['valorant'])) c.word};
      drawCard(match, random);
      for (var i = 0; i < 40; i++) {
        expect(valorant, contains(match.card!.word));
        scoreCard(match, CardOutcome.skipped, random);
      }
    });

    test('Valorant ist anfangs nicht angehakt, alle anderen schon', () {
      expect(gameData.tabuCategoryIds, contains('valorant'));
      expect(gameData.preselectedTabuCategoryIds, isNot(contains('valorant')));
      expect(gameData.preselectedTabuCategoryIds, hasLength(gameData.tabuCategoryIds.length - 1));
    });
  });

  group('Nobody is Perfect', () {
    /// Drei Spieler, alle haben geschrieben, die Antworten sind gemischt.
    NobodyIsPerfectMatch mixed(Random random) {
      final match = NobodyIsPerfectMatch(3, pickQuestions(3, [], random));
      expect(submitLie(match, 0, 'Lüge von Anna'), isNull);
      expect(submitLie(match, 1, 'Lüge von Ben'), isNull);
      expect(submitLie(match, 2, 'Lüge von Cem'), isNull);
      mixChoices(match, random);
      return match;
    }

    String choiceOf(NobodyIsPerfectMatch match, int? author) => match.choices.firstWhere((c) => c.author == author).id;

    test('zieht erst Fragen, die noch nicht dran waren', () {
      final random = seeded(2);
      final used = [for (final q in gameData.questions.skip(3)) q.question];
      final fresh = {for (final q in gameData.questions.take(3)) q.question};
      final picked = [for (final q in pickQuestions(5, used, random)) q.question];
      expect(picked, hasLength(5));
      expect(picked.toSet(), hasLength(5));
      expect(picked.take(3).toSet(), fresh);
      expect(used, isEmpty, reason: 'danach beginnt eine neue Runde');
    });

    test('prüft und bereinigt die Antwort', () {
      final match = NobodyIsPerfectMatch(3, pickQuestions(3, [], seeded(1)));
      expect(submitLie(match, 0, '   '), isNotNull);
      expect(submitLie(match, 0, 'x' * 101), isNotNull);
      expect(submitLie(match, 0, '  Eine   Lüge '), isNull);
      expect(match.answers[0], 'Eine Lüge');
    });

    test('mischt alle Antworten und die echte mit Buchstaben', () {
      final match = mixed(seeded(3));
      expect(match.choices.map((c) => c.id), ['A', 'B', 'C', 'D']);
      expect(match.choices.firstWhere((c) => c.author == null).text, match.questions[0].answer);
    });

    test('verbietet den Tipp auf die eigene Antwort', () {
      final match = mixed(seeded(4));
      expect(guessChoice(match, 0, choiceOf(match, 0)), isNotNull);
      expect(guessChoice(match, 0, 'Z'), isNotNull);
      expect(match.guesses[0], isNull);
    });

    test('vergibt Punkte für richtige Tipps und gelungene Täuschungen', () {
      final match = mixed(seeded(5));
      guessChoice(match, 0, choiceOf(match, null)); // Anna richtig: +1 Anna
      guessChoice(match, 1, choiceOf(match, 0)); // Ben fällt auf Anna rein: +1 Anna
      guessChoice(match, 2, choiceOf(match, 1)); // Cem fällt auf Ben rein: +1 Ben
      revealQuestion(match);
      expect(match.gained, [2, 1, 0]);
      expect(match.scores, [2, 1, 0]);

      expect(isLastQuestion(match), isFalse);
      nextQuestion(match);
      expect(match.index, 1);
      expect(match.answers, [null, null, null]);
      expect(match.choices, isEmpty);
      expect(match.gained, [0, 0, 0]);
      expect(match.scores, [2, 1, 0]);
    });
  });
}
