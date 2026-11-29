//! What each form starts as, and how its picture in the panel is taken.
//!
//! A form starts with the usual values of its table, but where its preview
//! says otherwise. The previews are kept in `assets/previews.json`, which
//! is built into the editor: each form's settings that differ from its
//! table, and where the camera stands for its picture. Every form has one.
//!
//! The camera for a picture stands at the middle of one of the six faces
//! of the form's box, the middle of one of its twelve edges or at one of
//! its eight corners, as far off as takes the whole form in, and looks at
//! the box's middle. It is written as which way it is from the middle
//! along x, y and z: `[1, -1, 1]` is the corner at the high end of x, the
//! low end of y and the top, `[1, 0, 1]` the middle of the top edge at
//! high x, and `[0, 0, 1]` the middle of the top.
//!
//! `/set_preview` (see [`crate::console`]) shows the selected form's box,
//! and its face, edge or corner that is clicked is where its kind's
//! picture is taken from; the form as it is now is what its kind starts
//! as (see [`make`]). That rewrites the file in the source folder the
//! editor was built from, so that the change can be committed. An editor
//! built anywhere else has no such folder, and has no such command.

#[cfg(feature = "dev")]
use crate::editor::Editor;
#[cfg(feature = "dev")]
use brickwright_core::document::Placed;
use brickwright_core::form::{Form, Kind};
#[cfg(feature = "dev")]
use brickwright_core::shape::ORIENTATIONS;
use std::collections::BTreeMap;

/// The previews built into the editor.
const BUILT_IN: &str = include_str!("../assets/previews.json");

/// The file in the source folder that `/set_preview` writes. It is fixed
/// when the editor is built, and never taken from a setting.
#[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/previews.json");

/// The largest previews file read, in bytes.
const MOST_BYTES: usize = 1 << 20;

/// One form's preview: its settings that differ from its table, by their
/// place in it, and where the camera stands for its picture.
#[derive(Clone, Debug, PartialEq)]
struct Preview {
    settings: Vec<(usize, i64)>,
    view: [i8; 3],
}

