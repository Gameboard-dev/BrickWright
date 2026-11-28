//! What each form starts as, and how its picture in the panel is taken.
//!
//! A form starts with the usual values of its table, but where its preview
//! says otherwise. The previews are kept in `assets/previews.json`, which
//! is built into the editor: each form's settings that differ from its
//! table, and where the camera stands for its picture. A form that has no
//! preview starts as its table says, and is pictured from in front, to the
//! right and a little above, as every form was before it had a preview.
//!
//! The camera for a picture stands at the middle of one of the six faces
//! of the form's box or at one of its eight corners, as far off as takes
//! the whole form in, and looks at the box's middle. It is written as
//! which way it is from the middle along x, y and z: `[1, -1, 1]` is the
//! corner at the high end of x, the low end of y and the top, and
//! `[0, 0, 1]` is over the middle of the top.
//!
//! `/set_preview` (see [`crate::console`]) makes the selected form, as it
//! is now, its kind's preview, seen from the face or corner nearest the
//! camera. It rewrites the file in the source folder the editor was built
//! from, so that the change can be committed. A build from anywhere else
//! has no such folder, and says so.

use brickwright_core::document::{turned, Document, Placed};
use brickwright_core::form::Form;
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

/// Where the camera stands for a form with no preview of its own, as
/// `--view` gives it: round to the right of the front, a little above, and
/// as far off as takes the whole form in. A corner of the box would see a
/// flat form, such as a circle, all but edge on.
pub const UNSET: [f32; 3] = [-60.0, 25.0, 1.0];

/// One form's preview: its settings that differ from its table, by their
/// place in it, and where the camera stands for its picture.
#[derive(Clone, Debug, PartialEq)]
struct Preview {
    settings: Vec<(usize, i64)>,
    view: Option<[i8; 3]>,
}

