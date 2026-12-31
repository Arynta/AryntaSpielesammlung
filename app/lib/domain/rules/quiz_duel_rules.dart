// Quiz-Duell lokal, wie QuizDuelGame im Backend. Anders als online kann man auch allein spielen.
import '../../data/repositories/game_data.dart';
import '../models/language.dart';
import '../models/quiz_duel.dart';
import 'common.dart';

/// Ein laufendes Quiz-Duell. Spieler sind Plätze (Index in der Namensliste).
class QuizDuelMatch {
  QuizDuelMatch(int playerCount, this.questions, Random random)
    : scores = List.filled(playerCount, 0),
      guesses = List.filled(playerCount, null),
      answerOrder = _mixedAnswers(random);

  final List<QuizQuestionId> questions;
  int index = 0;
  final List<int> scores;

  /// Pro Platz der Buchstabe, auf den getippt wurde.
  final List<String?> guesses;

  /// Welche Antwort aus [QuizQuestion.answers] bei A, B, C und D steht. Gilt für alle Sprachen, damit ein
  /// Sprachwechsel nichts verrät.
  List<int> answerOrder;

  /// Die aktuelle Frage in der Sprache der Oberfläche.
  QuizQuestion get question => gameData.quizQuestion(questions[index]);

  List<QuizDuelChoice> get choices {
    final answers = question.answers;
    return [for (final (place, answer) in answerOrder.indexed) QuizDuelChoice(_letter(place), answers[answer])];
  }

  String get correctId => _letter(answerOrder.indexOf(_correctAnswer));
  bool isCorrect(int seat) => guesses[seat] == correctId;
}

/// Platz der richtigen Antwort in [QuizQuestion.answers].
const _correctAnswer = 0;

String _letter(int place) => 'ABCD'[place];

List<int> _mixedAnswers(Random random) => shuffled([0, 1, 2, 3], random);

/// Zieht Fragen aus den gewählten Kategorien und merkt sie in [used]. Reichen die neuen nicht, beginnt für
/// diese Kategorien eine neue Runde: erst die restlichen neuen, dann wieder alte.
/// In [used] steht der deutsche Text, damit eine Frage nach einem Sprachwechsel nicht als neu gilt.
List<QuizQuestionId> pickQuizQuestions(List<String> categories, int count, List<String> used, Random random) {
  final pool = [
    for (final (category, c) in gameData.quizCategories.indexed)
      if (categories.contains(c.id))
        for (var question = 0; question < c.questions.length; question++) (category: category, question: question),
  ];
  final fresh = shuffled(pool.where((id) => !used.contains(_germanText(id))), random);
  final old = shuffled(pool.where((id) => used.contains(_germanText(id))), random);
  if (fresh.length < count) {
    final inPool = pool.map(_germanText).toSet();
    used.removeWhere(inPool.contains);
  }
  final picked = [...fresh, ...old].take(count).toList();
  used.addAll(picked.map(_germanText));
  return picked;
}

String _germanText(QuizQuestionId id) => gameDataByLanguage[Language.de]!.quizQuestion(id).question;

void revealQuizQuestion(QuizDuelMatch match) {
  for (var seat = 0; seat < match.scores.length; seat++) {
    if (match.isCorrect(seat)) match.scores[seat]++;
  }
}

bool isLastQuizQuestion(QuizDuelMatch match) => match.index == match.questions.length - 1;

void nextQuizQuestion(QuizDuelMatch match, Random random) {
  match.index++;
  match.guesses.fillRange(0, match.guesses.length, null);
  match.answerOrder = _mixedAnswers(random);
}
