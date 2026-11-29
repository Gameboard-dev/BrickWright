# Building, testing and running

## The desktop program

```sh
cargo build --release
```

The program is `target/release/brickwright` (`brickwright.exe` on Windows). It draws with Vulkan on Windows and Linux and with Metal on macOS; a Windows computer without Vulkan falls back to DirectX 12, or with no graphics card to Windows' own software renderer, and says so (see [renderer.md](renderer.md)). `cargo run --release` builds and starts it. Building needs a C compiler as well as Rust, for SQLite and zstd, which the world and prefab files are written with: Visual Studio's build tools on Windows, Xcode's command line tools on macOS, and on Debian and Ubuntu `build-essential`, with `libdbus-1-dev` and `pkg-config` for the way to the system's store for secrets, where the MCP server's secret is kept (see [mcp.md](mcp.md)).

### The development version

What only matters while developing Brickwright is left out of the program above: measuring frame times, test scenes, pictures of what the window shows on request, and the `/set_preview` command. It is built with the `dev` feature:

```sh
cargo run --release --features dev -- [arguments]
cargo build --release --features dev
```

The first builds it and runs it with the arguments after `--`; the second only builds it. [usage.md](usage.md) lists what it takes besides.

### Drawing in software

A computer with no graphics card draws on the processor, and says so in a warning. It draws the view at full size with one sample a pixel, so the edges of bricks are jagged (see [renderer.md](renderer.md)). To see that on a computer that has a card, the development version takes `--software`:

```sh
cargo run --release --features dev -- --software
cargo run --release --features dev -- --hidden --panel --software --screenshot software.png
```

