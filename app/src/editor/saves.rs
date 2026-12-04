//! A document as text: a save.
//!
//! A save holds the grids and the forms on them, and nothing else: bricks
//! are built again when it is opened. It has no file of its own. It is
//! kept inside the game's files that the editor writes, a prefab or a
//! world, as an entry the game passes by (see `crate::export::RECORD`). It is JSON, written and read through
//! the settings tables, so a new form or setting is saved with no code here.
//! The same text is what the MCP tools give for the workspace.
//!
//! ```json
//! {"brickwright": 3,
//!  "grids": [{"id": 0, "at": [0, 0, 0], "turn": [0, 0, 0, 1]}],
//!  "forms": [
//!   {"id": 0, "grid": 0, "form": "cube", "at": [0, 0, 0], "quarter": 16,
//!    "flip": [false, false, false],
//!    "colour": "#d6d0c4ff", "material": 0,
//!    "settings": {"width": 17, "depth": 17, "height": 17}}]}
//! ```
//!
//! Places are in cells, the game's unit of place, two to a microbrick;
//! sizes, in a form's settings, are in microbricks. A grid's `at` is where
//! its origin stands in the world, any number of cells; a grid that is not
//! turned is level while it stands on whole cells. Its `turn` is a
//! quaternion x, y, z, w. A form's `at` is its place relative to its
//! grid's origin, in whole cells. Its
//! `quarter` is one of the game's 24 orientations (16 is not turned). Its
//! `flip` says, for its own x, y and z, whether it is flipped along that
//! axis: made its mirror image about the middle of its box. Its `material`
//! is its place in the game's list of materials (`crate::editor::materials::MATERIALS`),
//! 0 for plastic.
//!
//! A save is input from outside the program. Only the keys above are
//! accepted, each with its own type; a setting's value is held to its range;
//! and the file's size and the number of forms are bounded.

use crate::text;
use brickwright_core::document::{Document, Turn, CELLS};
use brickwright_core::form::{Form, Kind};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The save format's number. A save with another number is refused: there
/// is no compatibility with other formats. 3 since places are in cells: a
/// save of format 2 has them in microbricks, and would open with every
/// form at half its distance from its grid's origin.
const FORMAT: i64 = 3;

/// The largest save read, in bytes: far more than the most forms need.
pub const MOST_BYTES: u64 = 8 << 20;

/// A setting's value as JSON: a number, a choice's word, or true and false.
pub fn value_out(kind: Kind, value: i64) -> Value {
    match kind {
        Kind::Whole { .. } | Kind::Unseen { .. } | Kind::Plus { .. } => json!(value),
        Kind::Choice(words) => json!(words[value as usize]),
        Kind::Flag => json!(value != 0),
    }
}

/// A setting's value from JSON, or what it should have been.
pub fn value_in(kind: Kind, value: &Value) -> Result<i64, String> {
    let found = match kind {
        Kind::Whole { min, max } | Kind::Unseen { min, max } | Kind::Plus { min, max, .. } => {
            value.as_i64().filter(|v| (min..=max).contains(v))
        },
        Kind::Choice(words) => {
            value.as_str().and_then(|word| words.iter().position(|w| *w == word)).map(|at| at as i64)
        },
        Kind::Flag => value.as_bool().map(i64::from),
    };
    found.ok_or_else(|| wanted(kind))
}

/// What a setting's value should be, in words, as JSON writes it: in a
/// save and in the MCP tools.
pub fn wanted(kind: Kind) -> String {
    match kind {
        Kind::Whole { min, max } | Kind::Unseen { min, max } | Kind::Plus { min, max, .. } => {
            text::words!("saves", "whole", min = min, max = max)
        },
        Kind::Choice(words) => {
            text::words!("saves", "choice", words = format!("\"{}\"", words.join("\", \"")))
        },
        Kind::Flag => text::words!("saves", "flag"),
    }
}

/// A colour as `#rrggbbaa`.
pub fn colour_out(colour: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2], colour[3])
}

