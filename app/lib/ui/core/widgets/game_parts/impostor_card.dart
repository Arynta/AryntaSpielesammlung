// Impostor-Karte: Vorne eine Spielerfigur, darunter das Wort. Wer die Figur hochzieht, sieht es.
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../../data/repositories/game_data.dart';
import '../../../../domain/models/models.dart';
import '../../../../l10n/l10n.dart';
import '../../themes/theme.dart';
import '../widgets.dart';
import 'cards.dart';

final _figureDecks = <GameType, List<String>>{};

/// Zufällige Figur. Neu gemischt wird erst, wenn alle dran waren, damit sich selten eine doppelt.
String _drawFigure(GameType game) {
  final deck = _figureDecks.putIfAbsent(game, () => []);
  if (deck.isEmpty) deck.addAll([...playerCards[game]!]..shuffle());
  return deck.removeLast();
}

/// Die Karte bleibt nur offen, solange man sie oben hält. Beim Loslassen fällt das Cover zurück.
class ImpostorCard extends StatefulWidget {
  const ImpostorCard({super.key, required this.game, required this.name, required this.content, this.onSeen});

  /// Impostor oder Doppelgänger, bestimmt die Figuren.
  final GameType game;

  /// Steht oben auf dem Cover.
  final String name;
  final ImpostorCardContent content;

  /// Wird gerufen, sobald das Cover weit genug oben ist, um das Wort zu lesen. Kann mehrmals kommen.
  final VoidCallback? onSeen;

  @override
  State<ImpostorCard> createState() => _ImpostorCardState();
}

class _ImpostorCardState extends State<ImpostorCard> with SingleTickerProviderStateMixin {
  /// So weit lässt sich das Cover hochziehen, gemessen an der Kartenhöhe.
  static const _maxLift = 0.8;

  /// Anteil von [_maxLift], ab dem das Wort zu lesen ist.
  static const _seenAt = 0.35;
  static const _maxWidth = 340.0;
  static const _aspectRatio = 2 / 3;

  /// 0 = zugedeckt, 1 = ganz hochgezogen.
  late final AnimationController _lift = AnimationController(vsync: this)
    ..addListener(() {
      if (_lift.value >= _seenAt) widget.onSeen?.call();
    });

  /// Deckt die Karte auch zu, wenn das Fenster den Fokus verliert.
  late final AppLifecycleListener _lifecycle = AppLifecycleListener(onInactive: () => _lift.value = 0);

  bool _focused = false;

  late final String _image = _drawFigure(widget.game);

  @override
  void initState() {
    super.initState();
    _lifecycle;
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    _lift.dispose();
    super.dispose();
  }

  void _slide(double target) => _lift.animateTo(target, duration: context.motion(220), curve: Curves.easeOut);

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final key = event.logicalKey;
    if (key != LogicalKeyboardKey.space && key != LogicalKeyboardKey.enter) return KeyEventResult.ignored;
    if (event is KeyDownEvent) _slide(1);
    if (event is KeyUpEvent) _slide(0);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    spacing: 16,
    children: [
      LayoutBuilder(
        builder: (context, constraints) {
          // Auf niedrigen Bildschirmen schmaler, damit Karte und Knopf zusammen sichtbar bleiben
          final tallest = MediaQuery.sizeOf(context).height * 0.64;
          final width = [constraints.maxWidth, _maxWidth, tallest * _aspectRatio].reduce((a, b) => a < b ? a : b);
          final height = width / _aspectRatio;
          return Center(
            child: SizedBox(width: width, height: height, child: _card(height)),
          );
        },
      ),
      Hint(texts.dragCardHint, textAlign: TextAlign.center),
    ],
  );

  Widget _card(double height) => Focus(
    onKeyEvent: _onKey,
    onFocusChange: (focused) {
      if (!focused) _slide(0);
      setState(() => _focused = focused && FocusManager.instance.highlightMode == FocusHighlightMode.traditional);
    },
    child: GestureDetector(
      // Hält die Geste fest, damit die Seite unter dem Finger nicht wegscrollt
      // Ab dem Aufsetzen zählen, sonst hinkt das Cover dem Finger hinterher
      dragStartBehavior: DragStartBehavior.down,
      onVerticalDragUpdate: (drag) => _lift.value -= drag.delta.dy / (height * _maxLift),
      onVerticalDragEnd: (_) => _slide(0),
      onVerticalDragCancel: () => _slide(0),
      excludeFromSemantics: true,
      child: MouseRegion(
        cursor: SystemMouseCursors.grab,
        child: FocusRing(
          show: _focused,
          radius: 24,
          child: AnimatedBuilder(
            animation: _lift,
            builder: (context, _) {
              final open = _lift.value > 0;
              return Semantics(
                button: true,
                label: open ? null : '${widget.name}, ${texts.revealCard}',
                excludeSemantics: !open,
                // Screenreader können nicht ziehen, bei ihnen schaltet Antippen um
                onTap: () => _slide(open ? 0 : 1),
                child: Stack(
                  clipBehavior: Clip.none,
                  fit: StackFit.expand,
                  children: [
                    // Zugedeckt gibt es das Wort gar nicht erst, so blitzt nichts durch
                    _Back(content: open ? widget.content : null),
                    Transform.translate(
                      offset: Offset(0, -_lift.value * height * _maxLift),
                      child: _Cover(image: _image, name: widget.name),
                    ),
                  ],
                ),
              );
            },
          ),
        ),
      ),
    ),
  );
}

