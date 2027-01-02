# Entscheidungen

Warum Dinge so gebaut sind, wie sie sind. Gedacht für alle, die hier weiterbauen, auch für eine KI,
die das Projekt zum ersten Mal sieht. Was gebaut ist, steht im [README](../README.md); hier steht das
Warum und was bewusst offen geblieben ist.

Jeder Abschnitt hat dieselbe Form: **Entscheidung**, **Grund**, **Wo im Code**, **Achtung**.

---

## 1. Zweisprachigkeit (Deutsch und Englisch)

Oben rechts in der Kopfleiste schaltet eine Flagge zwischen Deutsch und Englisch um. Ohne eigene
Wahl gilt die Sprache des Geräts, sonst Englisch (siehe 14.7).
Die Wahl bleibt im Browser gespeichert. „Komplett auf Englisch“ heißt: App-Texte, Meldungen des
Servers, Spielinhalte und die Rechtsseiten.

### 1.1 Texte der App: Flutters gen-l10n mit ARB-Dateien

- **Entscheidung:** Alle Texte stehen in `app/lib/l10n/app_de.arb` (Vorlage) und `app_en.arb`.
  Flutter erzeugt daraus `app_localizations*.dart`.
- **Grund:** Flutter-Standard, kann Platzhalter und Mehrzahl (`{count, plural, =1{…} other{…}}`)
  und übersetzt die eingebauten Material-Texte gleich mit. Eine eigene Lösung hätte das nachbauen müssen.
- **Wo im Code:** `app/l10n.yaml`, `app/pubspec.yaml` (`generate: true`, `flutter_localizations`, `intl`).
- **Achtung:**
  - Die erzeugten Dateien stehen in `app/.gitignore` und in `analysis_options.yaml` unter `exclude`.
    Sie entstehen bei `flutter pub get`, `run`, `test` und `build` neu.
  - Die Material-Delegates kommen aus `material_ui` (`GlobalMaterialLocalizations.delegates`),
    **nicht** aus `flutter_localizations`. Die Typen der beiden Pakete passen nicht zusammen
    (siehe `app/lib/ui/core/app.dart`).
  - Die Reihenfolge der Platzhalter in der `@key`-Beschreibung bestimmt die Reihenfolge der
    Parameter in Dart. Neue Texte mit mehreren Platzhaltern danach prüfen.

### 1.2 Zugriff auf Texte: globales `texts` statt nur `context`

- **Entscheidung:** `texts` in `app/lib/l10n/l10n.dart` liefert die Texte der aktuellen Sprache, auch
  ohne `BuildContext`. Die aktuelle Sprache steht in `appLanguage`; nur der `AppController` setzt sie.
- **Grund:** Viele Ansichten sind Funktionen ohne `context` (`werwolfView(controller, room, …)`), und
  Controller und Spielregeln (`domain/rules/`) brauchen Texte für Rückfragen, Toasts und Fehler.
- **Wo im Code:** `l10n.dart`, `AppController.toggleLanguage()`.
- **Achtung:** Damit beim Umschalten auch `const`-Widgets neu bauen, baut `GameScreen` den Inhalt
  über `KeyedSubtree(key: ValueKey(language))` komplett neu. Scrollposition geht dabei verloren, das
  ist gewollt. `MaterialApp` hängt an einem eigenen `ValueNotifier` (`controller.language`), damit
  nicht jede Zustandsänderung die ganze App neu baut.

### 1.3 Sprache pro Handy, nicht pro Raum

- **Entscheidung:** Jeder Spieler hat seine eigene Sprache. Das Handy schickt sie bei `create`,
  `join` und `rejoin` mit und bei jedem Umschalten mit `setLanguage`. Fehlt sie, gilt Deutsch.
- **Grund:** In einer Runde können deutsch- und englischsprachige Leute sitzen. Ältere Handys ohne
  das Feld funktionieren weiter.
- **Wo im Code:** `backend/src/i18n.rs`, `Player::language()`, `Connection.language` in
  `backend/src/server/hub.rs` (für Fehler, die vor dem Beitritt passieren),
  `app/lib/domain/models/messages.dart`.

### 1.4 Spielinhalte in der Sprache der Spielleitung

- **Entscheidung:** Wörter, Tabu-Karten, Nobody-is-Perfect-Fragen, Gegensätze von Wavelength sowie Geo-Bingo-Motive
  und -Orte kommen beim Spielstart in der Sprache des Hosts. Oberfläche, Hinweise, Werwolf-Rollen und
  Quiz-Fragen (siehe 8.4) folgen dagegen dem eigenen Handy.
- **Grund:** Beim Impostor müssen alle dasselbe Wort haben, und bei Tabu wird am Tisch in einer Sprache
  geraten. Rollen sind nur eine ID, die kann jedes Handy in seiner Sprache anzeigen.
- **Wo im Code:** `Room::content_language()`, `backend/src/game/data.rs`, Dateien
  `backend/games/*.json` (Deutsch) und `*-en.json` (Englisch).
- **Achtung:** Die englischen Dateien sind **Übersetzungen** der deutschen, keine neuen Inhalte. Bei
  Nobody is Perfect blieben typisch deutsche Wörter („Kalauer“, „Muckefuck“) stehen und werden als
  deutsche Wörter abgefragt, damit die Antworten weiterhin stimmen. Neue Karten in **beiden** Dateien
  anlegen; die Tests prüfen Vollständigkeit pro Sprache.

### 1.5 Impostor-Kategorien über feste IDs

- **Entscheidung:** Jede Kategorie hat eine `id` (`animals`, `food`, …). Über die Leitung gehen IDs,
  `ImpostorSettings.categoryNames` liefert die Namen in der Sprache des Empfängers.
- **Grund:** Namen sind je Sprache verschieden; die Auswahl des Hosts muss den Sprachwechsel überleben.
- **Achtung:** Lokal gespeicherte Einstellungen von vorher (Namen statt IDs) fallen einmalig auf „alle
  Kategorien“ zurück.

### 1.6 Meldungen des Servers: Schlüssel statt fertiger Text

- **Entscheidung:** `GameError` trägt einen Schlüssel und Argumente (`Text`). Der Text entsteht erst
  beim Empfänger in dessen Sprache. Vorlagen stehen in `backend/i18n/messages.properties` (Deutsch)
  und `messages_en.properties`, Platzhalter sind `%s` und `%d`.
- **Grund:** Der Server kennt die Sprache jedes Handys, die Spiele müssen sie nicht kennen. Die Dateien
  sind fest in das Programm eingebaut.
- **Achtung:**
  - Der eigene Leser versteht nur `schlüssel=wert` und Kommentare mit `#`, keine Fortsetzungszeilen
    und keine `\u`-Folgen.
  - `GameError` als Text (`to_string()`) ist deutsch.
  - Der Test `beide_sprachdateien_haben_dieselben_schluessel` schlägt fehl, wenn ein Schlüssel nur in
    einer Datei steht.
  - Fehler gehen mit `key` an das Handy (`{"type":"error","message":…,"key":…}`), damit die App
    gezielt reagieren kann (siehe 3.).

### 1.7 Impressum und Datenschutz als eigene Dateien je Sprache

- **Entscheidung:** `app/lib/ui/legal/content/impressum_de.dart`, `impressum_en.dart`,
  `datenschutz_de.dart`, `datenschutz_en.dart`. Die englischen Seiten tragen oben den Hinweis, dass die
  deutsche Fassung maßgeblich ist.
- **Grund:** Rechtstexte sind Dokumente; zerlegt in ARB-Schnipsel kann man sie nicht mehr am Stück prüfen.
- **Achtung:** Änderungen immer in **beiden** Dateien. Der Datenschutz nennt die gespeicherte Sprache
  (localStorage `arynta.language`) und dass der Server sie kennt. „Meine Daten löschen“ löscht sie mit.

### 1.8 Flagge selbst gezeichnet

- **Entscheidung:** `FlagPainter` zeichnet die Deutschland-Flagge und den Union Jack (für „englische
  Flagge“). Die Flagge zeigt die **aktuelle** Sprache.
- **Grund:** Die Seite lädt keine Bilder oder Schriften von Dritten, und Flaggen-Emoji fehlen in der
  Schrift (sie erscheinen als Kästchen).
- **Wo im Code:** `app/lib/ui/core/widgets/language/`. In der breiten Ansicht steht sie in der
  `ShowcaseBar`, in Spielansichten oben rechts über dem Inhalt.
- **Achtung:** Unter 360 px Breite blendet die Kopfleiste das WLAN-Symbol aus, sonst passt die Flagge
  nicht. Offline zeigt es dann die Statuszeile.

### 1.9 Bewusst nicht übersetzt

- Spielnamen, die Eigennamen sind („Impostor“, „Nobody is Perfect“, „Buzzer“).
- `debugPrint`- und Log-Meldungen bleiben deutsch.

---

## 2. Kopf der Spielauswahl hat immer dieselbe Höhe

- **Entscheidung:** In `GameHero` steht der Titel immer in **einer** Zeile und wird bei Bedarf kleiner
  (`FittedBox`), behält aber die Zeilenhöhe der großen Schrift. Beschreibung und Spielerzahl halten immer so viel
  Platz frei, wie der längste Text der Auswahl braucht (`_ReservedSpace`), die Beschreibung mindestens zwei Zeilen.
- **Grund:** Vorher sprang die Spielereihe beim Durchblättern nach unten, und „WEREWOLF“ brach wegen
  des großen Buchstabenabstands mitten im Wort um.
