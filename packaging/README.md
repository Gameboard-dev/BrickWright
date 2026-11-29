# packaging: what the packages are made from

The files each system's package format asks for, which [xtask](../xtask/README.md) fills in and packs. None is code. [docs/building.md](../docs/building.md#releases) says what each release holds and how it is made.

| File | What it is |
|---|---|
| `linux/control` | The `.deb` package's control file: its name, version, size and maintainer. xtask fills in `{version}` and `{installed_size}`. |
| `linux/brickwright.desktop` | The entry that puts Brickwright in a Linux desktop's list of programs. |
| `macos/Info.plist` | What macOS reads about `Brickwright.app`: its name, icon and version. xtask fills in `{version}`. |
| `notices/about.toml` | What [cargo-about](https://embarkstudios.github.io/cargo-about/) reads: the licences a dependency may have. A crate whose licence isn't listed stops the release, so that its licence is looked at first. |
| `notices/notices.hbs` | The template cargo-about writes `THIRD-PARTY-NOTICES.txt` from. |

A `{name}` in a template is filled in the one way the editor's words are, by [core/src/fill.rs](../core/src/fill.rs). Each package is checked against its table in [xtask/src/package/](../xtask/src/package/), so a file added here and to a package is added to that table too.
