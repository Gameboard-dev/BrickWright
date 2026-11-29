//! The languages the program speaks, and the one chosen.
//!
//! A language is its words, `languages/<code>.json`, with the keys of
//! English's, and its help pages: English's are in `help/`, and another
//! language's in `help/<code>/` with the same file names. Both are built
//! into the program from [`LANGUAGES`], so a language is added with its
//! files and one row there. Where a language lacks a word or a page,
//! English's is shown, so nothing is ever blank; the tests hold every
//! language to English's keys, `{name}`s and headings (see [`differences`]).
//!
//! The language is chosen with the panel's Language list and kept as the
//! controls are, in `language.json` on a computer and in the browser's
//! storage on the web page (see [`crate::places::Kept`]).

use crate::places::{Kept, Place};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// A language the program speaks.
pub struct Language {
    /// Its code, as BCP 47 writes it, such as `en`, `fr` or `pt-BR`: the
    /// name of its words file and of its help pages' folder.
    /// https://www.rfc-editor.org/info/bcp47
    pub code: &'static str,
    /// Its name in itself, as the Language list shows it: "English",
    /// "Français".
    pub name: &'static str,
    /// The text of its words file.
    words: &'static str,
    /// Its help pages, each by its path as English's are listed in
    /// [`crate::menus::help::NOTES`], with its words. A page it lacks is
    /// shown in English.
    pub pages: &'static [(&'static str, &'static str)],
}

/// Every language, English first: English is what every other is held to,
/// and what is shown where another lacks a word or a page.
pub const LANGUAGES: &[Language] = &[Language {
    code: "en",
    name: "English",
    words: include_str!("../languages/en.json"),
    pages: crate::menus::help::NOTES,
}];

/// The place in [`LANGUAGES`] of the language chosen. One for the whole
/// program, as the words it shows are; the tests never change it.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// The language the program speaks now.
pub fn chosen() -> &'static Language {
    LANGUAGES.get(CHOSEN.load(Ordering::Relaxed)).unwrap_or(&LANGUAGES[0])
}

/// English, which every other language is held to.
pub fn english() -> &'static Language {
    &LANGUAGES[0]
}

impl Language {
    /// Its words, read once. They are part of the program, so they cannot
    /// be missing or hostile; a test checks that each language's parse.
    pub fn words(&self) -> &'static Value {
        static PARSED: [OnceLock<Value>; LANGUAGES.len()] = [const { OnceLock::new() }; LANGUAGES.len()];
        let at = LANGUAGES.iter().position(|language| std::ptr::eq(language, self)).unwrap_or(0);
        PARSED[at].get_or_init(|| serde_json::from_str(self.words).expect("a language's words parse"))
    }

    /// Its help page at `path`, if it has one.
    pub fn page(&self, path: &str) -> Option<&'static str> {
        self.pages.iter().find(|(name, _)| *name == path).map(|(_, words)| *words)
    }
}

/// The language chosen, and where the choice is kept.
#[derive(Default)]
pub struct Choice {
    /// Where the choice is kept. `None` keeps it only while the program
    /// runs: hidden mode, tests, and a browser that keeps nothing.
    file: Option<Place>,
}

impl Choice {
    /// The language as the user left it, English if they chose none, and
    /// kept where it was from now on. A choice that can't be read leaves
    /// English, and the log says why.
    pub fn load() -> Choice {
        let mut choice = Choice::default();
        choice.file = crate::places::load(&mut choice);
        choice
    }

    /// Speaks `language`, the place of one in [`LANGUAGES`], and keeps the
    /// choice. One that isn't there changes nothing.
    pub fn choose(&mut self, language: usize) {
        if language < LANGUAGES.len() {
            CHOSEN.store(language, Ordering::Relaxed);
            if let Some(file) = &self.file {
                crate::places::keep(self, file);
            }
        }
    }
}

impl Kept for Choice {
    const FILE: &'static str = "language.json";
    /// One short line.
    const MOST_BYTES: u64 = 1 << 10;

    fn take(&mut self, text: &str) -> Result<(), String> {
        let value: Value = serde_json::from_str(text).map_err(|e| crate::text::words!("files", "not_json", why = e))?;
        let the_file = crate::text::words!("files", "the_file");
        let object = crate::editor::saves::keys(&value, &the_file, &["language"])?;
        let code = object.get("language").and_then(Value::as_str);
        let known: Vec<&str> = LANGUAGES.iter().map(|language| language.code).collect();
        let at = code
            .and_then(|code| known.iter().position(|known| *known == code))
            .ok_or_else(|| crate::text::words!("files", "not_a_language", known = known.join(", ")))?;
        CHOSEN.store(at, Ordering::Relaxed);
        Ok(())
    }

