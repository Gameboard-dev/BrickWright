//! Save as World: the bricks as a world file the game lists and opens.
//!
//! A world is lifted whole so that its lowest brick rests on the game's
//! ground. On the desktop, a world already there is never written over
//! unasked, and the file is written under another name beside its place
//! and moved there only when whole, so a save that fails leaves neither
//! half a world nor the old one harmed. The web page writes the same world
//! to memory and hands it to the browser (see `super::web`).

use crate::editor::Build;
use crate::text::words;
use brdb::pending::BrPendingFs;
use brickwright_core::document::CELLS;
#[cfg(not(target_arch = "wasm32"))]
use {
    crate::task::Progress,
    std::path::{Path, PathBuf},
};

/// The environment variable that names the folder worlds are saved in, for
/// when the game's own is somewhere else.
#[cfg(not(target_arch = "wasm32"))]
pub const FOLDER_VARIABLE: &str = "BRICKWRIGHT_WORLDS";

/// What a world's revision is called when Brickwright writes it, as the
/// game lists a world's history.
pub const REVISION: &str = "Brickwright";

/// The longest name a world's file is given, in characters.
const LONGEST: usize = 100;

/// The folder worlds are saved in: the one [`FOLDER_VARIABLE`] names, or
/// else the game's own, `Brickadia\Saved\Worlds` under `%LOCALAPPDATA%`, if
/// it is there. The game's folder is never made here: worlds in a folder the
/// game does not read would never be listed.
#[cfg(not(target_arch = "wasm32"))]
pub fn folder() -> Result<PathBuf, String> {
    use crate::places::env_path;
    if let Some(given) = env_path(FOLDER_VARIABLE) {
        return Ok(given);
    }
    let game = env_path("LOCALAPPDATA").map(|base| base.join("Brickadia").join("Saved").join("Worlds"));
    match game {
        Some(game) if game.is_dir() => Ok(game),
        Some(game) => {
            let folder = game.display();
            Err(words!("export", "no_worlds_folder", folder = folder, variable = FOLDER_VARIABLE))
        },
        None => Err(words!("export", "unknown_worlds_folder", variable = FOLDER_VARIABLE)),
    }
}

/// A name as a Windows file name, without `.brdb`: the characters Windows
/// refuses are left out, spaces and dots at the ends are trimmed (Windows
/// drops them, so the file would not be the one asked for), and a device
/// name such as `CON` is given a `_` before it.
pub fn file_stem(name: &str) -> String {
    let allowed = |c: &char| !c.is_control() && !"<>:\"/\\|?*".contains(*c);
    let kept: String = name.chars().filter(allowed).collect();
    // Cut to length before trimming, so the cut cannot leave a space or a
    // dot at the end.
    let cut: String = kept.trim().chars().take(LONGEST).collect();
    let stem = cut.trim_matches(|c: char| c == ' ' || c == '.');
    if stem.is_empty() {
        return words!("export", "world_name");
    }
    // A device name is the part before the first dot, in any case.
    let device = stem.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered =
        |prefix: &str| device.strip_prefix(prefix).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    let reserved = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&device.as_str());
    if reserved || numbered("COM") || numbered("LPT") {
        return format!("_{stem}");
    }
    stem.into()
}

/// How far to raise the build, in cells, the game's units, so that none of
/// it is under the game's ground: as far as its lowest foot is below the
/// editor's ground, and nothing if it is on the ground or above it. A form
/// lifted off the ground in the editor is as far off it in the game. A
/// turned form's lowest corner may fall between cells; it is raised to the
/// cell above.
pub fn on_ground(build: &Build) -> i32 {
    let upright = build.bricks.iter().map(|b| b.min[2] as f32);
    // A turned grid's foot is in the view's microbricks.
    let turned = build.turned.iter().map(|turned| turned.foot * CELLS as f32);
    let lowest = upright.chain(turned).fold(f32::INFINITY, f32::min);
    // Less a hair, so that a corner a rounding error above a whole cell is
    // not raised a cell more.
    if lowest.is_finite() {
        ((-lowest - 1e-4).ceil() as i32).max(0)
    } else {
        0
    }
}

/// The build as a world called `name`, each brick `raise` cells higher.
pub fn world(build: &Build, name: &str, raise: i32) -> Result<brdb::World, String> {
    let mut world = super::game_world(build, raise, super::MOST_IN_A_CHUNK, false)?;
    let bundle = &mut world.meta.bundle;
    bundle.level_type = "World".into();
    bundle.name = name.into();
    // web-time's clock, which is the standard one off the web: a browser
    // has no standard one, and asking it panics.
    let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
    let now = stamp(now.map_or(0, |d| d.as_secs()));
    (bundle.created_at, bundle.updated_at) = (now.clone(), now);
    Ok(world)
}

