//! `cargo xtask web`: the web page, one `index.html` that opens straight
//! from disk.
//!
//! A page opened from disk may not fetch other files, so a page made of
//! several files needs a web server. This job makes it one file. It
//! compiles the editor to WebAssembly, runs `wasm-bindgen` over it, and
//! writes `dist/index.html` from `app/web/index.html` with every file that
//! page names put inside it: the style, the icon, the scripts, and the
//! compiled program as base64 text.

use crate::programs::{self, run};
use crate::words::words;
use crate::workspace;
use base64::Engine;
use std::path::PathBuf;
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

/// Builds the page and gives the path of `dist/index.html`.
pub fn build() -> Result<PathBuf, String> {
    let cargo = programs::cargo()?;
    let wasm_bindgen = programs::installed("wasm-bindgen")?;
    let root = workspace::root();
    // The page is built in a target folder of its own, so that building it
    // never waits on, or disturbs, a build of the desktop program.
    let target = workspace::workspace()?.target.join("web");
    run(Command::new(&cargo)
        .current_dir(&root)
        .args([
            "build",
            "--locked",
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
            return Err(words("no_html_tag", &[("tag", &tag)]));
        }
        page = page.replace(tag, &with);
    }
    let out = root.join("dist").join("index.html");
    std::fs::create_dir_all(out.parent().expect("the page is in a folder"))
        .and_then(|()| std::fs::write(&out, &page))
        .map_err(|e| words("unwritten", &[("file", &out.display()), ("why", &e)]))?;
    println!("{}", words("page", &[("file", &out.display()), ("bytes", &page.len())]));
    Ok(out)
}
