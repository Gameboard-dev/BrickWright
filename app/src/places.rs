//! Where the program keeps its own files, on each system, and on the web
//! page in the browser's storage; and how a file from outside the program
//! is read.

#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Settings the program keeps in a file of its own in [`data`], as the
/// controls keep `controls.json` and the Graphics menu `graphics.json`, or
/// on the web page in the browser's storage under the same name (see
/// [`Place`]). What is kept is read as input from outside: only what
/// [`Kept::take`] accepts, of bounded size. [`load`] reads it and [`keep`]
/// writes it, the same way for each.
pub trait Kept {
    /// The file's name, and on the web page its key's.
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

/// Where settings are kept: a file in [`data`] on a computer.
#[cfg(not(target_arch = "wasm32"))]
pub type Place = PathBuf;

/// Where settings are kept on the web page: the browser's local storage
/// for the page's site, which keeps them from one visit to the next. Each
/// is kept under its file's name after `brickwright/`, since the site may
/// hold other pages of the same owner, which share that storage.
/// https://developer.mozilla.org/en-US/docs/Web/API/Window/localStorage
#[cfg(target_arch = "wasm32")]
pub type Place = web_sys::Storage;

/// The key a kind of settings is kept under in the browser's storage.
#[cfg(target_arch = "wasm32")]
fn key<K: Kept>() -> String {
    format!("brickwright/{}", K::FILE)
}

/// Takes `kept`'s settings from where they are kept, if they are there,
/// and returns where they are kept from now on: `None` where there is no
/// such place, as where the system names no folder for the program or the
/// browser keeps nothing for the page. Settings that are not used are left
/// as they are, and the log says why.
#[cfg(not(target_arch = "wasm32"))]
pub fn load<K: Kept>(kept: &mut K) -> Option<Place> {
    let file = data()?.join(K::FILE);
    // No file is no fault: the settings stay as they are.
    let read = match read_at_most(&file, K::MOST_BYTES) {
        Err(Unread::Failed(e)) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(Unread::Failed(e)) => Some(Err(e.to_string())),
        Err(Unread::Large(_)) => Some(Err(crate::text::words!("files", "large", most = K::MOST_BYTES))),
        Ok(bytes) => Some(String::from_utf8(bytes).map_err(|e| e.to_string())),
    };
    take(kept, read, &file.display());
    Some(file)
}

/// As on a computer: the text kept under the settings' key, if any, of no
/// more than [`Kept::MOST_BYTES`]. A browser with storage turned off, or
/// refused to the page, keeps them only for this visit.
#[cfg(target_arch = "wasm32")]
pub fn load<K: Kept>(kept: &mut K) -> Option<Place> {
    let storage = web_sys::window()?.local_storage().ok()??;
    let key = key::<K>();
    let read = match storage.get_item(&key) {
        Ok(text) => text.map(|text| match u64::try_from(text.len()).unwrap_or(u64::MAX) > K::MOST_BYTES {
            true => Err(crate::text::words!("files", "large", most = K::MOST_BYTES)),
            false => Ok(text),
        }),
        Err(_) => Some(Err(crate::text::words!("files", "unread_storage"))),
    };
    take(kept, read, &key);
    Some(storage)
}

/// Takes the settings `read` from `place`, if any were there; settings
/// that could not be read or are not used are said in the log.
fn take<K: Kept>(kept: &mut K, read: Option<Result<String, String>>, place: &dyn std::fmt::Display) {
    if let Some(Err(why)) = read.map(|text| text.and_then(|text| kept.take(&text))) {
        crate::log("warn", &K::unused(place, &why));
    }
}

/// The settings as they are kept, the same text in either place.
fn kept_text<K: Kept>(kept: &K) -> String {
    serde_json::to_string_pretty(&kept.to_json()).expect("settings are JSON")
}

/// Writes `kept`'s settings to `file` whole or not at all: into a file
/// beside it, which then takes its place, so that a program closed part
/// way through leaves the old file as it was. A file that cannot be
/// written is said in the log.
#[cfg(not(target_arch = "wasm32"))]
pub fn keep<K: Kept>(kept: &K, file: &Place) {
    let part = file.with_extension("json.part");
    let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&part, kept_text(kept)))
        .and_then(|_| std::fs::rename(&part, file));
    if let Err(why) = written {
        crate::log("warn", &K::unwritten(&file.display(), &why));
    }
}

/// Keeps `kept`'s settings in the browser's storage, which writes an item
/// whole. A browser whose storage is full or refused says so in the log.
#[cfg(target_arch = "wasm32")]
pub fn keep<K: Kept>(kept: &K, storage: &Place) {
    let key = key::<K>();
    if storage.set_item(&key, &kept_text(kept)).is_err() {
        crate::log("warn", &K::unwritten(&key, &crate::text::words!("files", "unwritten_storage")));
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
