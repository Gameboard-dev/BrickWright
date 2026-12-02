# Building, testing and running

This page is for building Brickwright from its source code: to run a version newer than the last release, to change it, or to check a change before sending it. It says what to install on each system, how to build and test the program, how to make the web page, and how releases are made.

## Install the tools

Brickwright is written in Rust, so building it needs Rust's compiler and its build tool, Cargo. It also needs a C compiler, because two of the libraries it uses are written in C: SQLite, which Brickadia's world files are made with, and zstd, which compresses them. On Linux it needs one more library, for the system's password store, where the MCP server's secret is kept (see [mcp.md](mcp.md)).

### Windows

1. **Install Visual Studio's C++ build tools.** Rust's [Windows page](https://rust-lang.github.io/rustup/installation/windows-msvc.html) says which: in the Visual Studio Installer, choose the workload **Desktop development with C++**.

2. **Install Rust:** download and run `rustup-init.exe` from [rust-lang.org](https://www.rust-lang.org/tools/install), and accept what it offers.

3. **Open a new PowerShell window,** so that it finds the new tools, and check them:

   ```powershell
   cargo --version
   ```

### macOS

1. Install Apple's command line tools, which hold the C compiler ([Apple's page](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools/)):

   ```sh
   xcode-select --install
   ```

