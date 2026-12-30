// Was im lokalen Modus schon dran war. Wird im Gerät gespeichert, damit sich auch nach dem Neuladen nichts wiederholt.
import '../../../data/services/storage/storage_base.dart';

const localPlayedKey = 'arynta.localPlayed';

class LocalPlayed {
  /// Kaputte Einträge zählen als „noch nichts gespielt“.
  LocalPlayed.load(this._storage) {
    final saved = _storage.readJson(localPlayedKey);
    if (saved is! Map) return;
    for (final MapEntry(:key, value: played) in _lists.entries) {
      final list = saved[key];
      if (list is List) played.addAll(list.whereType<String>());
    }
  }

  final Storage _storage;
  final List<String> words = [];
  final List<String> questions = [];
  final List<String> quizQuestions = [];

  /// Linke Enden der Gegensätze.
  final List<String> oppositePairs = [];

  Map<String, List<String>> get _lists => {
    'words': words,
    'questions': questions,
    'quizQuestions': quizQuestions,
    'oppositePairs': oppositePairs,
  };

  /// Doppelte fallen weg, sonst würde der Eintrag mit jeder Runde wachsen.
  void save() => _storage.writeJson(localPlayedKey, {
    for (final MapEntry(:key, value: played) in _lists.entries) key: played.toSet().toList(),
  });
}
