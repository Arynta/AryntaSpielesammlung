// Einstellungen der Spiele in der Lobby und im lokalen Modus, dazu die Zusammenfassung für Mitspieler.
import 'package:material_ui/material_ui.dart';

import '../../../../data/repositories/game_data.dart';
import '../../../../domain/models/models.dart';
import '../../../../l10n/l10n.dart';
import '../../themes/theme.dart';
import '../widgets.dart';

/// Zusammenfassung der Einstellungen für alle, die sie nicht ändern dürfen.
class SettingsSummary extends StatelessWidget {
  const SettingsSummary(this.lines, {super.key});

  final List<List<Object>> lines;

  @override
  Widget build(BuildContext context) {
    final style = TextStyle(color: context.palette.muted, fontSize: 15);
    return SettingsGroup(
      children: [
        Gap(
          spacing: 2,
          children: [
            for (final line in lines)
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(width: 20, child: Text('•', style: style)),
                  Expanded(child: RichLine(line, style: style)),
                ],
              ),
          ],
        ),
      ],
    );
  }
}

class ImpostorForm {
  const ImpostorForm({
    required this.impostorCount,
    required this.maxImpostorCount,
    required this.seesCategory,
    required this.randomStartPlayer,
    required this.impostorsSeeEachOther,
    required this.allCategories,
    required this.categoryNames,
    required this.selectedCategories,
    required this.categoryHint,
    this.wordPairs = false,
    this.impostorWordDistance = ImpostorWordDistance.pair,
  });
  final int impostorCount;
  final int maxImpostorCount;
  final bool seesCategory;
  final bool randomStartPlayer;
  final bool impostorsSeeEachOther;
  /// Ein einzelner Impostor hat niemanden, den er sehen könnte.
  bool get hasSeveralImpostors => impostorCount > 1;
  /// IDs, dazu [categoryNames] in derselben Reihenfolge.
  final List<String> allCategories;
  final List<String> categoryNames;
  final List<String> selectedCategories;
  final String categoryHint;

  /// Doppelgänger: Die Impostor wissen nichts von sich, also gibt es nichts zu sehen.
  final bool wordPairs;

  final ImpostorWordDistance impostorWordDistance;

  String nameOf(String id) => categoryNames[allCategories.indexOf(id)];

  List<List<Object>> get summary => [
    ['${texts.impostorCount}: ', Strong('$impostorCount')],
    if (hasSeveralImpostors && !wordPairs)
      ['${texts.impostorsSeeEachOther}: ', Strong(impostorsSeeEachOther ? texts.on : texts.off)],
    if (!wordPairs) ['${texts.impostorSeesCategory}: ', Strong(seesCategory ? texts.on : texts.off)],
    if (wordPairs) ['${texts.impostorWordDistance}: ', Strong(distanceLabel(impostorWordDistance))],
    ['${texts.randomStartPlayer}: ', Strong(randomStartPlayer ? texts.on : texts.off)],
    [
      '${texts.categories}: ',
      Strong(
        selectedCategories.length == allCategories.length
            ? texts.categoriesAll
            : selectedCategories.map(nameOf).join(', '),
      ),
    ],
  ];
}

String distanceLabel(ImpostorWordDistance distance) => switch (distance) {
  ImpostorWordDistance.pair => texts.distancePair,
  ImpostorWordDistance.category => texts.distanceCategory,
  ImpostorWordDistance.any => texts.distanceAny,
  ImpostorWordDistance.mixed => texts.distanceMixed,
};

class ImpostorOptionsView extends StatelessWidget {
  const ImpostorOptionsView({
    super.key,
    required this.form,
    required this.onCount,
    required this.onSeesCategory,
    required this.onRandomStart,
    required this.onSeeEachOther,
    required this.onDistance,
    required this.onCategory,
  });

  final ImpostorForm form;
  final ValueChanged<int> onCount;
  final ValueChanged<bool> onSeesCategory;
  final ValueChanged<bool> onRandomStart;
  final ValueChanged<bool> onSeeEachOther;
  final ValueChanged<ImpostorWordDistance> onDistance;
  final void Function(String id, bool selected) onCategory;

