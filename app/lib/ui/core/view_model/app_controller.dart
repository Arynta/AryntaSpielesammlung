// Zustand der Online-Seite und alle Aktionen darin. Die Ansichten lesen hier und rufen hier auf.
import 'dart:async';
import 'dart:collection';

import 'package:flutter/widgets.dart';

import '../../../l10n/l10n.dart';

import '../../../data/services/device/device.dart' as device;
import '../../../data/services/storage/storage_base.dart';
import '../../../data/services/connection.dart';
import '../../../data/services/street_view/street_view_controller.dart';
import '../../../data/repositories/game_data.dart';
import '../../local/view_model/local_controller.dart';
import 'double_tap.dart';
import '../../../domain/models/models.dart';
import '../../../domain/rules/signals.dart';

const _sessionKey = 'werwolf.session';
const _nameKey = 'werwolf.name';
const _settingsOpenKey = 'arynta.settingsOpen';
const _languageKey = 'arynta.language';
const _toastDuration = Duration(seconds: 4);

/// Ja/Nein-Abfrage. Die Oberfläche setzt hier ihren Dialog ein.
typedef Confirm = Future<bool> Function(String question, String yesLabel);

typedef LinkFactory = GameLink Function(
  void Function(ServerMessage) onMessage,
  void Function(ConnectionStatus) onStatus,
  void Function() onOpen,
);

class Session {
  const Session(this.code, this.secret);
  final String code;
  final String secret;
}

class AppController extends ChangeNotifier {
  AppController({
    required this.storage,
    required LinkFactory createLink,
    this.inviteUrl = device.inviteUrl,
    this.keepScreenOn = device.keepScreenOn,
    this.beep = device.beep,
    this.vibrate = device.vibrate,
    this.warnBeforeLeaving = device.warnBeforeLeaving,
    this.share = device.shareRoom,
    this.now = DateTime.now,
    required Iterable<String> deviceLanguages,
    String initialCode = '',
  }) {
    _link = createLink(handleMessage, _setStatus, _rejoin);
    if (storage.readJson(_sessionKey) case {'code': final String code, 'secret': final String secret}) {
      session = Session(code, secret);
    }
    if (storage.readJson(_nameKey) case final String name) nameInput.text = name;
    settingsOpen = storage.readJson(_settingsOpenKey) == true;
    final savedLanguage = storage.read(_languageKey);
    _useLanguage(savedLanguage == null ? Language.forDevice(deviceLanguages) : Language.parse(savedLanguage));
    if (initialCode.isNotEmpty) openInvite(initialCode.toUpperCase());
  }

  final Storage storage;

  /// Einladungslink zu einem Raumcode. Null, wenn die Adresse der Webseite nicht bekannt ist.
  final String? Function(String code) inviteUrl;
  final void Function(bool on) keepScreenOn;
  final void Function() beep;
  final void Function() vibrate;

  /// Solange an, fragt der Browser vor dem Neuladen oder Schließen der Seite nach.
  final void Function(bool on) warnBeforeLeaving;
  final Future<device.ShareResult> Function(String code, String text) share;
  final DateTime Function() now;
  late final GameLink _link;
  late final _doubleTap = DoubleTap(now);

  /// Bis die Oberfläche ihren Dialog einsetzt, wird nichts bestätigt.
  Confirm confirm = (_, _) async => false;

  ConnectionStatus status = ConnectionStatus.waking;

  /// Sprache der Oberfläche. Eigener Notifier, weil daran die ganze App hängt und nicht jede Änderung sie neu baut.
  final language = ValueNotifier(Language.de);
  Session? session;
  RoomView? room;
  bool settingsOpen = false;
  String? toast;
  bool _waitingForRejoin = false;

  /// Erstellen oder Beitreten ist unterwegs. Ein zweiter Tipp würde sonst einen zweiten Raum anlegen.
  bool _waitingForRoom = false;

  /// Änderungen in der Lobby, die auf die Antwort zur vorigen warten. Gingen sie gleich raus, bauten sie auf dem
  /// alten Stand auf und nähmen die vorige zurück.
  final _lobbyChanges = Queue<ClientMessage Function(RoomView room)>();
  bool _waitingForLobbyChange = false;