2. Install Rust, as [rust-lang.org](https://www.rust-lang.org/tools/install) says:

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

3. Open a new Terminal window and check with `cargo --version`.

### Linux

1. Install a C compiler, `pkg-config`, and the development files of libdbus, through which Brickwright reaches the password store. On Debian, Ubuntu and Mint:

   ```sh
   sudo apt update && sudo apt install build-essential pkg-config libdbus-1-dev
   ```

   Other distributions have the same three under their own names.

2. Install Rust, as [rust-lang.org](https://www.rust-lang.org/tools/install) says:

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

3. Open a new terminal and check with `cargo --version`.

To run Brickwright, Linux also needs a Vulkan driver, which most desktops have. On Debian and Ubuntu it is the package `mesa-vulkan-drivers`, which also holds the software renderer that a computer with no graphics card draws with.

## Build and run

Get the source with git, which makes a folder named `BrickWright` in the folder the terminal is in, and build it there:

```sh
git clone https://github.com/Gameboard-dev/BrickWright.git
cd BrickWright
cargo build --release
```

That `BrickWright` folder is the source folder, where every other command in the docs is typed. The last line builds the program as `target/release/brickwright`, or `target\release\brickwright.exe` on Windows. `cargo run --release` builds it and starts it. Started with no arguments, it opens the editor on one cube. `brickwright --help` prints every launch argument and environment variable; the same text is [usage.md](usage.md).

Brickwright draws with Vulkan on Windows and Linux, and with Metal on macOS. A Windows computer without Vulkan draws with DirectX 12 instead, a Linux computer whose card has no Vulkan driver draws with OpenGL, and a computer with no graphics card draws on the processor. In each case the editor says so in a notice (see [renderer.md](renderer.md)).

### Linux in WSL

WSL, Windows' Linux, has no Vulkan driver for the card, so Brickwright draws on the processor there unless Mesa is asked to draw OpenGL through DirectX 12 with its [d3d12 driver](https://docs.mesa3d.org/drivers/d3d12.html):

```sh
GALLIUM_DRIVER=d3d12 brickwright
```

The `card:` line in the terminal then names the graphics card, such as `D3D12 (NVIDIA GeForce RTX 4060 Ti) (Gl)`. Without it, it names `llvmpipe`, the processor. One fault of Mesa's d3d12 driver shows in the tests: a test process that opens the card through it twice crashes as it exits, after every test has passed. Run the tests without `GALLIUM_DRIVER` in WSL.

### The development version

Some of Brickwright exists only for developing it: measuring frame times, test scenes, pictures of what the window shows only on request, and the console command `/set_preview`. The build above leaves all of that out. The `dev` feature puts it in:

```sh
cargo run --release --features dev -- [arguments]
```

That builds the development version and runs it with the arguments after `--`. `cargo build --release --features dev` builds it without running it. [usage.md](usage.md) lists the arguments it takes as well.

### Drawing in software

A computer with no graphics card draws on the processor. There the view is drawn at full size with one sample a pixel, so the edges of bricks are jagged, and a notice says so. To see that on a computer that has a card, the development version takes `--software`:

```sh
cargo run --release --features dev -- --software
cargo run --release --features dev -- --hidden --panel --software --screenshot software.png
```

On Windows the software renderer is Windows' own, [WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp). On Linux it is Mesa's lavapipe, a Vulkan driver built on [llvmpipe](https://docs.mesa3d.org/drivers/llvmpipe.html). macOS has no software renderer for Metal.

## Tests

```sh
cargo test --workspace --release --features dev
cargo test --profile checked --workspace --features dev
```

The first line runs every test, those of the development parts too. The second runs them again with overflow checks and debug assertions on, at release speed. A number too large for its type then fails a test, where in a release build it would wrap round unseen.

The renderer's picture tests, in [render/tests](../render/tests), draw pictures with no window and check their pixels. They need a graphics card or a software renderer. On Windows, `shadows_cost_the_ground_little_in_software` in [render/tests/software_ground.rs](../render/tests/software_ground.rs) compares the processor time of two frames on Windows' software renderer, with shadows and without, so it holds on any processor and runs with the others. Two others, in [render/tests/renderer.rs](../render/tests/renderer.rs), are measurements: `software_frames_are_quick` times a frame on Windows' software renderer, and `changing_glow_or_slice_costs` times a frame after a form's glow or cut changes. A measurement depends on the computer, so each runs only when asked for:

```sh
cargo test --release -p brickwright-render --test renderer software_frames -- --ignored --nocapture
cargo test --release -p brickwright-render --test renderer changing_glow -- --ignored --nocapture
```

## Hidden mode

Hidden mode opens no window. It is for pictures, measurements and tests, and automated runs use only it.

A picture of the scene, written as a single PNG file:

```sh
brickwright --hidden --screenshot picture.png
```

How long a frame takes, over 200 frames while the camera turns once round the scene, in the development version:

```sh
cargo run --release --features dev -- --hidden --bench 200
```

Each frame is waited for until the graphics card has finished it, so the time is the processor's work to send the frame plus the card's work to draw it. The screen's refresh rate plays no part.

`--smoke`, also in the development version, tests the window itself. It opens the window without showing it, draws 60 frames the way a shown window does, prints the frame time and closes.

## Raw brick files

A raw brick file (`.bwraw`) is a plain list of bricks, for carrying a scene from one program to another while measuring. It is not a save format. `--scene <file>` shows one beside the forms. Its bricks are in whole microbricks, as a form's are built, and the editor doubles them into cells as it reads them (see [editor.md](editor.md#places-in-half-microbricks)), so a side may be at most 32,767 microbricks. [core/src/brick/raw.rs](../core/src/brick/raw.rs) describes its layout and reads it, and refuses a file whose length or any brick is wrong, saying why.

## The web page

The same editor runs as a web page, in a browser with WebGPU, such as current Chrome and Edge. The page is one file, `dist/index.html`, which opens straight from disk with a double-click and needs no web server.

The page saves the game's files through the browser: Save as World and Save Prefab, under To Brickadia, hand the file to the browser, which asks where to save it in Chrome and Edge and downloads it in other browsers ([docs/export.md](export.md#on-the-web-page)). A web page can put no file on the clipboard, so there Copy copies forms within the page only, and a prefab goes into the game as a saved file. The page opens no files. It has the Material list, so that every material can be seen as the game shows it. Its help has the same pictures as the program's, inside the page's one file. Its Graphics choices and changed keys are kept in the browser's storage for the page's site, so a visit starts with those of the last (see [editor.md](editor.md)). A browser without WebGPU shows a message saying so.

Building it needs three more tools, installed once. The first two are the same on every system:

```sh
rustup target add wasm32-unknown-unknown
cargo xtask install wasm-bindgen
```

The second installs the program `wasm-bindgen` at exactly the version of the `wasm-bindgen` crate in [app/Cargo.toml](../app/Cargo.toml), which it reads from there; any other version refuses the build.

The third is clang, from LLVM, which compiles the C code the page carries, SQLite for worlds and zstd for compressing both kinds of file, to WebAssembly. The C compiler that builds the desktop program can't, apart from clang itself. The build needs `clang` and `llvm-ar` on the `PATH`:

- **Windows:** `winget install LLVM.LLVM`, then open a new terminal, so that it has the `PATH` the installer set.

- **macOS:** Apple's own clang has no WebAssembly target, so install LLVM's with `brew install llvm`, and put it first on the `PATH` with `export PATH="$(brew --prefix llvm)/bin:$PATH"`.

- **Linux:** `sudo apt install clang llvm` on Debian and Ubuntu.

Then:

```sh
cargo xtask web
```

This job compiles the editor to WebAssembly with the `dist` profile, as the desktop packages are built, and writes `dist/index.html` from [app/web/index.html](../app/web/index.html), with the style, the icon, the scripts and the compiled program all inside it ([xtask/src/web.rs](../xtask/src/web.rs)). `app/web/index.html` is the page as it is written out, with a place for each of those, a name in braces such as `<style>{style}</style>`; the job puts in what goes there and writes no HTML of its own. It makes one file because a page opened from disk may not fetch other files. The program goes in compressed, which the browser undoes as the page starts, so the page is about 7.6 MB where it would be 19 MB.

The page carries a [Content Security Policy](https://www.w3.org/TR/CSP3/), a list of what the browser may run and load for it. It may run WebAssembly and its own two scripts, take its own style, show its icon, which it carries as data, and show pictures it makes itself at `blob:` addresses, as Box Cut's pointer is (the browser makes the pointer that way); it may fetch nothing. Each script and the style is named in the policy by the SHA-256 hash of its text, which the job works out as it puts that text in the page, and writes in the policy's places for them, `{script_hashes}` and `{style_hash}`. A browser then runs no script but those two, even one put into the page later by a fault or by someone else.

The Check workflow builds the page for every change, and publishes it on [GitHub Pages](https://gameboard-dev.github.io/BrickWright/) for every push to `master` that it runs on.

## The build and release jobs: xtask

The jobs that build and pack Brickwright are a Rust program in the workspace, [xtask/](../xtask/), after the [cargo-xtask pattern](https://github.com/matklad/cargo-xtask). `cargo xtask` is an alias, set in [.cargo/config.toml](../.cargo/config.toml), for `cargo run --locked --package xtask --`: cargo builds xtask from the committed `Cargo.lock`, then runs it with the job's name. The release workflow runs these same jobs, one to a step, so each step of a release can be run and checked on any computer. `cargo xtask --help` lists them:

| Job | What it does |
|---|---|
| `cargo xtask web` | Builds the web page, `dist/index.html`. |
| `cargo xtask notices` | Writes `THIRD-PARTY-NOTICES.txt`, the licences of what is built into the program (see [Releases](#releases)). |
| `cargo xtask package windows` | Builds the program with the `dist` profile and packs it into `out/` as a `.zip`. |
| `cargo xtask package linux` | The same, as a `.tar.gz` and a `.deb`. |
| `cargo xtask package macos` | The same for both kinds of Mac, joined into one program, as a `.dmg`. |
| `cargo xtask package web` | Builds the web page and copies it into `out/`, named for the version. |
| `cargo xtask checksums` | Writes `out/SHA256SUMS`, the SHA-256 checksum of every file in `out/`. |
| `cargo xtask install wasm-bindgen` | Installs `wasm-bindgen` at the version the web page needs. |
| `cargo xtask install cargo-about` | Installs cargo-about at the version the notices are written with. |

Each package is made on its own system, with that system's own tools. Every package holds the notices, so `cargo xtask notices` runs first. What each package holds is one table in [xtask/src/package/](../xtask/src/package/), which the packing follows and the tests check. The `.deb`'s control file and the Mac app's `Info.plist` are templates in [packaging/](../packaging/), in which xtask fills in `{version}` and `{installed_size}`. xtask's messages are in [xtask/words.json](../xtask/words.json), kept out of the editor's language file, which users download.

xtask starts other programs only with their arguments as a list, never through a shell, and finds each by a full path:

- `cargo`, by the path cargo gives it;

- `wasm-bindgen` and cargo-about, in cargo's own `bin` folder;

- On Windows, Windows' own `tar.exe` in System32, which writes the `.zip`;

- On Linux and macOS, the system's tools in `/usr/bin`: `tar`, `du` and `dpkg-deb` on Linux, and `lipo`, `sips`, `iconutil`, `codesign` and `hdiutil` on macOS.

It learns cargo's target folder, the version and the pinned version of `wasm-bindgen` from `cargo metadata`.

xtask reads these environment variables:

- `CARGO`: the path of the `cargo` that runs it, which cargo sets for every program it runs. Every build is made with that same `cargo`. Started some other way, xtask stops and says to start it with `cargo xtask`.

- `CARGO_HOME`: cargo's own folder, where `cargo install` puts programs, in its `bin` folder. Where it is not set or is empty, the folder is `.cargo` in the home folder.

- `USERPROFILE`, then `HOME`: the home folder, for that `.cargo`. Windows sets the first and other systems the second. Where none of the three is set, xtask stops and says to set `CARGO_HOME`.

- `SystemRoot`: the Windows folder, usually `C:\Windows`, which Windows sets. xtask finds `tar.exe` in its `System32` folder.

- `GITHUB_REF_TYPE` and `GITHUB_REF_NAME`: what started a workflow, which GitHub sets. Where the first is `tag`, the second is the tag's name, and every package job stops unless the tag is `v` followed by the version in `Cargo.toml` exactly, such as `v0.4.0`. Anywhere else, such as a dry run on a branch, the version is used as it is.

## Other systems

Each system draws with its own graphics interface, chosen in [render/Cargo.toml](../render/Cargo.toml), and keeps Brickwright's own files where it keeps such files ([app/src/places.rs](../app/src/places.rs)).

Windows and Linux have been built and run, Linux on Ubuntu in WSL, with every test passing and pictures drawn by lavapipe. macOS has not yet been run on a Mac. From Windows, every crate is checked to compile for Linux and for both kinds of Mac:

```sh
rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-apple-darwin
cargo check --workspace --all-targets --target aarch64-apple-darwin
```

A check runs the build scripts of SQLite and zstd, which need a C compiler for the system checked for. Where there is none, a stand-in that makes empty files will do, since a check links nothing.

To build and test on all three systems for real, [.github/workflows/check.yml](../.github/workflows/check.yml) does so on GitHub's machines. It also checks the web page's code for warnings, with and without the development parts, and builds the page. It runs on every pull request, and on every push to `master` that changes what is built or tested: a push of Markdown alone, other than the help pages and [usage.md](usage.md), which the program carries, or of the issue forms, starts no run, since nothing built would differ. A pull request always runs it, because `master` requires its checks to pass. It can also be [started by hand](https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-workflow-runs/manually-running-a-workflow), from the Actions tab or with `gh workflow run check.yml`. GitHub's machines are free for a public repository ([GitHub Actions billing](https://docs.github.com/en/billing/managing-billing-for-github-actions/about-billing-for-github-actions)).

GitHub's machines have no graphics card, so there the picture tests draw in software or on virtual graphics. Windows draws on WARP, Windows' own software renderer, through DirectX 12, since it has no Vulkan. Linux draws on lavapipe, Mesa's Vulkan in software. macOS draws with Metal on the virtual machine's graphics. Drawing on a real graphics card is tested only where the tests are run on a computer that has one.

Once every check has passed on a push to `master`, the workflow's last job publishes the web page on GitHub Pages, at [gameboard-dev.github.io/BrickWright](https://gameboard-dev.github.io/BrickWright/), with GitHub's own actions for it. That job alone may write to Pages, and it runs none of the repository's code: it takes the page that the web job built. For it to work, the repository's Pages settings must name GitHub Actions as the source.

Each step of the workflows names the action it uses by the full commit it was made from, such as `actions/checkout@11d5960...`, with its version in a comment. A version's name, such as `v4`, can be moved to other code by whoever owns the action; a commit can't, so the code that builds a release is the code that was checked ([GitHub's security guide for Actions](https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions#using-third-party-actions)). Dependabot ([.github/dependabot.yml](../.github/dependabot.yml)) opens a pull request each week for a newer version of an action or a crate, and its checks run like any other's.

## Releases

What users download is built with the `dist` profile, which optimises the whole program at once when it is linked and leaves out its debug symbols:

```sh
cargo build --profile dist
```

It is about a tenth smaller than a release build, 18.6 MB against 20.8 MB on Windows, and a little faster, but takes about six minutes longer to build. The profiles are in [Cargo.toml](../Cargo.toml), described in [the Cargo book](https://doc.rust-lang.org/cargo/reference/profiles.html). The settings every build shares are in [.cargo/config.toml](../.cargo/config.toml). On Windows the C runtime is built into the program ([crt-static](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes)), so it runs without Microsoft's Visual C++ runtime installed. On macOS the oldest version it runs on is 11, the oldest that runs on Apple silicon ([MACOSX_DEPLOYMENT_TARGET](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html)).

On Windows the program file carries its own icon, which File Explorer and a pinned taskbar button show. [app/build.rs](../app/build.rs) writes it into the file at build time, from the two pictures in `app/assets` that the window uses too. This works with Microsoft's linker, which Rust uses on Windows by default.

[.github/workflows/release.yml](../.github/workflows/release.yml) builds the packages when a version tag such as `v0.4.0` is pushed. The tag must be the version in `Cargo.toml`. It makes a draft release, to be looked over and published by hand, with:

* A `.zip` for Windows;

* A `.dmg` holding `Brickwright.app`, for both kinds of Mac, with an ad-hoc signature: one that names no developer and costs nothing, which Apple silicon Macs need to run it at all, though macOS still asks the user to allow it once;

* A `.deb` for Debian, Ubuntu and Mint, and a `.tar.gz` for other Linux distributions;

* The web page as one file, `Brickwright-<version>-web.html`;

* `THIRD-PARTY-NOTICES.txt`, the notices described below;

* `SHA256SUMS`, the checksum of each, and a signed record of how each was built, which `gh attestation verify <file> --repo <owner>/<repo>` checks.

Each step of the workflow is one line: it installs a toolchain or a system package, or runs one of the [xtask jobs](#the-build-and-release-jobs-xtask), so the release can be made step by step on a computer of each system. The checksums are made in a job of their own. The job that writes the draft release and signs the records then builds and runs none of the repository's code.

The release can be tried before a tag is pushed. Started by hand, from the Actions tab or with `gh workflow run release.yml --ref <branch>`, the workflow is a dry run: it builds every package and keeps them as the run's artifacts, to download from the run's page, and makes no release and no signed record.

Each package carries `LICENSE` and `THIRD-PARTY-NOTICES.txt`. The notices are the licences of everything built into the program, which the MIT and Apache licences of its crates ask to be given with it. [cargo-about](https://embarkstudios.github.io/cargo-about/) writes them from the crates' own licence files, at the versions in `Cargo.lock`, as [packaging/notices/about.toml](../packaging/notices/about.toml) sets up. It stops the release if a crate's licence can't be read or isn't one listed there, so that a new dependency's licence is looked at before it ships. To write the file by hand:

```sh
cargo xtask install cargo-about
cargo xtask notices
```