- **Achtung:** Die App kennt die längste Beschreibung nur, wenn der Server sie in der Lobby für alle Spiele schickt
  (`Room::game_options`).
- **Wo im Code:** `app/lib/ui/core/widgets/showcase/game_hero.dart`, Test in `app/test/ui/game_hero_test.dart`.

### 2.1 Bilder für Buzzer und Geo-Bingo

- **Entscheidung:** Auf beiden Spielkarten steht kein Name im Bild, deshalb schreibt ihn die App darauf
  (`postersWithoutName`). Gesperrte Spiele zeigen ihr Bild abgedunkelt hinter dem Schloss.
- **Grund:** So passt das Bild zu beiden Sprachen und braucht keine zweite Fassung mit Text.
- **Achtung:** Die App nutzt bei Geo-Bingo Kopien der Originale. `Geo-Bingo_horizontal_dark.jpg` ist verkleinert und
  abgedunkelt, sonst sind Uhr und Knöpfe oben rechts nicht lesbar. `Geo-Bingo_vertical_small.jpg` ist verkleinert und
  auf 2 zu 3 zugeschnitten.
- **Wo im Code:** `app/lib/ui/core/widgets/showcase/game_row.dart`, `app/lib/data/repositories/game_data.dart`.

---

## 3. Unbekannter Raumcode: Feld leuchtet rot und schüttelt sich

- **Entscheidung:** Kommt ein Fehler mit `key == "error.rooms.unknown"`, wird das Raumcode-Feld rot
  (`AppField.invalid`) und wackelt einmal (`Shake`). Neue Eingabe nimmt das Rot weg.
- **Grund:** Der Toast allein war leicht zu übersehen.
- **Wo im Code:** `AppController.codeInvalid` und `codeRejections`,
  `app/lib/ui/core/widgets/basics/shake.dart`, `app/lib/ui/home/widgets/home.dart`.
- **Achtung:** Andere Fehler (Raum voll, Name vergeben) und ein fehlgeschlagener Wiedereinstieg nach
  dem Neuladen lösen das nicht aus. Sind Animationen im System abgeschaltet, bleibt nur der rote Rand.

---

## 4. Schutz gegen Skripte (Sicherheitsprüfung November 2026)

Geprüft wurden der damalige Java-Server, Flutter-App, die frühere TypeScript-Seite, Docker, Workflows
und Render. Kritische Lücken gab es nicht: Eingaben werden bereinigt und begrenzt, die App hat eine
Content-Security-Policy, Logs enthalten keine Namen, Docker läuft ohne Root. Ergänzt wurden
Grenzen gegen Missbrauch durch Skripte.

| Grenze | Wert | Einstellung | Was passiert |
|---|---|---|---|
| Nachrichten pro Verbindung | 20 pro Sekunde | `max_messages_per_second` (Umgebung `MAX_MESSAGES_PER_SECOND`) | Verbindung wird geschlossen (Code 1008), die App verbindet neu |
| Unbekannte Raumcodes pro Verbindung | 10 | `max_unknown_codes` | Verbindung wird geschlossen; ein Treffer setzt den Zähler nicht zurück |
| Unbekannte Raumcodes pro Adresse | 30 auf einmal, danach einer alle 10 s | `unknown_codes_per_address` | Fehler `error.rooms.tooManyAttempts`, auch bei einem richtigen Code |
| Offene Räume pro Adresse | 10 | `max_rooms_per_address` | Fehler `error.rooms.tooManyFromAddress` |
| Neue Räume pro Adresse | 20 auf einmal, danach einer pro Minute | `new_rooms_per_address` | derselbe Fehler |
| Offene Verbindungen | 2000, pro Adresse 100 | `max_connections`, `max_connections_per_address` | Verbindung wird geschlossen (Code 1013), die App versucht es weiter |
| Gesendete Daten pro Adresse | 30 MB auf einmal, danach 5 KB pro Sekunde | `sent_bytes_per_address` | Verbindung wird geschlossen (Code 1013), die App verbindet neu und behält den Raum |
| Gesendete Daten insgesamt | 150 MB am Tag | `daily_send_limit_mb` (Umgebung `DAILY_SEND_LIMIT_MB`) | Fehler `error.dailyLimit` bis Mitternacht (UTC), nur Ping und Raum verlassen gehen noch |
| Größe einer Nachricht | 8 KB | `max_message_bytes` | Server beendet die Verbindung |
| Stille Verbindung | 2 Minuten | `idle_timeout` | Server beendet die Verbindung (die App pingt alle 25 s) |

- **Wo im Code:** `backend/src/server/guard.rs`, `hub.rs` (`close_for_abuse`), `socket.rs`
  (`client_address`, Größe und Leerlauf), `RoomRegistry::create_room`, alle Werte in
  `backend/src/config.rs`.

### 4.1 Warum 20 Nachrichten pro Sekunde

Ein Mensch schafft das nicht, auch nicht beim schnellen Drücken von „Richtig“ oder beim Buzzer.
`app/tool/record_states.dart` schickt dagegen viel schneller. Dafür das Backend mit
`MAX_MESSAGES_PER_SECOND=1000` starten (steht im Kopf des Skripts und im README).

### 4.2 Raumcodes raten

4 Zeichen aus 31 ergeben rund 920.000 Codes. Ohne Grenze findet ein Skript offene Lobbys schnell.
Die Grenze pro Verbindung stoppt einfache Skripte, die pro Adresse auch solche, die immer neue Verbindungen
öffnen: Danach bleiben rund 8.600 Versuche am Tag, knapp 1 % aller Codes. Ist das Kontingent leer, kommt
trotzdem jeder zurück in seinen Raum, der sein Geheimnis kennt. Längere Codes wären sicherer, sind am Tisch aber schlechter vorzulesen.

### 4.3 Räume pro Adresse

- Es zählen nur Räume, in denen **noch jemand verbunden** ist. Grund: Verlassene Räume bleiben bis zu
  6 Stunden stehen, und hinter Mobilfunk-Anbietern teilen sich viele Menschen eine Adresse.
- **Voller Server:** Sind alle 200 Räume belegt, weicht ein Raum ohne Verbindung, und zwar einer der
  Adresse mit den meisten solchen Räumen (`RoomRegistry::remove_abandoned_room`). Vorher konnte ein Skript
  200 Räume anlegen, sofort verlassen und den Server so 6 Stunden sperren.