  /// Ein anderes Gerät oder ein anderer Tab hat den Platz übernommen.
  bool playingElsewhere = false;

  /// Raumcode aus einem Einladungslink, solange man noch in einem anderen Raum sitzt.
  String? _invitedTo;

  /// Wie [_invitedTo], aber erst, wenn feststeht, dass es den bisherigen Raum noch gibt.
  String? get openInvitation => room == null ? null : _invitedTo;

  /// Tabu: wann der laufende Zug endet (Uhr dieses Handys).
  DateTime? turnDeadline;

  /// Geo-Bingo: Spielende und Ende jeder Abstimmung (Claim-ID → Zeitpunkt), ebenfalls nach der Uhr dieses Handys.
  DateTime? geoBingoDeadline;
  Map<String, DateTime> voteDeadlines = const {};

  /// Geo-Bingo: der eigene Straßenbild-Viewer, aus dem ein Fund gemeldet wird.
  final streetView = StreetViewController();

  /// Gesetzt, solange man ohne Server mit einem Handy spielt.
  LocalController? local;

  /// Beitreten mit einem Code, den es nicht gibt: Feld rot. [codeRejections] zählt hoch, damit es jedes Mal wackelt.
  bool codeInvalid = false;
  int codeRejections = 0;

  final nameInput = TextEditingController();
  final codeInput = TextEditingController();

  /// Eigenes Impostor-Wort, das der Host gerade tippt, aber noch nicht übernommen hat.
  final customWordInput = TextEditingController();
  final customImpostorWordInput = TextEditingController();

  /// Geo-Bingo: eigener Begriff, den der Host gerade tippt, bevor er ihn hinzufügt.
  final geoBingoMotifInput = TextEditingController();

  /// Nobody is Perfect und Wavelength: was im Textfeld steht, noch nicht abgeschickt.
  final answerInput = TextEditingController();

  /// Bekommt den Fokus, wenn der Name fehlt.
  final nameFocus = FocusNode();

  Timer? _toastTimer;
  bool _screenOn = false;
  bool _warnsBeforeLeaving = false;
  bool _disposed = false;

  Future<void> start() => _link.start();

  void resume() => _link.resume();

  @override
  void dispose() {
    _disposed = true;
    if (_screenOn) keepScreenOn(false);
    if (_warnsBeforeLeaving) warnBeforeLeaving(false);
    _toastTimer?.cancel();
    _link.dispose();
    local?.dispose();
    nameInput.dispose();
    codeInput.dispose();
    customWordInput.dispose();
    customImpostorWordInput.dispose();
    geoBingoMotifInput.dispose();
    answerInput.dispose();
    nameFocus.dispose();
    language.dispose();
    super.dispose();
  }

  void _changed() {
    if (_disposed) return;
    _updateScreen();
    _updateLeaveWarning();
    notifyListeners();
  }

  /// Das Display bleibt nur während eines Spiels an, in der Lobby darf es ausgehen und Akku sparen.
  void _updateScreen() {
    if (_playing == _screenOn) return;
    _screenOn = _playing;
    keepScreenOn(_screenOn);
  }

  /// Ein lokales Spiel steht nur im Arbeitsspeicher. Online kommt man nach dem Neuladen zurück in den Raum.
  void _updateLeaveWarning() {
    if (playingLocally == _warnsBeforeLeaving) return;
    _warnsBeforeLeaving = playingLocally;
    warnBeforeLeaving(_warnsBeforeLeaving);
  }

  bool get playingLocally => local != null && local!.stage != Stage.setup;

  bool get _playing {
    if (local != null) return playingLocally;
    final phase = room?.phase;
    return phase != null && phase != Phase.lobby;
  }

  /// Deutsch ↔ Englisch. Der Server bekommt es mit, damit Hinweise und Fehler passen.
  void toggleLanguage() {
    _useLanguage(language.value.other);
    storage.write(_languageKey, language.value.wire);
    _link.send(ClientMessage.setLanguage(language.value));
    _changed();
  }

