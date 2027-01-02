// Wörter und Rollen kommen aus denselben Dateien wie im Backend, damit es nur eine Liste gibt
// (tool/sync_assets.dart kopiert sie nach assets/game/). Jede Datei gibt es auf Deutsch und mit -en auf Englisch.
import 'dart:convert';

import 'package:flutter/services.dart';

import '../../domain/models/models.dart';
import '../../l10n/l10n.dart';

class RoleData {
  RoleData.fromJson(Json j)
    : id = j['id'] as String,
      name = j['name'] as String,
      team = j['team'] as String,
      description = j['description'] as String,
      wolfPack = j['wolfPack'] as bool? ?? false,
      seesWolfPack = j['seesWolfPack'] as bool? ?? false;
  final String id;
  final String name;
  final String team;
  final String description;

  /// Wacht mit den Wölfen auf: kennt das Rudel und wird von ihm erkannt.
  final bool wolfPack;

  /// Kennt das Rudel, wird aber nicht erkannt (Günstling).
  final bool seesWolfPack;
}

class WordCategory {
  WordCategory.fromJson(Json j)
    : id = j['id'] as String,
      name = j['name'] as String,
      words = List<String>.from(j['words'] as List),
      pairs = [for (final p in j['pairs'] as List) (p[0] as String, p[1] as String)],
      preselected = j['preselected'] as bool? ?? true,
      icons = Map<String, String>.from(j['icons'] as Map? ?? const {});

  /// Gleich in allen Sprachen.
  final String id;
  final String name;
  final List<String> words;

  /// Ähnliche Wörter für Doppelgänger.
  final List<(String, String)> pairs;

  /// Speziellere Kategorien wie Minecraft hakt man erst bewusst an.
  final bool preselected;

  /// Wort → Bildname in assets/game/minecraft/, nur bei Minecraft.
  final Map<String, String> icons;
}

class NobodyIsPerfectQuestion {
  NobodyIsPerfectQuestion.fromJson(Json j) : question = j['question'] as String, answer = j['answer'] as String;
  final String question;
  final String answer;
}

class QuizQuestion {
  QuizQuestion.fromJson(Json j)
    : question = j['question'] as String,
      answer = j['answer'] as String,
      wrong = List<String>.from(j['wrong'] as List),
      explanation = j['explanation'] as String;
  final String question;
  final String answer;
  final List<String> wrong;
  final String explanation;

  /// Erst die richtige, dann die falschen. Die Reihenfolge ist in allen Sprachen gleich.
  List<String> get answers => [answer, ...wrong];
}

/// Eine Frage unabhängig von der Sprache: Beide Dateien haben dieselben Fragen in derselben Reihenfolge.
typedef QuizQuestionId = ({int category, int question});

class QuizCategory {
  QuizCategory.fromJson(Json j)
    : id = j['id'] as String,
      name = j['name'] as String,
      questions = [for (final q in j['questions'] as List) QuizQuestion.fromJson(q as Json)];

  /// Gleich in allen Sprachen.
  final String id;
  final String name;
  final List<QuizQuestion> questions;
}

/// Zwei Gegensätze, die Enden der Skala von Wavelength.
class OppositePair {
  OppositePair.fromJson(Json j) : left = j['left'] as String, right = j['right'] as String;
  final String left;
  final String right;
}

class TabuCategory {
  TabuCategory.fromJson(Json j)
    : id = j['id'] as String,
      name = j['name'] as String,
      preselected = j['preselected'] as bool? ?? true,
      cards = [for (final c in j['cards'] as List) TabuCard.fromJson(c as Json)];

  /// Gleich in allen Sprachen.
  final String id;
  final String name;

  /// Speziellere Kategorien wie Valorant hakt man erst bewusst an.
  final bool preselected;
  final List<TabuCard> cards;
}

class GameData {
  GameData({
    required Json roleFile,
    required Json wordFile,
    required Json cardFile,
    required Json questionFile,
    required Json quizFile,
    required Json pairFile,
  })
    : roles = [for (final r in roleFile['roles'] as List) RoleData.fromJson(r as Json)],
      teamNames = {for (final t in roleFile['teams'] as List) (t as Json)['id'] as String: t['name'] as String},
      categories = [for (final c in wordFile['categories'] as List) WordCategory.fromJson(c as Json)],
      tabuCategories = [for (final c in cardFile['categories'] as List) TabuCategory.fromJson(c as Json)],
      questions = [for (final q in questionFile['questions'] as List) NobodyIsPerfectQuestion.fromJson(q as Json)],
      quizCategories = [for (final c in quizFile['categories'] as List) QuizCategory.fromJson(c as Json)],
      oppositePairs = [for (final p in pairFile['pairs'] as List) OppositePair.fromJson(p as Json)];

  final List<RoleData> roles;

  /// Team-ID → Name, in der Reihenfolge der Datei.
  final Map<String, String> teamNames;
  final List<WordCategory> categories;
  final List<TabuCategory> tabuCategories;

