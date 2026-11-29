@echo off
rem Startet das Flutter-Frontend im Browser: Spieldaten und Bilder kopieren, dann "flutter run".
rem Aufruf aus dem Projektordner: .\devserver.bat
rem Weitere Optionen werden an flutter run weitergereicht, z. B.:
rem   .\devserver.bat --dart-define=MAPILLARY_TOKEN="MLY|..."
rem   .\devserver.bat --dart-define=GOOGLE_MAPS_KEY=...   (Backend dann mit STREET_VIEW_DAILY_LIMIT=150)

rem In den app-Ordner neben dieser Datei wechseln, egal von wo aus das Skript gestartet wird
cd /d "%~dp0app" || exit /b 1

echo.
echo === Spieldaten und Bilder kopieren (tool/sync_assets.dart) ===
call dart run tool/sync_assets.dart
if errorlevel 1 (
    echo Kopieren der Spieldaten ist fehlgeschlagen.
    exit /b 1
)

rem Passt zur Voreinstellung von ALLOWED_ORIGINS im Backend
set PORT=5173

echo.
echo === Flutter starten: http://localhost:%PORT% (beenden mit q) ===
rem Der Browser öffnet sich erst, wenn Flutter fertig gebaut hat: Flutter hält Anfragen so lange fest.
rem Ein unsichtbares PowerShell fragt an, bis eine Antwort kommt. Läuft der Server noch nicht
rem (ConnectFailure), versucht es das erneut. Bricht Flutter ab, hört es ohne Browser auf.
start "" powershell -NoProfile -WindowStyle Hidden -Command "for ($i = 0; $i -lt 600; $i++) { try { Invoke-WebRequest -UseBasicParsing -TimeoutSec 600 http://127.0.0.1:%PORT%/ | Out-Null; Start-Process http://localhost:%PORT%; break } catch { if ($_.Exception.Status -ne 'ConnectFailure') { break }; Start-Sleep 1 } }"

rem Web-Server statt "-d chrome": Die Debug-Verbindung zu Chrome bricht auf diesem Rechner ab
rem (AppConnectionException).
call flutter run -d web-server --web-port %PORT% %*
