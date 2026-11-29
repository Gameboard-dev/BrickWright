# Contributing to Brickwright

Bug reports, ideas and changes are welcome. This page says what a good report holds, how to build and test the program, and the rules the code keeps, so that a change can be taken in as it is.

## Reporting a bug

Open an issue on GitHub. A report that can be acted on says:

- which version of Brickwright, and on which system (Windows, macOS or Linux, and its version);
- the graphics card line from the program's log, which reads like `info: card: NVIDIA GeForce RTX 4060 Ti (Vulkan)`;
- what you did, step by step, what you expected, and what happened instead;
- for a problem with a world or prefab, the file, if you can share it.

## Reporting a security problem

Don't open a public issue for a security problem, such as a file that makes the program read or write where it shouldn't. Report it privately from the repository's Security tab, with **Report a vulnerability**. It stays between you and the maintainers until a fix is out. [SECURITY.md](SECURITY.md) says what counts and which versions get fixes.

## Building and testing

Building needs Rust and a C compiler; [docs/building.md](docs/building.md) says which for each system. Then:

```sh
cargo build --release
cargo test --workspace --release --features dev
cargo test --profile checked --workspace --features dev
```

The second line runs every test, including those of the parts only built for development. The third runs them again with overflow checks and debug assertions on, so that a number too large for its type fails a test and doesn't wrap without a sound. The renderer's tests draw pictures, so they need a graphics card or a software renderer (Mesa's lavapipe on Linux). Format the code with `cargo fmt` before sending it.

## How the code is written

These rules keep the program small, quick to build and safe to give files from strangers. A change that breaks one will be asked to change.

- **Rust only.** The program, its tests and its tools are Rust; the web page is Rust compiled to WebAssembly. There is no unsafe code: every crate forbids it, apart from one small, marked block in `app/src/main.rs` that attaches the program to the terminal it was started from on Windows.
- **Few dependencies.** A new crate must be worth its compile time and its size in the program. Turn off its default features and turn on only what is used. Prefer a proven crate to writing the same thing by hand, but don't add a crate of procedural macros.
- **Each language in its own file.** Shaders are `.wgsl` files, the words the program shows are in [app/languages/en.json](app/languages/en.json), and the MCP server's schemas are JSON files. Code of one language never goes in a string of another.
- **One place for each thing.** A behaviour has one shared helper, and a form's setting is written once, in its form's table, which the panel, saves, the MCP server and the docs all read.
- **Fidelity first.** A form's bricks are never traded for a less accurate outline. Fewer bricks are fine only when they fill exactly the same cells, which a shape digest checks.
- **Sizes are in microbricks,** the smallest step of Brickadia's grid, in the panel, the docs and the code.
- **A setting that can't be built** is built as the nearest that can, and its control shows what was built.
- **Every launch argument and environment variable** is described in [docs/usage.md](docs/usage.md), which `brickwright --help` prints.
- **Saves of older versions are not read.** A change to the save format needs no code to read the old one.

### Input from outside

Files dropped on the window, prefabs on the clipboard, saves, settings files and requests to the MCP server all come from outside the program. Each is checked before it is used: its size is limited, only known keys are taken, each value must be of its type, and nothing in it is used as a path, a command or an address. Tests feed such input hostile values, such as quotes, `;` and `&`, and over-large numbers. The program starts no other program through a shell and makes no network request the user hasn't asked for.

### Tests

A change comes with tests. Tests that check a property, such as "every copy is identical" or "nothing lies outside the outline", are preferred to tests that pin one output. A bug fix comes with a test that fails when the bug is put back. A test of how long something takes measures processor time, not the clock. Tests open no window.

### Docs

A change updates the docs it touches, in [docs/](docs/). They are written for readers who don't know the code: full sentences that introduce each idea in plain words, with a small example, and links to the real files. Maths on GitHub is written inline as `` $`x`$ `` and displayed in a fenced `math` block.

### Pictures in the docs

The pictures in [docs/images/](docs/images/) are drawn by the editor itself, hidden, so that they show what it draws. The forms and the editor are drawn over the ground's grid, one microbrick a cell, for example:

```sh
brickwright --hidden --scene sphere:32x32x32 --view 35,30,0.8 --size 640x400 --show grid --screenshot docs/images/sphere.png
```

Every picture added or changed must then be compressed with [oxipng](https://github.com/oxipng/oxipng), which makes a PNG smaller without changing a pixel, so that the repository stays small to download. It is a tool for your own computer, not part of the program:

```sh
cargo install oxipng --locked
oxipng -o max --strip safe docs/images/*.png
```

## Pull requests

Keep a pull request to one change, and say what it changes and how you tested it. For a change to what is drawn, add a picture before and after. The checks on Windows, Linux and macOS are run by a maintainer.

## Licence

Brickwright is under the MIT licence, in [LICENSE](LICENSE). By sending a change you agree that it is under the same licence.
