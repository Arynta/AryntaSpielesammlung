// Bausteine für Punktlandung: Skala mit Vorlesetext, Hinweisfeld und Zeiger.
import 'package:material_ui/material_ui.dart';

import '../../../../data/repositories/game_data.dart';
import '../../../../l10n/l10n.dart';
import '../widgets.dart';
import 'punktlandung_dial.dart';

/// Skala zum Ansehen. Mit [target] erscheinen die Streifen ums Ziel.
class PunktlandungScale extends StatelessWidget {
  const PunktlandungScale({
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
    return PunktlandungDial(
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
        maxLength: PunktlandungRules.maxClueLength,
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
    required this.confirmLabel,
    required this.onConfirm,
    this.confirmed,
  });

  final String left;
  final String right;
  final String? clue;
  final String confirmLabel;
  final ValueChanged<int> onConfirm;

  /// Die schon festgelegte Stelle.
  final int? confirmed;

  @override
  State<PointerInput> createState() => _PointerInputState();
}

class _PointerInputState extends State<PointerInput> {
  late int _position = widget.confirmed ?? PunktlandungRules.scaleEnd ~/ 2;

  void _move(int position) => setState(() => _position = position);

  @override
  Widget build(BuildContext context) => Gap(
    children: [
      PunktlandungDial(
        left: widget.left,
        right: widget.right,
        clue: widget.clue,
        pointers: [(position: _position, initial: '', yours: true)],
        onMoved: _move,
      ),
      Semantics(
        label: texts.yourPointer,
        child: Slider(
          value: _position.toDouble(),
          max: PunktlandungRules.scaleEnd.toDouble(),
          divisions: PunktlandungRules.scaleEnd,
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
