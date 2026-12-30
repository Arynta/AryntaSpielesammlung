// Online-Ansichten für Punktlandung: Hinweis geben, Zeiger stellen, Auflösung und Spielende.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../core/view_model/app_controller.dart';
import '../../../data/repositories/game_data.dart';
import '../../../domain/models/models.dart';
import '../../../l10n/l10n.dart';
import '../../core/widgets/players.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';
import 'punktlandung_dial.dart';

List<Widget> punktlandungView(AppController controller, RoomView room, PunktlandungView game) => switch (room.phase) {
  Phase.writing => _writing(controller, room, game),
  Phase.guessing => _guessing(controller, room, game),
  Phase.reveal => _reveal(controller, room, game),
  _ => _gameOver(controller, room, game),
};

String _label(PunktlandungView game) => texts.punktlandungRoundLabel(game.roundNumber, game.roundCount);

bool _givesClue(RoomView room, PunktlandungView game) => game.clueGiverId == room.you.id;

/// Mit den Streifen ums Ziel, wenn man es kennen darf.
Widget _dial(PunktlandungView game, {List<DialPointer> pointers = const []}) {
  final target = game.target;
  final ends = texts.dialEnds(game.left, game.right);
  return PunktlandungDial(
    left: game.left,
    right: game.right,
    clue: game.clue,
    target: target,
    pointers: pointers,
    semanticLabel: target == null ? ends : '$ends ${texts.dialTarget(target)}',
  );
}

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
      SettingsGroup(
        key: const ValueKey('clue'),
        children: [
          AppField(
            label: texts.yourClue,
            controller: controller.answerInput,
            hint: texts.yourClueHint,
            maxLength: PunktlandungRules.maxClueLength,
            onSubmitted: controller.submitClue,
          ),
          AppButton.primary(texts.submitClue, onPressed: controller.submitClue),
        ],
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
    else
      _PointerInput(key: ValueKey('pointer-${game.roundNumber}'), game: game, onConfirm: controller.tipPosition),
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

/// Der Zeiger bewegt sich nur auf diesem Gerät, erst der Knopf schickt ihn ab.
class _PointerInput extends StatefulWidget {
  const _PointerInput({super.key, required this.game, required this.onConfirm});

  final PunktlandungView game;
  final ValueChanged<int> onConfirm;

  @override
  State<_PointerInput> createState() => _PointerInputState();
}

class _PointerInputState extends State<_PointerInput> {
  late int _position = widget.game.yourTip ?? PunktlandungRules.scaleEnd ~/ 2;

  void _move(int position) => setState(() => _position = position);

  @override
  Widget build(BuildContext context) {
    final game = widget.game;
    final confirmed = game.yourTip;
    return Gap(
      children: [
        PunktlandungDial(
          left: game.left,
          right: game.right,
          clue: game.clue,
          pointers: [(position: _position, initial: '', yours: true)],
          onMoved: _move,
        ),
        Semantics(
          label: texts.yourPointer,
          child: Slider(
            value: _position.toDouble(),
            max: PunktlandungRules.scaleEnd.toDouble(),
            divisions: PunktlandungRules.scaleEnd,
            semanticFormatterCallback: (value) => texts.pointerBetween(value.round(), game.left, game.right),
            onChanged: (value) => _move(value.round()),
          ),
        ),
        AppButton.primary(
          confirmed == null ? texts.confirmPointer : texts.changePointer,
          onPressed: _position == confirmed ? null : () => widget.onConfirm(_position),
        ),
        if (confirmed != null) Hint(texts.pointerConfirmed),
      ],
    );
  }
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
        initial: room.nameOf(tip.playerId).characters.first.toUpperCase(),
        yours: tip.playerId == room.you.id,
      ),
  ],
);

List<({String name, int score, int gained})> _points(RoomView room, PunktlandungView game) => [
  for (final s in game.scores) (name: room.nameOf(s.playerId), score: s.score, gained: s.gained),
];
