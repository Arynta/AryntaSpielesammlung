// Lokaler Modus: Quiz-Duell, allein oder reihum.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../l10n/l10n.dart';
import '../view_model/local_controller.dart';
import '../../../domain/rules/local_games.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

String _quizLabel(QuizDuelMatch match) => texts.quizLabel(match.index + 1, match.questions.length);

Widget _quizQuestion(QuizDuelMatch match) =>
    QuestionCard(question: match.question.question, number: match.index + 1, count: match.questions.length);

List<Widget> localQuizPass(LocalController local, QuizDuelMatch match) {
  final name = local.players[local.index];
  return [
    PhaseHead(
      label: _quizLabel(match),
      title: texts.passPhoneTo(name),
      lead: '${texts.quizNowAnswering} ${texts.onlyNameMayLook(name)}',
    ),
    ActionColumn(
      children: [
        AppButton.primary(texts.iAmNameShowQuestion(name), onPressed: local.showQuizTurn),
        AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localQuizGuess(LocalController local, QuizDuelMatch match) {
  final chosen = match.guesses[local.index];
  return [
    PhaseHead(
      label: _quizLabel(match),
      title: local.soloQuiz ? texts.quizTitle : texts.quizTapAnswerName(local.players[local.index]),
      lead: texts.quizTapAnswerSolo,
    ),
    _quizQuestion(match),
    QuizChoiceList(choices: match.choices, chosenId: chosen, onChoose: local.guessQuiz),
    ActionColumn(
      children: [
        if (!local.soloQuiz)
          AppButton.primary(texts.guessAndPass, onPressed: chosen == null ? null : local.finishQuizGuess),
        if (local.soloQuiz) AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localQuizReveal(LocalController local, QuizDuelMatch match) {
  final over = local.stage == Stage.quizOver;
  final solo = local.soloQuiz;
  final reveal = QuizRevealList(
    choices: match.choices,
    correctId: match.correctId,
    explanation: match.question.explanation,
    yourId: solo ? match.guesses.first : null,
    guessers: solo
        ? const {}
        : {
            for (final c in match.choices)
              c.id: [
                for (var seat = 0; seat < local.players.length; seat++)
                  if (match.guesses[seat] == c.id) local.players[seat],
              ],
          },
  );
  final points = PointTable([
    for (var seat = 0; seat < local.players.length; seat++)
      (name: local.players[seat], score: match.scores[seat], gained: match.isCorrect(seat) ? 1 : 0),
  ], title: over ? texts.finalScore : texts.points);
  final actions = ActionColumn(
    children: over
        ? [
            AppButton.primary(texts.playAgain, onPressed: local.startRound),
            AppButton.quiet(texts.changeSettings, onPressed: local.backToSetup),
          ]
        : [
            AppButton.primary(texts.nextQuestion, onPressed: local.nextQuizQuestion),
            AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup),
          ],
  );

  if (!over) {
    final verdict = match.isCorrect(0) ? texts.quizRight : texts.quizWrong;
    return [
      PhaseHead(
        label: _quizLabel(match),
        title: solo ? verdict : texts.reveal,
        lead: solo ? texts.quizSoloScore(match.scores.first, match.index + 1) : null,
      ),
      _quizQuestion(match),
      reveal,
      if (!solo) points,
      actions,
    ];
  }

  final best = match.scores.reduce(math.max);
  final winners = [
    for (var seat = 0; seat < local.players.length; seat++)
      if (match.scores[seat] == best) local.players[seat],
  ];
  final title = solo
      ? texts.quizSoloResult(best, match.questions.length)
      : winners.length == 1
      ? texts.wins(winners.first)
      : texts.tie(winners.join(texts.and));
  return [
    PhaseHead(label: texts.quizGameOver, title: title, lead: solo ? texts.quizSoloLead : texts.withPoints(best)),
    if (!solo) points,
    _quizQuestion(match),
    reveal,
    actions,
  ];
}
