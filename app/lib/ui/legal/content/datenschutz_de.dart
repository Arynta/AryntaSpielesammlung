// Datenschutzerklärung auf Deutsch. Diese Fassung ist maßgeblich.
import 'package:material_ui/material_ui.dart';

import '../../core/widgets/widgets.dart';
import '../widgets/legal_layout.dart';

List<Widget> datenschutzDe() => [
  const Lead('Kurz gesagt: Wir speichern so wenig wie möglich und nichts davon dauerhaft.'),
  Builder(
    builder: (context) => LegalSection('Wer ist verantwortlich?', [
      LegalText([
        'Arynta\nE-Mail: ',
        mailLink(context),
        '\nWeitere Angaben stehen im ',
        LegalLink('Impressum', () => Navigator.of(context).pushNamed(impressumRoute)),
        '.',
      ]),
    ]),
  ),
  const LegalSection('Welche Daten fallen beim Spielen an?', [
    LegalBullets([
      [
        Strong('Dein Spielname.'),
        ' Du gibst ihn selbst ein, damit die anderen im Raum sehen, wer mitspielt. '
            'Ein Spitzname reicht, dein echter Name ist nicht nötig.',
      ],
      [
        Strong('Raumcode und Rolle.'),
        ' Der Server merkt sich, in welchem Raum du bist und welche Rolle du im Spiel hast.',
      ],
      [
        Strong('Sprache.'),
        ' Der Server merkt sich, ob du die Seite auf Deutsch oder Englisch siehst, damit Hinweise in deiner '
            'Sprache ankommen.',
      ],
      [
        Strong('IP-Adresse.'),
        ' Zum Schutz vor Missbrauch zählt der Server, wie viele Verbindungen, Räume und falsche Raumcodes von '
            'einer Adresse kommen und wie viele Daten sie verursacht. Er merkt sie sich, solange du verbunden '
            'bist oder dein Raum besteht, sonst höchstens zwei Stunden. Rechtsgrundlage ist '
            'Art. 6 Abs. 1 lit. f DSGVO, unser berechtigtes Interesse ist ein erreichbarer Server.',
      ],
    ]),
    LegalText([
      'Diese Daten liegen nur im Arbeitsspeicher des Servers, nicht in einer Datenbank. Name, Raumcode, Rolle '
          'und Sprache werden gelöscht, sobald du den Raum verlässt, spätestens aber 6 Stunden nach der letzten Aktivität im '
          'Raum oder wenn der Server neu startet. Rechtsgrundlage ist Art. 6 Abs. 1 lit. b DSGVO: Ohne diese '
          'Angaben kann das Spiel nicht laufen.',
    ]),
  ]),
  const LegalSection('Was wird auf deinem Gerät gespeichert?', [
    LegalText([
      'Im Speicher deines Browsers (localStorage) oder, wenn du die App nutzt, im Speicher der App liegen dein Spielname, ein Zugangsschlüssel für den '
          'aktuellen Raum und die gewählte Sprache. Damit kommst du nach dem Neuladen oder Sperren des Handys '
          'wieder in denselben Raum, und die Seite bleibt in deiner Sprache. Das ist für die Funktion nötig '
          'und braucht deshalb keine Einwilligung (§ 25 Abs. 2 Nr. 2 TDDDG).',
    ]),
    LegalText([
      'Löschen kannst du das jederzeit über ',
      Strong('„Meine Daten löschen“'),
      ' unten auf der Startseite, über die Einstellungen deines Browsers oder, in der App, indem du die '
          'App-Daten in den Android-Einstellungen löschst oder die App deinstallierst.',
    ]),
    LegalText([
      'Spielst du ',
      Strong('lokal'),
      ' mit einem Handy, bleiben die eingegebenen Namen, die Einstellungen und die schon gespielten Wörter '
          'und Fragen nur auf diesem Gerät. '
          'Sie werden nie an den Server geschickt.',
    ]),
    LegalText(['Es gibt ', Strong('keine Cookies'), ', keine Werbung, keine Analyse und kein Tracking.']),
  ]),
  const LegalSection('Hosting', [
    LegalText([
      'Damit die Seite erreichbar ist, nutzen wir externe Anbieter. Diese verarbeiten beim Aufruf '
          'technisch bedingt deine IP-Adresse sowie Datum, Uhrzeit und Browserkennung, unter anderem zum '
          'Schutz vor Angriffen:',
    ]),
    LegalBullets([
      [
        Strong('GitHub Pages'),
        ' (GitHub Inc., USA) und ',
        Strong('Cloudflare Pages'),
        ' (Cloudflare Inc., USA) liefern die Webseite aus.',
      ],
      [Strong('Render'), ' (Render Services Inc., USA) betreibt den Spielserver.'],
    ]),
    LegalText([
      'Rechtsgrundlage ist Art. 6 Abs. 1 lit. f DSGVO. Unser berechtigtes Interesse ist, die Seite '
          'sicher und zuverlässig bereitzustellen. Da die Anbieter in den USA sitzen, können Daten dorthin '
          'übertragen werden. Die Übermittlung stützt sich auf das EU-US Data Privacy Framework oder die '
          'Standardvertragsklauseln der EU-Kommission, je nach Anbieter.',
    ]),
    LegalText([
      'Die Schriften werden direkt von dieser Seite geladen, nicht von Google oder einem anderen '
          'Drittanbieter.',
    ]),
  ]),
  const LegalSection('Straßenbilder bei Geo-Bingo', [
    LegalText([
      'Nur wenn du ',
      Strong('Geo-Bingo'),
      ' spielst, lädt dein Browser Straßenbilder direkt von ',
      Strong('Google Street View'),
      ' (Google Ireland Limited, Irland, und Google LLC, USA). Dafür lädt er auch die Software für die '
          'Anzeige von Google (Google Maps JavaScript API). Google erhält dabei technisch bedingt deine '
          'IP-Adresse, Datum, Uhrzeit, Browserkennung, die Adresse dieser Seite und welche Bilder du ansiehst. '
          'Wie Google diese Daten verarbeitet, steht in der Datenschutzerklärung von Google unter '
          'policies.google.com/privacy.',
    ]),
    LegalText([
      'Ist das kostenlose Tageskontingent für Google aufgebraucht, kommen die Bilder stattdessen von ',
      Strong('Mapillary'),
      ' (gehört zu Meta Platforms Inc., USA). Dann erhält Mapillary dieselben Angaben. Die Software für '
          'diese Anzeige liegt auf dieser Seite und wird nicht von Mapillary geladen.',
    ]),
    LegalText([
      'Rechtsgrundlage ist Art. 6 Abs. 1 lit. f DSGVO. Unser berechtigtes Interesse ist, das Spiel mit '
          'Straßenbildern anbieten zu können. Für die Übermittlung in die USA gilt das oben zum Hosting Gesagte.',
    ]),
  ]),
  Builder(
    builder: (context) => LegalSection('Deine Rechte', [
      const LegalText(['Du hast das Recht auf']),
      const LegalBullets([
        ['Auskunft über deine Daten (Art. 15 DSGVO),'],
        ['Berichtigung (Art. 16 DSGVO),'],
        ['Löschung (Art. 17 DSGVO),'],
        ['Einschränkung der Verarbeitung (Art. 18 DSGVO),'],
        ['Datenübertragbarkeit (Art. 20 DSGVO),'],
        ['Widerspruch gegen die Verarbeitung (Art. 21 DSGVO).'],
      ]),
      LegalText([
        'Schreib dafür einfach eine E-Mail an ',
        mailLink(context),
        '. Außerdem kannst du dich bei einer Datenschutz-Aufsichtsbehörde beschweren, zum Beispiel in '
            'dem Bundesland, in dem du wohnst.',
      ]),
    ]),
  ),
  const Hint('Stand: Dezember 2026'),
];
