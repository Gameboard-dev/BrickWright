//! The desktop program.

use brickwright_app::args::{self, Scene};
use brickwright_app::{hidden, log, scene, window};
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
        Scene::File(path) => scene::load(path)?,
    };
    if options.hidden {
        hidden::run(&options, &bricks)
    } else {
        window::run(options, bricks)
    }
}
