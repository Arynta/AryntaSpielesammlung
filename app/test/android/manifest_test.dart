import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test('Name und Raum-Schlüssel landen nicht im Google-Backup', () {
    final manifest = File('android/app/src/main/AndroidManifest.xml').readAsStringSync();
    expect(manifest, contains('android:allowBackup="false"'));
  });
}
