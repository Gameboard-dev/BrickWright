//! The Brickwright editor: forms in a window with a panel, saves, export to
//! Brickadia, and hidden mode for pictures and measurements.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod args;
pub mod console;
pub mod controls;
pub mod editor;
// A web page can put no file on the clipboard and write no world.
#[cfg(not(target_arch = "wasm32"))]
pub mod export;
pub mod fly;
pub mod graphics;
pub mod help;
#[cfg(not(target_arch = "wasm32"))]
pub mod hidden;
// The MCP server listens on a socket, which a web page cannot.
pub mod materials;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod notices;
pub mod pace;
pub mod panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod places;
pub mod previews;
pub mod rest;
pub mod ruler;
pub mod saves;
pub mod scene;
#[cfg(not(target_arch = "wasm32"))]
pub mod secret;
pub mod shell;
pub mod slice;
pub mod stage;
#[cfg(not(target_arch = "wasm32"))]
pub mod task;
pub mod text;
pub mod thumbs;
pub mod turning;
pub mod ui;
pub mod view;
pub mod viewport;
pub mod window;

/// Every file under `folder`, in its folders too: for the tests that check
/// each source file, or each help page, against a table.
#[cfg(test)]
pub(crate) fn files_under(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let (mut folders, mut files) = (vec![folder.to_path_buf()], Vec::new());
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => folders.push(path),
                false => files.push(path),
            }
        }
    }
    files
}

/// One event for the log: a level and a sentence, on one line.
///
/// The sentence often quotes text from outside the program: a file's name,
/// a name inside a file, or an error that repeats one. Such text may hold
/// a line break, which would forge a second event, or a terminal's escape
/// sequence. So the whole line goes through [`escaped`] here, the one
/// place every event passes, and no caller can forget it.
pub fn log(level: &str, text: &str) {
    let text = escaped(text);
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{level}: {text}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&format!("{level}: {text}").into());
}

/// Text with every control character, and every character that turns the
/// direction text is shown in, written as its Rust escape (`\n`,
/// `\u{1b}`), so that it shows as itself on one line. Text with none is
/// given back as it is, without a copy.
/// https://www.unicode.org/reports/tr9/#Explicit_Directional_Formatting_Characters
pub fn escaped(text: &str) -> std::borrow::Cow<'_, str> {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    if !text.chars().any(hidden) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' => out.extend(c.escape_debug()),
            c if hidden(c) => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The web page's entry: the editor in the page's canvas, with one cube.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    let options = args::Options::default();
    if let Err(why) = window::run(options.clone(), options.editor(Vec::new())) {
        log("error", &why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text from a file that would forge a second log line, colour the
    /// terminal, or turn its own direction is written as escapes, on one
    /// line; plain text is left as it is.
    #[test]
    fn text_from_outside_is_one_line_in_the_log() {
        let hostile = [
            ("world.brdb\nerror: forged", "world.brdb\\nerror: forged"),
            ("a\r\tb", "a\\r\\tb"),
            ("\u{1b}[31mred", "\\u{1b}[31mred"),
            ("photo\u{202e}gpj.exe", "photo\\u{202e}gpj.exe"),
            ("nul\0end", "nul\\u{0}end"),
        ];
        for (text, written) in hostile {
            assert_eq!(escaped(text), written);
        }
        let plain = "Opened \"tower & keep; rm -rf\": 3 forms, ü";
        assert!(matches!(escaped(plain), std::borrow::Cow::Borrowed(same) if same == plain));
    }
}
