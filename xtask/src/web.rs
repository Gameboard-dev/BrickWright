//! `cargo xtask web`: the web page, one `index.html` that opens straight
//! from disk.
//!
//! A page opened from disk may not fetch other files, so a page made of
//! several files needs a web server. This job makes it one file. It
//! compiles the editor to WebAssembly with the `dist` profile, as the
//! desktop packages are built, runs `wasm-bindgen` over it, and writes
//! `dist/index.html` from `app/web/index.html`, which is the page with a
//! place for each file it carries, written as a name in braces ([`PLACES`]):
//! the style, the icon, the scripts, and the compiled program, compressed
//! and then written as base64 text. The page's HTML is written there alone;
//! this job puts in what goes in each place, and nothing else.
//!
//! Base64 takes four bytes of text for three of the program, so the
//! program is compressed first: about 13 MB of WebAssembly goes into the
//! page as about 8 MB, where uncompressed it took 19. The page unpacks it
//! with the browser's own `DecompressionStream` (`app/web/loader.js`).
//! GitHub Pages compresses what it sends anyway; the release's `.html`
//! file, which is downloaded as it is, gains the most.

use crate::programs::{self, run};
use crate::words::words;
use crate::workspace;
use base64::Engine;
use std::path::PathBuf;
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

/// The profile the page is built with: `dist`, the shipped build, with the
/// whole program optimised as one at link time and its symbols taken out,
/// which makes the WebAssembly about a sixth smaller than `release`.
const PROFILE: &str = "dist";

/// How hard the program is compressed, of miniz_oxide's 0 to 10: the most,
/// since it is done once for each build and saves every download.
const PACKING: u8 = 10;

/// The places in `app/web/index.html` this job fills, each written there as
/// its name in braces. Two are in the page's Content Security Policy: the
/// hashes of its inline scripts and of its style, known only once they are
/// built. A browser runs an inline script, or takes an inline style, only
/// if the policy names its hash, so nothing put into the page later, by a
/// fault or by anyone else, would run.
/// https://www.w3.org/TR/CSP3/#grammardef-hash-source
const PLACES: [&str; 8] =
    ["bindings", "icon", "loader", "program", "program_bytes", "script_hashes", "style", "style_hash"];

/// The policy's word for an inline script or style: the SHA-256 of its
/// text, exactly as it stands between its tags, in base64.
fn hash(text: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes())))
}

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
            "--profile",
            PROFILE,
            "-p",
            "brickwright-app",
            "--lib",
            "--target",
            TARGET,
            "--target-dir",
        ])
        .arg(&target))?;
    let built = target.join(TARGET).join(PROFILE).join("brickwright_app.wasm");
    let bound = target.join("bound");
    run(Command::new(&wasm_bindgen)
        .args(["--target", "no-modules", "--no-typescript", "--out-dir"])
        .arg(&bound)
        .arg(&built))?;

    let web = root.join("app").join("web");
    let read =
        |path: PathBuf| std::fs::read(&path).map_err(|e| words("unread", &[("file", &path.display()), ("why", &e)]));
    let text = |path: PathBuf| read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let base64 = |bytes: Vec<u8>| base64::engine::general_purpose::STANDARD.encode(bytes);
    // A script's text must not hold the tag that would end it.
    let script = |js: String| js.replace("</script", "<\\/script");

    // What goes inside each inline script and the style, as the page holds
    // it: the page's policy names each by its hash.
    let style = format!("\n{}", text(web.join("style.css"))?);
    let bindings = format!("\n{}", script(text(bound.join("brickwright_app.js"))?));
    let loader = format!("\n{}", script(text(web.join("loader.js"))?));
    // The compiled program, whose size the loading screen's bar counts up
    // to, and the icon, which the page shows twice: as its tab's icon and
    // on the loading screen.
    let program = read(bound.join("brickwright_app_bg.wasm"))?;
    let icon = base64(read(web.join("icon.svg"))?);
    let template = text(web.join("index.html"))?;
    // The page has a place for each of these, and no other: a place left
    // empty, or a file put in nowhere, is a fault in the page.
    let found = brickwright_core::fill::placeholders(&template);
    if !found.iter().copied().eq(PLACES) {
        let found = found.into_iter().collect::<Vec<_>>().join(", ");
        return Err(words("page_places", &[("found", &found), ("places", &PLACES.join(", "))]));
    }
    let values: [(&str, &dyn std::fmt::Display); 8] = [
        ("bindings", &bindings),
        ("icon", &icon),
        ("loader", &loader),
        ("program", &base64(miniz_oxide::deflate::compress_to_vec_zlib(&program, PACKING))),
        ("program_bytes", &program.len()),
        ("script_hashes", &[&bindings, &loader].map(|script| hash(script)).join(" ")),
        ("style", &style),
        ("style_hash", &hash(&style)),
    ];
    let page = brickwright_core::fill::fill(&template, &values);
    let out = root.join("dist").join("index.html");
    std::fs::create_dir_all(out.parent().expect("the page is in a folder"))
        .and_then(|()| std::fs::write(&out, &page))
        .map_err(|e| words("unwritten", &[("file", &out.display()), ("why", &e)]))?;
    println!("{}", words("page", &[("file", &out.display()), ("bytes", &page.len())]));
    Ok(out)
}

#[cfg(test)]
mod tests {
    /// A hash is written as the policy's grammar has it: the example of
    /// the CSP standard, whose script `alert('Hello, world.');` has this one.
    /// https://www.w3.org/TR/CSP3/#grammardef-hash-source
    #[test]
    fn a_hash_is_the_standards() {
        assert_eq!(super::hash("alert('Hello, world.');"), "'sha256-qznLcsROx4GACP2dm0UCKCzCG+HiZ1guq6ZZDob/Tng='");
    }

    /// What the page carries unpacks to what went in: zlib, which the
    /// browser's DecompressionStream("deflate") reads.
    #[test]
    fn the_program_unpacks_to_itself() {
        let program: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&program, super::PACKING);
        assert!(packed.len() < program.len());
        assert_eq!(miniz_oxide::inflate::decompress_to_vec_zlib(&packed).unwrap(), program);
    }

    /// The page has a place for each file this job fills, and no other.
    #[test]
    fn the_page_has_every_place_and_no_other() {
        let page =
            std::fs::read_to_string(crate::workspace::root().join("app").join("web").join("index.html")).unwrap();
        assert!(brickwright_core::fill::placeholders(&page).into_iter().eq(super::PLACES));
    }

    /// The page's policy has a place for each kind of hash, and loads
    /// nothing from anywhere: every other kind of source is 'none'.
    #[test]
    fn the_page_has_a_policy_with_places_for_its_hashes() {
        let page =
            std::fs::read_to_string(crate::workspace::root().join("app").join("web").join("index.html")).unwrap();
        let policy = page
            .split(r#"http-equiv="Content-Security-Policy" content=""#)
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert!(policy.contains("script-src 'wasm-unsafe-eval' {script_hashes};"), "{policy}");
        assert!(policy.contains("style-src {style_hash};"), "{policy}");
        assert!(policy.starts_with("default-src 'none'") && !policy.contains("unsafe-inline"), "{policy}");
        // Pictures only as data in the page, or made by the page itself:
        // the editor's own pointer is shown from a blob: address.
        assert!(policy.contains("img-src data: blob:;"), "{policy}");
    }
}
