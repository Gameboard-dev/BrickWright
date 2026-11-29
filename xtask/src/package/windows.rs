//! The Windows package: a `.zip` of the program, its readme, its licence
//! and the notices, side by side at its top.

use super::{build, file, place, program, Job, Placed};
use crate::notices::NOTICES;
use crate::programs::{self, run};
use std::process::Command;

/// What the `.zip` holds. The C runtime is linked into the program
/// (`.cargo/config.toml`), so nothing else is needed to run it.
pub const ZIP: &[Placed] = &[
    program("brickwright.exe"),
    file("README.md", "README.md"),
    file("LICENSE", "LICENSE"),
    file(NOTICES, NOTICES),
];

pub fn make(job: &Job) -> Result<(), String> {
    let (version, staging, out) = (job.version, job.staging, job.out);
    let built = build(job, None)?;
    place(ZIP, &built, staging)?;
    // bsdtar writes a .zip where `-a` is given and the name ends in .zip,
    // with each file named as it is listed, from the folder `-C` names.
    // https://man.freebsd.org/cgi/man.cgi?query=bsdtar
    let zip = out.join(&super::Package::Windows.files(version)[0]);
    run(Command::new(programs::windows_tar()?)
        .args(["-a", "-c", "-f"])
        .arg(&zip)
        .arg("-C")
        .arg(staging)
        .args(ZIP.iter().map(|placed| placed.to)))
}
