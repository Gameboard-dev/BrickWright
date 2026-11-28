//! Builds the web page: one `index.html` that opens straight from disk.
//!
//! ```sh
//! cargo run --release -p brickwright-pack
//! ```
//!
//! A page opened from disk may not fetch other files, so a page made of
//! several files needs a web server. This program makes it one file. It
//! compiles the editor to WebAssembly, runs `wasm-bindgen` over it, and
//! writes `dist/index.html` from `app/web/index.html` with every file that
//! page names put inside it: the style, the icon, the scripts, and the
//! compiled program as base64 text.
//!
//! It runs two other programs, `cargo` and `wasm-bindgen`. Both are started
//! by their full paths with their arguments as a list, never through a
//! shell.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

use base64::Engine;
use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

fn main() {
    if let Err(why) = pack() {
        eprintln!("error: {why}");
        std::process::exit(1);
    }
}

fn pack() -> Result<(), String> {
    // cargo sets these when it runs this program: its own path, and this
    // crate's folder, whose parent is the workspace.
    let cargo = PathBuf::from(
        std::env::var_os("CARGO")
            .ok_or("run this with cargo: cargo run --release -p brickwright-pack")?,
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate is in the workspace")
        .to_path_buf();
    // `cargo install` puts programs in cargo's own bin folder: CARGO_HOME's,
    // or `.cargo/bin` in the home folder where CARGO_HOME is not set.
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let cargo_home = set("CARGO_HOME")
        .or_else(|| set("USERPROFILE").or_else(|| set("HOME")).map(|home| home.join(".cargo")))
        .ok_or("cargo's home folder is not known. Set CARGO_HOME to it.")?;
    let wasm_bindgen =
        cargo_home.join("bin").join(format!("wasm-bindgen{}", std::env::consts::EXE_SUFFIX));
    if !wasm_bindgen.is_file() {
        return Err(format!(
            "{} was not found. Install it once with: cargo install wasm-bindgen-cli --version 0.2.129 (the version pinned in app/Cargo.toml).",
            wasm_bindgen.display()
        ));
    }
    // The page is built in a target folder of its own, so that building it
    // never waits on, or disturbs, a build of the desktop program.
    let target = root.join("target").join("web");
    run(Command::new(&cargo)
        .current_dir(&root)
        .args([
            "build",
            "--release",
            "-p",
            "brickwright-app",
            "--lib",
            "--target",
            TARGET,
            "--target-dir",
        ])
        .arg(&target))?;
    let built = target.join(TARGET).join("release").join("brickwright_app.wasm");
    let bound = target.join("bound");
    run(Command::new(&wasm_bindgen)
        .args(["--target", "no-modules", "--no-typescript", "--out-dir"])
        .arg(&bound)
        .arg(&built))?;

    let web = root.join("app").join("web");
    let read = |path: PathBuf| {
        std::fs::read(&path).map_err(|e| format!("{} could not be read ({e}).", path.display()))
    };
    let text = |path: PathBuf| read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let base64 = |bytes: Vec<u8>| base64::engine::general_purpose::STANDARD.encode(bytes);
    // A script's text must not hold the tag that would end it.
    let script = |js: String| js.replace("</script", "<\\/script");

    let mut page = text(web.join("index.html"))?;
    let inlined = [
        (
            r#"<link rel="icon" href="icon.svg">"#,
            format!(
                r#"<link rel="icon" href="data:image/svg+xml;base64,{}">"#,
                base64(read(web.join("icon.svg"))?)
            ),
        ),
        (
            r#"<link rel="stylesheet" href="style.css">"#,
            format!("<style>\n{}</style>", text(web.join("style.css"))?),
        ),
        (
            r#"<script id="wasm" type="application/wasm-base64" src="brickwright_app_bg.wasm"></script>"#,
            format!(
                r#"<script id="wasm" type="application/wasm-base64">{}</script>"#,
                base64(read(bound.join("brickwright_app_bg.wasm"))?)
            ),
        ),
        (
            r#"<script src="brickwright_app.js"></script>"#,
            format!("<script>\n{}</script>", script(text(bound.join("brickwright_app.js"))?)),
        ),
        (
            r#"<script src="loader.js"></script>"#,
            format!("<script>\n{}</script>", script(text(web.join("loader.js"))?)),
        ),
    ];
    for (tag, with) in inlined {
        if !page.contains(tag) {
            return Err(format!(
                "app/web/index.html no longer has the tag {tag}, which this program replaces."
            ));
        }
        page = page.replace(tag, &with);
    }
    let out = root.join("dist").join("index.html");
    std::fs::create_dir_all(out.parent().expect("the page is in a folder"))
        .and_then(|()| std::fs::write(&out, &page))
        .map_err(|e| format!("{} could not be written ({e}).", out.display()))?;
    println!("page: {} ({} bytes). Open it in Chrome or Edge.", out.display(), page.len());
    Ok(())
}

/// Runs a program and waits for it. Its output goes to this program's.
fn run(command: &mut Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(|e| format!("{name} could not be started ({e})."))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} failed ({status}). Its own messages are above."))
    }
}