  void _useLanguage(Language next) {
    language.value = next;
    appLanguage = next;
    device.setPageLanguage(next.wire);
  }

  void _setStatus(ConnectionStatus next) {
    status = next;
    _waitingForRoom = false;
    _dropLobbyChanges();
    _changed();
  }

  void _rejoin() {
    final current = session;
    if (current == null || playingElsewhere) return;
    _waitingForRejoin = true;
    _link.send(ClientMessage.rejoin(current.code, current.secret, language.value));
  }

  void continueHere() {
    playingElsewhere = false;
    _rejoin();
    _changed();
  }

  /// Die gespeicherte Anmeldung bleibt: Im selben Browser gehört sie auch dem Tab, der jetzt spielt.
  void quitHere() {
    _invitedTo = null;
    playingElsewhere = false;
    session = null;
    device.showRoomInAddress(null);
    _changed();
  }

  void handleMessage(ServerMessage msg) {
    switch (msg) {
      case Joined(:final code, :final secret):
        session = Session(code, secret);
        _waitingForRejoin = false;
        _waitingForRoom = false;
        if (code == _invitedTo) _invitedTo = null;
        storage.writeJson(_sessionKey, {'code': code, 'secret': secret});
        device.showRoomInAddress(code);
      case StateMessage(:final state):
        // Ein eigenes Wort gilt nur für eine Runde, also beim Spielstart auch das Eingabefeld leeren
        if (room?.phase == Phase.lobby && state.phase != Phase.lobby) _clearWordInputs();
        // Neue Frage oder neuer Hinweis, neues leeres Textfeld
        if (state.phase != Phase.writing || state.round != room?.round) answerInput.clear();
        _give(signalFor(room, state));
        room = state;
        // Restzeit statt Endzeitpunkt vom Server, damit falsch gestellte Handy-Uhren nicht stören
        final tabu = state.tabu;
        turnDeadline = tabu != null && state.phase == Phase.turn
            ? DateTime.now().add(Duration(milliseconds: tabu.remainingMs))
            : null;
        final geoBingo = state.phase == Phase.geoBingo ? state.geoBingo : null;
        DateTime inMs(int ms) => DateTime.now().add(Duration(milliseconds: ms));
        geoBingoDeadline = geoBingo == null ? null : inMs(geoBingo.remainingMs);
        voteDeadlines = {for (final c in geoBingo?.claims ?? const <GeoBingoClaim>[]) c.id: inMs(c.remainingMs)};
        _sendNextLobbyChange();
      case LeftRoom():
        _forgetRoom();
      case Replaced():
        playingElsewhere = true;
        room = null;
        _dropLobbyChanges();
      case Kicked():
        _forgetRoom();
        showToast(texts.toastKicked);
        return;
      case ErrorMessage(:final message, :final key):
        _waitingForRoom = false;
        _dropLobbyChanges();
        if (key == 'error.rooms.unknown' && session == null) {
          codeInvalid = true;
          codeRejections++;
        }
        if (_waitingForRejoin) {
          _waitingForRejoin = false;
          // Den Raum gibt es noch, nur heute nicht mehr. Der gespeicherte Platz gilt beim nächsten Öffnen wieder.
          if (key == 'error.dailyLimit') {
            quitHere();
          } else {
            // Raum gibt es nach einem Server-Neustart nicht mehr
            final invited = _invitedTo != null;
            _forgetRoom();
            // Sonst sähe es so aus, als gäbe es den Raum aus der Einladung nicht
            if (invited) break;
          }
        }
        showToast(message);
      case Pong():
        return;
    }
    _changed();
  }

  void _give(Signal signal) {
    switch (signal) {
      case Signal.beep:
        beep();
      case Signal.vibrate:
        vibrate();
      case Signal.none:
        break;
    }
  }

  void _forgetRoom() {
    session = null;
    room = null;
    _invitedTo = null;
    playingElsewhere = false;
    _waitingForRejoin = false;
    _dropLobbyChanges();
    _clearWordInputs();
    storage.write(_sessionKey, null);
    device.showRoomInAddress(null);
  }

