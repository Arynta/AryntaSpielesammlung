// Online-Ansicht für Werwolf: Nacht und Tag, eigene Rolle oder Übersicht der Spielleitung.
import 'package:material_ui/material_ui.dart';

import '../../core/view_model/app_controller.dart';
import '../../../domain/models/models.dart';
import '../../../l10n/l10n.dart';
import '../../core/widgets/players.dart';
import '../../core/widgets/shared.dart';
import '../../core/widgets/widgets.dart';

List<Widget> werwolfView(AppController controller, RoomView room, WerwolfView werwolf) {
  final night = room.phase == Phase.night;
  final role = werwolf.role;
  return [
    PhaseHead(
      label: texts.werwolf,
      title: night ? texts.werwolfNight(room.round) : texts.werwolfDay(room.round),
      lead: night ? texts.werwolfNightLead : texts.werwolfDayLead,
    ),
    if (werwolf.nightCalls.isNotEmpty) NightCallList(key: ValueKey(room.round), calls: werwolf.nightCalls),
    if (werwolf.gameMaster)
      RoleOverview(
        rows: [for (final a in werwolf.overview ?? <RoleAssignment>[]) (name: a.playerName, role: a.role)],
        leftoverRoles: werwolf.leftoverRoles,
      )
    else if (role != null)
      SecretCard(
        key: const ValueKey('secret'),
        tone: CardTone.forTeam(role.team),
        what: texts.toSeeYourRole,
        content: RoleCardContent(role: role, knownWolves: werwolf.knownWolves, leftoverRoles: werwolf.leftoverRoles),
      ),
    PlayerList(room: room, onSetAlive: room.you.host ? controller.setAlive : null),
    if (room.you.host) Hint(texts.markDeadHint),
    ActionColumn(
      children: [
        if (room.you.host) ...[
          AppButton.primary(night ? texts.toDay : texts.toNight, onPressed: controller.nextPhase),
          AppButton.quiet(texts.endGame, onPressed: controller.backToLobby),
        ] else
          AppButton.quiet(texts.leaveRoom, onPressed: controller.leave),
      ],
    ),
  ];
}

/// Spickzettel der Spielleitung: wen sie nachts der Reihe nach aufruft. Die Häkchen gelten nur für diese Nacht
/// und nur auf diesem Handy.
class NightCallList extends StatefulWidget {
  const NightCallList({super.key, required this.calls});

  final List<NightCall> calls;

  @override
  State<NightCallList> createState() => _NightCallListState();
}

class _NightCallListState extends State<NightCallList> {
  final _done = <String>{};

  String _who(NightCall call) {
    if (call.dead) return texts.nightCallDead;
    return call.playerNames.isEmpty ? texts.nightCallInMiddle : call.playerNames.join(', ');
  }

  @override
  Widget build(BuildContext context) => Gap(
    spacing: 8,
    children: [
      SectionTitle(texts.nightCalls),
      for (final call in widget.calls)
        AppCheck(
          key: ValueKey(call.roleId),
          value: _done.contains(call.roleId),
          onChanged: (done) => setState(() => done ? _done.add(call.roleId) : _done.remove(call.roleId)),
          label: '${call.name} · ${_who(call)}',
          description: call.task,
        ),
    ],
  );
}
