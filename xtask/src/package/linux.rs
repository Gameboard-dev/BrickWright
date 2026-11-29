//! The Linux packages: a `.tar.gz` for any distribution, and a `.deb` for
//! Debian, Ubuntu and Mint, which puts the same files where Debian keeps
//! them, with a menu entry and an icon.
//!
//! It is built on the oldest Ubuntu that GitHub runs, so that the program
//! needs no newer C library than that one's.

use super::{build, file, from_template, place, program, Job, Placed};
use crate::notices::NOTICES;
use crate::programs::{self, run};
use crate::words::words;
use std::process::Command;

/// What the `.tar.gz` holds, in one folder named for the version.
pub const TAR: &[Placed] = &[
    program("brickwright"),
    file("packaging/linux/brickwright.desktop", "brickwright.desktop"),
    file("app/assets/icon-256.png", "icon-256.png"),
    file("README.md", "README.md"),
    file("LICENSE", "LICENSE"),
    file(NOTICES, NOTICES),
];

/// What the `.deb` installs, from the system's root. Debian keeps a
/// package's licence as `copyright` in its folder of docs.
/// https://www.debian.org/doc/debian-policy/ch-docs.html#copyright-information
pub const DEB: &[Placed] = &[
    program("usr/bin/brickwright"),
    file("packaging/linux/brickwright.desktop", "usr/share/applications/brickwright.desktop"),
    file("app/assets/icon-256.png", "usr/share/icons/hicolor/256x256/apps/brickwright.png"),
    file("LICENSE", "usr/share/doc/brickwright/copyright"),
    file(NOTICES, "usr/share/doc/brickwright/THIRD-PARTY-NOTICES.txt"),
];

/// The `.deb`'s control file, which names the package, its version, its
/// size and what it needs, with `{version}` and `{installed_size}` to be
/// put in. Vulkan's loader and D-Bus are what it needs besides the C library;
/// the window systems and the graphics driver are the system's own, opened
/// as it runs. https://www.debian.org/doc/debian-policy/ch-controlfields.html
pub const CONTROL: &str = "packaging/linux/control";

/// The `.tar.gz`'s one folder, and its name without `.tar.gz`.
pub fn folder(version: &str) -> String {
    format!("Brickwright-{version}-linux-x86_64")
}

pub fn make(job: &Job) -> Result<(), String> {
    let (version, staging, out) = (job.version, job.staging, job.out);
    let built = build(job, None)?;

    // The .tar.gz, packed from the staging folder so that every name in it
    // starts with its one folder.
    let folder = folder(version);
    let tar_gz = &super::Package::Linux.files(version)[0];
    place(TAR, &built, &staging.join(&folder))?;
    run(Command::new(programs::system("tar"))
        .current_dir(staging)
        .arg("-czf")
        .arg(out.join(tar_gz))
        .arg(&folder))?;

    // The .deb. Its Installed-Size is in kibibytes, as `du -sk` counts the
    // space the files take on disk, which is what dpkg compares with the
    // free space before installing.
    let root = staging.join(format!("brickwright_{version}_amd64"));
    place(DEB, &built, &root)?;
    let said =
        programs::output(Command::new(programs::system("du")).arg("-sk").arg(root.join("usr")))?;
    let size = said
        .split_whitespace()
        .next()
        .filter(|size| !size.is_empty() && size.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| words("unexpected", &[("program", &"du"), ("said", &said.trim())]))?;
    let values: [(&str, &dyn std::fmt::Display); 2] =
        [("version", &version), ("installed_size", &size)];
    from_template(CONTROL, &values, &root.join("DEBIAN").join("control"))?;
    // `--root-owner-group` makes every file root's in the package, as
    // installed files should be, whoever built it. Given a folder to write
    // in, dpkg-deb names the file from the control file, as
    // `Package::files` names it, which `super::make` checks.
    run(Command::new(programs::system("dpkg-deb"))
        .args(["--root-owner-group", "--build"])
        .arg(&root)
        .arg(out))
}
