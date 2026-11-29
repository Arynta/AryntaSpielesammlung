//! Texte des Servers. Die Vorlagen stehen in `i18n/messages*.properties`, Platzhalter sind `%s` und `%d`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Sprache eines Handys. Auf der Leitung klein geschrieben (`de`, `en`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    De,
    En,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::De, Self::En];

    /// Unbekannt oder fehlend heißt Deutsch, damit ältere Handys weiter funktionieren.
    pub fn parse(raw: Option<&str>) -> Self {
        match raw {
            Some(raw) if raw.trim().eq_ignore_ascii_case("en") => Self::En,
            _ => Self::De,
        }
    }
}

type Messages = HashMap<&'static str, &'static str>;

static GERMAN: LazyLock<Messages> = LazyLock::new(|| parse_properties(include_str!("../i18n/messages.properties")));
static ENGLISH: LazyLock<Messages> = LazyLock::new(|| parse_properties(include_str!("../i18n/messages_en.properties")));

/// Nur die Teilmenge des Formats, die diese Dateien nutzen: `schlüssel=wert` und Kommentare mit `#`.
fn parse_properties(source: &'static str) -> Messages {
    source
        .lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim_end(), value.trim_start()))
        .collect()
}

fn messages(language: Language) -> &'static Messages {
    match language {
        Language::De => &GERMAN,
        Language::En => &ENGLISH,
    }
}

/// Alle Schlüssel einer Sprache, damit Tests die Vollständigkeit prüfen können.
pub fn keys(language: Language) -> impl Iterator<Item = &'static str> {
    messages(language).keys().copied()
}

/// Ein Platzhalterwert. Ein `Text` wird in derselben Sprache eingesetzt wie der Satz darum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Str(String),
    Number(usize),
    Text(Box<Text>),
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<usize> for Arg {
    fn from(value: usize) -> Self {
        Self::Number(value)
    }
}

impl From<u32> for Arg {
    fn from(value: u32) -> Self {
        Self::Number(value as usize)
    }
}

impl From<Text> for Arg {
    fn from(value: Text) -> Self {
        Self::Text(Box::new(value))
    }
}

/// Ein Text, der erst beim Empfänger in dessen Sprache fertig wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    key: Cow<'static, str>,
    args: Vec<Arg>,
}

impl Text {
    pub fn new(key: impl Into<Cow<'static, str>>) -> Self {
        Self {
            key: key.into(),
            args: Vec::new(),
        }
    }

    #[must_use]
    pub fn arg(mut self, value: impl Into<Arg>) -> Self {
        self.args.push(value.into());
        self
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// Ein unbekannter Schlüssel erscheint selbst als Text. Die Tests stellen sicher, dass keiner fehlt.
    pub fn in_language(&self, language: Language) -> String {
        let Some(template) = messages(language).get(self.key.as_ref()) else {
            return self.key.to_string();
        };
        let mut args = self.args.iter();
        let mut parts = template.split('%');
        let mut result = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let placeholder = part
                .strip_prefix(['s', 'd'])
                .and_then(|rest| Some((args.next()?, rest)));
            let Some((arg, rest)) = placeholder else {
                result.push('%');
                result.push_str(part);
                continue;
            };
            match arg {
                Arg::Str(value) => result.push_str(value),
                Arg::Number(value) => result.push_str(&value.to_string()),
                Arg::Text(text) => result.push_str(&text.in_language(language)),
            }
            result.push_str(rest);
        }
        result
    }
}