/// Fläche unter dem Cover. Das Wort steht unten, damit man schon beim halben Hochziehen herankommt.
class _Back extends StatelessWidget {
  const _Back({required this.content});

  final ImpostorCardContent? content;

  @override
  Widget build(BuildContext context) {
    final content = this.content;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: const Color(0xFF0B0A09),
        borderRadius: BorderRadius.circular(24),
        boxShadow: [BoxShadow(color: Colors.black.withValues(alpha: 0.5), blurRadius: 24, offset: const Offset(0, 10))],
      ),
      child: content == null
          ? null
          : Padding(
              padding: const EdgeInsets.all(20),
              child: Align(
                alignment: const Alignment(0, 0.7),
                child: LayoutBuilder(
                  // Lange Wörter und viele Mitspieler werden kleiner statt abgeschnitten
                  builder: (context, constraints) => FittedBox(
                    fit: BoxFit.scaleDown,
                    child: SizedBox(
                      width: constraints.maxWidth,
                      child: DefaultTextStyle.merge(
                        textAlign: TextAlign.center,
                        style: const TextStyle(color: Colors.white),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          spacing: 16,
                          children: [
                            Icon(
                              content.isImpostor ? Icons.theater_comedy : Icons.check_circle,
                              size: 64,
                              color: content.isImpostor ? const Color(0xFFE5534B) : const Color(0xFFEDE6D6),
                            ),
                            content,
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
    );
  }
}

class _Cover extends StatelessWidget {
  const _Cover({required this.image, required this.name});

  final String image;
  final String name;

  @override
  Widget build(BuildContext context) => Container(
    clipBehavior: Clip.antiAlias,
    // Eigene Farbe, damit auch während des Ladens nichts darunter zu sehen ist
    decoration: BoxDecoration(color: const Color(0xFF1B1916), borderRadius: BorderRadius.circular(24)),
    foregroundDecoration: BoxDecoration(
      border: Border.all(color: const Color(0xFFEDE6D6), width: 3),
      borderRadius: BorderRadius.circular(24),
    ),
    child: Stack(
      fit: StackFit.expand,
      children: [
        Image.asset(image, fit: BoxFit.cover, excludeFromSemantics: true),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [Color(0xB3000000), Color(0x00000000), Color(0x00000000), Color(0xD9000000)],
              stops: [0, 0.22, 0.68, 1],
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 16, 14),
          child: Column(
            children: [
              SizedBox(
                width: double.infinity,
                height: 48,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(name, style: display(40, color: Colors.white)),
                ),
              ),
              const Spacer(),
              const Icon(Icons.arrow_upward, color: Colors.white, size: 32),
              const SizedBox(height: 4),
              // Bei großer Schrift eine Zeile, sonst passt es nicht auf niedrige Karten
              FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  texts.revealCard,
                  style: const TextStyle(color: Colors.white, fontWeight: FontWeight.w700, fontSize: 20),
                ),
              ),
            ],
          ),
        ),
      ],
    ),
  );
}
