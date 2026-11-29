//! `cargo xtask package <system>`: builds the program as users get it, and
//! packs it for one system into `out/`.
//!
//! What each package holds is written once, in its system's table of
//! [`Placed`] files (`windows::ZIP`, `linux::TAR`, `linux::DEB`,
//! `macos::APP`), which the packing code follows and the tests check. Each
//! package is first laid out in a folder of its own under cargo's target
//! folder, as it will be unpacked, and then packed whole by the system's
//! own tool.

mod linux;
mod macos;
mod windows;

use crate::notices::NOTICES;
use crate::programs::{self, run};
use crate::words::words;
use crate::workspace;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A package, by the system it is for. The web page is one too: it is
/// released beside the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Windows,
    Linux,
    Macos,
    Web,
}

impl Package {
    pub const ALL: [Package; 4] = [Package::Windows, Package::Linux, Package::Macos, Package::Web];

    /// The name it is asked for by: `cargo xtask package <name>`.
    pub fn name(self) -> &'static str {
        match self {
            Package::Windows => "windows",
            Package::Linux => "linux",
            Package::Macos => "macos",
            Package::Web => "web",
        }
    }

    /// The files it makes in `out/`, for a version such as `0.4.0`. The
    /// release attaches each, with the notices and `SHA256SUMS`.
    pub fn files(self, version: &str) -> Vec<String> {
        match self {
            Package::Windows => vec![format!("Brickwright-{version}-windows-x86_64.zip")],
            Package::Linux => vec![
                format!("{}.tar.gz", linux::folder(version)),
                format!("brickwright_{version}_amd64.deb"),
            ],
            Package::Macos => vec![format!("Brickwright-{version}-macos-universal.dmg")],
            Package::Web => vec![format!("Brickwright-{version}-web.html")],
        }
    }
}

/// Where a packaged file comes from.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    /// The program, as built for the package's system.
    Program,
    /// A file of the workspace, by its path from the workspace's folder.
    File(&'static str),
}

/// One file of a package: where it comes from, where it goes, from the
/// package's top folder, and its Unix permissions. The permissions are
/// those of `install -m`: 755 for a program, which anyone may run, and 644
/// for anything else, which anyone may read and only its owner write.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub from: Source,
    pub to: &'static str,
    pub mode: u32,
}

const fn program(to: &'static str) -> Placed {
    Placed { from: Source::Program, to, mode: 0o755 }
}

const fn file(from: &'static str, to: &'static str) -> Placed {
    Placed { from: Source::File(from), to, mode: 0o644 }
}

/// Makes a package.
pub fn make(asked: &str) -> Result<(), String> {
    let package = Package::ALL
        .into_iter()
        .find(|package| package.name() == asked)
        .ok_or_else(|| words("unknown_package", &[("package", &asked)]))?;
    let workspace = workspace::workspace()?;
    let version = workspace::checked_version(&workspace)?;
    let out = workspace::out()?;
    if package == Package::Web {
        let page = crate::web::build()?;
        let to = out.join(&package.files(version)[0]);
        std::fs::copy(&page, &to).map_err(|e| unwritten(&to, &e))?;
    } else {
        // Each system's tools are its own, so its package is made on it.
        let here = std::env::consts::OS;
        if here != package.name() {
            return Err(words("wrong_system", &[("package", &package.name()), ("here", &here)]));
        }
        let notices = workspace::root().join(NOTICES);
        if !notices.is_file() {
            return Err(words("no_notices", &[("file", &notices.display())]));
        }
        let staging = workspace.target.join("package").join(package.name());
        fresh(&staging)?;
        let job = Job { version, target: &workspace.target, staging: &staging, out: &out };
        match package {
            Package::Windows => windows::make(&job)?,
            Package::Linux => linux::make(&job)?,
            Package::Macos => macos::make(&job)?,
            Package::Web => unreachable!("the web page is made above"),
        }
    }
    for name in package.files(version) {
        let file = out.join(name);
        if !file.is_file() {
            return Err(words("not_made", &[("file", &file.display())]));
        }
        println!("{}", words("made", &[("file", &file.display())]));
    }
    Ok(())
}