  @override
  Widget build(BuildContext context) {
    return Gap(
      children: [
        SettingsGroup(
          children: [
            AppStepper(
              label: texts.impostorCount,
              value: form.impostorCount,
              min: 1,
              max: form.maxImpostorCount,
              defaultValue: 1,
              onStep: onCount,
            ),
            if (!form.wordPairs) ...[
              AppCheck(
                value: form.impostorsSeeEachOther,
                onChanged: form.hasSeveralImpostors ? onSeeEachOther : null,
                label: texts.impostorsSeeEachOther,
              ),
              AppCheck(value: form.seesCategory, onChanged: onSeesCategory, label: texts.impostorSeesCategory),
            ],
            AppCheck(value: form.randomStartPlayer, onChanged: onRandomStart, label: texts.randomStartPlayer),
          ],
        ),
        if (form.wordPairs)
          SettingsGroup(
            children: [
              Text(texts.impostorWordDistance, style: const TextStyle(fontWeight: FontWeight.w700)),
              // Wie Auswahlknöpfe: genau eine Stufe ist angehakt
              for (final distance in ImpostorWordDistance.values)
                AppCheck(
                  value: form.impostorWordDistance == distance,
                  onChanged: (_) => onDistance(distance),
                  bold: false,
                  label: distanceLabel(distance),
                ),
              Hint(texts.impostorWordDistanceHint),
            ],
          ),
        CategoryPicker(
          allCategories: form.allCategories,
          categoryNames: form.categoryNames,
          selectedCategories: form.selectedCategories,
          hint: form.categoryHint,
          onCategory: onCategory,
        ),
      ],
    );
  }
}

/// Häkchen je Kategorie, für Impostor und Quiz-Duell.
class CategoryPicker extends StatelessWidget {
  const CategoryPicker({
    super.key,
    required this.allCategories,
    required this.categoryNames,
    required this.selectedCategories,
    required this.hint,
    required this.onCategory,
    this.columnWidth = 152,
  });

  /// IDs, dazu [categoryNames] in derselben Reihenfolge.
  final List<String> allCategories;
  final List<String> categoryNames;
  final List<String> selectedCategories;
  final String hint;
  final void Function(String id, bool selected) onCategory;

  /// Schmaler wird keine Spalte, sonst reißen lange Namen mitten im Wort um.
  final double columnWidth;

  @override
  Widget build(BuildContext context) {
    final selected = selectedCategories.toSet();
    return SettingsGroup(
      children: [
        Text(texts.categories, style: const TextStyle(fontWeight: FontWeight.w700)),
        AutoGrid(
          minWidth: columnWidth,
          children: [
            for (final (index, id) in allCategories.indexed)
              AppCheck(
                key: ValueKey(id),
                value: selected.contains(id),
                bold: false,
                label: categoryNames[index],
                // Die letzte angekreuzte Kategorie lässt sich nicht abwählen, ohne Kategorie gäbe es nichts zu ziehen
                onChanged: selected.contains(id) && selected.length == 1 ? null : (value) => onCategory(id, value),
              ),
          ],
        ),
        Hint(hint),
      ],
    );
  }
}

class WerwolfForm {
  const WerwolfForm({
    required this.werewolfCount,
    required this.effectiveWerewolfCount,
    required this.selectedRoles,
    this.hostIsGameMaster,
  });

  /// null = automatisch.
  final int? werewolfCount;
  final int effectiveWerewolfCount;
  final List<String> selectedRoles;

  /// Nur online: Host spielt nicht mit und sieht alle Rollen. null = Schalter nicht zeigen.
  final bool? hostIsGameMaster;

  List<List<Object>> get summary {
    final roles = selectedRoles.map((id) => gameData.roleById(id).name).join(', ');
    return [
      [
        '${texts.werewolves}: ',
        Strong(werewolfCount == null ? texts.werewolvesAuto(effectiveWerewolfCount) : '$effectiveWerewolfCount'),
      ],
      ['${texts.specialRoles}: ', Strong(roles.isEmpty ? texts.none : roles)],
      if (hostIsGameMaster == true) [texts.gameMasterSitsOut],
    ];
  }
}

class WerwolfOptionsView extends StatelessWidget {
  const WerwolfOptionsView({
    super.key,
    required this.form,
    required this.onCount,
    required this.onAuto,
    required this.onRole,
    this.onGameMaster,
  });

