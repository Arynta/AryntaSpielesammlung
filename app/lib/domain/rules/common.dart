// Zufall und Spielernamen für alle lokalen Spiele.
import 'dart:math' as math;

import '../../l10n/l10n.dart';

/// Zufallszahl von 0 (inklusive) bis 1 (exklusive). Austauschbar für Tests.
typedef Random = double Function();

final Random systemRandom = math.Random().nextDouble;

List<T> shuffled<T>(Iterable<T> items, Random random) {
  final copy = List<T>.of(items);
  for (var i = copy.length - 1; i > 0; i--) {
    final j = (random() * (i + 1)).floor();
    final swap = copy[i];
    copy[i] = copy[j];
    copy[j] = swap;
  }
  return copy;
}

/// Leere Felder werden zu „Spieler 1“, „Spieler 2“ usw.
List<String> playerNames(int count, List<String> typed) => List.generate(count, (i) {
  final name = cleanName(i < typed.length ? typed[i] : '');
  return name.isEmpty ? texts.playerNumber(i + 1) : name;
});

final _invisible = RegExp(r'[\p{Cc}\p{Cf}\p{Co}\p{Cn}\u{FE00}-\u{FE0F}]', unicode: true);

/// Ein Emoji, auch mit Hautton oder aus mehreren zusammengesetzt. Die Verbinder darin sind selbst unsichtbar.
final _emoji = RegExp('$_pictograph(?:\\u{200D}$_pictograph)*', unicode: true);
const _pictograph = r'(?!\p{Cn})\p{Extended_Pictographic}[\u{FE0F}\p{Emoji_Modifier}]?';
final _whitespace = RegExp(r'\s');
final _spaces = RegExp(r'[\s\p{Z}]+', unicode: true);

/// Wie im Backend: unsichtbare Zeichen raus, Leerraum zusammenfassen, Emojis ganz lassen.
String cleanName(String raw) =>
    raw.splitMapJoin(_emoji, onNonMatch: _withoutInvisible).replaceAll(_spaces, ' ').trim();

String _withoutInvisible(String text) =>
    text.replaceAllMapped(_invisible, (m) => _whitespace.hasMatch(m[0]!) ? m[0]! : '');

String? duplicateName(List<String> names) {
  final seen = <String>{};
  for (final name in names) {
    if (!seen.add(_withoutInvisible(name).toLowerCase())) return name;
  }
  return null;
}