On Windows that is Windows' own software renderer, [WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp). On Linux it is Mesa's lavapipe, its Vulkan driver built on [llvmpipe](https://docs.mesa3d.org/drivers/llvmpipe.html), from the `mesa-vulkan-drivers` package. macOS has no software renderer for Metal. The renderer's tests in [render/src/renderer.rs](../render/src/renderer.rs) draw a picture with WARP on Windows (`the_software_renderer_draws_the_picture`), and draw with every sample count the Graphics menu offers, on the card and on WARP (`every_sample_count_offered_can_be_drawn`). On a Linux computer with no card, every picture test draws with lavapipe.

### What is shipped

What is given to users is built with the `dist` profile, which optimises the whole program as one at link time and takes out its debug symbols:

```sh
cargo build --profile dist
```

It is about a tenth smaller than a release build, 18.6 MB against 20.8 MB on Windows, and a little faster, and takes about six minutes longer to build. The settings that every build shares are in [.cargo/config.toml](../.cargo/config.toml): on Windows the C runtime is linked into the program, so it needs no Visual C++ runtime installed ([crt-static](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes)); on macOS the oldest version it runs on is 11, the oldest that runs on Apple silicon ([MACOSX_DEPLOYMENT_TARGET](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html)). The profiles are described in [the Cargo book](https://doc.rust-lang.org/cargo/reference/profiles.html).

The workspace has a second, small program, `brickwright-pack`. It is not part of the editor: it is the tool that makes the web page (see below), and it is only built or run when asked for by name, with `cargo run --release -p brickwright-pack`.

On Windows the program file carries its own icon, which is what File Explorer and a pinned taskbar button show. [app/build.rs](../app/build.rs) writes it into the file at build time from the two pictures in `app/assets`, the same two the window uses. This works with Microsoft's linker, which is the usual Rust toolchain on Windows.

Run without arguments, it opens the editor on one cube. `brickwright --help` prints every launch argument and environment variable; the text is [usage.md](usage.md).

## Tests

```sh
cargo test --workspace --release --features dev
```

With `--features dev` the tests of the development parts run too. The same tests with overflow checks and debug assertions on, at release speed, so that a number too large for its type fails a test and does not wrap silently:

```sh
cargo test --profile checked --workspace --features dev
```

The renderer's picture tests, in [render/tests/picture.rs](../render/tests/picture.rs) and among the tests of [render/src/renderer.rs](../render/src/renderer.rs), draw pictures with no window and check their pixels, so they need a graphics card, or a software renderer: Mesa's lavapipe on Linux, Windows' own on Windows. Those in `renderer.rs` include one that draws with Windows' software renderer on purpose, one that draws with every sample count the Graphics menu offers, and one that checks that a scene drawn smaller and stretched is the same picture (`a_smaller_scene_stretched_is_the_same_picture`). One more, `software_frames_are_quick`, measures how long a frame takes on Windows' software renderer. It is a measurement, so it is run by hand:

```sh
cargo test --release -p brickwright-render software_frames -- --ignored --nocapture
```

## Hidden mode

Hidden mode opens no window. It exists for pictures and measurements, and automated runs use only it.

A picture of the scene, written as a PNG:

```sh
brickwright --hidden --screenshot picture.png
```

The time a frame takes, measured over 200 frames while the camera turns once round the scene:

```sh
brickwright --hidden --bench 200
```

`--bench`, and `--smoke` below, are in the development version only.

Each frame is waited for until the card has finished it, so the time printed is the processor's work to issue the frame plus the card's work to draw it. The screen's refresh rate plays no part.

`--smoke` is a self-test of the window itself. It opens the window without showing it, draws 60 frames through the same path a visible window uses, prints the frame time and closes.

## Raw brick files

`--scene <file>` shows a raw brick file in place of a form or the generated landscape. A raw brick file is a plain list of bricks, for carrying a scene from one program to another when measuring. It is not a save format. [core/src/raw.rs](../core/src/raw.rs) describes the layout and reads it. A file is refused, with the reason in words, if its length or any brick in it is wrong.

## The web page

The same editor runs as a web page in a browser with WebGPU (current Chrome and Edge). The page is one file, `dist/index.html`, which opens straight from disk: double-click it, or drag it into the browser. It needs no web server.

Building it needs two tools, installed once:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129
```

The version of `wasm-bindgen-cli` must match the `wasm-bindgen` version pinned in [app/Cargo.toml](../app/Cargo.toml) exactly, or the tool refuses the build.

Then:

```sh
cargo run --release -p brickwright-pack
```

A page opened from disk may not fetch other files, which is why a page made of several files needs a server. [pack/src/main.rs](../pack/src/main.rs) therefore makes the page one file. It compiles the editor to WebAssembly and writes `dist/index.html` from [app/web/index.html](../app/web/index.html), with the style, the icon, the scripts and the compiled program all inside it.

The page has no saves and no export: a web page can write no files and put none on the clipboard. Since it makes nothing for the game, it has no Material list. Since it keeps no file, its Graphics menu starts with what is best each time, and a change lasts only until the page is closed. A browser without WebGPU gets a message saying so.

## Other systems

The program is written to build on Windows, Linux and macOS. Each draws with its own graphics layer, chosen in [render/Cargo.toml](../render/Cargo.toml): Vulkan on Windows and Linux, Metal on macOS. The program's own files go where each system keeps such files (see [app/src/places.rs](../app/src/places.rs)).

Windows and Linux have been built and run: Linux on Ubuntu in WSL, with every test passing and the pictures drawn by lavapipe. macOS has not been run on a Mac. Every crate, with its tests and with and without the `dev` feature, is checked to compile for Linux (x86_64) and for macOS (Apple silicon and Intel) from Windows:

```sh
rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-apple-darwin
cargo check --workspace --all-targets --target aarch64-apple-darwin
```

A check of the editor runs the build scripts of SQLite and zstd, which need a C compiler for the system checked for; with none, they can be given one that makes empty files, since a check links nothing. To build and run the tests on Linux and macOS for real, [.github/workflows/check.yml](../.github/workflows/check.yml) does so on GitHub's machines, Windows, Linux and macOS, when [started by hand](https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-workflow-runs/manually-running-a-workflow) from the Actions tab or with `gh workflow run check.yml`. GitHub's own machines are free for a public repository; for a private one the time is charged against the plan's monthly allowance, a macOS minute at about ten times a Linux one ([GitHub Actions billing](https://docs.github.com/en/billing/managing-billing-for-github-actions/about-billing-for-github-actions)).

### Releases

[.github/workflows/release.yml](../.github/workflows/release.yml) builds what is given to users when a version tag, such as `v0.4.0`, is pushed, and makes a draft release of it to look over and publish by hand: a `.zip` for Windows, a `.dmg` with a `Brickwright.app` for both kinds of Mac, a `.deb` for Debian, Ubuntu and Mint and a `.tar.gz` for other Linux distributions, with their checksums in `SHA256SUMS` and a signed record of how each was built. The tag must be the version in `Cargo.toml`.

Each package carries `LICENSE` and `THIRD-PARTY-NOTICES.txt`, the licences of everything built into the program, which the MIT and Apache licences of its crates ask to be given with it. [cargo-about](https://embarkstudios.github.io/cargo-about/) writes the notices from the crates' own licence files at the versions in `Cargo.lock`, set up in [packaging/notices/about.toml](../packaging/notices/about.toml). It stops the release if a crate's licence cannot be read or is not one listed there, so that a new dependency's licence is looked at before it ships. To write the file by hand, after `cargo install cargo-about --version 0.9.3 --locked`:

```sh
cargo fetch --locked
cargo about generate --frozen --fail -c packaging/notices/about.toml -m app/Cargo.toml packaging/notices/notices.hbs -o THIRD-PARTY-NOTICES.txt
```

On Linux and macOS, Copy cannot put the prefab on the clipboard; it writes the prefab file and says where it is. Brickadia's worlds folder is known only on Windows, so elsewhere set `BRICKWRIGHT_WORLDS`.
