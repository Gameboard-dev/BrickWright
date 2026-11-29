//! The other programs xtask starts, how each is found, and running them.
//!
//! Every program is started with its arguments as a list, never through a
//! shell, so that no file name or version is ever read as shell code. Each
//! is found by a full path: cargo by the path cargo itself gives, the
//! programs `cargo install` put in cargo's own folder, and each system's
//! own tools at the place that system keeps them.

use crate::words::words;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// An environment variable, where it is set and not empty. Every variable
/// xtask reads is read here, and each is described in docs/building.md (a
/// test checks).
pub fn variable(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// The `cargo` that runs xtask. cargo sets `CARGO` to its own full path for
/// every program it runs, so the jobs build with that same cargo and
/// toolchain.
pub fn cargo() -> Result<PathBuf, String> {
    variable("CARGO").map(PathBuf::from).ok_or_else(|| words("not_cargo", &[]))
}

/// A program that `cargo install` put in cargo's own `bin` folder:
/// `CARGO_HOME`'s, or `.cargo` in the home folder where `CARGO_HOME` is not
/// set. The home folder is `USERPROFILE` on Windows and `HOME` elsewhere.
pub fn installed(name: &str) -> Result<PathBuf, String> {
    let home = variable("USERPROFILE").or_else(|| variable("HOME"));
    let cargo_home = variable("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|home| PathBuf::from(home).join(".cargo")))
        .ok_or_else(|| words("no_cargo_home", &[]))?;
    let program = cargo_home.join("bin").join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if program.is_file() {
        Ok(program)
    } else {
        Err(words("not_installed", &[("file", &program.display()), ("tool", &name)]))
    }
}

/// Windows' own `tar.exe`, bsdtar, which Windows 10 and later keep in
/// System32 and which writes a `.zip` as well as a `.tar`. It is found by
/// its full path under `SystemRoot`, the Windows folder, never on `PATH`,
/// where Git's GNU tar is often found first and can't write a `.zip`.
pub fn windows_tar() -> Result<PathBuf, String> {
    let windows = variable("SystemRoot").ok_or_else(|| words("no_system_root", &[]))?;
    Ok(PathBuf::from(windows).join("System32").join("tar.exe"))
}

/// A system's own program, at the full path the system keeps it: `/usr/bin`
/// on macOS, where the system's tools are sealed against change, and on
/// Ubuntu, where `/bin` is a link to it. A full path, rather than a search
/// of `PATH`, means a program of the same name elsewhere is never run.
pub fn system(name: &str) -> PathBuf {
    Path::new("/usr/bin").join(name)
}

/// Runs a program and waits for it. Its output goes to xtask's own.
pub fn run(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|e| unstarted(command, &e))?;
    if status.success() {
        Ok(())
    } else {
        Err(words("failed", &[("program", &name(command)), ("status", &status)]))
    }
}

/// Runs a program, waits for it, and gives what it printed. What it says
/// of errors still goes to xtask's own output.
pub fn output(command: &mut Command) -> Result<String, String> {
    let done = command
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| unstarted(command, &e))?;
    if done.status.success() {
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    } else {
        Err(words("failed", &[("program", &name(command)), ("status", &done.status)]))
    }
}

fn name(command: &Command) -> String {
    command.get_program().to_string_lossy().into_owned()
}

fn unstarted(command: &Command, why: &std::io::Error) -> String {
    words("unstarted", &[("program", &name(command)), ("why", why)])
}