  void _clearWordInputs() {
    customWordInput.clear();
    customImpostorWordInput.clear();
  }

  void showToast(String text) {
    toast = text;
    _toastTimer?.cancel();
    _toastTimer = Timer(_toastDuration, () {
      toast = null;
      _changed();
    });
    _changed();
  }

  /// false, wenn gerade keine Verbindung steht.
  bool _send(ClientMessage msg) {
    final sent = _link.send(msg);
    if (!sent) showToast(texts.toastOffline);
    return sent;
  }

  /// Schickt eine Änderung, die vom Stand im Raum ausgeht. [message] bekommt den Stand nach der vorigen Änderung.
  void _changeLobby(ClientMessage Function(RoomView room) message) {
    _lobbyChanges.add(message);
    if (!_waitingForLobbyChange) _sendNextLobbyChange();
  }

  void _sendNextLobbyChange() {
    _waitingForLobbyChange = false;
    final current = room;
    if (current == null) return _dropLobbyChanges();
    if (_lobbyChanges.isNotEmpty) _waitingForLobbyChange = _send(_lobbyChanges.removeFirst()(current));
  }

  void _dropLobbyChanges() {
    _lobbyChanges.clear();
    _waitingForLobbyChange = false;
  }

  // ---- Startseite ------------------------------------------------------

  bool _requireName() {
    nameInput.text = nameInput.text.trim();
    if (nameInput.text.isEmpty) {
      showToast(texts.toastNameMissing);
      nameFocus.requestFocus();
      return false;
    }
    storage.writeJson(_nameKey, nameInput.text);
    return true;
  }

  void create() {
    if (_requireName()) _enterRoom(ClientMessage.create(nameInput.text, language.value));
  }

  void _enterRoom(ClientMessage msg) {
    if (_waitingForRoom || session != null) return;
    _waitingForRoom = _send(msg);
  }

  void join() {
    if (!_requireName()) return;
    final code = codeInput.text.trim();
    if (code.isEmpty) {
      showToast(texts.toastCodeMissing);
      return;
    }
    _enterRoom(ClientMessage.join(code, nameInput.text, language.value));
  }

  void codeChanged() {
    if (!codeInvalid) return;
    codeInvalid = false;
    _changed();
  }

  /// Enter im Namensfeld: beitreten, wenn schon ein Code dasteht, sonst Raum erstellen.
  void submitName() {
    if (status != ConnectionStatus.online) return;
    codeInput.text.isEmpty ? create() : join();
  }

  /// Der Code aus einem Einladungslink steht im Feld zum Beitreten. Sitzt man noch in einem anderen Raum, fragt die
  /// App nach. Ein laufendes lokales Spiel bleibt dabei bestehen.
  void openInvite(String code) {
    _invitedTo = session == null || session!.code == code ? null : code;
    if (room?.code != code) codeInput.text = code;
    codeInvalid = false;
    _changed();
  }

  /// Der Server räumt den alten Platz erst, wenn der neue sicher ist.
  void acceptInvitation() {
    final code = openInvitation;
    if (code == null || _waitingForRoom || !_requireName()) return;
    _waitingForRoom = _send(ClientMessage.join(code, nameInput.text, language.value));
  }

  void declineInvitation() {
    _invitedTo = null;
    codeInput.clear();
    _changed();
  }

  void openLocal() {
    local = LocalController(
      storage: storage,
      toast: showToast,
      confirm: (question, yes) => confirm(question, yes),
      exit: closeLocal,
      beep: beep,
      now: now,
    )..addListener(_changed);
    _changed();
  }

  void closeLocal() {
    final old = local;
    local = null;
    _changed();
    old?.dispose();
  }

  // ---- Lobby -----------------------------------------------------------

  void setSettingsOpen(bool open) {
    settingsOpen = open;
    storage.writeJson(_settingsOpenKey, open);
    _changed();
  }

  void selectGame(GameType game) {
    if (game != room?.game) _send(ClientMessage.selectGame(game));
    _changed();
  }

