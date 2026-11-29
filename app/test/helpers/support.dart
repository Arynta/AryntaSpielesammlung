import 'dart:io';

import 'package:arynta/data/repositories/game_data.dart';

/// Lädt die Spieldaten direkt aus dem Backend-Ordner, also ohne vorherigen Abgleich.
Future<void> loadGameData() async {
  gameDataByLanguage = await GameData.loadAll(
    (file) async => File('../backend/games/$file').readAsStringSync(),
  );
}
