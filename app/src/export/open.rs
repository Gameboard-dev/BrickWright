//! Reading the game's files back: a prefab (`.brz`) or a world (`.brdb`).
//!
//! A file Brickwright wrote carries its own record of the forms it was
//! built from (see [`super::RECORD`]). That record is what is opened, and
//! the file's bricks are not looked at: they are only what the record
//! builds. The game does not read the record, and a file with one is as
//! much the game's as any other.
//!
//! A file made in the game has no record, and its bricks are read: each
//! brick the editor has a shape for comes in as it is, and the rest are
//! left out and counted by the game's name for them, for whoever opened
//! the file to be told.
//!
//! A file is input from outside the program: its size and the number of
//! bricks read from it are bounded, and the record in it is read as any
//! save is, by an allowlist of keys.

use super::{asset, MATERIALS, RECORD};
use crate::editor::materials::slider;
use crate::editor::stage::Built;
use crate::places::{read_at_most, Unread};
use crate::task::Progress;
use crate::text::words;
use brdb::{BrFsReader, BrReader, Brdb, BrickType, Brz, IntoReader};
use brickwright_core::brick::shape::{shape, Mask, ORIENTATIONS};
use brickwright_core::brick::{alpha, within_reach};
use brickwright_core::document::Document;
use brickwright_core::Brick;
use std::collections::BTreeMap;
use std::path::Path;

/// The largest file opened, in bytes.
const MOST_BYTES: u64 = 1 << 30;

/// The most bricks read from a file with no record, or built from the
/// record in a file. The editor is measured quick with this many: the 1.6
/// million brick landscape builds in about 0.7 s and draws in about 2 ms
/// a frame on a graphics card (`docs/renderer.md`), and 2 million bricks
/// take about 50 MB as the editor keeps them (24 bytes each).
const MOST_BRICKS: usize = 2_000_000;

/// The kinds of file opened, by the end of their names.
pub const KINDS: [&str; 2] = ["brz", "brdb"];

/// What a file came to.
#[derive(Debug, Default)]
pub struct Opened {
    /// The forms of Brickwright's own record, if the file has one.
    pub document: Option<Document>,
    /// The record's forms as built to count their bricks, in its order,
    /// for the editor to show without building them again (see
    /// [`crate::editor::stage::Stage::take_built`]).
    pub built: Vec<Built>,
    /// With no record: the bricks of the world's own grid that the editor
    /// has a shape for.
    pub bricks: Vec<Brick>,
    /// The bricks left out, by the game's name for them, with how many of
    /// each: the most first.
    pub left_out: Vec<(String, usize)>,
    /// Bricks on grids of their own, which are not read yet.
    pub apart: usize,
}

