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
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

/// What this program says, by its key under `pack` in the editor's own
/// language file, with each `{name}` in it put in for its value, in one
/// pass. The editor's `text::words!` does the same, but this program is
/// built on its own, to build the editor, and must not need the editor
/// compiled first; so it reads the same file here.
fn words(key: &str, values: &[(&str, &dyn Display)]) -> String {
    use std::fmt::Write;
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../app/languages/en.json")).expect("en.json parses");
    let words = file["pack"][key].as_str().map_or_else(|| format!("pack.{key}"), String::from);
    let mut out = String::with_capacity(words.len());
    let mut rest = words.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').and_then(|close| {
            let value = values.iter().find(|(name, _)| *name == &after[..close]);
            value.map(|(_, value)| (close, value))
        });
        match named {
            Some((close, value)) => {
                // Writing to a String cannot fail.
                let _ = write!(out, "{value}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn main() {
    if let Err(why) = pack() {
        eprintln!("{}", words("error", &[("why", &why)]));
        std::process::exit(1);
    }
}

fn pack() -> Result<(), String> {
    // cargo sets these when it runs this program: its own path, and this
    // crate's folder, whose parent is the workspace.
    let cargo = PathBuf::from(std::env::var_os("CARGO").ok_or_else(|| words("not_cargo", &[]))?);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate is in the workspace")
        .to_path_buf();
    // `cargo install` puts programs in cargo's own bin folder: CARGO_HOME's,
    // or `.cargo/bin` in the home folder where CARGO_HOME is not set.
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let cargo_home = set("CARGO_HOME")
        .or_else(|| set("USERPROFILE").or_else(|| set("HOME")).map(|home| home.join(".cargo")))
        .ok_or_else(|| words("no_cargo_home", &[]))?;
    let wasm_bindgen =
        cargo_home.join("bin").join(format!("wasm-bindgen{}", std::env::consts::EXE_SUFFIX));
    if !wasm_bindgen.is_file() {
        return Err(words("no_wasm_bindgen", &[("file", &wasm_bindgen.display())]));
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
        std::fs::read(&path).map_err(|e| words("unread", &[("file", &path.display()), ("why", &e)]))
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
            return Err(words("no_tag", &[("tag", &tag)]));
        }
        page = page.replace(tag, &with);
    }
    let out = root.join("dist").join("index.html");
    std::fs::create_dir_all(out.parent().expect("the page is in a folder"))
        .and_then(|()| std::fs::write(&out, &page))
        .map_err(|e| words("unwritten", &[("file", &out.display()), ("why", &e)]))?;
    println!("{}", words("page", &[("file", &out.display()), ("bytes", &page.len())]));
    Ok(())
}

/// Runs a program and waits for it. Its output goes to this program's.
fn run(command: &mut Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status =
        command.status().map_err(|e| words("unstarted", &[("program", &name), ("why", &e)]))?;
    if status.success() {
        Ok(())
    } else {
        Err(words("failed", &[("program", &name), ("status", &status)]))
    }
}

#[cfg(test)]
mod tests {
    /// Every key this program says is in the language file, with exactly
    /// the values it is given named in it: the calls are found in this
    /// file's own text.
    #[test]
    fn every_message_is_there_with_its_values() {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../../app/languages/en.json")).unwrap();
        let code = include_str!("main.rs");
        let code = &code[..code.find("#[cfg(test)]").unwrap()];
        let mut checked = 0;
        for (at, _) in code.match_indices("words(\"") {
            let call = &code[at + "words(\"".len()..];
            let key = call.split('"').next().unwrap();
            let words =
                file["pack"][key].as_str().unwrap_or_else(|| panic!("pack.{key} is missing"));
            // The values are the call's ("name", &value) pairs, up to its end.
            let end = call.find("])").unwrap();
            let given: std::collections::BTreeSet<&str> = call[..end]
                .split("(\"")
                .skip(1)
                .map(|pair| pair.split('"').next().unwrap())
                .collect();
            let named: std::collections::BTreeSet<&str> = words
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}').map(|(name, _)| name))
                .collect();
            assert_eq!(named, given, "pack.{key}");
            checked += 1;
        }
        assert!(checked >= 10, "only {checked} messages were found");
    }
}
