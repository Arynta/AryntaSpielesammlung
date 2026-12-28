//! Nobody is Perfect: Zu einer kuriosen Frage denkt sich jeder eine glaubwürdige, aber falsche Antwort aus.
//! Dann stehen alle erfundenen Antworten und die echte gemischt zur Wahl, und jeder tippt auf die echte.
//! Richtig getippt gibt einen Punkt, und jeder, der auf die eigene Erfindung hereinfällt, auch.

use std::collections::HashMap;

use indexmap::IndexMap;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use serde::Deserialize;

use crate::error::{GameError, GameResult};
use crate::i18n::Text;

use super::player::{PlayerId, Roster, is_connected};
use super::{NobodyIsPerfectChoice, NobodyIsPerfectReveal, NobodyIsPerfectScore, NobodyIsPerfectView, Phase, text};

/// Eine kuriose Frage und die echte Antwort darauf.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Question {
    pub question: String,
    pub answer: String,
}

pub mod questions {
    use std::sync::LazyLock;

    use rand::Rng;
    use rand::seq::SliceRandom;
    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    use super::Question;

    #[derive(Debug, Deserialize)]
    struct QuestionFile {
        questions: Vec<Question>,
    }

    static FILES: LazyLock<PerLanguage<QuestionFile>> = game_data!("nobody-is-perfect-questions");

    pub fn all(language: Language) -> &'static [Question] {
        &LazyLock::force(&FILES).get(language).questions
    }

    /// Zieht `count` Fragen, die noch nicht dran waren. Reichen die nicht, kommen auch alte wieder.
    pub(in crate::game) fn pick(
        language: Language,
        count: usize,
        used: &[String],
        rng: &mut impl Rng,
    ) -> Vec<&'static Question> {
        let (mut old, mut fresh): (Vec<_>, Vec<_>) = all(language).iter().partition(|q| used.contains(&q.question));
        fresh.shuffle(rng);
        old.shuffle(rng);
        fresh.append(&mut old);
        fresh.truncate(count);
        fresh
    }
}

/// Einstellungen, die der Host in der Lobby wählt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NobodyIsPerfectOptions {
    question_count: usize,
}

impl Default for NobodyIsPerfectOptions {
    fn default() -> Self {
        Self { question_count: 8 }
    }
}

impl NobodyIsPerfectOptions {
    pub const MIN_QUESTIONS: usize = 3;
    pub const MAX_QUESTIONS: usize = 20;
    pub const MAX_ANSWER_LENGTH: usize = 100;

