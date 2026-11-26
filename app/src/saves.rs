//! A document as text, and saves on disk.
//!
//! A save holds the grids and the forms on them, and nothing else: bricks
//! are built again when it is opened. It is JSON, written and read through
//! the settings tables, so a new form or setting is saved with no code here.
//! The same text is what the MCP tools give for the workspace.
//!
//! ```json
//! {"brickwright": 1,
//!  "grids": [{"id": 0, "at": [0, 0, 0], "turn": [0, 0, 0, 1]}],
//!  "forms": [
//!   {"id": 0, "grid": 0, "form": "cube", "at": [0, 0, 0], "quarter": 16,
//!    "flip": [false, false, false], "mirror": [false, false, false],
//!    "colour": "#d6d0c4ff",
//!    "settings": {"width": 17, "depth": 17, "height": 17}}]}
//! ```
//!
//! A grid's `at` is where it stands in the world and its `turn` is a
//! quaternion x, y, z, w. A form's `at` is its place on its grid, and its
//! `quarter` is one of the game's 24 orientations (16 is not turned). Its
//! `flip` and `mirror` say, for its own x, y and z, whether it is flipped
//! along that axis and whether it is made its own mirror image along it.
//!
//! A save is input from outside the program. Only the keys above are
//! accepted, each with its own type; a setting's value is held to its range;
//! and the file's size and the number of forms are bounded.

use brickwright_core::document::{Document, Turn};
use brickwright_core::form::{Form, Kind};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The save format's number. A save with another number is refused: there
/// is no compatibility with other formats.
const FORMAT: i64 = 1;

/// The largest save read, in bytes: far more than the most forms need.
pub const MOST_BYTES: u64 = 8 << 20;

/// A setting's value as JSON: a number, a choice's word, or true and false.
fn value_out(kind: Kind, value: i64) -> Value {
    match kind {
        Kind::Whole { .. } | Kind::Unseen { .. } => json!(value),
        Kind::Choice(words) => json!(words[value as usize]),
        Kind::Flag => json!(value != 0),
    }
}

/// A setting's value from JSON, or what it should have been.
pub fn value_in(kind: Kind, value: &Value) -> Result<i64, String> {
    let found = match kind {
        Kind::Whole { min, max } | Kind::Unseen { min, max } => {
            value.as_i64().filter(|v| (min..=max).contains(v))
        }
        Kind::Choice(words) => value
            .as_str()
            .and_then(|word| words.iter().position(|w| *w == word))
            .map(|at| at as i64),
        Kind::Flag => value.as_bool().map(i64::from),
    };
    found.ok_or_else(|| match kind {
        Kind::Whole { min, max } | Kind::Unseen { min, max } => {
            format!("a whole number from {min} to {max}")
        }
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

/// A grid's number as JSON writes it: the shortest decimal that reads back
/// as the same number, so that 0.4 is written as 0.4 and not as the sixteen
/// digits of the nearest double.
fn short(value: f32) -> f64 {
    value.to_string().parse().expect("a number's own text is a number")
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
                "grid": placed.grid,
                "form": placed.form.key(),
                "at": placed.at,
                "quarter": placed.quarter,
                "flip": axes_out(placed.flip),
                "mirror": axes_out(placed.mirror),
                "colour": colour_out(placed.colour),
                "material": placed.material,
                "settings": settings,
            })
        })
        .collect();
    let grids: Vec<Value> = document
        .grids()
        .iter()
        .map(
            |grid| json!({ "id": grid.id, "at": grid.at.map(short), "turn": grid.turn.map(short) }),
        )
        .collect();
    json!({ "brickwright": FORMAT, "grids": grids, "forms": forms })
}