/// What one system's packing is given.
struct Job<'a> {
    /// The version, checked against the release's tag.
    version: &'a str,
    /// cargo's target folder, where the program is built.
    target: &'a Path,
    /// The package's own empty folder, where it is laid out.
    staging: &'a Path,
    /// `out/`, where the package is written.
    out: &'a Path,
}

/// Builds the program as users get it: the `dist` profile, from the
/// committed `Cargo.lock`, for one target, or for the system it is built
/// on where none is named. Gives the program's path.
fn build(job: &Job, target: Option<&str>) -> Result<PathBuf, String> {
    let mut command = Command::new(programs::cargo()?);
    command.current_dir(workspace::root()).args([
        "build",
        "--locked",
        "--profile",
        "dist",
        "-p",
        "brickwright-app",
    ]);
    let mut built = job.target.to_path_buf();
    if let Some(target) = target {
        command.args(["--target", target]);
        built.push(target);
    }
    run(&mut command)?;
    Ok(built.join("dist").join(format!("brickwright{}", std::env::consts::EXE_SUFFIX)))
}

/// Copies each file of a table into a package's folder, making the folders
/// on its way and setting its permissions, as `install -D -m` does.
fn place(table: &[Placed], program: &Path, into: &Path) -> Result<(), String> {
    let root = workspace::root();
    for placed in table {
        let from = match placed.from {
            Source::Program => program.to_path_buf(),
            Source::File(path) => root.join(path),
        };
        let to = into.join(placed.to);
        std::fs::create_dir_all(to.parent().expect("a placed file is in a folder"))
            .and_then(|()| std::fs::copy(&from, &to))
            .map_err(|e| {
                words("uncopied", &[("from", &from.display()), ("to", &to.display()), ("why", &e)])
            })?;
        set_mode(&to, placed.mode)?;
    }
    Ok(())
}

/// Sets a file's Unix permissions. Windows has none of its own to set, and
/// its `.zip` carries none.
#[cfg(unix)]
fn set_mode(file: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode))
        .map_err(|e| unwritten(file, &e))
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> Result<(), String> {
    Ok(())
}

/// Empties a folder, or makes it, so that nothing of an earlier run is
/// packed.
fn fresh(folder: &Path) -> Result<(), String> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| unwritten(folder, &e))?;
    }
    std::fs::create_dir_all(folder).map_err(|e| unwritten(folder, &e))
}

/// A file made from a template in `packaging/`, with each `{name}` in it
/// put in for its value.
fn from_template(
    template: &str,
    values: &[(&str, &dyn std::fmt::Display)],
    to: &Path,
) -> Result<(), String> {
    let file = workspace::root().join(template);
    // A checkout on Windows may end its lines with CR LF; Debian's control
    // file must end them with LF alone, and the others take either.
    let text = std::fs::read_to_string(&file)
        .map_err(|e| words("unread", &[("file", &file.display()), ("why", &e)]))?
        .replace("\r\n", "\n");
    let text = brickwright_core::fill::fill(&text, values);
    std::fs::create_dir_all(to.parent().expect("a made file is in a folder"))
        .and_then(|()| std::fs::write(to, text))
        .map_err(|e| unwritten(to, &e))
}