/// Every form's preview, by the form's key.
#[derive(Clone, Debug, PartialEq)]
pub struct Previews(BTreeMap<&'static str, Preview>);

impl Default for Previews {
    /// The previews built into the editor. A file that cannot be read is
    /// a fault of the build, which a test catches; the forms then start
    /// as their tables say.
    fn default() -> Previews {
        Previews::read(BUILT_IN).unwrap_or_else(|why| {
            crate::log("warn", &format!("the built-in previews were not used: {why}."));
            Previews(BTreeMap::new())
        })
    }
}

/// Whether a camera's place is a face's middle or a corner: one of x, y
/// and z set and the others none, or all three set.
fn is_view(view: [i8; 3]) -> bool {
    let set = view.iter().filter(|way| **way != 0).count();
    view.iter().all(|way| (-1..=1).contains(way)) && (set == 1 || set == 3)
}

impl Previews {
    /// The previews in a file's text. Every form, setting and value must
    /// be one there is, and every camera a face's middle or a corner.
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
            if let Some(other) =
                entry.keys().find(|field| !["settings", "view"].contains(&field.as_str()))
            {
                return Err(format!("{key} has {other}, which is neither settings nor view"));
            }
            let way =
                |value: &serde_json::Value| value.as_i64().and_then(|way| i8::try_from(way).ok());
            let view = match entry.get("view") {
                None => None,
                Some(view) => {
                    let ways: Option<Vec<i8>> =
                        view.as_array().map(|ways| ways.iter().map(way).collect()).flatten();
                    let view = ways.and_then(|ways| <[i8; 3]>::try_from(ways).ok());
                    let view = view.filter(|view| is_view(*view)).ok_or_else(|| {
                        format!(
                            "{key}'s view is not a face's middle or a corner, such as [1, -1, 1]"
                        )
                    })?;
                    Some(view)
                }
            };
            let mut settings = Vec::new();
            let given = entry.get("settings").map(|given| {
                given.as_object().ok_or_else(|| format!("{key}'s settings are not an object"))
            });
            for (name, value) in given.transpose()?.into_iter().flatten() {
                let at =
                    form.index(name).ok_or_else(|| format!("a {key} has no setting {name}"))?;
                let setting = form.settings()[at];
                let value = value.as_i64().filter(|value| setting.kind.clamp(*value) == *value);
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
        let mut form = Form::new(key)?;
        if let Some(preview) = self.0.get(form.key()) {
            preview.settings.iter().for_each(|&(at, value)| form.set(at, value));
            form.settle();
        }
        Some(form)
    }

    /// Where the camera stands for a form's picture: `--view`'s turn,
    /// tilt and distance for a box from `low` to `high`.
    pub fn view(&self, key: &str, low: [f32; 3], high: [f32; 3]) -> [f32; 3] {
        let view = self.0.get(key).and_then(|preview| preview.view);
        view.map_or(UNSET, |view| angles(view, low, high))
    }

    /// Makes `form`, as it is, its kind's preview, pictured from `view`.
    pub fn set(&mut self, form: &Form, view: [i8; 3]) {
        let usual = Form::new(form.key()).expect("a form's own key");
        let settings = (0..form.settings().len())
            .filter(|at| form.get(*at) != usual.get(*at))
            .map(|at| (at, form.get(at)))
            .collect();
        self.0.insert(form.key(), Preview { settings, view: Some(view) });
    }

    /// The file's text: a form a block, its settings a line each in the
    /// order of its table.
    pub fn text(&self) -> String {
        let entry = |(key, preview): (&&str, &Preview)| {
            let table = Form::new(key).expect("a form's own key").settings();
            let lines: Vec<String> = preview
                .settings
                .iter()
                .map(|&(at, value)| format!("      \"{}\": {value}", table[at].key))
                .collect();
            let view = match preview.view {
                Some(view) => {
                    let ways = view.map(|way| way.to_string()).join(", ");
                    format!("\n    \"view\": [{ways}],")
                }
                None => String::new(),
            };
            let settings = match lines.is_empty() {
                true => "{}".to_string(),
                false => format!("{{\n{}\n    }}", lines.join(",\n")),
            };
            format!("  \"{key}\": {{{view}\n    \"settings\": {settings}\n  }}")
        };
        let entries: Vec<String> = self.0.iter().map(entry).collect();
        match entries.is_empty() {
            true => "{}\n".to_string(),
            false => format!("{{\n{}\n}}\n", entries.join(",\n")),
        }
    }

    /// Writes one form's preview into the file in the source folder, and
    /// leaves the file's other previews as the file has them. Says where.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(&self, key: &str) -> Result<String, String> {
        self.write_into(std::path::Path::new(SOURCE), key)
    }

    /// The same, into the previews file at `path`. A file that cannot be
    /// read as previews is left as it is.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_into(&self, path: &std::path::Path, key: &str) -> Result<String, String> {
        let file = path.display().to_string();
        let unwritable = |why: String| {
            crate::text::console("preview_unwritable")
                .replace("{file}", &file)
                .replace("{why}", &why)
        };
        let text = std::fs::read_to_string(path).map_err(|why| unwritable(why.to_string()))?;
        let mut kept = Previews::read(&text).map_err(unwritable)?;
        let preview = self.0.get(key).ok_or_else(|| unwritable(format!("{key} has no preview")))?;
        kept.0.insert(Form::new(key).expect("a form's own key").key(), preview.clone());
        std::fs::write(path, kept.text()).map_err(|why| unwritable(why.to_string()))?;
        Ok(file)
    }

    /// A web page has no source folder to write.
    #[cfg(target_arch = "wasm32")]
    pub fn write(&self, _key: &str) -> Result<String, String> {
        Err(crate::text::console("preview_web"))
    }
}

/// The camera's turn round a box and its tilt above the ground, in
/// degrees, as `--view` gives them, for it to stand at `view` of the box
/// from `low` to `high`, as far off as takes it in.
pub fn angles(view: [i8; 3], low: [f32; 3], high: [f32; 3]) -> [f32; 3] {
    let toward: [f32; 3] =
        std::array::from_fn(|a| view[a] as f32 * (high[a] - low[a]).max(1.0) / 2.0);
    let turn = toward[1].atan2(toward[0]).to_degrees();
    let tilt = toward[2].atan2(toward[0].hypot(toward[1])).to_degrees();
    [turn, tilt, 1.0]
}

