//! `cargo xtask notices` writes `THIRD-PARTY-NOTICES.txt`, and `cargo xtask
//! install` installs the two tools the jobs need, each at the one version
//! they are made with.

use crate::programs::{self, run};
use crate::words::words;
use crate::workspace;
use std::process::Command;

/// The file of notices, in the workspace's folder, where each package
/// takes it from.
pub const NOTICES: &str = "THIRD-PARTY-NOTICES.txt";

/// The version of cargo-about the notices are written with. Another
/// version may write them differently, so it is pinned here, the one place
/// that installs it.
const CARGO_ABOUT: &str = "0.9.3";

/// Writes the licences of everything built into the program, from the
/// crates' own licence files at the versions in `Cargo.lock`, as
/// `packaging/notices/about.toml` sets up. cargo-about fails, and so stops
/// the release, if a crate's licence can't be read or isn't one accepted
/// there. https://embarkstudios.github.io/cargo-about/
pub fn write() -> Result<(), String> {
    let cargo = programs::cargo()?;
    let root = workspace::root();
    // Every crate's files first, as Cargo.lock names them, so that
    // `--frozen` can then refuse any further change or download.
    run(Command::new(&cargo).current_dir(&root).args(["fetch", "--locked"]))?;
    // `cargo about` is cargo-about, which cargo finds in its own bin
    // folder, where `cargo xtask install cargo-about` put it.
    run(Command::new(&cargo).current_dir(&root).args([
        "about",
        "generate",
        "--frozen",
        "--fail",
        "-c",
        "packaging/notices/about.toml",
        "-m",
        "app/Cargo.toml",
        "packaging/notices/notices.hbs",
        "-o",
        NOTICES,
    ]))
}

/// Installs `wasm-bindgen` or `cargo-about` with `cargo install --locked`,
/// at its pinned version: `wasm-bindgen-cli` at exactly the version of the
/// `wasm-bindgen` crate in `app/Cargo.toml`, and cargo-about at
/// [`CARGO_ABOUT`]. `--locked` builds each with the crates its own
/// `Cargo.lock` names, so that what is installed is what was released.
pub fn install(tool: &str) -> Result<(), String> {
    // cargo-about builds its program only with its `cli` feature, which is
    // not among its defaults: without it, `cargo install` builds the crate,
    // installs nothing, and only warns.
    let (package, version, features) = match tool {
        "wasm-bindgen" => ("wasm-bindgen-cli", workspace::workspace()?.wasm_bindgen, None),
        "cargo-about" => ("cargo-about", CARGO_ABOUT.to_string(), Some("cli")),
        _ => return Err(words("unknown_tool", &[("tool", &tool)])),
    };
    let mut install = Command::new(programs::cargo()?);
    install.args(["install", package, "--version", &version, "--locked"]);
    if let Some(features) = features {
        install.args(["--features", features]);
    }
    run(&mut install)
}