fn unwritten(file: &Path, why: &std::io::Error) -> String {
    words("unwritten", &[("file", &file.display()), ("why", why)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every table of what a package holds.
    fn tables() -> [(&'static str, &'static [Placed]); 4] {
        [
            ("windows zip", windows::ZIP),
            ("linux tar", linux::TAR),
            ("linux deb", linux::DEB),
            ("macos app", macos::APP),
        ]
    }

    #[test]
    fn the_files_are_named_for_the_version() {
        let names: Vec<String> =
            Package::ALL.into_iter().flat_map(|package| package.files("1.2.3")).collect();
        assert_eq!(
            names,
            [
                "Brickwright-1.2.3-windows-x86_64.zip",
                "Brickwright-1.2.3-linux-x86_64.tar.gz",
                "brickwright_1.2.3_amd64.deb",
                "Brickwright-1.2.3-macos-universal.dmg",
                "Brickwright-1.2.3-web.html",
            ]
        );
    }

    /// The names at the top of release.yml are the names the packages are
    /// given, for this workspace's version.
    #[test]
    fn the_release_lists_every_file() {
        let release =
            std::fs::read_to_string(workspace::root().join(".github/workflows/release.yml"))
                .unwrap();
        for package in Package::ALL {
            for name in package.files("<version>") {
                assert!(release.contains(&format!("#   {name} ")), "release.yml: {name}");
            }
        }
    }

    /// Each package holds the program once, as a program anyone may run,
    /// with its licence and the notices; no two files go to one place, and
    /// none goes out of the package's folder.
    #[test]
    fn each_package_holds_the_program_and_its_licences() {
        for (name, table) in tables() {
            let programs: Vec<&Placed> =
                table.iter().filter(|p| matches!(p.from, Source::Program)).collect();
            assert!(programs.len() == 1 && programs[0].mode == 0o755, "{name}");
            for needed in ["LICENSE", NOTICES] {
                let has = table.iter().any(|p| matches!(p.from, Source::File(f) if f == needed));
                assert!(has, "{name} has no {needed}");
            }
            for (at, placed) in table.iter().enumerate() {
                assert!(
                    !placed.to.starts_with('/')
                        && !placed.to.contains('\\')
                        && placed.to.split('/').all(|part| !part.is_empty() && part != ".."),
                    "{name}: {}",
                    placed.to
                );
                assert!(table[..at].iter().all(|p| p.to != placed.to), "{name}: {}", placed.to);
                if let Source::File(file) = placed.from {
                    assert_eq!(placed.mode, 0o644, "{name}: {file}");
                    // The notices are written by `cargo xtask notices`.
                    let there = file == NOTICES || workspace::root().join(file).is_file();
                    assert!(there, "{name}: {file} is not in the workspace");
                }
            }
        }
    }

    /// The files each package holds, where they are inside it: the layout
    /// users unpack, as the release workflow's scripts made it before
    /// xtask did.
    #[test]
    fn each_package_holds_these_files() {
        let to = |table: &[Placed]| table.iter().map(|p| p.to).collect::<Vec<_>>();
        assert_eq!(
            to(windows::ZIP),
            ["brickwright.exe", "README.md", "LICENSE", "THIRD-PARTY-NOTICES.txt"]
        );
        assert_eq!(
            to(linux::TAR),
            [
                "brickwright",
                "brickwright.desktop",
                "icon-256.png",
                "README.md",
                "LICENSE",
                "THIRD-PARTY-NOTICES.txt"
            ]
        );
        assert_eq!(
            to(linux::DEB),
            [
                "usr/bin/brickwright",
                "usr/share/applications/brickwright.desktop",
                "usr/share/icons/hicolor/256x256/apps/brickwright.png",
                "usr/share/doc/brickwright/copyright",
                "usr/share/doc/brickwright/THIRD-PARTY-NOTICES.txt"
            ]
        );
        assert_eq!(
            to(macos::APP),
            [
                "Brickwright.app/Contents/MacOS/brickwright",
                "Brickwright.app/Contents/Resources/LICENSE",
                "Brickwright.app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
            ]
        );
    }

    /// The .deb's control file names the version and size it is given, and
    /// nothing is left of the placeholders.
    #[test]
    fn the_control_file_is_filled_in() {
        let dir = std::env::temp_dir().join(format!("xtask-control-{}", std::process::id()));
        let to = dir.join("control");
        let values: [(&str, &dyn std::fmt::Display); 2] =
            [("version", &"1.2.3"), ("installed_size", &4321)];
        from_template(linux::CONTROL, &values, &to).unwrap();
        let control = std::fs::read_to_string(&to).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(control.contains("\nVersion: 1.2.3\n"), "{control}");
        assert!(control.contains("\nInstalled-Size: 4321\n"), "{control}");
        assert!(control.starts_with("Package: brickwright\n") && control.ends_with(".\n"));
        assert!(brickwright_core::fill::placeholders(&control).is_empty(), "{control}");
    }
}
