// Rahmen der App: Farben je nach Spielphase, Seiten und die Wahl der Ansicht.
import 'package:material_ui/material_ui.dart';

import 'view_model/app_controller.dart';
import '../../data/services/connection.dart';
import '../../data/repositories/game_data.dart';
import '../../l10n/l10n.dart';
import '../local/view_model/local_controller.dart';
import '../../domain/models/models.dart';
import '../games/widgets/buzzer.dart';
import '../games/widgets/geo_bingo.dart';
import '../games/widgets/geo_bingo_play.dart';
import '../games/widgets/impostor.dart';
import '../games/widgets/nobody_is_perfect.dart';
import '../games/widgets/quiz_duel.dart';
import '../games/widgets/tabu.dart';
import '../games/widgets/waiting.dart';
import '../games/widgets/wavelength.dart';
import '../games/widgets/werwolf.dart';
import '../home/widgets/home.dart';
import '../legal/widgets/legal.dart';
import '../lobby/widgets/lobby.dart';
import '../local/widgets/local.dart';
import 'widgets/language/language_flag.dart';
import 'widgets/showcase.dart';
import 'themes/theme.dart';
import 'widgets/widgets.dart';
import 'app_frame.dart';
import 'confirm_dialog.dart';

export 'app_frame.dart';
export 'confirm_dialog.dart';

class AryntaApp extends StatefulWidget {
  const AryntaApp(this.controller, {super.key});

  final AppController controller;

  @override
  State<AryntaApp> createState() => _AryntaAppState();
}

class _AryntaAppState extends State<AryntaApp> {
  final _navigator = GlobalKey<NavigatorState>();
  late final AppLifecycleListener _lifecycle;

  AppController get controller => widget.controller;

  @override
  void initState() {
    super.initState();
    controller.confirm = _confirm;
    _lifecycle = AppLifecycleListener(onResume: controller.resume);
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    super.dispose();
  }

  Future<bool> _confirm(String question, String yesLabel) async {
    final context = _navigator.currentState?.overlay?.context;
    if (context == null) return false;
    final answer = await showDialog<bool>(
      context: context,
      barrierDismissible: false,
      barrierColor: const Color(0xA6140A0B),
      builder: (_) => ConfirmDialog(question: question, yesLabel: yesLabel),
    );
    return answer ?? false;
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: controller.language,
    builder: (context, language, _) => _app(Locale(language.wire)),
  );

  Widget _app(Locale locale) => MaterialApp(
    title: 'Arynta',
    navigatorKey: _navigator,
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: AppLocalizations.supportedLocales,
    // Die Material-Texte kommen aus material_ui, nicht aus flutter_localizations
    localizationsDelegates: const [AppLocalizations.delegate, ...GlobalMaterialLocalizations.delegates],
    theme: duskTheme,
    builder: (context, child) => ListenableBuilder(
      listenable: controller,
      builder: (context, _) => AnimatedTheme(
        data: themeFor(controller.local == null ? controller.room?.phase : null),
        duration: context.motion(700),
        child: Builder(
          builder: (context) => AnnotatedRegion(value: statusIconsOn(context.palette.bg), child: child!),
        ),
      ),
    ),
    routes: {
      '/': (_) => GameScreen(controller),
      impressumRoute: (_) => const ImpressumScreen(),
      datenschutzRoute: (_) => const DatenschutzScreen(),
    },
  );
}

class GameScreen extends StatelessWidget {
  const GameScreen(this.controller, {super.key});

  static const _phoneMaxWidth = 600.0;

  final AppController controller;

  @override
  Widget build(BuildContext context) => PageTitle('Arynta', child: _guardBack(_screen()));

