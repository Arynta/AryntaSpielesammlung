// Online-Ansichten für das Quiz-Duell: tippen, Auflösung und Spielende.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../core/view_model/app_controller.dart';
import '../../../domain/models/models.dart';
import '../../../l10n/l10n.dart';
import '../../core/widgets/players.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

List<Widget> quizDuelView(AppController controller, RoomView room, QuizDuelView game) {
  final label = texts.quizLabel(game.questionNumber, game.questionCount);
  final question = QuestionCard(question: game.question, number: game.questionNumber, count: game.questionCount);

  if (room.phase == Phase.guessing) {
    final done = game.guessedIds.toSet();
    final waitingFor = [
      for (final p in room.players)
        if (game.participantIds.contains(p.id) && p.connected && !done.contains(p.id)) p.name,
    ];
    final progress = texts.haveGuessed(done.length, done.length + waitingFor.length);
    return [
      PhaseHead(label: label, title: texts.quizTitle, lead: texts.quizLead),
      question,
      QuizChoiceList(choices: game.choices, chosenId: game.yourGuess, onChoose: controller.guessAnswer),
      Hint(waitingFor.isEmpty ? progress : '$progress ${texts.waitingFor(waitingFor.join(', '))}'),
      ActionColumn(
        children: [
          if (room.you.host && done.isNotEmpty && waitingFor.isNotEmpty)
            AppButton(texts.stopWaiting, onPressed: controller.skipWaiting),
          ...endOrLeave(controller, room),
        ],
      ),
    ];
  }

  final reveal = QuizRevealList(
    choices: game.choices,
    correctId: game.correctId!,
    explanation: game.explanation!,
    yourId: game.yourGuess,
    guessers: {
      for (final c in game.choices)
        c.id: [
          for (final g in game.guesses)
            if (g.choiceId == c.id) room.nameOf(g.playerId),
        ],
    },
  );
  final points = [for (final s in game.scores) (name: room.nameOf(s.playerId), score: s.score, gained: s.gained)];
  final verdict = game.yourGuess == null
      ? texts.quizNoGuess
      : game.yourGuess == game.correctId
      ? texts.quizRight
      : texts.quizWrong;

  if (room.phase == Phase.reveal) {
    return [
      PhaseHead(label: label, title: verdict),
      question,
      reveal,
      PointTable(points),
      ActionColumn(
        children: [
          if (room.you.host)
            AppButton.primary(texts.nextQuestion, onPressed: controller.nextQuestion)
          else
            Hint(texts.hostGoesToNextQuestion),
          ...endOrLeave(controller, room),
        ],
      ),
    ];
  }

  // Spielende
  final best = game.scores.fold(0, (top, s) => math.max(top, s.score));
  final winners = [
    for (final s in game.scores)
      if (s.score == best) s.playerId,
  ];
  final title = winners.length == 1
      ? texts.wins(room.nameOf(winners.first))
      : texts.tie(winners.map(room.nameOf).join(texts.and));
  return [
    PhaseHead(
      label: texts.quizGameOver,
      title: title,
      lead: winners.length == 1 && winners.first == room.you.id ? texts.quizYouKnowMost : texts.withPoints(best),
    ),
    PointTable(points, title: texts.finalScore),
    question,
    reveal,
    ActionColumn(
      children: afterRound(controller, room, againLabel: texts.playAgain, waitingText: texts.allReadyHostCanRestart),
    ),
  ];
}