  List<TabuCard> get tabuCards => [for (final c in tabuCategories) ...c.cards];

  List<String> get tabuCategoryIds => [for (final c in tabuCategories) c.id];

  List<String> get preselectedTabuCategoryIds => [
    for (final c in tabuCategories)
      if (c.preselected) c.id,
  ];

  List<TabuCard> tabuCardsIn(List<String> ids) => [
    for (final c in tabuCategories)
      if (ids.contains(c.id)) ...c.cards,
  ];
  final List<NobodyIsPerfectQuestion> questions;
  final List<QuizCategory> quizCategories;
  final List<OppositePair> oppositePairs;

  List<String> get quizCategoryIds => [for (final c in quizCategories) c.id];

  QuizQuestion quizQuestion(QuizQuestionId id) => quizCategories[id.category].questions[id.question];

  List<String> get categoryIds => [for (final c in categories) c.id];

  List<String> get preselectedCategoryIds => [
    for (final c in categories)
      if (c.preselected) c.id,
  ];

  /// Bild zum Wort, falls es eins gibt. Eigene Wörter haben keins.
  String? wordIcon(String word) {
    for (final c in categories) {
      final icon = c.icons[word];
      if (icon != null) return 'assets/game/minecraft/$icon.png';
    }
    return null;
  }

  String categoryName(String id) => categories.firstWhere((c) => c.id == id).name;

  /// Rollen zum Ankreuzen. Dorfbewohner füllen auf, Werwölfe werden gezählt.
  List<RoleData> get specialRoles => [
    for (final r in roles)
      if (r.id != villager && r.id != werewolf) r,
  ];

  RoleData roleById(String id) =>
      roles.firstWhere((r) => r.id == id, orElse: () => throw StateError('Unbekannte Rolle: $id'));

  RoleCard cardFor(RoleData role) => RoleCard(
    id: role.id,
    name: role.name,
    team: role.team,
    teamName: teamNames[role.team]!,
    description: role.description,
  );

  /// [read] liefert den Inhalt einer Datei aus assets/game/.
  static Future<GameData> load(Language language, [Future<String> Function(String file)? read]) async {
    final load = read ?? (String file) => rootBundle.loadString('assets/game/$file');
    final suffix = language == Language.de ? '' : '-${language.wire}';
    Future<Json> json(String name) async => jsonDecode(await load('$name$suffix.json')) as Json;
    return GameData(
      roleFile: await json('werwolf-roles'),
      wordFile: await json('impostor-words'),
      cardFile: await json('tabu-cards'),
      questionFile: await json('nobody-is-perfect-questions'),
      quizFile: await json('quiz-duell-questions'),
      pairFile: await json('wavelength-pairs'),
    );
  }

  static Future<Map<Language, GameData>> loadAll([Future<String> Function(String file)? read]) async => {
    for (final language in Language.values) language: await load(language, read),
  };
}

/// Spieldaten je Sprache. Wird beim Start einmal gefüllt (main.dart bzw. Tests).
late Map<Language, GameData> gameDataByLanguage;

/// Daten in der Sprache der Oberfläche. Danach richten sich Rollen, Wörter und Karten im lokalen Modus.
GameData get gameData => gameDataByLanguage[appLanguage]!;

const villager = 'DORFBEWOHNER';
const werewolf = 'WERWOLF';
const seer = 'SEHERIN';

/// Mit Dieb kommen zwei Karten mehr ins Spiel, aus denen er tauschen darf.
const thief = 'DIEB';
const thiefExtraCards = 2;

// Gleiche Werte wie im Backend (GameType, Room, ImpostorOptions)
const maxPlayers = 20;

/// Spielerlimit eines neuen Raums, wie im Server.
const defaultPlayerLimit = 7;

const minPlayers = {
  GameType.werwolf: 4,
  GameType.impostor: 3,
  GameType.doppelgaenger: 3,
  GameType.tabu: 4,
  GameType.nobodyIsPerfect: 3,
  GameType.quizDuel: 2,
  GameType.wavelength: 2,
  GameType.buzzer: 2,
  GameType.geoBingo: 2,
};
const maxImpostorsOverall = maxPlayers;

/// Länge eines eigenen Impostor-Worts.
const maxCustomWordLength = 30;

/// Grenzen und Kartengröße schickt der Server mit, den Standard nicht.
abstract final class GeoBingo {
  static const defaultMinutes = 10;
  static const minutesStep = 5;
}

// Gleiche Werte wie im Backend (TabuOptions, TabuGame)
abstract final class Tabu {
  static const minTurnSeconds = 30;
  static const maxTurnSeconds = 180;
  static const turnSecondsStep = 15;
  static const defaultTurnSeconds = 60;
  static const minTeams = 2;
  static const maxTeams = 4;
  static const minTargetScore = 10;
  static const maxTargetScore = 100;
  static const targetScoreStep = 5;
  static const defaultTargetScore = 30;
  static const minTeamSize = 2;
}

