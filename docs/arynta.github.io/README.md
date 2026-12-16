# Inhalt für das Repo arynta.github.io

Diese Dateien gehören in ein eigenes, öffentliches GitHub-Repo namens `arynta.github.io`
(GitHub Pages aus dem Branch `main`, Hauptordner). Nur dort landen sie unter
`https://arynta.github.io/.well-known/assetlinks.json`, wo Android nachsieht, ob
Einladungslinks die App öffnen dürfen. Die Spielesammlung unter `/AryntaSpielesammlung/`
bleibt davon unberührt.

- `.well-known/assetlinks.json`: Paketname der App und Fingerabdruck des Schlüssels, mit
  dem die APK signiert ist. Zurzeit der Debug-Schlüssel des Entwicklungsrechners
  (`%USERPROFILE%\.android\debug.keystore`). Wechselt der Schlüssel, kommt der neue
  Fingerabdruck dazu.
- `.nojekyll`: Ohne diese Datei liefert GitHub Pages Ordner mit Punkt am Anfang nicht aus.
