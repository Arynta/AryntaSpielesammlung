// Quiz-Duell: vier Antworten zum Tippen und ihre Auflösung.
import 'package:material_ui/material_ui.dart';

import '../../../../domain/models/models.dart';
import '../../../../l10n/l10n.dart';
import '../../themes/theme.dart';
import '../widgets.dart';
import 'nobody_is_perfect_board.dart';

class QuizChoiceList extends StatelessWidget {
  const QuizChoiceList({super.key, required this.choices, required this.chosenId, required this.onChoose});

  final List<QuizDuelChoice> choices;
  final String? chosenId;
  final ValueChanged<String> onChoose;

  @override
  Widget build(BuildContext context) => Gap(
    spacing: 8,
    children: [
      for (final c in choices)
        VoteOption(
          key: ValueKey(c.id),
          selected: c.id == chosenId,
          onPressed: () => onChoose(c.id),
          builder: (foreground, note) => Row(
            spacing: 16,
            children: [
              ChoiceLetter(c.id, color: foreground),
              Expanded(child: Text(c.text)),
            ],
          ),
        ),
    ],
  );
}

/// Auflösung in der Reihenfolge A bis D, darunter die Begründung. [guessers] nennt je Buchstabe, wer
/// darauf getippt hat. [yourId] markiert den eigenen Tipp.
class QuizRevealList extends StatelessWidget {
  const QuizRevealList({
    super.key,
    required this.choices,
    required this.correctId,
    required this.explanation,
    this.yourId,
    this.guessers = const {},
  });

  final List<QuizDuelChoice> choices;
  final String correctId;
  final String explanation;
  final String? yourId;
  final Map<String, List<String>> guessers;

  List<String> _notes(String id) => [
    if (id == correctId) texts.quizCorrectAnswer,
    if (id == yourId) texts.quizYourAnswer,
    if (guessers[id] case final names? when names.isNotEmpty) texts.pickedBy(names.join(', ')),
  ];

  @override
  Widget build(BuildContext context) {
    final p = context.palette;
    return Gap(
      spacing: 0,
      children: [
        for (final c in choices)
          ListLine(
            key: ValueKey(c.id),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 16,
              children: [
                ChoiceLetter(c.id, color: c.id == correctId ? p.accent : p.text),
                Expanded(
                  child: Gap(
                    spacing: 3,
                    children: [
                      Text(
                        c.text,
                        style: c.id == correctId ? TextStyle(color: p.accent, fontWeight: FontWeight.w700) : null,
                      ),
                      if (_notes(c.id) case final notes when notes.isNotEmpty)
                        Text(notes.join(' · '), style: TextStyle(color: p.muted, fontSize: 14.4)),
                    ],
                  ),
                ),
              ],
            ),
          ),
        Padding(padding: const EdgeInsets.only(top: 12), child: Hint(explanation)),
      ],
    );
  }
}
