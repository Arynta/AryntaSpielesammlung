// Weiches Scrollen mit dem Mausrad. Flutter springt sonst bei jeder Raste ein ganzes Stück.
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

/// Lässt den senkrechten Scrollbereich in [child] nach dem Mausrad weich ausgleiten. Der Scrollbereich darf dafür
/// keinen eigenen Controller haben. Wischen mit dem Finger bleibt, wie es das Gerät vorgibt.
/// Ohne Animationen (Systemeinstellung) springt er wie gewohnt.
class SmoothScroll extends StatefulWidget {
  const SmoothScroll({super.key, required this.child});

  final Widget child;

  @override
  State<SmoothScroll> createState() => _SmoothScrollState();
}

class _SmoothScrollState extends State<SmoothScroll> {
  final _controller = _SmoothScrollController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => PrimaryScrollController(
    controller: _controller,
    automaticallyInheritForPlatforms: TargetPlatform.values.toSet(),
    child: widget.child,
  );
}

class _SmoothScrollController extends ScrollController {
  @override
  ScrollPosition createScrollPosition(ScrollPhysics physics, ScrollContext context, ScrollPosition? oldPosition) =>
      _SmoothScrollPosition(physics: physics, context: context, oldPosition: oldPosition);
}

class _SmoothScrollPosition extends ScrollPositionWithSingleContext {
  _SmoothScrollPosition({required super.physics, required super.context, super.oldPosition});

  ScrollActivity? _glide;
  double _target = 0;

  @override
  void pointerScroll(double delta) {
    final notificationContext = context.notificationContext;
    final reduceMotion = notificationContext != null && MediaQuery.disableAnimationsOf(notificationContext);
    if (delta == 0 || reduceMotion) {
      super.pointerScroll(delta);
      return;
    }

    // Schnelles Drehen zählt zusammen, auch wenn die Seite noch unterwegs ist
    final isGliding = _glide != null && activity == _glide;
    final start = isGliding ? _target : pixels;
    _target = (start + delta).clamp(minScrollExtent, maxScrollExtent);
    updateUserScrollDirection(delta < 0 ? ScrollDirection.forward : ScrollDirection.reverse);
    // false: Knöpfe bleiben auch während des Gleitens antippbar
    final glide = BallisticScrollActivity(this, _GlideSimulation(pixels, _target), context.vsync, false);
    _glide = glide;
    beginActivity(glide);
  }
}

/// Erst schnell, dann immer langsamer: In jedem Moment ist das Tempo proportional zum Rest des Weges.
class _GlideSimulation extends Simulation {
  _GlideSimulation(this.start, this.target);

  /// Entspricht 10 % des Restwegs pro Bild bei 60 Bildern pro Sekunde.
  static const _ratePerSecond = 6.0;

  /// Ab diesem Restweg in Pixeln ist das Ziel erreicht.
  static const _closeEnough = 0.5;

  final double start;
  final double target;

  double _remaining(double time) => (target - start) * math.exp(-_ratePerSecond * time);

  @override
  double x(double time) => isDone(time) ? target : target - _remaining(time);

  @override
  double dx(double time) => isDone(time) ? 0 : _ratePerSecond * _remaining(time);

  @override
  bool isDone(double time) => _remaining(time).abs() < _closeEnough;
}