/// Of the six faces' middles and the eight corners of a form's box, the one
/// nearest the way from the box's middle to the camera at `eye`: by the
/// angle between the two ways, as the form's own frame has them. The form
/// may be turned, flipped and on a turned grid; its picture is taken of it
/// as it is in its own frame.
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
    match sides.len() {
        1 => format!("the middle of the face at {}", sides[0]),
        _ => format!("the corner at {}", sides.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The previews built in are sound, and a file's text reads back as
    /// the previews it was written from.
    #[test]
    fn the_previews_read_back_as_they_were_written() {
        let built = Previews::read(BUILT_IN).expect("the built-in previews");
        let mut previews = built.clone();
        let mut torus = Form::new("torus").unwrap();
        torus.set(0, 14);
        previews.set(&torus, [0, 0, 1]);
        let read = Previews::read(&previews.text()).unwrap();
        assert_eq!(read, previews);
        assert_eq!(read.form("torus").unwrap().get(0), 14);
        assert_eq!(read.view("torus", [0.0; 3], [2.0; 3])[1], 90.0, "from over the top");
        assert_eq!(read.view("cone", [0.0; 3], [2.0; 3]), UNSET, "as before, with none");
        // A form's settings as its table has them are not written.
        let usual = Form::new("cube").unwrap();
        previews.set(&usual, [1, -1, 1]);
        assert!(previews
            .text()
            .contains("\"cube\": {\n    \"view\": [1, -1, 1],\n    \"settings\": {}"));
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
        now.write_into(&path, "torus").unwrap();
        let written = Previews::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let view = |key| written.view(key, [0.0; 3], [2.0; 3]);
        assert_eq!((view("cone")[1], view("torus")), (90.0, [0.0, 0.0, 1.0]));
        assert_eq!(written.form("torus").unwrap().get(0), 14);
        std::fs::write(&path, "not previews").unwrap();
        assert!(now.write_into(&path, "torus").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not previews");
        std::fs::remove_file(&path).unwrap();
    }

    /// A file with a form, a setting, a value or a camera there is not
    /// is refused, and says which.
    #[test]
    fn a_file_with_what_there_is_not_is_refused() {
        for (text, said) in [
            ("[]", "not an object"),
            ("{\"dodecahedron\": {}}", "dodecahedron is not a form"),
            ("{\"cube\": {\"settings\": {\"girth\": 2}}}", "no setting girth"),
            ("{\"cube\": {\"settings\": {\"width\": -4}}}", "not a value"),
            ("{\"cube\": {\"view\": [1, 1, 0]}}", "not a face's middle or a corner"),
            ("{\"cube\": {\"view\": [2, 0, 0]}}", "not a face's middle or a corner"),
            ("{\"cube\": {\"colour\": 3}}", "neither settings nor view"),
        ] {
            let why = Previews::read(text).unwrap_err();
            assert!(why.contains(said), "{text}: {why}");
        }
    }

    /// The camera is snapped to the face or corner nearest it, in the
    /// form's own frame: a form turned a quarter about z is seen from the
    /// face that is turned to the camera.
    #[test]
    fn the_camera_is_snapped_to_the_nearest_face_or_corner() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let placed = document.forms()[0];
        let middle = |placed: &Placed| {
            let (low, high) = placed.bounds();
            std::array::from_fn::<f32, 3, _>(|a| (low[a] + high[a]) as f32 / 2.0)
        };
        let at = middle(&placed);
        let from = |document: &Document, way: [f32; 3]| {
            let placed = document.forms()[0];
            seen_from(document, &placed, std::array::from_fn(|a| at[a] + way[a]))
        };
        assert_eq!(from(&document, [100.0, -90.0, 80.0]), Some([1, -1, 1]));
        assert_eq!(from(&document, [0.0, 0.0, 100.0]), Some([0, 0, 1]));
        assert_eq!(from(&document, [100.0, 10.0, 5.0]), Some([1, 0, 0]));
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
        // From a corner, the camera looks down from the corner it names.
        let [turn, tilt, _] = angles([1, -1, 1], [0.0; 3], [10.0; 3]);
        assert!((turn + 45.0).abs() < 1e-4 && (tilt - 35.264).abs() < 1e-2, "{turn} {tilt}");
    }
}