/// A colour from `#rrggbb` or `#rrggbbaa`.
pub fn colour_in(text: &str) -> Option<[u8; 4]> {
    let hex = text.strip_prefix('#').filter(|hex| hex.is_ascii() && (hex.len() == 6 || hex.len() == 8))?;
    let byte = |i: usize| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok();
    Some([byte(0)?, byte(1)?, byte(2)?, if hex.len() == 8 { byte(3)? } else { 255 }])
}

/// A grid's number as JSON writes it: a whole number as an integer, and
/// any other as the shortest decimal that reads back as the same number,
/// so that 0.4 is written as 0.4 and not as the sixteen digits of the
/// nearest double. A level grid's place is then whole numbers, as a form's
/// is.
fn short(value: f32) -> Value {
    // Below 2^24 every whole f32 is exact, and a grid's place and turn are
    // held far inside it (`REACH`).
    match value.fract() == 0.0 && value.abs() < (1 << 24) as f32 {
        true => json!(value as i32),
        false => json!(value.to_string().parse::<f64>().expect("a number's own text is a number")),
    }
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
                .map(|(i, setting)| (setting.key.into(), value_out(setting.kind, placed.form.get(i))))
                .collect();
            json!({
                "id": placed.id,
                "grid": placed.grid,
                "form": placed.form.key(),
                "at": placed.at,
                "quarter": placed.quarter,
                "flip": axes_out(placed.flip),
                "colour": colour_out(placed.colour),
                "material": placed.material,
                "settings": settings,
            })
        })
        .collect();
    let grids: Vec<Value> = document
        .grids()
        .iter()
        .map(|grid| json!({ "id": grid.id, "at": grid.at.map(|v| short(v * CELLS as f32)), "turn": grid.turn.map(short) }))
        .collect();
    json!({ "brickwright": FORMAT, "grids": grids, "forms": forms })
}

