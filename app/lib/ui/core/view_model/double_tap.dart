/// Erkennt den zweiten Tipp eines Doppeltipps, wenn nach dem ersten schon etwas Neues dasteht. Er war noch für das
/// Alte gedacht.
class DoubleTap {
  DoubleTap(this._now);

  /// Zwei Tipps eines Doppeltipps liegen dichter zusammen, zwei gewollte nicht.
  static const _within = Duration(milliseconds: 400);

  final DateTime Function() _now;
  DateTime? _tappedAt;
  Object? _tapped;

  /// [shown] ist das, was gerade dasteht, z. B. die Karte.
  bool isSecond(Object? shown) {
    final now = _now();
    final tappedAt = _tappedAt;
    if (tappedAt != null && now.difference(tappedAt) < _within && shown != _tapped) return true;
    _tappedAt = now;
    _tapped = shown;
    return false;
  }
}
