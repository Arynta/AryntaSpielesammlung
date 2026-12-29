//! Bereinigt Eingaben von Spielern.

use std::sync::LazyLock;

use regex::Regex;

use crate::error::{GameError, GameResult};
use crate::i18n::Text;

use super::{MAX_NAME_LENGTH, MAX_WORD_LENGTH};

/// Steuerzeichen und unsichtbare Zeichen, außer gewöhnlichem Leerraum. Die einzeln genannten gelten in Unicode
/// als Buchstabe oder Symbol, sind aber leer: Füllzeichen, leere Braille-Zelle und Varianten-Auswahl.
static INVISIBLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"[[\p{Cc}\p{Cf}\p{Co}\p{Cn}]--[\t\n\x0B\x0C\r]]",
        r"|[\x{034F}\x{115F}\x{1160}\x{17B4}\x{17B5}\x{180B}-\x{180F}\x{2800}\x{3164}\x{FFA0}]",
        r"|[\x{FE00}-\x{FE0F}\x{E0100}-\x{E01EF}]",
    ))
    .expect("fester Ausdruck ist gültig")
});
static SPACES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\t\n\x0B\x0C\r\p{Z}]+").expect("fester Ausdruck ist gültig"));

/// Entfernt unsichtbare Zeichen (z. B. Zero-Width-Space, Schreibrichtungs-Umkehr), damit sich niemand
/// mit „Anna“ plus unsichtbarem Zeichen als Anna ausgeben kann. Jeder Leerraum wird ein Leerzeichen.
pub(super) fn normalize(raw: &str) -> String {
    let visible = INVISIBLE.replace_all(raw, "");
    SPACES.replace_all(&visible, " ").trim().to_owned()
}

/// Länge in UTF-16-Einheiten, so zählt auch das Eingabefeld der App.
pub(super) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(super) fn clean_name(raw: &str) -> GameResult<String> {
    let name = normalize(raw);
    if name.is_empty() {
        return Err(GameError::new("error.name.empty"));
    }
    if length(&name) > MAX_NAME_LENGTH {
        return Err(Text::new("error.name.tooLong").arg(MAX_NAME_LENGTH).into());
    }
    Ok(name)
}

/// Leeres Wort → `None`, also eingebaute Liste.
pub(super) fn clean_word(raw: &str) -> GameResult<Option<String>> {
    let word = normalize(raw);
    if length(&word) > MAX_WORD_LENGTH {
        return Err(Text::new("error.impostor.wordTooLong").arg(MAX_WORD_LENGTH).into());
    }
    Ok((!word.is_empty()).then_some(word))
}
