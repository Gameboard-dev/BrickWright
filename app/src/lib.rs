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

/// One event for the log: a level and a sentence, on one line.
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

pub fn log(level: &str, text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{level}: {text}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&format!("{level}: {text}").into());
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