  final WerwolfForm form;
  final ValueChanged<int> onCount;
  final VoidCallback onAuto;
  final void Function(String id, bool selected) onRole;
  final ValueChanged<bool>? onGameMaster;

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    final gameMaster = form.hostIsGameMaster;
    final selected = form.selectedRoles.toSet();
    return Gap(
      children: [
        if (gameMaster != null)
          SettingsGroup(
            children: [
              AppCheck(value: gameMaster, onChanged: onGameMaster, label: texts.iAmGameMaster),
              Hint(texts.gameMasterSeesRoles),
            ],
          ),
        SettingsGroup(
          children: [
            AppStepper(
              label: texts.werewolves,
              value: form.effectiveWerewolfCount,
              min: 1,
              max: maxPlayers - 1,
              onReset: form.werewolfCount == null ? null : onAuto,
              onStep: onCount,
            ),
            form.werewolfCount == null
                ? Hint(texts.werewolvesAutoHint)
                : Align(
                    alignment: Alignment.centerLeft,
                    child: AppButton(texts.werewolvesBackToAuto, small: true, onPressed: onAuto),
                  ),
          ],
        ),
        SettingsGroup(
          children: [
            Text(texts.specialRoles, style: const TextStyle(fontWeight: FontWeight.w700)),
            for (final team in gameData.teamNames.entries)
              Container(
                key: ValueKey(team.key),
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  border: Border.all(color: p.line),
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Gap(
                  spacing: 10,
                  children: [
                    Semantics(
                      header: true,
                      child: Text(
                        team.value,
                        style: TextStyle(fontWeight: FontWeight.w700, color: p.muted),
                      ),
                    ),
                    for (final role in gameData.specialRoles.where((r) => r.team == team.key))
                      AppCheck(
                        key: ValueKey(role.id),
                        value: selected.contains(role.id),
                        onChanged: (value) => onRole(role.id, value),
                        label: role.name,
                        description: role.description,
                      ),
                  ],
                ),
              ),
            Hint(texts.specialRolesHint),
          ],
        ),
      ],
    );
  }
}

List<List<Object>> tabuSummary({
  required int turnSeconds,
  required int targetScore,
  required int teamCount,
  required bool autoTeams,
  required TabuCategoryChoice categories,
}) => [
  ['${texts.turnSeconds}: ', Strong('$turnSeconds')],
  ['${texts.targetScore}: ', Strong('$targetScore')],
  ['${texts.teams}: ', Strong('$teamCount'), ', ${autoTeams ? texts.teamsMixed : texts.teamsChosen}'],
  if (categories.all.isNotEmpty) ['${texts.categories}: ', Strong(categories.summary)],
];

/// Die Kategorien für Tabu: alle, ihre Namen in derselben Reihenfolge und die angehakten.
class TabuCategoryChoice {
  const TabuCategoryChoice({required this.all, required this.names, required this.selected});
  final List<String> all;
  final List<String> names;
  final List<String> selected;

  String get summary =>
      selected.length == all.length ? texts.categoriesAll : selected.map((id) => names[all.indexOf(id)]).join(', ');
}

class TabuOptionsView extends StatelessWidget {
  const TabuOptionsView({
    super.key,
    required this.turnSeconds,
    required this.targetScore,
    required this.teamCount,
    required this.autoTeams,
    required this.categories,
    required this.onCategory,
    required this.onTurnSeconds,
    required this.onTargetScore,
    required this.onTeamCount,
    required this.onAutoTeams,
  });

  final int turnSeconds;
  final int targetScore;
  final int teamCount;
  final bool autoTeams;
  final TabuCategoryChoice categories;
  final void Function(String id, bool selected) onCategory;
  final ValueChanged<int> onTurnSeconds;
  final ValueChanged<int> onTargetScore;
  final ValueChanged<int> onTeamCount;
  final ValueChanged<bool> onAutoTeams;

