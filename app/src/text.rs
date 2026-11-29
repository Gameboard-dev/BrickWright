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

/// Every string of the language file with its path of keys, as
/// `en.panel.close`: for the tests that check all the words.
#[cfg(test)]
pub(crate) fn each_string(mut each: impl FnMut(&str, &str)) {
    fn walk(value: &Value, path: &str, each: &mut dyn FnMut(&str, &str)) {
        match value {
            Value::Object(map) => {
                map.iter().for_each(|(key, value)| walk(value, &format!("{path}.{key}"), each))
            }
            Value::String(words) => each(path, words),
            _ => {}
        }
    }
    walk(text(), "en", &mut each);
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

/// A message's words, by its section and key, with each `{name}` in them
/// put in for the value given for that name:
///
/// ```ignore
/// text::words!("mcp", "removed", id = 4) // "Removed form 4."
/// ```
///
/// Every message with values to put in is made with this one macro, so that
/// a test can find each use in the source and check that the message exists
/// and names exactly the values it is given (see the tests below). A value
/// is anything that can be written as text; a number to a precision is
/// written first, as `format!("{ms:.1}")`.
macro_rules! words {
    ($section:literal, $key:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::text::filled(
            &[$section, $key],
            &[$((stringify!($name), &$value as &dyn std::fmt::Display)),*],
        )
    };
}
pub(crate) use words;

/// The words at a path of keys with each `{name}` in them put in for its
/// value (see [`words`]). The words are read in one pass, so a value that
/// itself holds braces, as a file's name may, is put in as it is.
pub fn filled(path: &[&str], values: &[(&str, &dyn std::fmt::Display)]) -> String {
    use std::fmt::Write;
    let words = at(path);
    let mut out = String::with_capacity(words.len());
    let mut rest = words.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').and_then(|close| {
            let value = values.iter().find(|(name, _)| *name == &after[..close]);
            value.map(|(_, value)| (close, value))
        });
        match named {
            Some((close, value)) => {
                // Writing to a String cannot fail.
                let _ = write!(out, "{value}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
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

    /// The `{name}`s in some words.
    fn placeholders(words: &str) -> std::collections::BTreeSet<&str> {
        let named = |name: &&str| {
            !name.is_empty() && name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
        };
        words
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}'))
            .map(|(name, _)| name)
            .filter(named)
            .collect()
    }

    /// The arguments of a macro or function call, from just after its
    /// opening bracket: split at its own commas, up to its closing bracket.
    fn arguments(code: &str) -> Vec<String> {
        let (mut parts, mut part, mut depth, mut quoted, mut escaped) =
            (Vec::new(), String::new(), 0, false, false);
        for c in code.chars() {
            match (quoted, c) {
                (true, '\\') if !escaped => escaped = true,
                (true, '"') if !escaped => quoted = false,
                (true, _) => escaped = false,
                (false, '"') => quoted = true,
                (false, '(' | '[' | '{') => depth += 1,
                (false, ')') if depth == 0 => break,
                (false, ')' | ']' | '}') => depth -= 1,
                (false, ',') if depth == 0 => {
                    parts.push(std::mem::take(&mut part).trim().to_string());
                    continue;
                }
                _ => {}
            }
            part.push(c);
        }
        parts.push(part.trim().to_string());
        parts.retain(|part| !part.is_empty());
        parts
    }

    /// The code of every `.rs` file under a folder, without its comment
    /// lines, by its path.
    fn sources(folder: &std::path::Path) -> Vec<(String, String)> {
        let files = crate::files_under(folder).into_iter();
        let rust = files.filter(|path| path.extension().is_some_and(|e| e == "rs"));
        rust.map(|path| {
            let code = std::fs::read_to_string(&path).unwrap();
            let lines = code.lines().filter(|line| !line.trim_start().starts_with("//"));
            (path.display().to_string(), lines.collect::<Vec<_>>().join("\n"))
        })
        .collect()
    }

    /// Every message the code asks for by name is in the language file, and
    /// one made with [`words`] names in `{braces}` exactly the values it is
    /// given: a value given and not named would be lost, and a name with no
    /// value would show as it is.
    #[test]
    fn every_message_the_code_names_is_there_with_its_values() {
        let files = sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        let unquoted = |part: &str| part.strip_prefix('"')?.strip_suffix('"').map(String::from);
        let mut checked = 0;
        for (file, code) in &files {
            for (at, _) in code.match_indices("words!(") {
                let parts = arguments(&code[at + "words!(".len()..]);
                // A key worked out as the program runs is not checked, nor
                // is this test's own search for the macro.
                let (Some(section), Some(key)) = (
                    parts.first().and_then(|p| unquoted(p)),
                    parts.get(1).and_then(|p| unquoted(p)),
                ) else {
                    continue;
                };
                let words = found(&[&section, &key]);
                let words =
                    words.unwrap_or_else(|| panic!("{file}: {section}.{key} is not in en.json"));
                let given: std::collections::BTreeSet<&str> =
                    parts[2..].iter().map(|part| part.split('=').next().unwrap().trim()).collect();
                assert_eq!(placeholders(&words), given, "{file}: {section}.{key}");
                checked += 1;
            }
            let plain = [
                ("console", "console"),
                ("panel", "panel"),
                ("mcp", "mcp"),
                ("turning", "turning"),
                ("notice", "notices"),
            ];
            for (function, section) in plain {
                let call = format!("text::{function}(\"");
                for (at, _) in code.match_indices(&call) {
                    let key = code[at + call.len()..].split('"').next().unwrap();
                    let words = found(&[section, key]);
                    let words = words
                        .unwrap_or_else(|| panic!("{file}: {section}.{key} is not in en.json"));
                    assert!(
                        placeholders(&words).is_empty(),
                        "{file}: {section}.{key} has values to put in"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "only {checked} messages were found: is the search right?");
    }

    /// A value is put in as it is, even one that looks like a name, and a
    /// missing message shows as its path.
    #[test]
    fn values_are_put_in_as_they_are() {
        let values: [(&str, &dyn std::fmt::Display); 4] =
            [("setting", &"{why}"), ("asked", &1), ("built", &2), ("why", &"held")];
        let said = filled(&["mcp", "settled"], &values);
        assert_eq!(said.matches("{why}").count(), 1, "{said}");
        assert!(placeholders(&said).len() == 1 && said.ends_with("held"), "{said}");
        assert_eq!(filled(&["no", "such"], &[]), "no.such");
    }
}