/// A time as the game writes it in a world, `2026.11.17-22.35.53`, in UTC,
/// from seconds since 1970. One line of calendar arithmetic, in place of a
/// date crate.
/// https://howardhinnant.github.io/date_algorithms.html#civil_from_days
fn stamp(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}.{month:02}.{day:02}-{:02}.{:02}.{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The bricks as the world `stem`, resting on the ground, as the entries
/// of its file: what the desktop writes to a file and the web page to
/// memory. `step` is told how far the work has come, from 0 to 1.
pub fn world_entries(build: &Build, stem: &str, step: impl Fn(f32)) -> Result<BrPendingFs, String> {
    let world = world(build, stem, on_ground(build))?;
    // The game's bricks are made; the entries and the file are to come,
    // and the file is most of the work.
    step(0.2);
    let entries = super::entries(&world, &build.record)?;
    step(0.4);
    Ok(entries)
}

/// A file being written. It is taken away when dropped unless kept, so a
/// save that fails leaves nothing behind.
#[cfg(not(target_arch = "wasm32"))]
struct Part(PathBuf, bool);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Part {
    fn drop(&mut self) {
        if !self.1 {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// Writes the bricks as the world `name` in `folder`, resting on the ground.
/// Refuses if a world of that name is there, unless `replace`. Returns what
/// to tell the user.
#[cfg(not(target_arch = "wasm32"))]
pub fn save(build: &Build, folder: &Path, name: &str, replace: bool, progress: &Progress) -> Result<String, String> {
    if build.is_empty() {
        return Err(words!("export", "nothing_to_save"));
    }
    let stem = file_stem(name);
    let path = folder.join(format!("{stem}.brdb"));
    let file = path.display();
    let taken = || words!("export", "taken", name = stem);
    if !replace && path.exists() {
        return Err(taken());
    }
    let entries = world_entries(build, &stem, |done| progress.set(done))?;
    std::fs::create_dir_all(folder)
        .map_err(|e| words!("export", "folder_failed", folder = folder.display(), why = e))?;
    // Written under a name the game does not list, then moved into place.
    // Writing into the world's own file would add a revision to the world
    // that is there, not replace it.
    let mut part = Part(folder.join(format!("{stem}.brdb.part")), false);
    let _ = std::fs::remove_file(&part.0);
    let written = brdb::Brdb::new(&part.0)
        .map_err(|e| e.to_string())
        .and_then(|file| file.write_pending(REVISION, entries).map_err(|e| e.to_string()));
    written.map_err(|e| words!("export", "write_failed", file = part.0.display(), why = e))?;
    if !replace && path.exists() {
        return Err(taken());
    }
    std::fs::rename(&part.0, &path).map_err(|e| words!("export", "not_in_place", file = file, why = e))?;
    part.1 = true;
    Ok(words!("export", "saved", bricks = build.len(), name = stem))
}

#[cfg(test)]
mod tests {
    use super::*;
    use brdb::{Brdb, IntoReader};
    use brickwright_core::document::Document;
    use brickwright_core::form::{Circle, Form};
    use brickwright_core::Brick;

    /// A folder of this test's own in the system's temporary folder, so that
    /// no test writes among the player's worlds.
    fn scratch(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("brickwright-test-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_world_is_saved_resting_on_the_ground_and_not_written_over_unasked() {
        let folder = scratch("save");
        // An arch sunk 7 cells, three microbricks and a half: its lowest
        // cell is at z = -7.
        let mut bricks = Document::of(Form::Circle(Circle::default())).bricks();
        let standing = Document::of(Form::new("arch").unwrap()).bricks();
        bricks.extend(standing.into_iter().map(|b| Brick { min: [b.min[0], b.min[1], b.min[2] - 7], ..b }));
        let count_written = bricks.len();
        let bricks = Build::of(bricks);
        assert_eq!(on_ground(&bricks), 7);
        // Lifted off the ground, it stays lifted.
        let lift = |b: &Brick| Brick { min: [b.min[0], b.min[1], b.min[2] + 30], ..*b };
        assert_eq!(on_ground(&Build::of(bricks.bricks.iter().map(lift).collect())), 0);
        let leaning = crate::editor::Turned { at: [0.0; 3], turn: [0.0; 4], foot: -9.3, bricks: Vec::new() };
        let with_leaning = Build { turned: vec![leaning], ..bricks.clone() };
        assert_eq!(on_ground(&with_leaning), 19, "raised to the unit above a corner between units");

        let said = save(&bricks, &folder, "ring: one?", false, &Progress::default()).unwrap();
        let path = folder.join("ring one.brdb");
        assert!(path.is_file() && said.contains("ring one"), "{said}");
        assert!(!folder.join("ring one.brdb.part").exists());

        // Read back: every brick is there, and the lowest stands on 0.
        let (mut count, mut lowest) = (0, i32::MAX);
        {
            // Closed again before the world is replaced below: Windows will
            // not replace a file that is open.
            let db = Brdb::open(&path).unwrap().into_reader();
            for chunk in db.brick_chunk_index(1).unwrap() {
                let soa = db.brick_chunk_soa(1, chunk.index).unwrap();
                count += soa.relative_positions.len();
                for at in &soa.relative_positions {
                    lowest = lowest.min(chunk.index.z as i32 * 2048 + 1024 + at.z as i32);
                }
            }
        }
        assert_eq!(count, count_written);
        // The lowest brick is a ramp or cube at least one cell tall whose
        // foot is on the ground, so its centre is above 0.
        assert!(lowest >= 1, "lowest centre at {lowest}");

        let again = save(&bricks, &folder, "ring: one?", false, &Progress::default()).unwrap_err();
        assert_eq!(again, words!("export", "taken", name = "ring one"));
        save(&bricks, &folder, "ring: one?", true, &Progress::default()).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn names_become_file_names_windows_accepts() {
        assert_eq!(file_stem("  my: world?. "), "my world");
        assert_eq!(file_stem("con"), "_con");
        assert_eq!(file_stem("COM1.old"), "_COM1.old");
        assert_eq!(file_stem("../../etc/passwd"), "etcpasswd");
        assert_eq!(file_stem("***"), words!("export", "world_name"));
        assert_eq!(file_stem(&"x".repeat(300)).len(), 100);
        assert_eq!(stamp(1_794_436_553), "2026.11.11-22.35.53");
    }
}
