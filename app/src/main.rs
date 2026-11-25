//! The desktop program.

use brickwright_app::args::{self, Scene};
use brickwright_app::{export, hidden, log, scene, window};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            log("error", &why);
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let Some(options) = args::parse(std::env::args().skip(1))? else {
        println!("{}", args::USAGE);
        return Ok(());
    };
    // A form is a document to edit. Anything else is a backdrop: bricks
    // shown and exported with the document, but not part of it.
    let backdrop = match &options.scene {
        Scene::Synthetic => scene::synthetic(options.bricks),
        Scene::Shapes => scene::shapes(),
        Scene::File(path) => scene::load(path)?,
        Scene::Form(_) => Vec::new(),
    };
    let editor = options.editor(backdrop);
    if options.copy {
        log("info", &export::clipboard::copy(&editor.bricks())?);
    }
    if let Some(name) = &options.save_world {
        let folder = export::save::folder()?;
        log("info", &export::save::save(&editor.bricks(), &folder, name, options.replace)?);
    }
    if options.hidden {
        hidden::run(&options, editor)
    } else {
        window::run(options, editor)
    }
}
