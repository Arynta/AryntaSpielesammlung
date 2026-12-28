// Lokaler Modus: Handy weitergeben, Karte ansehen, Tisch und Auflösung bei Impostor und Werwolf.
import 'package:material_ui/material_ui.dart';

import '../../../data/repositories/game_data.dart';
import '../../../l10n/l10n.dart';
import '../view_model/local_controller.dart';
import '../../../domain/rules/local_games.dart';
import '../../games/widgets/impostor.dart' show StartPlayer;
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

List<Widget> localPassView(LocalController local) {
  final name = local.players[local.index];
  return [
    PhaseHead(
      label: texts.cardOf(local.index + 1, local.players.length),
      title: texts.passPhoneTo(name),
      lead: texts.onlyNameMayLook(name),
    ),
    ActionColumn(
      children: [
        AppButton.primary(texts.iAmNameShowCard(name), onPressed: local.showCard),
        AppButton.quiet(texts.cancelRound, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localCardView(LocalController local) {
  final name = local.players[local.index];
  final impostor = local.impostor;
  if (impostor != null) {
    final isImpostor = impostor.knowsIsImpostor(local.index);
    return [
      // Der Name steht schon auf der Karte
      GameLabel(texts.cardOf(local.index + 1, local.players.length)),
      ImpostorCard(
        // Jeder Platz bekommt eine frische, zugedeckte Karte
        key: ValueKey(local.index),
        game: local.setup.game,
        name: name,
        onSeen: local.markCardSeen,
        content: ImpostorCardContent(
          isImpostor: isImpostor,
          word: impostor.wordFor(local.index),
          category: !isImpostor || local.setup.seesCategory ? impostor.category : null,
          fellowImpostors: [
            if (isImpostor && local.setup.impostorsSeeEachOther)
              for (final seat in impostor.impostors)
                if (seat != local.index) local.players[seat],
          ],
        ),
      ),
      if (local.cardSeen) ActionColumn(children: [AppButton.primary(texts.passOnAction, onPressed: local.passOn)]),
    ];
  }
  final deal = local.werwolf!;
  final role = deal.perPlayer[local.index];
  final last = local.index == local.players.length - 1;
  return [
    GameLabel(texts.cardOfPlayer(name)),
    CardFace(
      tone: CardTone.forTeam(role.team),
      child: RoleCardContent(
        role: gameData.cardFor(role),
        knownWolves: knownWolves(deal, local.players, local.index),
        leftoverRoles: [
          if (role.id == thief)
            for (final r in deal.leftover) r.name,
        ],
      ),
    ),
    ActionColumn(
      children: [AppButton.primary(last ? texts.hideAllHaveCards : texts.hideAndPass, onPressed: local.passOn)],
    ),
  ];
}

/// Nur bei Doppelgänger haben die Impostor ein eigenes Wort.
String _impostorLabel(LocalController local) => local.impostor!.impostorWord == null ? 'Impostor' : 'Doppelgänger';

List<Widget> localImpostorTable(LocalController local) {
  final start = local.impostor!.startPlayer;
  return [
    PhaseHead(label: _impostorLabel(local), title: texts.everyoneKnowsTheirWord, lead: texts.localImpostorLead),
    if (start != null) StartPlayer(name: local.players[start]),
    ActionColumn(
      children: [
        AppButton.primary(texts.revealAction, onPressed: local.revealImpostor),
        AppButton.quiet(texts.cancelRound, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localImpostorReveal(LocalController local) {
  final deal = local.impostor!;
  final names = [for (final seat in deal.impostors) local.players[seat]];
  return [
    PhaseHead(
      label: _impostorLabel(local),
      title: texts.reveal,
      leadParts: [
        for (var i = 0; i < names.length; i++) ...[if (i > 0) texts.and, Strong(names[i])],
        names.length == 1 ? texts.wasTheImpostorSuffix : texts.wereTheImpostorsSuffix,
      ],
    ),
    ResultWord(intro: texts.theWordWas, word: deal.word, category: deal.category),
    if (deal.impostorWord case final impostorWord?) ResultWord(intro: texts.impostorWordWas, word: impostorWord),
    ActionColumn(
      children: [
        AppButton.primary(texts.nextRound, onPressed: local.startRound),
        AppButton.quiet(texts.changeSettings, onPressed: local.backToSetup),
      ],
    ),
  ];
}

List<Widget> localWerwolfTable(LocalController local) {
  final deal = local.werwolf!;
  return [
    PhaseHead(label: texts.werwolf, title: texts.everyoneKnowsTheirRole, lead: texts.localWerwolfLead),
    ActionColumn(
      children: [
        if (local.overviewOpen) ...[
          RoleOverview(
            rows: [
              for (var i = 0; i < local.players.length; i++)
                (name: local.players[i], role: gameData.cardFor(deal.perPlayer[i])),
            ],
            leftoverRoles: [for (final r in deal.leftover) r.name],
          ),
          AppButton(texts.hideOverview, onPressed: local.hideOverview),
        ] else
          AppButton(texts.showOverview, onPressed: local.showOverview),
        AppButton.quiet(texts.redeal, onPressed: local.redeal),
        AppButton.quiet(texts.changeSettings, onPressed: local.backToSetup),
      ],
    ),
  ];
}
