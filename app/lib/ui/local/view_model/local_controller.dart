// Lokaler Modus: Ein Handy wird reihum weitergegeben, jeder sieht kurz seine Karte.
// Läuft komplett auf dem Gerät, ohne Server. Gespeichert werden die Einrichtung (Namen, Einstellungen) und was
// schon dran war.
import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../../data/services/storage/storage_base.dart';
import '../../../data/repositories/game_data.dart';
import '../../../l10n/l10n.dart';
import '../../../domain/rules/local_games.dart' as rules;
import '../../../domain/models/models.dart';
import '../../core/view_model/double_tap.dart';
import 'local_played.dart';
import 'local_setup.dart';

export 'local_setup.dart';

const localSetupKey = 'arynta.local';
const defaultLocalPlayers = 5;

/// Spiele, die es auch lokal gibt.
const localGameTypes = [
  GameType.impostor,
  GameType.doppelgaenger,
  GameType.werwolf,
  GameType.tabu,
  GameType.nobodyIsPerfect,
  GameType.quizDuel,
  GameType.wavelength,
];

/// Löscht alles, was der lokale Modus gespeichert hat (für „Meine Daten löschen“).
void forgetLocalData(Storage storage) {
  storage.write(localSetupKey, null);
  storage.write(localPlayedKey, null);
}

enum Stage {
  setup,
  pass,
  card,
  table,
  reveal,
  tabuReady,
  tabuTurn,
  tabuOver,
  fibPass,
  fibWrite,
  fibGuess,
  fibReveal,
  fibOver,
  quizPass,
  quizGuess,
  quizReveal,
  quizOver,
  dialPass,
  dialClue,
  dialGuess,
  dialReveal,
  dialOver,
}

class LocalController extends ChangeNotifier {
  LocalController({
    required this.storage,
    required this.toast,
    required this.confirm,
    required this.exit,
    required this.beep,
    required DateTime Function() now,
    rules.Random? random,
  }) : setup = LocalSetup.load(storage),
       _played = LocalPlayed.load(storage),
       _doubleTap = DoubleTap(now),
       _random = random ?? rules.systemRandom;

  final Storage storage;
  final void Function(String text) toast;
  final Future<bool> Function(String question, String yesLabel) confirm;
  final void Function() exit;
  final void Function() beep;
  final DoubleTap _doubleTap;
  final rules.Random _random;

  final LocalSetup setup;
  final LocalPlayed _played;
  Stage stage = Stage.setup;

  /// Namen der laufenden Runde, in Weitergabe-Reihenfolge.
  List<String> players = [];

  /// Wer gerade das Handy hat.
  int index = 0;

  /// Ob die gezeigte Impostor-Karte schon aufgedeckt war. Erst dann darf weitergegeben werden.
  bool cardSeen = false;
  rules.ImpostorDeal? impostor;
  rules.WerwolfDeal? werwolf;
  bool overviewOpen = false;
  rules.TabuMatch? match;

  /// Wann der laufende Tabu-Zug endet.
  DateTime? deadline;
  rules.NobodyIsPerfectMatch? fib;
  rules.QuizDuelMatch? quiz;
  rules.WavelengthMatch? dial;

  /// Was gerade im Antwortfeld steht.
  final answerInput = TextEditingController();

  Timer? _turnTimer;
  bool _disposed = false;

  @override
  void dispose() {
    _disposed = true;
    _turnTimer?.cancel();
    answerInput.dispose();
    super.dispose();
  }

  void _changed() {
    if (!_disposed) notifyListeners();
  }

  // ---- Einrichtung -----------------------------------------------------

  /// Ändert die Einrichtung, speichert sie und zeichnet neu.
  void configure(void Function(LocalSetup setup) change) {
    change(setup);
    setup.save(storage);
    _changed();
  }

  /// Wer allein gequizzt hat, braucht für die anderen Spiele wieder mehr Plätze.
  void selectGame(GameType game) => configure((s) {
    s.game = game;
    s.playerCount = s.playerCount.clamp(s.fewestPlayers, maxPlayers);
  });

  void changePlayers(int step) =>
      configure((s) => s.playerCount = (s.playerCount + step).clamp(s.fewestPlayers, maxPlayers));

  void changeImpostorCount(int step) =>
      configure((s) => s.impostorCount = (s.impostorCount + step).clamp(1, s.maxImpostors));