    fn to_json(&self) -> Value {
        serde_json::json!({ "language": chosen().code })
    }

    fn unused(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String {
        crate::text::words!("files", "language_unused", file = file, why = why)
    }

    fn unwritten(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String {
        crate::text::words!("files", "language_unwritten", file = file, why = why)
    }
}

/// How a language's words and pages differ from English's, as sentences
/// for a test to show: a key English lacks or has that it lacks, a
/// sentence whose braces name other things, a help page English lacks, and
/// a page whose headings are not English's in number, level and order. A
/// ⓘ names a heading as English writes it and finds the translated one in
/// the same place, so the headings must line up.
pub fn differences(language: &Language) -> Vec<String> {
    let mut found = Vec::new();
    compare(english().words(), language.words(), "", &mut found);
    for (path, words) in language.pages {
        let Some(english) = english().page(path) else {
            found.push(format!("the page {path} is not one of English's"));
            continue;
        };
        let levels = |words: &str| crate::menus::help::headings(words).map(|(level, _)| level).collect::<Vec<_>>();
        if levels(english) != levels(words) {
            found.push(format!("the page {path} has other headings than English's"));
        }
    }
    found
}

/// The differences between English's words and another's, under `path`.
fn compare(english: &Value, other: &Value, path: &str, found: &mut Vec<String>) {
    match (english, other) {
        (Value::Object(english), Value::Object(other)) => {
            for (key, value) in english {
                match other.get(key) {
                    Some(theirs) => compare(value, theirs, &format!("{path}.{key}"), found),
                    None => found.push(format!("{path}.{key} is missing")),
                }
            }
            for key in other.keys().filter(|key| !english.contains_key(*key)) {
                found.push(format!("{path}.{key} is not one of English's keys"));
            }
        },
        (Value::String(english), Value::String(other)) => {
            if braces(english) != braces(other) {
                found.push(format!("{path} does not keep English's {{names}}"));
            }
        },
        _ if std::mem::discriminant(english) != std::mem::discriminant(other) => {
            found.push(format!("{path} is not of English's kind"));
        },
        _ => {},
    }
}

/// What a sentence names in braces, `{name}` and `{key:rings}`, sorted:
/// the program fills these in, so a translation keeps every one.
fn braces(words: &str) -> Vec<&str> {
    let mut names: Vec<&str> =
        words.split('{').skip(1).filter_map(|part| part.split_once('}').map(|(name, _)| name)).collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// English comes first, every code and name is its own, and every
    /// language matches English, which a test can only show of English
    /// until another is added.
    #[test]
    fn every_language_matches_english() {
        assert_eq!(LANGUAGES[0].code, "en");
        for (at, language) in LANGUAGES.iter().enumerate() {
            assert!(!language.name.is_empty());
            assert!(LANGUAGES[..at].iter().all(|other| other.code != language.code && other.name != language.name));
            assert_eq!(differences(language), Vec::<String>::new(), "{}", language.code);
        }
    }

    /// A translation that misses a key, adds one, drops a `{name}`, or
    /// turns a word into a list is told of each.
    #[test]
    fn a_faulty_translation_is_told_where() {
        let english = serde_json::json!({ "panel": { "close": "Close", "saved": "Saved {file}." }, "n": "one" });
        let other = serde_json::json!({ "panel": { "saved": "Enregistré.", "extra": "x" }, "n": ["un"] });
        let mut found = Vec::new();
        compare(&english, &other, "", &mut found);
        found.sort();
        assert_eq!(
            found,
            [
                ".n is not of English's kind",
                ".panel.close is missing",
                ".panel.extra is not one of English's keys",
                ".panel.saved does not keep English's {names}",
            ]
        );
        assert_eq!(braces("{a} and {key:rings} then {a}"), ["a", "a", "key:rings"]);
    }

    /// A kept choice is read as input from outside: only a language the
    /// program has, and nothing else in the file.
    #[test]
    fn a_kept_choice_names_a_language_the_program_has() {
        let mut choice = Choice::default();
        assert!(choice.take(r#"{"language": "en"}"#).is_ok());
        for wrong in [r#"{"language": "xx"}"#, r#"{"language": 3}"#, r#"{"language": "en", "x": 1}"#, "[", "{}"] {
            assert!(choice.take(wrong).is_err(), "{wrong}");
        }
        assert_eq!(chosen().code, "en", "a refused choice changes nothing");
        assert_eq!(choice.to_json(), serde_json::json!({ "language": "en" }));
    }
}
