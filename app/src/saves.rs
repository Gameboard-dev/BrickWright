//! A document as text, and saves on disk.
//!
//! A save holds the forms and nothing else: bricks are built again when it
//! is opened. It is JSON, written and read through the settings tables, so
//! a new form or setting is saved with no code here. The same text is what
//! the MCP tools give for the workspace.
//!
//! ```json
//! {"brickwright": 1, "forms": [
//!   {"id": 0, "form": "cube", "at": [0, 0, 0], "turn": [0, 0, 0, 1],
//!    "colour": "#d6d0c4ff",
//!    "settings": {"width": 17, "depth": 17, "height": 17, "wall": 0}}]}
//! ```
//!
//! A save is input from outside the program. Only the keys above are
//! accepted, each with its own type; a setting's value is held to its range;
//! and the file's size and the number of forms are bounded.

use brickwright_core::document::Document;
use brickwright_core::form::{Form, Kind};
use serde_json::{json, Map, Value};

/// The save format's number. A save with another number is refused: there
/// is no compatibility with other formats.
const FORMAT: i64 = 1;

/// The largest save read, in bytes: far more than the most forms need.
pub const MOST_BYTES: u64 = 8 << 20;

/// A setting's value as JSON: a number, a choice's word, or true and false.
fn value_out(kind: Kind, value: i64) -> Value {
    match kind {
        Kind::Whole { .. } => json!(value),
        Kind::Choice(words) => json!(words[value as usize]),
        Kind::Flag => json!(value != 0),
    }
}

/// A setting's value from JSON, or what it should have been.
pub fn value_in(kind: Kind, value: &Value) -> Result<i64, String> {
    let found = match kind {
        Kind::Whole { min, max } => value.as_i64().filter(|v| (min..=max).contains(v)),
        Kind::Choice(words) => value
            .as_str()
            .and_then(|word| words.iter().position(|w| *w == word))
            .map(|at| at as i64),
        Kind::Flag => value.as_bool().map(i64::from),
    };
    found.ok_or_else(|| match kind {
        Kind::Whole { min, max } => format!("a whole number from {min} to {max}"),
        Kind::Choice(words) => format!("one of \"{}\"", words.join("\", \"")),
        Kind::Flag => "true or false".into(),
    })
}

/// A colour as `#rrggbbaa`.
pub fn colour_out(colour: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2], colour[3])
}

/// A colour from `#rrggbb` or `#rrggbbaa`.
pub fn colour_in(text: &str) -> Option<[u8; 4]> {
    let hex = text
        .strip_prefix('#')
        .filter(|hex| hex.is_ascii() && (hex.len() == 6 || hex.len() == 8))?;
    let byte = |i: usize| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok();
    Some([byte(0)?, byte(1)?, byte(2)?, if hex.len() == 8 { byte(3)? } else { 255 }])
}

/// The document as JSON.
pub fn to_json(document: &Document) -> Value {
    let forms: Vec<Value> = document
        .forms()
        .iter()
        .map(|placed| {
            let settings: Map<String, Value> = placed
                .form
                .settings()
                .iter()
                .enumerate()
                .map(|(i, setting)| {
                    (setting.key.into(), value_out(setting.kind, placed.form.get(i)))
                })
                .collect();
            json!({
                "id": placed.id,
                "form": placed.form.key(),
                "at": placed.at,
                "turn": placed.turn,
                "colour": colour_out(placed.colour),
                "settings": settings,
            })
        })
        .collect();
    json!({ "brickwright": FORMAT, "forms": forms })
}

