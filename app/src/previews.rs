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
//! `/set_preview` (see [`crate::console`]) makes the selected form, as it
//! is now, its kind's preview, seen from the face, edge or corner nearest
//! the camera. It rewrites the file in the source folder the editor was
//! built from, so that the change can be committed. An editor built
//! anywhere else has no such folder, and has no such command.

use brickwright_core::document::{turned, Document, Placed};
use brickwright_core::form::{Form, Kind};
use brickwright_core::shape::ORIENTATIONS;
use std::collections::BTreeMap;

/// The previews built into the editor.
const BUILT_IN: &str = include_str!("../assets/previews.json");

/// The file in the source folder that `/set_preview` writes. It is fixed
/// when the editor is built, and never taken from a setting.
#[cfg(not(target_arch = "wasm32"))]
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
            crate::log("warn", &format!("the built-in previews were not used: {why}."));
            Previews(BTreeMap::new())
        })
    }
}

/// Whether a camera's place is one of a box's: each of x, y and z is the
/// low end, the middle or the high end, and not all three the middle.
fn is_view(view: [i8; 3]) -> bool {
    view.iter().all(|way| (-1..=1).contains(way)) && view != [0; 3]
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
        if text.len() > MOST_BYTES {
            return Err(format!("it is larger than {MOST_BYTES} bytes"));
        }
        let file: serde_json::Value =
            serde_json::from_str(text).map_err(|why| format!("it is not JSON: {why}"))?;
        let forms = file.as_object().ok_or("it is not an object of forms")?;
        let mut previews = BTreeMap::new();
        for (key, entry) in forms {
            let form = Form::new(key).ok_or_else(|| format!("{key} is not a form"))?;
            let entry = entry.as_object().ok_or_else(|| format!("{key} is not an object"))?;
            let fields = ["settings", "view"];
            if let Some(other) = entry.keys().find(|field| !fields.contains(&field.as_str())) {
                return Err(format!("{key} has {other}, which is neither settings nor view"));
            }
            let way =
                |value: &serde_json::Value| value.as_i64().and_then(|way| i8::try_from(way).ok());
            let ways = entry.get("view").and_then(|view| view.as_array());
            let view = ways.and_then(|ways| ways.iter().map(way).collect::<Option<Vec<i8>>>());
            let view =
                view.and_then(|view| <[i8; 3]>::try_from(view).ok()).filter(|view| is_view(*view));
            let view = view.ok_or_else(|| {
                format!("{key}'s view is not one of its box's faces, edges or corners, such as [1, -1, 1]")
            })?;
            let given = entry.get("settings").map(|given| {
                given.as_object().ok_or_else(|| format!("{key}'s settings are not an object"))
            });
            let mut settings = Vec::new();
            for (name, value) in given.transpose()?.into_iter().flatten() {
                let at =
                    form.index(name).ok_or_else(|| format!("a {key} has no setting {name}"))?;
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
                    value.ok_or_else(|| format!("{key}'s {name} is not a value it can have"))?;
                settings.push((at, value));
            }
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
    pub fn view(&self, key: &str, low: [f32; 3], high: [f32; 3]) -> [f32; 3] {
        let view = self.0.get(key).map_or([1, -1, 1], |preview| preview.view);
        let toward: [f32; 3] =
            std::array::from_fn(|a| view[a] as f32 * (high[a] - low[a]).max(1.0) / 2.0);
        let turn = toward[1].atan2(toward[0]).to_degrees();
        let tilt = toward[2].atan2(toward[0].hypot(toward[1])).to_degrees();
        [turn, tilt, 1.0]
    }

    /// Makes `form`, as it is, its kind's preview, pictured from `view`.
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

    /// The file's text: a form a block, its settings a line each in the
    /// order of its table.
    pub fn text(&self) -> String {
        let entry = |(key, preview): (&&str, &Preview)| {
            let table = Form::new(key).expect("a form's own key").settings();
            let lines: Vec<String> = preview
                .settings
                .iter()
                .map(|&(at, value)| {
                    let written = match table[at].kind {
                        Kind::Choice(words) => format!("\"{}\"", words[value as usize]),
                        _ => value.to_string(),
                    };
                    format!("      \"{}\": {written}", table[at].key)
                })
                .collect();
            let view = preview.view.map(|way| way.to_string()).join(", ");
            // A form that starts as its table says has no settings.
            match lines.is_empty() {
                true => format!("  \"{key}\": {{ \"view\": [{view}] }}"),
                false => format!(
                    "  \"{key}\": {{\n    \"view\": [{view}],\n    \"settings\": {{\n{}\n    }}\n  }}",
                    lines.join(",\n")
                ),
            }
        };
        let entries: Vec<String> = self.0.iter().map(entry).collect();
        match entries.is_empty() {
            true => "{}\n".to_string(),
            false => format!("{{\n{}\n}}\n", entries.join(",\n")),
        }
    }
}

/// Whether `/set_preview` can write the previews: whether the editor runs
/// where the source folder it was built from is.
pub fn writable() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return std::path::Path::new(SOURCE).is_file();
    #[cfg(target_arch = "wasm32")]
    false
}

