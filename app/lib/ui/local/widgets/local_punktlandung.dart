// Lokaler Modus: Punktlandung.
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../l10n/l10n.dart';
import '../view_model/local_controller.dart';
import '../../../domain/rules/local_games.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

String _label(PunktlandungMatch match) => texts.punktlandungRoundLabel(match.index + 1, match.pairs.length);

/// Ohne eingegebenen Namen mit Nummer, sonst stünde an jedem Zeiger nur ein S für „Spieler“.
String _pointerLabel(String name, int seat) =>
    name == texts.playerNumber(seat + 1) ? '${pointerInitial(name)}${seat + 1}' : pointerInitial(name);

List<Widget> localDialPass(LocalController local, PunktlandungMatch match) {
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
        AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localDialClue(LocalController local, PunktlandungMatch match) => [
  PhaseHead(
    label: _label(match),
    title: texts.yourClueName(local.players[local.index]),
    lead: texts.clueWritingLead,
  ),
  PunktlandungScale(left: match.pair.left, right: match.pair.right, target: match.target),
  ClueInput(
    key: const ValueKey('local-clue'),
    controller: local.answerInput,
    submitLabel: texts.submitAndPass,
    onSubmit: local.submitClue,
  ),
];

List<Widget> localDialGuess(LocalController local, PunktlandungMatch match) => [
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
    confirmLabel: texts.guessAndPass,
    onConfirm: local.confirmPointer,
  ),
];

List<Widget> localDialReveal(LocalController local, PunktlandungMatch match) {
  final over = local.stage == Stage.dialOver;
  final scale = PunktlandungScale(
    left: match.pair.left,
    right: match.pair.right,
    clue: match.clue,
    target: match.target,
    pointers: [
      for (var seat = 0; seat < local.players.length; seat++)
        if (match.tips[seat] case final position?)
          (position: position, initial: _pointerLabel(local.players[seat], seat), yours: false),
    ],
  );
  final points = PointTable([
    for (var seat = 0; seat < local.players.length; seat++)
      (name: local.players[seat], score: match.scores[seat], gained: match.gained[seat]),
  ], title: over ? texts.finalScore : texts.points);

  if (!over) {
    return [
      PhaseHead(label: _label(match), title: texts.reveal, lead: texts.clueBy(local.players[match.clueGiver])),
      scale,
      points,
      ActionColumn(
        children: [
          AppButton.primary(texts.nextClue, onPressed: local.nextClue),
          AppButton.quiet(texts.cancelGame, onPressed: local.backToSetup),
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
      label: texts.punktlandungOver,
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
