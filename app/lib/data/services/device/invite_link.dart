/// Raumcode aus einem Einladungslink wie `https://…/?raum=DE62`, in Großbuchstaben. Null ohne Code.
String? inviteCodeOf(String? link) {
  if (link == null) return null;
  final code = Uri.tryParse(link)?.queryParameters['raum']?.trim().toUpperCase();
  return code == null || code.isEmpty ? null : code;
}
