// Impostor und Doppelgänger lokal, wie ImpostorOptions und ImpostorWords im Backend.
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
    this.impostorWordDistance = ImpostorWordDistance.pair,
  });
  final int impostorCount;
  final bool randomStartPlayer;
  final List<String> categories;

  /// Doppelgänger: Die Impostor bekommen ein ähnliches Wort statt keinem.
  final bool wordPairs;

  final ImpostorWordDistance impostorWordDistance;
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

  /// Nur bei Doppelgänger.
  final String? impostorWord;

  /// Plätze (Index in der Namensliste) der Impostor.
  final List<int> impostors;

  /// Wer anfängt, oder null. Kann auch ein Impostor sein.
  final int? startPlayer;

  /// Bei Doppelgänger halten sich die Impostor für Crew.
  bool knowsIsImpostor(int seat) => impostorWord == null && impostors.contains(seat);

  String wordFor(int seat) => impostors.contains(seat) ? impostorWord ?? word : word;
}

typedef PickedWord = ({String word, String category, String? impostorWord});

/// Ein Wort aus den Kategorien, das noch nicht dran war. Sind alle verbraucht, geht es von vorne los: Dann
/// werden sie aus [usedWords] gestrichen.
PickedWord pickWord(List<String> categories, List<String> usedWords, Random random) => _pickUnused([
  for (final c in gameData.categories)
    if (categories.contains(c.id))
      for (final word in c.words) (word: word, category: c.name, impostorWord: null),
], usedWords, random);

/// Wie [pickWord], aber ein Wortpaar für Doppelgänger. Welches Wort die Crew bekommt, ist Zufall.
PickedWord pickPair(List<String> categories, List<String> usedWords, Random random) {
  final pair = _pickUnused([
    for (final c in gameData.categories)
      if (categories.contains(c.id))
        for (final (word, impostorWord) in c.pairs) (word: word, category: c.name, impostorWord: impostorWord),
  ], usedWords, random);
  if (random() < 0.5) return pair;
  return (word: pair.impostorWord!, category: pair.category, impostorWord: pair.word);
}

/// Ersetzt das Gegenstück je nach Stufe durch ein zufälliges anderes Wort. Das Gegenstück kann dabei
/// wieder gezogen werden.
PickedWord drawImpostorWord(
  PickedWord pair,
  ImpostorWordDistance distance,
  List<String> categories,
  Random random,
) {
  final Iterable<WordCategory> from;
  switch (distance) {
    case ImpostorWordDistance.pair:
      return pair;
    case ImpostorWordDistance.category:
      from = gameData.categories.where((c) => c.name == pair.category);
    case ImpostorWordDistance.any:
      from = gameData.categories.where((c) => categories.contains(c.id));
    case ImpostorWordDistance.mixed:
      const fixed = [ImpostorWordDistance.pair, ImpostorWordDistance.category, ImpostorWordDistance.any];
      return drawImpostorWord(pair, fixed[(random() * fixed.length).floor()], categories, random);
  }
  final others = {
    for (final category in from) ...[
      ...category.words,
      for (final (word, partner) in category.pairs) ...[word, partner],
    ],
  }.where((word) => word != pair.word).toList();
  if (others.isEmpty) return pair;
  return (word: pair.word, category: pair.category, impostorWord: others[(random() * others.length).floor()]);
}

PickedWord _pickUnused(List<PickedWord> inCategories, List<String> usedWords, Random random) {
  if (inCategories.isEmpty) throw StateError(texts.chooseCategory);
  final unused = [
    for (final w in inCategories)
      if (!usedWords.contains(w.word)) w,
  ];
  if (unused.isEmpty) {
    final words = {for (final w in inCategories) w.word};
    usedWords.removeWhere(words.contains);
  }
  final candidates = unused.isNotEmpty ? unused : inCategories;
  return candidates[(random() * candidates.length).floor()];
}

ImpostorDeal dealImpostor(int playerCount, ImpostorOptions options, List<String> usedWords, Random random) {
  final problem = impostorProblem(playerCount, options.impostorCount);
  if (problem != null) throw StateError(problem);

  final drawn = options.wordPairs
      ? pickPair(options.categories, usedWords, random)
      : pickWord(options.categories, usedWords, random);
  final picked = options.wordPairs
      ? drawImpostorWord(drawn, options.impostorWordDistance, options.categories, random)
      : drawn;
  final seats = shuffled(List.generate(playerCount, (i) => i), random);
  final impostors = seats.sublist(0, options.impostorCount)..sort();
  // Aus allen, sonst wüsste jeder: Wer anfängt, ist kein Impostor
  final startPlayer = options.randomStartPlayer ? (random() * playerCount).floor() : null;
  return ImpostorDeal(
    word: picked.word,
    impostorWord: picked.impostorWord,
    category: picked.category,
    impostors: impostors,
    startPlayer: startPlayer,
  );
}
