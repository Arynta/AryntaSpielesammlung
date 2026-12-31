//! Quiz-Duell: Alle bekommen dieselbe Frage mit vier Antworten und tippen gleichzeitig. Richtig getippt
//! gibt einen Punkt.

use std::collections::HashMap;

use indexmap::IndexMap;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use serde::Deserialize;

use crate::error::{GameError, GameResult};
use crate::i18n::{Language, Text};

use super::player::{PlayerId, Roster, is_connected};
use super::{Phase, QuizDuelChoice, QuizDuelGuess, QuizDuelScore, QuizDuelView};
use quiz_questions::QuizQuestionId;

/// Eine Frage mit der richtigen und drei falschen Antworten und der Begründung zur richtigen.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct QuizQuestion {
    pub question: String,
    pub answer: String,
    pub wrong: [String; 3],
    pub explanation: String,
}

/// Platz der richtigen Antwort in [`QuizQuestion::answers`].
const CORRECT_ANSWER: usize = 0;

impl QuizQuestion {
    /// Erst die richtige, dann die falschen. Die Reihenfolge ist in allen Sprachen gleich.
    fn answers(&self) -> [&str; 4] {
        let [first, second, third] = &self.wrong;
        [&self.answer, first, second, third]
    }
}

/// Die eingebauten Fragen. Gewählt werden die Kategorien wie beim Impostor über ihre ID.
pub mod quiz_questions {
    use std::sync::LazyLock;

    use rand::Rng;
    use rand::seq::SliceRandom;
    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    use super::QuizQuestion;

    #[derive(Debug, Deserialize)]
    struct Category {
        id: String,
        name: String,
        questions: Vec<QuizQuestion>,
    }

    #[derive(Debug, Deserialize)]
    struct QuestionFile {
        categories: Vec<Category>,
    }

    /// Eine Frage unabhängig von der Sprache: Beide Dateien haben dieselben Fragen in derselben Reihenfolge.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct QuizQuestionId {
        category: usize,
        question: usize,
    }

    impl QuizQuestionId {
        pub fn in_language(self, language: Language) -> &'static QuizQuestion {
            &categories(language)[self.category].questions[self.question]
        }
    }

    static FILES: LazyLock<PerLanguage<QuestionFile>> = game_data!("quiz-duell-questions");

    fn categories(language: Language) -> &'static [Category] {
        &LazyLock::force(&FILES).get(language).categories
    }

    /// Alle Kategorien in fester Reihenfolge, so wie sie der Host zur Auswahl sieht.
    pub fn category_ids() -> Vec<String> {
        categories(Language::De).iter().map(|c| c.id.clone()).collect()
    }

    /// Die Namen zu [`category_ids`] in derselben Reihenfolge.
    pub fn category_names(language: Language) -> Vec<String> {
        categories(language).iter().map(|c| c.name.clone()).collect()
    }

    pub fn questions_in(language: Language, category_ids: &[String]) -> Vec<&'static QuizQuestion> {
        categories(language)
            .iter()
            .filter(|category| category_ids.contains(&category.id))
            .flat_map(|category| &category.questions)
            .collect()
    }

    fn question_ids_in(category_ids: &[String]) -> Vec<QuizQuestionId> {
        categories(Language::De)
            .iter()
            .enumerate()
            .filter(|(_, category)| category_ids.contains(&category.id))
            .flat_map(|(category, c)| (0..c.questions.len()).map(move |question| QuizQuestionId { category, question }))
            .collect()
    }

    /// Zieht `count` Fragen und merkt sie in `used`. Reichen die neuen nicht, beginnt für diese Kategorien
    /// eine neue Runde: erst die restlichen neuen, dann wieder alte.
    pub(in crate::game) fn pick(
        category_ids: &[String],
        count: usize,
        used: &mut Vec<QuizQuestionId>,
        rng: &mut impl Rng,
    ) -> Vec<QuizQuestionId> {
        let pool = question_ids_in(category_ids);
        let (mut old, mut picked): (Vec<_>, Vec<_>) = pool.iter().copied().partition(|id| used.contains(id));
        picked.shuffle(rng);
        old.shuffle(rng);
        if picked.len() < count {
            used.retain(|id| !pool.contains(id));
        }
        picked.append(&mut old);
        picked.truncate(count);
        used.extend(&picked);
        picked
    }
}

/// Einstellungen, die der Host in der Lobby wählt. Die Kategorien hält der Raum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuizDuelOptions {
    question_count: usize,
}

impl Default for QuizDuelOptions {
    fn default() -> Self {
        Self { question_count: 10 }
    }
}

impl QuizDuelOptions {
    pub const MIN_QUESTIONS: usize = 5;
    pub const MAX_QUESTIONS: usize = 30;

    pub fn new(question_count: i32) -> GameResult<Self> {
        let question_count = usize::try_from(question_count)
            .ok()
            .filter(|c| (Self::MIN_QUESTIONS..=Self::MAX_QUESTIONS).contains(c))
            .ok_or_else(|| {
                GameError::from(
                    Text::new("error.quiz.questionCount")
                        .arg(Self::MIN_QUESTIONS)
                        .arg(Self::MAX_QUESTIONS),
                )
            })?;
        Ok(Self { question_count })
    }

    pub fn question_count(self) -> usize {
        self.question_count
    }
}

#[derive(Debug)]
pub struct QuizDuelGame {
    participants: Vec<PlayerId>,
    questions: Vec<QuizQuestionId>,
    rng: StdRng,
    scores: HashMap<PlayerId, u32>,
    /// Spieler → ID der Antwort, auf die er tippt.
    guesses: IndexMap<PlayerId, String>,
    /// Welche Antwort aus [`QuizQuestion::answers`] bei A, B, C und D steht. Gilt für alle Sprachen, damit
    /// ein Sprachwechsel nichts verrät.
    answer_order: [usize; 4],
    index: usize,
    phase: Phase,
}