  /// Zurück beendet ein lokales Spiel erst nach Rückfrage, sonst wäre der Spielstand weg.
  Widget _guardBack(Widget screen) => ListenableBuilder(
    listenable: controller,
    builder: (_, child) => PopScope(
      canPop: !controller.playingLocally,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) controller.local?.quit();
      },
      child: child!,
    ),
    child: screen,
  );

  Widget _screen() => ListenableBuilder(
    listenable: controller,
    builder: (context, _) {
      final padding = MediaQuery.paddingOf(context);
      final toast = controller.toast;
      return Scaffold(
        body: Stack(
          children: [
            Column(
              children: [
                // Der Platz bleibt immer an derselben Stelle, damit darunter nichts neu aufgebaut wird
                controller.local == null && controller.status != ConnectionStatus.online
                    ? StatusBar(controller.status)
                    : const SizedBox.shrink(),
                // Neu aufbauen beim Sprachwechsel, damit auch Teile ohne eigenen Neuaufbau die neuen Texte zeigen
                Expanded(
                  child: KeyedSubtree(
                    key: ValueKey(controller.language.value),
                    child: _fullscreen() ?? (_isShowcase ? _showcase(context, padding) : _narrow(context, padding)),
                  ),
                ),
              ],
            ),
            if (toast != null)
              Positioned(left: 16, right: 16, bottom: padding.bottom > 16 ? padding.bottom : 16, child: Toast(toast)),
          ],
        ),
      );
    },
  );

  Widget _narrow(BuildContext context, EdgeInsets padding) {
    final body = _body(context);
    final flag = LanguageFlag(controller);
    // Auf dem Handy teilt sich die Flagge die Zeile mit der Kartenüberschrift, damit der Knopf im Bild bleibt
    final flagBesideHeading =
        controller.local?.stage == Stage.card && MediaQuery.sizeOf(context).width < _phoneMaxWidth;
    return SmoothScroll(
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          16 + padding.left,
          padding.top > 24 ? padding.top : 24,
          16 + padding.right,
          padding.bottom > 32 ? padding.bottom : 32,
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 448),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 20,
              children: [
                if (flagBesideHeading)
                  Row(
                    children: [
                      Expanded(child: body.first),
                      flag,
                    ],
                  )
                else
                  Align(alignment: Alignment.centerRight, child: flag),
                ...body.skip(flagBesideHeading ? 1 : 0),
                Footer(controller),
              ],
            ),
          ),
        ),
      ),
    );
  }

  /// Eine laufende Geo-Bingo-Runde füllt den ganzen Bildschirm mit dem Straßenbild, ohne Fußzeile.
  Widget? _fullscreen() {
    final room = controller.room;
    final geoBingo = room?.geoBingo;
    if (controller.local != null || controller.openInvitation != null) return null;
    if (room == null || geoBingo == null || room.phase != Phase.geoBingo) return null;
    return GeoBingoPlay(controller: controller, room: room, game: geoBingo);
  }

  /// Start, Lokal-Einrichtung und Lobby nutzen die ganze Breite.
  bool get _isShowcase {
    final local = controller.local;
    if (local != null) return local.stage == Stage.setup;
    if (controller.openInvitation != null) return false;
    final room = controller.room;
    return room == null ? controller.session == null : room.phase == Phase.lobby;
  }

  Widget _showcase(BuildContext context, EdgeInsets padding) {
    final side = (MediaQuery.sizeOf(context).width * 0.04).clamp(16.0, 56.0);
    final atStart = controller.room == null;
    final local = controller.local;
    final room = controller.room;
    // Startbild, sonst das Bild des gewählten Spiels
    final backdrop = local != null
        ? gameHeroes[local.setup.game]
        : room != null
        ? gameHeroes[room.game]
        : controller.session == null
        ? homeImage
        : null;
    return DecoratedBox(
      decoration: showcaseBackground,
      child: SmoothScroll(
        child: CustomScrollView(
          slivers: [
            // Das große Bild reicht bis an den Rand, deshalb liegt der Abstand erst um den Inhalt
            SliverToBoxAdapter(
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  ?backdrop == null ? null : ShowcaseBackdrop(backdrop),
                  Padding(
                    padding: EdgeInsets.fromLTRB(
                      side + padding.left,
                      padding.top > 20 ? padding.top : 20,
                      side + padding.right,
                      0,
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 24,
                      children: [
                        ShowcaseBar(
                          online: controller.status == ConnectionStatus.online,
                          language: LanguageFlag(controller),
                          tabs: atStart ? [texts.tabMultiplayer, texts.tabLocal] : const [],
                          selectedTab: controller.local == null ? 0 : 1,
                          onTab: (tab) => tab == 1 ? controller.openLocal() : controller.local?.quit(),
                        ),
                        ..._body(context),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            // Bei wenig Inhalt rutscht der Fuß an den unteren Rand des Fensters
            SliverFillRemaining(
              hasScrollBody: false,
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  side + padding.left,
                  24,
                  side + padding.right,
                  padding.bottom > 32 ? padding.bottom : 32,
                ),
                child: Align(
                  alignment: Alignment.bottomCenter,
                  child: SizedBox(width: double.infinity, child: Footer(controller)),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  List<Widget> _body(BuildContext context) {
    final local = controller.local;
    if (local != null) return localView(context, local);
    final room = controller.room;
    if (room == null) {
      if (controller.playingElsewhere) return elsewhereView(controller);
      return controller.session != null ? reconnectingView(controller) : homeView(context, controller);
    }
    if (controller.openInvitation case final invited?) return invitationView(controller, room.code, invited);
    if (room.phase == Phase.lobby) return lobbyView(context, controller, room);
    if (room.werwolf case final werwolf?) return werwolfView(controller, room, werwolf);
    if (room.tabu case final tabu?) return tabuView(controller, room, tabu);
    if (room.nobodyIsPerfect case final game?) return nobodyIsPerfectView(controller, room, game);
    if (room.quizDuel case final game?) return quizDuelView(controller, room, game);
    if (room.wavelength case final game?) return wavelengthView(controller, room, game);
    if (room.buzzer case final buzzer?) return buzzerView(controller, room, buzzer);
    if (room.geoBingo case final geoBingo?) return geoBingoView(controller, room, geoBingo);
    if (room.impostor case final impostor?) return impostorView(controller, room, impostor);
    return waitingView(controller, room);
  }
}
