//! Where the program keeps its own files, on each system.

use std::path::PathBuf;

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
    let read = std::fs::metadata(&file).ok().map(|found| match found.len() <= K::MOST_BYTES {
        true => std::fs::read_to_string(&file).map_err(|e| e.to_string()),
        false => Err(crate::text::words!("files", "large", most = K::MOST_BYTES)),
    });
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