/// Every form's preview, by the form's key.
#[derive(Clone, Debug, PartialEq)]
pub struct Previews(BTreeMap<&'static str, Preview>);

impl Default for Previews {
    /// The previews built into the editor. A file that cannot be read is
    /// a fault of the build, which a test catches.
    fn default() -> Previews {
        Previews::read(BUILT_IN).unwrap_or_else(|why| {
            crate::log("warn", &crate::text::words!("previews", "unused", why = why));
            Previews(BTreeMap::new())
        })
    }
}

/// Whether a camera's place is one of a box's: each of x, y and z is the
/// low end, the middle or the high end, and not all three the middle.
fn is_view(view: [i8; 3]) -> bool {
    view.iter().all(|way| (-1..=1).contains(way)) && view != [0; 3]
}

/// A numbered setting's name and number: `x_4` is `x` and 4.
#[cfg(feature = "dev")]
fn numbered(key: &str) -> Option<(&str, u32)> {
    let (name, number) = key.rsplit_once('_')?;
    Some((name, number.parse().ok()?))
}

/// The settings a key in the file names: itself, or for a range such as
/// `in_y_1-4` each of `in_y_1` to `in_y_4`. `None` if it is a range that
/// is not one, as one that runs backwards. A range names no more settings
/// than a form has: a name the form has not is refused when it is looked
/// up.
fn named_by(key: &str) -> Option<Vec<String>> {
    let Some((name, range)) = key.rsplit_once('_').filter(|(_, range)| range.contains('-')) else {
        return Some(vec![key.to_string()]);
    };
    let (from, to) = range.split_once('-')?;
    let (from, to): (u32, u32) = (from.parse().ok()?, to.parse().ok()?);
    let count = to.checked_sub(from)?.checked_add(1)?;
    (count <= MOST_IN_RANGE).then(|| (from..=to).map(|number| format!("{name}_{number}")).collect())
}

/// The most settings one range in the file names: more than any form has.
const MOST_IN_RANGE: u32 = 1000;

/// A preview's settings as the file writes them, in the order of the
/// table: a numbered setting, such as each anchor's `in_y` of a path, is
/// one line for a run of numbers in a row that are set alike, as
/// `in_y_1-4: 12`. Each line is the name written, the place in the table
/// of the run's first, and the value.
#[cfg(feature = "dev")]
fn runs(
    table: &[brickwright_core::form::Setting],
    settings: &[(usize, i64)],
) -> Vec<(String, usize, i64)> {
    // Each run so far: the name, its first and last number, the place of
    // its first, and the value.
    let mut runs: Vec<(String, Option<(u32, u32)>, usize, i64)> = Vec::new();
    for &(at, value) in settings {
        let key = table[at].key;
        let grown = numbered(key).and_then(|(name, number)| {
            runs.iter_mut()
                .find(|run| {
                    run.0 == name
                        && run.3 == value
                        && run.1.is_some_and(|(_, last)| last + 1 == number)
                })
                .map(|run| run.1 = run.1.map(|(first, _)| (first, number)))
        });
        if grown.is_none() {
            let (name, numbers) = match numbered(key) {
                Some((name, number)) => (name.to_string(), Some((number, number))),
                None => (key.to_string(), None),
            };
            runs.push((name, numbers, at, value));
        }
    }
    let line = |(name, numbers, at, value): (String, Option<(u32, u32)>, usize, i64)| {
        let written = match numbers {
            Some((first, last)) if first == last => format!("{name}_{first}"),
            Some((first, last)) => format!("{name}_{first}-{last}"),
            None => name,
        };
        (written, at, value)
    };
    runs.into_iter().map(line).collect()
}

/// A form with these settings over its table's, settled as the editor
/// settles it.
fn with(key: &str, settings: &[(usize, i64)]) -> Option<Form> {
    let mut form = Form::new(key)?;
    settings.iter().for_each(|&(at, value)| form.set(at, value));
    form.settle();
    Some(form)
}

impl Previews {
    /// The previews in a file's text. Every form, setting and value must
    /// be one there is, and every camera's place one of a box's.
    pub fn read(text: &str) -> Result<Previews, String> {
        use crate::text::words;
        if text.len() > MOST_BYTES {
            return Err(words!("previews", "large", most = MOST_BYTES));
        }
        let file: serde_json::Value =
            serde_json::from_str(text).map_err(|why| words!("previews", "not_json", why = why))?;
        let forms = file.as_object().ok_or_else(|| words!("previews", "not_forms"))?;
        let mut previews = BTreeMap::new();
        for (key, entry) in forms {
            let form = Form::new(key).ok_or_else(|| words!("previews", "not_a_form", key = key))?;
            let entry =
                entry.as_object().ok_or_else(|| words!("previews", "not_object", key = key))?;
            let fields = ["settings", "view"];
            if let Some(other) = entry.keys().find(|field| !fields.contains(&field.as_str())) {
                return Err(words!("previews", "other_field", key = key, other = other));
            }
            let way =
                |value: &serde_json::Value| value.as_i64().and_then(|way| i8::try_from(way).ok());
            let ways = entry.get("view").and_then(|view| view.as_array());
            let view = ways.and_then(|ways| ways.iter().map(way).collect::<Option<Vec<i8>>>());
            let view =
                view.and_then(|view| <[i8; 3]>::try_from(view).ok()).filter(|view| is_view(*view));
            let view = view.ok_or_else(|| words!("previews", "view", key = key))?;
            let given = entry.get("settings").map(|given| {
                given.as_object().ok_or_else(|| words!("previews", "settings", key = key))
            });
            let mut settings = Vec::new();
            for (name, value) in given.transpose()?.into_iter().flatten() {
                for name in named_by(name)
                    .ok_or_else(|| words!("previews", "range", key = key, name = name))?
                {
                    let at = form
                        .index(&name)
                        .ok_or_else(|| words!("previews", "no_setting", key = key, name = name))?;
                    let setting = form.settings()[at];
                    // A choice is written as its word, any other as its number.
                    let value = match (setting.kind, value.as_str()) {
                        (Kind::Choice(words), Some(word)) => {
                            words.iter().position(|known| *known == word).map(|at| at as i64)
                        }
                        (Kind::Choice(_), None) => None,
                        _ => value.as_i64().filter(|value| setting.kind.clamp(*value) == *value),
                    };
                    let value =
                        value.ok_or_else(|| words!("previews", "value", key = key, name = name))?;
                    settings.push((at, value));
                }
            }
            settings.dedup_by_key(|(at, _)| *at);
            settings.sort_unstable();
            previews.insert(form.key(), Preview { settings, view });
        }
        Ok(Previews(previews))
    }

    /// A form as it starts, by its key.
    pub fn form(&self, key: &str) -> Option<Form> {
        with(key, self.0.get(key).map_or(&[][..], |preview| &preview.settings))
    }

    /// Where the camera stands for a form's picture: `--view`'s turn,
    /// tilt and distance for a box from `low` to `high`. A form with no
    /// preview, which a test sees none is, is seen from the corner in
    /// front, to the right and above.
    pub fn view(&self, key: &str, low: [f32; 3], high: [f32; 3]) -> [f32; 2] {
        let view = self.0.get(key).map_or([1, -1, 1], |preview| preview.view);
        let half: [f32; 3] = std::array::from_fn(|a| (high[a] - low[a]).max(1.0) / 2.0);
        let toward = toward(view, half);
        let turn = toward[1].atan2(toward[0]).to_degrees();
        let tilt = toward[2].atan2(toward[0].hypot(toward[1])).to_degrees();
        [turn, tilt]
    }

    /// Makes `form`, as it is, its kind's preview, pictured from `view`.
    #[cfg(feature = "dev")]
    /// Only the settings it takes to make it again are kept: those the
    /// editor would set to as much anyway, as a path's anchors past its
    /// last are set to where the last is, are left out.
    pub fn set(&mut self, form: &Form, view: [i8; 3]) {
        let key = form.key();
        let usual = Form::new(key).expect("a form's own key");
        let mut settings: Vec<(usize, i64)> = (0..form.settings().len())
            .filter(|at| form.get(*at) != usual.get(*at))
            .map(|at| (at, form.get(at)))
            .collect();
        for setting in settings.clone().into_iter().rev() {
            let without: Vec<(usize, i64)> =
                settings.iter().copied().filter(|kept| *kept != setting).collect();
            if with(key, &without).as_ref() == Some(form) {
                settings = without;
            }
        }
        self.0.insert(key, Preview { settings, view });
    }

    /// The file's text: a form an entry, with its view and its settings in
    /// the order of its table, written by serde_json (whose
    /// `preserve_order` keeps that order). A form that starts as its table
    /// says has no settings.
    #[cfg(feature = "dev")]
    pub fn text(&self) -> String {
        use serde_json::{Map, Value};
        let entry = |(key, preview): (&&str, &Preview)| {
            let table = Form::new(key).expect("a form's own key").settings();
            let written = |at: usize, value: i64| match table[at].kind {
                Kind::Choice(words) => Value::from(words[value as usize]),
                _ => Value::from(value),
            };
            let settings: Map<String, Value> = runs(table, &preview.settings)
                .into_iter()
                .map(|(name, at, value)| (name, written(at, value)))
                .collect();
            let mut entry = Map::new();
            entry.insert("view".into(), Value::from(preview.view.to_vec()));
            if !settings.is_empty() {
                entry.insert("settings".into(), Value::Object(settings));
            }
            (key.to_string(), Value::Object(entry))
        };
        let file = Value::Object(self.0.iter().map(entry).collect());
        let text = serde_json::to_string_pretty(&file).expect("a map of strings writes");
        text + "\n"
    }
}

/// Writes one form's preview into the file in the source folder, and
/// leaves the file's other previews as the file has them. Says where.
/// The program's own tests choose places as a user does, and must leave
/// the source folder's file as it is: there, nothing is written.
#[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
pub fn write(previews: &Previews, key: &str) -> Result<String, String> {
    if cfg!(test) {
        return Ok("nothing, in a test".into());
    }
    write_into(previews, std::path::Path::new(SOURCE), key)
}

/// A web page writes no files, and has no `/set_preview` to ask it to.
#[cfg(all(feature = "dev", target_arch = "wasm32"))]
pub fn write(_: &Previews, _: &str) -> Result<String, String> {
    Err(crate::text::console("preview_web"))
}

/// The same, into the previews file at `path`. A file that cannot be read
/// as previews is left as it is.
#[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
fn write_into(previews: &Previews, path: &std::path::Path, key: &str) -> Result<String, String> {
    let file = path.display().to_string();
    let unwritable =
        |why: String| crate::text::words!("console", "preview_unwritable", file = file, why = why);
    let text = std::fs::read_to_string(path).map_err(|why| unwritable(why.to_string()))?;
    let mut kept = Previews::read(&text).map_err(unwritable)?;
    let none = || unwritable(crate::text::words!("console", "no_preview", key = key));
    let preview = previews.0.get(key).ok_or_else(none)?;
    kept.0.insert(Form::new(key).expect("a form's own key").key(), preview.clone());
    std::fs::write(path, kept.text()).map_err(|why| unwritable(why.to_string()))?;
    Ok(file)
}

/// The way from a box's middle to the camera for its picture, when the
/// camera is at `view` (see [`is_view`]) of a box `half` its size each way
/// from its middle.
///
/// Round the upright, a corner or a side edge is seen leaning towards the
/// box's thinner side, by one over the square root of its half size along
/// x and along y, so that the face that shows a flat form is seen: an
/// arch, 6 deep and 48 across, is seen from its top corner 20 degrees
/// round from its front. How high the camera is, it is as for a cube: a
/// corner from 35 degrees up and a top edge from 45, so that a form lying
/// flat, such as a path, is still seen as a corner sees it. A face is
/// seen square, whatever the box.
pub fn toward(view: [i8; 3], half: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = view.map(f32::from);
    let leaning = [x / half[0].max(0.5).sqrt(), y / half[1].max(0.5).sqrt()];
    let round = leaning[0].hypot(leaning[1]);
    let level = x.hypot(y);
    match round > 0.0 {
        true => [leaning[0] / round * level, leaning[1] / round * level, z],
        false => [0.0, 0.0, z],
    }
}

/// Every place round a box the camera may be at (see [`is_view`]): the
/// eight corners, the twelve edges' middles and the six faces' middles.
#[cfg(feature = "dev")]
pub fn places() -> impl Iterator<Item = [i8; 3]> {
    // Each of x, y and z is -1, 0 or 1: the 27 numbers 0 to 26 in threes.
    let way = |place: i8, axis: u32| place / 3i8.pow(axis) % 3 - 1;
    (0..27i8).map(move |place| [0, 1, 2].map(|axis| way(place, axis))).filter(|view| is_view(*view))
}

/// A place round the form's box as its grid has it, as the form's own
/// frame has it: the frame its picture is taken in, before the form is
/// turned or flipped. Axis `i` of the grid is the form's axis `axis[i]`,
/// the other way if the turn flips it, and the other way again if the
/// form is flipped along it.
#[cfg(feature = "dev")]
pub fn own_view(placed: &Placed, on_grid: [i8; 3]) -> [i8; 3] {
    let turn = ORIENTATIONS[placed.quarter as usize % 24];
    let mut own = [0i8; 3];
    for i in 0..3 {
        let axis = turn.axis[i] as usize;
        let flipped = (turn.flip >> i ^ placed.flip >> axis) & 1 == 1;
        own[axis] = if flipped { -on_grid[i] } else { on_grid[i] };
    }
    own
}

/// Makes the selected form, as it is now, what its kind starts as,
/// pictured from `view` of its box as its grid has it, and writes that
/// into the source folder's previews. Gives the form's place in the list
/// of forms, whose picture is to be taken again, and what to say: that it
/// was written, with the file to commit, or why it could not be, in which
/// case the preview is this session's alone.
#[cfg(feature = "dev")]
pub fn make(editor: &mut Editor, view: [i8; 3]) -> (usize, String) {
    let Some(placed) = editor.selected().copied() else {
        return (0, crate::text::words!("console", "no_form", word = "set_preview"));
    };
    let view = own_view(&placed, view);
    editor.previews.set(&placed.form, view);
    let key = placed.form.key();
    let index = Form::KEYS.iter().position(|known| *known == key).expect("a form's own key");
    let said = write(&editor.previews, key).map(|file| {
        let form = crate::text::form_name(key);
        crate::text::words!("console", "preview_set", form = form, view = named(view), file = file)
    });
    (index, said.unwrap_or_else(|why| why))
}

/// A camera's place in words, for saying where a picture is taken from.
#[cfg(feature = "dev")]
pub fn named(view: [i8; 3]) -> String {
    use crate::text::words;
    let side = |a: usize, way: i8| match (a, way) {
        (2, 1) => words!("console", "view_top"),
        (2, _) => words!("console", "view_foot"),
        (_, 1) => words!("console", "view_high", axis = ["x", "y"][a]),
        (_, _) => words!("console", "view_low", axis = ["x", "y"][a]),
    };
    let sides: Vec<String> = (0..3).filter(|a| view[*a] != 0).map(|a| side(a, view[a])).collect();
    let place = match sides.len() {
        1 => words!("console", "view_face"),
        2 => words!("console", "view_edge"),
        _ => words!("console", "view_corner"),
    };
    words!("console", "view_at", place = place, sides = sides.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "dev")]
    use brickwright_core::document::Document;

    /// Every form has a preview built in, and a choice is kept as its word.
    #[test]
    fn every_form_has_a_preview() {
        let built = Previews::read(BUILT_IN).expect("the built-in previews");
        for key in Form::KEYS {
            assert!(built.0.contains_key(key), "{key} has no preview");
        }
        assert!(BUILT_IN.contains("\"profile\": \"tube\""), "{BUILT_IN}");
    }

    /// A file's text reads back as the previews it was written from, and
    /// each place round a box is seen from as it should be.
    #[cfg(feature = "dev")]
    #[test]
    fn a_preview_reads_back_as_written() {
        let built = Previews::read(BUILT_IN).expect("the built-in previews");
        let mut previews = built.clone();
        let mut torus = Form::new("torus").unwrap();
        torus.set(0, 14);
        previews.set(&torus, [1, 0, 1]);
        let read = Previews::read(&previews.text()).unwrap();
        assert_eq!(read, previews);
        assert_eq!(read.form("torus").unwrap().get(0), 14);
        let [turn, tilt] = read.view("torus", [0.0; 3], [2.0; 3]);
        assert_eq!((turn, tilt), (0.0, 45.0), "from the middle of an edge");
        // An arch's top corner leans towards its front, its thinnest side.
        let [turn, _] = corner_of(&read, "arch", [-24.0, -3.0, 0.0], [24.0, 3.0, 34.0]);
        assert!((-75.0..-65.0).contains(&turn), "an arch's corner from {turn} degrees round");
        // A flat form's corner is seen as a cube's is, 35 degrees up, not
        // edge on as its box's own corner would see it.
        let mut corner = read.clone();
        corner.set(&Form::new("spline").unwrap(), [1, -1, 1]);
        let [_, tilt] = corner.view("spline", [0.0, 0.0, 0.0], [48.0, 48.0, 1.0]);
        assert!((tilt - 35.26).abs() < 0.01, "a path's corner from {tilt} degrees up");
        // A form's settings as its table has them are not written.
        previews.set(&Form::new("cube").unwrap(), [1, -1, 1]);
        let file: serde_json::Value = serde_json::from_str(&previews.text()).unwrap();
        assert_eq!(file["cube"], serde_json::json!({ "view": [1, -1, 1] }));
    }

    /// A run of numbered settings set alike is one line, and reads back
    /// as each of them; a range that is no range is refused.
    #[cfg(feature = "dev")]
    #[test]
    fn settings_set_alike_in_a_row_are_one_line() {
        let mut path = Form::new("bezier").unwrap();
        for anchor in 1..=4 {
            path.set(path.index(&format!("in_y_{anchor}")).unwrap(), 9);
        }
        path.set(path.index("in_x_2").unwrap(), 7);
        path.settle();
        let mut previews = Previews::read("{}").unwrap();
        previews.set(&path, [0, 0, 1]);
        let text = previews.text();
        assert!(text.contains("\"in_y_1-4\": 9") && text.contains("\"in_x_2\": 7"), "{text}");
        assert_eq!(Previews::read(&text).unwrap().form("bezier"), Some(path));
        for (range, said) in [
            ("in_y_4-1", "no range"),
            ("in_y_1-5000", "no range"),
            ("in_y_30-40", "no setting in_y_33"),
        ] {
            let text = format!(
                "{{\"bezier\": {{\"view\": [0, 0, 1], \"settings\": {{\"{range}\": 1}}}}}}"
            );
            let why = Previews::read(&text).unwrap_err();
            assert!(why.contains(said), "{range}: {why}");
        }
    }

    /// A form's picture angles from its top corner in front, to the right.
    #[cfg(feature = "dev")]
    fn corner_of(previews: &Previews, key: &str, low: [f32; 3], high: [f32; 3]) -> [f32; 2] {
        let mut previews = previews.clone();
        previews.set(&Form::new(key).unwrap(), [1, -1, 1]);
        previews.view(key, low, high)
    }

    /// Only the settings it takes to make a form again are kept: a path
    /// with four anchors keeps none of those past its fourth, which the
    /// editor sets to where the fourth is.
    #[cfg(feature = "dev")]
    #[test]
    fn a_preview_keeps_only_what_it_takes() {
        let mut path = Form::new("bezier").unwrap();
        path.set(path.index("x_4").unwrap(), 30);
        path.settle();
        let mut previews = Previews::read("{}").unwrap();
        previews.set(&path, [0, 0, 1]);
        let kept: Vec<&str> =
            previews.0["bezier"].settings.iter().map(|(at, _)| path.settings()[*at].key).collect();
        assert_eq!(kept, ["x_4"]);
        assert_eq!(previews.form("bezier"), Some(path));
    }

    /// Writing one form's preview keeps the file's others, and a file
    /// that is not previews is left as it was.
    #[cfg(feature = "dev")]
    #[test]
    fn writing_one_preview_keeps_the_others() {
        let path =
            std::env::temp_dir().join(format!("brickwright-previews-{}.json", std::process::id()));
        let mut earlier = Previews::read("{}").unwrap();
        earlier.set(&Form::new("cone").unwrap(), [0, 0, 1]);
        std::fs::write(&path, earlier.text()).unwrap();
        let mut now = Previews::read("{}").unwrap();
        let mut torus = Form::new("torus").unwrap();
        torus.set(0, 14);
        now.set(&torus, [1, 0, 0]);
        write_into(&now, &path, "torus").unwrap();
        let written = Previews::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!((written.0["cone"].view, written.0["torus"].view), ([0, 0, 1], [1, 0, 0]));
        assert_eq!(written.form("torus").unwrap().get(0), 14);
        std::fs::write(&path, "not previews").unwrap();
        assert!(write_into(&now, &path, "torus").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not previews");
        std::fs::remove_file(&path).unwrap();
    }

    /// A file with a form, a setting, a value or a camera there is not
    /// is refused, and says which.
    #[test]
    fn a_file_with_what_there_is_not_is_refused() {
        for (text, said) in [
            ("[]", "not an object"),
            ("{\"dodecahedron\": {\"view\": [0, 0, 1]}}", "dodecahedron is not a form"),
            ("{\"cube\": {\"view\": [0, 0, 1], \"settings\": {\"girth\": 2}}}", "no setting girth"),
            ("{\"cube\": {\"view\": [0, 0, 1], \"settings\": {\"width\": -4}}}", "not a value"),
            ("{\"cube\": {}}", "not one of its box's"),
            ("{\"cube\": {\"view\": [0, 0, 0]}}", "not one of its box's"),
            ("{\"cube\": {\"view\": [2, 0, 0]}}", "not one of its box's"),
            ("{\"cube\": {\"view\": [0, 0, 1], \"colour\": 3}}", "neither settings nor view"),
            ("{\"torus\": {\"view\": [0, 0, 1], \"settings\": {\"profile\": 1}}}", "not a value"),
            (
                "{\"torus\": {\"view\": [0, 0, 1], \"settings\": {\"profile\": \"oval\"}}}",
                "not a value",
            ),
        ] {
            let why = Previews::read(text).unwrap_err();
            assert!(why.contains(said), "{text}: {why}");
        }
    }

    /// A place round a turned form's box is the place round its own: a
    /// form turned a quarter about z, so that its own x is along the
    /// grid's y, is pictured from its own high x when the grid's high y
    /// is chosen, or its low x if that axis is flipped too.
    #[cfg(feature = "dev")]
    #[test]
    fn a_place_on_the_grid_is_the_forms_own() {
        assert_eq!(places().count(), 26);
        let mut placed = Document::of(Form::new("cube").unwrap()).forms()[0];
        assert_eq!(own_view(&placed, [1, -1, 1]), [1, -1, 1]);
        let turned = |q: &u8| ORIENTATIONS[*q as usize].axis == [1, 0, 2];
        placed.quarter = (0..24u8).find(turned).expect("a quarter turn about z");
        let way = if ORIENTATIONS[placed.quarter as usize].flip >> 1 & 1 == 1 { -1 } else { 1 };
        assert_eq!(own_view(&placed, [0, 1, 0]), [way, 0, 0]);
        placed.flip = 1;
        assert_eq!(own_view(&placed, [0, 1, 0]), [-way, 0, 0]);
    }
}