  void changePlayerLimit(int step) =>
      _changeLobby((room) => ClientMessage.setPlayerLimit(room.playerLimit.value + step));

  void toggleReady() => _send(ClientMessage.setReady(!(room?.you.ready ?? false)));

  /// Schickt die Impostor-Einstellungen. Was nicht angegeben ist, bleibt wie es auf dem Server steht.
  void configureImpostor({bool? seesCategory, String? customWord, String? customImpostorWord}) =>
      _changeLobby((room) {
        final current = room.impostorSettings;
        return ClientMessage.configureImpostor(
          impostorSeesCategory: seesCategory ?? current.impostorSeesCategory,
          customWord: customWord ?? current.customWord ?? '',
          customImpostorWord: customImpostorWord ?? current.customImpostorWord ?? '',
        );
      });

  /// Das Wort der Impostor zählt nur bei Doppelgänger.
  void saveWord() => configureImpostor(
    customWord: customWordInput.text,
    customImpostorWord: room?.game == GameType.doppelgaenger ? customImpostorWordInput.text : '',
  );

  void clearWord() {
    _clearWordInputs();
    configureImpostor(customWord: '', customImpostorWord: '');
  }

  void setImpostorOptions({
    int impostorCountStep = 0,
    bool? randomStartPlayer,
    bool? impostorsSeeEachOther,
    ImpostorWordDistance? impostorWordDistance,
  }) => _changeLobby((room) {
    final current = room.impostorSettings;
    return ClientMessage.setImpostorOptions(
      impostorCount: current.impostorCount + impostorCountStep,
      randomStartPlayer: randomStartPlayer ?? current.randomStartPlayer,
      impostorsSeeEachOther: impostorsSeeEachOther ?? current.impostorsSeeEachOther,
      impostorWordDistance: impostorWordDistance ?? current.impostorWordDistance,
    );
  });

  void changeImpostorCount(int step) => setImpostorOptions(impostorCountStep: step);

  /// Die Auswahl mit [id] an oder aus, in der Reihenfolge von [all].
  static List<String> _withChoice(Iterable<String> all, List<String> selectedIds, String id, bool selected) => [
    for (final c in all)
      if (c == id ? selected : selectedIds.contains(c)) c,
  ];

  void toggleCategory(String id, bool selected) => _changeLobby((room) {
    final current = room.impostorSettings;
    return ClientMessage.setImpostorCategories(
      _withChoice(current.allCategories, current.selectedCategories, id, selected),
    );
  });

  void _configureWerwolf({
    int? Function(WerwolfSettings current)? werewolfCount,
    List<String> Function(WerwolfSettings current)? roles,
    bool? hostIsGameMaster,
  }) => _changeLobby((room) {
    final current = room.werwolfSettings;
    return ClientMessage.configureWerwolf(
      werewolfCount: werewolfCount != null ? werewolfCount(current) : current.werewolfCount,
      roles: roles?.call(current) ?? current.selectedRoles,
      hostIsGameMaster: hostIsGameMaster ?? current.hostIsGameMaster,
    );
  });

  void changeWerewolfCount(int step) =>
      _configureWerwolf(werewolfCount: (current) => current.effectiveWerewolfCount + step);

  void autoWerewolves() => _configureWerwolf(werewolfCount: (_) => null);

  void setHostIsGameMaster(bool value) => _configureWerwolf(hostIsGameMaster: value);

  /// Schickt die Auswahl in der Reihenfolge der Rollenliste.
  void toggleRole(String id, bool selected) => _configureWerwolf(
    roles: (current) =>
        _withChoice(gameData.specialRoles.map((role) => role.id), current.selectedRoles, id, selected),
  );

  void configureTabu({int turnSecondsStep = 0, bool? autoTeams, int teamCountStep = 0, int targetScoreStep = 0}) =>
      _changeLobby((room) {
        final current = room.tabuSettings;
        return ClientMessage.configureTabu(
          turnSeconds: current.turnSeconds + turnSecondsStep,
          autoTeams: autoTeams ?? current.autoTeams,
          teamCount: current.teamCount + teamCountStep,
          targetScore: current.targetScore + targetScoreStep,
        );
      });