  @override
  Widget build(BuildContext context) => Gap(
    children: [
      SettingsGroup(
        children: [
          AppStepper(
            label: texts.turnSeconds,
            value: turnSeconds,
            min: Tabu.minTurnSeconds,
            max: Tabu.maxTurnSeconds,
            defaultValue: Tabu.defaultTurnSeconds,
            stepSize: Tabu.turnSecondsStep,
            onStep: onTurnSeconds,
          ),
          AppStepper(
            label: texts.targetScore,
            value: targetScore,
            min: Tabu.minTargetScore,
            max: Tabu.maxTargetScore,
            defaultValue: Tabu.defaultTargetScore,
            stepSize: Tabu.targetScoreStep,
            onStep: onTargetScore,
          ),
        ],
      ),
      SettingsGroup(
        children: [
          AppStepper(
            label: texts.teams,
            value: teamCount,
            min: Tabu.minTeams,
            max: Tabu.maxTeams,
            defaultValue: Tabu.minTeams,
            onStep: onTeamCount,
          ),
          AppCheck(value: autoTeams, onChanged: onAutoTeams, label: texts.teamsAutoMix),
          Hint(
            autoTeams ? texts.teamsAutoMixHint : texts.teamsChosenHint,
          ),
        ],
      ),
      if (categories.all.isNotEmpty)
        CategoryPicker(
          allCategories: categories.all,
          categoryNames: categories.names,
          selectedCategories: categories.selected,
          hint: texts.tabuCategoriesHint,
          onCategory: onCategory,
          columnWidth: 232,
        ),
    ],
  );
}

class QuizDuelForm {
  const QuizDuelForm({
    required this.questionCount,
    required this.allCategories,
    required this.categoryNames,
    required this.selectedCategories,
  });
  final int questionCount;

  /// IDs, dazu [categoryNames] in derselben Reihenfolge.
  final List<String> allCategories;
  final List<String> categoryNames;
  final List<String> selectedCategories;

  List<List<Object>> get summary => [
    ['${texts.questions}: ', Strong('$questionCount')],
    [
      '${texts.categories}: ',
      Strong(
        selectedCategories.length == allCategories.length
            ? texts.categoriesAll
            : selectedCategories.map((id) => categoryNames[allCategories.indexOf(id)]).join(', '),
      ),
    ],
  ];
}

class QuizDuelOptionsView extends StatelessWidget {
  const QuizDuelOptionsView({super.key, required this.form, required this.onCount, required this.onCategory});

  final QuizDuelForm form;
  final ValueChanged<int> onCount;
  final void Function(String id, bool selected) onCategory;

  @override
  Widget build(BuildContext context) => Gap(
    children: [
      SettingsGroup(
        children: [
          AppStepper(
            label: texts.questions,
            value: form.questionCount,
            min: QuizDuelRules.minQuestions,
            max: QuizDuelRules.maxQuestions,
            defaultValue: QuizDuelRules.defaultQuestions,
            onStep: onCount,
          ),
          Hint(texts.quizScoringHint),
        ],
      ),
      CategoryPicker(
        allCategories: form.allCategories,
        categoryNames: form.categoryNames,
        selectedCategories: form.selectedCategories,
        hint: texts.quizCategoriesHint,
        onCategory: onCategory,
        columnWidth: 232,
      ),
    ],
  );
}

class WavelengthOptionsView extends StatelessWidget {
  const WavelengthOptionsView({super.key, required this.cluesPerPlayer, required this.onCount});

  final int cluesPerPlayer;
  final ValueChanged<int> onCount;

  @override
  Widget build(BuildContext context) => SettingsGroup(
    children: [
      AppStepper(
        label: texts.cluesPerPlayer,
        value: cluesPerPlayer,
        min: WavelengthRules.minClues,
        max: WavelengthRules.maxClues,
        defaultValue: WavelengthRules.defaultClues,
        onStep: onCount,
      ),
      Hint(texts.wavelengthScoringHint),
    ],
  );
}

class NobodyIsPerfectOptionsView extends StatelessWidget {
  const NobodyIsPerfectOptionsView({super.key, required this.questionCount, required this.onCount});

  final int questionCount;
  final ValueChanged<int> onCount;

  @override
  Widget build(BuildContext context) => SettingsGroup(
    children: [
      AppStepper(
        label: texts.questions,
        value: questionCount,
        min: NobodyIsPerfectRules.minQuestions,
        max: NobodyIsPerfectRules.maxQuestions,
        defaultValue: NobodyIsPerfectRules.defaultQuestions,
        onStep: onCount,
      ),
      Hint(texts.nobodyIsPerfectScoringHint),
    ],
  );
}