  void changeWerewolfCount(int step) => configure(
    (s) => s.werewolfCount = (rules.werewolves(s.playerCount, s.werewolfCount) + step).clamp(1, maxPlayers - 1),
  );

  void changeTurnSeconds(int step) => configure(
    (s) =>
        s.turnSeconds = (s.turnSeconds + step * Tabu.turnSecondsStep).clamp(Tabu.minTurnSeconds, Tabu.maxTurnSeconds),
  );

  void changeTargetScore(int step) => configure(
    (s) =>
        s.targetScore = (s.targetScore + step * Tabu.targetScoreStep).clamp(Tabu.minTargetScore, Tabu.maxTargetScore),
  );

  void changeTeamCount(int step) => configure((s) {
    s.teamCount = (s.teamCount + step).clamp(Tabu.minTeams, Tabu.maxTeams);
    s.teams = [for (final t in s.teams) t != null && t < s.teamCount ? t : null];
  });

  void changeQuestionCount(int step) => configure(
    (s) => s.questionCount = (s.questionCount + step).clamp(
      NobodyIsPerfectRules.minQuestions,
      NobodyIsPerfectRules.maxQuestions,
    ),
  );

  void changeQuizQuestionCount(int step) => configure(
    (s) => s.quizQuestionCount = (s.quizQuestionCount + step).clamp(
      QuizDuelRules.minQuestions,
      QuizDuelRules.maxQuestions,
    ),
  );

  void changeClueCount(int step) => configure(
    (s) => s.cluesPerPlayer = (s.cluesPerPlayer + step).clamp(WavelengthRules.minClues, WavelengthRules.maxClues),
  );

  void toggleQuizCategory(String id, bool selected) => configure(
    (s) => s.quizCategories = [
      for (final c in gameData.quizCategoryIds)
        if (c == id ? selected : s.quizCategories.contains(c)) c,
    ],
  );

  void toggleTabuCategory(String id, bool selected) => configure(
    (s) => s.tabuCategories = [
      for (final c in gameData.tabuCategoryIds)
        if (c == id ? selected : s.tabuCategories.contains(c)) c,
    ],
  );

  void chooseTeam(int seat, int team) => configure((s) {
    while (s.teams.length <= seat) {
      s.teams = [...s.teams, null];
    }
    s.teams[seat] = team;
  });

  void setName(int seat, String name) => configure((s) {
    while (s.names.length <= seat) {
      s.names = [...s.names, ''];
    }
    s.names[seat] = name;
  });

  void toggleCategory(String id, bool selected) => configure(
    (s) => s.categories = [
      for (final c in gameData.categoryIds)
        if (c == id ? selected : s.categories.contains(c)) c,
    ],
  );

  void toggleRole(String id, bool selected) =>
      configure((s) => s.roles = rules.normalizeRoles(selected ? [...s.roles, id] : s.roles.where((r) => r != id)));

  // ---- Runden ----------------------------------------------------------

  void startRound() {
    final problem = setup.problem;
    if (problem != null) {
      toast(problem);
      return;
    }
    players = rules.playerNames(setup.playerCount, setup.names);
    switch (setup.game) {
      case GameType.nobodyIsPerfect:
        final questions = rules.pickQuestions(setup.questionCount, _played.questions, _random);
        _played.questions.addAll(questions.map((q) => q.question));
        fib = rules.NobodyIsPerfectMatch(setup.playerCount, questions);
        answerInput.clear();
        index = 0;
        stage = Stage.fibPass;
      case GameType.quizDuel:
        final questions = rules.pickQuizQuestions(
          setup.quizCategories,
          setup.quizQuestionCount,
          _played.quizQuestions,
          _random,
        );
        quiz = rules.QuizDuelMatch(setup.playerCount, questions, _random);
        _startQuizQuestion();
      case GameType.wavelength:
        final pairs = rules.pickOppositePairs(
          setup.playerCount * setup.cluesPerPlayer,
          _played.oppositePairs,
          _random,
        );
        dial = rules.WavelengthMatch(setup.playerCount, pairs, _random);
        _startClue();
      case GameType.tabu:
        final teams = rules.makeTeams(setup.playerCount, setup.teamCount, setup.autoTeams, setup.teams, _random);
        match = rules.TabuMatch(teams, setup.targetScore, categories: setup.tabuCategories);
        deadline = null;
        stage = Stage.tabuReady;
      case GameType.impostor:
      case GameType.doppelgaenger:
        final deal = rules.dealImpostor(
          setup.playerCount,
          rules.ImpostorOptions(
            impostorCount: setup.impostorCount,
            randomStartPlayer: setup.randomStartPlayer,
            categories: setup.categories,
            wordPairs: setup.game == GameType.doppelgaenger,
            impostorWordDistance: setup.impostorWordDistance,
          ),
          _played.words,
          _random,
        );
        _played.words.addAll([deal.word, ?deal.impostorWord]);
        impostor = deal;
        werwolf = null;
        _startPassing();
      case GameType.werwolf:
      case GameType.buzzer:
      case GameType.geoBingo:
        werwolf = rules.dealWerwolf(setup.playerCount, setup.werewolfCount, setup.roles, _random);
        impostor = null;
        _startPassing();
    }
    _played.save();
    _changed();
  }

