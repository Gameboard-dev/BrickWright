//! `cargo xtask checksums` writes `out/SHA256SUMS`: the SHA-256 checksum of
//! every file in `out/`, so that a download can be checked against it.
//!
//! Each line is the checksum in lowercase hexadecimal, two spaces and the
//! file's name, in the order of the names' bytes: the form `sha256sum`
//! writes, which `sha256sum -c SHA256SUMS` checks.

use crate::words::words;
use crate::workspace;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// The file of checksums, in `out/`.
const SUMS: &str = "SHA256SUMS";

pub fn write() -> Result<(), String> {
    let out = workspace::out()?;
    let unlisted = |e: std::io::Error| words("unread", &[("file", &out.display()), ("why", &e)]);
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&out).map_err(unlisted)? {
        let entry = entry.map_err(unlisted)?;
        let name = entry.file_name().into_string().map_err(|name| {
            words("unread", &[("file", &Path::new(&name).display()), ("why", &"not UTF-8")])
        })?;
        if entry.file_type().map_err(unlisted)?.is_file() && name != SUMS {
            names.push(name);
        }
    }
    if names.is_empty() {
        return Err(words("nothing_to_sum", &[("folder", &out.display())]));
    }
    names.sort_unstable();
    let mut sums = String::new();
    for name in &names {
        let file = out.join(name);
        let opened = std::fs::File::open(&file);
        let sum = opened
            .and_then(sha256)
            .map_err(|e| words("unread", &[("file", &file.display()), ("why", &e)]))?;
        sums.push_str(&line(&sum, name));
    }
    let file = out.join(SUMS);
    std::fs::write(&file, &sums)
        .map_err(|e| words("unwritten", &[("file", &file.display()), ("why", &e)]))?;
    print!("{sums}");
    Ok(())
}

/// The SHA-256 of what a reader gives, read a piece at a time, so that a
/// package of any size takes little memory.
fn sha256(mut from: impl Read) -> std::io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        match from.read(&mut buffer)? {
            0 => return Ok(hasher.finalize().into()),
            read => hasher.update(&buffer[..read]),
        }
    }
}

/// One line of `SHA256SUMS`.
fn line(sum: &[u8; 32], name: &str) -> String {
    use std::fmt::Write;
    let mut line = String::with_capacity(64 + 2 + name.len() + 1);
    for byte in sum {
        // Writing to a String cannot fail.
        let _ = write!(line, "{byte:02x}");
    }
    line.push_str("  ");
    line.push_str(name);
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The checksums of FIPS 180-2's examples, in sha256sum's form.
    /// https://csrc.nist.gov/csrc/media/publications/fips/180/2/archive/2002-08-01/documents/fips180-2.pdf
    #[test]
    fn the_sums_are_sha256_in_its_form() {
        let sum = sha256(&b"abc"[..]).unwrap();
        assert_eq!(
            line(&sum, "a.zip"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  a.zip\n"
        );
        // A million a's, read in many pieces.
        let sum = sha256(std::io::repeat(b'a').take(1_000_000)).unwrap();
        assert!(line(&sum, "x")
            .starts_with("cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"));
    }
}
