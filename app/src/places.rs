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