/// Writes one form's preview into the file in the source folder, and
/// leaves the file's other previews as the file has them. Says where.
#[cfg(not(target_arch = "wasm32"))]
pub fn write(previews: &Previews, key: &str) -> Result<String, String> {
    write_into(previews, std::path::Path::new(SOURCE), key)
}

/// A web page writes no files, and has no `/set_preview` to ask it to.
#[cfg(target_arch = "wasm32")]
pub fn write(_: &Previews, _: &str) -> Result<String, String> {
    Err(crate::text::console("preview_web"))
}

/// The same, into the previews file at `path`. A file that cannot be read
/// as previews is left as it is.
#[cfg(not(target_arch = "wasm32"))]
fn write_into(previews: &Previews, path: &std::path::Path, key: &str) -> Result<String, String> {
    let file = path.display().to_string();
    let unwritable = |why: String| {
        crate::text::console("preview_unwritable").replace("{file}", &file).replace("{why}", &why)
    };
    let text = std::fs::read_to_string(path).map_err(|why| unwritable(why.to_string()))?;
    let mut kept = Previews::read(&text).map_err(unwritable)?;
    let preview = previews.0.get(key).ok_or_else(|| unwritable(format!("{key} has no preview")))?;
    kept.0.insert(Form::new(key).expect("a form's own key").key(), preview.clone());
    std::fs::write(path, kept.text()).map_err(|why| unwritable(why.to_string()))?;
    Ok(file)
}

/// Of the places round a form's box (see [`is_view`]), the one nearest the
/// way from the box's middle to the camera at `eye`: by the angle between
/// the two ways, as the form's own frame has them. The form may be
/// turned, flipped and on a turned grid; its picture is taken of it as it
/// is in its own frame.
pub fn seen_from(document: &Document, placed: &Placed, eye: [f32; 3]) -> Option<[i8; 3]> {
    let grid = document.grid(placed.grid)?;
    let (low, high) = placed.bounds();
    let middle: [f32; 3] =
        std::array::from_fn(|a| placed.at[a] as f32 + (low[a] + high[a]) as f32 / 2.0);
    let middle = grid.in_world(middle);
    let way: [f32; 3] = std::array::from_fn(|a| eye[a] - middle[a]);
    // Into the grid's frame: the grid's turn undone.
    let back = [-grid.turn[0], -grid.turn[1], -grid.turn[2], grid.turn[3]];
    let on_grid = turned(back, way);
    // Into the form's own: axis `i` of the grid is the form's axis
    // `axis[i]`, the other way if flipped, and the other way again if the
    // form is flipped along it.
    let turn = ORIENTATIONS[placed.quarter as usize % 24];
    let mut own = [0.0f32; 3];
    for i in 0..3 {
        let axis = turn.axis[i] as usize;
        let flipped = (turn.flip >> i ^ placed.flip >> axis) & 1 == 1;
        own[axis] = if flipped { -on_grid[i] } else { on_grid[i] };
    }
    let (low, high) = placed.form.bounds();
    let half: [f32; 3] = std::array::from_fn(|a| (high[a] - low[a]).max(1) as f32 / 2.0);
    let length = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
    let cosine = |view: [i8; 3]| {
        let at: [f32; 3] = std::array::from_fn(|a| view[a] as f32 * half[a]);
        (0..3).map(|a| at[a] * own[a]).sum::<f32>() / length(at) / length(own)
    };
    let ways = [-1i8, 0, 1];
    let all =
        ways.into_iter().flat_map(|x| ways.into_iter().flat_map(move |y| ways.map(|z| [x, y, z])));
    all.filter(|view| is_view(*view)).max_by(|a, b| cosine(*a).total_cmp(&cosine(*b)))
}

