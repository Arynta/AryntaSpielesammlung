// Bausteine für Wavelength: Skala mit Vorlesetext, Hinweisfeld und Zeiger.
import 'package:material_ui/material_ui.dart';

import '../../../../data/repositories/game_data.dart';
import '../../../../l10n/l10n.dart';
import '../../themes/theme.dart';
import '../widgets.dart';
import 'wavelength_dial.dart';

/// Skala zum Ansehen. Mit [target] erscheinen die Streifen ums Ziel.
class WavelengthScale extends StatelessWidget {
  const WavelengthScale({
    super.key,
    required this.left,
    required this.right,
    this.clue,
    this.target,
    this.pointers = const [],
  });

  final String left;
  final String right;
  final String? clue;
  final int? target;
  final List<DialPointer> pointers;

  @override
  Widget build(BuildContext context) {
    final ends = texts.dialEnds(left, right);
    return WavelengthDial(
      left: left,
      right: right,
      clue: clue,
      target: target,
      pointers: pointers,
      semanticLabel: target == null ? ends : '$ends ${texts.dialTarget(target!)}',
    );
  }
}

/// Der Buchstabe am Zeiger, bei der Auflösung.
String pointerInitial(String name) => name.characters.first.toUpperCase();

/// [seat] ist der Platz in der Spielrunde, damit die Farbe auf jedem Handy dieselbe ist.
Color playerColor(int seat) => playerColors[seat % playerColors.length];

/// Das Zeichen vom Zeiger, zum Wiederfinden in der Punkteliste.
class PlayerBadge extends StatelessWidget {
  const PlayerBadge(this.mark, {super.key});

  final PlayerMark mark;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Container(
      width: 30,
      height: 30,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: mark.color,
        shape: BoxShape.circle,
        border: Border.all(color: Colors.white, width: 1.5),
      ),
      child: Text(
        mark.initial,
        textScaler: TextScaler.noScaling,
        style: TextStyle(
          color: Colors.white,
          fontSize: markFontSize(mark.initial),
          height: 1,
          fontWeight: FontWeight.w700,
        ),
      ),
    ),
  );
}

class ClueInput extends StatelessWidget {
  const ClueInput({super.key, required this.controller, required this.submitLabel, required this.onSubmit});

  final TextEditingController controller;
  final String submitLabel;
  final VoidCallback onSubmit;

  @override
  Widget build(BuildContext context) => SettingsGroup(
    children: [
      AppField(
        label: texts.yourClue,
        controller: controller,
        hint: texts.yourClueHint,
        maxLength: WavelengthRules.maxClueLength,
        onSubmitted: onSubmit,
      ),
      AppButton.primary(submitLabel, onPressed: onSubmit),
    ],
  );
}

/// Zeiger zum Ziehen oder per Regler. Erst der Knopf legt ihn fest.
class PointerInput extends StatefulWidget {
  const PointerInput({
    super.key,
    required this.left,
    required this.right,
    required this.clue,
    required this.color,
    required this.confirmLabel,
    required this.onConfirm,
    this.confirmed,
  });

  final String left;
  final String right;
  final String? clue;
  final Color color;
  final String confirmLabel;
  final ValueChanged<int> onConfirm;

  /// Die schon festgelegte Stelle.
  final int? confirmed;

  @override
  State<PointerInput> createState() => _PointerInputState();
}

class _PointerInputState extends State<PointerInput> {
  late int _position = widget.confirmed ?? WavelengthRules.scaleEnd ~/ 2;

  void _move(int position) => setState(() => _position = position);

  @override
  Widget build(BuildContext context) => Gap(
    children: [
      WavelengthDial(
        left: widget.left,
        right: widget.right,
        clue: widget.clue,
        pointers: [(position: _position, mark: (initial: '', color: widget.color))],
        onMoved: _move,
      ),
      Semantics(
        label: texts.yourPointer,
        child: Slider(
          value: _position.toDouble(),
          max: WavelengthRules.scaleEnd.toDouble(),
          divisions: WavelengthRules.scaleEnd,
          semanticFormatterCallback: (value) => texts.pointerBetween(value.round(), widget.left, widget.right),
          onChanged: (value) => _move(value.round()),
        ),
      ),
      AppButton.primary(
        widget.confirmLabel,
        onPressed: _position == widget.confirmed ? null : () => widget.onConfirm(_position),
      ),
    ],
  );
}