    pub fn new(question_count: i32) -> GameResult<Self> {
        let question_count = usize::try_from(question_count)
            .ok()
            .filter(|c| (Self::MIN_QUESTIONS..=Self::MAX_QUESTIONS).contains(c))
            .ok_or_else(|| {
                GameError::from(
                    Text::new("error.nip.questionCount")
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

/// Eine Antwort zur Auswahl. `author` fehlt bei der echten Antwort.
#[derive(Debug)]
pub struct Choice {
    pub id: String,
    pub text: String,
    pub author: Option<PlayerId>,
}

#[derive(Debug)]
pub struct NobodyIsPerfectGame {
    participants: Vec<PlayerId>,
    questions: Vec<&'static Question>,
    rng: StdRng,
    scores: HashMap<PlayerId, u32>,
    /// Spieler → erfundene Antwort zur aktuellen Frage.
    answers: IndexMap<PlayerId, String>,
    /// Spieler → ID der Antwort, auf die er tippt.
    guesses: IndexMap<PlayerId, String>,
    /// Punkte, die es für die gerade aufgelöste Frage gab.
    gained: HashMap<PlayerId, u32>,
    choices: Vec<Choice>,
    index: usize,
    phase: Phase,
}

impl NobodyIsPerfectGame {
    pub(super) fn new(
        participants: Vec<PlayerId>,
        questions: Vec<&'static Question>,
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        if questions.is_empty() {
            return Err(GameError::new("error.nip.noQuestions"));
        }
        Ok(Self {
            participants,
            questions,
            rng: StdRng::from_rng(rng),
            scores: HashMap::new(),
            answers: IndexMap::new(),
            guesses: IndexMap::new(),
            gained: HashMap::new(),
            choices: Vec::new(),
            index: 0,
            phase: Phase::Writing,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Die Nummer der aktuellen Frage, ab 1.
    pub fn round(&self) -> u32 {
        u32::try_from(self.index + 1).unwrap_or(u32::MAX)
    }

    pub fn question(&self) -> &'static Question {
        self.questions[self.index]
    }

    pub fn score(&self, player: &PlayerId) -> u32 {
        self.scores.get(player).copied().unwrap_or(0)
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Antwort abgeben oder ändern, solange noch nicht alle fertig sind.
    pub(super) fn submit_answer(&mut self, player: &PlayerId, raw: &str, roster: &Roster) -> GameResult {
        self.require_phase(Phase::Writing, "error.nip.notWriting")?;
        self.require_participant(player)?;
        let answer = text::normalize(raw);
        if answer.is_empty() {
            return Err(GameError::new("error.nip.emptyAnswer"));
        }
        if text::length(&answer) > NobodyIsPerfectOptions::MAX_ANSWER_LENGTH {
            return Err(Text::new("error.nip.answerTooLong")
                .arg(NobodyIsPerfectOptions::MAX_ANSWER_LENGTH)
                .into());
        }
        self.answers.insert(player.clone(), answer);
        self.close_stage_if_complete(roster);
        Ok(())
    }

    /// Tipp abgeben oder ändern. Auf die eigene Erfindung darf man nicht tippen.
    pub(super) fn guess(&mut self, player: &PlayerId, choice_id: &str, roster: &Roster) -> GameResult {
        self.require_phase(Phase::Guessing, "error.nip.notGuessing")?;
        self.require_participant(player)?;
        let choice = self
            .choices
            .iter()
            .find(|c| c.id == choice_id)
            .ok_or_else(|| GameError::new("error.nip.unknownAnswer"))?;
        if choice.author.as_ref() == Some(player) {
            return Err(GameError::new("error.nip.ownAnswer"));
        }
        self.guesses.insert(player.clone(), choice_id.to_owned());
        self.close_stage_if_complete(roster);
        Ok(())
    }

    /// Geht weiter, sobald alle verbundenen Mitspieler fertig sind. Auch aufrufen, wenn jemand offline geht.
    pub(super) fn close_stage_if_complete(&mut self, roster: &Roster) {
        let done = match self.phase {
            Phase::Writing => &self.answers,
            Phase::Guessing => &self.guesses,
            _ => return,
        };
        let complete = !done.is_empty()
            && self
                .participants
                .iter()
                .filter(|id| is_connected(roster, id))
                .all(|id| done.contains_key(id));
        match self.phase {
            Phase::Writing if complete => self.start_guessing(),
            Phase::Guessing if complete => self.reveal(),
            _ => {}
        }
    }

    /// Die Spielleitung wartet nicht länger auf die, die noch nicht fertig sind.
    pub(super) fn skip_waiting(&mut self) -> GameResult {
        match self.phase {
            Phase::Writing if self.answers.is_empty() => return Err(GameError::new("error.nip.noAnswers")),
            Phase::Writing => self.start_guessing(),
            Phase::Guessing => self.reveal(),
            _ => return Err(GameError::new("error.nip.nobodyToWaitFor")),
        }
        Ok(())
    }

    pub(super) fn next_question(&mut self) -> GameResult {
        self.require_phase(Phase::Reveal, "error.nip.notRevealed")?;
        self.index += 1;
        self.answers.clear();
        self.guesses.clear();
        self.gained.clear();
        self.choices.clear();
        self.phase = Phase::Writing;
        Ok(())
    }

    fn start_guessing(&mut self) {
        let mut mixed: Vec<(String, Option<PlayerId>)> = self
            .answers
            .iter()
            .map(|(player, answer)| (answer.clone(), Some(player.clone())))
            .collect();
        mixed.push((self.question().answer.clone(), None));
        mixed.shuffle(&mut self.rng);
        self.choices = ('A'..='Z')
            .zip(mixed)
            .map(|(letter, (text, author))| Choice {
                id: letter.to_string(),
                text,
                author,
            })
            .collect();
        self.phase = Phase::Guessing;
    }

    /// Richtig getippt: +1. Jeder, der auf die eigene Erfindung hereinfällt: +1 für den Erfinder.
    fn reveal(&mut self) {
        for (guesser, choice_id) in &self.guesses {
            if let Some(choice) = self.choices.iter().find(|c| &c.id == choice_id) {
                let winner = choice.author.as_ref().unwrap_or(guesser);
                *self.gained.entry(winner.clone()).or_insert(0) += 1;
            }
        }
        for (player, points) in &self.gained {
            *self.scores.entry(player.clone()).or_insert(0) += points;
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

    pub(super) fn view_for(&self, player: &PlayerId) -> NobodyIsPerfectView {
        let revealed = matches!(self.phase, Phase::Reveal | Phase::Result);
        let choices = if self.phase == Phase::Writing {
            Vec::new()
        } else {
            self.choices
                .iter()
                .map(|c| NobodyIsPerfectChoice {
                    id: c.id.clone(),
                    text: c.text.clone(),
                })
                .collect()
        };
        let reveal = if revealed {
            self.choices.iter().map(|c| self.reveal_of(c)).collect()
        } else {
            Vec::new()
        };
        NobodyIsPerfectView {
            question_number: self.round(),
            question_count: self.questions.len(),
            question: self.question().question.clone(),
            answer: revealed.then(|| self.question().answer.clone()),
            participant_ids: self.participants.clone(),
            answered_ids: self.answers.keys().cloned().collect(),
            your_answer: self.answers.get(player).cloned(),
            choices,
            your_choice_id: self
                .choices
                .iter()
                .find(|c| c.author.as_ref() == Some(player))
                .map(|c| c.id.clone()),
            guessed_ids: self.guesses.keys().cloned().collect(),
            your_guess: self.guesses.get(player).cloned(),
            reveal,
            scores: self
                .participants
                .iter()
                .map(|id| NobodyIsPerfectScore {
                    player_id: id.clone(),
                    score: self.score(id),
                    gained: self.gained.get(id).copied().unwrap_or(0),
                })
                .collect(),
        }
    }

    fn reveal_of(&self, choice: &Choice) -> NobodyIsPerfectReveal {
        NobodyIsPerfectReveal {
            id: choice.id.clone(),
            text: choice.text.clone(),
            correct: choice.author.is_none(),
            author_id: choice.author.clone(),
            guesser_ids: self
                .guesses
                .iter()
                .filter(|(_, guessed)| **guessed == choice.id)
                .map(|(player, _)| player.clone())
                .collect(),
        }
    }

    fn require_phase(&self, expected: Phase, message: &'static str) -> GameResult {
        if self.phase != expected {
            return Err(GameError::new(message));
        }
        Ok(())
    }

    fn require_participant(&self, player: &PlayerId) -> GameResult {
        if !self.participants.contains(player) {
            return Err(GameError::new("error.notInRound"));
        }
        Ok(())
    }
}
