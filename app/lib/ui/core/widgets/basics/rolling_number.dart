// Zahl, die beim Wechsel weiterrollt.
import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../../themes/theme.dart';

/// Wird [value] größer, kommt die neue Zahl von oben, wird es kleiner, von unten.
/// Ohne Animationen (Systemeinstellung) wechselt sie sofort.
class RollingNumber extends StatefulWidget {
  const RollingNumber(this.value, {super.key, this.style});

  final int value;
  final TextStyle? style;

  @override
  State<RollingNumber> createState() => _RollingNumberState();
}

class _RollingNumberState extends State<RollingNumber> {
  bool _rising = true;

  @override
  void didUpdateWidget(RollingNumber oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.value != oldWidget.value) _rising = widget.value > oldWidget.value;
  }

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
    duration: context.motion(250),
    transitionBuilder: (child, animation) {
      final entersFromTop = _rising == (child.key == ValueKey(widget.value));
      return _Roll(animation: animation, startOffset: entersFromTop ? -0.5 : 0.5, child: child);
    },
    child: Text('${widget.value}', key: ValueKey(widget.value), maxLines: 1, style: widget.style),
  );
}

class _Roll extends AnimatedWidget {
  const _Roll({required Animation<double> animation, required this.startOffset, required this.child})
    : super(listenable: animation);

  static const _maxBlur = 3.0;

  /// Anteil der Zifferhöhe.
  final double startOffset;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final animation = listenable as Animation<double>;
    final remaining = 1 - animation.value;
    return FadeTransition(
      opacity: animation,
      child: FractionalTranslation(
        translation: Offset(0, startOffset * remaining),
        child: ImageFiltered(
          enabled: remaining > 0,
          imageFilter: ImageFilter.blur(sigmaX: _maxBlur * remaining, sigmaY: _maxBlur * remaining),
          child: child,
        ),
      ),
    );
  }
}