  void changeTurnSeconds(int step) => configureTabu(turnSecondsStep: step * Tabu.turnSecondsStep);

  void changeTargetScore(int step) => configureTabu(targetScoreStep: step * Tabu.targetScoreStep);

  void changeTeamCount(int step) => configureTabu(teamCountStep: step);

  void chooseTeam(int team) => _send(ClientMessage.chooseTeam(team));

  /// Host verschiebt jemanden ins nächste Team (nach dem letzten wieder ins erste).
  void moveToNextTeam(String playerId) => _changeLobby((room) {
    final settings = room.tabuSettings;
    final current = settings.teams.indexWhere((ids) => ids.contains(playerId));
    return ClientMessage.chooseTeam((current + 1) % settings.teamCount, targetId: playerId);
  });

  void changeQuestionCount(int step) => _changeLobby(
    (room) => ClientMessage.configureNobodyIsPerfect(room.nobodyIsPerfectSettings.questionCount + step),
  );

  void changeClueCount(int step) =>
      _changeLobby((room) => ClientMessage.configureWavelength(room.wavelengthSettings.cluesPerPlayer + step));

  void changeQuizQuestionCount(int step) =>
      _changeLobby((room) => ClientMessage.configureQuizDuel(room.quizDuelSettings.questionCount + step));

  void toggleQuizCategory(String id, bool selected) => _changeLobby((room) {
    final current = room.quizDuelSettings;
    return ClientMessage.setQuizDuelCategories(
      _withChoice(current.allCategories, current.selectedCategories, id, selected),
    );
  });

  void toggleTabuCategory(String id, bool selected) => _changeLobby((room) {
    final current = room.tabuSettings;
    return ClientMessage.setTabuCategories(
      _withChoice(current.allCategories, current.selectedCategories, id, selected),
    );
  });

  void setBuzzerLockout(bool lockout) => _send(ClientMessage.configureBuzzer(lockout));

  void changeGeoBingoMinutes(int step) => _changeLobby((room) {
    final current = room.geoBingoSettings;
    return ClientMessage.configureGeoBingo(current.minutes + step * GeoBingo.minutesStep, current.size);
  });

  /// Felder pro Reihe, 3×3 bis 6×6.
  void changeGeoBingoSize(int step) => _changeLobby((room) {
    final current = room.geoBingoSettings;
    return ClientMessage.configureGeoBingo(current.minutes, current.size + step);
  });

  /// Ob der Begriff doppelt oder zu viel ist, prüft der Server und meldet es.
  void addGeoBingoMotif() {
    final motif = geoBingoMotifInput.text.trim();
    if (motif.isEmpty) return;
    _changeLobby((room) => ClientMessage.setGeoBingoMotifs([...room.geoBingoSettings.motifs, motif]));
    geoBingoMotifInput.clear();
  }

  void removeGeoBingoMotif(String motif) => _changeLobby(
    (room) => ClientMessage.setGeoBingoMotifs([...room.geoBingoSettings.motifs.where((m) => m != motif)]),
  );

  Future<void> shareRoom() async {
    final code = room?.code;
    if (code == null) return;
    switch (await share(code, texts.shareInvite(code))) {
      case device.ShareResult.copied:
        showToast(texts.toastLinkCopied);
      case device.ShareResult.failed:
        showToast(texts.toastShareFailed);
      case device.ShareResult.shared || device.ShareResult.cancelled:
        break;
    }
  }

  Future<void> leave() async {
    if (!await confirm(texts.confirmLeave, texts.confirmLeaveYes)) return;
    if (!_link.send(ClientMessage.leave())) {
      _forgetRoom();
      _changed();
    }
  }

  Future<void> kick(String playerId) async {
    final player = room?.players.where((p) => p.id == playerId).firstOrNull;
    if (player == null) return;
    if (await confirm(texts.confirmKick(player.name), texts.confirmKickYes)) {
      _send(ClientMessage.kick(player.id));
    }
  }

