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

use super::{asset, slider, MATERIALS, RECORD};
use crate::task::Progress;
use crate::text::words;
use brdb::{BrFsReader, BrReader, Brdb, BrickType, Brz, IntoReader};
use brickwright_core::brick::alpha;
use brickwright_core::document::Document;
use brickwright_core::shape::{shape, Mask, ORIENTATIONS};
use brickwright_core::Brick;
use std::collections::BTreeMap;
use std::path::Path;

/// The largest file opened, in bytes.
const MOST_BYTES: u64 = 1 << 30;

/// The most bricks read from a file with no record.
const MOST_BRICKS: usize = 2_000_000;

/// The kinds of file opened, by the end of their names.
pub const KINDS: [&str; 2] = ["brz", "brdb"];

/// What a file came to.
#[derive(Debug, Default)]
pub struct Opened {
    /// The forms of Brickwright's own record, if the file has one.
    pub document: Option<Document>,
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
    let size = std::fs::metadata(path).map_err(|e| failed(e.to_string()))?.len();
    if size > MOST_BYTES {
        return Err(failed(words!("export", "large_file", size = size, most = MOST_BYTES)));
    }
    let world = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("brdb"));
    let opened = match world {
        true => Brdb::open_readonly(path)
            .map_err(|e| e.to_string())
            .and_then(|file| read(&file.into_reader(), progress)),
        false => std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| prefab(&bytes, progress)),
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
        if record.len() as u64 > crate::saves::MOST_BYTES {
            return Err(words!("export", "large_record"));
        }
        let text = String::from_utf8(record).map_err(|_| words!("export", "record_not_text"))?;
        let document = crate::saves::from_text(&text)
            .map_err(|why| words!("export", "unread_record", why = why))?;
        return Ok(Opened { document: Some(document), ..Opened::default() });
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
                }
            }
        }
    }
    opened.left_out = left.into_iter().collect();
    opened.left_out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(opened)
}

/// The mask of the game's brick of a name as it lies before it is turned,
/// if the editor has a shape of that name.
fn unturned(name: &str) -> Option<Mask> {
    let upright = brickwright_core::shape::UPRIGHT;
    let named = |mask: &Mask| {
        shape(*mask).is_some_and(|s| asset(s.kind) == name && s.orientation == upright)
    };
    (0..=255).find(named)
}

/// The game's brick as one of the editor's, if the editor has its shape:
/// the reverse of [`super::game_brick`].
fn ours(brick: &brdb::Brick) -> Option<Brick> {
    let BrickType::Procedural { asset: name, size } = &brick.asset else { return None };
    let unturned = unturned(name.as_ref())?;
    let turn = brdb::orientation_to_byte(brick.direction, brick.rotation) % 24;
    let turned = ORIENTATIONS[turn as usize];
    // Its size is given in its own frame, and its place by its middle.
    let own = [size.x, size.y, size.z];
    let ext: [u16; 3] = std::array::from_fn(|i| own[turned.axis[i] as usize]);
    if ext.contains(&0) {
        return None;
    }
    let middle = [brick.position.x, brick.position.y, brick.position.z];
    let twice: [i32; 3] = std::array::from_fn(|a| middle[a] - ext[a] as i32);
    // A brick half a microbrick off the lattice has no place on it.
    if twice.iter().any(|v| v % 2 != 0) {
        return None;
    }
    let material = MATERIALS.iter().position(|material| *material.0 == brick.material)? as u8;
    let clear = slider(material).map_or(255, |_| alpha(brick.material_intensity));
    Some(Brick {
        min: twice.map(|v| v / 2),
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
        let editor = Editor::new(
            Document::of(brickwright_core::form::Form::new("circle").unwrap()),
            Vec::new(),
        );
        let folder = std::env::temp_dir().join(format!("brickwright-open-{}", std::process::id()));
        let progress = Progress::default();
        super::super::save::save(&editor.build(), &folder, "ring", true, &progress).unwrap();
        let opened = file(&folder.join("ring.brdb"), &progress).unwrap();
        assert_eq!(opened.document.expect("its record").forms(), editor.document.forms());
        assert!(file(&folder.join("none.brdb"), &progress).unwrap_err().contains("none.brdb"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A prefab with no record is read brick by brick: every shape the
    /// editor has comes back as it was, and a brick it has no shape for
    /// is left out and named.
    #[test]
    fn a_prefab_made_elsewhere_opens_as_its_bricks_and_names_the_rest() {
        let ours = crate::scene::shapes();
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
}
