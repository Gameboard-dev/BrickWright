//! Copy: the bricks as a prefab file on the clipboard, for the game to paste.
//!
//! The game takes a prefab from the clipboard as a file, the way a file
//! copied in Explorer is pasted. So the prefab is written to one fixed file
//! and the clipboard is given that file's path. The file is replaced at each
//! copy: a new name every time would leave a pile of them.

use crate::editor::Build;
use std::path::{Path, PathBuf};

/// Where the prefab file is written: `clipboard/brickwright-build.brz` in
/// the program's own folder (see [`crate::places::data`]).
pub fn prefab_path() -> Result<PathBuf, String> {
    let data = crate::places::data()
        .ok_or("the folder for the prefab file is not known: the system names no home folder.")?;
    Ok(data.join("clipboard").join("brickwright-build.brz"))
}

/// Writes the bricks as a prefab and puts the file on the clipboard.
/// Returns what to tell the user.
pub fn copy(build: &Build) -> Result<String, String> {
    if build.is_empty() {
        return Err("there are no bricks to copy.".into());
    }
    let bytes = super::prefab_bytes(build)?;
    let path = prefab_path()?;
    let failed = |e: std::io::Error| {
        format!("the prefab file {} could not be written ({e}). Check that the folder can be written to.", path.display())
    };
    std::fs::create_dir_all(path.parent().expect("the path has a folder")).map_err(failed)?;
    std::fs::write(&path, &bytes).map_err(failed)?;
    file_on_clipboard(&path).map_err(|why| {
        format!("the prefab was saved as {} but could not be put on the clipboard ({why}). Copy that file in Explorer and paste it in the game.", path.display())
    })?;
    Ok(format!(
        "Copied {} bricks to the clipboard as {} ({} bytes). Paste in Brickadia with Ctrl+V.",
        build.len(),
        path.display(),
        bytes.len()
    ))
}

/// The first file on the clipboard that the editor opens, if files were
/// copied there, as Explorer's Copy puts them.
#[cfg(windows)]
pub fn file() -> Option<PathBuf> {
    use clipboard_win::{formats, Clipboard, Getter};
    let _open = Clipboard::new_attempts(10).ok()?;
    let mut files: Vec<String> = Vec::new();
    formats::FileList.read_clipboard(&mut files).ok()?;
    files.into_iter().map(PathBuf::from).find(|file| super::open::takes(file))
}

#[cfg(not(windows))]
pub fn file() -> Option<PathBuf> {
    None
}

/// Puts a file on the clipboard as Explorer's Copy does (the file-list
/// format, CF_HDROP), in place of what was there.
/// https://learn.microsoft.com/en-us/windows/win32/shell/clipboard#cf_hdrop
#[cfg(windows)]
fn file_on_clipboard(path: &Path) -> Result<(), String> {
    use clipboard_win::{options::DoClear, raw, Clipboard};
    let name = path.to_str().ok_or("its path is not text the clipboard can hold")?;
    // Opening fails while another program holds the clipboard, so it is
    // tried a few times.
    let _open = Clipboard::new_attempts(10).map_err(|e| e.to_string())?;
    raw::set_file_list_with(&[name], DoClear).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn file_on_clipboard(_: &Path) -> Result<(), String> {
    Err("the clipboard is only reached on Windows".into())
}