  // ---- Im Spiel --------------------------------------------------------

  void startGame() => _send(ClientMessage.start());
  /// Für Knöpfe, die weiterschalten: schickt mit, was gerade zu sehen ist.
  void _advance(ClientMessage Function(Phase phase, int round) message) {
    final current = room;
    if (current == null || _doubleTap.isSecond((current.phase, current.round))) return;
    _send(message(current.phase, current.round));
  }

  /// Dasselbe für die Tabu-Karte.
  void _judgeCard(ClientMessage Function(String? word) message) {
    final word = room?.tabu?.card?.word;
    if (!_doubleTap.isSecond(word)) _send(message(word));
  }

  void nextPhase() => _advance(ClientMessage.nextPhase);
  void setAlive(String playerId, bool alive) => _send(ClientMessage.setAlive(playerId, alive));
  void startVoting() => _send(ClientMessage.startVoting());
  void vote(String targetId) => _send(ClientMessage.vote(targetId));
  void startTurn() => _send(ClientMessage.startTurn());
  void wordCorrect() => _judgeCard(ClientMessage.wordCorrect);
  void wordSkip() => _judgeCard(ClientMessage.wordSkip);
  void buzz() => _judgeCard(ClientMessage.buzz);

  Future<void> cancelTurn() async {
    final asked = room;
    if (!await confirm(texts.confirmCancelTurn, texts.confirmCancelRoundYes)) return;
    // Während der Rückfrage läuft die Uhr weiter, inzwischen kann schon der nächste Zug laufen.
    final sameTurn = room?.phase == Phase.turn && room?.round == asked?.round;
    if (sameTurn) _send(ClientMessage.cancelTurn());
  }

  void submitAnswer() {
    if (answerInput.text.trim().isEmpty) {
      showToast(texts.toastAnswerMissing);
      return;
    }
    _send(ClientMessage.submitAnswer(answerInput.text));
  }

  void guessAnswer(String choice) => _send(ClientMessage.guessAnswer(choice));
  void submitClue() {
    if (answerInput.text.trim().isEmpty) {
      showToast(texts.toastClueMissing);
      return;
    }
    _send(ClientMessage.submitClue(answerInput.text));
  }

  void tipPosition(int position) => _send(ClientMessage.tipPosition(position));
  void skipWaiting() => _advance(ClientMessage.skipWaiting);
  void nextQuestion() => _advance(ClientMessage.nextQuestion);
  void pressBuzzer() {
    if (_send(ClientMessage.pressBuzzer())) vibrate();
  }

  void releaseBuzzer() => _send(ClientMessage.releaseBuzzer());
  void judgeBuzzer(String playerId, {required bool correct}) =>
      _send(ClientMessage.judgeBuzzer(playerId, correct: correct));

  /// Meldet das Feld mit genau der Ansicht, die man gerade im eigenen Straßenbild sieht.
  Future<void> claimGeoBingoField(int field) async {
    final spot = await streetView.currentSpot();
    if (spot == null) {
      showToast(texts.toastStreetViewLoading);
      return;
    }
    _send(ClientMessage.claimGeoBingoField(field, spot));
  }

  void voteGeoBingo(String claimId, bool accept) => _send(ClientMessage.voteGeoBingo(claimId, accept));
  void nextRound() => _send(ClientMessage.nextRound());

  Future<void> backToLobby() async {
    if (await confirm(texts.confirmBackToLobby, texts.confirmBackToLobbyYes)) {
      _send(ClientMessage.backToLobby());
    }
  }

  Future<void> forgetDevice() async {
    final inRoom = session != null && !playingElsewhere;
    final question = inRoom ? texts.confirmForgetInRoom : texts.confirmForget;
    if (!await confirm(question, texts.confirmForgetYes)) return;

    if (inRoom) _link.send(ClientMessage.leave());
    _forgetRoom();
    forgetLocalData(storage);
    nameInput.clear();
    storage.write(_nameKey, null);
    storage.write(_languageKey, null);
    showToast(texts.toastForgotten);
  }
}
