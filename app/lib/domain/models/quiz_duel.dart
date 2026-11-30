// Quiz-Duell: Einstellungen, Frage mit vier Antworten, Auflösung und Punkte.
import 'json.dart';

class QuizDuelSettings {
  QuizDuelSettings.fromJson(Json j)
    : questionCount = j['questionCount'] as int,
      allCategories = parseStrings(j['allCategories']),
      categoryNames = parseStrings(j['categoryNames']),
      selectedCategories = parseStrings(j['selectedCategories']);
  final int questionCount;

  /// IDs der Kategorien. [categoryNames] sind die Namen dazu in derselben Reihenfolge und in der eigenen Sprache.
  final List<String> allCategories;
  final List<String> categoryNames;
  final List<String> selectedCategories;
}

class QuizDuelChoice {
  const QuizDuelChoice(this.id, this.text);
  QuizDuelChoice.fromJson(Json j) : id = j['id'] as String, text = j['text'] as String;
  final String id;
  final String text;
}

class QuizDuelGuess {
  QuizDuelGuess.fromJson(Json j) : playerId = j['playerId'] as String, choiceId = j['choiceId'] as String;
  final String playerId;
  final String choiceId;
}

class QuizDuelScore {
  QuizDuelScore.fromJson(Json j)
    : playerId = j['playerId'] as String,
      score = j['score'] as int,
      gained = j['gained'] as int;
  final String playerId;
  final int score;

  /// Punkte für die gerade aufgelöste Frage.
  final int gained;
}

/// correctId, explanation und guesses erst nach der Auflösung.
class QuizDuelView {
  QuizDuelView.fromJson(Json j)
    : questionNumber = j['questionNumber'] as int,
      questionCount = j['questionCount'] as int,
      question = j['question'] as String,
      choices = parseList(j['choices'], QuizDuelChoice.fromJson),
      correctId = j['correctId'] as String?,
      explanation = j['explanation'] as String?,
      participantIds = parseStrings(j['participantIds']),
      guessedIds = parseStrings(j['guessedIds']),
      yourGuess = j['yourGuess'] as String?,
      guesses = parseList(j['guesses'], QuizDuelGuess.fromJson),
      scores = parseList(j['scores'], QuizDuelScore.fromJson);
  final int questionNumber;
  final int questionCount;
  final String question;
  final List<QuizDuelChoice> choices;
  final String? correctId;
  final String? explanation;
  final List<String> participantIds;
  final List<String> guessedIds;
  final String? yourGuess;
  final List<QuizDuelGuess> guesses;
  final List<QuizDuelScore> scores;
}
