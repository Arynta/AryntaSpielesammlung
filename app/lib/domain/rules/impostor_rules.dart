// Impostor und Impostor2 lokal, wie ImpostorOptions und ImpostorWords im Backend.
import 'dart:math' as math;

import '../../data/repositories/game_data.dart';
import '../../l10n/l10n.dart';
import '../models/models.dart';
import 'common.dart';

/// Jeder Impostor braucht einen Platz, auch alle dürfen es sein.
int minImpostorParticipants(int impostorCount) => math.max(minPlayers[GameType.impostor]!, impostorCount);

String? impostorProblem(int playerCount, int impostorCount) {
  if (impostorCount < 1 || impostorCount > maxImpostorsOverall) {
    return texts.impostorCountRange(maxImpostorsOverall);
  }
  final needed = minImpostorParticipants(impostorCount);
  if (playerCount >= needed) return null;
  return impostorCount == 1
      ? texts.impostorMinPlayers(needed)
      : texts.impostorMinPlayersFor(impostorCount, needed);
}

class ImpostorOptions {
  const ImpostorOptions({
    required this.impostorCount,
    required this.randomStartPlayer,
    required this.categories,
    this.wordPairs = false,
  });
  final int impostorCount;
  final bool randomStartPlayer;
  final List<String> categories;

  /// Impostor2: Die Impostor bekommen ein ähnliches Wort statt keinem.
  final bool wordPairs;
}

class ImpostorDeal {
  const ImpostorDeal({
    required this.word,
    required this.category,
    required this.impostors,
    required this.startPlayer,
    this.impostorWord,
  });
  final String word;
  final String category;

  /// Nur bei Impostor2.
  final String? impostorWord;

  /// Plätze (Index in der Namensliste) der Impostor.
  final List<int> impostors;

  /// Wer anfängt, oder null. Nur ohne Crew ein Impostor, der hat ja gar keinen Hinweis.
  final int? startPlayer;

  /// Bei Impostor2 halten sich die Impostor für Crew.
  bool knowsIsImpostor(int seat) => impostorWord == null && impostors.contains(seat);

  String wordFor(int seat) => impostors.contains(seat) ? impostorWord ?? word : word;
}

typedef PickedWord = ({String word, String category, String? impostorWord});

/// Ein Wort aus den Kategorien, das noch nicht dran war. Sind alle verbraucht, geht es von vorne los.
PickedWord pickWord(List<String> categories, List<String> usedWords, Random random) => _pickUnused([
  for (final c in gameData.categories)
    if (categories.contains(c.id))
      for (final word in c.words) (word: word, category: c.name, impostorWord: null),
], usedWords, random);

/// Wie [pickWord], aber ein Wortpaar für Impostor2. Welches Wort die Crew bekommt, ist Zufall.
PickedWord pickPair(List<String> categories, List<String> usedWords, Random random) {
  final pair = _pickUnused([
    for (final c in gameData.categories)
      if (categories.contains(c.id))
        for (final (word, impostorWord) in c.pairs) (word: word, category: c.name, impostorWord: impostorWord),
  ], usedWords, random);
  if (random() < 0.5) return pair;
  return (word: pair.impostorWord!, category: pair.category, impostorWord: pair.word);
}

PickedWord _pickUnused(List<PickedWord> inCategories, List<String> usedWords, Random random) {
  if (inCategories.isEmpty) throw StateError(texts.chooseCategory);
  final unused = [
    for (final w in inCategories)
      if (!usedWords.contains(w.word)) w,
  ];
  final candidates = unused.isNotEmpty ? unused : inCategories;
  return candidates[(random() * candidates.length).floor()];
}

ImpostorDeal dealImpostor(int playerCount, ImpostorOptions options, List<String> usedWords, Random random) {
  final problem = impostorProblem(playerCount, options.impostorCount);
  if (problem != null) throw StateError(problem);

  final picked = options.wordPairs
      ? pickPair(options.categories, usedWords, random)
      : pickWord(options.categories, usedWords, random);
  final seats = shuffled(List.generate(playerCount, (i) => i), random);
  final impostors = seats.sublist(0, options.impostorCount)..sort();
  final crew = seats.sublist(options.impostorCount);
  final starters = crew.isEmpty ? impostors : crew;
  final startPlayer = options.randomStartPlayer ? starters[(random() * starters.length).floor()] : null;
  return ImpostorDeal(
    word: picked.word,
    impostorWord: picked.impostorWord,
    category: picked.category,
    impostors: impostors,
    startPlayer: startPlayer,
  );
}
