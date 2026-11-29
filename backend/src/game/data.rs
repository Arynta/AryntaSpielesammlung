//! Spieldaten (Wörter, Rollen), die Backend und App gemeinsam nutzen. Jede Datei gibt es auf Deutsch
//! (`games/name.json`) und auf Englisch (`games/name-en.json`). Sie sind fest in das Programm eingebaut.

use serde::de::DeserializeOwned;

use crate::i18n::Language;

#[derive(Debug)]
pub(super) struct PerLanguage<T> {
    de: T,
    en: T,
}

impl<T: DeserializeOwned> PerLanguage<T> {
    pub(super) fn parse(german: &str, english: &str) -> Self {
        let read = |json| serde_json::from_str(json).expect("eingebaute Spieldaten sind gültiges JSON");
        Self {
            de: read(german),
            en: read(english),
        }
    }

    pub(super) fn get(&self, language: Language) -> &T {
        match language {
            Language::De => &self.de,
            Language::En => &self.en,
        }
    }
}

/// Liest beide Sprachfassungen von `games/<name>.json` beim ersten Zugriff.
macro_rules! game_data {
    ($name:literal) => {
        std::sync::LazyLock::new(|| {
            $crate::game::data::PerLanguage::parse(
                include_str!(concat!("../../games/", $name, ".json")),
                include_str!(concat!("../../games/", $name, "-en.json")),
            )
        })
    };
}
pub(super) use game_data;
