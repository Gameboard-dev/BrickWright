//! The workspace: its folders, its version, and the release tag's check.

use crate::programs::{self, variable};
use crate::words::words;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The workspace's folder: the parent of xtask's own, which cargo names
/// when it builds xtask.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask is in the workspace").to_path_buf()
}

/// The folder the packages are written to, `out/` in the workspace, which
/// the workflows upload from.
pub fn out() -> Result<PathBuf, String> {
    let out = root().join("out");
    std::fs::create_dir_all(&out)
        .map_err(|e| words("unwritten", &[("file", &out.display()), ("why", &e)]))?;
    Ok(out)
}

/// What the jobs need to know of the workspace, as cargo knows it.
pub struct Workspace {
    /// The folder cargo builds in, following `CARGO_TARGET_DIR` and cargo's
    /// own settings as cargo follows them.
    pub target: PathBuf,
    /// The editor's version, such as `0.4.0`, which every crate of the
    /// workspace takes from `[workspace.package]`.
    pub version: String,
    /// The version of `wasm-bindgen` that `app/Cargo.toml` pins exactly
    /// (`"=0.2.129"`). The `wasm-bindgen` program must be that same version,
    /// or it refuses the compiled page.
    pub wasm_bindgen: String,
}

/// Asks cargo about the workspace, once, with `cargo metadata`, rather than
/// reading `Cargo.toml` here a second way.
/// https://doc.rust-lang.org/cargo/commands/cargo-metadata.html
pub fn workspace() -> Result<Workspace, String> {
    let said = programs::output(Command::new(programs::cargo()?).current_dir(root()).args([
        "metadata",
        "--format-version",
        "1",
        "--no-deps",
        "--offline",
    ]))?;
    let said: serde_json::Value =
        serde_json::from_str(&said).map_err(|e| words("no_metadata", &[("why", &e)]))?;
    let missing = |what: &str| {
        let why = format!("no {what}");
        words("no_metadata", &[("why", &why)])
    };
    let target = said["target_directory"].as_str().ok_or_else(|| missing("target_directory"))?;
    let app = said["packages"]
        .as_array()
        .and_then(|packages| packages.iter().find(|p| p["name"] == "brickwright-app"))
        .ok_or_else(|| missing("brickwright-app"))?;
    let version = app["version"].as_str().ok_or_else(|| missing("version"))?;
    let wasm_bindgen = app["dependencies"]
        .as_array()
        .and_then(|dependencies| dependencies.iter().find(|d| d["name"] == "wasm-bindgen"))
        .and_then(|dependency| dependency["req"].as_str()?.strip_prefix('='))
        .ok_or_else(|| words("no_wasm_bindgen_version", &[]))?;
    Ok(Workspace {
        target: PathBuf::from(target),
        version: version.to_string(),
        wasm_bindgen: wasm_bindgen.to_string(),
    })
}

/// The editor's version, checked against the release's tag where xtask
/// runs for one.
///
/// GitHub sets `GITHUB_REF_TYPE` to `tag` and `GITHUB_REF_NAME` to the
/// tag's name, such as `v0.4.0`, in a workflow started by a tag. The tag
/// must then be `v` and the version exactly, so that a release is never
/// named for a version its program doesn't say it is. Anywhere else, such
/// as a dry run of the release on a branch, or on a developer's computer,
/// there is no tag and the version is used as it is.
pub fn checked_version(workspace: &Workspace) -> Result<&str, String> {
    let version = workspace.version.as_str();
    if variable("GITHUB_REF_TYPE").is_some_and(|kind| kind == "tag") {
        let tag = variable("GITHUB_REF_NAME").unwrap_or_default();
        let tag = tag.to_string_lossy();
        if !is_tag_of(&tag, version) {
            return Err(words(
                "tag_not_version",
                &[("tag", &format!("{tag:?}")), ("version", &version)],
            ));
        }
    }
    Ok(version)
}

/// Whether a tag names this version: `v` and then the version, exactly.
fn is_tag_of(tag: &str, version: &str) -> bool {
    tag.strip_prefix('v') == Some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo names the workspace's version, which is xtask's own, and the
    /// version of wasm-bindgen that the editor pins.
    #[test]
    fn cargo_names_the_version_and_wasm_bindgen() {
        let workspace = workspace().unwrap();
        assert_eq!(workspace.version, env!("CARGO_PKG_VERSION"));
        let parts = workspace.wasm_bindgen.split('.');
        assert!(parts.clone().count() == 3 && parts.into_iter().all(|p| p.parse::<u32>().is_ok()));
        assert!(workspace.target.is_absolute());
    }

    /// Only `v` and the version exactly is the version's tag: anything
    /// added, missing or of another case is refused.
    #[test]
    fn a_tag_must_be_the_version_exactly() {
        let version = "0.4.0";
        assert!(is_tag_of("v0.4.0", version));
        let hostile = [
            "",
            "v",
            "0.4.0",
            "V0.4.0",
            "vv0.4.0",
            "v0.4.0 ",
            " v0.4.0",
            "v0.4.0\n",
            "v0.4.0\r",
            "v0.4.0;rm -rf /",
            "v0.4.0 && echo x",
            "v0.4.0'\"",
            "v0.4.0/../x",
            "v0.4.0\0",
            "v0.4.00",
            "v0.4",
            "v0x4x0",
            "v0.4.0-rc.1",
            "v\u{ff10}.4.0",
            "refs/tags/v0.4.0",
            "$(echo v0.4.0)",
        ];
        for tag in hostile {
            assert!(!is_tag_of(tag, version), "{tag:?}");
        }
    }
}
