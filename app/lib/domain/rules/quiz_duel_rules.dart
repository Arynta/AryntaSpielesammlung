// Quiz-Duell lokal, wie QuizDuelGame im Backend. Anders als online kann man auch allein spielen.
import '../../data/repositories/game_data.dart';
import '../models/quiz_duel.dart';
import 'common.dart';

/// Ein laufendes Quiz-Duell. Spieler sind Plätze (Index in der Namensliste).
class QuizDuelMatch {
  QuizDuelMatch(int playerCount, this.questions, Random random)
    : scores = List.filled(playerCount, 0),
      guesses = List.filled(playerCount, null),
      choices = _mixedChoices(questions.first, random);

  final List<QuizQuestion> questions;
  int index = 0;
  final List<int> scores;

  /// Pro Platz der Buchstabe, auf den getippt wurde.
  final List<String?> guesses;

  /// Die vier Antworten der aktuellen Frage in gemischter Reihenfolge.
  List<QuizDuelChoice> choices;

  QuizQuestion get question => questions[index];
  String get correctId => choices.firstWhere((c) => c.text == question.answer).id;
  bool isCorrect(int seat) => guesses[seat] == correctId;
}

List<QuizDuelChoice> _mixedChoices(QuizQuestion question, Random random) {
  final answers = shuffled([question.answer, ...question.wrong], random);
  return [for (var i = 0; i < answers.length; i++) QuizDuelChoice(String.fromCharCode(65 + i), answers[i])];
}

/// Zieht Fragen aus den gewählten Kategorien und merkt sie in [used]. Reichen die neuen nicht, beginnt für
/// diese Kategorien eine neue Runde: erst die restlichen neuen, dann wieder alte.
List<QuizQuestion> pickQuizQuestions(List<String> categories, int count, List<String> used, Random random) {
  final pool = [
    for (final c in gameData.quizCategories)
      if (categories.contains(c.id)) ...c.questions,
  ];
  final fresh = shuffled(pool.where((q) => !used.contains(q.question)), random);
  final old = shuffled(pool.where((q) => used.contains(q.question)), random);
  if (fresh.length < count) {
    final inPool = {for (final q in pool) q.question};
    used.removeWhere(inPool.contains);
  }
  final picked = [...fresh, ...old].take(count).toList();
  used.addAll(picked.map((q) => q.question));
  return picked;
}

void revealQuizQuestion(QuizDuelMatch match) {
  for (var seat = 0; seat < match.scores.length; seat++) {
    if (match.isCorrect(seat)) match.scores[seat]++;
  }
}

bool isLastQuizQuestion(QuizDuelMatch match) => match.index == match.questions.length - 1;

void nextQuizQuestion(QuizDuelMatch match, Random random) {
  match.index++;
  match.guesses.fillRange(0, match.guesses.length, null);
  match.choices = _mixedChoices(match.question, random);
}
