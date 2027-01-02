# Arynta als Flutter-App

Hier liegt die Oberfläche der Spielesammlung, in Flutter geschrieben. Sie läuft im
Browser und als Android-App (`android/`), eine iOS-App kann später dazukommen. Starten, testen
und bauen steht im [README im Projektordner](../README.md#lokal-starten).

## Ordner

Die Struktur folgt dem Architektur-Leitfaden von Flutter
(docs.flutter.dev/app-architecture): Daten, Regeln und Oberfläche liegen getrennt, die
Oberfläche ist nach Bereichen geordnet, und `test/` spiegelt `lib/`.

```
lib/
├── main.dart                 Startpunkt: lädt die Spieldaten, liest BACKEND_URL, startet die App
├── data/                     Alles, was von außen kommt
│   ├── repositories/         game_data.dart: Rollen, Wörter, Bildpfade
│   └── services/             connection.dart (WebSocket), device/ und storage/
├── domain/                   Datenmodelle und Spielregeln, ohne Oberfläche
│   ├── models/               eine Datei pro Spiel, dazu room, messages, game, json
│   └── rules/                Regeln des lokalen Modus, eine Datei pro Spiel, dazu signals (Ton, Vibration)
└── ui/
    ├── core/                 Was mehrere Bereiche brauchen
    │   ├── app.dart          Rahmen der App und Wahl der Ansicht
    │   ├── themes/           Farben und Schriften
    │   ├── view_model/       AppController für die Online-Seite
    │   └── widgets/          Gemeinsame Bausteine
    ├── home/widgets/         Startseite
    ├── lobby/widgets/        Lobby
    ├── games/widgets/        Online-Ansichten pro Spiel
    ├── local/                Lokaler Modus: view_model/ und widgets/
    └── legal/widgets/        Impressum und Datenschutz
test/                         gleicher Aufbau wie lib/, dazu helpers/, fixtures/, web/ (Startcode), l10n/ und android/
tool/                         Hilfsskripte (Daten kopieren, Server-Antworten aufzeichnen)
web/                          index.html, Ladebildschirm, 404-Seite, Impressum und Datenschutz als HTML
assets/fonts/                 Schriften und ihre Lizenzen
assets/game/                  Kopien der Spieldaten und Bilder, nicht im Git
```

Ein View-Model (hier `AppController` und `LocalController`) hält den Zustand eines
Bereichs und bietet die Aktionen an. Die Dateien unter `widgets/` zeigen nur an und rufen
beim Tippen das View-Model auf. Im Code innerhalb von `lib/` sind die Imports relativ,
Tests und Skripte importieren über `package:arynta/…`.

Jede Datei behandelt ein Thema. Wo ein Bereich aus mehreren Dateien besteht, gibt es eine
Sammeldatei, die alle weiterreicht, zum Beispiel `domain/models/models.dart`,
`domain/rules/local_games.dart`, `ui/core/widgets/widgets.dart` (für `basics/`),
`shared.dart` (für `game_parts/`) und `showcase.dart` (für `showcase/`). Importiert wird
die Sammeldatei. Neue Teile trägst du dort als `export` ein.

## Wie die Teile zusammenspielen

`main.dart` baut einen `AppController` und übergibt ihm die Verbindung zum Backend. Der
Controller hält alles, was die Online-Seite weiß: Verbindungsstatus, den eigenen Raum, die
Eingabefelder und gemeldete Fehler. Jede Aktion der Oberfläche ist eine Methode am
Controller (`create()`, `join()`, `selectGame()`, `startGame()` und so weiter). Sie
schickt eine `ClientMessage` an den Server. Der Server antwortet mit dem neuen Zustand des
Raums, der Controller merkt ihn sich und die Oberfläche baut sich neu auf.

Die Ansichten rechnen also selbst nichts aus. Sie lesen `controller.room` und rufen beim
Tippen eine Methode auf. Welche Ansicht gerade zu sehen ist, entscheidet
`GameScreen._body()` in `ui/core/app.dart` anhand von Raum und Spielphase.

Der lokale Modus läuft ohne Server. Ihn steuert ein eigener `LocalController`, den der
`AppController` anlegt, sobald jemand auf „Lokal“ tippt. Die Regeln dafür stehen in
`domain/rules/` und entsprechen denen im Backend.

## data/, domain/ und die View-Models

| Datei | Inhalt |
| --- | --- |
| `ui/core/view_model/app_controller.dart` | Zustand der Online-Seite und alle Aktionen. Merkt sich Name und Raum im Gerät, damit man nach dem Neuladen wieder im Raum landet. |
| `data/services/connection.dart` | Hält die WebSocket-Verbindung offen, schickt alle 25 Sekunden ein Ping und baut abgebrochene Verbindungen nach 1 bis 10 Sekunden neu auf. Weckt den schlafenden Render-Server über `/health`. |
| `domain/models/` | Datenmodelle für die Nachrichten von und an den Server. Spiegelt `RoomView`, `GameType` und `Phase` aus dem Backend. |
| `data/repositories/game_data.dart` | Lädt Rollen und Wörter aus `assets/game/`. Hier stehen auch die Bildpfade (siehe unten). |
| `ui/local/view_model/` | Lokaler Modus: `local_controller.dart` steuert den Ablauf, `local_setup.dart` hält die gespeicherte Einrichtung, `local_played.dart` die schon gespielten Wörter und Fragen. |
| `domain/rules/` | Regeln des lokalen Modus, eine Datei pro Spiel und `common.dart` für Zufall und Namen, mit eigenen Tests. Entsprechen den Regeln im Backend. |

## data/services/device und storage

Browser und App brauchen an ein paar Stellen unterschiedlichen Code. `storage.dart` und
`device.dart` wählen über bedingte Exporte die passende Datei: `*_web.dart` für den
Browser, `*_io.dart` für Android und iOS.

`storage.dart` speichert kleine Werte wie den Namen. Im Browser landet das im
localStorage, unter denselben Schlüsseln wie bei der früheren TypeScript-Seite. Wer sie
benutzt hat, behält also seinen Namen. `device.dart` kümmert sich um
die Adresszeile, das Teilen des Raumlinks und E-Mail-Links.

## ui/

| Datei | Inhalt |
| --- | --- |
| `core/app.dart` | Rahmen der App: Thema je nach Phase und die Wahl der Ansicht. Daneben `app_frame.dart` (Statuszeile, Meldungen, Fußzeile) und `confirm_dialog.dart`. |
| `core/themes/theme.dart` | Farben und Schriften. Dunkelrot für Start und Lobby, eigene Farben für Nacht und Tag bei Werwolf. |
| `core/widgets/basics/` | Allgemeine Bausteine: `buttons`, `inputs` (Feld, Häkchen, Stepper), `check_mark` (nur das animierte Kästchen, steckt in jedem `AppCheck`), `floating_label` (Beschriftung, die beim Antippen klein auf den Rahmen wandert: `InputDecoration.withFloatingLabel`, im `AppField` über `floatingLabel` einzuschalten, bisher bei den Spielernamen im lokalen Modus), `stepper_control` (Minus, Zahl und Plus, steckt in jedem `AppStepper`. Steht die Zahl an einer Grenze, setzt ein Tipp darauf sie auf `defaultValue` zurück), `rolling_number` (Zahl, die beim Wechsel rollt), `smooth_scroll` (weiches Scrollen mit dem Mausrad, um jeden senkrechten Scrollbereich legen), `texts` (Überschriften) und `layout` (Kästen, Raster, Aufklappen). |
| `core/widgets/game_parts/` | Bausteine, die online und lokal gleich aussehen: `game_options` (Einstellungen), `cards` (Rollen- und Wortkarte), `impostor_card` (Cover hochziehen, darunter das Wort), `tabu_board`, `nobody_is_perfect_board`, `quiz_duel_board`, `wavelength_board` (Skala, Hinweisfeld, Zeiger) und `wavelength_dial` (die Zeichnung der Skala). |
| `core/widgets/showcase/` | TV-Oberfläche von Start, Lobby und lokaler Einrichtung (siehe unten): `showcase_bar`, `game_hero`, `game_row`, `backdrop` und `showcase_layout`. |
| `home/widgets/home.dart` | Startseite und die Ansicht beim Wiedereinstieg in einen Raum. |
| `lobby/widgets/lobby.dart` | Lobby mit Raumcode, Spielauswahl und Einstellungen. |
| `local/widgets/` | Ansichten des lokalen Modus. `local.dart` wählt die Ansicht, dazu `local_setup`, `local_cards`, `local_tabu`, `local_nobody_is_perfect`, `local_quiz_duel` und `local_wavelength`. |
| `core/widgets/players.dart` | Mitspielerliste und Bereit-Knopf. |
| `legal/widgets/` | `impressum.dart` und `datenschutz.dart`, gemeinsamer Aufbau in `legal_layout.dart`. Der Text steht auch in `web/`, Änderungen also an beiden Stellen machen. |
| `games/widgets/` | Je eine Datei pro Spiel mit den Online-Ansichten während des Spiels. Dazu `waiting.dart` für alle, die mitten im Spiel dazukommen. |

### Startseite im TV-Stil

Start, Lobby und lokale Einrichtung nutzen die ganze Breite des Fensters. Oben steht die
Kopfleiste (`ShowcaseBar`) mit den Tabs „Multiplayer“ und „Lokal“, darunter der große
Titel (`GameHero`) und die Reihe der Spielkarten (`GameRow`). Alle anderen Ansichten,
also die laufenden Spiele, stehen in einer schmalen Spalte in der Mitte. Welche Form gilt,
entscheidet `GameScreen._isShowcase`.

Hinter Kopfleiste und Titel liegt rechts ein großes Bild (`ShowcaseBackdrop`). Es reicht
bis an den oberen und rechten Fensterrand und läuft nach links und unten in den
Hintergrund aus. Auf Handys liegt es blass hinter dem Text. Auf der Startseite ist es das
Startbild, in Lobby und lokaler Einrichtung das Bild des gewählten Spiels. Hat das Spiel
keins, zeigt der Titel einen Farbschein in der Farbe des Spiels.

Impressum und Datenschutz stehen am unteren Fensterrand, solange die Seite kürzer ist als
das Fenster. Ist sie länger, kommen sie nach dem Inhalt.

## Bilder

Die Originale liegen im Projektordner unter `assets/images/`. `tool/sync_assets.dart`
kopiert sie nach `app/assets/game/`. Eingetragen werden sie in `lib/data/repositories/game_data.dart`:

| Konstante | Wofür | Format |
| --- | --- | --- |
| `homeImage` | Großes Bild auf der Startseite | Querformat, das Motiv rechts, die linke Hälfte dunkel |
| `gameHeroes` | Großes Bild pro Spiel in Lobby und lokaler Einrichtung | wie das Startbild |
| `gamePosters` | Spielkarte in der Spielereihe | Hochformat, etwa 2 zu 3 |
| `roleImages` | Kartenbild einer Werwolf-Rolle | Hochformat |
| `playerCards` | Cover der Karte bei Impostor und Doppelgänger, zufällig gezogen, je Spiel eigene Figuren | Hochformat, etwa 2 zu 3, oben und unten Platz für Text |

Ein neues Bild einbauen:

1. Die Datei unter `assets/images/` ablegen, zum Beispiel `assets/images/Tabu/tabu-karte.jpg`.
2. Den Pfad in `tool/sync_assets.dart` bei `sources` ergänzen.
3. In `game_data.dart` den Eintrag ergänzen, mit dem Pfad unter `assets/game/` und nur dem
   Dateinamen, also `GameType.tabu: 'assets/game/tabu-karte.jpg'`.
4. `dart run tool/sync_assets.dart` aufrufen und die App neu starten. Neu laden reicht
   nicht, weil eine neue Datei dazugekommen ist.

Eine Spielkarte mit Bild zeigt den Spielnamen nicht mehr darauf. Er muss also im Bild
stehen. Fehlt er dort, das Spiel in `postersWithoutName` eintragen, dann schreibt die App ihn unten auf die Karte. Das große Bild sollte links Platz für den Titel lassen, weil der darüberliegt.

## Schriften

Die Schriften liegen in `assets/fonts/` und sind in `pubspec.yaml` eingetragen. Atkinson
Hyperlegible ist die Schrift für Fließtext, Grenze die für Titel und Knöpfe. Die
latin-ext-Dateien sind eigene Familien und springen für Zeichen wie ł oder š ein.

Flutter Web würde sonst Roboto und seine Zeichen-Engine von Google nachladen. Das
widerspräche der Datenschutzerklärung. Deshalb ist Roboto in `pubspec.yaml` auf Atkinson
umgeleitet, und der Release-Build läuft mit `--no-web-resources-cdn`. Eine neue Schrift
also immer als Datei einbinden, nie über ein Paket wie google_fonts.

## Tests

| Datei | Was sie prüft |
| --- | --- |
| `ui/app_flow_test.dart` | Startseite, Wiedereinstieg, gespeicherte Daten, Impressum und Datenschutz, lokaler Modus |
| `ui/views_test.dart` | Jede Ansicht aus `fixtures/states.json` auf 320 × 640, 390 × 844 und 1280 × 800, ohne Überlauf |
| `ui/check_mark_test.dart` | Animation des Häkchens, auch mit abgeschalteten Animationen |
| `ui/invite_qr_test.dart` | Einblenden des QR-Codes, auch mit abgeschalteten Animationen, und dass er trotz Rundungen lesbar bleibt |
| `ui/game_hero_test.dart` | Die Spielereihe bleibt beim Durchblättern an derselben Stelle |
| `ui/smooth_scroll_test.dart` | Weiches Scrollen mit dem Mausrad, Wischen mit dem Finger, auch mit abgeschalteten Animationen |
| `ui/floating_label_test.dart` | Wandernde Beschriftung im Textfeld, auch Vorlesen und große Schrift |
| `ui/stepper_control_test.dart` | Federnde Zahl mit Aufprall am Rand, verschwindende Knöpfe, Zurücksetzen per Tipp auf die Zahl, auch mit abgeschalteten Animationen |
| `data/services/connection_test.dart` | Verbindung, Ping und Wiederaufbau gegen einen kleinen WebSocket-Server auf dem Rechner |
| `domain/rules/local_games_test.dart` | Regeln des lokalen Modus, die Fälle stammen von der früheren TypeScript-Seite |
| `helpers/harness.dart` | Gemeinsames: Nachbau der Verbindung (`FakeLink`), echte Schriften, Handygröße |

Die Tests laden die echten Schriften. Kommt eine neue Schrift dazu, gehört sie auch in
`loadFonts()` in `test/helpers/harness.dart`, sonst messen die Überlauf-Tests mit falschen Breiten.

## Vorschau in Claude Code

In `.claude/launch.json` stehen zwei Einträge für die App. `app-web` startet
`flutter run -d web-server` auf Port 5173. `app-build` zeigt den letzten Release-Build
aus `app/build/web` auf Port 5180, vorher also `flutter build web` aufrufen.

## Wo du weiterbaust

| Was | Wo |
| --- | --- |
| Neue Aktion für ein Online-Spiel | Methode im `AppController`, Nachricht in `ClientMessage` in `domain/models/messages.dart`, Ansicht in `ui/games/widgets/` |
| Neues Feld vom Server | Datei des Spiels in `domain/models/`, danach `tool/record_states.dart` laufen lassen und die Fixtures neu schreiben |
| Neues Spiel | Eintrag in `GameType` in `domain/models/game.dart`, Ansicht in `ui/games/widgets/`, Fall in `GameScreen._body()`, Farbe in `gameTints` in `showcase/showcase_layout.dart` |
| Regeln im lokalen Modus | Datei des Spiels in `domain/rules/` mit Tests in `test/domain/rules/local_games_test.dart`, Ansicht in `ui/local/widgets/` |
| Doppelgänger | Keine eigene Ansichts- oder Regeldatei, es nutzt die von Impostor: `ImpostorDeal.wordFor` und `knowsIsImpostor` in `domain/rules/impostor_rules.dart`, `ImpostorForm.wordPairs` in `game_options.dart` (blendet Häkchen aus), zweites Wortfeld in `lobby/widgets/lobby.dart`. Online kommt das Wort der Impostor als `ImpostorResult.impostorWord` erst mit der Auflösung. |
| Farben | `Palette` in `ui/core/themes/theme.dart`, Hintergrund der Startseite in `showcaseBackground` in `showcase/showcase_layout.dart` |
| Bilder | siehe Abschnitt „Bilder“ |
| 404-Seite für unbekannte Adressen | `web/404.html`, Farben und Knopf aus `web/start.css`. Den Grundpfad setzt `.github/workflows/pages.yml` ein. |
| Texte von Impressum und Datenschutz | `impressum.dart` und `datenschutz.dart`, `web/impressum.html` und `web/datenschutz.html` |