/// A document from a save's text, or what is wrong with the text. Forms and
/// grids are given new ids in order; a save's own ids only say which form
/// is on which grid.
pub fn from_text(text: &str) -> Result<Document, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("it is not JSON ({e})"))?;
    let top = keys(&value, "the save", &["brickwright", "grids", "forms"])?;
    if top.get("brickwright").and_then(Value::as_i64) != Some(FORMAT) {
        return Err(format!("it is not a Brickwright save of format {FORMAT}"));
    }
    let forms = top.get("forms").and_then(Value::as_array).ok_or("it has no list of forms")?;
    let mut document = Document::default();
    // The save's grid ids, each with the grid made for it.
    let mut grids: BTreeMap<u64, u32> = BTreeMap::new();
    let none = Vec::new();
    for (n, entry) in top
        .get("grids")
        .map_or(Some(&none), Value::as_array)
        .ok_or("its grids are not a list")?
        .iter()
        .enumerate()
    {
        let what = format!("grid {n}");
        let entry = keys(entry, &what, &["id", "at", "turn"])?;
        let id = entry
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{what} has no id, a whole number"))?;
        let at = match entry.get("at") {
            None => [0.0; 3],
            Some(at) => {
                grid_place(at).ok_or_else(|| format!("{what}'s place should be three numbers"))?
            }
        };
        let turned = match entry.get("turn") {
            None => brickwright_core::document::UPRIGHT,
            Some(value) => turn(value)
                .ok_or_else(|| format!("{what}'s turn should be four numbers: x, y, z, w"))?,
        };
        // Every grid kept has a form on it, so the forms' bound is the grids'.
        if grids.len() >= brickwright_core::document::MOST_FORMS {
            return Err("it has more grids than a document may hold".into());
        }
        let made = document.add_grid(at, turned);
        if grids.insert(id, made).is_some() {
            return Err(format!("{what} has the id {id}, which another grid has"));
        }
    }
    let mut used = std::collections::BTreeSet::new();
    for (n, entry) in forms.iter().enumerate() {
        let what = format!("form {n}");
        let entry = keys(
            entry,
            &what,
            &[
                "id", "grid", "form", "at", "quarter", "flip", "mirror", "colour", "material",
                "settings",
            ],
        )?;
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
        let quarter = match entry.get("quarter") {
            None => brickwright_core::shape::UPRIGHT,
            Some(value) => quarter(value)
                .ok_or_else(|| format!("{what}'s quarter should be a whole number from 0 to 23"))?,
        };
        // A form that names no grid stands on a level one of its own.
        let grid = match entry.get("grid") {
            None => document.add_grid([0.0; 3], brickwright_core::document::UPRIGHT),
            Some(grid) => *grid.as_u64().and_then(|grid| grids.get(&grid)).ok_or_else(|| {
                format!("{what}'s grid should be the id of one of the save's grids")
            })?,
        };
        used.insert(grid);
        let (id, _) = document
            .add(form, grid, at, colour)
            .ok_or("it has more forms than a document may hold")?;
        let mut folds = [0u8; 2];
        for (fold, name) in folds.iter_mut().zip(["flip", "mirror"]) {
            if let Some(value) = entry.get(name) {
                *fold = axes_in(value).ok_or_else(|| {
                    format!("{what}'s {name} should be three of true and false: x, y, z")
                })?;
            }
        }
        let [flip, mirror] = folds;
        let material = match entry.get("material") {
            None => 0,
            Some(value) => value
                .as_u64()
                .and_then(|material| u8::try_from(material).ok())
                .ok_or_else(|| format!("{what}'s material should be a whole number from 0"))?,
        };
        document.change(id, |placed| {
            (placed.quarter, placed.flip, placed.mirror, placed.material) =
                (quarter, flip, mirror, material)
        });
    }
    if let Some((id, _)) = grids.iter().find(|(_, made)| !used.contains(made)) {
        return Err(format!("its grid {id} has no form on it"));
    }
    Ok(document)
}

/// Axes as JSON: true or false for each of x, y and z.
fn axes_out(bits: u8) -> [bool; 3] {
    [0, 1, 2].map(|axis| bits >> axis & 1 == 1)
}

/// Axes from JSON, as bits: 1 for x, 2 for y, 4 for z.
pub fn axes_in(value: &Value) -> Option<u8> {
    let list = value.as_array().filter(|list| list.len() == 3)?;
    list.iter()
        .enumerate()
        .try_fold(0, |bits, (axis, on)| Some(bits | (on.as_bool()? as u8) << axis))
}