// Gleiche Werte wie im Backend (NobodyIsPerfectOptions)
abstract final class NobodyIsPerfectRules {
  static const minQuestions = 3;
  static const maxQuestions = 20;
  static const defaultQuestions = 8;
  static const maxAnswerLength = 100;
}

// Gleiche Werte wie im Backend (QuizDuelOptions)
abstract final class QuizDuelRules {
  static const minQuestions = 5;
  static const maxQuestions = 30;
  static const defaultQuestions = 10;
}

// Gleiche Werte wie im Backend (WavelengthOptions, ZONES)
abstract final class WavelengthRules {
  static const minClues = 1;
  static const maxClues = 3;
  static const defaultClues = 2;
  static const maxClueLength = 40;
  static const scaleEnd = 100;

  /// Größter Abstand zum Ziel und die Punkte dafür, das Beste zuerst.
  static const zones = [(farthest: 3, points: 4), (farthest: 9, points: 3), (farthest: 15, points: 2)];
}

/// Lokal kann man das Quiz-Duell auch allein spielen.
const minLocalQuizPlayers = 1;

/// Kartenbilder für Rollen. Hat eine Rolle ein Bild, zeigt die Karte das Bild statt des Rollennamens.
const roleImages = {werewolf: 'assets/game/Werwolf_werwolf1.png'};

/// Bilder für die Spielereihe auf der Startseite. Spiele ohne Bild bekommen einen Farbverlauf mit Namen.
/// Die Bilder enthalten Text. Wo er übersetzt werden muss, gibt es je eins pro Sprache.
Map<GameType, String> get gamePosters => {
  GameType.werwolf: appLanguage == Language.de
      ? 'assets/game/Werwolf_vertical_deutsch.jpg'
      : 'assets/game/Werwolf_vertical_english.jpg',
  GameType.impostor: appLanguage == Language.de
      ? 'assets/game/Imposter_vertical_german.jpg'
      : 'assets/game/Imposter_vertical_english.jpg',
  GameType.quizDuel: appLanguage == Language.de
      ? 'assets/game/QD_vertical_german.jpg'
      : 'assets/game/QD_vertical_english.jpg',
  // Die Spielnamen sind Eigennamen, diese Bilder passen in beiden Sprachen
  GameType.doppelgaenger: 'assets/game/Doppelgeanger_vertical_german.jpg',
  GameType.tabu: 'assets/game/Tabu_vertical_english.jpg',
  GameType.nobodyIsPerfect: 'assets/game/NIP_vertical_english.jpg',
  GameType.wavelength: 'assets/game/Wavelength_vertical_english.jpg',
  GameType.buzzer: 'assets/game/Buzzer_vertical_neutral.jpeg',
  GameType.geoBingo: 'assets/game/Geo-Bingo_vertical_small.jpg',
};

/// Spielkarten, in deren Bild der Spielname fehlt. Die App schreibt ihn darauf.
const postersWithoutName = {GameType.buzzer, GameType.geoBingo};

/// Große Bilder hinter dem Kopf von Lobby und Lokal-Einrichtung. Spiele ohne Bild bekommen einen Farbschein.
const gameHeroes = {
  GameType.werwolf: 'assets/game/Werwolf_horizontal_neutral.jpg',
  GameType.impostor: 'assets/game/Imposter_horizontal_neutral.jpg',
  GameType.doppelgaenger: 'assets/game/Doppelgeanger_horizontal_neutral.jpg',
  GameType.tabu: 'assets/game/Tabu_horizontal_neutral.jpg',
  GameType.nobodyIsPerfect: 'assets/game/NIP_horizontal_neutral.jpg',
  GameType.quizDuel: 'assets/game/QD_horizontal_neutral.jpg',
  GameType.wavelength: 'assets/game/Wavelength_horizontal_dark.jpg',
  GameType.buzzer: 'assets/game/Buzzer_horizontal_neutral.jpeg',
  GameType.geoBingo: 'assets/game/Geo-Bingo_horizontal_dark.jpg',
};

/// Figuren für das Cover der Impostor-Karte, je Spiel.
final playerCards = {
  GameType.impostor: [
    for (var i = 1; i <= 6; i++)
      for (final figure in ['man', 'woman']) 'assets/game/Imposter_playerCard_$figure$i.jpg',
  ],
  GameType.doppelgaenger: [
    for (var i = 1; i <= 7; i++) 'assets/game/Doppelgeanger_playerCard_man$i.jpg',
    for (var i = 1; i <= 6; i++) 'assets/game/Doppelgeanger_playerCard_woman$i.jpg',
  ],
};

/// Spieleabend am Tisch, hinter dem Kopf der Startseite.
const homeImage = 'assets/game/spieleabend.jpg';
