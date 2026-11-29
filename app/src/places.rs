//! Where the program keeps its own files, on each system, and how a file
//! from outside the program is read.

use std::path::PathBuf;

/// Why a file was not read: the system's error, or its size in bytes when
/// that is more than was allowed.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub enum Unread {
    Failed(std::io::Error),
    Large(u64),
}

/// Reads a file of at most `most` bytes. The size is checked before
/// anything is read, and the reading goes through `take(most + 1)`, so a
/// file that grows or is swapped after the check still stops one byte
/// past the limit and is refused. Reading the whole file, as `fs::read`
/// does, would fill the memory with whatever the file had grown to.
/// https://doc.rust-lang.org/std/io/trait.Read.html#method.take
#[cfg(not(target_arch = "wasm32"))]
pub fn read_at_most(path: &std::path::Path, most: u64) -> Result<Vec<u8>, Unread> {
    let file = std::fs::File::open(path).map_err(Unread::Failed)?;
    // The size of the file opened, not of whatever the path names later.
    let size = file.metadata().map_err(Unread::Failed)?.len();
    bounded(file, size, most)
}

/// What [`read_at_most`] reads, from anything that reads, which says its
/// size is `size`: a file's word that may no longer be true.
#[cfg(not(target_arch = "wasm32"))]
fn bounded(reader: impl std::io::Read, size: u64, most: u64) -> Result<Vec<u8>, Unread> {
    use std::io::Read;
    if size > most {
        return Err(Unread::Large(size));
    }
    // Reserved for the size the file had, which is within `most`.
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    reader.take(most.saturating_add(1)).read_to_end(&mut bytes).map_err(Unread::Failed)?;
    match bytes.len() as u64 > most {
        true => Err(Unread::Large(bytes.len() as u64)),
        false => Ok(bytes),
    }
}

/// The program's folder for its own data: saves and the prefab file that
/// Copy puts on the clipboard.
///
/// It is the place each system gives programs for this: `%LOCALAPPDATA%` on
/// Windows, `~/Library/Application Support` on macOS, and `$XDG_DATA_HOME`
/// or `~/.local/share` elsewhere. `None` if the system names none.
/// https://specifications.freedesktop.org/basedir-spec/latest/
pub fn data() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env_path("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env_path("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        let home = || env_path("HOME").map(|home| home.join(".local").join("share"));
        env_path("XDG_DATA_HOME").or_else(home)
    };
    base.map(|base| base.join("brickwright"))
}

/// The folder an environment variable names, if it is set and not empty:
/// an empty one is taken as not set, as the systems' own rules for these
/// folders take it.
pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Settings the program keeps in a file of its own in [`data`], as the
/// controls keep `controls.json` and the Graphics menu `graphics.json`.
/// The file is read as input from outside: only what [`Kept::take`]
/// accepts, from a file of bounded size. [`load`] reads it and [`keep`]
/// writes it, the same way for each.
#[cfg(not(target_arch = "wasm32"))]
pub trait Kept {
    /// The file's name.
    const FILE: &'static str;
    /// The largest file read, in bytes.
    const MOST_BYTES: u64;
    /// Takes the settings from a file's text, or says what is wrong with
    /// it and takes none.
    fn take(&mut self, text: &str) -> Result<(), String>;
    /// The settings as the file keeps them.
    fn to_json(&self) -> serde_json::Value;
    /// For the log: the file was not used, and why, and what is in use.
    fn unused(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String;
    /// For the log: the file could not be written, and why.
    fn unwritten(file: &dyn std::fmt::Display, why: &dyn std::fmt::Display) -> String;
}

/// Takes `kept`'s settings from its file, if there is one, and returns
/// where they are kept from now on: `None` where the system names no
/// folder for the program. A file that is not used is left as it is, and
/// the log says why.
#[cfg(not(target_arch = "wasm32"))]
pub fn load<K: Kept>(kept: &mut K) -> Option<PathBuf> {
    let file = data()?.join(K::FILE);
    // No file is no fault: the settings stay as they are.
    let read = match read_at_most(&file, K::MOST_BYTES) {
        Err(Unread::Failed(e)) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(Unread::Failed(e)) => Some(Err(e.to_string())),
        Err(Unread::Large(_)) => Some(Err(crate::text::words!("files", "large", most = K::MOST_BYTES))),
        Ok(bytes) => Some(String::from_utf8(bytes).map_err(|e| e.to_string())),
    };
    if let Some(Err(why)) = read.map(|text| text.and_then(|text| kept.take(&text))) {
        crate::log("warn", &K::unused(&file.display(), &why));
    }
    Some(file)
}

/// Writes `kept`'s settings to `file` whole or not at all: into a file
/// beside it, which then takes its place, so that a program closed part
/// way through leaves the old file as it was. A file that cannot be
/// written is said in the log.
#[cfg(not(target_arch = "wasm32"))]
pub fn keep<K: Kept>(kept: &K, file: &std::path::Path) {
    let text = serde_json::to_string_pretty(&kept.to_json()).expect("settings are JSON");
    let part = file.with_extension("json.part");
    let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&part, text))
        .and_then(|_| std::fs::rename(&part, file));
    if let Err(why) = written {
        crate::log("warn", &K::unwritten(&file.display(), &why));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is read whole up to the limit, and refused past it by its
    /// size before anything is read.
    #[test]
    fn a_file_is_read_up_to_its_limit() {
        let file = std::env::temp_dir().join(format!("brickwright-at-most-{}", std::process::id()));
        std::fs::write(&file, [7u8; 10]).unwrap();
        assert_eq!(read_at_most(&file, 10).unwrap(), [7u8; 10]);
        assert!(matches!(read_at_most(&file, 9), Err(Unread::Large(10))));
        let _ = std::fs::remove_file(&file);
        assert!(matches!(read_at_most(&file, 10), Err(Unread::Failed(_))));
    }

    /// A file that says it is small and then gives more, as one that grows
    /// after its size was looked at does, is stopped one byte past the
    /// limit and refused: it does not fill the memory.
    #[test]
    fn a_file_that_grows_after_the_check_is_stopped_at_the_limit() {
        let grown = std::io::Read::take(std::io::repeat(7), 1 << 20);
        assert!(matches!(bounded(grown, 10, 100), Err(Unread::Large(101))));
        // One that gives no more than it said is read whole.
        assert_eq!(bounded(&[7u8; 10][..], 10, 100).unwrap(), [7u8; 10]);
    }

    /// A device that has no size and never ends, as `/dev/zero`, is read
    /// only up to the limit.
    #[cfg(unix)]
    #[test]
    fn an_endless_file_is_stopped_at_the_limit() {
        assert!(matches!(read_at_most(std::path::Path::new("/dev/zero"), 100), Err(Unread::Large(101))));
    }
}
