// Wann ein Handy im Online-Spiel tönt oder vibriert, abgelesen am Wechsel von einem Raumzustand zum nächsten.
import '../models/models.dart';

enum Signal { none, beep, vibrate }

Signal signalFor(RoomView? before, RoomView now) {
  if (before == null || before.code != now.code) return Signal.none;
  if (_tabuTimeIsUp(before, now)) {
    // Nur ein Handy tönt, sonst piept der ganze Tisch durcheinander
    return before.tabu?.explainerId == now.you.id ? Signal.beep : Signal.vibrate;
  }
  return _firstBuzz(before, now) ? Signal.beep : Signal.none;
}

/// Ein gewonnenes Spiel endet mit [Phase.result], nur eine abgelaufene Zeit führt zum nächsten Zug.
/// Nach einem abgebrochenen Zug bleibt die Zugnummer gleich.
bool _tabuTimeIsUp(RoomView before, RoomView now) =>
    before.phase == Phase.turn && now.phase == Phase.turnReady && now.round != before.round;

/// Die Reihenfolge schickt der Server nur der Spielleitung, also tönt auch nur ihr Handy.
bool _firstBuzz(RoomView before, RoomView now) =>
    before.buzzer?.presses.isEmpty == true && now.buzzer?.presses.isNotEmpty == true;
