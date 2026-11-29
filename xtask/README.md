# xtask: the build and release jobs

xtask is a Rust program that builds and packs Brickwright: the web page, the package for each system, the licence notices and the checksums. It is run as `cargo xtask <job>`, and `cargo xtask --help` lists the jobs. The release workflow runs these same jobs, one to a step, so every step of a release can be run and checked on any computer. It never depends on the editor itself, which it builds.

[docs/building.md](../docs/building.md#the-build-and-release-jobs-xtask) lists every job, the programs xtask starts and how it finds each, and the environment variables it reads; [docs/building.md](../docs/building.md#releases) says what a release holds.

## The code

| File | What it holds |
|---|---|
| `src/main.rs` | Reads the job asked for and runs it. |
| `src/web.rs` | `cargo xtask web`: the web page as one file, `dist/index.html`, with the compiled program compressed inside it. |
| `src/package/mod.rs` | `cargo xtask package <system>`: what each package holds, as one table that the packing follows and the tests check. |
| `src/package/windows.rs`, `linux.rs`, `macos.rs` | Each system's own packing: a `.zip`; a `.tar.gz` and a `.deb`; a `.dmg`. |
| `src/notices.rs` | `cargo xtask notices`, the licences of what is built into the program, and `cargo xtask install`. |
| `src/checksums.rs` | `cargo xtask checksums`: `out/SHA256SUMS`. |
| `src/programs.rs` | The other programs xtask starts, each by a full path and with its arguments as a list, never through a shell. |
| `src/workspace.rs` | The workspace's folders, its version, and the check that a release tag matches it. |
| `src/words.rs` | What xtask says, from `words.json`, kept out of the editor's language file since no user sees it. |

The templates xtask fills in, and what cargo-about reads to write the notices, are in [packaging/](../packaging/README.md).

## Changing it

A workflow step that would run more than one command becomes a job here instead, in Rust ([AGENTS.md](../AGENTS.md#languages-crates-and-unsafe-code)). xtask's own tests run with:

```sh
cargo test -p xtask
```
