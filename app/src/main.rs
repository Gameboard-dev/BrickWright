//! The desktop program.

// One unsafe call, to join the terminal on Windows, allowed where it is.
#![deny(unsafe_code)]
// On Windows, a program is either a console program, which is given a
// terminal window whenever it is started from Explorer, or a windowed one,
// which never is. The editor is windowed. `main` then joins the terminal
// it was started from, if there was one, so that `--help`, the log and
// hidden mode still print there.
// https://learn.microsoft.com/en-us/cpp/build/reference/subsystem-specify-subsystem
#![windows_subsystem = "windows"]

use brickwright_app::args::{self, Scene};
use brickwright_app::editor::scene;
use brickwright_app::run::{hidden, window};
use brickwright_app::{export, log, mcp};
use std::process::ExitCode;

/// Joins the terminal the program was started from, so that what it prints
/// is seen there. Started from Explorer there is none, and nothing happens.
/// Output sent to a file or a pipe needs no terminal and is left alone.
/// https://learn.microsoft.com/en-us/windows/console/attachconsole
#[cfg(windows)]
#[allow(unsafe_code)]
fn join_terminal() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    /// Windows' name for "the process that started this one".
    const PARENT: u32 = u32::MAX;
    // SAFETY: the call takes a number and gives one back; it touches no
    // memory of this program's. Failing, it changes nothing.
    unsafe { AttachConsole(PARENT) };
}

fn main() -> ExitCode {
    #[cfg(windows)]
    join_terminal();
    brickwright_app::log_panics();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            log("error", &why);
            ExitCode::FAILURE
        },
    }
}

fn run() -> Result<(), String> {
    let Some(options) = args::parse(std::env::args().skip(1))? else {
        println!("{}", args::USAGE);
        return Ok(());
    };
    // For an AI model's client: the header carrying the MCP server's
    // secret, as JSON, and nothing else.
    if options.mcp_headers {
        // Written without `println!`, which panics when no one reads the
        // line: PowerShell closes the pipe early on a windowed program whose
        // output it does not pass on. Then there is no one to tell, so the
        // program just ends.
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{}", mcp::headers()?);
        return Ok(());
    }
    // A form is a document to edit. Anything else is a backdrop: bricks
    // shown and exported with the document, but not part of it.
    let backdrop = match &options.scene {
        #[cfg(feature = "dev")]
        Scene::Synthetic => scene::synthetic(options.dev.bricks),
        #[cfg(feature = "dev")]
        Scene::Shapes => scene::shapes(),
        #[cfg(feature = "dev")]
        Scene::Glass(subject) => scene::glass(subject, options.dev.bricks),
        Scene::File(path) => scene::load(path)?,
        Scene::Form(_) => Vec::new(),
    };
    // A scene's bricks are in whole microbricks, as a form's are built.
    let backdrop = backdrop.into_iter().map(brickwright_core::document::in_cells).collect();
    #[cfg(feature = "dev")]
    let backdrop = scene::painted(backdrop, options.dev.material);
    let editor = options.editor(backdrop);
    if options.copy {
        log("info", &export::clipboard::copy(&editor.build())?);
    }
    if let Some(name) = &options.save_world {
        let folder = export::save::folder()?;
        log("info", &export::save::save(&editor.build(), &folder, name, options.replace, &Default::default())?);
    }
    if options.hidden {
        hidden::run(&options, editor)
    } else {
        window::run(options, editor)
    }
}
