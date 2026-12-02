//! The program's words: labels, help and notes, read from the chosen
//! language's file, `languages/<code>.json`, and from English's where it
//! lacks one (see [`crate::language`]).
//!
//! The settings tables in the core say what each setting is; this says what
//! it is called. A test holds the two together: every form and setting of
//! the tables has its words here.

use crate::language::{chosen, english};
use serde_json::Value;

/// Every string of the language file with its path of keys, as
/// `en.panel.close`: for the tests that check all the words.
#[cfg(test)]
pub(crate) fn each_string(mut each: impl FnMut(&str, &str)) {
    fn walk(value: &Value, path: &str, each: &mut dyn FnMut(&str, &str)) {
        match value {
            Value::Object(map) => map.iter().for_each(|(key, value)| walk(value, &format!("{path}.{key}"), each)),
            Value::String(words) => each(path, words),
            _ => {},
        }
    }
    walk(english().words(), "en", &mut each);
}

/// The words at a path of keys, if there are any.
fn found(path: &[&str]) -> Option<String> {
    let at = |words: &'static Value| path.iter().try_fold(words, |value, key| value.get(key)).and_then(Value::as_str);
    at(chosen().words()).or_else(|| at(english().words())).map(String::from)
}

/// The words at a path of keys, or the path itself if there are none, so
/// that a missing word shows in the panel and not as a blank.
fn at(path: &[&str]) -> String {
    found(path).unwrap_or_else(|| path.join("."))
}

/// A folder of the help's pages as its outline names it, as "Editor".
pub fn help_folder(folder: &str) -> String {
    at(&["help_folders", folder])
}

