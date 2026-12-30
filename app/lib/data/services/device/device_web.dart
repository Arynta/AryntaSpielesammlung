import 'dart:async';
import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:web/web.dart' as web;

import 'invite_link.dart';
import 'share_result.dart';

/// Schreibt den Raumcode in die Adresszeile, damit Neuladen wieder dorthin führt.
void showRoomInAddress(String? code) {
  final location = web.window.location;
  final query = code == null ? '' : '?raum=$code';
  // history.state gehört Flutter und muss erhalten bleiben
  web.window.history.replaceState(web.window.history.state, '', '${location.pathname}$query${location.hash}');
}

/// Damit Vorlesefunktionen die Seite in der richtigen Sprache sprechen.
void setPageLanguage(String code) => web.document.documentElement?.setAttribute('lang', code);

String inviteUrl(String code) {
  final location = web.window.location;
  return '${location.origin}${location.pathname}?raum=$code';
}

/// [text] ist die Einladung in der Sprache der Oberfläche.
Future<ShareResult> shareRoom(String code, String text) async {
  final url = inviteUrl(code);
  if (web.window.navigator.has('share')) {
    try {
      await web.window.navigator
          .share(web.ShareData(title: 'Arynta', text: text, url: url))
          .toDart;
      return ShareResult.shared;
    } catch (error) {
      if (error.toString().startsWith('AbortError')) return ShareResult.cancelled;
      debugPrint('Teilen nicht möglich, kopiere den Link: $error');
    }
  }
  try {
    await Clipboard.setData(ClipboardData(text: url));
    return ShareResult.copied;
  } catch (error) {
    debugPrint('Kopieren nicht möglich: $error');
    return ShareResult.failed;
  }
}

bool _screenShouldStayOn = false;
web.WakeLockSentinel? _screenLock;
StreamSubscription<web.Event>? _pageVisibility;

/// Solange an, geht das Display nicht von selbst aus. Ältere Browser können das nicht, dann passiert nichts.
void keepScreenOn(bool on) {
  if (!web.window.navigator.has('wakeLock')) return;
  _screenShouldStayOn = on;
  // Der Browser hebt die Sperre auf, sobald die Seite verdeckt ist. Danach muss man sie neu anfordern.
  _pageVisibility ??= const web.EventStreamProvider<web.Event>(
    'visibilitychange',
  ).forTarget(web.document).listen((_) => _syncScreenLock());
  unawaited(_syncScreenLock());
}

bool get _screenLocked => _screenLock?.released == false;

Future<void> _syncScreenLock() async {
  try {
    if (!_screenShouldStayOn) {
      final lock = _screenLock;
      _screenLock = null;
      await lock?.release().toDart;
      return;
    }
    if (_screenLocked || web.document.visibilityState != 'visible') return;
    final lock = await web.window.navigator.wakeLock.request('screen').toDart;
    // Während des Wartens kann das Spiel zu Ende oder schon eine andere Sperre da sein
    if (!_screenShouldStayOn || _screenLocked) {
      await lock.release().toDart;
    } else {
      _screenLock = lock;
    }
  } catch (error) {
    // Zum Beispiel im Energiesparmodus. Das Spiel läuft trotzdem weiter.
    debugPrint('Display bleibt nicht an: $error');
  }
}

StreamSubscription<web.BeforeUnloadEvent>? _leaveWarning;

/// Der Browser zeigt seine eigene Frage. iPhones können das nicht, dann passiert nichts.
void warnBeforeLeaving(bool on) {
  unawaited(_leaveWarning?.cancel());
  _leaveWarning = on
      ? const web.EventStreamProvider<web.BeforeUnloadEvent>(
          'beforeunload',
        ).forTarget(web.window).listen((event) => event.preventDefault())
      : null;
}

web.AudioContext? _audio;

/// Browser geben Ton erst frei, wenn jemand die Seite berührt. Nach einem Anruf oder gesperrtem Display ist die
/// Freigabe manchmal wieder weg, deshalb wird bei jeder Berührung nachgesehen.
void enableSound() {
  for (final gesture in const ['touchend', 'click', 'keydown']) {
    // In der Capture-Phase, weil Flutter die Ereignisse danach selbst verarbeitet
    web.EventStreamProvider<web.Event>(gesture).forTarget(web.window, useCapture: true).listen((_) => _unlockAudio());
  }
}

Future<void> _unlockAudio() async {
  try {
    final audio = _audio ??= web.AudioContext();
    if (audio.state != 'running') await audio.resume().toDart;
  } catch (error) {
    debugPrint('Ton nicht verfügbar: $error');
  }
}

/// Zwei kurze Pieptöne. Ohne Freigabe bleibt es still, ein verspäteter Ton würde nur verwirren.
void beep() {
  final audio = _audio;
  if (audio == null || audio.state != 'running') return;
  _playTone(audio, audio.currentTime);
  _playTone(audio, audio.currentTime + 0.25);
}

void _playTone(web.AudioContext audio, double start) {
  const frequency = 880;
  const volume = 0.4;
  const seconds = 0.18;
  final gain = audio.createGain()..connect(audio.destination);
  // Kurz ein- und ausblenden, sonst knackt es
  gain.gain
    ..setValueAtTime(0, start)
    ..linearRampToValueAtTime(volume, start + 0.01)
    ..setValueAtTime(volume, start + seconds - 0.04)
    ..linearRampToValueAtTime(0, start + seconds);
  final tone = audio.createOscillator()..connect(gain);
  tone.frequency.value = frequency;
  tone
    ..start(start)
    ..stop(start + seconds);
}

const _vibrationMs = 200;

/// iPhones können das im Browser nicht, dann passiert nichts.
void vibrate() {
  final navigator = web.window.navigator;
  if (navigator.has('vibrate')) navigator.vibrate(_vibrationMs.toJS);
}

/// true, wenn das E-Mail-Programm angestoßen wurde.
Future<bool> writeMail(String address) async {
  web.window.location.href = 'mailto:$address';
  return true;
}

/// Raumcode aus `?raum=` in der Adresszeile.
Future<String?> initialInviteCode() async => inviteCodeOf(Uri.base.toString());

/// Im Browser öffnet ein neuer Link eine neue Seite, hier kommt nichts an.
void listenForInvites(void Function(String code) onCode) {}
