// Holt Spieldaten und Bilder aus dem Rest des Projekts in app/assets/game/. Die Originale bleiben die
// einzige Quelle, die Kopien stehen in .gitignore. Vor "flutter run", "flutter test" und
// "flutter build" aufrufen: dart run tool/sync_assets.dart
import 'dart:io';

final sources = [
  '../backend/games/impostor-words.json',
  '../backend/games/werwolf-roles.json',
  '../backend/games/tabu-cards.json',
  '../backend/games/nobody-is-perfect-questions.json',
  '../backend/games/quiz-duell-questions.json',
  '../backend/games/wavelength-pairs.json',
  '../backend/games/impostor-words-en.json',
  '../backend/games/werwolf-roles-en.json',
  '../backend/games/tabu-cards-en.json',
  '../backend/games/nobody-is-perfect-questions-en.json',
  '../backend/games/quiz-duell-questions-en.json',
  '../backend/games/wavelength-pairs-en.json',
  '../assets/images/Werwolf/Werwolf_werwolf1.png',
  '../assets/images/Werwolf/Werwolf_vertical_deutsch.jpg',
  '../assets/images/Werwolf/Werwolf_vertical_english.jpg',
  '../assets/images/Werwolf/Werwolf_horizontal_neutral.jpg',
  '../assets/images/Startseite/spieleabend.jpg',
  '../assets/images/Impostor/Imposter_vertical_german.jpg',
  '../assets/images/Impostor/Imposter_vertical_english.jpg',
  '../assets/images/Impostor/Imposter_horizontal_neutral.jpg',
  '../assets/images/Doppelgeanger/Doppelgeanger_vertical_german.jpg',
  '../assets/images/Doppelgeanger/Doppelgeanger_horizontal_neutral.jpg',
  for (var i = 1; i <= 7; i++) '../assets/images/Doppelgeanger/Doppelgeanger_playerCard_man$i.jpg',
  for (var i = 1; i <= 6; i++) '../assets/images/Doppelgeanger/Doppelgeanger_playerCard_woman$i.jpg',
  '../assets/images/Tabu/Tabu_vertical_english.jpg',
  '../assets/images/Tabu/Tabu_horizontal_neutral.jpg',
  '../assets/images/Nobody is perfect/NIP_vertical_english.jpg',
  '../assets/images/Nobody is perfect/NIP_horizontal_neutral.jpg',
  '../assets/images/Quizz-Duell/QD_vertical_german.jpg',
  '../assets/images/Quizz-Duell/QD_vertical_english.jpg',
  '../assets/images/Quizz-Duell/QD_horizontal_neutral.jpg',
  '../assets/images/Wavelength/Wavelength_vertical_english.jpg',
  '../assets/images/Wavelength/Wavelength_horizontal_dark.jpg',
  '../assets/images/Buzzer/Buzzer_vertical_neutral.jpeg',
  '../assets/images/Buzzer/Buzzer_horizontal_neutral.jpeg',
  '../assets/images/Geo-Bingo/Geo-Bingo_vertical_small.jpg',
  '../assets/images/Geo-Bingo/Geo-Bingo_horizontal_dark.jpg',
  for (var i = 1; i <= 6; i++) ...[
    '../assets/images/Impostor/Imposter_playerCard_man$i.jpg',
    '../assets/images/Impostor/Imposter_playerCard_woman$i.jpg',
  ],
];

void main() {
  final app = File.fromUri(Platform.script).parent.parent.uri;
  final target = Directory.fromUri(app.resolve('assets/game/'))..createSync(recursive: true);
  // Bilder zu den Minecraft-Wörtern, ganzer Ordner
  final minecraft = Directory.fromUri(target.uri.resolve('minecraft/'))..createSync();
  for (final file in Directory.fromUri(app.resolve('../assets/images/Minecraft/')).listSync().whereType<File>()) {
    file.copySync(minecraft.uri.resolve(file.uri.pathSegments.last).toFilePath());
  }
  stdout.writeln('assets/game/minecraft/');
  for (final source in sources) {
    final file = File.fromUri(app.resolve(source));
    final name = file.uri.pathSegments.last;
    file.copySync(target.uri.resolve(name).toFilePath());
    stdout.writeln('assets/game/$name');
  }
}
