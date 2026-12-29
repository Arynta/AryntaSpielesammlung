// Startseite und Wiedereinstieg.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/view_model/app_controller.dart';
import '../../../data/services/connection.dart';
import '../../core/widgets/showcase.dart';
import '../../core/themes/theme.dart';
import '../../core/widgets/widgets.dart';
import '../../../l10n/l10n.dart';

class _UpperCase extends TextInputFormatter {
  @override
  TextEditingValue formatEditUpdate(TextEditingValue oldValue, TextEditingValue newValue) =>
      newValue.copyWith(text: newValue.text.toUpperCase());
}

List<Widget> homeView(BuildContext context, AppController controller) {
  final p = context.palette;
  final online = controller.status == ConnectionStatus.online;
  Widget or(String text) => Padding(
    padding: const EdgeInsets.only(top: 8),
    child: Text(text, style: TextStyle(color: p.muted, fontSize: 15)),
  );

  return [
    GameHero(
      key: const ValueKey('home-head'),
      title: 'Arynta',
      text: texts.homeIntro,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 448),
        child: Gap(
          spacing: 20,
          children: [
            AppField(
              key: const ValueKey('name'),
              label: texts.yourName,
              controller: controller.nameInput,
              focusNode: controller.nameFocus,
              hint: texts.yourNameHint,
              maxLength: 20,
              capitalization: TextCapitalization.words,
              autofillHints: const [AutofillHints.nickname],
              onSubmitted: controller.submitName,
            ),
            AppButton.primary(texts.createRoom, onPressed: online ? controller.create : null),
            or(texts.orJoinRoom),
            Row(
              key: const ValueKey('join'),
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 10,
              children: [
                Expanded(
                  child: Shake(
                    trigger: controller.codeRejections,
                    child: AppField(
                      label: texts.roomCode,
                      controller: controller.codeInput,
                      invalid: controller.codeInvalid,
                      onChanged: (_) => controller.codeChanged(),
                      hint: 'K7QX',
                      maxLength: 4,
                      formatters: [_UpperCase()],
                      capitalization: TextCapitalization.characters,
                      style: display(26, color: p.text, letterSpacing: 6.5),
                      dense: true,
                      onSubmitted: online ? controller.join : null,
                    ),
                  ),
                ),
                AppButton(texts.join, onPressed: online ? controller.join : null),
              ],
            ),
          ],
        ),
      ),
    ),
  ];
}

List<Widget> elsewhereView(AppController controller) => [
  ScreenTitle(texts.elsewhereTitle),
  Lead(texts.elsewhereLead),
  ActionColumn(
    children: [
      AppButton.primary(texts.elsewhereContinue, onPressed: controller.continueHere),
      AppButton.quiet(texts.toStartPage, onPressed: controller.quitHere),
    ],
  ),
];

List<Widget> invitationView(AppController controller, String current, String invited) => [
  ScreenTitle(texts.invitationTitle(current)),
  Lead(texts.invitationLead(invited)),
  ActionColumn(
    children: [
      AppButton.primary(texts.invitationAccept(invited), onPressed: controller.acceptInvitation),
      AppButton.quiet(texts.invitationDecline(current), onPressed: controller.declineInvitation),
    ],
  ),
];

List<Widget> reconnectingView(AppController controller) => [
  const ScreenTitle('Arynta'),
  Lead.rich([texts.rejoiningBefore, Strong(controller.session!.code), texts.rejoiningAfter]),
  AppButton.quiet(texts.cancel, onPressed: controller.leave),
];