/// A document from a save's text, or what is wrong with the text. Forms are
/// given new ids in order; a save's own ids are for reading, not kept.
pub fn from_text(text: &str) -> Result<Document, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("it is not JSON ({e})"))?;
    let top = keys(&value, "the save", &["brickwright", "forms"])?;
    if top.get("brickwright").and_then(Value::as_i64) != Some(FORMAT) {
        return Err(format!("it is not a Brickwright save of format {FORMAT}"));
    }
    let forms = top.get("forms").and_then(Value::as_array).ok_or("it has no list of forms")?;
    let mut document = Document::default();
    for (n, entry) in forms.iter().enumerate() {
        let what = format!("form {n}");
        let entry = keys(entry, &what, &["id", "form", "at", "turn", "colour", "settings"])?;
        let key = entry.get("form").and_then(Value::as_str).unwrap_or("");
        let mut form = Form::new(key).ok_or_else(|| {
            format!("{what} is a \"{key}\", which is not a form ({})", Form::KEYS.join(", "))
        })?;
        if let Some(settings) = entry.get("settings") {
            let settings = settings
                .as_object()
                .ok_or_else(|| format!("{what}'s settings are not an object"))?;
            for (name, value) in settings {
                let index = form
                    .index(name)
                    .ok_or_else(|| format!("{what}, a {key}, has no setting \"{name}\""))?;
                let value = value_in(form.settings()[index].kind, value)
                    .map_err(|wanted| format!("{what}'s {name} should be {wanted}"))?;
                form.set(index, value);
            }
        }
        let at = match entry.get("at") {
            None => [0; 3],
            Some(at) => {
                place(at).ok_or_else(|| format!("{what}'s place should be three whole numbers"))?
            }
        };
        let colour = match entry.get("colour") {
            None => brickwright_core::form::UNPAINTED,
            Some(colour) => colour
                .as_str()
                .and_then(colour_in)
                .ok_or_else(|| format!("{what}'s colour should be written as \"#rrggbbaa\""))?,
        };
        let turned = match entry.get("turn") {
            None => brickwright_core::document::UPRIGHT,
            Some(value) => turn(value)
                .ok_or_else(|| format!("{what}'s turn should be four numbers: x, y, z, w"))?,
        };
        let (id, _) =
            document.add(form, at, colour).ok_or("it has more forms than a document may hold")?;
        document.change(id, |placed| placed.turn = turned);
    }
    Ok(document)
}

/// A turn: four numbers, x, y, z, w, that are not all nothing.
pub fn turn(value: &Value) -> Option<[f32; 4]> {
    let list = value.as_array().filter(|list| list.len() == 4)?;
    let at = |i: usize| list[i].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let turn = [at(0)?, at(1)?, at(2)?, at(3)?];
    (turn.iter().map(|c| c * c).sum::<f32>() > 1e-6).then_some(turn)
}

/// Three whole numbers that fit a place.
pub fn place(value: &Value) -> Option<[i32; 3]> {
    let list = value.as_array().filter(|list| list.len() == 3)?;
    let at = |i: usize| list[i].as_i64().and_then(|v| i32::try_from(v).ok());
    Some([at(0)?, at(1)?, at(2)?])
}

/// The value as an object with no key but those allowed.
pub fn keys<'a>(
    value: &'a Value,
    what: &str,
    allowed: &[&str],
) -> Result<&'a Map<String, Value>, String> {
    let object = value.as_object().ok_or_else(|| format!("{what} is not an object"))?;
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => {
            Err(format!("{what} has a key \"{key}\" that is not known ({})", allowed.join(", ")))
        }
        None => Ok(object),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use files::*;

