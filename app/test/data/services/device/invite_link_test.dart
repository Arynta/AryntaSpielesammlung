// Raumcode aus Einladungslinks, wie sie Webseite und App teilen.
import 'package:arynta/data/services/device/invite_link.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('liest den Code aus dem Link', () {
    expect(inviteCodeOf('https://arynta.github.io/AryntaSpielesammlung/?raum=de62'), 'DE62');
  });

  test('ohne Code kein Code', () {
    expect(inviteCodeOf(null), isNull);
    expect(inviteCodeOf('https://arynta.github.io/AryntaSpielesammlung/'), isNull);
    expect(inviteCodeOf('https://arynta.github.io/AryntaSpielesammlung/?raum=%20'), isNull);
  });
}
