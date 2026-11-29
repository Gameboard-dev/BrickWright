//! Brickwright's build and release jobs, run as `cargo xtask <job>`.
//!
//! ```sh
//! cargo xtask --help
//! ```
//!
//! The jobs are a Rust program in the workspace, after the cargo-xtask
//! pattern (https://github.com/matklad/cargo-xtask), so that the release
//! workflow's steps can be run, read and tested like the rest of the code,
//! on any computer, and the workflows hold one line of YAML per step. The
//! alias `cargo xtask` is set in `.cargo/config.toml`. xtask is never part
//! of what users download.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

mod checksums;
mod notices;
mod package;
mod programs;
mod web;
mod words;
mod workspace;

use words::words;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments.as_slice() {
        [] | ["--help" | "-h" | "help"] => {
            println!("{}", words("help", &[]));
            Ok(())
        }
        ["web"] => web::build().map(|_| ()),
        ["notices"] => notices::write(),
        ["install", tool] => notices::install(tool),
        ["package", package] => package::make(package),
        ["checksums"] => checksums::write(),
        _ => {
            let asked = arguments.join(" ");
            Err(words("unknown_job", &[("job", &asked)]))
        }
    };
    if let Err(why) = done {
        eprintln!("{}", words("error", &[("why", &why)]));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    /// The text of every source file of xtask, for the tests that read the
    /// code.
    pub fn sources() -> Vec<String> {
        let mut files = Vec::new();
        let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        files
    }

    /// Every environment variable xtask reads is described in
    /// docs/building.md: each is read through `programs::variable`, whose
    /// calls are found in the code.
    #[test]
    fn every_variable_is_documented() {
        let building =
            std::fs::read_to_string(crate::workspace::root().join("docs").join("building.md"))
                .unwrap();
        let mut found = 0;
        let mut reads = 0;
        for code in sources() {
            let code = code.split("#[cfg(test)]").next().unwrap();
            reads += code.matches("env::var").count();
            for (at, _) in code.match_indices("variable(\"") {
                let name = code[at + "variable(\"".len()..].split('"').next().unwrap();
                assert!(building.contains(&format!("`{name}`")), "{name} is not in building.md");
                found += 1;
            }
        }
        assert!(found >= 7, "only {found} variables were found");
        assert_eq!(reads, 1, "every variable is read through programs::variable");
    }

    /// Every job is in the help, by the words it is asked for with.
    #[test]
    fn the_help_names_every_job() {
        let help = crate::words("help", &[]);
        let packages =
            crate::package::Package::ALL.map(|package| format!("package {}", package.name()));
        let jobs = ["web", "notices", "install wasm-bindgen", "install cargo-about", "checksums"];
        for job in jobs.iter().copied().chain(packages.iter().map(String::as_str)) {
            assert!(help.contains(&format!("cargo xtask {job}")), "{job}");
        }
    }
}
