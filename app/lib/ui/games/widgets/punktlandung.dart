// Online-Ansichten für Punktlandung: Hinweis geben, Zeiger stellen, Auflösung und Spielende.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../core/view_model/app_controller.dart';
import '../../../domain/models/models.dart';
import '../../../l10n/l10n.dart';
import '../../core/widgets/players.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

List<Widget> punktlandungView(AppController controller, RoomView room, PunktlandungView game) => switch (room.phase) {
  Phase.writing => _writing(controller, room, game),
  Phase.guessing => _guessing(controller, room, game),
  Phase.reveal => _reveal(controller, room, game),
  _ => _gameOver(controller, room, game),
};

String _label(PunktlandungView game) => texts.punktlandungRoundLabel(game.roundNumber, game.roundCount);

bool _givesClue(RoomView room, PunktlandungView game) => game.clueGiverId == room.you.id;

/// Mit den Streifen ums Ziel, wenn man es kennen darf.
Widget _dial(PunktlandungView game, {List<DialPointer> pointers = const []}) => PunktlandungScale(
  left: game.left,
  right: game.right,
  clue: game.clue,
  target: game.target,
  pointers: pointers,
);

List<Widget> _writing(AppController controller, RoomView room, PunktlandungView game) {
  final yours = _givesClue(room, game);
  final giver = room.nameOf(game.clueGiverId);
  return [
    PhaseHead(
      label: _label(game),
      title: yours ? texts.clueWritingTitle : texts.clueWaitingTitle(giver),
      lead: yours ? texts.clueWritingLead : texts.clueWaitingLead,
    ),
    _dial(game),
    if (yours)
      ClueInput(
        key: const ValueKey('clue'),
        controller: controller.answerInput,
        submitLabel: texts.submitClue,
        onSubmit: controller.submitClue,
      ),
    ActionColumn(
      children: [
        if (room.you.host && !yours) AppButton(texts.skipClue(giver), onPressed: controller.skipWaiting),
        ...endOrLeave(controller, room),
      ],
    ),
  ];
}

List<Widget> _guessing(AppController controller, RoomView room, PunktlandungView game) {
  final yours = _givesClue(room, game);
  final done = game.tippedIds.toSet();
  final waitingFor = [
    for (final p in room.players)
      if (game.participantIds.contains(p.id) && p.id != game.clueGiverId && p.connected && !done.contains(p.id)) p.name,
  ];
  final progress = texts.haveGuessed(done.length, done.length + waitingFor.length);
  return [
    PhaseHead(
      label: _label(game),
      title: yours ? texts.othersGuessTitle : texts.tipTitle,
      lead: yours ? texts.othersGuessLead : texts.tipLead(room.nameOf(game.clueGiverId)),
    ),
    if (yours)
      _dial(game)
    else ...[
      // Der Zeiger bewegt sich nur auf diesem Gerät, erst der Knopf schickt ihn ab
      PointerInput(
        key: ValueKey('pointer-${game.roundNumber}'),
        left: game.left,
        right: game.right,
        clue: game.clue,
        confirmed: game.yourTip,
        confirmLabel: game.yourTip == null ? texts.confirmPointer : texts.changePointer,
        onConfirm: controller.tipPosition,
      ),
      if (game.yourTip != null) Hint(texts.pointerConfirmed),
    ],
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

List<Widget> _reveal(AppController controller, RoomView room, PunktlandungView game) => [
  PhaseHead(label: _label(game), title: texts.reveal, lead: texts.clueBy(room.nameOf(game.clueGiverId))),
  _revealedDial(room, game),
  PointTable(_points(room, game)),
  ActionColumn(
    children: [
      if (room.you.host)
        AppButton.primary(texts.nextClue, onPressed: controller.nextQuestion)
      else
        Hint(texts.hostGoesToNextClue),
      ...endOrLeave(controller, room),
    ],
  ),
];

List<Widget> _gameOver(AppController controller, RoomView room, PunktlandungView game) {
  final best = game.scores.fold(0, (top, s) => math.max(top, s.score));
  final winners = [
    for (final s in game.scores)
      if (s.score == best) s.playerId,
  ];
  return [
    PhaseHead(
      label: texts.punktlandungOver,
      title: winners.length == 1
          ? texts.wins(room.nameOf(winners.first))
          : texts.tie(winners.map(room.nameOf).join(texts.and)),
      lead: texts.withPoints(best),
    ),
    PointTable(_points(room, game), title: texts.finalScore),
    // Übersprungene letzte Runde: Es gibt nichts aufzulösen
    if (game.clue != null) _revealedDial(room, game),
    ActionColumn(
      children: afterRound(controller, room, againLabel: texts.playAgain, waitingText: texts.allReadyHostCanRestart),
    ),
  ];
}

Widget _revealedDial(RoomView room, PunktlandungView game) => _dial(
  game,
  pointers: [
    for (final tip in game.tips)
      (
        position: tip.position,
        initial: pointerInitial(room.nameOf(tip.playerId)),
        yours: tip.playerId == room.you.id,
      ),
  ],
);

List<({String name, int score, int gained})> _points(RoomView room, PunktlandungView game) => [
  for (final s in game.scores) (name: room.nameOf(s.playerId), score: s.score, gained: s.gained),
];
