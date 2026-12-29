// Sprache der Oberfläche, wie Language im Backend.

/// Auf der Leitung und im Speicher klein geschrieben ("de", "en").
enum Language {
  de,
  en;

  String get wire => name;

  /// Unbekannt oder fehlend heißt Deutsch.
  static Language parse(Object? raw) => values.firstWhere((v) => v.wire == raw, orElse: () => de);

  /// Für den ersten Start: die erste Sprache des Geräts, die es hier gibt, sonst Englisch.
  static Language forDevice(Iterable<String> codes) =>
      codes.expand((code) => values.where((v) => v.wire == code)).firstOrNull ?? en;

  Language get other => this == de ? en : de;
}
