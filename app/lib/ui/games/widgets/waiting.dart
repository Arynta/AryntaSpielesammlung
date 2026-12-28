// Für alle, die mitten im Spiel dazukommen. Vom laufenden Spiel schickt ihnen der Server nichts.
import 'package:flutter/widgets.dart';

import '../../../domain/models/models.dart';
import '../../../l10n/l10n.dart';
import '../../core/view_model/app_controller.dart';
import '../../core/widgets/players.dart';
import '../../core/widgets/widgets.dart';

List<Widget> waitingView(AppController controller, RoomView room) => [
  PhaseHead(
    label: room.games.where((g) => g.type == room.game).firstOrNull?.name ?? '',
    title: texts.waitingTitle,
    // Werwolf kennt keine nächste Runde, dort geht es erst über die Lobby weiter
    lead: room.phase == Phase.result
        ? texts.waitingLeadBetweenRounds
        : room.game == GameType.werwolf
        ? texts.waitingLeadLobby
        : texts.waitingLead,
  ),
  PlayerList(room: room, showReady: room.phase == Phase.result),
  ActionColumn(
    children: room.phase == Phase.result
        ? afterRound(controller, room, againLabel: texts.nextRound, waitingText: texts.allReadyHostStartsNextRound)
        : [endOrLeave(controller, room)],
  ),
];
