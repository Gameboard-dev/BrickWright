//! The program's words: labels, help and notes, read from the language
//! file `languages/en.json`. Another language is another file there with
//! the same keys.
//!
//! The settings tables in the core say what each setting is; this says what
//! it is called. A test holds the two together: every form and setting of
//! the tables has its words here.

use serde_json::Value;
use std::sync::OnceLock;

fn text() -> &'static Value {
    // Read once. It is part of the program, so it cannot be missing or
    // hostile; a test checks that it parses and is complete.
    static TEXT: OnceLock<Value> = OnceLock::new();
    TEXT.get_or_init(|| {
        serde_json::from_str(include_str!("../languages/en.json")).expect("en.json parses")
    })
}

/// The words at a path of keys, if there are any.
fn found(path: &[&str]) -> Option<String> {
    let found = path.iter().try_fold(text(), |value, key| value.get(key));
    found.and_then(Value::as_str).map(String::from)
}

/// The words at a path of keys, or the path itself if there are none, so
/// that a missing word shows in the panel and not as a blank.
fn at(path: &[&str]) -> String {
    found(path).unwrap_or_else(|| path.join("."))
}

/// A form's name, as "Cube".
pub fn form_name(form: &str) -> String {
    at(&["forms", form, "name"])
}

pub fn form_help(form: &str) -> String {
    at(&["forms", form, "help"])
}

/// One of a setting's words: its `label`, `unit` or `help`. A setting
/// that several forms have alike, as each has its cuts, has its words
/// once, under `settings`, unless a form has its own. A form by another
/// name, as a torus is a circle, says whose words it has under `like`.
///
/// Settings numbered alike, as the cuts are, `cut_1_x_from` and on, have
/// their words once, under the key with `n` for the number, and the
/// number put for `{n}` in them.
pub fn setting(form: &str, key: &str, what: &str) -> String {
    let like = found(&["forms", form, "like"]).unwrap_or_else(|| form.into());
    let own = found(&["forms", &like, "settings", key, what]);
    own.or_else(|| found(&["settings", key, what])).unwrap_or_else(|| {
        let number = key.split('_').find(|part| part.parse::<u32>().is_ok());
        let numbered = number.map(|n| key.replacen(&format!("_{n}_"), "_n_", 1));
        let words = numbered.and_then(|general| found(&["settings", &general, what]));
        match (words, number) {
            (Some(words), Some(n)) => words.replace("{n}", n),
            _ => at(&["settings", key, what]),
        }
    })
}

/// The name of one of the words a setting chooses among, where it has
/// one: otherwise the word itself, which is what saves and MCP call it.
pub fn choice(form: &str, key: &str, word: &str) -> String {
    let named = |path: &[&str]| found(path);
    named(&["forms", form, "settings", key, "choices", word])
        .or_else(|| named(&["settings", key, "choices", word]))
        .unwrap_or_else(|| word.into())
}

/// A notice's words, by key (see [`crate::notices`]).
pub fn notice(key: &str) -> String {
    at(&["notices", key])
}

/// One of a graphics setting's words, by its key and what: `name`, `help`
/// and its own (see [`crate::graphics`]).
pub fn graphics(key: &str, what: &str) -> String {
    at(&["graphics", key, what])
}

/// The panel's own help, by key.
pub fn panel(key: &str) -> String {
    at(&["panel", key])
}

/// One of a control's words: its `name`, its `help`, or for what the mouse
/// does, `how` it is done.
pub fn control(key: &str, what: &str) -> String {
    at(&["controls", key, what])
}

/// One of the words of a material's slider, by what the game's intensity
/// is called for it: its `label` or its `help`.
pub fn material(key: &str, what: &str) -> String {
    at(&["materials", key, what])
}

/// What the MCP tools answer with, by key.
pub fn mcp(key: &str) -> String {
    at(&["mcp", key])
}

/// What the cube of faces says, by key.
pub fn turning(key: &str) -> String {
    at(&["turning", key])
}

/// The console's words, by key: what a command does, or why a line was
/// not carried out.
pub fn console(key: &str) -> String {
    at(&["console", key])
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::form::Form;

    #[test]
    fn every_form_and_setting_has_its_words() {
        for key in Form::KEYS {
            let form = Form::new(key).unwrap();
            assert!(!form_name(key).contains('.'), "{key} has no name");
            assert!(form_help(key).len() > 20, "{key} has no help");
            for setting in form.settings() {
                // A setting the panel does not show needs no label, only
                // its help, which the MCP tools give.
                let unseen = matches!(setting.kind, brickwright_core::form::Kind::Unseen { .. });
                for what in ["label", "help"].into_iter().skip(unseen as usize) {
                    let words = super::setting(key, setting.key, what);
                    assert!(!words.starts_with("forms."), "{key}.{} has no {what}", setting.key);
                }
                // Sizes and distances are in microbricks, never studs.
                assert!(!super::setting(key, setting.key, "help").to_lowercase().contains("stud"));
            }
        }
    }
}
