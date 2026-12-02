//! Copy: the bricks as a prefab file on the clipboard, for the game to paste.
//!
//! The game takes a prefab from the clipboard as a file, the way a file
//! copied in Explorer is pasted. So the prefab is written to one fixed file
//! and the clipboard is given that file's path. The file is replaced at each
//! copy: a new name every time would leave a pile of them.

use crate::editor::Build;
use crate::text::words;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;

/// Where the prefab file is written: [`super::PREFAB_FILE`] in the folder
/// `clipboard` of the program's own folder (see [`crate::places::data`]).
pub fn prefab_path() -> Result<PathBuf, String> {
    let data = crate::places::data().ok_or_else(|| words!("export", "no_home"))?;
    Ok(data.join("clipboard").join(super::PREFAB_FILE))
}

/// Writes the bricks as a prefab and puts the file on the clipboard.
/// Returns what to tell the user.
pub fn copy(build: &Build) -> Result<String, String> {
    if build.is_empty() {
        return Err(words!("export", "nothing_to_copy"));
    }
    let bytes = super::prefab_bytes(build)?;
    let path = prefab_path()?;
    let file = path.display();
    let failed = |e: std::io::Error| words!("export", "unwritten_prefab", file = file, why = e);
    std::fs::create_dir_all(path.parent().expect("the path has a folder")).map_err(failed)?;
    std::fs::write(&path, &bytes).map_err(failed)?;
    // Only Windows' clipboard is reached; elsewhere the file is the copy,
    // and the user is told where it is.
    #[cfg(windows)]
    file_on_clipboard(&path).map_err(|why| words!("export", "not_on_clipboard", file = file, why = why))?;
    match cfg!(windows) {
        true => Ok(words!("export", "copied", bricks = build.len())),
        false => Ok(words!("export", "saved_to_paste", bricks = build.len(), file = file)),
    }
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
    let name = path.to_str().ok_or_else(|| words!("export", "path_not_text"))?;
    // Opening fails while another program holds the clipboard, so it is
    // tried a few times.
    let _open = Clipboard::new_attempts(10).map_err(|e| e.to_string())?;
    raw::set_file_list_with(&[name], DoClear).map_err(|e| e.to_string())
}
