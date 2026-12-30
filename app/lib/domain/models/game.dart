// Spiele und Phasen, wie GameType und Phase im Backend.

/// Namen wie auf der Leitung: `GameType.nobodyIsPerfect` ↔ `NOBODY_IS_PERFECT`.
enum GameType {
  werwolf('WERWOLF'),
  impostor('IMPOSTOR'),
  doppelgaenger('DOPPELGAENGER'),
  tabu('TABU'),
  nobodyIsPerfect('NOBODY_IS_PERFECT'),
  quizDuel('QUIZ_DUEL'),
  punktlandung('PUNKTLANDUNG'),
  buzzer('BUZZER'),
  geoBingo('GEO_BINGO');

  const GameType(this.wire);
  final String wire;
  static GameType parse(Object? raw) => values.firstWhere((v) => v.wire == raw);

  /// Eine schon länger offene Seite kennt Spiele nicht, die der Server inzwischen anbietet.
  static bool knows(Object? raw) => values.any((v) => v.wire == raw);
}

enum Phase {
  lobby('LOBBY'),
  night('NIGHT'),
  day('DAY'),
  word('WORD'),
  voting('VOTING'),
  result('RESULT'),
  turnReady('TURN_READY'),
  turn('TURN'),
  writing('WRITING'),
  guessing('GUESSING'),
  reveal('REVEAL'),
  buzzer('BUZZER'),
  geoBingo('GEO_BINGO');

  const Phase(this.wire);
  final String wire;
  static Phase parse(Object? raw) => values.firstWhere((v) => v.wire == raw);
}
