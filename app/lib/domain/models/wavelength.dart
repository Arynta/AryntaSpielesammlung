// Wavelength: Einstellungen, Skala, Zeiger und Punkte.
import 'json.dart';

class WavelengthSettings {
  const WavelengthSettings({this.cluesPerPlayer = 2});
  WavelengthSettings.fromJson(Json j) : cluesPerPlayer = j['cluesPerPlayer'] as int;
  final int cluesPerPlayer;
}

class WavelengthTip {
  WavelengthTip.fromJson(Json j) : playerId = j['playerId'] as String, position = j['position'] as int;
  final String playerId;
  final int position;
}

class WavelengthScore {
  WavelengthScore.fromJson(Json j)
    : playerId = j['playerId'] as String,
      score = j['score'] as int,
      gained = j['gained'] as int;
  final String playerId;
  final int score;

  /// Punkte aus der zuletzt aufgelösten Runde.
  final int gained;
}

/// Stellen auf der Skala gehen von 0 (ganz links) bis 100 (ganz rechts).
class WavelengthView {
  WavelengthView.fromJson(Json j)
    : roundNumber = j['roundNumber'] as int,
      roundCount = j['roundCount'] as int,
      left = j['left'] as String,
      right = j['right'] as String,
      clueGiverId = j['clueGiverId'] as String,
      clue = j['clue'] as String?,
      target = j['target'] as int?,
      participantIds = parseStrings(j['participantIds']),
      tippedIds = parseStrings(j['tippedIds']),
      yourTip = j['yourTip'] as int?,
      tips = parseList(j['tips'], WavelengthTip.fromJson),
      scores = parseList(j['scores'], WavelengthScore.fromJson);
  final int roundNumber;
  final int roundCount;
  final String left;
  final String right;
  final String clueGiverId;
  final String? clue;

  /// Vor der Auflösung nur beim Hinweisgeber gefüllt.
  final int? target;
  final List<String> participantIds;
  final List<String> tippedIds;
  final int? yourTip;

  /// Alle Zeiger, erst nach der Auflösung.
  final List<WavelengthTip> tips;
  final List<WavelengthScore> scores;
}