- **Adresse hinter Render:** Render steht als Proxy davor, davor Cloudflare. `render.yaml` setzt
  `CLIENT_IP_HEADER=CF-Connecting-IP`. Früher war es der erste Eintrag in `X-Forwarded-For`, den kann aber
  jeder selbst mitschicken und so alle Limits pro Adresse umgehen
  ([Test mit Render](https://github.com/johnbeynon/header-test)).
- **Fehlt die Kopfzeile**, gelten die Limits pro Adresse nicht, und im Log steht „Keine gültige Adresse in
  der Kopfzeile“. Die Adresse des Proxys zu nehmen hieße, dass alle Spieler einander aussperren.
- **IPv6** zählt pro /64-Netz, denn so viel bekommt ein einzelner Anschluss.
- **Lücke:** Renders eigene Dokumentation nennt die Kopfzeile nicht. Nach dem Deploy im Log nachsehen, ob
  die Meldung oben erscheint.

### 4.4 Alte Verbindungen und aufgeblähte Runden (Prüfung Dezember 2026)

- **Ein Spieler, eine Verbindung:** Meldet sich ein Handy neu an, verliert die alte Verbindung ihren Platz.
  Sonst könnte sie weiter für den Spieler handeln. Mit zwei offenen Tabs zählt also nur der neuere.
- **Aufgeräumte Räume:** Wer noch verbunden ist, bekommt `left` und landet auf der Startseite. Sonst säße er
  später in einem fremden Raum, der zufällig denselben Code bekommt.
- **Tabu** zeigt höchstens 200 Karten pro Zug, und ein Raum merkt sich höchstens 5000 benutzte Wörter oder
  Fragen je Liste. Vorher konnte ein Skript damit Nachrichten und Speicher beliebig aufblähen.

### 4.5 Clickjacking

- **Was:** In einer fremden Seite eingebettet (iframe) startet die App nicht, dort steht nur ein Link zu ihr.
  Sonst könnte die fremde Seite sie unsichtbar über eigene Knöpfe legen und Klicks umlenken.
- **Warum im Skript:** Üblich wäre die Kopfzeile `frame-ancestors`. GitHub Pages erlaubt keine eigenen
  Kopfzeilen, und im Meta-Tag wirkt sie nicht.
- **Wo im Code:** `app/web/flutter_bootstrap.js`, Test in `app/test/web/bootstrap.test.mjs`.

### 4.6 Der Server muss kostenlos bleiben

- **Regeln von Render** ([Datenmenge](https://render.com/docs/outbound-bandwidth), [Gratis-Tarif](https://render.com/docs/free),
  Stand Dezember 2026): 5 GB ausgehende Daten im Monat sind gratis, WebSocket zählt mit. Danach pausiert der
  Dienst bis Monatsende. **Nur mit hinterlegter Zahlungsart** kostet jedes weitere GB 0,15 $, eine Obergrenze
  dafür bietet Render nicht an.
- **Sicher kostenlos ist es deshalb nur ohne Zahlungsart bei Render.** Das Limit im Server ist die zweite
  Sicherung und sorgt dafür, dass der Dienst nicht mitten im Monat ausfällt.
- **Tageslimit:** 150 MB am Tag sind höchstens 4,65 GB im Monat. Der Rest ist Luft für Webaufrufe wie
  `/health`, die nicht mitzählen.
- **Limit pro Adresse:** Sonst verbraucht ein einziges Skript das Tageslimit für alle. Angerechnet wird dem,
  dessen Aktion das Senden ausgelöst hat, also auch die Daten an die Mitspieler.
- **Kleinere Nachrichten:** Rollen und Kategorien gehen nur in der Lobby und nur beim gewählten
  Spiel mit (`Room::shows_settings_of`). Im Schnitt sind es 2,8 statt 8,4 KB. Alte Apps kommen damit zurecht,
  weil die Felder bleiben und nur leer sind. Die Beschreibungen gehen in der Lobby für alle Spiele mit, das sind
  rund 0,8 KB mehr pro Nachricht. Ohne sie springt das Layout beim Spielwechsel (Abschnitt 2).
- **Lücke:** Der Zähler liegt im Speicher und beginnt nach jedem Neustart bei null, auch nach dem Einschlafen
  (15 Minuten ohne Besuch). Ein Angreifer mit vielen Adressen und Geduld kommt so über das Monatslimit. Dann
  pausiert der Dienst, Kosten entstehen ohne Zahlungsart nicht.
- **Wo im Code:** `backend/src/server/guard.rs` (`DailySendBudget`, `AddressBudget`), `hub.rs` (`bill`).

### 4.7 Bewusst offen gelassen

| Punkt | Warum offen |
|---|---|
| Ähnlich aussehende Buchstaben in Namen („Аnna“ mit kyrillischem А) | Niedriges Risiko, der Host sieht alle Spieler und kann entfernen. |
| CSP erlaubt `connect-src` zu jedem Server | Greift nur, wenn trotz CSP fremder Code liefe. Die Backend-Adresse ist in `flutter_bootstrap.js` nicht bekannt. |
| `chrono` und `chrono-tz` werden nicht mehr gepflegt (RUSTSEC-2026-0543 und -0555) | Eine Lücke ist nicht gemeldet. Ein Umstieg, z. B. auf `jiff`, betrifft alle Spiele mit Uhr und ist eine eigene Aufgabe. |
| Verbindungen ohne `Origin`-Kopfzeile sind erlaubt | Gewollt für die spätere Android- und iOS-App. Gegen Skripte hilft `Origin` ohnehin nicht. |

---

## 5. Geo-Bingo: Google Street View mit Tageslimit, sonst Mapillary

- **Entscheidung:** Die Straßenbilder kommen von Google Street View, solange das Tageslimit des Servers
  reicht. Danach läuft die Runde mit Mapillary. Der Server wählt die Quelle beim Start jeder Runde, und
  alle in der Runde haben dieselbe (`GeoBingoView.source`).
- **Grund:** Google sieht besser aus und deckt mehr ab, kostet aber nach dem Freikontingent Geld.
  Mapillary ist immer kostenlos, hat aber weniger und schlechtere Bilder. Ziel ist: nie eine Rechnung.

### 5.1 Was Google abrechnet

- **Dynamic Street View:** Jeder neu erzeugte `StreetViewPanorama` zählt einmal. 5.000 im Monat sind
  frei, danach rund 14 $ pro 1.000. Herumlaufen und Sprünge mit `setOptions` im selben Viewer zählen
  nicht neu.
- **Street View Metadata:** Die Suche nach dem Startpanorama ist kostenlos und ohne Kontingent. Die App
  fragt sie direkt im Browser ab (Google erlaubt CORS), statt über den kostenpflichtigen `StreetViewService`.
  Sie liefert auch 360°-Fotos von Privatleuten, in denen man nicht laufen kann. Deshalb zählt nur ein
  Treffer mit „Google“ im Copyright; sonst sucht die App ringsum in 8 Richtungen weiter.
- Deshalb gibt es **pro Seite nur einen Google-Viewer** (`google_viewer.dart`). Er wandert in den Rahmen
  der nächsten Runde und springt bei Abstimmungen zum Fund und danach zurück. Früher hatte die
  Abstimmung einen eigenen Viewer; mit Google wäre jeder Fund eine bezahlte Ladung gewesen.
- **Vollbild:** Die laufende Runde füllt den ganzen Bildschirm (`GeoBingoPlay`, ohne Fußzeile). Die
  Bingo-Karte liegt links in einer Leiste, die ein Griff am linken Rand ein- und ausklappt. Die
  Abstimmung erscheint unten als Karte, die Uhr oben rechts. Unten bleiben 40 px frei, weil Logo und
  Quellenangabe von Google bzw. Mapillary sichtbar bleiben müssen.
- **Klicks durch die Leiste:** Flutter malt Leiste, Griff, Uhr und Abstimmung nur über das HTML des
  Viewers. Ohne Gegenmaßnahme bekommt Google den Klick auch und läuft die Straße entlang. Darunter
  liegt deshalb je ein leeres HTML-Element (`PointerShield`), das den Klick abfängt.
- **Kartengröße und eigene Begriffe:** Der Host stellt 3×3 bis 6×6 ein und kann bis zu 36 eigene
  Begriffe angeben. Eigene Begriffe kommen immer auf die Karte (bei zu vielen entscheidet der Zufall),
  den Rest füllt die Standardliste auf, ohne doppelte Begriffe. Die Standardliste hat 40 Begriffe, das
  reicht auch für 6×6. Gewonnen wird weiter mit einer vollen Reihe.
- **Achtung, Ebenen:** Google setzt im Viewer hohe `z-index`-Werte. Ohne `isolation: isolate` am
  Container (`street_view_web.dart`) malen die sich über alles, was Flutter darüberlegt. Das sieht man
  erst mit echtem Bild, nicht mit Platzhalter-Schlüssel.
- **Minikarte (nur Google):** Unten rechts liegt eine Google-Karte mit den Street-View-Linien
  (`StreetViewCoverageLayer`). Antippen vergrößert sie, ein Klick in die große Karte springt über die
  kostenlose Metadaten-Suche zum nächsten Panorama, auch in andere Länder. Das Männchen lässt sich
  ebenfalls hineinziehen. Kosten: eine Dynamic-Maps-Ladung pro Seite (10.000 im Monat frei); auch die
  Karte gibt es nur einmal pro Seite.
- **Keine Screenshots:** Google verbietet, Bilder zu speichern, auch nur für eine Runde. Erlaubt ist die
  Panorama-ID. Ein Fund ist deshalb nur ID plus Blickrichtung, umgerechnet auf 0 bis 1
  (`x` = Richtung / 360, `y` = (Neigung + 90) / 180).

### 5.2 Drei Sicherungen

| Sicherung | Wo | Was sie abdeckt |
|---|---|---|
| Tageslimit im Server | `StreetViewBudget`, `app.street-view.daily-limit` (`STREET_VIEW_DAILY_LIMIT`, Vorgabe 0 = Google aus) | Vor jeder Google-Runde bucht der Raum einen Viewer pro Spieler, der in diesem Raum noch keinen hatte. Passt das nicht mehr, ist die Runde Mapillary. |
| Eingeschränkter Schlüssel | Cloud Console → Credentials | Nur `https://arynta.github.io/AryntaSpielesammlung/*` (und `localhost:5173` zum Testen), nur Maps JavaScript API und Street View Static API. Sonst könnte jemand anderes Ladungen auf unsere Rechnung erzeugen. |
| Abrechnung abschalten | Budget mit Pub/Sub-Benachrichtigung und kleiner Cloud-Funktion, die die Abrechnung des Projekts trennt | Die harte Grenze. Muss vor dem Upgrade vom Testzeitraum auf ein normales Konto stehen. Greift mit einigen Stunden Verzögerung. |

- **Kein Tageskontingent bei Google:** Anders als zuerst geplant bietet Google Maps Platform → Quotas
  für Dynamic Street View keine eigene Zeile an (geprüft November 2026), und alle angezeigten
  Kontingente stehen auf „Anpassbar: Nein“. Eine harte Grenze direkt bei Google gibt es also nicht.
- **Testzeitraum:** Das Projekt läuft zunächst im 90-tägigen Testzeitraum mit Guthaben. Darin bucht
  Google nichts von der Karte ab; ohne Upgrade stoppt Google am Ende einfach.
- **Werte:** Server 150 am Tag. 31 × 150 = 4.650, das bleibt auch in langen Monaten unter 5.000.
  Dazu ein Budget-Alarm bei 1 € (meldet nur) und vor dem Upgrade die Abschaltung oben.
- Der Server-Tag beginnt wie bei Google um Mitternacht pazifischer Zeit.
- **Achtung, Lücken im Serverzähler:** Er liegt nur im Speicher und fängt nach einem Neustart (Render
  schläft ein) bei null an. Wer die Seite neu lädt, bekommt einen neuen Viewer, ohne dass der Server
  ihn zählt. Bei ein paar Freunden bleibt das weit unter 5.000 im Monat; gegen echten Missbrauch
  helfen nur der eingeschränkte Schlüssel und die Abschaltung der Abrechnung.
- **Schlüssel:** Browser-Schlüssel als `--dart-define=GOOGLE_MAPS_KEY=…` (in GitHub die Variable
  `GOOGLE_MAPS_KEY`). Server-Limit und App-Schlüssel gehören zusammen: Limit über 0 ohne Schlüssel in
  der App zeigt nur einen Hinweis statt Bildern.
- **Content-Security-Policy:** `app/web/flutter_bootstrap.js` erlaubt Skripte, Styles, Schriften und
  Bilder von `*.googleapis.com` und `*.gstatic.com` (Bilder auch von `*.google.com`, `*.ggpht.com`,
  `*.googleusercontent.com`). `'unsafe-eval'` steht bewusst nicht drin. Mit dem echten Schlüssel im
  Release-Build prüfen, ob die Konsole CSP-Fehler zeigt, und nur dann gezielt nachtragen.
- **Wo im Code:** `backend/src/game/street_view.rs`, `Room::street_view_source` in `room/play.rs`,
  `app/lib/data/services/street_view/`.

---

## 6. Arbeitsweise in diesem Projekt

- **Commits** nur unter dem Namen des Besitzers, **ohne** `Co-Authored-By`-Zeile für eine KI.
  Commit-Nachrichten auf Deutsch.
- **Rust** kommt über rustup, die Version steht in `backend/rust-toolchain.toml`. Docker nutzt dieselbe
  (`backend/Dockerfile`), beim Aktualisieren beide ändern.
- **Port 5173** gehört oft dem eigenen `flutter run` des Besitzers; nicht beenden. Für eigene Tests ein
  Backend auf einem anderen Port starten (z. B. `PORT=8099`) und die gebaute App über die
  Konfiguration `app-build` (Port 5180) aus `.claude/launch.json` ansehen.
- **Prüfen vor dem Abschluss:** `flutter analyze` und `flutter test` in `app/`, in `backend/`
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` und `cargo test`. Ändert sich das
  Protokoll, die Fixtures mit `dart run tool/record_states.dart` neu aufnehmen (siehe 4.1).
- **Neue Texte:** In beide ARB-Dateien (App) bzw. beide `messages*.properties` (Server) und bei
  Spielinhalten in beide JSON-Dateien. Die Tests prüfen das.
- **Geo-Bingo** ist mit `LOCKED_GAMES` (Vorgabe in `backend/src/config.rs`) als „Bald verfügbar“
  gesperrt.

---

## 7. Server in Rust

- **Entscheidung:** Der Server ist in Rust geschrieben (Axum und Tokio) und verhält sich nach außen wie
  der frühere Java-Server: gleiche Adressen, Nachrichten, Texte und Einstellungen über die Umgebung.
- **Grund:** Wunsch des Besitzers. Das Programm kommt ohne Java-Laufzeit aus (Render Free hat 512 MB).
- **Wo im Code:** `backend/src/game/` (Räume und Spiele, ohne Netz), `backend/src/server/` (Netz).

### 7.1 Ein Schloss für alle Räume

`Hub` liegt hinter einem `std::sync::Mutex`. Die Spiellogik wartet nie auf das Netz: Gesendet wird in
eine begrenzte Warteschlange pro Verbindung, und das Schloss wird nie über ein `.await` gehalten. So
empfiehlt es [Tokio](https://tokio.rs/tokio/tutorial/shared-state). Bei höchstens 200 Räumen reicht ein
Schloss, und Abläufe über mehrere Räume (Raum wechseln) können sich nicht verhaken.

### 7.2 Befolgte Regeln

Orientierung: [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html) und
[Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/).

| Regel | Umsetzung |
|---|---|
| Kein `unsafe`, kein `unwrap` | in `Cargo.toml` unter `[lints]` verboten, dazu Clippy `pedantic` |
| Eigene Typen statt Zeichenketten | `PlayerId`, `RoomCode`, `GameType`, `Command` |
| Fehler | `GameError` für Spieler (`thiserror`), `anyhow` nur in `main.rs` |
| Geheimes nie ins Log | `Player` gibt in `Debug` weder Name noch Geheimnis aus |
| Ordentlich beenden | `SIGTERM` und Strg+C schließen offene Verbindungen |
| Abhängigkeiten prüfen | `deny.toml`, `cargo deny` auf GitHub, `Cargo.lock` eingecheckt |
| Kleines Image ohne Root | mehrstufiges Dockerfile, `distroless`, Benutzer `nonroot` |

### 7.3 Bewusst abgewichen

| Empfehlung | Warum nicht |
|---|---|
| `mimalloc` als Speicherverwaltung (M-MIMALLOC-APPS) | Bringt C-Code in den Bau, ein Engpass ist nicht gemessen. |
| `panic = "abort"` (M-PANIC-IS-STOP) | Ein Fehler in einer Verbindung soll nicht alle Räume löschen. Die Verbindung bricht ab, die App verbindet neu. |

- **Achtung:** Der Zeitgeber für Geo-Bingo verhält sich wie früher in Java: Werden zwei Funde kurz
  nacheinander gemeldet und der erste vorzeitig entschieden, endet die Abstimmung über den zweiten erst
  mit der nächsten Meldung oder Stimme oder mit dem Spielende.

---

## 8. Quiz-Duell

### 8.1 Vier Antworten, ein Punkt

- **Entscheidung:** Jede Frage hat eine richtige und drei falsche Antworten in gemischter Reihenfolge
  (A bis D). Richtig getippt gibt einen Punkt. Eine Runde hat 5 bis 30 Fragen, voreingestellt sind 10.
- **Grund:** Antippen ist am Handy schnell, und niemand muss beurteilen, ob eine getippte Antwort
  zählt.
- **Wo im Code:** `backend/src/game/quiz_duel.rs`, `app/lib/domain/rules/quiz_duel_rules.dart`.
- **Achtung:** Die Grenzen 5, 30 und 10 stehen im Server (`QuizDuelOptions`) und in der App
  (`QuizDuelRules` in `game_data.dart`). Beim Ändern beide anpassen.

### 8.2 Online gleichzeitig, lokal auch allein

- **Entscheidung:**

  | Modus | Spieler | Wann zählt der Tipp |
  | --- | --- | --- |
  | Online | ab 2, alle bekommen dieselbe Frage | Änderbar bis zur Auflösung. Sie kommt, sobald alle Verbundenen getippt haben oder die Spielleitung nicht mehr wartet. |
  | Lokal, mehrere | reihum an einem Handy | Änderbar bis zum Weitergeben. Nach dem Letzten wird aufgelöst. |
  | Lokal, allein | 1 | Der erste Tipp zählt und löst sofort auf. |

- **Grund:** Allein soll man sich selbst herausfordern können, dann gibt es niemanden zum Weitergeben.
- **Wo im Code:** `QuizDuelGame::guess`, `LocalController.guessQuiz`.
- **Achtung:** Die richtige Antwort, ihre Begründung und die Tipps der anderen schickt der Server erst
  mit der Auflösung (`QuizDuelGame::view_for`). Vorher sieht jedes Handy nur den eigenen Tipp und wer
  schon getippt hat.

### 8.3 Fragen und Kategorien

- **Entscheidung:** Die Spielleitung wählt Kategorien wie beim Impostor über feste IDs (siehe 1.5).
  Gestellte Fragen werden gemerkt. Reichen die neuen nicht mehr, kommen zuerst die restlichen neuen
  und dann alte.
- **Grund:** Im selben Raum soll sich nichts wiederholen, solange noch neue Fragen da sind.
- **Wo im Code:** `backend/games/quiz-duell-questions.json` und `-en.json`, `quiz_questions::pick`,
  `pickQuizQuestions`.
- **Achtung:**
  - Gemerkt wird online pro Raum, lokal dauerhaft im Gerät (siehe 12.1).
  - Jede Kategorie hat 30 Fragen, so viele wie eine Runde höchstens hat. Eine Kategorie allein reicht
    also für die längste Runde.
  - Von den 300 Fragen stammen die ersten 20 je Kategorie vom Besitzer, einige wurden berichtigt oder
    gekürzt. Die übrigen 10 je Kategorie, alle falschen Antworten, die Begründungen und die englische
    Fassung hat eine KI geschrieben. Eine KI hat die ersten 200 Fragen in beiden Sprachen auf Fehler
    durchgelesen und keine gefunden. Mit Quellen oder von einem Menschen geprüft ist noch nichts.
  - Jede Frage braucht eine Begründung (`explanation`, höchstens zwei Sätze) in beiden Dateien. Sie
    steht beim Auflösen unter den Antworten.

### 8.4 Fragen in der Sprache jedes Handys

- **Entscheidung:** Jeder sieht Frage, Antworten und Begründung in seiner eigenen Sprache, auch wenn er
  mitten in der Frage umschaltet. Die Buchstaben gelten für alle Sprachen: Liegt „Donau“ auf A, liegt dort
  auch „Danube“.
- **Grund:** Beim Quiz tippt jeder für sich, niemand braucht den gleichen Wortlaut. Würden die Antworten je
  Sprache neu gemischt, könnte man durch Umschalten etwas erschließen.
- **Wo im Code:** Das Spiel merkt sich nur `QuizQuestionId` und `answer_order` (lokal `answerOrder`). Den Text
  holen `QuizDuelGame::view_for` und `QuizDuelMatch.question`. Tests:
  `jeder_sieht_die_frage_in_seiner_sprache_mit_gleichen_buchstaben`,
  `sprachwechsel_aendert_weder_buchstaben_noch_tipp_noch_punkte`.
- **Achtung:**
  - Fragen und falsche Antworten müssen in beiden Dateien in **derselben Reihenfolge** stehen und dasselbe
    bedeuten. Sonst verrät das Umschalten die Lösung. Die Tests prüfen nur die Anzahl und dass Antworten
    bis zwei Zeichen (Zahlen, chemische Zeichen) gleich sind, den Rest muss man selbst vergleichen.
  - Gestellte Fragen gelten in beiden Sprachen als gestellt.

## 9. Doppelgänger

### 9.1 Ähnliches Wort statt keinem, Impostor wissen nichts

- **Entscheidung:** Doppelgänger ist ein eigenes Spiel in der Lobby und lokal, läuft aber mit derselben
  Spiellogik wie Impostor (`ImpostorGame`). Der Unterschied ist nur `SecretWord::impostor_word`: Ist es
  gesetzt, bekommen die Impostor dieses Wort, und ihre Karte sagt bis zur Auflösung `CREW`. Die
  Auflösung zeigt beide Wörter.
- **Grund:** Abstimmung, Startspieler und Anzahl der Impostor sind gleich. Eine Kopie der Regeln müsste
  man doppelt pflegen.
- **Wo im Code:** `ImpostorGame::visible_part`, `ImpostorGame::word_for`, `ImpostorDeal.wordFor`,
  `ImpostorDeal.knowsIsImpostor`.
- **Achtung:** Die Häkchen „Impostor sehen sich“ und „Impostor sieht die Kategorie“ sind bei Doppelgänger
  ausgeblendet und wirken nicht. Die Kategorie sehen alle, beide Wörter gehören dazu.

### 9.2 Wortpaare in der Impostor-Wortliste

- **Entscheidung:** Jede Kategorie in `backend/games/impostor-words.json` (und `-en.json`) hat neben
  `words` auch `pairs` mit ähnlichen Wörtern. Welches Wort eines Paares die Crew bekommt, wird pro
  Runde gelost. Impostor und Doppelgänger teilen sich Kategorien und Einstellungen in der Lobby.
- **Grund:** Die Kategorien stehen so nur an einer Stelle.
- **Wo im Code:** `impostor_words::pairs_in`, `SecretWord::pick_pair` (Backend), `pickPair` (lokal).
- **Achtung:**
  - Die Wortpaare und die meisten Wörter hat eine KI geschrieben, sie sind noch nicht gegengelesen.
  - Ein Wort darf in der ganzen Datei nur einmal unter `words` stehen, auch über Kategorien hinweg
    (Test `wortliste_hat_keine_doppelten`). Das gilt auch für die Übersetzung.
  - Benutzte Wörter merkt sich der Raum gemeinsam für Impostor und Doppelgänger. Ein Paar gilt als
    benutzt, wenn sein erstes Wort schon dran war.
  - Jede Kategorie braucht in beiden Sprachen gleich viele Paare (Test
    `jede_kategorie_hat_gleich_viele_paare_in_beiden_sprachen`).

### 9.3 Eigenes Wortpaar der Spielleitung

- **Entscheidung:** Bei Doppelgänger gibt die Spielleitung zwei Wörter ein: eins für alle und eins für
  die Impostor. Über die Leitung geht das zweite Wort als `customImpostorWord` in `configureImpostor`.
  Wie beim eigenen Wort bei Impostor spielt die Spielleitung dann nicht mit, und das Paar gilt nur
  für eine Runde.
- **Grund:** Ein zufälliges zweites Wort zu einem frei eingegebenen Wort gibt es nicht.
- **Wo im Code:** `Room::configure_impostor`, `Room::next_secret`, `AppController.saveWord`.
- **Achtung:**
  - Abgelehnt wird ein Impostor-Wort ohne Wort für alle (`error.doppelgaenger.crewWordMissing`) und zwei
    gleiche Wörter, Groß- und Kleinschreibung egal (`error.doppelgaenger.sameWords`).
  - Ist nur das Wort für alle gesetzt, startet Doppelgänger nicht (`hint.doppelgaenger.impostorWordMissing`).
    Impostor dagegen startet und ignoriert das zweite Wort.
  - `customImpostorWord` ist optional. Ältere Apps schicken es nicht und verhalten sich wie vorher.

### 9.4 Bewusst offen

- Das Spiel hieß bis Dezember 2026 „Impostor2“. Der angezeigte Name steht in `game.DOPPELGAENGER.name`
  (`backend/i18n/messages*.properties`) und in `_games` (`app/lib/ui/local/widgets/local_setup.dart`).
- Eigene Bilder fehlen: Lobby und lokale Einrichtung zeigen das Impostor-Bild, die Spielkarte einen
  Farbverlauf.

### 9.5 Startspieler aus allen Mitspielern (Impostor und Doppelgänger)

- **Entscheidung:** Ist „Startspieler auslosen“ an, kommt der Startspieler bei beiden Spielen aus allen
  Mitspielern, auch aus den Impostorn. Früher kam er immer aus der Crew.
- **Grund:** Kam er nur aus der Crew, wussten alle: Wer anfängt, ist kein Impostor. Bei Doppelgänger
  erfuhr der Startspieler zusätzlich, dass er selbst Crew ist.
- **Wo im Code:** `ImpostorGame::new`, `dealImpostor`. Tests:
  `startspieler_kann_auch_ein_impostor_sein` in `backend/tests/impostor.rs` und `doppelgaenger.rs`.
- **Achtung:** Beim normalen Impostor kann jetzt ein Impostor anfangen, der kein Wort kennt. Er muss
  dann mit einem allgemeinen Hinweis bluffen.

### 9.6 Kategorien, die man bewusst anhaken muss (Minecraft)

- **Entscheidung:** Eine Kategorie mit `"preselected": false` in `impostor-words.json` ist wählbar, in
  einem neuen Raum und einer neuen lokalen Einrichtung aber nicht angehakt. Fehlt das Feld, ist sie
  angehakt. Bisher gilt das nur für `minecraft`.
- **Grund:** Wer Minecraft nicht kennt, soll nicht plötzlich „Redstone-Verstärker“ erklären müssen.
- **Wo im Code:** `impostor_words::preselected_category_ids` (Raum), `GameData.preselectedCategoryIds`
  (lokal). Test: `anfangs_sind_alle_kategorien_ausser_minecraft_gewaehlt`.
- **Promis** (`celebrities`): anfangs angehakt, wie die normalen Kategorien. 86 Namen aus Politik, Sport,
  Musik, Film und Fernsehen, Internet und Geschichte, 26 Paare für Doppelgänger, nie zwei aus demselben
  Fach. Die Namen sind in beiden Sprachen fast gleich.
  - Das Paar „Friedrich Merz / KI“ ist gewollt, obwohl KI kein Promi ist. Wer „KI“ bekommt, kann sich
    durch die Kategorie verraten.
  - Promis ändern sich. Die Liste sollte ab und zu jemand durchsehen.
- **Marken** (`brands`): anfangs angehakt, wie die normalen Kategorien. 86 Marken aus Mode, Essen, Handel,
  Technik, Internet und Verkehr, 35 Paare für Doppelgänger, meist direkte Konkurrenten wie „Adidas / Nike“.
  Die Namen sind in beiden Sprachen gleich.
  - „Crocs“ (Kleidung) und „Netflix“ (Freizeit) stehen nur in den Paaren, weil jedes Wort nur einmal unter
    `words` stehen darf.
- **Achtung:**
  - Die Kategorie hat 259 Wörter (Items und Blöcke der Java-Edition, ohne Mobs, ohne Farb- und
    Holzvarianten, Werkzeuge und Rüstung nur mit einem Material) und 32 Paare für Doppelgänger. Die Paare
    sind bewusst nur verwandt, z. B. „Erde / Eichenholzbretter“.
  - Die offiziellen Namen hat eine KI aus dem Gedächtnis geschrieben. Gerade die deutschen sollte
    jemand gegenlesen, der Minecraft auf Deutsch spielt.
  - Wörter, die es schon in anderen Kategorien gibt (z. B. „Kerze“, „Kaktus“), fehlen bei Minecraft,
    weil der Test `wortliste_hat_keine_doppelten` jedes Wort nur einmal erlaubt.
  - Wer lokal schon Kategorien gespeichert hat, bekommt Minecraft nicht dazu, die Liste bleibt, wie sie war.
- **Bilder:** Jedes Minecraft-Wort zeigt auf der Karte unter dem Wort ein Bild (64 × 64, scharf
  vergrößert). Die Zuordnung steht als `"icons"` (Wort → Bildname) an der Kategorie in beiden
  `impostor-words*.json`, die Bilder liegen in `assets/images/Minecraft/`. `sync_assets.dart` kopiert den
  ganzen Ordner nach `app/assets/game/minecraft/`, `GameData.wordIcon` sucht das Bild zum Wort.
  - Die Grafiken gehören Mojang/Microsoft. Der Betreiber hat entschieden, sie zu zeigen; das Impressum
    nennt Mojang und dass Arynta kein offizielles Minecraft-Produkt ist.
  - Der Impostor bei Impostor ohne Wort sieht kein Bild. Eigene Wörter haben keins, auch wenn sie
    wie ein Minecraft-Item heißen, sobald das Wort nicht genau in der Liste steht.
  - Ein neues Minecraft-Wort braucht einen Eintrag in `"icons"` beider Sprachen und das Bild im Ordner.

### 9.7 Wie nah das Impostor-Wort liegt (4 Stufen)

- **Entscheidung:** Nur bei Doppelgänger wählt der Host eine Stufe, anfangs „Sehr nah“. Das Wort der Crew
  ist immer eine Seite eines Paares, nur das Wort des Impostors ändert sich:

  | Stufe | Wert | Topf für das Impostor-Wort |
  |---|---|---|
  | Sehr nah | `pair` | das Gegenstück aus dem Paar |
  | Mittel | `category` | `words` und alle Wörter aus `pairs` derselben Kategorie |
  | Weit weg | `any` | dasselbe für alle **angehakten** Kategorien, nicht angehakte nie |
  | Zufällig | `mixed` | jede Runde eine der drei Stufen, gleich wahrscheinlich, niemand erfährt welche |

  Das Wort der Crew ist nie im Topf. Das Gegenstück kann bei Mittel und Weit weg trotzdem kommen.
- **Grund:** Mit festen Paaren kennen Stammspieler die Gegenstücke irgendwann. Die Stufen machen es
  verschieden schwer.
- **Wo im Code:** `ImpostorWordDistance`, `SecretWord::draw_impostor_word` und
  `impostor_words::all_words_in` (online), `drawImpostorWord` in `impostor_rules.dart` (lokal). Feld
  `impostorWordDistance` in `setImpostorOptions` und `impostorSettings`. Tests in `tests/doppelgaenger.rs`
  (`sehr_nah_…`, `mittel_…`, `weit_weg_…`, `zufaellig_…`) und `local_games_test.dart`.
- **Achtung:** Bei einem eigenen Wortpaar der Spielleitung wirkt die Stufe nicht, beide Wörter sind fest.

## 10. Tabu-Kategorien und Valorant

- **Entscheidung:** Die Tabu-Karten stehen in `tabu-cards*.json` unter `categories`, mit denselben IDs
  und Namen wie bei Impostor, wo es passt (Tiere, Essen und Trinken, Orte …), dazu Körper und
  Gesundheit, Schule und Technik, Fantasie und Märchen, Alltag und Valorant. Der Host hakt Kategorien an
  wie beim Quiz-Duell, es kommen nur Karten daraus. Die letzte angehakte lässt sich nicht abwählen.
- **Valorant:** bei Impostor/Doppelgänger 74 Wörter (Agenten, Karten, Waffen, Spielbegriffe, Ränge) und
  12 Paare aus verschiedenen Bereichen (z. B. „Jett / Operator“), bei Tabu 30 Karten. Überall
  `"preselected": false`, also anfangs nicht angehakt.
- **Wo im Code:** `cards::cards_in` und `Room::set_tabu_categories` (online, Nachricht
  `setTabuCategories`, Felder `allCategories`, `categoryNames`, `selectedCategories` in `tabuSettings`),
  `GameData.tabuCardsIn` und `TabuMatch.categories` (lokal). Tests: `nur_karten_aus_gewaehlten_kategorien`,
  `anfangs_sind_alle_kategorien_ausser_valorant_gewaehlt`.
- **Achtung:**
  - Ein älterer Server schickt keine Kategorien. Dann blendet die App die Auswahl aus.
  - Wer lokal schon Einstellungen gespeichert hat, bekommt die Standard-Auswahl (alles außer Valorant),
    weil es für Tabu vorher keine Kategorien gab.
  - Valorant bekommt neue Agenten und Karten. Die Liste ist vom Stand Mitte 2026 und sollte ab und zu
    jemand durchsehen. „Sunset“, „Eisen“ und „Diamant“ fehlen bei Impostor, weil es sie schon in anderen
    Kategorien gibt.

## 11. QR-Code, Display, Ton und Link-Vorschau

### 11.1 QR-Code mit dem Paket `qr`

- **Entscheidung:** `qr` berechnet die Kästchen, `QrPainter` zeichnet sie, immer schwarz auf weiß.
- **Grund:** Die QR-Norm baut man nicht selbst nach. Zum Zeichnen reicht ein `CustomPainter`. Umgekehrte
  Farben erkennen manche Kameras nicht.
- **Form:** Kästchen und Ecken sind abgerundet. Die Mitte jedes Kästchens behält ihre Farbe, denn dort lesen Kameras.
  Das prüft `app/test/ui/invite_qr_test.dart`.
- **Rand:** 2 Kästchen Weiß statt der 4 aus der QR-Norm, das sieht besser aus. Erkennt eine Kamera den Code schlecht,
  zuerst `QrPainter.quietZone` wieder erhöhen.
- **Einblenden:** Ein Ring läuft aus der Mitte nach außen, hinter ihm wachsen die Kästchen (0,9 Sekunden). Am Ende
  steht der normale QR-Code. Mit „weniger Bewegung“ im Gerät ist er sofort da.
- **Wo im Code:** `app/lib/ui/lobby/widgets/invite_qr_dialog.dart`, `inviteUrl` in
  `app/lib/data/services/device/`.

### 11.2 Display bleibt nur im Spiel an

- **Entscheidung:** `AppController` schaltet um, sobald ein Spiel beginnt oder endet, online und lokal.
- **Grund:** In einer vergessenen Lobby soll das Handy nicht die ganze Nacht leuchten.
- **Achtung:** Der Browser hebt die Sperre auf, sobald die Seite verdeckt ist. `device_web.dart` fordert sie
  neu an, wenn die Seite wieder sichtbar wird. Lehnt der Browser ab, z. B. beim Energiesparen, geht das
  Display wie gewohnt aus.

### 11.3 Ton und Vibration

- **Entscheidung:** `signalFor` vergleicht den alten mit dem neuen Raumzustand. Der Server schickt nichts
  Zusätzliches. Bei Tabu tönt nur das Handy des Erklärers, die anderen vibrieren.
- **Grund:** So bleiben alte Apps und Server verträglich. Tönten alle Handys, piepte der ganze Tisch
  durcheinander.
- **Achtung:**
  - Browser erlauben Ton erst nach einer Berührung (`enableSound`). Wer die Seite neu lädt und nichts
    antippt, hört nichts.
  - Der Ton entsteht im Handy, es gibt keine Tondateien. Einen eigenen Schalter gibt es nicht.

### 11.4 Link-Vorschau

- **Entscheidung:** Titel, Text und Bild stehen fest und auf Deutsch in `app/web/index.html`.
- **Grund:** WhatsApp führt kein JavaScript aus und kennt die Sprache des Empfängers nicht.
- **Achtung:** Das Bild braucht eine volle Adresse. `pages.yml` setzt sie nach dem Bauen ein und bricht ab,
  wenn die Zeile fehlt. WhatsApp merkt sich Vorschauen, Änderungen erscheinen deshalb verspätet.

## 12. Mehr Inhalte und Merken im lokalen Modus

### 12.1 Lokal gespielte Wörter und Fragen bleiben im Gerät gemerkt

- **Entscheidung:** Der lokale Modus speichert die schon gespielten Impostor-Wörter, Nobody-is-Perfect-
  und Quiz-Fragen und die Gegensätze von Wavelength unter `arynta.localPlayed`. Sind alle verbraucht, werden
  sie gestrichen und es geht von vorne los.
- **Grund:** Vorher war nach jedem Neuladen alles vergessen, und dieselben Wörter kamen am nächsten Abend
  wieder.
- **Wo im Code:** `LocalPlayed`, `forgetLocalData`, `pickWord`, `pickPair`, `pickQuestions`,
  `pickQuizQuestions`, `pickOppositePairs`.
- **Achtung:**
  - „Meine Daten löschen“ leert auch diese Liste. Der Datenschutztext nennt sie.
  - Gemerkt wird der Text, nicht eine ID. Nach einem Sprachwechsel oder einer geänderten Frage gilt der
    Eintrag als neu. Quiz-Fragen stehen immer mit dem deutschen Text darin und überstehen den Sprachwechsel.
  - Tabu-Karten merkt sich nur die laufende Partie.

### 12.2 Neue Wörter und Fragen

- **Entscheidung:** Die zehn normalen Impostor-Kategorien haben 70 bis 87 Wörter und 35 oder 36 Paare,
  Nobody is Perfect 174 Fragen und das Quiz-Duell 30 Fragen je Kategorie.
- **Grund:** Mit 15 bis 19 Wörtern je Kategorie wiederholte sich nach wenigen Abenden alles.
- **Achtung:** Die neuen Inhalte hat eine KI aus eigenem Wissen geschrieben, in beiden Sprachen. Sie sind
  nicht mit Quellen geprüft.

## 13. Punkte, Hilfe für die Spielleitung und später dazukommen

Alles hier gilt nur online. Der lokale Modus ist unverändert.

### 13.1 Punktestand bei Impostor und Buzzer

- **Entscheidung:** Impostor-Punkte gehören zum Raum und zählen, bis er zu ist. Buzzer-Punkte gehören zum
  Spiel und sind nach der Rückkehr in die Lobby weg.
- **Grund:** Impostor besteht aus vielen kurzen Runden, ein Buzzer-Quiz ist ein einziges Spiel.
- **Wo im Code:** `ImpostorGame::points_of`, `Room::bank_impostor_points`, `BuzzerGame::judge`.
- **Achtung:**
  - Gutgeschrieben wird erst, wenn die beendete Runde verworfen wird (nächste Runde oder Lobby). Bis dahin
    rechnet die Ansicht die Punkte der Runde dazu. So zählt keine Runde doppelt.
  - `judgeBuzzer` nennt den gemeinten Spieler. Ein Doppeltipp auf „Falsch“ trifft deshalb nicht den Nächsten.

### 13.2 Aufwach-Liste und Tote bei Werwolf

- **Entscheidung:** Die Spielleitung bekommt nachts eine Liste der Rollen im Spiel, wenn sie nicht selbst
  mitspielt. Tote hakt sie von Hand ab, auch wenn sie mitspielt. Einen Sieger rechnet die App nicht aus.
- **Grund:** Spielt sie selbst mit, würde die Liste ihr alle Rollen verraten. Wer stirbt, entscheidet sich am
  Tisch, das kann der Server nicht wissen.
- **Wo im Code:** `WerwolfGame::night_calls`, `Room::set_alive`, `NightCallList`.
- **Achtung:**
  - Karten, die beim Dieb in der Mitte liegen, stehen mit in der Liste, denn er kann sie genommen haben.
  - Die Häkchen gelten nur für diese Nacht und nur auf diesem Handy. Nach dem Neuladen sind sie weg.

### 13.3 Später dazukommen

- **Entscheidung:** Beitreten geht jederzeit, solange das Spielerlimit reicht. Wer wartet, bekommt vom
  laufenden Spiel nichts geschickt, auch keine Auflösung.
- **Grund:** Vorher mussten Nachzügler warten, bis alle zurück in der Lobby waren.
- **Wo im Code:** `Room::is_waiting`, `Game::takes_part`, `waitingView`. Tests: `backend/tests/late_join.rs`.
- **Achtung:**
  - Ein neues Spiel muss `takes_part` richtig beantworten, sonst sieht ein Wartender geheime Dinge.
  - Bei Tabu mit selbst gewählten Teams kommt man ins kleinste Team.

### 13.4 Platz freihalten bei kurzem Verbindungsabbruch

- **Entscheidung:** Wer im Spiel die Verbindung verliert, behält seinen Platz bis 2 Minuten nach dem Abbruch,
  auch wenn die Spielleitung inzwischen in die Lobby zurückgeht.
- **Grund:** Vorher flog dabei jeder raus, der gerade kein Netz hatte. Im Test mit schlechtem Netz traf es 17 von
  236 Abbrüchen.
- **Wo im Code:** `MAX_ABSENCE`, `Room::return_to_lobby`, `Room::expire_absences`, Weckruf `TimerKind::Absence`.
- **Achtung:**
  - Startet in diesen 2 Minuten das nächste Spiel, ist der Spieler offline dabei, wie jeder andere, der in der
    Lobby offline ist. Die Spielleitung kann ihn vorher entfernen.
  - Wer das Spiel selbst verlässt oder erst in der Lobby offline geht, ist davon nicht betroffen.

### 13.5 Die Spielleitung wechselt, wenn der Host weg ist

- **Entscheidung:** Verlässt der Host den Raum, übernimmt sofort der Erste in Beitrittsreihenfolge, der online
  ist. Fehlt nur die Verbindung, erst nach 2 Minuten. Kommt der alte Host zurück, ist er normaler Mitspieler.
- **Grund:** Vorher blieb er mitten im Spiel Host, und niemand konnte die Runde beenden. Ein kurz gesperrtes
  Handy soll die Leitung aber nicht kosten.
- **Zurück in die Lobby** geht es dabei, wenn kein Mitspieler einspringen kann:
  - Der Host hat nur geleitet (`Game::has_game_master`): Der Neue sähe alle Rollen oder das eigene Wort oder
    würde sich beim Buzzer selbst werten. Das eigene Wort wird gelöscht.
  - Online sind nur noch Wartende. Als Host sähe ein Wartender das geheime Wort.
- **Wo im Code:** `Room::replace_gone_host`, `Player::is_gone`, `Room::absence_ends_at`. Tests:
  `backend/tests/host_change.rs`.
- **Achtung:**
  - Ein neues Spiel muss `has_game_master` richtig beantworten.
  - Ist niemand online, wechselt der Host erst, wenn wieder jemand kommt.
  - Reißt das Netz ab, ohne dass sich das Handy abmeldet, merkt der Server das erst nach bis zu 2 Minuten
    (`idle_timeout`). Der Wechsel dauert dann bis zu 4 Minuten.
  - „Raum verlassen“ steht auch beim Host in jedem Spiel (`endOrLeave`, `afterRound` in `players.dart`). Ein neues
    Spiel nimmt diese Funktionen, statt eigene Knöpfe zu bauen.

---

## 14. Robustheit im Alltag

### 14.1 Große Schrift und schmale Handys

- **Entscheidung:** Alle Ansichten passen bei doppelter Schrift und auf 280 Pixel Breite (zugeklapptes
  Falthandy). Wo der Platz fest ist, wird der Text kleiner (`FittedBox`), statt abgeschnitten zu werden.
- **Grund:** Bei doppelter Schrift fehlte auf der Startseite die Flagge, und „Lokal“ war abgeschnitten.
- **Wo im Code:** `ShowcaseBar`, `GameRow`, `_Cover` in `impostor_card.dart`. Tests: `views_test.dart`.
- **Achtung:** Der Name auf gesperrten Spielen wächst nicht mit, er gehört zum Bild.

### 14.2 Emojis im Namen

- **Entscheidung:** Zusammengesetzte Emojis (Familie, Hautton) bleiben ganz. Beim Vergleich zweier Namen zählen
  die unsichtbaren Verbinder darin nicht.
- **Grund:** Vorher zerfiel eine Familie in einzelne Personen. Verbinder überall zu erlauben, ließe zwei gleich
  aussehende Namen zu.
- **Schrift:** Noto Color Emoji (2 MB, zehn Teile, OFL) liegt in `app/web/ersatzschriften/` statt bei Google. Der
  Browser lädt nur die Teile, die er für ein Emoji gerade braucht, beim Start keinen.
- **Achtung:** Die Dateinamen gibt Flutter vor (`font_fallback_data.dart`). Passen sie nach einem Update nicht mehr,
  bricht `pages.yml` ab. Dann die neuen Dateien von `https://fonts.gstatic.com/s/` holen.
- **„é“ aus einem oder zwei Zeichen:** Der Server macht daraus dieselbe Schreibweise (NFC, Paket
  `unicode-normalization`). Sonst könnten zwei „Café“ im Raum sein. Lokal an einem Handy prüft die App das nicht.
- **Wo im Code:** `normalize` und `looks_same` in `backend/src/game/text.rs`, `cleanName` in `common.dart`.

### 14.3 Zweimal tippen und zwei Geräte

- **Entscheidung:** Solange „Erstellen“ oder „Beitreten“ unterwegs ist, zählt kein zweiter Tipp. Meldet sich
  jemand mit derselben Anmeldung woanders an, zeigt das alte Gerät „Du spielst woanders weiter“ und holt sich den
  Platz nur auf Knopfdruck zurück.
- **Grund:** Ein Doppeltipp legte zwei Räume an. Der alte Tab blieb ohne Hinweis stehen.
- **Wo im Code:** `_enterRoom`, `playingElsewhere` in `app_controller.dart`, Nachricht `replaced` vom Server.
- **Achtung:**
  - Das alte Gerät darf sich nicht von selbst zurückmelden, sonst nehmen sich beide endlos den Platz weg.
  - „Zur Startseite“ lässt die gespeicherte Anmeldung stehen, denn im selben Browser gehört sie auch dem neuen Tab.
  - Ältere Apps kennen `replaced` nicht und ignorieren die Nachricht.

**Doppeltipp auf Knöpfe, die weiterschalten**

- **Entscheidung:** „Weiter zum Tag“, „Nicht länger warten“, „Nächste Frage“ und die Tabu-Knöpfe schicken mit, was
  gerade zu sehen war: Phase und Runde oder das Wort auf der Karte. Passt das nicht mehr, tut der Server nichts.
  Antwortet der Server schon zwischen zwei Tipps, verwirft die App den zweiten (400 ms).
- **Grund:** Ein Doppeltipp übersprang bei Werwolf den ganzen Tag und gab bei Tabu zwei Punkte.
- **Wo im Code:** `with_step` und `with_card` in `backend/src/server/hub.rs`, `_advance` und `_judgeCard` in
  `app_controller.dart`, `DoubleTap` in `double_tap.dart`, lokal `LocalController.score`.
- **Achtung:** Ältere Apps schicken die Angaben nicht mit. Dann gilt jeder Tipp, wie früher.

**Schnelles Tippen in den Einstellungen**

- **Entscheidung:** Jede Änderung wartet auf die Antwort zur vorigen. Lehnt der Server eine ab oder bricht die
  Verbindung ab, fallen die wartenden weg.
- **Grund:** Die App schickt immer die ganze Auswahl. Zwei schnelle Tipps gingen beide vom alten Stand aus, und der
  zweite nahm den ersten zurück.
- **Wo im Code:** `_changeLobby` in `app_controller.dart`.
- **Achtung:** Eine neue Einstellung, die vom bisherigen Stand ausgeht, nimmt `_changeLobby` statt `_send`.

### 14.4 Still tote Verbindung

- **Entscheidung:** Kommt 10 Sekunden nach einem Ping nichts zurück, gilt die Verbindung als tot und die App verbindet
  neu. Geprüft wird alle 25 Sekunden und sofort, wenn die App wieder sichtbar wird. Ein neuer Versuch darf 20 Sekunden
  dauern.
- **Grund:** Im Funkloch blieb die App minutenlang scheinbar online, und Tipps verschwanden ohne Meldung.
- **Wo im Code:** `_checkAlive` und `_giveUpAfter` in `connection.dart`, `app/lib/data/services/socket/`.
- **Achtung:**
  - Im Browser muss der Socket selbst geschlossen werden. `channel.sink.close()` wartet, bis die Verbindung steht, und
    ein hängender Versuch blockiert alle weiteren zum selben Server. Das zeigt nur der Browser, kein Dart-Test.
  - Was über eine aufgegebene Leitung noch ankommt, wird ignoriert. Sonst käme „Du spielst woanders weiter“.

### 14.5 Einladung, während man noch in einem Raum sitzt

- **Entscheidung:** Die App meldet sich erst im alten Raum zurück und fragt dann: wechseln oder bleiben? Gibt es den
  alten Raum nicht mehr, steht nur der neue Code im Feld.
- **Grund:** Vorher landete man ohne Hinweis im alten Raum.
- **Wo im Code:** `openInvite`, `acceptInvitation` in `app_controller.dart`, `invitationView` in `home.dart`.
- **Achtung:** Gewechselt wird mit einem normalen `join`. Der Server räumt den alten Platz erst, wenn der neue sicher ist.

### 14.6 Lokales Spiel nicht aus Versehen verlieren

- **Entscheidung:** Während einer lokalen Runde fragen die Zurück-Taste und das Neuladen erst nach.
- **Grund:** Der Spielstand steht nur im Arbeitsspeicher. Ihn zu speichern, hieße auch Rollen und Wörter offen im
  Gerät abzulegen.
- **Wo im Code:** `_guardBack` in `app.dart`, `warnBeforeLeaving` in `app/lib/data/services/device/`.
- **Achtung:** iPhones zeigen die Frage beim Neuladen nicht. Dort ist die Runde danach weg.

### 14.7 Kleinigkeiten beim Start

- **Ladeanzeige:** Bis Flutter das erste Bild zeigt, steht „Lädt …“ da (`index.html`, `start.css`), sonst bliebe die
  Seite bei langsamem Netz lange dunkel.
- **Sprache:** Ohne eigene Wahl gilt die erste Sprache des Geräts, die es gibt, sonst Englisch (`Language.forDevice`).
- **Tageslimit beim Zurückmelden:** Die App geht auf die Startseite, behält aber den gespeicherten Platz. Bei allen
  anderen Fehlern vergisst sie ihn.

### 14.8 Wenn beim Start, Teilen oder Verbinden etwas schiefgeht

- **Datei lädt nicht:** Bricht beim Start eine Datei ab, steht statt „Lädt …“ der Knopf „Neu laden“ da. Der Raumcode
  in der Adresse bleibt erhalten. Wo: `showFailure` in `flutter_bootstrap.js`, `index.html`, `start.css`.
- **Teilen:** Kann der Browser nicht teilen, wird der Link kopiert. Geht auch das nicht, verweist ein Hinweis auf
  QR-Code und Raumcode. Nur wer das Teilen selbst abbricht, sieht nichts. Wo: `shareRoom` in `device_web.dart`.
- **Uhrzeit und Akku auf Android:** Die Symbole richten sich nach der Farbe dahinter, auch auf dem hellen Balken beim
  Verbindungsabbruch. Wo: `statusIconsOn` in `theme.dart`.
- **Google-Backup:** Auf Android ist es aus (`allowBackup="false"`), damit Name und Raum-Schlüssel auf dem Gerät
  bleiben. Nach einem Handywechsel gibt man den Namen neu ein.
- **Texte aus Satzteilen:** `app/test/l10n/texts_test.dart` prüft, dass Deutsch und Englisch an denselben Stellen
  Leerzeichen haben. Auf Englisch stand sonst „Anna andBen“ da.

### 14.9 Weiches Scrollen mit dem Mausrad

- **Entscheidung:** Das Mausrad setzt nur das Ziel, die Seite gleitet hinterher und wird dabei langsamer. Wischen mit
  dem Finger bleibt, wie es das Gerät vorgibt. Mit „weniger Bewegung“ im Gerät springt die Seite wie vorher.
- **Grund:** Flutter springt sonst bei jeder Raste ein ganzes Stück. Handys gleiten von sich aus.
- **Wo im Code:** `SmoothScroll` in `app/lib/ui/core/widgets/basics/smooth_scroll.dart`.
- **Achtung:** Ein neuer senkrechter Scrollbereich braucht `SmoothScroll` um sich herum, sonst springt er.

## 15. Wavelength

### 15.1 Regeln

- **Entscheidung:**
  - Reihum gibt jeder 1 bis 3 Hinweise, voreingestellt sind 2. Die Reihenfolge ist zufällig.
  - Die Skala geht von 0 bis 100. Abstand zum Ziel bis 3: 4 Punkte, bis 9: 3 Punkte, bis 15: 2 Punkte.
  - Wer den Hinweis gibt, bekommt den gerundeten Durchschnitt der anderen. Zu zweit bekommt er nichts, dann
    punktet nur, wer rät.
  - Schreibt jemand keinen Hinweis, kann die Spielleitung ihn überspringen. Die Runde entfällt dann.
- **Grund:** Durch den Durchschnitt lohnt sich ein guter Hinweis, egal wie viele mitspielen. Zu zweit hätten
  damit aber immer beide gleich viele Punkte. Dort war gewünscht, gegeneinander statt als Team zu spielen.
- **Wo im Code:** `backend/src/game/wavelength.rs`, `backend/games/wavelength-pairs*.json`,
  `app/lib/ui/games/widgets/wavelength.dart`.
- **Achtung:**
  - Zu zweit lohnt sich ein schlechter Hinweis. Das nimmt die Regel in Kauf.
  - Die Grenzen und Streifen stehen im Server (`WavelengthOptions`, `ZONES`) und in der App
    (`WavelengthRules` in `game_data.dart`). Beim Ändern beide anpassen.
  - Das Ziel bekommt vor der Auflösung nur der Hinweisgeber geschickt, die Zeiger der anderen niemand.
  - Haben alle anderen getippt und verliert der Letzte die Verbindung, wird sofort aufgelöst, wie bei
    Nobody is Perfect und Quiz-Duell.
  - Ob ein Hinweis gegen die Regeln ist (Zahl, Wort von der Skala), prüft der Server nicht. Das klärt der Tisch.

### 15.2 Selbst gezeichnete Skala

- **Entscheidung:** Die Skala ist im Code gezeichnet, ohne Bilddatei. Den Zeiger zieht man auf der Scheibe oder
  stellt ihn am Regler darunter. Erst „Zeiger festlegen“ schickt ihn ab.
- **Grund:** Die Zeichnung ist in jeder Größe scharf und lädt nichts nach. Der Regler geht auch mit Tastatur und
  Vorlesefunktion. Ein Zeiger, der live übertragen wird, würde das Tageslimit unnötig belasten.
- **Wo im Code:** `app/lib/ui/core/widgets/game_parts/wavelength_dial.dart`.
- **Achtung:**
  - Das Spiel heißt wie das Brettspiel „Wavelength“, dem die Idee ähnelt.
  - Spielkarte und großes Bild (`assets/images/Wavelength/`) sehen nach dem Brettspiel aus.
  - Die Spielkarte ist die Mitte von `Wavelength_square_english.png`, zugeschnitten auf 2 zu 3. Das große
    Bild ist eine abgedunkelte Kopie von `Wavelength_horizontal_neutral.jpg`, sonst sind Uhr und Knöpfe oben rechts
    nicht lesbar.
  - Bei großer Schrift stehen die Texte unter der Scheibe statt darin.
  - Jeder Spieler hat eine eigene Farbe (`playerColors` in `theme.dart`), am Zeiger und vor dem Namen in der
    Punkteliste. Sonst ließen sich zwei Namen mit gleichem Anfangsbuchstaben nicht unterscheiden. Die Farbe hängt am
    Platz in `participantIds` und ist deshalb auf allen Handys gleich, bis ein neues Spiel beginnt.

### 15.3 Neue Spiele und noch offene Seiten

- **Entscheidung:** Die App lässt Spiele weg, die sie nicht kennt (`GameType.knows`), und kommt mit einem Server
  ohne Wavelength zurecht.
- **Grund:** Server und Webseite gehen nicht im selben Moment online. Vorher konnte eine noch offene Seite die ganze
  Lobby nicht mehr lesen, sobald der Server ein neues Spiel anbot.
- **Achtung:** Wählt die Spielleitung das neue Spiel, muss eine alte Seite trotzdem neu geladen werden.

### 15.4 Lokal an einem Handy

- **Entscheidung:** Gleiche Regeln wie online. Das Handy geht erst an den Hinweisgeber, dann ab dem Platz nach ihm
  reihum an alle, die raten. Vor jedem Wechsel steht ein Bildschirm ohne Skala.
- **Grund:** So sieht beim Weitergeben niemand das Ziel oder den Zeiger eines anderen.
- **Wo im Code:** `app/lib/domain/rules/wavelength_rules.dart`, `app/lib/ui/local/widgets/local_wavelength.dart`.
- **Achtung:**
  - Die Punkteregel gibt es zweimal, im Server (`reveal`) und in der App (`revealTarget`). Beim Ändern beide anpassen.
  - Ein festgelegter Zeiger lässt sich lokal nicht mehr ändern, weil das Handy schon beim Nächsten ist.
  - „Spiel abbrechen“ steht auf jedem Bildschirm einer laufenden Runde und fragt vorher nach.
