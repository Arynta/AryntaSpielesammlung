// Lokaler Modus: Wavelength.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../l10n/l10n.dart';
import '../view_model/local_controller.dart';
import '../../../domain/rules/local_games.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

String _label(WavelengthMatch match) => texts.wavelengthRoundLabel(match.index + 1, match.pairs.length);

/// Ohne eingegebenen Namen mit Nummer, sonst stünde an jedem Zeiger nur ein S für „Spieler“.
String _pointerLabel(String name, int seat) =>
    name == texts.playerNumber(seat + 1) ? '${pointerInitial(name)}${seat + 1}' : pointerInitial(name);

PlayerMark _markOf(LocalController local, int seat) =>
    (initial: _pointerLabel(local.players[seat], seat), color: playerColor(seat));

Widget _cancelGame(LocalController local) => AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup);

List<Widget> localDialPass(LocalController local, WavelengthMatch match) {
  final name = local.players[local.index];
  return [
    PhaseHead(
      label: _label(match),
      title: texts.passPhoneTo(name),
      lead: '${match.clue == null ? texts.nowGivingClue : texts.nowGuessing} ${texts.onlyNameMayLook(name)}',
    ),
    ActionColumn(
      children: [
        AppButton.primary(texts.iAmNameShowScale(name), onPressed: local.showDialTurn),
        _cancelGame(local),
      ],
    ),
  ];
}

List<Widget> localDialClue(LocalController local, WavelengthMatch match) => [
  PhaseHead(
    label: _label(match),
    title: texts.yourClueName(local.players[local.index]),
    lead: texts.clueWritingLead,
  ),
  WavelengthScale(left: match.pair.left, right: match.pair.right, target: match.target),
  ClueInput(
    key: const ValueKey('local-clue'),
    controller: local.answerInput,
    submitLabel: texts.submitAndPass,
    onSubmit: local.submitClue,
  ),
  ActionColumn(children: [_cancelGame(local)]),
];

List<Widget> localDialGuess(LocalController local, WavelengthMatch match) => [
  PhaseHead(
    label: _label(match),
    title: texts.whereIsItName(local.players[local.index]),
    lead: texts.tipLead(local.players[match.clueGiver]),
  ),
  PointerInput(
    key: ValueKey('local-pointer-${match.index}-${local.index}'),
    left: match.pair.left,
    right: match.pair.right,
    clue: match.clue,
    color: playerColor(local.index),
    confirmLabel: texts.guessAndPass,
    onConfirm: local.confirmPointer,
  ),
  ActionColumn(children: [_cancelGame(local)]),
];

List<Widget> localDialReveal(LocalController local, WavelengthMatch match) {
  final over = local.stage == Stage.dialOver;
  final scale = WavelengthScale(
    left: match.pair.left,
    right: match.pair.right,
    clue: match.clue,
    target: match.target,
    pointers: [
      for (var seat = 0; seat < local.players.length; seat++)
        if (match.tips[seat] case final position?) (position: position, mark: _markOf(local, seat)),
    ],
  );
  final points = PointTable(
    [
      for (var seat = 0; seat < local.players.length; seat++)
        (name: local.players[seat], score: match.scores[seat], gained: match.gained[seat]),
    ],
    title: over ? texts.finalScore : texts.points,
    badges: [for (var seat = 0; seat < local.players.length; seat++) PlayerBadge(_markOf(local, seat))],
  );

  if (!over) {
    return [
      PhaseHead(label: _label(match), title: texts.reveal, lead: texts.clueBy(local.players[match.clueGiver])),
      scale,
      points,
      ActionColumn(
        children: [
          AppButton.primary(texts.nextClue, onPressed: local.nextClue),
          _cancelGame(local),
        ],
      ),
    ];
  }

  final best = match.scores.reduce(math.max);
  final winners = [
    for (var seat = 0; seat < local.players.length; seat++)
      if (match.scores[seat] == best) local.players[seat],
  ];
  return [
    PhaseHead(
      label: texts.wavelengthOver,
      title: winners.length == 1 ? texts.wins(winners.first) : texts.tie(winners.join(texts.and)),
      lead: texts.withPoints(best),
    ),
    points,
    scale,
    ActionColumn(
      children: [
        AppButton.primary(texts.playAgain, onPressed: local.startRound),
        AppButton.quiet(texts.changeSettings, onPressed: local.backToSetup),
      ],
    ),
  ];
}