/// One of the game's 24 orientations.
pub fn quarter(value: &Value) -> Option<u8> {
    value.as_u64().filter(|quarter| *quarter < 24).map(|quarter| quarter as u8)
}

/// A grid's place: three numbers.
pub fn grid_place(value: &Value) -> Option<[f32; 3]> {
    let list = value.as_array().filter(|list| list.len() == 3)?;
    let at = |i: usize| list[i].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    Some([at(0)?, at(1)?, at(2)?])
}

/// A turn: four numbers, x, y, z, w, that are not all nothing.
pub fn turn(value: &Value) -> Option<Turn> {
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
        let level = document.add_grid([3.0, 4.0, 5.0], brickwright_core::document::UPRIGHT);
        let leaning = document.add_grid([0.5, -7.25, 90.0], [0.0, 0.6, 0.0, 0.8]);
        let cube = Form::Cube(Cube { width: 40, depth: 30, height: 12 });
        let circle = Form::Circle(Circle { radius: 30, thickness: 5, depth: 6, wide: 9, long: -4 });
        let arch = Form::Arch(brickwright_core::form::Arch { kind: 1, ..Default::default() });
        document.add(cube, level, [5, -6, 7], [1, 2, 3, 128]);
        let (turned, _) = document.add(circle, leaning, [0, 0, 0], [9, 9, 9, 255]).unwrap();
        document.add(cube, leaning, [80, 0, 0], [9, 9, 9, 255]);
        document.add(arch, level, [0, 90, 0], [9, 9, 9, 255]);
        document.change(turned, |placed| {
            (placed.quarter, placed.flip, placed.mirror) = (2, 0b101, 0b010)
        });
        document
    }

    #[test]
    fn a_document_reads_back_as_written() {
        let text = to_json(&sample()).to_string();
        assert_eq!(from_text(&text), Ok(sample()));
        assert!(text.contains("\"kind\":\"pointed\""), "a choice is saved as its word: {text}");
        assert!(text.contains("[0.5,-7.25,90.0]") && text.contains("[0.0,0.6,0.0,0.8]"), "{text}");
        assert_eq!(from_text(&to_json(&Document::default()).to_string()), Ok(Document::default()));
    }

    #[test]
    fn settings_left_out_keep_their_usual_values() {
        let document = from_text(
            r##"{"brickwright": 1, "forms": [{"form": "cube", "settings": {"height": 3}}]}"##,
        )
        .unwrap();
        assert_eq!(document.forms()[0].form, Form::Cube(Cube { height: 3, ..Cube::default() }));
        let grid = document.grid(document.forms()[0].grid).expect("a level grid of its own");
        assert!(grid.is_level() && grid.at == [0.0; 3]);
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
            form(r##"{"form": "arch", "settings": {"kind": "gothic"}}"##),
            form(r##"{"form": "cube", "at": [1, 2]}"##),
            form(r##"{"form": "cube", "at": [1, 2, 99999999999]}"##),
            form(r##"{"form": "cube", "colour": "red; rm -rf"}"##),
            form(r##"{"form": "cube", "colour": "#12345"}"##),
            form(r##"{"form": "cube", "quarter": 24}"##),
            form(r##"{"form": "cube", "flip": [true, false]}"##),
            form(r##"{"form": "cube", "mirror": "x"}"##),
            form(r##"{"form": "cube", "grid": 3}"##),
            form(r##"{"form": "cube", "turn": [0, 0, 0, 1]}"##),
            r##"{"brickwright": 1, "grids": [{"id": 0}], "forms": []}"##.into(),
            r##"{"brickwright": 1, "grids": [{"id": 0, "at": [0, 0, "up"]}], "forms": []}"##.into(),
            r##"{"brickwright": 1, "grids": [{"id": 0, "turn": [0, 0, 0, 0]}], "forms": [{"form": "cube", "grid": 0}]}"##.into(),
            r##"{"brickwright": 1, "grids": [{"id": 0}, {"id": 0}], "forms": [{"form": "cube", "grid": 0}]}"##.into(),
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
