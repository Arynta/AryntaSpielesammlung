# Arynta Spielesammlung

Kleine Webseite für Spieleabende: Jeder öffnet sie auf dem Handy, tritt mit einem
vierstelligen Code einem Raum bei, und die Spielleitung wählt ein Spiel aus. Der Server
verteilt Rollen, Wörter und Karten. Gesprochen wird ganz normal am Tisch.

Wer keinen Server braucht, spielt im lokalen Modus: ein Handy, das reihum weitergegeben
wird. Der läuft komplett im Browser.

```
├── backend/     Server in Rust (Axum), WebSocket unter /ws
│   └── games/   Rollen, Wörter, Tabu-Karten, Fragen (JSON)
├── app/         Oberfläche in Flutter, siehe app/README.md
├── assets/      Bilder: Werwolf-Karte, Startbild, Bilder für Impostor
├── render.yaml  Deployment des Backends auf Render (Free)
└── devserver.bat  Startet die App unter Windows
```

## Spiele

| Spiel | ab Spielern | Worum es geht |
| --- | --- | --- |
| Werwolf | 4 | Rollen werden geheim verteilt, die Spielleitung schaltet zwischen Nacht und Tag um. Spielt sie nicht selbst mit, sieht sie nachts eine Liste zum Abhaken, wer aufwacht. Tote hakt sie ab. Anzahl der Werwölfe und Sonderrollen sind einstellbar. |
| Impostor | 3 | Alle kennen dasselbe Wort, nur der Impostor nicht. Danach wird abgestimmt. Online mit Punktestand. |
| Doppelgänger | 3 | Wie Impostor, aber der Impostor bekommt ein ähnliches Wort und weiß nicht, dass er Impostor ist. |
| Tabu | 4 | Zwei Teams, Begriffe erklären ohne die verbotenen Wörter, mit Zeitlimit und Buzzer. |
| Nobody is Perfect | 3 | Jeder erfindet eine Antwort auf eine kuriose Frage, dann wird die echte gesucht. |
| Quiz-Duell | 2 (lokal 1) | Fragen mit vier Antworten aus wählbaren Kategorien, richtig getippt gibt einen Punkt. Lokal auch allein. |
| Punktlandung | 2 | Einer sieht ein geheimes Ziel zwischen zwei Gegensätzen („Eiskalt“ bis „Glühend heiß“) und gibt einen Hinweis. Die anderen stellen ihren Zeiger. Je näher am Ziel, desto mehr Punkte. Zu zweit punktet nur, wer rät. |
| Buzzer | 2 | Werkzeug fürs Quiz: Wer zuerst drückt, ist dran. Die Spielleitung wertet „Richtig“ (1 Punkt) oder „Falsch“ (der Nächste ist dran). |

Was für alle Spiele gilt:

- Wer den Raum erstellt, ist Spielleitung. Geht sie oder hat sie 2 Minuten keine Verbindung, übernimmt der Nächste,
  der online ist, auch mitten im Spiel. Hat sie nur geleitet (Buzzer, Werwolf mit Spielleitung, eigenes Wort),
  geht es dabei zurück in die Lobby.
- Die Spielleitung kann in der Lobby Spieler entfernen und ein Spielerlimit setzen (höchstens 20).
- Jeder sieht nur seine eigenen geheimen Infos.
- Seite neu laden oder Handy sperren: man landet wieder im selben Raum. Öffnet man ihn dabei in einem zweiten Tab,
  zeigt der erste „Du spielst woanders weiter“.
- Wer noch in einem Raum sitzt und den Einladungslink zu einem anderen öffnet, wird gefragt, wohin er will.
- Reißt die Verbindung still ab (Funkloch), merkt die App es nach höchstens 35 Sekunden und verbindet neu.
- Beim ersten Start gilt die Sprache des Handys, Deutsch oder Englisch.
- Wer mitten im Spiel beitritt, wartet auf einer eigenen Seite und spielt ab der nächsten Runde mit. Beim
  Buzzer ist man sofort dabei, bei Werwolf erst nach der Rückkehr in die Lobby.
