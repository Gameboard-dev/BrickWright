//! The program's words: labels, help and notes, read from the language
//! file `languages/en.json`. Another language is another file there with
//! the same keys.
//!
//! The settings tables in the core say what each setting is; this says what
//! it is called. A test holds the two together: every form and setting of
//! the tables has its words here.

use brickwright_core::form::Note;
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

/// The words at a path of keys, or the path itself if there are none, so
/// that a missing word shows in the panel and not as a blank.
fn at(path: &[&str]) -> String {
    let found = path.iter().try_fold(text(), |value, key| value.get(key));
    found.and_then(Value::as_str).map_or_else(|| path.join("."), String::from)
}

/// A form's name, as "Cube".
pub fn form_name(form: &str) -> String {
    at(&["forms", form, "name"])
}

pub fn form_help(form: &str) -> String {
    at(&["forms", form, "help"])
}

/// One of a setting's words: its `label`, `unit` or `help`.
pub fn setting(form: &str, key: &str, what: &str) -> String {
    at(&["forms", form, "settings", key, what])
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

/// What the cube of faces says, by key.
pub fn turning(key: &str) -> String {
    at(&["turning", key])
}

/// The console's words, by key: what a command does, or why a line was
/// not carried out.
pub fn console(key: &str) -> String {
    at(&["console", key])
}

/// A note in words, its numbers filled in.
pub fn note(note: &Note) -> String {
    let filled = |text: String, (name, value): &(&str, i64)| {
        text.replace(&format!("{{{name}}}"), &value.to_string())
    };
    note.values.iter().fold(at(&["notes", note.key]), filled)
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

    #[test]
    fn a_note_says_the_issue_and_which_setting_to_change() {
        let said =
            note(&Note { key: "arch.pointed_low", values: vec![("asked", 9), ("least", 20)] });
        assert!(said.contains("Rise 9") && said.contains("to 20 or more"), "{said}");
        assert!(!said.contains('{'), "every number is filled in: {said}");
        // A note with no words shows its key, not nothing.
        assert_eq!(note(&Note { key: "no.such", values: vec![] }), "notes.no.such");
    }
}
