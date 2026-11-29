//! Fehler, deren Text direkt beim Spieler angezeigt werden darf, in seiner Sprache.

use crate::i18n::{Language, Text};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .0.in_language(Language::De))]
pub struct GameError(Text);

impl GameError {
    pub fn new(key: &'static str) -> Self {
        Self(Text::new(key))
    }

    /// Schlüssel aus `i18n/messages*.properties`, damit das Handy gezielt reagieren kann.
    pub fn key(&self) -> &str {
        self.0.key()
    }

    pub fn message_in(&self, language: Language) -> String {
        self.0.in_language(language)
    }
}

impl From<Text> for GameError {
    fn from(text: Text) -> Self {
        Self(text)
    }
}

pub type GameResult<T = ()> = Result<T, GameError>;
