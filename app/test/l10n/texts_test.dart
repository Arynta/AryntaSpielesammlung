// Deutsch und Englisch müssen zusammenpassen. Manche Texte sind Satzteile, die an einen Namen angehängt werden.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

Map<String, String> _texts(String language) {
  final all = jsonDecode(File('lib/l10n/app_$language.arb').readAsStringSync()) as Map<String, dynamic>;
  return {
    for (final MapEntry(:key, :value) in all.entries)
      if (!key.startsWith('@')) key: value as String,
  };
}

void main() {
  final german = _texts('de');
  final english = _texts('en');

  test('jeder Text ist in beiden Sprachen da', () => expect(english.keys.toSet(), german.keys.toSet()));

  test('Satzteile kleben in keiner Sprache am Namen', () {
    // Vor einem Satzzeichen steht kein Leerzeichen, auch wenn der deutsche Satz dort weitergeht
    final startsWithPunctuation = RegExp('^[.,!?]');
    final glued = [
      for (final MapEntry(key: name, value: de) in german.entries)
        if (english[name] case final en?)
          if (de.endsWith(' ') != en.endsWith(' ') ||
              de.startsWith(' ') != en.startsWith(' ') && !startsWithPunctuation.hasMatch(en))
            name,
    ];
    expect(glued, isEmpty);
  });
}