/// A camera's place in words, for saying where a picture is taken from.
pub fn named(view: [i8; 3]) -> String {
    let side = |a: usize, way: i8| match (a, way) {
        (2, 1) => "the top".to_string(),
        (2, _) => "the foot".to_string(),
        (_, 1) => format!("high {}", ["x", "y"][a]),
        (_, _) => format!("low {}", ["x", "y"][a]),
    };
    let sides: Vec<String> = (0..3).filter(|a| view[*a] != 0).map(|a| side(a, view[a])).collect();
    let place = ["the middle of the face", "the middle of the edge", "the corner"][sides.len() - 1];
    format!("{place} at {}", sides.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every form has a preview built in, and a file's text reads back as
    /// the previews it was written from.
    #[test]
    fn every_form_has_a_preview_that_reads_back_as_written() {
        let built = Previews::read(BUILT_IN).expect("the built-in previews");
        for key in Form::KEYS {
            assert!(built.0.contains_key(key), "{key} has no preview");
        }
        let mut previews = built.clone();
        let mut torus = Form::new("torus").unwrap();
        torus.set(0, 14);
        previews.set(&torus, [1, 0, 1]);
        let read = Previews::read(&previews.text()).unwrap();
        assert_eq!(read, previews);
        assert_eq!(read.form("torus").unwrap().get(0), 14);
        // A choice is its word.
        assert!(BUILT_IN.contains("\"profile\": \"tube\""), "{BUILT_IN}");
        let [turn, tilt, _] = read.view("torus", [0.0; 3], [2.0; 3]);
        assert_eq!((turn, tilt), (0.0, 45.0), "from the middle of an edge");
        // A form's settings as its table has them are not written.
        previews.set(&Form::new("cube").unwrap(), [1, -1, 1]);
        assert!(previews.text().contains("\"cube\": { \"view\": [1, -1, 1] }"));
    }

    /// Only the settings it takes to make a form again are kept: a path
    /// with four anchors keeps none of those past its fourth, which the
    /// editor sets to where the fourth is.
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

    /// The camera is snapped to the face, edge or corner nearest it, in
    /// the form's own frame: a form turned a quarter about z is seen from
    /// the face that is turned to the camera.
    #[test]
    fn the_camera_is_snapped_to_the_nearest_face_edge_or_corner() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let placed = document.forms()[0];
        let (low, high) = placed.bounds();
        let at: [f32; 3] = std::array::from_fn(|a| (low[a] + high[a]) as f32 / 2.0);
        let from = |document: &Document, way: [f32; 3]| {
            let placed = document.forms()[0];
            seen_from(document, &placed, std::array::from_fn(|a| at[a] + way[a]))
        };
        assert_eq!(from(&document, [100.0, -90.0, 80.0]), Some([1, -1, 1]));
        assert_eq!(from(&document, [0.0, 0.0, 100.0]), Some([0, 0, 1]));
        assert_eq!(from(&document, [100.0, 10.0, 5.0]), Some([1, 0, 0]));
        assert_eq!(from(&document, [100.0, 5.0, 95.0]), Some([1, 0, 1]));
        // Turned so that its own x is along the grid's y: seen from the
        // grid's high y, it is seen from its own high x, or low x if that
        // axis is flipped too.
        let turned = |q: &u8| ORIENTATIONS[*q as usize].axis == [1, 0, 2];
        let quarter = (0..24u8).find(turned).expect("a quarter turn about z");
        document.change(placed.id, |placed| placed.quarter = quarter);
        let way = if ORIENTATIONS[quarter as usize].flip >> 1 & 1 == 1 { -1 } else { 1 };
        assert_eq!(from(&document, [0.0, 100.0, 0.0]), Some([way, 0, 0]));
        // Flipped along its own x as well, the other way.
        document.change(placed.id, |placed| placed.flip = 1);
        assert_eq!(from(&document, [0.0, 100.0, 0.0]), Some([-way, 0, 0]));
    }
}
