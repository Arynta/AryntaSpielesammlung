// Impostor: Einstellungen, Abstimmung und Ergebnis.
import 'json.dart';

enum ImpostorPart {
  crew('CREW'),
  impostor('IMPOSTOR'),
  gameMaster('GAME_MASTER');

  const ImpostorPart(this.wire);
  final String wire;
  static ImpostorPart parse(Object? raw) => values.firstWhere((v) => v.wire == raw);
}

/// Doppelgänger: wie nah das Wort der Impostor am Wort der anderen liegt. Die Namen gehen so zum Server.
enum ImpostorWordDistance {
  /// Das Gegenstück aus dem Wortpaar.
  pair,

  /// Irgendein Wort derselben Kategorie.
  category,

  /// Irgendein Wort aus den angehakten Kategorien.
  any,

  /// Jede Runde eine der drei anderen Stufen.
  mixed;

  /// Ältere Server und gespeicherte Einstellungen kennen nur das Häkchen „zufällig aus der Kategorie“.
  static ImpostorWordDistance parse(Object? raw, {required bool randomImpostorWord}) =>
      values.asNameMap()[raw] ?? (randomImpostorWord ? category : pair);
}

class ImpostorSettings {
  ImpostorSettings.fromJson(Json j)
    : impostorSeesCategory = j['impostorSeesCategory'] as bool,
      customWordSet = j['customWordSet'] as bool,
      customWord = j['customWord'] as String?,
      customImpostorWord = j['customImpostorWord'] as String?,
      allCategories = parseStrings(j['allCategories']),
      categoryNames = parseStrings(j['categoryNames']),
      selectedCategories = parseStrings(j['selectedCategories']),
      impostorCount = j['impostorCount'] as int,
      maxImpostorCount = j['maxImpostorCount'] as int,
      randomStartPlayer = j['randomStartPlayer'] as bool,
      // Fehlt bei einem älteren Server, dort sehen sie sich immer
      impostorsSeeEachOther = j['impostorsSeeEachOther'] as bool? ?? true,
      impostorWordDistance = ImpostorWordDistance.parse(
        j['impostorWordDistance'],
        randomImpostorWord: j['randomImpostorWord'] == true,
      );
  final bool impostorSeesCategory;
  final bool customWordSet;

  /// Nur beim Host gefüllt.
  final String? customWord;

  /// Doppelgänger: das Wort der Impostor zu [customWord]. Nur beim Host gefüllt.
  final String? customImpostorWord;
  /// IDs der Kategorien. [categoryNames] sind die Namen dazu in derselben Reihenfolge und in der eigenen Sprache.
  final List<String> allCategories;
  final List<String> categoryNames;
  final List<String> selectedCategories;
  final int impostorCount;
  final int maxImpostorCount;
  final bool randomStartPlayer;
  final bool impostorsSeeEachOther;

  final ImpostorWordDistance impostorWordDistance;
}

class VoteCount {
  VoteCount.fromJson(Json j)
    : playerId = j['playerId'] as String,
      name = j['name'] as String,
      votes = j['votes'] as int;
  final String playerId;
  final String name;
  final int votes;
}

class ImpostorResult {
  ImpostorResult.fromJson(Json j)
    : impostorIds = parseStrings(j['impostorIds']),
      impostorNames = parseStrings(j['impostorNames']),
      word = j['word'] as String,
      impostorWord = j['impostorWord'] as String?,
      category = j['category'] as String?,
      impostorCaught = j['impostorCaught'] as bool,
      votes = parseList(j['votes'], VoteCount.fromJson),
      // Fehlt bei einem älteren Server
      scores = parseList(j['scores'] ?? const [], ImpostorScore.fromJson);
  final List<String> impostorIds;
  final List<String> impostorNames;
  final String word;

  /// Nur bei Doppelgänger.
  final String? impostorWord;
  final String? category;
  final bool impostorCaught;
  final List<VoteCount> votes;
  final List<ImpostorScore> scores;
}

/// [score] zählt alle Runden in diesem Raum, [gained] nur die letzte.
class ImpostorScore {
  ImpostorScore.fromJson(Json j)
    : playerId = j['playerId'] as String,
      score = j['score'] as int,
      gained = j['gained'] as int;
  final String playerId;
  final int score;
  final int gained;
}

class ImpostorView {
  ImpostorView.fromJson(Json j)
    : part = ImpostorPart.parse(j['part']),
      word = j['word'] as String?,
      category = j['category'] as String?,
      fellowImpostors = parseStrings(j['fellowImpostors']),
      startPlayerId = j['startPlayerId'] as String?,
      gameMasterId = j['gameMasterId'] as String?,
      participantIds = parseStrings(j['participantIds']),
      votedIds = parseStrings(j['votedIds']),
      yourVote = j['yourVote'] as String?,
      result = parseOptional(j['result'], ImpostorResult.fromJson);
  final ImpostorPart part;
  final String? word;
  final String? category;
  final List<String> fellowImpostors;
  final String? startPlayerId;
  final String? gameMasterId;
  final List<String> participantIds;
  final List<String> votedIds;
  final String? yourVote;
  final ImpostorResult? result;
}
