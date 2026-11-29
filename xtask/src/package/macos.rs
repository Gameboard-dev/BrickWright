//! The macOS package: a `.dmg` holding `Brickwright.app`, one program for
//! both Apple silicon and Intel Macs, beside a link to the Applications
//! folder to drag it to.
//!
//! The oldest macOS it runs on, 11, is set in `.cargo/config.toml`.

use super::{build, file, from_template, place, program, unwritten, Job, Placed};
use crate::notices::NOTICES;
use crate::programs::{self, run};
use std::path::Path;
use std::process::Command;

/// What the app holds, beside its `Info.plist` and its icon, which are made.
pub const APP: &[Placed] = &[
    program("Brickwright.app/Contents/MacOS/brickwright"),
    file("LICENSE", "Brickwright.app/Contents/Resources/LICENSE"),
    file(NOTICES, "Brickwright.app/Contents/Resources/THIRD-PARTY-NOTICES.txt"),
];

/// The two kinds of Mac, built one at a time and joined into one program.
const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

/// The sides of the icon's pictures, each a size macOS asks for, made
/// from the largest picture there is, 256 by 256.
const ICON_SIDES: [u32; 4] = [16, 32, 128, 256];

pub fn make(job: &Job) -> Result<(), String> {
    let (version, staging, out) = (job.version, job.staging, job.out);
    // Both kinds of Mac, made one program by lipo.
    let mut built = Vec::with_capacity(TARGETS.len());
    for target in TARGETS {
        built.push(build(job, Some(target))?);
    }
    let universal = staging.join("brickwright");
    run(Command::new(programs::system("lipo"))
        .args(["-create", "-output"])
        .arg(&universal)
        .args(&built))?;

    // The app is laid out in the folder the .dmg is made from.
    let dmg = staging.join("dmg");
    let app = dmg.join("Brickwright.app");
    place(APP, &universal, &dmg)?;
    let contents = app.join("Contents");
    from_template(
        "packaging/macos/Info.plist",
        &[("version", &version)],
        &contents.join("Info.plist"),
    )?;

    // The icon, at each size macOS asks for, from the largest picture.
    let iconset = staging.join("icon.iconset");
    std::fs::create_dir_all(&iconset).map_err(|e| unwritten(&iconset, &e))?;
    let picture = crate::workspace::root().join("app").join("assets").join("icon-256.png");
    for side in ICON_SIDES {
        let side = side.to_string();
        run(Command::new(programs::system("sips"))
            .args(["-z", &side, &side])
            .arg(&picture)
            .arg("--out")
            .arg(iconset.join(format!("icon_{side}x{side}.png"))))?;
    }
    run(Command::new(programs::system("iconutil"))
        .args(["-c", "icns"])
        .arg(&iconset)
        .arg("-o")
        .arg(contents.join("Resources").join("Brickwright.icns")))?;

    // An ad-hoc signature (`--sign -`, see `man codesign`): it names no
    // developer, so Gatekeeper still asks the user to allow the app once,
    // and it costs nothing. Apple silicon runs only signed code, and an app
    // whose signature does not seal its Info.plist and resources can be
    // refused as "damaged", which the user cannot click past. Signed last,
    // once the bundle is complete.
    run(Command::new(programs::system("codesign")).args(["--force", "--sign", "-"]).arg(&app))?;
    run(Command::new(programs::system("codesign"))
        .args(["--verify", "--strict", "--verbose=2"])
        .arg(&app))?;

    // The link to the Applications folder, which the app is dragged onto.
    link("/Applications", &dmg.join("Applications"))?;
    run(Command::new(programs::system("hdiutil"))
        .args(["create", "-volname", "Brickwright", "-srcfolder"])
        .arg(&dmg)
        .args(["-ov", "-format", "UDZO"])
        .arg(out.join(&super::Package::Macos.files(version)[0])))
}

/// A symbolic link at `at` to `to`. Only Unix makes the .dmg, so only Unix
/// makes the link.
#[cfg(unix)]
fn link(to: &str, at: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(to, at).map_err(|e| unwritten(at, &e))
}

#[cfg(not(unix))]
fn link(_: &str, at: &Path) -> Result<(), String> {
    Err(unwritten(at, &std::io::ErrorKind::Unsupported.into()))
}
