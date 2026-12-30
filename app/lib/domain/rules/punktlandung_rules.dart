// Punktlandung lokal, wie PunktlandungGame im Backend.
import 'dart:math' as math;

import '../../data/repositories/game_data.dart';
import '../../l10n/l10n.dart';
import 'common.dart';

/// Eine laufende Punktlandung. Spieler sind Plätze (Index in der Namensliste).
class PunktlandungMatch {
  PunktlandungMatch(int playerCount, this.pairs, Random random)
    : clueOrder = shuffled(List.generate(playerCount, (seat) => seat), random),
      scores = List.filled(playerCount, 0),
      gained = List.filled(playerCount, 0),
      tips = List.filled(playerCount, null),
      target = _drawTarget(random);

  /// Ein Paar pro Hinweis.
  final List<OppositePair> pairs;

  /// In dieser Reihenfolge geben die Plätze ihre Hinweise.
  final List<int> clueOrder;
  int index = 0;
  final List<int> scores;

  /// Punkte aus der zuletzt aufgelösten Runde.
  final List<int> gained;

  /// Pro Platz die Stelle des Zeigers.
  final List<int?> tips;
  int target;
  String? clue;

  OppositePair get pair => pairs[index];
  int get clueGiver => clueOrder[index % clueOrder.length];

  /// Wer als Nächstes tippt, ab dem Platz nach dem Hinweisgeber. null = alle fertig.
  int? get nextGuesser {
    for (var step = 1; step < tips.length; step++) {
      final seat = (clueGiver + step) % tips.length;
      if (tips[seat] == null) return seat;
    }
    return null;
  }
}

int _drawTarget(Random random) => (random() * (PunktlandungRules.scaleEnd + 1)).floor();

/// Zieht Paare, die noch nicht dran waren, und merkt sie in [used]. Reichen die nicht, kommen auch alte wieder.
List<OppositePair> pickOppositePairs(int count, List<String> used, Random random) {
  final fresh = shuffled(gameData.oppositePairs.where((p) => !used.contains(p.left)), random);
  final old = shuffled(gameData.oppositePairs.where((p) => used.contains(p.left)), random);
  if (fresh.length < count) used.clear();
  final picked = [...fresh, ...old].take(count).toList();
  used.addAll(picked.map((p) => p.left));
  return picked;
}

/// Gibt zurück, was am Hinweis nicht stimmt, oder null.
String? submitClue(PunktlandungMatch match, String raw) {
  final clue = cleanName(raw);
  if (clue.isEmpty) return texts.toastClueMissing;
  match.clue = clue;
  return null;
}

/// Jeder bekommt Punkte nach Abstand, der Hinweisgeber den gerundeten Durchschnitt der anderen.
/// Zu zweit geht er leer aus, sonst hätten beide immer gleich viele Punkte.
void revealTarget(PunktlandungMatch match) {
  var sum = 0;
  for (var seat = 0; seat < match.tips.length; seat++) {
    final tip = match.tips[seat];
    match.gained[seat] = tip == null ? 0 : _pointsFor((tip - match.target).abs());
    sum += match.gained[seat];
  }
  final guessers = match.tips.length - 1;
  if (guessers > 1) match.gained[match.clueGiver] = (sum + guessers ~/ 2) ~/ guessers;
  for (var seat = 0; seat < match.scores.length; seat++) {
    match.scores[seat] += match.gained[seat];
  }
}

int _pointsFor(int distance) => PunktlandungRules.zones
    .where((zone) => distance <= zone.farthest)
    .fold(0, (best, zone) => math.max(best, zone.points));

bool isLastClue(PunktlandungMatch match) => match.index == match.pairs.length - 1;

void nextClue(PunktlandungMatch match, Random random) {
  match.index++;
  match.target = _drawTarget(random);
  match.clue = null;
  match.tips.fillRange(0, match.tips.length, null);
  match.gained.fillRange(0, match.gained.length, 0);
}