/// A document from a save's text, or what is wrong with the text. Forms and
/// grids are given new ids in order; a save's own ids only say which form
/// is on which grid.
pub fn from_text(text: &str) -> Result<Document, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| text::words!("saves", "not_json", why = e))?;
    let top = keys(&value, &text::words!("saves", "the_save"), &["brickwright", "grids", "forms"])?;
    if top.get("brickwright").and_then(Value::as_i64) != Some(FORMAT) {
        return Err(text::words!("saves", "format", format = FORMAT));
    }
    let forms = top.get("forms").and_then(Value::as_array).ok_or_else(|| text::words!("saves", "no_forms"))?;
    let mut document = Document::default();
    // The save's grid ids, each with the grid made for it.
    let mut grids: BTreeMap<u64, u32> = BTreeMap::new();
    let none = Vec::new();
    for (n, entry) in top
        .get("grids")
        .map_or(Some(&none), Value::as_array)
        .ok_or_else(|| text::words!("saves", "grids_list"))?
        .iter()
        .enumerate()
    {
        let what = text::words!("saves", "grid", n = n);
        let entry = keys(entry, &what, &["id", "at", "turn"])?;
        let id = entry.get("id").and_then(Value::as_u64).ok_or_else(|| text::words!("saves", "no_id", what = what))?;
        let at = match entry.get("at") {
            None => [0.0; 3],
            Some(at) => grid_place(at).ok_or_else(|| text::words!("saves", "grid_place", what = what))?,
        };
        let turned = match entry.get("turn") {
            None => brickwright_core::document::UPRIGHT,
            Some(value) => turn(value).ok_or_else(|| text::words!("saves", "turn", what = what))?,
        };
        // Every grid kept has a form on it, so the forms' bound is the grids'.
        if grids.len() >= brickwright_core::document::MOST_FORMS {
            return Err(text::words!("saves", "many_grids"));
        }
        let made = document.add_grid(at, turned);
        if grids.insert(id, made).is_some() {
            return Err(text::words!("saves", "same_id", what = what, id = id));
        }
    }
    let mut used = std::collections::BTreeSet::new();
    for (n, entry) in forms.iter().enumerate() {
        let what = text::words!("saves", "form", n = n);
        let entry =
            keys(entry, &what, &["id", "grid", "form", "at", "quarter", "flip", "colour", "material", "settings"])?;
        let key = entry.get("form").and_then(Value::as_str).unwrap_or("");
        let mut form = Form::new(key).ok_or_else(|| {
            let forms = Form::KEYS.join(", ");
            text::words!("saves", "not_a_form", what = what, key = key, forms = forms)
        })?;
        if let Some(settings) = entry.get("settings") {
            let settings = settings.as_object().ok_or_else(|| text::words!("saves", "settings", what = what))?;
            for (name, value) in settings {
                let index = form
                    .index(name)
                    .ok_or_else(|| text::words!("saves", "no_setting", what = what, key = key, name = name))?;
                let value = value_in(form.settings()[index].kind, value)
                    .map_err(|wanted| text::words!("saves", "should_be", what = what, name = name, wanted = wanted))?;
                form.set(index, value);
            }
        }
        let at = match entry.get("at") {
            None => [0; 3],
            Some(at) => place(at).ok_or_else(|| text::words!("saves", "place", what = what))?,
        };
        let colour = match entry.get("colour") {
            None => brickwright_core::form::UNPAINTED,
            Some(colour) => {
                colour.as_str().and_then(colour_in).ok_or_else(|| text::words!("saves", "colour", what = what))?
            },
        };
        let quarter = match entry.get("quarter") {
            None => brickwright_core::brick::shape::UPRIGHT,
            Some(value) => quarter(value).ok_or_else(|| text::words!("saves", "quarter", what = what))?,
        };
        // A form that names no grid stands on a level one of its own.
        let grid = match entry.get("grid") {
            None => document.add_grid([0.0; 3], brickwright_core::document::UPRIGHT),
            Some(grid) => *grid
                .as_u64()
                .and_then(|grid| grids.get(&grid))
                .ok_or_else(|| text::words!("saves", "grid_id", what = what))?,
        };
        used.insert(grid);
        let id = document.add(form, grid, at, colour).ok_or_else(|| text::words!("saves", "many_forms"))?;
        let flip = match entry.get("flip") {
            None => 0,
            Some(value) => axes_in(value).ok_or_else(|| text::words!("saves", "flip", what = what))?,
        };
        let material = match entry.get("material") {
            None => 0,
            // One the game has: a save may come from someone else, inside a
            // world or a prefab.
            Some(value) => value
                .as_u64()
                .filter(|material| *material < brickwright_core::brick::MATERIALS as u64)
                .map(|material| material as u8)
                .ok_or_else(|| {
                    let most = brickwright_core::brick::MATERIALS - 1;
                    text::words!("saves", "material", what = what, most = most)
                })?,
        };
        document.change(id, |placed| (placed.quarter, placed.flip, placed.material) = (quarter, flip, material));
    }
    if let Some((id, _)) = grids.iter().find(|(_, made)| !used.contains(made)) {
        return Err(text::words!("saves", "empty_grid", id = id));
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
    list.iter().enumerate().try_fold(0, |bits, (axis, on)| Some(bits | (on.as_bool()? as u8) << axis))
}

/// One of the game's 24 orientations.
pub fn quarter(value: &Value) -> Option<u8> {
    value.as_u64().filter(|quarter| *quarter < 24).map(|quarter| quarter as u8)
}

/// A grid's place: three numbers, in cells, given back in microbricks,
/// the unit a grid stands in (see `brickwright_core::document::Grid`).
pub fn grid_place(value: &Value) -> Option<[f32; 3]> {
    let list = value.as_array().filter(|list| list.len() == 3)?;
    let at = |i: usize| list[i].as_f64().map(|v| (v / f64::from(CELLS)) as f32).filter(|v| v.is_finite());
    Some([at(0)?, at(1)?, at(2)?])
}

/// A turn: four numbers, x, y, z, w, that are not all nothing.
pub fn turn(value: &Value) -> Option<Turn> {
    let list = value.as_array().filter(|list| list.len() == 4)?;
    let at = |i: usize| list[i].as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let turn = [at(0)?, at(1)?, at(2)?, at(3)?];
    (turn.iter().map(|c| c * c).sum::<f32>() > 1e-6).then_some(turn)
}

