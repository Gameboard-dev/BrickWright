//! The desktop program.

use brickwright_app::args::{self, Scene};
use brickwright_app::{export, hidden, log, scene, window};
use brickwright_core::form::UNPAINTED;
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
    let bricks = match &options.scene {
        Scene::Synthetic => scene::synthetic(options.bricks),
        Scene::Shapes => scene::shapes(),
        Scene::Form(form) => form.bricks(UNPAINTED),
        Scene::File(path) => scene::load(path)?,
    };
    if options.copy {
        log("info", &export::clipboard::copy(&bricks)?);
    }
    if let Some(name) = &options.save_world {
        let folder = export::save::folder()?;
        log("info", &export::save::save(&bricks, &folder, name, options.replace)?);
    }
    if options.hidden {
        hidden::run(&options, &bricks)
    } else {
        window::run(options, bricks)
    }
}