  void _startPassing() {
    index = 0;
    overviewOpen = false;
    _handOver();
  }

  /// Impostor-Karten kommen zugedeckt, deshalb braucht nur Werwolf vorher den Zwischenschirm.
  void _handOver() {
    cardSeen = false;
    stage = impostor == null ? Stage.pass : Stage.card;
  }

  void showCard() {
    stage = Stage.card;
    _changed();
  }

  void markCardSeen() {
    if (cardSeen) return;
    cardSeen = true;
    _changed();
  }

  void passOn() {
    index++;
    if (index < players.length) {
      _handOver();
    } else {
      stage = Stage.table;
    }
    _changed();
  }

  Future<void> _confirmThen(String question, String yes, void Function() then) async {
    if (await confirm(question, yes) && !_disposed) {
      then();
      _changed();
    }
  }

  Future<void> revealImpostor() =>
      _confirmThen(texts.confirmReveal, texts.confirmRevealYes, () => stage = Stage.reveal);

  Future<void> showOverview() => _confirmThen(
    texts.confirmShowOverview,
    texts.confirmShowOverviewYes,
    () => overviewOpen = true,
  );

  void hideOverview() {
    overviewOpen = false;
    _changed();
  }

  Future<void> redeal() =>
      _confirmThen(texts.confirmRedeal, texts.confirmRedealYes, startRound);

  /// Zurück zu den Einstellungen. Mitten in einer Runde erst nachfragen.
  Future<void> backToSetup() async {
    const betweenRounds = [
      Stage.setup,
      Stage.reveal,
      Stage.tabuOver,
      Stage.fibOver,
      Stage.quizOver,
      Stage.dialOver,
    ];
    if (betweenRounds.contains(stage)) {
      _toSetup();
      _changed();
      return;
    }
    await _confirmThen(texts.confirmCancelRound, texts.confirmCancelRoundYes, _toSetup);
  }

  void _toSetup() {
    _turnTimer?.cancel();
    stage = Stage.setup;
  }

  Future<void> quit() async {
    if (stage == Stage.setup || await confirm(texts.confirmQuitLocal, texts.confirmBackToLobbyYes)) {
      if (!_disposed) exit();
    }
  }

  // ---- Tabu ------------------------------------------------------------

  /// Lokal zählt die Uhr dieses Handys. Ist die Zeit um, ist das nächste Team dran.
  void startTurn() {
    rules.drawCard(match!, _random);
    deadline = DateTime.now().add(Duration(seconds: setup.turnSeconds));
    stage = Stage.tabuTurn;
    _turnTimer?.cancel();
    _turnTimer = Timer.periodic(const Duration(milliseconds: 250), (_) => tick(DateTime.now()));
    _changed();
  }

  void tick(DateTime now) {
    final end = deadline;
    if (stage != Stage.tabuTurn || end == null || now.isBefore(end)) return;
    _turnTimer?.cancel();
    rules.endTurn(match!);
    deadline = null;
    stage = Stage.tabuReady;
    beep();
    _changed();
  }

  Future<void> cancelTurn() => _confirmThen(texts.confirmCancelTurn, texts.confirmCancelRoundYes, () {
    // Während der Rückfrage läuft die Uhr weiter, der Zug kann also schon vorbei sein.
    if (stage != Stage.tabuTurn) return;
    _turnTimer?.cancel();
    rules.cancelTurn(match!);
    deadline = null;
    stage = Stage.tabuReady;
  });