- Wer die Verbindung verliert, wird als "offline" angezeigt. Geht die Spielleitung inzwischen in die Lobby
  zurück, bleibt der Platz bis 2 Minuten nach dem Abbruch frei. Wer das Spiel selbst verlässt, verliert ihn sofort.
- Einladen geht in der Lobby per Link oder QR-Code.
- Solange ein Spiel läuft, bleibt das Display an. In der Lobby darf es ausgehen.
- Ist bei Tabu die Zeit um, tönt das Handy des Erklärers und die anderen vibrieren. Beim Buzzer tönt das
  Handy der Spielleitung, sobald der Erste drückt. iPhones vibrieren im Browser nicht.
- Bei Tabu lässt sich ein versehentlich gestarteter Zug abbrechen, online vom Erklärer oder der
  Spielleitung. Dasselbe Team bleibt dran, die Punkte aus diesem Zug zählen nicht.
- Räume ohne Aktivität werden nach 6 Stunden gelöscht.

### Impostor und Doppelgänger

Doppelgänger läuft wie Impostor, auch online und lokal. Anders ist nur, was die Impostor auf ihrer Karte sehen.

| | Impostor | Doppelgänger |
| --- | --- | --- |
| Karte der Crew | das geheime Wort | das geheime Wort |
| Karte der Impostor | „Impostor“, kein Wort | ein ähnliches Wort, z. B. „Tee“ statt „Kaffee“ |
| Weiß der Impostor, dass er Impostor ist? | ja | nein, er hält sich für Crew und merkt es höchstens an den Hinweisen |
| Woher die Wörter kommen | `words` der gewählten Kategorien | `pairs` der gewählten Kategorien, welches Wort die Crew bekommt, wird pro Runde gelost |
| Häkchen „Impostor sehen sich“ und „Impostor sieht die Kategorie“ | einstellbar | ausgeblendet, die Kategorie sehen alle |
| Auswahl „Impostor-Wort“ (Standard „Sehr nah“) | gibt es nicht | Sehr nah: das Gegenstück. Mittel: irgendein Wort derselben Kategorie. Weit weg: irgendein Wort der angehakten Kategorien. Zufällig: jede Runde eine dieser drei Stufen. Bei Mittel und Weit weg kann auch das Gegenstück kommen. |
| Eigenes Wort der Spielleitung | ein Wort | zwei Wörter: eins für alle, eins für die Impostor (z. B. „Friedrich Merz“ und „KI“) |
| Auflösung | Impostor und das Wort | Impostor und beide Wörter |

Online zählt ein Punktestand über alle Runden im Raum, für beide Spiele zusammen: 1 Punkt für jede Stimme auf
einen Impostor, 2 Punkte für jeden Impostor, wenn keiner erwischt wird. Für die eigene Stimme bekommen
Impostor nichts.

Anzahl der Impostor, Startspieler und Kategorien teilen sich beide Spiele in der Lobby. Wer
umschaltet, behält seine Einstellungen. Der Startspieler wird bei beiden aus allen Mitspielern
gelost, auch ein Impostor kann anfangen.

## Lokal starten

