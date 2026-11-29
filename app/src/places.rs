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
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        set("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        set("XDG_DATA_HOME").or_else(|| set("HOME").map(|home| home.join(".local").join("share")))
    };
    base.map(|base| base.join("brickwright"))
}

/// A file of the program's own settings, as `controls.json` and
/// `graphics.json` are, read as input from outside: `None` if there is no
/// such file, and otherwise its text, or why it was not read, which a file
/// larger than `most` bytes is not.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_kept(file: &std::path::Path, most: u64) -> Option<Result<String, String>> {
    let found = std::fs::metadata(file).ok()?;
    Some(match found.len() <= most {
        true => std::fs::read_to_string(file).map_err(|e| e.to_string()),
        false => Err(crate::text::words!("files", "large", most = most)),
    })
}

/// Writes a settings file whole or not at all: into a file beside it, which
/// then takes its place, so that a program closed part way through leaves
/// the old file as it was.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_kept(file: &std::path::Path, text: &str) -> std::io::Result<()> {
    let part = file.with_extension("json.part");
    file.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&part, text)?;
    std::fs::rename(&part, file)
}
