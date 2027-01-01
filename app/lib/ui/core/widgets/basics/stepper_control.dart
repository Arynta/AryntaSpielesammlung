// Minus, Zahl und Plus in einer Leiste, ohne Beschriftung. Die ganze Zeile mit Text ist AppStepper.
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../../themes/theme.dart';
import 'buttons.dart';
import 'rolling_number.dart';

/// Die Zahl wandert wie ein Schieber an einer Feder: je größer der Wert, desto weiter rechts. Am Anfang und
/// am Ende des Bereichs prallt sie auf, der Knopf, der nichts mehr bewirkt, verschwindet, und ein Tipp auf die
/// Zahl ruft [onReset] auf.
class StepperControl extends StatefulWidget {
  const StepperControl({
    super.key,
    required this.value,
    required this.min,
    required this.max,
    required this.onStep,
    required this.lessLabel,
    required this.moreLabel,
    this.onReset,
    this.resetLabel,
  });

  final int value;
  final int min;
  final int max;
  final ValueChanged<int> onStep;
  final String lessLabel;
  final String moreLabel;

  /// null = die Zahl lässt sich nicht antippen.
  final VoidCallback? onReset;
  final String? resetLabel;

  @override
  State<StepperControl> createState() => _StepperControlState();
}

class _StepperControlState extends State<StepperControl> with SingleTickerProviderStateMixin {
  static const _gap = 4.0;

  /// Schmaler wird ein Knopf in Ruhe nicht, solange er etwas bewirkt, sonst trifft man ihn schlecht.
  static const _minButtonWidth = 44.0;

  /// Platz für beide Knöpfe und die Lücken. Den Rest neben [_minButtonWidth] hat die Zahl zum Wandern.
  static const _travel = 120.0;

  static final _spring = SpringDescription.withDampingRatio(mass: 1, stiffness: 230, ratio: 0.37);

  /// Anstoß in Pixeln pro Sekunde. Ein Schritt ist oft nur 2 Pixel weit, ohne Anstoß sähe man die Feder nicht.
  static const _stepKick = 140.0;

  /// Beim schnellen Tippen auf Plus landet der Finger am Ende auf der Zahl. So lange setzt sie nicht zurück.
  static const _resetDelay = Duration(milliseconds: 350);

  late final AnimationController _numberLeft;

  bool get _canLess => widget.value > widget.min;
  bool get _canMore => widget.value < widget.max;
  bool get _atLimit => !_canLess || !_canMore;

  bool get _canReset {
    final elapsed = _numberLeft.lastElapsedDuration;
    final arrived = !_numberLeft.isAnimating || (elapsed != null && elapsed >= _resetDelay);
    return _atLimit && widget.onReset != null && arrived;
  }

  double get _restingLeft {
    if (!_canLess && !_canMore) return _travel / 2;
    if (!_canLess) return 0;
    if (!_canMore) return _travel;
    const edge = _minButtonWidth + _gap;
    return edge + (widget.value - widget.min) / (widget.max - widget.min) * (_travel - 2 * edge);
  }

  @override
  void initState() {
    super.initState();
    _numberLeft = AnimationController.unbounded(vsync: this, value: _restingLeft);
  }

  @override
  void didUpdateWidget(StepperControl oldWidget) {
    super.didUpdateWidget(oldWidget);

    final unchanged = widget.value == oldWidget.value && widget.min == oldWidget.min && widget.max == oldWidget.max;
    if (unchanged) return;

    if (MediaQuery.disableAnimationsOf(context)) {
      _numberLeft.value = _restingLeft;
      return;
    }
    final kick = _atLimit ? 0 : _stepKick * (widget.value - oldWidget.value).sign;
    _numberLeft.animateWith(
      SpringSimulation(_spring, _numberLeft.value, _restingLeft, _numberLeft.velocity + kick, snapToEnd: true),
    );
  }

  @override
  void dispose() {
    _numberLeft.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final textScaler = MediaQuery.textScalerOf(context);
    final numberWidth = textScaler.scale(40);
    return SizedBox(
      width: _travel + numberWidth,
      height: math.max(40, textScaler.scale(26) + 4),
      child: AnimatedBuilder(
        animation: _numberLeft,
        child: _NumberBox(widget.value),
        builder: (context, number) {
          final left = _numberLeft.value;
          final right = _travel - left;
          // Über den Rand hinaus geht es nicht, stattdessen wird die Zahl beim Aufprall gestaucht
          final numberLeft = math.max(0.0, left);
          final numberRight = math.max(0.0, right);
          return Stack(
            children: [
              Positioned(
                left: 0,
                top: 0,
                bottom: 0,
                width: math.max(0, left - _gap),
                child: _StepButton(
                  '−',
                  semanticLabel: widget.lessLabel,
                  onPressed: _canLess ? () => widget.onStep(-1) : null,
                ),
              ),
              Positioned(left: numberLeft, right: numberRight, top: 0, bottom: 0, child: number!),
              Positioned(
                right: 0,
                top: 0,
                bottom: 0,
                width: math.max(0, right - _gap),
                child: _StepButton(
                  '+',
                  semanticLabel: widget.moreLabel,
                  onPressed: _canMore ? () => widget.onStep(1) : null,
                ),
              ),
              if (_canReset)
                Positioned(
                  left: numberLeft,
                  right: numberRight,
                  top: 0,
                  bottom: 0,
                  child: Pressable(
                    onPressed: widget.onReset,
                    semanticLabel: widget.resetLabel,
                    child: const SizedBox.expand(),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

class _StepButton extends StatelessWidget {
  const _StepButton(this.label, {required this.semanticLabel, required this.onPressed});

  final String label;
  final String semanticLabel;
  final VoidCallback? onPressed;

  /// Darunter passt das Zeichen nicht mehr ganz hinein.
  static const _clipBelow = 30.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) => ClipRect(
      // Nur beim Auf- und Zugehen abschneiden, sonst fehlt der Rahmen für den Tastaturfokus
      clipBehavior: constraints.maxWidth < _clipBelow ? Clip.hardEdge : Clip.none,
      child: AppButton(label, small: true, width: double.infinity, semanticLabel: semanticLabel, onPressed: onPressed),
    ),
  );
}

class _NumberBox extends StatelessWidget {
  const _NumberBox(this.value);

  final int value;

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Semantics(
      liveRegion: true,
      label: '$value',
      excludeSemantics: true,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: p.surface,
          border: Border.all(color: p.line, width: 2),
          borderRadius: BorderRadius.circular(10),
        ),
        child: Padding(
          padding: const EdgeInsets.all(3),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: RollingNumber(value, style: const TextStyle(fontSize: 20)),
          ),
        ),
      ),
    );
  }
}
