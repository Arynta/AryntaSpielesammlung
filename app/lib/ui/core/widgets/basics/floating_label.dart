// Beschriftung, die im leeren Feld steht und beim Antippen klein auf den Rahmen wandert.
import 'package:material_ui/material_ui.dart';

import '../../themes/theme.dart';

/// So stark verkleinert Flutter die Beschriftung auf dem Rahmen.
const _floatingScale = 0.75;

extension FloatingLabel on InputDecoration {
  /// Der Hinweistext erscheint erst, wenn die Beschriftung oben steht.
  /// Vorlesen lässt sie sich nicht, dafür braucht das Feld ein eigenes Semantics-Label.
  InputDecoration withFloatingLabel(BuildContext context, String label, TextStyle style) {
    final muted = style.copyWith(color: context.palette.muted);
    return copyWith(
      label: ExcludeSemantics(child: Text(label, maxLines: 1, overflow: TextOverflow.ellipsis)),
      labelStyle: muted,
      floatingLabelStyle: WidgetStateTextStyle.resolveWith(
        (states) =>
            states.contains(WidgetState.focused) ? muted.copyWith(color: focusedBorder?.borderSide.color) : muted,
      ),
    );
  }
}

/// Hält über dem Feld den Platz frei, um den die Beschriftung aus dem Rahmen ragt.
class FloatingLabelSpace extends StatelessWidget {
  const FloatingLabelSpace({super.key, required this.fontSize, required this.child});

  final double fontSize;
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(top: MediaQuery.textScalerOf(context).scale(fontSize) * _floatingScale / 2),
    child: child,
  );
}