/// The words for the panel's Language list.
pub fn language(what: &str) -> String {
    at(&["language", what])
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
            (Some(words), Some(n)) => brickwright_core::fill::fill(&words, &[("n", &n)]),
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

/// A notice's words, by key (see [`crate::panel::notices`]).
pub fn notice(key: &str) -> String {
    at(&["notices", key])
}

/// One of a graphics setting's words, by its key and what: its `name` and
/// its own (see [`crate::menus::graphics`]).
pub fn graphics(key: &str, what: &str) -> String {
    at(&["graphics", key, what])
}

/// The panel's own help, by key.
pub fn panel(key: &str) -> String {
    at(&["panel", key])
}

/// One of a control's words: its `name`, or for what the mouse does, `how`
/// it is done.
pub fn control(key: &str, what: &str) -> String {
    at(&["controls", key, what])
}

/// One of the words of a material's slider, by what the game's intensity
/// is called for it: its `label`.
pub fn material(key: &str, what: &str) -> String {
    at(&["materials", key, what])
}

/// A material's name as the panel shows it, by the game's own name for
/// it: `BMC_TranslucentPlastic` is "Translucent Plastic".
pub fn material_name(game: &str) -> String {
    at(&["material_names", game])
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
/// value (see [`words`] and [`brickwright_core::fill::fill`]).
pub fn filled(path: &[&str], values: &[(&str, &dyn std::fmt::Display)]) -> String {
    brickwright_core::fill::fill(&at(path), values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::fill::placeholders;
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

    /// The arguments of a macro or function call, from just after its
    /// opening bracket: split at its own commas, up to its closing bracket.
    fn arguments(code: &str) -> Vec<String> {
        let (mut parts, mut part, mut depth, mut quoted, mut escaped) = (Vec::new(), String::new(), 0, false, false);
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
                },
                _ => {},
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
                let (Some(section), Some(key)) =
                    (parts.first().and_then(|p| unquoted(p)), parts.get(1).and_then(|p| unquoted(p)))
                else {
                    continue;
                };
                let words = found(&[&section, &key]);
                let words = words.unwrap_or_else(|| panic!("{file}: {section}.{key} is not in en.json"));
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
                    let words = words.unwrap_or_else(|| panic!("{file}: {section}.{key} is not in en.json"));
                    assert!(placeholders(&words).is_empty(), "{file}: {section}.{key} has values to put in");
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "only {checked} messages were found: is the search right?");
    }

    /// The calls that put words on the screen: egui's, and the editor's own
    /// in [`crate::ui`]. A word written straight into one of these, as
    /// `ui.label("Grids")`, is out of a translation's reach.
    const SHOWN: &[&str] = &[
        "label(",
        "selectable_label(",
        "button(",
        "small_button(",
        "Checkbox::new(",
        "strong(",
        "small(",
        "heading(",
        "monospace(",
        "hint_text(",
        "checkbox(",
        "toggle_value(",
        "selectable_value(",
        "selected_text(",
        "on_hover_text(",
        "RichText::new(",
        "Label::new(",
        "Button::new(",
        "Button::selectable(",
        "CollapsingHeader::new(",
        "Window::new(",
        "with_title(",
        "painter.text(",
        "painter().text(",
        "ui::bold_button(",
        "ui::tool(",
        "ui::tool_noted(",
        "ui::choice(",
        "ui::window(",
        "ui::window_title(",
        "ui::axes(",
        "ui::thumb(",
        "ui::hint(",
        "ui::note(",
    ];

    /// The words written straight into a call of [`SHOWN`] that are not
    /// words of any language, by the file and the words. Each says why.
    const NOT_WORDS: &[(&str, &str)] = &[
        // The program's name, a proper name, the same in every language:
        // the panel's heading and the window's title.
        ("panel/mod.rs", "Brickwright"),
        ("run/window.rs", "Brickwright"),
        // The help window's id: it has no title bar, and its title is
        // drawn from `panel.help_title`.
        ("menus/help.rs", "help"),
        // The letter in the circle of a ⓘ, drawn as a sign: fonts differ
        // in whether they have ⓘ itself.
        ("ui/mod.rs", "i"),
    ];

    /// Whether a piece of code is a string literal, or a `format!` whose
    /// pattern is one, with a letter in it outside its `{names}` and its
    /// escapes, as `\n`; or a choice between such literals. Returns the
    /// words.
    fn written_words(code: &str) -> Option<String> {
        let code = code.trim().trim_start_matches('&');
        let literal = if let Some(rest) = code.strip_prefix("format!(") {
            arguments(rest).into_iter().next()?
        } else if code.starts_with("if ") || code.starts_with("match ") {
            // Each literal of the choice, as `if level { "level" } else { .. }`.
            return code.split('"').skip(1).step_by(2).find(|words| has_letter(words)).map(String::from);
        } else {
            code.to_string()
        };
        let words = literal.strip_prefix('"')?.strip_suffix('"')?;
        has_letter(words).then(|| words.to_string())
    }

    /// Whether words have a letter outside their `{names}` and escapes.
    fn has_letter(words: &str) -> bool {
        let (mut braced, mut escaped) = (false, false);
        words.chars().any(|c| {
            let letter = !braced && !escaped && c.is_alphabetic();
            match c {
                '{' => braced = true,
                '}' => braced = false,
                '\\' if !escaped => {
                    escaped = true;
                    return false;
                },
                _ => {},
            }
            escaped = false;
            letter
        })
    }

    /// No word the user sees is written in the code, where a translation
    /// can't reach it: every one comes from the language file. Tests are
    /// left out, as is anything in [`NOT_WORDS`].
    #[test]
    fn no_word_the_user_sees_is_written_in_the_code() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut calls = 0;
        for (file, code) in sources(&src) {
            let name = file.replace('\\', "/");
            let name = name.rsplit_once("/src/").map_or(name.as_str(), |(_, name)| name).to_string();
            if name.ends_with("tests.rs") {
                continue;
            }
            let code = code.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            for call in SHOWN {
                for (at, _) in code.match_indices(call) {
                    // A call's name, not the end of a longer one's, as
                    // `fn small(` or `written_small(` are not.
                    let before = code[..at].chars().next_back().unwrap_or(' ');
                    if call.chars().next().is_some_and(char::is_alphabetic)
                        && (before.is_alphanumeric() || before == '_' || code[..at].ends_with("fn "))
                    {
                        continue;
                    }
                    calls += 1;
                    for argument in arguments(&code[at + call.len()..]) {
                        let Some(words) = written_words(&argument) else { continue };
                        if !NOT_WORDS.contains(&(name.as_str(), words.as_str())) {
                            found.push(format!("{name}: {call}{argument}"));
                        }
                    }
                }
            }
        }
        assert!(calls > 100, "only {calls} calls were found: is the search right?");
        assert!(found.is_empty(), "words written in the code, not in languages/en.json:\n{}", found.join("\n"));
    }

    /// Every word the window shows is short: names, and messages of a
    /// sentence or two. Players read none of 1.0.0's long ones. Measured
    /// without the values put in, which are names and numbers; the log's
    /// and the terminal's words, and the MCP server's, are left out, as
    /// are the forms' and settings' help, which only the MCP server sends.
    #[test]
    fn every_word_the_window_shows_is_short() {
        const MOST: usize = 100;
        let shown = ["panel", "notices", "console", "controls", "graphics", "turning", "materials", "editor", "export"];
        let card = ["en.card.out_of_memory", "en.card.reopened"];
        let mut checked = 0;
        each_string(|path, words| {
            let section = path.split('.').nth(1).unwrap_or_default();
            if !shown.contains(&section) && !card.contains(&path) {
                return;
            }
            let names: usize = placeholders(words).iter().map(|name| name.len() + 2).sum();
            let length = words.chars().count() - names;
            assert!(length <= MOST, "{path} is {length} characters: {words}");
            checked += 1;
        });
        assert!(checked > 200, "only {checked} were checked: is the search right?");
    }

    /// The panel and the menus show names alone: nothing shows words when
    /// the pointer rests on it, since players read none of them. What a
    /// control does is on its ⓘ's page of the help.
    #[test]
    fn nothing_shows_words_on_hover() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let hover = ["on_hover_text", "on_hover_ui", "on_disabled_hover_text", "on_disabled_hover_ui"];
        for (file, code) in sources(&src) {
            let code = code.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            for call in hover {
                assert!(!code.contains(&format!(".{call}(")), "{file}: {call}");
            }
        }
    }

    /// The search finds words however they are written into a call, and
    /// passes over what has no letter.
    #[test]
    fn words_are_found_however_they_are_written() {
        for code in [r#""Grids""#, r#"&"Add""#, r#"format!("Grid {}", id)"#, r#"if on { "level" } else { "turned" }"#] {
            assert!(written_words(code).is_some(), "{code}");
        }
        for code in [r#""""#, r#""×""#, r#"format!("{name} {id}")"#, r#"format!("{a}\n\n{b}")"#, "text::panel(\"add\")"]
        {
            assert_eq!(written_words(code), None, "{code}");
        }
    }

    /// A message missing from the words shows as its path, so that a
    /// fault in the words is seen, not a blank. That values are put in as
    /// they are is `brickwright_core::fill`'s test.
    #[test]
    fn a_missing_message_shows_as_its_path() {
        assert_eq!(filled(&["no", "such"], &[]), "no.such");
    }
}