/// Saves as files. A web page has none.
#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::*;
    use std::path::{Path, PathBuf};

    /// The environment variable that names the folder saves are kept in.
    pub const FOLDER_VARIABLE: &str = "BRICKWRIGHT_SAVES";

    /// The folder saves are kept in: the one [`FOLDER_VARIABLE`] names, or
    /// `saves` in the program's own folder (see [`crate::places::data`]).
    pub fn folder() -> Result<PathBuf, String> {
        let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        set(FOLDER_VARIABLE)
            .or_else(|| crate::places::data().map(|data| data.join("saves")))
            .ok_or_else(|| format!("the folder for saves is not known. Set the environment variable {FOLDER_VARIABLE} to a folder."))
    }

    fn path(folder: &Path, name: &str) -> PathBuf {
        folder.join(format!("{}.json", crate::export::save::file_stem(name)))
    }

    /// Writes the document as the save `name` in `folder`, over any save of
    /// that name. Written beside its place first and then moved, so a save
    /// that fails does not harm the one there. Returns what to tell the user.
    pub fn save(document: &Document, folder: &Path, name: &str) -> Result<String, String> {
        let path = path(folder, name);
        let failed = |e: std::io::Error| {
            format!("the save {} could not be written ({e}). Check that the folder can be written to, or set {FOLDER_VARIABLE} to another.", path.display())
        };
        std::fs::create_dir_all(folder).map_err(failed)?;
        let part = path.with_extension("json.part");
        let text = serde_json::to_string_pretty(&to_json(document)).expect("a document is JSON");
        std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &path)).map_err(failed)?;
        Ok(format!("Saved {} forms as {}.", document.forms().len(), path.display()))
    }

    /// Reads the save `name` from `folder`.
    pub fn open(folder: &Path, name: &str) -> Result<Document, String> {
        let path = path(folder, name);
        let failed =
            |why: String| format!("the save {} could not be opened: {why}.", path.display());
        let length = std::fs::metadata(&path).map_err(|e| failed(e.to_string()))?.len();
        if length > MOST_BYTES {
            return Err(failed(format!(
                "it is {length} bytes, more than the {MOST_BYTES} a save may be"
            )));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| failed(e.to_string()))?;
        from_text(&text).map_err(failed)
    }

    /// The names of the saves in `folder`, in order.
    pub fn list(folder: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter_map(|name| name.strip_suffix(".json").map(String::from))
            .collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::form::{Circle, Cube};

    fn sample() -> Document {
        let mut document = Document::default();
        document.add(
            Form::Cube(Cube { width: 40, depth: 30, height: 12, wall: 2 }),
            [5, -6, 7],
            [1, 2, 3, 128],
        );
        document.add(
            Form::Circle(Circle { radius: 30, thickness: 5, depth: 6, facing: 0 }),
            [0, 0, 0],
            [9, 9, 9, 255],
        );
        document
    }

    #[test]
    fn a_document_reads_back_as_written() {
        let text = to_json(&sample()).to_string();
        assert_eq!(from_text(&text), Ok(sample()));
        assert!(text.contains("\"facing\":\"x\""), "a choice is saved as its word: {text}");
        assert_eq!(from_text(&to_json(&Document::default()).to_string()), Ok(Document::default()));
    }

    #[test]
    fn settings_left_out_keep_their_usual_values() {
        let document = from_text(
            r##"{"brickwright": 1, "forms": [{"form": "cube", "settings": {"height": 3}}]}"##,
        )
        .unwrap();
        assert_eq!(document.forms()[0].form, Form::Cube(Cube { height: 3, ..Cube::default() }));
    }

    #[test]
    fn hostile_saves_are_refused_in_words() {
        let form = |body: &str| format!(r##"{{"brickwright": 1, "forms": [{body}]}}"##);
        let wrong = [
            "".to_string(),
            "[1, 2".into(),
            "{}".into(),
            r##"{"brickwright": 2, "forms": []}"##.into(),
            r##"{"brickwright": 1, "forms": [], "run": "calc.exe"}"##.into(),
            form(r##"{"form": "dodecahedron"}"##),
            form(r##"{"form": "cube", "path": "C:\\Windows"}"##),
            form(r##"{"form": "cube", "settings": {"width": "wide"}}"##),
            form(r##"{"form": "cube", "settings": {"width": 99999999}}"##),
            form(r##"{"form": "cube", "settings": {"radius": 3}}"##),
            form(r##"{"form": "circle", "settings": {"facing": "w"}}"##),
            form(r##"{"form": "cube", "at": [1, 2]}"##),
            form(r##"{"form": "cube", "at": [1, 2, 99999999999]}"##),
            form(r##"{"form": "cube", "colour": "red; rm -rf"}"##),
            form(r##"{"form": "cube", "colour": "#12345"}"##),
        ];
        for text in wrong {
            let said = from_text(&text).expect_err(&text);
            assert!(said.len() > 10, "{text}: {said}");
        }
    }

    #[test]
    fn colours_are_written_and_read_as_hex() {
        assert_eq!(colour_out([214, 208, 196, 255]), "#d6d0c4ff");
        assert_eq!(colour_in("#d6d0c4ff"), Some([214, 208, 196, 255]));
        assert_eq!(colour_in("#d6d0c4"), Some([214, 208, 196, 255]));
        for bad in ["d6d0c4ff", "#d6d0c4f", "#gggggg", "#ééé", ""] {
            assert_eq!(colour_in(bad), None, "{bad}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_save_is_written_listed_and_opened() {
        let folder =
            std::env::temp_dir().join(format!("brickwright-test-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(list(&folder).is_empty());
        save(&sample(), &folder, "my: hall").unwrap();
        save(&Document::default(), &folder, "empty").unwrap();
        assert_eq!(list(&folder), ["empty", "my hall"]);
        assert_eq!(open(&folder, "my: hall"), Ok(sample()));
        assert!(open(&folder, "no such").unwrap_err().contains("no such.json"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
