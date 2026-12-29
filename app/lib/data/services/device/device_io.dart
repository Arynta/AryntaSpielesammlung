// Für Android und iOS (später). Ohne Zusatzpakete: Teilen und E-Mail kopieren in die Zwischenablage.
import 'dart:async';

import 'package:flutter/services.dart';

import 'invite_link.dart';
import 'share_result.dart';

/// Adresse der Webseite für Einladungslinks: --dart-define=WEB_URL=https://…
const _webUrl = String.fromEnvironment('WEB_URL');

void showRoomInAddress(String? code) {}

void setPageLanguage(String code) {}

/// null, wenn die App ohne WEB_URL gebaut ist und die Adresse der Webseite nicht kennt.
String? inviteUrl(String code) => _webUrl.isEmpty ? null : '$_webUrl?raum=$code';

Future<ShareResult> shareRoom(String code, String text) async {
  await Clipboard.setData(ClipboardData(text: inviteUrl(code) ?? code));
  return ShareResult.copied;
}

/// false: Die Adresse liegt nur in der Zwischenablage.
Future<bool> writeMail(String address) async {
  await Clipboard.setData(ClipboardData(text: address));
  return false;
}

const _device = MethodChannel('arynta/device');

/// Solange an, geht das Display nicht von selbst aus (android/…/MainActivity.kt).
void keepScreenOn(bool on) => unawaited(_callDevice('keepScreenOn', on));

/// In der App gibt es kein Neuladen. Die Zurück-Taste fängt GameScreen ab.
void warnBeforeLeaving(bool on) {}

/// Android spielt Töne ohne vorherige Freigabe.
void enableSound() {}

void beep() => unawaited(_callDevice('beep'));

void vibrate() => unawaited(_callDevice('vibrate'));

Future<void> _callDevice(String method, [Object? argument]) async {
  try {
    await _device.invokeMethod<void>(method, argument);
  } on MissingPluginException {
    // Desktop und Tests haben den Kanal nicht.
  }
}

const _links = MethodChannel('arynta/links');

/// Raumcode aus dem Einladungslink, mit dem die App geöffnet wurde (android/…/MainActivity.kt).
Future<String?> initialInviteCode() async {
  try {
    return inviteCodeOf(await _links.invokeMethod<String>('initialLink'));
  } on MissingPluginException {
    // Desktop und Tests haben den Kanal nicht.
    return null;
  }
}

/// Meldet Einladungslinks, die ankommen, während die App schon läuft.
void listenForInvites(void Function(String code) onCode) {
  _links.setMethodCallHandler((call) async {
    if (call.method != 'link') return;
    if (inviteCodeOf(call.arguments as String?) case final code?) onCode(code);
  });
}