/// Whether a path is a file this opens.
pub fn takes(path: &Path) -> bool {
    path.extension().is_some_and(|end| KINDS.iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

/// Opens a prefab or a world, by the end of its name, saying how far it
/// has got as it reads.
pub fn file(path: &Path, progress: &Progress) -> Result<Opened, String> {
    let name = path.display();
    let failed = |why: String| words!("export", "unopened", file = name, why = why);
    let unread = |unread: Unread| match unread {
        Unread::Failed(e) => e.to_string(),
        Unread::Large(size) => words!("export", "large_file", size = size, most = MOST_BYTES),
    };
    let world = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("brdb"));
    let opened = match world {
        // SQLite reads a world from its path, a page at a time, so its
        // size is what is checked here.
        true => match std::fs::metadata(path).map(|found| found.len()) {
            Err(e) => Err(e.to_string()),
            Ok(size) if size > MOST_BYTES => Err(unread(Unread::Large(size))),
            Ok(_) => Brdb::open_readonly(path)
                .map_err(|e| e.to_string())
                .and_then(|file| read(&file.into_reader(), progress)),
        },
        false => read_at_most(path, MOST_BYTES).map_err(unread).and_then(|bytes| prefab(&bytes, progress)),
    };
    opened.map_err(failed)
}

/// Opens a prefab from its bytes.
pub fn prefab(bytes: &[u8], progress: &Progress) -> Result<Opened, String> {
    let file = Brz::read_slice(bytes).map_err(|e| words!("export", "not_prefab", why = e))?;
    read(&file.into_reader(), progress)
}

fn read<T: BrFsReader>(file: &BrReader<T>, progress: &Progress) -> Result<Opened, String> {
    // Brickwright's own record, if there is one, is the whole of it.
    if let Ok(record) = file.read_file(RECORD) {
        let (document, built) = recorded(record, MOST_BRICKS, progress)?;
        return Ok(Opened { document: Some(document), built, ..Opened::default() });
    }
    let unread = |e: brdb::BrError| words!("export", "unread_bricks", why = e);
    let data = file.read_global_data().map_err(unread)?;
    let mut opened = Opened::default();
    let mut left: BTreeMap<String, usize> = BTreeMap::new();
    // Grids of their own are counted and not read: a prefab with none has
    // no list of them.
    let count = |grid: usize| {
        let chunks = file.brick_chunk_index(grid).unwrap_or_default();
        chunks.iter().map(|chunk| chunk.num_bricks as usize).fold(0, usize::saturating_add)
    };
    for chunk in file.entity_chunk_index().unwrap_or_default() {
        let entities = file.entity_chunk(chunk).unwrap_or_default();
        let apart = entities.iter().filter_map(|entity| entity.id).map(count);
        opened.apart = apart.fold(opened.apart, usize::saturating_add);
    }
    // The world's own grid is grid 1. A file all on grids of its own has
    // nothing of it.
    let chunks = file.brick_chunk_index(1).unwrap_or_default();
    let many = words!("export", "many_bricks", most = MOST_BRICKS);
    let said = chunks.iter().map(|chunk| chunk.num_bricks as usize).fold(0, usize::saturating_add);
    if said > MOST_BRICKS {
        return Err(many);
    }
    // The counts are the file's word. The bricks are counted again as they
    // are read, so that a file that says fewer than it holds is stopped
    // there too, before it fills the memory.
    let mut read = 0usize;
    let count = chunks.len() as f32;
    for (done, chunk) in chunks.into_iter().enumerate() {
        progress.set(done as f32 / count);
        let bricks = file.brick_chunk_soa(1, chunk.index).map_err(unread)?;
        for brick in bricks.iter_bricks(chunk.index, data.clone()) {
            let brick = brick.map_err(|e| unread(e.into()))?;
            read += 1;
            if read > MOST_BRICKS {
                return Err(many);
            }
            match ours(&brick) {
                Some(brick) => opened.bricks.push(brick),
                None => {
                    let name = match &brick.asset {
                        BrickType::Basic(name) | BrickType::Procedural { asset: name, .. } => name,
                    };
                    *left.entry(name.to_string()).or_default() += 1;
                },
            }
        }
    }
    opened.left_out = left.into_iter().collect();
    opened.left_out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(opened)
}

/// The forms of Brickwright's own record, if they build no more than
/// `most` bricks, with each form as built.
///
/// Each form's settings are bounded, but a record of many forms at their
/// largest builds more than the memory holds: 10,000 of the largest
/// spheres come to about 780 million bricks. So the forms are built here,
/// on the task's thread, while the window goes on drawing, and counted one
/// by one. The count stops at the form that passes `most`, so a hostile
/// record costs at most `most` bricks and one form more, and is refused
/// before the editor has any of it. Counting the forms' boxes instead
/// would be quicker, but a box says nothing of how few bricks fill it, and
/// would refuse a single large form the editor builds easily.
///
/// A record that is taken is shown with the forms built here, built as
/// the editor's stage builds them, which then builds none of them again.
/// For a record of 94 forms and 1.9 million bricks, building the forms to
/// count them and again to show them took 4.9 s of the processor; once
/// takes 3.1 s.
fn recorded(record: Vec<u8>, most: usize, progress: &Progress) -> Result<(Document, Vec<Built>), String> {
    if record.len() as u64 > crate::editor::saves::MOST_BYTES {
        return Err(words!("export", "large_record"));
    }
    let text = String::from_utf8(record).map_err(|_| words!("export", "record_not_text"))?;
    let document =
        crate::editor::saves::from_text(&text).map_err(|why| words!("export", "unread_record", why = why))?;
    let (forms, mut bricks, mut built) = (document.forms(), 0usize, Vec::new());
    for (done, placed) in forms.iter().enumerate() {
        progress.set(done as f32 / forms.len() as f32);
        let form = crate::editor::stage::built(*placed);
        let (_, own, parts, _) = &form;
        let counted = own.len() + parts.iter().map(|(_, bricks)| bricks.len()).sum::<usize>();
        bricks = bricks.saturating_add(counted);
        if bricks > most {
            return Err(words!("export", "many_built", most = most));
        }
        built.push(form);
    }
    Ok((document, built))
}

/// The mask of the game's brick of a name as it lies before it is turned,
/// if the editor has a shape of that name.
fn unturned(name: &str) -> Option<Mask> {
    let upright = brickwright_core::brick::shape::UPRIGHT;
    let named = |mask: &Mask| shape(*mask).is_some_and(|s| asset(s.kind) == name && s.orientation == upright);
    (0..=255).find(named)
}

/// The game's brick as one of the editor's, if the editor has its shape:
/// the reverse of [`super::game_brick`].
fn ours(brick: &brdb::Brick) -> Option<Brick> {
    let BrickType::Procedural { asset: name, size } = &brick.asset else { return None };
    let unturned = unturned(name.as_ref())?;
    let turn = brdb::orientation_to_byte(brick.direction, brick.rotation) % 24;
    let turned = ORIENTATIONS[turn as usize];
    // Its half size is given in its own frame, and its place by its
    // middle.
    let own = [size.x, size.y, size.z];
    let half: [u16; 3] = std::array::from_fn(|i| own[turned.axis[i] as usize]);
    if half.contains(&0) {
        return None;
    }
    let middle = [brick.position.x, brick.position.y, brick.position.z];
    // The place and size are the file's word, so they are taken with
    // checked arithmetic, and a corner out of reach is refused as a raw
    // brick file's is: later sums of corners and sizes would wrap.
    let (min, ext) = super::from_centre(middle, half).filter(|(min, _)| within_reach(*min))?;
    let material = MATERIALS.iter().position(|material| **material == brick.material)? as u8;
    let clear = slider(material).map_or(255, |_| alpha(brick.material_intensity));
    Some(Brick {
        min,
        ext,
        shape: turned.mask(unturned),
        material,
        colour: [brick.color.r, brick.color.g, brick.color.b, clear],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Build, Command, Editor};

    /// A prefab the editor writes is opened by its record: the forms come
    /// back as they were, settings, places, turns and all.
    #[test]
    fn a_prefab_written_here_opens_as_its_forms() {
        let mut editor = Editor::default();
        for form in ["arch", "pyramid"] {
            editor.apply(Command::Add { form: form.into(), grid: None, at: None }).unwrap();
        }
        editor.apply(Command::Set { id: 1, key: "kind".into(), value: 1 }).unwrap();
        editor.apply(Command::TurnGrid { grid: 1, turn: [0.0, 0.0, 0.6, 0.8] }).unwrap();
        editor.apply(Command::Material { id: 0, material: 1 }).unwrap();
        let bytes = super::super::prefab_bytes(&editor.build()).unwrap();
        let opened = prefab(&bytes, &Progress::default()).unwrap();
        let document = opened.document.expect("its record");
        assert_eq!(document.forms(), editor.document.forms());
        assert_eq!(document.grids(), editor.document.grids());
        assert!(opened.bricks.is_empty() && opened.left_out.is_empty());
        // Opened into an editor, its forms are added to what is there.
        editor.apply(Command::Insert(document)).unwrap();
        assert_eq!((editor.document.forms().len(), editor.document.grids().len()), (4, 4));
        assert_eq!(editor.chosen().len(), 2, "and are selected");
    }

    /// A world the editor saves opens by its record too, from its file.
    #[test]
    fn a_world_saved_here_opens_as_its_forms() {
        let editor = Editor::new(Document::of(brickwright_core::form::Form::new("circle").unwrap()), Vec::new());
        let folder = std::env::temp_dir().join(format!("brickwright-open-{}", std::process::id()));
        let progress = Progress::default();
        super::super::save::save(&editor.build(), &folder, "ring", true, &progress).unwrap();
        let opened = file(&folder.join("ring.brdb"), &progress).unwrap();
        assert_eq!(opened.document.expect("its record").forms(), editor.document.forms());
        assert!(file(&folder.join("none.brdb"), &progress).unwrap_err().contains("none.brdb"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A prefab with no record is read brick by brick: every shape the
    /// editor has, on whole microbricks and half a microbrick over along
    /// each axis, comes back as it was, and a brick it has no shape for is
    /// left out and named.
    #[test]
    fn a_prefab_made_elsewhere_opens_as_its_bricks_and_names_the_rest() {
        let shapes = crate::editor::scene::shapes().into_iter().map(brickwright_core::document::in_cells);
        let over = |n: usize| [n & 1, n >> 1 & 1, n >> 2 & 1].map(|bit| bit as i32);
        let ours: Vec<Brick> = shapes
            .enumerate()
            .map(|(n, b)| Brick { min: std::array::from_fn(|a| b.min[a] + over(n)[a]), ..b })
            .collect();
        assert!((0..8).all(|n| ours.iter().any(|b| b.min.map(|v| v.rem_euclid(2)) == over(n))), "every cell");
        let mut world = super::super::prefab(&Build::of(ours.clone())).unwrap();
        let other = brdb::Brick { asset: BrickType::str("PB_DefaultPole"), ..Default::default() };
        world.bricks.extend([other.clone(), other]);
        let opened = prefab(&world.to_brz_vec().unwrap(), &Progress::default()).unwrap();
        assert!(opened.document.is_none());
        assert_eq!(opened.left_out, [("PB_DefaultPole".to_string(), 2)]);
        let sorted = |mut bricks: Vec<Brick>| {
            bricks.sort_by_key(|brick| (brick.min, brick.ext, brick.shape));
            bricks
        };
        assert_eq!(sorted(opened.bricks), sorted(ours));
        // What is not a prefab is refused in words.
        let said = prefab(b"not a prefab; rm -rf & \"quotes\"", &Progress::default()).unwrap_err();
        let refused = words!("export", "not_prefab", why = "");
        assert!(said.starts_with(refused.split('(').next().unwrap()), "{said}");
    }

    /// A record whose forms build more bricks than the budget is refused
    /// before the editor builds it, and one within the budget is opened.
    /// The budget here is a few spheres', so that the test builds little;
    /// the editor's is [`MOST_BRICKS`].
    #[test]
    fn a_record_that_builds_too_many_bricks_is_refused() {
        let one = serde_json::json!({"form": "sphere", "settings": {"width": 40, "depth": 40, "height": 40}});
        let save =
            |n: usize| serde_json::json!({"brickwright": 3, "forms": vec![one.clone(); n]}).to_string().into_bytes();
        let progress = Progress::default();
        // A sphere has no parts on grids of their own.
        let each = recorded(save(1), usize::MAX, &progress).unwrap().0.forms()[0].bricks().len();
        let most = 3 * each;
        let counts = |(document, built): (Document, Vec<Built>)| (document.forms().len(), built.len());
        assert_eq!(recorded(save(3), most, &progress).map(counts), Ok((3, 3)));
        assert_eq!(recorded(save(4), most, &progress).unwrap_err(), words!("export", "many_built", most = most));
    }

    /// A game brick placed so far out that its corner and size would wrap
    /// past `i32` is left out, as a raw brick file's would be; one just
    /// within reach comes in where it stands.
    #[test]
    fn a_brick_out_of_reach_is_left_out() {
        use brickwright_core::brick::FARTHEST;
        let brick = Brick { min: [0; 3], ext: [2; 3], shape: 0xff, material: 0, colour: [9, 8, 7, 255] };
        let game = super::super::game_brick(&brick, 0).unwrap();
        assert_eq!(ours(&game), Some(brick));
        // The game places a brick by its middle: here a cell past its
        // corner.
        let at = |x: i32| {
            let mut far = game.clone();
            far.position.x = x;
            ours(&far).map(|brick| brick.min[0])
        };
        assert_eq!(at(FARTHEST), Some(FARTHEST - 1));
        assert_eq!(at(-FARTHEST + 2), Some(-FARTHEST + 1));
        assert_eq!(at(-6), Some(-7), "on any cell");
        for x in [FARTHEST + 1, -FARTHEST + 1, i32::MAX - 1, i32::MIN, i32::MIN + 1] {
            assert_eq!(at(x), None, "{x}");
        }
        // A half size whose whole does not fit a size is left out too.
        let mut huge = game.clone();
        let BrickType::Procedural { asset, .. } = game.asset.clone() else { panic!("sized") };
        huge.asset = BrickType::Procedural { asset, size: (40_000, 1, 1).into() };
        assert_eq!(ours(&huge), None);
    }
}