impl QuizDuelGame {
    const LETTERS: [&'static str; 4] = ["A", "B", "C", "D"];

    pub(super) fn new(
        participants: Vec<PlayerId>,
        questions: Vec<QuizQuestionId>,
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        if questions.is_empty() {
            return Err(GameError::new("error.quiz.noQuestions"));
        }
        let mut game = Self {
            participants,
            questions,
            rng: StdRng::from_rng(rng),
            scores: HashMap::new(),
            guesses: IndexMap::new(),
            answer_order: [0, 1, 2, 3],
            index: 0,
            phase: Phase::Guessing,
        };
        game.mix_answers();
        Ok(game)
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Die Nummer der aktuellen Frage, ab 1.
    pub fn round(&self) -> u32 {
        u32::try_from(self.index + 1).unwrap_or(u32::MAX)
    }

    pub fn question(&self, language: Language) -> &'static QuizQuestion {
        self.questions[self.index].in_language(language)
    }

    pub fn score(&self, player: &PlayerId) -> u32 {
        self.scores.get(player).copied().unwrap_or(0)
    }

    /// Tipp abgeben oder ändern, solange noch nicht aufgelöst ist.
    pub(super) fn guess(&mut self, player: &PlayerId, choice_id: &str, roster: &Roster) -> GameResult {
        self.require_phase(Phase::Guessing, "error.quiz.notGuessing")?;
        if !self.participants.contains(player) {
            return Err(GameError::new("error.notInRound"));
        }
        if !Self::LETTERS.contains(&choice_id) {
            return Err(GameError::new("error.quiz.unknownAnswer"));
        }
        self.guesses.insert(player.clone(), choice_id.to_owned());
        self.close_stage_if_complete(roster);
        Ok(())
    }

    /// Löst auf, sobald alle verbundenen Mitspieler getippt haben. Auch aufrufen, wenn jemand offline geht.
    pub(super) fn close_stage_if_complete(&mut self, roster: &Roster) {
        let complete = !self.guesses.is_empty()
            && self
                .participants
                .iter()
                .filter(|id| is_connected(roster, id))
                .all(|id| self.guesses.contains_key(id));
        if self.phase == Phase::Guessing && complete {
            self.reveal();
        }
    }

    /// Die Spielleitung wartet nicht länger auf die, die noch nicht getippt haben.
    pub(super) fn skip_waiting(&mut self) -> GameResult {
        self.require_phase(Phase::Guessing, "error.quiz.nobodyToWaitFor")?;
        self.reveal();
        Ok(())
    }

    pub(super) fn next_question(&mut self) -> GameResult {
        self.require_phase(Phase::Reveal, "error.quiz.notRevealed")?;
        self.index += 1;
        self.guesses.clear();
        self.mix_answers();
        self.phase = Phase::Guessing;
        Ok(())
    }

    fn mix_answers(&mut self) {
        self.answer_order.shuffle(&mut self.rng);
    }

    fn choices(&self, language: Language) -> Vec<QuizDuelChoice> {
        let answers = self.question(language).answers();
        Self::LETTERS
            .into_iter()
            .zip(self.answer_order)
            .map(|(letter, answer)| QuizDuelChoice {
                id: letter.to_owned(),
                text: answers[answer].to_owned(),
            })
            .collect()
    }

    fn correct_id(&self) -> Option<&'static str> {
        Self::LETTERS
            .into_iter()
            .zip(self.answer_order)
            .find_map(|(letter, answer)| (answer == CORRECT_ANSWER).then_some(letter))
    }

    fn guessed_correctly(&self, player: &PlayerId) -> bool {
        self.guesses
            .get(player)
            .is_some_and(|guess| Some(guess.as_str()) == self.correct_id())
    }

    fn reveal(&mut self) {
        let winners: Vec<PlayerId> = self
            .participants
            .iter()
            .filter(|id| self.guessed_correctly(id))
            .cloned()
            .collect();
        for winner in winners {
            *self.scores.entry(winner).or_insert(0) += 1;
        }
        self.phase = if self.index + 1 == self.questions.len() {
            Phase::Result
        } else {
            Phase::Reveal
        };
    }

    pub(super) fn takes_part(&self, player: &PlayerId) -> bool {
        self.participants.contains(player)
    }

    pub(super) fn view_for(&self, player: &PlayerId, language: Language) -> QuizDuelView {
        let question = self.question(language);
        let revealed = matches!(self.phase, Phase::Reveal | Phase::Result);
        let guesses = if revealed {
            self.guesses
                .iter()
                .map(|(player_id, choice_id)| QuizDuelGuess {
                    player_id: player_id.clone(),
                    choice_id: choice_id.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        QuizDuelView {
            question_number: self.round(),
            question_count: self.questions.len(),
            question: question.question.clone(),
            choices: self.choices(language),
            correct_id: self.correct_id().filter(|_| revealed).map(str::to_owned),
            explanation: revealed.then(|| question.explanation.clone()),
            participant_ids: self.participants.clone(),
            guessed_ids: self.guesses.keys().cloned().collect(),
            your_guess: self.guesses.get(player).cloned(),
            guesses,
            scores: self
                .participants
                .iter()
                .map(|id| QuizDuelScore {
                    player_id: id.clone(),
                    score: self.score(id),
                    gained: u32::from(revealed && self.guessed_correctly(id)),
                })
                .collect(),
        }
    }

    fn require_phase(&self, expected: Phase, message: &'static str) -> GameResult {
        if self.phase != expected {
            return Err(GameError::new(message));
        }
        Ok(())
    }
}
