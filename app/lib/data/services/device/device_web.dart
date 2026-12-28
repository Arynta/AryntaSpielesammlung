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
  try {
    if (web.window.navigator.has('share')) {
      await web.window.navigator
          .share(web.ShareData(title: 'Arynta', text: text, url: url))
          .toDart;
      return ShareResult.shared;
    }
    await Clipboard.setData(ClipboardData(text: url));
    return ShareResult.copied;
  } catch (_) {
    return ShareResult.cancelled; // Teilen abgebrochen, nichts zu tun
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

/// true, wenn das E-Mail-Programm angestoßen wurde.
Future<bool> writeMail(String address) async {
  web.window.location.href = 'mailto:$address';
  return true;
}

/// Raumcode aus `?raum=` in der Adresszeile.
Future<String?> initialInviteCode() async => inviteCodeOf(Uri.base.toString());

/// Im Browser öffnet ein neuer Link eine neue Seite, hier kommt nichts an.
void listenForInvites(void Function(String code) onCode) {}