  void score(CardOutcome outcome) {
    if (_doubleTap.isSecond(match!.card)) return;
    rules.scoreCard(match!, outcome, _random);
    if (match!.winner != null) {
      _turnTimer?.cancel();
      deadline = null;
      stage = Stage.tabuOver;
    }
    _changed();
  }

  // ---- Quiz-Duell ------------------------------------------------------

  bool get soloQuiz => players.length == 1;

  /// Allein braucht es keinen Zwischenschirm zum Weitergeben.
  void _startQuizQuestion() {
    index = 0;
    stage = soloQuiz ? Stage.quizGuess : Stage.quizPass;
  }

  void showQuizTurn() {
    stage = Stage.quizGuess;
    _changed();
  }

  /// Allein zählt der erste Tipp, zu mehreren lässt er sich bis zum Weitergeben ändern.
  void guessQuiz(String id) {
    quiz!.guesses[index] = id;
    if (soloQuiz) {
      _revealQuiz();
    }
    _changed();
  }

  void finishQuizGuess() {
    if (quiz!.guesses[index] == null) {
      toast(texts.toastPickAnswer);
      return;
    }
    index++;
    if (index < players.length) {
      stage = Stage.quizPass;
    } else {
      _revealQuiz();
    }
    _changed();
  }

  void _revealQuiz() {
    rules.revealQuizQuestion(quiz!);
    stage = rules.isLastQuizQuestion(quiz!) ? Stage.quizOver : Stage.quizReveal;
  }

  void nextQuizQuestion() {
    rules.nextQuizQuestion(quiz!, _random);
    _startQuizQuestion();
    _changed();
  }

  // ---- Wavelength ----------------------------------------------------

  void _startClue() {
    answerInput.clear();
    index = dial!.clueGiver;
    stage = Stage.dialPass;
  }

  void showDialTurn() {
    stage = dial!.clue == null ? Stage.dialClue : Stage.dialGuess;
    _changed();
  }

  void submitClue() {
    final problem = rules.submitClue(dial!, answerInput.text);
    if (problem != null) {
      toast(problem);
      return;
    }
    answerInput.clear();
    _passToNextGuesser();
  }

  void confirmPointer(int position) {
    dial!.tips[index] = position;
    _passToNextGuesser();
  }

  /// Nach dem Letzten wird aufgelöst.
  void _passToNextGuesser() {
    final next = dial!.nextGuesser;
    if (next != null) {
      index = next;
      stage = Stage.dialPass;
    } else {
      rules.revealTarget(dial!);
      stage = rules.isLastClue(dial!) ? Stage.dialOver : Stage.dialReveal;
    }
    _changed();
  }

  void nextClue() {
    rules.nextClue(dial!, _random);
    _startClue();
    _changed();
  }

  // ---- Nobody is Perfect -----------------------------------------------

  void showFibTurn() {
    stage = fib!.choices.isEmpty ? Stage.fibWrite : Stage.fibGuess;
    _changed();
  }

  /// Antwort merken und das Handy weitergeben. Nach dem Letzten werden die Antworten gemischt.
  void submitAnswer() {
    final problem = rules.submitLie(fib!, index, answerInput.text);
    if (problem != null) {
      toast(problem);
      return;
    }
    answerInput.clear();
    index++;
    if (index == players.length) {
      rules.mixChoices(fib!, _random);
      index = 0;
    }
    stage = Stage.fibPass;
    _changed();
  }

  void guess(String id) {
    final problem = rules.guessChoice(fib!, index, id);
    if (problem != null) toast(problem);
    _changed();
  }

  /// Tipp steht, Handy weitergeben. Nach dem Letzten wird aufgelöst.
  void finishGuess() {
    if (fib!.guesses[index] == null) {
      toast(texts.toastPickAnswer);
      return;
    }
    index++;
    if (index < players.length) {
      stage = Stage.fibPass;
    } else {
      rules.revealQuestion(fib!);
      stage = rules.isLastQuestion(fib!) ? Stage.fibOver : Stage.fibReveal;
    }
    _changed();
  }

  void nextQuestion() {
    rules.nextQuestion(fib!);
    index = 0;
    stage = Stage.fibPass;
    _changed();
  }
}