/// Three whole numbers that fit a place: a form's, in cells.
pub fn place(value: &Value) -> Option<[i32; 3]> {
    let list = value.as_array().filter(|list| list.len() == 3)?;
    let at = |i: usize| list[i].as_i64().and_then(|v| i32::try_from(v).ok());
    Some([at(0)?, at(1)?, at(2)?])
}

/// The value as an object with no key but those allowed.
pub fn keys<'a>(value: &'a Value, what: &str, allowed: &[&str]) -> Result<&'a Map<String, Value>, String> {
    let object = value.as_object().ok_or_else(|| text::words!("saves", "not_object", what = what))?;
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => {
            let allowed = allowed.join(", ");
            Err(text::words!("saves", "unknown_key", what = what, key = key, allowed = allowed))
        },
        None => Ok(object),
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
        let cube = Form::Cube(Cube { width: 40, depth: 30, height: 12, ..Default::default() });
        let circle =
            Form::Circle(Circle { radius: 30, thickness: 5, depth: 6, wide: 9, long: -4, ..Default::default() });
        let arch = Form::Arch(brickwright_core::form::Arch { kind: 1, ..Default::default() });
        document.add(cube, level, [5, -6, 7], [1, 2, 3, 128]);
        let turned = document.add(circle, leaning, [0, 0, 0], [9, 9, 9, 255]).unwrap();
        document.add(cube, leaning, [80, 0, 0], [9, 9, 9, 255]);
        document.add(arch, level, [0, 90, 0], [9, 9, 9, 255]);
        document.change(turned, |placed| (placed.quarter, placed.flip) = (2, 0b101));
        document
    }

    #[test]
    fn a_document_reads_back_as_written() {
        let text = to_json(&sample()).to_string();
        assert_eq!(from_text(&text), Ok(sample()));
        assert!(text.contains("\"kind\":\"pointed\""), "a choice is saved as its word: {text}");
        // A grid's place in cells, whole numbers as integers, and each
        // number the shortest that reads back as itself.
        assert!(text.contains("[6,8,10]") && text.contains("[1,-14.5,180]"), "{text}");
        assert!(text.contains("[0,0.6,0,0.8]"), "{text}");
        assert_eq!(from_text(&to_json(&Document::default()).to_string()), Ok(Document::default()));
    }

    #[test]
    fn settings_left_out_keep_their_usual_values() {
        let document =
            from_text(r##"{"brickwright": 3, "forms": [{"form": "cube", "settings": {"height": 3}}]}"##).unwrap();
        assert_eq!(document.forms()[0].form, Form::Cube(Cube { height: 3, ..Cube::default() }));
        let grid = document.grid(document.forms()[0].grid).expect("a level grid of its own");
        assert!(grid.is_level() && grid.at == [0.0; 3]);
    }

    #[test]
    fn hostile_saves_are_refused_in_words() {
        let form = |body: &str| format!(r##"{{"brickwright": 3, "forms": [{body}]}}"##);
        let wrong = [
            "".to_string(),
            "[1, 2".into(),
            "{}".into(),
            r##"{"brickwright": 1, "forms": []}"##.into(),
            // Brickwright 1.0.0's format, whose places are microbricks.
            r##"{"brickwright": 2, "forms": []}"##.into(),
            r##"{"brickwright": 3, "forms": [], "run": "calc.exe"}"##.into(),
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
            form(r##"{"form": "cube", "material": 6}"##),
            form(r##"{"form": "cube", "material": -1}"##),
            form(r##"{"form": "cube", "mirror": "x"}"##),
            form(r##"{"form": "cube", "grid": 3}"##),
            form(r##"{"form": "cube", "turn": [0, 0, 0, 1]}"##),
            r##"{"brickwright": 3, "grids": [{"id": 0}], "forms": []}"##.into(),
            r##"{"brickwright": 3, "grids": [{"id": 0, "at": [0, 0, "up"]}], "forms": []}"##.into(),
            r##"{"brickwright": 3, "grids": [{"id": 0, "turn": [0, 0, 0, 0]}], "forms": [{"form": "cube", "grid": 0}]}"##.into(),
            r##"{"brickwright": 3, "grids": [{"id": 0}, {"id": 0}], "forms": [{"form": "cube", "grid": 0}]}"##.into(),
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
}