Backend (braucht [Rust](https://rustup.rs), unter Windows mit den Visual Studio Build Tools;
die passende Version holt rustup selbst, sie steht in `backend/rust-toolchain.toml`):

```bash
cd backend
cargo run
```

App (braucht Flutter). Spieldaten und Bilder bleiben, wo sie sind. Ein Skript kopiert sie vor
dem Starten, Testen und Bauen nach `app/assets/game/` (steht in `.gitignore`). Nach einer
Änderung an den JSON-Dateien oder Bildern also erneut aufrufen:

```bash
cd app
flutter pub get
dart run tool/sync_assets.dart
flutter run -d chrome --web-port 5173
```

Unter Windows erledigt `.\devserver.bat` im Projektordner Kopieren und Starten.

Das Backend muss laufen. Mit `--web-port 5173` passt die Adresse zur Voreinstellung von
`ALLOWED_ORIGINS`. Eine andere Backend-Adresse setzt du mit
`--dart-define=BACKEND_URL=wss://…/ws`.

Auch vom Handy im selben WLAN testen: die App mit `-d web-server --web-hostname 0.0.0.0` und
`--dart-define=BACKEND_URL=ws://192.168.0.23:8080/ws` (IP deines Rechners) starten und beim
Backend `ALLOWED_ORIGINS=http://192.168.0.23:5173` setzen.

Zum Testen mit mehreren Spielern reichen mehrere private Browserfenster.

## Einstellungen des Servers

Alle Einstellungen kommen aus Umgebungsvariablen, die Vorgaben stehen in
`backend/src/config.rs`.

| Variable | Vorgabe | Wofür |
| --- | --- | --- |
| `PORT` | 8080 | Port, Render gibt ihn vor |
| `ALLOWED_ORIGINS` | `localhost:5173`, `127.0.0.1:5173` | Seiten, die sich verbinden dürfen, kommagetrennt, `*` als Platzhalter |
| `LOCKED_GAMES` | `GEO_BINGO` | Gesperrte Spiele, leer schaltet alle frei |
| `STREET_VIEW_DAILY_LIMIT` | 0 | Google-Street-View-Viewer pro Tag |
| `CLIENT_IP_HEADER` | leer | Kopfzeile, in die der Proxy die echte Adresse schreibt, auf Render `CF-Connecting-IP`. Sie darf nicht fälschbar sein, daran hängen die Limits pro Adresse |
| `MAX_MESSAGES_PER_SECOND` | 20 | Bremse gegen Skripte |
| `DAILY_SEND_LIMIT_MB` | 150 | So viele MB schickt der Server am Tag höchstens, damit Render kostenlos bleibt. Danach geht online bis Mitternacht (UTC) nichts mehr, lokal schon. 0 schaltet das Online-Spiel ab |
| `RUST_LOG` | `info` | Wie viel der Server protokolliert |

## App bauen und testen

Geo-Bingo braucht für die Straßenbilder einen kostenlosen Client-Schlüssel von
[mapillary.com/developer](https://www.mapillary.com/developer):
`--dart-define=MAPILLARY_TOKEN=MLY|…`. Ohne Schlüssel läuft alles andere, Geo-Bingo
zeigt dann nur einen Hinweis. Der Viewer (MapillaryJS 4.1.2, MIT-Lizenz) liegt in
`app/web/mapillary/` und wird erst geladen, wenn jemand Geo-Bingo spielt.

Optional kommen die Bilder von Google Street View, solange Googles Freikontingent reicht.
Dafür braucht die App `--dart-define=GOOGLE_MAPS_KEY=…` und das Backend
`STREET_VIEW_DAILY_LIMIT=150`. Ohne Limit (Vorgabe 0) bleibt alles bei Mapillary.
Einrichtung und Grenzen stehen in [docs/entscheidungen.md](docs/entscheidungen.md), Abschnitt 5.

Release für den Browser:

```bash
flutter build web --release --no-web-resources-cdn --dart-define=BACKEND_URL=wss://…/ws
```

`--no-web-resources-cdn` legt Flutters Zeichen-Engine mit in den Build, damit die Seite
nichts von Google nachlädt. Liegt sie in einem Unterordner (GitHub Pages), kommt noch
`--base-href /Ordnername/` dazu.

### Android-App

Die App ist dieselbe Flutter-Oberfläche und spricht mit demselben Server wie die Webseite.
Wer die App hat, kann also mit Leuten im Browser in einem Raum spielen. Der Server lässt
Verbindungen ohne `Origin`-Kopfzeile zu (`backend/src/server/socket.rs`), deshalb muss für
die App nichts in `ALLOWED_ORIGINS` stehen.

Gebraucht werden Android Studio (bringt SDK und Java mit) und einmal
`flutter doctor --android-licenses`. Dann in `app/`:

```bash
dart run tool/sync_assets.dart
flutter build apk --release --dart-define=BACKEND_URL=wss://arynta-spielesammlung.onrender.com/ws \
  --dart-define=WEB_URL=https://arynta.github.io/AryntaSpielesammlung/
```

Die APK liegt danach unter `app/build/app/outputs/flutter-apk/app-release.apk` und lässt
sich direkt aufs Handy kopieren und installieren. Mit `--split-per-abi` entstehen kleinere
APKs, eine pro Prozessortyp (für heutige Handys `arm64-v8a`). Zum Ausprobieren am Rechner
geht auch `flutter run -d <Emulator>` mit derselben `BACKEND_URL`.

Was in der App anders ist:

- Geo-Bingo ist gesperrt, weil die Straßenbilder nur im Browser laufen
  (`streetViewSupported` in `app/lib/data/services/street_view/`). Wählt die Spielleitung
  im Browser Geo-Bingo, sehen App-Spieler einen Hinweis.
- Einladungslinks (`https://arynta.github.io/AryntaSpielesammlung/?raum=…`) öffnen die App,
  wenn sie installiert ist, und tragen den Code ein. Sonst öffnet sich die Webseite.
  „Link teilen“ in der App kopiert denselben Link, der QR-Code enthält ihn auch. Dafür beim Bauen
  `--dart-define=WEB_URL=https://arynta.github.io/AryntaSpielesammlung/` mitgeben. Ohne die Angabe fehlt
  der QR-Code.
- Die APK ist mit dem Debug-Schlüssel dieses Rechners signiert
  (`%USERPROFILE%\.android\debug.keystore`). Diese Datei sichern: Mit einem anderen
  Schlüssel lassen sich neue Versionen nicht über die installierte App legen, und die
  Einladungslinks öffnen dann wieder die Webseite.

Damit Android Einladungslinks ohne Rückfrage an die App gibt, muss die Domain die App
bestätigen, mit `https://arynta.github.io/.well-known/assetlinks.json`. Die Datei liegt
fertig in [docs/arynta.github.io/](docs/arynta.github.io/README.md) und gehört in ein
eigenes Repo `arynta.github.io`, weil sie im Hauptordner der Domain stehen muss. Fehlt sie
oder passt der Schlüssel nicht, öffnen Links weiter die Webseite. Die App lässt sich
trotzdem dafür freischalten: in den Android-Einstellungen der App unter „Standardmäßig
öffnen“ die Links erlauben.

Eigener Schlüssel statt Debug-Schlüssel (für den Play Store nötig): mit `keytool
-genkeypair` anlegen und `app/android/key.properties` mit `storeFile`, `storePassword`,
`keyAlias` und `keyPassword` füllen. `build.gradle.kts` nimmt ihn dann automatisch. Die
Datei steht in der `.gitignore`. Den neuen Fingerabdruck (`keytool -list -v -keystore
<Datei>`) in `assetlinks.json` ergänzen. Wer die App schon hat, muss sie einmal neu
installieren.

`app/test/ui/views_test.dart` arbeitet mit Server-Antworten aus
`app/test/fixtures/states.json`. Ändert sich das Protokoll, erzeugst du sie bei laufendem
Backend neu. Das Skript spielt dabei alle Spiele einmal durch. Es schickt viel schneller als
ein Mensch, und Geo-Bingo muss wählbar sein, deshalb das Backend dafür so starten
(PowerShell, das Komma heißt „nichts gesperrt“):

```powershell
cd backend; $env:MAX_MESSAGES_PER_SECOND="1000"; $env:LOCKED_GAMES=","; cargo run
```

Dann in `app/`:

```bash
dart run tool/record_states.dart ws://localhost:8080/ws
```

Die Antworten sind zufällig. Landet beim Tippen in Nobody is Perfect die eigene Antwort der
Spielleitung an letzter Stelle, schlägt ein Test fehl; dann einfach neu aufnehmen.

Noch offen: Nicht-lateinische Schriften (z. B. Kyrillisch) erscheinen als Kästchen, weil die
Seite keine Ersatzschriften von Google nachlädt. Nur die für Emojis liegt bei, in
`app/web/ersatzschriften/`. Screenreader müssen
bei Flutter Web die Bedienhilfen erst über den unsichtbaren Knopf der Seite einschalten.

## Kostenlos online stellen

1. Projekt auf GitHub pushen.
2. **Backend auf Render:** render.com → New → Blueprint → Repo wählen. Render baut das
   Dockerfile in `backend/`. Danach hast du eine Adresse wie
   `https://arynta-spielesammlung.onrender.com`. Neue Versionen deployt Render erst,
   wenn die Tests auf GitHub grün sind.
3. **App auf GitHub Pages:** Unter Settings → Pages als Quelle "GitHub Actions"
   wählen. Unter Settings → Secrets and variables → Actions → Variables die Variable
   `VITE_BACKEND_URL` anlegen (der Name stammt von der früheren Seite), z. B.
   `wss://arynta-spielesammlung.onrender.com/ws`.
   Für Geo-Bingo dort auch `MAPILLARY_TOKEN` mit dem Mapillary-Client-Schlüssel anlegen,
   für Google Street View zusätzlich `GOOGLE_MAPS_KEY` (siehe Schritt 6).
   Der Workflow `.github/workflows/pages.yml` baut und veröffentlicht die App bei
   jedem Push auf `main`, der die App, die Spieldaten oder die Bilder ändert.
4. Bei Render unter Environment `ALLOWED_ORIGINS` auf die Adresse der App
   setzen (die steht nach dem ersten Lauf unter Settings → Pages) und neu deployen.
   Mehrere Adressen gehen kommagetrennt.
5. Geo-Bingo ist in der Lobby vorerst mit „Bald verfügbar“ gesperrt. Zum Freischalten bei
   Render unter Environment `LOCKED_GAMES` mit leerem Wert anlegen und neu deployen.
6. **Google Street View für Geo-Bingo (optional, bleibt kostenlos):**
   1. In der [Google Cloud Console](https://console.cloud.google.com/) ein Projekt anlegen und
      ein Rechnungskonto verknüpfen (Google verlangt eine Karte, berechnet wird aber nichts,
      solange die Grenzen unten stehen).
   2. Unter APIs & Services nur **Maps JavaScript API** und **Street View Static API**
      aktivieren.
   3. Ein eigenes Tageskontingent für Dynamic Street View bietet Google nicht an (Stand
      November 2026, Google Maps Platform → Quotas zeigt keins). Im 90-tägigen Testzeitraum
      bucht Google ohnehin nichts ab. Vor dem Upgrade auf ein normales Konto eine automatische
      Abschaltung der Abrechnung über das Budget einrichten (siehe docs/entscheidungen.md, 5.2).
   4. Unter Credentials einen API-Schlüssel anlegen, auf **Websites** mit der Adresse von
      GitHub Pages beschränken (`https://arynta.github.io/AryntaSpielesammlung/*`) und nur die
      beiden APIs oben erlauben. Für lokale Tests zusätzlich `http://localhost:5173/*`.
   5. Unter Billing → Budgets & alerts ein Budget von 1 € mit Alarm anlegen.
   6. Den Schlüssel in GitHub als Variable `GOOGLE_MAPS_KEY` anlegen und bei Render
      `STREET_VIEW_DAILY_LIMIT=150` setzen.

Der kostenlose Render-Server schläft nach 15 Minuten ohne Besucher ein. Wer als Erstes
die Seite öffnet, sieht dann "Der Server wird geweckt" und wartet bis zu einer Minute.
Beim Einschlafen gehen offene Räume verloren, während eines Spiels passiert das aber
nicht, weil die Handys die Verbindung aktiv halten.

## Wo du weiterbaust

Warum Dinge so gebaut sind (Sprachen, Sicherheitsgrenzen, Layout) und was bewusst offen ist, steht in
[docs/entscheidungen.md](docs/entscheidungen.md).

| Was | Wo |
| --- | --- |
| Rollen, Impostor-Wörter, Tabu-Karten, Fragen, Quiz-Fragen | JSON-Dateien in `backend/games/`. Die App liest dieselben Dateien, es gibt also nur eine Liste. |
| Bild unter einem Impostor-Wort | `"icons"` (Wort → Bildname) an der Kategorie in beiden `impostor-words*.json`, Bild als PNG nach `assets/images/Minecraft/`, dann `dart run tool/sync_assets.dart`. |
| Kategorie erst bewusst anhaken | `"preselected": false` an der Kategorie in beiden `impostor-words*.json` bzw. `tabu-cards*.json`, wie bei `minecraft` und `valorant`. Sie ist dann wählbar, aber anfangs nicht angehakt. |
| Tabu-Karte oder Tabu-Kategorie | In beiden `tabu-cards*.json` unter `categories`, jede Kategorie mit `id`, `name` und `cards`. Gleiche `id` und gleich viele Karten in beiden Sprachen. |
| Wortpaare für Doppelgänger | `pairs` je Kategorie in `backend/games/impostor-words.json` und `impostor-words-en.json`, z. B. `["Kaffee", "Tee"]`. Ein neues Paar in **beiden** Dateien in derselben Kategorie anlegen, die beiden Wörter müssen verschieden sein. Die Tests in `backend/tests/doppelgaenger.rs` prüfen das. Danach `dart run tool/sync_assets.dart`. |
| Englische Fassung | Spieldaten: dieselben Dateien mit `-en` (`tabu-cards-en.json` usw.). Texte der App: `app/lib/l10n/app_de.arb` und `app_en.arb`. Meldungen des Servers: `backend/i18n/messages*.properties`. Impressum und Datenschutz: `app/lib/ui/legal/content/`, maßgeblich ist die deutsche Fassung. Die Flagge oben rechts schaltet um. |
| Wann eine Werwolf-Rolle nachts aufwacht | `night` an der Rolle in beiden `werwolf-roles*.json`: `order` (Reihenfolge), `when` (`first`, `every`, `even`) und `task` (Hinweis für die Spielleitung). Ohne `night` steht sie nicht in der Liste. |
| Regeln der Werwolf-Verteilung | `backend/src/game/werwolf.rs` |
| Ablauf eines Spiels | die Datei des Spiels in `backend/src/game/`, z. B. `tabu.rs`, und die passenden Methoden in `room/play.rs` |
| Nachrichten zwischen Handy und Server | `backend/src/server/message.rs`, `hub.rs` und `app/lib/domain/models/messages.dart` (beide Seiten gleich halten) |
| Lokaler Modus | `app/lib/domain/rules/` (Regeln) und `app/lib/ui/local/` (Ansicht) |
| Aussehen | `app/lib/ui/core/themes/theme.dart` |
| Ton, Vibration, Display anlassen | Wann: `app/lib/domain/rules/signals.dart` (online) und `LocalController.tick` (lokal). Wie: `app/lib/data/services/device/`, für Android dazu `MainActivity.kt`. |
| Link-Vorschau (WhatsApp) und Symbole | `app/web/index.html`, `vorschau.jpg` (1200 × 630), `icon-180.png` (iPhone), `icon-512.png` und `icon.svg`. Die volle Adresse des Bildes setzt `.github/workflows/pages.yml` ein. |

Ein neues Spiel einbauen:

1. In `GameType` (`backend/src/game/mod.rs`) eine Variante mit ID und Mindestzahl an Spielern
   anlegen, in `ALL` aufnehmen, Name und Beschreibung in beide `messages*.properties`.
2. Eine Datei für das Spiel schreiben, eine Variante in `Game` ergänzen und den neuen Fall in
   `new_game` (`room/play.rs`) einbauen. Der Compiler zeigt alle weiteren Stellen.
3. Für jede Aktion eine Methode in `room/play.rs` schreiben und testen (`backend/tests/tabu.rs`
   oder `buzzer.rs` zeigen, wie), dann eine Variante in `Command` (`server/message.rs`) und den
   Fall in `Hub::handle` ergänzen. Dieselbe Nachricht kommt in `messages.dart`.
4. Die Ansicht pro Spieler in `room/view.rs` und `room/projection.rs` ergänzen.
5. In der App die Schritte aus [app/README.md](app/README.md), „Wo du weiterbaust“.

`Room::view_for` baut die Ansicht für jeden Spieler einzeln. Alles Geheime gehört nur
in die Teile, die für genau diesen Spieler gebaut werden (das Feld `you` und das
`view_for` des jeweiligen Spiels), damit es nie bei anderen Spielern landet.

## Tests

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

```bash
cd app
dart run tool/sync_assets.dart
flutter analyze
flutter test
node --test test/web/bootstrap.test.mjs   # Startcode der Webseite, braucht Node.js
```

Alles läuft auch auf GitHub bei jedem Push (`.github/workflows/tests.yml`), dazu der Bau des
Docker-Images und `cargo deny` für die Abhängigkeiten.
